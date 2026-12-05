//! Import of `.fpz` profile archives, the zip catalogs profile suppliers publish for FP PRO-style
//! fabrication software.
//!
//! An archive holds one cross-section drawing per profile at
//! `Profili/<maker>/<system>/Dxf/<series>/<code>.DXF`. The drawing's attribute tags carry the
//! profile's data as `KEY:VALUE` (description, weight, stock bar length, glass range and more);
//! the series' display names are in the root manifests. FrameCraft reads the drawings and those
//! few values and builds a [`Catalog`] with one [`Series`] per series folder: each profile gets its
//! code, description, a guessed [`Role`], its face and depth (from the drawing's extent, the face
//! then from its calculation lines), stock bar length, weight and the section drawing itself. The text tables in `Accessori/<maker>/`
//! add profile prices, accessories, glass and colours (see the `tables` module), the profile
//! roles, series defaults and glazing beads (the `setup` module), accessory kits (the `kits`
//! module) and what each finish and colour group costs per kg (the `colours` module). The node
//! files place each sash on its frame, which with the drawings' calculation lines gives faces and
//! sash overlaps (the `calc_lines` module), and the styles' preview drawings how each frame, sash and
//! bead is joined at its corners (the `styles` module). Everything else in the archive (structure and block
//! files, the other tables, `.ADD` files, the binary `SHAPES.DAT`) is counted in the
//! [`ImportReport`] and left alone; nothing in an archive is ever run.
//!
//! Drawing axes: the archives draw a section with the outside to the left and the glazing at the
//! top, so a drawing's x runs through the depth and its y along the face; a drawing whose
//! calculation lines are `HC_*` is turned a quarter, its x along the face. Either way the
//! drawing's local frame (`FP_LCS_*`, see the `calc_lines` module) may start the face or the depth
//! at the extent's maximum. FrameCraft's sections run x along the face from the outer edge and y
//! through the depth from the outside, both from the extent's corner.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};

use framecraft_catalog::{Catalog, Defaults, MAX_SECTION_PATHS, MAX_SECTION_POINTS, Material, Profile, Role, Series};
use framecraft_geom::{Joint, limits};

use crate::{FormatError, dxf};

#[path = "fpz_calc_lines.rs"]
mod calc_lines;
#[path = "fpz_colours.rs"]
mod colours;
#[path = "fpz_hardware.rs"]
mod hardware;
#[path = "fpz_kits.rs"]
mod kits;
#[path = "fpz_setup.rs"]
mod setup;
#[path = "fpz_sheet.rs"]
mod sheet;
#[path = "fpz_styles.rs"]
mod styles;
#[path = "fpz_tables.rs"]
mod tables;

pub use calc_lines::CalcCounts;
use calc_lines::{Calc, Calcs, Nodes};
pub use styles::JointCounts;
pub use tables::TableCounts;
use tables::Tables;

/// Bumped when an import of the same file gives more or different data, so a library that keeps
/// a file's digest imports it again.
pub const IMPORT_VERSION: u32 = 35;

/// What an import made, and what it skipped or ignored.
#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub catalog: Catalog,
    pub report: ImportReport,
}

/// What an import did, for the user.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportReport {
    pub series: usize,
    pub profiles: usize,
    /// What the archive's tables added.
    pub tables: TableCounts,
    /// What the drawings' calculation lines and the node files gave.
    pub calc: CalcCounts,
    /// How the styles show the profiles joined at their corners.
    pub joints: JointCounts,
    /// Why items were skipped, one line each (at most [`MAX_REPORTED`], then a count).
    pub skipped: Vec<String>,
    /// Archive members not imported, counted by kind (extension, lowercase).
    pub ignored: BTreeMap<String, usize>,
    /// Remarks on the import as a whole.
    pub notes: Vec<String>,
}

/// The most skipped items listed one by one in a report.
pub const MAX_REPORTED: usize = 200;
/// Flattening tolerance for arcs in section drawings, and the distance at which ends meet (mm).
const ARC_TOLERANCE: f64 = 0.05;
const JOIN: f64 = 0.01;

/// Limits on what one archive may hold or unpack (zip bombs).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Caps {
    pub entries: usize,
    pub member: u64,
    /// A data table in `Accessori/<maker>/`: a maker's accessory list can pass 20 MiB.
    pub table: u64,
    pub total: u64,
    /// The fronts of the archive's styles, read up to their section drawings (see the `styles`
    /// module), between them; past it the rest are left unread.
    pub styles: u64,
}

pub(crate) const CAPS: Caps =
    Caps { entries: 50_000, member: 16 * 1024 * 1024, table: 64 * 1024 * 1024, total: 1024 * 1024 * 1024, styles: 256 * 1024 * 1024 };

impl ImportReport {
    fn skip(&mut self, why: String) {
        if self.skipped.len() < MAX_REPORTED {
            self.skipped.push(why);
        } else if self.skipped.len() == MAX_REPORTED {
            self.skipped.push("… and more".into());
        }
    }

    fn ignore(&mut self, kind: &str) {
        *self.ignored.entry(kind.to_string()).or_default() += 1;
    }
}

