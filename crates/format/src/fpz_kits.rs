//! An archive's accessory kits (`.kit`): one row per kit item, as maker; kit name; description;
//! ; ; item kind (1 an accessory by the piece; others are gaskets, profiles and so on); maker;
//! series; code; description; quantity; …; a quantity formula in the fourteenth field; and size
//! conditions and a count by distance further on.
//!
//! FrameCraft takes a kit's rows of
//!
//! - accessories by the piece (kind 1) with no formula, whose code is a piece accessory of the
//!   catalog;
//! - gaskets (kind 4) by the metre, measured on the window by the code in the thirteenth field:
//!   `1` its height `H`, `2` its width `L`, `3` its perimeter `2L+2H`, `4` three sides `2H+L`, or
//!   `5` a formula in the fourteenth field that adds `L` and `H`, each times a number
//!   (`2*L+3*H`, `2H+L`, `H`, either case, spaces allowed). Lengths are in mm and the quantity
//!   field multiplies them. Under codes 1 to 4 the formula field is ignored: archives often leave
//!   an old formula there;
//! - profiles cut to length (kind 10: drive rods, tracks, a sliding sash's interlock), whose code
//!   is a profile of one of the archive's series: the quantity is a number of pieces, each as long
//!   as the size the thirteenth field names, read as a condition's size below (`1` the height, `2`
//!   the width, `5` a formula such as `(H-312)/2` or `L+43-238`).
//!
//! A row's length offset (field 17, mm) adds to each piece of a profile, and to each run of a
//! gasket, which is then counted as that many runs (a gasket round the window less 40 mm): an
//! archive writes `L+43-238` with no offset and `L-238` with 43 for the same piece. A profile
//! row's profile is most often in a series common to a range (the drive rods of all its
//! tilt-turns), the one the row names in field 8, so it is copied from there into each series that
//! takes the kit, with no role of its own.
//!
//! The codes were read off the archives: across them, the code-3 gaskets of a kit are counted
//! once whatever the number of sashes, the code-1 gaskets once more per extra sash (the meeting
//! stiles), code 2 holds thresholds and brushes, and code-4 rows mostly still carry `2H+L`. The
//! window's outer size stands in for the part of it the incumbent measures (a sash, the glass).
//!
//! Such a row may hang on the window's size, the incumbent's two ways (its manual's "range" and
//! "distance" systems):
//!
//! - up to eight size conditions, each a size and a range it must be in, both ends included (the
//!   row counts only when all hold): a code, a minimum and a maximum in fields 24, 27 and 28 for
//!   the first, 33, 31 and 32 for the second, and from field 48 on, every sixth field, for the
//!   others (minimum and maximum just before it). The size codes are those of the gaskets, plus
//!   `101` for the width of the first sash; under `5` the size is a formula, in field 16 for the
//!   first condition, 30 for the second and three fields before the code for the others;
//! - a count by distance: one for every whole distance in field 25 along a size whose code is in
//!   field 82 (a formula in field 81 under `5`), never fewer than the row's quantity and, when
//!   field 26 is set, never more than it.
//!
//! A size formula is a sum or difference of numbers and of `L`, `H` and `P` (the perimeter),
//!   each times or divided by a number, with brackets (`L/2+45`, `(4*L)+130`, `H-300`). It may
//!   name the handle's height (`HND`, `HMAN`) and the outer box's width and height (`LBOX`,
//!   `HBOX`, the window's outer size: a sliding frame's track is `LBOX-98`). It may name the
//!   size of the sash the kit is fitted to, as the opening's size and the first sash's share of
//!   it (`O1`) with the profiles' overlap `AE` on both sides (`H+AE+AE` its height, `L+AE+AE` and
//!   `O1+AE+AE` its width, `(O1+AE+AE)/2-154` a drive rod, `H+AE+AE-HND` the rod above the
//!   handle). The whole distances are rounded down: suppliers write a row's distance as
//!   `2*L+4*H+2000` over 2000 mm to round it up, which only makes sense on that reading. A
//!   sash's width is its outer width (the incumbent measures it at the hardware groove by
//!   default).
//!
//! Rows on other conditions (a sash's weight or another sash's width, which profiles or tracks a
//! sliding window has, other formula variables such as the other sashes' widths `O2`…, `AE`
//! other than twice for each side, `SX`, a range with no size), a distance with no size, an
//! offset on a piece accessory, gaskets measured some other way (on the sash) and profiles cut
//! to a formula that isn't read are counted and left out, and a kit with none of its rows taken
//! is not kept. Rows with no
//! condition and no distance add up by accessory; the others each stay an item of their own.
//!
//! A row may be one of a kit's choice group's alternatives (the incumbent's optional kits and
//! fittings: a handle in one of two finishes, corner cleats or a welded corner), named by the
//! group's id in field 39 and picked by default when field 35 is `1`. The groups are listed in the
//! archive's `.kgo` table, one per row: name; how many to pick (`0` exactly one, `1` one or none,
//! `2` any); id. A group the table doesn't list takes any, named by field 36. Such a row stays an
//! item of its own, and two groups of one kit with the same name are told apart by a number.
//!
//! Archives don't say which kit a window takes; the incumbent's styles name it. Kits are named
//! after their series and window, though (`<series> 1ANTA FIN`, `<series>_FIN 1 ANTA`, `<series>
//! 1AR`, `<series> VASISTAS …`, `<series> 1ANTA PORTA INT`), so a series gets one kit rule each
//! for a side-hung casement, a tilt-turn, a hopper sash and a one-leaf door: the shortest kit name
//! with the series' code and that one-sash window, once per sash of that kind. An inward door's
//! kit comes before an outward one's (`EST`), and a double-action door's (`VENTOLA`) and a French
//! window's (`PF`) are not taken. Nor is a sliding window's kit, by its name (`SCORREVOLE`, `ALZ`,
//! `BINARIO`, a count of tracks such as `1B`) or by its description (`… scorrevole …`, `alzante`,
//! `1 binario`), a kit that handles a sash's sizing errors
//! (`ERRORI`), a handle's kit (`MARTELLINA 1A IN`), a sash's transmission rods' (`PSCUDO 1A -
//! ASTE`), or a kit named after another series whose code
//! starts with this one's (`DSLIDE_PA80 1 ANTA` is not series `DSLIDE`'s). A kit named like a
//! casement's but described as a door's (`Porta 1 anta…`) is the door's, and one described as a
//! tilt-turn's (`1 anta ribalta`) is neither. `1AB` is a side-hung sash (*1 anta battente*).
//!
//! The older archives cut a series' code to eight characters (`AL_CONCE`, `PNT75TTH`) while its
//! kits keep the whole name (`AL-CONCEPT 1AB`, `PNT75TTHI 1AR`). So a kit whose first word starts
//! with a code of eight characters (`_` and `-` alike) and goes on is that series' as well, read
//! from the words after that first word, when no other series' code as long or longer fits it
//! (`AL-CONCEPT 1AR` is not series `AL`'s); a kit named by the code itself comes first. A shorter
//! code is a whole name: `PNT50PI 1ANTA` is not `PNT50P`'s.
//!
//! Some makers name their kits after a hardware line instead (`PLANET 1ANTA FIN`) and list the
//! series each kit is for in the `.KPS` table, one row per kit and series: maker; kit name; id;
//! series code. A series none of whose kits is named for a window takes one the table links to
//! it, read the same way from its whole name, a described one first. A lock's kit (`SERRATURA 1
//! ANTA`) is no window's, nor, as a French window's, one named `PORTA/FINESTRA`.
//!
//! The `.KNF` table puts kits in kit groups (the incumbent's "gruppi kit"), one row per kit:
//! maker; kit name; the group's id in the `.kgo` table (empty or `0` for none). A window takes
//! one kit of a group whose `.kgo` row picks exactly one (`0`): the incumbent's style names it,
//! and FrameCraft's series rule names the one its name gives. So a series' kit rule whose kit is
//! in such a group takes the group's other kits as its alternatives, in the table's order, an
//! item picking one instead (`position.swapKit`). Of them, it keeps the imported kits for the
//! same window, read as the rule's kit was (by the words after the series' code, or the whole name
//! when the kit is named after no series, then its description), except that a mounting variant
//! (`SCOMPARSA` concealed hinges, a `MONOBLOCCO` frame) stays its window's kit. A kit for another
//! window, for two sashes or more (`2ANTE`, `2 A`), for a sliding window or named after another
//! series is left out. The archives' kit–series links leave out kits their own groups offer, so
//! they are not checked here.
//!
//! A group of another kind (`1` one or none, `2` any) holds add-ons: a lock, a handle, an
//! anti-burglary set, a gasket on three sides or four. They are the series' optional kits (the
//! incumbent asks for them when a style goes into a job), none taken unless the item picks one
//! (`position.pickOptionalKit`). A series is offered a group's imported kits that are named after
//! it (by its code or the longer name the code was cut from, and not after a longer code that
//! starts with its own) or that the `.KPS` table links to it, other than its own rules' kits and
//! their alternatives; the archives name most add-ons after their series, and link the shared
//! ones (a gasket kit of a whole range). A group of exactly one that no rule's kit is in is still
//! left out: which window it is for is not read.

