//! A position's window as a 3D model: each member's profile section drawn along it between its
//! cuts, the glass and panels in their lights, and the sashes' handles. The incumbent's 3D view
//! (its View3D program) extrudes the same section drawings along the same members.
//!
//! Coordinates are millimetres: `x` to the right and `y` up in the elevation, `z` through the wall
//! from the frame's outer face towards the inside of the building, the side the elevation is seen
//! from. A member's section runs across it from the outer edge of its elevation outline (`x` of
//! the section) and through the wall from the outside (`y` of the section); an end of a member
//! follows its outline's end, so mitred, square and angled cuts come out as cut. A profile
//! without a section drawing is a box of its face and depth.
//!
//! Where a member sits through the wall is not in the catalog (the incumbent keeps it in its node
//! drawings), so it is placed as a window is usually built: the frame, mullions and transoms with
//! their outer faces flush, a sash standing a little proud of the frame inside, a glazing bead
//! flush with the inner face of the member it is clipped to, the glass against the bead.

use framecraft_calc::{Bom, LightCalc, Member};
use framecraft_catalog::{Catalog, Profile, Role};
use framecraft_geom::{Point, Rect, Side};

use crate::{Color, RenderError};

/// The most triangles one model holds; a style past it is drawn with plain boxes for its sections.
pub const MAX_TRIANGLES: usize = 1_000_000;
/// How far a simplified section may stray from its drawing (mm).
const SECTION_TOLERANCE: f64 = 0.1;
/// How far a sash stands proud of the frame's inner face, as a share of its depth.
const SASH_PROUD: f64 = 0.12;
/// The gap between a glazing bead and the glass (its gasket, mm).
const GASKET: f64 = 1.5;
/// A glass this thick or more is an insulating unit, drawn with its spacer (mm).
const UNIT_GLASS: f64 = 14.0;
/// The panes of an insulating unit (mm), and its spacer's height in from the edge.
const PANE: f64 = 4.0;
const SPACER: f64 = 8.0;
/// The farthest a section's point may lie from its profile's corner (mm); farther ones are junk.
const MAX_SECTION_MM: f64 = 10_000.0;
/// The face and depth a profile is drawn with when the catalog gives none (mm).
const FALLBACK_DEPTH: f64 = 60.0;
const FALLBACK_GLASS: f64 = 24.0;

/// What a triangle is part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Profile,
    Glass,
    Panel,
    Spacer,
    Hardware,
}

impl Part {
    /// Seen through: drawn after everything else, blended over it.
    pub fn is_clear(self) -> bool {
        self == Part::Glass
    }
}

/// One triangle of the model, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tri {
    pub p: [[f32; 3]; 3],
    pub color: Color,
    pub part: Part,
}

/// A window as triangles, with its extent.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    pub tris: Vec<Tri>,
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// What could not be drawn as it is (a section too detailed, a profile missing).
    pub notes: Vec<String>,
}

impl Model {
    /// The middle of its extent.
    pub fn center(&self) -> [f64; 3] {
        [(self.min[0] + self.max[0]) / 2.0, (self.min[1] + self.max[1]) / 2.0, (self.min[2] + self.max[2]) / 2.0]
    }

