//! An archive's accessory kits (`.kit`): one row per kit item, as maker; kit name; description;
//! ; ; item kind (1 an accessory by the piece; others are gaskets, profiles and so on); maker;
//! series; code; description; quantity; …; a quantity formula in the fourteenth field; and size
//! conditions and steps further on.
//!
//! FrameCraft takes a kit's plain rows, those with no size condition:
//!
//! - accessories by the piece (kind 1) with no formula, whose code is a piece accessory of the
//!   catalog;
//! - gaskets (kind 4) by the metre, measured on the window by the code in the thirteenth field:
//!   `1` its height `H`, `2` its width `L`, `3` its perimeter `2L+2H`, `4` three sides `2H+L`, or
//!   `5` a formula in the fourteenth field that adds `L` and `H`, each times a number
//!   (`2*L+3*H`, `2H+L`, `H`, either case, spaces allowed). Lengths are in mm and the quantity
//!   field multiplies them. Under codes 1 to 4 the formula field is ignored: archives often leave
//!   an old formula there.
//!
//! The codes were read off the archives: across them, the code-3 gaskets of a kit are counted
//! once whatever the number of sashes, the code-1 gaskets once more per extra sash (the meeting
//! stiles), code 2 holds thresholds and brushes, and code-4 rows mostly still carry `2H+L`. The
//! window's outer size stands in for the part of it the incumbent measures (a sash, the glass).
//!
//! The other rows (gaskets measured some other way, profiles cut from a formula, other formulas,
//! items that depend on the window's size) are counted and left out, and a kit with none of these
//! rows is not kept.
//!
//! Archives don't say which kit a window takes; the incumbent's styles name it. Kits are named
//! after their series and window, though (`<series> 1ANTA FIN`, `<series>_FIN 1 ANTA`, `<series>
//! 1AR`, `<series> VASISTAS …`, `<series> 1ANTA PORTA INT`), so a series gets one kit rule each
//! for a side-hung casement, a tilt-turn, a hopper sash and a one-leaf door: the shortest kit name
//! with the series' code and that one-sash window, once per sash of that kind. An inward door's
//! kit comes before an outward one's (`EST`), and a double-action door's (`VENTOLA`) and a French
//! window's (`PF`) are not taken.

use std::collections::{BTreeMap, BTreeSet};

use framecraft_catalog::{Accessory, Applies, Kit, KitItem, KitRule, MAX_KIT_FACTOR, Qty, Series, Unit};
use framecraft_geom::limits;

use super::clip;

/// The fields of a row that hold size conditions or steps: any non-zero one makes the row
/// depend on the window, so it is not taken.
const CONDITIONS: [usize; 6] = [16, 24, 26, 27, 30, 31];

/// A kit as its rows give it.
struct Raw {
    description: String,
    /// Quantity by accessory code.
    items: BTreeMap<String, f64>,
    /// Width and height factors of the length items by accessory code.
    lengths: BTreeMap<String, (f64, f64)>,
}

impl Raw {
    fn len(&self) -> usize {
        self.items.len() + self.lengths.len()
    }

    fn has(&self, code: &str) -> bool {
        self.items.contains_key(code) || self.lengths.contains_key(code)
    }
}

/// The kit rows of an archive.
#[derive(Default)]
pub(super) struct Kits {
    by_name: BTreeMap<String, Raw>,
    /// Rows that are not plain piece rows.
    pub(super) left_out: usize,
}

fn zero(s: &str) -> bool {
    s.is_empty() || super::tables::num(s).is_some_and(|v| v == 0.0)
}

impl Kits {
    /// Reads one row; false when it has no kit name, item code or usable quantity.
    pub(super) fn row(&mut self, f: &[&str]) -> bool {
        let field = |i: usize| f.get(i).copied().unwrap_or_default();
        let (name, code) = (clip(field(1)), clip(field(8)));
        let qty = super::tables::num(field(10)).filter(|q| (0.0..=f64::from(limits::MAX_QTY)).contains(q));
        let (Some(qty), false, false) = (qty, name.is_empty(), code.is_empty()) else { return false };
        let steady = CONDITIONS.iter().all(|&i| zero(field(i)));
        let piece = field(5) == "1" && field(13).is_empty();
        let length = if field(5) == "4" { measure(field(12), field(13)) } else { None };
        let room = self.by_name.contains_key(&name) || self.by_name.len() < limits::MAX_CATALOG_ITEMS;
        if !steady || !(piece || length.is_some()) || qty == 0.0 || !room {
            self.left_out += 1;
            return true;
        }
        let kit = self.by_name.entry(name).or_insert_with(|| Raw { description: clip(field(2)), items: BTreeMap::new(), lengths: BTreeMap::new() });
        if kit.len() >= limits::MAX_CATALOG_ITEMS && !kit.has(&code) {
            self.left_out += 1;
            return true;
        }
        match length {
            Some((w, h)) => {
                let l = kit.lengths.entry(code).or_insert((0.0, 0.0));
                *l = ((l.0 + qty * w).min(MAX_KIT_FACTOR), (l.1 + qty * h).min(MAX_KIT_FACTOR));
            }
            None => {
                let q = kit.items.entry(code).or_insert(0.0);
                *q = (*q + qty).min(f64::from(limits::MAX_QTY));
            }
        }
        true
    }

