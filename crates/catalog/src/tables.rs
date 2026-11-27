//! The catalog's other archives: panels, surface treatments, accessory kits, labour rates,
//! miscellaneous expenses, estimate configurations, thermal transmittance overrides and CE
//! certificates. Every table is optional in a catalog file, so a catalog written before they
//! existed loads unchanged; an empty table changes no calculation.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::Applies;

/// An opaque infill (a sandwich panel, a sheet) a light takes instead of glass. A light names it
/// by code like a glass type; panel and glass codes share one namespace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub code: String,
    #[serde(default)]
    pub description: String,
    /// Total thickness (mm): picks the glazing bead.
    pub thickness: f64,
    #[serde(default)]
    pub price_m2: f64,
    #[serde(default)]
    pub kg_m2: f64,
    /// Thermal transmittance of the panel, Up (W/m²K).
    #[serde(default)]
    pub ug: f64,
}

/// A surface treatment (powder coating, anodising, a foil) a colour is made with. Its price per kg
/// adds to the colour's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Treatment {
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub price_kg: f64,
}

/// A named set of accessories a kit rule can add in one go ("tilt-turn hardware set").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kit {
    pub code: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub items: Vec<KitItem>,
}

/// One accessory of a [`Kit`]: how many (pieces or metres) one kit holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitItem {
    pub accessory: String,
    pub qty: f64,
    /// With `width` or `height` set, the item is a length that follows the window: `qty` ×
    /// (`width` × the window's width + `height` × its height), in metres (a gasket around a
    /// sash: 2 and 2).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub width: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub height: f64,
    /// The item is in the kit only on a window where every one of these sizes is in its range
    /// (a heavier hinge from 1200 mm high).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<KitRange>,
    /// The count grows with a size of the window: one more for every whole `mm` of it, but never
    /// fewer than `qty` (locking points along the height).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub every: Option<KitEvery>,
    /// The item is one of a choice group's alternatives, in the kit only when picked (a handle
    /// in one of two finishes, corner cleats or a welded corner).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choice: Option<KitChoice>,
    /// The item is a profile of the window's series cut to length, not an accessory: `accessory`
    /// names the profile, and the window takes `qty` pieces (counted as any item's quantity is),
    /// each [`KitItem::cut`] long (a drive rod cut to the sash's height less 57 mm).
    #[serde(default, skip_serializing_if = "is_false")]
    pub profile: bool,
    /// The length of one piece (mm). Of a profile, each piece cut; of an accessory by the metre,
    /// each run, the item's metres `qty` × this ÷ 1000 (a gasket round the window less 40 mm).
    /// Takes the place of `width` and `height`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<KitDim>,
}

/// How many of a choice group's items a window takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pick {
    /// Exactly one.
    #[default]
    One,
    /// One or none.
    UpToOne,
    /// Any of them, or none.
    Any,
}

/// The choice group a kit item belongs to. A kit's items with the same group name are one group,
/// all with the same [`Pick`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitChoice {
    pub group: String,
    #[serde(default)]
    pub pick: Pick,
    /// Picked unless the job picks otherwise.
    #[serde(default, skip_serializing_if = "is_false")]
    pub default: bool,
    /// The named alternative the item is part of ("Scontro antieffrazione", the strikers of a
    /// burglar-resistant lock): the items of one group with the same name are picked together.
    /// Empty: the item's accessory is an alternative of its own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub option: String,
}

/// The most size conditions one kit item can have.
pub const MAX_KIT_CONDITIONS: usize = 8;

/// The largest size (mm) a kit condition or count is measured against: well past any window's
/// perimeter.
pub const MAX_KIT_SIZE: f64 = 1_000_000.0;

/// The sizes of one window a kit is measured on (mm).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct KitSizes {
    pub width: f64,
    pub height: f64,
    /// The width of the sash the kit is fitted to (0 when there is none).
    pub sash: f64,
    /// The height of that sash (0 when there is none).
    pub sash_height: f64,
    /// The height of its handle (0 when there is none): the incumbent's HND, asked when a window
    /// goes into a job.
    pub handle: f64,
}

