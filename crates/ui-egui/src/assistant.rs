//! The assistant: a conversation, in the panel at the window's right edge, with a model behind an
//! OpenAI-compatible endpoint (DeepSeek V4.1 Flash on OpenRouter unless the settings name
//! another). It works on the job through FrameCraft's own commands: the model calls the tool
//! [`TOOL`] with a command id and its params, the window runs the command exactly as a menu would
//! (an edit is one undo step) and sends the result back, until the model answers in text.
//!
//! The instructions list every command with its params doc, so the model can use all of them.
//! A command that reads or writes a file, or closes a job without saving, runs only once the
//! person allows it ([`asks_first`]). The host plugs in the [`Transport`] (the desktop app's runs
//! the system curl); tests use a fake, and a window without one says it can't reach an endpoint.
//! Requests run on a worker thread the window polls every frame.

use std::sync::Arc;
use std::time::Duration;

use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Color32, CornerRadius, FontId, Frame, Key, KeyboardShortcut, Layout, Margin, Modifiers, RichText, ScrollArea, Stroke, TextEdit, Vec2,
};
use framecraft_assistant::{Chat, Pending, Reply, Role, Tool, ToolCall};
pub use framecraft_assistant::{Config, DEFAULT_ENDPOINT, DEFAULT_MODEL, Error as AiError, KEY_VAR, NoTransport, Transport};
use framecraft_engine::{all_commands, find_command};
use serde_json::{Value, json};

use crate::FrameApp;
use crate::i18n::{tr, trf};

/// The one tool the model is offered: run a FrameCraft command.
pub const TOOL: &str = "run_command";
/// Requests one message may lead to: a reply that calls commands is answered and asked again, up
/// to this many times, so a model that keeps calling can't run on (and cost) without end.
pub const MAX_ROUNDS: usize = 40;
/// The conversation sent is cut to about this much text, the oldest exchanges first.
const MAX_CHAT: usize = 512 * 1024;
/// A command's result is cut to this many bytes before it goes to the model.
const MAX_RESULT: usize = 24 * 1024;
/// The most tokens one answer may take on OpenRouter (reasoning included), so a model can't run on.
pub const MAX_TOKENS: u32 = 16_384;
/// The message box's widget id.
pub const INPUT_ID: &str = "assistant-input";
/// The longest message the person can send.
pub const MAX_INPUT: usize = 32 * 1024;
/// How deep [`asks_first`] looks into batches of batches.
const MAX_NESTING: usize = 8;
/// The result a call gets when the person said no.
const DECLINED: &str = "Not run: the person declined to run this command.";
/// The result calls get when the person stopped the assistant before they ran.
const STOPPED: &str = "Not run: the person stopped the assistant.";

/// A command the model asked for that waits for the person's yes or no.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub call: ToolCall,
    pub command: String,
    pub params: Value,
}

/// The settings window's fields while it is open.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SettingsForm {
    pub endpoint: String,
    pub model: String,
    pub key: String,
    pub show_key: bool,
    /// Why Save was refused.
    pub error: Option<String>,
}

/// The assistant's state: its settings, the conversation and the request on its way.
pub struct Assistant {
    /// The endpoint, model and key from the settings.
    pub config: Config,
    /// The key in [`KEY_VAR`], used instead of the settings' when set.
    pub env_key: Option<String>,
    pub transport: Arc<dyn Transport>,
    pub chat: Chat,
    /// What the person is typing.
    pub input: String,
    pending: Option<Pending>,
    /// The command waiting for the person's yes or no; the calls after it wait too.
    pub ask: Option<Ask>,
    /// Requests made since the person's last message.
    rounds: usize,
    /// Why the last request got no answer, or why the assistant stopped.
    pub error: Option<String>,
    /// The settings window, when open.
    pub settings: Option<SettingsForm>,
    /// Tokens and price of the conversation so far, as the server counts them.
    pub tokens: u64,
    pub cost: f64,
    /// Scroll the conversation to its end at the next frame.
    scroll: bool,
    /// The message box had the keyboard focus in the last frame.
    focused: bool,
}

