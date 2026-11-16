//! The catalog's other archives: panels, surface treatments, accessory kits, labour rates,
//! miscellaneous expenses, estimate configurations, thermal transmittance overrides and CE
//! certificates. Every table is optional in a catalog file, so a catalog written before they
//! existed loads unchanged; an empty table changes no calculation.

use serde::{Deserialize, Serialize};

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
}

impl KitItem {
    /// A fixed quantity of an accessory.
    pub fn each(accessory: impl Into<String>, qty: f64) -> KitItem {
        KitItem { accessory: accessory.into(), qty, width: 0.0, height: 0.0 }
    }

    /// How many one kit holds on a window `width` × `height` (mm).
    pub fn amount(&self, width: f64, height: f64) -> f64 {
        let q = if self.width == 0.0 && self.height == 0.0 { self.qty } else { self.qty * (self.width * width + self.height * height) / 1000.0 };
        if q.is_finite() && q > 0.0 { q } else { 0.0 }
    }
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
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
