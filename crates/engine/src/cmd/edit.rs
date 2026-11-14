//! Undo, redo, repeat the last edit, and run several commands as one undo step.

use serde_json::{Value, json};

use crate::batch::BatchStep;
use crate::cmd::CommandSpec;
use crate::params::{get, string};
use crate::{EngineError, Result, Session, bad, spec};

/// The most steps one batch runs.
pub const MAX_BATCH_STEPS: usize = 100_000;

/// How deep batches (and other groups) nest. Each level is a few stack frames; without a bound a
/// batch built in code (not parsed, so serde's recursion limit never saw it) could overflow the
/// stack, which no guard catches.
pub const MAX_BATCH_NESTING: usize = 16;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!("edit.undo", "Undo", "{}", false, |s, _| Ok(json!({"undone": s.undo()?}))),
        spec!("edit.redo", "Redo", "{}", false, |s, _| Ok(json!({"redone": s.redo()?}))),
        spec!("edit.repeat", "Repeat", "{}", true, repeat),
        spec!(
            "command.batch",
            "Run several commands",
            "{label?, onError? (abort|continue), commands: [{command, params, as?}]} (one undo step)",
            false,
            batch
        ),
    ]
}

/// Run the last undoable command again, with the same params.
fn repeat(s: &mut Session, _p: &Value) -> Result<Value> {
    let Some((id, p)) = s.last_command.clone().filter(|(id, _)| id != "edit.repeat") else {
        return Err(EngineError::Disabled("edit.repeat".into(), "nothing to repeat".into()));
    };
    let spec = crate::find_command(&id).ok_or_else(|| EngineError::UnknownCommand(id.clone()))?;
    (spec.run)(s, &p)
}

fn batch(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "command.batch";
    if s.group_depth >= MAX_BATCH_NESTING {
        return Err(bad(cmd, format!("batches nest at most {MAX_BATCH_NESTING} deep")));
    }
    // `continue` rolls back only the failed steps and returns one outcome per step.
    let continue_on_error = match get(p, "onError") {
        None => false,
        Some(Value::String(mode)) if mode == "abort" => false,
        Some(Value::String(mode)) if mode == "continue" => true,
        Some(_) => return Err(bad(cmd, "`onError` must be \"abort\" or \"continue\"")),
    };
    let label = string(p, "label").filter(|l| !l.trim().is_empty()).unwrap_or_else(|| "Batch".into());
    let steps: Vec<BatchStep> = match get(p, "commands") {
        Some(Value::Array(a)) if a.len() > MAX_BATCH_STEPS => {
            return Err(bad(cmd, format!("a batch runs at most {MAX_BATCH_STEPS} steps")));
        }
        Some(Value::Array(a)) => {
            let mut out = Vec::with_capacity(a.len());
            for (i, c) in a.iter().enumerate() {
                let id = c.get("command").and_then(Value::as_str).ok_or_else(|| bad(cmd, format!("step {i} has no `command`")))?;
                crate::batch::refuse_unknown_step_keys(i, c)?;
                let params = c.get("params").cloned().unwrap_or_else(|| json!({}));
                out.push(BatchStep { name: crate::batch::step_name(i, c)?, ..BatchStep::new(id, params) });
            }
            out
        }
        _ => return Err(bad(cmd, "`commands` must be an array")),
    };
    Ok(Value::Array(if continue_on_error { s.batch_continue(&label, &steps)? } else { s.batch(&label, &steps)? }))
}
