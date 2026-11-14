#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("unknown command `{0}`")]
    UnknownCommand(String),
    #[error("command `{0}` is not available right now: {1}")]
    Disabled(String, String),
    #[error("invalid parameters for `{cmd}`: {msg}")]
    BadParams { cmd: String, msg: String },
    #[error("no open job")]
    NoDocument,
    #[error("no position with id {0}")]
    NoPosition(u64),
    #[error("{0}")]
    Other(String),
    /// A bug: the command panicked. The job was rolled back.
    #[error("internal error in `{cmd}`: {msg} (the job was left as it was before; please report this bug)")]
    Internal { cmd: String, msg: String },
}

impl From<framecraft_doc::DocError> for EngineError {
    fn from(e: framecraft_doc::DocError) -> Self {
        match e {
            framecraft_doc::DocError::NoPosition(id) => EngineError::NoPosition(id),
            other => EngineError::Other(other.to_string()),
        }
    }
}

/// Errors of the lower crates read as they are: their messages are written for the user.
macro_rules! other_from {
    ($($t:ty),*) => {
        $(impl From<$t> for EngineError {
            fn from(e: $t) -> Self {
                EngineError::Other(e.to_string())
            }
        })*
    };
}

other_from!(
    framecraft_catalog::CatalogError,
    framecraft_calc::CalcError,
    framecraft_format::FormatError,
    framecraft_render::RenderError,
    framecraft_pdf::PdfError,
    framecraft_geom::GeomError
);

impl EngineError {
    /// This error from step `step` of a batch, saying so in its message; the kind stays (errors
    /// without a message stay as they are).
    pub(crate) fn at_step(self, step: usize) -> Self {
        match self {
            EngineError::BadParams { cmd, msg } => EngineError::BadParams { cmd, msg: format!("step {step}: {msg}") },
            EngineError::Other(msg) => EngineError::Other(format!("step {step}: {msg}")),
            e => e,
        }
    }
}

pub type Result<T> = std::result::Result<T, EngineError>;

pub fn bad(cmd: &str, msg: impl Into<String>) -> EngineError {
    EngineError::BadParams { cmd: cmd.to_string(), msg: msg.into() }
}

/// A refused edit of command `cmd`: the model's own reasons (a size out of range, a cell that is
/// not split) read as bad params; a missing position stays [`EngineError::NoPosition`].
pub(crate) fn refused(cmd: &str) -> impl Fn(framecraft_doc::DocError) -> EngineError + '_ {
    move |e| match e {
        framecraft_doc::DocError::NoPosition(id) => EngineError::NoPosition(id),
        other => bad(cmd, other.to_string()),
    }
}
