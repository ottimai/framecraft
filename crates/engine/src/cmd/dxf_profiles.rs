//! Profiles from DXF drawings (`catalog.importDxf`): the section drawings of a profile system as
//! a folder holds them — a supplier's DXF set, a system's drawing folder copied from another
//! workstation, a USB stick — or single drawings, read into a series of a catalog.
//!
//! Each drawing becomes a profile named after its file; a drawing of several sections (a supplier's
//! catalogue sheet) one profile per section, named by the code in the label beside it (when labels
//! name at least two of them, or `split` says so), else after the file and its place on the sheet
//! (see [`framecraft_format::profiles_from_dxf`]). Its face and depth come from the drawing's
//! extent, or from its calculation lines when it marks them; its description, bar length and
//! weight from the drawing's attributes when it has them (see
//! [`framecraft_format::profile_from_dxf`]). What a profile archive's node files and tables would
//! add (glass bites, overlaps, prices) is left for the Database window. The series is made when
//! the catalog has none by that code, and the catalog when no catalog has that id. A new catalog
//! takes its glass, panels, colours and surface treatments from the catalog the job uses (the
//! incumbent keeps them in archives every profile system shares). A series' default frame, sash,
//! mullion, transom, threshold, bottom rail, colour and glass left empty are filled from what it
//! has, so a window can be drawn and calculated with it straight away.
//!
//! **Roles.** A profile system's own drawing folder keeps a table beside the drawings,
//! `SHAPES.DAT`, with each profile's use codes (frame, sash, mullion and so on; see
//! [`framecraft_format::fp_shapes`]). A profile's role is, in this order: `role` when given; the
//! role its use codes name, the same one a profile archive's use tables give it; the role its
//! description names. A profile whose codes name no role of FrameCraft's (a multi-purpose
//! profile, a band, a pivot insert) or that the table does not list keeps the description's.
//! The defaults filled in are, for each role, the first profile whose use codes and description
//! both name it, else the first whose use codes do, else the first whose description does. The
//! table is looked for in the folder of each drawing, in any case; a folder without one is read
//! as before.
//!
//! The drawings are read only. A folder's drawing with an `.ADD` file of the same name beside it
//! is an additional drawing of another profile (the profile with a fitting on it), not a profile,
//! and is left out.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use framecraft_catalog::{Catalog, Material, Profile, Role, Series};
use framecraft_format::{DxfOptions, MAX_SHAPES_BYTES, SHAPES_FILE, profiles_from_dxf, role_of_description, shapes_dat};
use framecraft_geom::limits;
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::params::{get, opt_bool, opt_string};
use crate::{EngineError, MAX_CATALOGS, Result, Session, bad, file_access, spec};

pub fn specs() -> Vec<CommandSpec> {
    vec![spec!(
        "catalog.importDxf",
        "Import profiles from DXF…",
        "{path (a .dxf drawing or a folder of them, its subfolders' included; or a list of either; unless `role` is given, a profile takes the role the use codes in its folder's SHAPES.DAT name, else the one its description names), catalog? (default: the active job's, or a new one named after the series when that is the bundled demo; an id no catalog has makes a new catalog), series? (default: the folder's name; made when the catalog has no series by that code), series_name?, role? (frame | sash | mullion | transom | bead | threshold | bottom_rail | other), turned? (a drawing without calculation lines has its face along x), split? (a drawing of several sections apart is read as one profile each; default: when labels beside them name at least two, as a catalogue sheet's do; false: always one profile a drawing), replace? (a profile the series has already is replaced; default: kept)}",
        false,
        import_dxf
    )]
}

/// The most drawings one import reads.
pub const MAX_DXF_FILES: usize = 5_000;
/// The largest drawing read, in bytes.
pub const MAX_DXF_BYTES: u64 = 64 * 1024 * 1024;
/// How deep below a folder its subfolders are searched.
const MAX_DEPTH: usize = 6;
/// The series code when neither the params nor a folder name give one.
const DEFAULT_SERIES: &str = "DXF";

/// The most bytes of use tables one import reads, over all its folders. The 2,655 tables of 89
/// supplier archives come to 18 MB together.
const MAX_SHAPES_TOTAL: u64 = 64 * 1024 * 1024;

