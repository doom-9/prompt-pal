//! Tells holding Option alone (push to talk) from Option used in a shortcut.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    /// Option is down; the hold delay runs.
    Pending,
    Recording,
    /// Option belongs to a shortcut until it is released.
    Suppressed,
}

/// What the caller does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Action {
    None,
    ScheduleHoldTimer,
    CancelHoldTimer,
    StartRecording,
    StopRecordingAndTranscribe,
    CancelRecording,
}

#[derive(Debug, Default)]
pub struct HoldDetector {
    state: State,
}

impl HoldDetector {
    pub fn state(&self) -> State {
        self.state
    }

    /// The modifier keys changed. `other_modifiers`: Command, Control, Shift
    /// or Fn is down.
    pub fn modifiers_changed(&mut self, option: bool, other_modifiers: bool) -> Action {
        let (state, action) = match (self.state, option, other_modifiers) {
            (State::Idle, true, false) => (State::Pending, Action::ScheduleHoldTimer),
            (State::Idle, true, true) => (State::Suppressed, Action::None),
            (State::Pending, false, _) => (State::Idle, Action::CancelHoldTimer),
            (State::Pending, true, true) => (State::Suppressed, Action::CancelHoldTimer),
            (State::Recording, false, _) => (State::Idle, Action::StopRecordingAndTranscribe),
            (State::Recording, true, true) => (State::Suppressed, Action::CancelRecording),
            (State::Suppressed, false, _) => (State::Idle, Action::None),
            (state, _, _) => (state, Action::None),
        };
        self.state = state;
        action
    }

    /// Another key went down, or one of the app's own global shortcuts fired
    /// (the system may keep that key from the monitor).
    pub fn other_key_down(&mut self) -> Action {
        self.leave_for(State::Suppressed)
    }

    /// The hold delay passed.
    pub fn hold_timer_fired(&mut self) -> Action {
        if self.state != State::Pending {
            return Action::None;
        }
        self.state = State::Recording;
        Action::StartRecording
    }

    /// Voice input was turned off or the monitor stopped.
    pub fn reset(&mut self) -> Action {
        let action = self.leave_for(State::Idle);
        self.state = State::Idle;
        action
    }

    fn leave_for(&mut self, next: State) -> Action {
        let action = match self.state {
            State::Idle | State::Suppressed => return Action::None,
            State::Pending => Action::CancelHoldTimer,
            State::Recording => Action::CancelRecording,
        };
        self.state = next;
        action
    }
}
