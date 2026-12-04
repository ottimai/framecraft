//! The control channel's UI-thread side. The desktop app accepts JSON lines on a localhost socket
//! and queues [`ControlRequest`]s; [`background`] runs from every logic callback (it drops
//! requests the transport gave up on and answers state-only ones while the window draws nothing),
//! and [`drain`] answers the rest inside a real frame, so replies and screenshots reflect the
//! drawn window. Methods:
//!
//! - `engine.execute {command, params?}` — run any command, exactly as the CLI does (no dialog opens)
//! - `engine.commands {}` — every command with its label, params doc, menu and shortcut
//! - `document.inspect {}` — the open jobs, the active one's data and the selection
//! - `ui.inspect {}` — the ribbon tab, panels and their rectangles, theme, status line, open form
//!   and canvas rectangle
//! - `ui.pointer {kind: move|click|double|secondary|down|up, x, y | mm: [x, y], shift?, cmd?, alt?}`
//!   — a pointer gesture at window points, or at millimetres of the selected item's style (from
//!   its top left corner) as drawn on the canvas
//! - `ui.key {key, shift?, cmd?, alt?}` — a key pressed and released, as if typed (shortcuts run)
//! - `ui.input {events: [{move|down|up: [x, y], button?} | {key, shift?, alt?, cmd?} | {text}
//!   | {scroll: [dx, dy]} | {leave: true}]}` — raw events for the next frame, as if from the window
//! - `ui.menu.invoke {id}` — a ribbon or menu item exactly like clicking it (a form may open)
//! - `ui.set {tab?, bottom?, tree?, properties?, tables?, assistant?, theme?, language?, form?, formAction?, updateAction?,
//!   assistantInput?, assistantAction?, assistantSettings?}` —
//!   window state (`language`: `en` or `it`, as `app.setLanguage`); `form` sets fields of the open form (`{"width": 900}`), `formAction` is `submit` or
//!   `cancel`; `updateAction` presses a button of the update window (`check`, `install`, `cancel`,
//!   `restart`, `close`; open it with `ui.menu.invoke {"id": "app.checkForUpdates"}`);
//!   `assistantInput` fills the assistant's message box and `assistantAction` presses `send`,
//!   `stop`, `clear` (New chat), `allow` or `deny` (the command waiting), `settings` or
//!   `closeSettings`; `assistantSettings {endpoint?, model?}` changes its settings (the key only
//!   in its window or `FRAMECRAFT_AI_KEY`)
//! - `assistant.inspect {}` — the assistant's state and its conversation as sent to the model
//! - `ui.screenshot {path?}` — a PNG of the window, written to `path` or returned as base64 `data`
//! - `app.quit {discard?}` — quit (asks first about unsaved changes unless `discard`)
//!
//! Gestures and keys queue for the frames that follow (one batch per frame, so a click is a press
//! then a release); a screenshot waits a few frames for them to land.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};

use egui::{Context, Event, Modifiers, PointerButton, Pos2};
use framecraft_engine::file_access::{self, Access};
use framecraft_engine::{all_commands, catalog};
use serde_json::{Value, json};

use crate::{BottomTab, FrameApp, UI_COMMANDS, canvas, forms, ribbon, theme};

pub struct ControlReply {
    pub id: Value,
    pub result: Result<Value, String>,
}

/// Which side has finished a control request.
///
/// The transport and the UI race to settle one request: while it is `Open`, either may cancel it
/// (the transport's timeout) or commit it (the UI's final reply) or, for a request the UI answers
/// at once, start it (`Running`). Once settled or started, the transport can't cancel it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RequestState {
    #[default]
    Open,
    /// The transport stopped waiting: no file may be written and no reply is wanted.
    Cancelled,
    /// The UI wrote the file (if any) and queued the reply before releasing the gate.
    Replied,
    /// The UI started a request it answers at once; a timeout now means "still running, it will
    /// take effect".
    Running,
}