use std::collections::{BTreeMap, BTreeSet};

use framecraft_catalog::{
    Accessory, Applies, Kit, KitAlternatives, KitChoice, KitDim, KitEvery, KitItem, KitRange, KitRule, MAX_KIT_ALTERNATIVES, MAX_KIT_CONDITIONS,
    MAX_KIT_FACTOR, MAX_KIT_SIZE, MAX_OPTIONAL_GROUPS, OptionalKits, Pick, Profile, Qty, Role, Series, Unit,
};
use framecraft_geom::limits;

use super::clip;

/// A row's size conditions: the fields (from 0) of each one's code, minimum, maximum and formula.
const CONDITIONS: [(usize, usize, usize, usize); MAX_KIT_CONDITIONS] =
    [(23, 26, 27, 15), (32, 30, 31, 29), (47, 45, 46, 44), (53, 51, 52, 50), (59, 57, 58, 56), (65, 63, 64, 62), (71, 69, 70, 68), (77, 75, 76, 74)];

/// A row's count by distance: the fields of the distance, the most, the size's code and formula.
const DISTANCE: (usize, usize, usize, usize) = (24, 25, 81, 80);

/// A row's length offset (mm), added to each piece a profile or gasket row cuts.
const OFFSET: usize = 16;

/// A row's choice group: whether it is picked by default, the group's name and its id.
const CHOICE: (usize, usize, usize) = (34, 35, 38);

/// The choice group a row names: its id, the name the row gives it and whether the row is
/// picked by default.
struct RawChoice {
    id: String,
    name: String,
    default: bool,
}

/// A kit as its rows give it.
struct Raw {
    description: String,
    items: Vec<(KitItem, Option<RawChoice>)>,
    /// Where the item later plain rows of an accessory add to is, by its code and whether it is
    /// a length.
    plain: BTreeMap<(String, bool), usize>,
}

/// The kits the `.KPS` table lists for each series: kit names by series code, upper case.
pub(super) type Links = BTreeMap<String, BTreeSet<String>>;

/// The series a kit's profile row names (field 8), upper case, by kit name and profile code: the
/// first row's.
pub(super) type Sources = BTreeMap<(String, String), String>;

/// The kit groups of the `.KNF` table, with the `.kgo` table's names and counts.
#[derive(Default)]
pub(super) struct KitGroups {
    /// Each kit's group id, by kit name upper case: the first row naming the kit.
    of: BTreeMap<String, String>,
    /// Each group's kits in the table's order, upper case, by id.
    members: BTreeMap<String, Vec<String>>,
    /// The groups the `.kgo` table lists: name and how many to pick, by id.
    listed: BTreeMap<String, (String, Pick)>,
}

/// The kit rows of an archive.
#[derive(Default)]
pub(super) struct Kits {
    by_name: BTreeMap<String, Raw>,
    /// The choice groups the `.kgo` table lists: name and how many to pick, by id.
    groups: BTreeMap<String, (String, Pick)>,
    /// The kit groups the `.KNF` table lists.
    kit_groups: KitGroups,
    links: Links,
    /// How many links `links` holds, capped at the catalog's limit.
    linked: usize,
    sources: Sources,
    /// Rows that are not taken.
    pub(super) left_out: usize,
}

/// What the kits' choice groups came to, for the report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct ChoiceCounts {
    /// Choice groups, counted once per kit.
    pub groups: usize,
    /// Items in them.
    pub items: usize,
    /// Of those, items picked by default.
    pub picked: usize,
}

fn zero(s: &str) -> bool {
    s.is_empty() || super::tables::num(s).is_some_and(|v| v == 0.0)
}

/// A number field, an empty one 0; `None` when it isn't a number.
fn value(s: &str) -> Option<f64> {
    if s.trim().is_empty() { Some(0.0) } else { super::tables::num(s) }
}

