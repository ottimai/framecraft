//! FrameCraft's egui frontend: the ribbon, the jobs and items tree, the style designer canvas,
//! the properties panel, the bill-of-materials tables, the assistant panel and the localhost
//! control channel.
//!
//! The UI is thin: panels read engine state and act through the same command ids the CLI and the
//! control channel use. Nothing below this crate depends on egui, so it can be swapped.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod assistant;
pub mod canvas;
pub mod control;
pub mod database;
pub mod errors;
pub mod forms;
pub mod i18n;
pub mod icons;
pub mod properties;
pub mod ribbon;
pub mod shortcuts;
pub mod tables;
pub mod theme;
pub mod tree;
pub mod updates;
pub mod view3d;

use std::collections::VecDeque;
use std::sync::Arc;

use framecraft_engine::file_access::{self, Roots};
use framecraft_engine::{Session, find_command};
use serde_json::{Value, json};

use crate::i18n::{tr, trf};

/// Input batches the control channel may queue ahead of the window.
pub const MAX_INPUT_BATCHES: usize = 1024;

/// Command ids the UI layer implements itself rather than the engine (the parity count adds
/// them).
pub const UI_COMMANDS: &[&str] = &["app.quit"];

/// The system file pickers. The desktop app plugs in native dialogs; tests and the browser use
/// [`NoDialogs`], and a form then takes the path as typed text.
pub trait Dialogs {
    /// A file to read, or `None` when cancelled (or no dialog is available).
    fn open(&mut self, title: &str, extensions: &[&str]) -> Option<String>;
    /// A file to write, suggesting `name`.
    fn save(&mut self, title: &str, extensions: &[&str], name: &str) -> Option<String>;
    /// A folder to read, or `None` when cancelled (or no dialog is available).
    fn folder(&mut self, _title: &str) -> Option<String> {
        None
    }
}

/// No dialogs: every picker answers "cancelled".
pub struct NoDialogs;

impl Dialogs for NoDialogs {
    fn open(&mut self, _title: &str, _extensions: &[&str]) -> Option<String> {
        None
    }

    fn save(&mut self, _title: &str, _extensions: &[&str], _name: &str) -> Option<String> {
        None
    }
}

/// The tables under the drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomTab {
    Cuts,
    Glass,
    Accessories,
    Bars,
    Costs,
}

impl BottomTab {
    pub const ALL: [BottomTab; 5] = [BottomTab::Cuts, BottomTab::Glass, BottomTab::Accessories, BottomTab::Bars, BottomTab::Costs];

    /// The tab's name in `ui.set` and `ui.inspect`.
    pub fn name(self) -> &'static str {
        match self {
            BottomTab::Cuts => "cuts",
            BottomTab::Glass => "glass",
            BottomTab::Accessories => "accessories",
            BottomTab::Bars => "bars",
            BottomTab::Costs => "costs",
        }
    }

    pub fn parse(s: &str) -> Option<BottomTab> {
        BottomTab::ALL.into_iter().find(|t| t.name() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            BottomTab::Cuts => tr("Cutting list"),
            BottomTab::Glass => tr("Glass"),
            BottomTab::Accessories => tr("Accessories"),
            BottomTab::Bars => tr("Bar plan"),
            BottomTab::Costs => tr("Costs"),
        }
    }
}