/// The gate the transport's timeout and the UI's final reply share for one request. The final
/// file write and reply happen under it, after rechecking cancellation, so a timeout cannot
/// overtake a written screenshot and a cancellation cannot slip between the check and the write.
/// It is never held across socket I/O.
#[derive(Clone, Default)]
pub struct RequestGate {
    state: Arc<Mutex<RequestState>>,
}

impl RequestGate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn state(&self) -> RequestState {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn is_cancelled(&self) -> bool {
        self.state() == RequestState::Cancelled
    }

    /// Cancel an open request, as the transport's timeout does. Returns the resulting state, so a
    /// timeout that lost the race knows a reply is already queued.
    pub fn cancel_if_open(&self) -> RequestState {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if *state == RequestState::Open {
            *state = RequestState::Cancelled;
        }
        *state
    }

    /// Start a request the UI answers at once, unless the transport already gave up on it: then
    /// it must not run at all.
    pub fn start(&self) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if *state != RequestState::Open {
            return false;
        }
        *state = RequestState::Running;
        true
    }

    /// Run the final commit (file write and reply) only while the request is still open, then mark
    /// it replied before releasing the gate. `None`: it was cancelled and `finish` did not run.
    pub fn commit<T>(&self, finish: impl FnOnce() -> T) -> Option<T> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if *state != RequestState::Open {
            return None;
        }
        let value = finish();
        *state = RequestState::Replied;
        Some(value)
    }
}

pub struct ControlRequest {
    pub id: Value,
    pub method: String,
    pub params: Value,
    pub reply: Sender<ControlReply>,
    /// Shared with the transport, which cancels it when it stops waiting.
    pub state: RequestGate,
}

impl ControlRequest {
    pub fn new(id: Value, method: impl Into<String>, params: Value, reply: Sender<ControlReply>) -> Self {
        ControlRequest { id, method: method.into(), params, reply, state: RequestGate::new() }
    }

    pub fn is_cancelled(&self) -> bool {
        self.state.is_cancelled()
    }

    fn answer(self, result: Result<Value, String>) {
        let _ = self.reply.send(ControlReply { id: self.id, result });
    }
}

/// Where the renderer leaves a screenshot. The callback holds it weakly, so a capture that
/// arrives after its request is gone is dropped.
type Slot = Arc<Mutex<Option<Arc<egui::ColorImage>>>>;

/// A screenshot waiting for its frames.
struct Shot {
    id: Value,
    path: Option<String>,
    reply: Sender<ControlReply>,
    state: RequestGate,
    /// The frame it was admitted in; it is captured [`SETTLE_FRAMES`] later.
    admitted: u64,
    /// Set once the capture was asked for.
    slot: Option<Slot>,
}

/// Control work carried between frames.
#[derive(Default)]
pub struct Pending {
    shots: Vec<Shot>,
    /// The pass number the last logic callback saw, and how many logic callbacks in a row saw it
    /// unchanged (the window drew nothing in between).
    last_pass: u64,
    idle: u8,
}

/// Frames a screenshot waits after it is admitted, so queued gestures and the layout they cause
/// have been drawn.
const SETTLE_FRAMES: u64 = 3;
/// Screenshots that may wait at once.
pub const MAX_SHOTS: usize = 4;
/// The largest screenshot (pixels).
const MAX_SHOT_PIXELS: usize = 8192 * 8192;
/// Events one request may queue.
const MAX_EVENTS: usize = 256;
/// Logic callbacks without a drawn frame after which the window counts as not drawing.
const IDLE_CALLBACKS: u8 = 2;

/// Methods that need a drawn frame (they act through the window's input or read its pixels).
pub fn needs_frame(method: &str) -> bool {
    matches!(method, "ui.screenshot" | "ui.pointer" | "ui.key" | "ui.input")
}

