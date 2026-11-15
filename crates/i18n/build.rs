//! Bake the string tables (`locales/<code>.toml`) into sorted static Rust tables. Nothing is read
//! at run time.
//!
//! A locale file has a `[meta]` table (`name`) and any number of sections (`[ui]`, `[menu]`,
//! `[pdf]`, `[calc]`, `[errors]`); the sections only organise the file and are merged into one
//! table per language, keyed by the English text. A key given twice with different text is a
//! build warning and the first one wins. A file that doesn't parse leaves that language out of
//! the build, with a warning, so it shows in English.

use std::fmt::Write as _;

/// The languages the binary knows, in `Lang` order.
const CODES: &[&str] = &["en", "it"];

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    println!("cargo::rerun-if-changed={}", dir.display());
    let mut o = String::from("pub static TABLES: &[Table] = &[\n");
    for code in CODES {
        let path = dir.join(format!("{code}.toml"));
        println!("cargo::rerun-if-changed={}", path.display());
        let table = match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| t.parse::<toml::Table>().map_err(|e| e.to_string()))
        {
            Ok(t) => t,
            Err(e) => {
                println!("cargo::warning={}: {e}; the language shows in English", path.display());
                toml::Table::new()
            }
        };
        let name = table.get("meta").and_then(|m| m.get("name")).and_then(toml::Value::as_str).unwrap_or(code);
        let mut rows: Vec<(String, String)> = Vec::new();
        for (section, v) in &table {
            if section == "meta" {
                continue;
            }
            let Some(t) = v.as_table() else {
                println!("cargo::warning={}: `{section}` is not a table; left out", path.display());
                continue;
            };
            for (k, v) in t {
                let Some(text) = v.as_str() else {
                    println!("cargo::warning={}: [{section}] `{k}` is not a string; left out", path.display());
                    continue;
                };
                match rows.iter().find(|(key, _)| key == k) {
                    Some((_, first)) if first != text => {
                        println!("cargo::warning={}: `{k}` is given twice with different text; the first wins", path.display());
                    }
                    Some(_) => {}
                    None => rows.push((k.clone(), text.to_string())),
                }
            }
        }
        // Sorted by key (byte order), as the lookup's binary search needs.
        rows.sort();
        let _ = writeln!(o, "    ({code:?}, {name:?}, &[");
        for (k, v) in rows {
            let _ = writeln!(o, "        ({k:?}, {v:?}),");
        }
        let _ = writeln!(o, "    ]),");
    }
    o.push_str("];\n");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("locales.rs");
    if let Err(e) = std::fs::write(&out, o) {
        println!("cargo::warning=writing {}: {e}", out.display());
    }
}
