//! The subcommands that read and write jobs, each through the engine's own commands.

use std::process::ExitCode;

use framecraft_engine::batch::{self, BatchScope, BatchStep};
use framecraft_engine::{Session, file_access};
use serde_json::{Value, json};

use crate::{CliError, CliResult};

/// The largest script `run` reads: a device, a pipe or a larger file is refused before it is read.
pub const MAX_SCRIPT: u64 = 64 << 20;

/// Text from a job, safe for a terminal: control characters and line breaks are escaped.
pub fn plain(text: &str) -> String {
    text.chars().flat_map(|c| if c.is_control() { c.escape_default().collect::<Vec<_>>() } else { vec![c] }).collect()
}

/// A session with the job at `path` open.
pub fn open(path: &str) -> CliResult<Session> {
    let mut s = Session::empty();
    s.execute("file.open", &json!({"path": path})).map_err(|e| CliError::Failed(format!("can't open {path}: {e}")))?;
    Ok(s)
}

/// `job.info` and the items: their ids, codes, series, sizes and quantities.
pub fn job_summary(s: &mut Session) -> CliResult<Value> {
    let mut info = s.execute("job.info", &json!({}))?;
    let items: Vec<Value> = s
        .doc()?
        .job
        .positions
        .iter()
        .map(|p| json!({"id": p.id, "code": p.code, "series": p.series, "width": p.style.width, "height": p.style.height, "qty": p.qty}))
        .collect();
    if let Some(o) = info.as_object_mut() {
        o.insert("items".into(), Value::Array(items));
    }
    Ok(info)
}

/// A number from a result as the drawings label sizes: `1200`, `1200.5`.
fn number(v: &Value) -> String {
    v.as_f64().map_or_else(|| "?".into(), framecraft_render::mm_label)
}

/// The summary as lines of text.
pub fn summary_text(v: &Value) -> String {
    let s = |key: &str| plain(v[key].as_str().unwrap_or_default());
    let mut out = format!("Job {} ({}), catalog {}\n", s("code"), s("status"), s("catalog"));
    if let Some(name) = v["customer"]["name"].as_str().filter(|n| !n.is_empty()) {
        out.push_str(&format!("Customer: {}\n", plain(name)));
    }
    out.push_str(&format!("{} items, {} pieces\n", v["positions"], v["pieces"]));
    for item in v["items"].as_array().into_iter().flatten() {
        let t = |key: &str| plain(item[key].as_str().unwrap_or_default());
        out.push_str(&format!(
            "  {} {}  {}  {} × {} mm  × {}\n",
            item["id"],
            t("code"),
            t("series"),
            number(&item["width"]),
            number(&item["height"]),
            item["qty"]
        ));
    }
    out
}

pub fn info(path: &str, as_json: bool) -> CliResult<ExitCode> {
    let mut s = open(path)?;
    let v = job_summary(&mut s)?;
    if as_json {
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
    } else {
        print!("{}", summary_text(&v));
    }
    Ok(ExitCode::SUCCESS)
}

/// What `export --png` draws.
pub struct Picture {
    /// The item, by id; the first when `None`.
    pub position: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub scale: Option<f64>,
    pub dimensions: bool,
}

/// The `export.png` params for `out`, drawing the job's first item unless `picture` names one.
pub fn picture_params(s: &Session, out: &str, picture: &Picture) -> CliResult<Value> {
    let id = match picture.position {
        Some(id) => id,
        None => s.doc()?.job.positions.iter().next().map(|p| p.id).ok_or_else(|| CliError::Failed("the job has no items to draw".into()))?,
    };
    let mut p = json!({"path": out, "id": id, "dimensions": picture.dimensions});
    for (key, v) in [("width", picture.width.map(f64::from)), ("height", picture.height.map(f64::from)), ("scale", picture.scale)] {
        if let (Some(v), Some(o)) = (v, p.as_object_mut()) {
            o.insert(key.into(), json!(v));
        }
    }
    Ok(p)
}