/// Phase-safe work for every logic callback: drop requests the transport gave up on and, while
/// the window draws nothing (minimised, hidden), answer state-only requests here. Never reads UI
/// input.
pub fn background(app: &mut FrameApp, ctx: &Context) {
    app.pending.shots.retain(|s| !s.state.is_cancelled());
    app.control_queue.retain(|r| !r.is_cancelled());
    let pass = ctx.cumulative_pass_nr();
    if pass == app.pending.last_pass {
        app.pending.idle = app.pending.idle.saturating_add(1);
    } else {
        app.pending.last_pass = pass;
        app.pending.idle = 0;
    }
    if app.pending.idle >= IDLE_CALLBACKS {
        let queued = std::mem::take(&mut app.control_queue);
        for r in queued {
            if needs_frame(&r.method) {
                app.control_queue.push_back(r);
            } else if r.state.start() {
                let res = handle(app, ctx, &r.method, &r.params);
                r.answer(res);
            }
        }
    }
    if !app.control_queue.is_empty() || !app.pending.shots.is_empty() || app.has_input() {
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        ctx.request_repaint();
    }
}

/// The frame's control work: answer queued requests, admit screenshots and capture the settled
/// ones, and reply with captures that arrived.
pub fn drain(app: &mut FrameApp, ctx: &Context) {
    deliver(app);
    let queued = std::mem::take(&mut app.control_queue);
    for r in queued {
        if r.is_cancelled() {
            continue;
        }
        if r.method == "ui.screenshot" {
            admit(app, r);
            continue;
        }
        if !r.state.start() {
            continue;
        }
        let res = handle(app, ctx, &r.method, &r.params);
        r.answer(res);
    }
    let frame = app.frame;
    for shot in app.pending.shots.iter_mut().filter(|s| s.slot.is_none() && frame >= s.admitted.saturating_add(SETTLE_FRAMES)) {
        let slot: Slot = Arc::default();
        let weak = Arc::downgrade(&slot);
        let wake = ctx.clone();
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image| {
            if let Some(slot) = weak.upgrade() {
                *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(image);
            }
            wake.request_repaint();
        })));
        shot.slot = Some(slot);
    }
    if !app.pending.shots.is_empty() || app.has_input() {
        ctx.request_repaint();
    }
}

/// Queue a screenshot, or refuse it at once (too many waiting, a path it may not write).
fn admit(app: &mut FrameApp, r: ControlRequest) {
    if app.pending.shots.len() >= MAX_SHOTS {
        let busy = format!("too many screenshots are waiting (at most {MAX_SHOTS})");
        return r.answer(Err(busy));
    }
    let path = match r.params.get("path") {
        None | Some(Value::Null) => None,
        Some(Value::String(p)) if !p.trim().is_empty() => Some(p.clone()),
        Some(other) => {
            let msg = format!("`path` must be a file path, not {other}");
            return r.answer(Err(msg));
        }
    };
    if let Some(p) = &path
        && let Err(e) = file_access::allow(p, Access::Write)
    {
        return r.answer(Err(e.to_string()));
    }
    let ControlRequest { id, reply, state, .. } = r;
    app.pending.shots.push(Shot { id, path, reply, state, admitted: app.frame, slot: None });
}

/// Reply with the screenshots the renderer delivered.
fn deliver(app: &mut FrameApp) {
    let mut i = 0;
    while let Some(shot) = app.pending.shots.get(i) {
        let image = shot.slot.as_ref().and_then(|s| s.lock().unwrap_or_else(PoisonError::into_inner).take());
        let Some(image) = image else {
            i += 1;
            continue;
        };
        let shot = app.pending.shots.remove(i);
        // Encode outside the gate: a slow PNG never blocks the transport's timeout.
        let png = encode_png(&image);
        let _ = shot.state.commit(|| {
            let result = png.and_then(|png| match &shot.path {
                Some(path) => file_access::write(path, &png)
                    .map(|()| json!({"path": path, "width": image.size[0], "height": image.size[1], "bytes": png.len()}))
                    .map_err(|e| e.to_string()),
                None => Ok(json!({"format": "png", "width": image.size[0], "height": image.size[1], "data": base64(&png)})),
            });
            let _ = shot.reply.send(ControlReply { id: shot.id.clone(), result });
        });
    }
}

