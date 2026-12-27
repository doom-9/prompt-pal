//! PromptPal's bridge: what the TSX side shows and asks for, on top of the
//! logic in `promptpal-core` and of the system.

use nsh_core::prelude::*;

mod platform;
#[cfg_attr(not(any(target_os = "macos", windows)), path = "no_recorder.rs")]
mod recorder;
mod voice;

pub use voice::{Delivered, VoiceLevel, VoicePermissions, VoicePhase, VoiceState};

#[native_module("promptpal-native")]
fn native(registry: &mut Registry) {
    registry.module::<Voice>().module::<Screen>();
}

/// A point on the screens, from the primary one's top left corner.
#[derive(Debug, Clone, Copy, Default, PartialEq, JsObject)]
pub struct ScreenPoint {
    /// Points from the left.
    pub x: f64,
    /// Points from the top.
    pub y: f64,
}

/// The screens.
#[module]
pub struct Screen;

#[module]
impl Screen {
    /// Where the pointer is.
    pub fn pointer() -> ScreenPoint {
        platform::pointer()
    }
}

/// Voice input: hold Option, speak, let go.
#[module]
pub struct Voice;

#[module]
impl Voice {
    /// Listens for Option in every app, as soon as the system allows it.
    pub fn start(_cx: &mut ModuleCx) {
        voice::start();
    }

    /// What voice input does now.
    pub fn state(_cx: &mut ModuleCx) -> Signal<VoiceState> {
        global::<VoiceState>()
    }

    /// How loud the user speaks, while recording.
    pub fn level(_cx: &mut ModuleCx) -> Signal<VoiceLevel> {
        global::<VoiceLevel>()
    }

    /// The last text spoken for the app's own window.
    pub fn delivered(_cx: &mut ModuleCx) -> Signal<Delivered> {
        global::<Delivered>()
    }

    /// Whether the app's own window takes the text of the next recording.
    pub fn deliver_here(here: bool, _cx: &mut ModuleCx) {
        voice::deliver_here(here);
    }

    /// One of the app's global shortcuts was pressed: Option is not held to
    /// speak.
    pub fn shortcut_pressed(_cx: &mut ModuleCx) {
        voice::shortcut_pressed();
    }

    /// What the system allows.
    pub fn permissions(_cx: &mut ModuleCx) -> Signal<VoicePermissions> {
        voice::refresh_permissions();
        global::<VoicePermissions>()
    }

    /// Looks again at what the system allows.
    pub fn refresh_permissions(_cx: &mut ModuleCx) {
        voice::refresh_permissions();
    }

    /// Asks for Input Monitoring and opens its page in System Settings.
    pub fn request_listening(cx: &mut ModuleCx) {
        drop(cx.run_on_main_thread(platform::request_listening));
    }

    /// Asks for pasting into other apps and opens its page in System Settings.
    pub fn request_pasting(cx: &mut ModuleCx) {
        drop(cx.run_on_main_thread(platform::request_pasting));
    }

    /// Asks for the microphone, or opens its page in System Settings once
    /// the user refused it.
    pub fn request_microphone(cx: &mut ModuleCx) {
        drop(cx.run_on_main_thread(platform::request_microphone));
    }
}
