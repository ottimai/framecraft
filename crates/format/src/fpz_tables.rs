//! The data tables in an archive's `Accessori/<maker>/` folder: semicolon-separated text, one row
//! per line, read as data only.
//!
//! - `.pro`: profile prices: series; code; price per metre; finish; ; price per kg; …. A row
//!   gives one of the two prices; a price per kg becomes a price per metre by the profile's weight.
//! - `.fit`: accessories: maker; group; code; coloured code; description; type; unit (1 a piece,
//!   2 a metre, 3 a square metre, 4 a gasket sold by the metre); pack; finish; price; …
//! - `.glt`: glass: group; code; description; weight (kg/m², decimal comma allowed); thickness
//!   (mm); …
//! - `.gla`: glass prices: finish; ; code; price per m²; …
//! - `.clr`: colours: code; name; …
//! - `.PRU`: what a profile is used as: series; code; use code (one row per use). `.PRI` lists
//!   the same uses on one row: series; code; ; ; use; use; ….
//! - `.PRT`: the profile list: series; code; description; …; the glazing rebate (mm) in the sixth
//!   field, which keys the glazing table.
//! - `.kit`, `.kgo` and `.KPS`: accessory kits, their choice groups and the series each kit is
//!   for, read by the `kits` module.
//! - `.cls` and `.CCP`: colour groups and profile prices per group, read by the `colours` module
//!   with the `.pro` rows in other finishes.
//! - `.PNS`: glazing: id; description (the bead family); …; series; glass thickness; rebate; the
//!   bead as `series|code`; a second bead; …; the row's kind (one row per family, thickness and
//!   rebate). A row of kind 2 with two beads has the first at a light's bottom and the second on
//!   the other sides.
//! - `.PNF`: what a glazing row takes with it for each light (the incumbent's glazing-table
//!   accessories): family id; glass thickness; rebate; item kind; maker; series; code;
//!   description; quantity; optional; measure; formula; …; a length offset in field 15; …; the
//!   size system in field 27 (1 size ranges, 2 a count by distance), as a kit row two fields on.
//!   Taken: accessories by the piece (kind 1) with no formula, and gaskets by the metre (kind 4)
//!   measured on the light's glass by the measure code (`1` its height, `2` its width, `3` its
//!   perimeter, `4` three sides, `5` a formula of its width and height), the quantity multiplying
//!   them, of an accessory the archive lists. Optional rows, other kinds, length offsets and rows
//!   on a size system are counted and left out.
//!
//! What the uses, rebates and glazing rows make of a series is in the `setup` module.
//!
//! A table lists an item once per finish. The mill finish (`GR`, *grezzo*, or `MILL FINISH`) is
//! the base price, so its row wins; an item without one takes its first row. Fields that don't parse, prices outside
//! the catalog's limits and glass without a usable thickness are skipped and reported.

use std::collections::{BTreeMap, BTreeSet};

use framecraft_catalog::{Accessory, Colour, Glass, Kit, KitItem, MAX_KIT_FACTOR, Series, Treatment, Unit};
use framecraft_geom::limits;

use super::colours::{self, Finishes};
use super::kits::{self, Kits};
use super::setup::{self, Glazing, SetupCounts};
use super::{ImportReport, clip};

/// The names of the mill finish (*grezzo*), the base price of an item listed per finish.
const MILL: [&str; 4] = ["GR", "GREZZO", "MILL", "MILL FINISH"];
/// The thickest glass taken from a table (mm).
const MAX_GLASS_MM: f64 = 200.0;
/// The heaviest glass taken from a table (kg/m²).
const MAX_GLASS_KG: f64 = 1000.0;
/// The deepest glazing rebate taken from a table (mm).
const MAX_REBATE_MM: f64 = 1000.0;
/// The most use codes kept for one profile.
const MAX_USES: usize = 32;
/// The most bead families a series' glazing table names.
const MAX_BEAD_FAMILIES: usize = 500;

