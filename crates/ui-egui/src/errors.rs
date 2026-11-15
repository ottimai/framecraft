//! Engine errors as the window shows them: in the interface language, naming commands by their
//! label and parameters by their field. The engine's own text stays English (the control channel,
//! the CLI and the logs read it); here its fixed parts are looked up, and a message with no
//! translation shows as written.

use framecraft_engine::{EngineError, find_command};

use crate::forms::label;
use crate::i18n::{tr, trf};

/// `e` in the interface language.
pub fn shown(e: &EngineError) -> String {
    match e {
        EngineError::UnknownCommand(id) => trf("unknown command `{command}`", &[("command", id)]),
        EngineError::Disabled(cmd, why) => trf("{command} is not available right now: {why}", &[("command", &command(cmd)), ("why", &message(why))]),
        EngineError::BadParams { cmd, msg } => trf("{command}: {why}", &[("command", &command(cmd)), ("why", &message(msg))]),
        EngineError::NoDocument => tr("no open job").to_string(),
        EngineError::NoPosition(id) => trf("no item with id {id}", &[("id", id)]),
        EngineError::Other(msg) => message(msg),
        EngineError::Internal { cmd, msg } => trf(
            "internal error in {command}: {why} (the job was left as it was before; please report this bug)",
            &[("command", &command(cmd)), ("why", msg)],
        ),
    }
}

/// A command by its label, `id` when it has none.
fn command(id: &str) -> String {
    find_command(id).map_or_else(|| id.to_string(), |c| tr(c.label).to_string())
}

/// A message: its translation when it has one; otherwise, for "step 3: …" its step, and for
/// "`width` must be a number" the field's label and the rest translated; otherwise the
/// placeholder key it was made from ([`framecraft_i18n::message`]).
pub fn message(msg: &str) -> String {
    if let Some(t) = framecraft_i18n::lookup(framecraft_i18n::current(), msg) {
        return t.to_string();
    }
    if let Some((step, rest)) = msg.strip_prefix("step ").and_then(|r| r.split_once(": "))
        && step.chars().all(|c| c.is_ascii_digit())
    {
        return trf("step {step}: {why}", &[("step", &step), ("why", &message(rest))]);
    }
    if let Some((name, rest)) = msg.strip_prefix('`').and_then(|r| r.split_once('`'))
        && !name.is_empty()
    {
        let rest = rest.trim_start_matches(':').trim_start();
        return format!("{}: {}", label(name), message(rest));
    }
    framecraft_i18n::message(msg)
}

#[cfg(test)]
#[path = "errors_tests.rs"]
mod tests;
