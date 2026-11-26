//! Application settings that are not part of a job: the interface language, the theme and the
//! catalog new jobs start on; and the update check.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::params::{opt_string, req_string};
use crate::{Result, Session, bad, spec};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!("app.setLanguage", "Language", "{lang (en: English | it: Italiano)}", false, set_language),
        spec!(
            "app.options",
            "Options",
            "{language? (en: English | it: Italiano), theme? (light | dark), catalog? (a loaded catalog's id: the one new jobs start on; empty: the active job's)}",
            false,
            options
        ),
        spec!("app.checkForUpdates", "Check for updates…", "{}", false, check_for_updates),
    ]
}

/// FrameCraft's own: the running version. From the menu, the desktop app opens its update window
/// (the latest release of FrameCraft's repository, downloaded and swapped in); the engine itself
/// never touches the network.
fn check_for_updates(s: &mut Session, _p: &Value) -> Result<Value> {
    s.request_ui("updates", json!({}));
    Ok(json!({"version": env!("CARGO_PKG_VERSION"), "window": "updates"}))
}

/// The options `app.options` sets. The desktop app saves them with its settings and applies the
/// theme; a session without a window keeps them for its own new jobs.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppOptions {
    /// `light` or `dark`; unset: the window's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// The catalog new jobs start on; unset: the active job's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalog: Option<String>,
}

fn language(cmd: &str, code: &str) -> Result<framecraft_i18n::Lang> {
    framecraft_i18n::Lang::from_code(code).ok_or_else(|| {
        let known: Vec<_> = framecraft_i18n::Lang::ALL.iter().map(|l| l.code()).collect();
        bad(cmd, format!("`lang` must be one of {}", known.join(", ")))
    })
}

/// Show the interface (menus, forms, tables, printouts) in another language. Data, JSON and the
/// CLI's own messages stay English. The desktop app saves the choice for the next start.
fn set_language(_s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "app.setLanguage";
    let lang = language(cmd, &req_string(cmd, p, "lang")?)?;
    framecraft_i18n::set(lang);
    Ok(json!({"language": lang.code(), "name": lang.name()}))
}

fn options(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "app.options";
    let lang = match opt_string(cmd, p, "language")? {
        Some(code) => Some(language(cmd, code.trim())?),
        None => None,
    };
    let mut o = s.options.clone();
    if let Some(t) = opt_string(cmd, p, "theme")? {
        match t.trim() {
            "light" | "dark" => o.theme = Some(t.trim().to_string()),
            _ => return Err(bad(cmd, "`theme` must be light or dark")),
        }
    }
    if let Some(c) = opt_string(cmd, p, "catalog")? {
        let c = c.trim();
        o.catalog = if c.is_empty() { None } else { Some(s.catalog(c)?.id.clone()) };
    }
    if let Some(l) = lang {
        framecraft_i18n::set(l);
    }
    s.options = o;
    Ok(json!({
        "language": framecraft_i18n::current().code(),
        "theme": s.options.theme,
        "catalog": s.options.catalog,
    }))
}