impl Kits {
    /// Reads one row; false when it has no kit name, item code or usable quantity.
    pub(super) fn row(&mut self, f: &[&str]) -> bool {
        let field = |i: usize| f.get(i).copied().unwrap_or_default();
        let (name, code) = (clip(field(1)), clip(field(8)));
        let qty = super::tables::num(field(10)).filter(|q| (0.0..=f64::from(limits::MAX_QTY)).contains(q));
        let (Some(qty), false, false) = (qty, name.is_empty(), code.is_empty()) else { return false };
        let kind = field(5);
        let piece = kind == "1" && field(13).is_empty();
        let length = if kind == "4" { measure(field(12), field(13)) } else { None };
        let profile = kind == "10";
        let cut = cut(kind, length, field(12), field(13), field(OFFSET));
        // A length offset is read on a gasket's and a profile's length, and not on a piece.
        let offset = zero(field(OFFSET)) || cut.is_some();
        let when = conditions(&field);
        let every = distance(&field);
        let room = self.by_name.contains_key(&name) || self.by_name.len() < limits::MAX_CATALOG_ITEMS;
        let taken = piece || length.is_some() || (profile && cut.is_some());
        let (Some(when), Some(every), true, true, true, true) = (when, every, offset, taken, qty > 0.0, room) else {
            self.left_out += 1;
            return true;
        };
        if profile && self.sources.len() < limits::MAX_CATALOG_ITEMS {
            self.sources.entry((name.clone(), code.clone())).or_insert_with(|| clip(field(7)).to_uppercase());
        }
        let kit = self.by_name.entry(name).or_insert_with(|| Raw { description: clip(field(2)), items: Vec::new(), plain: BTreeMap::new() });
        let (default, group, id) = CHOICE;
        let id = clip(field(id));
        let choice = (!id.is_empty() && id != "0").then(|| RawChoice { id, name: clip(field(group)), default: field(default) == "1" });
        let steady = when.is_empty() && every.is_none() && choice.is_none() && cut.is_none();
        let merge = if steady { kit.plain.get(&(code.clone(), length.is_some())).copied() } else { None };
        if let Some(i) = merge.filter(|i| *i < kit.items.len()) {
            let Some((item, _)) = kit.items.get_mut(i) else { return true };
            match length {
                Some((w, h)) => (item.width, item.height) = ((item.width + qty * w).min(MAX_KIT_FACTOR), (item.height + qty * h).min(MAX_KIT_FACTOR)),
                None => item.qty = (item.qty + qty).min(f64::from(limits::MAX_QTY)),
            }
            return true;
        }
        if kit.items.len() >= limits::MAX_CATALOG_ITEMS {
            self.left_out += 1;
            return true;
        }
        let mut item = match (cut, length) {
            (Some(c), _) if profile => KitItem::pieces(code.clone(), qty, c),
            // Each run of the gasket is cut to the offset length: `qty` of them.
            (Some(c), _) => KitItem { cut: Some(c), ..KitItem::each(code.clone(), qty) },
            // A plain length takes its quantity into its factors, so later rows add to them.
            (None, Some((w, h))) if every.is_none() => {
                KitItem::length(code.clone(), 1.0, (qty * w).min(MAX_KIT_FACTOR), (qty * h).min(MAX_KIT_FACTOR))
            }
            (None, Some((w, h))) => KitItem::length(code.clone(), qty, w, h),
            (None, None) => KitItem::each(code.clone(), qty),
        };
        (item.when, item.every) = (when, every);
        if steady {
            kit.plain.insert((code, length.is_some()), kit.items.len());
        }
        kit.items.push((item, choice));
        true
    }

    /// Reads one row of the `.kgo` table: a choice group's name, how many to pick and id; false
    /// when it has no id or an unknown count. A group listed twice keeps its first row.
    pub(super) fn group(&mut self, f: &[&str]) -> bool {
        let field = |i: usize| f.get(i).copied().unwrap_or_default();
        let (name, id) = (clip(field(0)), clip(field(2)));
        let pick = match field(1) {
            "0" => Pick::One,
            "1" => Pick::UpToOne,
            "2" => Pick::Any,
            _ => return false,
        };
        if id.is_empty() || id == "0" {
            return false;
        }
        if self.groups.len() < limits::MAX_CATALOG_ITEMS {
            self.groups.entry(id).or_insert((name, pick));
        }
        true
    }

    /// Reads one row of the `.KPS` table: maker; kit name; id; a series the kit is for. False when
    /// it names no kit or no series.
    pub(super) fn link(&mut self, f: &[&str]) -> bool {
        let field = |i: usize| f.get(i).copied().unwrap_or_default();
        let (kit, series) = (clip(field(1)), clip(field(3)).to_uppercase());
        if kit.is_empty() || series.is_empty() {
            return false;
        }
        if self.linked < limits::MAX_CATALOG_ITEMS && self.links.entry(series).or_default().insert(kit) {
            self.linked += 1;
        }
        true
    }

    /// The kit–series links read so far, taken out.
    pub(super) fn take_links(&mut self) -> Links {
        std::mem::take(&mut self.links)
    }

    /// Reads one row of the `.KNF` table: maker; kit name; the id of the kit group it is in.
    /// False when it names no kit; a kit in no group (an empty id or `0`) is skipped. A kit listed
    /// twice stays in its first group.
    pub(super) fn member(&mut self, f: &[&str]) -> bool {
        let field = |i: usize| f.get(i).copied().unwrap_or_default();
        let (kit, id) = (clip(field(1)).to_uppercase(), clip(field(2)));
        if kit.is_empty() {
            return false;
        }
        let g = &mut self.kit_groups;
        if id.is_empty() || id == "0" || g.of.contains_key(&kit) || g.of.len() >= limits::MAX_CATALOG_ITEMS {
            return true;
        }
        let members = g.members.entry(id.clone()).or_default();
        if members.len() < MAX_KIT_ALTERNATIVES {
            members.push(kit.clone());
            g.of.insert(kit, id);
        }
        true
    }

    /// The series the profile rows read so far name, taken out.
    pub(super) fn take_sources(&mut self) -> Sources {
        std::mem::take(&mut self.sources)
    }

    /// The kit groups read so far, taken out, with the `.kgo` table's names and counts.
    pub(super) fn take_kit_groups(&mut self) -> KitGroups {
        let mut g = std::mem::take(&mut self.kit_groups);
        g.listed.clone_from(&self.groups);
        g
    }

