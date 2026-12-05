@preconcurrency import AVFoundation
import Foundation

public enum AudioRecorderError: Error, LocalizedError {
    case permissionDenied
    case invalidInputFormat
    case converterCreationFailed
    case engineStartFailed(Error)
    case recordingTooShort

    public var errorDescription: String? {
        switch self {
        case .permissionDenied:
            return "未获得麦克风权限，请在「系统设置 → 隐私与安全性 → 麦克风」中允许 PromptPal"
        case .invalidInputFormat:
            return "无法读取默认麦克风输入格式"
        case .converterCreationFailed:
            return "无法初始化音频格式转换器"
        case .engineStartFailed(let error):
            return "启动录音失败：\(error.localizedDescription)"
        case .recordingTooShort:
            return "录音时间太短"
        }
    }
}

/// Thread-safe PCM accumulator for the audio tap callback thread.
private final class PCMBufferAccumulator: @unchecked Sendable {
    private let lock = NSLock()
    private var pcmData = Data()
    private let converter: AVAudioConverter
    private let targetFormat: AVAudioFormat
    private let sampleRateRatio: Double

    init(converter: AVAudioConverter, targetFormat: AVAudioFormat, inputSampleRate: Double) {
        self.converter = converter
        self.targetFormat = targetFormat
        self.sampleRateRatio = targetFormat.sampleRate / max(1.0, inputSampleRate)
    }

    func append(buffer: AVAudioPCMBuffer) -> Float {
        let level = Self.computeRMSLevel(buffer: buffer)

        let estimatedFrames = AVAudioFrameCount(ceil(Double(buffer.frameLength) * sampleRateRatio)) + 16
        guard let outputBuffer = AVAudioPCMBuffer(
            pcmFormat: targetFormat,
            frameCapacity: max(estimatedFrames, 1)
        ) else {
            return level
        }

        final class InputState: @unchecked Sendable {
            var consumed = false
        }
        let inputState = InputState()

        var error: NSError?
        let status = converter.convert(to: outputBuffer, error: &error) { _, outStatus in
            if inputState.consumed {
                outStatus.pointee = .noDataNow
                return nil
            }
            inputState.consumed = true
            outStatus.pointee = .haveData
            return buffer
        }

        if status == .error || error != nil {
            return level
        }

        let frameCount = Int(outputBuffer.frameLength)
        guard frameCount > 0, let channelData = outputBuffer.int16ChannelData else {
            return level
        }

        let byteCount = frameCount * MemoryLayout<Int16>.size
        let chunk = Data(bytes: channelData[0], count: byteCount)
        lock.lock()
        pcmData.append(chunk)
        lock.unlock()

        return level
    }

    func drainPCMData() -> Data {
        lock.lock()
        let result = pcmData
        pcmData.removeAll(keepingCapacity: false)
        lock.unlock()
        return result
    }

    private static func computeRMSLevel(buffer: AVAudioPCMBuffer) -> Float {
        let frameLength = Int(buffer.frameLength)
        guard frameLength > 0, let channelData = buffer.floatChannelData else { return 0 }
        let samples = channelData[0]
        var sumSquares: Float = 0
        for i in 0..<frameLength {
            let s = samples[i]
            sumSquares += s * s
        }
        let rms = sqrt(sumSquares / Float(frameLength))
        // Normalize typical speech RMS (~0.01 - 0.15) into 0...1 for HUD animation.
        return min(1.0, max(0.0, rms * 6.0))
    }
}

@MainActor
public final class AudioRecorderService {
    public var onAudioLevel: (@MainActor (Float) -> Void)?

    private var engine: AVAudioEngine?
    private var accumulator: PCMBufferAccumulator?
    private var isRecording = false

    private static let targetSampleRate: Double = 16_000
    private static let minimumDurationSeconds: Double = 0.2

    public init() {}

    public static func authorizationStatus() -> AVAuthorizationStatus {
        AVCaptureDevice.authorizationStatus(for: .audio)
    }

    public static func requestPermission() async -> Bool {
        let status = AVCaptureDevice.authorizationStatus(for: .audio)
        switch status {
        case .authorized:
            return true
        case .notDetermined:
            return await AVCaptureDevice.requestAccess(for: .audio)
        default:
            return false
        }
    }