    /// Half its extent's diagonal: the sphere round the model.
    pub fn radius(&self) -> f64 {
        let d = [self.max[0] - self.min[0], self.max[1] - self.min[1], self.max[2] - self.min[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / 2.0
    }

    /// How many triangles each part has.
    pub fn count(&self, part: Part) -> usize {
        self.tris.iter().filter(|t| t.part == part).count()
    }
}

/// The colours a model is drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finish {
    pub outside: Color,
    pub inside: Color,
    pub glass: Color,
    pub panel: Color,
    pub spacer: Color,
    pub hardware: Color,
}

impl Finish {
    /// The calculated position's colours (outside, and inside when it has one of its own) from the
    /// catalog, light grey when it has none.
    pub fn of(bom: &Bom, catalog: &Catalog) -> Finish {
        let rgb = |code: &str| catalog.colour(code).ok().map(|c| Color::rgb(c.rgb[0], c.rgb[1], c.rgb[2]));
        let outside = rgb(&bom.colour).unwrap_or(Color::rgb(200, 202, 205));
        let inside = if bom.colour_in.is_empty() { outside } else { rgb(&bom.colour_in).unwrap_or(outside) };
        Finish {
            outside,
            inside,
            glass: Color::rgb(150, 196, 222).with_alpha(84),
            panel: Color::rgb(236, 236, 232),
            spacer: Color::rgb(120, 124, 130),
            hardware: Color::rgb(188, 190, 196),
        }
    }
}

/// Through the wall: where a member's section starts (its outside face) and its depth.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Depth {
    z0: f64,
    depth: f64,
}

impl Depth {
    fn z1(self) -> f64 {
        self.z0 + self.depth
    }
}

