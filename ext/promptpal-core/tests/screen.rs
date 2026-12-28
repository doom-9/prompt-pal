//! What is taken from the screen, and what never is.

use std::path::Path;

use promptpal_core::config::VoiceConfig;
use promptpal_core::screen::{digest, holds_secrets};
use promptpal_core::service::is_local;
use promptpal_core::transcription;

fn lines(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|&line| line.to_owned()).collect()
}

#[test]
fn a_small_window_is_taken_whole_but_for_noise() {
    let window = lines(&[" 登录页面 ", "12:30", "x", "登录页面", "", "打开 oMLX"]);
    assert_eq!(digest(&window, 400), "登录页面\n打开 oMLX");
    assert_eq!(digest(&[], 400), "");
}

#[test]
fn of_a_large_window_the_end_and_the_names_are_taken() {
    let mut window = lines(&[
        "src/config.json, the PromptPal app (Qwen3) 3f2a91bc 2026-12-28",
        "很早以前的一句话",
    ]);
    window.extend((0..30).map(|i| format!("第{i}句说的是别的")));
    let digest = digest(&window, 120);
    assert!(digest.chars().count() <= 120, "{digest}");
    assert!(
        digest.starts_with("config.json, PromptPal, Qwen3\n第"),
        "{digest}"
    );
    assert!(digest.ends_with("第28句说的是别的\n第29句说的是别的"));
}

#[test]
fn one_endless_line_still_gives_its_names() {
    let line = format!("PromptPal {}", "很长".repeat(500));
    assert_eq!(digest(&lines(&[&line]), 100), "PromptPal");
}

#[test]
fn password_managers_are_not_read() {
    for app in [
        "com.1password.1password",
        "com.apple.Passwords",
        "org.keepassxc.keepassxc",
        "in.sinew.Enpass-Desktop",
    ] {
        assert!(holds_secrets(app), "{app}");
    }
    assert!(!holds_secrets("com.apple.Terminal"));
}

#[test]
fn only_a_server_on_this_machine_gets_the_screen() {
    let prompt = |base_url: &str| {
        let config = VoiceConfig {
            base_url: base_url.into(),
            vocabulary: "千问".into(),
            ..VoiceConfig::default()
        };
        let screen = lines(&["打开 PromptPal"]);
        let settings = Path::new("/nonexistent");
        let request = transcription::build_request(b"WAV", &config, &screen, settings);
        String::from_utf8(request.unwrap().body).unwrap()
    };
    assert!(prompt("http://127.0.0.1:8000").contains("\r\n\r\n千问\n打开 PromptPal\r\n"));
    let remote = prompt("http://192.168.1.5:8000");
    assert!(remote.contains("\r\n\r\n千问\r\n") && !remote.contains("PromptPal\r\n"));

    assert!(is_local(" http://localhost:8000/ "));
    assert!(!is_local("https://localhost.example.com"));
    assert!(!is_local(""));
}
