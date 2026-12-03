//! FrameCraft drawings.
//!
//! Everything FrameCraft draws, on the screen or on paper, is first a [`Scene`]: a flat list of
//! fills, strokes and labels in the output's units. [`elevation`] draws a style (to scale from its
//! calculated members, or as a schematic) with its opening symbols and dimensions; [`rasterize`]
//! and [`png`] turn a scene into pixels on tiny-skia, and the `pdf` crate writes the same scene to
//! paper. Labels use the built-in stroke [`font`], so they measure and look the same everywhere.
//! [`model3d`] builds a position's window in 3D from its members' section drawings, and
//! [`view3d`] draws it through a camera turning round it, or writes it as an STL file.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod elevation;
pub mod font;
pub mod model3d;
mod picture;
mod raster;
mod scene;
pub mod view3d;

pub use elevation::{Elevation, Fit, Palette, View, elevation, light_at};
pub use model3d::{Model, model};
pub use picture::{MAX_PICTURE_BYTES, MAX_PICTURE_PIXELS, MAX_PICTURE_SIDE, Picture, PictureKind};
pub use raster::{MAX_PIXELS, MAX_SIDE, png, rasterize};
pub use scene::{Align, Color, Dash, Item, MAX_ITEMS, Scene, polygon, polyline};
pub use view3d::{Camera, Look};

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
/// decimal with the interface language's decimal separator ("1200", "612.5", "612,5"). Not
/// finite: "?".
pub fn mm_label(v: f64) -> String {
    framecraft_i18n::fmt::mm(v)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) mod picture_tests;