    /// The kits whose rows name an accessory of the catalog in the unit they count it in (pieces,
    /// or metres for a length) or one of the archive's `profiles` cut to length, sorted by code.
    /// A kit named like an accessory is left out (a kit rule names either).
    pub(super) fn build(self, accessories: &[Accessory], profiles: &BTreeSet<&str>) -> (Vec<Kit>, ChoiceCounts) {
        let unit_of = |u: Unit| -> BTreeSet<&str> { accessories.iter().filter(|a| a.unit == u).map(|a| a.code.as_str()).collect() };
        let (pieces, metres) = (unit_of(Unit::Piece), unit_of(Unit::Metre));
        let all: BTreeSet<&str> = accessories.iter().map(|a| a.code.as_str()).collect();
        let groups = &self.groups;
        let mut counts = ChoiceCounts::default();
        let kits = self
            .by_name
            .into_iter()
            .filter(|(code, _)| !all.contains(code.as_str()))
            .filter_map(|(code, raw)| {
                let fits = |(i, _): &(KitItem, Option<RawChoice>)| {
                    let code = i.accessory.as_str();
                    if i.profile {
                        profiles.contains(code)
                    } else if i.cut.is_some() || i.width != 0.0 || i.height != 0.0 {
                        metres.contains(code)
                    } else {
                        pieces.contains(code)
                    }
                };
                // A group's name in this kit, by its id.
                let mut names: BTreeMap<String, String> = BTreeMap::new();
                let mut items: Vec<KitItem> = raw
                    .items
                    .into_iter()
                    .filter(fits)
                    .map(|(mut item, choice)| {
                        if let Some(c) = choice {
                            let (listed, pick) = groups.get(&c.id).map_or(("", Pick::Any), |(n, p)| (n.as_str(), *p));
                            let group = match names.get(&c.id) {
                                Some(n) => n.clone(),
                                None => {
                                    let base = [listed, c.name.as_str()].into_iter().find(|n| !n.is_empty()).unwrap_or("Choice").to_string();
                                    let taken = |n: &String| names.values().any(|v| v == n);
                                    let mut name = base.clone();
                                    let mut k = 2;
                                    while taken(&name) {
                                        name = format!("{base} {k}");
                                        k += 1;
                                    }
                                    names.insert(c.id, name.clone());
                                    name
                                }
                            };
                            item.choice = Some(KitChoice { group, pick, default: c.default, option: String::new() });
                        }
                        item
                    })
                    .collect();
                // Stable: the items outside any group by accessory, each one's rows in the archive's
                // order, then the groups' alternatives in the archive's order (a group of exactly
                // one with none picked takes its first that fits).
                items.sort_by(|a, b| match (&a.choice, &b.choice) {
                    (None, None) => a.accessory.cmp(&b.accessory),
                    (x, y) => x.is_some().cmp(&y.is_some()),
                });
                counts.groups += names.len();
                for c in items.iter().filter_map(|i| i.choice.as_ref()) {
                    counts.items += 1;
                    counts.picked += usize::from(c.default);
                }
                (!items.is_empty()).then_some(Kit { code, description: raw.description, items })
            })
            .collect();
        (kits, counts)
    }
}

/// Copies into each series the profiles its kits cut to length that it lacks (its kit rules'
/// kits, their alternatives and its optional kits), with no role of the window's own
/// ([`Role::Other`]): the archives keep most of them, drive rods and tracks, in a series common to
/// a range. Each comes from the series the kit's row names, else from the first that has it (two
/// series may draw a code differently). A series' own profile of that code stays. Returns how
/// many were copied.
pub(super) fn copy_profiles(series: &mut [Series], kits: &[Kit], sources: &Sources) -> usize {
    let cut: BTreeMap<&str, Vec<&str>> = kits
        .iter()
        .map(|k| (k.code.as_str(), k.items.iter().filter(|i| i.profile).map(|i| i.accessory.as_str()).collect::<Vec<_>>()))
        .filter(|(_, p)| !p.is_empty())
        .collect();
    if cut.is_empty() {
        return 0;
    }
    let all: &[Series] = series;
    let find = |kit: &str, code: &str| -> Option<Profile> {
        let has = |s: &&Series| s.profiles.iter().any(|p| p.code == code);
        let named = sources.get(&(kit.to_string(), code.to_string())).and_then(|n| all.iter().find(|s| s.code.eq_ignore_ascii_case(n)));
        let from = named.filter(has).or_else(|| all.iter().find(has))?;
        from.profiles.iter().find(|p| p.code == code).map(|p| Profile { role: Role::Other, ..p.clone() })
    };
    let mut copies: Vec<(usize, Profile)> = Vec::new();
    for (i, s) in all.iter().enumerate() {
        let rules = s.kits.iter().flat_map(|r| std::iter::once(&r.accessory).chain(r.alternatives.iter().flat_map(|a| &a.kits)));
        let mut taken: BTreeSet<&str> = BTreeSet::new();
        for kit in rules.chain(s.optional_kits.iter().flat_map(|g| &g.kits)) {
            for code in cut.get(kit.as_str()).into_iter().flatten().copied() {
                if s.profiles.iter().any(|p| p.code == code) || !taken.insert(code) {
                    continue;
                }
                copies.extend(find(kit, code).map(|p| (i, p)));
            }
        }
    }
    let mut copied = 0;
    for (i, p) in copies {
        let Some(s) = series.get_mut(i).filter(|s| s.profiles.len() < limits::MAX_CATALOG_ITEMS) else { continue };
        s.profiles.push(p);
        copied += 1;
    }
    copied
}

/// A row's size conditions; `None` when one of them is not read.
fn conditions<'a>(field: &impl Fn(usize) -> &'a str) -> Option<Vec<KitRange>> {
    let mut when = Vec::new();
    for (code, min, max, formula) in CONDITIONS {
        let (code, min, max) = (field(code).trim(), value(field(min))?, value(field(max))?);
        if code.is_empty() || code == "0" {
            // An empty slot; a range with no size is not read.
            if min != 0.0 || max != 0.0 {
                return None;
            }
            continue;
        }
        let of = size(code, field(formula))?;
        let (min, max) = (min.max(-MAX_KIT_SIZE), max.min(MAX_KIT_SIZE));
        if (min == 0.0 && max == 0.0) || min > max {
            return None;
        }
        when.push(KitRange { of, min, max });
    }
    Some(when)
}

/// A row's count by distance: `Some(None)` when it has none, `None` when it is not read.
fn distance<'a>(field: &impl Fn(usize) -> &'a str) -> Option<Option<KitEvery>> {
    let (mm, most, code, formula) = DISTANCE;
    let mm = value(field(mm))?;
    if mm == 0.0 {
        return Some(None);
    }
    let code = field(code).trim();
    let max = value(field(most))?;
    if code.is_empty() || code == "0" || !(1.0..=limits::MAX_LENGTH_MM).contains(&mm) || !(0.0..=f64::from(limits::MAX_QTY)).contains(&max) {
        return None;
    }
    Some(Some(KitEvery { of: size(code, field(formula))?, mm, max: max.floor() }))
}

/// The size a condition or distance code names (and `formula` under code 5).
fn size(code: &str, formula: &str) -> Option<KitDim> {
    match code.trim() {
        "1" => Some(KitDim::HEIGHT),
        "2" => Some(KitDim::WIDTH),
        "3" => Some(KitDim { width: 2.0, height: 2.0, ..KitDim::default() }),
        "4" => Some(KitDim { width: 1.0, height: 2.0, ..KitDim::default() }),
        "5" => self::formula(formula),
        "101" => Some(KitDim::SASH),
        _ => None,
    }
}

