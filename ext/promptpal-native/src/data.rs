//! The user's prompts and settings: the only copy the app works on. All of
//! it stays on the engine thread.

use std::cell::RefCell;
use std::env::{home_dir, var_os};
use std::fs;
use std::path::PathBuf;

use nsh_core::prelude::*;
use promptpal_core::config::{Config, ConfigStore, Polish, QuickAskConfig, Shortcut, VoiceConfig};
use promptpal_core::prompt::Prompt;
use promptpal_core::store::{PromptStore, SAVE_DELAY};
use uuid::Uuid;

use crate::platform;

/// The folder of the released app, which the Swift app used as well.
const FOLDER: &str = "PromptPal";
/// The folder of development builds, so that they never write what the user
/// relies on. It starts with a copy of the user's prompts.
const DEV_FOLDER: &str = "PromptPal Dev";

thread_local! {
    static PROMPTS: RefCell<PromptStore> = RefCell::new(open_prompts());
    static CONFIG: RefCell<ConfigStore> =
        RefCell::new(ConfigStore::open(folder().join("config.json"), platform::legacy_settings));
}

/// A saved prompt, as the lists show it.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PromptItem {
    /// Names it in `recordUse`.
    pub id: String,
    /// Its title as lists show it, never blank.
    pub title: String,
    /// Its title as the user wrote it.
    pub written_title: String,
    /// The prompt itself.
    pub content: String,
    /// The start of its content, on one line.
    pub preview: String,
    /// The user keeps it at the top.
    pub pinned: bool,
    /// How often the user copied it.
    pub uses: u32,
}

/// The state of the prompt list.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct PromptsState {
    /// How many there are.
    pub total: u32,
    /// Goes up with every change: what `search` finds may differ now.
    pub revision: u32,
    /// Why the last read or save failed; empty when none did.
    pub error: String,
}

/// The settings.
#[derive(Clone, Default, PartialEq, JsObject)]
pub struct SettingsState {
    /// Opens the picker, as `nsh/keymap` writes it.
    pub picker_shortcut: String,
    /// Opens Quick Ask.
    pub quick_ask_shortcut: String,
    /// Quick Ask's.
    pub quick_ask: QuickAskSettings,
    /// Voice input's.
    pub voice: VoiceSettings,
    /// Why the last read or save failed; empty when none did.
    pub error: String,
}

/// The model Quick Ask talks to.
#[derive(Clone, Default, PartialEq, JsObject)]
pub struct QuickAskSettings {
    /// The server's address.
    pub base_url: String,
    /// Its key; empty: the one of oMLX on this computer.
    pub api_key: String,
    /// The model's name.
    pub model: String,
    /// What the model is told before every conversation.
    pub system_prompt: String,
}

/// How voice input works.
#[derive(Clone, Default, PartialEq, JsObject)]
pub struct VoiceSettings {
    /// Holding Option records.
    pub enabled: bool,
    /// The server's address.
    pub base_url: String,
    /// Its key; empty: the one of oMLX on this computer.
    pub api_key: String,
    /// The model's name.
    pub model: String,
    /// The language spoken, such as `zh`; empty: the model finds out.
    pub language: String,
    /// How long to hold Option until it records.
    pub hold_delay_ms: u32,
    /// Pasting leaves the clipboard as it was.
    pub restore_clipboard: bool,
    /// Recording pauses music and videos.
    pub pause_media: bool,
    /// What happens to a text before it is pasted.
    pub polish: PolishStyle,
    /// The model that polishes; empty: Quick Ask's.
    pub polish_model: String,
    /// Names and terms the models should know, one a line.
    pub vocabulary: String,
    /// Models on this computer get the text of the window in front as a hint.
    pub read_screen: bool,
}

/// What happens to a spoken text before it is pasted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum PolishStyle {
    /// Nothing.
    Off,
    /// Filler words and repetitions go.
    #[default]
    Light,
    /// It becomes formal as well.
    Formal,
}

impl From<Polish> for PolishStyle {
    fn from(polish: Polish) -> Self {
        match polish {
            Polish::Off => Self::Off,
            Polish::Light => Self::Light,
            Polish::Formal => Self::Formal,
        }
    }
}

impl From<PolishStyle> for Polish {
    fn from(style: PolishStyle) -> Self {
        match style {
            PolishStyle::Off => Self::Off,
            PolishStyle::Light => Self::Light,
            PolishStyle::Formal => Self::Formal,
        }
    }
}

impl From<&QuickAskConfig> for QuickAskSettings {
    fn from(config: &QuickAskConfig) -> Self {
        Self {
            base_url: config.base_url.clone(),
            api_key: config.api_key.clone(),
            model: config.model.clone(),
            system_prompt: config.system_prompt.clone(),
        }
    }
}

