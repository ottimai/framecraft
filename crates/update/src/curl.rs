//! [`Fetch`] through the system's `curl`, run as a separate process.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::{Error, Fetch, release};

/// The environment variable a GitHub token is read from, for a private repository.
pub const TOKEN_VAR: &str = "FRAMECRAFT_UPDATE_TOKEN";

/// The only host a token is sent to.
const TOKEN_HOST: &str = "https://api.github.com/";
/// A request for a description gives up after this many seconds; a download after
/// [`DOWNLOAD_SECS`].
const GET_SECS: u64 = 60;
const DOWNLOAD_SECS: u64 = 30 * 60;
/// How much of curl's error output is kept.
const MAX_ERROR: usize = 300;

/// The system's curl.
#[derive(Debug, Clone)]
pub struct Curl {
    program: PathBuf,
    token: Option<String>,
}

impl Default for Curl {
    fn default() -> Self {
        Curl::new()
    }
}

impl Curl {
    /// The system's curl (on Windows, the one in `System32`, so a `curl.exe` next to a document
    /// is never run), with the token in [`TOKEN_VAR`] when it holds one.
    pub fn new() -> Curl {
        let token = std::env::var(TOKEN_VAR).ok().and_then(|t| token(&t));
        Curl { program: program(), token }
    }

    /// The same curl with `token` (or none).
    pub fn with_token(mut self, token: Option<&str>) -> Curl {
        self.token = token.and_then(self::token);
        self
    }

    /// Whether a token is set.
    pub fn has_token(&self) -> bool {
        self.token.is_some()
    }

    /// curl's arguments for `url`: the body goes to `out` (or standard output). The token is never
    /// among them: it is written to curl's standard input as configuration ([`Curl::config`]).
    pub fn args(&self, url: &str, accept: &str, max: u64, out: Option<&Path>, secs: u64) -> Vec<OsString> {
        let mut a: Vec<OsString> = [
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "20",
            "--user-agent",
            "FrameCraft-updater",
            "--header",
            "X-GitHub-Api-Version: 2022-11-28",
        ]
        .iter()
        .map(OsString::from)
        .collect();
        a.push("--max-time".into());
        a.push(secs.to_string().into());
        a.push("--max-filesize".into());
        a.push(max.to_string().into());
        a.push("--header".into());
        a.push(format!("Accept: {accept}").into());
        if self.sends_token(url) {
            a.push("--config".into());
            a.push("-".into());
        }
        if let Some(p) = out {
            a.push("--output".into());
            a.push(p.as_os_str().to_owned());
        }
        a.push("--url".into());
        a.push(url.into());
        a
    }

    /// What curl reads on its standard input: the token header, for `api.github.com` only.
    pub fn config(&self, url: &str) -> Option<String> {
        let t = self.token.as_ref().filter(|_| self.sends_token(url))?;
        Some(format!("header = \"Authorization: Bearer {t}\"\n"))
    }

    fn sends_token(&self, url: &str) -> bool {
        self.token.is_some() && url.starts_with(TOKEN_HOST)
    }

    fn command(&self, url: &str, accept: &str, max: u64, out: Option<&Path>, secs: u64) -> Result<std::process::Child, Error> {
        release::https(url)?;
        let mut c = Command::new(&self.program);
        c.args(self.args(url, accept, max, out, secs))
            .stdin(if self.sends_token(url) { Stdio::piped() } else { Stdio::null() })
            .stdout(if out.is_some() { Stdio::null() } else { Stdio::piped() })
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: no console flashes up over the app.
            c.creation_flags(0x0800_0000);
        }
        let mut child = c.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::Fetch(format!("{} was not found; updates need curl", self.program.display()))
            } else {
                Error::Fetch(format!("{}: {e}", self.program.display()))
            }
        })?;
        if let (Some(cfg), Some(mut stdin)) = (self.config(url), child.stdin.take()) {
            // Dropping stdin afterwards closes it, so curl stops reading configuration.
            if let Err(e) = stdin.write_all(cfg.as_bytes()) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::Fetch(e.to_string()));
            }
        }
        Ok(child)
    }
}

