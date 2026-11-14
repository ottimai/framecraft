//! Parameter parsing helpers shared by commands (lenient: agents send numbers as strings, ids as
//! "12", lengths as "1200 mm").

use serde_json::Value;

use crate::{Result, bad};

pub fn get<'a>(p: &'a Value, key: &str) -> Option<&'a Value> {
    p.get(key).filter(|v| !v.is_null())
}

/// A finite number: a JSON number, a numeric string ("1200", "1200 mm", "45°") or a boolean.
pub fn f64_of(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64().filter(|f| f.is_finite()),
        Value::String(s) => s.trim().trim_end_matches("mm").trim_end_matches('°').trim().parse::<f64>().ok().filter(|f| f.is_finite()),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

pub fn num(p: &Value, key: &str) -> Option<f64> {
    get(p, key).and_then(f64_of)
}

pub fn num_or(p: &Value, key: &str, d: f64) -> f64 {
    num(p, key).unwrap_or(d)
}

pub fn req_num(cmd: &str, p: &Value, key: &str) -> Result<f64> {
    num(p, key).ok_or_else(|| bad(cmd, format!("`{key}` must be a number")))
}

/// A list index from params: a whole number, never negative (no casting -1 to 0).
pub fn req_index(cmd: &str, p: &Value, key: &str) -> Result<usize> {
    let k = req_num(cmd, p, key)?;
    if !(0.0..1e9).contains(&k) || k.fract() != 0.0 {
        return Err(bad(cmd, format!("`{key}` out of range")));
    }
    Ok(k as usize)
}

/// A whole number in `1..=max` (a quantity, a number of parts).
pub fn req_count(cmd: &str, p: &Value, key: &str, max: u64) -> Result<u64> {
    let k = req_num(cmd, p, key)?;
    if !(1.0..=max as f64).contains(&k) || k.fract() != 0.0 {
        return Err(bad(cmd, format!("`{key}` must be a whole number from 1 to {max}")));
    }
    Ok(k as u64)
}

/// `key` when it is there: a whole number in `1..=max`, or an error. Missing means "none".
pub fn opt_count(cmd: &str, p: &Value, key: &str, max: u64) -> Result<Option<u64>> {
    match get(p, key) {
        None => Ok(None),
        Some(_) => req_count(cmd, p, key, max).map(Some),
    }
}

/// `key` when it is there: a number, or an error naming it. Missing means "none".
pub fn opt_num(cmd: &str, p: &Value, key: &str) -> Result<Option<f64>> {
    match get(p, key) {
        None => Ok(None),
        Some(v) => f64_of(v).map(Some).ok_or_else(|| bad(cmd, format!("`{key}` must be a number (got {})", shown(v)))),
    }
}

pub fn string(p: &Value, key: &str) -> Option<String> {
    match get(p, key)? {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

pub fn req_string(cmd: &str, p: &Value, key: &str) -> Result<String> {
    string(p, key).ok_or_else(|| bad(cmd, format!("`{key}` must be a string")))
}

/// `key` when it is there: a string, or an error naming it. Missing means "none".
pub fn opt_string(cmd: &str, p: &Value, key: &str) -> Result<Option<String>> {
    match get(p, key) {
        None => Ok(None),
        Some(v) => string(p, key).map(Some).ok_or_else(|| bad(cmd, format!("`{key}` must be a string (got {})", shown(v)))),
    }
}

pub fn boolean(p: &Value, key: &str) -> Option<bool> {
    bool_of(get(p, key)?)
}

/// A lenient boolean: `true`, `1`, `"yes"`, `"on"`…
pub fn bool_of(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => n.as_f64().map(|f| f != 0.0),
        Value::String(s) => match s.to_ascii_lowercase().as_str() {
            "true" | "yes" | "on" | "1" => Some(true),
            "false" | "no" | "off" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// `key` when it is there: a boolean, or an error naming it. Missing means "none".
pub fn opt_bool(cmd: &str, p: &Value, key: &str) -> Result<Option<bool>> {
    match get(p, key) {
        None => Ok(None),
        Some(v) => bool_of(v).map(Some).ok_or_else(|| bad(cmd, format!("`{key}` must be true or false (got {})", shown(v)))),
    }
}

/// A position id: a whole number or its digits ("12").
pub fn id_of(v: &Value) -> Option<u64> {
    match v {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

pub fn id(p: &Value, key: &str) -> Option<u64> {
    get(p, key).and_then(id_of)
}

pub fn req_id(cmd: &str, p: &Value, key: &str) -> Result<u64> {
    id(p, key).ok_or_else(|| bad(cmd, format!("`{key}` must be a position id")))
}

/// The offending value for an error message, cut to a few dozen characters so a huge param
/// doesn't end up in the error whole.
pub(crate) fn shown(v: &Value) -> String {
    const MAX: usize = 40;
    let text = v.to_string();
    match text.char_indices().nth(MAX) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text,
    }
}

/// `key` when it is there: a position id, or an error naming it. Missing and `null` mean "none",
/// so a command can tell "no position given" (use the selected one) from "a position was given
/// that isn't an id", which is a mistake, not the default. Without this, `{"$step": 0}` reaching a
/// param that isn't resolved yet would silently act on the selected position.
pub fn opt_id(cmd: &str, p: &Value, key: &str) -> Result<Option<u64>> {
    match get(p, key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => id_of(v).map(Some).ok_or_else(|| bad(cmd, format!("`{key}` must be a position id (got {})", shown(v)))),
    }
}

/// `key` when it is there: a whole, non-negative number, or an error. Missing means "none".
pub fn opt_index(cmd: &str, p: &Value, key: &str) -> Result<Option<usize>> {
    match get(p, key) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => req_index(cmd, p, key).map(Some),
    }
}

/// Serde-deserialize `key` leniently into `T`.
pub fn parse<T: serde::de::DeserializeOwned>(cmd: &str, p: &Value, key: &str) -> Result<Option<T>> {
    match get(p, key) {
        None => Ok(None),
        Some(v) => serde_json::from_value(v.clone()).map(Some).map_err(|e| bad(cmd, format!("`{key}`: {e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_are_lenient_but_finite() {
        assert_eq!(f64_of(&json!("1200 mm")), Some(1200.0));
        assert_eq!(f64_of(&json!(" 45° ")), Some(45.0));
        assert_eq!(f64_of(&json!("NaN")), None);
        assert_eq!(f64_of(&json!("inf")), None);
        assert_eq!(f64_of(&json!([1])), None);
    }

    #[test]
    fn counts_are_whole_and_bounded() {
        assert_eq!(req_count("x", &json!({"n": 3}), "n", 10).unwrap(), 3);
        for bad in [json!(0), json!(-1), json!(2.5), json!(11), json!("x")] {
            assert!(req_count("x", &json!({ "n": bad }), "n", 10).is_err(), "{bad}");
        }
        assert_eq!(opt_count("x", &json!({}), "n", 10).unwrap(), None);
    }

    #[test]
    fn ids_and_shown_values() {
        assert_eq!(id_of(&json!("12")), Some(12));
        assert_eq!(id_of(&json!(-1)), None);
        assert!(opt_id("x", &json!({"id": {"$step": 0}}), "id").is_err());
        assert_eq!(opt_id("x", &json!({"id": null}), "id").unwrap(), None);
        let long = json!("é".repeat(100));
        assert!(shown(&long).chars().count() <= 41);
    }
}