impl From<&VoiceConfig> for VoiceSettings {
    fn from(config: &VoiceConfig) -> Self {
        Self {
            enabled: config.enabled,
            base_url: config.base_url.clone(),
            api_key: config.api_key.clone(),
            model: config.model.clone(),
            language: config.language.clone(),
            hold_delay_ms: config.hold_delay_ms,
            restore_clipboard: config.restore_clipboard,
            pause_media: config.pause_media_during_recording,
            polish: config.polish.into(),
            polish_model: config.polish_model.clone(),
            vocabulary: config.vocabulary.clone(),
            read_screen: config.read_screen,
        }
    }
}

impl From<VoiceSettings> for VoiceConfig {
    fn from(settings: VoiceSettings) -> Self {
        Self {
            enabled: settings.enabled,
            base_url: settings.base_url,
            api_key: settings.api_key,
            model: settings.model,
            language: settings.language,
            hold_delay_ms: settings.hold_delay_ms,
            restore_clipboard: settings.restore_clipboard,
            pause_media_during_recording: settings.pause_media,
            polish: settings.polish.into(),
            polish_model: settings.polish_model,
            vocabulary: settings.vocabulary,
            read_screen: settings.read_screen,
        }
    }
}

/// The actions that have a global shortcut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PropEnum)]
pub enum ShortcutAction {
    /// Opens the picker.
    #[default]
    Picker,
    /// Opens Quick Ask.
    QuickAsk,
}

impl From<ShortcutAction> for Shortcut {
    fn from(action: ShortcutAction) -> Self {
        match action {
            ShortcutAction::Picker => Self::Picker,
            ShortcutAction::QuickAsk => Self::QuickAsk,
        }
    }
}

pub fn prompts() -> Signal<PromptsState> {
    let state = global::<PromptsState>();
    if state.with_untracked(|state| state.revision == 0) {
        show_prompts();
    }
    state
}

pub fn search(query: &str) -> Vec<PromptItem> {
    PROMPTS.with_borrow(|store| store.search(query).into_iter().map(item).collect())
}

pub fn create_prompt() -> String {
    let id = PROMPTS.with_borrow_mut(|store| store.add("", "", false));
    show_prompts();
    id.to_string()
}

pub fn edit_prompt(id: &str, title: &str, content: &str) {
    let Ok(id) = id.parse() else { return };
    let pending = PROMPTS.with_borrow_mut(|store| store.edit(id, title, content));
    let Some(pending) = pending else { return };
    show_prompts();
    set_timeout(SAVE_DELAY, move || {
        save_prompts(|store| store.save_after_edit(pending));
    });
}

pub fn delete_prompt(id: &str) {
    change_prompt(id, PromptStore::delete);
}

pub fn toggle_pin(id: &str) {
    change_prompt(id, PromptStore::toggle_pin);
}

pub fn record_use(id: &str) {
    change_prompt(id, PromptStore::record_use);
}

/// Saves the edit that still waits, as the app quits.
pub fn flush() {
    save_prompts(PromptStore::flush);
}

fn change_prompt(id: &str, change: impl FnOnce(&mut PromptStore, Uuid)) {
    if let Ok(id) = id.parse() {
        PROMPTS.with_borrow_mut(|store| change(store, id));
        show_prompts();
    }
}

/// The list itself stays as it is: only a new error is shown.
fn save_prompts(save: impl FnOnce(&mut PromptStore)) {
    let failed_before = PROMPTS.with_borrow(|store| store.last_error().map(str::to_owned));
    PROMPTS.with_borrow_mut(save);
    if PROMPTS.with_borrow(|store| store.last_error() != failed_before.as_deref()) {
        show_prompts();
    }
}

pub fn config() -> Config {
    CONFIG.with_borrow(|store| store.config().clone())
}

pub fn settings() -> Signal<SettingsState> {
    show_settings();
    global::<SettingsState>()
}

/// Why `action` can not have the shortcut `text`; empty when it can.
pub fn shortcut_problem(action: ShortcutAction, text: &str) -> String {
    let changed = config().with_shortcut(action.into(), text);
    changed.err().unwrap_or_default()
}

pub fn default_shortcut(action: ShortcutAction) -> String {
    Config::default().shortcut(action.into()).to_string()
}

pub fn set_shortcut(action: ShortcutAction, text: &str) {
    if let Ok(changed) = config().with_shortcut(action.into(), text) {
        save_settings(changed);
    }
}

