//! FrameCraft's AI assistant client: a conversation with a model behind an OpenAI-compatible chat
//! completions endpoint, which answers in text or asks for tools to be called.
//!
//! The endpoint is any server that speaks OpenAI's `POST …/chat/completions` with `tools`:
//! OpenRouter by default ([`DEFAULT_ENDPOINT`], model [`DEFAULT_MODEL`]), or OpenAI itself, or a
//! model served on this computer (`http://localhost:…/v1`). The key is the endpoint's API key; the
//! environment variable [`KEY_VAR`] overrides the one in the settings.
//!
//! This crate knows nothing of FrameCraft's commands. It builds the request ([`Chat::request`])
//! from the conversation, the instructions and the [`Tool`]s the caller offers, sends it through a
//! [`Transport`] and reads the reply ([`Reply`]): text, tool calls, or both. The caller runs the
//! tool calls and adds their results ([`Chat::push_tool_result`]) before asking again.
//!
//! The network goes through the system's `curl`, as the self-update does: no networking crate is
//! linked in. The key and the request travel to curl on its standard input, never on its command
//! line, and the endpoint must be `https://`, or `http://` to this computer. A request runs on a
//! worker thread ([`start`]) the window polls, and can be cancelled. The browser build has no curl
//! and no threads: [`start`] there answers [`Error::Unavailable`].

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod chat;
#[cfg(not(target_arch = "wasm32"))]
mod curl;
mod worker;

#[cfg(test)]
mod tests;

use std::fmt;
use std::sync::atomic::AtomicBool;

pub use chat::{Chat, MAX_REPLY, Message, Reply, Role, Tool, ToolCall, Usage, error_message};
#[cfg(not(target_arch = "wasm32"))]
pub use curl::Curl;
pub use worker::{Pending, complete, start};

/// Where requests go unless the settings name another endpoint: OpenRouter's OpenAI-compatible
/// API, which serves many providers' models with one key.
pub const DEFAULT_ENDPOINT: &str = "https://openrouter.ai/api/v1";
/// The model asked unless the settings name another: DeepSeek V4.1 Flash on OpenRouter (tool
/// calls, a context of a million tokens, a low price).
pub const DEFAULT_MODEL: &str = "deepseek/deepseek-v4.1-flash";
/// The environment variable whose key, when set, is used instead of the one in the settings.
pub const KEY_VAR: &str = "FRAMECRAFT_AI_KEY";
/// The longest key, endpoint or model name taken.
pub const MAX_SETTING: usize = 512;

/// Which endpoint and model the assistant asks, with which key.
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    /// The API's base address (`https://openrouter.ai/api/v1`), or its full chat completions
    /// address.
    pub endpoint: String,
    pub model: String,
    /// The endpoint's API key; empty for a server that takes none (a local one).
    pub key: String,
}

impl Default for Config {
    fn default() -> Self {
        Config { endpoint: DEFAULT_ENDPOINT.to_string(), model: DEFAULT_MODEL.to_string(), key: String::new() }
    }
}

/// The key is never printed, logged or shown.
impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("endpoint", &self.endpoint)
            .field("model", &self.model)
            .field("key", &if self.key.is_empty() { "(none)" } else { "(set)" })
            .finish()
    }
}

