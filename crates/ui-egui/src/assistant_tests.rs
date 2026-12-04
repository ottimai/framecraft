use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::RawInput;
use framecraft_assistant::{Error as AiError, Response, ToolCall, Transport};
use framecraft_engine::{Session, all_commands};
use serde_json::{Value, json};

use super::*;

/// Answers each request with the next of `replies` (the last one again when they run out),
/// keeping every request body.
struct Script {
    replies: Mutex<VecDeque<String>>,
    last: Mutex<String>,
    sent: Mutex<Vec<Value>>,
}

impl Script {
    fn new(replies: &[Value]) -> Arc<Script> {
        let replies: VecDeque<String> = replies.iter().map(Value::to_string).collect();
        let last = replies.back().cloned().unwrap_or_default();
        Arc::new(Script { replies: Mutex::new(replies), last: Mutex::new(last), sent: Mutex::new(Vec::new()) })
    }

    fn sent(&self) -> Vec<Value> {
        self.sent.lock().unwrap().clone()
    }
}

impl Transport for Script {
    fn post(&self, _url: &str, _key: &str, body: &[u8], _cancel: &AtomicBool) -> Result<Response, AiError> {
        self.sent.lock().unwrap().push(serde_json::from_slice(body).unwrap());
        let next = self.replies.lock().unwrap().pop_front().unwrap_or_else(|| self.last.lock().unwrap().clone());
        Ok(Response { status: 200, body: next.into_bytes() })
    }
}

fn calls(calls: &[(&str, Value)]) -> Value {
    let list: Vec<Value> = calls
        .iter()
        .enumerate()
        .map(|(i, (command, params))| {
            let args = json!({"command": command, "params": params}).to_string();
            json!({"id": format!("call_{i}"), "type": "function", "function": {"name": TOOL, "arguments": args}})
        })
        .collect();
    json!({"choices": [{"message": {"role": "assistant", "content": null, "tool_calls": list}, "finish_reason": "tool_calls"}],
        "usage": {"prompt_tokens": 100, "completion_tokens": 10, "cost": 0.0001}})
}

fn text(t: &str) -> Value {
    json!({"choices": [{"message": {"role": "assistant", "content": t}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 120, "completion_tokens": 5}})
}

fn app_with(script: &Arc<Script>) -> FrameApp {
    let mut app = FrameApp::new(Session::new());
    app.assistant.transport = Arc::clone(script) as Arc<dyn Transport>;
    app.assistant.config.key = "sk-test".into();
    app
}

/// Poll until no request is on its way.
fn settle(app: &mut FrameApp) {
    let ctx = egui::Context::default();
    let deadline = Instant::now() + Duration::from_secs(20);
    while app.assistant.waiting() {
        assert!(Instant::now() < deadline, "the assistant never answered");
        poll(app, &ctx);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn the_panel_shows_by_default_at_the_right_edge() {
    let mut app = FrameApp::new(Session::new());
    assert!(app.ui.show_assistant);
    let ctx = egui::Context::default();
    for _ in 0..2 {
        let input = RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))), ..RawInput::default() };
        crate::frame(&ctx, input, |ui| app.ui(ui));
    }
    let rect = |name: &str| app.ui.panel_rects.iter().find(|(n, _)| *n == name).map(|(_, r)| *r).unwrap();
    let (assistant, properties) = (rect("assistant"), rect("properties"));
    assert!(assistant.max.x >= 1439.0, "{assistant:?}");
    assert!(assistant.min.x >= properties.max.x - 1.0, "the assistant is right of the properties: {assistant:?} {properties:?}");
    assert!(app.ui.error.is_none(), "{:?}", app.ui.error);
}

