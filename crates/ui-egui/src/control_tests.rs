use std::sync::mpsc;

use egui::{Event, PointerButton, RawInput};
use framecraft_engine::Session;
use serde_json::{Value, json};

use super::*;
use crate::FrameApp;

/// A request with its reply channel.
fn request(method: &str, params: Value) -> (ControlRequest, mpsc::Receiver<ControlReply>) {
    let (tx, rx) = mpsc::channel();
    (ControlRequest::new(json!(1), method, params, tx), rx)
}

/// Run `method` in a frame and return its reply.
fn call(app: &mut FrameApp, ctx: &Context, method: &str, params: Value) -> Result<Value, String> {
    let (r, rx) = request(method, params);
    app.control_queue.push_back(r);
    crate::frame(ctx, RawInput::default(), |ui| drain(app, ui.ctx()));
    rx.try_recv().map(|r| r.result).unwrap_or_else(|_| Err("no reply".into()))
}

fn app_with_item() -> FrameApp {
    let mut app = FrameApp::new(Session::new());
    app.run("position.add", json!({"width": 1200, "height": 1400})).unwrap();
    app
}

#[test]
fn gate_settles_once() {
    let gate = RequestGate::new();
    assert_eq!(gate.state(), RequestState::Open);
    assert_eq!(gate.commit(|| 7), Some(7));
    assert_eq!(gate.state(), RequestState::Replied);
    // A timeout that lost the race sees the reply.
    assert_eq!(gate.cancel_if_open(), RequestState::Replied);
    assert_eq!(gate.commit(|| 8), None);

    let gate = RequestGate::new();
    assert_eq!(gate.cancel_if_open(), RequestState::Cancelled);
    assert!(gate.is_cancelled());
    assert!(!gate.start(), "a cancelled request never runs");
    assert_eq!(gate.commit(|| ()), None);

    let gate = RequestGate::new();
    assert!(gate.start());
    assert_eq!(gate.cancel_if_open(), RequestState::Running, "a started request can't be cancelled");
}

#[test]
fn engine_execute_runs_commands() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    let v = call(&mut app, &ctx, "engine.execute", json!({"command": "position.add", "params": {"width": 900, "height": 1000}})).unwrap();
    assert!(v["id"].as_u64().is_some(), "{v}");
    assert_eq!(app.session.job().unwrap().positions.len(), 1);
    let e = call(&mut app, &ctx, "engine.execute", json!({"command": "position.nope"})).unwrap_err();
    assert!(e.contains("position.nope"), "{e}");
    assert!(call(&mut app, &ctx, "engine.execute", json!({})).unwrap_err().contains("command"));
    assert!(call(&mut app, &ctx, "no.such", json!({})).unwrap_err().contains("unknown method"));
}

#[test]
fn programmatic_commands_open_no_dialogs() {
    let (ctx, mut app) = (Context::default(), app_with_item());
    // file.open without a path only asks for a dialog: none opens and nothing is queued.
    let _ = call(&mut app, &ctx, "engine.execute", json!({"command": "file.open"}));
    assert!(app.session.ui_requests.is_empty());
    assert!(app.form.is_none());
}

#[test]
fn commands_list_every_command_and_the_ui_ones() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    let v = call(&mut app, &ctx, "engine.commands", json!({})).unwrap();
    let list = v["commands"].as_array().unwrap();
    assert_eq!(list.len(), all_commands().len() + UI_COMMANDS.len());
    let add = list.iter().find(|c| c["id"] == "position.add").unwrap();
    assert_eq!(add["shortcut"], "Cmd+I");
    assert!(add["undoable"].as_bool().unwrap());
    assert!(list.iter().any(|c| c["id"] == "app.quit"));
}

#[test]
fn document_inspect_shows_the_job_and_selection() {
    let (ctx, mut app) = (Context::default(), app_with_item());
    let v = call(&mut app, &ctx, "document.inspect", json!({})).unwrap();
    assert!(v["active"].as_u64().is_some(), "{v}");
    assert!(v["selection"]["position"].as_u64().is_some(), "{v}");
    assert_eq!(v["selection"]["cell"], "");
    assert!(v["job"].is_object(), "{v}");
}

