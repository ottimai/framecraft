//! What an archive's finishes cost: the profile prices it lists per finish, turned into a price
//! per kg on top of the mill finish.
//!
//! - `.pro` lists a profile once per finish; a row whose finish is not the mill finish gives that
//!   finish's price (the finish is a colour code, a colour group's name or a finish's own name).
//! - `.cls` puts colours in groups: `;series;colour;5;group name;group id` (other row types
//!   classify profiles and are not read).
//! - `.CCP` prices a profile per colour group: series; code; price per metre; group id; ….
//!
//! The finishes are priced by the weight of the profile, so for each profile listed in the mill
//! finish and another, `(finish price − mill price) / kg per metre` is that finish's price per kg;
//! a finish takes the median over its profiles. A colour group becomes a surface treatment at its
//! price and its colours are made with it; a finish named like a colour prices that colour (and
//! that colour is then not made with its group); any other finish becomes a colour of its own.
//! Profiles without a weight can't price a finish per kg, so a finish only they are listed in
//! stays unpriced. A finish with no profile priced both ways, or whose
//! median is below the mill price, is left unpriced.

use std::collections::BTreeMap;

use framecraft_catalog::{Colour, Series, Treatment};
use framecraft_geom::limits;

use super::clip;
use super::tables::{Picked, ProfilePrice, TableCounts, num};

/// The most finishes, colours in groups and prices per finish kept from one archive.
const MAX_ROWS: usize = 1_000_000;

/// The finishes of an archive, gathered over its tables.
#[derive(Default)]
pub(super) struct Finishes {
    /// Price by finish name and (series, profile code), first row kept.
    by_finish: BTreeMap<String, BTreeMap<(String, String), ProfilePrice>>,
    /// `.CCP` prices by group id and (series, profile code), first row kept.
    by_group: BTreeMap<String, BTreeMap<(String, String), f64>>,
    /// Group name by group id.
    groups: BTreeMap<String, String>,
    /// The group ids of each colour, in the order listed.
    members: BTreeMap<String, Vec<String>>,
    rows: usize,
}

impl Finishes {
    fn room(&mut self) -> bool {
        self.rows += 1;
        self.rows <= MAX_ROWS
    }

    /// A `.pro` price in a finish other than the mill finish.
    pub(super) fn price(&mut self, finish: &str, series: &str, code: &str, p: ProfilePrice) {
        if finish.is_empty() || !self.room() {
            return;
        }
        self.by_finish.entry(clip(finish)).or_default().entry((series.to_string(), code.to_string())).or_insert(p);
    }

    /// A `.CCP` row; false when it has no code, group or usable price.
    pub(super) fn group_price(&mut self, f: &[&str]) -> bool {
        let field = |i: usize| f.get(i).copied().unwrap_or_default();
        let (code, group) = (field(1), field(3));
        let Some(p) = num(field(2)).filter(|v| (0.0..=limits::MAX_PRICE).contains(v)) else { return false };
        if code.is_empty() || group.is_empty() {
            return false;
        }
        if p > 0.0 && self.room() {
            self.by_group.entry(group.to_string()).or_default().entry((field(0).to_string(), code.to_string())).or_insert(p);
        }
        true
    }

    /// A `.cls` row; false for a colour-group row without a colour, name or group id.
    pub(super) fn class(&mut self, f: &[&str]) -> bool {
        let field = |i: usize| f.get(i).copied().unwrap_or_default();
        if field(3) != "5" {
            return true;
        }
        let (colour, name, id) = (clip(field(2)), clip(field(4)), field(5));
        if colour.is_empty() || name.is_empty() || id.is_empty() {
            return false;
        }
        if !self.room() {
            return true;
        }
        self.groups.entry(id.to_string()).or_insert(name);
        let ids = self.members.entry(colour).or_default();
        if !ids.iter().any(|i| i == id) {
            ids.push(id.to_string());
        }
        true
    }

