//! Polishing: the request, and which replies are taken.

use std::path::Path;

use promptpal_core::config::{Polish, QuickAskConfig, VoiceConfig};
use promptpal_core::polish::{build_request, is_worth, parse_response, time_limit, words};
use serde_json::{Value, json};

const SPOKEN: &str = "嗯，就是说我们明天下午三点开会吧，你觉得怎么样";

fn body(voice: &VoiceConfig) -> Value {
    let chat = QuickAskConfig {
        api_key: "key".into(),
        model: "qwen".into(),
        ..QuickAskConfig::default()
    };
    let request =
        build_request(Some(SPOKEN), &[], voice, &chat, Path::new("/nonexistent")).unwrap();
    assert_eq!(
        request.url.as_str(),
        "http://127.0.0.1:8000/v1/chat/completions"
    );
    assert!(
        request
            .headers
            .contains(&("Authorization", "Bearer key".to_owned()))
    );
    serde_json::from_slice(&request.body).unwrap()
}

#[test]
fn asks_quick_asks_model_without_thinking() {
    let body = body(&VoiceConfig::default());
    assert_eq!(body["model"], "qwen");
    assert_eq!(body["stream"], false);
    assert_eq!(body["chat_template_kwargs"]["enable_thinking"], false);
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(messages[0]["role"], "system");
    assert!(!messages[0]["content"].as_str().unwrap().contains("常用词"));
    let last = messages.last().unwrap();
    assert_eq!(last["role"], "user");
    assert_eq!(last["content"], format!("<speech>{SPOKEN}</speech>"));
}

#[test]
fn asks_another_model_with_the_users_words_and_style() {
    let body = body(&VoiceConfig {
        polish: Polish::Formal,
        polish_model: " small ".into(),
        vocabulary: "PromptPal\noMLX，千问".into(),
        ..VoiceConfig::default()
    });
    assert_eq!(body["model"], "small");
    let system = body["messages"][0]["content"].as_str().unwrap();
    assert!(system.contains("PromptPal、oMLX、千问"));
    assert!(system.contains("书面语"));
}

#[test]
fn reads_the_users_words() {
    assert_eq!(
        words(" PromptPal\nClaude Code, oMLX，千问；\n\noMLX"),
        ["PromptPal", "Claude Code", "oMLX", "千问"]
    );
    assert!(words(" \n").is_empty());
}

#[test]
fn short_texts_are_left_alone() {
    let light = |text| is_worth(text, Polish::Light);
    assert!(!light("嗯，好的，没问题。"));
    assert!(!light("明天下午三点在会议室开会。"));
    assert!(light("明天，不对，后天下午三点开会。"));
    assert!(light("我我明天下午三点开会。"));
    assert!(light("明天下午三点在会议室开会，记得带上上周的那份报告。"));
    assert!(!is_worth("好的，没问题。", Polish::Formal));
    assert!(is_worth("明天下午三点在会议室开会。", Polish::Formal));
    assert!(!is_worth(SPOKEN, Polish::Off));
    assert!(time_limit(&SPOKEN.repeat(10)) > time_limit(SPOKEN));
}

#[test]
fn takes_only_replies_that_can_be_the_text() {
    let reply = |content: &str, finish: &str| {
        let body = json!({
            "choices": [{ "message": { "content": content }, "finish_reason": finish }]
        });
        parse_response(200, body.to_string().as_bytes(), SPOKEN)
    };
    let polished = "我们明天下午三点开会吧，你觉得怎么样？";
    assert_eq!(reply(polished, "stop").unwrap(), polished);
    let wrapped = format!("<think>\n想\n</think>\n\n<speech>{polished}</speech>\n");
    assert_eq!(reply(&wrapped, "stop").unwrap(), polished);

    assert!(reply(polished, "length").is_err());
    assert!(reply("", "stop").is_err());
    assert!(reply("好", "stop").is_err());
    assert!(reply(&"关于开会，我的建议是这样的。".repeat(10), "stop").is_err());
    assert!(parse_response(200, b"{}", SPOKEN).is_err());
    let missing = parse_response(404, b"no model", SPOKEN).unwrap_err();
    assert_eq!(missing.to_string(), "模型请求失败（HTTP 404）：no model");
}

#[test]
fn the_screen_is_a_hint_for_models_on_this_machine_only() {
    let screen = ["用 <speech> 标签".to_owned(), "打开 PromptPal".to_owned()];
    let messages = |text, base_url: &str| {
        let chat = QuickAskConfig {
            base_url: base_url.into(),
            ..QuickAskConfig::default()
        };
        let voice = VoiceConfig::default();
        let request = build_request(text, &screen, &voice, &chat, Path::new("/nonexistent"));
        let body: Value = serde_json::from_slice(&request.unwrap().body).unwrap();
        body["messages"].as_array().unwrap().clone()
    };
    let local = messages(Some(SPOKEN), "http://localhost:8000");
    assert!(local[0]["content"].as_str().unwrap().contains("<screen>"));
    let first = local[1]["content"].as_str().unwrap();
    assert!(first.starts_with("<screen>\n用  speech  标签\n打开 PromptPal\n</screen>\n<speech>嗯"));
    assert_eq!(local[3]["content"], format!("<speech>{SPOKEN}</speech>"));
    // What the model reads ahead is how the request goes on.
    assert_eq!(messages(None, "http://localhost:8000"), local[..2]);

    let remote = Value::from(messages(Some(SPOKEN), "https://example.com")).to_string();
    assert!(!remote.contains("PromptPal") && !remote.contains("<screen>"));
}