#[test]
fn the_assistant_changes_the_job_through_commands_then_answers() {
    let script = Script::new(&[
        calls(&[
            ("position.add", json!({"width": 1200, "height": 1400, "qty": 2})),
            ("job.setCustomer", json!({"name": "Mario Rossi", "city": "Milano"})),
        ]),
        text("Ho aggiunto una finestra 1200×1400 (2 pezzi) e impostato il cliente."),
    ]);
    let mut app = app_with(&script);
    send(&mut app, "Aggiungi due finestre 1200x1400 per Mario Rossi di Milano").unwrap();
    assert!(app.assistant.busy());
    settle(&mut app);
    let job = app.session.job().unwrap();
    assert_eq!(job.positions.len(), 1);
    assert_eq!((job.positions[0].style.width, job.positions[0].style.height, job.positions[0].qty), (1200.0, 1400.0, 2));
    assert_eq!((job.customer.name.as_str(), job.customer.city.as_str()), ("Mario Rossi", "Milano"));
    assert!(!app.assistant.busy());
    assert!(app.assistant.error.is_none(), "{:?}", app.assistant.error);
    // The second request carried both results, in order.
    let sent = script.sent();
    assert_eq!(sent.len(), 2);
    let msgs = sent[1]["messages"].as_array().unwrap();
    assert_eq!(msgs[0]["role"], "system");
    let results: Vec<Value> =
        msgs.iter().filter(|m| m["role"] == "tool").map(|m| serde_json::from_str(m["content"].as_str().unwrap()).unwrap()).collect();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["ok"], true);
    assert!(results[0]["result"]["id"].is_u64(), "{}", results[0]);
    assert_eq!(results[1], json!({"ok": true, "result": {"ok": true}}));
    // Each edit is an undo step of its own.
    app.run("edit.undo", json!({})).unwrap();
    assert!(app.session.job().unwrap().customer.name.is_empty());
    assert_eq!(app.assistant.tokens, 235);
    assert!((app.assistant.cost - 0.0001).abs() < 1e-12);
    assert_eq!(app.assistant.inspect()["last"], "Ho aggiunto una finestra 1200×1400 (2 pezzi) e impostato il cliente.");
}

#[test]
fn openrouter_gets_a_cap_on_the_answer_other_endpoints_none() {
    let script = Script::new(&[text("ok")]);
    let mut app = app_with(&script);
    send(&mut app, "ciao").unwrap();
    settle(&mut app);
    assert_eq!(script.sent()[0]["max_tokens"], MAX_TOKENS);
    assert_eq!(script.sent()[0]["model"], "deepseek/deepseek-v4.1-flash");
    app.assistant.config.endpoint = "https://api.openai.com/v1".into();
    send(&mut app, "ciao").unwrap();
    settle(&mut app);
    assert!(script.sent()[1].get("max_tokens").is_none());
}

#[test]
fn a_failed_command_goes_back_to_the_model_as_its_error() {
    let script = Script::new(&[calls(&[("position.add", json!({"width": "wide"}))]), text("Non ci sono riuscito.")]);
    let mut app = app_with(&script);
    send(&mut app, "aggiungi").unwrap();
    settle(&mut app);
    let msgs = script.sent()[1]["messages"].as_array().unwrap().clone();
    let result: Value = serde_json::from_str(msgs.last().unwrap()["content"].as_str().unwrap()).unwrap();
    assert_eq!(result["ok"], false);
    assert_eq!(result["error"], "invalid parameters for `position.add`: `width` must be a number");
    assert!(app.session.job().unwrap().positions.is_empty());
}

