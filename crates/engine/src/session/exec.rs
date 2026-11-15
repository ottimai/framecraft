//! Running one command: dispatch, the panic guard, rollback on failure, the undo step on success.

use std::sync::Arc;

use serde_json::Value;

use super::{Doc, Selection, Session};
use crate::cmd::CommandSpec;
use crate::{EngineError, Result, find_command, guard};

/// The active job as a command found it: its content, selection and uid.
type Before = Option<(Arc<Doc>, Selection, u64)>;

impl Session {
    /// Run a command by id. An edit becomes one undo step; a failure or a panic leaves the jobs
    /// and catalogs as they were.
    pub fn execute(&mut self, id: &str, params: &Value) -> Result<Value> {
        let spec = find_command(id).ok_or_else(|| EngineError::UnknownCommand(id.to_string()))?;
        crate::cmd::refuse_unknown_params(id, params)?;
        let before: Before = self.ds().ok().map(|d| (d.doc.clone(), d.selection.clone(), d.uid));
        let mut catalogs = self.catalogs.clone();
        let (active, next_uid, ui_requests) = (self.active, self.next_uid, self.ui_requests.len());
        let fresh_from = self.fresh.len();
        self.exec_depth += 1;
        let result = guard::run(id, || (spec.run)(self, params));
        self.exec_depth = self.exec_depth.saturating_sub(1);
        // Catalogs read from the library count as there before: loading one is no edit.
        for c in self.fresh.get(fresh_from..).unwrap_or_default() {
            if !catalogs.iter().any(|x| x.id == c.id) {
                catalogs.push(c.clone());
            }
        }
        match &result {
            Ok(_) => {
                self.after_command(spec, before);
                // A command that changed the catalogs (an import, a record edit) is a catalog
                // undo step, unless it was a catalog undo or redo itself.
                if !matches!(id, "catalog.undo" | "catalog.redo") && !crate::cmd::database::same_catalogs(&catalogs, &self.catalogs) {
                    self.catalog_history.push(catalogs);
                }
                if spec.history && id != "edit.repeat" {
                    self.last_command = Some((id.to_string(), params.clone()));
                }
                self.push_journal(id, params);
            }
            Err(_) => {
                // Roll back a partial edit, the jobs it opened and the catalogs it loaded.
                if let Some((doc, selection, uid)) = before
                    && let Some(ds) = self.docs.iter_mut().find(|d| d.uid == uid)
                {
                    ds.doc = doc;
                    ds.selection = selection;
                    ds.revision += 1;
                }
                self.docs.retain(|d| d.uid < next_uid);
                self.next_uid = self.next_uid.max(next_uid);
                self.active = active.min(self.docs.len().saturating_sub(1));
                self.catalogs = catalogs;
                self.ui_requests.truncate(ui_requests);
            }
        }
        if self.exec_depth == 0 {
            self.fresh.clear();
            if result.is_ok() {
                self.sync_library();
            }
        }
        result
    }

    /// Bookkeeping after a successful command: the undo step and the revision.
    fn after_command(&mut self, spec: &CommandSpec, before: Before) {
        let Some((bdoc, bsel, uid)) = before else {
            if let Ok(ds) = self.ds_mut() {
                ds.revision += 1;
            }
            return;
        };
        let Some(ds) = self.docs.iter_mut().find(|d| d.uid == uid) else { return };
        let mut edit = !Arc::ptr_eq(&ds.doc, &bdoc);
        // Setting a field to the value it has is no step (and keeps the job clean).
        if edit && *ds.doc == *bdoc {
            ds.doc = bdoc.clone();
            edit = false;
        }
        ds.clean_selection();
        ds.revision += 1;
        if edit {
            self.record(uid, spec.history.then_some(spec.label), bdoc, bsel);
        }
        if let Ok(ds) = self.ds_mut()
            && ds.uid != uid
        {
            ds.revision += 1;
        }
    }

    /// Record an edit of job `uid` (it was `before`, with `selection`) as one undo step called
    /// `label` (`None`: not undoable).
    pub(crate) fn record(&mut self, uid: u64, label: Option<&str>, before: Arc<Doc>, selection: Selection) {
        let grouped = self.group_depth > 0;
        if let (Some(label), Some(ds)) = (label, self.docs.iter_mut().find(|d| d.uid == uid)) {
            // A group becomes one step at its end: its edits add to the step it already pushed,
            // so a long batch keeps one snapshot, not one per edit.
            if grouped && ds.history.group_step == Some(ds.history.undo.len()) {
                ds.history.redo.clear();
                return;
            }
            ds.push_undo(label, before, selection);
            if grouped {
                ds.history.group_step = Some(ds.history.undo.len());
            }
        }
    }
}
