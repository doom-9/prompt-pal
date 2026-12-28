//! Voice input from the Option key to the pasted text, as a state machine:
//! [`Voice::handle`] takes what happened and returns what to do next. The
//! caller does it and reports back.

use std::time::Duration;

use crate::config::{Polish, VoiceConfig};
use crate::hold::{Action, HoldDetector};
use crate::media::{MediaSession, PauseId};
use crate::polish;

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
    Polishing,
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
    /// The polished text, or a message for the user.
    Polished(Ticket, Result<String, String>),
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
    /// Find out what the window in front says, for this recording's
    /// `Transcribe` and `Polish`.
    ReadScreen,
    /// Let the model that polishes get ready for this recording's `Polish`,
    /// after `ReadScreen`.
    PreparePolish,
    /// Report `Recorded`, or `RecordingFailed`.
    StopRecording(Ticket),
    DiscardRecording,
    /// Report `PauseReplied`: whether something played and now does not.
    PauseMedia(PauseId),
    ResumeMedia,
    /// Report `Transcribed`.
    Transcribe(Ticket, Vec<u8>),
    /// Report `Polished`.
    Polish(Ticket, String),
    /// Forget the running `Transcribe` or `Polish`.
    CancelRequest,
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
    /// What `Polishing` is about.
    spoken: String,
    /// What the user said before this recording and has not got yet.
    carried: String,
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
                match self.finish_carried() {
                    Some(carried) => effects.extend(carried),
                    None => effects.push(self.fail(message)),
                }
                effects
            }
            Input::Recorded(ticket, wav) if self.awaits(ticket) => match wav {
                Some(wav) => vec![Effect::Transcribe(ticket, wav)],
                None => {
                    self.phase = Phase::Idle;
                    self.finish_carried().unwrap_or_default()
                }
            },
            Input::Transcribed(ticket, result) if self.awaits(ticket) => match result {
                Ok(text) => {
                    let text = join(std::mem::take(&mut self.carried), &text);
                    self.finish(text)
                }
                Err(message) => match self.finish_carried() {
                    Some(effects) => effects,
                    None => vec![self.fail(message)],
                },
            },
            Input::Polished(ticket, result)
                if ticket == self.current && self.phase == Phase::Polishing =>
            {
                let spoken = std::mem::take(&mut self.spoken);
                self.phase = Phase::Idle;
                match result {
                    Ok(text) => vec![self.paste(text)],
                    Err(message) => vec![
                        self.paste(spoken),
                        self.fail(format!("未润色，已输入原文：{message}")),
                    ],
                }
            }
            Input::Pasted(ticket, false)
                if ticket == self.current
                    && matches!(self.phase, Phase::Idle | Phase::Failed(_)) =>
            {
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
            | Input::Polished(..)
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
        if self.phase == Phase::Polishing {
            self.carried = std::mem::take(&mut self.spoken);
        }
        let mut effects = self.drop_request();
        self.begin(Phase::Recording);
        if self.config.pause_media_during_recording {
            // Whether anything plays is found out when pausing it.
            effects.extend(self.media.pause(|| true).map(Effect::PauseMedia));
        }
        effects.push(Effect::StartRecording(self.current));
        if self.config.read_screen {
            effects.push(Effect::ReadScreen);
        }
        if self.config.polish != Polish::Off && !self.delivers_here {
            effects.push(Effect::PreparePolish);
        }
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
        effects.extend(self.finish_carried().unwrap_or_default());
        effects
    }

    /// The words are known: polishes them or hands them over.
    fn finish(&mut self, text: String) -> Vec<Effect> {
        if self.delivers_here {
            self.phase = Phase::Idle;
            return vec![Effect::Deliver(text)];
        }
        if !polish::is_worth(&text, self.config.polish) {
            self.phase = Phase::Idle;
            return vec![self.paste(text)];
        }
        self.phase = Phase::Polishing;
        self.spoken.clone_from(&text);
        vec![Effect::Polish(self.current, text)]
    }

    /// The recording gave no words, but there are some from before it.
    fn finish_carried(&mut self) -> Option<Vec<Effect>> {
        let carried = std::mem::take(&mut self.carried);
        (!carried.is_empty()).then(|| self.finish(carried))
    }

    fn paste(&self, text: String) -> Effect {
        Effect::Paste {
            ticket: self.current,
            text,
            restore_clipboard: self.config.restore_clipboard,
        }
    }

    fn stop(&mut self) -> Vec<Effect> {
        self.carried.clear();
        let action = self.hold.reset();
        let mut effects = self.act(action);
        effects.extend(self.drop_request());
        self.phase = Phase::Idle;
        effects
    }

    fn drop_request(&mut self) -> Vec<Effect> {
        if !matches!(self.phase, Phase::Transcribing | Phase::Polishing) {
            return vec![];
        }
        self.phase = Phase::Idle;
        vec![Effect::CancelRequest]
    }

    fn resume_media(&mut self) -> Vec<Effect> {
        if self.media.resume() {
            vec![Effect::ResumeMedia]
        } else {
            vec![]
        }
    }

    fn refuse_microphone(&mut self) -> Vec<Effect> {
        let mut effects = self.drop_request();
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

/// Two texts spoken one after the other.
fn join(mut first: String, second: &str) -> String {
    // Chinese has no spaces between sentences.
    if first.ends_with(|c: char| c.is_ascii()) {
        first.push(' ');
    }
    first + second
}
