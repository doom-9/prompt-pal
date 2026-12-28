mod clipboard;
mod keys;
mod media;
mod permissions;
mod screen;

use std::path::Path;

use objc2::AnyThread;
use objc2_app_kit::NSWorkspace;
use objc2_core_graphics::CGEvent;
use objc2_foundation::{NSArray, NSBundle, NSString, NSURL, NSUserDefaults};
use promptpal_core::config::LegacySettings;

use crate::ScreenPoint;

pub use clipboard::{paste, restore_clipboard};
pub use keys::listen_for_keys;
pub use media::{pause_media, resume_media};
pub use permissions::{
    ask_for_microphone, listening_allowed, microphone, pasting_allowed, request_listening,
    request_microphone, request_pasting, request_screen, screen_allowed,
};
pub use screen::read_screen;

/// The released app, which was the Swift app before.
const RELEASED_APP: &str = "com.promptpal.app";

/// Not a development build, which has an id of its own.
pub fn is_released_app() -> bool {
    let own_id = NSBundle::mainBundle().bundleIdentifier();
    own_id.is_some_and(|id| id.to_string() == RELEASED_APP)
}

/// Shows `file` in Finder.
pub fn reveal(file: &Path) {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    NSWorkspace::sharedWorkspace()
        .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
}

/// What the Swift app left in its `UserDefaults`.
pub fn legacy_settings() -> LegacySettings {
    // An app may not open its own defaults by name.
    let defaults = if is_released_app() {
        Some(NSUserDefaults::standardUserDefaults())
    } else {
        let name = NSString::from_str(RELEASED_APP);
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