impl Default for Assistant {
    fn default() -> Self {
        Assistant {
            config: Config::default(),
            env_key: None,
            transport: Arc::new(NoTransport),
            chat: Chat::default(),
            input: String::new(),
            pending: None,
            ask: None,
            rounds: 0,
            error: None,
            settings: None,
            tokens: 0,
            cost: 0.0,
            scroll: false,
            focused: false,
        }
    }
}

impl Assistant {
    /// Whether a request is on its way or a command waits for an answer.
    pub fn busy(&self) -> bool {
        self.pending.is_some() || self.ask.is_some()
    }

    /// Whether a request is on its way.
    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    /// The settings with the key that is used: [`KEY_VAR`]'s when set.
    pub fn effective(&self) -> Config {
        let mut c = self.config.clone();
        if let Some(k) = self.env_key.as_ref().filter(|k| !k.trim().is_empty()) {
            c.key = k.trim().to_string();
        }
        c
    }

    /// Whether requests can go out: a key is set, or the endpoint is on this computer.
    pub fn has_key(&self) -> bool {
        let c = self.effective();
        !c.key.trim().is_empty() || c.is_local()
    }

    /// The state agents can check (`ui.inspect`).
    pub fn inspect(&self) -> Value {
        let last = self.chat.messages.iter().rev().find(|m| m.role == Role::Assistant && !m.content.is_empty()).map(|m| m.content.clone());
        json!({
            "endpoint": self.config.endpoint,
            "model": self.config.model,
            "hasKey": self.has_key(),
            "keyFrom": if self.env_key.as_ref().is_some_and(|k| !k.trim().is_empty()) { "environment" } else if self.config.key.trim().is_empty() { "none" } else { "settings" },
            "busy": self.busy(),
            "waiting": self.waiting(),
            "messages": self.chat.messages.len(),
            "rounds": self.rounds,
            "last": last,
            "error": self.error,
            "ask": self.ask.as_ref().map(|a| json!({"command": a.command, "params": a.params})),
            "input": self.input,
            "inputFocused": self.focused,
            "settings": self.settings.is_some(),
            "tokens": self.tokens,
            "cost": self.cost,
        })
    }

    /// The conversation as it is sent (without the instructions), for `assistant.inspect`.
    pub fn transcript(&self) -> Value {
        Value::Array(self.chat.messages.iter().map(framecraft_assistant::Message::to_json).collect())
    }
}

/// Send the person's `text` and start the request. Refused while the assistant is busy.
pub fn send(app: &mut FrameApp, text: &str) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("the message is empty".into());
    }
    if app.assistant.busy() {
        return Err("the assistant is still working on the last message".into());
    }
    if text.len() > MAX_INPUT {
        return Err(format!("the message is longer than {MAX_INPUT} bytes"));
    }
    let a = &mut app.assistant;
    a.chat.push_user(text);
    a.chat.trim(MAX_CHAT);
    a.rounds = 0;
    a.error = None;
    a.scroll = true;
    request(app);
    Ok(())
}

/// Send the conversation as it stands.
fn request(app: &mut FrameApp) {
    let a = &app.assistant;
    let config = a.effective();
    let model = config.model.trim().to_string();
    let mut body = a.chat.request(&model, &instructions(&today()), &tools());
    // OpenRouter takes `max_tokens` for every model; OpenAI's reasoning models refuse it, so other
    // endpoints get none.
    if config.host() == "openrouter.ai" {
        body["max_tokens"] = json!(MAX_TOKENS);
    }
    app.assistant.pending = Some(framecraft_assistant::start(Arc::clone(&app.assistant.transport), config, body));
}

/// Take the reply if it has come, and run the commands it calls. Every frame.
pub fn poll(app: &mut FrameApp, ctx: &egui::Context) {
    let Some(p) = &app.assistant.pending else { return };
    let Some(result) = p.poll() else {
        ctx.request_repaint_after(Duration::from_millis(100));
        return;
    };
    app.assistant.pending = None;
    ctx.request_repaint();
    match result {
        Ok(reply) => answered(app, &reply),
        Err(AiError::Cancelled) => {}
        Err(e) => app.assistant.error = Some(shown(&e)),
    }
}

