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
//!
//! A table lists an item once per finish. The mill finish (`GR`, *grezzo*) is the base price, so
//! its row wins; an item without one takes its first row. Fields that don't parse, prices outside
//! the catalog's limits and glass without a usable thickness are skipped and reported.

use std::collections::BTreeMap;

use framecraft_catalog::{Accessory, Colour, Glass, Series, Unit};
use framecraft_geom::limits;

use super::{ImportReport, clip};

/// The mill finish: the base price of an item listed per finish.
const MILL: &str = "GR";
/// The thickest glass taken from a table (mm).
const MAX_GLASS_MM: f64 = 200.0;
/// The heaviest glass taken from a table (kg/m²).
const MAX_GLASS_KG: f64 = 1000.0;

/// A value and whether it came from a mill-finish row.
type Picked<T> = (bool, T);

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
    /// Rows that didn't parse, by table.
    bad_rows: BTreeMap<&'static str, usize>,
}

/// A profile's price as a table gives it: per metre, else per kg.
#[derive(Clone, Copy)]
enum ProfilePrice {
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
}

/// A number as the tables write it: `.` or `,` as the decimal mark, finite.
fn num(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    s.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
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
        matches!(ext, "pro" | "fit" | "glt" | "gla" | "clr")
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
                _ => true,
            };
            if !ok {
                let table = match ext {
                    "pro" => "profile prices",
                    "fit" => "accessories",
                    "glt" => "glass",
                    "gla" => "glass prices",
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
        let mill = finish.eq_ignore_ascii_case(MILL);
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
        pick(&mut self.accessories, a.code.clone(), finish.eq_ignore_ascii_case(MILL), a);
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
        pick(&mut self.glass_prices, clip(code), finish.eq_ignore_ascii_case(MILL), p);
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

    /// Prices the profiles in `series` and returns the accessories, glass and colours, each
    /// sorted by code and capped at the catalog's limit.
    pub(super) fn apply(self, series: &mut [Series], report: &mut ImportReport) -> (Vec<Accessory>, Vec<Glass>, Vec<Colour>, TableCounts) {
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
        let colours: Vec<Colour> = self.colours.into_values().take(limits::MAX_CATALOG_ITEMS).collect();
        for (table, n) in self.bad_rows {
            report.skip(format!("{table}: {n} {} without a usable code, price or thickness", if n == 1 { "row" } else { "rows" }));
        }
        counts.accessories = accessories.len();
        counts.glass = glass.len();
        counts.colours = colours.len();
        (accessories, glass, colours, counts)
    }
}
