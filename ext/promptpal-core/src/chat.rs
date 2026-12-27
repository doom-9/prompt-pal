//! The streamed chat completion protocol (OpenAI's, as oMLX serves it).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::QuickAskConfig;
use crate::service::{Request, Service, ServiceError, authorization};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

/// One turn sent to the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Message<'a> {
    pub role: Role,
    pub content: &'a str,
}

/// The request for a reply to `messages`. Blank ones are left out.
pub fn build_request(
    messages: &[Message<'_>],
    config: &QuickAskConfig,
    omlx_settings: &Path,
) -> Result<Request, ServiceError> {
    #[derive(Serialize)]
    struct Body<'a> {
        model: &'a str,
        messages: Vec<Message<'a>>,
        stream: bool,
    }

    let url = Service::Chat.endpoint(&config.base_url, "v1/chat/completions")?;
    let system = Message {
        role: Role::System,
        content: config.system_prompt.trim(),
    };
    let body = Body {
        model: config.model.trim(),
        messages: std::iter::once(system)
            .chain(messages.iter().copied())
            .filter(|message| !message.content.trim().is_empty())
            .collect(),
        stream: true,
    };
    let mut headers = vec![
        ("Content-Type", "application/json".to_owned()),
        ("Accept", "text/event-stream".to_owned()),
    ];
    headers.extend(authorization(&config.api_key, &url, omlx_settings));
    let body = serde_json::to_vec(&body).expect("strings always serialize");
    Ok(Request { url, headers, body })
}

/// What one event adds to the reply. At least one field is set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Delta {
    pub content: Option<String>,
    pub reasoning: Option<String>,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Delta(Delta),
    Done,
}

/// Turns the response's bytes, in whatever pieces they come, into events.
#[derive(Debug, Default)]
pub struct Decoder {
    line: Vec<u8>,
    done: bool,
}

impl Decoder {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Event> {
        let mut events = Vec::new();
        for piece in bytes.split_inclusive(|&byte| byte == b'\n') {
            self.line.extend(piece);
            if piece.ends_with(b"\n") {
                events.extend(self.end_line());
            }
        }
        events
    }

    /// The response ended, perhaps without a last line break.
    pub fn finish(&mut self) -> Option<Event> {
        self.end_line()
    }

    fn end_line(&mut self) -> Option<Event> {
        let line = std::mem::take(&mut self.line);
        if self.done {
            return None;
        }
        let event = parse_line(&String::from_utf8_lossy(&line));
        self.done = event == Some(Event::Done);
        event
    }
}

/// Reads one line of the stream; `None` when it adds nothing.
pub fn parse_line(line: &str) -> Option<Event> {
    #[derive(Deserialize)]
    struct Chunk {
        choices: Option<Vec<Choice>>,
    }
    #[derive(Deserialize)]
    struct Choice {
        delta: Option<Text>,
        finish_reason: Option<String>,
    }
    #[derive(Default, Deserialize)]
    struct Text {
        content: Option<String>,
        reasoning_content: Option<String>,
    }

    let payload = line.trim().strip_prefix("data:")?.trim();
    if payload == "[DONE]" {
        return Some(Event::Done);
    }
    let chunk: Chunk = serde_json::from_str(payload).ok()?;
    let choice = chunk.choices?.into_iter().next()?;
    let text = choice.delta.unwrap_or_default();
    let delta = Delta {
        content: text.content.filter(|text| !text.is_empty()),
        reasoning: text.reasoning_content.filter(|text| !text.is_empty()),
        finish_reason: choice.finish_reason,
    };
    (delta != Delta::default()).then_some(Event::Delta(delta))
}