/// A screenshot as PNG bytes.
pub fn encode_png(image: &egui::ColorImage) -> Result<Vec<u8>, String> {
    let [w, h] = image.size;
    if w == 0 || h == 0 || w.saturating_mul(h) > MAX_SHOT_PIXELS || image.pixels.len() != w * h {
        return Err(format!("the screenshot is {w} × {h} pixels, which can't be saved"));
    }
    let size = tiny_skia::IntSize::from_wh(u32::try_from(w).map_err(|e| e.to_string())?, u32::try_from(h).map_err(|e| e.to_string())?)
        .ok_or("bad screenshot size")?;
    // Both are premultiplied RGBA.
    let data = image.pixels.iter().flat_map(|p| p.to_array()).collect();
    let pixmap = tiny_skia::Pixmap::from_vec(data, size).ok_or("bad screenshot buffer")?;
    pixmap.encode_png().map_err(|e| e.to_string())
}

/// Standard base64 with padding.
pub fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk.first().copied().unwrap_or(0), chunk.get(1).copied().unwrap_or(0), chunk.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18u32, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(ABC.get(((n >> shift) & 63) as usize).map_or('=', |c| char::from(*c)));
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn flag(p: &Value, k: &str) -> bool {
    p.get(k).and_then(Value::as_bool).unwrap_or(false)
}

fn modifiers(p: &Value) -> Modifiers {
    let command = flag(p, "cmd") || flag(p, "ctrl");
    Modifiers { alt: flag(p, "alt"), ctrl: command, shift: flag(p, "shift"), mac_cmd: false, command }
}

/// A point given as `[x, y]`, finite.
fn point(v: &Value) -> Option<Pos2> {
    let a = v.as_array()?;
    let p = egui::pos2(a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32);
    p.is_finite().then_some(p)
}

/// The 3D view as `ui.inspect` reports it: the camera, and what the canvas drew from it.
fn view3d(app: &FrameApp) -> Value {
    let mut v = framecraft_engine::cmd::view::describe(&app.session.view3d);
    v["error"] = json!(app.view3d.error());
    v["triangles"] = json!(app.view3d.triangles());
    v
}

/// Run one request. Everything here is state-only or queues input for later frames.
pub fn handle(app: &mut FrameApp, ctx: &Context, method: &str, p: &Value) -> Result<Value, String> {
    match method {
        "engine.execute" => {
            let command = p.get("command").and_then(Value::as_str).ok_or("`command` required (a command id; see engine.commands)")?;
            let params = p.get("params").cloned().unwrap_or_else(|| json!({}));
            app.run(command, params)
        }
        "engine.commands" => Ok(commands()),
        "assistant.inspect" => Ok(json!({"state": app.assistant.inspect(), "messages": app.assistant.transcript()})),
        "document.inspect" => document(app),
        "ui.inspect" => Ok(inspect(app)),
        "ui.pointer" => pointer(app, ctx, p),
        "ui.key" => {
            let k = p.get("key").and_then(Value::as_str).ok_or("`key` required (a key name such as N, F9 or Delete)")?;
            let key = egui::Key::from_name(k).ok_or_else(|| format!("unknown key `{k}`"))?;
            let mods = modifiers(p);
            let batch = [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: mods });
            app.push_input(vec![Vec::from(batch)]);
            ctx.request_repaint();
            Ok(json!({"queued": 2}))
        }
        "ui.input" => input(app, ctx, p),
        "ui.menu.invoke" => {
            let id = p.get("id").and_then(Value::as_str).ok_or("`id` required (a menu item's command id)")?;
            if !FrameApp::implemented(id) {
                return Err(format!("{id}: not implemented yet"));
            }
            app.invoke(id)
        }
        "ui.set" => {
            set(app, p)?;
            ctx.request_repaint();
            Ok(inspect(app))
        }
        "app.quit" => {
            app.request_quit(flag(p, "discard"));
            ctx.request_repaint();
            Ok(json!({"quit": app.quit, "confirm": app.ui.confirm_quit}))
        }
        _ => Err(format!("unknown method `{method}`")),
    }
}

