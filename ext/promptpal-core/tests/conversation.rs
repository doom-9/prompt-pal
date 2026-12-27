//! Covers the message handling of the Swift app's `QuickAskViewModel`.

use std::path::Path;

use promptpal_core::chat::Role;
use promptpal_core::config::QuickAskConfig;
use promptpal_core::conversation::Conversation;
use promptpal_core::service::{Failure, Request};

fn ask(chat: &mut Conversation, question: &str) -> Option<(u32, Request)> {
    chat.ask(question, &QuickAskConfig::default(), Path::new("/none"))
}

fn delta(field: &str, text: &str) -> Vec<u8> {
    format!("data: {{\"choices\":[{{\"delta\":{{\"{field}\":\"{text}\"}}}}]}}\n\n").into_bytes()
}

fn contents(chat: &Conversation) -> Vec<&str> {
    chat.turns()
        .iter()
        .map(|turn| turn.content.as_str())
        .collect()
}

#[test]
fn a_reply_grows_until_it_is_done() {
    let mut chat = Conversation::default();
    let (reply, _) = ask(&mut chat, " 你好\n").unwrap();
    assert!(chat.is_generating());
    assert!(chat.receive(reply, &delta("reasoning_content", "想想")));
    let hello = delta("content", "你好");
    // Cut inside a character.
    let (start, rest) = hello.split_at(hello.len() - 14);
    assert!(chat.receive(reply, start));
    assert!(chat.receive(reply, rest));
    assert!(chat.receive(reply, &delta("content", "！")));
    assert!(!chat.receive(reply, b"data: [DONE]\n\n"));
    assert!(!chat.is_generating());
    assert_eq!(contents(&chat), ["你好", "你好！"]);
    assert_eq!(chat.turns()[1].reasoning, "想想");
    assert_eq!(chat.turns()[1].role, Role::Assistant);
    assert_eq!(chat.error(), None);
}

#[test]
fn a_follow_up_sends_what_was_said() {
    let mut chat = Conversation::default();
    let (reply, _) = ask(&mut chat, "一").unwrap();
    chat.receive(reply, &delta("content", "二"));
    // The server closes the connection without `[DONE]`.
    chat.end(reply);
    let (_, request) = ask(&mut chat, "三").unwrap();
    let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    let sent: Vec<&str> = body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .skip(1)
        .map(|message| message["content"].as_str().unwrap())
        .collect();
    assert_eq!(sent, ["一", "二", "三"]);
}

#[test]
fn a_new_question_stops_the_reply_before() {
    let mut chat = Conversation::default();
    let (first, _) = ask(&mut chat, "一").unwrap();
    chat.receive(first, &delta("content", "半句"));
    let (second, _) = ask(&mut chat, "二").unwrap();
    assert!(!chat.receive(first, &delta("content", "迟到")));
    chat.fail(first, Failure::Unreachable("取消".to_owned()));
    chat.end(first);
    assert_eq!(chat.error(), None);
    assert!(chat.receive(second, &delta("content", "好")));
    assert_eq!(contents(&chat), ["一", "半句", "二", "好"]);
}

#[test]
fn a_failure_leaves_no_empty_reply() {
    let mut chat = Conversation::default();
    let (reply, _) = ask(&mut chat, "一").unwrap();
    let body = "no such model".to_owned();
    chat.fail(reply, Failure::Http { status: 404, body });
    assert_eq!(contents(&chat), ["一"]);
    assert!(chat.error().unwrap().contains("HTTP 404"));
    ask(&mut chat, "二").unwrap();
    assert_eq!(chat.error(), None);
}

#[test]
fn a_reply_that_says_nothing_is_an_error() {
    let mut chat = Conversation::default();
    let (reply, _) = ask(&mut chat, "一").unwrap();
    assert!(chat.receive(reply, b"<html>not a stream</html>\n"));
    chat.end(reply);
    assert_eq!(contents(&chat), ["一"]);
    assert!(chat.error().unwrap().contains("无法解析"));
}

#[test]
fn stopping_keeps_what_came() {
    let mut chat = Conversation::default();
    ask(&mut chat, "一").unwrap();
    chat.stop();
    assert_eq!(contents(&chat), ["一"]);
    let (reply, _) = ask(&mut chat, "二").unwrap();
    chat.receive(reply, &delta("content", "半句"));
    chat.stop();
    assert!(!chat.is_generating());
    assert_eq!(contents(&chat), ["一", "二", "半句"]);
    assert_eq!(chat.error(), None);
}

#[test]
fn blank_questions_and_bad_addresses_send_nothing() {
    let mut chat = Conversation::default();
    assert!(ask(&mut chat, " \n").is_none());
    assert!(chat.turns().is_empty());
    let config = QuickAskConfig {
        base_url: "http://".to_owned(),
        ..QuickAskConfig::default()
    };
    assert!(chat.ask("一", &config, Path::new("/none")).is_none());
    assert_eq!(contents(&chat), ["一"]);
    assert!(chat.error().unwrap().contains("地址无效"));
}

#[test]
fn a_new_conversation_does_not_take_the_old_reply() {
    let mut chat = Conversation::default();
    let (old, _) = ask(&mut chat, "一").unwrap();
    chat.reset();
    assert!(!chat.is_generating());
    let (new, _) = ask(&mut chat, "二").unwrap();
    assert_ne!(old, new);
    assert!(!chat.receive(old, &delta("content", "迟到")));
    assert_eq!(contents(&chat), ["二", ""]);
}
