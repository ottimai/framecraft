//! FrameCraft desktop app.
//!
//! Usage: `framecraft [--control <port>] [--automation-read-root <dir>]… [--automation-write-root
//! <dir>]… [job.framecraft…]`.
//!
//! `--control <port>` (or `FRAMECRAFT_CONTROL_PORT`) starts a localhost JSON-lines control server:
//! `{"id":1,"method":"engine.execute","params":{"command":"position.add","params":{"width":1200,"height":1400}}}`
//! → `{"id":1,"ok":true,"result":{…}}`. Methods: `framecraft_ui_egui::control`.
//!
//! `--automation-read-root <dir>` / `--automation-write-root <dir>` (each repeatable) confine the
//! files the window and the control channel read and write (`framecraft_engine::file_access`);
//! opening the jobs given on the command line is not confined. A root that isn't an existing
//! folder stops the app at startup, and so does any flag the app doesn't know (a mistyped root
//! flag must not start the app unconfined).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod args;
mod control_server;
mod graphics;

#[cfg(test)]
mod args_tests;
#[cfg(test)]
mod graphics_tests;

use std::sync::{Arc, Mutex, PoisonError};

use framecraft_engine::Session;
use framecraft_engine::file_access::Roots;
use framecraft_ui_egui::{Dialogs, FrameApp};
use serde_json::json;

const USAGE: &str = "Usage: framecraft [--control PORT] [--automation-read-root DIR]... [--automation-write-root DIR]... [JOB.framecraft]...";

/// The system's open and save dialogs (the window's file pickers; the control channel never opens
/// them).
struct NativeDialogs;

impl NativeDialogs {
    fn dialog(title: &str, extensions: &[&str]) -> rfd::FileDialog {
        let dialog = rfd::FileDialog::new().set_title(title);
        if extensions.is_empty() {
            return dialog;
        }
        let name = extensions.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(" ");
        dialog.add_filter(name, extensions)
    }
}

impl Dialogs for NativeDialogs {
    fn open(&mut self, title: &str, extensions: &[&str]) -> Option<String> {
        Self::dialog(title, extensions).pick_file().map(|p| p.to_string_lossy().into_owned())
    }

    fn save(&mut self, title: &str, extensions: &[&str], name: &str) -> Option<String> {
        Self::dialog(title, extensions).set_file_name(name).save_file().map(|p| p.to_string_lossy().into_owned())
    }
}

/// The window around [`FrameApp`], which holds the state.
struct App {
    app: FrameApp,
    queue: control_server::Queue,
    ctx_slot: control_server::CtxSlot,
}

impl eframe::App for App {
    /// Store the context for the control server's wake-ups, move its requests to the UI's queue
    /// and run the phase-safe background work.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        {
            let mut slot = self.ctx_slot.lock().unwrap_or_else(PoisonError::into_inner);
            if slot.is_none() {
                *slot = Some(ctx.clone());
            }
        }
        control_server::drain_queue(&self.queue, &mut self.app.control_queue);
        self.app.logic(ctx);
    }

    /// Pointer and key events sent over the control channel, for the frame about to start.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        raw_input.events.extend(self.app.take_input());
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.app.ui(ui);
    }
}

/// The automation roots from the command line: `None` when none are given.
fn roots(read: &[String], write: &[String]) -> Result<Option<Arc<Roots>>, String> {
    if read.is_empty() && write.is_empty() {
        return Ok(None);
    }
    Roots::new(read, write).map(|r| Some(Arc::new(r)))
}