/// Every command the window runs, the UI's own included.
fn commands() -> Value {
    let mut list: Vec<Value> = all_commands()
        .iter()
        .map(|c| json!({"id": c.id, "label": c.label, "params": c.params, "undoable": c.history, "menu": c.menu(), "shortcut": c.shortcut()}))
        .collect();
    list.extend(
        UI_COMMANDS
            .iter()
            .map(|id| json!({"id": id, "label": id, "params": "{}", "undoable": false, "menu": null, "shortcut": catalog::shortcut(id)})),
    );
    json!({"commands": list})
}

fn document(app: &mut FrameApp) -> Result<Value, String> {
    let docs = app.execute("file.list", &json!({}))?;
    let Ok(ds) = app.session.ds() else {
        return Ok(json!({"docs": docs, "active": null}));
    };
    let (uid, position, cell) = (ds.uid, ds.selection.position, ds.selection.cell.to_string());
    let job = app.execute("job.info", &json!({}))?;
    Ok(json!({"docs": docs, "active": uid, "selection": {"position": position, "cell": cell}, "job": job}))
}

/// The window state agents can check.
pub fn inspect(app: &FrameApp) -> Value {
    let form = app.form.as_ref().map(|f| {
        let fields: Vec<Value> = f.fields.iter().map(|x| json!({"name": x.name, "value": x.value, "optional": x.optional})).collect();
        json!({"id": f.id, "title": f.title, "fields": fields, "error": f.error})
    });
    let canvas = app.ui.canvas_rect.map(|r| json!([r.min.x, r.min.y, r.max.x, r.max.y]));
    let rects: serde_json::Map<String, Value> =
        app.ui.panel_rects.iter().map(|(name, r)| ((*name).to_string(), json!([r.min.x, r.min.y, r.max.x, r.max.y]))).collect();
    json!({
        "frame": app.frame,
        "title": app.title(),
        "tab": app.ui.tab,
        "bottom": app.ui.bottom.name(),
        "panels": {"tree": app.ui.show_tree, "properties": app.ui.show_properties, "tables": app.ui.show_tables, "assistant": app.ui.show_assistant},
        "theme": if app.tokens.dark { "dark" } else { "light" },
        "language": framecraft_i18n::current().code(),
        "status": app.ui.status,
        "error": app.ui.error,
        "canvas": canvas,
        "view3d": view3d(app),
        "panelRects": rects,
        "form": form,
        "database": crate::database::inspect(app),
        "updates": app.updates.inspect(app.updater.as_ref()),
        "assistant": app.assistant.inspect(),
        "confirmQuit": app.ui.confirm_quit,
        "quit": app.quit,
        "screenshots": app.pending.shots.len(),
        "tabs": ribbon::ribbon().tabs.iter().map(|t| t.name).collect::<Vec<_>>(),
    })
}

