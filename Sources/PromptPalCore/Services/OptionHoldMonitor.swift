import AppKit
import ApplicationServices
import Carbon.HIToolbox
import Foundation

/// Monitors global keyboard events via a listen-only `CGEventTap` to detect
/// holding bare `Option` for push-to-talk without interfering with `Option + Space`
/// or any other `Option + <key>` shortcut.
@MainActor
public final class OptionHoldMonitor {
    public var holdDelayMs: Int
    public var onStartRecording: (@MainActor () -> Void)?
    public var onStopRecording: (@MainActor () -> Void)?
    public var onCancelRecording: (@MainActor () -> Void)?

    private var stateMachine = OptionHoldStateMachine()
    private var holdTimer: Timer?
    private var eventTap: CFMachPort?
    private var runLoopSource: CFRunLoopSource?
    private var isMonitoring = false

    public var isRunning: Bool { isMonitoring && eventTap != nil }

    public init(holdDelayMs: Int = 250) {
        self.holdDelayMs = holdDelayMs
    }

    deinit {
        // Event tap cleanup is performed in stop() on MainActor before teardown.
    }

    public static func isAccessibilityTrusted(prompt: Bool = false) -> Bool {
        if prompt {
            let options = ["AXTrustedCheckOptionPrompt": true] as CFDictionary
            return AXIsProcessTrustedWithOptions(options)
        }
        return AXIsProcessTrusted()
    }

    /// Starts the global listen-only event tap. Returns `true` if the tap was created.
    @discardableResult
    public func start() -> Bool {
        if isRunning { return true }

        let mask: CGEventMask =
            (1 << CGEventType.flagsChanged.rawValue) |
            (1 << CGEventType.keyDown.rawValue)

        let userInfo = Unmanaged.passUnretained(self).toOpaque()
        // Use `.defaultTap` (returning the event unmodified) so Accessibility permission
        // alone is sufficient without requiring a separate Input Monitoring TCC entry.
        guard let tap = CGEvent.tapCreate(
            tap: .cgSessionEventTap,
            place: .headInsertEventTap,
            options: .defaultTap,
            eventsOfInterest: mask,
            callback: { _, type, event, userInfo -> Unmanaged<CGEvent>? in
                guard let userInfo else { return Unmanaged.passUnretained(event) }
                let monitor = Unmanaged<OptionHoldMonitor>.fromOpaque(userInfo).takeUnretainedValue()

                if type == .tapDisabledByTimeout || type == .tapDisabledByUserInput {
                    Task { @MainActor in
                        monitor.reenableTapIfNeeded()
                    }
                    return Unmanaged.passUnretained(event)
                }

                if type == .flagsChanged {
                    let flags = event.flags
                    let optionDown = flags.contains(.maskAlternate)
                    let otherModsDown =
                        flags.contains(.maskCommand) ||
                        flags.contains(.maskControl) ||
                        flags.contains(.maskShift)
                    Task { @MainActor in
                        monitor.processFlagsChanged(optionDown: optionDown, otherModifiersDown: otherModsDown)
                    }
                } else if type == .keyDown {
                    Task { @MainActor in
                        monitor.processOtherKeyDown()
                    }
                }

                return Unmanaged.passUnretained(event)
            },
            userInfo: userInfo
        ) else {
            isMonitoring = false
            return false
        }

        let source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, tap, 0)
        CFRunLoopAddSource(CFRunLoopGetMain(), source, .commonModes)
        CGEvent.tapEnable(tap: tap, enable: true)

        eventTap = tap
        runLoopSource = source
        isMonitoring = true
        return true
    }

    public func stop() {
        cancelHoldTimer()
        let action = stateMachine.reset()
        execute(action)

        if let tap = eventTap {
            CGEvent.tapEnable(tap: tap, enable: false)
        }
        if let source = runLoopSource {
            CFRunLoopRemoveSource(CFRunLoopGetMain(), source, .commonModes)
        }
        eventTap = nil
        runLoopSource = nil
        isMonitoring = false
    }

    /// Called by `HotKeyManager` when the configured global hotkey (e.g. Option+Space) fires.
    public func notifyHotKeyTriggered() {
        let action = stateMachine.handleExternalHotKeyTriggered()
        execute(action)
    }

    private func reenableTapIfNeeded() {
        if let tap = eventTap, isMonitoring {
            CGEvent.tapEnable(tap: tap, enable: true)
        }
    }

    private func processFlagsChanged(optionDown: Bool, otherModifiersDown: Bool) {
        let action = stateMachine.handleFlagsChanged(
            optionDown: optionDown,
            otherModifiersDown: otherModifiersDown
        )
        execute(action)
    }

    private func processOtherKeyDown() {
        let action = stateMachine.handleOtherKeyDown()
        execute(action)
    }

    private func execute(_ action: OptionHoldStateMachine.Action) {
        switch action {
        case .none:
            break
        case .scheduleHoldTimer:
            scheduleHoldTimer()
        case .cancelHoldTimer:
            cancelHoldTimer()
        case .startRecording:
            onStartRecording?()
        case .stopRecordingAndTranscribe:
            onStopRecording?()
        case .cancelRecording:
            onCancelRecording?()
        }
    }

    private func scheduleHoldTimer() {
        cancelHoldTimer()
        let delaySeconds = max(0.05, Double(holdDelayMs) / 1000.0)
        let timer = Timer(timeInterval: delaySeconds, repeats: false) { [weak self] _ in
            Task { @MainActor [weak self] in
                guard let self else { return }
                self.holdTimer = nil
                let action = self.stateMachine.handleHoldTimerFired()
                self.execute(action)
            }
        }
        RunLoop.main.add(timer, forMode: .common)
        holdTimer = timer
    }

    private func cancelHoldTimer() {
        holdTimer?.invalidate()
        holdTimer = nil
    }
}
