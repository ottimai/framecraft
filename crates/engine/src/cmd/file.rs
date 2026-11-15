//! Jobs as files: new, open, save, save as and close, and switching between the open jobs.

use std::path::PathBuf;
use std::sync::Arc;

use framecraft_doc::Job;
use framecraft_geom::limits;
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::params::{get, id_of, opt_bool, opt_string, req_string, shown};
use crate::{Doc, EngineError, Result, Session, bad, file_access, spec};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!("file.new", "New estimate/job", "{code?, catalog? (a loaded catalog's id; default: the active job's)}", false, new),
        spec!("file.open", "Open…", "{path (a .framecraft job)}", false, open),
        spec!("file.save", "Save", "{}", false, save),
        spec!("file.saveAs", "Save job as…", "{path (.framecraft is added when the name has no extension)}", false, save_as),
        spec!("file.close", "Close", "{uid? (default: the active job), discard? (close even with unsaved changes)}", false, close),
        spec!("file.list", "Open jobs", "{}", false, list),
        spec!("file.activate", "Switch to job", "{uid}", false, activate),
    ]
}

fn new(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "file.new";
    let catalog = match opt_string(cmd, p, "catalog")? {
        Some(id) => s.catalog(&id)?,
        None => match s.options.catalog.as_deref().and_then(|id| s.catalog(id).ok()) {
            Some(c) => c,
            None => s.doc().map(|d| d.catalog.clone()).unwrap_or_else(|_| s.catalogs.first().cloned().unwrap_or_else(crate::demo_catalog)),
        },
    };
    let code = opt_string(cmd, p, "code")?.map(|c| c.trim().to_string()).unwrap_or_else(|| s.next_job_code());
    let job = Job::new(code, catalog.id.clone());
    job.validate().map_err(|e| bad(cmd, e.to_string()))?;
    let code = job.code.clone();
    let uid = s.add_doc(Doc { job, catalog }, None)?;
    Ok(json!({"uid": uid, "job": code}))
}

/// A path param: a non-empty string.
pub(crate) fn path_param(cmd: &str, p: &Value) -> Result<PathBuf> {
    let path = req_string(cmd, p, "path")?;
    if path.trim().is_empty() {
        return Err(bad(cmd, "`path` is empty"));
    }
    Ok(PathBuf::from(path))
}

fn open(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "file.open";
    let path = path_param(cmd, p)?;
    // Opening a job that is open already brings it to the front (its unsaved edits stay).
    if let Some(i) = s.docs.iter().position(|d| d.path.as_ref() == Some(&path)) {
        s.active = i;
        let ds = s.ds_mut()?;
        ds.revision += 1;
        return Ok(json!({"uid": ds.uid, "job": ds.doc.job.code, "alreadyOpen": true}));
    }
    let bytes = file_access::read_capped(&path, limits::MAX_FILE_BYTES)?;
    let loaded = framecraft_format::load_bytes(&bytes)?;
    let mut issues = loaded.issues;
    let catalog = match loaded.catalog {
        // The catalog the job was saved with; one already loaded stands in when it is the same.
        Some(c) => match s.catalogs.iter().find(|l| l.id == c.id) {
            Some(l) if **l == c => l.clone(),
            Some(_) => {
                issues.push(format!("the job carries its own copy of catalog `{}`, which differs from the loaded one; the job keeps its copy", c.id));
                Arc::new(c)
            }
            None => {
                let c = Arc::new(c);
                if s.catalogs.len() < crate::MAX_CATALOGS {
                    s.catalogs.push(c.clone());
                }
                c
            }
        },
        None => match s.catalog(&loaded.job.catalog) {
            Ok(c) => c,
            Err(_) => {
                issues.push(format!(
                    "catalog `{}` is not loaded, so the demo catalog stands in: import it and run catalog.use to calculate with it",
                    loaded.job.catalog
                ));
                crate::demo_catalog()
            }
        },
    };
    let job = loaded.job;
    let (code, positions) = (job.code.clone(), job.positions.len());
    let uid = s.add_doc(Doc { job, catalog }, Some(path))?;
    let ds = s.ds_mut()?;
    ds.issues = issues.clone();
    Ok(json!({"uid": uid, "job": code, "positions": positions, "issues": issues}))
}