fn answered(app: &mut FrameApp, reply: &Reply) {
    let a = &mut app.assistant;
    if let Some(u) = reply.usage {
        a.tokens = a.tokens.saturating_add(u.prompt_tokens).saturating_add(u.completion_tokens);
        a.cost += u.cost.unwrap_or(0.0);
    }
    a.chat.push_reply(reply);
    a.scroll = true;
    if !reply.message.tool_calls.is_empty() {
        proceed(app);
    } else if reply.message.content.trim().is_empty() {
        a.error = Some(
            if reply.finish == "length" {
                tr("The answer was cut short: it reached the model's length limit.")
            } else {
                tr("The model answered nothing.")
            }
            .to_string(),
        );
    }
}

/// Run the calls of the last reply that have no result yet, in order, until one must be asked
/// about; when all have one, ask the model again.
fn proceed(app: &mut FrameApp) {
    for call in app.assistant.chat.unanswered() {
        let content = match parse_call(&call) {
            Err(e) => result_text(Err(e)),
            Ok((command, params)) if asks_first(&command, &params) => {
                app.assistant.ask = Some(Ask { call, command, params });
                return;
            }
            Ok((command, params)) => result_text(app.run(&command, params)),
        };
        app.assistant.chat.push_tool_result(&call.id, &content);
    }
    app.assistant.rounds += 1;
    if app.assistant.rounds >= MAX_ROUNDS {
        app.assistant.error = Some(trf("Stopped after {count} steps without a final answer. Send a message to go on.", &[("count", &MAX_ROUNDS)]));
        return;
    }
    request(app);
}

/// The person's answer to the command waiting: run it (`allow`) or not, then go on.
pub fn decide(app: &mut FrameApp, allow: bool) -> Result<(), String> {
    let Some(ask) = app.assistant.ask.take() else { return Err("no command is waiting for an answer".into()) };
    let content = if allow { result_text(app.run(&ask.command, ask.params)) } else { DECLINED.to_string() };
    app.assistant.chat.push_tool_result(&ask.call.id, &content);
    app.assistant.scroll = true;
    proceed(app);
    Ok(())
}

/// Stop: the request on its way is cancelled and the commands not yet run never run.
pub fn stop(app: &mut FrameApp) {
    let a = &mut app.assistant;
    if let Some(p) = a.pending.take() {
        p.cancel();
    }
    a.ask = None;
    a.chat.close_calls(STOPPED);
}

/// Start a new conversation.
pub fn clear(app: &mut FrameApp) {
    stop(app);
    let a = &mut app.assistant;
    a.chat = Chat::default();
    a.error = None;
    a.rounds = 0;
    a.tokens = 0;
    a.cost = 0.0;
}

/// The command and params of a call of [`TOOL`].
pub fn parse_call(call: &ToolCall) -> Result<(String, Value), String> {
    if call.name != TOOL {
        return Err(format!("unknown tool `{}`: the only tool is {TOOL}", call.name));
    }
    let text = if call.arguments.trim().is_empty() { "{}" } else { call.arguments.as_str() };
    let args: Value = serde_json::from_str(text).map_err(|e| format!("the arguments are not JSON ({e})"))?;
    let command = args.get("command").and_then(Value::as_str).map(str::trim).filter(|c| !c.is_empty()).ok_or("no `command` was given")?;
    // `app.quit` is the window's own, not the engine's: the assistant can't close the window.
    if find_command(command).is_none() {
        return Err(format!("unknown command `{command}` (the instructions list them all)"));
    }
    let params = match args.get("params") {
        None | Some(Value::Null) => json!({}),
        // Some models write the params out as a JSON text.
        Some(Value::String(s)) => serde_json::from_str::<Value>(s).ok().filter(Value::is_object).ok_or("`params` must be an object")?,
        Some(v) if v.is_object() => v.clone(),
        Some(_) => return Err("`params` must be an object".into()),
    };
    Ok((command.to_string(), params))
}

