//! Ports `HotKeyConfigTests.swift` and the settings tests of
//! `QuickAskTests.swift` and `VoiceInputTests.swift`, then the import of the
//! Swift app's settings.

use std::fs;

use promptpal_core::config::{
    Config, ConfigStore, LegacySettings, Polish, QuickAskConfig, Shortcut, VoiceConfig,
};
use promptpal_core::hotkey::Hotkey;

fn hotkey(text: &str) -> Hotkey {
    text.parse().unwrap()
}

/// Saves `config` and reads it back.
fn round_trip(config: &Config) -> Config {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    ConfigStore::open(&path, LegacySettings::default).set(config.clone());
    let reopened = ConfigStore::open(&path, || panic!("the file exists"));
    assert_eq!(reopened.last_error(), None);
    reopened.config().clone()
}

#[test]
fn the_default_hotkey_is_option_space() {
    let config = Config::default();
    assert_eq!(config.hotkey.to_string(), "alt+space");
}

#[test]
fn a_hotkey_survives_saving() {
    let config = Config {
        hotkey: hotkey("cmd+shift+p"),
        ..Config::default()
    };
    assert_eq!(round_trip(&config), config);
}

#[test]
fn the_default_quick_ask_hotkey_is_option_a() {
    let hotkey = QuickAskConfig::default().hotkey;
    assert_eq!(hotkey.to_string(), "alt+a");
}

#[test]
fn quick_ask_settings_survive_saving() {
    let config = Config {
        quick_ask: QuickAskConfig {
            hotkey: hotkey("alt+shift+q"),
            base_url: "http://127.0.0.1:9000".into(),
            api_key: "secret-key".into(),
            model: "Qwen4-Custom".into(),
            system_prompt: "Be brief.".into(),
        },
        ..Config::default()
    };
    assert_eq!(round_trip(&config), config);
}

#[test]
fn voice_settings_survive_saving() {
    let config = Config {
        voice: VoiceConfig {
            enabled: false,
            base_url: "http://127.0.0.1:9000".into(),
            api_key: String::new(),
            model: "mlx-community/Qwen3-ASR-1.7B-bf16".into(),
            language: "zh".into(),
            hold_delay_ms: 325,
            restore_clipboard: false,
            pause_media_during_recording: false,
            polish: Polish::Formal,
            polish_model: "Qwen4-4B".into(),
            vocabulary: "PromptPal\noMLX".into(),
            read_screen: true,
        },
        ..Config::default()
    };
    assert_eq!(round_trip(&config), config);
}

#[test]
fn hotkeys_accept_nshs_other_names_and_refuse_nonsense() {
    assert_eq!(hotkey("Option+Return"), hotkey("alt+enter"));
    assert_eq!(hotkey("meta+shift+plus"), hotkey("shift+cmd+="));
    for text in ["", "alt+", "alt+nope", "hyper+a", "f25", "alt++"] {
        assert!(text.parse::<Hotkey>().is_err(), "{text}");
    }
}

#[test]
fn imports_the_swift_apps_settings_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let legacy = || {
        LegacySettings {
        // Command and Shift with P.
        hotkey: Some(br#"{"keyCode":35,"carbonModifiers":768}"#.to_vec()),
        quick_ask: Some(
            br#"{"hotKey":{"keyCode":12,"carbonModifiers":2560},"baseURL":"http:\/\/127.0.0.1:9000","apiKey":"secret-key","model":"M","systemPrompt":""}"#.to_vec(),
        ),
        voice: Some(
            br#"{"enabled":false,"baseURL":"http:\/\/10.0.0.2","apiKey":"k","model":"V","language":"zh","holdDelayMs":325,"restoreClipboard":false,"pauseMediaDuringRecording":false}"#.to_vec(),
        ),
    }
    };
    let imported = ConfigStore::open(&path, legacy).config().clone();
    assert_eq!(imported.hotkey, hotkey("cmd+shift+p"));
    assert_eq!(
        imported.quick_ask,
        QuickAskConfig {
            hotkey: hotkey("alt+shift+q"),
            base_url: "http://127.0.0.1:9000".into(),
            api_key: "secret-key".into(),
            model: "M".into(),
            system_prompt: String::new(),
        }
    );
    assert_eq!(
        imported.voice,
        VoiceConfig {
            enabled: false,
            base_url: "http://10.0.0.2".into(),
            api_key: "k".into(),
            model: "V".into(),
            language: "zh".into(),
            hold_delay_ms: 325,
            restore_clipboard: false,
            pause_media_during_recording: false,
            ..VoiceConfig::default()
        }
    );
    let again = ConfigStore::open(&path, || panic!("imported already"));
    assert_eq!(again.config(), &imported);
}

