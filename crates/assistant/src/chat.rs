//! The conversation, the request built from it and the reply read back, in the shape OpenAI's
//! chat completions API gives them (which OpenRouter and local servers follow).

use serde_json::{Map, Value, json};

use crate::Error;

/// The largest answer read from a server.
pub const MAX_REPLY: u64 = 16 * 1024 * 1024;
/// Text kept from one message (a reply's or a tool result's); longer text is cut.
const MAX_TEXT: usize = 1024 * 1024;
/// Tool calls taken from one reply; past these the reply is refused.
const MAX_CALLS: usize = 64;
/// The longest tool name taken.
const MAX_NAME: usize = 128;
/// How much of an error body is kept.
const MAX_ERROR: usize = 400;
/// The fields of a reply's message sent back with it as they came: the model's reasoning, which
/// some models must see again to go on after a tool call.
const ECHOED: [&str; 3] = ["reasoning", "reasoning_content", "reasoning_details"];

/// Who wrote a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool => "tool",
        }
    }
}

/// A tool the model asked to be called: its name and its arguments, a JSON text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    /// The id its result must name.
    pub id: String,
    pub name: String,
    pub arguments: String,
}

/// One message of the conversation.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub role: Role,
    pub content: String,
    /// The tools an assistant message asks to be called.
    pub tool_calls: Vec<ToolCall>,
    /// The call a tool message answers.
    pub tool_call_id: Option<String>,
    /// What else the server sent in an assistant message (its reasoning), sent back unchanged.
    pub extra: Map<String, Value>,
}

impl Message {
    fn new(role: Role, content: &str) -> Message {
        Message { role, content: cut(content), tool_calls: Vec::new(), tool_call_id: None, extra: Map::new() }
    }

    pub fn user(text: &str) -> Message {
        Message::new(Role::User, text)
    }

    pub fn assistant(text: &str) -> Message {
        Message::new(Role::Assistant, text)
    }

    /// The result of call `id`.
    pub fn tool(id: &str, content: &str) -> Message {
        Message { tool_call_id: Some(id.to_string()), ..Message::new(Role::Tool, content) }
    }

    /// The message as the API takes it.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("role".into(), json!(self.role.name()));
        match self.role {
            Role::Assistant => {
                // An assistant message that only calls tools has no text: `null`, as OpenAI sends.
                let content = if self.content.is_empty() && !self.tool_calls.is_empty() { Value::Null } else { json!(self.content) };
                m.insert("content".into(), content);
                if !self.tool_calls.is_empty() {
                    let calls: Vec<Value> = self
                        .tool_calls
                        .iter()
                        .map(|c| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": c.arguments}}))
                        .collect();
                    m.insert("tool_calls".into(), Value::Array(calls));
                }
                for (k, v) in &self.extra {
                    m.insert(k.clone(), v.clone());
                }
            }
            Role::Tool => {
                m.insert("tool_call_id".into(), json!(self.tool_call_id.clone().unwrap_or_default()));
                m.insert("content".into(), json!(self.content));
            }
            Role::System | Role::User => {
                m.insert("content".into(), json!(self.content));
            }
        }
        Value::Object(m)
    }
}

/// A tool offered to the model: a function with a JSON Schema for its arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

impl Tool {
    pub fn to_json(&self) -> Value {
        json!({"type": "function", "function": {"name": self.name, "description": self.description, "parameters": self.parameters}})
    }
}

/// What a request cost, as the server counts it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Usage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    /// The price, when the server says it (OpenRouter does, in dollars).
    pub cost: Option<f64>,
}

/// The model's answer to a request.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    /// Its message: text, tool calls, or both.
    pub message: Message,
    /// Why it stopped: `stop`, `tool_calls`, `length` (cut short)…
    pub finish: String,
    pub usage: Option<Usage>,
    /// The model that answered, as the server names it.
    pub model: String,
}

impl Reply {
    /// Read a chat completion. A body that names an error gives [`Error::Http`] with status 200
    /// (some servers answer errors that way).
    pub fn parse(body: &[u8]) -> Result<Reply, Error> {
        if body.len() as u64 > MAX_REPLY {
            return Err(Error::BadReply(format!("the answer is larger than {MAX_REPLY} bytes")));
        }
        let v: Value = serde_json::from_slice(body).map_err(|e| Error::BadReply(format!("not JSON ({e})")))?;
        if v.get("error").is_some_and(|e| !e.is_null()) {
            return Err(Error::Http { status: 200, message: error_message(body) });
        }
        let choice = v.get("choices").and_then(Value::as_array).and_then(|c| c.first()).ok_or_else(|| Error::BadReply("no choices".into()))?;
        let msg = choice.get("message").and_then(Value::as_object).ok_or_else(|| Error::BadReply("the choice has no message".into()))?;
        let mut message = Message::assistant(&text_of(msg.get("content")));
        if let Some(calls) = msg.get("tool_calls").and_then(Value::as_array) {
            if calls.len() > MAX_CALLS {
                return Err(Error::BadReply(format!("more than {MAX_CALLS} tool calls")));
            }
            for (i, c) in calls.iter().enumerate() {
                message.tool_calls.push(tool_call(c, i)?);
            }
        }
        for k in ECHOED {
            if let Some(x) = msg.get(k).filter(|x| !x.is_null()) {
                message.extra.insert(k.to_string(), x.clone());
            }
        }
        let finish = choice.get("finish_reason").and_then(Value::as_str).unwrap_or_default().chars().take(64).collect();
        let usage = v.get("usage").and_then(Value::as_object).map(|u| Usage {
            prompt_tokens: u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0),
            completion_tokens: u.get("completion_tokens").and_then(Value::as_u64).unwrap_or(0),
            cost: u.get("cost").and_then(Value::as_f64).filter(|c| c.is_finite() && *c >= 0.0),
        });
        let model = v.get("model").and_then(Value::as_str).unwrap_or_default().chars().take(MAX_NAME).collect();
        Ok(Reply { message, finish, usage, model })
    }
}

