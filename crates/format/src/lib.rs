//! FrameCraft files.
//!
//! A `.framecraft` job file is a zip archive holding `job.json` (the [`Job`] as JSON under a
//! `format`/`version` header: `{"format": "framecraft", "version": 1, "job": {…}}`) and, optionally,
//! `catalog.toml`: a snapshot of the catalog the job was priced with, so the file still opens and
//! calculates where that catalog is not installed. Plain JSON (a `job.json` on its own) also opens.
//! Reading is strict about the job (an invalid job is refused) and lenient about the snapshot (a
//! damaged one is left out and reported).
//!
//! Catalogs are FrameCraft TOML ([`Catalog::from_toml`]) or supplier profile archives (`.fpz`,
//! see [`fpz`]); [`import_catalog`] reads either. [`dxf`] is the small DXF reader the archive
//! import draws sections with, and [`fp_shapes`] reads the use table a drawing folder keeps.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod dxf;
pub mod fp_shapes;
pub mod fpz;

pub use fp_shapes::{MAX_SHAPES_BYTES, SHAPES_FILE, ShapeRecord, ShapeTable, shapes_dat};
pub use fpz::{
    CalcCounts, DxfOptions, DxfProfile, DxfSheet, IMPORT_VERSION, Import, ImportReport, JointCounts, TableCounts, profile_from_dxf,
    profiles_from_dxf, role_of_description, role_of_uses,
};

use std::io::{Cursor, Read, Seek, Write};

use framecraft_catalog::{Catalog, CatalogError};
use framecraft_doc::{DocError, Job};
use framecraft_geom::limits;
use serde::{Deserialize, Serialize};

pub const EXTENSION: &str = "framecraft";
pub const FORMAT: &str = "framecraft";
pub const VERSION: u32 = 1;
const JOB: &str = "job.json";
const CATALOG: &str = "catalog.toml";
/// Largest archive member read (guards against zip bombs).
const MAX_MEMBER: u64 = 256 * 1024 * 1024;

/// Why a file could not be saved or opened.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FormatError {
    #[error("{0}")]
    Io(String),
    #[error("not a valid FrameCraft file: {0}")]
    Corrupt(String),
    #[error("this file was saved by a newer FrameCraft (format version {0})")]
    Newer(u32),
    #[error("not a usable profile drawing: {0}")]
    Drawing(String),
    #[error(transparent)]
    Doc(#[from] DocError),
    #[error(transparent)]
    Catalog(#[from] CatalogError),
}

/// An opened job file.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub job: Job,
    /// The catalog snapshot saved with the job, if it had a usable one.
    pub catalog: Option<Catalog>,
    /// What was left out or looked wrong, for the user.
    pub issues: Vec<String>,
}

#[derive(Serialize)]
struct Envelope<'a> {
    format: &'a str,
    version: u32,
    job: &'a Job,
}

#[derive(Deserialize)]
struct Header {
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    version: Option<u32>,
}

#[derive(Deserialize)]
struct Body {
    job: Job,
}

/// The job as `job.json` text. The job is validated first.
pub fn to_json(job: &Job) -> Result<String, FormatError> {
    job.validate()?;
    serde_json::to_string_pretty(&Envelope { format: FORMAT, version: VERSION, job }).map_err(|e| FormatError::Io(e.to_string()))
}

/// A job from `job.json` text: the header is checked, then the job is read and validated.
pub fn from_json(text: &str) -> Result<Job, FormatError> {
    let header: Header = serde_json::from_str(text).map_err(|e| FormatError::Corrupt(format!("{JOB}: {e}")))?;
    if header.format.as_deref() != Some(FORMAT) {
        return Err(FormatError::Corrupt(format!("{JOB} is not a FrameCraft job")));
    }
    match header.version {
        Some(v) if v > VERSION => return Err(FormatError::Newer(v)),
        Some(_) => {}
        None => return Err(FormatError::Corrupt(format!("{JOB} has no format version"))),
    }
    let body: Body = serde_json::from_str(text).map_err(|e| FormatError::Corrupt(format!("{JOB}: {e}")))?;
    body.job.validate()?;
    Ok(body.job)
}

/// A `.framecraft` archive of `job`, with `catalog` saved beside it when given. Both are validated
/// first, so a file this writes always opens again.
pub fn save_bytes(job: &Job, catalog: Option<&Catalog>) -> Result<Vec<u8>, FormatError> {
    let json = to_json(job)?;
    let toml = match catalog {
        Some(c) => {
            c.validate()?;
            Some(c.to_toml()?)
        }
        None => None,
    };
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let io = |e: &dyn std::fmt::Display| FormatError::Io(e.to_string());
    z.start_file(JOB, opts).map_err(|e| io(&e))?;
    z.write_all(json.as_bytes()).map_err(|e| io(&e))?;
    if let Some(t) = toml {
        z.start_file(CATALOG, opts).map_err(|e| io(&e))?;
        z.write_all(t.as_bytes()).map_err(|e| io(&e))?;
    }
    Ok(z.finish().map_err(|e| io(&e))?.into_inner())
}