/// One section drawing found in the archive.
struct Entry {
    index: usize,
    path: String,
    code: String,
}

/// Read a profile archive. `name` (the file name) names the catalog when the archive does not.
pub fn import(name: &str, bytes: &[u8]) -> Result<Import, FormatError> {
    import_with(name, bytes, CAPS)
}

pub(crate) fn import_with(name: &str, bytes: &[u8], caps: Caps) -> Result<Import, FormatError> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| FormatError::Corrupt(format!("not a zip archive: {e}")))?;
    if z.len() > caps.entries {
        return Err(FormatError::Corrupt(format!("the archive has more than {} entries", caps.entries)));
    }
    let mut report = ImportReport::default();
    let mut left = caps.total;
    let mut brand = String::new();
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    // series folder -> system folder -> drawings
    let mut found: BTreeMap<String, BTreeMap<String, Vec<Entry>>> = BTreeMap::new();
    let mut tables = Tables::default();
    let mut hardware = hardware::Hardware::default();
    let mut nodes = Nodes::default();
    // Node files, read once every entry is known: in the order of their paths, as the incumbent
    // meets them listing its installed series folders (the first record of a pair counts).
    let mut node_files: Vec<(String, usize, String)> = Vec::new();
    let mut styles = styles::Styles::new(caps.styles);
    let entries: Vec<(usize, String, bool)> =
        (0..z.len()).filter_map(|i| z.by_index_raw(i).ok().map(|f| (i, f.name().replace('\\', "/"), f.is_dir()))).collect();
    for (index, path, is_dir) in entries {
        if is_dir {
            continue;
        }
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let file = parts.last().copied().unwrap_or_default();
        let upper = file.to_ascii_uppercase();
        match parts.as_slice() {
            [p, maker, dir, d, series, f]
                if p.eq_ignore_ascii_case("profili") && d.eq_ignore_ascii_case("dxf") && f.to_ascii_uppercase().ends_with(".DXF") =>
            {
                if brand.is_empty() {
                    brand = clip(maker);
                }
                let code = f.get(..f.len().saturating_sub(4)).unwrap_or_default().trim().to_string();
                let e = Entry { index, path: path.clone(), code };
                found.entry(series.to_string()).or_default().entry(dir.to_string()).or_default().push(e);
            }
            [p, _, _, n, _] if p.eq_ignore_ascii_case("profili") && n.eq_ignore_ascii_case("nod") && upper.ends_with(".NOD") => {
                node_files.push((path.to_ascii_uppercase(), index, path.clone()));
            }
            [p, _, _, s, _, ..] if p.eq_ignore_ascii_case("profili") && s.eq_ignore_ascii_case("str") && upper.ends_with(".STR") => {
                if let Err(why) = z.by_index(index).map_err(|e| e.to_string()).and_then(|f| styles.take(f).map_err(|e| e.to_string())) {
                    report.skip(format!("{path}: {why}"));
                }
            }
            [_] if upper == "ARCHIVE_REQUEST.XML" || upper == "SETUP_MANIFEST.XML" => {
                let text = read_text(&mut z, index, &path, caps, &mut left)?;
                read_names(&text, upper == "ARCHIVE_REQUEST.XML", &mut names, &mut brand);
            }
            [a, _, f] if a.eq_ignore_ascii_case("accessori") && hardware::maker(&extension(f)).is_some() => {
                let stem = f.rsplit_once('.').map_or(*f, |(s, _)| s);
                let maker = hardware::maker(&extension(f)).unwrap_or_default();
                match read_member(&mut z, index, &path, caps.table, &mut left) {
                    Ok(b) => hardware.read(stem, maker, &decode(b)),
                    Err(Budget::Member(why)) => report.skip(why),
                    Err(Budget::Total(e)) => return Err(e),
                }
            }
            [a, _, f] if a.eq_ignore_ascii_case("accessori") && Tables::takes(&extension(f)) => {
                match read_member(&mut z, index, &path, caps.table, &mut left) {
                    Ok(b) => tables.read(&extension(f), &decode(b)),
                    Err(Budget::Member(why)) => report.skip(why),
                    Err(Budget::Total(e)) => return Err(e),
                }
            }
            [_] if upper == "FPP_INSTALLER.XML" => {
                report.ignore("installer script");
                report.notes.push("The archive's installer instructions (FPP_INSTALLER.XML) were ignored: nothing in an archive is run.".into());
            }
            _ => report.ignore(&kind(file)),
        }
    }
    node_files.sort();
    for (_, index, path) in node_files {
        match read_member(&mut z, index, &path, caps.member, &mut left) {
            Ok(b) => {
                if let Err(why) = nodes.read(&b) {
                    report.skip(format!("{path}: {why}"));
                }
            }
            Err(Budget::Member(why)) => report.skip(why),
            Err(Budget::Total(e)) => return Err(e),
        }
    }
    let mut series = Vec::new();
    let mut calcs = Calcs::new();
    for (code, dirs) in found {
        let Some(s) = read_series(&mut z, &code, dirs, &names, caps, &mut left, &mut report, &mut calcs)? else { continue };
        series.push(s);
    }
    if series.is_empty() {
        return Err(FormatError::Corrupt("no profile sections found (expected Profili/<maker>/<system>/Dxf/<series>/<code>.DXF)".into()));
    }
    report.series = series.len();
    report.profiles = series.iter().map(|s| s.profiles.len()).sum();
    let tables::Added { accessories, glass, colours, mut kits, treatments, mut counts } = tables.apply(&mut series, &mut report);
    let taken: BTreeSet<String> = accessories.iter().map(|a| a.code.clone()).chain(kits.iter().map(|k| k.code.clone())).collect();
    let mut skipped = Vec::new();
    let added = hardware.build(&accessories, &taken, &mut skipped);
    for why in skipped {
        report.skip(why);
    }
    let hw = added.counts;
    (counts.hardware_tables, counts.hardware_sets, counts.hardware_kits, counts.hardware_items) = (hw.tables, hw.sets, hw.kits, hw.items);
    (counts.hardware_rows_left_out, counts.hardware_multi_sash) = (hw.rows_left_out, hw.multi_sash);
    kits.extend(added.kits);
    kits.sort_by(|a, b| a.code.cmp(&b.code));
    let hardware_sets = added.sets;
    report.tables = counts;
    let calc = calc_lines::apply(&mut series, &calcs, &nodes);
    report.calc = calc;
    let joints = styles::apply(&mut series, &styles);
    report.joints = joints;
    report.notes.push(format!(
        "From the archive's tables: prices for {} of {} profiles, {} accessories, {} glass types and {} colours, at their mill-finish prices.",
        counts.priced_profiles, report.profiles, counts.accessories, counts.glass, counts.colours
    ));
    report.notes.push(format!(
        "From the archive's use and glazing tables: roles for {} profiles, default profiles for {} series and glazing beads for {}. The defaults are picked, not given by the archive (the first sash and frame by code with a bead for their rebate, a priced one first; the mill-finish colour; the first priced glass a bead holds): check them.",
        counts.roles, counts.defaults, counts.beads
    ));
    report.notes.push(format!(
        "From the archive's glazing accessories (`.PNF`): {} bead rules given what their glazing takes for each light, gaskets measured round the light's glass and accessories by the piece; {} rows left out (optional, on a size range or count by distance, with a length offset, of another kind or of an accessory the archive doesn't list).",
        counts.bead_rules_with_items, counts.glazing_items_left_out
    ));
    report.notes.push(format!(
        "From the archive's kit table: {} kits from their rows of accessories by the piece and of gaskets by the metre measured on the window's height, width, perimeter, three sides or a formula that adds its width and height (`2*L+3*H`); {} of their items only on some sizes or counted by distance (on the window's width, height, perimeter, three sides, first sash's width or a formula of its width and height); {} rows with other gaskets, profiles, formulas or conditions left out. Kits for a series' one-sash casement, tilt-turn or hopper window or one-leaf door were attached to it in {} series, once per sash of that kind: matched by name, or in {} of them by the archive's kit–series links, check them.",
        counts.kits, counts.kit_items_sized, counts.kit_rows_left_out, counts.kit_series, counts.kit_series_linked
    ));
    report.notes.push(format!(
        "From the archive's kit table: {} kit items are profiles cut to length (a drive rod, a track), each piece the window's height, width or a formula of them plus the row's length offset, in the cutting list with square cuts; {} gaskets are cut to the window's size and an offset; {} of those profiles were copied into the series whose kits cut them from the series that has them (most are a range's common profiles). {} kit items are measured on the handle's height (`HND`, `HMAN`), which the archive doesn't give: set it on each window, or they are left out.",
        counts.kit_profile_items, counts.kit_offset_items, counts.kit_profiles_copied, counts.kit_handle_items
    ));
    report.notes.push(format!(
        "From the archive's kit choice groups: {} groups in the kits with {} alternatives between them, {} picked by default. A window takes the picked ones (of a group of exactly one with none picked, the first that fits its size) unless its item picks others.",
        counts.kit_groups, counts.kit_choice_items, counts.kit_choice_picked
    ));
    report.notes.push(format!(
        "From the archive's kit groups (`.KNF`): {} kit rules given {} alternatives between them, the group's other kits for the same window, which an item can take instead; {} series given {} groups of optional kits that take one or none, or any ({} kits between them, those named after the series or linked to it), which an item can add on; {} groups left out (with no kit a series' rule takes or no other kit for the same window, and no kit of a series).",
        counts.kit_group_rules, counts.kit_alternatives, counts.optional_series, counts.optional_groups, counts.optional_kits, counts.kit_groups_left_out
    ));
    report.notes.push(format!(
        "From the profile prices per finish and colour group: {} finishes priced per kg on top of the mill finish (the median over the profiles priced both ways), {} left unpriced; {} colour groups made surface treatments, with {} colours made with them; {} prices of a profile in a finish kept, which price that finish on the profile in place of the rate per kg.",
        counts.priced_finishes, counts.unpriced_finishes, counts.treatments, counts.grouped_colours, counts.finish_prices
    ));
    if counts.hardware_tables > 0 {
        report.notes.push(format!(
            "From the hardware makers' selection tables (`.gu`, `.roto`): {} tables gave {} hardware sets for one-sash casement, tilt-turn and hopper windows, with {} kits (one per hand where the table tells them apart) of {} fittings, each on the sash's height, width and handle height its row gives; {} rows left out (not an accessory of the archive by the piece, or sizes that don't parse) and {} types for two sashes or more. An item takes a set by hand: the tables name no series.",
            counts.hardware_tables, counts.hardware_sets, counts.hardware_kits, counts.hardware_items, counts.hardware_rows_left_out, counts.hardware_multi_sash
        ));
    }
    report.notes.push(format!(
        "From the section drawings' calculation lines: {} drawings have them ({} drawn turned a quarter, {} measured from the extent's far side, where their local frame puts the outer edge), and {} profiles take their face from them: a frame, threshold, sash, door leaf or bottom rail up to the line its light or glass starts at, a mullion or transom between its two lines. The others keep their drawing's extent. {} frames and thresholds have their end line off their outer edge, a Z frame's wing lying outside the window's size, which is measured at that line. From the node files: {} frame–sash nodes in {} files gave {} sashes and bottom rails their overlap ({} of them on the series' default frame or threshold); {} bead and glass nodes gave {} profiles where their glass's edge is, set as their glass bite (how far the glass runs into the profile past the line the face ends at, negative where it stops short of it): through the bead holding it, or from the profile's own glass nodes where no bead holds it (a slide-in sash); {} frame–mullion and frame–transom nodes gave {} mullions and transoms how far they reach into the frame ({} of them on the series' default frame or threshold); {} sash–sash nodes gave {} meeting rules, how two leaves of a sash meet with no mullion between them (a rebated meeting stile, or a cover closing the gap) and the gap they leave.",
        calc.drawings,
        calc.turned,
        calc.from_max,
        calc.faces,
        calc.wings,
        calc.joints,
        calc.node_files,
        calc.overlaps,
        calc.overlaps_default,
        calc.glass_nodes,
        calc.glass_bites,
        calc.divider_nodes,
        calc.engagements,
        calc.engagements_default,
        calc.meeting_nodes,
        calc.meetings
    ));
    if joints.styles + joints.unread > 0 {
        report.notes.push(format!(
            "From the styles' preview drawings: {} of {} styles matched their pieces, and show {} frame, sash and bead profiles mitred at their corners, {} cut square with the horizontals running through and {} with the verticals; the others are mitred.{}",
            joints.matched,
            joints.styles,
            joints.mitred,
            joints.long,
            joints.short,
            if joints.unread > 0 { format!(" {} styles were left unread, past the {} read of them.", joints.unread, size(caps.styles)) } else { String::new() }
        ));
    }
    if joints.cover_pieces > 0 {
        report.notes.push(format!(
            "{} meeting covers in the styles gave {} meeting rules how much shorter than the leaves their cover is cut, a window's as its length formula says and a door's twice that (a door's cover is cut at the top only): unchecked against the incumbent's own lengths, check one by hand.",
            joints.cover_pieces, joints.cover_trims
        ));
    }
    report.notes.push(
        "Profiles the use tables don't list have roles guessed from their descriptions, and every series is marked aluminium: check both.".into(),
    );
    let stem = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = stem.rsplit_once('.').map_or(stem, |(s, _)| s);
    let title = if brand.is_empty() { stem.trim().to_string() } else { brand.clone() };
    let mut id = slug(&title);
    if id.is_empty() {
        id = "imported".into();
    }
    let catalog = Catalog {
        id,
        name: title,
        maker: brand,
        series,
        glass,
        colours,
        accessories,
        kits,
        treatments,
        hardware: hardware_sets,
        ..Catalog::default()
    };
    catalog.validate()?;
    Ok(Import { catalog, report })
}

