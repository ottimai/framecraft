//! FrameCraft desktop app.
//!
//! Usage: `framecraft [--control <port>] [--lang <code>] [--automation-read-root <dir>]…
//! [--automation-write-root <dir>]… [job.framecraft…]`.
//!
//! The interface language is `--lang` (`en`, `it`), else `FRAMECRAFT_LANG`, else the one last
//! chosen under View → Language (`settings.toml`, [`settings`]), else the system's, else English.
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
//!
//! Application ▸ Check for updates… looks for a newer release ([`updater`]): by default the latest
//! GitHub release of FrameCraft's repository (`FRAMECRAFT_UPDATE_SOURCE` or `update_source` in
//! `settings.toml` names another).
//!
//! The assistant panel asks the endpoint and model in its settings (`assistant` in
//! `settings.toml`; by default DeepSeek V4.1 Flash on OpenRouter) with the API key from its settings
//! window, or `FRAMECRAFT_AI_KEY` when set.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod args;
mod control_server;
mod graphics;
mod settings;
mod updater;

#[cfg(test)]
mod args_tests;
#[cfg(test)]
mod graphics_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod updater_tests;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use framecraft_assistant::Config as AssistantConfig;
use framecraft_engine::Session;
use framecraft_engine::cmd::database::CeSetup;
use framecraft_engine::cmd::offer::OfferSetup;
use framecraft_engine::file_access::Roots;
use framecraft_i18n::{Lang, tr};
use framecraft_ui_egui::{Dialogs, FrameApp, theme};
use serde_json::json;

const USAGE: &str =
    "Usage: framecraft [--control PORT] [--lang en|it] [--automation-read-root DIR]... [--automation-write-root DIR]... [JOB.framecraft]...";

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

    fn folder(&mut self, title: &str) -> Option<String> {
        rfd::FileDialog::new().set_title(title).pick_folder().map(|p| p.to_string_lossy().into_owned())
    }
}

/// The window around [`FrameApp`], which holds the state.
struct App {
    app: FrameApp,
    queue: control_server::Queue,
    ctx_slot: control_server::CtxSlot,
    prefs: Prefs,
}

/// The settings file and the language and theme it was last told about. A change made in the
/// window (View → Language, the theme toggle, `ui.set`) is saved; what the app started with is
/// not, so `--lang it` for one run leaves the saved choice alone.
struct Prefs {
    dir: Option<std::path::PathBuf>,
    settings: settings::Settings,
    seen: Seen,
}

/// What the settings file was last told about.
#[derive(Debug, Clone, PartialEq, Default)]
struct Seen {
    lang: Lang,
    dark: bool,
    /// The catalog new jobs start on (`app.options`).
    catalog: Option<String>,
    /// The CE-marking details (`ce.setup`).
    ce: CeSetup,
    /// The customer offer's setup (`offer.setup`).
    offer: OfferSetup,
    /// The assistant's endpoint, model and key (its settings window).
    assistant: AssistantConfig,
}

impl Seen {
    fn of(app: &FrameApp) -> Seen {
        Seen {
            lang: framecraft_i18n::current(),
            dark: app.tokens.dark,
            catalog: app.session.options.catalog.clone(),
            ce: app.session.ce.clone(),
            offer: app.session.offer.clone(),
            assistant: app.assistant.config.clone(),
        }
    }
}