/// Window state that is not part of a job: which tab and panels show, the status line.
#[derive(Debug, Clone)]
pub struct UiState {
    /// The ribbon tab in front (a top-level menu name such as `Home`).
    pub tab: &'static str,
    pub bottom: BottomTab,
    pub show_tree: bool,
    pub show_properties: bool,
    pub show_tables: bool,
    /// The assistant panel at the window's right edge.
    pub show_assistant: bool,
    /// The last command's outcome, for the status bar.
    pub status: String,
    /// The last command's error, shown in the status bar until the next command.
    pub error: Option<String>,
    /// Where the drawing was laid out in the last frame (window points).
    pub canvas_rect: Option<egui::Rect>,
    /// Where each side panel was laid out in the last frame (window points), by name: `tree`,
    /// `properties`, `tables`, `assistant`. A hidden panel has none.
    pub panel_rects: Vec<(&'static str, egui::Rect)>,
    /// Quitting waits for an answer about unsaved changes.
    pub confirm_quit: bool,
}

impl Default for UiState {
    fn default() -> Self {
        UiState {
            tab: "Home",
            bottom: BottomTab::Cuts,
            show_tree: true,
            show_properties: true,
            show_tables: true,
            show_assistant: true,
            status: String::new(),
            error: None,
            canvas_rect: None,
            panel_rects: Vec::new(),
            confirm_quit: false,
        }
    }
}

/// The application: a session plus the window state around it.
pub struct FrameApp {
    pub session: Session,
    pub tokens: theme::Tokens,
    pub dialogs: Box<dyn Dialogs>,
    /// Started with automation roots, every file the window and the control channel read or write
    /// is confined to them.
    pub automation_roots: Option<Arc<Roots>>,
    pub ui: UiState,
    /// The parameter form in front, if a command is waiting for its parameters.
    pub form: Option<forms::Form>,
    /// The Database window (catalog tables).
    pub database: database::DatabaseWindow,
    /// How this build updates itself (the desktop app's, or [`updates::NoUpdater`]).
    pub updater: Arc<dyn updates::Updater>,
    /// The update window.
    pub updates: updates::UpdateWindow,
    /// The assistant: its settings, the conversation and the request on its way.
    pub assistant: assistant::Assistant,
    canvas: canvas::Cache,
    view3d: view3d::Cache,
    tables: tables::Cache,
    /// Control-channel requests waiting for the next frame.
    pub control_queue: VecDeque<control::ControlRequest>,
    pending: control::Pending,
    /// Events `ui.input`, `ui.key` and `ui.pointer` queued for the coming frames, one batch per
    /// frame (a click is a press in one frame and a release in the next).
    control_input: VecDeque<Vec<egui::Event>>,
    /// Set once the app should close; the window closes on the next frame.
    pub quit: bool,
    /// Frames drawn so far.
    pub frame: u64,
    themed: Option<bool>,
    title: String,
}

impl Default for FrameApp {
    fn default() -> Self {
        Self::new(Session::new())
    }
}

impl FrameApp {
    pub fn new(session: Session) -> Self {
        FrameApp {
            session,
            tokens: theme::Tokens::light(),
            dialogs: Box::new(NoDialogs),
            automation_roots: None,
            ui: UiState::default(),
            form: None,
            database: database::DatabaseWindow::default(),
            updater: Arc::new(updates::NoUpdater),
            updates: updates::UpdateWindow::default(),
            assistant: assistant::Assistant::default(),
            canvas: canvas::Cache::default(),
            view3d: view3d::Cache::default(),
            tables: tables::Cache::default(),
            control_queue: VecDeque::new(),
            pending: control::Pending::default(),
            control_input: VecDeque::new(),
            quit: false,
            frame: 0,
            themed: None,
            title: String::new(),
        }
    }

    /// Run command `id`, or the UI's own `app.quit`, and show the outcome in the status bar.
    pub fn run(&mut self, id: &str, params: Value) -> Result<Value, String> {
        if id == "app.quit" {
            self.request_quit(false);
            return Ok(json!({"quit": self.quit}));
        }
        let queued = self.session.ui_requests.len();
        let result = self.session.execute(id, &params);
        self.session.ui_requests.truncate(queued);
        match result {
            Ok(v) => {
                if id == "app.options" {
                    self.apply_options();
                }
                // After the command and its options are applied: a language switch shows its
                // message whole in the new language ("Language: done", not "Lingua: done").
                let label = find_command(id).map_or(id, |c| tr(c.label));
                self.ui.status = done_message(id, &v, label);
                self.ui.error = None;
                Ok(v)
            }
            Err(e) => {
                // The window shows the error in the interface language; the caller (the control
                // channel, a test) gets it in English, like every engine message.
                self.ui.status.clear();
                self.ui.error = Some(errors::shown(&e));
                Err(e.to_string())
            }
        }
    }

    /// Run an engine command without touching the status bar. Dialog requests a command queues
    /// are dropped: no command opens a window by itself.
    pub fn execute(&mut self, id: &str, params: &Value) -> Result<Value, String> {
        let queued = self.session.ui_requests.len();
        let result = self.session.execute(id, params).map_err(|e| e.to_string());
        self.session.ui_requests.truncate(queued);
        result
    }

    /// A ribbon or menu item: commands that need parameters open their form, others run.
    pub fn invoke(&mut self, id: &str) -> Result<Value, String> {
        if UI_COMMANDS.contains(&id) {
            return self.run(id, json!({}));
        }
        if find_command(id).is_none() {
            return Err(format!("{id}: not implemented yet"));
        }
        if id == "app.checkForUpdates" {
            let updater = Arc::clone(&self.updater);
            self.updates.check(&updater);
            return Ok(json!({"window": "updates", "phase": self.updates.phase.name()}));
        }
        if self.database.open_on(id) {
            return Ok(json!({"window": "database", "table": self.database.table}));
        }
        if let Some(form) = forms::Form::for_command(id, &self.session) {
            self.form = Some(form);
            return Ok(json!({"form": id}));
        }
        self.run(id, json!({}))
    }