/// A size of the window, as `width` × its width + `height` × its height + `sash` × the width of
/// its sash + `sash_height` × the sash's height + `handle` × the height of its handle + `mm`
/// (mm): the height is `height: 1`, three sides (2H+L) `width: 1, height: 2`, and "the width less
/// 300 mm" `width: 1, mm: -300`.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitDim {
    #[serde(default, skip_serializing_if = "is_zero")]
    pub width: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub height: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sash: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sash_height: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub handle: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub mm: f64,
}

impl KitDim {
    const ZERO: KitDim = KitDim { width: 0.0, height: 0.0, sash: 0.0, sash_height: 0.0, handle: 0.0, mm: 0.0 };
    pub const WIDTH: KitDim = KitDim { width: 1.0, ..KitDim::ZERO };
    pub const HEIGHT: KitDim = KitDim { height: 1.0, ..KitDim::ZERO };
    pub const SASH: KitDim = KitDim { sash: 1.0, ..KitDim::ZERO };
    pub const SASH_HEIGHT: KitDim = KitDim { sash_height: 1.0, ..KitDim::ZERO };
    pub const HANDLE: KitDim = KitDim { handle: 1.0, ..KitDim::ZERO };

    /// The size on a window (mm).
    pub fn on(&self, at: KitSizes) -> f64 {
        self.width * at.width + self.height * at.height + self.sash * at.sash + self.sash_height * at.sash_height + self.handle * at.handle + self.mm
    }
}

/// A size condition: `of` between `min` and `max` (mm), both included.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitRange {
    pub of: KitDim,
    #[serde(default)]
    pub min: f64,
    pub max: f64,
}

impl KitRange {
    pub fn holds(&self, at: KitSizes) -> bool {
        let v = self.of.on(at);
        v.is_finite() && v >= self.min && v <= self.max
    }
}

/// A count by distance: as many as there are whole `mm` in `of`, kept between the item's own
/// quantity and `max` (0: no maximum).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitEvery {
    pub of: KitDim,
    pub mm: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub max: f64,
}

impl KitEvery {
    /// The count on a window, never below `base`.
    pub fn count(&self, base: f64, at: KitSizes) -> f64 {
        let along = self.of.on(at);
        if !(along.is_finite() && self.mm.is_finite() && self.mm > 0.0) {
            return base;
        }
        let mut n = (along / self.mm).floor().clamp(0.0, f64::from(framecraft_geom::limits::MAX_QTY));
        if self.max > 0.0 {
            n = n.min(self.max);
        }
        n.max(base)
    }
}

impl KitItem {
    /// A fixed quantity of an accessory.
    pub fn each(accessory: impl Into<String>, qty: f64) -> KitItem {
        KitItem { accessory: accessory.into(), qty, width: 0.0, height: 0.0, when: Vec::new(), every: None, choice: None, profile: false, cut: None }
    }

    /// A length of an accessory that follows the window (see [`KitItem::width`]).
    pub fn length(accessory: impl Into<String>, qty: f64, width: f64, height: f64) -> KitItem {
        KitItem { width, height, ..KitItem::each(accessory, qty) }
    }

    /// `qty` pieces of a profile, each `cut` long (see [`KitItem::profile`]).
    pub fn pieces(profile: impl Into<String>, qty: f64, cut: KitDim) -> KitItem {
        KitItem { profile: true, cut: Some(cut), ..KitItem::each(profile, qty) }
    }

    /// The length (mm) of one piece on a window of these sizes, for an item with a
    /// [`KitItem::cut`].
    pub fn piece(&self, at: KitSizes) -> Option<f64> {
        self.cut.map(|c| c.on(at))
    }

    /// Whether the item is cut, counted or taken on the handle's height.
    pub fn on_handle(&self) -> bool {
        self.cut.is_some_and(|c| c.handle != 0.0) || self.every.is_some_and(|e| e.of.handle != 0.0) || self.when.iter().any(|r| r.of.handle != 0.0)
    }

    /// What picks the item in its choice group: its named option, else its accessory.
    pub fn key(&self) -> &str {
        match &self.choice {
            Some(c) if !c.option.is_empty() => &c.option,
            _ => &self.accessory,
        }
    }

