use std::sync::Mutex;
use std::time::{Duration, Instant};

use egui::Context;
use framecraft_engine::Session;
use serde_json::json;

use super::*;
use crate::control;

/// A release 99.0.0 with one executable.
fn release() -> Release {
    let body = json!({
        "tag_name": "v99.0.0",
        "name": "FrameCraft 99",
        "html_url": "https://github.com/someone/framecraft/releases/tag/v99.0.0",
        "body": "Faster cutting lists.",
        "assets": [{"name": "framecraft-windows-x64.exe", "url": "https://api.github.com/repos/someone/framecraft/releases/assets/1", "size": 2_000_000, "digest": format!("sha256:{}", "a".repeat(64))}]
    });
    Release::parse(body.to_string().as_bytes()).unwrap()
}

/// An updater that answers from memory.
struct Fake {
    check: Result<Check, UpdateError>,
    install: Result<(), UpdateError>,
    /// Hold the install until it is cancelled.
    slow: bool,
    relaunch: Mutex<Vec<bool>>,
}

impl Fake {
    fn new(check: Result<Check, UpdateError>) -> Fake {
        Fake { check, install: Ok(()), slow: false, relaunch: Mutex::new(Vec::new()) }
    }
}

impl Updater for Fake {
    fn unavailable(&self) -> Option<String> {
        None
    }

    fn check(&self) -> Result<Check, UpdateError> {
        self.check.clone()
    }

