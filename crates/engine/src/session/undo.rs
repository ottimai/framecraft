//! Undo and redo, UI requests, and groups: several commands as one undo step (`command.batch`).

use std::sync::Arc;

use framecraft_catalog::Catalog;
use serde_json::{Value, json};

use super::{Doc, DocState, HistoryEntry, Selection, Session, UiRequest};
use crate::batch::{BatchScope, BatchStep};
use crate::{EngineError, Result};

struct GroupDocCheckpoint {
    uid: u64,
    doc: Arc<Doc>,
    selection: Selection,
    undo_len: usize,
    /// An undo inside pops undo steps; a failed group has to bring them back.
    undo: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    limit: usize,
    group_step: Option<usize>,
}

struct GroupCheckpoint {
    docs: Vec<GroupDocCheckpoint>,
    active: usize,
    catalogs: Vec<Arc<Catalog>>,
    journal_len: usize,
    ui_requests: usize,
    last_command: Option<(String, Value)>,
}

impl Session {
    /// How many undo and redo steps the active job has.
    pub fn undo_depth(&self) -> (usize, usize) {
        self.ds().map(|ds| (ds.history.undo.len(), ds.history.redo.len())).unwrap_or((0, 0))
    }

    /// The labels of the active job's last `n` undo steps, the next one first.
    pub fn undo_labels(&self, n: usize) -> Vec<String> {
        self.ds().map(|ds| ds.history.undo.iter().rev().take(n).map(|h| h.label.clone()).collect()).unwrap_or_default()
    }

    pub fn undo(&mut self) -> Result<bool> {
        let ds = self.ds_mut()?;
        let Some(e) = ds.history.undo.pop() else { return Ok(false) };
        let redo = HistoryEntry { label: e.label.clone(), doc: ds.doc.clone(), selection: ds.selection.clone() };
        ds.history.redo.push(redo);
        ds.doc = e.doc;
        ds.selection = e.selection;
        ds.clean_selection();
        ds.revision += 1;
        Ok(true)
    }

    pub fn redo(&mut self) -> Result<bool> {
        let ds = self.ds_mut()?;
        let Some(e) = ds.history.redo.pop() else { return Ok(false) };
        let undo = HistoryEntry { label: e.label.clone(), doc: ds.doc.clone(), selection: ds.selection.clone() };
        ds.history.undo.push(undo);
        ds.doc = e.doc;
        ds.selection = e.selection;
        ds.clean_selection();
        ds.revision += 1;
        Ok(true)
    }

    /// Queue a UI request (a dialog, a panel). Programmatic callers drop these.
    pub fn request_ui(&mut self, kind: &str, data: Value) {
        self.ui_requests.push(UiRequest { kind: kind.to_string(), data });
    }

    /// Run several commands as one undo step. A param value `{"$step": n}` is replaced by the `id`
    /// in the result of the earlier step `n`, and `{"$ref": "name"}` by the `id` in the result of
    /// the earlier step whose `as` is `name`; either takes a `field`, a key or slash path (`ids/0`)
    /// into that result. So a step can work on a position an earlier step of the same batch added.
    /// The first failing step stops the batch and every job is left as it was before it.
    pub fn batch(&mut self, label: &str, steps: &[BatchStep]) -> Result<Vec<Value>> {
        let mut scope = BatchScope::new(steps)?;
        self.grouped(label, |s| {
            for step in steps {
                s.batch_step(&mut scope, &step.command, &step.params)?;
            }
            Ok(scope.into_results())
        })
    }

    /// Run every step, rolling back failed steps and returning each outcome, still as one undo step.
    pub(crate) fn batch_continue(&mut self, label: &str, steps: &[BatchStep]) -> Result<Vec<Value>> {
        let mut scope = BatchScope::new(steps)?;
        self.grouped(label, |s| {
            let mut outcomes = Vec::with_capacity(steps.len());
            for (i, step) in steps.iter().enumerate() {
                let outcome = match s.checkpointed(None, |s| s.execute_batch_step(&scope, &step.command, &step.params)) {
                    Ok(v) => {
                        scope.push(v.clone());
                        json!({"step": i, "command": step.command, "ok": true, "result": v})
                    }
                    Err(e) => {
                        scope.push_failed();
                        json!({"step": i, "command": step.command, "ok": false, "error": e.to_string()})
                    }
                };
                outcomes.push(outcome);
            }
            Ok(outcomes)
        })
    }

    /// The next step of a batch: the references in `params` resolve against `scope` (the steps
    /// before it), the command runs and its result joins `scope`. A caller with its own list of
    /// steps (the CLI's script runner) uses this inside its own [`Session::grouped`].
    pub fn batch_step(&mut self, scope: &mut BatchScope, cmd: &str, params: &Value) -> Result<()> {
        let v = self.execute_batch_step(scope, cmd, params)?;
        scope.push(v);
        Ok(())
    }

    fn execute_batch_step(&mut self, scope: &BatchScope, cmd: &str, params: &Value) -> Result<Value> {
        let p = if cmd == "command.batch" { params.clone() } else { scope.resolve(params)? };
        // Say which step failed; a nested batch names its own steps.
        self.execute(cmd, &p).map_err(|e| if cmd == "command.batch" { e } else { e.at_step(scope.next_step()) })
    }