/// The length of each piece a row cuts ([`KitItem::cut`]), with the row's length `offset` (mm)
/// added: of a profile (kind 10), the size its measure `code` names, as a condition's does (`1`
/// the height, `2` the width, `5` a `formula`, constants and differences allowed); of a gasket
/// with an offset (kind 4), its `length` factors. `None` for a gasket with no offset, any other
/// kind, an offset that isn't a number and a length out of bounds; the first sash's width (`101`)
/// is a condition's size only.
fn cut(kind: &str, length: Option<(f64, f64)>, code: &str, formula: &str, offset: &str) -> Option<KitDim> {
    let offset = value(offset)?;
    let d = match kind {
        "10" if code.trim() != "101" => size(code, formula)?,
        "4" if offset != 0.0 => {
            let (width, height) = length?;
            KitDim { width, height, ..KitDim::default() }
        }
        _ => return None,
    };
    let mm = d.mm + offset;
    (mm.is_finite() && mm.abs() <= MAX_KIT_SIZE).then_some(KitDim { mm: mm + 0.0, ..d })
}

/// The width and height factors of a gasket measured by `code` (and by `formula` under code 5).
pub(super) fn measure(code: &str, formula: &str) -> Option<(f64, f64)> {
    match code.trim() {
        "1" => Some((0.0, 1.0)),
        "2" => Some((1.0, 0.0)),
        "3" => Some((2.0, 2.0)),
        "4" => Some((1.0, 2.0)),
        "5" => linear(formula),
        _ => None,
    }
}

/// The width and height factors of a length formula that adds `L` and `H` (or `LBOX` and
/// `HBOX`), each times a number (`2*L+3*H`, `2H+L`, ` h`, `2*LBOX+4*HBOX`); `None` for any other
/// formula (one on the handle's height or on the sash, `L+AE+AE`).
pub(super) fn linear(formula: &str) -> Option<(f64, f64)> {
    let d = self::formula(formula)?;
    let (w, h) = (d.width, d.height);
    (d.mm == 0.0
        && d.handle == 0.0
        && d.sash == 0.0
        && d.sash_height == 0.0
        && w >= 0.0
        && h >= 0.0
        && (w > 0.0 || h > 0.0)
        && w <= MAX_KIT_FACTOR
        && h <= MAX_KIT_FACTOR)
        .then_some((w, h))
}

/// The longest formula read, and the deepest brackets.
const MAX_FORMULA: usize = 64;
const MAX_DEPTH: usize = 8;

/// A size formula: sums and differences of numbers and of `L` (the width), `H` (the height), `P`
/// (the perimeter), `LBOX` and `HBOX` (the outer box's width and height), `O1` (the first sash's
/// width), `AE` (the profiles' overlap) and the handle's height, each times or divided by numbers,
/// with brackets; either case, spaces allowed, a decimal point or comma, `2H` for `2*H`
/// (`L/2+45`, `(4*L)+130`, `2*L+5*H+2000`, `LBOX-98`, `H-HMAN-215`, `(O1+AE+AE)/2`). The handle's
/// height is a variable the incumbent asks for when a window goes into a job, named `HND` by its
/// manual and `HMAN` by some archives. A formula with `AE` or `O1` is on the sash the kit is
/// fitted to (`Terms::dim`). `None` for any other formula (another variable: `O2`, `SX`), one
/// that multiplies two sizes or divides by one or by zero, and one with a factor or constant out
/// of bounds.
pub(super) fn formula(text: &str) -> Option<KitDim> {
    let t: Vec<char> = text.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_uppercase).collect();
    if t.is_empty() || t.len() > MAX_FORMULA {
        return None;
    }
    let mut p = Parser { t: &t, at: 0 };
    let d = p.sum(0)?.dim()?;
    let factors = [d.width, d.height, d.sash, d.sash_height, d.handle];
    let ok = p.at == t.len() && factors.iter().all(|v| v.is_finite() && v.abs() <= MAX_KIT_FACTOR) && d.mm.is_finite() && d.mm.abs() <= MAX_KIT_SIZE;
    // `+ 0.0` turns a -0 into 0.
    ok.then_some(KitDim {
        width: d.width + 0.0,
        height: d.height + 0.0,
        sash: d.sash + 0.0,
        sash_height: d.sash_height + 0.0,
        handle: d.handle + 0.0,
        mm: d.mm + 0.0,
    })
}

/// A formula's terms as read, before they are told apart: the opening's width `L` and height `H`,
/// the outer box's `LBOX` and `HBOX`, the first sash's width `O1`, the profiles' `AE`, the
/// handle's height and millimetres.
#[derive(Debug, Clone, Copy, Default)]
struct Terms {
    l: f64,
    h: f64,
    lbox: f64,
    hbox: f64,
    o1: f64,
    ae: f64,
    handle: f64,
    mm: f64,
}

impl Terms {
    const fn mm(mm: f64) -> Terms {
        Terms { l: 0.0, h: 0.0, lbox: 0.0, hbox: 0.0, o1: 0.0, ae: 0.0, handle: 0.0, mm }
    }

    fn all(&self) -> [f64; 8] {
        [self.l, self.h, self.lbox, self.hbox, self.o1, self.ae, self.handle, self.mm]
    }

    fn constant(&self) -> bool {
        self.all().iter().take(7).all(|v| *v == 0.0)
    }

    fn finite(&self) -> bool {
        self.all().iter().all(|v| v.is_finite())
    }

    fn times(self, k: f64) -> Terms {
        let [l, h, lbox, hbox, o1, ae, handle, mm] = self.all().map(|v| v * k);
        Terms { l, h, lbox, hbox, o1, ae, handle, mm }
    }

    fn plus(&self, k: f64, e: &Terms) -> Terms {
        let (a, b) = (self.all(), e.all());
        let [l, h, lbox, hbox, o1, ae, handle, mm] = std::array::from_fn(|i| a.get(i).copied().unwrap_or(0.0) + k * b.get(i).copied().unwrap_or(0.0));
        Terms { l, h, lbox, hbox, o1, ae, handle, mm }
    }

    /// The size the terms name. `AE` is a value of the opening's profiles, and the archives add
    /// it on both sides of the opening to give a sash's size: `H+AE+AE` is the sash's height,
    /// `L+AE+AE` and `O1+AE+AE` its width (`O1` the first sash's share of the opening). Such a
    /// formula is read on the sash a kit is fitted to, when it holds `AE` twice for each side it
    /// names; with the box, with `AE` another number of times or with `O1` alone it isn't. A
    /// formula without them is on the window's width and height, as the box is.
    fn dim(&self) -> Option<KitDim> {
        if self.ae == 0.0 && self.o1 == 0.0 {
            return Some(KitDim { width: self.l + self.lbox, height: self.h + self.hbox, handle: self.handle, mm: self.mm, ..KitDim::default() });
        }
        let sides = self.l + self.h + self.o1;
        (self.lbox == 0.0 && self.hbox == 0.0 && self.ae == 2.0 * sides).then_some(KitDim {
            sash: self.l + self.o1,
            sash_height: self.h,
            handle: self.handle,
            mm: self.mm,
            ..KitDim::default()
        })
    }
}