/// Settings saved before the media option existed turn it on.
#[test]
fn legacy_voice_settings_pause_media_by_default() {
    let json = br#"{"enabled":true,"baseURL":"http://127.0.0.1:8000","apiKey":"","model":"Qwen3-ASR-1.7B-8bit","language":"","holdDelayMs":250,"restoreClipboard":true}"#;
    let legacy = LegacySettings {
        voice: Some(json.to_vec()),
        ..LegacySettings::default()
    };
    assert_eq!(legacy.into_config(), Config::default());
}

#[test]
fn damaged_legacy_settings_fall_back_one_by_one() {
    let legacy = LegacySettings {
        hotkey: Some(br#"{"keyCode":9999,"carbonModifiers":2048}"#.to_vec()),
        quick_ask: Some(b"not json".to_vec()),
        voice: Some(br#"{"enabled":false}"#.to_vec()),
    };
    let expected = Config {
        voice: VoiceConfig {
            enabled: false,
            ..VoiceConfig::default()
        },
        ..Config::default()
    };
    assert_eq!(legacy.into_config(), expected);
}

#[test]
fn a_damaged_file_is_backed_up_and_missing_settings_default() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    fs::write(&path, r#"{"hotkey":"nope"}"#).unwrap();
    let store = ConfigStore::open(&path, || panic!("the file exists"));
    assert!(store.last_error().unwrap().contains("无效的快捷键：nope"));
    assert_eq!(store.config(), &Config::default());
    assert!(!path.exists());

    fs::write(&path, r#"{"voice":{"language":"zh"}}"#).unwrap();
    let store = ConfigStore::open(&path, || panic!("the file exists"));
    assert_eq!(store.config().voice.language, "zh");
    assert_eq!(store.config().voice.hold_delay_ms, 250);
}

#[cfg(unix)]
#[test]
fn only_the_user_can_read_the_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mode = || fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    let mut store = ConfigStore::open(&path, LegacySettings::default);
    assert_eq!(mode(), 0o600);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    store.set(Config::default());
    assert_eq!(mode(), 0o600);
}

#[test]
fn debug_output_hides_keys() {
    let mut config = Config::default();
    config.quick_ask.api_key = "secret-key".into();
    config.voice.api_key = "secret-key".into();
    assert!(!format!("{config:?}").contains("secret-key"));
}

#[test]
fn a_shortcut_changes_for_one_action_only() {
    let config = Config::default();
    let changed = config
        .with_shortcut(Shortcut::Picker, "cmd+shift+p")
        .unwrap();
    assert_eq!(*changed.shortcut(Shortcut::Picker), hotkey("cmd+shift+p"));
    assert_eq!(changed.quick_ask, config.quick_ask);

    let changed = config.with_shortcut(Shortcut::QuickAsk, "f5").unwrap();
    assert_eq!(*changed.shortcut(Shortcut::QuickAsk), hotkey("f5"));
    assert_eq!(changed.hotkey, config.hotkey);
}

#[test]
fn refuses_shortcuts_that_would_break_typing_or_another_action() {
    let config = Config::default();
    for text in ["", "a", "shift+a", "shift+space", "backspace"] {
        assert!(
            config.with_shortcut(Shortcut::Picker, text).is_err(),
            "{text}"
        );
    }
    let taken = config.with_shortcut(Shortcut::Picker, "option+a");
    assert_eq!(taken.unwrap_err(), "这个快捷键已经用于速问");
    let taken = config.with_shortcut(Shortcut::QuickAsk, "alt+space");
    assert_eq!(taken.unwrap_err(), "这个快捷键已经用于快速选择");
}