/// The 3D model of a calculated position (`bom`), its profiles from `catalog`.
pub fn model(bom: &Bom, catalog: &Catalog) -> Result<Model, RenderError> {
    let series = catalog.series(&bom.series).map_err(|e| RenderError::Invalid(e.to_string()))?;
    let finish = Finish::of(bom, catalog);
    let profile = |code: &str| series.profile(code).ok();
    let depth_of = |code: &str| profile(code).map(|p| p.depth).filter(|d| d.is_finite() && *d > 0.0).unwrap_or(FALLBACK_DEPTH);
    let frame_depth = bom.members.iter().filter(|m| m.role == Role::Frame).map(|m| depth_of(&m.profile)).fold(0.0, f64::max);
    let frame_depth = if frame_depth > 0.0 { frame_depth } else { FALLBACK_DEPTH };
    let frame = Depth { z0: 0.0, depth: frame_depth };
    let sash = |d: f64| Depth { z0: frame_depth + SASH_PROUD * d - d, depth: d };
    let light_of = |m: &Member| m.light.as_ref().and_then(|p| bom.lights.iter().find(|l| &l.path == p));
    // A light's glass holder through the wall: its sash, else the frame.
    let holder = |l: &LightCalc| -> Depth {
        if l.sash.is_none() {
            return frame;
        }
        let d = bom
            .members
            .iter()
            .filter(|m| m.role == Role::Sash && m.light.as_ref() == Some(&l.path))
            .map(|m| depth_of(&m.profile))
            .fold(0.0, f64::max);
        if d > 0.0 { sash(d) } else { frame }
    };

    let mut out = Model::default();
    let mut detailed = true;
    // Members with their sections; past the budget, every member as a box.
    let mut members: Vec<(&Member, Depth, Option<&Profile>)> = Vec::new();
    for m in &bom.members {
        let d = depth_of(&m.profile);
        let at = match m.role {
            Role::Frame | Role::Threshold => Depth { z0: 0.0, depth: d },
            Role::Sash | Role::BottomRail => sash(d),
            Role::Bead => match light_of(m) {
                Some(l) => {
                    let h = holder(l);
                    Depth { z0: h.z1() - d, depth: d }
                }
                None => Depth { z0: frame_depth - d, depth: d },
            },
            Role::Mullion | Role::Transom | Role::Other => match light_of(m).filter(|l| l.sash.is_some()) {
                Some(l) => {
                    let h = holder(l);
                    Depth { z0: h.z1() - d, depth: d }
                }
                None => Depth { z0: 0.0, depth: d },
            },
        };
        members.push((m, at, profile(&m.profile)));
    }
    let budget: usize = members.iter().map(|(_, _, p)| p.map_or(8, section_tris)).sum();
    if budget > MAX_TRIANGLES {
        detailed = false;
        out.notes.push(format!("the sections are too detailed to draw ({budget} triangles): drawn as boxes"));
    }
    for (m, at, p) in &members {
        let section = match p.filter(|_| detailed) {
            Some(p) if !p.section.is_empty() => simplified(&p.section),
            _ => Vec::new(),
        };
        extrude(&mut out.tris, m, *at, &section, &finish);
    }
    for l in &bom.lights {
        glazing(&mut out.tris, l, bom, catalog, holder(l), &finish, &depth_of);
        if let Some(s) = l.sash {
            handle(&mut out.tris, l, s, holder(l), &finish);
        }
    }
    if out.tris.len() > MAX_TRIANGLES {
        out.tris.truncate(MAX_TRIANGLES);
        out.notes.push("the model was cut short".into());
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for t in &out.tris {
        for v in &t.p {
            for k in 0..3 {
                let c = f64::from(v[k]);
                min[k] = min[k].min(c);
                max[k] = max[k].max(c);
            }
        }
    }
    if !(min.iter().chain(&max).all(|v| v.is_finite())) {
        return Err(RenderError::Invalid("the window has nothing to draw in 3D".into()));
    }
    out.min = min;
    out.max = max;
    Ok(out)
}

/// The triangles a profile's section makes along a member.
fn section_tris(p: &Profile) -> usize {
    if p.section.is_empty() { 8 } else { p.section.iter().map(|s| s.len().saturating_sub(1) * 2).sum() }
}

/// The section's paths with points closer than [`SECTION_TOLERANCE`] to the line through their
/// neighbours left out.
fn simplified(section: &[Vec<[f64; 2]>]) -> Vec<Vec<[f64; 2]>> {
    section
        .iter()
        .map(|path| {
            let path: Vec<[f64; 2]> = path.iter().copied().filter(|p| p[0].abs() <= MAX_SECTION_MM && p[1].abs() <= MAX_SECTION_MM).collect();
            let mut keep = vec![false; path.len()];
            if let (Some(f), Some(l)) = (keep.first_mut(), path.len().checked_sub(1)) {
                *f = true;
                if let Some(k) = keep.get_mut(l) {
                    *k = true;
                }
            }
            let mut stack = vec![(0usize, path.len().saturating_sub(1))];
            while let Some((a, b)) = stack.pop() {
                if b <= a + 1 {
                    continue;
                }
                let (Some(&pa), Some(&pb)) = (path.get(a), path.get(b)) else { continue };
                let far = (a + 1..b).filter_map(|i| path.get(i).map(|&p| (i, off_line(p, pa, pb)))).max_by(|x, y| x.1.total_cmp(&y.1));
                if let Some((i, d)) = far
                    && d > SECTION_TOLERANCE
                {
                    if let Some(k) = keep.get_mut(i) {
                        *k = true;
                    }
                    stack.push((a, i));
                    stack.push((i, b));
                }
            }
            path.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect::<Vec<_>>()
        })
        .filter(|p| p.len() > 1)
        .collect()
}

/// How far `p` is from the line through `a` and `b` (from `a` when they are one point).
fn off_line(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    if len < 1e-12 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / len
}

/// A point of the elevation (y down) at depth `z`, as a model point (y up).
fn at(p: Point, z: f64) -> [f32; 3] {
    [p.x as f32, (-p.y) as f32, z as f32]
}

fn lerp(a: Point, b: Point, t: f64) -> Point {
    Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn quad(out: &mut Vec<Tri>, q: [[f32; 3]; 4], color: Color, part: Part) {
    let [a, b, c, d] = q;
    for p in [[a, b, c], [a, c, d]] {
        if p.iter().flatten().all(|v| v.is_finite()) && area2(p) > 1e-6 {
            out.push(Tri { p, color, part });
        }
    }
}

/// Twice a triangle's area, squared (0 for a degenerate one).
fn area2(p: [[f32; 3]; 3]) -> f32 {
    let u = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    let v = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    n[0] * n[0] + n[1] * n[1] + n[2] * n[2]
}

/// A member's section drawn along it: across from the outline's outer edge, its ends on the
/// outline's ends. A ring member's outline runs outer start, outer end, inner end, inner start;
/// a divider's goes round its rectangle, across its shorter sides.
fn extrude(out: &mut Vec<Tri>, m: &Member, d: Depth, section: &[Vec<[f64; 2]>], finish: &Finish) {
    let o = m.outline;
    if o.iter().any(|p| !(p.x.is_finite() && p.y.is_finite())) {
        return;
    }
    let ring = m.side.is_some();
    let along_first = (o[1] - o[0]).hypot() >= (o[2] - o[1]).hypot();
    // The outer edge a0 → a1 and the inner edge b0 → b1, b0 across from a0.
    let (a0, a1, b0, b1) = if ring || along_first { (o[0], o[1], o[3], o[2]) } else { (o[1], o[2], o[0], o[3]) };
    let mid_a = lerp(a0, a1, 0.5);
    let mid_b = lerp(b0, b1, 0.5);
    let width = (mid_b - mid_a).hypot();
    if !(width.is_finite() && width > 1e-6) {
        return;
    }
    let boxed;
    let paths = if section.is_empty() {
        boxed = vec![vec![[0.0, 0.0], [width, 0.0], [width, d.depth], [0.0, d.depth], [0.0, 0.0]]];
        &boxed
    } else {
        section
    };
    let ends = |f: f64| {
        let t = f / width;
        (lerp(a0, b0, t), lerp(a1, b1, t))
    };
    for path in paths {
        for w in path.windows(2) {
            let ([fa, da], [fb, db]) = match w {
                [a, b] => (*a, *b),
                _ => continue,
            };
            let ((sa, ea), (sb, eb)) = (ends(fa), ends(fb));
            let color = if (da + db) / 2.0 < d.depth / 2.0 { finish.outside } else { finish.inside };
            quad(out, [at(sa, d.z0 + da), at(sb, d.z0 + db), at(eb, d.z0 + db), at(ea, d.z0 + da)], color, Part::Profile);
        }
    }
    // The section's faces at the member's two ends, for a box: what a cut end shows.
    if section.is_empty() {
        for (p, q) in [(a0, b0), (a1, b1)] {
            quad(out, [at(p, d.z0), at(q, d.z0), at(q, d.z1()), at(p, d.z1())], finish.inside, Part::Profile);
        }
    }
}

/// A box from `r` (elevation, y down) between depths `z0` and `z1`.
fn slab(out: &mut Vec<Tri>, r: Rect, z0: f64, z1: f64, color: Color, part: Part) {
    let c = [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)];
    quad(out, [at(c[0], z0), at(c[1], z0), at(c[2], z0), at(c[3], z0)], color, part);
    quad(out, [at(c[0], z1), at(c[3], z1), at(c[2], z1), at(c[1], z1)], color, part);
    for i in 0..4 {
        let (p, q) = (c[i], c[(i + 1) % 4]);
        quad(out, [at(p, z0), at(p, z1), at(q, z1), at(q, z0)], color, part);
    }
}

/// A light's glass or panel, as ordered, against its glazing bead (or in the middle of the member
/// holding it when it has none); an insulating unit with its spacer round the edge.
fn glazing(out: &mut Vec<Tri>, l: &LightCalc, bom: &Bom, catalog: &Catalog, h: Depth, finish: &Finish, depth_of: &dyn Fn(&str) -> f64) {
    let r = l.pane;
    if !(r.width() > 0.0 && r.height() > 0.0 && r.x0.is_finite() && r.y0.is_finite() && r.x1.is_finite() && r.y1.is_finite()) {
        return;
    }
    let infill = catalog.infill(&l.glass).ok();
    let t = infill.as_ref().map(|g| g.thickness).filter(|t| t.is_finite() && *t > 0.0).unwrap_or(FALLBACK_GLASS).min(h.depth.max(1.0));
    let clear = catalog.glass(&l.glass).is_ok();
    let bead = bom.members.iter().find(|m| m.role == Role::Bead && m.light.as_ref() == Some(&l.path));
    let z1 = match bead {
        Some(b) => h.z1() - depth_of(&b.profile) - GASKET,
        None => h.z0 + (h.depth + t) / 2.0,
    };
    let z1 = z1.min(h.z1()).max(h.z0 + t);
    let z0 = z1 - t;
    if !clear {
        slab(out, r, z0, z1, finish.panel, Part::Panel);
        return;
    }
    if t >= UNIT_GLASS {
        // Two panes and the spacer between them, round the edge.
        slab(out, r, z0, z0 + PANE, finish.glass, Part::Glass);
        slab(out, r, z1 - PANE, z1, finish.glass, Part::Glass);
        let s = SPACER.min(r.width() / 4.0).min(r.height() / 4.0);
        let (a, b) = (z0 + PANE, z1 - PANE);
        for band in [
            Rect::new(r.x0, r.y0, r.x1, r.y0 + s),
            Rect::new(r.x0, r.y1 - s, r.x1, r.y1),
            Rect::new(r.x0, r.y0 + s, r.x0 + s, r.y1 - s),
            Rect::new(r.x1 - s, r.y0 + s, r.x1, r.y1 - s),
        ] {
            slab(out, band, a, b, finish.spacer, Part::Spacer);
        }
    } else {
        slab(out, r, z0, z1, finish.glass, Part::Glass);
    }
}

/// A sash's handle on its inner face, on the side away from its hinges: a rose and a lever
/// hanging down from it (along the sash for a top- or bottom-hung one).
fn handle(out: &mut Vec<Tri>, l: &LightCalc, sash: Rect, h: Depth, finish: &Finish) {
    let Some(side) = l.opening.hinge_side().map(opposite) else { return };
    let visible = l.visible;
    let face = match side {
        Side::Left => visible.x0 - sash.x0,
        Side::Right => sash.x1 - visible.x1,
        Side::Top => visible.y0 - sash.y0,
        Side::Bottom => sash.y1 - visible.y1,
    };
    if !(face.is_finite() && face > 0.0) {
        return;
    }
    let mut c = sash.center();
    if l.opening.is_door() {
        c.y = (sash.y1 - crate::elevation::DOOR_HANDLE_MM).min(sash.y1 - 60.0).max(sash.y0 + 60.0);
    }
    let (rose_w, rose_l) = ((face * 0.6).clamp(10.0, 32.0), 72.0_f64.min(sash.height().min(sash.width()) * 0.3));
    let lever = 120.0_f64.min(sash.height().min(sash.width()) * 0.35);
    let z = h.z1();
    let (centre, rose, bar) = match side {
        Side::Left | Side::Right => {
            let x = if side == Side::Left { sash.x0 + face / 2.0 } else { sash.x1 - face / 2.0 };
            let at = Point::new(x, c.y);
            let rose = Rect::from_center_size(at, (rose_w, rose_l));
            let bar = Rect::new(x - 8.0, c.y - 8.0, x + 8.0, c.y + lever);
            (at, rose, bar)
        }
        Side::Top | Side::Bottom => {
            let y = if side == Side::Top { sash.y0 + face / 2.0 } else { sash.y1 - face / 2.0 };
            let at = Point::new(c.x, y);
            let rose = Rect::from_center_size(at, (rose_l, rose_w));
            let bar = Rect::new(c.x - 8.0, y - 8.0, c.x + lever, y + 8.0);
            (at, rose, bar)
        }
    };
    slab(out, rose, z, z + 10.0, finish.hardware, Part::Hardware);
    slab(out, Rect::from_center_size(centre, (14.0, 14.0)), z + 10.0, z + 34.0, finish.hardware, Part::Hardware);
    slab(out, bar, z + 26.0, z + 42.0, finish.hardware, Part::Hardware);
}

fn opposite(s: Side) -> Side {
    match s {
        Side::Left => Side::Right,
        Side::Right => Side::Left,
        Side::Top => Side::Bottom,
        Side::Bottom => Side::Top,
    }
}

#[cfg(test)]
#[path = "model3d_tests.rs"]
mod tests;