/// A drawing to read: its file, and why it is left out when it is.
struct Found {
    path: PathBuf,
    skip: Option<String>,
    /// Its folder's use table, as a place in [`UseTables::read`].
    table: Option<usize>,
}

/// What a use table says of one profile.
struct Listed {
    uses: BTreeSet<u32>,
    /// The shape number: 1 Z, 2 T, 3 L, 0 none.
    form: u16,
    role: Option<Role>,
}

/// One folder's use table (`SHAPES.DAT`).
struct UseTable {
    path: PathBuf,
    /// By the profile's code in capitals; the first record of a code counts.
    by_code: BTreeMap<String, Listed>,
    /// How many drawings of this import it lists, and how many took their role from it.
    drawings: usize,
    roles: usize,
}

/// The use tables of the folders the drawings are in, each read once.
struct UseTables {
    /// Each folder looked at, with its table's place in `read` when it has one.
    folders: BTreeMap<PathBuf, Option<usize>>,
    read: Vec<UseTable>,
    /// How many bytes may still be read.
    left: u64,
    notes: Vec<String>,
}

impl UseTables {
    fn new() -> Self {
        Self { folders: BTreeMap::new(), read: Vec::new(), left: MAX_SHAPES_TOTAL, notes: Vec::new() }
    }

    /// The use table of folder `dir`, whose entries are `entries` when they were listed already.
    /// A table that can't be read is said so and the folder is read without one.
    fn of_folder(&mut self, dir: &Path, entries: Option<&[PathBuf]>) -> Option<usize> {
        let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
        if let Some(known) = self.folders.get(dir) {
            return *known;
        }
        let listed;
        let entries = match entries {
            Some(e) => e,
            None => {
                listed = file_access::read_dir(dir).unwrap_or_default();
                &listed
            }
        };
        let file = entries.iter().find(|e| {
            e.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(SHAPES_FILE))
                && file_access::link_metadata(e).is_ok_and(|m| m.is_file())
        });
        let table = file.and_then(|f| self.table(f));
        self.folders.insert(dir.to_path_buf(), table);
        table
    }

    fn table(&mut self, file: &Path) -> Option<usize> {
        let name = file.display();
        if self.left == 0 {
            self.notes.push(format!("{name}: not read, the use tables of this import are more than {} MB together", MAX_SHAPES_TOTAL >> 20));
            return None;
        }
        let bytes = match file_access::read_capped(file, MAX_SHAPES_BYTES.min(self.left)) {
            Ok(b) => b,
            Err(e) => {
                self.notes.push(format!("the use table was not read ({e}): roles are taken from the descriptions"));
                return None;
            }
        };
        self.left = self.left.saturating_sub(bytes.len() as u64);
        let table = shapes_dat(&bytes);
        if let Some(note) = &table.note {
            self.notes.push(format!("{name}: {note}"));
        }
        if table.records.is_empty() {
            return None;
        }
        let mut by_code = BTreeMap::new();
        for r in table.records {
            let role = r.role();
            by_code.entry(r.code.to_ascii_uppercase()).or_insert(Listed { uses: r.uses, form: r.form, role });
        }
        self.read.push(UseTable { path: file.to_path_buf(), by_code, drawings: 0, roles: 0 });
        Some(self.read.len() - 1)
    }

    /// What the table at `table` says of the drawing of profile `code`, which the command was
    /// given role `given` for; the table counts the drawing.
    fn look_up(&mut self, table: Option<usize>, code: &str, given: Option<Role>) -> Use {
        let table = table.and_then(|t| self.read.get_mut(t));
        let listed = table.as_ref().and_then(|t| t.by_code.get(&code.to_ascii_uppercase()));
        let (uses, shape, role) = match listed {
            Some(l) => (json!(l.uses), shape_name(l.form), l.role),
            None => (Value::Null, Value::Null, None),
        };
        let role_from = match (given, role) {
            (Some(_), _) => "role",
            (None, Some(_)) => "uses",
            (None, None) => "description",
        };
        let is_listed = listed.is_some();
        if let Some(t) = table {
            t.drawings += usize::from(is_listed);
            t.roles += usize::from(role_from == "uses");
        }
        Use { uses, shape, role, role_from }
    }
}

