//! The settings, kept in `config.json`.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::file::{Access, back_up, write_atomic};
use crate::hotkey::{Hotkey, InvalidHotkey};

const LOCAL_SERVER: &str = "http://127.0.0.1:8000";

/// All settings. One missing from the file has its default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    /// Opens the picker.
    pub hotkey: Hotkey,
    pub quick_ask: QuickAskConfig,
    pub voice: VoiceConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey: Hotkey::alt("space"),
            quick_ask: QuickAskConfig::default(),
            voice: VoiceConfig::default(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuickAskConfig {
    pub hotkey: Hotkey,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub system_prompt: String,
}

impl Default for QuickAskConfig {
    fn default() -> Self {
        Self {
            hotkey: Hotkey::alt("a"),
            base_url: LOCAL_SERVER.to_owned(),
            api_key: String::new(),
            model: "Qwen4-35B-A3B-Uncensored-oQ4e-mtp".to_owned(),
            system_prompt: "请用简洁、清晰、直接的方式回答用户的问题。".to_owned(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VoiceConfig {
    pub enabled: bool,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    /// Empty: the model detects it.
    pub language: String,
    pub hold_delay_ms: u32,
    pub restore_clipboard: bool,
    pub pause_media_during_recording: bool,
    pub polish: Polish,
    /// On Quick Ask's server. Empty: Quick Ask's model.
    pub polish_model: String,
    /// Names and terms the models should know, as the user wrote them:
    /// `polish::words` reads them.
    pub vocabulary: String,
    /// The models get the text of the window in front as a hint.
    pub read_screen: bool,
}

/// What happens to a text between hearing and pasting it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Polish {
    Off,
    /// Drops filler words and repetitions.
    #[default]
    Light,
    /// Makes it formal as well.
    Formal,
}

impl Default for VoiceConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            base_url: LOCAL_SERVER.to_owned(),
            api_key: String::new(),
            model: "Qwen3-ASR-1.7B-8bit".to_owned(),
            language: String::new(),
            hold_delay_ms: 250,
            restore_clipboard: true,
            pause_media_during_recording: true,
            polish: Polish::default(),
            polish_model: String::new(),
            vocabulary: String::new(),
            read_screen: false,
        }
    }
}

/// The actions that have a global shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Picker,
    QuickAsk,
}

impl Config {
    pub fn shortcut(&self, action: Shortcut) -> &Hotkey {
        match action {
            Shortcut::Picker => &self.hotkey,
            Shortcut::QuickAsk => &self.quick_ask.hotkey,
        }
    }

    /// These settings with another shortcut for `action`, or why it can not
    /// have that one.
    pub fn with_shortcut(&self, action: Shortcut, text: &str) -> Result<Self, String> {
        let hotkey: Hotkey = text
            .parse()
            .map_err(|error: InvalidHotkey| error.to_string())?;
        if hotkey.types_text() {
            return Err("快捷键需要包含 ⌘、⌥ 或 ⌃，否则会影响正常打字".to_owned());
        }
        let (other, name) = match action {
            Shortcut::Picker => (Shortcut::QuickAsk, "速问"),
            Shortcut::QuickAsk => (Shortcut::Picker, "快速选择"),
        };
        if hotkey == *self.shortcut(other) {
            return Err(format!("这个快捷键已经用于{name}"));
        }
        let mut changed = self.clone();
        match action {
            Shortcut::Picker => changed.hotkey = hotkey,
            Shortcut::QuickAsk => changed.quick_ask.hotkey = hotkey,
        }
        Ok(changed)
    }
}

/// Shows whether a key is set, never the key.
fn redacted(key: &str) -> &'static str {
    if key.is_empty() { "" } else { "***" }
}

impl std::fmt::Debug for QuickAskConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QuickAskConfig")
            .field("hotkey", &self.hotkey)
            .field("base_url", &self.base_url)
            .field("api_key", &redacted(&self.api_key))
            .field("model", &self.model)
            .field("system_prompt", &self.system_prompt)
            .finish()
    }
}

impl std::fmt::Debug for VoiceConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceConfig")
            .field("enabled", &self.enabled)
            .field("base_url", &self.base_url)
            .field("api_key", &redacted(&self.api_key))
            .field("model", &self.model)
            .field("language", &self.language)
            .field("hold_delay_ms", &self.hold_delay_ms)
            .field("restore_clipboard", &self.restore_clipboard)
            .field(
                "pause_media_during_recording",
                &self.pause_media_during_recording,
            )
            .field("polish", &self.polish)
            .field("polish_model", &self.polish_model)
            .field("vocabulary", &self.vocabulary)
            .field("read_screen", &self.read_screen)
            .finish()
    }
}

/// The settings in memory and their file, which only the user may read: it
/// holds API keys.
#[derive(Debug)]
pub struct ConfigStore {
    path: PathBuf,
    config: Config,
    last_error: Option<String>,
    /// The file could be neither read nor moved aside: writing would lose it.
    read_only: bool,
}

