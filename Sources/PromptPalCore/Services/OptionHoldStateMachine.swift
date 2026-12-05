import Foundation

/// Pure state machine that disambiguates holding bare `Option` (push-to-talk)
/// from `Option + Space` (PromptPal picker) and any other `Option + <key>` shortcut.
public struct OptionHoldStateMachine: Sendable {
    public enum State: Equatable, Sendable {
        case idle
        case pending
        case recording
        case suppressed
    }

    public enum Action: Equatable, Sendable {
        case none
        case scheduleHoldTimer
        case cancelHoldTimer
        case startRecording
        case stopRecordingAndTranscribe
        case cancelRecording
    }

    public private(set) var state: State = .idle

    public init() {}

    /// Called when modifier flags change.
    /// - Parameters:
    ///   - optionDown: Whether either Option key is currently pressed.
    ///   - otherModifiersDown: Whether Command, Control, Shift, or Fn/SecondaryFn is currently pressed.
    public mutating func handleFlagsChanged(optionDown: Bool, otherModifiersDown: Bool) -> Action {
        switch state {
        case .idle:
            if optionDown && !otherModifiersDown {
                state = .pending
                return .scheduleHoldTimer
            } else if optionDown && otherModifiersDown {
                state = .suppressed
                return .none
            }
            return .none

        case .pending:
            if !optionDown {
                state = .idle
                return .cancelHoldTimer
            }
            if otherModifiersDown {
                state = .suppressed
                return .cancelHoldTimer
            }
            return .none

        case .recording:
            if !optionDown {
                state = .idle
                return .stopRecordingAndTranscribe
            }
            if otherModifiersDown {
                state = .suppressed
                return .cancelRecording
            }
            return .none

        case .suppressed:
            if !optionDown {
                state = .idle
            }
            return .none
        }
    }

    /// Called when any non-modifier key is pressed while monitoring.
    public mutating func handleOtherKeyDown() -> Action {
        switch state {
        case .idle, .suppressed:
            return .none
        case .pending:
            state = .suppressed
            return .cancelHoldTimer
        case .recording:
            state = .suppressed
            return .cancelRecording
        }
    }

    /// Called by `HotKeyManager` when the global shortcut (e.g. Option+Space) fires.
    /// Acts as a safeguard even if the OS hotkey handler swallows the keyDown event.
    public mutating func handleExternalHotKeyTriggered() -> Action {
        handleOtherKeyDown()
    }

    /// Called when the hold delay timer fires.
    public mutating func handleHoldTimerFired() -> Action {
        guard state == .pending else { return .none }
        state = .recording
        return .startRecording
    }

    /// Resets the state machine (e.g. when voice input is disabled or monitor stops).
    public mutating func reset() -> Action {
        let previous = state
        state = .idle
        switch previous {
        case .pending:
            return .cancelHoldTimer
        case .recording:
            return .cancelRecording
        case .idle, .suppressed:
            return .none
        }
    }
}
