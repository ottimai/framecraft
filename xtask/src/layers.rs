//! Crate layering: a crate may depend only on lower layers (or on a crate of its own layer the
//! table below allows). Nothing below the UI depends on egui/eframe/rfd/winit or on networking.

use std::collections::BTreeMap;
use std::process::Command;

/// (crate suffix, layer)
const TABLE: &[(&str, u8)] = &[
    ("geom", 0),
    ("i18n", 0),
    ("doc", 1),
    ("catalog", 1),
    ("calc", 2),
    ("optimize", 2),
    ("render", 3),
    ("format", 3),
    ("pdf", 4),
    ("engine", 5),
    ("update", 5),
    ("assistant", 5),
    ("ui-egui", 6),
];

/// UI crates: only L6 may use them.
const UI: &[&str] = &["egui", "eframe", "rfd", "winit", "egui_extras", "craft-ui"];

/// Networking crates: nothing in the workspace needs them below the apps.
const NETWORK: &[&str] = &["tungstenite", "tokio", "tokio-tungstenite", "mio", "socket2", "reqwest", "ureq", "hyper"];

pub fn check(root: &std::path::Path) -> bool {
    let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .output();
    let Ok(out) = out else { return false };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else { return false };
    let layer: BTreeMap<String, u8> = TABLE.iter().map(|(n, l)| (format!("framecraft-{n}"), *l)).collect();
    let mut ok = true;
    for pkg in v["packages"].as_array().cloned().unwrap_or_default() {
        let name = pkg["name"].as_str().unwrap_or("").to_string();
        let Some(&l) = layer.get(&name) else {
            if name.starts_with("framecraft-") && !matches!(name.as_str(), "framecraft-cli") {
                eprintln!("layers: {name} is not in the layer table (xtask/src/layers.rs)");
                ok = false;
            }
            continue;
        };
        for dep in pkg["dependencies"].as_array().cloned().unwrap_or_default() {
            let dn = dep["name"].as_str().unwrap_or("");
            if dep["kind"].as_str() == Some("dev") {
                continue;
            }
            if l < 6 && UI.contains(&dn) {
                eprintln!("layers: {name} (L{l}) depends on UI crate {dn}");
                ok = false;
            }
            if NETWORK.contains(&dn) {
                eprintln!("layers: {name} (L{l}) depends on networking crate {dn}");
                ok = false;
            }
            if let Some(&dl) = layer.get(dn)
                && dl >= l
                && !(dl == l && same_layer_ok(&name, dn))
            {
                eprintln!("layers: {name} (L{l}) may not depend on {dn} (L{dl})");
                ok = false;
            }
        }
    }
    if ok {
        eprintln!("layers: ok");
    }
    ok
}

fn same_layer_ok(from: &str, to: &str) -> bool {
    // Within L1 a job names catalog items by code only, so doc never needs catalog (or the reverse).
    // Within L2 the calculation charges whole optimised bars when a job prices profiles by the bar;
    // the optimiser knows only lengths and never needs the calculation.
    matches!((from, to), ("framecraft-calc", "framecraft-optimize"))
}