struct Parser<'a> {
    t: &'a [char],
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.t.get(self.at).copied()
    }

    fn sum(&mut self, depth: usize) -> Option<Terms> {
        let mut d = self.product(depth)?;
        while let Some(op @ ('+' | '-')) = self.peek() {
            self.at += 1;
            let k = if op == '+' { 1.0 } else { -1.0 };
            let e = self.product(depth)?;
            d = d.plus(k, &e);
        }
        Some(d)
    }

    fn product(&mut self, depth: usize) -> Option<Terms> {
        let mut d = self.factor(depth)?;
        while let Some(op @ ('*' | '/')) = self.peek() {
            self.at += 1;
            let e = self.factor(depth)?;
            d = if op == '/' {
                // Only by a number, not zero.
                if !e.constant() || e.mm == 0.0 {
                    return None;
                }
                d.times(1.0 / e.mm)
            } else if e.constant() {
                d.times(e.mm)
            } else if d.constant() {
                e.times(d.mm)
            } else {
                return None;
            };
            if !d.finite() {
                return None;
            }
        }
        Some(d)
    }

    fn factor(&mut self, depth: usize) -> Option<Terms> {
        match self.peek()? {
            '(' if depth < MAX_DEPTH => {
                self.at += 1;
                let d = self.sum(depth + 1)?;
                (self.peek() == Some(')')).then(|| self.at += 1)?;
                Some(d)
            }
            c if c.is_ascii_digit() || c == '.' || c == ',' => {
                let from = self.at;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.' || c == ',') {
                    self.at += 1;
                }
                let n: String = self.t.get(from..self.at)?.iter().collect();
                let n = super::tables::num(&n).filter(|v| *v <= MAX_KIT_SIZE)?;
                // `2H`: a number right before a size multiplies it.
                match self.peek() {
                    Some('L' | 'H' | 'P' | 'O' | 'A') => Some(self.variable()?.times(n)),
                    _ => Some(Terms::mm(n)),
                }
            }
            _ => self.variable(),
        }
    }

    /// A variable's whole name, then what it is: `LBOX`, `H1` and `HMAN2` are names of their own.
    /// `LBOX` and `HBOX` are the width and height of the incumbent's outer box, the window's
    /// outer size: what a kit's sizes hold, and what `L` and `H` stand in for. `AE` is "the AE
    /// value of one of the opening's profiles" (FP PRO USO 9.5, §6.6).
    fn variable(&mut self) -> Option<Terms> {
        let from = self.at;
        while self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            self.at += 1;
        }
        let name: String = self.t.get(from..self.at)?.iter().collect();
        let none = Terms::default();
        match name.as_str() {
            "L" => Some(Terms { l: 1.0, ..none }),
            "H" => Some(Terms { h: 1.0, ..none }),
            "P" => Some(Terms { l: 2.0, h: 2.0, ..none }),
            "LBOX" => Some(Terms { lbox: 1.0, ..none }),
            "HBOX" => Some(Terms { hbox: 1.0, ..none }),
            "O1" => Some(Terms { o1: 1.0, ..none }),
            "AE" => Some(Terms { ae: 1.0, ..none }),
            "HND" | "HMAN" => Some(Terms { handle: 1.0, ..none }),
            _ => None,
        }
    }
}

