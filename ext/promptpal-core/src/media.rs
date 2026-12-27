//! Pauses what plays while the user records, and resumes only what it paused.

use std::collections::BTreeSet;

/// One pause command, to match its reply with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PauseId(u64);

#[derive(Debug, Clone, Copy, Default)]
enum State {
    #[default]
    Idle,
    Pausing {
        id: PauseId,
        /// Recording ended before the reply came.
        resume: bool,
    },
    Paused,
}

/// Every method that returns `true` asks the caller to send Play.
#[derive(Debug, Default)]
pub struct MediaSession {
    state: State,
    last_id: u64,
}

impl MediaSession {
    pub fn did_pause(&self) -> bool {
        matches!(self.state, State::Paused)
    }

    /// Recording starts. `Some`: send Pause, then report to
    /// [`Self::pause_replied`]. `is_playing` is only asked when it matters.
    pub fn pause(&mut self, is_playing: impl FnOnce() -> bool) -> Option<PauseId> {
        match &mut self.state {
            State::Pausing { resume, .. } => {
                *resume = false;
                None
            }
            State::Paused => None,
            State::Idle => {
                if !is_playing() {
                    return None;
                }
                self.last_id += 1;
                let id = PauseId(self.last_id);
                self.state = State::Pausing { id, resume: false };
                Some(id)
            }
        }
    }

    /// The player answered. Replies to an earlier pause are ignored.
    #[must_use]
    pub fn pause_replied(&mut self, replied: PauseId, succeeded: bool) -> bool {
        let State::Pausing { id, resume } = self.state else {
            return false;
        };
        if id != replied {
            return false;
        }
        self.state = if succeeded && !resume {
            State::Paused
        } else {
            State::Idle
        };
        succeeded && resume
    }

    /// Recording ended.
    #[must_use]
    pub fn resume(&mut self) -> bool {
        match &mut self.state {
            State::Idle => false,
            State::Pausing { resume, .. } => {
                *resume = true;
                false
            }
            State::Paused => {
                self.state = State::Idle;
                true
            }
        }
    }
}

/// An audio process as the system lists it.
#[derive(Debug, Clone, Copy)]
pub struct AudioProcess {
    pub is_running_output: bool,
    pub pid: Option<i32>,
}

/// The processes that play sound, `own_pid` left out.
pub fn other_playing_pids(processes: &[AudioProcess], own_pid: i32) -> BTreeSet<i32> {
    processes
        .iter()
        .filter(|process| process.is_running_output)
        .filter_map(|process| process.pid)
        .filter(|&pid| pid != own_pid)
        .collect()
}

/// Whether macOS's reply to a pause command means that something paused.
pub fn pause_succeeded(send_error: u32, statuses: &[u32]) -> bool {
    send_error == 0 && (statuses.is_empty() || statuses.contains(&0))
}