/// A value and whether it came from a mill-finish row.
pub(super) type Picked<T> = (bool, T);

/// What the tables hold, gathered over every table file in the archive.
#[derive(Default)]
pub(super) struct Tables {
    /// Price per metre by series and profile code.
    prices: BTreeMap<(String, String), Picked<ProfilePrice>>,
    /// Price per metre by profile code alone, for profiles listed under another series name.
    by_code: BTreeMap<String, Picked<ProfilePrice>>,
    accessories: BTreeMap<String, Picked<Accessory>>,
    glass: BTreeMap<String, Glass>,
    glass_prices: BTreeMap<String, Picked<f64>>,
    colours: BTreeMap<String, Colour>,
    /// Use codes by series and profile code.
    uses: BTreeMap<(String, String), BTreeSet<u32>>,
    /// Glazing rebate (mm) by series and profile code.
    rebates: BTreeMap<(String, String), f64>,
    glazing: Glazing,
    /// What each glazing row takes with it, by family id, rebate and glass thickness (tenths of a
    /// mm), in the table's order with an accessory's rows added up.
    glazing_items: BTreeMap<(String, i64, i64), Vec<KitItem>>,
    /// `.PNF` rows left out: optional, of another kind, with a formula, an offset or a size system.
    glazing_items_left_out: usize,
    kits: Kits,
    finishes: Finishes,
    /// Rows that didn't parse, by table.
    bad_rows: BTreeMap<&'static str, usize>,
}

/// A profile's price as a table gives it: per metre, else per kg.
#[derive(Clone, Copy)]
pub(super) enum ProfilePrice {
    Metre(f64),
    Kg(f64),
}

/// What the tables added to a catalog, for the report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TableCounts {
    pub priced_profiles: usize,
    pub accessories: usize,
    pub glass: usize,
    pub colours: usize,
    /// Profiles whose role came from the archive's use codes.
    pub roles: usize,
    /// Series given default profiles.
    pub defaults: usize,
    /// Series given glazing-bead rules.
    pub beads: usize,
    /// Bead rules given the accessories their glazing takes (`.PNF`).
    pub bead_rules_with_items: usize,
    /// `.PNF` rows left out: optional, of another kind, with a formula, an offset or a size system,
    /// or of an accessory the archive doesn't list.
    pub glazing_items_left_out: usize,
    pub kits: usize,
    /// Kit rows left out: not accessories by the piece, gaskets by the metre or profiles cut to
    /// length, or on a formula, condition or distance that is not read.
    pub kit_rows_left_out: usize,
    /// Kit items that hang on the window's size (a condition or a count by distance).
    pub kit_items_sized: usize,
    /// Kit items that are profiles cut to length.
    pub kit_profile_items: usize,
    /// Kit items that are gaskets cut to the window's size and a length offset.
    pub kit_offset_items: usize,
    /// Kit items cut, counted or taken on the handle's height (`HND`, `HMAN`).
    pub kit_handle_items: usize,
    /// Profiles copied into a series from another for the kits it takes.
    pub kit_profiles_copied: usize,
    /// Choice groups in the kits, counted once per kit.
    pub kit_groups: usize,
    /// Kit items that are one of a choice group's alternatives.
    pub kit_choice_items: usize,
    /// Of those, the ones picked by default.
    pub kit_choice_picked: usize,
    /// Series given kit rules by their kits' names or the archive's kit–series links.
    pub kit_series: usize,
    /// Of those, the series given one by a link (`.KPS`) alone.
    pub kit_series_linked: usize,
    /// Kit rules given alternatives by the archive's kit groups (`.KNF`).
    pub kit_group_rules: usize,
    /// The alternatives, counted once per rule.
    pub kit_alternatives: usize,
    /// Series given optional kit groups by the archive's kit groups that pick one or none, or any.
    pub optional_series: usize,
    /// Those groups, counted once per series.
    pub optional_groups: usize,
    /// Their kits, counted once per series.
    pub optional_kits: usize,
    /// Kit groups that gave no rule an alternative and no series optional kits.
    pub kit_groups_left_out: usize,
    /// Finishes given a price per kg from the profiles priced in them and in the mill finish.
    pub priced_finishes: usize,
    /// Finishes listed with no usable price: no profile priced both ways, or a median below the
    /// mill finish.
    pub unpriced_finishes: usize,
    /// Colour groups made surface treatments.
    pub treatments: usize,
    /// Colours made with one of them.
    pub grouped_colours: usize,
    /// Profiles' own prices in a finish kept, each pricing that finish on its profile in place of
    /// the finish's rate per kg.
    pub finish_prices: usize,
    /// Hardware makers' selection tables read (`.gu`, `.roto`).
    pub hardware_tables: usize,
    /// Hardware sets made from them, one per one-sash window type.
    pub hardware_sets: usize,
    /// Their kits, one per hand where a table tells the hands apart.
    pub hardware_kits: usize,
    /// The fittings in those kits.
    pub hardware_items: usize,
    /// Selection-table rows left out: not a piece accessory of the archive, or sizes that don't parse.
    pub hardware_rows_left_out: usize,
    /// Window types for two sashes or more, left out.
    pub hardware_multi_sash: usize,
}

