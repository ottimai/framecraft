//! The elevation of a window or door: what the fabricator sees on the screen and on the style
//! sheet.
//!
//! With a calculated [`Bom`] it is drawn to scale: every frame, divider, sash and bead member at
//! its real width, the glass between them, the opening symbols and the handles (none on the
//! secondary leaf of two meeting with no mullion, which is opened from its edge). Without one (the
//! series is missing from the catalog, or the calculation failed) it is a schematic: the outline,
//! the divider axes and the lights. Either way the overall sizes and the chains of divider axes are
//! dimensioned along the bottom and the right.
//!
//! Opening symbols follow the common convention of building drawings: lines from the corners of
//! the handle side meet at the middle of the hinge side, so the triangle points to the hinges; a
//! tilt-turn sash shows both its turn and its tilt triangles; a sash opening outwards is dashed.
//! The drawing is seen from the inside.

use framecraft_calc::{Bom, LightCalc, Member};
use framecraft_catalog::Role;
use framecraft_doc::{CellPath, Dir, Edge, Hand, Layout, Opening, Style};
use framecraft_geom::{Point, Rect, Side, Vec2};

use crate::scene::polyline;
use crate::{Align, Color, Dash, RenderError, Scene, font, mm_label};

/// The colours of an elevation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub frame: Color,
    pub sash: Color,
    pub bead: Color,
    pub outline: Color,
    pub glass: Color,
    pub symbol: Color,
    pub dimension: Color,
    pub selection: Color,
}

impl Default for Palette {
    fn default() -> Self {
        Palette {
            frame: Color::rgb(0xc9, 0xcd, 0xd2),
            sash: Color::rgb(0xdd, 0xe0, 0xe4),
            bead: Color::rgb(0xec, 0xee, 0xf0),
            outline: Color::rgb(0x3a, 0x3f, 0x45),
            glass: Color::rgb(0xcd, 0xe4, 0xf2),
            symbol: Color::rgb(0x3a, 0x3f, 0x45),
            dimension: Color::rgb(0x1f, 0x23, 0x28),
            selection: Color::rgb(0xf0, 0x8c, 0x00),
        }
    }
}

/// What to draw and how big.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// The drawing's box, in output units (px or pt).
    pub width: f64,
    pub height: f64,
    /// The dimension labels' em.
    pub text: f64,
    /// The thinnest line.
    pub line: f64,
    pub dimensions: bool,
    /// The light to highlight.
    pub selected: Option<CellPath>,
    pub palette: Palette,
}

impl View {
    pub fn new(width: f64, height: f64) -> View {
        View { width, height, text: 12.0, line: 1.0, dimensions: true, selected: None, palette: Palette::default() }
    }
}

/// How the style's millimetres map into the view: `view = model × scale + offset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub scale: f64,
    pub offset: Vec2,
}

impl Fit {
    pub fn to_view(&self, p: Point) -> Point {
        Point::new(p.x * self.scale + self.offset.x, p.y * self.scale + self.offset.y)
    }

    pub fn to_model(&self, p: Point) -> Point {
        Point::new((p.x - self.offset.x) / self.scale, (p.y - self.offset.y) / self.scale)
    }

    pub fn rect(&self, r: Rect) -> Rect {
        Rect::from_points(self.to_view(r.origin()), self.to_view(Point::new(r.x1, r.y1)))
    }
}

/// An elevation and where the style sits in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Elevation {
    pub scene: Scene,
    pub fit: Fit,
}