/// Whether the person must allow command `command` first: it reads or writes a file on disk (it
/// takes a `path`), or closes a job without saving it; for a batch, any of its steps.
pub fn asks_first(command: &str, params: &Value) -> bool {
    asks_first_at(command, params, 0)
}

fn asks_first_at(command: &str, params: &Value, depth: usize) -> bool {
    if depth > MAX_NESTING {
        return true;
    }
    if params.get("path").is_some_and(|p| !p.is_null()) {
        return true;
    }
    if command == "file.close" && params.get("discard").is_some_and(|d| !matches!(d, Value::Null | Value::Bool(false))) {
        return true;
    }
    if command == "command.batch" {
        let steps = params.get("commands").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        return steps.iter().any(|s| {
            let id = s.get("command").and_then(Value::as_str).unwrap_or_default();
            asks_first_at(id, s.get("params").unwrap_or(&Value::Null), depth + 1)
        });
    }
    false
}

/// What a command returned, as the model reads it: `{"ok": true, "result": …}` or `{"ok": false,
/// "error": …}`, cut to [`MAX_RESULT`] bytes.
pub fn result_text(result: Result<Value, String>) -> String {
    let v = match result {
        Ok(v) => json!({"ok": true, "result": v}),
        Err(e) => json!({"ok": false, "error": e}),
    };
    let text = v.to_string();
    if text.len() <= MAX_RESULT {
        return text;
    }
    let mut end = MAX_RESULT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{} …(cut: {} more bytes; ask for less, e.g. one item)", text.get(..end).unwrap_or_default(), text.len() - end)
}

/// The tool on offer: [`TOOL`], whose `command` is one of the engine's command ids.
pub fn tools() -> Vec<Tool> {
    let ids: Vec<&str> = all_commands().iter().map(|c| c.id).collect();
    vec![Tool {
        name: TOOL.to_string(),
        description:
            "Run one FrameCraft command, exactly as the menus do, and get its JSON result. The instructions list every command with its params."
                .to_string(),
        parameters: json!({
            "type": "object",
            "properties": {
                "command": {"type": "string", "enum": ids, "description": "The command's id, e.g. position.add"},
                "params": {"type": "object", "description": "The command's params as its entry in the list names them; {} for none"}
            },
            "required": ["command"]
        }),
    }]
}

/// Today's date (UTC), for the instructions: a delivery "in two weeks" needs it.
fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    i64::try_from(secs).ok().and_then(|s| chrono::DateTime::from_timestamp(s, 0)).map_or_else(String::new, |d| d.date_naive().to_string())
}

/// The instructions sent before the conversation: what FrameCraft and a job are, how to work, and
/// every command with its params. They are English, whatever the interface language; the model
/// answers in the person's.
pub fn instructions(today: &str) -> String {
    let mut s = String::from(
        "You are the assistant inside FrameCraft, a desktop program for designing, calculating and pricing windows, doors and \
facades built from profile systems (aluminium, PVC, wood, steel). You work for the person using it, on the job open in the \
window (in Italian a job is a \"commessa\").\n\n\
A job holds general data (code, description, notes, customer, site, dates, type, status, the pricing percentages and the saw \
allowances) and positions (items): each a window or door with a width and height in millimetres, a quantity, a series of \
profiles, colours, glass, and a style: the frame split by mullions (vertical) and transoms (horizontal) into lights, each one \
fixed glass or an opening sash. The calculation gives the bill of materials, the cutting list, the glass, the hardware, the \
bar optimisation and the costs; the printouts are PDF files.\n\n\
How to work:\n\
- You act only through the tool run_command, which runs one FrameCraft command exactly as the menus do and returns its JSON \
result. The commands are listed below as `id label: params`; a * after the id marks a command that changes the job, each \
one undo step that edit.undo takes back.\n\
- Look before you change: job.info, position.list, position.info and style.info say what is there. Take series, colour, \
glass and other codes from the catalog (catalog.info, database.series, database.colours, database.glasses); never invent one.\n\
- Position and style commands act on the selected position when `id` is left out; position.add selects the new one. Cell \
paths address parts of a style: \"\" is the whole style, \"0\" its first part, \"0.1\" the second part of that.\n\
- Lengths are millimetres, angles degrees, prices in the catalog's currency. Dates are YYYY-MM-DD.\n\
- Several edits that belong together can go in one command.batch: one undo step.\n\
- When a command fails, read its error, correct the params and try again, or say what stopped you.\n\
- A command that reads or writes a file (it takes a `path`) runs only after the person allows it: use one only when asked.\n\
- Don't delete positions, close jobs or change the catalog unless the person asks you to.\n\
- After changing the job, say in a sentence or two what you changed. Answer in the person's language; be brief, plain \
text, no tables.\n",
    );
    if !today.is_empty() {
        s.push_str(&format!("\nToday is {today}.\n"));
    }
    s.push_str("\nCommands:\n");
    for c in all_commands() {
        let star = if c.history { "*" } else { "" };
        s.push_str(&format!("{}{star} {}: {}\n", c.id, c.label, c.params));
    }
    s
}

