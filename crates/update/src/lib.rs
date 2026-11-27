//! FrameCraft's self-update: is there a newer release, and if so, replace the running executable
//! with the release's.
//!
//! Updates come from a [`Source`]: by default the latest published release of FrameCraft's GitHub
//! repository (GitHub's own "latest", which never names a draft or a pre-release). A release
//! carries a standalone executable per platform ([`asset_name`]); the release workflow
//! (`.github/workflows/release-windows.yml`) publishes `framecraft-windows-x64.exe`. The download
//! is accepted only when its SHA-256 matches the one GitHub recorded for the asset (or the
//! release's `<asset>.sha256` file), its size matches and it is an executable; then the running
//! executable is renamed aside and the new one takes its name ([`install`]), so the next start
//! runs the new version. The old file is removed at the next start ([`cleanup`]).
//!
//! The network goes through the system's `curl` (bundled with Windows 10 and later, macOS and
//! most Linux systems), run as a separate process, so no networking crate is linked into the app.
//! A private repository can be read with a token in `FRAMECRAFT_UPDATE_TOKEN`; it is passed to
//! curl on its standard input, never on its command line, and only to `api.github.com`.
//!
//! The browser build has no executable to replace: it parses and compares releases ([`assess`])
//! but has no [`Curl`] and no [`install`].

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

#[cfg(not(target_arch = "wasm32"))]
mod curl;
#[cfg(not(target_arch = "wasm32"))]
mod install;
mod release;
mod version;

#[cfg(test)]
mod tests;

use std::fmt;
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64};

use sha2::{Digest, Sha256};

#[cfg(not(target_arch = "wasm32"))]
pub use curl::{Curl, TOKEN_VAR};
#[cfg(not(target_arch = "wasm32"))]
pub use install::{cleanup, dev_build, install, swap};
pub use release::{Asset, DEFAULT_REPO, Release, Source};
pub use version::Version;

/// The Windows executable a release carries.
pub const WINDOWS_ASSET: &str = "framecraft-windows-x64.exe";

/// The release description is read up to this size.
pub const MAX_JSON: u64 = 4 * 1024 * 1024;
/// The executable is downloaded up to this size.
pub const MAX_EXE: u64 = 512 * 1024 * 1024;
/// A `.sha256` file is read up to this size.
pub const MAX_SHA_FILE: u64 = 4 * 1024;

/// What GitHub's API answers with JSON for.
pub const ACCEPT_JSON: &str = "application/vnd.github+json";
/// What makes GitHub's API answer an asset's address with the file itself.
pub const ACCEPT_BINARY: &str = "application/octet-stream";

/// Why an update could not be checked or installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The update source in the settings is neither `owner/repo` nor an `https://` address.
    Source(String),
    /// The network request failed (curl's message).
    Fetch(String),
    /// The source has no published release (or, for a private repository, no token that reaches
    /// it).
    NoRelease,
    /// The release description could not be read.
    BadRelease(String),
    /// The release has no executable for this system.
    NoAsset,
    /// Neither GitHub nor the release records the executable's SHA-256, so it is not trusted.
    NoChecksum,
    /// The download is not the file the release describes.
    Checksum {
        expected: String,
        actual: String,
    },
    Size {
        expected: u64,
        actual: u64,
    },
    /// The download is not an executable.
    NotExecutable,
    /// This executable was built from source (it sits in a Cargo target folder): build the new
    /// version instead.
    DevBuild,
    /// A file could not be read, written or renamed.
    Io(String),
    /// The download was cancelled.
    Cancelled,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Source(s) => write!(f, "the update source {s:?} is neither owner/repo nor an https:// address"),
            Error::Fetch(e) => write!(f, "download failed: {e}"),
            Error::NoRelease => write!(f, "no published release was found (a private repository needs a token in FRAMECRAFT_UPDATE_TOKEN)"),
            Error::BadRelease(e) => write!(f, "the release could not be read: {e}"),
            Error::NoAsset => write!(f, "the release has no executable for this system"),
            Error::NoChecksum => write!(f, "the release does not record the executable's SHA-256, so it is not installed"),
            Error::Checksum { expected, actual } => write!(f, "the download's SHA-256 is {actual}, not {expected}: it was not installed"),
            Error::Size { expected, actual } => write!(f, "the download is {actual} bytes, not {expected}: it was not installed"),
            Error::NotExecutable => write!(f, "the download is not an executable: it was not installed"),
            Error::DevBuild => write!(f, "this copy was built from source; build the new version instead"),
            Error::Io(e) => write!(f, "{e}"),
            Error::Cancelled => write!(f, "cancelled"),
        }
    }
}