    public func startRecording() throws {
        if isRecording { return }

        guard Self.authorizationStatus() == .authorized else {
            throw AudioRecorderError.permissionDenied
        }

        let engine = AVAudioEngine()
        let inputNode = engine.inputNode
        let inputFormat = inputNode.outputFormat(forBus: 0)
        guard inputFormat.sampleRate > 0, inputFormat.channelCount > 0 else {
            throw AudioRecorderError.invalidInputFormat
        }

        guard let targetFormat = AVAudioFormat(
            commonFormat: .pcmFormatInt16,
            sampleRate: Self.targetSampleRate,
            channels: 1,
            interleaved: true
        ) else {
            throw AudioRecorderError.converterCreationFailed
        }

        guard let converter = AVAudioConverter(from: inputFormat, to: targetFormat) else {
            throw AudioRecorderError.converterCreationFailed
        }

        let accumulator = PCMBufferAccumulator(
            converter: converter,
            targetFormat: targetFormat,
            inputSampleRate: inputFormat.sampleRate
        )

        inputNode.installTap(onBus: 0, bufferSize: 1024, format: inputFormat) { [weak self] buffer, _ in
            let level = accumulator.append(buffer: buffer)
            Task { @MainActor [weak self] in
                self?.onAudioLevel?(level)
            }
        }

        engine.prepare()
        do {
            try engine.start()
        } catch {
            inputNode.removeTap(onBus: 0)
            throw AudioRecorderError.engineStartFailed(error)
        }

        self.engine = engine
        self.accumulator = accumulator
        self.isRecording = true
    }

    public func stopRecording() throws -> URL {
        guard isRecording, let engine, let accumulator else {
            throw AudioRecorderError.recordingTooShort
        }

        engine.inputNode.removeTap(onBus: 0)
        engine.stop()
        self.engine = nil
        self.accumulator = nil
        self.isRecording = false

        let pcmData = accumulator.drainPCMData()
        let bytesPerSecond = Int(Self.targetSampleRate) * MemoryLayout<Int16>.size
        let duration = Double(pcmData.count) / Double(bytesPerSecond)
        guard duration >= Self.minimumDurationSeconds else {
            throw AudioRecorderError.recordingTooShort
        }

        let wavData = Self.makeWAVData(
            pcmData: pcmData,
            sampleRate: UInt32(Self.targetSampleRate),
            channels: 1,
            bitsPerSample: 16
        )

        let url = FileManager.default.temporaryDirectory
            .appendingPathComponent("promptpal-voice-\(UUID().uuidString).wav")
        try wavData.write(to: url, options: .atomic)
        return url
    }

    public func cancelRecording() {
        guard isRecording else { return }
        engine?.inputNode.removeTap(onBus: 0)
        engine?.stop()
        _ = accumulator?.drainPCMData()
        engine = nil
        accumulator = nil
        isRecording = false
    }

    nonisolated public static func makeWAVData(
        pcmData: Data,
        sampleRate: UInt32,
        channels: UInt16,
        bitsPerSample: UInt16
    ) -> Data {
        let byteRate = sampleRate * UInt32(channels) * UInt32(bitsPerSample / 8)
        let blockAlign = channels * (bitsPerSample / 8)
        let dataSize = UInt32(pcmData.count)
        let chunkSize = 36 + dataSize

        var header = Data()
        header.reserveCapacity(44 + pcmData.count)
        header.append(contentsOf: "RIFF".utf8)
        header.append(contentsOf: withUnsafeBytes(of: chunkSize.littleEndian) { Array($0) })
        header.append(contentsOf: "WAVE".utf8)
        header.append(contentsOf: "fmt ".utf8)
        header.append(contentsOf: withUnsafeBytes(of: UInt32(16).littleEndian) { Array($0) })
        header.append(contentsOf: withUnsafeBytes(of: UInt16(1).littleEndian) { Array($0) }) // PCM
        header.append(contentsOf: withUnsafeBytes(of: channels.littleEndian) { Array($0) })
        header.append(contentsOf: withUnsafeBytes(of: sampleRate.littleEndian) { Array($0) })
        header.append(contentsOf: withUnsafeBytes(of: byteRate.littleEndian) { Array($0) })
        header.append(contentsOf: withUnsafeBytes(of: blockAlign.littleEndian) { Array($0) })
        header.append(contentsOf: withUnsafeBytes(of: bitsPerSample.littleEndian) { Array($0) })
        header.append(contentsOf: "data".utf8)
        header.append(contentsOf: withUnsafeBytes(of: dataSize.littleEndian) { Array($0) })
        header.append(pcmData)
        return header
    }
}
