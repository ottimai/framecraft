//! FrameCraft interface text and number formats.
//!
//! A key is the English text itself. Each language's table (`locales/<code>.toml`, baked in by
//! `build.rs`) maps it to the translation, and a key a table lacks shows in English, so English
//! needs no entries. Text with values in it uses `{name}` placeholders ([`trf`]).
//!
//! The language is process-wide ([`set`], [`current`]). A thread can show another one for a while
//! ([`scoped`]): a printout in Italian from an English session, or a test that must not race the
//! others. Data never changes with the language: saved files, JSON and identifiers stay English
//! and use `.` decimals; only what a person reads goes through [`tr`] and [`fmt`].
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::cell::Cell;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};

pub mod fmt;

/// One language's table: its code, its name for itself, and its `(key, text)` rows sorted by key.
type Table = (&'static str, &'static str, &'static [(&'static str, &'static str)]);

mod baked {
    use super::Table;
    include!(concat!(env!("OUT_DIR"), "/locales.rs"));
}

/// A language the interface can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Lang {
    #[default]
    En,
    It,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::It];

    /// The ISO 639-1 code: `en`, `it`.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::It => "it",
        }
    }

    /// The language's own name for itself: `English`, `Italiano`.
    pub fn name(self) -> &'static str {
        table(self).map_or(self.code(), |(_, name, _)| name)
    }

    /// The language a code or OS locale names (`it`, `it-IT`, `it_IT.UTF-8`, `Italian`), if the
    /// interface has it.
    pub fn from_code(code: &str) -> Option<Lang> {
        let base = code.trim().split(['-', '_', '.', '@']).next().unwrap_or_default().to_ascii_lowercase();
        match base.as_str() {
            "en" | "english" | "c" | "posix" => Some(Lang::En),
            "it" | "italian" | "italiano" => Some(Lang::It),
            _ => None,
        }
    }

    fn index(self) -> u8 {
        match self {
            Lang::En => 0,
            Lang::It => 1,
        }
    }

    fn from_index(i: u8) -> Lang {
        if i == 1 { Lang::It } else { Lang::En }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

thread_local! {
    static SCOPED: Cell<Option<Lang>> = const { Cell::new(None) };
}

/// Show `lang` from now on, in every thread without a [`scoped`] language and in this one (a
/// scope on this thread shows it until the scope ends, then goes back to what it showed before).
pub fn set(lang: Lang) {
    CURRENT.store(lang.index(), Ordering::Relaxed);
    SCOPED.with(|s| {
        if s.get().is_some() {
            s.set(Some(lang));
        }
    });
}

/// The language this thread shows.
pub fn current() -> Lang {
    SCOPED.with(Cell::get).unwrap_or_else(|| Lang::from_index(CURRENT.load(Ordering::Relaxed)))
}

/// Run `f` with this thread showing `lang`, then go back to what it showed before.
pub fn scoped<R>(lang: Lang, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<Lang>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let prev = self.0;
            SCOPED.with(|s| s.set(prev));
        }
    }
    let _restore = Restore(SCOPED.with(|s| s.replace(Some(lang))));
    f()
}

fn table(lang: Lang) -> Option<&'static Table> {
    baked::TABLES.get(usize::from(lang.index()))
}

/// The text for `key` (its English text) in `lang`; `None` when the table lacks it.
pub fn lookup(lang: Lang, key: &str) -> Option<&'static str> {
    let (_, _, rows) = table(lang)?;
    let i = rows.binary_search_by(|(k, _)| (*k).cmp(key)).ok()?;
    rows.get(i).map(|(_, v)| *v)
}

/// The text for `key` in `lang`, or the key itself.
pub fn tr_in(lang: Lang, key: &str) -> &str {
    lookup(lang, key).unwrap_or(key)
}

/// The text for `key` (its English text) in the current language, or the key itself.
pub fn tr(key: &str) -> &str {
    tr_in(current(), key)
}

/// The text for `key` with each `{name}` replaced by its value. A placeholder without a value is
/// left as written.
pub fn trf(key: &str, args: &[(&str, &dyn Display)]) -> String {
    fill(tr(key), args)
}

/// [`trf`] in `lang`.
pub fn trf_in(lang: Lang, key: &str, args: &[(&str, &dyn Display)]) -> String {
    fill(tr_in(lang, key), args)
}

