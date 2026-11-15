//! Application settings that are not part of a job: the interface language.

use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::params::req_string;
use crate::{Result, Session, bad, spec};

pub fn specs() -> Vec<CommandSpec> {
    vec![spec!("app.setLanguage", "Language", "{lang (en: English | it: Italiano)}", false, set_language)]
}

/// Show the interface (menus, forms, tables, printouts) in another language. Data, JSON and the
/// CLI's own messages stay English. The desktop app saves the choice for the next start.
fn set_language(_s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "app.setLanguage";
    let code = req_string(cmd, p, "lang")?;
    let lang = framecraft_i18n::Lang::from_code(&code).ok_or_else(|| {
        let known: Vec<_> = framecraft_i18n::Lang::ALL.iter().map(|l| l.code()).collect();
        bad(cmd, format!("`lang` must be one of {}", known.join(", ")))
    })?;
    framecraft_i18n::set(lang);
    Ok(json!({"language": lang.code(), "name": lang.name()}))
}
