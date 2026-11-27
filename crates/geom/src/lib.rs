//! FrameCraft geometry.
//!
//! Lengths are millimetres in `f64`, angles degrees. Drawings of a style are y-down: `y0` is the
//! top edge. Re-exports [`kurbo`] and adds what a frame needs: the limits
//! every number from a file or command is checked against, rectangles inset per side, and the
//! outline of a member (a frame side, a sash side, a mullion) with mitred or square-cut ends.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub use kurbo;
pub use kurbo::{BezPath, Line, Point, Rect, Size, Vec2};

use serde::{Deserialize, Serialize};

pub mod limits;

/// A number that cannot be used as a length or quantity.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GeomError {
    #[error("{what}: {value} is not a finite number")]
    NotFinite { what: String, value: f64 },
    #[error("{what}: {value} is outside {min}..={max}")]
    OutOfRange { what: String, value: f64, min: f64, max: f64 },
}

/// `value` when it is finite and inside `min..=max`.
pub fn check_range(what: &str, value: f64, min: f64, max: f64) -> Result<f64, GeomError> {
    if !value.is_finite() {
        return Err(GeomError::NotFinite { what: what.to_string(), value });
    }
    if value < min || value > max {
        return Err(GeomError::OutOfRange { what: what.to_string(), value, min, max });
    }
    Ok(value)
}

/// A length in millimetres: finite and inside `0..=MAX_LENGTH_MM`.
pub fn check_mm(what: &str, value: f64) -> Result<f64, GeomError> {
    check_range(what, value, 0.0, limits::MAX_LENGTH_MM)
}

/// `value` rounded to the nearest multiple of `step` (`step` ≤ 0 or not finite leaves it as is).
pub fn round_to(value: f64, step: f64) -> f64 {
    if !(step.is_finite() && step > 0.0 && value.is_finite()) {
        return value;
    }
    let r = (value / step).round() * step;
    // -0.0 prints as "-0"; nobody cuts a bar of minus nothing.
    if r == 0.0 { 0.0 } else { r }
}

/// A side of a rectangle, clockwise from the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

    /// Whether a member on this side lies horizontally.
    pub fn is_horizontal(self) -> bool {
        matches!(self, Side::Top | Side::Bottom)
    }

    /// The sides at the start and the end of this one, going clockwise.
    pub fn neighbours(self) -> (Side, Side) {
        match self {
            Side::Top => (Side::Left, Side::Right),
            Side::Right => (Side::Top, Side::Bottom),
            Side::Bottom => (Side::Right, Side::Left),
            Side::Left => (Side::Bottom, Side::Top),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Right => "right",
            Side::Bottom => "bottom",
            Side::Left => "left",
        }
    }
}

/// An amount per side of a rectangle (a frame's face widths, a sash's overlaps).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Sides {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

impl Sides {
    pub const fn all(v: f64) -> Self {
        Sides { top: v, right: v, bottom: v, left: v }
    }

    pub fn get(&self, side: Side) -> f64 {
        match side {
            Side::Top => self.top,
            Side::Right => self.right,
            Side::Bottom => self.bottom,
            Side::Left => self.left,
        }
    }

    pub fn set(&mut self, side: Side, v: f64) {
        match side {
            Side::Top => self.top = v,
            Side::Right => self.right = v,
            Side::Bottom => self.bottom = v,
            Side::Left => self.left = v,
        }
    }
}

/// `r` shrunk by `by` on each side (grown where `by` is negative). Never inverted: a side that
/// would cross the opposite one stops at the centre.
pub fn inset(r: Rect, by: Sides) -> Rect {
    let mut x0 = r.x0 + by.left;
    let mut x1 = r.x1 - by.right;
    let mut y0 = r.y0 + by.top;
    let mut y1 = r.y1 - by.bottom;
    if x0 > x1 {
        let c = (x0 + x1) / 2.0;
        (x0, x1) = (c, c);
    }
    if y0 > y1 {
        let c = (y0 + y1) / 2.0;
        (y0, y1) = (c, c);
    }
    Rect::new(x0, y0, x1, y1)
}