/// Draws `style`, to scale with `bom` or as a schematic without, into `view`.
pub fn elevation(style: &Style, bom: Option<&Bom>, view: &View) -> Result<Elevation, RenderError> {
    if !(view.width.is_finite() && view.height.is_finite() && view.width > 0.0 && view.height > 0.0) {
        return Err(RenderError::Invalid(format!("a {} × {} view cannot be drawn", view.width, view.height)));
    }
    let layout = style.layout()?;
    let (w, h) = (style.width, style.height);
    let t = if view.text.is_finite() && view.text > 0.0 { view.text } else { 12.0 };
    let line = if view.line.is_finite() && view.line > 0.0 { view.line } else { 1.0 };
    let xs = axes(&layout, Dir::Vertical, w);
    let ys = axes(&layout, Dir::Horizontal, h);
    let levels = |n: usize| {
        if !view.dimensions {
            0
        } else if n > 2 {
            2
        } else {
            1
        }
    };
    let (first, gap) = (t * 1.6, t * 1.8);
    let pad = (t * 0.6).max(line * 4.0);
    let margin = |levels: usize| if levels == 0 { pad } else { first + gap * (levels - 1) as f64 + t * 0.8 };
    let (mb, mr) = (margin(levels(xs.len())), margin(levels(ys.len())));
    let (aw, ah) = (view.width - pad - mr, view.height - pad - mb);
    // What is drawn: the window's size, and a Z frame's wings outside it.
    let drawn = bom
        .into_iter()
        .flat_map(|b| b.members.iter().flat_map(|m| m.outline))
        .filter(|p| p.x.is_finite() && p.y.is_finite())
        .fold(Rect::new(0.0, 0.0, w, h), |r, p| r.union_pt(p));
    let scale = (aw / drawn.width()).min(ah / drawn.height());
    if !(scale.is_finite() && scale > 0.0) {
        return Err(RenderError::Invalid(format!("a {:.0} × {:.0} view is too small for the drawing", view.width, view.height)));
    }
    let offset = Vec2::new(pad + (aw - drawn.width() * scale) / 2.0 - drawn.x0 * scale, pad + (ah - drawn.height() * scale) / 2.0 - drawn.y0 * scale);
    let fit = Fit { scale, offset };
    let mut scene = Scene::new(view.width, view.height);
    let pal = &view.palette;
    match bom {
        Some(b) => to_scale(&mut scene, b, &layout, &fit, line, pal),
        None => schematic(&mut scene, style, &layout, &fit, line, pal),
    }
    if let Some(sel) = &view.selected {
        let rect = match bom {
            Some(b) => b.lights.iter().find(|l| &l.path == sel).map(|l| l.rect),
            None => layout.regions.iter().find(|r| &r.path == sel).map(|r| r.rect),
        };
        if let Some(r) = rect {
            let r = fit.rect(r);
            scene.fill_rect(r, pal.selection.with_alpha(56));
            scene.stroke_rect(r, pal.selection, line * 2.5);
        }
    }
    if view.dimensions {
        let bottom = fit.to_view(Point::new(0.0, drawn.y1)).y;
        let right = fit.to_view(Point::new(drawn.x1, 0.0)).x;
        let dims = Dims { fit: &fit, t, line, color: pal.dimension };
        let ends = [0.0, w];
        if xs.len() > 2 {
            dims.horizontal(&mut scene, &xs, bottom, bottom + first);
            dims.horizontal(&mut scene, &ends, bottom, bottom + first + gap);
        } else {
            dims.horizontal(&mut scene, &ends, bottom, bottom + first);
        }
        let ends = [0.0, h];
        if ys.len() > 2 {
            dims.vertical(&mut scene, &ys, right, right + first);
            dims.vertical(&mut scene, &ends, right, right + first + gap);
        } else {
            dims.vertical(&mut scene, &ends, right, right + first);
        }
    }
    Ok(Elevation { scene, fit })
}

/// The light under `p` (in view units), if any.
pub fn light_at(style: &Style, fit: &Fit, p: Point) -> Option<CellPath> {
    let m = fit.to_model(p);
    let layout = style.layout().ok()?;
    layout.regions.into_iter().find(|r| r.rect.contains(m)).map(|r| r.path)
}

/// 0, the axes of every divider running along `dir`, and `end`, sorted, half a millimetre apart.
fn axes(layout: &Layout, dir: Dir, end: f64) -> Vec<f64> {
    let mut v: Vec<f64> = layout.dividers.iter().filter(|d| d.dir == dir).map(|d| d.at).filter(|a| a.is_finite()).collect();
    v.push(0.0);
    v.push(end);
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    v
}

/// Which members are drawn over which: the frame, then the dividers, the sashes, a meeting cover
/// fixed over the two leaves, then the beads.
fn rank(m: &Member) -> u8 {
    match m.role {
        Role::Other if m.divider.is_some() => 3,
        Role::Frame | Role::Threshold | Role::Other => 0,
        Role::Mullion | Role::Transom => 1,
        Role::Sash | Role::BottomRail => 2,
        Role::Bead => 4,
    }
}

fn to_scale(scene: &mut Scene, bom: &Bom, layout: &Layout, fit: &Fit, line: f64, pal: &Palette) {
    for l in &bom.lights {
        scene.fill_rect(fit.rect(l.visible), pal.glass);
    }
    let mut members: Vec<_> = bom.members.iter().collect();
    members.sort_by_key(|m| rank(m));
    for m in members {
        let pts = m.outline.map(|p| fit.to_view(p));
        let fill = match m.role {
            Role::Sash | Role::BottomRail => pal.sash,
            Role::Bead => pal.bead,
            _ => pal.frame,
        };
        scene.fill_polygon(&pts, fill);
        scene.stroke_polygon(&pts, pal.outline, line * if m.role == Role::Bead { 0.5 } else { 0.8 });
    }
    for l in bom.lights.iter().filter(|l| l.opening.has_sash()) {
        symbol(scene, fit.rect(glass_seen(bom, l)), l.opening, line, pal.symbol);
        if let Some(sash) = l.sash
            && !secondary_leaf(layout, &l.path)
        {
            handle(scene, fit, sash, l.visible, l.opening, pal.outline);
        }
    }
}

