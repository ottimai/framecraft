//! FrameCraft calculation: from a job and a catalog to what every position is made of and costs.
//!
//! [`bom`] builds one position: its members (frame, mullions and transoms, sashes, glazing beads)
//! with their outlines, cut lengths and saw angles, the panes, the accessories its kit rules call
//! for and its Uw. [`calc_job`] builds every position of a job, optimises the bars of each profile
//! and colour across the whole job, and prices it: material and labour into a net cost, then the
//! job's percentages into a selling price ([`cascade`]).
//!
//! Lengths are millimetres, areas square metres, weights kilograms and prices the catalog's
//! currency. Costs are kept unrounded; [`money`] and [`Cascade::shown`] round only what is shown.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod bom;
mod price;

pub use bom::{
    AccessoryLine, Bom, ChoiceGroup, ChoiceItem, CutLine, GlassLine, KitChoices, KitGroupChoice, LightCalc, Member, OptionalGroup, ProfileUse,
    Thermal, bom, uw,
};
pub use price::{BarGroup, Cascade, Costs, JobCalc, Labour, PositionCalc, ProfileCost, calc_job, cascade};

/// Why a position or a job could not be calculated.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CalcError {
    #[error(transparent)]
    Catalog(#[from] framecraft_catalog::CatalogError),
    #[error(transparent)]
    Doc(#[from] framecraft_doc::DocError),
    #[error(transparent)]
    Optimize(#[from] framecraft_optimize::OptimizeError),
    #[error("{0}")]
    Invalid(String),
    /// A position of a job failed.
    #[error("position {code}: {error}")]
    Position { code: String, error: Box<CalcError> },
}

/// `v` rounded to the cent, halves away from zero. A hair is added first so a value that is a
/// half cent in decimal but a little less in binary (1.005) still rounds up. Not finite: 0.
pub fn money(v: f64) -> f64 {
    let r = (v * 100.0 * (1.0 + 1e-13)).round() / 100.0;
    if r.is_finite() { r } else { 0.0 }
}

/// `v` rounded to 0.1 mm (or 0.1°).
pub fn mm1(v: f64) -> f64 {
    tenths(v) as f64 / 10.0
}

/// `v` in whole tenths, the key identical cuts and panes are grouped by. Not finite: 0; the
/// inputs are capped far below where the cast would saturate.
pub(crate) fn tenths(v: f64) -> i64 {
    let t = (v * 10.0).round();
    if t.is_finite() { t as i64 } else { 0 }
}

#[cfg(test)]
mod tests;
