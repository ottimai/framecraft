//! The engine's state: the open jobs with their history and selection, the loaded catalogs, the UI
//! requests commands made and the journal of what ran.

mod exec;
mod undo;

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use framecraft_catalog::Catalog;
use framecraft_doc::{CellPath, Job, Position};
use serde::Serialize;
use serde_json::{Value, json};

use crate::library::Library;
use crate::{EngineError, Result};

/// Undo steps kept per job; the oldest go first.
pub const UNDO_LIMIT: usize = 200;
/// Jobs open at once.
pub const MAX_DOCS: usize = 64;
/// Catalogs loaded at once.
pub const MAX_CATALOGS: usize = 64;
/// Commands the journal keeps; past this the oldest thousand go.
const MAX_JOURNAL: usize = 5000;

/// An open job and the catalog its codes refer to.
#[derive(Debug, Clone)]
pub struct Doc {
    pub job: Job,
    pub catalog: Arc<Catalog>,
}

impl PartialEq for Doc {
    fn eq(&self, other: &Self) -> bool {
        self.job == other.job && (Arc::ptr_eq(&self.catalog, &other.catalog) || *self.catalog == *other.catalog)
    }
}

/// What the user works on: a position and, in its style, a cell (a light or a split).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Selection {
    pub position: Option<u64>,
    #[serde(serialize_with = "path_string")]
    pub cell: CellPath,
}

fn path_string<S: serde::Serializer>(p: &CellPath, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.serialize_str(&p.to_string())
}

/// One undo or redo step: the job as it was, and what was selected.
#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub label: String,
    pub doc: Arc<Doc>,
    pub selection: Selection,
}

#[derive(Debug, Clone, Default)]
pub struct History {
    pub undo: Vec<HistoryEntry>,
    pub redo: Vec<HistoryEntry>,
    pub limit: usize,
    /// Inside a group: the undo depth after the group's own step, which later edits of the group
    /// add to instead of pushing steps of their own.
    pub(crate) group_step: Option<usize>,
}

/// An open job.
#[derive(Debug, Clone)]
pub struct DocState {
    /// Stable while the job is open; never reused in a session.
    pub uid: u64,
    pub doc: Arc<Doc>,
    /// The file it was opened from or last saved to.
    pub path: Option<PathBuf>,
    pub selection: Selection,
    pub history: History,
    /// The job as it is on disk (as created, for a new one).
    pub saved: Arc<Doc>,
    /// Goes up whenever the job or its selection may have changed, so a UI knows to redraw.
    pub revision: u64,
    /// What opening the file found and worked around.
    pub issues: Vec<String>,
}

impl DocState {
    pub fn new(uid: u64, doc: Doc, path: Option<PathBuf>) -> Self {
        let doc = Arc::new(doc);
        let selection = Selection { position: doc.job.positions.front().map(|p| p.id), cell: CellPath::root() };
        DocState {
            uid,
            saved: doc.clone(),
            doc,
            path,
            selection,
            history: History { limit: UNDO_LIMIT, ..Default::default() },
            revision: 0,
            issues: Vec::new(),
        }
    }

    /// Whether the job differs from the file.
    pub fn dirty(&self) -> bool {
        !Arc::ptr_eq(&self.doc, &self.saved) && *self.doc != *self.saved
    }

    pub fn doc_mut(&mut self) -> &mut Doc {
        Arc::make_mut(&mut self.doc)
    }

    /// The file name without its folder, else the job code.
    pub fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.doc.job.code.clone())
    }

    /// Keep the selection pointing at something that exists: a deleted position is deselected,
    /// and a cell path that no longer resolves falls back to its nearest existing parent.
    pub fn clean_selection(&mut self) {
        let Some(id) = self.selection.position else {
            self.selection.cell = CellPath::root();
            return;
        };
        let Ok(p) = self.doc.job.position(id) else {
            self.selection = Selection::default();
            return;
        };
        while !self.selection.cell.is_root() && p.style.cell(&self.selection.cell).is_err() {
            self.selection.cell.0.pop();
        }
    }

    /// Push an undo step: the job was `before`, with `selection`.
    pub fn push_undo(&mut self, label: &str, before: Arc<Doc>, selection: Selection) {
        self.history.undo.push(HistoryEntry { label: label.to_string(), doc: before, selection });
        while self.history.undo.len() > self.history.limit.max(1) {
            self.history.undo.remove(0);
            // The group's step moved down with the others.
            self.history.group_step = self.history.group_step.and_then(|s| s.checked_sub(1));
        }
        self.history.redo.clear();
    }
}

/// A path for JSON: as text (`json!` of a `Path` that isn't Unicode would panic), `null` for none.
pub(crate) fn path_text(p: Option<&std::path::Path>) -> Option<String> {
    p.map(|p| p.display().to_string())
}

/// A dialog or panel a command asks the UI to show. Programmatic callers drop these.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UiRequest {
    pub kind: String,
    pub data: Value,
}