    /// Close the jobs `pred` matches; inside a group they are kept so a failed group can reopen them.
    pub(crate) fn remove_docs(&mut self, mut pred: impl FnMut(&DocState) -> bool) {
        let (gone, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.docs).into_iter().partition(|d| pred(d));
        self.docs = keep;
        if self.group_depth > 0 {
            self.closed_in_group.extend(gone);
        }
        self.active = self.active.min(self.docs.len().saturating_sub(1));
    }

    /// Run `f` as one undo step called `label`: the commands it executes push no steps of their
    /// own, and when it fails or panics every job stays at its group-start state (a panic then
    /// carries on unwinding).
    pub fn grouped<T>(&mut self, label: &str, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.checkpointed(Some(label), f)
    }

    /// Without a label, only roll back failures: leave successful steps' history to the outer group.
    fn checkpointed<T>(&mut self, label: Option<&str>, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let before = self.group_checkpoint(label.is_some());
        // A panic in `f` ends the group like a failure, then goes on to the caller's guard; the
        // stand-in error only drives the rollback and is never returned.
        let (result, panic) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self))) {
            Ok(result) => (result, None),
            Err(payload) => (Err(EngineError::Other("the group panicked".into())), Some(payload)),
        };
        self.group_depth = self.group_depth.saturating_sub(1);
        let at_root = self.group_depth == 0;
        if result.is_err() {
            self.restore_group_checkpoint(before, label.is_none());
        } else {
            let mut changed = Vec::new();
            for saved in &before.docs {
                let Some(ds) = self.docs.iter_mut().find(|ds| ds.uid == saved.uid) else { continue };
                ds.history.limit = saved.limit;
                if label.is_some() {
                    ds.history.group_step = saved.group_step;
                    if !Arc::ptr_eq(&saved.doc, &ds.doc) {
                        changed.push((saved.uid, saved.doc.clone(), saved.selection.clone()));
                    }
                    ds.history.undo.truncate(saved.undo_len);
                }
            }
            if let Some(label) = label {
                for (uid, doc, selection) in changed {
                    self.record(uid, Some(label), doc, selection);
                }
            }
        }
        if at_root {
            // Jobs opened inside the group have no checkpoint to restore theirs from.
            for ds in &mut self.docs {
                ds.history.group_step = None;
                ds.history.limit = ds.history.limit.min(super::UNDO_LIMIT);
            }
            self.closed_in_group.clear();
        }
        if let Some(payload) = panic {
            std::panic::resume_unwind(payload);
        }
        result
    }

    /// `own_step`: the group becomes an undo step of its own (it has a label), so its edits don't
    /// add to the step of a group around it.
    fn group_checkpoint(&mut self, own_step: bool) -> GroupCheckpoint {
        let docs = self
            .docs
            .iter()
            .map(|ds| GroupDocCheckpoint {
                uid: ds.uid,
                doc: ds.doc.clone(),
                selection: ds.selection.clone(),
                undo_len: ds.history.undo.len(),
                undo: ds.history.undo.clone(),
                // An edit inside clears redo; a failed group has to bring it back.
                redo: ds.history.redo.clone(),
                limit: ds.history.limit,
                group_step: ds.history.group_step,
            })
            .collect();
        let before = GroupCheckpoint {
            docs,
            active: self.active,
            catalogs: self.catalogs.clone(),
            journal_len: self.journal.len(),
            ui_requests: self.ui_requests.len(),
            last_command: self.last_command.clone(),
        };
        // The steps inside are dropped again at the end, so they mustn't push the oldest ones out.
        for ds in &mut self.docs {
            ds.history.limit = usize::MAX;
            if own_step {
                ds.history.group_step = None;
            }
        }
        self.group_depth += 1;
        before
    }

    fn restore_group_checkpoint(&mut self, before: GroupCheckpoint, restore_last_command: bool) {
        // Jobs the group closed come back from the stash, and the group-start order returns; jobs
        // it opened are closed.
        let mut current = std::mem::take(&mut self.docs);
        for saved in &before.docs {
            let doc = match current.iter().position(|d| d.uid == saved.uid) {
                Some(i) => Some(current.swap_remove(i)),
                None => self.closed_in_group.iter().position(|d| d.uid == saved.uid).map(|i| self.closed_in_group.swap_remove(i)),
            };
            self.docs.extend(doc);
        }
        for saved in before.docs {
            if let Some(ds) = self.docs.iter_mut().find(|ds| ds.uid == saved.uid) {
                ds.doc = saved.doc;
                ds.selection = saved.selection;
                ds.history.undo = saved.undo;
                ds.history.redo = saved.redo;
                ds.history.limit = saved.limit;
                ds.history.group_step = saved.group_step;
                // A file written inside stays written: `path` and `saved` keep saying what is on
                // disk, so the job shows as changed from it.
                ds.revision += 1;
            }
        }
        self.active = before.active.min(self.docs.len().saturating_sub(1));
        self.catalogs = before.catalogs;
        self.journal.truncate(before.journal_len);
        self.ui_requests.truncate(before.ui_requests);
        if restore_last_command {
            self.last_command = before.last_command;
        }
    }
}
