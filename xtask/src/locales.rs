//! `cargo xtask locales`: every literal key the code shows through `tr("…")`, `trf("…", …)`,
//! `tr_in(lang, "…")` or `trf_in(lang, "…", …)` has an Italian entry, so a new string can't ship
//! in English by accident. Keys built from engine tables (menus, command labels, choices) are
//! checked by `crates/ui-egui/src/locales_tests.rs`. Tests and the i18n crate itself are skipped.

use std::collections::BTreeSet;
use std::path::Path;

use framecraft_i18n::{Lang, keys};

pub fn check(root: &Path) -> bool {
    let known: BTreeSet<&str> = keys(Lang::It).collect();
    let mut used = BTreeSet::new();
    for dir in ["crates", "apps"] {
        crate::walk(&root.join(dir), &mut |p| {
            let name = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
            let rel = p.strip_prefix(root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            if !name.ends_with(".rs") || name.ends_with("tests.rs") || rel.starts_with("crates/i18n/") || rel.contains("/target/") {
                return;
            }
            if let Ok(text) = std::fs::read_to_string(p) {
                // Comments may quote a call (`tr("…")`); they are not keys.
                let code: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
                for k in literal_keys(&code) {
                    used.insert((k, rel.clone()));
                }
            }
        });
    }
    let missing: Vec<_> = used.iter().filter(|(k, _)| !known.contains(k.as_str())).collect();
    if !missing.is_empty() {
        eprintln!("keys without an entry in crates/i18n/locales/it.toml:");
        for (k, file) in &missing {
            eprintln!("  {file}: {k:?}");
        }
        return false;
    }
    eprintln!("locales: ok ({} literal keys)", used.iter().map(|(k, _)| k).collect::<BTreeSet<_>>().len());
    true
}

/// The string literals passed as keys in `text`. A call whose key is not a literal is skipped.
pub fn literal_keys(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for call in ["tr(", "trf(", "tr_in(", "trf_in("] {
        let mut rest = text;
        while let Some(at) = rest.find(call) {
            let before = rest.get(..at).and_then(|b| b.chars().last());
            rest = rest.get(at + call.len()..).unwrap_or_default();
            // `str(`, `attr(`… are other functions.
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let mut arg = rest.trim_start();
            if call.ends_with("_in(") {
                // Skip the language argument.
                let Some(comma) = arg.find(',') else { continue };
                arg = arg.get(comma + 1..).unwrap_or_default().trim_start();
            }
            if let Some(s) = string_literal(arg) {
                out.push(s);
            }
        }
    }
    out
}

/// The value of the plain string literal `"…"` that `s` starts with.
fn string_literal(s: &str) -> Option<String> {
    let mut chars = s.strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                '\'' => out.push('\''),
                '0' => out.push('\0'),
                _ => return None,
            },
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::literal_keys;

    #[test]
    fn finds_literal_keys_only() {
        let src = r#"tr("Save") + &trf("{n} items", &[("n", &1)]); tr(name); str("x"); tr_in(Lang::It, "Page")"#;
        assert_eq!(literal_keys(src), vec!["Save", "{n} items", "Page"]);
    }
}
