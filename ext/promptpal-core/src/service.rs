//! What the chat and transcription requests to the model server share.

use std::fmt;
use std::path::Path;

use url::{Host, Url};

/// An HTTP POST for the caller to send.
#[derive(Clone, PartialEq)]
pub struct Request {
    pub url: Url,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

/// Leaves out the headers' values and the body: they hold the key and what
/// the user said.
impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("url", &self.url.as_str())
            .field(
                "headers",
                &self
                    .headers
                    .iter()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>(),
            )
            .field("body_len", &self.body.len())
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    Chat,
    Transcription,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    InvalidUrl(String),
    /// No connection, and why.
    Unreachable(String),
    Http {
        status: u16,
        body: String,
    },
    InvalidResponse,
    /// The recording holds no speech.
    NoSpeech,
}

/// A failed request; its text is for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceError {
    pub service: Service,
    pub failure: Failure,
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (address, server, action, reply, shown) = match self.service {
            Service::Chat => ("模型服务", "本地模型服务", "模型请求", "模型服务", 160),
            Service::Transcription => ("oMLX 服务", " oMLX 服务", "oMLX 识别", "oMLX ", 120),
        };
        match &self.failure {
            Failure::InvalidUrl(raw) => write!(f, "{address}地址无效：{raw}"),
            Failure::Unreachable(why) => {
                write!(f, "无法连接{server}，请确认 oMLX 已启动（{why}）")
            }
            Failure::Http { status, body } => {
                write!(f, "{action}失败（HTTP {status}）")?;
                match body.trim() {
                    "" => Ok(()),
                    body => write!(f, "：{}", body.chars().take(shown).collect::<String>()),
                }
            }
            Failure::InvalidResponse => write!(f, "{reply}返回了无法解析的响应"),
            Failure::NoSpeech => write!(f, "未识别到有效语音内容"),
        }
    }
}

impl std::error::Error for ServiceError {}

impl Service {
    pub fn error(self, failure: Failure) -> ServiceError {
        ServiceError {
            service: self,
            failure,
        }
    }

    /// `path` on the server the user configured.
    pub(crate) fn endpoint(self, base: &str, path: &str) -> Result<Url, ServiceError> {
        let server = base.trim().trim_matches('/');
        // The server is checked alone: joined first, `http://` would take the
        // path's first part for its host.
        Url::parse(server)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https") && url.has_host())
            .and_then(|_| Url::parse(&format!("{server}/{path}")).ok())
            .ok_or_else(|| self.error(Failure::InvalidUrl(base.to_owned())))
    }

    /// Turns a refused request into an error.
    pub fn check_status(self, status: u16, body: &[u8]) -> Result<(), ServiceError> {
        if (200..300).contains(&status) {
            return Ok(());
        }
        let body = String::from_utf8_lossy(body).into_owned();
        Err(self.error(Failure::Http { status, body }))
    }
}

/// The key to send to `url`: the configured one, else for a server on this
/// machine the one in oMLX's own settings (`~/.omlx/settings.json`).
pub fn resolve_api_key(configured: &str, url: &Url, omlx_settings: &Path) -> Option<String> {
    match configured.trim() {
        "" if is_this_machine(url) => read_omlx_key(omlx_settings),
        "" => None,
        key => Some(key.to_owned()),
    }
}

pub(crate) fn authorization(
    configured: &str,
    url: &Url,
    omlx_settings: &Path,
) -> Option<(&'static str, String)> {
    let key = resolve_api_key(configured, url, omlx_settings)?;
    Some(("Authorization", format!("Bearer {key}")))
}

/// Whether the configured server runs on this machine.
pub fn is_local(base_url: &str) -> bool {
    Url::parse(base_url.trim()).is_ok_and(|url| is_this_machine(&url))
}

pub(crate) fn is_this_machine(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(ip)) => ip == std::net::Ipv4Addr::LOCALHOST,
        Some(Host::Ipv6(ip)) => ip == std::net::Ipv6Addr::LOCALHOST,
        None => false,
    }
}

fn read_omlx_key(settings: &Path) -> Option<String> {
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(settings).ok()?).ok()?;
    let key = json.get("auth")?.get("api_key")?.as_str()?.trim();
    (!key.is_empty()).then(|| key.to_owned())
}