/// Whether the light at `path` is the secondary leaf of two meeting with no mullion: it is opened
/// from the edge once the main leaf is open, so it has no handle.
fn secondary_leaf(layout: &Layout, path: &CellPath) -> bool {
    let Some(r) = layout.regions.iter().find(|r| &r.path == path) else { return false };
    [(Side::Right, Hand::Left), (Side::Left, Hand::Right)].into_iter().any(|(side, hand)| match r.edge(side) {
        Edge::Divider(j) => layout.dividers.get(j).and_then(|d| d.meeting).is_some_and(|m| m.main != hand),
        Edge::Frame => false,
    })
}

/// The glass inside the beads of `light`: the bounding box of the beads' inner corners, or the
/// visible rectangle when it has no beads.
fn glass_seen(bom: &Bom, light: &LightCalc) -> Rect {
    let mut inner =
        bom.members.iter().filter(|m| m.role == Role::Bead && m.light.as_ref() == Some(&light.path)).flat_map(|m| [m.outline[2], m.outline[3]]);
    let Some(p) = inner.next() else { return light.visible };
    let r = inner.fold(Rect::from_points(p, p), |r, q| r.union_pt(q));
    if r.width() > 0.0 && r.height() > 0.0 { r } else { light.visible }
}

fn schematic(scene: &mut Scene, style: &Style, layout: &Layout, fit: &Fit, line: f64, pal: &Palette) {
    let inset = line * 2.0;
    for r in &layout.regions {
        let v = fit.rect(r.rect).inset(-inset);
        if v.width() > 0.0 && v.height() > 0.0 {
            scene.fill_rect(v, pal.glass);
            symbol(scene, v.inset(-line * 4.0), r.light.opening, line, pal.symbol);
        }
    }
    for d in &layout.dividers {
        let (a, b) =
            if d.is_vertical() { (Point::new(d.at, d.from), Point::new(d.at, d.to)) } else { (Point::new(d.from, d.at), Point::new(d.to, d.at)) };
        scene.line(fit.to_view(a), fit.to_view(b), pal.outline, line * 1.5);
    }
    scene.stroke_rect(fit.rect(Rect::new(0.0, 0.0, style.width, style.height)), pal.outline, line * 2.0);
}

/// The opening symbol of a sash over its glass `r` (view units).
fn symbol(scene: &mut Scene, r: Rect, opening: Opening, line: f64, color: Color) {
    if !(r.width() > 0.0 && r.height() > 0.0) {
        return;
    }
    let (cx, cy) = (r.center().x, r.center().y);
    let pt = Point::new;
    let side = |hand: Hand| match hand {
        Hand::Left => [pt(r.x1, r.y0), pt(r.x0, cy), pt(r.x1, r.y1)],
        Hand::Right => [pt(r.x0, r.y0), pt(r.x1, cy), pt(r.x0, r.y1)],
    };
    let bottom = [pt(r.x0, r.y0), pt(cx, r.y1), pt(r.x1, r.y0)];
    let top = [pt(r.x0, r.y1), pt(cx, r.y0), pt(r.x1, r.y1)];
    let (shapes, dashed): (Vec<[Point; 3]>, bool) = match opening {
        Opening::Fixed => return,
        // A door is drawn as a side-hung leaf; its handle at lock height and the threshold under
        // it tell it from a window.
        Opening::Casement { hinge, outward } | Opening::Door { hinge, outward } => (vec![side(hinge)], outward),
        Opening::TiltTurn { hinge } => (vec![side(hinge), bottom], false),
        Opening::Hopper => (vec![bottom], false),
        Opening::Awning => (vec![top], false),
    };
    let width = line * 0.9;
    for s in shapes {
        let p = polyline(&s);
        if dashed {
            scene.stroke_dashed(p, color, width, Dash { on: line * 6.0, off: line * 4.0 });
        } else {
            scene.stroke(p, color, width);
        }
    }
}

/// How high a door's handle sits above the foot of its leaf (mm).
pub(crate) const DOOR_HANDLE_MM: f64 = 1050.0;

