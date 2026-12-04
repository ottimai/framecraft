//! A request from start to reply: sent through a [`Transport`] on a worker thread the window polls.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use serde_json::Value;

use crate::chat::error_message;
use crate::{Config, Error, Reply, Transport};

/// Send the request `body` to the endpoint of `config` and read the reply. Blocks.
pub fn complete(transport: &dyn Transport, config: &Config, body: &Value, cancel: &AtomicBool) -> Result<Reply, Error> {
    let url = config.url()?;
    let key = config.key()?;
    if key.is_empty() && !config.is_local() {
        return Err(Error::NoKey);
    }
    let bytes = serde_json::to_vec(body).map_err(|e| Error::Setup(e.to_string()))?;
    let response = transport.post(&url, key, &bytes, cancel)?;
    if cancel.load(Ordering::Relaxed) {
        return Err(Error::Cancelled);
    }
    if !(200..300).contains(&response.status) {
        return Err(Error::Http { status: response.status, message: error_message(&response.body) });
    }
    Reply::parse(&response.body)
}

/// A request on its way: poll it every frame until it answers.
pub struct Pending {
    rx: Receiver<Result<Reply, Error>>,
    cancel: Arc<AtomicBool>,
}

impl Pending {
    /// The reply, once it has come.
    pub fn poll(&self) -> Option<Result<Reply, Error>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(Error::Fetch("the request stopped without an answer".into()))),
        }
    }

    /// Stop the request: curl is ended and the reply is [`Error::Cancelled`].
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// A request that has already ended with `result` (one that could not start).
    pub fn done(result: Result<Reply, Error>) -> Pending {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(result);
        Pending { rx, cancel: Arc::new(AtomicBool::new(false)) }
    }
}

/// Send `body` on a worker thread.
#[cfg(not(target_arch = "wasm32"))]
pub fn start(transport: Arc<dyn Transport>, config: Config, body: Value) -> Pending {
    let (tx, rx) = std::sync::mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let spawned = std::thread::Builder::new().name("assistant".into()).spawn(move || {
        let _ = tx.send(complete(transport.as_ref(), &config, &body, &flag));
    });
    match spawned {
        Ok(_) => Pending { rx, cancel },
        Err(e) => Pending::done(Err(Error::Fetch(e.to_string()))),
    }
}

/// The browser has no threads and no curl.
#[cfg(target_arch = "wasm32")]
pub fn start(_transport: Arc<dyn Transport>, _config: Config, _body: Value) -> Pending {
    Pending::done(Err(Error::Unavailable))
}