/// What its folder's use table says of a drawing.
struct Use {
    /// The use codes and the shape's letter, for the result; null when the table does not list
    /// the profile.
    uses: Value,
    shape: Value,
    /// The role the use codes name.
    role: Option<Role>,
    /// Where the profile's role comes from: `role` (the one given), `uses` or `description`.
    role_from: &'static str,
}

fn import_dxf(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "catalog.importDxf";
    let roots = paths(cmd, p)?;
    let role = match opt_string(cmd, p, "role")? {
        Some(r) if !r.trim().is_empty() => Some(
            serde_json::from_value::<Role>(Value::String(r.trim().to_ascii_lowercase()))
                .map_err(|_| bad(cmd, "`role` must be one of frame, sash, mullion, transom, bead, threshold, bottom_rail, other"))?,
        ),
        _ => None,
    };
    let options = DxfOptions { role, turned: opt_bool(cmd, p, "turned")?.unwrap_or(false), split: opt_bool(cmd, p, "split")? };
    let replace = opt_bool(cmd, p, "replace")?.unwrap_or(false);

    let mut found = Vec::new();
    let mut tables = UseTables::new();
    for root in &roots {
        if file_access::is_dir(root) {
            walk(root, 0, &mut found, &mut tables)?;
        } else if file_access::exists(root) {
            let table = root.parent().and_then(|dir| tables.of_folder(dir, None));
            found.push(Found { path: root.clone(), skip: None, table });
        } else {
            return Err(bad(cmd, format!("{}: no such file or folder", root.display())));
        }
        if found.len() > MAX_DXF_FILES {
            return Err(bad(cmd, format!("more than {MAX_DXF_FILES} drawings: import fewer at a time")));
        }
    }
    if found.is_empty() {
        return Err(bad(cmd, "no .dxf drawings there"));
    }

    // The series: as given, else the (first) folder's name.
    let series_code = match opt_string(cmd, p, "series")?.map(|c| c.trim().to_string()).filter(|c| !c.is_empty()) {
        Some(c) => c,
        None => roots
            .first()
            .and_then(|r| if file_access::is_dir(r) { Some(r.as_path()) } else { r.parent() })
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().trim().to_string())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| DEFAULT_SERIES.to_string()),
    };
    let series_code: String = series_code.chars().take(200).collect();
    let series_name = opt_string(cmd, p, "series_name")?.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());

    // The catalog: as given (a new one when no catalog has that id), else the active job's; the
    // bundled demo is never changed, so its job's import makes a catalog named after the series.
    let given = opt_string(cmd, p, "catalog")?.map(|c| c.trim().to_string()).filter(|c| !c.is_empty());
    let given = given.or_else(|| {
        let active = s.doc().ok()?.catalog.clone();
        Arc::ptr_eq(&active, &crate::demo_catalog()).then(|| crate::library::id_from_name(&series_code))
    });
    let (mut catalog, new_catalog) = match given {
        Some(id) => match s.catalog(&id) {
            Ok(c) => (editable(cmd, &c)?, false),
            Err(_) => {
                if s.library.is_some() && !crate::library::valid_id(&id) {
                    return Err(bad(cmd, format!("catalog id `{id}`: use letters, digits, `-`, `_` and `.`, so it can be kept in the library")));
                }
                if s.catalogs.len() >= MAX_CATALOGS {
                    return Err(EngineError::Other(format!("at most {MAX_CATALOGS} catalogs can be loaded at once")));
                }
                // Glass and colours are shared by every profile system, as the incumbent keeps
                // them: a new catalog takes those of the catalog the job uses.
                let base = s.doc().map(|d| d.catalog.clone()).unwrap_or_else(|_| crate::demo_catalog());
                let c = Catalog {
                    id: id.clone(),
                    name: id,
                    currency: base.currency.clone(),
                    glass: base.glass.clone(),
                    panels: base.panels.clone(),
                    colours: base.colours.clone(),
                    treatments: base.treatments.clone(),
                    ..Catalog::default()
                };
                (c, true)
            }
        },
        None => {
            let c = s.doc().map(|d| d.catalog.clone()).map_err(|_| bad(cmd, "no job is open: give `catalog` (a new id makes a new catalog)"))?;
            let c = s.catalog(&c.id).unwrap_or(c);
            (editable(cmd, &c)?, false)
        }
    };
    let new_series = !catalog.series.iter().any(|sr| sr.code == series_code);
    if new_series {
        catalog.series.push(Series {
            code: series_code.clone(),
            name: series_name.clone().unwrap_or_else(|| series_code.clone()),
            material: Material::default(),
            price_kg: 0.0,
            uf: 0.0,
            defaults: Default::default(),
            profiles: Vec::new(),
            beads: Vec::new(),
            meetings: Vec::new(),
            kits: Vec::new(),
            optional_kits: Vec::new(),
            sash_min: [0.0, 0.0],
            sash_max: [limits::MAX_LENGTH_MM, limits::MAX_LENGTH_MM],
        });
    }
    let catalog_colours: Vec<String> = catalog.colours.iter().map(|c| c.code.clone()).collect();
    let catalog_glass: Vec<String> = catalog.glass.iter().map(|g| g.code.clone()).collect();
    let series = catalog.series.iter_mut().find(|sr| sr.code == series_code).ok_or_else(|| EngineError::Other("the series went away".into()))?;
    if let Some(name) = series_name {
        series.name = name;
    }

    let (mut imported, mut replaced, mut kept, mut skipped) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut notes = std::mem::take(&mut tables.notes);
    let mut seen = BTreeSet::new();
    // The profiles (codes in capitals) whose role their use codes named, and whether their
    // description names it too.
    let mut by_use = BTreeMap::new();
    for f in found {
        let file = f.path.display().to_string();
        if let Some(why) = f.skip {
            skipped.push(json!({"file": file, "why": why}));
            continue;
        }
        let code = f.path.file_stem().map(|n| n.to_string_lossy().trim().to_string()).unwrap_or_default();
        if code.is_empty() {
            skipped.push(json!({"file": file, "why": "the file has no name to take the profile's code from"}));
            continue;
        }
        let bytes = match file_access::read_capped(&f.path, MAX_DXF_BYTES) {
            Ok(b) => b,
            Err(e) => {
                skipped.push(json!({"file": file, "why": e.to_string()}));
                continue;
            }
        };
        // The role: as given, else the one the folder's use table names for this drawing, else
        // (left to the reader) the one its description names.
        let Use { uses, shape, role: use_role, role_from } = tables.look_up(f.table, &code, role);
        let sheet = match profiles_from_dxf(&code, &bytes, DxfOptions { role: role.or(use_role), ..options }) {
            Ok(r) => r,
            Err(e) => {
                skipped.push(json!({"file": file, "why": e.to_string()}));
                continue;
            }
        };
        let name = f.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        notes.extend(sheet.notes.iter().map(|n| format!("{name}: {n}")));
        for read in sheet.profiles {
            let pr = read.profile;
            if !seen.insert(pr.code.to_ascii_uppercase()) {
                skipped.push(json!({"file": file, "why": format!("another drawing of this import is profile `{}` already", pr.code)}));
                continue;
            }
            if let Some(n) = read.note {
                notes.push(format!("{}: {n}", pr.code));
            }
            let row = json!({
                "code": pr.code,
                "description": pr.description,
                "role": pr.role,
                "role_from": role_from,
                "uses": uses,
                "shape": shape,
                "face": pr.face,
                "wing": pr.wing,
                "depth": pr.depth,
                "kg_m": pr.kg_m,
                "bar_length": pr.bar_length,
                "calc_lines": read.calc_lines,
                "file": file,
            });
            let key = pr.code.to_ascii_uppercase();
            let described = role_of_description(&pr.description) == pr.role;
            match series.profiles.iter_mut().find(|q| q.code.eq_ignore_ascii_case(&pr.code)) {
                Some(q) if replace => {
                    *q = pr;
                    replaced.push(row);
                }
                Some(q) => {
                    kept.push(q.code.clone());
                    continue;
                }
                None => {
                    if series.profiles.len() >= limits::MAX_CATALOG_ITEMS {
                        skipped.push(json!({"file": file, "why": "the series is full"}));
                        continue;
                    }
                    series.profiles.push(pr);
                    imported.push(row);
                }
            }
            if role_from == "uses" {
                by_use.insert(key, described);
            }
        }
    }

    fill_defaults(series, &by_use, &catalog_colours, &catalog_glass);
    let defaults = serde_json::to_value(&series.defaults).map_err(|e| EngineError::Other(e.to_string()))?;
    let profiles = series.profiles.len();

    if imported.is_empty() && replaced.is_empty() {
        let why = skipped.first().and_then(|v| v.get("why")).and_then(Value::as_str).map(str::to_string);
        return Err(bad(
            cmd,
            match (kept.len(), why) {
                (n, _) if n > 0 => format!("the series has every profile already ({n}); give `replace` to read them again"),
                (_, Some(why)) => format!("no drawing could be read: {why}"),
                _ => "no drawing could be read".to_string(),
            },
        ));
    }
    catalog.validate().map_err(|e| bad(cmd, e.to_string()))?;
    let id = catalog.id.clone();
    let (in_job, saved) = keep(s, catalog, new_catalog)?;
    let use_tables: Vec<Value> = tables
        .read
        .iter()
        .map(|t| json!({"file": t.path.display().to_string(), "profiles": t.by_code.len(), "drawings": t.drawings, "roles": t.roles}))
        .collect();
    Ok(json!({
        "catalog": id,
        "new_catalog": new_catalog,
        "in_job": in_job,
        "saved": saved,
        "series": series_code,
        "new_series": new_series,
        "profiles": profiles,
        "imported": imported,
        "replaced": replaced,
        "kept": kept,
        "skipped": skipped,
        "notes": notes,
        "use_tables": use_tables,
        "defaults": defaults,
    }))
}

