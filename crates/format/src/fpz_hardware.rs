//! The hardware makers' selection tables in an archive's `Accessori/<maker>/` folder: `.gu` for
//! Gretsch-Unitas, `.roto` for Roto (the incumbent's "ferramenta" tables, which pick a sash's
//! fittings by its size). Semicolon-separated text, one row per fitting, 175 fields, the decimal
//! mark a comma; the fields read are (from 0):
//!
//! - 0: the window's number of sashes; 2: the window type's name ("Finestra 1 anta DK"); 3: its
//!   code (`F1-dk`, `F1AntaDxDk`, `was-mar`);
//! - 9 and 11: the colour of the fitting on the hinge side and of the handle-side one, for a row
//!   that is one colour of several;
//! - 12–13: the sash's height range; 14–15: the handle height (mm from the sash's foot) the row is
//!   for, written as a point; 16–17: the sash's width range (all `0 0` for no condition);
//! - 18: the hand the row is for, `DX` (right) or `SX` (left), empty for both;
//! - 19 and 20: the option the row is part of and its value (`Scelta SC`, `Scontro standard`);
//! - 158: the fitting's code (an accessory of the `.fit` table); 166: how many.
//!
//! The ranges were read against the rows' descriptions (`Cremonese … altezza 851 a 1100` holds
//! 851–1100 in fields 12–13). Every one-sash type becomes a [`HardwareSet`] coded after the
//! table and the type (`DOMAL_POOLFILE F1-dk`) for a casement, a tilt-turn (a type code with
//! `dk`) or a hopper sash (`was…`, `Vasistas`), with a kit for each hand
//! (`DOMAL_POOLFILE F1-dk DX`): the rows for its hand and the rows for both. A type with no row
//! for a hand has one kit for both. Each row is a kit item with the sizes as its conditions, so a
//! sash takes the rows for its height, width and handle height; when a job item gives no handle
//! height, a sash is measured on the highest its kit's fittings outside an option are made for
//! (see [`framecraft_catalog::Kit::handle_height`]).
//!
//! An option's rows are a choice group of one or none named after it, each value an alternative
//! that takes all its rows (in a colour, one per colour), a value with `standard` in it picked by
//! default. Rows in one of several colours and no option are a group of exactly one, the first
//! colour picked by default. Two-sash types are counted and left out (which sash a row is for is
//! not read), as are rows whose fitting isn't an accessory of the catalog by the piece, and rows
//! whose sizes or quantity don't parse. The tables name no series: an item takes a set by hand
//! (`position.setHardware`).

use std::collections::{BTreeMap, BTreeSet};

use framecraft_catalog::{Accessory, Applies, HardwareSet, Kit, KitChoice, KitDim, KitItem, KitRange, MAX_KIT_SIZE, Pick, Unit};
use framecraft_geom::limits;

use super::clip;
use super::tables::num;

const SASHES: usize = 0;
const TYPE_NAME: usize = 2;
const TYPE: usize = 3;
const HINGE_COLOUR: usize = 9;
const HANDLE_COLOUR: usize = 11;
const SASH_HEIGHT: (usize, usize) = (12, 13);
const HANDLE: (usize, usize) = (14, 15);
const SASH_WIDTH: (usize, usize) = (16, 17);
const HAND: usize = 18;
const OPTION: (usize, usize) = (19, 20);
const CODE: usize = 158;
const QTY: usize = 166;

/// The most tables read from one archive.
const MAX_TABLES: usize = 64;

/// The hand a row is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hand {
    Both,
    Right,
    Left,
}

/// A choice a row is part of: the group, the alternative and how many the group picks.
struct RawChoice {
    group: String,
    key: String,
    pick: Pick,
    default: bool,
}

struct Row {
    hand: Hand,
    item: KitItem,
    choice: Option<RawChoice>,
}

/// One window type of a table, as its rows give it.
#[derive(Default)]
struct RawType {
    name: String,
    rows: Vec<Row>,
}

/// One table file.
struct Table {
    /// The file's name without its extension, upper case: what its sets and kits are coded after.
    stem: String,
    maker: &'static str,
    types: BTreeMap<String, RawType>,
    /// Types for two sashes or more, left out.
    multi: BTreeSet<String>,
}

/// The selection tables of an archive.
#[derive(Default)]
pub(super) struct Hardware {
    tables: Vec<Table>,
    /// Rows that didn't parse.
    bad_rows: usize,
}

/// What the tables came to, for the report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct HardwareCounts {
    pub tables: usize,
    pub sets: usize,
    pub kits: usize,
    pub items: usize,
    /// Rows left out: not a piece accessory of the catalog, or sizes or a quantity that don't parse.
    pub rows_left_out: usize,
    /// Types for two sashes or more, left out.
    pub multi_sash: usize,
}