#[test]
fn ui_set_changes_window_state_and_refuses_junk() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    let v = call(&mut app, &ctx, "ui.set", json!({"bottom": "glass", "tree": false, "theme": "dark"})).unwrap();
    assert_eq!(v["bottom"], "glass");
    assert_eq!(v["panels"]["tree"], false);
    assert_eq!(v["theme"], "dark");
    let tabs: Vec<String> = v["tabs"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect();
    let tab = tabs.last().unwrap().clone();
    assert_eq!(call(&mut app, &ctx, "ui.set", json!({"tab": tab})).unwrap()["tab"], tab.as_str());
    for junk in [
        json!({"tab": "Nope"}),
        json!({"bottom": 3}),
        json!({"tree": "yes"}),
        json!({"theme": "pink"}),
        json!({"form": {"width": 1}}),
        json!({"formAction": "submit"}),
        json!({"colour": 1}),
        json!([1, 2]),
    ] {
        assert!(call(&mut app, &ctx, "ui.set", junk.clone()).is_err(), "{junk}");
    }
}

#[test]
fn a_form_fills_and_submits_over_the_channel() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    assert_eq!(call(&mut app, &ctx, "ui.menu.invoke", json!({"id": "position.add"})).unwrap(), json!({"form": "position.add"}));
    let v = call(&mut app, &ctx, "ui.inspect", json!({})).unwrap();
    assert_eq!(v["form"]["id"], "position.add");
    assert!(call(&mut app, &ctx, "ui.set", json!({"form": {"nope": 1}})).is_err());
    // A refused value keeps the form open with its error.
    assert!(call(&mut app, &ctx, "ui.set", json!({"form": {"width": -5}, "formAction": "submit"})).is_err());
    assert!(app.form.is_some());
    let v = call(&mut app, &ctx, "ui.set", json!({"form": {"width": 800, "height": 900}, "formAction": "submit"})).unwrap();
    assert!(v["form"].is_null(), "{v}");
    assert_eq!(app.session.job().unwrap().positions[0].style.width, 800.0);
    // Cancel closes without running.
    call(&mut app, &ctx, "ui.menu.invoke", json!({"id": "position.add"})).unwrap();
    call(&mut app, &ctx, "ui.set", json!({"formAction": "cancel"})).unwrap();
    assert!(app.form.is_none());
    assert_eq!(app.session.job().unwrap().positions.len(), 1);
    assert!(call(&mut app, &ctx, "ui.menu.invoke", json!({"id": "facade.new"})).unwrap_err().contains("not implemented"));
}

#[test]
fn quitting_asks_about_unsaved_changes() {
    let (ctx, mut app) = (Context::default(), app_with_item());
    assert_eq!(call(&mut app, &ctx, "app.quit", json!({})).unwrap(), json!({"quit": false, "confirm": true}));
    assert_eq!(call(&mut app, &ctx, "app.quit", json!({"discard": true})).unwrap()["quit"], true);
}

#[test]
fn keys_and_clicks_queue_one_batch_per_frame() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    assert_eq!(call(&mut app, &ctx, "ui.key", json!({"key": "I", "cmd": true})).unwrap(), json!({"queued": 2}));
    let batch = app.take_input();
    assert_eq!(batch.len(), 2);
    assert!(matches!(batch[0], Event::Key { key: egui::Key::I, pressed: true, modifiers, .. } if modifiers.command));
    assert!(!app.has_input());
    assert!(call(&mut app, &ctx, "ui.key", json!({"key": "Hyper"})).is_err());

    let v = call(&mut app, &ctx, "ui.pointer", json!({"x": 10, "y": 20})).unwrap();
    assert_eq!(v["frames"], 2);
    let press = app.take_input();
    assert!(matches!(press.as_slice(), [Event::PointerMoved(_), Event::PointerButton { pressed: true, button: PointerButton::Primary, .. }]));
    let release = app.take_input();
    assert!(matches!(release.as_slice(), [Event::PointerButton { pressed: false, .. }]));
    assert_eq!(call(&mut app, &ctx, "ui.pointer", json!({"x": 1, "y": 1, "kind": "double"})).unwrap()["frames"], 4);
    for junk in [json!({"x": 1}), json!({"x": 1, "y": 1, "kind": "triple"}), json!({"mm": [1, 2]}), json!({"mm": "x"})] {
        assert!(call(&mut app, &ctx, "ui.pointer", junk.clone()).is_err(), "{junk}");
    }
}