fn fill(text: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(rest.get(..open).unwrap_or_default());
        let after = rest.get(open + 1..).unwrap_or_default();
        let value = after.find('}').and_then(|close| {
            let name = after.get(..close)?;
            let (_, v) = args.iter().find(|(n, _)| *n == name)?;
            Some((close, v))
        });
        match value {
            Some((close, v)) => {
                out.push_str(&v.to_string());
                rest = after.get(close + 1..).unwrap_or_default();
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Text that came from code below the interface (an engine error, a calculation warning), in the
/// current language. See [`message_in`].
pub fn message(text: &str) -> String {
    message_in(current(), text)
}

/// `text` in `lang`: its translation when the table has it as a key; otherwise the key with
/// `{name}` placeholders it was made from (the one with most fixed text, when several fit),
/// translated, with the values put back. A value named `why`, `name` or `what` is itself
/// translated the same way, so "position P1: light 0: the series has no …" translates at every
/// level. A value named `kind` (a kind of catalog record) is looked up as `kind: <value>`. Text
/// that fits no key shows as written.
pub fn message_in(lang: Lang, text: &str) -> String {
    message_depth(lang, text, 0)
}

fn message_depth(lang: Lang, text: &str, depth: u8) -> String {
    if let Some(t) = lookup(lang, text) {
        return t.to_string();
    }
    let Some((_, _, rows)) = table(lang) else { return text.to_string() };
    // The fitting key with most fixed text: (fixed bytes, its translation, the values).
    type Fit<'t> = (usize, &'static str, Vec<(&'t str, &'t str)>);
    let mut best: Option<Fit<'_>> = None;
    for (key, translated) in rows.iter() {
        if !key.contains('{') {
            continue;
        }
        let fixed = key.len() - placeholders_len(key);
        if best.as_ref().is_some_and(|(f, _, _)| *f >= fixed) {
            continue;
        }
        if let Some(values) = unfill(key, text) {
            best = Some((fixed, translated, values));
        }
    }
    let Some((_, translated, values)) = best else { return text.to_string() };
    let owned: Vec<(&str, String)> = values
        .into_iter()
        .map(|(name, v)| {
            let v = match name {
                "why" | "name" | "what" if depth < 4 => message_depth(lang, v, depth + 1),
                // A kind of catalog record, with its article where the language has one.
                "kind" => lookup(lang, &format!("kind: {v}")).map_or_else(|| v.to_string(), str::to_string),
                _ => v.to_string(),
            };
            (name, v)
        })
        .collect();
    let args: Vec<(&str, &dyn Display)> = owned.iter().map(|(n, v)| (*n, v as &dyn Display)).collect();
    fill(translated, &args)
}

/// The bytes the `{name}` placeholders of `key` take.
fn placeholders_len(key: &str) -> usize {
    let mut n = 0;
    let mut rest = key;
    while let Some(open) = rest.find('{') {
        let after = rest.get(open..).unwrap_or_default();
        match after.find('}') {
            Some(close) => {
                n += close + 1;
                rest = after.get(close + 1..).unwrap_or_default();
            }
            None => break,
        }
    }
    n
}

/// The values of `template`'s placeholders when `text` was made from it, each as short as it can
/// be (the last takes what is left). Two placeholders in a row, or an empty value, don't fit.
fn unfill<'t>(template: &'t str, text: &'t str) -> Option<Vec<(&'t str, &'t str)>> {
    // Fixed text and placeholder names, alternating, starting with fixed text.
    let mut parts: Vec<&str> = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let after = rest.get(open + 1..)?;
        let close = after.find('}')?;
        parts.push(rest.get(..open)?);
        parts.push(after.get(..close)?);
        rest = after.get(close + 1..)?;
    }
    parts.push(rest);
    let mut text = text.strip_prefix(*parts.first()?)?;
    let mut values = Vec::new();
    let mut i = 1;
    while i + 1 < parts.len() {
        let name = *parts.get(i)?;
        let next = *parts.get(i + 1)?;
        let last = i + 2 >= parts.len();
        let end = if last {
            if !text.ends_with(next) {
                return None;
            }
            text.len() - next.len()
        } else {
            if next.is_empty() {
                return None;
            }
            text.find(next)?
        };
        let value = text.get(..end)?;
        if value.is_empty() {
            return None;
        }
        values.push((name, value));
        text = text.get(end + next.len()..)?;
        i += 2;
    }
    if text.is_empty() { Some(values) } else { None }
}

/// Every key `lang`'s table holds, in byte order (for the `cargo xtask locales` check).
pub fn keys(lang: Lang) -> impl Iterator<Item = &'static str> {
    table(lang).map(|(_, _, rows)| *rows).unwrap_or_default().iter().map(|(k, _)| *k)
}

#[cfg(test)]
mod tests;