/// Everything the engine knows: the open jobs and the catalogs.
#[derive(Debug, Clone)]
pub struct Session {
    pub docs: Vec<DocState>,
    /// The index in `docs` of the job in front.
    pub active: usize,
    /// The loaded catalogs; the bundled demo catalog is the first.
    pub catalogs: Vec<Arc<Catalog>>,
    pub ui_requests: Vec<UiRequest>,
    /// Every command that succeeded, with its params.
    pub journal: Vec<(String, Value)>,
    /// The last undoable command, for `edit.repeat`.
    pub last_command: Option<(String, Value)>,
    next_uid: u64,
    pub(crate) group_depth: usize,
    /// Jobs closed inside a group, which a failed group opens again.
    pub(crate) closed_in_group: Vec<DocState>,
    /// The catalogs as they were before each catalog edit, for `catalog.undo`.
    pub catalog_history: crate::cmd::database::CatalogHistory,
    /// The company's CE marking details (`ce.setup`); the desktop app saves them.
    pub ce: crate::cmd::database::CeSetup,
    /// How the customer offer looks (`offer.setup`); the desktop app saves it.
    pub offer: crate::cmd::offer::OfferSetup,
    /// The application options (`app.options`); the desktop app saves them.
    pub options: crate::cmd::app::AppOptions,
    /// The 3D view and its camera (`view.3d`), for this session only.
    pub view3d: crate::cmd::view::View3d,
    /// The catalogs kept between sessions, when the surface set one up (see [`Library`]).
    pub library: Option<Library>,
    /// Catalogs read from the library while commands ran, which are loads, not edits.
    pub(crate) fresh: Vec<Arc<Catalog>>,
    /// How deep `execute` calls are nested (a batch runs commands inside a command).
    pub(crate) exec_depth: usize,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

/// The bundled demo catalog, parsed once. A broken copy (a bad build) gives an empty catalog of
/// the same id, so the app still starts and says what is missing when a position is calculated.
pub fn demo_catalog() -> Arc<Catalog> {
    static DEMO: OnceLock<Arc<Catalog>> = OnceLock::new();
    DEMO.get_or_init(|| match framecraft_catalog::demo70() {
        Ok(c) => Arc::new(c),
        Err(e) => {
            log::error!("the bundled demo catalog does not load: {e}");
            Arc::new(Catalog { id: "demo".into(), name: "FrameCraft demo catalog (failed to load)".into(), ..Catalog::default() })
        }
    })
    .clone()
}

impl Session {
    /// A session with the demo catalog and one new, empty job on it.
    pub fn new() -> Self {
        let mut s = Self::empty();
        let catalog = demo_catalog();
        let job = Job::new(s.next_job_code(), catalog.id.clone());
        // The first job always fits.
        let _ = s.add_doc(Doc { job, catalog }, None);
        s
    }

    /// A session with the demo catalog and no job open.
    pub fn empty() -> Self {
        Session {
            docs: Vec::new(),
            active: 0,
            catalogs: vec![demo_catalog()],
            ui_requests: Vec::new(),
            journal: Vec::new(),
            last_command: None,
            next_uid: 1,
            group_depth: 0,
            closed_in_group: Vec::new(),
            catalog_history: Default::default(),
            ce: Default::default(),
            offer: Default::default(),
            options: Default::default(),
            view3d: Default::default(),
            library: None,
            fresh: Vec::new(),
            exec_depth: 0,
        }
    }

    pub fn ds(&self) -> Result<&DocState> {
        self.docs.get(self.active).ok_or(EngineError::NoDocument)
    }

    pub fn ds_mut(&mut self) -> Result<&mut DocState> {
        self.docs.get_mut(self.active).ok_or(EngineError::NoDocument)
    }

    pub fn doc(&self) -> Result<&Doc> {
        Ok(self.ds()?.doc.as_ref())
    }

    pub fn doc_mut(&mut self) -> Result<&mut Doc> {
        Ok(self.ds_mut()?.doc_mut())
    }

    pub fn job(&self) -> Result<&Job> {
        Ok(&self.doc()?.job)
    }

    pub fn job_mut(&mut self) -> Result<&mut Job> {
        Ok(&mut self.doc_mut()?.job)
    }

    pub fn selection(&self) -> Selection {
        self.ds().map(|d| d.selection.clone()).unwrap_or_default()
    }

    pub fn set_selection(&mut self, selection: Selection) {
        if let Ok(ds) = self.ds_mut() {
            ds.selection = selection;
            ds.clean_selection();
            ds.revision += 1;
        }
    }

    /// The position `id`, else the selected one, of the active job.
    pub fn position_or_selected(&self, cmd: &str, id: Option<u64>) -> Result<&Position> {
        let ds = self.ds()?;
        let id = id.or(ds.selection.position).ok_or_else(|| EngineError::Disabled(cmd.into(), "no position is selected".into()))?;
        Ok(ds.doc.job.position(id)?)
    }

