use egui::{Event, Key, KeyboardShortcut, Modifiers, RawInput};
use framecraft_engine::{Session, catalog};

use super::*;
use crate::FrameApp;

fn press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
}

/// One frame of `app` that handles shortcuts with `events` pressed.
fn frame(app: &mut FrameApp, ctx: &egui::Context, events: Vec<Event>) {
    let input = RawInput { events, ..RawInput::default() };
    crate::frame(ctx, input, |ui| handle(app, ui.ctx()));
}

#[test]
fn notation_parses() {
    assert_eq!(parse("Cmd+N"), Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::N)));
    assert_eq!(parse("Shift+Cmd+S"), Some(KeyboardShortcut::new(Modifiers::SHIFT | Modifiers::COMMAND, Key::S)));
    assert_eq!(parse("F9"), Some(KeyboardShortcut::new(Modifiers::NONE, Key::F9)));
    assert_eq!(parse("Delete"), Some(KeyboardShortcut::new(Modifiers::NONE, Key::Delete)));
    for bad in ["", "Cmd+", "Hyper+N", "Cmd+NotAKey", "+"] {
        assert_eq!(parse(bad), None, "{bad:?}");
    }
}

/// Every default shortcut parses, names a command the window can run, and is taken once.
#[test]
fn every_default_shortcut_parses_once() {
    let table = table();
    assert_eq!(table.len(), catalog::shortcuts().len());
    for (id, s) in &table {
        assert!(FrameApp::implemented(id), "{id} has a shortcut but no command");
        assert_eq!(table.iter().filter(|(_, t)| t == s).count(), 1, "{id} shares its keys");
    }
}

#[test]
fn more_specific_shortcuts_come_first() {
    let table = table();
    let at = |id: &str| table.iter().position(|(i, _)| *i == id).unwrap();
    assert!(at("file.saveAs") < at("file.save"));
}

#[test]
fn shift_cmd_s_is_save_as_not_save() {
    let (ctx, mut app) = (egui::Context::default(), FrameApp::new(Session::new()));
    frame(&mut app, &ctx, vec![press(Key::S, Modifiers::SHIFT | Modifiers::COMMAND)]);
    assert_eq!(app.form.as_ref().map(|f| f.id), Some("file.saveAs"));
}

#[test]
fn a_shortcut_runs_its_command() {
    let (ctx, mut app) = (egui::Context::default(), FrameApp::new(Session::new()));
    frame(&mut app, &ctx, vec![press(Key::I, Modifiers::COMMAND)]);
    assert_eq!(app.form.as_ref().map(|f| f.id), Some("position.add"), "Cmd+I opens the new item form");
    // While the form is open, keys are its own.
    frame(&mut app, &ctx, vec![press(Key::N, Modifiers::COMMAND)]);
    assert_eq!(app.form.as_ref().map(|f| f.id), Some("position.add"));
}

#[test]
fn keys_without_a_shortcut_do_nothing() {
    let (ctx, mut app) = (egui::Context::default(), FrameApp::new(Session::new()));
    frame(&mut app, &ctx, vec![press(Key::K, Modifiers::COMMAND), press(Key::N, Modifiers::NONE)]);
    assert!(app.form.is_none());
    assert!(app.ui.error.is_none());
}

#[test]
fn shortcut_text_follows_the_platform() {
    let ctx = egui::Context::default();
    let text = text(&ctx, "file.new").unwrap();
    assert!(text.ends_with('N'), "{text}");
    assert_eq!(super::text(&ctx, "position.nope"), None);
}