/// What the tables add to a catalog.
pub(super) struct Added {
    pub accessories: Vec<Accessory>,
    pub glass: Vec<Glass>,
    pub colours: Vec<Colour>,
    pub kits: Vec<Kit>,
    pub treatments: Vec<Treatment>,
    pub counts: TableCounts,
}

/// A number as the tables write it: `.` or `,` as the decimal mark, finite.
pub(super) fn num(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    s.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Whether `finish` names the mill finish.
fn is_mill(finish: &str) -> bool {
    MILL.iter().any(|m| finish.eq_ignore_ascii_case(m))
}

/// A price: a number from 0 up to the catalog's limit.
fn price(s: &str) -> Option<f64> {
    num(s).filter(|v| (0.0..=limits::MAX_PRICE).contains(v))
}

/// Keeps `value` under `key` unless a row already there wins: a mill-finish row beats any
/// other, and otherwise the first row stays.
fn pick<K: Ord, T>(map: &mut BTreeMap<K, Picked<T>>, key: K, mill: bool, value: T) {
    match map.get(&key) {
        Some((true, _)) => {}
        Some((false, _)) if !mill => {}
        _ => {
            map.insert(key, (mill, value));
        }
    }
}

impl Tables {
    /// Whether `ext` (lowercase, without the dot) names a table this reader takes.
    pub(super) fn takes(ext: &str) -> bool {
        matches!(ext, "pro" | "fit" | "glt" | "gla" | "clr" | "pru" | "pri" | "prt" | "pns" | "pnf" | "kit" | "kgo" | "kps" | "knf" | "cls" | "ccp")
    }

    /// Reads one table file.
    pub(super) fn read(&mut self, ext: &str, text: &str) {
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let f: Vec<&str> = line.split(';').map(str::trim).collect();
            let field = |i: usize| f.get(i).copied().unwrap_or_default();
            let ok = match ext {
                "pro" => self.profile_price(field(0), field(1), field(2), field(3), field(5)),
                "fit" => self.accessory(field(2), field(4), field(6), field(8), field(9)),
                "glt" => self.glass(field(1), field(2), field(3), field(4)),
                "gla" => self.glass_price(field(0), field(2), field(3)),
                "clr" => self.colour(field(0), field(1)),
                "pru" => self.uses(field(0), field(1), f.get(2..3).unwrap_or_default()),
                "pri" => self.uses(field(0), field(1), f.get(4..f.len().min(14)).unwrap_or_default()),
                "prt" => self.rebate(field(0), field(1), field(5)),
                "pns" => self.glazing_row(field(4), field(5), field(6), [field(7), field(8)], [field(0), field(1)], field(11)),
                "pnf" => self.glazing_item(&f),
                "kit" => self.kits.row(&f),
                "kgo" => self.kits.group(&f),
                "kps" => self.kits.link(&f),
                "knf" => self.kits.member(&f),
                "cls" => self.finishes.class(&f),
                "ccp" => self.finishes.group_price(&f),
                _ => true,
            };
            if !ok {
                let table = match ext {
                    "pro" => "profile prices",
                    "fit" => "accessories",
                    "glt" => "glass",
                    "gla" => "glass prices",
                    "pru" | "pri" => "profile uses",
                    "prt" => "profile list",
                    "pns" => "glazing",
                    "pnf" => "glazing accessories",
                    "kit" => "kits",
                    "kgo" => "kit choice groups",
                    "kps" => "kit series links",
                    "knf" => "kit groups",
                    "cls" => "colour groups",
                    "ccp" => "colour-group prices",
                    _ => "colours",
                };
                *self.bad_rows.entry(table).or_default() += 1;
            }
        }
    }

    fn profile_price(&mut self, series: &str, code: &str, value: &str, finish: &str, per_kg: &str) -> bool {
        let (Some(m), false) = (price(value), code.is_empty()) else { return false };
        let kg = if per_kg.is_empty() { Some(0.0) } else { price(per_kg) };
        let Some(kg) = kg else { return false };
        let p = match (m > 0.0, kg > 0.0) {
            (true, _) => ProfilePrice::Metre(m),
            (false, true) => ProfilePrice::Kg(kg),
            // Listed without a price: nothing to take.
            (false, false) => return true,
        };
        let mill = is_mill(finish);
        if !mill {
            self.finishes.price(finish, series, code, p);
        }
        pick(&mut self.prices, (series.to_string(), code.to_string()), mill, p);
        pick(&mut self.by_code, code.to_string(), mill, p);
        true
    }

    fn accessory(&mut self, code: &str, description: &str, unit: &str, finish: &str, value: &str) -> bool {
        if code.is_empty() {
            return false;
        }
        let Some(p) = price(value).or_else(|| value.is_empty().then_some(0.0)) else { return false };
        let a = Accessory {
            code: clip(code),
            description: clip(description),
            // By the metre: linear accessories and gaskets. Square-metre items are priced per
            // piece until the catalog has that unit.
            unit: if matches!(unit, "2" | "4") { Unit::Metre } else { Unit::Piece },
            price: p,
        };
        pick(&mut self.accessories, a.code.clone(), is_mill(finish), a);
        true
    }

    fn glass(&mut self, code: &str, description: &str, kg: &str, thickness: &str) -> bool {
        let Some(t) = num(thickness).filter(|t| *t > 0.0 && *t <= MAX_GLASS_MM) else { return false };
        if code.is_empty() {
            return false;
        }
        let kg_m2 = num(kg).filter(|k| (0.0..=MAX_GLASS_KG).contains(k)).unwrap_or(0.0);
        self.glass.entry(clip(code)).or_insert_with(|| Glass {
            code: clip(code),
            description: clip(description),
            thickness: t,
            price_m2: 0.0,
            kg_m2,
            min_area_m2: 0.0,
            ug: 0.0,
            psi: 0.0,
        });
        true
    }

    fn glass_price(&mut self, finish: &str, code: &str, value: &str) -> bool {
        let (Some(p), false) = (price(value), code.is_empty()) else { return false };
        pick(&mut self.glass_prices, clip(code), is_mill(finish), p);
        true
    }

    fn colour(&mut self, code: &str, name: &str) -> bool {
        if code.is_empty() {
            return false;
        }
        let name = if name.is_empty() { code } else { name };
        self.colours.entry(clip(code)).or_insert_with(|| Colour {
            code: clip(code),
            name: clip(name),
            rgb: [230, 230, 230],
            price_kg: 0.0,
            treatment: String::new(),
        });
        true
    }

    /// A profile's use codes; `0` fills unused fields.
    fn uses(&mut self, series: &str, code: &str, uses: &[&str]) -> bool {
        if series.is_empty() || code.is_empty() || uses.is_empty() {
            return false;
        }
        let mut codes = Vec::new();
        for u in uses.iter().filter(|u| !u.is_empty()) {
            match u.parse::<u32>() {
                Ok(0) => {}
                Ok(n) => codes.push(n),
                Err(_) => return false,
            }
        }
        let set = self.uses.entry((series.to_string(), code.to_string())).or_default();
        // A profile has a handful of uses; a hostile table can't grow one without bound.
        set.extend(codes.into_iter().take(MAX_USES.saturating_sub(set.len())));
        true
    }

    fn rebate(&mut self, series: &str, code: &str, rebate: &str) -> bool {
        if series.is_empty() || code.is_empty() {
            return false;
        }
        match num(rebate) {
            Some(r) if r > 0.0 && r <= MAX_REBATE_MM => {
                self.rebates.entry((series.to_string(), code.to_string())).or_insert(r);
                true
            }
            Some(r) => r == 0.0,
            None => rebate.is_empty(),
        }
    }

    /// A glazing row: the series, the glass thickness and the holder's rebate it is for, its
    /// bead (and a second one), the bead family it belongs to (the row's description) and its
    /// kind. A row of kind 2 with a second bead puts the first at a light's bottom and the second
    /// on the other sides (three snap-in beads over a clipped one); any other row has its first
    /// bead all round.
    fn glazing_row(&mut self, series: &str, thickness: &str, rebate: &str, beads: [&str; 2], family: [&str; 2], kind: &str) -> bool {
        let [id, family] = family;
        let t = num(thickness).filter(|t| *t > 0.0 && *t <= MAX_GLASS_MM);
        let r = num(rebate).filter(|r| *r >= 0.0 && *r <= MAX_REBATE_MM);
        let (Some(t), Some(r), false) = (t, r, series.is_empty()) else { return false };
        let [first, second] = beads;
        if first.is_empty() {
            // Glass slid into the profile: no bead.
            return true;
        }
        let split = |bead: &str| {
            let (series, code) = bead.split_once('|').unwrap_or(("", bead));
            (series.trim().to_string(), code.trim().to_string())
        };
        let (first_series, first_code) = split(first);
        if first_code.is_empty() {
            return false;
        }
        let id = clip(id).to_ascii_uppercase();
        let row = match split(second) {
            (series, code) if !code.is_empty() && kind.trim() == "2" => {
                setup::RowBeads { series, code, bottom_series: first_series, bottom: first_code, id, items: Vec::new() }
            }
            _ => setup::RowBeads { series: first_series, code: first_code, id, ..setup::RowBeads::default() },
        };
        let family: String = family.trim().chars().take(limits::MAX_TEXT).collect();
        let families = self.glazing.entry(series.to_string()).or_default();
        let at = match families.iter().position(|(name, _)| *name == family) {
            Some(i) => i,
            None if families.len() < MAX_BEAD_FAMILIES => {
                families.push((family, setup::Rows::new()));
                families.len() - 1
            }
            // A hostile table can't grow a series' families without bound.
            None => return false,
        };
        let Some((_, rows)) = families.get_mut(at) else { return false };
        rows.entry(setup::tenths(r)).or_default().entry(setup::tenths(t)).or_insert(row);
        true
    }

    /// A `.PNF` row: one accessory a glazing row takes for each light. False when it has no family
    /// id, code, thickness, rebate or usable quantity; true, counted, when it is left out.
    fn glazing_item(&mut self, f: &[&str]) -> bool {
        let field = |i: usize| f.get(i).copied().unwrap_or_default();
        let id = clip(field(0)).to_ascii_uppercase();
        let code = clip(field(6));
        let t = num(field(1)).filter(|t| *t > 0.0 && *t <= MAX_GLASS_MM);
        let r = num(field(2)).filter(|r| *r >= 0.0 && *r <= MAX_REBATE_MM);
        let qty = num(field(8)).filter(|q| *q > 0.0 && *q <= f64::from(limits::MAX_QTY));
        let (Some(t), Some(r), Some(qty), false, false) = (t, r, qty, id.is_empty(), code.is_empty()) else { return false };
        let plain = |s: &str| s.trim().is_empty() || num(s).is_some_and(|v| v == 0.0);
        let offset = plain(field(14));
        let system = plain(field(26));
        let item = match field(3).trim() {
            "1" if field(11).trim().is_empty() => Some(KitItem::each(code.clone(), qty)),
            // The measure code is written as a number (`3.0000`).
            "4" => num(field(10))
                .filter(|m| m.fract() == 0.0 && (1.0..=5.0).contains(m))
                .and_then(|m| kits::measure(&format!("{m}"), field(11)))
                .map(|(w, h)| KitItem::length(code.clone(), 1.0, (qty * w).min(MAX_KIT_FACTOR), (qty * h).min(MAX_KIT_FACTOR))),
            _ => None,
        };
        let key = (id, setup::tenths(r), setup::tenths(t));
        let room = self.glazing_items.contains_key(&key) || self.glazing_items.len() < limits::MAX_CATALOG_ITEMS;
        let (Some(item), true, true, false, true) = (item, offset, system, field(9).trim() == "1", room) else {
            self.glazing_items_left_out += 1;
            return true;
        };
        let items = self.glazing_items.entry(key).or_default();
        let length = item.width != 0.0 || item.height != 0.0;
        let full = items.len() >= limits::MAX_CATALOG_ITEMS;
        match items.iter_mut().find(|i| i.accessory == code && (i.width != 0.0 || i.height != 0.0) == length) {
            // An accessory listed twice for one row adds up, as the incumbent counts both.
            Some(i) if length => {
                (i.width, i.height) = ((i.width + item.width).min(MAX_KIT_FACTOR), (i.height + item.height).min(MAX_KIT_FACTOR));
            }
            Some(i) => i.qty = (i.qty + item.qty).min(f64::from(limits::MAX_QTY)),
            None if !full => items.push(item),
            None => self.glazing_items_left_out += 1,
        }
        true
    }

    /// Prices the profiles in `series`, sets the series up, and returns the accessories, glass,
    /// colours and kits, each sorted by code and capped at the catalog's limit.
    pub(super) fn apply(mut self, series: &mut [Series], report: &mut ImportReport) -> Added {
        let mut counts = TableCounts::default();
        for s in series.iter_mut() {
            for p in &mut s.profiles {
                let found = self.prices.get(&(s.code.clone(), p.code.clone())).or_else(|| self.by_code.get(&p.code));
                let price_m = match found {
                    Some((_, ProfilePrice::Metre(m))) => *m,
                    Some((_, ProfilePrice::Kg(kg))) => kg * p.kg_m,
                    None => 0.0,
                };
                if price_m > 0.0 && price_m <= limits::MAX_PRICE {
                    // To the cent, as a price list writes it.
                    p.price_m = (price_m * 100.0).round() / 100.0;
                    counts.priced_profiles += 1;
                }
            }
        }
        let cap = |what: &str, n: usize, report: &mut ImportReport| {
            if n > limits::MAX_CATALOG_ITEMS {
                report.skip(format!("{what}: {} beyond the first {} left out", n - limits::MAX_CATALOG_ITEMS, limits::MAX_CATALOG_ITEMS));
            }
        };
        cap("accessories", self.accessories.len(), report);
        cap("glass", self.glass.len(), report);
        cap("colours", self.colours.len(), report);
        let accessories: Vec<Accessory> = self.accessories.into_values().map(|(_, a)| a).take(limits::MAX_CATALOG_ITEMS).collect();
        let prices = self.glass_prices;
        let glass: Vec<Glass> = self
            .glass
            .into_values()
            .map(|mut g| {
                if let Some((_, p)) = prices.get(&g.code) {
                    g.price_m2 = *p;
                }
                g
            })
            .take(limits::MAX_CATALOG_ITEMS)
            .collect();
        let mut colours: Vec<Colour> = self.colours.into_values().take(limits::MAX_CATALOG_ITEMS).collect();
        let listed: BTreeSet<&str> = accessories.iter().map(|a| a.code.as_str()).collect();
        counts.glazing_items_left_out = self.glazing_items_left_out + join_glazing_items(&mut self.glazing, &self.glazing_items, &listed);
        let SetupCounts { roles, defaults, beads } = setup::set_up(series, &self.uses, &self.rebates, &self.glazing, &glass, &mut colours);
        counts.bead_rules_with_items = series.iter().flat_map(|s| &s.beads).filter(|b| !b.items.is_empty()).count();
        counts.roles = roles;
        counts.defaults = defaults;
        counts.beads = beads;
        for (table, n) in self.bad_rows {
            report.skip(format!("{table}: {n} {} without a usable code, price or thickness", if n == 1 { "row" } else { "rows" }));
        }
        counts.kit_rows_left_out = self.kits.left_out;
        let links = self.kits.take_links();
        let kit_groups = self.kits.take_kit_groups();
        let sources = self.kits.take_sources();
        let profiles: BTreeSet<&str> = series.iter().flat_map(|s| s.profiles.iter().map(|p| p.code.as_str())).collect();
        let (kits, choices) = self.kits.build(&accessories, &profiles);
        (counts.kit_groups, counts.kit_choice_items, counts.kit_choice_picked) = (choices.groups, choices.items, choices.picked);
        let attached = kits::attach(series, &kits, &links);
        (counts.kit_series, counts.kit_series_linked) = (attached.series, attached.linked);
        let grouped = kits::group_alternatives(series, &kits, &kit_groups);
        (counts.kit_group_rules, counts.kit_alternatives) = (grouped.rules, grouped.alternatives);
        let optional = kits::optional_kits(series, &kits, &kit_groups, &links);
        (counts.optional_series, counts.optional_groups, counts.optional_kits) = (optional.series, optional.groups, optional.kits);
        counts.kit_groups_left_out = kit_groups.left_out(|id| grouped.used.contains(id) || optional.used.contains(id));
        counts.kit_profiles_copied = kits::copy_profiles(series, &kits, &sources);
        counts.kit_profile_items = kits.iter().flat_map(|k| &k.items).filter(|i| i.profile).count();
        counts.kit_offset_items = kits.iter().flat_map(|k| &k.items).filter(|i| !i.profile && i.cut.is_some()).count();
        counts.kit_handle_items = kits.iter().flat_map(|k| &k.items).filter(|i| i.on_handle()).count();
        counts.kits = kits.len();
        counts.kit_items_sized = kits.iter().flat_map(|k| &k.items).filter(|i| !i.when.is_empty() || i.every.is_some()).count();
        let (treatments, listed) = self.finishes.apply(series, &self.prices, &mut colours, &mut counts);
        counts.finish_prices = colours::attach(series, &listed);
        counts.accessories = accessories.len();
        counts.glass = glass.len();
        counts.colours = colours.len();
        Added { accessories, glass, colours, kits, treatments, counts }
    }
}

/// Gives each glazing row the accessories `found` lists for it (by family id, rebate and glass
/// thickness), of accessories in `listed`; returns how many items name another accessory, left
/// out.
fn join_glazing_items(glazing: &mut Glazing, found: &BTreeMap<(String, i64, i64), Vec<KitItem>>, listed: &BTreeSet<&str>) -> usize {
    for (_, rows) in glazing.values_mut().flatten() {
        for (r, by_thickness) in rows.iter_mut() {
            for (t, row) in by_thickness.iter_mut() {
                let Some(items) = found.get(&(row.id.clone(), *r, *t)) else { continue };
                row.items = items.iter().filter(|i| listed.contains(i.accessory.as_str())).cloned().collect();
            }
        }
    }
    found.values().flatten().filter(|i| !listed.contains(i.accessory.as_str())).count()
}
