//! `catalog import` and `catalog list`: the catalog library the desktop app reads.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use framecraft_engine::Session;
use framecraft_engine::library::{self, Library};
use serde_json::{Value, json};

use crate::files::plain;
use crate::{CliError, CliResult};

/// The library folder: `--library`, else `FRAMECRAFT_LIBRARY`, else the user's data folder.
pub fn dir(given: Option<&str>) -> CliResult<PathBuf> {
    given
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("FRAMECRAFT_LIBRARY").filter(|v| !v.is_empty()).map(PathBuf::from))
        .or_else(library::default_dir)
        .ok_or_else(|| CliError::Usage("no library folder: give --library DIR".into()))
}

/// The id a file is imported under.
pub fn id_of(path: &str) -> String {
    let stem = Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    library::id_from_name(&stem)
}

/// Imports each file in its own session, so one that fails leaves the others alone.
pub fn import(files: &[String], given: Option<&str>) -> CliResult<ExitCode> {
    let dir = dir(given)?;
    let mut lib = Library::open(&dir).map_err(|e| CliError::Failed(format!("library {}: {e}", dir.display())))?;
    let mut failed = 0usize;
    let stdout = std::io::stdout();
    for file in files {
        let id = id_of(file);
        let mut s = Session::empty();
        s.library = Some(lib);
        let result = s.execute("catalog.import", &json!({"path": file, "id": id}));
        lib = match s.library.take() {
            Some(l) => l,
            None => Library::open(&dir)?,
        };
        let line = match result {
            Ok(Value::Object(mut o)) => {
                // The notes are long for big archives: their count is enough here.
                if let Some(n) = o.remove("notes").and_then(|n| n.as_array().map(Vec::len)) {
                    o.insert("notes".into(), json!(n));
                }
                o.insert("file".into(), json!(file));
                o.insert("ok".into(), json!(true));
                Value::Object(o)
            }
            Ok(other) => json!({"file": file, "ok": true, "result": other}),
            Err(e) => {
                failed += 1;
                json!({"file": file, "id": id, "ok": false, "error": e.to_string()})
            }
        };
        let _ = writeln!(stdout.lock(), "{line}");
    }
    let summary = json!({"library": dir.display().to_string(), "files": files.len(), "failed": failed, "catalogs": lib.entries().len()});
    let _ = writeln!(stdout.lock(), "{summary}");
    Ok(if failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

/// The library's catalogs, as a table or JSON.
pub fn list(given: Option<&str>, as_json: bool) -> CliResult<ExitCode> {
    let dir = dir(given)?;
    let lib = Library::open(&dir).map_err(|e| CliError::Failed(format!("library {}: {e}", dir.display())))?;
    let out = if as_json {
        format!("{}\n", serde_json::to_string_pretty(lib.entries()).unwrap_or_default())
    } else {
        let mut out = format!("{} ({} catalogs)\n", dir.display(), lib.entries().len());
        for e in lib.entries() {
            out.push_str(&format!("{}  {}  {} series, {} profiles\n", plain(&e.id), plain(&e.name), e.series, e.profiles));
        }
        out
    };
    let _ = std::io::stdout().lock().write_all(out.as_bytes());
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
