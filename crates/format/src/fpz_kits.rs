//! An archive's accessory kits (`.kit`): one row per kit item, as maker; kit name; description;
//! ; ; item kind (1 an accessory by the piece; others are gaskets, profiles and so on); maker;
//! series; code; description; quantity; …; a quantity formula in the fourteenth field; and size
//! conditions and steps further on.
//!
//! FrameCraft takes a kit's plain rows: accessories by the piece, with no formula and no size
//! condition, whose code is a piece accessory of the catalog. The other rows (gaskets by a
//! measure, profiles cut from a formula, items that depend on the window's size) are counted and
//! left out, and a kit with no plain row is not kept.
//!
//! Archives don't say which kit a window takes; the incumbent's styles name it. Kits are named
//! after their series and window, though (`<series> 1ANTA FIN`, `<series>_FIN 1 ANTA`, `<series>
//! 1AR`, `<series> VASISTAS …`), so a series gets one kit rule each for a side-hung casement, a
//! tilt-turn and a hopper sash: the shortest kit name with the series' code and that one-sash
//! window, once per sash of that kind.

use std::collections::{BTreeMap, BTreeSet};

use framecraft_catalog::{Accessory, Applies, Kit, KitItem, KitRule, Qty, Series, Unit};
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
        let plain = field(5) == "1" && field(13).is_empty() && CONDITIONS.iter().all(|&i| zero(field(i)));
        let room = self.by_name.contains_key(&name) || self.by_name.len() < limits::MAX_CATALOG_ITEMS;
        if !plain || qty == 0.0 || !room {
            self.left_out += 1;
            return true;
        }
        let kit = self.by_name.entry(name).or_insert_with(|| Raw { description: clip(field(2)), items: BTreeMap::new() });
        if kit.items.len() >= limits::MAX_CATALOG_ITEMS && !kit.items.contains_key(&code) {
            self.left_out += 1;
            return true;
        }
        let q = kit.items.entry(code).or_insert(0.0);
        *q = (*q + qty).min(f64::from(limits::MAX_QTY));
        true
    }

    /// The kits whose plain rows name a piece accessory of the catalog, sorted by code. A kit
    /// named like an accessory is left out (a kit rule names either).
    pub(super) fn build(self, accessories: &[Accessory]) -> Vec<Kit> {
        let pieces: BTreeSet<&str> = accessories.iter().filter(|a| a.unit == Unit::Piece).map(|a| a.code.as_str()).collect();
        let all: BTreeSet<&str> = accessories.iter().map(|a| a.code.as_str()).collect();
        self.by_name
            .into_iter()
            .filter(|(code, _)| !all.contains(code.as_str()))
            .filter_map(|(code, raw)| {
                let items: Vec<KitItem> =
                    raw.items.into_iter().filter(|(a, _)| pieces.contains(a.as_str())).map(|(accessory, qty)| KitItem { accessory, qty }).collect();
                (!items.is_empty()).then_some(Kit { code, description: raw.description, items })
            })
            .collect()
    }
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

/// The one-sash window a kit name describes, if any.
fn window(words: &[String]) -> Option<Applies> {
    let has = |w: &str| words.iter().any(|x| x == w);
    let pair = |a: &str, b: &str| words.windows(2).any(|p| matches!(p, [x, y] if x == a && y == b));
    let door = has("PORTA") || has("PORTE") || has("PF");
    if words.iter().any(|w| w.starts_with("VASISTAS")) {
        return Some(Applies::Hung);
    }
    if door {
        return None;
    }
    if has("1AR") || pair("1", "AR") {
        return Some(Applies::TiltTurn);
    }
    let one = ["1ANTA", "F1A", "1A", "1AE"].iter().any(|w| has(w)) || pair("1", "ANTA") || pair("1", "AE") || pair("1", "A");
    let other = has("AR") || has("SCOMPARSA") || has("MONOBLOCCO") || words.iter().any(|w| w.starts_with("RIB"));
    (one && !other).then_some(Applies::Casement)
}

/// Adds a kit rule per one-sash window a series' kits are named for; returns how many series got
/// one.
pub(super) fn attach(series: &mut [Series], kits: &[Kit]) -> usize {
    let mut n = 0;
    for s in series.iter_mut() {
        let mut best: Vec<(Applies, &str)> = Vec::new();
        for k in kits {
            let Some(applies) = after_series(&k.code, &s.code).and_then(|w| window(&w)) else { continue };
            match best.iter_mut().find(|(a, _)| *a == applies) {
                Some((_, slot)) if (k.code.len(), k.code.as_str()) < (slot.len(), *slot) => *slot = &k.code,
                Some(_) => {}
                None => best.push((applies, &k.code)),
            }
        }
        let before = s.kits.len();
        for (applies, code) in best {
            if s.kits.iter().all(|r| r.applies != applies) && s.kits.len() < limits::MAX_CATALOG_ITEMS {
                s.kits.push(KitRule { applies, accessory: code.to_string(), qty: Qty::Each { n: 1.0 } });
            }
        }
        n += usize::from(s.kits.len() > before);
    }
    n
}
