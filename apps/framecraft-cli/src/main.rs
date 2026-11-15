//! `framecraft-cli`: FrameCraft without a window. Show a job, print its printouts to PDF, draw an
//! item's elevation as PNG, run command scripts and list the commands. Everything goes through
//! the same engine commands as the desktop app.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod args;
mod files;
mod library;

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;

use args::{CatalogCommand, Cli, Command, RootArgs};
use framecraft_engine::file_access::{self, Roots};
use serde_json::{Value, json};

/// The automation roots a subcommand was given, if any. Omitting both leaves the run unconfined;
/// giving either confines every file the subcommand touches.
fn roots_of(r: &RootArgs) -> CliResult<Option<Roots>> {
    if r.automation_read_root.is_empty() && r.automation_write_root.is_empty() {
        return Ok(None);
    }
    Ok(Some(Roots::new(&r.automation_read_root, &r.automation_write_root).map_err(CliError::Failed)?))
}

/// Run `f` confined to the roots `r` carries.
fn confined<R>(r: &RootArgs, f: impl FnOnce() -> CliResult<R>) -> CliResult<R> {
    let roots = roots_of(r)?.map(Arc::new);
    file_access::confined(roots.as_ref(), f)
}

fn main() -> ExitCode {
    // `args_os`: a non-Unicode argument is clap's usage error, not a panic.
    let cli = match args::parse(std::env::args_os().collect()) {
        Ok(cli) => cli,
        Err(e) => {
            // Help and `--version` on stdout with 0, usage errors on stderr with 2.
            let _ = e.print();
            return ExitCode::from(u8::try_from(e.exit_code()).unwrap_or(2));
        }
    };
    match run(cli) {
        Ok(code) => code,
        Err(CliError::Usage(msg)) => {
            eprintln!("error: {msg}\n\nFor more information, try '--help'.");
            ExitCode::from(2)
        }
        Err(CliError::Failed(msg)) => {
            eprintln!("error: {msg}");
            ExitCode::from(1)
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum CliError {
    /// Bad arguments found after parsing: exit code 2.
    Usage(String),
    /// The operation failed: exit code 1.
    Failed(String),
}

impl From<String> for CliError {
    fn from(s: String) -> Self {
        CliError::Failed(s)
    }
}

impl From<framecraft_engine::EngineError> for CliError {
    fn from(e: framecraft_engine::EngineError) -> Self {
        CliError::Failed(e.to_string())
    }
}

pub type CliResult<T> = Result<T, CliError>;

fn run(cli: Cli) -> CliResult<ExitCode> {
    match cli.command {
        Command::Info(a) => confined(&a.roots, || files::info(&a.file, a.json)),
        Command::Export(a) => {
            let picture = files::Picture { position: a.position, width: a.width, height: a.height, scale: a.scale, dimensions: !a.no_dimensions };
            confined(&a.roots, || files::export(&a.file, a.pdf.as_deref(), &a.printouts, a.lang.as_deref(), a.png.as_deref(), &picture))
        }
        Command::Run(a) => confined(&a.roots, || files::run_script(&a.script, a.input.as_deref(), a.out.as_deref())),
        Command::Catalog(c) => match c.command {
            CatalogCommand::Import(a) => confined(&a.roots, || library::import(&a.files, a.library.as_deref())),
            CatalogCommand::List(a) => library::list(a.library.as_deref(), a.json),
        },
        Command::Commands(a) => {
            let stdout = std::io::stdout();
            let _ = stdout.lock().write_all(commands(a.json, a.filter.as_deref()).as_bytes());
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// The command list, as text or JSON, of the commands whose id, label or parameters contain
/// `filter` (any case).
fn commands(as_json: bool, filter: Option<&str>) -> String {
    let f = filter.map(str::to_lowercase).unwrap_or_default();
    let list: Vec<&framecraft_engine::CommandSpec> = framecraft_engine::all_commands()
        .iter()
        .filter(|c| f.is_empty() || c.id.to_lowercase().contains(&f) || c.label.to_lowercase().contains(&f) || c.params.to_lowercase().contains(&f))
        .collect();
    if as_json {
        let v: Vec<Value> = list
            .iter()
            .map(|c| json!({"id": c.id, "label": c.label, "params": c.params, "menu": c.menu(), "shortcut": c.shortcut(), "undoable": c.history}))
            .collect();
        return format!("{}\n", serde_json::to_string_pretty(&v).unwrap_or_default());
    }
    let mut out = String::new();
    for c in list {
        let sc = c.shortcut().map(|s| format!(" ({s})")).unwrap_or_default();
        let undo = if c.history { "*" } else { "" };
        out.push_str(&format!("{}{undo}  {}{sc}\n    {}\n", c.id, c.label, c.params));
    }
    out
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
