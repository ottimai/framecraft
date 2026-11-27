//! The update window (Application ▸ Check for updates…, FrameCraft's own): the latest release of
//! FrameCraft's repository, its notes, and a button that downloads its executable, checks it and
//! puts it in the place of the running one; the next start (or Restart now) runs it.
//!
//! The host plugs in an [`Updater`]: the desktop app's goes through `framecraft_update`; tests use
//! a fake; the browser and a window without one use [`NoUpdater`], and the window then only says
//! that this build does not update itself. The updater's calls block, so they run on a worker
//! thread and the window polls for the outcome every frame.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use egui::{Align2, RichText, Vec2};
pub use framecraft_update::{Asset, Check, Error as UpdateError, Release};
use serde_json::{Value, json};

use crate::FrameApp;
use crate::i18n::{tr, trf};

/// The host's way to update FrameCraft. `check` and `install` block; the window runs them on a
/// worker thread.
pub trait Updater: Send + Sync {
    /// Why this build cannot update itself, or `None` when it can.
    fn unavailable(&self) -> Option<String>;
    /// The latest release, compared with the running version.
    fn check(&self) -> Result<Check, UpdateError>;
    /// Download `asset` of `release`, check it and put it in the place of the running executable,
    /// storing the bytes received in `progress`; stop when `cancel` is set.
    fn install(&self, release: &Release, asset: &Asset, progress: &AtomicU64, cancel: &AtomicBool) -> Result<(), UpdateError>;
    /// Start the new version when the window has closed (`false`: don't, a quit was cancelled).
    fn relaunch(&self, on: bool);
    /// The running version.
    fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }
}

/// No updates: the browser, tests, a build without a host updater.
pub struct NoUpdater;

impl Updater for NoUpdater {
    fn unavailable(&self) -> Option<String> {
        Some(tr("This build of FrameCraft does not update itself.").to_string())
    }

    fn check(&self) -> Result<Check, UpdateError> {
        Err(UpdateError::NoRelease)
    }

    fn install(&self, _release: &Release, _asset: &Asset, _progress: &AtomicU64, _cancel: &AtomicBool) -> Result<(), UpdateError> {
        Err(UpdateError::NoAsset)
    }

    fn relaunch(&self, _on: bool) {}
}

/// Where the window is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// Nothing asked yet.
    Idle,
    Checking,
    UpToDate {
        latest: String,
    },
    Available {
        release: Release,
        asset: Option<Asset>,
    },
    Downloading {
        release: Release,
        asset: Asset,
    },
    Installed {
        version: String,
    },
    /// The check (`retry` `None`) or the install of `retry` failed.
    Failed {
        error: UpdateError,
        retry: Option<(Release, Asset)>,
    },
    Unavailable {
        reason: String,
    },
}

impl Phase {
    /// Its name in `ui.inspect`.
    pub fn name(&self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Checking => "checking",
            Phase::UpToDate { .. } => "upToDate",
            Phase::Available { .. } => "available",
            Phase::Downloading { .. } => "downloading",
            Phase::Installed { .. } => "installed",
            Phase::Failed { .. } => "failed",
            Phase::Unavailable { .. } => "unavailable",
        }
    }
}

enum Done {
    Checked(Result<Check, UpdateError>),
    Installed(Result<(), UpdateError>),
}

/// The update window's state.
pub struct UpdateWindow {
    pub open: bool,
    pub phase: Phase,
    rx: Option<Receiver<Done>>,
    progress: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
}

impl Default for UpdateWindow {
    fn default() -> Self {
        UpdateWindow { open: false, phase: Phase::Idle, rx: None, progress: Arc::new(AtomicU64::new(0)), cancel: Arc::new(AtomicBool::new(false)) }
    }
}

/// Run `work` on a worker thread; its outcome arrives on the returned receiver.
#[cfg(not(target_arch = "wasm32"))]
fn spawn(work: impl FnOnce() -> Done + Send + 'static) -> Result<Receiver<Done>, UpdateError> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("update".into())
        .spawn(move || {
            let _ = tx.send(work());
        })
        .map_err(|e| UpdateError::Io(e.to_string()))?;
    Ok(rx)
}