/// An error for the panel, in the interface language.
pub fn shown(e: &AiError) -> String {
    match e {
        AiError::NoKey => trf("No API key is set: enter one in the assistant's settings (or set {var}).", &[("var", &KEY_VAR)]),
        AiError::Unavailable => tr("This build of FrameCraft cannot reach an AI endpoint.").to_string(),
        AiError::Http { status: 401, message } => trf("The endpoint refused the API key ({message}).", &[("message", message)]),
        other => trf("The assistant got no answer: {error}", &[("error", other)]),
    }
}

/// The settings window's Save: take its fields as the settings.
pub fn save_settings(app: &mut FrameApp, form: &SettingsForm) -> Result<(), String> {
    let c = Config { endpoint: form.endpoint.trim().to_string(), model: form.model.trim().to_string(), key: form.key.trim().to_string() };
    c.url().map_err(|e| shown(&e))?;
    c.model().map_err(|e| shown(&e))?;
    c.key().map_err(|e| shown(&e))?;
    app.assistant.config = c;
    app.assistant.error = None;
    Ok(())
}

// ----------------------------------------------------------------------------------------------
// The panel

/// The assistant panel: the conversation, the command waiting for an answer, and the box to write
/// in.
pub fn show(app: &mut FrameApp, ui: &mut egui::Ui) {
    let t = app.tokens.clone();
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Assistant")).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button(tr("Settings…")).on_hover_text(tr("Endpoint, model and API key")).clicked() {
                open_settings(app);
            }
            if ui.add_enabled(!app.assistant.chat.messages.is_empty(), egui::Button::new(tr("New chat")).small()).clicked() {
                clear(app);
            }
        });
    });
    let model = app.assistant.config.model.trim();
    ui.label(RichText::new(format!("{model} · {}", app.assistant.config.host())).small().color(t.muted))
        .on_hover_text(app.assistant.config.endpoint.as_str());
    ui.separator();
    egui::Panel::bottom("assistant-input").resizable(false).show(ui, |ui| input(app, ui));
    let scroll = std::mem::take(&mut app.assistant.scroll);
    let mut area = ScrollArea::vertical().id_salt("assistant-chat").auto_shrink([false, false]).stick_to_bottom(true);
    if scroll {
        area = area.vertical_scroll_offset(f32::MAX);
    }
    area.show(ui, |ui| conversation(app, ui));
}

/// Open the settings window with the settings as they are.
pub fn open_settings(app: &mut FrameApp) {
    let c = &app.assistant.config;
    app.assistant.settings =
        Some(SettingsForm { endpoint: c.endpoint.clone(), model: c.model.clone(), key: c.key.clone(), show_key: false, error: None });
}

