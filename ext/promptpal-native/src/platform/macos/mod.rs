mod clipboard;
mod keys;
mod media;
mod permissions;

use objc2::AnyThread;
use objc2_core_graphics::CGEvent;
use objc2_foundation::{NSBundle, NSString, NSUserDefaults};
use promptpal_core::config::LegacySettings;

use crate::ScreenPoint;

pub use clipboard::{paste, restore_clipboard};
pub use keys::listen_for_keys;
pub use media::{pause_media, resume_media};
pub use permissions::{
    ask_for_microphone, listening_allowed, microphone, pasting_allowed, request_listening,
    request_microphone, request_pasting,
};

/// What the Swift app left in its `UserDefaults`.
pub fn legacy_settings() -> LegacySettings {
    const SWIFT_APP: &str = "com.promptpal.app";

    let own_id = NSBundle::mainBundle().bundleIdentifier();
    // An app may not open its own defaults by name.
    let defaults = if own_id.is_some_and(|id| id.to_string() == SWIFT_APP) {
        Some(NSUserDefaults::standardUserDefaults())
    } else {
        let name = NSString::from_str(SWIFT_APP);
        NSUserDefaults::initWithSuiteName(NSUserDefaults::alloc(), Some(&name))
    };
    let read = |key: &str| {
        let data = defaults.as_ref()?.dataForKey(&NSString::from_str(key))?;
        Some(data.to_vec())
    };
    LegacySettings {
        hotkey: read("PromptPal.GlobalHotKey"),
        quick_ask: read("PromptPal.QuickAskConfig"),
        voice: read("PromptPal.VoiceInputConfig"),
    }
}

pub fn pointer() -> ScreenPoint {
    let now = CGEvent::new(None);
    let point = CGEvent::location(now.as_deref());
    ScreenPoint {
        x: point.x,
        y: point.y,
    }
}