    /// How many one kit holds on a window of these sizes (pieces, or metres of a length): none
    /// when a size condition fails, or for a profile whose pieces come to no length.
    pub fn amount(&self, at: KitSizes) -> f64 {
        if !self.when.iter().all(|r| r.holds(at)) {
            return 0.0;
        }
        let n = self.every.map_or(self.qty, |e| e.count(self.qty, at));
        let q = match self.piece(at) {
            Some(mm) if self.profile => {
                if mm > 0.0 {
                    n
                } else {
                    0.0
                }
            }
            Some(mm) => n * mm / 1000.0,
            None if self.width == 0.0 && self.height == 0.0 => n,
            None => n * (self.width * at.width + self.height * at.height) / 1000.0,
        };
        if q.is_finite() && q > 0.0 { q } else { 0.0 }
    }
}

/// A kit's choice group: its name, how many to pick and its alternatives (the items'
/// [`KitItem::key`]s: accessory codes, or named options), each once in item order, with the ones
/// picked by default.
#[derive(Debug, Clone, PartialEq)]
pub struct KitGroup<'a> {
    pub name: &'a str,
    pub pick: Pick,
    pub keys: Vec<&'a str>,
    pub defaults: Vec<&'a str>,
}

/// The alternatives (keys) a job takes in some of a kit's choice groups instead of the defaults,
/// by group name.
pub type Chosen<'a> = BTreeMap<&'a str, &'a [String]>;

impl Kit {
    /// The kit's choice groups, in the order their first items come.
    pub fn groups(&self) -> Vec<KitGroup<'_>> {
        let mut groups: Vec<KitGroup<'_>> = Vec::new();
        let mut at: BTreeMap<&str, usize> = BTreeMap::new();
        let mut seen: BTreeSet<(&str, &str)> = BTreeSet::new();
        for (i, c) in self.items.iter().filter_map(|i| i.choice.as_ref().map(|c| (i, c))) {
            let g = *at.entry(&c.group).or_insert_with(|| {
                groups.push(KitGroup { name: &c.group, pick: c.pick, keys: Vec::new(), defaults: Vec::new() });
                groups.len() - 1
            });
            let Some(group) = groups.get_mut(g) else { continue };
            let key = i.key();
            if seen.insert((&c.group, key)) {
                group.keys.push(key);
            }
            if c.default && !group.defaults.contains(&key) {
                group.defaults.push(key);
            }
        }
        groups
    }

    /// Whether a job can take `items` (alternatives' keys) in the choice group `group`: each is one
    /// of its alternatives, named once, and there are as many as the group allows.
    pub fn check_pick(&self, group: &str, items: &[String]) -> Result<(), String> {
        let groups = self.groups();
        let Some(g) = groups.iter().find(|g| g.name == group) else {
            return Err(format!("kit {} has no choice group `{group}`", self.code));
        };
        for (n, item) in items.iter().enumerate() {
            if !g.keys.contains(&item.as_str()) {
                return Err(format!("kit {}'s group `{group}` has no alternative `{item}`", self.code));
            }
            if items.iter().take(n).any(|i| i == item) {
                return Err(format!("`{item}` is named twice"));
            }
        }
        match (g.pick, items.len()) {
            (Pick::One, n) if n != 1 => Err(format!("kit {}'s group `{group}` takes exactly one", self.code)),
            (Pick::UpToOne, n) if n > 1 => Err(format!("kit {}'s group `{group}` takes one or none", self.code)),
            _ => Ok(()),
        }
    }

    /// Whether each item (in order) is in the kit on a window of these sizes: every item outside a
    /// choice group; of a group in `chosen`, the items of the alternatives it names; of the others,
    /// the items picked by default, or for a group of exactly one with none picked, its first
    /// item that fits the window.
    pub fn taken(&self, at: KitSizes, chosen: &Chosen<'_>) -> Vec<bool> {
        // Per group: whether it is one with none picked, and whether that one is found.
        let mut open: BTreeMap<&str, bool> = BTreeMap::new();
        let mut picked: BTreeSet<&str> = BTreeSet::new();
        for c in self.items.iter().filter_map(|i| i.choice.as_ref()) {
            if c.default {
                picked.insert(&c.group);
            } else if c.pick == Pick::One {
                open.insert(&c.group, false);
            }
        }
        self.items
            .iter()
            .map(|i| match &i.choice {
                None => true,
                Some(c) => match chosen.get(c.group.as_str()) {
                    Some(keys) => keys.iter().any(|k| k == i.key()),
                    None if c.default => true,
                    None if picked.contains(c.group.as_str()) => false,
                    None => match open.get_mut(c.group.as_str()) {
                        Some(found @ false) => {
                            *found = i.amount(at) > 0.0;
                            *found
                        }
                        _ => false,
                    },
                },
            })
            .collect()
    }

    /// How many of each item (in order) one kit holds on a window of these sizes, of the choice
    /// groups the items [`Kit::taken`] takes.
    pub fn amounts(&self, at: KitSizes, chosen: &Chosen<'_>) -> Vec<f64> {
        self.items.iter().zip(self.taken(at, chosen)).map(|(i, t)| if t { i.amount(at) } else { 0.0 }).collect()
    }

    /// The handle height (mm) to measure the kit on when the job gives none: the highest its
    /// items are made for (a condition on [`KitDim::HANDLE`] alone, its lowest end) among those
    /// whose other conditions hold at `at`. Items outside choice groups decide; when none of them
    /// names a handle height, every item does. None when no item names one.
    pub fn handle_height(&self, at: KitSizes) -> Option<f64> {
        let highest = |base: bool| {
            self.items
                .iter()
                .filter(|i| !base || i.choice.is_none())
                .filter(|i| i.when.iter().filter(|r| r.of != KitDim::HANDLE).all(|r| r.holds(at)))
                .flat_map(|i| i.when.iter().filter(|r| r.of == KitDim::HANDLE).map(|r| r.min))
                .filter(|h| h.is_finite())
                .fold(None, |best: Option<f64>, h| Some(best.map_or(h, |b| b.max(h))))
        };
        highest(true).or_else(|| highest(false))
    }
}

