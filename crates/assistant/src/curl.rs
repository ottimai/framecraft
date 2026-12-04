//! [`Transport`] through the system's `curl`, run as a separate process.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::{Error, MAX_REPLY, Response, Transport};

/// A request gives up after this many seconds: a long answer from a slow model takes minutes.
const MAX_SECS: u64 = 300;
/// How much of curl's error output is kept.
const MAX_ERROR: usize = 300;

/// The system's curl.
#[derive(Debug, Clone)]
pub struct Curl {
    program: PathBuf,
}

impl Default for Curl {
    fn default() -> Self {
        Curl::new()
    }
}

impl Curl {
    /// The system's curl: on Windows the one in `System32`, so a `curl.exe` next to a document is
    /// never run.
    pub fn new() -> Curl {
        Curl { program: program() }
    }

    /// curl's arguments for a request to `url`. The key and the body are not among them: they go
    /// to curl's standard input as configuration ([`Curl::config`]), where other programs can't
    /// read them. Redirects are not followed, so the key goes to `url`'s server only. The status
    /// is written after the body, on a line of its own.
    pub fn args(url: &str) -> Vec<OsString> {
        let proto = if url.starts_with("http://") { "=http,https" } else { "=https" };
        let mut a: Vec<OsString> = ["--silent", "--show-error", "--proto", proto, "--connect-timeout", "20", "--user-agent", "FrameCraft-assistant"]
            .iter()
            .map(OsString::from)
            .collect();
        a.push("--max-time".into());
        a.push(MAX_SECS.to_string().into());
        a.push("--max-filesize".into());
        a.push(MAX_REPLY.to_string().into());
        a.push("--write-out".into());
        a.push("\\n%{http_code}".into());
        a.push("--config".into());
        a.push("-".into());
        a.push("--url".into());
        a.push(url.into());
        a
    }

    /// What curl reads on its standard input: the headers, the key and the body. The key is
    /// checked by [`crate::Config::key`] (nothing that could end its line); the body is quoted.
    pub fn config(key: &str, body: &[u8]) -> String {
        let mut c = String::from("header = \"Content-Type: application/json\"\n");
        if !key.is_empty() {
            c.push_str(&format!("header = \"Authorization: Bearer {key}\"\n"));
        }
        c.push_str("data-binary = \"");
        c.push_str(&quote(&String::from_utf8_lossy(body)));
        c.push_str("\"\n");
        c
    }

    fn spawn(&self, url: &str) -> Result<Child, Error> {
        let mut c = Command::new(&self.program);
        c.args(Curl::args(url)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: no console flashes up over the app.
            c.creation_flags(0x0800_0000);
        }
        c.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::Fetch(format!("{} was not found; the assistant needs curl", self.program.display()))
            } else {
                Error::Fetch(format!("{}: {e}", self.program.display()))
            }
        })
    }
}

impl Transport for Curl {
    fn post(&self, url: &str, key: &str, body: &[u8], cancel: &AtomicBool) -> Result<Response, Error> {
        let mut child = self.spawn(url)?;
        let stop = |child: &mut Child, e: Error| {
            let _ = child.kill();
            let _ = child.wait();
            e
        };
        // Read the answer on its own thread, so a long one can't fill the pipe and stall curl.
        let Some(stdout) = child.stdout.take() else { return Err(stop(&mut child, Error::Fetch("curl's output is not readable".into()))) };
        let reader = std::thread::Builder::new().name("assistant-read".into()).spawn(move || {
            let mut out = Vec::new();
            let _ = stdout.take(MAX_REPLY + 16).read_to_end(&mut out);
            out
        });
        let reader = match reader {
            Ok(r) => r,
            Err(e) => return Err(stop(&mut child, Error::Fetch(e.to_string()))),
        };
        if let Some(mut stdin) = child.stdin.take() {
            // Dropping stdin afterwards closes it, so curl stops reading configuration.
            if let Err(e) = stdin.write_all(Curl::config(key, body).as_bytes()) {
                return Err(stop(&mut child, Error::Fetch(e.to_string())));
            }
        }
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) => {}
                Err(e) => return Err(stop(&mut child, Error::Fetch(e.to_string()))),
            }
            // curl stops itself at --max-time; this is the backstop should it hang.
            if cancel.load(Ordering::Relaxed) {
                return Err(stop(&mut child, Error::Cancelled));
            }
            if start.elapsed() > Duration::from_secs(MAX_SECS + 30) {
                return Err(stop(&mut child, Error::Fetch("the server took too long to answer".into())));
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let out = reader.join().map_err(|_| Error::Fetch("reading curl's output failed".into()))?;
        let mut stderr = Vec::new();
        if let Some(mut e) = child.stderr.take() {
            let _ = e.by_ref().take(4096).read_to_end(&mut stderr);
        }
        if !status.success() {
            return Err(failure(status.code(), &stderr));
        }
        split_status(out)
    }
}

/// The body and the status curl wrote after it (`--write-out`).
pub(crate) fn split_status(mut out: Vec<u8>) -> Result<Response, Error> {
    let nl = out.iter().rposition(|b| *b == b'\n').ok_or_else(|| Error::BadReply("curl wrote no status".into()))?;
    let code = std::str::from_utf8(out.get(nl + 1..).unwrap_or_default()).ok().and_then(|s| s.trim().parse::<u16>().ok());
    let Some(status) = code else { return Err(Error::BadReply("curl wrote no status".into())) };
    out.truncate(nl);
    if out.len() as u64 > MAX_REPLY {
        return Err(Error::BadReply(format!("the answer is larger than {MAX_REPLY} bytes")));
    }
    if status == 0 {
        return Err(Error::Fetch("the server sent no answer".into()));
    }
    Ok(Response { status, body: out })
}

/// `text` for a quoted value of curl's configuration: backslashes and quotes escaped, line breaks
/// and tabs written as escapes.
pub(crate) fn quote(text: &str) -> String {
    let mut q = String::with_capacity(text.len() + 16);
    for c in text.chars() {
        match c {
            '\\' => q.push_str("\\\\"),
            '"' => q.push_str("\\\""),
            '\n' => q.push_str("\\n"),
            '\r' => q.push_str("\\r"),
            '\t' => q.push_str("\\t"),
            '\u{0b}' => q.push_str("\\v"),
            c => q.push(c),
        }
    }
    q
}

/// The error for a curl that exited with `code`.
pub(crate) fn failure(code: Option<i32>, stderr: &[u8]) -> Error {
    let text: String = String::from_utf8_lossy(stderr).trim().chars().filter(|c| !c.is_control()).take(MAX_ERROR).collect();
    let what = match code {
        Some(6) => "the server's name could not be resolved (offline?)",
        Some(7) => "the server could not be reached",
        Some(28) => "the server took too long to answer",
        Some(63) => "the answer is larger than allowed",
        Some(1) => "curl does not support this address",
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
