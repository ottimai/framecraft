//! FrameCraft drawings.
//!
//! Everything FrameCraft draws, on the screen or on paper, is first a [`Scene`]: a flat list of
//! fills, strokes and labels in the output's units. [`elevation`] draws a style (to scale from its
//! calculated members, or as a schematic) with its opening symbols and dimensions; [`rasterize`]
//! and [`png`] turn a scene into pixels on tiny-skia, and the `pdf` crate writes the same scene to
//! paper. Labels use the built-in stroke [`font`], so they measure and look the same everywhere.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod elevation;
pub mod font;
mod raster;
mod scene;

pub use elevation::{Elevation, Fit, Palette, View, elevation, light_at};
pub use raster::{MAX_PIXELS, MAX_SIDE, png, rasterize};
pub use scene::{Align, Color, Dash, Item, MAX_ITEMS, Scene, polygon, polyline};

/// Why a drawing could not be made.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RenderError {
    #[error(transparent)]
    Doc(#[from] framecraft_doc::DocError),
    #[error("{0}")]
    Invalid(String),
    #[error("a {0} × {1} px image is too large")]
    TooLarge(u32, u32),
    #[error("cannot encode the image: {0}")]
    Encode(String),
}

/// A length in millimetres as a dimension label: whole millimetres without decimals, otherwise one
/// decimal ("1200", "612.5"). Not finite: "?".
pub fn mm_label(v: f64) -> String {
    if !v.is_finite() {
        return "?".into();
    }
    let tenths = (v * 10.0).round();
    if tenths.abs() >= 1e15 {
        return "?".into();
    }
    let t = tenths as i64;
    if t % 10 == 0 { format!("{}", t / 10) } else { format!("{:.1}", tenths / 10.0) }
}

#[cfg(test)]
mod tests;