impl Prefs {
    fn note(&mut self, now: Seen) {
        if self.seen == now {
            return;
        }
        if self.seen.lang != now.lang {
            self.settings.language = Some(now.lang.code().to_string());
        }
        if self.seen.dark != now.dark {
            self.settings.theme = Some(if now.dark { "dark" } else { "light" }.to_string());
        }
        if self.seen.catalog != now.catalog {
            self.settings.catalog = now.catalog.clone();
        }
        if self.seen.ce != now.ce {
            self.settings.ce = Some(now.ce.clone()).filter(|c| *c != CeSetup::default());
        }
        if self.seen.offer != now.offer {
            self.settings.offer = Some(now.offer.clone()).filter(|o| *o != OfferSetup::default());
        }
        if self.seen.assistant != now.assistant {
            self.settings.assistant = settings::AssistantSettings::of(&now.assistant);
        }
        self.seen = now;
        if let Some(dir) = &self.dir
            && let Err(e) = self.settings.save(dir)
        {
            log::warn!("settings not saved: {e}");
        }
    }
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
        self.prefs.note(Seen::of(&self.app));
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

/// `session` (with its library and options already set, so a new job starts on the default
/// catalog) with `files` open, or a new job when there are none; the message for the window when
/// one won't open (it may have been double-clicked, with no console to read).
fn session(mut session: Session, files: &[String]) -> (Session, Option<String>) {
    let mut failed = None;
    for f in files {
        if let Err(e) = session.execute("file.open", &json!({"path": f})) {
            log::error!("{f}: {e}");
            let name = std::path::Path::new(f).file_name().map_or_else(|| f.into(), |n| n.to_string_lossy());
            failed = Some(format!("{name}: {}", framecraft_ui_egui::errors::shown(&e)));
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
    let lang_env = std::env::var("FRAMECRAFT_LANG").ok().filter(|v| !v.trim().is_empty());
    if let Some(code) = args.lang.as_deref().or(lang_env.as_deref())
        && Lang::from_code(code).is_none()
    {
        let known = Lang::ALL.map(Lang::code).join(", ");
        eprintln!("FrameCraft: unknown language {code:?} (known: {known})\n{USAGE}");
        std::process::exit(2);
    }
    let dir = settings::config_dir();
    let saved = dir.as_deref().map(settings::Settings::load).unwrap_or_default();
    let system = sys_locale::get_locale();
    let lang = settings::start_language(args.lang.as_deref(), lang_env.as_deref(), saved.language.as_deref(), system.as_deref());
    framecraft_i18n::set(lang);
    let port = args.control.or_else(|| std::env::var("FRAMECRAFT_CONTROL_PORT").ok().and_then(|p| p.parse().ok()));
    let mut base = Session::empty();
    // The catalog library: FRAMECRAFT_LIBRARY, else the user's data folder.
    let library = std::env::var_os("FRAMECRAFT_LIBRARY")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(framecraft_engine::library::default_dir);
    if let Some(dir) = library {
        match framecraft_engine::library::Library::open(&dir) {
            Ok(lib) => {
                log::info!("catalog library {}: {} catalogs", dir.display(), lib.entries().len());
                base.library = Some(lib);
            }
            Err(e) => log::warn!("catalog library {} not opened: {e}", dir.display()),
        }
    }
    base.options.catalog = saved.catalog.clone();
    let (session, failed) = session(base, &args.files);
    let mut app = FrameApp::new(session);
    app.dialogs = Box::new(NativeDialogs);
    // Read before an update moves the running file aside (Linux then reports the old name).
    let exe = std::env::current_exe().ok();
    let restart = Arc::new(AtomicBool::new(false));
    let source_env = std::env::var(updater::SOURCE_VAR).ok();
    let source = updater::source(source_env.as_deref(), saved.update_source.as_deref());
    if let Err(e) = &source {
        log::warn!("updates: {e}");
    }
    app.updater = Arc::new(updater::DesktopUpdater::new(source, exe.clone(), Arc::clone(&restart)));
    app.assistant.config = saved.assistant.as_ref().map(settings::AssistantSettings::config).unwrap_or_default();
    app.assistant.env_key = std::env::var(framecraft_assistant::KEY_VAR).ok().filter(|k| !k.trim().is_empty());
    app.assistant.transport = Arc::new(framecraft_assistant::Curl::new());
    app.automation_roots = roots;
    app.ui.error = failed;
    if saved.theme.as_deref() == Some("dark") {
        app.tokens = theme::Tokens::dark();
    }
    app.session.ce = saved.ce.clone().unwrap_or_default();
    app.session.offer = saved.offer.clone().unwrap_or_default();
    let prefs = Prefs { dir, seen: Seen::of(&app), settings: saved };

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
            Ok(Box::new(App { app, queue, ctx_slot, prefs }))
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
                .set_description(format!("{}\n\n{e}", tr("FrameCraft could not open its window.")))
                .show();
        }
    }
    if result.is_ok()
        && restart.load(Ordering::Relaxed)
        && let Some(exe) = &exe
    {
        updater::relaunch(exe, &args);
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
    use super::{AssistantConfig, CeSetup, OfferSetup, Prefs, Seen, Session, roots, session, settings::Settings, viewport};
    use framecraft_i18n::Lang;

    /// The window uses the system clipboard. Without eframe's `clipboard` feature, Ctrl+V takes
    /// only text copied inside FrameCraft: an API key copied from a browser could not be pasted.
    #[test]
    fn the_window_is_built_with_the_system_clipboard() {
        let manifest = include_str!("../Cargo.toml");
        let eframe = manifest.lines().find(|l| l.starts_with("eframe ")).unwrap_or_default();
        assert!(eframe.contains("\"clipboard\""), "eframe without the system clipboard: {eframe}");
    }

    #[test]
    fn what_the_app_started_with_is_not_saved_but_a_change_is() {
        let dir = std::env::temp_dir().join(format!("framecraft-prefs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let it = Seen { lang: Lang::It, ..Seen::default() };
        let mut p = Prefs { dir: Some(dir.clone()), settings: Settings::default(), seen: it.clone() };
        p.note(it);
        assert!(!dir.join("settings.toml").exists(), "nothing changed");
        p.note(Seen { lang: Lang::En, ..Seen::default() });
        assert_eq!(Settings::load(&dir), Settings { language: Some("en".into()), ..Settings::default() });
        p.note(Seen { lang: Lang::En, dark: true, ..Seen::default() });
        assert_eq!(Settings::load(&dir), Settings { language: Some("en".into()), theme: Some("dark".into()), ..Settings::default() });
        let ce = CeSetup { manufacturer: "Serramenti Rossi".into(), next_dop: 7, ..CeSetup::default() };
        let offer = OfferSetup { theme: "orange".into(), letter_text: "Dear customer,\n\nhere is our offer.".into(), ..OfferSetup::default() };
        let assistant = AssistantConfig { key: "sk-or-v1-test".into(), ..AssistantConfig::default() };
        p.note(Seen { lang: Lang::En, dark: true, catalog: Some("mine".into()), ce: ce.clone(), offer: offer.clone(), assistant: assistant.clone() });
        let s = Settings::load(&dir);
        assert_eq!((s.catalog.as_deref(), s.ce, s.offer), (Some("mine"), Some(ce), Some(offer)));
        assert_eq!(s.assistant.unwrap().config(), assistant, "the key is kept; the default endpoint and model are not written");
        let text = std::fs::read_to_string(dir.join("settings.toml")).unwrap();
        assert!(text.contains("[assistant]\nkey = \"sk-or-v1-test\"\n"), "{text}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join("settings.toml")).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "the key is readable by its owner only");
        }
        p.note(Seen { lang: Lang::En, dark: true, ..Seen::default() });
        let s = Settings::load(&dir);
        assert_eq!((s.catalog, s.ce, s.offer, s.assistant), (None, None, None, None), "cleared");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_window_opens_maximised_and_restores_to_a_working_size() {
        let v = viewport();
        assert_eq!(v.maximized, Some(true));
        assert_eq!(v.inner_size, Some(egui::vec2(1440.0, 900.0)));
        assert_eq!(v.min_inner_size, Some(egui::vec2(800.0, 500.0)));
    }

    /// The job the app opens with starts on the catalog chosen in Options, as later new jobs do.
    #[test]
    fn the_first_job_starts_on_the_default_catalog() {
        let dir = std::env::temp_dir().join(format!("framecraft-first-job-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = Session::empty();
        s.library = Some(framecraft_engine::library::Library::open(&dir).unwrap());
        s.execute("catalog.duplicate", &serde_json::json!({"new_id": "mine"})).unwrap();
        let mut base = Session::empty();
        base.library = Some(framecraft_engine::library::Library::open(&dir).unwrap());
        base.options.catalog = Some("mine".into());
        let (s, _) = session(base, &[]);
        assert_eq!(s.doc().unwrap().catalog.id, "mine");
        // A default that is gone: the demo, as before.
        let mut base = Session::empty();
        base.options.catalog = Some("gone".into());
        let (s, _) = session(base, &[]);
        assert_eq!(s.doc().unwrap().catalog.id, "demo");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_files_starts_a_new_job() {
        let (s, failed) = session(Session::empty(), &[]);
        assert_eq!(s.docs.len(), 1);
        assert!(failed.is_none());
    }

    #[test]
    fn a_job_that_will_not_open_is_said_and_a_new_one_starts() {
        let (s, failed) = session(Session::empty(), &["no/such/dir/missing.framecraft".to_string()]);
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