/// The browser has no threads (and no executable to replace).
#[cfg(target_arch = "wasm32")]
fn spawn(work: impl FnOnce() -> Done + Send + 'static) -> Result<Receiver<Done>, UpdateError> {
    drop(work);
    Err(UpdateError::Io("updates are not available in the browser".into()))
}

impl UpdateWindow {
    /// Open the window and look for a newer release.
    pub fn check(&mut self, updater: &Arc<dyn Updater>) {
        self.open = true;
        self.stop();
        if let Some(reason) = updater.unavailable() {
            self.phase = Phase::Unavailable { reason };
            return;
        }
        let u = Arc::clone(updater);
        match spawn(move || Done::Checked(u.check())) {
            Ok(rx) => {
                self.rx = Some(rx);
                self.phase = Phase::Checking;
            }
            Err(error) => self.phase = Phase::Failed { error, retry: None },
        }
    }

    /// Download and install `asset` of `release`.
    pub fn install(&mut self, updater: &Arc<dyn Updater>, release: Release, asset: Asset) {
        self.stop();
        // Fresh flags: a stopped download that is still winding down keeps its own.
        self.progress = Arc::new(AtomicU64::new(0));
        self.cancel = Arc::new(AtomicBool::new(false));
        let (u, progress, cancel) = (Arc::clone(updater), Arc::clone(&self.progress), Arc::clone(&self.cancel));
        let (r, a) = (release.clone(), asset.clone());
        match spawn(move || Done::Installed(u.install(&r, &a, &progress, &cancel))) {
            Ok(rx) => {
                self.rx = Some(rx);
                self.phase = Phase::Downloading { release, asset };
            }
            Err(error) => self.phase = Phase::Failed { error, retry: Some((release, asset)) },
        }
    }

    /// Ask the download to stop; the window goes back to the release when it has.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Close the window, stopping a download; a check's answer is dropped.
    pub fn close(&mut self) {
        self.open = false;
        self.stop();
        if !matches!(self.phase, Phase::Installed { .. }) {
            self.phase = Phase::Idle;
        }
    }