impl std::error::Error for Error {}

/// Reads addresses: [`Curl`] on the desktop, a fake in tests.
pub trait Fetch {
    /// The body at `url`, at most `max` bytes.
    fn get(&self, url: &str, accept: &str, max: u64) -> Result<Vec<u8>, Error>;
    /// Save the body at `url` to `dest` (at most `max` bytes), storing the bytes received so far
    /// in `progress`; stop with [`Error::Cancelled`] when `cancel` is set.
    fn download(&self, url: &str, accept: &str, dest: &Path, max: u64, progress: &AtomicU64, cancel: &AtomicBool) -> Result<(), Error>;
}

/// The executable this system takes from a release, if releases carry one for it. Windows on ARM
/// runs the x64 executable.
pub fn asset_name() -> Option<&'static str> {
    asset_name_for(std::env::consts::OS, std::env::consts::ARCH)
}

/// [`asset_name`] for another system.
pub fn asset_name_for(os: &str, arch: &str) -> Option<&'static str> {
    (os == "windows" && matches!(arch, "x86_64" | "aarch64")).then_some(WINDOWS_ASSET)
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    /// The latest release is not newer than this version.
    UpToDate { latest: Release },
    /// A newer release, with the executable this system takes from it (`None` when it carries
    /// none: the person can still open its page).
    Available { release: Release, asset: Option<Asset> },
}

/// Compare `release` with the running version.
pub fn assess(current: &Version, release: Release, asset: Option<&str>) -> Check {
    if release.version <= *current {
        return Check::UpToDate { latest: release };
    }
    let asset = asset.and_then(|n| release.asset(n)).cloned();
    Check::Available { release, asset }
}

/// Read the latest release of `source` and compare it with `current`.
pub fn check(fetch: &dyn Fetch, source: &Source, current: &Version) -> Result<Check, Error> {
    let body = fetch.get(&source.latest_url(), ACCEPT_JSON, MAX_JSON)?;
    let release = Release::parse(&body)?;
    Ok(assess(current, release, asset_name()))
}

/// The SHA-256 `asset` must have: the one GitHub recorded at upload, else the first word of the
/// release's `<asset>.sha256` file.
pub fn expected_sha256(fetch: &dyn Fetch, release: &Release, asset: &Asset) -> Result<String, Error> {
    if let Some(s) = &asset.sha256 {
        return Ok(s.clone());
    }
    let Some(file) = release.asset(&format!("{}.sha256", asset.name)) else { return Err(Error::NoChecksum) };
    let body = fetch.get(&file.url, ACCEPT_BINARY, MAX_SHA_FILE)?;
    let text = String::from_utf8_lossy(&body);
    text.split_whitespace().next().and_then(release::sha256_hex).ok_or(Error::NoChecksum)
}

/// The SHA-256 of the file at `path`, in lower-case hex, and its size.
pub fn sha256_file(path: &Path) -> Result<(String, u64), Error> {
    let mut file = std::fs::File::open(path).map_err(|e| Error::Io(format!("{}: {e}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut size = 0u64;
    loop {
        let n = file.read(&mut buf).map_err(|e| Error::Io(format!("{}: {e}", path.display())))?;
        let Some(chunk) = buf.get(..n) else { break };
        if n == 0 {
            break;
        }
        hasher.update(chunk);
        size += n as u64;
    }
    Ok((hex(&hasher.finalize()), size))
}

fn hex(bytes: &[u8]) -> String {
    use fmt::Write;
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// Whether the downloaded file at `path` is the release's `asset`: its SHA-256, its size (when
/// the release states one) and, for a Windows executable, its `MZ` header.
pub fn verify(path: &Path, asset: &Asset, sha256: &str) -> Result<(), Error> {
    let (actual, size) = sha256_file(path)?;
    if asset.size > 0 && size != asset.size {
        return Err(Error::Size { expected: asset.size, actual: size });
    }
    if actual != sha256 {
        return Err(Error::Checksum { expected: sha256.to_string(), actual });
    }
    if asset.name.to_ascii_lowercase().ends_with(".exe") {
        let mut head = [0u8; 2];
        let read = std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head));
        if read.is_err() || &head != b"MZ" {
            return Err(Error::NotExecutable);
        }
    }
    Ok(())
}
