import AppKit
import AVFoundation
import Foundation
import PromptPalCore

@MainActor
final class VoiceInputController: ObservableObject {
    @Published private(set) var config: VoiceInputConfig
    @Published private(set) var isMonitorActive: Bool = false
    @Published private(set) var hasAccessibilityPermission: Bool = false
    @Published private(set) var microphoneStatus: AVAuthorizationStatus = .notDetermined
    @Published private(set) var voiceState: VoiceHUDState = .hidden

    /// Returns true when another in-app surface (e.g. Quick Ask panel) should receive
    /// the next voice recording instead of pasting into the foreground app.
    var shouldInterceptVoice: (() -> Bool)?
    /// Called with transcribed text when `shouldInterceptVoice` was true at recording start.
    var onInterceptedText: ((String) -> Void)?

    private let monitor: OptionHoldMonitor
    private let recorder = AudioRecorderService()
    private let mediaController = MediaPlaybackController()
    private let transcriptionService = OMLXTranscriptionService()
    private let hud = VoiceHUDController()

    private var activeTranscriptionTask: Task<Void, Never>?
    private var permissionPollTimer: Timer?
    private var recordingIntercepted: Bool = false

    init(config: VoiceInputConfig = .load()) {
        self.config = config
        self.monitor = OptionHoldMonitor(holdDelayMs: config.holdDelayMs)
        setupCallbacks()
        refreshPermissions()
    }

    func start() {
        refreshPermissions()
        guard config.enabled else {
            stop()
            return
        }

        monitor.holdDelayMs = config.holdDelayMs
        let started = monitor.start()
        isMonitorActive = started

        if !started {
            startPermissionPolling()
        } else {
            stopPermissionPolling()
        }
    }

    func stop() {
        stopPermissionPolling()
        activeTranscriptionTask?.cancel()
        activeTranscriptionTask = nil
        recordingIntercepted = false
        monitor.stop()
        recorder.cancelRecording()
        mediaController.resumeIfPaused()
        voiceState = .hidden
        hud.hide()
        isMonitorActive = false
    }

    func applyConfig(_ newConfig: VoiceInputConfig) {
        config = newConfig
        newConfig.save()
        monitor.holdDelayMs = newConfig.holdDelayMs
        if newConfig.enabled {
            start()
        } else {
            stop()
        }
    }

    func notifyHotKeyTriggered() {
        monitor.notifyHotKeyTriggered()
    }

    func refreshPermissions() {
        hasAccessibilityPermission = OptionHoldMonitor.isAccessibilityTrusted(prompt: false)
        microphoneStatus = AudioRecorderService.authorizationStatus()
        if config.enabled && hasAccessibilityPermission && !isMonitorActive {
            let started = monitor.start()
            isMonitorActive = started
            if started {
                stopPermissionPolling()
            }
        }
    }

    func requestAccessibilityPermission() {
        _ = OptionHoldMonitor.isAccessibilityTrusted(prompt: true)
        refreshPermissions()
        if !hasAccessibilityPermission {
            startPermissionPolling()
        }
    }

    func requestMicrophonePermission() {
        Task { [weak self] in
            _ = await AudioRecorderService.requestPermission()
            self?.refreshPermissions()
        }
    }

    private func setupCallbacks() {
        recorder.onAudioLevel = { [weak self] level in
            guard let self else { return }
            if case .recording = self.voiceState {
                self.voiceState = .recording(level: level)
            }
            if !self.recordingIntercepted {
                self.hud.updateRecordingLevel(level)
            }
        }

        monitor.onStartRecording = { [weak self] in
            self?.handleStartRecording()
        }

        monitor.onStopRecording = { [weak self] in
            self?.handleStopRecording()
        }

        monitor.onCancelRecording = { [weak self] in
            self?.handleCancelRecording()
        }
    }

    private func handleStartRecording() {
        guard config.enabled else { return }

        let intercepted = shouldInterceptVoice?() ?? false
        recordingIntercepted = intercepted

        // Ensure microphone permission before starting engine.
        let status = AudioRecorderService.authorizationStatus()
        microphoneStatus = status
        if status == .notDetermined {
            Task { [weak self] in
                let granted = await AudioRecorderService.requestPermission()
                self?.refreshPermissions()
                if !granted {
                    self?.presentVoiceError(AudioRecorderError.permissionDenied.localizedDescription, intercepted: intercepted)
                }
            }
            return
        }
        guard status == .authorized else {
            presentVoiceError(AudioRecorderError.permissionDenied.localizedDescription, intercepted: intercepted)
            return
        }

        activeTranscriptionTask?.cancel()
        activeTranscriptionTask = nil

        if config.pauseMediaDuringRecording {
            mediaController.pauseIfPlaying()
        }

        do {
            try recorder.startRecording()
            voiceState = .recording(level: 0)
            if !intercepted {
                hud.showRecording(level: 0)
            } else {
                hud.hide()
            }
        } catch {
            mediaController.resumeIfPaused()
            presentVoiceError(error.localizedDescription, intercepted: intercepted)
        }
    }

    private func handleCancelRecording() {
        recorder.cancelRecording()
        mediaController.resumeIfPaused()
        recordingIntercepted = false
        voiceState = .hidden
        hud.hide()
    }

    private func handleStopRecording() {
        let intercepted = recordingIntercepted
        let audioURL: URL
        do {
            defer { mediaController.resumeIfPaused() }
            audioURL = try recorder.stopRecording()
        } catch AudioRecorderError.recordingTooShort {
            recordingIntercepted = false
            voiceState = .hidden
            hud.hide()
            return
        } catch {
            recordingIntercepted = false
            presentVoiceError(error.localizedDescription, intercepted: intercepted)
            return
        }

        let currentConfig = config
        voiceState = .transcribing
        if !intercepted {
            hud.showTranscribing()
        }

        activeTranscriptionTask?.cancel()
        activeTranscriptionTask = Task { [weak self] in
            defer {
                try? FileManager.default.removeItem(at: audioURL)
            }
            guard let self else { return }
            do {
                let text = try await self.transcriptionService.transcribe(
                    audioFileURL: audioURL,
                    config: currentConfig
                )
                guard !Task.isCancelled else { return }
                self.recordingIntercepted = false
                self.voiceState = .hidden
                self.hud.hide()
                if intercepted {
                    self.onInterceptedText?(text)
                } else {
                    ClipboardService.pasteText(text, restoreClipboard: currentConfig.restoreClipboard)
                }
            } catch is CancellationError {
                self.recordingIntercepted = false
                self.voiceState = .hidden
                self.hud.hide()
            } catch {
                self.recordingIntercepted = false
                self.presentVoiceError(error.localizedDescription, intercepted: intercepted)
            }
        }
    }

    private func presentVoiceError(_ message: String, intercepted: Bool) {
        voiceState = .error(message)
        if !intercepted {
            hud.showError(message)
        } else {
            Task { [weak self] in
                try? await Task.sleep(for: .seconds(3.0))
                guard let self, case .error(let current) = self.voiceState, current == message else { return }
                self.voiceState = .hidden
            }
        }
    }

    private func startPermissionPolling() {
        guard permissionPollTimer == nil else { return }
        permissionPollTimer = Timer.scheduledTimer(withTimeInterval: 2.0, repeats: true) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.refreshPermissions()
            }
        }
    }

    private func stopPermissionPolling() {
        permissionPollTimer?.invalidate()
        permissionPollTimer = nil
    }
}