    fn stop(&mut self) {
        if self.rx.take().is_some() {
            self.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Whether a check or a download is under way.
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    /// The bytes received so far.
    pub fn received(&self) -> u64 {
        self.progress.load(Ordering::Relaxed)
    }

    /// Take the worker's outcome, if it has arrived.
    pub fn poll(&mut self, updater: &Arc<dyn Updater>) {
        let Some(rx) = &self.rx else { return };
        let done = match rx.try_recv() {
            Ok(d) => d,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Done::Checked(Err(UpdateError::Io("the update stopped unexpectedly".into()))),
        };
        self.rx = None;
        let phase = std::mem::replace(&mut self.phase, Phase::Idle);
        self.phase = match (done, phase) {
            (Done::Checked(Ok(Check::UpToDate { latest })), _) => Phase::UpToDate { latest: latest.version.to_string() },
            (Done::Checked(Ok(Check::Available { release, asset })), _) => Phase::Available { release, asset },
            (Done::Installed(Ok(())), Phase::Downloading { release, .. }) => Phase::Installed { version: release.version.to_string() },
            (Done::Installed(Err(UpdateError::Cancelled)), Phase::Downloading { release, asset }) => Phase::Available { release, asset: Some(asset) },
            (Done::Installed(Err(error)), Phase::Downloading { release, asset }) => Phase::Failed { error, retry: Some((release, asset)) },
            (Done::Installed(Ok(())), _) => Phase::Installed { version: updater.version() },
            (Done::Checked(Err(error)) | Done::Installed(Err(error)), _) => Phase::Failed { error, retry: None },
        };
    }

    /// The state agents can check (`ui.inspect` `updates`).
    pub fn inspect(&self, updater: &dyn Updater) -> Value {
        let mut v = json!({"open": self.open, "phase": self.phase.name(), "version": updater.version()});
        let set = |v: &mut Value, k: &str, x: Value| {
            if let Some(o) = v.as_object_mut() {
                o.insert(k.to_string(), x);
            }
        };
        match &self.phase {
            Phase::UpToDate { latest } => set(&mut v, "latest", json!(latest)),
            Phase::Available { release, asset } => {
                set(&mut v, "latest", json!(release.version.to_string()));
                set(&mut v, "asset", json!(asset.as_ref().map(|a| &a.name)));
            }
            Phase::Downloading { release, asset } => {
                set(&mut v, "latest", json!(release.version.to_string()));
                set(&mut v, "received", json!(self.received()));
                set(&mut v, "total", json!(asset.size));
            }
            Phase::Installed { version } => set(&mut v, "installed", json!(version)),
            Phase::Failed { error, .. } => set(&mut v, "error", json!(error.to_string())),
            Phase::Unavailable { reason } => set(&mut v, "error", json!(reason)),
            Phase::Idle | Phase::Checking => {}
        }
        v
    }
}

/// A button of the window, also reachable through `ui.set {updateAction}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Check,
    Install,
    Cancel,
    Restart,
    Close,
}

impl Action {
    pub fn parse(s: &str) -> Option<Action> {
        Some(match s {
            "check" | "retry" => Action::Check,
            "install" => Action::Install,
            "cancel" => Action::Cancel,
            "restart" => Action::Restart,
            "close" => Action::Close,
            _ => return None,
        })
    }
}

/// Do what button `action` does; an action the window doesn't offer now is an error.
pub fn act(app: &mut FrameApp, action: Action) -> Result<(), String> {
    let updater = Arc::clone(&app.updater);
    let w = &mut app.updates;
    match (action, &w.phase) {
        (Action::Check, Phase::Failed { retry: Some((r, a)), .. }) => {
            let (r, a) = (r.clone(), a.clone());
            w.install(&updater, r, a);
        }
        (Action::Check, Phase::Checking | Phase::Downloading { .. }) => return Err("an update is under way".into()),
        (Action::Check, _) => w.check(&updater),
        (Action::Install, Phase::Available { release, asset: Some(asset) }) => {
            let (r, a) = (release.clone(), asset.clone());
            w.install(&updater, r, a);
        }
        (Action::Install, _) => return Err("no release to install (check first)".into()),
        (Action::Cancel, Phase::Downloading { .. }) => w.cancel(),
        (Action::Cancel, _) => return Err("no download under way".into()),
        (Action::Restart, Phase::Installed { .. }) => {
            updater.relaunch(true);
            w.open = false;
            app.request_quit(false);
        }
        (Action::Restart, _) => return Err("nothing installed yet".into()),
        (Action::Close, _) => w.close(),
    }
    Ok(())
}

/// The window's text for `e`.
pub fn error_text(e: &UpdateError) -> String {
    match e {
        UpdateError::Source(s) => trf("The update source {source} is neither owner/repo nor an https:// address.", &[("source", s)]),
        UpdateError::Fetch(m) => trf("The download failed: {reason}", &[("reason", m)]),
        UpdateError::NoRelease => tr("No published release was found. A private repository needs a token in FRAMECRAFT_UPDATE_TOKEN.").to_string(),
        UpdateError::BadRelease(m) => trf("The release could not be read: {reason}", &[("reason", m)]),
        UpdateError::NoAsset => tr("The release has no executable for this system.").to_string(),
        UpdateError::NoChecksum => tr("The release does not record the executable's checksum, so it was not installed.").to_string(),
        UpdateError::Checksum { .. } | UpdateError::Size { .. } => {
            tr("The download is not the file the release describes, so it was not installed.").to_string()
        }
        UpdateError::NotExecutable => tr("The download is not an executable, so it was not installed.").to_string(),
        UpdateError::DevBuild => tr("This copy was built from source: build the new version instead.").to_string(),
        UpdateError::Io(m) => m.clone(),
        UpdateError::Cancelled => tr("Cancelled").to_string(),
    }
}

/// Megabytes, one decimal.
fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

/// Draw the window, if open, and take the worker's outcome.
pub fn show(app: &mut FrameApp, ctx: &egui::Context) {
    let updater = Arc::clone(&app.updater);
    app.updates.poll(&updater);
    if app.updates.busy() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
    if !app.updates.open {
        return;
    }
    let mut open = true;
    let mut clicked = None;
    let (muted, error) = (app.tokens.muted, app.tokens.error);
    let received = app.updates.received();
    egui::Window::new(tr("Software update"))
        .id(egui::Id::unique("updates"))
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.label(RichText::new(trf("This is FrameCraft {version}.", &[("version", &updater.version())])).color(muted));
            ui.add_space(6.0);
            match &app.updates.phase {
                Phase::Idle | Phase::Checking => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr("Looking for a newer release…"));
                    });
                }
                Phase::UpToDate { latest } => {
                    ui.label(RichText::new(tr("FrameCraft is up to date.")).strong());
                    ui.label(trf("The latest release is {version}.", &[("version", latest)]));
                }
                Phase::Available { release, asset } => {
                    ui.label(RichText::new(trf("FrameCraft {version} is available.", &[("version", &release.version)])).strong());
                    if release.name != release.tag {
                        ui.label(release.name.as_str());
                    }
                    if !release.notes.is_empty() {
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| ui.label(release.notes.as_str()));
                    }
                    ui.add_space(6.0);
                    if asset.is_none() {
                        ui.label(RichText::new(tr("The release has no executable for this system: download it from its page.")).color(muted));
                    }
                    if !release.page.is_empty() {
                        ui.label(RichText::new(release.page.as_str()).color(muted).small());
                    }
                }
                Phase::Downloading { asset, .. } => {
                    ui.label(tr("Downloading…"));
                    let frac = if asset.size > 0 { (received as f64 / asset.size as f64).clamp(0.0, 1.0) as f32 } else { 0.0 };
                    ui.add(egui::ProgressBar::new(frac).text(format!("{} / {}", mb(received), mb(asset.size))));
                }
                Phase::Installed { version } => {
                    ui.label(RichText::new(trf("FrameCraft {version} is installed.", &[("version", version)])).strong());
                    ui.label(tr("It starts the next time FrameCraft opens."));
                }
                Phase::Failed { error: e, .. } => {
                    ui.colored_label(error, error_text(e));
                }
                Phase::Unavailable { reason } => {
                    ui.label(reason.as_str());
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| match &app.updates.phase {
                Phase::Available { release, asset } => {
                    if let Some(a) = asset
                        && ui.button(trf("Download and install ({size})", &[("size", &mb(a.size))])).clicked()
                    {
                        clicked = Some(Action::Install);
                    }
                    if !release.page.is_empty() && ui.button(tr("Copy the release page address")).clicked() {
                        ui.ctx().copy_text(release.page.clone());
                    }
                    if ui.button(tr("Close")).clicked() {
                        clicked = Some(Action::Close);
                    }
                }
                Phase::Downloading { .. } => {
                    if ui.button(tr("Cancel")).clicked() {
                        clicked = Some(Action::Cancel);
                    }
                }
                Phase::Installed { .. } => {
                    if ui.button(tr("Restart now")).clicked() {
                        clicked = Some(Action::Restart);
                    }
                    if ui.button(tr("Later")).clicked() {
                        clicked = Some(Action::Close);
                    }
                }
                Phase::Failed { .. } => {
                    if ui.button(tr("Try again")).clicked() {
                        clicked = Some(Action::Check);
                    }
                    if ui.button(tr("Close")).clicked() {
                        clicked = Some(Action::Close);
                    }
                }
                Phase::Idle | Phase::Checking | Phase::UpToDate { .. } | Phase::Unavailable { .. } => {
                    if ui.button(tr("Close")).clicked() {
                        clicked = Some(Action::Close);
                    }
                }
            });
        });
    if !open {
        clicked = Some(Action::Close);
    }
    if let Some(a) = clicked
        && let Err(e) = act(app, a)
    {
        log::warn!("update: {e}");
    }
}

#[cfg(test)]
#[path = "updates_tests.rs"]
mod tests;
