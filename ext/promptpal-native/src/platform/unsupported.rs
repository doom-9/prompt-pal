//! Systems PromptPal does not run on yet: nothing is allowed.

use std::path::Path;

use promptpal_core::config::LegacySettings;
use promptpal_core::voice::{Input, Microphone};
use tokio::sync::mpsc::UnboundedSender;

use crate::ScreenPoint;

pub fn listen_for_keys(_inputs: UnboundedSender<Input>) -> bool {
    false
}

pub fn listening_allowed() -> bool {
    false
}

pub fn request_listening() {}

pub fn pasting_allowed() -> bool {
    false
}

pub fn request_pasting() {}

pub fn paste(_text: &str, _restore: bool) -> bool {
    false
}

pub fn restore_clipboard() {}

pub fn microphone() -> Microphone {
    Microphone::Denied
}

pub fn request_microphone() {}

pub fn ask_for_microphone(answer: impl Fn(Microphone) + Send + 'static) {
    answer(Microphone::Denied);
}

pub fn pause_media(reply: impl Fn(bool) + Send + 'static) {
    reply(false);
}

pub fn resume_media() {}

pub fn screen_allowed() -> bool {
    false
}

pub fn request_screen() {}

pub fn read_screen(_reply: impl Fn(Vec<String>) + Send + Sync + 'static) {}

pub fn legacy_settings() -> LegacySettings {
    LegacySettings::default()
}

pub fn pointer() -> ScreenPoint {
    ScreenPoint::default()
}

/// Not a development build.
pub fn is_released_app() -> bool {
    !cfg!(debug_assertions)
}

pub fn reveal(_file: &Path) {}