/// A session with `files` open, or a new job when there are none; the message for the window when
/// one won't open (it may have been double-clicked, with no console to read).
fn session(files: &[String]) -> (Session, Option<String>) {
    let mut session = Session::empty();
    let mut failed = None;
    for f in files {
        if let Err(e) = session.execute("file.open", &json!({"path": f})) {
            log::error!("{f}: {e}");
            let name = std::path::Path::new(f).file_name().map_or_else(|| f.into(), |n| n.to_string_lossy());
            failed = Some(format!("{name}: {e}"));
        }
    }
    if session.docs.is_empty()
        && let Err(e) = session.execute("file.new", &json!({}))
    {
        log::error!("file.new: {e}");
    }
    (session, failed)
}

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.iter().any(|a| a == "--version" || a == "-V") {
        println!("FrameCraft {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if raw.iter().any(|a| a == "--help" || a == "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let args = args::parse(&raw);
    if let Some(flag) = args.unknown.first() {
        eprintln!("FrameCraft: unknown option {flag}\n{USAGE}");
        std::process::exit(2);
    }
    let roots = match roots(&args.read_roots, &args.write_roots) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("FrameCraft: {e}");
            std::process::exit(2);
        }
    };
    let port = args.control.or_else(|| std::env::var("FRAMECRAFT_CONTROL_PORT").ok().and_then(|p| p.parse().ok()));
    let (session, failed) = session(&args.files);
    let mut app = FrameApp::new(session);
    app.dialogs = Box::new(NativeDialogs);
    app.automation_roots = roots;
    app.ui.error = failed;

    let queue: control_server::Queue = Arc::new(Mutex::new(Vec::new()));
    let ctx_slot: control_server::CtxSlot = Arc::new(Mutex::new(None));
    if let Some(p) = port {
        control_server::start(p, queue.clone(), ctx_slot.clone());
    }
    let viewport = viewport();
    let mut options = eframe::NativeOptions { viewport, renderer: eframe::Renderer::Wgpu, ..Default::default() };
    graphics::configure(&mut options.wgpu_options);
    let result = eframe::run_native(
        "FrameCraft",
        options,
        Box::new(|cc| {
            if let Some(state) = &cc.wgpu_render_state {
                let a = state.adapter.get_info();
                log::info!("graphics: drawing with {:?} on {} ({:?})", a.backend, a.name.trim(), a.device_type);
            }
            Ok(Box::new(App { app, queue, ctx_slot }))
        }),
    );
    if let Err(e) = &result {
        // Release builds on Windows have no console: say it in a dialog too.
        log::error!("FrameCraft could not open its window: {e}");
        eprintln!("FrameCraft could not open its window: {e}");
        if port.is_none() {
            let _ = rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("FrameCraft")
                .set_description(format!("FrameCraft could not open its window.\n\n{e}"))
                .show();
        }
    }
    result
}

/// The main window. It opens maximised: a fixed 1440 × 900 window does not fit a screen of that
/// size once the taskbar takes its share, and Windows then places it partly off screen. The inner
/// size is the size it restores to. The app id is the Wayland app_id and the X11 window class on
/// Linux.
fn viewport() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title("FrameCraft")
        .with_app_id("ai.storyteller.framecraft")
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([800.0, 500.0])
        .with_maximized(true)
}

#[cfg(test)]
mod tests {
    use super::{roots, session, viewport};

    #[test]
    fn the_window_opens_maximised_and_restores_to_a_working_size() {
        let v = viewport();
        assert_eq!(v.maximized, Some(true));
        assert_eq!(v.inner_size, Some(egui::vec2(1440.0, 900.0)));
        assert_eq!(v.min_inner_size, Some(egui::vec2(800.0, 500.0)));
    }

    #[test]
    fn no_files_starts_a_new_job() {
        let (s, failed) = session(&[]);
        assert_eq!(s.docs.len(), 1);
        assert!(failed.is_none());
    }

    #[test]
    fn a_job_that_will_not_open_is_said_and_a_new_one_starts() {
        let (s, failed) = session(&["no/such/dir/missing.framecraft".to_string()]);
        assert_eq!(s.docs.len(), 1);
        let failed = failed.unwrap();
        assert!(failed.starts_with("missing.framecraft: "), "{failed}");
    }

    #[test]
    fn roots_are_optional_but_must_exist() {
        assert!(roots(&[], &[]).unwrap().is_none());
        assert!(roots(&[String::new()], &[]).is_err());
        let dir = std::env::temp_dir().to_string_lossy().into_owned();
        assert!(roots(&[dir], &[]).unwrap().is_some());
    }
}
