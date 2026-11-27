//! A drawing as a flat list of vector items, in the output's units (pixels for the screen, points
//! for paper). The rasteriser and the PDF writer draw the same items, so a drawing on the screen
//! and on paper cannot disagree.

use framecraft_geom::kurbo::{Affine, Shape};
use framecraft_geom::{BezPath, Point, Rect, Vec2};

use crate::{Picture, font};

/// The most items one scene holds; drawing past it is dropped (a style is capped far below).
pub const MAX_ITEMS: usize = 200_000;

/// An sRGB colour with alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }

    pub const fn with_alpha(self, a: u8) -> Color {
        Color { a, ..self }
    }
}

/// Where a label's anchor sits along its reading direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Align {
    #[default]
    Start,
    Middle,
    End,
}

/// A dash pattern: drawn and gap lengths.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dash {
    pub on: f64,
    pub off: f64,
}

/// One thing drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// A filled area (non-zero winding).
    Fill { path: BezPath, color: Color },
    /// A line along a path, with round joins and the given caps.
    Stroke { path: BezPath, color: Color, width: f64, dash: Option<Dash>, round: bool },
    /// A label in the built-in stroke font; `at` is on its baseline. A vertical label reads bottom
    /// to top.
    Text { text: String, at: Point, size: f64, color: Color, align: Align, vertical: bool },
    /// A picture stretched over `rect` (callers keep its proportions with [`Picture::fit`]).
    Image { picture: Picture, rect: Rect },
}

impl Item {
    /// A text item as the strokes that draw it, with their width; `None` for other items.
    pub fn text_strokes(&self) -> Option<(BezPath, f64)> {
        let Item::Text { text, at, size, align, vertical, .. } = self else { return None };
        let w = font::measure(text, *size);
        let shift = match align {
            Align::Start => 0.0,
            Align::Middle => w / 2.0,
            Align::End => w,
        };
        let origin = if *vertical { Point::new(at.x, at.y + shift) } else { Point::new(at.x - shift, at.y) };
        Some((font::outline(text, *size, origin, *vertical), font::stroke_width(*size)))
    }

    fn transformed(&self, a: Affine) -> Item {
        match self {
            Item::Fill { path, color } => Item::Fill { path: a * path.clone(), color: *color },
            Item::Stroke { path, color, width, dash, round } => {
                Item::Stroke { path: a * path.clone(), color: *color, width: *width, dash: *dash, round: *round }
            }
            Item::Text { text, at, size, color, align, vertical } => {
                Item::Text { text: text.clone(), at: a * *at, size: *size, color: *color, align: *align, vertical: *vertical }
            }
            // Pictures stay upright: they cover the box round their moved corners.
            Item::Image { picture, rect } => Item::Image { picture: picture.clone(), rect: a.transform_rect_bbox(*rect) },
        }
    }
}

/// A drawing `width` × `height` units, y down from the top left.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    pub width: f64,
    pub height: f64,
    pub items: Vec<Item>,
}

impl Scene {
    pub fn new(width: f64, height: f64) -> Scene {
        Scene { width, height, items: Vec::new() }
    }

    fn push(&mut self, item: Item) {
        if self.items.len() < MAX_ITEMS {
            self.items.push(item);
        }
    }

    pub fn fill(&mut self, path: BezPath, color: Color) {
        self.push(Item::Fill { path, color });
    }

    pub fn fill_rect(&mut self, r: Rect, color: Color) {
        self.fill(r.to_path(0.1), color);
    }

    pub fn fill_polygon(&mut self, points: &[Point], color: Color) {
        self.fill(polygon(points), color);
    }

    pub fn stroke(&mut self, path: BezPath, color: Color, width: f64) {
        self.push(Item::Stroke { path, color, width, dash: None, round: false });
    }

    pub fn stroke_dashed(&mut self, path: BezPath, color: Color, width: f64, dash: Dash) {
        self.push(Item::Stroke { path, color, width, dash: Some(dash), round: false });
    }

    pub fn stroke_rect(&mut self, r: Rect, color: Color, width: f64) {
        self.stroke(r.to_path(0.1), color, width);
    }

    pub fn stroke_polygon(&mut self, points: &[Point], color: Color, width: f64) {
        self.stroke(polygon(points), color, width);
    }

    pub fn line(&mut self, a: Point, b: Point, color: Color, width: f64) {
        self.stroke(polyline(&[a, b]), color, width);
    }

    pub fn text(&mut self, text: impl Into<String>, at: Point, size: f64, color: Color, align: Align) {
        self.push(Item::Text { text: text.into(), at, size, color, align, vertical: false });
    }

    pub fn text_vertical(&mut self, text: impl Into<String>, at: Point, size: f64, color: Color, align: Align) {
        self.push(Item::Text { text: text.into(), at, size, color, align, vertical: true });
    }

    /// `picture` fitted into `room`, keeping its proportions; nothing when `room` is empty or not
    /// finite.
    pub fn image(&mut self, picture: &Picture, room: Rect) {
        let r = picture.fit(room);
        let finite = [r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite() && v.abs() < 1e7);
        if finite && r.width() > 0.0 && r.height() > 0.0 {
            self.push(Item::Image { picture: picture.clone(), rect: r });
        }
    }

    /// Draws `other` here, its top left at `offset`.
    pub fn place(&mut self, other: &Scene, offset: Vec2) {
        let a = Affine::translate(offset);
        for item in &other.items {
            self.push(item.transformed(a));
        }
    }

    /// Every label's text, in drawing order.
    pub fn texts(&self) -> impl Iterator<Item = &str> {
        self.items.iter().filter_map(|i| match i {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
    }
}

/// A closed path through `points`.
pub fn polygon(points: &[Point]) -> BezPath {
    let mut p = polyline(points);
    if points.len() > 2 {
        p.close_path();
    }
    p
}

/// An open path through `points`.
pub fn polyline(points: &[Point]) -> BezPath {
    let mut p = BezPath::new();
    for (i, &pt) in points.iter().enumerate() {
        if i == 0 {
            p.move_to(pt);
        } else {
            p.line_to(pt);
        }
    }
    p
}