#[test]
fn raw_input_is_checked_and_capped() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    let events = json!([{"move": [5, 5]}, {"down": [5, 5]}, {"up": [5, 5], "button": "secondary"}, {"key": "F9"}, {"text": "x"}, {"scroll": [0, -3]}, {"leave": true}]);
    assert_eq!(call(&mut app, &ctx, "ui.input", json!({"events": events})).unwrap(), json!({"queued": 10}));
    assert_eq!(app.take_input().len(), 10);
    assert!(call(&mut app, &ctx, "ui.input", json!({"events": [{"wiggle": 1}]})).is_err());
    // A point past f32 is not finite.
    assert!(call(&mut app, &ctx, "ui.input", json!({"events": [{"move": [f64::MAX, 1]}]})).is_err());
    let many: Vec<Value> = (0..=MAX_EVENTS).map(|_| json!({"text": "a"})).collect();
    assert!(call(&mut app, &ctx, "ui.input", json!({"events": many})).is_err());
    // The queue never grows past its cap.
    for _ in 0..crate::MAX_INPUT_BATCHES + 10 {
        app.push_input(vec![vec![Event::PointerGone]]);
    }
    let mut n = 0;
    while app.has_input() {
        app.take_input();
        n += 1;
    }
    assert_eq!(n, crate::MAX_INPUT_BATCHES);
}

#[test]
fn queued_keys_reach_the_window_through_the_shortcuts() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    call(&mut app, &ctx, "ui.key", json!({"key": "I", "cmd": true})).unwrap();
    let events = app.take_input();
    crate::frame(&ctx, RawInput { events, ..RawInput::default() }, |ui| crate::shortcuts::handle(&mut app, ui.ctx()));
    assert_eq!(app.form.as_ref().map(|f| f.id), Some("position.add"));
}

#[test]
fn screenshots_are_checked_before_they_wait() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    assert!(call(&mut app, &ctx, "ui.screenshot", json!({"path": 3})).unwrap_err().contains("path"));
    // Admitted: no reply yet, it waits for its frames.
    assert!(call(&mut app, &ctx, "ui.screenshot", json!({})).unwrap_err().contains("no reply"));
    assert_eq!(app.pending.shots.len(), 1);
    for _ in 1..MAX_SHOTS {
        let _ = call(&mut app, &ctx, "ui.screenshot", json!({}));
    }
    assert!(call(&mut app, &ctx, "ui.screenshot", json!({})).unwrap_err().contains("too many"));
    // A cancelled screenshot is dropped.
    for s in &app.pending.shots {
        s.state.cancel_if_open();
    }
    crate::frame(&ctx, RawInput::default(), |ui| background(&mut app, ui.ctx()));
    assert!(app.pending.shots.is_empty());
}

#[test]
fn a_delivered_screenshot_is_returned_as_png() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    let (r, rx) = request("ui.screenshot", json!({}));
    app.control_queue.push_back(r);
    crate::frame(&ctx, RawInput::default(), |ui| drain(&mut app, ui.ctx()));
    // The renderer's part, by hand: a 2 × 1 capture lands in the slot.
    let slot: Slot = Arc::default();
    *slot.lock().unwrap() = Some(Arc::new(egui::ColorImage::new([2, 1], vec![egui::Color32::RED, egui::Color32::BLUE])));
    app.pending.shots[0].slot = Some(slot);
    crate::frame(&ctx, RawInput::default(), |ui| drain(&mut app, ui.ctx()));
    let v = rx.try_recv().unwrap().result.unwrap();
    assert_eq!((v["format"].as_str(), v["width"].as_u64(), v["height"].as_u64()), (Some("png"), Some(2), Some(1)));
    assert!(v["data"].as_str().unwrap().starts_with("iVBORw0KGgo"), "a PNG signature");
    assert!(app.pending.shots.is_empty());
}