/// A hardware maker's set for one kind of sash, from its selection table (the incumbent's Roto
/// and GU tables, "Finestra 1 anta DK"): the kit a sash hinged on the left takes and the one a
/// sash hinged on the right takes, the same kit when the hand makes no difference. A job item
/// takes a set by code; each of its sashes of that kind takes the set's kit for its hand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HardwareSet {
    pub code: String,
    #[serde(default)]
    pub description: String,
    /// The hardware maker (GU, ROTO).
    #[serde(default)]
    pub maker: String,
    /// The sashes the set fits: casement, tilt_turn or hung.
    pub applies: Applies,
    /// The kit of a sash hinged on the left, as drawn.
    pub left: String,
    /// The kit of a sash hinged on the right.
    pub right: String,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// The production phases labour is charged by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Cutting,
    Machining,
    Assembly,
    Installation,
}

impl Phase {
    pub const ALL: [Phase; 4] = [Phase::Cutting, Phase::Machining, Phase::Assembly, Phase::Installation];

    pub fn name(self) -> &'static str {
        match self {
            Phase::Cutting => "cutting",
            Phase::Machining => "machining",
            Phase::Assembly => "assembly",
            Phase::Installation => "installation",
        }
    }
}

/// An hourly labour cost for one production phase ("assembly, two fitters").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabourRate {
    pub code: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub phase: Phase,
    /// Cost per hour.
    pub rate_h: f64,
}

/// What a miscellaneous expense is counted on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExpenseBasis {
    /// Once for the whole job, shared among its windows.
    #[default]
    Job,
    /// Once per position.
    Position,
    /// Once per window made.
    Piece,
    /// Per square metre of window made.
    SquareMetre,
}

/// A cost that is neither material nor labour (transport, scaffolding, disposal of old windows).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expense {
    pub code: String,
    #[serde(default)]
    pub description: String,
    pub amount: f64,
    #[serde(default)]
    pub basis: ExpenseBasis,
}