/// What the tables add to a catalog.
pub(super) struct HardwareAdded {
    pub kits: Vec<Kit>,
    pub sets: Vec<HardwareSet>,
    pub counts: HardwareCounts,
}

/// The maker a table's extension (lowercase, no dot) names, when it is a selection table.
pub(super) fn maker(ext: &str) -> Option<&'static str> {
    match ext {
        "gu" => Some("GU"),
        "roto" => Some("ROTO"),
        _ => None,
    }
}

/// A size range from two fields: `None` when either doesn't parse or they are out of order,
/// `Some(None)` for `0 0` (no condition). A range with no top end goes up without one.
fn range<'a>(field: &impl Fn(usize) -> &'a str, (lo, hi): (usize, usize), of: KitDim) -> Option<Option<KitRange>> {
    let (Some(min), Some(max)) = (num_or_zero(field(lo)), num_or_zero(field(hi))) else { return None };
    let max = if max == 0.0 { MAX_KIT_SIZE } else { max };
    if min == 0.0 && max == MAX_KIT_SIZE {
        Some(None)
    } else if min >= 0.0 && min <= max && max <= MAX_KIT_SIZE {
        Some(Some(KitRange { of, min, max }))
    } else {
        None
    }
}

fn num_or_zero(s: &str) -> Option<f64> {
    if s.trim().is_empty() { Some(0.0) } else { num(s) }
}

/// What kind of sash a type code is for.
fn applies(code: &str) -> Applies {
    let code = code.to_lowercase();
    if code.contains("was") || code.contains("vasist") {
        Applies::Hung
    } else if code.contains("dk") {
        Applies::TiltTurn
    } else {
        Applies::Casement
    }
}

impl Hardware {
    /// Reads one table file named `stem` (its name without the extension).
    pub(super) fn read(&mut self, stem: &str, maker: &'static str, text: &str) {
        if self.tables.len() >= MAX_TABLES {
            return;
        }
        let mut table = Table { stem: clip(stem).to_uppercase(), maker, types: BTreeMap::new(), multi: BTreeSet::new() };
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let f: Vec<&str> = line.split(';').map(str::trim).collect();
            let field = |i: usize| f.get(i).copied().unwrap_or_default();
            let code = clip(field(TYPE));
            if code.is_empty() {
                self.bad_rows += 1;
                continue;
            }
            if field(SASHES) != "1" {
                table.multi.insert(code);
                continue;
            }
            match row(&field) {
                Some(r) => {
                    let t = table.types.entry(code).or_default();
                    if t.name.is_empty() {
                        t.name = clip(field(TYPE_NAME));
                    }
                    if t.rows.len() < limits::MAX_CATALOG_ITEMS {
                        t.rows.push(r);
                    } else {
                        self.bad_rows += 1;
                    }
                }
                None => self.bad_rows += 1,
            }
        }
        self.tables.push(table);
    }

    /// The sets and their kits, of the rows naming a piece accessory in `accessories`. A set whose
    /// kit code is already an accessory's or a kit's (in `taken`) is left out and reported.
    pub(super) fn build(self, accessories: &[Accessory], taken: &BTreeSet<String>, skipped: &mut Vec<String>) -> HardwareAdded {
        let pieces: BTreeSet<&str> = accessories.iter().filter(|a| a.unit == Unit::Piece).map(|a| a.code.as_str()).collect();
        let mut counts = HardwareCounts { tables: self.tables.len(), rows_left_out: self.bad_rows, ..HardwareCounts::default() };
        let (mut kits, mut sets) = (Vec::new(), Vec::new());
        let mut used: BTreeSet<String> = taken.clone();
        for table in self.tables {
            counts.multi_sash += table.multi.len();
            for (code, t) in table.types {
                let (rows, out): (Vec<Row>, Vec<Row>) = t.rows.into_iter().partition(|r| pieces.contains(r.item.accessory.as_str()));
                counts.rows_left_out += out.len();
                let set_code = format!("{} {code}", table.stem);
                let handed = rows.iter().any(|r| r.hand != Hand::Both);
                let hands: Vec<(Hand, String)> = if handed {
                    vec![(Hand::Left, format!("{set_code} SX")), (Hand::Right, format!("{set_code} DX"))]
                } else {
                    vec![(Hand::Both, set_code.clone())]
                };
                let mut made: Vec<Kit> = Vec::new();
                for (hand, kit_code) in &hands {
                    let items = kit_items(rows.iter().filter(|r| r.hand == Hand::Both || r.hand == *hand));
                    if items.is_empty() {
                        break;
                    }
                    let description = match hand {
                        Hand::Both => t.name.clone(),
                        Hand::Left => format!("{} SX", t.name),
                        Hand::Right => format!("{} DX", t.name),
                    };
                    made.push(Kit { code: kit_code.clone(), description: clip(&description), items });
                }
                if made.len() != hands.len() {
                    skipped.push(format!("hardware set {set_code}: no fitting of the table is an accessory of the archive"));
                    continue;
                }
                if let Some(k) = made.iter().find(|k| used.contains(&k.code)) {
                    skipped.push(format!("hardware set {set_code}: its kit's code {} is already an accessory's or a kit's", k.code));
                    continue;
                }
                if sets.len() >= limits::MAX_CATALOG_ITEMS || taken.len() + kits.len() + made.len() > limits::MAX_CATALOG_ITEMS {
                    skipped.push(format!("hardware set {set_code}: beyond the catalog's limit"));
                    continue;
                }
                let left = made.first().map(|k| k.code.clone()).unwrap_or_default();
                let right = made.last().map(|k| k.code.clone()).unwrap_or_default();
                sets.push(HardwareSet {
                    code: set_code,
                    description: t.name.clone(),
                    maker: table.maker.to_string(),
                    applies: applies(&code),
                    left,
                    right,
                });
                counts.items += made.iter().map(|k| k.items.len()).sum::<usize>();
                counts.kits += made.len();
                used.extend(made.iter().map(|k| k.code.clone()));
                kits.extend(made);
            }
        }
        counts.sets = sets.len();
        HardwareAdded { kits, sets, counts }
    }
}