fn set(app: &mut FrameApp, p: &Value) -> Result<(), String> {
    let obj = p.as_object().ok_or("params must be an object")?;
    // The assistant's button is pressed after the other settings, whatever order they came in, so
    // `{"assistantInput": "…", "assistantAction": "send"}` sends that text.
    for (k, v) in obj.iter().filter(|(k, _)| *k != "assistantAction").chain(obj.get_key_value("assistantAction")) {
        match k.as_str() {
            "tab" => {
                let name = v.as_str().unwrap_or_default();
                let tab = ribbon::ribbon().tab(name).ok_or_else(|| format!("no ribbon tab `{name}` (see ui.inspect `tabs`)"))?;
                app.ui.tab = tab.name;
            }
            "bottom" => {
                let name = v.as_str().unwrap_or_default();
                let names: Vec<_> = BottomTab::ALL.iter().map(|t| t.name()).collect();
                app.ui.bottom = BottomTab::parse(name).ok_or_else(|| format!("no table `{name}` (one of {})", names.join(", ")))?;
            }
            "tree" | "properties" | "tables" | "assistant" => {
                let on = v.as_bool().ok_or_else(|| format!("`{k}` is true or false"))?;
                match k.as_str() {
                    "tree" => app.ui.show_tree = on,
                    "properties" => app.ui.show_properties = on,
                    "tables" => app.ui.show_tables = on,
                    _ => app.ui.show_assistant = on,
                }
            }
            "assistantInput" => {
                let text = v.as_str().ok_or("`assistantInput` is the message text")?;
                if text.len() > crate::assistant::MAX_INPUT {
                    return Err(format!("`assistantInput` is longer than {} bytes", crate::assistant::MAX_INPUT));
                }
                app.assistant.input = text.to_string();
            }
            "assistantAction" => match v.as_str() {
                Some("send") => crate::assistant::submit(app)?,
                Some("stop") => crate::assistant::stop(app),
                Some("clear") => crate::assistant::clear(app),
                Some("allow") => crate::assistant::decide(app, true)?,
                Some("deny") => crate::assistant::decide(app, false)?,
                Some("settings") => crate::assistant::open_settings(app),
                Some("closeSettings") => app.assistant.settings = None,
                _ => return Err("`assistantAction` is send, stop, clear, allow, deny, settings or closeSettings".into()),
            },
            "assistantSettings" => {
                let o = v.as_object().ok_or("`assistantSettings` is {endpoint?, model?}")?;
                let mut form = crate::assistant::SettingsForm {
                    endpoint: app.assistant.config.endpoint.clone(),
                    model: app.assistant.config.model.clone(),
                    key: app.assistant.config.key.clone(),
                    ..Default::default()
                };
                for (name, value) in o {
                    let text = value.as_str().ok_or_else(|| format!("`{name}` is text"))?.to_string();
                    match name.as_str() {
                        "endpoint" => form.endpoint = text,
                        "model" => form.model = text,
                        _ => return Err(format!("`assistantSettings` takes endpoint and model, not `{name}`")),
                    }
                }
                crate::assistant::save_settings(app, &form)?;
            }
            "theme" => {
                app.tokens = match v.as_str() {
                    Some("light") => theme::Tokens::light(),
                    Some("dark") => theme::Tokens::dark(),
                    _ => return Err("`theme` is light or dark".into()),
                };
            }
            "database" => crate::database::set(app, v)?,
            "language" => {
                let code = v.as_str().ok_or("`language` is a language code (en, it)")?;
                app.run("app.setLanguage", json!({"lang": code}))?;
            }
            "form" => {
                let values = v.as_object().ok_or("`form` maps field names to values")?;
                let form = app.form.as_mut().ok_or("no form is open (ui.menu.invoke opens one)")?;
                for (name, value) in values {
                    let field = form.field_mut(name).ok_or_else(|| format!("the form has no field `{name}`"))?;
                    field.value = match value {
                        Value::String(s) => s.clone(),
                        Value::Array(list) => list.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(","),
                        other => other.to_string(),
                    };
                }
            }
            "formAction" => match v.as_str() {
                Some("submit") => {
                    if app.form.is_none() {
                        return Err("no form is open".into());
                    }
                    forms::submit(app);
                    if let Some(e) = app.form.as_ref().and_then(|f| f.error.clone()) {
                        return Err(e);
                    }
                }
                Some("cancel") => app.form = None,
                _ => return Err("`formAction` is submit or cancel".into()),
            },
            "updateAction" => {
                let a = v.as_str().and_then(crate::updates::Action::parse).ok_or("`updateAction` is check, install, cancel, restart or close")?;
                crate::updates::act(app, a)?;
            }
            _ => {
                return Err(format!(
                    "unknown setting `{k}` (tab, bottom, tree, properties, tables, assistant, theme, language, form, formAction, updateAction, database, assistantInput, assistantAction, assistantSettings)"
                ));
            }
        }
    }
    Ok(())
}