fn conversation(app: &mut FrameApp, ui: &mut egui::Ui) {
    let t = app.tokens.clone();
    if app.assistant.chat.messages.is_empty() {
        ui.add_space(6.0);
        ui.label(
            RichText::new(tr("Ask the assistant to change the job: add items, set the customer, split a window, calculate or price it."))
                .color(t.muted),
        );
        if !app.assistant.has_key() {
            ui.add_space(6.0);
            ui.label(RichText::new(trf("It needs an API key for {host}.", &[("host", &app.assistant.config.host())])).color(t.muted));
            if ui.button(tr("Set the API key…")).clicked() {
                open_settings(app);
            }
        }
    }
    let messages = app.assistant.chat.messages.clone();
    for (i, m) in messages.iter().enumerate() {
        match m.role {
            Role::User => bubble(ui, &t, &m.content, true),
            Role::Assistant => {
                if !m.content.trim().is_empty() {
                    bubble(ui, &t, &m.content, false);
                }
                for call in &m.tool_calls {
                    let result =
                        messages.iter().skip(i + 1).find(|r| r.tool_call_id.as_deref() == Some(call.id.as_str())).map(|r| r.content.as_str());
                    call_line(ui, &t, (i, call), result);
                }
            }
            Role::Tool | Role::System => {}
        }
    }
    if let Some(ask) = app.assistant.ask.clone() {
        let mut answer = None;
        Frame::new().stroke(Stroke::new(1.0, t.accent)).corner_radius(CornerRadius::same(6)).inner_margin(Margin::same(8)).show(ui, |ui| {
            ui.label(RichText::new(tr("The assistant wants to run:")).strong());
            ui.label(command_label(&ask.command));
            ui.label(RichText::new(params_text(&ask.params)).monospace().small().color(t.muted));
            ui.horizontal(|ui| {
                if ui.button(tr("Allow")).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr("Don't allow")).clicked() {
                    answer = Some(false);
                }
            });
        });
        if let Some(allow) = answer {
            let _ = decide(app, allow);
        }
    }
    if app.assistant.waiting() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new(tr("Thinking…")).color(t.muted));
        });
    }
    if let Some(e) = &app.assistant.error {
        ui.add_space(4.0);
        ui.label(RichText::new(e.as_str()).color(t.error));
    }
}

/// A message: the person's on the right in the accent's tint, the assistant's on the left.
fn bubble(ui: &mut egui::Ui, t: &crate::theme::Tokens, text: &str, mine: bool) {
    let fill = if mine { t.accent.gamma_multiply(0.18) } else { t.canvas };
    let layout = if mine { Layout::top_down(Align::Max) } else { Layout::top_down(Align::Min) };
    ui.with_layout(layout, |ui| {
        let max = (ui.available_width() * 0.92).max(80.0);
        Frame::new().fill(fill).stroke(Stroke::new(1.0, t.border)).corner_radius(CornerRadius::same(6)).inner_margin(Margin::symmetric(8, 6)).show(
            ui,
            |ui| {
                ui.set_max_width(max);
                ui.label(styled(ui, text, t.text));
            },
        );
    });
    ui.add_space(4.0);
}

/// A command the assistant ran: its name, • when it worked or a red × when it failed (the
/// interface font has no check marks), and its params and result to unfold.
/// `at` is the message's index: servers may reuse call ids from one exchange to the next.
fn call_line(ui: &mut egui::Ui, t: &crate::theme::Tokens, (at, call): (usize, &ToolCall), result: Option<&str>) {
    let (command, params) = parse_call(call).unwrap_or_else(|_| (call.name.clone(), Value::Null));
    let parsed: Option<Value> = result.and_then(|r| serde_json::from_str(r).ok());
    let ok = parsed.as_ref().and_then(|v| v.get("ok")).and_then(Value::as_bool);
    let (mark, color) = match (result, ok) {
        (None, _) => ("…", t.muted),
        (Some(_), Some(true)) => ("•", t.muted),
        (Some(_), _) => ("×", t.error),
    };
    let header = RichText::new(format!("{mark} {}", command_label(&command))).small().color(color);
    egui::CollapsingHeader::new(header).id_salt(("assistant-call", at, call.id.as_str())).default_open(false).show(ui, |ui| {
        ui.label(RichText::new(&command).monospace().small().color(t.muted));
        if !params.is_null() {
            ui.label(RichText::new(params_text(&params)).monospace().small().color(t.muted));
        }
        if let Some(r) = result {
            let shown = match parsed.as_ref() {
                Some(v) if ok == Some(true) => v.get("result").map(params_text).unwrap_or_default(),
                Some(v) => v.get("error").and_then(Value::as_str).unwrap_or(r).to_string(),
                None => r.to_string(),
            };
            let shown: String = if shown.chars().count() > 600 { format!("{}…", shown.chars().take(600).collect::<String>()) } else { shown };
            ui.label(RichText::new(shown).monospace().small().color(if ok == Some(true) { t.muted } else { t.error }));
        }
    });
}