/// A message's text: a string, or the text parts of a list of parts; `null` is none.
fn text_of(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(parts)) => parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join(""),
        _ => String::new(),
    }
}

/// Tool call `i` of a reply. Arguments some servers send as an object are written out as text;
/// a call without an id gets one, so its result can name it.
fn tool_call(c: &Value, i: usize) -> Result<ToolCall, Error> {
    let f = c.get("function").ok_or_else(|| Error::BadReply(format!("tool call {i} has no function")))?;
    let name = f.get("name").and_then(Value::as_str).unwrap_or_default();
    if name.is_empty() || name.len() > MAX_NAME {
        return Err(Error::BadReply(format!("tool call {i} has no valid name")));
    }
    let arguments = match f.get("arguments") {
        Some(Value::String(s)) => s.clone(),
        None | Some(Value::Null) => "{}".to_string(),
        Some(other) => other.to_string(),
    };
    if arguments.len() > MAX_TEXT {
        return Err(Error::BadReply(format!("tool call {i}'s arguments are larger than {MAX_TEXT} bytes")));
    }
    let id = c.get("id").and_then(Value::as_str).filter(|s| !s.is_empty() && s.len() <= MAX_NAME).map_or_else(|| format!("call_{i}"), str::to_string);
    Ok(ToolCall { id, name: name.to_string(), arguments })
}

/// The message in an error body (`{"error": {"message": …}}`, `{"error": "…"}`, `{"message": …}`),
/// else its first characters.
pub fn error_message(body: &[u8]) -> String {
    let from_json = serde_json::from_slice::<Value>(body).ok().and_then(|v| {
        let e = v.get("error").unwrap_or(&v);
        let msg = e.as_str().or_else(|| e.get("message").and_then(Value::as_str))?.to_string();
        // OpenRouter puts the provider's own words under `metadata.raw`.
        let raw = e.get("metadata").and_then(|m| m.get("raw")).and_then(Value::as_str).filter(|r| !r.is_empty() && !msg.contains(*r));
        Some(match raw {
            Some(r) => format!("{msg} ({r})"),
            None => msg,
        })
    });
    let text = from_json.unwrap_or_else(|| String::from_utf8_lossy(body).into_owned());
    let clean: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() > MAX_ERROR { format!("{}…", clean.chars().take(MAX_ERROR).collect::<String>()) } else { clean }
}

/// `text`, cut at [`MAX_TEXT`] bytes on a character boundary.
fn cut(text: &str) -> String {
    if text.len() <= MAX_TEXT {
        return text.to_string();
    }
    let mut end = MAX_TEXT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", text.get(..end).unwrap_or_default())
}

/// A conversation: the messages after the instructions, which are sent anew with every request.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chat {
    pub messages: Vec<Message>,
}

impl Chat {
    pub fn push_user(&mut self, text: &str) {
        self.messages.push(Message::user(text));
    }

    pub fn push_reply(&mut self, reply: &Reply) {
        self.messages.push(reply.message.clone());
    }

    pub fn push_tool_result(&mut self, id: &str, content: &str) {
        self.messages.push(Message::tool(id, content));
    }

    /// The calls of the last assistant message that have no result yet.
    pub fn unanswered(&self) -> Vec<ToolCall> {
        let Some(at) = self.messages.iter().rposition(|m| m.role == Role::Assistant) else { return Vec::new() };
        let answered: Vec<&str> = self.messages.iter().skip(at + 1).filter_map(|m| m.tool_call_id.as_deref()).collect();
        self.messages.get(at).map(|m| m.tool_calls.iter().filter(|c| !answered.contains(&c.id.as_str())).cloned().collect()).unwrap_or_default()
    }

    /// Give every unanswered call the result `note` (the person stopped the assistant), so the
    /// conversation can go on: the API refuses a tool call without its result.
    pub fn close_calls(&mut self, note: &str) {
        for c in self.unanswered() {
            self.push_tool_result(&c.id, note);
        }
    }

    /// The request body: `system` first, then the conversation, with `tools` on offer.
    pub fn request(&self, model: &str, system: &str, tools: &[Tool]) -> Value {
        let mut messages = vec![Message::new(Role::System, system).to_json()];
        messages.extend(self.messages.iter().map(Message::to_json));
        let mut body = json!({"model": model, "messages": messages, "stream": false});
        if !tools.is_empty() {
            body["tools"] = Value::Array(tools.iter().map(Tool::to_json).collect());
            body["tool_choice"] = json!("auto");
        }
        body
    }

    /// Drop the oldest exchanges (each from a person's message to the next) while the conversation
    /// holds more than `max_bytes` of text, keeping the last exchange whole.
    pub fn trim(&mut self, max_bytes: usize) {
        let size = |m: &Message| m.content.len() + m.tool_calls.iter().map(|c| c.arguments.len() + c.name.len()).sum::<usize>();
        while self.messages.iter().map(size).sum::<usize>() > max_bytes {
            // The next exchange starts at the second person's message.
            let Some(next) = self.messages.iter().enumerate().skip(1).find(|(_, m)| m.role == Role::User).map(|(i, _)| i) else { return };
            self.messages.drain(..next);
        }
    }
}
