//! Keyboard shortcuts. The defaults live in the menu mirror (`Cmd+N`, `Shift+Cmd+S`, `F9`,
//! `Delete`); a key press goes the same way as a ribbon click, so a command that needs input
//! opens its form.

use egui::{Key, KeyboardShortcut, Modifiers};
use framecraft_engine::catalog;

use crate::FrameApp;

/// Parse the menu mirror's notation: modifiers (`Cmd`, `Ctrl`, `Shift`, `Alt`) then one key,
/// joined by `+`. `Cmd` is ⌘ on macOS and Ctrl elsewhere. `None` for anything else.
pub fn parse(notation: &str) -> Option<KeyboardShortcut> {
    let mut parts: Vec<&str> = notation.split('+').map(str::trim).collect();
    let key = Key::from_name(parts.pop()?)?;
    let mut modifiers = Modifiers::NONE;
    for m in parts {
        modifiers |= match m {
            "Cmd" => Modifiers::COMMAND,
            "Ctrl" => Modifiers::CTRL,
            "Shift" => Modifiers::SHIFT,
            "Alt" => Modifiers::ALT,
            _ => return None,
        };
    }
    Some(KeyboardShortcut::new(modifiers, key))
}

/// How many modifiers a shortcut holds: egui ignores extra Shift and Alt when it matches, so
/// `Shift+Cmd+S` has to be tried before `Cmd+S`.
fn weight(s: &KeyboardShortcut) -> usize {
    let m = s.modifiers;
    [m.alt, m.shift, m.ctrl || m.command || m.mac_cmd].into_iter().filter(|b| *b).count()
}

/// Every default shortcut that parses, the most specific first.
pub fn table() -> Vec<(&'static str, KeyboardShortcut)> {
    let mut list: Vec<_> = catalog::shortcuts().iter().filter_map(|(id, keys)| Some((*id, parse(keys)?))).collect();
    list.sort_by_key(|(_, s)| std::cmp::Reverse(weight(s)));
    list
}

/// A command's shortcut as this platform writes it (`Ctrl+N`, `⌘N`), for menus and tooltips.
pub fn text(ctx: &egui::Context, id: &str) -> Option<String> {
    let s = parse(catalog::shortcut(id)?)?;
    Some(key_names(&ctx.format_shortcut(&s)))
}

/// A shortcut as egui writes it (`Ctrl+Shift+S`), with the key names of the interface language
/// (Italian keyboards label Shift `Maiusc` and Delete `Canc`).
pub fn key_names(text: &str) -> String {
    // "Delete" is also a menu item, so the key names have keys of their own.
    let key = |name: &'static str, en: &'static str| framecraft_i18n::lookup(framecraft_i18n::current(), name).unwrap_or(en);
    text.split('+')
        .map(|k| match k {
            "Shift" => key("Shift key", "Shift"),
            "Delete" | "Del" => key("Delete key", "Delete"),
            other => other,
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Run the command of a shortcut pressed this frame. Keys belong to the text field being typed
/// in, and to an open form or question, first.
pub fn handle(app: &mut FrameApp, ctx: &egui::Context) {
    if app.form.is_some() || app.ui.confirm_quit || ctx.text_edit_focused() {
        return;
    }
    let table = table();
    let hit = ctx.input_mut(|i| table.iter().find(|(_, s)| i.consume_shortcut(s)).map(|(id, _)| *id));
    if let Some(id) = hit {
        let _ = app.invoke(id);
    }
}

#[cfg(test)]
#[path = "shortcuts_tests.rs"]
mod tests;