/// A command by its label in the interface language, else its id.
fn command_label(id: &str) -> String {
    find_command(id).map_or_else(|| id.to_string(), |c| tr(c.label).trim_end_matches('…').to_string())
}

/// Params for the panel: compact JSON, `{}` left out.
fn params_text(v: &Value) -> String {
    match v {
        Value::Object(o) if o.is_empty() => String::new(),
        other => other.to_string(),
    }
}

/// The box to write in, with Send (Enter) or Stop. Shift+Enter starts a new line.
fn input(app: &mut FrameApp, ui: &mut egui::Ui) {
    let t = app.tokens.clone();
    ui.add_space(4.0);
    let busy = app.assistant.busy();
    let edit = TextEdit::multiline(&mut app.assistant.input)
        .id(egui::Id::unique(INPUT_ID))
        .hint_text(tr("Message the assistant (Enter sends, Shift+Enter a new line)"))
        .desired_rows(3)
        .desired_width(f32::INFINITY)
        .char_limit(MAX_INPUT)
        .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
    let r = ui.add(edit);
    // The box's own focus, not `Response::has_focus`, which is also false while the window is not
    // the system's active one: keys sent over the control channel then still reach the box (and
    // it takes them), so Enter must send there too.
    app.assistant.focused = ui.memory(|m| m.has_focus(r.id));
    // The key event's own modifiers: Shift+Enter is a new line, plain Enter sends.
    let enter = app.assistant.focused
        && ui.input(|i| {
            i.events.iter().any(|e| matches!(e, egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if modifiers.is_none()))
        });
    ui.horizontal(|ui| {
        if busy {
            if ui.button(tr("Stop")).clicked() {
                stop(app);
            }
        } else {
            let can = !app.assistant.input.trim().is_empty();
            if (ui.add_enabled(can, egui::Button::new(tr("Send"))).clicked() || (enter && can)) && submit(app).is_ok() {
                r.request_focus();
            }
        }
        if app.assistant.tokens > 0 {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let used = if app.assistant.cost > 0.0 {
                    format!("{} tok · ${:.4}", app.assistant.tokens, app.assistant.cost)
                } else {
                    format!("{} tok", app.assistant.tokens)
                };
                ui.label(RichText::new(used).small().color(t.muted));
            });
        }
    });
    ui.add_space(2.0);
}

/// Send what is in the box and empty it.
pub fn submit(app: &mut FrameApp) -> Result<(), String> {
    let text = app.assistant.input.clone();
    send(app, &text)?;
    app.assistant.input.clear();
    Ok(())
}