/// One row as a kit item and the choice it is part of; `None` when it doesn't parse.
fn row<'a>(field: &impl Fn(usize) -> &'a str) -> Option<Row> {
    let hand = match field(HAND).to_ascii_uppercase().as_str() {
        "" => Hand::Both,
        "DX" => Hand::Right,
        "SX" => Hand::Left,
        _ => return None,
    };
    let accessory = clip(field(CODE));
    let qty = num(field(QTY)).filter(|q| (0.0..=f64::from(limits::MAX_QTY)).contains(q))?;
    if accessory.is_empty() {
        return None;
    }
    let mut item = KitItem::each(accessory, qty);
    for (fields, of) in [(SASH_HEIGHT, KitDim::SASH_HEIGHT), (SASH_WIDTH, KitDim::SASH), (HANDLE, KitDim::HANDLE)] {
        item.when.extend(range(field, fields, of)?);
    }
    let (hinge, handle) = (clip(field(HINGE_COLOUR)), clip(field(HANDLE_COLOUR)));
    let colour = [handle.as_str(), hinge.as_str()].into_iter().find(|c| !c.is_empty()).unwrap_or_default();
    let (option, value) = (clip(field(OPTION.0)), clip(field(OPTION.1)));
    let choice = if !option.is_empty() {
        let value = if value.is_empty() { option.clone() } else { value };
        let default = value.to_lowercase().contains("standard");
        let key = if colour.is_empty() { value } else { format!("{value} {colour}") };
        Some(RawChoice { group: option, key, pick: Pick::UpToOne, default })
    } else {
        match (hinge.is_empty(), handle.is_empty()) {
            (true, true) => None,
            (false, true) => Some(RawChoice { group: "Hinge colour".into(), key: hinge, pick: Pick::One, default: false }),
            (true, false) => Some(RawChoice { group: "Handle colour".into(), key: handle, pick: Pick::One, default: false }),
            (false, false) => Some(RawChoice { group: "Colour".into(), key: format!("{hinge}, {handle}"), pick: Pick::One, default: false }),
        }
    };
    Some(Row { hand, item, choice })
}

/// A kit's items from its rows, in the table's order. Of a colour group (exactly one), the first
/// colour is picked by default.
fn kit_items<'a>(rows: impl Iterator<Item = &'a Row>) -> Vec<KitItem> {
    let mut first: BTreeMap<&str, &str> = BTreeMap::new();
    let rows: Vec<&Row> = rows.collect();
    for c in rows.iter().filter_map(|r| r.choice.as_ref()).filter(|c| c.pick == Pick::One) {
        first.entry(c.group.as_str()).or_insert(c.key.as_str());
    }
    rows.into_iter()
        .map(|r| {
            let mut item = r.item.clone();
            item.choice = r.choice.as_ref().map(|c| KitChoice {
                group: c.group.clone(),
                pick: c.pick,
                default: c.default || first.get(c.group.as_str()) == Some(&c.key.as_str()),
                option: c.key.clone(),
            });
            item
        })
        .collect()
}