/// One series from its drawings. A series found in several system folders is read from the
/// preferred one (see [`pick_dir`]); the other copies are reported and skipped.
fn read_series(
    z: &mut zip::ZipArchive<Cursor<&[u8]>>,
    code: &str,
    mut dirs: BTreeMap<String, Vec<Entry>>,
    names: &BTreeMap<String, String>,
    caps: Caps,
    left: &mut u64,
    report: &mut ImportReport,
    calcs: &mut Calcs,
) -> Result<Option<Series>, FormatError> {
    let Some(dir) = pick_dir(code, dirs.keys()) else { return Ok(None) };
    let Some(mut entries) = dirs.remove(&dir) else { return Ok(None) };
    for (other, list) in &dirs {
        report.skip(format!("series {code}: {} drawings in folder {other} skipped (a second copy; {dir} was read)", list.len()));
    }
    entries.sort_by(|a, b| a.code.cmp(&b.code).then(a.path.cmp(&b.path)));
    let mut profiles: Vec<Profile> = Vec::new();
    let mut seen = BTreeSet::new();
    for e in entries {
        if e.code.is_empty() || !seen.insert(e.code.clone()) {
            report.skip(format!("{}: a second drawing for profile {}", e.path, e.code));
            continue;
        }
        if profiles.len() >= limits::MAX_CATALOG_ITEMS {
            report.skip(format!("series {code}: more than {} profiles", limits::MAX_CATALOG_ITEMS));
            break;
        }
        let bytes = match read_member(z, e.index, &e.path, caps.member, left) {
            Ok(b) => b,
            Err(Budget::Member(why)) => {
                report.skip(why);
                continue;
            }
            Err(Budget::Total(err)) => return Err(err),
        };
        match profile(&e.code, &bytes, false) {
            Ok((p, calc, note)) => {
                if let Some(n) = note {
                    report.skip(format!("{}: {n}", e.path));
                }
                if let Some(c) = calc {
                    calcs.insert((code.to_ascii_uppercase(), p.code.to_ascii_uppercase()), c);
                }
                profiles.push(p);
            }
            Err(why) => report.skip(format!("{}: {why}", e.path)),
        }
    }
    if profiles.is_empty() {
        report.skip(format!("series {code}: no usable profile drawings"));
        return Ok(None);
    }
    Ok(Some(Series {
        code: code.to_string(),
        name: names.get(code).cloned().unwrap_or_else(|| code.to_string()),
        material: Material::default(),
        price_kg: 0.0,
        uf: 0.0,
        defaults: Defaults::default(),
        profiles,
        beads: Vec::new(),
        meetings: Vec::new(),
        kits: Vec::new(),
        optional_kits: Vec::new(),
        sash_min: [0.0, 0.0],
        sash_max: [limits::MAX_LENGTH_MM, limits::MAX_LENGTH_MM],
    }))
}

