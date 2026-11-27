//! The desktop app's [`Updater`] (Application ▸ Check for updates…): the latest release of the
//! update source, downloaded with the system's curl and put in the place of the running
//! executable (`framecraft_update`).
//!
//! The source is `FRAMECRAFT_UPDATE_SOURCE`, else `update_source` in `settings.toml`, else the
//! repository the build names (`FRAMECRAFT_UPDATE_REPO` at build time; FrameCraft's own by
//! default): `owner/repo` for a GitHub repository's latest release, or an `https://` address that
//! answers like GitHub's "latest release". A private repository needs a token in
//! `FRAMECRAFT_UPDATE_TOKEN`.
//!
//! Restart now quits the window; once it has closed, [`relaunch`] starts the new executable with
//! the same language, automation roots and jobs (not the control port, which the closing process
//! still holds).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use framecraft_i18n::tr;
use framecraft_ui_egui::updates::{Asset, Check, Release, UpdateError, Updater};
use framecraft_update::{Curl, Source, Version};

use crate::args::Args;

/// The environment variable that overrides the update source.
pub const SOURCE_VAR: &str = "FRAMECRAFT_UPDATE_SOURCE";

/// The update source: the environment's, else the saved one, else the default. A blank value is
/// passed over.
pub fn source(env: Option<&str>, saved: Option<&str>) -> Result<Source, UpdateError> {
    match [env, saved].into_iter().flatten().map(str::trim).find(|s| !s.is_empty()) {
        Some(s) => Source::parse(s),
        None => Ok(Source::default()),
    }
}

/// Updates through `framecraft_update`.
pub struct DesktopUpdater {
    source: Result<Source, UpdateError>,
    curl: Curl,
    exe: Option<PathBuf>,
    relaunch: Arc<AtomicBool>,
}

impl DesktopUpdater {
    /// The updater for executable `exe` (read at startup: once the update has moved the running
    /// file aside, Linux reports the old name); `relaunch` is set when Restart now was pressed.
    pub fn new(source: Result<Source, UpdateError>, exe: Option<PathBuf>, relaunch: Arc<AtomicBool>) -> DesktopUpdater {
        if let Some(exe) = &exe {
            framecraft_update::cleanup(exe);
        }
        DesktopUpdater { source, curl: Curl::new(), exe, relaunch }
    }
}

impl Updater for DesktopUpdater {
    fn unavailable(&self) -> Option<String> {
        if self.exe.is_none() {
            return Some(tr("The running executable could not be found, so it cannot be updated.").to_string());
        }
        None
    }

    fn check(&self) -> Result<Check, UpdateError> {
        let source = self.source.clone()?;
        let current = Version::parse(env!("CARGO_PKG_VERSION"))
            .ok_or_else(|| UpdateError::BadRelease("this build's version is not a version number".into()))?;
        framecraft_update::check(&self.curl, &source, &current)
    }

    fn install(&self, release: &Release, asset: &Asset, progress: &AtomicU64, cancel: &AtomicBool) -> Result<(), UpdateError> {
        let exe = self.exe.as_deref().ok_or_else(|| UpdateError::Io("the running executable could not be found".into()))?;
        framecraft_update::install(&self.curl, release, asset, exe, progress, cancel)
    }

    fn relaunch(&self, on: bool) {
        self.relaunch.store(on, Ordering::Relaxed);
    }
}

/// The arguments the new executable starts with: what this run was given, minus the control port.
pub fn relaunch_args(args: &Args) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(lang) = &args.lang {
        out.push(format!("--lang={lang}"));
    }
    out.extend(args.read_roots.iter().map(|r| format!("--automation-read-root={r}")));
    out.extend(args.write_roots.iter().map(|r| format!("--automation-write-root={r}")));
    if !args.files.is_empty() {
        out.push("--".into());
        out.extend(args.files.iter().cloned());
    }
    out
}

/// Start the executable now at `exe` (the new version).
pub fn relaunch(exe: &Path, args: &Args) {
    let mut c = std::process::Command::new(exe);
    c.args(relaunch_args(args)).env_remove("FRAMECRAFT_CONTROL_PORT");
    match c.spawn() {
        Ok(_) => log::info!("restarted {}", exe.display()),
        Err(e) => log::error!("restart: {}: {e}", exe.display()),
    }
}
