//! Phase 0 probes: what PromptPal needs from macOS that NSH does not offer.

use nsh_core::prelude::*;
use tokio::sync::mpsc::unbounded_channel;

#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(not(target_os = "macos"), path = "unsupported.rs")]
mod platform;

/// What the event tap reports, off the engine thread.
pub enum TapEvent {
    Option(bool),
    OtherKey,
    Reenabled,
}

/// The state of the global key monitor.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct HoldState {
    /// The event tap was created.
    pub tap_active: bool,
    /// Option is held now.
    pub option_down: bool,
    /// How many times Option went down.
    pub presses: u32,
    /// Other keys pressed, in any app.
    pub other_keys: u32,
    /// How many times macOS disabled the tap and it was enabled again.
    pub reenabled: u32,
}

/// A point on the screen, from the primary display's top left corner.
#[derive(Debug, Clone, Copy, Default, PartialEq, JsObject)]
pub struct ScreenPoint {
    /// Points from the left.
    pub x: f64,
    /// Points from the top.
    pub y: f64,
}

#[native_module("promptpalspike-native")]
fn native(registry: &mut Registry) {
    registry.module::<Probe>();
}

/// Probes of the system.
#[module]
pub struct Probe;

#[module]
impl Probe {
    /// The global key monitor's state.
    pub fn hold(_cx: &mut ModuleCx) -> Signal<HoldState> {
        global::<HoldState>()
    }

    /// Starts listening for Option in every app, once Input Monitoring allows it.
    pub fn start_tap(cx: &mut ModuleCx) {
        let state = global::<HoldState>();
        let (sender, mut events) = unbounded_channel();
        let started = cx.run_on_main_thread(move || platform::start_tap(sender));
        spawn(async move {
            if !started.await.unwrap_or(false) {
                return;
            }
            state.update(|s| s.tap_active = true);
            while let Some(event) = events.recv().await {
                state.update(|s| match event {
                    TapEvent::Option(down) => {
                        if down && !s.option_down {
                            s.presses += 1;
                        }
                        s.option_down = down;
                    }
                    TapEvent::OtherKey => s.other_keys += 1,
                    TapEvent::Reenabled => s.reenabled += 1,
                });
            }
        });
    }

    /// Whether Input Monitoring is granted.
    pub fn listen_allowed() -> bool {
        platform::listen_allowed()
    }

    /// Asks for Input Monitoring and opens its page in System Settings.
    pub fn request_listen(cx: &mut ModuleCx) {
        drop(cx.run_on_main_thread(platform::request_listen));
    }

    /// Whether posting keystrokes is granted.
    pub fn post_allowed() -> bool {
        platform::post_allowed()
    }

    /// Asks for posting keystrokes and opens its page in System Settings.
    pub fn request_post(cx: &mut ModuleCx) {
        drop(cx.run_on_main_thread(platform::request_post));
    }

    /// Puts `text` on the clipboard and presses ⌘V in the app in front.
    pub async fn paste(text: String) -> bool {
        run_on_main_thread(move || platform::paste(&text))
            .await
            .unwrap_or(false)
    }

    /// Puts back what the clipboard held before `paste`, unless it changed since.
    pub async fn restore_clipboard() -> bool {
        run_on_main_thread(platform::restore_clipboard)
            .await
            .unwrap_or(false)
    }

    /// Where the pointer is.
    pub fn mouse_location() -> ScreenPoint {
        platform::mouse_location()
    }

    /// The bundle id of the app in front.
    pub async fn frontmost_app() -> String {
        run_on_main_thread(platform::frontmost_app)
            .await
            .unwrap_or_default()
    }
}