    /// The catalog with `id`: a loaded one, else the library's, which is loaded now.
    pub fn catalog(&mut self, id: &str) -> Result<Arc<Catalog>> {
        if let Some(c) = self.catalogs.iter().find(|c| c.id == id) {
            return Ok(c.clone());
        }
        let Some(lib) = self.library.as_mut().filter(|l| l.entry(id).is_some()) else {
            let ids: Vec<&str> = self.catalogs.iter().map(|c| c.id.as_str()).collect();
            let more = self.library.as_ref().map_or(String::new(), |l| format!(", and {} in the library", l.entries().len()));
            return Err(EngineError::Other(format!("no catalog `{id}` (loaded: {}{more})", ids.join(", "))));
        };
        if self.catalogs.len() >= MAX_CATALOGS {
            return Err(EngineError::Other(format!("at most {MAX_CATALOGS} catalogs can be loaded at once")));
        }
        let c = lib.load(id)?;
        self.catalogs.push(c.clone());
        // Loading is not an edit: an undo keeps it loaded.
        for list in self.catalog_history.undo.iter_mut().chain(self.catalog_history.redo.iter_mut()) {
            if !list.iter().any(|x| x.id == c.id) {
                list.push(c.clone());
            }
        }
        self.fresh.push(c.clone());
        Ok(c)
    }

    /// The catalogs to choose from, as (id, "id — name"): the loaded ones, then the library's.
    pub fn catalog_choices(&self) -> Vec<(String, String)> {
        let mut v: Vec<(String, String)> = self.catalogs.iter().map(|c| (c.id.clone(), format!("{} — {}", c.id, c.name))).collect();
        if let Some(lib) = &self.library {
            for e in lib.entries() {
                if !v.iter().any(|(id, _)| *id == e.id) {
                    v.push((e.id.clone(), format!("{} — {}", e.id, e.name)));
                }
            }
        }
        v
    }

    /// Writes the library's catalogs that differ from their file (edited, or an edit undone) back
    /// to it. Catalogs not in the library (the demo, a job's own copy) are left alone: importing
    /// and duplicating are what put one there. A failed write is logged, not retried.
    pub(crate) fn sync_library(&mut self) {
        let Some(lib) = self.library.as_mut() else { return };
        for c in &self.catalogs {
            if lib.entry(&c.id).is_none() || lib.is_synced(c) {
                continue;
            }
            if let Err(e) = lib.save(c, None) {
                log::warn!("catalog `{}` was not saved to the library: {e}", c.id);
                lib.mark_synced(c);
            }
        }
    }

    /// Open `doc` in front and return its uid.
    pub fn add_doc(&mut self, doc: Doc, path: Option<PathBuf>) -> Result<u64> {
        if self.docs.len() >= MAX_DOCS {
            return Err(EngineError::Other(format!("at most {MAX_DOCS} jobs can be open at once: close one first")));
        }
        let uid = self.next_uid;
        self.next_uid += 1;
        self.docs.push(DocState::new(uid, doc, path));
        self.active = self.docs.len() - 1;
        Ok(uid)
    }

    /// The code a new job gets: `J0001`, `J0002`… the first no open job uses.
    pub fn next_job_code(&self) -> String {
        (self.next_uid..)
            .take(MAX_DOCS + 1)
            .map(|n| format!("J{n:04}"))
            .find(|c| !self.docs.iter().any(|d| &d.doc.job.code == c))
            .unwrap_or_else(|| format!("J{:04}", self.next_uid))
    }

    /// The active job's cell `path` in position `id`, or the selected cell when no path is given.
    pub fn cell_or_selected(&self, cmd: &str, id: u64, path: Option<&str>) -> Result<CellPath> {
        let ds = self.ds()?;
        let path = match path {
            Some(p) => CellPath::parse(p).map_err(|e| crate::bad(cmd, format!("`cell`: {e}")))?,
            None if ds.selection.position == Some(id) => ds.selection.cell.clone(),
            None => CellPath::root(),
        };
        let p = ds.doc.job.position(id)?;
        p.style.cell(&path)?;
        Ok(path)
    }

    /// A summary for status displays.
    pub fn status(&self) -> Value {
        let (undo, redo) = self.undo_depth();
        match self.ds() {
            Ok(ds) => json!({
                "uid": ds.uid,
                "job": ds.doc.job.code,
                "name": ds.name(),
                "path": path_text(ds.path.as_deref()),
                "dirty": ds.dirty(),
                "catalog": ds.doc.catalog.id,
                "positions": ds.doc.job.positions.len(),
                "selection": ds.selection,
                "undo": undo,
                "redo": redo,
                "jobs": self.docs.len(),
            }),
            Err(_) => json!({"jobs": 0}),
        }
    }

    pub(crate) fn push_journal(&mut self, id: &str, params: &Value) {
        self.journal.push((id.to_string(), params.clone()));
        if self.journal.len() > MAX_JOURNAL {
            self.journal.drain(..1000);
        }
    }
}
