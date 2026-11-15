//! Localhost JSON-lines control server: each line `{"id", "method", "params", "timeoutMs"?}` is
//! queued for the UI thread; the reply line `{"id", "ok", "result" | "error"}` is written once a
//! frame handled it. Methods: `framecraft_ui_egui::control`. Ported from FigCraft's.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use framecraft_ui_egui::control::{ControlReply, ControlRequest, RequestGate, RequestState, needs_frame};
use serde_json::{Value, json};

pub type Queue = Arc<Mutex<Vec<ControlRequest>>>;
pub type CtxSlot = Arc<Mutex<Option<egui::Context>>>;

/// The longest line read: a `ui.input` with many events fits, a runaway client does not.
const MAX_LINE: usize = 32 * 1024 * 1024;
const MAX_CONNECTIONS: usize = 8;
/// Requests waiting for the UI, across connections: a hidden window must not let them pile up.
const MAX_QUEUED_REQUESTS: usize = 8;
const TIMEOUT: Duration = Duration::from_secs(60);
/// The longest a request's `timeoutMs` can make it wait: a client can raise the wait, never lift it.
const MAX_TIMEOUT: Duration = Duration::from_secs(600);
/// How long the accepting thread waits after a failed accept, so a listener that keeps failing
/// (no file descriptors left) does not keep a core busy.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

/// Why a request's wait ended without a reply.
#[derive(Debug, PartialEq, Eq)]
enum WaitFailure {
    Timeout,
    /// The UI dropped its sender before replying (the app is closing).
    Disconnected,
    /// The UI started the request before the timeout and is still running it: it takes effect when
    /// it finishes, though nobody waits for its reply.
    StillRunning,
}

/// Wait for the UI's reply, and settle a timeout under the same gate the UI's final commit uses.
fn wait_for_reply(rx: &Receiver<ControlReply>, gate: &RequestGate, timeout: Duration) -> Result<ControlReply, WaitFailure> {
    match rx.recv_timeout(timeout) {
        Ok(reply) => Ok(reply),
        Err(RecvTimeoutError::Timeout) => after_timeout(rx, gate),
        Err(RecvTimeoutError::Disconnected) => Err(WaitFailure::Disconnected),
    }
}

/// The timeout branch of [`wait_for_reply`]: a commit that got the gate first has queued its reply,
/// which is consumed instead of reporting a timeout; an open gate is cancelled so the UI writes
/// nothing.
fn after_timeout(rx: &Receiver<ControlReply>, gate: &RequestGate) -> Result<ControlReply, WaitFailure> {
    match gate.cancel_if_open() {
        RequestState::Replied => rx.try_recv().map_err(|_| WaitFailure::Disconnected),
        // It may have finished just now: its reply is the truth then.
        RequestState::Running => rx.try_recv().map_err(|_| WaitFailure::StillRunning),
        RequestState::Open | RequestState::Cancelled => Err(WaitFailure::Timeout),
    }
}

/// How long to wait for request `v`: its `timeoutMs` (a whole number, at most [`MAX_TIMEOUT`]),
/// else `default`.
fn request_timeout(v: &Value, default: Duration) -> Duration {
    v.get("timeoutMs").and_then(Value::as_u64).map_or(default, |ms| Duration::from_millis(ms).min(MAX_TIMEOUT))
}

/// What a request that got no reply after `waited` is told. Only one that needs a drawn frame can
/// be held up by the window being out of sight.
fn timeout_message(failure: &WaitFailure, needs_frame: bool, waited: Duration) -> String {
    let secs = waited.as_secs_f64().ceil();
    match failure {
        WaitFailure::Disconnected => "the FrameCraft window closed before answering".into(),
        WaitFailure::StillRunning => {
            format!(
                "the app is still running this request after {secs} s: it will take effect when it finishes, but its reply is lost. Check the job before retrying"
            )
        }
        WaitFailure::Timeout if needs_frame => {
            "timed out waiting for the UI: screenshots and input need the FrameCraft window on screen (is it minimised or covered?)".into()
        }
        WaitFailure::Timeout => {
            format!("timed out after {secs} s before the app started this request (it was busy, or its window isn't drawing): it was not applied")
        }
    }
}

/// Move requests from the transport's queue to the UI's, keeping the UI's bounded.
pub fn drain_queue(queue: &Queue, target: &mut std::collections::VecDeque<ControlRequest>) {
    target.retain(|request| !request.is_cancelled());
    let mut queue = queue.lock().unwrap_or_else(PoisonError::into_inner);
    queue.retain(|request| !request.is_cancelled());
    let count = queue.len().min(MAX_QUEUED_REQUESTS.saturating_sub(target.len()));
    target.extend(queue.drain(..count));
}