    /// Take on the theme `app.options` saved in the session.
    pub fn apply_options(&mut self) {
        match self.session.options.theme.as_deref() {
            Some("dark") if !self.tokens.dark => self.tokens = theme::Tokens::dark(),
            Some("light") if self.tokens.dark => self.tokens = theme::Tokens::light(),
            _ => {}
        }
    }

    /// Whether menu item `id` does anything yet.
    pub fn implemented(id: &str) -> bool {
        UI_COMMANDS.contains(&id) || find_command(id).is_some()
    }

    /// Quit, unless a job has unsaved changes and `discard` is false: then ask first.
    pub fn request_quit(&mut self, discard: bool) {
        if discard || !self.session.docs.iter().any(|d| d.dirty()) {
            self.quit = true;
        } else {
            self.ui.confirm_quit = true;
        }
    }

    /// The window title: the active job's name, with `*` while it has unsaved changes.
    pub fn title(&self) -> String {
        match self.session.ds() {
            Ok(ds) => format!("{}{} — FrameCraft", ds.name(), if ds.dirty() { " *" } else { "" }),
            Err(_) => "FrameCraft".to_string(),
        }
    }

    /// Phase-safe work for every logic callback: control-channel deadlines and screenshots that
    /// have arrived. Never reads UI input.
    pub fn logic(&mut self, ctx: &egui::Context) {
        guard(self, ctx, |app| control::background(app, ctx));
    }

    /// Draw one frame into `ui` (the window's root) and answer control requests.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        guard(self, &ctx, |app| app.frame_ui(ui));
    }

    fn frame_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.frame += 1;
        if self.themed != Some(self.tokens.dark) {
            self.tokens.apply(&ctx);
            self.themed = Some(self.tokens.dark);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quit {
            self.request_quit(false);
            if !self.quit {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }
        shortcuts::handle(self, &ctx);
        assistant::poll(self, &ctx);
        ribbon::show(self, ui);
        egui::Panel::bottom("status").exact_size(24.0).show(ui, |ui| self.status_bar(ui));
        let mut rects = Vec::new();
        if self.ui.show_tree {
            let r = egui::Panel::left("tree").resizable(true).default_size(220.0).min_size(140.0).show(ui, |ui| tree::show(self, ui));
            rects.push(("tree", r.response.rect));
        }
        // Laid out before the properties, so it takes the window's right edge.
        if self.ui.show_assistant {
            let r = egui::Panel::right("assistant").resizable(true).default_size(340.0).min_size(240.0).show(ui, |ui| assistant::show(self, ui));
            rects.push(("assistant", r.response.rect));
        }
        if self.ui.show_properties {
            let r = egui::Panel::right("properties").resizable(true).default_size(280.0).min_size(200.0).show(ui, |ui| properties::show(self, ui));
            rects.push(("properties", r.response.rect));
        }
        if self.ui.show_tables {
            let r = egui::Panel::bottom("tables").resizable(true).default_size(230.0).min_size(80.0).show(ui, |ui| tables::show(self, ui));
            rects.push(("tables", r.response.rect));
        }
        self.ui.panel_rects = rects;
        egui::CentralPanel::default().show(ui, |ui| canvas::show(self, ui));
        database::show(self, &ctx);
        forms::show(self, &ctx);
        updates::show(self, &ctx);
        assistant::settings_window(self, &ctx);
        self.quit_dialog(&ctx);
        control::drain(self, &ctx);
        if self.quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let title = self.title();
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            match &self.ui.error {
                Some(e) => {
                    ui.colored_label(self.tokens.error, e.as_str());
                }
                None => {
                    ui.label(egui::RichText::new(self.ui.status.as_str()).color(self.tokens.muted));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Ok(ds) = self.session.ds() {
                    let job = &ds.doc.job;
                    ui.label(
                        egui::RichText::new(format!("{}  ·  {}", ds.doc.catalog.name, forms::choice_label(job.status.name(), "")))
                            .color(self.tokens.muted),
                    );
                }
            });
        });
    }

    fn quit_dialog(&mut self, ctx: &egui::Context) {
        if !self.ui.confirm_quit {
            return;
        }
        let mut open = true;
        egui::Window::new(tr("Unsaved changes"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(tr("Some jobs have changes that are not saved. Quit anyway?"));
                ui.horizontal(|ui| {
                    if ui.button(tr("Quit without saving")).clicked() {
                        self.quit = true;
                        self.ui.confirm_quit = false;
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        self.ui.confirm_quit = false;
                    }
                });
            });
        if !open {
            self.ui.confirm_quit = false;
        }
        if !self.ui.confirm_quit && !self.quit {
            // A Restart now that met unsaved changes and was cancelled: no restart later.
            self.updater.relaunch(false);
        }
    }

    /// Events from the control channel for the frame about to start (the shell's raw input hook
    /// adds them to the window's own): the oldest batch.
    pub fn take_input(&mut self) -> Vec<egui::Event> {
        self.control_input.pop_front().unwrap_or_default()
    }

    /// Queue event batches for the coming frames, one per frame. The queue is capped: past
    /// [`MAX_INPUT_BATCHES`] the oldest are dropped.
    pub fn push_input(&mut self, batches: Vec<Vec<egui::Event>>) {
        self.control_input.extend(batches);
        while self.control_input.len() > MAX_INPUT_BATCHES {
            self.control_input.pop_front();
        }
    }

    /// Whether control-channel input waits for a frame.
    pub fn has_input(&self) -> bool {
        !self.control_input.is_empty()
    }
}