/// How a member ends where it meets the member on a neighbouring side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Joint {
    /// A diagonal cut from the outer corner to the inner corner (45° when both faces are equal).
    #[default]
    Mitre,
    /// A square cut at the outer corner: this member runs through and the neighbour butts into it.
    Long,
    /// A square cut at the neighbour's inner face: this member butts into a neighbour that runs
    /// through.
    Short,
}

/// How the two leaves of a two-sash window meet where a mullion would otherwise stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeetingKind {
    /// The secondary leaf's meeting stile is a rebated profile the main leaf closes against (the
    /// incumbent's "ZT").
    Rebated,
    /// Both leaves keep their own stile, and a cover profile fixed on the secondary leaf closes
    /// the gap between them (the incumbent's "STULP").
    Cover,
}

impl MeetingKind {
    /// The command-parameter spelling.
    pub fn name(self) -> &'static str {
        match self {
            MeetingKind::Rebated => "rebated",
            MeetingKind::Cover => "cover",
        }
    }

    /// `rebated` (or `zt`) and `cover` (or `stulp`), any case.
    pub fn parse(s: &str) -> Option<MeetingKind> {
        match s.trim().to_ascii_lowercase().as_str() {
            "rebated" | "zt" => Some(MeetingKind::Rebated),
            "cover" | "stulp" => Some(MeetingKind::Cover),
            _ => None,
        }
    }
}

/// The four corners (outer start, outer end, inner end, inner start) of the member of width `face`
/// lying along `side` inside `outer`. `start`/`end` are this member's joints at its two ends
/// (clockwise), and `start_face`/`end_face` the face widths of the neighbours it meets there.
pub fn member_outline(outer: Rect, side: Side, face: f64, start: (Joint, f64), end: (Joint, f64)) -> [Point; 4] {
    // Work in a frame where the member is the top side: u runs along it, v inwards.
    let (len, depth) = if side.is_horizontal() { (outer.width(), outer.height()) } else { (outer.height(), outer.width()) };
    let face = face.clamp(0.0, depth.max(0.0));
    let end_u = |joint: Joint, nface: f64, at_start: bool| -> (f64, f64) {
        // (outer u, inner u) measured from this end.
        let nface = nface.clamp(0.0, len.max(0.0));
        let (o, i) = match joint {
            Joint::Mitre => (0.0, nface),
            Joint::Long => (0.0, 0.0),
            Joint::Short => (nface, nface),
        };
        if at_start { (o, i) } else { (len - o, len - i) }
    };
    let (so, si) = end_u(start.0, start.1, true);
    let (eo, ei) = end_u(end.0, end.1, false);
    let local = [(so, 0.0), (eo, 0.0), (ei, face), (si, face)];
    local.map(|(u, v)| match side {
        Side::Top => Point::new(outer.x0 + u, outer.y0 + v),
        Side::Right => Point::new(outer.x1 - v, outer.y0 + u),
        Side::Bottom => Point::new(outer.x1 - u, outer.y1 - v),
        Side::Left => Point::new(outer.x0 + v, outer.y1 - u),
    })
}

/// The length of a member from [`member_outline`] as it is cut: the longer of its outer and inner
/// edges (a mitred bar is measured point to point).
pub fn cut_length(outline: &[Point; 4]) -> f64 {
    let outer = outline[0].distance(outline[1]);
    let inner = outline[3].distance(outline[2]);
    outer.max(inner)
}

/// The saw angle (degrees from the bar's axis, 90 = square) of a mitre between a member of width
/// `face` and a neighbour of width `neighbour_face`: 45° for equal faces.
pub fn mitre_angle(face: f64, neighbour_face: f64) -> f64 {
    if !(face.is_finite() && neighbour_face.is_finite()) || face <= 0.0 || neighbour_face <= 0.0 {
        return 90.0;
    }
    face.atan2(neighbour_face).to_degrees()
}

/// The saw angle at one end of a member for `joint`.
pub fn joint_angle(joint: Joint, face: f64, neighbour_face: f64) -> f64 {
    match joint {
        Joint::Mitre => mitre_angle(face, neighbour_face),
        Joint::Long | Joint::Short => 90.0,
    }
}

#[cfg(test)]
mod tests;
