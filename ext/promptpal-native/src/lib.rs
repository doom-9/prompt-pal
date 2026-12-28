//! PromptPal's bridge: what the TSX side shows and asks for, on top of the
//! logic in `promptpal-core` and of the system.

use nsh_core::prelude::*;

mod chat;
mod data;
mod platform;
#[cfg_attr(not(any(target_os = "macos", windows)), path = "no_recorder.rs")]
mod recorder;
mod voice;

pub use chat::{ChatHeader, ChatMessage, ChatRequest, ChatState};
pub use data::{
    PolishStyle, PromptItem, PromptsState, QuickAskSettings, SettingsState, ShortcutAction,
    VoiceSettings,
};
pub use voice::{Delivered, VoiceLevel, VoicePermissions, VoicePhase, VoiceState, VoiceTimes};

#[native_module("promptpal-native")]
fn native(registry: &mut Registry) {
    registry
        .module::<Prompts>()
        .module::<Settings>()
        .module::<Voice>()
        .module::<Chat>()
        .module::<Screen>();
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

/// The user's prompts.
#[module]
pub struct Prompts;

#[module]
impl Prompts {
    /// How many there are, and when they change.
    pub fn state(_cx: &mut ModuleCx) -> Signal<PromptsState> {
        data::prompts()
    }

    /// Those whose title or content holds `query`, in the order to show;
    /// all of them when it is empty.
    pub fn search(query: String) -> Vec<PromptItem> {
        data::search(&query)
    }

    /// Adds an empty one and returns its id.
    pub fn create(_cx: &mut ModuleCx) -> String {
        data::create_prompt()
    }

    /// Changes one's text. It is saved a moment later, and keeps its place in
    /// the list for now.
    pub fn edit(id: String, title: String, content: String, _cx: &mut ModuleCx) {
        data::edit_prompt(&id, &title, &content);
    }

    /// Removes one.
    pub fn delete(id: String, _cx: &mut ModuleCx) {
        data::delete_prompt(&id);
    }

    /// Keeps one at the top, or no longer.
    pub fn toggle_pin(id: String, _cx: &mut ModuleCx) {
        data::toggle_pin(&id);
    }

    /// Saves what still waits, as the app quits.
    pub fn flush(_cx: &mut ModuleCx) {
        data::flush();
    }

    /// The file they are in.
    pub fn file() -> String {
        data::prompts_file().display().to_string()
    }

    /// Shows that file in the system's file manager.
    pub fn reveal_file(cx: &mut ModuleCx) {
        drop(cx.run_on_main_thread(|| platform::reveal(&data::prompts_file())));
    }

    /// The user copied one: prompts used often move up.
    pub fn record_use(id: String, _cx: &mut ModuleCx) {
        data::record_use(&id);
    }
}

/// The user's settings.
#[module]
pub struct Settings;

#[module]
impl Settings {
    /// The settings now.
    pub fn state(_cx: &mut ModuleCx) -> Signal<SettingsState> {
        data::settings()
    }

    /// Why `action` can not have `shortcut`; empty when it can.
    pub fn shortcut_problem(action: ShortcutAction, shortcut: String) -> String {
        data::shortcut_problem(action, &shortcut)
    }

    /// The shortcut `action` has at first.
    pub fn default_shortcut(action: ShortcutAction) -> String {
        data::default_shortcut(action)
    }

    /// Changes Quick Ask's settings.
    pub fn set_quick_ask(settings: QuickAskSettings, _cx: &mut ModuleCx) {
        data::set_quick_ask(settings);
    }

    /// Changes voice input's settings.
    pub fn set_voice(settings: VoiceSettings, _cx: &mut ModuleCx) {
        data::set_voice(settings);
        voice::configure();
    }

    /// Saves the shortcut of `action`, which the system must have accepted.
    pub fn set_shortcut(action: ShortcutAction, shortcut: String, _cx: &mut ModuleCx) {
        data::set_shortcut(action, &shortcut);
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

    /// Drops what runs and lets paused media play on, as the app quits.
    pub fn stop(_cx: &mut ModuleCx) {
        voice::stop();
    }

    /// What voice input does now.
    pub fn state(_cx: &mut ModuleCx) -> Signal<VoiceState> {
        global::<VoiceState>()
    }

    /// How loud the user speaks, while recording.
    pub fn level(_cx: &mut ModuleCx) -> Signal<VoiceLevel> {
        global::<VoiceLevel>()
    }

    /// How long the models took for the last text.
    pub fn times(_cx: &mut ModuleCx) -> Signal<VoiceTimes> {
        global::<VoiceTimes>()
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

    /// Asks for Screen Recording and opens its page in System Settings.
    pub fn request_screen(cx: &mut ModuleCx) {
        drop(cx.run_on_main_thread(platform::request_screen));
    }

    /// Asks for the microphone, or opens its page in System Settings once
    /// the user refused it.
    pub fn request_microphone(cx: &mut ModuleCx) {
        drop(cx.run_on_main_thread(platform::request_microphone));
    }
}

/// Quick Ask's conversation with the model.
#[module]
pub struct Chat;

#[module]
impl Chat {
    /// The messages so far.
    pub fn state(_cx: &mut ModuleCx) -> Signal<ChatState> {
        global::<ChatState>()
    }

    /// Adds a question and returns the request for its reply; nothing when
    /// the question is blank or the settings are wrong, which `state` tells.
    /// A reply that still came is stopped.
    pub fn ask(question: String, _cx: &mut ModuleCx) -> Option<ChatRequest> {
        chat::ask(&question)
    }

    /// Takes the next piece of the response to `reply`. `false`: no more is
    /// wanted.
    pub fn receive(reply: u32, text: String, _cx: &mut ModuleCx) -> bool {
        chat::receive(reply, &text)
    }

    /// The response to `reply` ended.
    pub fn end(reply: u32, _cx: &mut ModuleCx) {
        chat::end(reply);
    }

    /// The server refused the request for `reply`.
    pub fn refuse(reply: u32, status: u16, body: String, _cx: &mut ModuleCx) {
        chat::refuse(reply, status, body);
    }

    /// There was no connection for `reply`, or it broke off.
    pub fn lose(reply: u32, why: String, _cx: &mut ModuleCx) {
        chat::lose(reply, why);
    }

    /// Ends the reply that still comes and keeps what came of it.
    pub fn stop(_cx: &mut ModuleCx) {
        chat::stop();
    }

    /// Starts a new conversation.
    pub fn reset(_cx: &mut ModuleCx) {
        chat::reset();
    }

    /// The user read the error.
    pub fn dismiss_error(_cx: &mut ModuleCx) {
        chat::dismiss_error();
    }
}
