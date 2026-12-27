//! Every platform but macOS: nothing to probe.

use tokio::sync::mpsc::UnboundedSender;

use crate::{ScreenPoint, TapEvent};

pub fn start_tap(_events: UnboundedSender<TapEvent>) -> bool {
    false
}

pub fn listen_allowed() -> bool {
    false
}

pub fn request_listen() {}

pub fn post_allowed() -> bool {
    false
}

pub fn request_post() {}

pub fn paste(_text: &str) -> bool {
    false
}

pub fn restore_clipboard() -> bool {
    false
}

pub fn mouse_location() -> ScreenPoint {
    ScreenPoint::default()
}

pub fn frontmost_app() -> String {
    String::new()
}