    /// Prices the finishes against the mill-finish prices in `prices` (by series and code) and the
    /// profiles' weights; returns the treatments and sets or adds the colours, keeping `colours`
    /// sorted and within the catalog's limit.
    pub(super) fn apply(
        self,
        series: &[Series],
        prices: &BTreeMap<(String, String), Picked<ProfilePrice>>,
        colours: &mut Vec<Colour>,
        counts: &mut TableCounts,
    ) -> Vec<Treatment> {
        // Weights by series and code, and by code alone for tables that list a profile under
        // another series name (the first series by code wins).
        let mut kg: BTreeMap<(&str, &str), f64> = BTreeMap::new();
        let mut kg_by_code: BTreeMap<&str, f64> = BTreeMap::new();
        for s in series {
            for p in s.profiles.iter().filter(|p| p.kg_m > 0.0) {
                kg.insert((s.code.as_str(), p.code.as_str()), p.kg_m);
                kg_by_code.entry(p.code.as_str()).or_insert(p.kg_m);
            }
        }
        let per_metre = |p: &ProfilePrice, kg_m: f64| match p {
            ProfilePrice::Metre(m) => *m,
            ProfilePrice::Kg(k) => k * kg_m,
        };
        let mut samples: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        let mut take = |name: &str, key: &(String, String), price_m: Option<f64>, p: Option<&ProfilePrice>| {
            let list = samples.entry(name.to_string()).or_default();
            let weight = kg.get(&(key.0.as_str(), key.1.as_str())).or_else(|| kg_by_code.get(key.1.as_str()));
            let (Some((true, base)), Some(&kg_m)) = (prices.get(key), weight) else { return };
            let Some(price_m) = price_m.or_else(|| p.map(|p| per_metre(p, kg_m))) else { return };
            let v = (price_m - per_metre(base, kg_m)) / kg_m;
            if v.is_finite() {
                list.push(v);
            }
        };
        for (name, rows) in &self.by_finish {
            for (key, p) in rows {
                take(name, key, None, Some(p));
            }
        }
        for (id, rows) in &self.by_group {
            let Some(name) = self.groups.get(id) else { continue };
            for (key, p) in rows {
                take(name, key, Some(*p), None);
            }
        }
        let mut price_kg: BTreeMap<String, f64> = BTreeMap::new();
        for (name, mut v) in samples {
            match median(&mut v) {
                Some(m) if (0.0..=limits::MAX_PRICE).contains(&m) => {
                    price_kg.insert(name, (m * 100.0).round() / 100.0);
                    counts.priced_finishes += 1;
                }
                _ => counts.unpriced_finishes += 1,
            }
        }
        // Colour groups: a treatment each, and their colours made with the first priced one.
        let mut treatments: Vec<Treatment> = Vec::new();
        let mut group_names: Vec<&String> = self.groups.values().collect();
        group_names.sort();
        group_names.dedup();
        for name in group_names {
            if let Some(&p) = price_kg.get(name.as_str()) {
                treatments.push(Treatment { code: name.clone(), name: name.clone(), price_kg: p });
            }
        }
        treatments.truncate(limits::MAX_CATALOG_ITEMS);
        counts.treatments = treatments.len();
        let made_with = |colour: &str| -> Option<String> {
            let ids = self.members.get(colour)?;
            ids.iter().filter_map(|id| self.groups.get(id)).find(|n| treatments.iter().any(|t| &t.code == *n)).cloned()
        };
        // A colour priced on its own is not made with its group: its own price is its whole cost.
        for colour in self.members.keys().filter(|c| !price_kg.contains_key(c.as_str())) {
            let Some(group) = made_with(colour) else { continue };
            if upsert(colours, colour, |c| c.treatment = group) {
                counts.grouped_colours += 1;
            }
        }
        // Other finishes: the colour of that code, else a colour of their own.
        let grouped: Vec<&String> = self.groups.values().collect();
        for (name, p) in price_kg {
            if grouped.contains(&&name) {
                continue;
            }
            upsert(colours, &name, |c| c.price_kg = p);
        }
        treatments
    }
}

/// Sets the colour `code` in `colours` (sorted by code) with `set`, adding it, named after its
/// code, when missing and there is room; false when it is missing and there is none.
fn upsert(colours: &mut Vec<Colour>, code: &str, set: impl FnOnce(&mut Colour)) -> bool {
    let at = colours.partition_point(|c| c.code.as_str() < code);
    if colours.get(at).is_none_or(|c| c.code != code) {
        if colours.len() >= limits::MAX_CATALOG_ITEMS {
            return false;
        }
        let new = Colour { code: code.to_string(), name: code.to_string(), rgb: [230, 230, 230], price_kg: 0.0, treatment: String::new() };
        colours.insert(at, new);
    }
    colours.get_mut(at).map(set).is_some()
}

/// The median of `v`, sorting it; `None` when empty.
fn median(v: &mut [f64]) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    let mid = v.get(n / 2).copied()?;
    if n % 2 == 1 {
        return Some(mid);
    }
    Some((v.get(n / 2 - 1).copied()? + mid) / 2.0)
}