impl Fetch for Curl {
    fn get(&self, url: &str, accept: &str, max: u64) -> Result<Vec<u8>, Error> {
        let child = self.command(url, accept, max, None, GET_SECS)?;
        let out = child.wait_with_output().map_err(|e| Error::Fetch(e.to_string()))?;
        if !out.status.success() {
            return Err(failure(url, out.status.code(), &out.stderr));
        }
        if out.stdout.len() as u64 > max {
            return Err(Error::Fetch(format!("the answer is larger than {max} bytes")));
        }
        Ok(out.stdout)
    }

    fn download(&self, url: &str, accept: &str, dest: &Path, max: u64, progress: &AtomicU64, cancel: &AtomicBool) -> Result<(), Error> {
        let mut child = self.command(url, accept, max, Some(dest), DOWNLOAD_SECS)?;
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) => {}
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Error::Fetch(e.to_string()));
                }
            }
            if let Ok(m) = std::fs::metadata(dest) {
                progress.store(m.len(), Ordering::Relaxed);
            }
            // curl stops itself at --max-time; this is the backstop should it hang.
            if cancel.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(DOWNLOAD_SECS + 60) {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_file(dest);
                return Err(Error::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let mut stderr = Vec::new();
        if let Some(mut e) = child.stderr.take() {
            let _ = e.by_ref().take(4096).read_to_end(&mut stderr);
        }
        if !status.success() {
            let _ = std::fs::remove_file(dest);
            return Err(failure(url, status.code(), &stderr));
        }
        if let Ok(m) = std::fs::metadata(dest) {
            progress.store(m.len(), Ordering::Relaxed);
        }
        Ok(())
    }
}

/// The error for a curl that exited with `code`.
fn failure(url: &str, code: Option<i32>, stderr: &[u8]) -> Error {
    let text: String = String::from_utf8_lossy(stderr).trim().chars().filter(|c| !c.is_control()).take(MAX_ERROR).collect();
    // 22: an HTTP error (--fail); GitHub answers 404 for a repository without releases and for a
    // private one the request cannot see.
    if code == Some(22) && text.contains("404") && url.starts_with(TOKEN_HOST) {
        return Error::NoRelease;
    }
    let what = match code {
        Some(6) => "the server's name could not be resolved (offline?)",
        Some(7) => "the server could not be reached",
        Some(28) => "the server took too long to answer",
        Some(63) => "the file is larger than allowed",
        Some(35 | 51 | 58 | 59 | 60 | 77 | 80 | 83 | 90 | 91) => "the secure connection could not be established",
        _ => "",
    };
    let msg = match (what.is_empty(), text.is_empty()) {
        (false, false) => format!("{what} ({text})"),
        (false, true) => what.to_string(),
        (true, false) => text,
        (true, true) => format!("curl exited with {}", code.map_or_else(|| "a signal".to_string(), |c| c.to_string())),
    };
    Error::Fetch(msg)
}

/// The curl to run.
fn program() -> PathBuf {
    if cfg!(windows) {
        if let Some(root) = std::env::var_os("SystemRoot").filter(|r| !r.is_empty()) {
            return PathBuf::from(root).join("System32").join("curl.exe");
        }
        return PathBuf::from("curl.exe");
    }
    PathBuf::from("curl")
}

/// `text` when it looks like a GitHub token: letters, digits, `_`, `-` and `.`, nothing that
/// could end the configuration line.
fn token(text: &str) -> Option<String> {
    let t = text.trim();
    ((1..=255).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))).then(|| t.to_string())
}

#[cfg(test)]
pub(crate) fn failure_for_test(url: &str, code: Option<i32>, stderr: &[u8]) -> Error {
    failure(url, code, stderr)
}
