import AppKit
import CoreAudio
import Darwin
import Foundation

public protocol AudioOutputDetecting: Sendable {
    func isOtherProcessOutputtingAudio() -> Bool
}

public protocol MediaCommandSending: Sendable {
    func sendPause() -> Bool
    func sendPlay() -> Bool
}

public struct CoreAudioOutputDetector: AudioOutputDetecting {
    public init() {}

    public func isOtherProcessOutputtingAudio() -> Bool {
        guard #available(macOS 14.2, *) else {
            return false
        }

        let currentPID = getpid()
        var listAddress = AudioObjectPropertyAddress(
            mSelector: kAudioHardwarePropertyProcessObjectList,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )

        var dataSize: UInt32 = 0
        let sizeStatus = AudioObjectGetPropertyDataSize(
            AudioObjectID(kAudioObjectSystemObject),
            &listAddress,
            0,
            nil,
            &dataSize
        )
        guard sizeStatus == noErr, dataSize > 0 else {
            return false
        }

        let count = Int(dataSize) / MemoryLayout<AudioObjectID>.size
        var processIDs = [AudioObjectID](repeating: 0, count: count)
        let listStatus = AudioObjectGetPropertyData(
            AudioObjectID(kAudioObjectSystemObject),
            &listAddress,
            0,
            nil,
            &dataSize,
            &processIDs
        )
        guard listStatus == noErr else {
            return false
        }

        var runningOutputAddress = AudioObjectPropertyAddress(
            mSelector: kAudioProcessPropertyIsRunningOutput,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )
        var pidAddress = AudioObjectPropertyAddress(
            mSelector: kAudioProcessPropertyPID,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )

        for objectID in processIDs {
            var isRunningOutput: UInt32 = 0
            var runningSize = UInt32(MemoryLayout<UInt32>.size)
            let runningStatus = AudioObjectGetPropertyData(
                objectID,
                &runningOutputAddress,
                0,
                nil,
                &runningSize,
                &isRunningOutput
            )
            guard runningStatus == noErr, isRunningOutput != 0 else {
                continue
            }

            var pid: pid_t = 0
            var pidSize = UInt32(MemoryLayout<pid_t>.size)
            let pidStatus = AudioObjectGetPropertyData(
                objectID,
                &pidAddress,
                0,
                nil,
                &pidSize,
                &pid
            )
            if pidStatus == noErr && pid == currentPID {
                continue
            }

            return true
        }

        return false
    }
}

public final class SystemMediaCommandSender: MediaCommandSending, @unchecked Sendable {
    private typealias MRMediaRemoteSendCommandFunc = @convention(c) (UInt32, UnsafeRawPointer?) -> DarwinBoolean

    private static let kMRPlay: UInt32 = 0
    private static let kMRPause: UInt32 = 1
    private static let nxKeyTypePlay: Int = 16

    private let mediaRemoteHandle: UnsafeMutableRawPointer?
    private let sendCommandFn: MRMediaRemoteSendCommandFunc?

    public init() {
        let handle = dlopen("/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote", RTLD_LAZY)
        self.mediaRemoteHandle = handle
        if let handle, let sym = dlsym(handle, "MRMediaRemoteSendCommand") {
            self.sendCommandFn = unsafeBitCast(sym, to: MRMediaRemoteSendCommandFunc.self)
        } else {
            self.sendCommandFn = nil
        }
    }

    deinit {
        if let mediaRemoteHandle {
            dlclose(mediaRemoteHandle)
        }
    }

    public func sendPause() -> Bool {
        if let sendCommandFn, sendCommandFn(Self.kMRPause, nil).boolValue {
            return true
        }
        return postPlayPauseMediaKey()
    }

    public func sendPlay() -> Bool {
        if let sendCommandFn, sendCommandFn(Self.kMRPlay, nil).boolValue {
            return true
        }
        return postPlayPauseMediaKey()
    }

    private func postPlayPauseMediaKey() -> Bool {
        let downPosted = postMediaKeyEvent(keyCode: Self.nxKeyTypePlay, isKeyDown: true)
        let upPosted = postMediaKeyEvent(keyCode: Self.nxKeyTypePlay, isKeyDown: false)
        return downPosted && upPosted
    }

    private func postMediaKeyEvent(keyCode: Int, isKeyDown: Bool) -> Bool {
        let flags = NSEvent.ModifierFlags(rawValue: isKeyDown ? 0xa00 : 0xb00)
        let data1 = (keyCode << 16) | ((isKeyDown ? 0x0a : 0x0b) << 8)
        guard let event = NSEvent.otherEvent(
            with: .systemDefined,
            location: .zero,
            modifierFlags: flags,
            timestamp: 0,
            windowNumber: 0,
            context: nil,
            subtype: 8,
            data1: data1,
            data2: -1
        ), let cgEvent = event.cgEvent else {
            return false
        }
        cgEvent.post(tap: .cghidEventTap)
        return true
    }
}

public final class MediaPlaybackController {
    private let detector: any AudioOutputDetecting
    private let sender: any MediaCommandSending

    public private(set) var didPauseMedia: Bool = false

    public init(
        detector: any AudioOutputDetecting = CoreAudioOutputDetector(),
        sender: any MediaCommandSending = SystemMediaCommandSender()
    ) {
        self.detector = detector
        self.sender = sender
    }

    public func pauseIfPlaying() {
        guard !didPauseMedia else { return }
        guard detector.isOtherProcessOutputtingAudio() else { return }
        if sender.sendPause() {
            didPauseMedia = true
        }
    }

    public func resumeIfPaused() {
        guard didPauseMedia else { return }
        didPauseMedia = false
        _ = sender.sendPlay()
    }
}