/// A named set of estimate percentages, labour rates and expenses a job can take in one go.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EstimateConfig {
    pub code: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "pct_waste")]
    pub waste_pct: f64,
    #[serde(default = "pct_general")]
    pub general_pct: f64,
    #[serde(default = "pct_profit")]
    pub profit_pct: f64,
    #[serde(default)]
    pub commission_pct: f64,
    #[serde(default)]
    pub misc_pct: f64,
    #[serde(default)]
    pub discount_pct: f64,
    #[serde(default = "pct_vat")]
    pub vat_pct: f64,
    /// Labour rates (codes), each setting the hourly rate of its phase.
    #[serde(default)]
    pub labour: Vec<String>,
    /// Miscellaneous expenses (codes) the job is charged.
    #[serde(default)]
    pub expenses: Vec<String>,
}

fn pct_waste() -> f64 {
    10.0
}
fn pct_general() -> f64 {
    15.0
}
fn pct_profit() -> f64 {
    30.0
}
fn pct_vat() -> f64 {
    22.0
}

/// The frame transmittance of one profile, Uf (W/m²K), measured or calculated for it. A position
/// whose profiles are listed weighs them by their visible area instead of using the series' Uf.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileThermal {
    /// The profile's code.
    pub code: String,
    #[serde(default)]
    pub description: String,
    pub uf: f64,
}

/// The transmittance of one glass or panel type, overriding the values on the type itself: Ug of
/// the centre and Ψg of the edge with its spacer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlassThermal {
    /// The glass or panel code.
    pub code: String,
    #[serde(default)]
    pub description: String,
    pub ug: f64,
    #[serde(default)]
    pub psi: f64,
}

/// A series' tested performance for the CE declaration of performance (EN 14351-1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CeCertificate {
    pub code: String,
    #[serde(default)]
    pub description: String,
    /// The series it covers; empty: any.
    #[serde(default)]
    pub series: String,
    #[serde(default = "en14351")]
    pub standard: String,
    /// Air permeability class (EN 12207): 1–4.
    #[serde(default)]
    pub air: String,
    /// Watertightness class (EN 12208): 1A–9A, E750…
    #[serde(default)]
    pub water: String,
    /// Resistance to wind load class (EN 12210): A1–C5.
    #[serde(default)]
    pub wind: String,
    /// Sound reduction Rw (dB); 0: not declared.
    #[serde(default)]
    pub acoustic_db: f64,
    /// The notified body that tested it.
    #[serde(default)]
    pub body: String,
    /// The test report's number.
    #[serde(default)]
    pub report: String,
}

fn en14351() -> String {
    "EN 14351-1".into()
}

/// The most sizes a price list has across, and down.
pub const MAX_PRICE_LIST_SIZES: usize = 40;

/// A price list: what one window style sells for at each of a set of sizes, worked out from a
/// job's position (`catalog.createPriceList`). It can be made for one customer, with the discount
/// that customer gets off these prices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceList {
    pub code: String,
    #[serde(default)]
    pub name: String,
    /// The series it was priced in.
    #[serde(default)]
    pub series: String,
    /// What was priced: the style, colour and glass, in words.
    #[serde(default)]
    pub source: String,
    /// Who it is for; empty: every customer.
    #[serde(default)]
    pub customer: String,
    /// The customer's discount off these prices (%).
    #[serde(default)]
    pub discount_pct: f64,
    /// The widths across (mm), ascending.
    #[serde(default)]
    pub widths: Vec<f64>,
    /// The heights down (mm), ascending.
    #[serde(default)]
    pub heights: Vec<f64>,
    /// One row per height, one price per width: the selling price of one window, tax included,
    /// before the customer's discount.
    #[serde(default)]
    pub prices: Vec<Vec<f64>>,
}

impl PriceList {
    /// The price at a width and height after the customer's discount, if the list has that size.
    pub fn net(&self, width: f64, height: f64) -> Option<f64> {
        let col = self.widths.iter().position(|w| (w - width).abs() < 0.5)?;
        let row = self.heights.iter().position(|h| (h - height).abs() < 0.5)?;
        let gross = *self.prices.get(row)?.get(col)?;
        Some(gross * (1.0 - self.discount_pct.clamp(0.0, 100.0) / 100.0))
    }
}