fn pointer(app: &mut FrameApp, ctx: &Context, p: &Value) -> Result<Value, String> {
    let at = match p.get("mm") {
        Some(mm) => {
            let mm = point(mm).ok_or("`mm` is [x, y] in millimetres")?;
            let mm = kurbo::Point::new(f64::from(mm.x), f64::from(mm.y));
            canvas::screen_of(app, mm).ok_or("no item is drawn on the canvas")?
        }
        None => {
            let x = p.get("x").and_then(Value::as_f64).ok_or("`x` and `y` (window points) or `mm` required")?;
            let y = p.get("y").and_then(Value::as_f64).ok_or("`y` required")?;
            let at = egui::pos2(x as f32, y as f32);
            if !at.is_finite() {
                return Err("`x` and `y` must be finite".into());
            }
            at
        }
    };
    let mods = modifiers(p);
    let kind = p.get("kind").and_then(Value::as_str).unwrap_or("click");
    let button = |pressed, button| Event::PointerButton { pos: at, button, pressed, modifiers: mods };
    let moved = Event::PointerMoved(at);
    let batches = match kind {
        "move" => vec![vec![moved]],
        "down" => vec![vec![moved, button(true, PointerButton::Primary)]],
        "up" => vec![vec![moved, button(false, PointerButton::Primary)]],
        "click" => vec![vec![moved, button(true, PointerButton::Primary)], vec![button(false, PointerButton::Primary)]],
        "secondary" => vec![vec![moved, button(true, PointerButton::Secondary)], vec![button(false, PointerButton::Secondary)]],
        "double" => vec![
            vec![moved, button(true, PointerButton::Primary)],
            vec![button(false, PointerButton::Primary)],
            vec![button(true, PointerButton::Primary)],
            vec![button(false, PointerButton::Primary)],
        ],
        _ => return Err(format!("unknown pointer kind `{kind}` (move, click, double, secondary, down, up)")),
    };
    let frames = batches.len();
    app.push_input(batches);
    ctx.request_repaint();
    Ok(json!({"x": at.x, "y": at.y, "frames": frames}))
}

fn input(app: &mut FrameApp, ctx: &Context, p: &Value) -> Result<Value, String> {
    let list = p
        .get("events")
        .and_then(Value::as_array)
        .ok_or("`events` required: [{move|down|up: [x, y]} | {key, shift?, alt?, cmd?} | {text} | {scroll: [dx, dy]} | {leave: true}]")?;
    if list.len() > MAX_EVENTS {
        return Err(format!("at most {MAX_EVENTS} events per request"));
    }
    let mut events = Vec::new();
    for e in list {
        let button = if e.get("button").and_then(Value::as_str) == Some("secondary") { PointerButton::Secondary } else { PointerButton::Primary };
        let mods = modifiers(e);
        if let Some(at) = e.get("move").and_then(point) {
            events.push(Event::PointerMoved(at));
        } else if let Some((at, pressed)) =
            e.get("down").and_then(point).map(|p| (p, true)).or_else(|| e.get("up").and_then(point).map(|p| (p, false)))
        {
            events.push(Event::PointerMoved(at));
            events.push(Event::PointerButton { pos: at, button, pressed, modifiers: mods });
        } else if let Some(k) = e.get("key").and_then(Value::as_str) {
            let key = egui::Key::from_name(k).ok_or_else(|| format!("unknown key `{k}`"))?;
            for pressed in [true, false] {
                events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: mods });
            }
        } else if let Some(t) = e.get("text").and_then(Value::as_str) {
            events.push(Event::Text(t.to_string()));
        } else if let Some(d) = e.get("scroll").and_then(point) {
            events.push(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                source: egui::MouseWheelSource::Wheel,
                delta: d.to_vec2(),
                phase: egui::TouchPhase::Move,
                modifiers: mods,
            });
        } else if flag(e, "leave") {
            events.push(Event::PointerGone);
        } else {
            return Err(format!("unknown input event {e}"));
        }
    }
    let n = events.len();
    app.push_input(vec![events]);
    ctx.request_repaint();
    Ok(json!({"queued": n}))
}

#[cfg(test)]
#[path = "control_tests.rs"]
mod tests;