/// Fills the defaults `series` has left empty: the first profile of each role, the first of the
/// catalog's `colours` and `glass`. A profile whose use codes name the role goes before one only
/// described so (a multi-purpose profile described as a mullion is no better a default than the
/// profile the system lists as its mullion), and among those, one also described so before the
/// others (of the profiles listed as bottom rails, the one called a bottom rail). `by_use` has
/// the profiles (codes in capitals) whose role their use codes named, and whether their
/// description names it too.
fn fill_defaults(series: &mut Series, by_use: &BTreeMap<String, bool>, colours: &[String], glass: &[String]) {
    let first = |role: Role| {
        let rank = |q: &Profile| match by_use.get(&q.code.to_ascii_uppercase()) {
            Some(true) => 0,
            Some(false) => 1,
            None => 2,
        };
        // `min_by_key` keeps the first of equals: the series' order within a rank.
        series.profiles.iter().filter(|q| q.role == role).min_by_key(|q| rank(q)).map(|q| q.code.clone()).unwrap_or_default()
    };
    let d = &series.defaults;
    let fill = [
        d.frame.is_empty().then(|| first(Role::Frame)),
        d.sash.is_empty().then(|| first(Role::Sash)),
        d.mullion.is_empty().then(|| first(Role::Mullion)),
        d.transom.is_empty().then(|| first(Role::Transom)),
        d.threshold.is_empty().then(|| first(Role::Threshold)),
        d.bottom_rail.is_empty().then(|| first(Role::BottomRail)),
    ];
    let d = &mut series.defaults;
    for (slot, v) in [&mut d.frame, &mut d.sash, &mut d.mullion, &mut d.transom, &mut d.threshold, &mut d.bottom_rail].into_iter().zip(fill) {
        if let Some(v) = v {
            *slot = v;
        }
    }
    if d.colour.is_empty()
        && let Some(c) = colours.first()
    {
        d.colour = c.clone();
    }
    if d.glass.is_empty()
        && let Some(g) = glass.first()
    {
        d.glass = g.clone();
    }
}