impl ConfigStore {
    /// Reads `path`. The first time, when there is no file, takes over what
    /// `legacy` finds of the Swift app's settings. An unreadable file is
    /// moved aside and reported by [`Self::last_error`].
    pub fn open(path: impl Into<PathBuf>, legacy: impl FnOnce() -> LegacySettings) -> Self {
        let mut store = Self {
            path: path.into(),
            config: Config::default(),
            last_error: None,
            read_only: false,
        };
        let read = match fs::read(&store.path) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                store.set(legacy().into_config());
                return store;
            }
            read => read.map_err(|error| error.to_string()),
        };
        let parsed = read
            .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|error| error.to_string()));
        match parsed {
            Ok(config) => store.config = config,
            Err(error) => {
                store.last_error = Some(format!("无法读取 config.json：{error}"));
                store.read_only = back_up(&store.path).is_err();
            }
        }
        store
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Changes the settings and saves them.
    pub fn set(&mut self, config: Config) {
        self.config = config;
        let saved = if self.read_only {
            Err("原文件无法读取，也无法备份，为避免覆盖已停止保存".to_owned())
        } else {
            serde_json::to_vec_pretty(&self.config)
                .map_err(std::io::Error::from)
                .and_then(|json| write_atomic(&self.path, &json, Access::Private))
                .map_err(|error| error.to_string())
        };
        if let Err(error) = saved {
            self.last_error = Some(format!("保存设置失败：{error}"));
        }
    }
}

/// What the Swift app kept in `UserDefaults`: the JSON stored under
/// `PromptPal.GlobalHotKey`, `PromptPal.QuickAskConfig` and
/// `PromptPal.VoiceInputConfig`.
#[derive(Default)]
pub struct LegacySettings {
    pub hotkey: Option<Vec<u8>>,
    pub quick_ask: Option<Vec<u8>>,
    pub voice: Option<Vec<u8>>,
}

impl LegacySettings {
    /// As the Swift app read them: what is missing or damaged has its
    /// default.
    pub fn into_config(self) -> Config {
        let defaults = Config::default();
        Config {
            hotkey: parse::<LegacyHotkey>(self.hotkey)
                .and_then(LegacyHotkey::convert)
                .unwrap_or(defaults.hotkey),
            quick_ask: parse::<LegacyQuickAsk>(self.quick_ask)
                .map_or(defaults.quick_ask, LegacyQuickAsk::convert),
            voice: parse::<LegacyVoice>(self.voice).map_or(defaults.voice, LegacyVoice::convert),
        }
    }
}

fn parse<T: for<'de> Deserialize<'de>>(json: Option<Vec<u8>>) -> Option<T> {
    serde_json::from_slice(&json?).ok()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyHotkey {
    key_code: u32,
    carbon_modifiers: u32,
}

impl LegacyHotkey {
    fn convert(self) -> Option<Hotkey> {
        Hotkey::from_carbon(self.key_code, self.carbon_modifiers)
    }
}

#[derive(Deserialize)]
struct LegacyQuickAsk {
    #[serde(rename = "hotKey")]
    hotkey: Option<LegacyHotkey>,
    #[serde(rename = "baseURL")]
    base_url: Option<String>,
    #[serde(rename = "apiKey")]
    api_key: Option<String>,
    model: Option<String>,
    #[serde(rename = "systemPrompt")]
    system_prompt: Option<String>,
}

impl LegacyQuickAsk {
    fn convert(self) -> QuickAskConfig {
        let defaults = QuickAskConfig::default();
        QuickAskConfig {
            hotkey: self
                .hotkey
                .and_then(LegacyHotkey::convert)
                .unwrap_or(defaults.hotkey),
            base_url: self.base_url.unwrap_or(defaults.base_url),
            api_key: self.api_key.unwrap_or(defaults.api_key),
            model: self.model.unwrap_or(defaults.model),
            system_prompt: self.system_prompt.unwrap_or(defaults.system_prompt),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegacyVoice {
    enabled: Option<bool>,
    #[serde(rename = "baseURL")]
    base_url: Option<String>,
    api_key: Option<String>,
    model: Option<String>,
    language: Option<String>,
    hold_delay_ms: Option<u32>,
    restore_clipboard: Option<bool>,
    pause_media_during_recording: Option<bool>,
}

impl LegacyVoice {
    fn convert(self) -> VoiceConfig {
        let defaults = VoiceConfig::default();
        VoiceConfig {
            enabled: self.enabled.unwrap_or(defaults.enabled),
            base_url: self.base_url.unwrap_or(defaults.base_url),
            api_key: self.api_key.unwrap_or(defaults.api_key),
            model: self.model.unwrap_or(defaults.model),
            language: self.language.unwrap_or(defaults.language),
            hold_delay_ms: self.hold_delay_ms.unwrap_or(defaults.hold_delay_ms),
            restore_clipboard: self.restore_clipboard.unwrap_or(defaults.restore_clipboard),
            pause_media_during_recording: self
                .pause_media_during_recording
                .unwrap_or(defaults.pause_media_during_recording),
            ..defaults
        }
    }
}