pub fn set_quick_ask(settings: QuickAskSettings) {
    let mut changed = config();
    changed.quick_ask = QuickAskConfig {
        hotkey: changed.quick_ask.hotkey,
        base_url: settings.base_url,
        api_key: settings.api_key,
        model: settings.model,
        system_prompt: settings.system_prompt,
    };
    save_settings(changed);
}

pub fn set_voice(settings: VoiceSettings) {
    let mut changed = config();
    changed.voice = settings.into();
    save_settings(changed);
}

fn save_settings(config: Config) {
    CONFIG.with_borrow_mut(|store| store.set(config));
    show_settings();
}

fn show_prompts() {
    let (total, error) = PROMPTS.with_borrow(|store| {
        let error = store.last_error().unwrap_or_default().to_owned();
        (store.prompts().len(), error)
    });
    global::<PromptsState>().update(|state| {
        state.total = u32::try_from(total).unwrap_or(u32::MAX);
        state.revision += 1;
        state.error = error;
    });
}

fn show_settings() {
    let now = CONFIG.with_borrow(|store| {
        let config = store.config();
        SettingsState {
            picker_shortcut: config.hotkey.to_string(),
            quick_ask_shortcut: config.quick_ask.hotkey.to_string(),
            quick_ask: (&config.quick_ask).into(),
            voice: (&config.voice).into(),
            error: store.last_error().unwrap_or_default().to_owned(),
        }
    });
    let state = global::<SettingsState>();
    if state.with_untracked(|state| *state != now) {
        state.set(now);
    }
}

fn item(prompt: &Prompt) -> PromptItem {
    PromptItem {
        id: prompt.id.to_string(),
        title: prompt.display_title().to_owned(),
        written_title: prompt.title.clone(),
        content: prompt.content.clone(),
        preview: prompt.preview(),
        pinned: prompt.is_pinned,
        uses: u32::try_from(prompt.use_count).unwrap_or_default(),
    }
}

/// The file with the prompts.
pub fn prompts_file() -> PathBuf {
    folder().join("prompts.json")
}

/// Where oMLX on this computer keeps its key.
pub fn omlx_settings() -> PathBuf {
    let home = home_dir().unwrap_or_default();
    home.join(".omlx").join("settings.json")
}

fn open_prompts() -> PromptStore {
    let path = prompts_file();
    let original = app_data().join(FOLDER).join("prompts.json");
    if !path.exists() && original.exists() {
        let copied = fs::create_dir_all(folder()).and_then(|()| fs::copy(original, &path));
        if let Err(error) = copied {
            eprintln!("could not copy the released app's prompts: {error}");
        }
    }
    PromptStore::open(path, true)
}

fn folder() -> PathBuf {
    app_data().join(if platform::is_released_app() {
        FOLDER
    } else {
        DEV_FOLDER
    })
}

/// Where the system wants apps to keep their files.
fn app_data() -> PathBuf {
    let home = home_dir().unwrap_or_default();
    if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support")
    } else if cfg!(windows) {
        var_os("APPDATA").map_or(home, PathBuf::from)
    } else {
        home.join(".local").join("share")
    }
}

#[cfg(all(test, unix))]
mod tests {
    use promptpal_core::config::LegacySettings;

    use super::*;

    /// One test: the stores open once in a process, where `HOME` says.
    #[test]
    fn a_development_build_leaves_the_released_apps_files_alone() {
        let home = std::env::temp_dir().join(format!("promptpal-{}", Uuid::new_v4()));
        // SAFETY: no other thread of this test runs yet.
        unsafe { std::env::set_var("HOME", &home) };
        let released = app_data().join(FOLDER);
        let mut original = PromptStore::open(released.join("prompts.json"), false);
        original.add("旧的", "内容", true);
        let before = fs::read(released.join("prompts.json")).unwrap();

        assert_eq!(
            prompts_file(),
            app_data().join(DEV_FOLDER).join("prompts.json")
        );
        assert_eq!(search("")[0].written_title, "旧的");
        PROMPTS.with_borrow_mut(|store| store.add("新的", "", false));
        CONFIG.with_borrow_mut(|store| {
            let changed = store.config().with_shortcut(Shortcut::Picker, "alt+p");
            store.set(changed.unwrap());
        });

        assert_eq!(fs::read(released.join("prompts.json")).unwrap(), before);
        assert!(!released.join("config.json").exists());
        assert_eq!(PromptStore::open(prompts_file(), false).prompts().len(), 2);
        let saved = ConfigStore::open(folder().join("config.json"), LegacySettings::default);
        assert_eq!(saved.config().hotkey.to_string(), "alt+p");
        fs::remove_dir_all(home).unwrap();
    }
}
