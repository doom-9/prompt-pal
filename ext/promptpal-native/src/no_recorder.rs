//! Stands in for the recorder where PromptPal does not run, so that types
//! and the UI can be checked there.

use promptpal_core::voice::{Input, Ticket};
use tokio::sync::mpsc::UnboundedSender;

pub struct Recorder(UnboundedSender<Input>);

impl Recorder {
    pub fn new(reports: UnboundedSender<Input>) -> Self {
        Self(reports)
    }

    pub fn start(&self, ticket: Ticket) {
        let message = "这个系统上还不能录音".to_owned();
        let _ = self.0.send(Input::RecordingFailed(ticket, message));
    }

    pub fn stop(&self, _ticket: Ticket) {}

    pub fn discard(&self) {}

    pub fn level(&self) -> Level {
        Level
    }
}

pub struct Level;

impl Level {
    pub fn get(&self) -> f32 {
        0.0
    }
}