    /// The kits whose plain rows name an accessory of the catalog in the unit they count it in
    /// (pieces, or metres for a length), sorted by code. A kit named like an accessory is left
    /// out (a kit rule names either).
    pub(super) fn build(self, accessories: &[Accessory]) -> Vec<Kit> {
        let unit_of = |u: Unit| -> BTreeSet<&str> { accessories.iter().filter(|a| a.unit == u).map(|a| a.code.as_str()).collect() };
        let (pieces, metres) = (unit_of(Unit::Piece), unit_of(Unit::Metre));
        let all: BTreeSet<&str> = accessories.iter().map(|a| a.code.as_str()).collect();
        self.by_name
            .into_iter()
            .filter(|(code, _)| !all.contains(code.as_str()))
            .filter_map(|(code, raw)| {
                let each = raw.items.into_iter().filter(|(a, _)| pieces.contains(a.as_str())).map(|(a, qty)| KitItem::each(a, qty));
                let lengths = raw.lengths.into_iter().filter(|(a, _)| metres.contains(a.as_str())).map(|(accessory, (width, height))| KitItem {
                    accessory,
                    qty: 1.0,
                    width,
                    height,
                });
                let mut items: Vec<KitItem> = each.chain(lengths).collect();
                items.sort_by(|a, b| a.accessory.cmp(&b.accessory));
                (!items.is_empty()).then_some(Kit { code, description: raw.description, items })
            })
            .collect()
    }
}

/// The width and height factors of a gasket measured by `code` (and by `formula` under code 5).
fn measure(code: &str, formula: &str) -> Option<(f64, f64)> {
    match code.trim() {
        "1" => Some((0.0, 1.0)),
        "2" => Some((1.0, 0.0)),
        "3" => Some((2.0, 2.0)),
        "4" => Some((1.0, 2.0)),
        "5" => linear(formula),
        _ => None,
    }
}

/// The width and height factors of a length formula that adds `L` and `H`, each times a
/// number (`2*L+3*H`, `2H+L`, ` h`); `None` for any other formula.
pub(super) fn linear(formula: &str) -> Option<(f64, f64)> {
    let f: String = formula.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
    if f.is_empty() || f.len() > 64 {
        return None;
    }
    let (mut w, mut h) = (0.0, 0.0);
    for term in f.split('+') {
        let (factor, slot) = match (term.strip_suffix('L'), term.strip_suffix('H')) {
            (Some(k), _) => (k, &mut w),
            (_, Some(k)) => (k, &mut h),
            _ => return None,
        };
        let k = match factor.strip_suffix('*') {
            Some(k) if !k.is_empty() => super::tables::num(k).filter(|v| *v > 0.0)?,
            Some(_) => return None,
            None if factor.is_empty() => 1.0,
            None => super::tables::num(factor).filter(|v| *v > 0.0)?,
        };
        *slot += k;
    }
    ((w > 0.0 || h > 0.0) && w <= MAX_KIT_FACTOR && h <= MAX_KIT_FACTOR).then_some((w, h))
}

/// The words of a kit name after the series' code, upper case; `None` when the name doesn't
/// start with the code and a separator.
fn after_series(kit: &str, series: &str) -> Option<Vec<String>> {
    let (kit, series) = (kit.to_uppercase(), series.to_uppercase());
    let rest = kit.strip_prefix(&series)?;
    if !rest.starts_with([' ', '_', '-']) {
        return None;
    }
    Some(rest.split([' ', '_', '-']).filter(|w| !w.is_empty()).map(str::to_string).collect())
}

/// The one-sash window or one-leaf door a kit name describes, if any, and how far down it comes
/// among the kits for the same kind (0 first): an outward door's kit (`EST`, `ESTERNA`) gives way
/// to an inward one's.
fn window(words: &[String]) -> Option<(Applies, u8)> {
    let has = |w: &str| words.iter().any(|x| x == w);
    let pair = |a: &str, b: &str| words.windows(2).any(|p| matches!(p, [x, y] if x == a && y == b));
    if words.iter().any(|w| w.starts_with("VASISTAS")) {
        return Some((Applies::Hung, 0));
    }
    let sliding = ["ALZ", "ALZANTE", "SCORREVOLE", "SCORR", "SLIDE"].iter().any(|w| has(w))
        || words.iter().any(|w| w.ends_with("FISSE") || w.ends_with("FISSA"));
    // A French window (`PF`) is neither a door nor, by its name alone, a window kit.
    if sliding || has("PF") {
        return None;
    }
    let one = ["1ANTA", "F1A", "1A", "1AE"].iter().any(|w| has(w)) || pair("1", "ANTA") || pair("1", "AE") || pair("1", "A");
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

/// Adds a kit rule per one-sash window a series' kits are named for; returns how many series got
/// one.
pub(super) fn attach(series: &mut [Series], kits: &[Kit]) -> usize {
    let mut n = 0;
    for s in series.iter_mut() {
        let mut best: Vec<(Applies, u8, &str)> = Vec::new();
        for k in kits {
            let Some((applies, rank)) = after_series(&k.code, &s.code).and_then(|w| window(&w)) else { continue };
            match best.iter_mut().find(|(a, ..)| *a == applies) {
                Some((_, r, slot)) if (rank, k.code.len(), k.code.as_str()) < (*r, slot.len(), *slot) => (*r, *slot) = (rank, &k.code),
                Some(_) => {}
                None => best.push((applies, rank, &k.code)),
            }
        }
        let before = s.kits.len();
        for (applies, _, code) in best {
            if s.kits.iter().all(|r| r.applies != applies) && s.kits.len() < limits::MAX_CATALOG_ITEMS {
                s.kits.push(KitRule { applies, accessory: code.to_string(), qty: Qty::Each { n: 1.0 } });
            }
        }
        n += usize::from(s.kits.len() > before);
    }
    n
}
