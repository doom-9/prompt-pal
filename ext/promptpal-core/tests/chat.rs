//! Ports the request and stream tests of `QuickAskTests.swift`.

use std::fs;
use std::path::Path;

use promptpal_core::chat::{Decoder, Delta, Event, Message, Role, build_request, parse_line};
use promptpal_core::config::QuickAskConfig;
use promptpal_core::service::{Failure, resolve_api_key};
use url::Url;

const NO_SETTINGS: &str = "/nonexistent";

fn content(text: &str) -> Event {
    Event::Delta(Delta {
        content: Some(text.into()),
        ..Delta::default()
    })
}

#[test]
fn request_holds_the_system_prompt_and_messages() {
    let config = QuickAskConfig {
        base_url: " http://127.0.0.1:8000/ ".into(),
        api_key: "test-token".into(),
        system_prompt: "回答要简洁".into(),
        ..QuickAskConfig::default()
    };
    let messages = [
        Message {
            role: Role::User,
            content: "你好",
        },
        Message {
            role: Role::Assistant,
            content: "你好，有什么可以帮你的？",
        },
        Message {
            role: Role::Assistant,
            content: " \n",
        },
        Message {
            role: Role::User,
            content: "Swift 是什么？",
        },
    ];
    let request = build_request(&messages, &config, Path::new(NO_SETTINGS)).unwrap();
    assert_eq!(
        request.url.as_str(),
        "http://127.0.0.1:8000/v1/chat/completions"
    );
    assert_eq!(
        request.headers,
        [
            ("Content-Type", "application/json".to_owned()),
            ("Accept", "text/event-stream".to_owned()),
            ("Authorization", "Bearer test-token".to_owned()),
        ]
    );
    let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(
        body,
        serde_json::json!({
            "model": "Qwen4-35B-A3B-Uncensored-oQ4e-mtp",
            "stream": true,
            "messages": [
                { "role": "system", "content": "回答要简洁" },
                { "role": "user", "content": "你好" },
                { "role": "assistant", "content": "你好，有什么可以帮你的？" },
                { "role": "user", "content": "Swift 是什么？" },
            ],
        })
    );
    assert!(!format!("{request:?}").contains("test-token"));
}

#[test]
fn request_refuses_a_bad_address() {
    for base in [
        "   ",
        "127.0.0.1:8000",
        "localhost:8000",
        "file:///etc",
        "http://",
    ] {
        let config = QuickAskConfig {
            base_url: base.into(),
            ..QuickAskConfig::default()
        };
        let error = build_request(&[], &config, Path::new(NO_SETTINGS)).unwrap_err();
        assert_eq!(error.failure, Failure::InvalidUrl(base.into()));
    }
}

#[test]
fn reads_each_kind_of_stream_line() {
    let delta = |json: &str| parse_line(&format!("data: {{\"choices\":[{json}]}}"));
    assert_eq!(parse_line(""), None);
    assert_eq!(parse_line(": keepalive"), None);
    assert_eq!(parse_line("data: not json"), None);
    assert_eq!(parse_line(r#"data: {"choices":[]}"#), None);
    assert_eq!(parse_line("data: [DONE]"), Some(Event::Done));
    assert_eq!(
        delta(r#"{"index":0,"delta":{"reasoning_content":"Thinking..."}}"#),
        Some(Event::Delta(Delta {
            reasoning: Some("Thinking...".into()),
            ..Delta::default()
        }))
    );
    assert_eq!(
        delta(r#"{"index":0,"delta":{"content":"答案是 2"}}"#),
        Some(content("答案是 2"))
    );
    assert_eq!(
        delta(r#"{"delta":{"role":"assistant","content":""},"finish_reason":null}"#),
        None
    );
    assert_eq!(
        delta(r#"{"index":0,"delta":{},"finish_reason":"stop"}"#),
        Some(Event::Delta(Delta {
            finish_reason: Some("stop".into()),
            ..Delta::default()
        }))
    );
}

/// The network may cut anywhere, even inside a Chinese character.
#[test]
fn decodes_a_stream_cut_at_every_byte() {
    let stream = "data: {\"choices\":[{\"delta\":{\"content\":\"你\"}}]}\r\n\r\n\
                  : keepalive\n\
                  data: {\"choices\":[{\"delta\":{\"content\":\"好\"}}]}\n\n\
                  data: [DONE]\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"late\"}}]}\n"
        .as_bytes();
    let expected = [content("你"), content("好"), Event::Done];
    for cut in 0..=stream.len() {
        let (start, end) = stream.split_at(cut);
        let mut decoder = Decoder::default();
        let mut events = decoder.feed(start);
        events.extend(decoder.feed(end));
        events.extend(decoder.finish());
        assert_eq!(events, expected, "cut at {cut}");
    }
}

#[test]
fn reads_a_last_line_without_a_line_break() {
    let mut decoder = Decoder::default();
    assert!(
        decoder
            .feed(br#"data: {"choices":[{"delta":{"content":"x"}}]}"#)
            .is_empty()
    );
    assert_eq!(decoder.finish(), Some(content("x")));
    assert_eq!(decoder.finish(), None);
}

/// oMLX's own key must never go to another machine.
#[test]
fn the_local_key_only_goes_to_this_machine() {
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join("settings.json");
    fs::write(&settings, r#"{"auth":{"api_key":" local-key "}}"#).unwrap();
    let key = |configured: &str, url: &str| {
        resolve_api_key(configured, &Url::parse(url).unwrap(), &settings)
    };
    for url in [
        "http://127.0.0.1:8000",
        "http://LOCALHOST",
        "http://[::1]:8000",
    ] {
        assert_eq!(key(" ", url).as_deref(), Some("local-key"), "{url}");
    }
    for url in [
        "http://10.0.0.2",
        "http://127.0.0.1.example.com",
        "http://localhost.example.com",
    ] {
        assert_eq!(key("", url), None, "{url}");
    }
    assert_eq!(key(" mine ", "http://127.0.0.1").as_deref(), Some("mine"));
    assert_eq!(
        resolve_api_key(
            "",
            &Url::parse("http://[::1]").unwrap(),
            Path::new(NO_SETTINGS)
        ),
        None
    );
}