pub fn export(file: &str, pdf: Option<&str>, printouts: &[String], lang: Option<&str>, png: Option<&str>, picture: &Picture) -> CliResult<ExitCode> {
    let mut s = open(file)?;
    if let Some(out) = pdf {
        let mut p = json!({"path": out, "lang": lang.unwrap_or("en")});
        if !printouts.is_empty()
            && let Some(o) = p.as_object_mut()
        {
            o.insert("printouts".into(), json!(printouts));
        }
        let r = s.execute("export.pdf", &p)?;
        let which: Vec<&str> = r["printouts"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        println!("{out} ({} bytes: {})", r["bytes"], which.join(", "));
    }
    if let Some(out) = png {
        let p = picture_params(&s, out, picture)?;
        let r = s.execute("export.png", &p)?;
        let scale = if r["toScale"].as_bool() == Some(false) { ", schematic: the catalog has no profiles for its series" } else { "" };
        println!("{out} ({}×{} px{scale})", number(&r["width"]), number(&r["height"]));
    }
    Ok(ExitCode::SUCCESS)
}

/// Parse a script: a JSON array of steps, `{"commands": [...]}`, one step object, or JSON lines
/// (blank lines and `//` comments are skipped).
pub fn parse_script(text: &str) -> Result<Vec<BatchStep>, String> {
    let steps: Vec<Value> = match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(a)) => a,
        Ok(Value::Object(o)) if o.contains_key("commands") => {
            o.get("commands").and_then(Value::as_array).cloned().ok_or("`commands` must be an array")?
        }
        Ok(v @ Value::Object(_)) => vec![v],
        Ok(_) => return Err("a script is an array of {\"command\", \"params\"} objects".into()),
        Err(_) => text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with("//"))
            .map(|(i, l)| serde_json::from_str::<Value>(l).map_err(|e| format!("line {}: {e}", i + 1)))
            .collect::<Result<_, _>>()?,
    };
    steps
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            let cmd = s.get("command").and_then(Value::as_str).ok_or_else(|| format!("step {i}: `command` (a string) is required"))?;
            batch::refuse_unknown_step_keys(i, &s).map_err(|e| e.to_string())?;
            let params = match s.get("params") {
                None | Some(Value::Null) => json!({}),
                Some(p @ Value::Object(_)) => p.clone(),
                Some(_) => return Err(format!("step {i} ({cmd}): `params` must be an object")),
            };
            let name = batch::step_name(i, &s).map_err(|e| e.to_string())?;
            Ok(BatchStep { name, ..BatchStep::new(cmd, params) })
        })
        .collect()
}

/// How a script ran: the result lines to print, and whether every step succeeded.
pub struct ScriptRun {
    pub lines: Vec<Value>,
    pub ok: bool,
}

/// Run `steps` in `s` as one all-or-nothing undo step. `{"$step": n}` and `{"$ref": "name"}`
/// resolve against the steps before; a failing step takes the whole script back. The result
/// lines are held back until the script is through, so none reports work that was rolled back.
pub fn run_steps(s: &mut Session, label: &str, steps: &[BatchStep]) -> CliResult<ScriptRun> {
    let mut scope = BatchScope::new(steps)?;
    let mut failed_at = 0;
    let outcome = s.grouped(label, |s| {
        for (i, step) in steps.iter().enumerate() {
            failed_at = i;
            s.batch_step(&mut scope, &step.command, &step.params)?;
            // Programmatic calls never open dialogs.
            s.ui_requests.clear();
        }
        Ok(())
    });
    if let Err(e) = outcome {
        let cmd = steps.get(failed_at).map_or("", |step| step.command.as_str());
        let line = json!({"step": failed_at, "command": cmd, "ok": false, "error": e.to_string(), "rolledBack": true});
        return Ok(ScriptRun { lines: vec![line], ok: false });
    }
    let lines = steps
        .iter()
        .zip(scope.results())
        .enumerate()
        .map(|(i, (step, v))| json!({"step": i, "command": step.command, "ok": true, "result": v}))
        .collect();
    Ok(ScriptRun { lines, ok: true })
}

pub fn run_script(script: &str, input: Option<&str>, out: Option<&str>) -> CliResult<ExitCode> {
    let bytes = file_access::read_capped(script, MAX_SCRIPT)?;
    let text = String::from_utf8(bytes).map_err(|_| CliError::Failed(format!("{script}: not UTF-8")))?;
    let steps = parse_script(&text).map_err(|e| CliError::Failed(format!("{script}: {e}")))?;
    let mut s = match input {
        Some(path) => open(path)?,
        None => Session::new(),
    };
    let run = run_steps(&mut s, &format!("run {script}"), &steps)?;
    for line in &run.lines {
        println!("{line}");
    }
    if !run.ok {
        let first = run.lines.first().cloned().unwrap_or_default();
        eprintln!(
            "error: step {} ({}) failed: {}",
            first["step"],
            plain(first["command"].as_str().unwrap_or_default()),
            plain(first["error"].as_str().unwrap_or_default())
        );
        eprintln!("the script's job changes were rolled back");
        return Ok(ExitCode::from(1));
    }
    if let Some(out) = out {
        let r = s.execute("file.saveAs", &json!({"path": out}))?;
        eprintln!("wrote {}", plain(r["path"].as_str().unwrap_or(out)));
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
