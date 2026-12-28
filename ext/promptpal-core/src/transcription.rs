//! The speech-to-text request (OpenAI's, as oMLX serves it).

use std::path::Path;

use serde::Deserialize;
use uuid::Uuid;

use crate::config::VoiceConfig;
use crate::polish::words;
use crate::screen::digest;
use crate::service::{Failure, Request, Service, ServiceError, authorization, is_this_machine};

/// How much of the screen the model gets, in characters: it is a small one.
const SCREEN_LIMIT: usize = 400;

/// The request to transcribe a WAV file. Lines on the `screen` help only a
/// model on this machine: they go nowhere else.
pub fn build_request(
    wav: &[u8],
    config: &VoiceConfig,
    screen: &[String],
    omlx_settings: &Path,
) -> Result<Request, ServiceError> {
    let url = Service::Transcription.endpoint(&config.base_url, "v1/audio/transcriptions")?;
    let boundary = format!("PromptPal-{}", Uuid::new_v4());
    let mut headers = vec![(
        "Content-Type",
        format!("multipart/form-data; boundary={boundary}"),
    )];
    headers.extend(authorization(&config.api_key, &url, omlx_settings));
    let mut prompt = words(&config.vocabulary).join(", ");
    if is_this_machine(&url) {
        prompt = format!("{prompt}\n{}", digest(screen, SCREEN_LIMIT));
    }
    let body = multipart(
        &boundary,
        wav,
        "voice.wav",
        config.model.trim(),
        config.language.trim(),
        prompt.trim(),
    );
    Ok(Request { url, headers, body })
}

/// The text the server heard.
pub fn parse_response(status: u16, body: &[u8]) -> Result<String, ServiceError> {
    #[derive(Deserialize)]
    struct Response {
        text: String,
    }

    let service = Service::Transcription;
    service.check_status(status, body)?;
    let response: Response =
        serde_json::from_slice(body).map_err(|_| service.error(Failure::InvalidResponse))?;
    match response.text.trim() {
        "" => Err(service.error(Failure::NoSpeech)),
        text => Ok(text.to_owned()),
    }
}

/// An empty `language` is left out: the model detects it. So is an empty
/// `prompt`: words that may come up, which Qwen3-ASR takes as context.
pub fn multipart(
    boundary: &str,
    wav: &[u8],
    filename: &str,
    model: &str,
    language: &str,
    prompt: &str,
) -> Vec<u8> {
    let mut body = Vec::with_capacity(wav.len() + 1024);
    for (name, value) in [
        ("model", model),
        ("response_format", "json"),
        ("language", language),
        ("prompt", prompt),
    ] {
        if matches!(name, "language" | "prompt") && value.is_empty() {
            continue;
        }
        body.extend(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .bytes(),
        );
    }
    body.extend(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\n\
             Content-Type: audio/wav\r\n\r\n"
        )
        .bytes(),
    );
    body.extend(wav);
    body.extend(format!("\r\n--{boundary}--\r\n").bytes());
    body
}