/// The system folder to read a series from: one not starting with `_` (archives keep
/// underscore-prefixed copies of some systems), the one named like the series first, then the
/// first by name.
fn pick_dir<'a>(series: &str, dirs: impl Iterator<Item = &'a String>) -> Option<String> {
    let mut dirs: Vec<&String> = dirs.collect();
    dirs.sort_by_key(|d| (d.starts_with('_'), !d.eq_ignore_ascii_case(series), d.to_ascii_uppercase()));
    dirs.first().map(|d| d.to_string())
}

/// The role a profile's use codes name (8050 frame, 8090 sash, 8060 mullion, 8070 transom, 8130
/// threshold, 8120 bottom rail, 8180 and 8270 glazing bead), as the archive import reads them, or
/// `None` when none of them is a role of FrameCraft's.
pub fn role_of_uses(uses: &std::collections::BTreeSet<u32>) -> Option<Role> {
    setup::named_role(uses)
}

/// The role a profile's description names first (Italian or English), or [`Role::Other`]: the
/// role [`profile_from_dxf`] gives a drawing when [`DxfOptions::role`] gives none.
pub fn role_of_description(description: &str) -> Role {
    guess_role(description)
}

/// How [`profile_from_dxf`] reads a drawing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DxfOptions {
    /// The profile's role; `None`: the one its description names, else [`Role::Other`].
    pub role: Option<Role>,
    /// The section is drawn with its face (the width seen from outside) along x. A drawing with
    /// calculation lines says which way it is drawn itself.
    pub turned: bool,
    /// How [`profiles_from_dxf`] reads a drawing of several sections apart: `Some(true)` one
    /// profile each, `Some(false)` one profile of the whole drawing, `None` one profile each
    /// when at least two of them carry a label that reads as a code, as a supplier's catalogue
    /// sheet does (a drawing without them is one profile drawn in pieces, as an aluminium-wood
    /// profile is with its wooden cover beside it).
    pub split: Option<bool>,
}