    fn install(&self, _release: &Release, asset: &Asset, progress: &AtomicU64, cancel: &AtomicBool) -> Result<(), UpdateError> {
        progress.store(asset.size / 2, Ordering::Relaxed);
        let start = Instant::now();
        while self.slow && start.elapsed() < Duration::from_secs(10) {
            if cancel.load(Ordering::Relaxed) {
                return Err(UpdateError::Cancelled);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        self.install.clone()
    }

    fn relaunch(&self, on: bool) {
        self.relaunch.lock().unwrap().push(on);
    }

    fn version(&self) -> String {
        "0.1.0".into()
    }
}

fn app_with(fake: Fake) -> (FrameApp, Arc<Fake>) {
    let fake = Arc::new(fake);
    let mut app = FrameApp::new(Session::new());
    app.updater = fake.clone();
    (app, fake)
}

/// Poll until the worker has answered.
fn settle(app: &mut FrameApp) {
    let start = Instant::now();
    let updater = Arc::clone(&app.updater);
    while app.updates.busy() && start.elapsed() < Duration::from_secs(10) {
        app.updates.poll(&updater);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!app.updates.busy(), "the update worker did not answer");
}

#[test]
fn the_menu_item_opens_the_window_and_finds_the_newer_release() {
    let r = release();
    let asset = r.assets.first().cloned();
    let (mut app, _) = app_with(Fake::new(Ok(Check::Available { release: r, asset })));
    let v = app.invoke("app.checkForUpdates").unwrap();
    assert_eq!(v["window"], "updates");
    assert!(app.updates.open);
    settle(&mut app);
    let seen = app.updates.inspect(app.updater.as_ref());
    assert_eq!(seen["phase"], "available");
    assert_eq!(seen["latest"], "99.0.0");
    assert_eq!(seen["asset"], "framecraft-windows-x64.exe");
    assert_eq!(seen["version"], "0.1.0");
}

#[test]
fn up_to_date_and_failures_are_said() {
    let (mut app, _) = app_with(Fake::new(Ok(Check::UpToDate { latest: release() })));
    app.invoke("app.checkForUpdates").unwrap();
    settle(&mut app);
    assert_eq!(app.updates.phase, Phase::UpToDate { latest: "99.0.0".into() });

    let (mut app, _) = app_with(Fake::new(Err(UpdateError::NoRelease)));
    app.invoke("app.checkForUpdates").unwrap();
    settle(&mut app);
    let seen = app.updates.inspect(app.updater.as_ref());
    assert_eq!(seen["phase"], "failed");
    assert!(seen["error"].as_str().unwrap().contains("no published release"), "{seen}");
    assert!(act(&mut app, Action::Install).is_err(), "nothing to install after a failed check");
}

#[test]
fn install_then_restart_quits_and_asks_for_the_new_version() {
    let r = release();
    let asset = r.assets.first().cloned();
    let (mut app, fake) = app_with(Fake::new(Ok(Check::Available { release: r, asset })));
    app.invoke("app.checkForUpdates").unwrap();
    settle(&mut app);
    act(&mut app, Action::Install).unwrap();
    assert_eq!(app.updates.phase.name(), "downloading");
    settle(&mut app);
    assert_eq!(app.updates.phase, Phase::Installed { version: "99.0.0".into() });
    assert!(act(&mut app, Action::Install).is_err(), "installed: nothing left to install");
    act(&mut app, Action::Restart).unwrap();
    assert_eq!(*fake.relaunch.lock().unwrap(), [true]);
    assert!(app.quit, "an unchanged job quits at once");
}

#[test]
fn a_cancelled_download_goes_back_to_the_release() {
    let r = release();
    let asset = r.assets.first().cloned();
    let mut fake = Fake::new(Ok(Check::Available { release: r, asset }));
    fake.slow = true;
    let (mut app, _) = app_with(fake);
    app.invoke("app.checkForUpdates").unwrap();
    settle(&mut app);
    act(&mut app, Action::Install).unwrap();
    let seen = app.updates.inspect(app.updater.as_ref());
    assert_eq!(seen["total"], 2_000_000);
    act(&mut app, Action::Cancel).unwrap();
    settle(&mut app);
    assert_eq!(app.updates.phase.name(), "available", "{:?}", app.updates.phase);
    assert!(act(&mut app, Action::Cancel).is_err(), "no download left to cancel");
}

#[test]
fn a_failed_install_can_be_tried_again() {
    let r = release();
    let asset = r.assets.first().cloned();
    let mut fake = Fake::new(Ok(Check::Available { release: r, asset }));
    fake.install = Err(UpdateError::Checksum { expected: "a".into(), actual: "b".into() });
    let (mut app, _) = app_with(fake);
    app.invoke("app.checkForUpdates").unwrap();
    settle(&mut app);
    act(&mut app, Action::Install).unwrap();
    settle(&mut app);
    let Phase::Failed { error, retry: Some(_) } = &app.updates.phase else { panic!("{:?}", app.updates.phase) };
    assert!(error_text(error).contains("not installed"));
    act(&mut app, Action::Check).unwrap();
    assert_eq!(app.updates.phase.name(), "downloading", "Try again retries the install");
    settle(&mut app);
}

#[test]
fn a_build_without_an_updater_says_so() {
    let mut app = FrameApp::new(Session::new());
    app.invoke("app.checkForUpdates").unwrap();
    assert!(!app.updates.busy(), "no worker is started");
    let seen = app.updates.inspect(app.updater.as_ref());
    assert_eq!(seen["phase"], "unavailable");
    act(&mut app, Action::Close).unwrap();
    assert!(!app.updates.open);
}

#[test]
fn the_control_channel_presses_the_buttons_and_reads_the_state() {
    let r = release();
    let asset = r.assets.first().cloned();
    let (mut app, _) = app_with(Fake::new(Ok(Check::Available { release: r, asset })));
    let ctx = Context::default();
    control::handle(&mut app, &ctx, "ui.menu.invoke", &json!({"id": "app.checkForUpdates"})).unwrap();
    settle(&mut app);
    let seen = control::handle(&mut app, &ctx, "ui.inspect", &json!({})).unwrap();
    assert_eq!(seen["updates"]["phase"], "available");
    control::handle(&mut app, &ctx, "ui.set", &json!({"updateAction": "install"})).unwrap();
    settle(&mut app);
    assert_eq!(app.updates.phase.name(), "installed");
    let e = control::handle(&mut app, &ctx, "ui.set", &json!({"updateAction": "jump"})).unwrap_err();
    assert!(e.contains("updateAction"), "{e}");
    control::handle(&mut app, &ctx, "ui.set", &json!({"updateAction": "close"})).unwrap();
    assert!(!app.updates.open);
}

#[test]
fn the_window_draws_in_every_phase() {
    let r = release();
    let asset = r.assets.first().cloned().unwrap();
    let phases = [
        Phase::Checking,
        Phase::UpToDate { latest: "1.0.0".into() },
        Phase::Available { release: r.clone(), asset: Some(asset.clone()) },
        Phase::Available { release: r.clone(), asset: None },
        Phase::Downloading { release: r.clone(), asset: asset.clone() },
        Phase::Installed { version: "99.0.0".into() },
        Phase::Failed { error: UpdateError::NoChecksum, retry: Some((r, asset)) },
        Phase::Unavailable { reason: "no".into() },
    ];
    let ctx = Context::default();
    for phase in phases {
        let mut app = FrameApp::new(Session::new());
        app.updates.open = true;
        app.updates.phase = phase.clone();
        for _ in 0..2 {
            crate::frame(&ctx, egui::RawInput::default(), |ui| show(&mut app, ui.ctx()));
        }
        assert!(app.updates.open, "{phase:?}: the window stays open until closed");
        assert_eq!(app.updates.phase, phase);
    }
}
