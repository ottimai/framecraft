//! Interface text: [`framecraft_i18n`], re-exported so panels write `tr("…")`.

pub use framecraft_i18n::{Lang, current, fmt, set, tr, trf};

/// The language the interface shows, by its own name (`English`, `Italiano`).
pub fn language() -> &'static str {
    current().name()
}