/// Write the active job to `path` and mark it saved there.
fn write(s: &mut Session, path: PathBuf) -> Result<Value> {
    let ds = s.ds()?;
    let bytes = framecraft_format::save_bytes(&ds.doc.job, Some(&ds.doc.catalog))?;
    file_access::write(&path, &bytes)?;
    let ds = s.ds_mut()?;
    ds.saved = ds.doc.clone();
    ds.path = Some(path);
    ds.revision += 1;
    Ok(json!({"uid": ds.uid, "path": crate::session::path_text(ds.path.as_deref()), "bytes": bytes.len()}))
}

fn save(s: &mut Session, _p: &Value) -> Result<Value> {
    let path = s.ds()?.path.clone().ok_or_else(|| EngineError::Disabled("file.save".into(), "the job has no file yet: use file.saveAs".into()))?;
    write(s, path)
}

fn save_as(s: &mut Session, p: &Value) -> Result<Value> {
    let mut path = path_param("file.saveAs", p)?;
    if path.extension().is_none() {
        path.set_extension(framecraft_format::EXTENSION);
    }
    s.ds()?;
    write(s, path)
}

/// The open job `uid` names, as an index into `docs`.
fn doc_index(s: &Session, cmd: &str, v: &Value) -> Result<usize> {
    let uid = id_of(v).ok_or_else(|| bad(cmd, format!("`uid` must be the uid of an open job, see file.list (got {})", shown(v))))?;
    s.docs.iter().position(|d| d.uid == uid).ok_or_else(|| EngineError::Other(format!("no open job has uid {uid} (see file.list)")))
}

fn close(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "file.close";
    let i = match get(p, "uid") {
        Some(v) => doc_index(s, cmd, v)?,
        None => {
            s.ds()?;
            s.active
        }
    };
    let discard = opt_bool(cmd, p, "discard")?.unwrap_or(false);
    let ds = s.docs.get(i).ok_or(EngineError::NoDocument)?;
    if ds.dirty() && !discard {
        let why = format!("job {} has unsaved changes: save it first, or pass `discard: true`", ds.doc.job.code);
        return Err(EngineError::Disabled(cmd.into(), why));
    }
    let uid = ds.uid;
    // The job in front stays in front, unless it is the one closed.
    let front = s.ds().map(|d| d.uid).ok().filter(|u| *u != uid);
    s.remove_docs(|d| d.uid == uid);
    if let Some(front) = front
        && let Some(j) = s.docs.iter().position(|d| d.uid == front)
    {
        s.active = j;
    }
    if let Ok(ds) = s.ds_mut() {
        ds.revision += 1;
    }
    Ok(json!({"closed": uid, "jobs": s.docs.len()}))
}

fn list(s: &mut Session, _p: &Value) -> Result<Value> {
    let jobs: Vec<Value> = s
        .docs
        .iter()
        .enumerate()
        .map(|(i, d)| {
            json!({
                "uid": d.uid,
                "job": d.doc.job.code,
                "name": d.name(),
                "path": crate::session::path_text(d.path.as_deref()),
                "dirty": d.dirty(),
                "active": i == s.active,
                "catalog": d.doc.catalog.id,
                "positions": d.doc.job.positions.len(),
            })
        })
        .collect();
    Ok(Value::Array(jobs))
}

fn activate(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "file.activate";
    let v = get(p, "uid").ok_or_else(|| bad(cmd, "`uid` is required (see file.list)"))?;
    s.active = doc_index(s, cmd, v)?;
    let ds = s.ds_mut()?;
    ds.revision += 1;
    Ok(json!({"uid": ds.uid, "job": ds.doc.job.code}))
}
