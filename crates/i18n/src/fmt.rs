//! Numbers, money and dates as a person reads them in the current language: `1,234.56` and
//! `2026-11-15` in English, `1.234,56` and `15/11/2026` in Italian. Saved files and JSON never go
//! through here. [`parse_num`] reads what someone types in either convention.

use crate::{Lang, current};

/// The decimal separator.
fn point(lang: Lang) -> char {
    match lang {
        Lang::En => '.',
        Lang::It => ',',
    }
}

/// The thousands separator.
fn thousands(lang: Lang) -> char {
    match lang {
        Lang::En => ',',
        Lang::It => '.',
    }
}

/// What a number that can't be shown reads as.
pub const NONE: &str = "–";

/// `v` with `places` decimals and the language's decimal separator, ungrouped: `612.5`, `612,5`.
pub fn num(v: f64, places: usize) -> String {
    num_in(current(), v, places)
}

/// [`num`] in `lang`.
pub fn num_in(lang: Lang, v: f64, places: usize) -> String {
    if !v.is_finite() {
        return NONE.into();
    }
    let s = format!("{v:.places$}");
    if point(lang) == '.' { s } else { s.replace('.', ",") }
}

/// `v` with `places` decimals and thousands grouped: `12,345.60`, `12.345,60`.
pub fn grouped(v: f64, places: usize) -> String {
    grouped_in(current(), v, places)
}

/// [`grouped`] in `lang`.
pub fn grouped_in(lang: Lang, v: f64, places: usize) -> String {
    if !v.is_finite() || v.abs() >= 1e15 {
        return NONE.into();
    }
    let places = places.min(9);
    let s = format!("{:.places$}", v.abs());
    let (whole, frac) = s.split_once('.').unwrap_or((s.as_str(), ""));
    let mut out = String::with_capacity(s.len() + whole.len() / 3 + 1);
    // `-0.00` reads as `0.00`.
    if v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') {
        out.push('-');
    }
    let n = whole.len();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (n - i).is_multiple_of(3) {
            out.push(thousands(lang));
        }
        out.push(c);
    }
    if !frac.is_empty() {
        out.push(point(lang));
        out.push_str(frac);
    }
    out
}

/// How a currency code shows after an amount: Italian writes the euro as `€`.
pub fn currency(code: &str) -> &str {
    currency_in(current(), code)
}

/// [`currency`] in `lang`.
pub fn currency_in(lang: Lang, code: &str) -> &str {
    match (lang, code) {
        (Lang::It, "EUR") => "€",
        _ => code,
    }
}

/// An amount to the cent, grouped, then the currency: `1,234.50 EUR`, `1.234,50 €`. An empty
/// currency leaves just the amount.
pub fn money(v: f64, currency_code: &str) -> String {
    money_in(current(), v, currency_code)
}

/// [`money`] in `lang`.
pub fn money_in(lang: Lang, v: f64, currency_code: &str) -> String {
    let amount = grouped_in(lang, v, 2);
    let c = currency_in(lang, currency_code.trim());
    if c.is_empty() || amount == NONE { amount } else { format!("{amount} {c}") }
}

/// A length or angle as a label: whole numbers without decimals, otherwise one decimal (`1200`,
/// `612.5`, `612,5`). Not finite: `?`.
pub fn mm(v: f64) -> String {
    mm_in(current(), v)
}

/// [`mm`] in `lang`.
pub fn mm_in(lang: Lang, v: f64) -> String {
    if !v.is_finite() {
        return "?".into();
    }
    let tenths = (v * 10.0).round();
    if tenths.abs() >= 1e15 {
        return "?".into();
    }
    // Inside the exactly representable range, so the cast is exact.
    let t = tenths as i64;
    if t % 10 == 0 { format!("{}", t / 10) } else { num_in(lang, tenths / 10.0, 1) }
}

/// A percentage with `places` decimals: `12.5 %`, `12,5 %`.
pub fn pct(v: f64, places: usize) -> String {
    pct_in(current(), v, places)
}

/// [`pct`] in `lang`.
pub fn pct_in(lang: Lang, v: f64, places: usize) -> String {
    let n = num_in(lang, v, places);
    if n == NONE { n } else { format!("{n} %") }
}

/// A date as the language writes it: `2026-11-15`, `15/11/2026`.
pub fn date(d: chrono::NaiveDate) -> String {
    date_in(current(), d)
}

/// [`date`] in `lang`.
pub fn date_in(lang: Lang, d: chrono::NaiveDate) -> String {
    match lang {
        Lang::En => d.format("%Y-%m-%d").to_string(),
        Lang::It => d.format("%d/%m/%Y").to_string(),
    }
}

/// A number as someone typed it, in either convention: `1200.5`, `1200,5`, `1,234.5`,
/// `1.234,5`, with an optional `mm` or `%` after it. When both separators appear the last one is
/// the decimal point; a lone separator, used once, is the decimal point; one used more than once
/// groups thousands. `None` when it isn't a finite number.
pub fn parse_num(text: &str) -> Option<f64> {
    let t = text.trim();
    let t = t.strip_suffix("mm").or_else(|| t.strip_suffix('%')).unwrap_or(t).trim();
    if t.is_empty() || t.len() > 64 {
        return None;
    }
    let (dots, commas) = (t.matches('.').count(), t.matches(',').count());
    let cleaned: String = match (dots, commas) {
        (0, 0) => t.to_string(),
        (_, 0) if dots > 1 => t.replace('.', ""),
        (0, _) if commas > 1 => t.replace(',', ""),
        (_, 0) => t.to_string(),
        (0, _) => t.replace(',', "."),
        _ => {
            let last_dot = t.rfind('.').unwrap_or(0);
            let last_comma = t.rfind(',').unwrap_or(0);
            if last_comma > last_dot { t.replace('.', "").replace(',', ".") } else { t.replace(',', "") }
        }
    };
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
}