impl Config {
    /// The chat completions address: the endpoint with `/chat/completions` added unless it ends
    /// with it already. Refused unless it is `https://`, or `http://` to this computer (a key sent
    /// in the clear to another machine could be read on the way).
    pub fn url(&self) -> Result<String, Error> {
        let base = self.endpoint.trim().trim_end_matches('/');
        if base.is_empty() {
            return Err(Error::Setup("no endpoint is set".into()));
        }
        if base.len() > MAX_SETTING || base.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '\\') {
            return Err(Error::Setup(format!("the endpoint {base:?} is not an address")));
        }
        let rest = if let Some(r) = base.strip_prefix("https://") {
            r
        } else if let Some(r) = base.strip_prefix("http://") {
            if !loopback(r) {
                return Err(Error::Setup(format!("the endpoint {base:?} must be https:// (http:// only to this computer)")));
            }
            r
        } else {
            return Err(Error::Setup(format!("the endpoint {base:?} must start with https://")));
        };
        if rest.is_empty() || rest.starts_with('/') {
            return Err(Error::Setup(format!("the endpoint {base:?} names no server")));
        }
        if base.ends_with("/chat/completions") { Ok(base.to_string()) } else { Ok(format!("{base}/chat/completions")) }
    }

    /// The model name, checked.
    pub fn model(&self) -> Result<&str, Error> {
        let m = self.model.trim();
        if m.is_empty() {
            return Err(Error::Setup("no model is set".into()));
        }
        if m.len() > MAX_SETTING || m.chars().any(char::is_control) {
            return Err(Error::Setup("the model name is not valid".into()));
        }
        Ok(m)
    }

    /// The key, checked: printable ASCII without spaces or quotes, nothing that could end the
    /// header line curl reads it from. Empty is allowed (a local server needs none).
    pub fn key(&self) -> Result<&str, Error> {
        let k = self.key.trim();
        if k.len() > MAX_SETTING || !k.chars().all(|c| c.is_ascii_graphic() && c != '"' && c != '\\') {
            return Err(Error::Setup("the API key holds characters an API key does not have".into()));
        }
        Ok(k)
    }

    /// Whether requests go to this computer (a local server, which may need no key).
    pub fn is_local(&self) -> bool {
        let e = self.endpoint.trim();
        e.strip_prefix("http://").or_else(|| e.strip_prefix("https://")).is_some_and(loopback)
    }

    /// The endpoint's server name, for the panel (`openrouter.ai`).
    pub fn host(&self) -> String {
        let e = self.endpoint.trim();
        let rest = e.strip_prefix("https://").or_else(|| e.strip_prefix("http://")).unwrap_or(e);
        rest.split('/').next().unwrap_or_default().to_string()
    }
}

/// Whether the address after `http://` names this computer.
fn loopback(rest: &str) -> bool {
    let host_port = rest.split('/').next().unwrap_or_default();
    let host = if let Some(v6) = host_port.strip_prefix('[') {
        v6.split(']').next().unwrap_or_default()
    } else {
        host_port.split(':').next().unwrap_or_default()
    };
    matches!(host.to_ascii_lowercase().as_str(), "localhost" | "127.0.0.1" | "::1")
}

/// Why a request got no reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The endpoint, model or key in the settings can't be used.
    Setup(String),
    /// No key is set for an endpoint that needs one.
    NoKey,
    /// The request did not reach the server or got no answer (curl's message).
    Fetch(String),
    /// The server answered with an error: its HTTP status and message.
    Http { status: u16, message: String },
    /// The answer is not a chat completion.
    BadReply(String),
    /// The request was stopped.
    Cancelled,
    /// This build can't send requests (the browser).
    Unavailable,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Setup(e) => write!(f, "{e}"),
            Error::NoKey => write!(f, "no API key is set (assistant settings, or {KEY_VAR})"),
            Error::Fetch(e) => write!(f, "the request failed: {e}"),
            Error::Http { status, message } if message.is_empty() => write!(f, "the server answered HTTP {status}"),
            Error::Http { status, message } => write!(f, "the server answered HTTP {status}: {message}"),
            Error::BadReply(e) => write!(f, "the answer could not be read: {e}"),
            Error::Cancelled => write!(f, "stopped"),
            Error::Unavailable => write!(f, "this build of FrameCraft cannot reach an AI endpoint"),
        }
    }
}

impl std::error::Error for Error {}

/// What a server answered: its HTTP status and body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Sends a request: [`Curl`] on the desktop, a fake in tests.
pub trait Transport: Send + Sync {
    /// POST the JSON `body` to `url` with `key` as its bearer token (none when empty), and return
    /// what the server answered, at most [`MAX_REPLY`] bytes; stop with [`Error::Cancelled`] when
    /// `cancel` is set.
    fn post(&self, url: &str, key: &str, body: &[u8], cancel: &AtomicBool) -> Result<Response, Error>;
}

/// No transport: the browser, tests, a window without a host transport.
pub struct NoTransport;

impl Transport for NoTransport {
    fn post(&self, _url: &str, _key: &str, _body: &[u8], _cancel: &AtomicBool) -> Result<Response, Error> {
        Err(Error::Unavailable)
    }
}