/// A profile read from a DXF drawing of its section.
#[derive(Debug, Clone, PartialEq)]
pub struct DxfProfile {
    pub profile: Profile,
    /// The drawing marks its calculation lines, as profile archives' drawings do: the face is
    /// where they put it. Without them it is the drawing's extent across the face.
    pub calc_lines: bool,
    /// What was left out of it.
    pub note: Option<String>,
}

/// Profile `code` from a DXF drawing of its section alone: a supplier's CAD file, or a drawing
/// taken out of a profile archive, in millimetres or in the units its header gives. Its face and
/// depth are the drawing's extent (the face from the calculation lines when the drawing marks
/// them), its section the drawing's outline, its
/// description, bar length and weight from the drawing's attributes when it has them. Everything
/// a node file or a series' tables would give (glass bites, overlaps, prices) is left at zero,
/// to be filled in like any other profile.
pub fn profile_from_dxf(code: &str, bytes: &[u8], options: DxfOptions) -> Result<DxfProfile, FormatError> {
    let code = code.trim();
    if code.is_empty() {
        return Err(FormatError::Drawing("the profile needs a code".into()));
    }
    let mut d = dxf::parse(bytes).map_err(|e| FormatError::Drawing(e.to_string()))?;
    let unit_note = to_mm(&mut d);
    read_dxf_profile(code, &d, options, unit_note)
}

/// The profiles a DXF drawing holds, and what was left out of it.
#[derive(Debug, Clone, PartialEq)]
pub struct DxfSheet {
    pub profiles: Vec<DxfProfile>,
    /// Remarks on the drawing as a whole: its sections, its border, the bits that were no section.
    pub notes: Vec<String>,
}

