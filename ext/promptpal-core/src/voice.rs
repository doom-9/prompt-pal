//! Voice input from the Option key to the pasted text, as a state machine:
//! [`Voice::handle`] takes what happened and returns what to do next. The
//! caller does it and reports back.

use std::time::Duration;

use crate::config::VoiceConfig;
use crate::hold::{Action, HoldDetector};
use crate::media::{MediaSession, PauseId};

const MIN_HOLD: Duration = Duration::from_millis(50);
const MESSAGE_TIME: Duration = Duration::from_millis(2600);

/// One hold of Option or one recording. Reports on an earlier one are
/// ignored, so whatever comes late does no harm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ticket(u64);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Microphone {
    #[default]
    NotAsked,
    Allowed,
    Denied,
}

/// What the user sees.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Recording,
    Transcribing,
    /// The text waits on the clipboard: pasting is not allowed.
    Copied,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Modifiers {
        option: bool,
        others: bool,
    },
    /// Any other key, or one of the app's own global shortcuts.
    OtherKey,
    HoldElapsed(Ticket),
    MicrophoneAnswered(Microphone),
    RecordingFailed(Ticket, String),
    /// The recording as a WAV file; `None` when it was too short.
    Recorded(Ticket, Option<Vec<u8>>),
    /// The text, or a message for the user.
    Transcribed(Ticket, Result<String, String>),
    /// `false`: the text was only copied.
    Pasted(Ticket, bool),
    PauseReplied(PauseId, bool),
    MessageExpired(Ticket),
    /// The settings changed.
    Configured(VoiceConfig),
    /// The app quits or the keys can no longer be heard.
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Report `HoldElapsed` after the time.
    StartHoldTimer(Ticket, Duration),
    /// Report `MicrophoneAnswered`.
    AskForMicrophone,
    /// Report `RecordingFailed` if it does.
    StartRecording(Ticket),
    /// Report `Recorded`, or `RecordingFailed`.
    StopRecording(Ticket),
    DiscardRecording,
    /// Report `PauseReplied`: whether something played and now does not.
    PauseMedia(PauseId),
    ResumeMedia,
    /// Report `Transcribed`.
    Transcribe(Ticket, Vec<u8>),
    CancelTranscription,
    /// Report `Pasted`.
    Paste {
        ticket: Ticket,
        text: String,
        restore_clipboard: bool,
    },
    /// Give the text to the app's own window.
    Deliver(String),
    /// Report `MessageExpired` after the time.
    StartMessageTimer(Ticket, Duration),
}

#[derive(Debug, Default)]
pub struct Voice {
    /// Kept up to date by the caller.
    pub microphone: Microphone,
    /// The app's own window takes the text of recordings that start now.
    pub deliver_here: bool,
    config: VoiceConfig,
    hold: HoldDetector,
    media: MediaSession,
    phase: Phase,
    tickets: u64,
    held: Ticket,
    /// The recording `phase` is about.
    current: Ticket,
    delivers_here: bool,
}