/// A handle on the sash member opposite the hinges.
fn handle(scene: &mut Scene, fit: &Fit, sash: Rect, visible: Rect, opening: Opening, color: Color) {
    let Some(hinge) = opening.hinge_side() else { return };
    let side = match hinge {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
        Side::Top => Side::Bottom,
        Side::Bottom => Side::Top,
    };
    let face = match side {
        Side::Left => visible.x0 - sash.x0,
        Side::Right => sash.x1 - visible.x1,
        Side::Top => visible.y0 - sash.y0,
        Side::Bottom => sash.y1 - visible.y1,
    };
    if !(face.is_finite() && face > 0.0) {
        return;
    }
    let (thin, long) = (face * 0.36, (face * 2.4).min(if side.is_horizontal() { sash.width() } else { sash.height() } * 0.4));
    let mut c = sash.center();
    if opening.is_door() {
        // A door's handle sits at lock height above the leaf's foot, inside the leaf.
        // `min`/`max`, not `clamp`, which panics on bounds a short leaf could cross.
        c.y = (sash.y1 - DOOR_HANDLE_MM).min(sash.y1 - long / 2.0).max(sash.y0 + long / 2.0);
    }
    let r = match side {
        Side::Left => Rect::from_center_size(Point::new(sash.x0 + face / 2.0, c.y), (thin, long)),
        Side::Right => Rect::from_center_size(Point::new(sash.x1 - face / 2.0, c.y), (thin, long)),
        Side::Top => Rect::from_center_size(Point::new(c.x, sash.y0 + face / 2.0), (long, thin)),
        Side::Bottom => Rect::from_center_size(Point::new(c.x, sash.y1 - face / 2.0), (long, thin)),
    };
    scene.fill_rect(fit.rect(r), color);
}

/// Dimension lines in one colour, size and scale.
struct Dims<'a> {
    fit: &'a Fit,
    t: f64,
    line: f64,
    color: Color,
}

impl Dims<'_> {
    /// A chain along the bottom: extension lines down from the object's edge at `edge` to the
    /// dimension line at `at`, a tick at each of `xs` (mm) and each distance over the line.
    fn horizontal(&self, scene: &mut Scene, xs: &[f64], edge: f64, at: f64) {
        let v: Vec<f64> = xs.iter().map(|&x| self.fit.to_view(Point::new(x, 0.0)).x).collect();
        let (Some(&a), Some(&b)) = (v.first(), v.last()) else { return };
        let (w, k) = (self.line * 0.7, self.t * 0.3);
        scene.line(Point::new(a, at), Point::new(b, at), self.color, w);
        for &x in &v {
            scene.line(Point::new(x, edge + self.t * 0.4), Point::new(x, at + self.t * 0.4), self.color, w);
            scene.line(Point::new(x - k, at + k), Point::new(x + k, at - k), self.color, self.line * 1.2);
        }
        for (pair, mm) in v.windows(2).zip(xs.windows(2)) {
            if let ([x0, x1], [m0, m1]) = (pair, mm) {
                let label = mm_label(m1 - m0);
                let size = self.fitting(&label, x1 - x0);
                scene.text(label, Point::new((x0 + x1) / 2.0, at - self.t * 0.35), size, self.color, Align::Middle);
            }
        }
    }

    /// A chain along the right, the labels reading bottom to top.
    fn vertical(&self, scene: &mut Scene, ys: &[f64], edge: f64, at: f64) {
        let v: Vec<f64> = ys.iter().map(|&y| self.fit.to_view(Point::new(0.0, y)).y).collect();
        let (Some(&a), Some(&b)) = (v.first(), v.last()) else { return };
        let (w, k) = (self.line * 0.7, self.t * 0.3);
        scene.line(Point::new(at, a), Point::new(at, b), self.color, w);
        for &y in &v {
            scene.line(Point::new(edge + self.t * 0.4, y), Point::new(at + self.t * 0.4, y), self.color, w);
            scene.line(Point::new(at - k, y + k), Point::new(at + k, y - k), self.color, self.line * 1.2);
        }
        for (pair, mm) in v.windows(2).zip(ys.windows(2)) {
            if let ([y0, y1], [m0, m1]) = (pair, mm) {
                let label = mm_label(m1 - m0);
                let size = self.fitting(&label, y1 - y0);
                scene.text_vertical(label, Point::new(at - self.t * 0.35, (y0 + y1) / 2.0), size, self.color, Align::Middle);
            }
        }
    }

    /// The label size: the usual one, or smaller (down to 60 %) so a short span's label fits.
    fn fitting(&self, label: &str, span: f64) -> f64 {
        let w = font::measure(label, self.t);
        if w <= span * 0.9 || w <= 0.0 { self.t } else { (self.t * span * 0.9 / w).max(self.t * 0.6) }
    }
}