/// The profiles of a DXF drawing named `stem` (its file's name): one, named `stem`, when it is a
/// profile archive's drawing (it has attributes or calculation lines, as the incumbent's drawings
/// do, one profile a file) or holds one section; one per section when it holds several and
/// [`DxfOptions::split`] says so (by default when labels beside them name at least two), each
/// named by the code in its label, else `stem-1`, `stem-2` … in reading order (rows from the
/// top, each from the left), its description the rest of the label. Lines that make no section
/// (dimensions, arrows) and a sheet's border are left out of a section read apart, and said so.
pub fn profiles_from_dxf(stem: &str, bytes: &[u8], options: DxfOptions) -> Result<DxfSheet, FormatError> {
    let stem = stem.trim();
    if stem.is_empty() {
        return Err(FormatError::Drawing("the profile needs a code".into()));
    }
    let mut d = dxf::parse(bytes).map_err(|e| FormatError::Drawing(e.to_string()))?;
    let unit_note = to_mm(&mut d);
    let Some(bbox) = d.bbox() else { return Err(FormatError::Drawing("the drawing has no lines or arcs".into())) };
    let archive = !d.attributes.is_empty() || calc_lines::calc_of(&d, bbox).is_some();
    let split = match options.split {
        Some(false) => sheet::Split::default(),
        None if archive => sheet::Split::default(),
        _ => sheet::split(&d, JOIN),
    };
    let labelled = split.parts.iter().filter(|p| p.label.as_deref().and_then(sheet::code_of).is_some()).count();
    let mut notes = Vec::new();
    if split.parts.len() > 1 && !options.split.unwrap_or(labelled >= 2) {
        notes.push(format!(
            "the drawing holds {} sections apart and no labels name them: read as one profile (`split` reads one profile each)",
            split.parts.len()
        ));
        return Ok(DxfSheet { profiles: vec![read_dxf_profile(stem, &d, options, unit_note)?], notes });
    }
    if split.border {
        notes.push("a rectangle round the drawing was taken for its border and left out".to_string());
    }
    if split.left_out > 0 && !split.parts.is_empty() {
        notes.push(format!("{} groups of lines with no closed outline (dimensions, arrows) were left out", split.left_out));
    }
    if split.parts.len() <= 1 {
        let whole = split.parts.into_iter().next().map_or(d, |p| p.drawing);
        return Ok(DxfSheet { profiles: vec![read_dxf_profile(stem, &whole, options, unit_note)?], notes });
    }
    notes.insert(0, format!("the drawing holds {} sections, read as one profile each", split.parts.len()));
    let mut profiles = Vec::new();
    let mut used = std::collections::BTreeSet::new();
    for (n, part) in split.parts.into_iter().enumerate() {
        let (mut code, description) = part.label.as_deref().and_then(sheet::code_of).unwrap_or_else(|| (format!("{stem}-{}", n + 1), String::new()));
        let mut k = 2;
        while !used.insert(code.to_ascii_uppercase()) {
            code = format!("{}-{k}", code.trim_end_matches(&format!("-{}", k - 1)));
            k += 1;
        }
        match read_dxf_profile(&code, &part.drawing, options, unit_note.clone()) {
            Ok(mut read) => {
                if !description.is_empty() {
                    read.profile.description = description.chars().take(500).collect();
                    if options.role.is_none() {
                        read.profile.role = guess_role(&read.profile.description);
                    }
                }
                profiles.push(read);
            }
            Err(e) => notes.push(format!("section {} ({code}) left out: {e}", n + 1)),
        }
    }
    if profiles.is_empty() {
        return Err(FormatError::Drawing(notes.join("; ")));
    }
    Ok(DxfSheet { profiles, notes })
}

/// Scales a drawing in other units to millimetres, unless that makes its section implausible
/// (drawings made in millimetres on an inch template say inches): the remark then.
fn to_mm(d: &mut dxf::Drawing) -> Option<String> {
    let (Some(k), Some(bb)) = (d.mm_per_unit.filter(|k| (*k - 1.0).abs() > 1e-9), d.bbox()) else { return None };
    let side = |k: f64| (bb[2] - bb[0]).max(bb[3] - bb[1]) * k;
    if (1.0..=1000.0).contains(&side(k)) {
        d.scale(k);
        None
    } else {
        Some(format!("its header gives {k} mm a unit, which would make it {:.0} mm across: read as millimetres", side(k)))
    }
}

/// Profile `code` from drawing `d`, already in millimetres, with the units remark.
fn read_dxf_profile(code: &str, d: &dxf::Drawing, options: DxfOptions, unit_note: Option<String>) -> Result<DxfProfile, FormatError> {
    let (mut profile, calc, note) = profile_of(code, d, options.turned).map_err(FormatError::Drawing)?;
    let note = match (note, unit_note) {
        (Some(a), Some(b)) => Some(format!("{a}; {b}")),
        (a, b) => a.or(b),
    };
    if let Some(role) = options.role {
        profile.role = role;
    }
    if let Some(c) = &calc {
        calc_lines::face_from(&mut profile, c);
    }
    Ok(DxfProfile { profile, calc_lines: calc.is_some(), note })
}

