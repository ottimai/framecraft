//! The catalog library: the catalogs a user imported, duplicated or edited, kept between sessions
//! in one folder (`%APPDATA%\FrameCraft\catalogs` on Windows, `~/Library/Application
//! Support/FrameCraft/catalogs` on macOS, `$XDG_DATA_HOME/framecraft/catalogs` or
//! `~/.local/share/framecraft/catalogs` elsewhere).
//!
//! The folder holds `index.json`, one line of facts per catalog, and one `<id>.toml` per catalog.
//! Only the index is read at start; a catalog is parsed the first time something uses it, so the
//! library can hold far more catalogs than a session loads at once. Every file goes through
//! [`file_access`], so automation confined to roots reaches the library only inside them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use framecraft_catalog::Catalog;
use framecraft_geom::limits;
use serde::{Deserialize, Serialize};

use crate::{EngineError, Result, file_access};

/// The most catalogs a library lists.
pub const MAX_LIBRARY: usize = 2000;
/// The largest index read.
const MAX_INDEX_BYTES: u64 = 8 * 1024 * 1024;
/// The longest catalog id that names a file.
const MAX_ID: usize = 80;

/// What the index says about one catalog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub maker: String,
    #[serde(default)]
    pub series: usize,
    #[serde(default)]
    pub profiles: usize,
    /// The file it was imported from, if it was imported.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// A digest of that file, so importing it again changes nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hash: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    #[serde(default)]
    catalogs: Vec<Entry>,
}

/// A library folder and its index.
#[derive(Debug, Clone)]
pub struct Library {
    pub dir: PathBuf,
    entries: Vec<Entry>,
    /// The copies that match their file, so an unchanged catalog is not written again.
    synced: HashMap<String, Weak<Catalog>>,
}

/// The library folder for this user, if the platform says where user data goes.
pub fn default_dir() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA").map(|d| d.join("FrameCraft"))
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support/FrameCraft"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share"))).map(|d| d.join("framecraft"))
    };
    base.map(|b| b.join("catalogs"))
}

/// Whether `id` can name a file in the library: letters, digits, `-`, `_` and `.`, not first.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID && !id.starts_with('.') && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// An id made from a file name: lower case, with runs of anything else turned into one `-`.
pub fn id_from_name(name: &str) -> String {
    let mut id = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c.to_ascii_lowercase());
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    let id: String = id.trim_end_matches('-').chars().take(MAX_ID).collect();
    let id = id.trim_end_matches('-').to_string();
    if id.is_empty() { "catalog".into() } else { id }
}

/// A digest of `bytes` (64-bit FNV-1a, as hex): enough to tell one supplier file from another.
pub fn digest(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

impl Library {
    /// The library in `dir`. A folder or index that doesn't exist yet is an empty library; an
    /// index that doesn't parse is an error, so it is never overwritten with less.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Library> {
        let dir = dir.into();
        let index = dir.join("index.json");
        let entries = if file_access::exists(&index) {
            let bytes = file_access::read_capped(&index, MAX_INDEX_BYTES)?;
            let Index { catalogs } = serde_json::from_slice(&bytes).map_err(|e| EngineError::Other(format!("{}: {e}", index.display())))?;
            let mut seen = std::collections::HashSet::new();
            catalogs.into_iter().filter(|e| valid_id(&e.id) && seen.insert(e.id.clone())).take(MAX_LIBRARY).collect()
        } else {
            Vec::new()
        };
        Ok(Library { dir, entries, synced: HashMap::new() })
    }

    /// The catalogs listed, sorted by name, then id.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    fn file(&self, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            return Err(EngineError::Other(format!(
                "catalog id `{id}` can't name a library file: use letters, digits, `-`, `_` and `.` (at most {MAX_ID})"
            )));
        }
        Ok(self.dir.join(format!("{id}.toml")))
    }

    /// Reads catalog `id` from its file.
    pub fn load(&mut self, id: &str) -> Result<Arc<Catalog>> {
        if self.entry(id).is_none() {
            return Err(EngineError::Other(format!("the library has no catalog `{id}`")));
        }
        let path = self.file(id)?;
        let bytes = file_access::read_capped(&path, limits::MAX_FILE_BYTES)?;
        let text = String::from_utf8(bytes).map_err(|_| EngineError::Other(format!("{}: not UTF-8 text", path.display())))?;
        let c = Catalog::from_toml(&text).map_err(|e| EngineError::Other(format!("{}: {e}", path.display())))?;
        if c.id != id {
            return Err(EngineError::Other(format!("{} holds catalog `{}`, not `{id}`", path.display(), c.id)));
        }
        let c = Arc::new(c);
        self.synced.insert(id.to_string(), Arc::downgrade(&c));
        Ok(c)
    }

    /// Whether `c` is the copy last read from or written to its file.
    pub fn is_synced(&self, c: &Arc<Catalog>) -> bool {
        self.synced.get(&c.id).and_then(Weak::upgrade).is_some_and(|s| Arc::ptr_eq(&s, c))
    }

    /// Writes `c` to its file and lists it, keeping the source and digest it was imported from
    /// unless new ones are given.
    pub fn save(&mut self, c: &Arc<Catalog>, source: Option<(&str, &str)>) -> Result<()> {
        let path = self.file(&c.id)?;
        let listed = self.entries.iter().position(|e| e.id == c.id);
        if listed.is_none() && self.entries.len() >= MAX_LIBRARY {
            return Err(EngineError::Other(format!("the library holds at most {MAX_LIBRARY} catalogs")));
        }
        let text = c.to_toml()?;
        file_access::create_dir_all(&self.dir)?;
        file_access::write(&path, text.as_bytes())?;
        let old = listed.and_then(|i| self.entries.get(i).cloned());
        let (src, hash) = match source {
            Some((s, h)) => (s.to_string(), h.to_string()),
            None => old.map(|o| (o.source, o.hash)).unwrap_or_default(),
        };
        let entry = Entry {
            id: c.id.clone(),
            name: c.name.clone(),
            maker: c.maker.clone(),
            series: c.series.len(),
            profiles: c.series.iter().map(|s| s.profiles.len()).sum(),
            source: src,
            hash,
        };
        match listed.and_then(|i| self.entries.get_mut(i)) {
            Some(e) => *e = entry,
            None => self.entries.push(entry),
        }
        self.entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
        self.write_index()?;
        self.synced.insert(c.id.clone(), Arc::downgrade(c));
        Ok(())
    }

    /// Marks `c` as matching its file, after a write that failed, so it isn't retried each command.
    pub(crate) fn mark_synced(&mut self, c: &Arc<Catalog>) {
        self.synced.insert(c.id.clone(), Arc::downgrade(c));
    }

    fn write_index(&self) -> Result<()> {
        let index = Index { catalogs: self.entries.clone() };
        let text = serde_json::to_string_pretty(&index).map_err(|e| EngineError::Other(e.to_string()))?;
        file_access::write(self.dir.join("index.json"), text.as_bytes())
    }

    /// The folder, for messages.
    pub fn path(&self) -> &Path {
        &self.dir
    }
}
