//! Everything the window shows from the engine's tables (menu items and paths, command labels,
//! field units, choices) has an Italian entry. Literal `tr("…")` keys are checked by
//! `cargo xtask locales`.

use framecraft_engine::catalog::{SEP, items};
use framecraft_engine::{all_commands, param_docs};
use framecraft_i18n::{Lang, lookup};

use crate::forms::{choices_of, empty_label, unit};

/// Every key the window builds from engine data.
fn shown_keys() -> Vec<String> {
    let mut keys: Vec<String> = Vec::new();
    for m in items() {
        keys.push(m.shown().to_string());
        keys.extend(m.menu.split('/').filter(|p| !p.is_empty() && *p != "Application").map(str::to_string));
    }
    for c in all_commands() {
        keys.push(c.label.to_string());
        for d in param_docs(c.id).unwrap_or_default() {
            let u = unit(d.note);
            // A file extension or a list of values shows as written.
            if u.chars().any(char::is_alphabetic) && !u.starts_with('.') && !u.contains('|') && u != "mm" && u != "m" {
                keys.push(u.to_string());
            }
            if d.note.contains("\"\":") {
                let shown = empty_label(d.note);
                keys.push(shown.trim_start_matches('(').trim_end_matches(')').to_string());
            }
            for (value, desc) in choices_of(d.note).unwrap_or_default() {
                keys.push(if desc.is_empty() { value.replace('_', " ") } else { desc.to_string() });
            }
        }
    }
    keys.retain(|k| k != SEP && !k.is_empty());
    keys.sort();
    keys.dedup();
    keys
}

#[test]
fn every_shown_key_has_an_italian_entry() {
    let missing: Vec<_> = shown_keys().into_iter().filter(|k| lookup(Lang::It, k).is_none()).collect();
    assert!(missing.is_empty(), "{} keys missing from it.toml:\n{}", missing.len(), missing.join("\n"));
}

#[test]
fn shortcut_keys_use_the_italian_keyboard_names() {
    framecraft_i18n::scoped(Lang::It, || {
        assert_eq!(crate::shortcuts::key_names("Ctrl+Shift+S"), "Ctrl+Maiusc+S");
        assert_eq!(crate::shortcuts::key_names("Delete"), "Canc");
    });
    framecraft_i18n::scoped(Lang::En, || assert_eq!(crate::shortcuts::key_names("Ctrl+Shift+S"), "Ctrl+Shift+S"));
}