/// A profile from its section drawing: the profile with its face from the drawing's extent, its
/// calculation lines, and a remark when part of it was left out. A drawing without calculation
/// lines is read with its face along x when `turn`.
fn profile(code: &str, bytes: &[u8], turn: bool) -> Result<(Profile, Option<Calc>, Option<String>), String> {
    let d = dxf::parse(bytes).map_err(|e| e.to_string())?;
    profile_of(code, &d, turn)
}

/// [`profile`] of a drawing already read.
fn profile_of(code: &str, d: &dxf::Drawing, turn: bool) -> Result<(Profile, Option<Calc>, Option<String>), String> {
    let Some(bbox) = d.bbox() else { return Err("the drawing has no lines or arcs".into()) };
    let calc = calc_lines::calc_of(d, bbox);
    // A turned drawing has its face along x: swap the axes, then read it like any other, each axis
    // from the side the drawing's local frame starts it at.
    let turned = calc.map_or(turn, |c| c.turned);
    let [x0, y0, x1, y1] = if turned { [bbox[1], bbox[0], bbox[3], bbox[2]] } else { bbox };
    let (face_from_max, depth_from_max) = calc.map_or((false, false), |c| (c.face_from_max, c.depth_from_max));
    let face = round2(y1 - y0);
    let depth = round2(x1 - x0);
    let from = |v: f64, lo: f64, hi: f64, from_max: bool| round2(if from_max { hi - v } else { v - lo });
    if !(1.0..=1000.0).contains(&face) || !(0.0..=1000.0).contains(&depth) {
        return Err(format!("a section of {face} × {depth} mm is out of range (1–1000 mm)"));
    }
    let description: String = d.attribute("DESC").unwrap_or_default().chars().take(500).collect();
    let bar_length = d
        .attribute("BL01")
        .and_then(|v| v.split(',').next())
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| (100.0..=limits::MAX_LENGTH_MM).contains(v))
        .unwrap_or(6500.0);
    let kg_m = d.attribute("DENS").and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| (0.0..=1000.0).contains(v)).unwrap_or(0.0);
    let mut note = None;
    let mut section: Vec<Vec<[f64; 2]>> = d
        .paths(ARC_TOLERANCE, JOIN)
        .into_iter()
        .map(|p| {
            p.points
                .into_iter()
                .map(|[x, y]| if turned { [y, x] } else { [x, y] })
                .map(|[x, y]| [from(y, y0, y1, face_from_max), from(x, x0, x1, depth_from_max)])
                .collect::<Vec<_>>()
        })
        .filter(|p| p.len() > 1)
        .collect();
    let points: usize = section.iter().map(Vec::len).sum();
    if section.len() > MAX_SECTION_PATHS || points > MAX_SECTION_POINTS {
        note = Some(format!("the section drawing is too detailed ({points} points) and was left out"));
        section.clear();
    }
    let role = guess_role(&description);
    Ok((
        Profile {
            code: code.chars().take(200).collect(),
            description,
            role,
            face,
            wing: 0.0,
            depth,
            glass_bite: 0.0,
            bead_places: Vec::new(),
            glass_seats: Vec::new(),
            rebate: 0.0,
            overlap: 0.0,
            engagement: 0.0,
            joint: Joint::default(),
            bar_length,
            price_m: 0.0,
            kg_m,
            finish_prices: Vec::new(),
            section,
        },
        calc,
        note,
    ))
}

/// The role a profile's description names first (Italian or English), or [`Role::Other`].
fn guess_role(description: &str) -> Role {
    const WORDS: &[(&str, Role)] = &[
        ("telaio", Role::Frame),
        ("frame", Role::Frame),
        ("anta", Role::Sash),
        ("sash", Role::Sash),
        ("montante", Role::Mullion),
        ("mullion", Role::Mullion),
        ("traverso", Role::Transom),
        ("transom", Role::Transom),
        ("fermavetro", Role::Bead),
        ("bead", Role::Bead),
        ("soglia", Role::Threshold),
        ("threshold", Role::Threshold),
        ("zoccolo", Role::BottomRail),
    ];
    let text = description.to_lowercase();
    let mut best: Option<(usize, Role)> = None;
    for &(word, role) in WORDS {
        let Some(at) = word_at(&text, word) else { continue };
        if best.is_none_or(|(b, _)| at < b) {
            best = Some((at, role));
        }
    }
    best.map_or(Role::Other, |(_, r)| r)
}

/// Where `word` first starts a word of `text` (not preceded by a letter or digit).
fn word_at(text: &str, word: &str) -> Option<usize> {
    text.match_indices(word).map(|(i, _)| i).find(|&i| !text.get(..i).and_then(|s| s.chars().next_back()).is_some_and(char::is_alphanumeric))
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// A catalog id from a name: lowercase letters, digits and `-`.
fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 64 {
            break;
        }
    }
    out.trim_end_matches('-').to_string()
}