/// Listen on `127.0.0.1:port` and serve every connection on its own thread.
pub fn start(port: u16, queue: Queue, ctx: CtxSlot) {
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            log::error!("control server: can't bind 127.0.0.1:{port}: {e} (another app may own it; pick another port)");
            eprintln!("FrameCraft control server failed to bind port {port}: {e}");
            return;
        }
    };
    eprintln!("FrameCraft control server listening on 127.0.0.1:{port}");
    let spawned = std::thread::Builder::new().name("framecraft-control".into()).spawn(move || {
        let mut workers = Vec::new();
        for stream in accepted(listener.incoming(), || std::thread::sleep(ACCEPT_RETRY)) {
            spawn_connection(stream, queue.clone(), ctx.clone(), &mut workers, TIMEOUT);
        }
    });
    if let Err(e) = spawned {
        log::error!("control server thread: {e}");
    }
}

/// The connections `incoming` accepts, calling `wait` after each failed accept.
fn accepted<T>(incoming: impl Iterator<Item = std::io::Result<T>>, mut wait: impl FnMut()) -> impl Iterator<Item = T> {
    incoming.filter_map(move |stream| stream.map_err(|_| wait()).ok())
}

fn spawn_connection(stream: TcpStream, queue: Queue, ctx: CtxSlot, workers: &mut Vec<std::thread::JoinHandle<()>>, timeout: Duration) {
    workers.retain(|worker| !worker.is_finished());
    if workers.len() >= MAX_CONNECTIONS {
        return;
    }
    match std::thread::Builder::new().name("framecraft-control-conn".into()).spawn(move || {
        let _ = serve(stream, queue, ctx, timeout);
    }) {
        Ok(worker) => workers.push(worker),
        Err(e) => log::error!("control connection thread: {e}"),
    }
}

/// Serve one connection: read bounded JSON lines, refuse oversized lines and a full queue, queue
/// each request, wait under its gate and write its reply. A line that is not JSON is answered with
/// an error and ends the connection, so the body of an HTTP request a web page makes the browser
/// send here can never run as commands.
fn serve(mut out: TcpStream, queue: Queue, ctx: CtxSlot, timeout: Duration) -> std::io::Result<()> {
    out.set_read_timeout(Some(timeout))?;
    out.set_write_timeout(Some(timeout))?;
    let mut reader = BufReader::new(out.try_clone()?);
    let mut line = Vec::new();
    loop {
        line.clear();
        if (&mut reader).take((MAX_LINE + 1) as u64).read_until(b'\n', &mut line)? == 0 {
            break;
        }
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        if line.len() > MAX_LINE {
            writeln!(out, "{}", json!({"id": null, "ok": false, "error": "message too large"}))?;
            break;
        }
        let Ok(text) = std::str::from_utf8(&line) else { break };
        if text.trim().is_empty() {
            continue;
        }
        let v = match serde_json::from_str::<Value>(text) {
            Ok(v) => v,
            Err(e) => {
                writeln!(out, "{}", json!({"id": null, "ok": false, "error": format!("bad JSON: {e}")}))?;
                break;
            }
        };
        let reply = dispatch(&v, &queue, &ctx, timeout);
        writeln!(out, "{reply}")?;
    }
    Ok(())
}

/// Queue request `v` for the UI and wait for its reply line.
fn dispatch(v: &Value, queue: &Queue, ctx: &CtxSlot, timeout: Duration) -> Value {
    let id = v.get("id").cloned().unwrap_or(Value::Null);
    let method = v.get("method").and_then(Value::as_str).unwrap_or("").to_string();
    let params = v.get("params").cloned().unwrap_or(json!({}));
    let waits = request_timeout(v, timeout);
    let (tx, rx) = std::sync::mpsc::channel();
    let frame = needs_frame(&method);
    let request = ControlRequest::new(id.clone(), method, params, tx);
    let gate = request.state.clone();
    {
        let mut pending = queue.lock().unwrap_or_else(PoisonError::into_inner);
        pending.retain(|request| !request.is_cancelled());
        if pending.len() >= MAX_QUEUED_REQUESTS {
            return json!({"id": id, "ok": false, "error": "control request queue is full"});
        }
        pending.push(request);
    }
    if let Some(c) = ctx.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
        c.request_repaint();
    }
    match wait_for_reply(&rx, &gate, waits) {
        Ok(r) => match r.result {
            Ok(res) => json!({"id": r.id, "ok": true, "result": res}),
            Err(e) => json!({"id": r.id, "ok": false, "error": e}),
        },
        Err(failure) => json!({"id": id, "ok": false, "error": timeout_message(&failure, frame, waits)}),
    }
}

#[cfg(test)]
#[path = "control_server_tests.rs"]
mod tests;
