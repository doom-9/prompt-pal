import CoreAudio
import Darwin
import Foundation

public protocol AudioOutputDetecting: Sendable {
    func runningOutputPIDs() -> Set<pid_t>
}

@MainActor
public protocol MediaCommandSending {
    func sendPause(completion: @escaping @MainActor (Bool) -> Void)
    func sendPlay()
}

public struct CoreAudioOutputDetector: AudioOutputDetecting {
    public init() {}

    static func otherRunningProcessPIDs(
        entries: [(isRunningOutput: Bool, pid: pid_t?)],
        currentPID: pid_t
    ) -> Set<pid_t> {
        var pids: Set<pid_t> = []
        for entry in entries {
            guard entry.isRunningOutput, let pid = entry.pid, pid != currentPID else {
                continue
            }
            pids.insert(pid)
        }
        return pids
    }

    public func runningOutputPIDs() -> Set<pid_t> {
        guard #available(macOS 14.2, *) else {
            return []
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
            return []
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
            return []
        }

        let actualCount = Int(dataSize) / MemoryLayout<AudioObjectID>.size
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

        var entries: [(isRunningOutput: Bool, pid: pid_t?)] = []
        entries.reserveCapacity(actualCount)

        for objectID in processIDs.prefix(actualCount) {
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
            entries.append((isRunningOutput: true, pid: pidStatus == noErr ? pid : nil))
        }

        return Self.otherRunningProcessPIDs(entries: entries, currentPID: currentPID)
    }
}

@MainActor
public final class SystemMediaCommandSender: MediaCommandSending {
    private typealias MRMediaRemoteSendCommandToAppFunc = @convention(c) (
        UInt32,
        CFDictionary?,
        UnsafeRawPointer?,
        CFString?,
        UInt32,
        DispatchQueue?,
        @escaping @convention(block) (UInt32, CFArray?) -> Void
    ) -> DarwinBoolean

    private static let kMRPlay: UInt32 = 0
    private static let kMRPause: UInt32 = 1
    private static let kMRSendCommandErrorNone: UInt32 = 0
    private static let kMRCommandHandlerStatusSuccess: UInt32 = 0

    nonisolated(unsafe) private let mediaRemoteHandle: UnsafeMutableRawPointer?
    private let sendCommandToAppFn: MRMediaRemoteSendCommandToAppFunc?

    public init() {
        let handle = dlopen("/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote", RTLD_LAZY)
        self.mediaRemoteHandle = handle
        if let handle, let sym = dlsym(handle, "MRMediaRemoteSendCommandToApp") {
            self.sendCommandToAppFn = unsafeBitCast(sym, to: MRMediaRemoteSendCommandToAppFunc.self)
        } else {
            self.sendCommandToAppFn = nil
        }
    }

    deinit {
        if let mediaRemoteHandle {
            dlclose(mediaRemoteHandle)
        }
    }

    static func isPauseCommandSucceeded(sendError: UInt32, statuses: [UInt32]) -> Bool {
        guard sendError == kMRSendCommandErrorNone else {
            return false
        }
        return statuses.isEmpty || statuses.contains(kMRCommandHandlerStatusSuccess)
    }

    public func sendPause(completion: @escaping @MainActor (Bool) -> Void) {
        guard let sendCommandToAppFn else {
            completion(false)
            return
        }

        let dispatched = sendCommandToAppFn(
            Self.kMRPause,
            nil,
            nil,
            nil,
            0,
            DispatchQueue.global(qos: .userInitiated)
        ) { sendError, rawStatuses in
            let statuses = (rawStatuses as? [NSNumber])?.map(\.uint32Value) ?? []
            let succeeded = Self.isPauseCommandSucceeded(sendError: sendError, statuses: statuses)
            Task { @MainActor in
                completion(succeeded)
            }
        }.boolValue

        if !dispatched {
            completion(false)
        }
    }

    public func sendPlay() {
        guard let sendCommandToAppFn else { return }
        _ = sendCommandToAppFn(
            Self.kMRPlay,
            nil,
            nil,
            nil,
            0,
            DispatchQueue.global(qos: .userInitiated)
        ) { _, _ in }
    }
}

@MainActor
public final class MediaPlaybackController {
    private enum SessionState {
        case idle
        case pausing(sessionID: UUID, pendingResume: Bool)
        case paused(sessionID: UUID)
    }

    private let detector: any AudioOutputDetecting
    private let sender: any MediaCommandSending

    private var state: SessionState = .idle

    public var didPauseMedia: Bool {
        if case .paused = state {
            return true
        }
        return false
    }

    public init(
        detector: any AudioOutputDetecting = CoreAudioOutputDetector(),
        sender: any MediaCommandSending = SystemMediaCommandSender()
    ) {
        self.detector = detector
        self.sender = sender
    }

    public func pauseIfPlaying() {
        switch state {
        case .idle:
            break
        case .pausing(let existingID, pendingResume: true):
            state = .pausing(sessionID: existingID, pendingResume: false)
            return
        case .pausing(_, pendingResume: false), .paused:
            return
        }

        let runningPIDs = detector.runningOutputPIDs()
        guard !runningPIDs.isEmpty else { return }

        let sessionID = UUID()
        state = .pausing(sessionID: sessionID, pendingResume: false)

        sender.sendPause { [weak self] succeeded in
            guard let self else { return }
            guard case .pausing(let activeID, let pendingResume) = self.state,
                  activeID == sessionID else {
                return
            }
            if !succeeded {
                self.state = .idle
            } else if pendingResume {
                self.state = .idle
                self.sender.sendPlay()
            } else {
                self.state = .paused(sessionID: sessionID)
            }
        }
    }

    public func resumeIfPaused() {
        switch state {
        case .idle:
            return
        case .pausing(let sessionID, _):
            state = .pausing(sessionID: sessionID, pendingResume: true)
        case .paused:
            state = .idle
            sender.sendPlay()
        }
    }
}
