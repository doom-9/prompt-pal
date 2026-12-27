//! A Quick Ask conversation: the messages and the reply being received. The
//! caller sends the requests and hands over what comes back.

use std::path::Path;

use crate::chat::{self, Decoder, Event, Message, Role};
use crate::config::QuickAskConfig;
use crate::service::{Failure, Request, Service};

/// One message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    /// Never used again, not even in a new conversation.
    pub id: u32,
    pub role: Role,
    pub content: String,
    /// What the model thought before it answered.
    pub reasoning: String,
    /// More of it is coming.
    pub streaming: bool,
}

/// Every function that takes a reply's id ignores one that is no longer
/// awaited, so whatever comes late does no harm.
#[derive(Debug, Default)]
pub struct Conversation {
    turns: Vec<Turn>,
    error: Option<String>,
    /// Reads the reply that is the last turn while it streams.
    decoder: Decoder,
    last_id: u32,
}

impl Conversation {
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn dismiss_error(&mut self) {
        self.error = None;
    }

    pub fn is_generating(&self) -> bool {
        self.turns.last().is_some_and(|turn| turn.streaming)
    }

    /// Adds a question and stops the reply that still comes. Returns the
    /// request for the answer and the answer's id, or `None` when there is
    /// nothing to send.
    pub fn ask(
        &mut self,
        question: &str,
        config: &QuickAskConfig,
        omlx_settings: &Path,
    ) -> Option<(u32, Request)> {
        let question = question.trim();
        if question.is_empty() {
            return None;
        }
        self.stop();
        self.error = None;
        self.add(Role::User, question, false);
        let messages: Vec<Message<'_>> = self
            .turns
            .iter()
            .map(|turn| Message {
                role: turn.role,
                content: &turn.content,
            })
            .collect();
        match chat::build_request(&messages, config, omlx_settings) {
            Ok(request) => {
                self.decoder = Decoder::default();
                Some((self.add(Role::Assistant, "", true), request))
            }
            Err(error) => {
                self.error = Some(error.to_string());
                None
            }
        }
    }

    /// Takes a piece of the response to `reply`. `false`: no more is wanted.
    pub fn receive(&mut self, reply: u32, bytes: &[u8]) -> bool {
        if !self.awaits(reply) {
            return false;
        }
        for event in self.decoder.feed(bytes) {
            self.apply(event);
        }
        self.awaits(reply)
    }

    /// The response to `reply` ended.
    pub fn end(&mut self, reply: u32) {
        if !self.awaits(reply) {
            return;
        }
        if let Some(event) = self.decoder.finish() {
            self.apply(event);
        }
        self.finish();
    }

    /// The request for `reply` failed. What came of it stays.
    pub fn fail(&mut self, reply: u32, failure: Failure) {
        if self.awaits(reply) {
            self.stop();
            self.error = Some(Service::Chat.error(failure).to_string());
        }
    }

    /// Ends the reply that still comes. What came of it stays.
    pub fn stop(&mut self) {
        if let Some(reply) = self.turns.last_mut().filter(|turn| turn.streaming) {
            reply.streaming = false;
            if reply.content.trim().is_empty() && reply.reasoning.trim().is_empty() {
                self.turns.pop();
            }
        }
    }

    /// Starts a new conversation.
    pub fn reset(&mut self) {
        self.turns.clear();
        self.error = None;
    }

    fn add(&mut self, role: Role, content: &str, streaming: bool) -> u32 {
        self.last_id += 1;
        self.turns.push(Turn {
            id: self.last_id,
            role,
            content: content.to_owned(),
            reasoning: String::new(),
            streaming,
        });
        self.last_id
    }

    fn awaits(&self, reply: u32) -> bool {
        self.turns
            .last()
            .is_some_and(|turn| turn.id == reply && turn.streaming)
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::Delta(delta) => {
                if let Some(reply) = self.turns.last_mut().filter(|turn| turn.streaming) {
                    reply.content += delta.content.as_deref().unwrap_or_default();
                    reply.reasoning += delta.reasoning.as_deref().unwrap_or_default();
                }
            }
            Event::Done => self.finish(),
        }
    }

    /// The reply is complete. One that says nothing is an error: the server
    /// answered, but not with a chat stream.
    fn finish(&mut self) {
        let turns = self.turns.len();
        self.stop();
        if self.turns.len() < turns {
            self.error = Some(Service::Chat.error(Failure::InvalidResponse).to_string());
        }
    }
}