impl Voice {
    pub fn new(config: VoiceConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    pub fn config(&self) -> &VoiceConfig {
        &self.config
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    /// Whether the app's own window gets this recording's text, and so shows
    /// `phase` itself.
    pub fn delivers_here(&self) -> bool {
        self.delivers_here
    }

    #[must_use]
    pub fn handle(&mut self, input: Input) -> Vec<Effect> {
        match input {
            Input::Modifiers { option, others } => {
                let action = self.hold.modifiers_changed(option, others);
                self.act(action)
            }
            Input::OtherKey => {
                let action = self.hold.other_key_down();
                self.act(action)
            }
            Input::HoldElapsed(ticket) if ticket == self.held => {
                let action = self.hold.hold_timer_fired();
                self.act(action)
            }
            Input::MicrophoneAnswered(microphone) => {
                self.microphone = microphone;
                if microphone == Microphone::Denied {
                    self.refuse_microphone()
                } else {
                    vec![]
                }
            }
            Input::RecordingFailed(ticket, message)
                if ticket == self.current
                    && matches!(self.phase, Phase::Recording | Phase::Transcribing) =>
            {
                let mut effects = self.resume_media();
                effects.push(self.fail(message));
                effects
            }
            Input::Recorded(ticket, wav) if self.awaits(ticket) => match wav {
                Some(wav) => vec![Effect::Transcribe(ticket, wav)],
                None => {
                    self.phase = Phase::Idle;
                    vec![]
                }
            },
            Input::Transcribed(ticket, result) if self.awaits(ticket) => {
                let text = match result {
                    Ok(text) => text,
                    Err(message) => return vec![self.fail(message)],
                };
                self.phase = Phase::Idle;
                if self.delivers_here {
                    return vec![Effect::Deliver(text)];
                }
                let restore_clipboard = self.config.restore_clipboard;
                vec![Effect::Paste {
                    ticket,
                    text,
                    restore_clipboard,
                }]
            }
            Input::Pasted(ticket, false) if ticket == self.current && self.phase == Phase::Idle => {
                self.phase = Phase::Copied;
                vec![Effect::StartMessageTimer(ticket, MESSAGE_TIME)]
            }
            Input::PauseReplied(id, succeeded) => {
                if self.media.pause_replied(id, succeeded) {
                    vec![Effect::ResumeMedia]
                } else {
                    vec![]
                }
            }
            Input::MessageExpired(ticket) => {
                if ticket == self.current && matches!(self.phase, Phase::Copied | Phase::Failed(_))
                {
                    self.phase = Phase::Idle;
                }
                vec![]
            }
            Input::Configured(config) => {
                self.config = config;
                if self.config.enabled {
                    vec![]
                } else {
                    self.stop()
                }
            }
            Input::Stopped => self.stop(),
            // Late reports.
            Input::HoldElapsed(_)
            | Input::RecordingFailed(..)
            | Input::Recorded(..)
            | Input::Transcribed(..)
            | Input::Pasted(..) => vec![],
        }
    }

    fn act(&mut self, action: Action) -> Vec<Effect> {
        match action {
            // A cancelled timer needs nothing: its ticket or the hold's
            // state makes it void.
            Action::None | Action::CancelHoldTimer => vec![],
            Action::ScheduleHoldTimer => {
                self.held = self.next_ticket();
                let delay = Duration::from_millis(self.config.hold_delay_ms.into());
                vec![Effect::StartHoldTimer(self.held, delay.max(MIN_HOLD))]
            }
            Action::StartRecording => self.start_recording(),
            Action::StopRecordingAndTranscribe => self.finish_recording(),
            Action::CancelRecording => self.cancel_recording(),
        }
    }

    fn start_recording(&mut self) -> Vec<Effect> {
        if !self.config.enabled {
            return vec![];
        }
        match self.microphone {
            Microphone::Allowed => {}
            Microphone::NotAsked => return vec![Effect::AskForMicrophone],
            Microphone::Denied => return self.refuse_microphone(),
        }
        let mut effects = self.drop_transcription();
        self.begin(Phase::Recording);
        if self.config.pause_media_during_recording {
            // Whether anything plays is found out when pausing it.
            effects.extend(self.media.pause(|| true).map(Effect::PauseMedia));
        }
        effects.push(Effect::StartRecording(self.current));
        effects
    }

    fn finish_recording(&mut self) -> Vec<Effect> {
        if self.phase != Phase::Recording {
            return vec![];
        }
        self.phase = Phase::Transcribing;
        let mut effects = vec![Effect::StopRecording(self.current)];
        effects.extend(self.resume_media());
        effects
    }

    fn cancel_recording(&mut self) -> Vec<Effect> {
        if self.phase != Phase::Recording {
            return vec![];
        }
        self.phase = Phase::Idle;
        let mut effects = vec![Effect::DiscardRecording];
        effects.extend(self.resume_media());
        effects
    }

    fn stop(&mut self) -> Vec<Effect> {
        let action = self.hold.reset();
        let mut effects = self.act(action);
        effects.extend(self.drop_transcription());
        self.phase = Phase::Idle;
        effects
    }

    fn drop_transcription(&mut self) -> Vec<Effect> {
        if self.phase != Phase::Transcribing {
            return vec![];
        }
        self.phase = Phase::Idle;
        vec![Effect::CancelTranscription]
    }

    fn resume_media(&mut self) -> Vec<Effect> {
        if self.media.resume() {
            vec![Effect::ResumeMedia]
        } else {
            vec![]
        }
    }

    fn refuse_microphone(&mut self) -> Vec<Effect> {
        let mut effects = self.drop_transcription();
        self.begin(Phase::Idle);
        effects.push(self.fail(
            "未获得麦克风权限，请在「系统设置 → 隐私与安全性 → 麦克风」中允许 PromptPal".to_owned(),
        ));
        effects
    }

    fn begin(&mut self, phase: Phase) {
        self.current = self.next_ticket();
        self.delivers_here = self.deliver_here;
        self.phase = phase;
    }

    fn fail(&mut self, message: String) -> Effect {
        self.phase = Phase::Failed(message);
        Effect::StartMessageTimer(self.current, MESSAGE_TIME)
    }

    fn awaits(&self, ticket: Ticket) -> bool {
        ticket == self.current && self.phase == Phase::Transcribing
    }

    fn next_ticket(&mut self) -> Ticket {
        self.tickets += 1;
        Ticket(self.tickets)
    }
}