/// Loads the imported `catalog` in place of the copy it was made from (or beside the others when
/// `new`), hands it to the active job when the job is to draw with it, and keeps it in the
/// library. Returns whether the job took it and whether it is kept in the library.
fn keep(s: &mut Session, catalog: Catalog, new: bool) -> Result<(bool, bool)> {
    let id = catalog.id.clone();
    let catalog = Arc::new(catalog);
    match s.catalogs.iter().position(|c| c.id == id) {
        Some(i) => {
            if let Some(slot) = s.catalogs.get_mut(i) {
                *slot = catalog.clone();
            }
        }
        None => s.catalogs.push(catalog.clone()),
    }
    // The active job draws with what it has just imported, as the incumbent's archives are there
    // for the next item at once: an import into the job's catalog, or a new catalog while the
    // job has nothing drawn, is the copy the job uses from now on. Other open jobs keep theirs
    // until catalog.use, as after any catalog edit.
    let in_job = match s.doc_mut() {
        Ok(doc) if doc.catalog.id == id || (new && doc.job.positions.is_empty()) => {
            doc.job.catalog = id.clone();
            doc.catalog = catalog.clone();
            true
        }
        _ => false,
    };
    // A new catalog is kept in the library, where its edits then go; an edit of one already there
    // is written back with the others.
    let saved = match s.library.as_mut() {
        Some(lib) if new => {
            lib.save(&catalog, None)?;
            true
        }
        Some(lib) => lib.entry(&id).is_some(),
        None => false,
    };
    Ok((in_job, saved))
}