/// Last-resort guard around a frame: a panic becomes an error in the status bar, not a lost job.
/// Started with automation roots, everything the frame does is confined to them.
pub fn guard(app: &mut FrameApp, ctx: &egui::Context, f: impl FnOnce(&mut FrameApp)) {
    let roots = app.automation_roots.clone();
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| file_access::confined(roots.as_ref(), || f(&mut *app))));
    if let Err(e) = res {
        let msg = e.downcast_ref::<&str>().map(ToString::to_string).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_else(|| "panic".into());
        log::error!("UI panic: {msg}");
        app.ui.error = Some(format!("{} {msg}", tr("Internal error (please report):")));
        ctx.request_repaint();
    }
}

/// Run one test frame and drop its texture uploads: there is no renderer to take them, and the
/// egui fork asserts that none are dropped unapplied.
#[cfg(test)]
pub(crate) fn frame(ctx: &egui::Context, input: egui::RawInput, run_ui: impl FnMut(&mut egui::Ui)) {
    let mut out = ctx.run_ui(input, run_ui);
    out.textures_delta.clear();
}

/// The status bar's line after command `id` (shown as `label`) returned `v`: what a DXF import
/// read and where it went, else that the command is done.
fn done_message(id: &str, v: &Value, label: &str) -> String {
    match id {
        "catalog.importDxf" => import_message(v, label),
        "catalog.list" => catalogs_message(v, label),
        _ => trf("{command}: done", &[("command", &label)]),
    }
}

/// The catalog list in one line: how many, and the one the active job uses.
fn catalogs_message(v: &Value, label: &str) -> String {
    let rows = v.as_array().map_or(&[][..], Vec::as_slice);
    let count = rows.len();
    let active = rows.iter().find(|r| r.get("active").and_then(Value::as_bool) == Some(true));
    match active.and_then(|r| r.get("name")).and_then(Value::as_str) {
        Some(name) => trf("{command}: {count}; the job uses {catalog}", &[("command", &label), ("count", &count), ("catalog", &name)]),
        None => trf("{command}: {count}", &[("command", &label), ("count", &count)]),
    }
}

/// What a DXF import read, in one line.
fn import_message(v: &Value, label: &str) -> String {
    let count = |key: &str| v.get(key).and_then(Value::as_array).map_or(0, Vec::len);
    let text = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let (profiles, skipped, series, catalog) = (count("imported") + count("replaced"), count("skipped"), text("series"), text("catalog"));
    let args: [(&str, &dyn std::fmt::Display); 5] =
        [("command", &label), ("profiles", &profiles), ("series", &series), ("skipped", &skipped), ("catalog", &catalog)];
    if v.get("in_job").and_then(Value::as_bool) == Some(false) {
        trf(
            "{command}: series {series} of catalog {catalog}, profiles read: {profiles}; draw with them after Use in the active job in the Database window",
            &args,
        )
    } else if skipped > 0 {
        trf("{command}: series {series}, profiles read: {profiles}, drawings left out: {skipped}", &args)
    } else {
        trf("{command}: series {series}, profiles read: {profiles}", &args)
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "locales_tests.rs"]
mod locales_tests;