/// The words of a kit name, upper case, split at spaces, underscores and hyphens.
fn name_words(name: &str) -> Vec<String> {
    name.to_uppercase().split([' ', '_', '-']).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// The words of a kit name after the series' code, upper case; `None` when the name doesn't
/// start with the code and a separator.
fn after_series(kit: &str, series: &str) -> Option<Vec<String>> {
    let (kit, series) = (kit.to_uppercase(), series.to_uppercase());
    let rest = kit.strip_prefix(&series)?;
    if !rest.starts_with([' ', '_', '-']) {
        return None;
    }
    Some(name_words(rest))
}

/// How long a series code can be in the older archives: most cut a longer name short there
/// (`AL_CONCE` for Alsistem's Concept, `PNT75TTH` for Ponzio's PNT75TTHI), while their kits keep
/// the whole name (`AL-CONCEPT 1AR`, `PNT75TTHI 1AR`). Of the 2,795 series in the 90 public
/// archives, 836 have codes of exactly eight characters and 12 have codes of nine.
const CUT_CODE: usize = 8;

/// The words of a kit name after its first word, upper case, when that word is a longer name the
/// series' code of `CUT_CODE` characters was cut from: it starts with the code (`_` and `-`
/// alike) and goes on without a separator. `None` otherwise, and for a shorter code, which is a
/// whole name (`PNT50PI` is not `PNT50P`'s).
fn cut_short(kit: &str, series: &str) -> Option<Vec<String>> {
    if series.chars().count() != CUT_CODE {
        return None;
    }
    let (kit, series) = (kit.to_uppercase(), series.to_uppercase());
    let dash = |c: char| matches!(c, '_' | '-');
    let mut rest = kit.chars();
    for c in series.chars() {
        let k = rest.next()?;
        if k != c && !(dash(k) && dash(c)) {
            return None;
        }
    }
    let rest = rest.as_str();
    if !rest.chars().next().is_some_and(char::is_alphanumeric) {
        return None;
    }
    let at = rest.find([' ', '_', '-'])?;
    rest.get(at..).map(name_words)
}

/// The words of a kit name after the series' code when the kit is named after the series `code`,
/// and whether the name is the longer one the code was cut from (`cut_short`): `None` when the
/// name fits another code of the archive's `codes` at least as long, either way (`DSLIDE_PA80 1
/// ANTA` is series `DSLIDE_PA80`'s, not `DSLIDE`'s, and `AL-CONCEPT 1AR` is `AL_CONCE`'s, not
/// `AL`'s).
fn named_after(kit: &str, code: &str, codes: &[String]) -> Option<(Vec<String>, bool)> {
    let (words, cut) = match after_series(kit, code) {
        Some(words) => (words, false),
        None => (cut_short(kit, code)?, true),
    };
    let fits = |c: &String| after_series(kit, c).is_some() || cut_short(kit, c).is_some();
    (!codes.iter().any(|c| c != code && c.len() >= code.len() && fits(c))).then_some((words, cut))
}

/// The one-sash window or one-leaf door a kit name describes, if any, and how far down it comes
/// among the kits for the same kind (0 first): an outward door's kit (`EST`, `ESTERNA`) gives way
/// to an inward one's.
fn window(words: &[String]) -> Option<(Applies, u8)> {
    let has = |w: &str| words.iter().any(|x| x == w);
    // A kit that only handles a sash's sizing errors carries no hardware for it, and one named
    // for a handle or lock first (`MARTELLINA 1A IN`, `SERRATURA 1 ANTA`) is that part's. So is
    // one of the transmission rods alone (`PSCUDO 1A - ASTE`, *aste di trasmissione*, beside the
    // window's own `PSCUDO 1ANTA PERSIANA`); a window's kit with a lever rod says `ASTA`.
    let handle = words.first().is_some_and(|w| ["MARTELL", "MANIGLI", "CREMONES", "POMELL", "SERRATUR"].iter().any(|h| w.starts_with(h)));
    if has("ERRORI") || has("ERRORE") || has("ASTE") || handle {
        return None;
    }
    let pair = |a: &str, b: &str| words.windows(2).any(|p| matches!(p, [x, y] if x == a && y == b));
    if words.iter().any(|w| w.starts_with("VASISTAS")) {
        return Some((Applies::Hung, 0));
    }
    // A count of tracks (`1B`, `2B`: *binari*) is a sliding window's, as in `SLTB65 COP DREN ALU
    // 1A 1B INC`, a drainage cover for one sash on one track.
    let tracks = |w: &String| w.strip_suffix('B').is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    let sliding = ["ALZ", "ALZANTE", "SCORREVOLE", "SCORR", "SLIDE", "BINARIO"].iter().any(|w| has(w))
        || words.iter().any(|w| w.ends_with("FISSE") || w.ends_with("FISSA") || tracks(w));
    // A French window (`PF`, `PORTA FINESTRA`) is neither a door nor, by its name alone, a window
    // kit.
    let french = has("PF") || pair("PORTA", "FINESTRA") || words.iter().any(|w| w.replace('/', "") == "PORTAFINESTRA");
    if sliding || french {
        return None;
    }
    // `1AB`: one side-hung sash (*1 anta battente*).
    let one = ["1ANTA", "F1A", "1A", "1AE", "1AB"].iter().any(|w| has(w)) || pair("1", "ANTA") || pair("1", "AE") || pair("1", "A");
    if has("PORTA") || has("PORTE") {
        // A double-action door (`VENTOLA`) swings both ways on other hinges.
        let outward = has("EST") || has("ESTERNA");
        return (one && !has("VENTOLA")).then_some((Applies::Door, u8::from(outward)));
    }
    if has("1AR") || pair("1", "AR") {
        return Some((Applies::TiltTurn, 0));
    }
    let other = has("AR") || has("SCOMPARSA") || has("MONOBLOCCO") || words.iter().any(|w| w.starts_with("RIB"));
    (one && !other).then_some((Applies::Casement, 0))
}

/// A description's words, upper case.
fn words(description: &str) -> Vec<String> {
    description.to_uppercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Whether a kit's description says it is for a sliding window (`1 anta scorrevole`, `alzante`,
/// `1 binario`, `slide`).
fn sliding(description: &str) -> bool {
    words(description).iter().any(|w| ["SCORREVOL", "ALZANT", "BINARI"].iter().any(|s| w.starts_with(s)) || w == "SLIDE" || w == "SLIDING")
}

/// What a kit's description changes in the window its name gives: a door's kit named like a
/// casement's (`Porta 1 anta…`, `1 anta porta interna`) is the door's, an outward one
/// (`apertura esterna`) after an inward; one described as a tilt-turn's (`1 anta ribalta`) is
/// neither.
fn described(applies: Applies, rank: u8, description: &str) -> Option<(Applies, u8)> {
    if applies != Applies::Casement {
        return Some((applies, rank));
    }
    let w = words(description);
    let at = |i: usize| w.get(i).map(String::as_str);
    let door = (0..w.len()).any(|i| matches!(at(i), Some("PORTA" | "PORTE" | "PORTONCINO")) && !matches!(at(i + 1), Some("FINESTRA" | "FINESTRE")));
    if door {
        return Some((Applies::Door, u8::from(w.iter().any(|x| x == "ESTERNA"))));
    }
    (!w.iter().any(|x| x.starts_with("RIBALT"))).then_some((applies, rank))
}

/// The window a kit group's alternative is for, read from its name's words as `window` reads a
/// kit's, except that a mounting variant (concealed hinges, a monobloc frame) stays its window's
/// kit and one for two sashes or more is none.
fn alternative_window(words: &[String]) -> Option<(Applies, u8)> {
    let sashes = |w: &str| w.len() == 1 && w.chars().all(|c| ('2'..='9').contains(&c));
    let many = words.iter().any(|w| {
        let mut c = w.chars();
        c.next().is_some_and(|d| ('2'..='9').contains(&d))
            && ["A", "AE", "AR", "AB", "ANTA", "ANTE"].iter().any(|s| c.as_str().trim_end_matches(|x: char| x.is_ascii_digit()) == *s)
    }) || words.windows(2).any(|p| matches!(p, [x, y] if sashes(x) && ["A", "AE", "AR", "AB", "ANTA", "ANTE"].contains(&y.as_str())));
    if many {
        return None;
    }
    let plain: Vec<String> = words.iter().filter(|w| !matches!(w.as_str(), "SCOMPARSA" | "MONOBLOCCO")).cloned().collect();
    window(&plain)
}

/// What the kit groups gave the series' kit rules, for the report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Grouped {
    /// Kit rules given alternatives.
    pub rules: usize,
    /// The alternatives, counted once per rule.
    pub alternatives: usize,
    /// The groups that gave a rule alternatives, by id.
    pub used: BTreeSet<String>,
}

impl KitGroups {
    /// The groups whose ids `used` doesn't hold.
    pub(super) fn left_out(&self, used: impl Fn(&str) -> bool) -> usize {
        self.members.keys().filter(|id| !used(id)).count()
    }
}

/// Gives each series' kit rule whose kit is in a kit group of exactly one the group's other kits
/// for the same window as its alternatives.
pub(super) fn group_alternatives(series: &mut [Series], kits: &[Kit], groups: &KitGroups) -> Grouped {
    let codes: Vec<String> = series.iter().map(|s| s.code.clone()).collect();
    let mut by_upper: BTreeMap<String, &Kit> = BTreeMap::new();
    for k in kits {
        by_upper.entry(k.code.to_uppercase()).or_insert(k);
    }
    let mut n = Grouped::default();
    for s in series.iter_mut() {
        let named = |kit: &str| named_after(kit, &s.code, &codes).map(|(words, _)| words);
        let elsewhere = |kit: &str| codes.iter().any(|c| *c != s.code && named_after(kit, c, &codes).is_some());
        for rule in &mut s.kits {
            let rule_kit = rule.accessory.to_uppercase();
            let Some(id) = groups.of.get(&rule_kit) else { continue };
            let Some((name, Pick::One)) = groups.listed.get(id) else { continue };
            let mut alternatives: Vec<String> = Vec::new();
            for member in groups.members.get(id).into_iter().flatten() {
                let Some(k) = by_upper.get(member).filter(|_| *member != rule_kit) else { continue };
                if sliding(&k.description) || alternatives.contains(&k.code) || alternatives.len() >= MAX_KIT_ALTERNATIVES {
                    continue;
                }
                let words = match named(&k.code) {
                    Some(w) => w,
                    None if elsewhere(&k.code) => continue,
                    None => name_words(&k.code),
                };
                let applies = alternative_window(&words).and_then(|(a, r)| described(a, r, &k.description)).map(|(a, _)| a);
                if applies == Some(rule.applies) {
                    alternatives.push(k.code.clone());
                }
            }
            if alternatives.is_empty() {
                continue;
            }
            n.used.insert(id.clone());
            n.rules += 1;
            n.alternatives += alternatives.len();
            let group = if name.is_empty() { "Kit".to_string() } else { name.clone() };
            rule.alternatives = Some(KitAlternatives { group, kits: alternatives });
        }
    }
    n
}

/// What the kit groups that pick one or none, or any, gave the series, for the report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Optional {
    /// Series given optional kit groups.
    pub series: usize,
    /// The groups, counted once per series.
    pub groups: usize,
    /// Their kits, counted once per series.
    pub kits: usize,
    /// The groups given to a series, by id.
    pub used: BTreeSet<String>,
}