/// Open a `.framecraft` archive, or a bare `job.json`.
pub fn load_bytes(bytes: &[u8]) -> Result<Loaded, FormatError> {
    if bytes.len() as u64 > limits::MAX_FILE_BYTES {
        return Err(FormatError::Corrupt("the file is too large".into()));
    }
    if !bytes.starts_with(b"PK") {
        let text = std::str::from_utf8(bytes).map_err(|_| FormatError::Corrupt("neither a zip archive nor JSON text".into()))?;
        return Ok(Loaded { job: from_json(text.trim_start_matches('\u{feff}'))?, catalog: None, issues: Vec::new() });
    }
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| FormatError::Corrupt(e.to_string()))?;
    let json = read_member(&mut z, JOB, MAX_MEMBER)?;
    let text = std::str::from_utf8(&json).map_err(|e| FormatError::Corrupt(format!("{JOB}: {e}")))?;
    let job = from_json(text)?;
    let mut issues = Vec::new();
    let catalog = if z.index_for_name(CATALOG).is_some() {
        let snapshot = read_member(&mut z, CATALOG, MAX_MEMBER)
            .and_then(|b| String::from_utf8(b).map_err(|e| FormatError::Corrupt(format!("{CATALOG}: {e}"))))
            .and_then(|t| Catalog::from_toml(&t).map_err(FormatError::from));
        match snapshot {
            Ok(c) => {
                if c.id != job.catalog {
                    issues.push(format!("the catalog saved with the job is `{}`, but the job uses `{}`", c.id, job.catalog));
                }
                Some(c)
            }
            Err(e) => {
                issues.push(format!("the catalog saved with the job is damaged and was left out: {e}"));
                None
            }
        }
    } else {
        None
    };
    Ok(Loaded { job, catalog, issues })
}

/// Read archive member `name`, refusing members larger than `limit` bytes.
pub(crate) fn read_member<R: Read + Seek>(z: &mut zip::ZipArchive<R>, name: &str, limit: u64) -> Result<Vec<u8>, FormatError> {
    let f = z.by_name(name).map_err(|e| FormatError::Corrupt(format!("{name}: {e}")))?;
    let too_large = || FormatError::Corrupt(format!("{name} is too large"));
    if f.size() > limit {
        return Err(too_large());
    }
    let mut data = Vec::new();
    f.take(limit.saturating_add(1)).read_to_end(&mut data).map_err(|e| FormatError::Corrupt(format!("{name}: {e}")))?;
    if data.len() as u64 > limit {
        return Err(too_large());
    }
    Ok(data)
}

/// Read a catalog: a profile archive (`.fpz`, a zip) or FrameCraft catalog TOML, told apart by
/// content. `name` (the file name) names an archive's catalog when the archive does not.
pub fn import_catalog(name: &str, bytes: &[u8]) -> Result<Import, FormatError> {
    if bytes.len() as u64 > limits::MAX_FILE_BYTES {
        return Err(FormatError::Corrupt("the file is too large".into()));
    }
    if bytes.starts_with(b"PK") {
        return fpz::import(name, bytes);
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| FormatError::Corrupt("not a catalog: expected FrameCraft catalog TOML or a profile archive (.fpz)".into()))?;
    let catalog = Catalog::from_toml(text.trim_start_matches('\u{feff}'))?;
    let report =
        ImportReport { series: catalog.series.len(), profiles: catalog.series.iter().map(|s| s.profiles.len()).sum(), ..ImportReport::default() };
    Ok(Import { catalog, report })
}

/// Save atomically (a staging file beside `path`, synced, then renamed over it).
#[cfg(not(target_arch = "wasm32"))]
pub fn save_file(job: &Job, catalog: Option<&Catalog>, path: &std::path::Path) -> Result<(), FormatError> {
    let bytes = save_bytes(job, catalog)?;
    craft_atomic::atomic_write(path, &bytes).map_err(|e| FormatError::Io(format!("{}: {e}", path.display())))
}

/// Read a whole file, refusing one larger than [`limits::MAX_FILE_BYTES`].
#[cfg(not(target_arch = "wasm32"))]
pub fn read_file(path: &std::path::Path) -> Result<Vec<u8>, FormatError> {
    let io = |e: std::io::Error| FormatError::Io(format!("{}: {e}", path.display()));
    let f = std::fs::File::open(path).map_err(io)?;
    let mut data = Vec::new();
    f.take(limits::MAX_FILE_BYTES.saturating_add(1)).read_to_end(&mut data).map_err(io)?;
    if data.len() as u64 > limits::MAX_FILE_BYTES {
        return Err(FormatError::Corrupt(format!("{} is too large", path.display())));
    }
    Ok(data)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_file(path: &std::path::Path) -> Result<Loaded, FormatError> {
    load_bytes(&read_file(path)?)
}

#[cfg(test)]
mod tests;
