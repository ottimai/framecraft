//! Replacing the running executable.
//!
//! A running executable cannot be overwritten on Windows, but it can be renamed: the update renames
//! it to `<exe>.old`, gives the verified download its name, and the next start removes the old
//! file ([`cleanup`]). On Linux and macOS the old file is removed at once.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::time::Duration;

use crate::{ACCEPT_BINARY, Asset, Error, Fetch, MAX_EXE, Release, expected_sha256, verify};

/// How many numbered `.old.N` names are tried when `.old` cannot be removed (still running).
const OLD_SLOTS: u32 = 9;
/// How many folders up a `CACHEDIR.TAG` marks a Cargo build.
const DEV_DEPTH: usize = 6;

/// `exe` with `suffix` added to its file name.
fn beside(exe: &Path, suffix: &str) -> PathBuf {
    let mut name = exe.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(suffix);
    exe.with_file_name(name)
}

/// The names an old executable may have been left under.
fn olds(exe: &Path) -> Vec<PathBuf> {
    std::iter::once(beside(exe, ".old")).chain((1..=OLD_SLOTS).map(|n| beside(exe, &format!(".old.{n}")))).collect()
}

/// Whether `exe` was built from source: a folder above it holds Cargo's `CACHEDIR.TAG`.
pub fn dev_build(exe: &Path) -> bool {
    exe.ancestors().skip(1).take(DEV_DEPTH).any(|d| d.join("CACHEDIR.TAG").is_file())
}

/// Remove what an earlier update left beside `exe`: the old executable and an unfinished
/// download. What cannot be removed yet is left for the next start.
pub fn cleanup(exe: &Path) {
    for p in olds(exe).into_iter().chain(std::iter::once(beside(exe, ".download"))) {
        if p.is_file() {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// Rename with a few retries: on Windows an antivirus scan may hold the file for a moment.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut last = Ok(());
    for wait in [0u64, 100, 300, 800] {
        if wait > 0 {
            std::thread::sleep(Duration::from_millis(wait));
        }
        last = std::fs::rename(from, to);
        if last.is_ok() {
            return last;
        }
    }
    last
}

/// Put the executable at `new` in the place of `exe`, keeping the old one aside until it can be
/// removed. When the new one cannot take the name, the old one gets it back.
pub fn swap(exe: &Path, new: &Path) -> Result<(), Error> {
    let io = |what: &str, p: &Path, e: std::io::Error| Error::Io(format!("{what} {}: {e}", p.display()));
    // A free name for the old executable: a leftover that can be removed is; one still running
    // (Windows) is skipped.
    let old = olds(exe)
        .into_iter()
        .find(|p| !p.exists() || std::fs::remove_file(p).is_ok())
        .ok_or_else(|| Error::Io(format!("{}: too many old copies beside it; restart FrameCraft and try again", exe.display())))?;
    rename(exe, &old).map_err(|e| io("could not move aside", exe, e))?;
    if let Err(e) = rename(new, exe) {
        let _ = rename(&old, exe);
        return Err(io("could not put the new version at", exe, e));
    }
    // Unix removes a running executable's name at once; Windows refuses until it exits.
    let _ = std::fs::remove_file(&old);
    Ok(())
}

/// Download `asset` of `release` beside `exe`, check it, and put it in the place of `exe`.
pub fn install(fetch: &dyn Fetch, release: &Release, asset: &Asset, exe: &Path, progress: &AtomicU64, cancel: &AtomicBool) -> Result<(), Error> {
    if dev_build(exe) {
        return Err(Error::DevBuild);
    }
    if asset.size > MAX_EXE {
        return Err(Error::Size { expected: MAX_EXE, actual: asset.size });
    }
    let sha256 = expected_sha256(fetch, release, asset)?;
    let download = beside(exe, ".download");
    if download.exists() {
        std::fs::remove_file(&download).map_err(|e| Error::Io(format!("{}: {e}", download.display())))?;
    }
    let checked = fetch
        .download(&asset.url, ACCEPT_BINARY, &download, MAX_EXE, progress, cancel)
        .and_then(|()| verify(&download, asset, &sha256))
        .and_then(|()| executable(&download));
    if let Err(e) = checked {
        let _ = std::fs::remove_file(&download);
        return Err(e);
    }
    let swapped = swap(exe, &download);
    if swapped.is_err() {
        let _ = std::fs::remove_file(&download);
    }
    swapped
}

/// Let the new file run (Unix keeps the permission in the file mode).
fn executable(path: &Path) -> Result<(), Error> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).map_err(|e| Error::Io(format!("{}: {e}", path.display())))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}