#[test]
fn screenshots_wait_for_their_frames() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    let (r, _rx) = request("ui.screenshot", json!({}));
    app.control_queue.push_back(r);
    crate::frame(&ctx, RawInput::default(), |ui| drain(&mut app, ui.ctx()));
    assert!(app.pending.shots[0].slot.is_none());
    app.frame += SETTLE_FRAMES;
    crate::frame(&ctx, RawInput::default(), |ui| drain(&mut app, ui.ctx()));
    assert!(app.pending.shots[0].slot.is_some(), "asked for once settled");
}

#[test]
fn a_hidden_window_still_answers_state_requests() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    let (r, rx) = request("engine.execute", json!({"command": "position.add", "params": {"width": 600, "height": 600}}));
    let (shot, shot_rx) = request("ui.screenshot", json!({}));
    app.control_queue.push_back(r);
    app.control_queue.push_back(shot);
    // Logic callbacks with no frame drawn between them.
    for _ in 0..=IDLE_CALLBACKS {
        background(&mut app, &ctx);
    }
    assert!(rx.try_recv().unwrap().result.is_ok());
    assert!(shot_rx.try_recv().is_err(), "a screenshot waits for a frame");
    assert_eq!(app.control_queue.len(), 1);
}

#[test]
fn cancelled_requests_never_run() {
    let (ctx, mut app) = (Context::default(), FrameApp::new(Session::new()));
    let (r, rx) = request("engine.execute", json!({"command": "position.add", "params": {"width": 600, "height": 600}}));
    r.state.cancel_if_open();
    app.control_queue.push_back(r);
    crate::frame(&ctx, RawInput::default(), |ui| drain(&mut app, ui.ctx()));
    assert!(rx.try_recv().is_err());
    assert!(app.session.job().unwrap().positions.is_empty());
}

#[test]
fn base64_matches_the_rfc_vectors() {
    for (raw, enc) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")]
    {
        assert_eq!(base64(raw.as_bytes()), enc);
    }
}

#[test]
fn empty_or_inconsistent_images_are_refused() {
    assert!(encode_png(&egui::ColorImage::new([0, 0], vec![])).is_err());
    let mut bad = egui::ColorImage::new([2, 2], vec![egui::Color32::RED; 4]);
    bad.pixels.pop();
    assert!(encode_png(&bad).is_err());
}

#[test]
fn junk_params_never_panic() {
    let (ctx, mut app) = (Context::default(), app_with_item());
    let junk = [json!(null), json!(1), json!("x"), json!([]), json!({"x": f64::MAX, "y": -1e300}), json!({"events": [null, 1, "x"]})];
    for method in [
        "engine.execute",
        "engine.commands",
        "document.inspect",
        "ui.inspect",
        "ui.pointer",
        "ui.key",
        "ui.input",
        "ui.menu.invoke",
        "ui.set",
        "ui.screenshot",
    ] {
        for p in &junk {
            let _ = call(&mut app, &ctx, method, p.clone());
        }
    }
}