/// A file's extension, lowercase, without the dot; empty when it has none.
fn extension(file: &str) -> String {
    file.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// How an archive member is counted in the report: its extension, or its name when it has none.
fn kind(file: &str) -> String {
    let lower = file.to_lowercase();
    let k = match lower.rsplit_once('.') {
        Some((_, ext)) if !ext.is_empty() => format!(".{ext}"),
        _ => lower,
    };
    k.chars().take(32).collect()
}

enum Budget {
    /// This member is too large: skip it.
    Member(String),
    /// The archive as a whole unpacks to too much: stop.
    Total(FormatError),
}

fn read_member(z: &mut zip::ZipArchive<Cursor<&[u8]>>, index: usize, path: &str, limit: u64, left: &mut u64) -> Result<Vec<u8>, Budget> {
    let f = z.by_index(index).map_err(|e| Budget::Member(format!("{path}: {e}")))?;
    let too_large = || Budget::Member(format!("{path}: larger than {}, skipped", size(limit)));
    if f.size() > limit {
        return Err(too_large());
    }
    let mut data = Vec::new();
    f.take(limit.saturating_add(1)).read_to_end(&mut data).map_err(|e| Budget::Member(format!("{path}: {e}")))?;
    if data.len() as u64 > limit {
        return Err(too_large());
    }
    *left = left.checked_sub(data.len() as u64).ok_or_else(|| Budget::Total(FormatError::Corrupt("the archive unpacks to too much data".into())))?;
    Ok(data)
}

/// A byte count for the user: whole MiB when it is one, bytes otherwise.
fn size(n: u64) -> String {
    const MIB: u64 = 1024 * 1024;
    if n >= MIB && n.is_multiple_of(MIB) { format!("{} MiB", n / MIB) } else { format!("{n} bytes") }
}

/// Text as UTF-8, else as Latin-1 (which every byte string is).
fn decode(b: Vec<u8>) -> String {
    match String::from_utf8(b) {
        Ok(s) => s,
        Err(e) => e.into_bytes().iter().map(|&b| char::from(b)).collect(),
    }
}

fn read_text(z: &mut zip::ZipArchive<Cursor<&[u8]>>, index: usize, path: &str, caps: Caps, left: &mut u64) -> Result<String, FormatError> {
    match read_member(z, index, path, caps.member, left) {
        Ok(b) => Ok(decode(b)),
        Err(Budget::Member(_)) => Ok(String::new()),
        Err(Budget::Total(e)) => Err(e),
    }
}

/// Series display names (and the maker) from a root manifest: `ARCHIVE_REQUEST.XML`
/// (`<profiles brand serie ext_serie>`) or `SETUP_MANIFEST.XML` (`<Serie name ext_name>`).
fn read_names(xml: &str, request: bool, names: &mut BTreeMap<String, String>, brand: &mut String) {
    let (tag, code, ext) = if request { ("profiles", "serie", "ext_serie") } else { ("serie", "name", "ext_name") };
    for attrs in tags(xml, tag) {
        if let (Some(c), Some(n)) = (attr(&attrs, code), attr(&attrs, ext))
            && !n.trim().is_empty()
        {
            names.entry(c.trim().to_string()).or_insert_with(|| clip(&n));
        }
        if brand.is_empty()
            && let Some(b) = attr(&attrs, "brand")
        {
            *brand = clip(&b);
        }
    }
}

/// A name from a manifest, trimmed and cut to a sensible length.
fn clip(s: &str) -> String {
    s.trim().chars().take(200).collect()
}

/// The attribute lists of every `<tag …>` element in `xml` (tag names compared ignoring case).
fn tags(xml: &str, tag: &str) -> Vec<String> {
    let lower = xml.to_ascii_lowercase();
    let open = format!("<{}", tag.to_ascii_lowercase());
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = lower.get(from..).and_then(|s| s.find(&open)) {
        let start = from + at + open.len();
        from = start;
        // `<serie` must not match `<series`.
        if !lower.get(start..).and_then(|s| s.chars().next()).is_some_and(|c| c.is_whitespace() || c == '/' || c == '>') {
            continue;
        }
        let end = lower.get(start..).and_then(|s| s.find('>')).map_or(lower.len(), |e| start + e);
        out.push(xml.get(start..end).unwrap_or_default().to_string());
        from = end;
        if out.len() >= 10_000 {
            break;
        }
    }
    out
}

/// The value of attribute `name` in an element's attribute list, entities decoded.
fn attr(attrs: &str, name: &str) -> Option<String> {
    let mut rest = attrs;
    loop {
        let eq = rest.find('=')?;
        let key = rest.get(..eq)?.trim().rsplit(char::is_whitespace).next().unwrap_or_default();
        let after = rest.get(eq + 1..)?.trim_start();
        let quote = after.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let body = after.get(1..)?;
        let close = body.find(quote)?;
        let value = body.get(..close)?;
        if key.eq_ignore_ascii_case(name) {
            return Some(value.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&"));
        }
        rest = body.get(close + 1..)?;
    }
}

#[cfg(test)]
#[path = "fpz_calc_lines_tests.rs"]
mod calc_lines_tests;
#[cfg(test)]
#[path = "fpz_styles_tests.rs"]
mod styles_tests;

#[cfg(test)]
#[path = "fpz_sheet_tests.rs"]
mod sheet_tests;
#[cfg(test)]
#[path = "fpz_tests.rs"]
mod tests;
