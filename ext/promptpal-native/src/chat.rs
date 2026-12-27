//! Quick Ask's conversation. TSX sends the requests, as only its `fetch`
//! gives a response piece by piece, and hands the pieces over.

use std::cell::RefCell;

use nsh_core::prelude::*;
use promptpal_core::chat::Role;
use promptpal_core::conversation::Conversation;
use promptpal_core::service::Failure;

use crate::data;

thread_local! {
    static CONVERSATION: RefCell<Conversation> = RefCell::default();
}

/// The conversation as it is shown.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ChatState {
    /// From the first to the last.
    pub messages: Vec<ChatMessage>,
    /// The last message is a reply that still comes.
    pub generating: bool,
    /// Why the last request failed; empty when it did not.
    pub error: String,
}

/// A question or a reply.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct ChatMessage {
    /// Names it, across conversations.
    pub id: u32,
    /// The user wrote it, not the model.
    pub from_user: bool,
    /// The text; a reply's is Markdown.
    pub content: String,
    /// What the model thought before it answered.
    pub reasoning: String,
    /// More of it is coming.
    pub streaming: bool,
}

/// The POST request that asks for a reply.
#[derive(Clone, Default, PartialEq, JsObject)]
pub struct ChatRequest {
    /// The reply's id, to hand over what comes back.
    pub reply: u32,
    /// Where it goes.
    pub url: String,
    /// The headers to send.
    pub headers: Vec<ChatHeader>,
    /// The body, JSON.
    pub body: String,
}

/// A request's header.
#[derive(Clone, Default, PartialEq, JsObject)]
pub struct ChatHeader {
    /// Its name.
    pub name: String,
    /// Its value.
    pub value: String,
}

pub fn ask(question: &str) -> Option<ChatRequest> {
    let config = data::config().quick_ask;
    let asked = change(|chat| chat.ask(question, &config, &data::omlx_settings()));
    asked.map(|(reply, request)| ChatRequest {
        reply,
        url: request.url.into(),
        headers: request
            .headers
            .into_iter()
            .map(|(name, value)| ChatHeader {
                name: name.to_owned(),
                value,
            })
            .collect(),
        body: String::from_utf8_lossy(&request.body).into_owned(),
    })
}

pub fn receive(reply: u32, text: &str) -> bool {
    change(|chat| chat.receive(reply, text.as_bytes()))
}

pub fn end(reply: u32) {
    change(|chat| chat.end(reply));
}

pub fn refuse(reply: u32, status: u16, body: String) {
    change(|chat| chat.fail(reply, Failure::Http { status, body }));
}

pub fn lose(reply: u32, why: String) {
    change(|chat| chat.fail(reply, Failure::Unreachable(why)));
}

pub fn stop() {
    change(Conversation::stop);
}

pub fn reset() {
    change(Conversation::reset);
}

pub fn dismiss_error() {
    change(Conversation::dismiss_error);
}

fn change<T>(run: impl FnOnce(&mut Conversation) -> T) -> T {
    CONVERSATION.with_borrow_mut(|chat| {
        let result = run(chat);
        show(chat);
        result
    })
}

fn show(chat: &Conversation) {
    let now = ChatState {
        messages: chat
            .turns()
            .iter()
            .map(|turn| ChatMessage {
                id: turn.id,
                from_user: turn.role == Role::User,
                content: turn.content.clone(),
                reasoning: turn.reasoning.clone(),
                streaming: turn.streaming,
            })
            .collect(),
        generating: chat.is_generating(),
        error: chat.error().unwrap_or_default().to_owned(),
    };
    let state = global::<ChatState>();
    if state.with_untracked(|state| *state != now) {
        state.set(now);
    }
}