/// The assistant over the channel: its panel, its message box and buttons, its settings and its
/// state. The text is in the box before Send is pressed, whatever order the keys came in.
#[test]
fn the_assistant_is_driven_over_the_channel() {
    let ctx = Context::default();
    let mut app = FrameApp::new(Session::new());
    let state = call(&mut app, &ctx, "ui.inspect", json!({})).unwrap();
    assert_eq!(state["panels"]["assistant"], true);
    assert_eq!(state["assistant"]["model"], "deepseek/deepseek-v4.1-flash");
    assert_eq!(state["assistant"]["hasKey"], false);
    call(&mut app, &ctx, "ui.set", json!({"assistant": false})).unwrap();
    assert!(!app.ui.show_assistant);
    let r = call(&mut app, &ctx, "ui.set", json!({"assistantSettings": {"endpoint": "http://localhost:11434/v1", "model": "llama3.1"}})).unwrap();
    assert_eq!(r["assistant"]["endpoint"], "http://localhost:11434/v1");
    assert_eq!(r["assistant"]["hasKey"], true, "a server on this computer needs no key");
    assert!(call(&mut app, &ctx, "ui.set", json!({"assistantSettings": {"key": "sk-1"}})).is_err(), "the key only in the window");
    assert!(call(&mut app, &ctx, "ui.set", json!({"assistantSettings": {"endpoint": "http://example.com/v1"}})).is_err());
    // Sent with no transport: the message goes in, the answer is an error.
    let r = call(&mut app, &ctx, "ui.set", json!({"assistantAction": "send", "assistantInput": "ciao"})).unwrap();
    assert_eq!(r["assistant"]["messages"], 1);
    assert_eq!(r["assistant"]["input"], "");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while app.assistant.waiting() {
        assert!(std::time::Instant::now() < deadline);
        crate::assistant::poll(&mut app, &ctx);
    }
    let all = call(&mut app, &ctx, "assistant.inspect", json!({})).unwrap();
    assert_eq!(all["messages"], json!([{"role": "user", "content": "ciao"}]));
    assert!(all["state"]["error"].is_string());
    assert!(call(&mut app, &ctx, "ui.set", json!({"assistantAction": "allow"})).is_err(), "nothing waits");
    assert!(call(&mut app, &ctx, "ui.set", json!({"assistantAction": "fly"})).is_err());
    call(&mut app, &ctx, "ui.set", json!({"assistantAction": "clear"})).unwrap();
    assert!(app.assistant.chat.messages.is_empty());
    call(&mut app, &ctx, "ui.set", json!({"assistantAction": "settings"})).unwrap();
    assert!(app.assistant.settings.is_some());
    call(&mut app, &ctx, "ui.set", json!({"assistantAction": "closeSettings"})).unwrap();
    assert!(app.assistant.settings.is_none());
}

/// A click in the assistant's message box, typed text and Enter, all over the channel, as a
/// person would: the message is sent.
#[test]
fn typing_in_the_assistant_box_and_pressing_enter_sends() {
    let ctx = Context::default();
    let mut app = FrameApp::new(Session::new());
    app.assistant.config.endpoint = "http://localhost:9/v1".into();
    let size = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1009.0));
    let frame = |app: &mut FrameApp| {
        let events = app.take_input();
        crate::frame(&ctx, RawInput { screen_rect: Some(size), events, ..RawInput::default() }, |ui| app.ui(ui));
    };
    for _ in 0..2 {
        frame(&mut app);
    }
    let r = app.ui.panel_rects.iter().find(|(n, _)| *n == "assistant").map(|(_, r)| *r).unwrap();
    let (x, y) = ((r.min.x + r.max.x) / 2.0, r.max.y - 70.0);
    let send = |app: &mut FrameApp, method: &str, params: Value| {
        let (req, rx) = request(method, params);
        app.control_queue.push_back(req);
        frame(app);
        rx.try_recv().map(|r| r.result).unwrap_or_else(|_| Err("no reply".into())).unwrap();
        for _ in 0..3 {
            frame(app);
        }
    };
    send(&mut app, "ui.pointer", json!({"kind": "click", "x": x, "y": y}));
    send(&mut app, "ui.input", json!({"events": [{"text": "Quante posizioni?"}]}));
    assert_eq!(app.assistant.input, "Quante posizioni?");
    send(&mut app, "ui.key", json!({"key": "Enter"}));
    assert_eq!(app.assistant.chat.messages.len(), 1, "Enter sent the message");
    assert!(app.assistant.input.is_empty());
    crate::assistant::stop(&mut app);
}