#[test]
fn a_file_command_waits_for_the_persons_answer() {
    let dir = std::env::temp_dir().join(format!("framecraft-assistant-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("job.framecraft");
    let path_text = path.to_string_lossy().into_owned();
    let script = Script::new(&[
        calls(&[("job.set", json!({"code": "C-1"})), ("file.saveAs", json!({"path": path_text})), ("job.set", json!({"description": "after"}))]),
        text("Salvato."),
    ]);
    let mut app = app_with(&script);
    send(&mut app, "salva").unwrap();
    settle(&mut app);
    // The first call ran; the save waits, and the call after it too.
    assert_eq!(app.session.job().unwrap().code, "C-1");
    let ask = app.assistant.ask.clone().unwrap();
    assert_eq!(ask.command, "file.saveAs");
    assert!(app.assistant.busy() && !app.assistant.waiting());
    assert!(!path.exists());
    assert!(app.session.job().unwrap().description.is_empty());
    assert_eq!(app.assistant.inspect()["ask"]["command"], "file.saveAs");
    decide(&mut app, true).unwrap();
    settle(&mut app);
    assert!(path.exists(), "allowed: saved");
    assert_eq!(app.session.job().unwrap().description, "after");
    assert_eq!(app.assistant.chat.messages.last().unwrap().content, "Salvato.");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_command_the_person_refuses_does_not_run() {
    let script = Script::new(&[calls(&[("export.pdf", json!({"path": "out.pdf"}))]), text("Va bene, non stampo.")]);
    let mut app = app_with(&script);
    send(&mut app, "stampa").unwrap();
    settle(&mut app);
    assert!(app.assistant.ask.is_some());
    decide(&mut app, false).unwrap();
    settle(&mut app);
    let msgs = script.sent()[1]["messages"].as_array().unwrap().clone();
    assert_eq!(msgs.last().unwrap()["content"], "Not run: the person declined to run this command.");
    assert!(!std::path::Path::new("out.pdf").exists());
    assert!(decide(&mut app, true).is_err(), "nothing waits now");
}

#[test]
fn files_and_unsaved_work_ask_first_other_commands_do_not() {
    assert!(asks_first("file.open", &json!({"path": "a.framecraft"})));
    assert!(asks_first("export.pdf", &json!({"path": "a.pdf"})));
    assert!(asks_first("catalog.importDxf", &json!({"path": ["a.dxf"]})));
    assert!(asks_first("file.close", &json!({"discard": true})));
    assert!(!asks_first("file.close", &json!({"discard": false})));
    assert!(!asks_first("file.close", &json!({})));
    assert!(!asks_first("file.save", &json!({})), "the job's own file");
    assert!(!asks_first("position.add", &json!({"width": 1, "height": 1})));
    let batch = |inner: Value| json!({"commands": [{"command": "job.set", "params": {"code": "x"}}, inner]});
    assert!(asks_first("command.batch", &batch(json!({"command": "print.offer", "params": {"path": "o.pdf"}}))));
    assert!(!asks_first("command.batch", &batch(json!({"command": "position.add", "params": {"width": 1, "height": 1}}))));
    // Batches nested past any reason to nest them ask too.
    let mut deep = json!({"command": "job.set", "params": {}});
    for _ in 0..20 {
        deep = json!({"command": "command.batch", "params": {"commands": [deep]}});
    }
    assert!(asks_first("command.batch", &deep["params"]));
}

#[test]
fn calls_are_checked_before_they_run() {
    let call = |name: &str, args: &str| ToolCall { id: "c".into(), name: name.into(), arguments: args.into() };
    assert_eq!(parse_call(&call(TOOL, r#"{"command":"job.info"}"#)).unwrap(), ("job.info".to_string(), json!({})));
    assert_eq!(parse_call(&call(TOOL, r#"{"command":"job.set","params":"{\"code\":\"A\"}"}"#)).unwrap().1, json!({"code": "A"}));
    for (name, args) in [
        ("shell", r#"{"command":"job.info"}"#),
        (TOOL, "not json"),
        (TOOL, "{}"),
        (TOOL, r#"{"command":"app.quit"}"#),
        (TOOL, r#"{"command":"rm -rf"}"#),
        (TOOL, r#"{"command":"job.set","params":[1]}"#),
        (TOOL, r#"{"command":"job.set","params":"nope"}"#),
    ] {
        assert!(parse_call(&call(name, args)).is_err(), "{name} {args}");
    }
}

#[test]
fn long_results_are_cut() {
    let short = result_text(Ok(json!({"a": 1})));
    assert_eq!(short, r#"{"ok":true,"result":{"a":1}}"#);
    let long = result_text(Ok(json!({"list": "è".repeat(40_000)})));
    assert!(long.len() < 25 * 1024, "{}", long.len());
    assert!(long.contains("…(cut: "), "{}", &long[long.len() - 80..]);
    assert_eq!(serde_json::from_str::<Value>(&result_text(Err("bad".into()))).unwrap(), json!({"ok": false, "error": "bad"}));
}

#[test]
fn the_model_is_told_every_command() {
    let text = instructions("2026-12-04");
    assert!(text.contains("Today is 2026-12-04."));
    assert!(text.contains("commessa"));
    for c in all_commands() {
        assert!(text.contains(&format!("\n{}{} {}: ", c.id, if c.history { "*" } else { "" }, c.label)), "{} is not listed", c.id);
    }
    let tools = tools();
    assert_eq!(tools.len(), 1);
    let ids = tools[0].parameters["properties"]["command"]["enum"].as_array().unwrap();
    assert_eq!(ids.len(), all_commands().len());
    assert!(!ids.contains(&json!("app.quit")));
}

#[test]
fn a_model_that_never_stops_calling_is_stopped() {
    let script = Script::new(&[calls(&[("job.info", json!({}))])]);
    let mut app = app_with(&script);
    send(&mut app, "loop").unwrap();
    let ctx = egui::Context::default();
    let deadline = Instant::now() + Duration::from_secs(60);
    while app.assistant.busy() {
        assert!(Instant::now() < deadline, "never stopped");
        poll(&mut app, &ctx);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(script.sent().len(), MAX_ROUNDS);
    assert!(app.assistant.error.as_deref().unwrap().contains(&MAX_ROUNDS.to_string()));
    assert!(app.assistant.chat.unanswered().is_empty(), "the last calls have their results");
}

#[test]
fn stop_drops_the_request_and_the_calls_not_run() {
    let script = Script::new(&[calls(&[("export.pdf", json!({"path": "x.pdf"}))])]);
    let mut app = app_with(&script);
    send(&mut app, "stampa").unwrap();
    settle(&mut app);
    assert!(app.assistant.ask.is_some());
    stop(&mut app);
    assert!(!app.assistant.busy());
    assert!(app.assistant.chat.unanswered().is_empty());
    assert_eq!(app.assistant.chat.messages.last().unwrap().content, "Not run: the person stopped the assistant.");
    // The conversation goes on from there.
    send(&mut app, "ok, niente").unwrap();
    assert!(app.assistant.waiting());
    stop(&mut app);
    assert!(!app.assistant.waiting());
    clear(&mut app);
    assert!(app.assistant.chat.messages.is_empty());
}

#[test]
fn messages_are_refused_while_busy_and_when_empty() {
    let script = Script::new(&[calls(&[("export.pdf", json!({"path": "x.pdf"}))])]);
    let mut app = app_with(&script);
    assert!(send(&mut app, "   ").is_err());
    assert!(send(&mut app, &"x".repeat(MAX_INPUT + 1)).is_err());
    send(&mut app, "stampa").unwrap();
    assert!(send(&mut app, "ancora").is_err());
    settle(&mut app);
    assert!(send(&mut app, "ancora").is_err(), "a command waits for an answer");
}

#[test]
fn without_a_key_or_a_transport_the_panel_says_why() {
    let mut app = FrameApp::new(Session::new());
    assert!(!app.assistant.has_key());
    send(&mut app, "ciao").unwrap();
    settle(&mut app);
    let e = framecraft_i18n::scoped(framecraft_i18n::Lang::En, || app.assistant.error.clone().unwrap());
    assert!(e.starts_with("No API key is set"), "{e}");
    app.assistant.config.key = "sk".into();
    send(&mut app, "ciao").unwrap();
    settle(&mut app);
    assert_eq!(
        framecraft_i18n::scoped(framecraft_i18n::Lang::En, || app.assistant.error.clone()).as_deref(),
        Some("This build of FrameCraft cannot reach an AI endpoint.")
    );
    // The environment's key wins over the settings'.
    app.assistant.env_key = Some("sk-env".into());
    assert_eq!(app.assistant.effective().key, "sk-env");
    assert_eq!(app.assistant.inspect()["keyFrom"], "environment");
    assert!(!app.assistant.inspect().to_string().contains("sk-env"), "the key is never shown");
}

#[test]
fn settings_are_checked_before_they_are_kept() {
    let mut app = FrameApp::new(Session::new());
    let form =
        |endpoint: &str, model: &str| SettingsForm { endpoint: endpoint.into(), model: model.into(), key: "sk-1".into(), ..Default::default() };
    assert!(save_settings(&mut app, &form("http://example.com/v1", "m")).is_err());
    assert!(save_settings(&mut app, &form("https://api.openai.com/v1", "")).is_err());
    assert_eq!(app.assistant.config, Config::default(), "nothing kept");
    save_settings(&mut app, &form(" http://localhost:11434/v1 ", " llama3.1 ")).unwrap();
    assert_eq!(app.assistant.config, Config { endpoint: "http://localhost:11434/v1".into(), model: "llama3.1".into(), key: "sk-1".into() });
}

#[test]
fn the_panel_draws_every_kind_of_message() {
    let script = Script::new(&[calls(&[("job.set", json!({"code": "A"})), ("export.pdf", json!({"path": "x.pdf"}))])]);
    let mut app = app_with(&script);
    send(&mut app, "**ciao**").unwrap();
    settle(&mut app);
    app.assistant.chat.messages.push(framecraft_assistant::Message::assistant("# Fatto\n- **uno** `job.set`\n* due"));
    app.assistant.error = Some("errore".into());
    open_settings(&mut app);
    let ctx = egui::Context::default();
    for _ in 0..3 {
        let input = RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))), ..RawInput::default() };
        crate::frame(&ctx, input, |ui| app.ui(ui));
    }
    assert!(app.ui.error.is_none(), "{:?}", app.ui.error);
    assert!(app.assistant.settings.is_some());
}

#[test]
fn light_markdown_is_shown_as_text() {
    let ctx = egui::Context::default();
    let mut out = None;
    crate::frame(&ctx, RawInput::default(), |ui| out = Some(styled(ui, "# Title\n- **bold** and `code`\nplain", Color32::BLACK)));
    let job = out.unwrap();
    assert_eq!(job.text, "Title\n• bold and code\nplain");
}

/// Typed into the message box, Enter sends and Shift+Enter starts a new line, also while the
/// window is not the system's active one (keys sent over the control channel).
#[test]
fn enter_in_the_message_box_sends() {
    let script = Script::new(&[text("Ciao!")]);
    let mut app = app_with(&script);
    let ctx = egui::Context::default();
    let size = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0));
    let frame = |app: &mut FrameApp, events: Vec<egui::Event>| {
        let input = RawInput { screen_rect: Some(size), events, focused: false, ..RawInput::default() };
        crate::frame(&ctx, input, |ui| app.ui(ui));
    };
    frame(&mut app, vec![]);
    ctx.memory_mut(|m| m.request_focus(egui::Id::unique(INPUT_ID)));
    frame(&mut app, vec![]);
    frame(&mut app, vec![egui::Event::Text("prima riga".into())]);
    let key = |pressed, modifiers| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers };
    frame(&mut app, vec![key(true, egui::Modifiers::SHIFT), key(false, egui::Modifiers::SHIFT)]);
    frame(&mut app, vec![egui::Event::Text("seconda".into())]);
    assert_eq!(app.assistant.input, "prima riga\nseconda");
    assert_eq!(app.assistant.inspect()["inputFocused"], true);
    assert!(app.assistant.chat.messages.is_empty(), "Shift+Enter does not send");
    frame(&mut app, vec![key(true, egui::Modifiers::NONE), key(false, egui::Modifiers::NONE)]);
    assert_eq!(app.assistant.chat.messages.len(), 1, "Enter sends");
    assert_eq!(app.assistant.chat.messages[0].content, "prima riga\nseconda");
    assert!(app.assistant.input.is_empty());
    settle(&mut app);
}

/// Every mark the panel draws is in the interface font (a missing glyph shows as a box).
#[test]
fn the_panel_marks_are_in_the_font() {
    let ctx = egui::Context::default();
    crate::frame(&ctx, RawInput::default(), |_| {});
    let font = egui::FontId::proportional(13.0);
    for c in ['•', '×', '…', '·'] {
        assert!(ctx.fonts_mut(|f| f.has_glyph(&font, c)), "{c} is not in the font");
    }
}