/// A copy of `c` to edit; the bundled demo is never edited.
fn editable(cmd: &str, c: &Arc<Catalog>) -> Result<Catalog> {
    if Arc::ptr_eq(c, &crate::demo_catalog()) {
        return Err(bad(cmd, format!("catalog `{}` is the bundled demo and cannot be changed: give `catalog` (a new id makes a new catalog)", c.id)));
    }
    Ok((**c).clone())
}

/// `path` as one path or a list of them.
fn paths(cmd: &str, p: &Value) -> Result<Vec<PathBuf>> {
    let list: Vec<String> = match get(p, "path") {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| v.as_str().map(str::to_string).ok_or_else(|| bad(cmd, "`path` must be a path or a list of paths")))
            .collect::<Result<_>>()?,
        Some(_) => return Err(bad(cmd, "`path` must be a path or a list of paths")),
        None => return Err(bad(cmd, "`path` is required")),
    };
    let list: Vec<PathBuf> = list.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).map(PathBuf::from).collect();
    if list.is_empty() {
        return Err(bad(cmd, "`path` is empty"));
    }
    if list.len() > MAX_DXF_FILES {
        return Err(bad(cmd, format!("more than {MAX_DXF_FILES} paths")));
    }
    Ok(list)
}

/// The letter a use table's shape number stands for.
fn shape_name(form: u16) -> Value {
    match form {
        1 => json!("Z"),
        2 => json!("T"),
        3 => json!("L"),
        _ => Value::Null,
    }
}

/// The `.dxf` drawings of folder `dir` and its subfolders, by name, each with its folder's use
/// table; links are not followed.
fn walk(dir: &Path, depth: usize, out: &mut Vec<Found>, tables: &mut UseTables) -> Result<()> {
    let mut entries = file_access::read_dir(dir)?;
    entries.sort();
    // The names (uppercase) of the additional-drawing records beside the drawings.
    let adds: BTreeSet<String> = entries
        .iter()
        .filter(|e| e.extension().is_some_and(|x| x.eq_ignore_ascii_case("add")))
        .filter_map(|e| e.file_stem().map(|n| n.to_string_lossy().to_ascii_uppercase()))
        .collect();
    let mut subdirs = Vec::new();
    // Looked for when the folder turns out to hold a drawing.
    let mut table: Option<Option<usize>> = None;
    for e in &entries {
        let Ok(meta) = file_access::link_metadata(e) else { continue };
        if meta.is_dir() {
            subdirs.push(e.clone());
        } else if meta.is_file() && e.extension().is_some_and(|x| x.eq_ignore_ascii_case("dxf")) {
            let stem = e.file_stem().map(|n| n.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
            let skip = adds.contains(&stem).then(|| "an additional drawing of another profile (it has an .ADD file), not a profile".to_string());
            let table = *table.get_or_insert_with(|| tables.of_folder(dir, Some(&entries)));
            out.push(Found { path: e.clone(), skip, table });
        }
        if out.len() > MAX_DXF_FILES {
            return Ok(());
        }
    }
    if depth < MAX_DEPTH {
        for d in subdirs {
            walk(&d, depth + 1, out, tables)?;
        }
    }
    Ok(())
}