/// The assistant's settings window: endpoint, model and API key.
pub fn settings_window(app: &mut FrameApp, ctx: &egui::Context) {
    let Some(mut form) = app.assistant.settings.clone() else { return };
    let t = app.tokens.clone();
    let mut open = true;
    let mut action = None;
    egui::Window::new(tr("Assistant settings"))
        .collapsible(false)
        .resizable(false)
        .default_width(460.0)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .open(&mut open)
        .show(ctx, |ui| {
            egui::Grid::new("assistant-settings").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label(tr("Endpoint"));
                ui.add(TextEdit::singleline(&mut form.endpoint).desired_width(320.0).hint_text(DEFAULT_ENDPOINT));
                ui.end_row();
                ui.label(tr("Model"));
                ui.add(TextEdit::singleline(&mut form.model).desired_width(320.0).hint_text(DEFAULT_MODEL));
                ui.end_row();
                ui.label(tr("API key"));
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut form.key).password(!form.show_key).desired_width(250.0));
                    ui.checkbox(&mut form.show_key, tr("Show"));
                });
                ui.end_row();
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr("Any OpenAI-compatible endpoint works: OpenRouter, OpenAI, or a server on this computer (http://localhost…)."))
                    .small()
                    .color(t.muted),
            );
            ui.label(RichText::new(tr("The key is kept in FrameCraft's settings file in your user folder.")).small().color(t.muted));
            if app.assistant.env_key.as_ref().is_some_and(|k| !k.trim().is_empty()) {
                ui.label(RichText::new(trf("The key in {var} is used instead.", &[("var", &KEY_VAR)])).small().color(t.muted));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button(tr("Save")).clicked() {
                    action = Some(true);
                }
                if ui.button(tr("Cancel")).clicked() {
                    action = Some(false);
                }
                if ui.button(tr("OpenRouter defaults")).on_hover_text(format!("{DEFAULT_ENDPOINT} · {DEFAULT_MODEL}")).clicked() {
                    form.endpoint = DEFAULT_ENDPOINT.to_string();
                    form.model = DEFAULT_MODEL.to_string();
                }
            });
            if let Some(e) = &form.error {
                ui.label(RichText::new(e.as_str()).color(t.error));
            }
        });
    match action {
        Some(true) => match save_settings(app, &form) {
            Ok(()) => app.assistant.settings = None,
            Err(e) => {
                form.error = Some(e);
                app.assistant.settings = Some(form);
            }
        },
        Some(false) => app.assistant.settings = None,
        None if !open => app.assistant.settings = None,
        None => app.assistant.settings = Some(form),
    }
}

/// `text` with light Markdown shown as text: `**bold**`, `` `code` ``, `# headings` in bold and
/// `- ` or `* ` bullets as •.
pub fn styled(ui: &egui::Ui, text: &str, color: Color32) -> LayoutJob {
    let body = FontId::proportional(ui.style().text_styles.get(&egui::TextStyle::Body).map_or(13.0, |f| f.size));
    let mono = FontId::monospace(body.size * 0.92);
    let mut job = LayoutJob::default();
    let plain = TextFormat { font_id: body.clone(), color, ..Default::default() };
    let strong = TextFormat { color: strong_color(color), ..plain.clone() };
    for (n, raw) in text.trim().lines().enumerate() {
        if n > 0 {
            job.append("\n", 0.0, plain.clone());
        }
        let (line, heading) = match raw.trim_start().strip_prefix('#') {
            Some(h) => (h.trim_start_matches('#').trim_start(), true),
            None => (raw, false),
        };
        let line = match line.trim_start().strip_prefix("- ").or_else(|| line.trim_start().strip_prefix("* ")) {
            Some(rest) => {
                let indent = line.len() - line.trim_start().len();
                job.append(&format!("{}• ", " ".repeat(indent)), 0.0, plain.clone());
                rest
            }
            None => line,
        };
        let mut bold = heading;
        for (k, part) in line.split("**").enumerate() {
            if k > 0 {
                bold = !bold || heading;
            }
            for (j, piece) in part.split('`').enumerate() {
                if piece.is_empty() {
                    continue;
                }
                let fmt = if j % 2 == 1 {
                    TextFormat { font_id: mono.clone(), color, background: color.gamma_multiply(0.08), ..Default::default() }
                } else if bold {
                    strong.clone()
                } else {
                    plain.clone()
                };
                job.append(piece, 0.0, fmt);
            }
        }
    }
    job
}

/// Bold has no font of its own among the bundled faces: it is drawn in the strong text colour.
fn strong_color(color: Color32) -> Color32 {
    if color.r() as u16 + color.g() as u16 + color.b() as u16 > 384 { Color32::WHITE } else { Color32::BLACK }
}

#[cfg(test)]
#[path = "assistant_tests.rs"]
mod tests;
