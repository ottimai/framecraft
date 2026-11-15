//! Interface text. A key is the English text itself; a locale file (`locales/*.toml`, baked into
//! the binary) maps it to a translation, and a key it lacks shows in English. Only English ships
//! so far, so every key shows as written.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The baked locale: `[meta] name` and the `[ui]` table.
const EN: &str = include_str!("../locales/en.toml");

pub struct Locale {
    pub name: String,
    pub text: HashMap<String, String>,
}

/// Read a locale file. A file that doesn't parse gives an empty locale (every key in English).
pub fn parse(source: &str) -> Locale {
    let table = toml::from_str::<toml::Table>(source).unwrap_or_default();
    let name = table.get("meta").and_then(|m| m.get("name")).and_then(toml::Value::as_str).unwrap_or("English").to_string();
    let text = table
        .get("ui")
        .and_then(toml::Value::as_table)
        .map(|t| t.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
        .unwrap_or_default();
    Locale { name, text }
}

fn locale() -> &'static Locale {
    static LOCALE: OnceLock<Locale> = OnceLock::new();
    LOCALE.get_or_init(|| parse(EN))
}

/// The interface text for `key` (its English text).
pub fn tr(key: &'static str) -> &'static str {
    locale().text.get(key).map(String::as_str).unwrap_or(key)
}

/// The language the interface shows.
pub fn language() -> &'static str {
    &locale().name
}

#[cfg(test)]
#[path = "i18n_tests.rs"]
mod tests;