/// Gives each series the kit groups that pick one or none, or any, as optional kits: of each, the
/// imported kits named after the series (`named_after`) or linked to it by the `.KPS` table,
/// other than the series' own kits and their alternatives. A group with none of them is not the
/// series'. Two groups with the same name are told apart by a number.
pub(super) fn optional_kits(series: &mut [Series], kits: &[Kit], groups: &KitGroups, links: &Links) -> Optional {
    let codes: Vec<String> = series.iter().map(|s| s.code.clone()).collect();
    let mut by_upper: BTreeMap<String, &Kit> = BTreeMap::new();
    for k in kits {
        by_upper.entry(k.code.to_uppercase()).or_insert(k);
    }
    let none = BTreeSet::new();
    let mut n = Optional::default();
    for s in series.iter_mut() {
        let linked = links.get(&s.code.to_uppercase()).unwrap_or(&none);
        let named = |kit: &str| named_after(kit, &s.code, &codes).is_some();
        let own: BTreeSet<&str> = s
            .kits
            .iter()
            .flat_map(|r| std::iter::once(r.accessory.as_str()).chain(r.alternatives.iter().flat_map(|a| a.kits.iter().map(String::as_str))))
            .collect();
        let mut offered: Vec<OptionalKits> = Vec::new();
        for (id, members) in &groups.members {
            let Some((name, pick)) = groups.listed.get(id).filter(|(_, p)| *p != Pick::One) else { continue };
            let mut taken: Vec<String> = Vec::new();
            for member in members {
                let Some(k) = by_upper.get(member) else { continue };
                if (named(&k.code) || linked.contains(&k.code)) && !own.contains(k.code.as_str()) && !taken.contains(&k.code) {
                    taken.push(k.code.clone());
                }
            }
            if taken.is_empty() || offered.len() >= MAX_OPTIONAL_GROUPS {
                continue;
            }
            let base = if name.is_empty() { "Kit".to_string() } else { name.clone() };
            let mut group = base.clone();
            let mut i = 1;
            while offered.iter().any(|g| g.group == group) {
                i += 1;
                group = format!("{base} {i}");
            }
            n.kits += taken.len();
            n.used.insert(id.clone());
            offered.push(OptionalKits { group, pick: *pick, kits: taken });
        }
        n.series += usize::from(!offered.is_empty());
        n.groups += offered.len();
        s.optional_kits = offered;
    }
    n
}

/// How many series got kit rules: in all, and with one the `.KPS` table linked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Attached {
    pub series: usize,
    pub linked: usize,
}

/// How far down a kit comes among a series' kits for the same window (lower first): whether the
/// archive only links it to the series, whether it is named by the longer name the series' code
/// was cut from, its rank by name, and whether a linked one has no description.
type Key = (bool, bool, u8, bool);

/// The window a kit is for and how far down it comes for a series, given the words its name has
/// after the series' code when it is named after the series (`named_after`): a kit named after
/// the series by its code before one named by the longer name the code was cut from, and those
/// before one the archive only links to it, of which a described one comes first (`PLANET
/// VASISTAS` before a bare `VASISTAS`); `None` when it is none of them, or for no one-sash window.
fn candidate(k: &Kit, named: Option<(Vec<String>, bool)>, linked: bool) -> Option<(Applies, Key)> {
    if sliding(&k.description) {
        return None;
    }
    let (words, cut, by_link) = match named {
        Some((w, cut)) => (w, cut, false),
        None if linked => (name_words(&k.code), false, true),
        None => return None,
    };
    let (applies, rank) = window(&words).and_then(|(a, r)| described(a, r, &k.description))?;
    Some((applies, (by_link, cut, rank, by_link && k.description.trim().is_empty())))
}

/// Adds a kit rule per one-sash window a series' kits are named for, or the archive links to it.
pub(super) fn attach(series: &mut [Series], kits: &[Kit], links: &Links) -> Attached {
    let codes: Vec<String> = series.iter().map(|s| s.code.clone()).collect();
    let none = BTreeSet::new();
    let mut n = Attached::default();
    for s in series.iter_mut() {
        let linked = links.get(&s.code.to_uppercase()).unwrap_or(&none);
        let mut best: Vec<(Applies, Key, &str)> = Vec::new();
        for k in kits {
            let Some((applies, key)) = candidate(k, named_after(&k.code, &s.code, &codes), linked.contains(&k.code)) else { continue };
            match best.iter_mut().find(|(a, ..)| *a == applies) {
                Some((_, r, slot)) if (key, k.code.len(), k.code.as_str()) < (*r, slot.len(), *slot) => (*r, *slot) = (key, &k.code),
                Some(_) => {}
                None => best.push((applies, key, &k.code)),
            }
        }
        let (before, mut by_link) = (s.kits.len(), false);
        for (applies, (link, ..), code) in best {
            if s.kits.iter().all(|r| r.applies != applies) && s.kits.len() < limits::MAX_CATALOG_ITEMS {
                s.kits.push(KitRule { applies, accessory: code.to_string(), qty: Qty::Each { n: 1.0 }, alternatives: None });
                by_link |= link;
            }
        }
        n.series += usize::from(s.kits.len() > before);
        n.linked += usize::from(by_link);
    }
    n
}
