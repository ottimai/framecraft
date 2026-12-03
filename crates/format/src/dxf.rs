//! A small reader for ASCII DXF drawings, enough for a profile's cross-section.
//!
//! The `ENTITIES` section is read, and in it what a section drawing is made of: `LINE`, `ARC`,
//! `CIRCLE`, `LWPOLYLINE`, `POLYLINE`/`VERTEX`/`SEQEND`, `SPLINE` and `ELLIPSE` (flattened into
//! short lines), `INSERT` (a block from the `BLOCKS` section, placed, scaled, turned and repeated as
//! it says, blocks within blocks included), plus `ATTDEF`/`ATTRIB` (profile archives keep their
//! data in attribute tags) and `TEXT`/`MTEXT` labels (a supplier's sheet names each section it
//! draws, [`Drawing::texts`]). The header's `$INSUNITS` is kept ([`Drawing::mm_per_unit`]). Other
//! sections and entity kinds are skipped and counted. Every curve is kept as a [`Segment`]: a
//! straight piece or a circular arc given by its bulge, the tangent of a quarter of its sweep
//! (positive counter-clockwise), the way DXF polylines store arcs. [`Drawing::paths`] chains the
//! segments into polylines.
//!
//! A drawing is hostile input: numbers are checked finite and bounded, entities, segments, blocks
//! and how deep and often they are inserted are capped, and binary DXF is refused.

use std::collections::{BTreeMap, HashMap};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use crate::FormatError;

/// The most entities one drawing may hold.
pub const MAX_ENTITIES: usize = 200_000;
/// The most segments one drawing may hold (a polyline counts one per vertex).
pub const MAX_SEGMENTS: usize = 500_000;
/// The largest coordinate or radius accepted (drawings may sit far from their origin).
pub const MAX_COORD: f64 = 1.0e7;
/// The most points one arc is flattened into.
const MAX_ARC_PIECES: usize = 64;
/// The most block definitions kept.
const MAX_BLOCKS: usize = 10_000;
/// How deep blocks may be inserted in blocks.
const MAX_NESTING: usize = 8;
/// The most entities drawn, every insert of a block counting its entities again.
const MAX_DRAWN: usize = 2_000_000;
/// The most copies one `INSERT` makes (its columns times its rows).
const MAX_COPIES: i64 = 1_000;
/// The most pieces a spline's span or an ellipse is flattened into.
const MAX_CURVE_PIECES: usize = 64;
/// The highest spline degree read.
const MAX_DEGREE: usize = 11;
/// The most text labels kept.
pub const MAX_TEXTS: usize = 50_000;
/// The longest label kept, in characters.
const MAX_TEXT_CHARS: usize = 500;

/// A straight piece (bulge 0) or a circular arc from `a` to `b`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub a: [f64; 2],
    pub b: [f64; 2],
    /// tan(sweep / 4), positive counter-clockwise.
    pub bulge: f64,
}

/// An attribute definition or attribute: a tag and a text at a point.
#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    pub tag: String,
    pub text: String,
    pub at: [f64; 2],
}

/// A text label (`TEXT` or `MTEXT`, formatting codes taken out): where it starts and how tall its
/// letters are.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    pub text: String,
    pub at: [f64; 2],
    pub height: f64,
}

/// A polyline of a drawing: its points in order; a closed one repeats its first point at the end.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub points: Vec<[f64; 2]>,
    pub closed: bool,
}

/// What a DXF file holds that a section drawing needs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawing {
    pub segments: Vec<Segment>,
    pub attributes: Vec<Attribute>,
    /// The drawing's labels, at most [`MAX_TEXTS`].
    pub texts: Vec<Text>,
    /// Entities of kinds this reader does not use, by kind, counted.
    pub skipped: BTreeMap<String, usize>,
    /// How many millimetres one drawing unit is, from the header's `$INSUNITS`; `None` when the
    /// drawing does not say (or says "unitless").
    pub mm_per_unit: Option<f64>,
}

/// An arc's centre, radius, start angle and signed sweep (radians).
struct Arc {
    c: [f64; 2],
    r: f64,
    start: f64,
    sweep: f64,
}

impl Segment {
    fn is_degenerate(&self) -> bool {
        dist(self.a, self.b) < 1e-9
    }

    fn reversed(self) -> Segment {
        Segment { a: self.b, b: self.a, bulge: -self.bulge }
    }

    /// The arc this segment is, or `None` when it is straight.
    fn arc(&self) -> Option<Arc> {
        let d = dist(self.a, self.b);
        if self.bulge.abs() < 1e-9 || d < 1e-9 {
            return None;
        }
        let sweep = 4.0 * self.bulge.atan();
        let half = sweep / 2.0;
        let r = d / (2.0 * half.sin().abs());
        let h = (d / 2.0) / half.tan();
        let u = [(self.b[0] - self.a[0]) / d, (self.b[1] - self.a[1]) / d];
        let m = [(self.a[0] + self.b[0]) / 2.0, (self.a[1] + self.b[1]) / 2.0];
        let c = [m[0] - u[1] * h, m[1] + u[0] * h];
        let start = (self.a[1] - c[1]).atan2(self.a[0] - c[0]);
        (r.is_finite() && c[0].is_finite() && c[1].is_finite()).then_some(Arc { c, r, start, sweep })
    }

    /// Append the points after `a` up to and including `b`, arcs flattened so no chord strays
    /// more than `tol` from the arc.
    pub fn flatten_into(&self, tol: f64, out: &mut Vec<[f64; 2]>) {
        let Some(arc) = self.arc() else {
            out.push(self.b);
            return;
        };
        let x = (1.0 - tol / arc.r).clamp(-1.0, 1.0);
        let step = (2.0 * x.acos()).clamp(1e-3, FRAC_PI_4);
        let n = ((arc.sweep.abs() / step).ceil() as usize).clamp(1, MAX_ARC_PIECES);
        for k in 1..n {
            let t = arc.start + arc.sweep * k as f64 / n as f64;
            out.push([arc.c[0] + arc.r * t.cos(), arc.c[1] + arc.r * t.sin()]);
        }
        out.push(self.b);
    }

    /// Grow `bb` (min x, min y, max x, max y) to hold the segment, the arc's extreme points
    /// included.
    pub fn extend_bbox(&self, bb: &mut [f64; 4]) {
        grow(bb, self.a);
        grow(bb, self.b);
        let Some(arc) = self.arc() else { return };
        for k in 0..4 {
            let phi = k as f64 * FRAC_PI_2;
            let along = if arc.sweep >= 0.0 { (phi - arc.start).rem_euclid(TAU) } else { (arc.start - phi).rem_euclid(TAU) };
            if along <= arc.sweep.abs() {
                grow(bb, [arc.c[0] + arc.r * phi.cos(), arc.c[1] + arc.r * phi.sin()]);
            }
        }
    }
}

fn grow(bb: &mut [f64; 4], p: [f64; 2]) {
    bb[0] = bb[0].min(p[0]);
    bb[1] = bb[1].min(p[1]);
    bb[2] = bb[2].max(p[0]);
    bb[3] = bb[3].max(p[1]);
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Drawing {
    /// The drawing's extent (min x, min y, max x, max y), arcs included; `None` when it has no
    /// segments. Attributes do not count.
    pub fn bbox(&self) -> Option<[f64; 4]> {
        let mut bb = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for s in &self.segments {
            s.extend_bbox(&mut bb);
        }
        (bb[0] <= bb[2] && bb[1] <= bb[3]).then_some(bb)
    }

    /// The segments chained end to end (within about `join`), each chain a polyline's pieces in
    /// order: how [`Drawing::paths`] finds its polylines, kept as segments.
    pub fn chains(&self, join: f64) -> Vec<Vec<Segment>> {
        chain(&self.segments, join)
    }

    /// The segments chained end to end into polylines, arcs flattened to `tol` mm. Endpoints closer
    /// than about `join` mm meet. A path that comes back to its start is closed.
    pub fn paths(&self, tol: f64, join: f64) -> Vec<Path> {
        chain(&self.segments, join)
            .into_iter()
            .map(|segs| {
                let mut points = Vec::with_capacity(segs.len() + 1);
                let Some(first) = segs.first() else { return Path { points, closed: false } };
                points.push(first.a);
                for s in &segs {
                    s.flatten_into(tol, &mut points);
                }
                let closed = segs.len() > 1 && dist(first.a, segs.last().map_or(first.b, |s| s.b)) <= join * 3.0;
                if closed && let Some(last) = points.last_mut() {
                    *last = first.a;
                }
                Path { points, closed }
            })
            .collect()
    }

    /// The drawing scaled by `k` about the origin (`k` > 0): segments and attribute points.
    pub fn scale(&mut self, k: f64) {
        if !(k.is_finite() && k > 0.0) {
            return;
        }
        for sg in &mut self.segments {
            sg.a = [sg.a[0] * k, sg.a[1] * k];
            sg.b = [sg.b[0] * k, sg.b[1] * k];
        }
        for a in &mut self.attributes {
            a.at = [a.at[0] * k, a.at[1] * k];
        }
        for t in &mut self.texts {
            t.at = [t.at[0] * k, t.at[1] * k];
            t.height *= k;
        }
    }

    /// The text of the first attribute whose tag is `key`, or `KEY:VALUE` with this key (any
    /// case): the value after the colon, or the attribute's text when that is empty.
    pub fn attribute(&self, key: &str) -> Option<&str> {
        self.attributes.iter().find_map(|a| {
            let (k, v) = a.tag.split_once(':').unwrap_or((a.tag.as_str(), ""));
            if !k.trim().eq_ignore_ascii_case(key) {
                return None;
            }
            let v = v.trim();
            Some(if v.is_empty() { a.text.trim() } else { v })
        })
    }
}

/// Group segments into chains that meet end to end (within about `join`), reversing segments as
/// needed. Every segment lands in exactly one chain.
fn chain(segments: &[Segment], join: f64) -> Vec<Vec<Segment>> {
    let join = if join.is_finite() && join > 0.0 { join } else { 0.01 };
    let cell = |p: [f64; 2]| ((p[0] / join).round() as i64, (p[1] / join).round() as i64);
    let segs: Vec<Segment> = segments.iter().copied().filter(|s| !s.is_degenerate()).collect();
    // Endpoint index: grid cell -> (segment, which end). Entries of used segments are dropped
    // lazily from the back, so every lookup is amortised constant time even when many endpoints
    // share a cell.
    let mut grid: HashMap<(i64, i64), Vec<(usize, bool)>> = HashMap::new();
    for (i, s) in segs.iter().enumerate() {
        grid.entry(cell(s.a)).or_default().push((i, false));
        grid.entry(cell(s.b)).or_default().push((i, true));
    }
    let mut used = vec![false; segs.len()];
    let mut take = |p: [f64; 2], used: &mut [bool]| -> Option<(usize, bool)> {
        let (cx, cy) = cell(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                let Some(list) = grid.get_mut(&(cx + dx, cy + dy)) else { continue };
                while let Some(&(i, end)) = list.last() {
                    if used.get(i).copied().unwrap_or(true) {
                        list.pop();
                        continue;
                    }
                    if let Some(u) = used.get_mut(i) {
                        *u = true;
                    }
                    return Some((i, end));
                }
            }
        }
        None
    };
    let mut out = Vec::new();
    for i in 0..segs.len() {
        if used.get(i).copied().unwrap_or(true) {
            continue;
        }
        let Some(&first) = segs.get(i) else { continue };
        if let Some(u) = used.get_mut(i) {
            *u = true;
        }
        let mut path = std::collections::VecDeque::from([first]);
        // Forwards from the end, then backwards from the start.
        while let Some(end) = path.back().map(|s| s.b)
            && let Some((j, at_b)) = take(end, used.as_mut_slice())
            && let Some(&s) = segs.get(j)
        {
            path.push_back(if at_b { s.reversed() } else { s });
        }
        while let Some(start) = path.front().map(|s| s.a)
            && let Some((j, at_b)) = take(start, used.as_mut_slice())
            && let Some(&s) = segs.get(j)
        {
            path.push_front(if at_b { s } else { s.reversed() });
        }
        out.push(path.into_iter().collect());
    }
    out
}

/// Decode DXF bytes: UTF-8 when they are valid UTF-8, Latin-1 otherwise (older files are in the
/// writer's code page; Latin-1 keeps every byte as one character).
fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_string(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

/// Read an ASCII DXF drawing.
pub fn parse(bytes: &[u8]) -> Result<Drawing, FormatError> {
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Err(FormatError::Corrupt("binary DXF is not supported; save the drawing as ASCII DXF".into()));
    }
    if bytes.len() as u64 > framecraft_geom::limits::MAX_FILE_BYTES {
        return Err(FormatError::Corrupt("the drawing is too large".into()));
    }
    let text = decode(bytes);
    let mut lines = text.lines().map(str::trim);
    let mut pairs: Vec<(i32, &str)> = Vec::new();
    let mut line_no = 0usize;
    while let Some(code) = lines.next() {
        line_no += 1;
        let Some(value) = lines.next() else {
            if code.is_empty() {
                break;
            }
            return Err(FormatError::Corrupt(format!("DXF line {line_no}: a group code without a value")));
        };
        let code: i32 = code.parse().map_err(|_| FormatError::Corrupt(format!("DXF line {line_no}: `{}` is not a group code", clip(code))))?;
        line_no += 1;
        if code == 0 && value == "EOF" {
            break;
        }
        pairs.push((code, value));
    }
    // The header's units and the block definitions, then the entities drawn with them.
    let (mut blocks, mut bodies, mut units, mut count) = (HashMap::new(), Vec::new(), None, 0usize);
    let mut i = 0;
    while let Some(&(code, value)) = pairs.get(i) {
        i += 1;
        if code != 0 || value != "SECTION" {
            continue;
        }
        match pairs.get(i) {
            Some(&(2, "ENTITIES")) => {
                let (ents, next, _) = split(&pairs, i + 1, &["ENDSEC"], &mut count)?;
                bodies.push(ents);
                i = next;
            }
            Some(&(2, "BLOCKS")) => i = read_blocks(&pairs, i + 1, &mut blocks, &mut count)?,
            Some(&(2, "HEADER")) => units = units.or(header_units(&pairs, i + 1)),
            _ => {}
        }
    }
    let mut drawing = Drawing { mm_per_unit: units, ..Drawing::default() };
    let mut drawn = 0usize;
    for ents in &bodies {
        draw(&mut drawing, ents, Xf::ID, &blocks, 0, &mut drawn)?;
    }
    Ok(drawing)
}

/// An entity: its kind and its group codes up to the next entity.
struct Ent<'a> {
    kind: &'a str,
    groups: &'a [(i32, &'a str)],
}

/// A block definition: its base point and its entities.
struct Block<'a> {
    base: [f64; 2],
    ents: Vec<Ent<'a>>,
}

/// The entities of `pairs[i..]` up to one of the `ends` markers: them, where reading stopped (past
/// the marker) and which marker it was. `count` counts every entity read, against
/// [`MAX_ENTITIES`].
fn split<'a>(
    pairs: &'a [(i32, &'a str)],
    mut i: usize,
    ends: &[&str],
    count: &mut usize,
) -> Result<(Vec<Ent<'a>>, usize, Option<&'a str>), FormatError> {
    let mut out = Vec::new();
    while let Some(&(code, kind)) = pairs.get(i) {
        i += 1;
        if code != 0 {
            continue;
        }
        if ends.contains(&kind) {
            return Ok((out, i, Some(kind)));
        }
        let start = i;
        while pairs.get(i).is_some_and(|p| p.0 != 0) {
            i += 1;
        }
        *count += 1;
        if *count > MAX_ENTITIES {
            return Err(FormatError::Corrupt(format!("the drawing has more than {MAX_ENTITIES} entities")));
        }
        out.push(Ent { kind, groups: pairs.get(start..i).unwrap_or_default() });
    }
    Ok((out, i, None))
}

/// The block definitions of a `BLOCKS` section starting at `pairs[i]`, by name (uppercase); returns
/// where reading stopped. A name defined twice keeps its first definition.
fn read_blocks<'a>(
    pairs: &'a [(i32, &'a str)],
    mut i: usize,
    blocks: &mut HashMap<String, Block<'a>>,
    count: &mut usize,
) -> Result<usize, FormatError> {
    while let Some(&(code, kind)) = pairs.get(i) {
        i += 1;
        if code != 0 {
            continue;
        }
        match kind {
            "ENDSEC" => break,
            "BLOCK" => {
                let start = i;
                while pairs.get(i).is_some_and(|p| p.0 != 0) {
                    i += 1;
                }
                let head = pairs.get(start..i).unwrap_or_default();
                let name = head.iter().find(|p| p.0 == 2).map(|p| p.1.trim().to_ascii_uppercase()).unwrap_or_default();
                let base = [num(head, 10)?, num(head, 20)?];
                let (ents, next, end) = split(pairs, i, &["ENDBLK", "ENDSEC"], count)?;
                i = next;
                if !name.is_empty() && blocks.len() < MAX_BLOCKS {
                    blocks.entry(name).or_insert(Block { base, ents });
                }
                if end == Some("ENDSEC") {
                    break;
                }
            }
            _ => {}
        }
    }
    Ok(i)
}

/// Millimetres per drawing unit from the `$INSUNITS` of a `HEADER` section starting at `pairs[i]`.
fn header_units(pairs: &[(i32, &str)], mut i: usize) -> Option<f64> {
    while let Some(&(code, v)) = pairs.get(i) {
        if code == 0 && v == "ENDSEC" {
            return None;
        }
        if code == 9 && v == "$INSUNITS" {
            let unit = pairs.get(i + 1).filter(|p| p.0 == 70).and_then(|p| p.1.trim().parse::<i64>().ok())?;
            return match unit {
                1 => Some(25.4),
                2 => Some(304.8),
                4 => Some(1.0),
                5 => Some(10.0),
                6 => Some(1000.0),
                9 => Some(0.0254),
                10 => Some(914.4),
                13 => Some(0.001),
                14 => Some(100.0),
                _ => None,
            };
        }
        i += 1;
    }
    None
}

/// A map of the plane: `x' = m0 x + m1 y + m4`, `y' = m2 x + m3 y + m5`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Xf([f64; 6]);

impl Xf {
    const ID: Xf = Xf([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    fn translate([x, y]: [f64; 2]) -> Xf {
        Xf([1.0, 0.0, 0.0, 1.0, x, y])
    }

    fn rotate(t: f64) -> Xf {
        let (s, c) = t.sin_cos();
        Xf([c, -s, s, c, 0.0, 0.0])
    }

    fn scale(sx: f64, sy: f64) -> Xf {
        Xf([sx, 0.0, 0.0, sy, 0.0, 0.0])
    }

    /// This map after `o`: `o` applied first.
    fn after(&self, o: &Xf) -> Xf {
        let ([a0, a1, a2, a3, a4, a5], [b0, b1, b2, b3, b4, b5]) = (self.0, o.0);
        Xf([a0 * b0 + a1 * b2, a0 * b1 + a1 * b3, a2 * b0 + a3 * b2, a2 * b1 + a3 * b3, a0 * b4 + a1 * b5 + a4, a2 * b4 + a3 * b5 + a5])
    }

    fn apply(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let m = &self.0;
        [m[0] * x + m[1] * y + m[4], m[2] * x + m[3] * y + m[5]]
    }

    /// Whether it turns the plane over (an arc then sweeps the other way).
    fn flips(&self) -> bool {
        self.0[0] * self.0[3] - self.0[1] * self.0[2] < 0.0
    }

    /// Whether it keeps circles circles (turns, moves, mirrors and scales the same both ways).
    fn conformal(&self) -> bool {
        let [a, b, c, d, _, _] = self.0;
        let (n1, n2) = (a * a + c * c, b * b + d * d);
        (n1 - n2).abs() <= 1e-9 * n1.max(n2).max(1e-300) && (a * b + c * d).abs() <= 1e-9 * n1.max(n2).max(1e-300)
    }
}

/// An open `POLYLINE`, filled by the `VERTEX` entities that follow it.
struct OpenPolyline {
    closed: bool,
    /// Mesh and polyface polylines hold no outline: their vertices are skipped.
    skip: bool,
    vertices: Vec<([f64; 2], f64)>,
    mirrored: bool,
}

/// Draw `ents` through `xf` into `d`, `depth` blocks deep; `drawn` counts every entity drawn.
fn draw(d: &mut Drawing, ents: &[Ent], xf: Xf, blocks: &HashMap<String, Block>, depth: usize, drawn: &mut usize) -> Result<(), FormatError> {
    let mut poly: Option<OpenPolyline> = None;
    for e in ents {
        *drawn += 1;
        if *drawn > MAX_DRAWN {
            return Err(FormatError::Corrupt(format!("the drawing's blocks draw more than {MAX_DRAWN} entities")));
        }
        let groups = e.groups;
        match e.kind {
            "LINE" => {
                let a = [num(groups, 10)?, num(groups, 20)?];
                let b = [num(groups, 11)?, num(groups, 21)?];
                push(d, &xf, Segment { a, b, bulge: 0.0 })?;
            }
            "ARC" => {
                let (c, r) = ([num(groups, 10)?, num(groups, 20)?], num(groups, 40)?);
                let (s, e) = (num(groups, 50)?.to_radians(), num(groups, 51)?.to_radians());
                let mut sweep = (e - s).rem_euclid(TAU);
                if sweep < 1e-9 {
                    sweep = TAU;
                }
                arc(d, &xf, c, r, s, sweep, mirrored(groups)?)?;
            }
            "CIRCLE" => {
                let (c, r) = ([num(groups, 10)?, num(groups, 20)?], num(groups, 40)?);
                arc(d, &xf, c, r, 0.0, TAU, mirrored(groups)?)?;
            }
            "LWPOLYLINE" => {
                let flags = int(groups, 70)?;
                let mut vertices: Vec<([f64; 2], f64)> = Vec::new();
                for &(c, v) in groups {
                    match c {
                        10 => vertices.push(([number(v)?, 0.0], 0.0)),
                        20 => {
                            if let Some(last) = vertices.last_mut() {
                                last.0[1] = number(v)?;
                            }
                        }
                        42 => {
                            if let Some(last) = vertices.last_mut() {
                                last.1 = number(v)?;
                            }
                        }
                        _ => {}
                    }
                    if vertices.len() > MAX_SEGMENTS {
                        return Err(FormatError::Corrupt(format!("the drawing has more than {MAX_SEGMENTS} segments")));
                    }
                }
                polyline(d, &xf, &vertices, flags & 1 != 0, mirrored(groups)?)?;
            }
            "POLYLINE" => {
                let flags = int(groups, 70)?;
                poly = Some(OpenPolyline { closed: flags & 1 != 0, skip: flags & (16 | 64) != 0, vertices: Vec::new(), mirrored: mirrored(groups)? });
            }
            "VERTEX" => {
                if let Some(p) = poly.as_mut()
                    && !p.skip
                {
                    p.vertices.push(([num(groups, 10)?, num(groups, 20)?], opt(groups, 42)?.unwrap_or(0.0)));
                    if p.vertices.len() > MAX_SEGMENTS {
                        return Err(FormatError::Corrupt(format!("the drawing has more than {MAX_SEGMENTS} segments")));
                    }
                }
            }
            "SEQEND" => {
                if let Some(p) = poly.take() {
                    polyline(d, &xf, &p.vertices, p.closed, p.mirrored)?;
                }
            }
            "SPLINE" => spline(d, &xf, groups)?,
            "ELLIPSE" => ellipse(d, &xf, groups)?,
            "INSERT" => insert(d, &xf, groups, blocks, depth, drawn)?,
            // A block's attribute definitions are prompts for the attributes each insert carries,
            // which follow the insert in the entities: only the drawing's own are its data.
            "ATTDEF" if depth > 0 => {}
            "ATTDEF" | "ATTRIB" => {
                let text = |c: i32| groups.iter().find(|p| p.0 == c).map(|p| p.1.chars().take(1000).collect::<String>()).unwrap_or_default();
                let at = xf.apply([opt(groups, 10)?.unwrap_or(0.0), opt(groups, 20)?.unwrap_or(0.0)]);
                d.attributes.push(Attribute { tag: text(2), text: text(1), at });
            }
            "TEXT" | "MTEXT" => {
                // MTEXT keeps a long text in chunks of group 3 before its last part in group 1.
                let raw: String = groups.iter().filter(|p| p.0 == 3 || p.0 == 1).map(|p| p.1).collect::<Vec<_>>().concat();
                let text = if e.kind == "MTEXT" { mtext_plain(&raw) } else { text_plain(&raw) };
                let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_TEXT_CHARS).collect();
                let at = xf.apply([opt(groups, 10)?.unwrap_or(0.0), opt(groups, 20)?.unwrap_or(0.0)]);
                let scale = (xf.0[0] * xf.0[3] - xf.0[1] * xf.0[2]).abs().sqrt();
                let height = opt(groups, 40)?.unwrap_or(0.0).abs() * scale;
                if !text.is_empty() && d.texts.len() < MAX_TEXTS && at[0].is_finite() && at[1].is_finite() && height.is_finite() {
                    d.texts.push(Text { text, at, height });
                }
            }
            other => {
                let name: String = other.chars().take(32).collect();
                *d.skipped.entry(name).or_default() += 1;
            }
        }
    }
    if let Some(p) = poly.take() {
        polyline(d, &xf, &p.vertices, p.closed, p.mirrored)?;
    }
    Ok(())
}

/// An `INSERT`: its block drawn at its point, scale and rotation, once per column and row. An
/// insert of a block the drawing doesn't define is skipped and counted.
fn insert(
    d: &mut Drawing,
    xf: &Xf,
    groups: &[(i32, &str)],
    blocks: &HashMap<String, Block>,
    depth: usize,
    drawn: &mut usize,
) -> Result<(), FormatError> {
    let name = groups.iter().find(|p| p.0 == 2).map(|p| p.1.trim().to_ascii_uppercase()).unwrap_or_default();
    let Some(block) = blocks.get(&name) else {
        *d.skipped.entry("INSERT".into()).or_default() += 1;
        return Ok(());
    };
    if depth >= MAX_NESTING {
        return Err(FormatError::Corrupt(format!("the drawing's blocks are inserted more than {MAX_NESTING} deep")));
    }
    let at = [num(groups, 10)?, num(groups, 20)?];
    let (sx, sy) = (opt(groups, 41)?.unwrap_or(1.0), opt(groups, 42)?.unwrap_or(1.0));
    let turn = num(groups, 50)?.to_radians();
    let (cols, rows) = (int(groups, 70)?.clamp(1, MAX_COPIES), int(groups, 71)?.clamp(1, MAX_COPIES));
    if cols * rows > MAX_COPIES {
        return Err(FormatError::Corrupt(format!("an insert makes more than {MAX_COPIES} copies")));
    }
    let (dx, dy) = (num(groups, 44)?, num(groups, 45)?);
    // The block's own frame: its base on the insertion point, scaled, then turned; a downward
    // extrusion turns its x over, as for the other entities.
    let own = Xf::rotate(turn).after(&Xf::scale(sx, sy)).after(&Xf::translate([-block.base[0], -block.base[1]]));
    let flip = if mirrored(groups)? { Xf::scale(-1.0, 1.0) } else { Xf::ID };
    for r in 0..rows {
        for c in 0..cols {
            let step = Xf::rotate(turn).apply([c as f64 * dx, r as f64 * dy]);
            let place = flip.after(&Xf::translate([at[0] + step[0], at[1] + step[1]])).after(&own);
            draw(d, &block.ents, xf.after(&place), blocks, depth + 1, drawn)?;
        }
    }
    Ok(())
}

/// Straight pieces through `points` (in the entity's own coordinates), through `xf`.
fn chord(d: &mut Drawing, xf: &Xf, points: &[[f64; 2]], closed: bool) -> Result<(), FormatError> {
    for w in points.windows(2) {
        if let [a, b] = w {
            push(d, xf, Segment { a: *a, b: *b, bulge: 0.0 })?;
        }
    }
    if closed
        && points.len() > 2
        && let (Some(&last), Some(&first)) = (points.last(), points.first())
        && dist(last, first) > 1e-9
    {
        push(d, xf, Segment { a: last, b: first, bulge: 0.0 })?;
    }
    Ok(())
}

/// A `SPLINE`: its B-spline (rational when it has weights) evaluated span by span from its
/// control points and knots; else the line through its fit points or its control points.
fn spline(d: &mut Drawing, xf: &Xf, groups: &[(i32, &str)]) -> Result<(), FormatError> {
    let flags = int(groups, 70)?;
    let degree = usize::try_from(int(groups, 71)?).unwrap_or(0);
    let (mut knots, mut weights, mut ctrl, mut fit) = (Vec::new(), Vec::new(), Vec::<[f64; 2]>::new(), Vec::<[f64; 2]>::new());
    for &(c, v) in groups {
        match c {
            40 => knots.push(number(v)?),
            41 => weights.push(number(v)?),
            10 => ctrl.push([number(v)?, 0.0]),
            20 => {
                if let Some(p) = ctrl.last_mut() {
                    p[1] = number(v)?;
                }
            }
            11 => fit.push([number(v)?, 0.0]),
            21 => {
                if let Some(p) = fit.last_mut() {
                    p[1] = number(v)?;
                }
            }
            _ => {}
        }
        if knots.len() + ctrl.len() + fit.len() > MAX_SEGMENTS {
            return Err(FormatError::Corrupt(format!("the drawing has more than {MAX_SEGMENTS} segments")));
        }
    }
    let mirror = mirrored(groups)?;
    let flip = |p: [f64; 2]| if mirror { [-p[0], p[1]] } else { p };
    let closed = flags & 1 != 0;
    let usable = (1..=MAX_DEGREE).contains(&degree) && ctrl.len() > degree && knots.len() == ctrl.len() + degree + 1;
    let points: Vec<[f64; 2]> = if usable {
        let w = |i: usize| if weights.len() == ctrl.len() { weights.get(i).copied().filter(|w| *w > 0.0).unwrap_or(1.0) } else { 1.0 };
        let homo: Vec<[f64; 3]> = ctrl.iter().enumerate().map(|(i, p)| [p[0] * w(i), p[1] * w(i), w(i)]).collect();
        let mut out = Vec::new();
        for k in degree..ctrl.len() {
            let (Some(&t0), Some(&t1)) = (knots.get(k), knots.get(k + 1)) else { continue };
            if t1 - t0 <= 1e-12 {
                continue;
            }
            let n = if out.is_empty() { 0 } else { 1 };
            for j in n..=8 {
                let t = t0 + (t1 - t0) * j as f64 / 8.0;
                if let Some([x, y, wt]) = de_boor(k, t, &knots, &homo, degree)
                    && wt.abs() > 1e-12
                {
                    out.push([x / wt, y / wt]);
                }
            }
            if out.len() > MAX_SEGMENTS {
                return Err(FormatError::Corrupt(format!("the drawing has more than {MAX_SEGMENTS} segments")));
            }
        }
        out
    } else if fit.len() >= 2 {
        fit
    } else {
        ctrl
    };
    let points: Vec<[f64; 2]> = points.into_iter().map(flip).collect();
    chord(d, xf, &points, closed)
}

/// The point of the B-spline of `degree` at `t` in span `k` (knots k..k+1), in homogeneous
/// coordinates; `None` when the knots or points run out.
fn de_boor(k: usize, t: f64, knots: &[f64], pts: &[[f64; 3]], degree: usize) -> Option<[f64; 3]> {
    let base = k.checked_sub(degree)?;
    let mut v: Vec<[f64; 3]> = (0..=degree).map(|j| pts.get(base + j).copied()).collect::<Option<_>>()?;
    for r in 1..=degree {
        for j in (r..=degree).rev() {
            let i = base + j;
            let (lo, hi) = (*knots.get(i)?, *knots.get(i + degree + 1 - r)?);
            let alpha = if (hi - lo).abs() < 1e-12 { 0.0 } else { (t - lo) / (hi - lo) };
            let (a, b) = (*v.get(j - 1)?, *v.get(j)?);
            *v.get_mut(j)? = [a[0] + (b[0] - a[0]) * alpha, a[1] + (b[1] - a[1]) * alpha, a[2] + (b[2] - a[2]) * alpha];
        }
    }
    v.get(degree).copied()
}

/// An `ELLIPSE`: its centre, the end of its major axis from the centre, the minor axis as a
/// ratio of it and the parameters it runs between, flattened into straight pieces.
fn ellipse(d: &mut Drawing, xf: &Xf, groups: &[(i32, &str)]) -> Result<(), FormatError> {
    let c = [num(groups, 10)?, num(groups, 20)?];
    let m = [num(groups, 11)?, num(groups, 21)?];
    let ratio = num(groups, 40)?;
    if m[0].hypot(m[1]) < 1e-9 || !(1e-9..=1.0 + 1e-9).contains(&ratio) {
        return Ok(());
    }
    let n = [-m[1] * ratio, m[0] * ratio];
    let start = opt(groups, 41)?.unwrap_or(0.0);
    let end = opt(groups, 42)?.unwrap_or(TAU);
    let mut sweep = (end - start).rem_euclid(TAU);
    if sweep < 1e-9 {
        sweep = TAU;
    }
    let pieces = ((sweep / TAU * MAX_CURVE_PIECES as f64).ceil() as usize).clamp(4, MAX_CURVE_PIECES);
    let mirror = mirrored(groups)?;
    let points: Vec<[f64; 2]> = (0..=pieces)
        .map(|k| {
            let t = start + sweep * k as f64 / pieces as f64;
            let p = [c[0] + m[0] * t.cos() + n[0] * t.sin(), c[1] + m[1] * t.cos() + n[1] * t.sin()];
            if mirror { [-p[0], p[1]] } else { p }
        })
        .collect();
    chord(d, xf, &points, false)
}

fn clip(s: &str) -> String {
    s.chars().take(40).collect()
}

/// Add segment `s` through `xf`. An arc a map would turn into an ellipse is flattened first.
fn push(d: &mut Drawing, xf: &Xf, s: Segment) -> Result<(), FormatError> {
    if *xf == Xf::ID {
        return add(d, s);
    }
    if s.bulge.abs() >= 1e-9 && !xf.conformal() {
        let mut pts = vec![s.a];
        s.flatten_into(0.01, &mut pts);
        for w in pts.windows(2) {
            if let [a, b] = w {
                add(d, Segment { a: xf.apply(*a), b: xf.apply(*b), bulge: 0.0 })?;
            }
        }
        return Ok(());
    }
    let bulge = if xf.flips() { -s.bulge } else { s.bulge };
    add(d, Segment { a: xf.apply(s.a), b: xf.apply(s.b), bulge })
}

fn add(d: &mut Drawing, s: Segment) -> Result<(), FormatError> {
    if d.segments.len() >= MAX_SEGMENTS {
        return Err(FormatError::Corrupt(format!("the drawing has more than {MAX_SEGMENTS} segments")));
    }
    // A block scaled up can carry points past what is read from the file.
    if [s.a[0], s.a[1], s.b[0], s.b[1]].iter().any(|v| !v.is_finite() || v.abs() > 4.0 * MAX_COORD) {
        return Err(FormatError::Corrupt("a block places the drawing out of range".into()));
    }
    d.segments.push(s);
    Ok(())
}

/// An arc of `sweep` (radians, counter-clockwise in its own coordinates) from `start`, in pieces
/// of at most half a turn. `mirrored`: the entity's extrusion points down, so its x is flipped.
fn arc(d: &mut Drawing, xf: &Xf, c: [f64; 2], r: f64, start: f64, sweep: f64, mirrored: bool) -> Result<(), FormatError> {
    if r <= 0.0 {
        return Ok(());
    }
    let n = (sweep / PI).ceil().max(1.0);
    let piece = sweep / n;
    let bulge = (piece / 4.0).tan();
    let at = |t: f64| [c[0] + r * t.cos(), c[1] + r * t.sin()];
    for k in 0..n as usize {
        let t0 = start + piece * k as f64;
        let s = Segment { a: at(t0), b: at(t0 + piece), bulge };
        push(d, xf, if mirrored { mirror(s) } else { s })?;
    }
    Ok(())
}

fn polyline(d: &mut Drawing, xf: &Xf, v: &[([f64; 2], f64)], closed: bool, mirrored: bool) -> Result<(), FormatError> {
    let mut add = |a: ([f64; 2], f64), b: [f64; 2]| {
        let s = Segment { a: a.0, b, bulge: a.1 };
        push(d, xf, if mirrored { mirror(s) } else { s })
    };
    for w in v.windows(2) {
        if let [a, b] = w {
            add(*a, b.0)?;
        }
    }
    if closed
        && v.len() >= 2
        && let (Some(&last), Some(first)) = (v.last(), v.first())
    {
        add(last, first.0)?;
    }
    Ok(())
}

fn mirror(s: Segment) -> Segment {
    Segment { a: [-s.a[0], s.a[1]], b: [-s.b[0], s.b[1]], bulge: -s.bulge }
}

/// Whether the entity's extrusion direction (group 230) points down the z axis: its object
/// coordinates then have x flipped against the drawing's.
fn mirrored(groups: &[(i32, &str)]) -> Result<bool, FormatError> {
    Ok(opt(groups, 230)?.is_some_and(|z| z < 0.0))
}

fn number(v: &str) -> Result<f64, FormatError> {
    let x: f64 = v.parse().map_err(|_| FormatError::Corrupt(format!("DXF: `{}` is not a number", clip(v))))?;
    if !x.is_finite() || x.abs() > MAX_COORD {
        return Err(FormatError::Corrupt(format!("DXF: {} is out of range", clip(v))));
    }
    Ok(x)
}

fn opt(groups: &[(i32, &str)], code: i32) -> Result<Option<f64>, FormatError> {
    groups.iter().find(|p| p.0 == code).map(|p| number(p.1)).transpose()
}

fn num(groups: &[(i32, &str)], code: i32) -> Result<f64, FormatError> {
    Ok(opt(groups, code)?.unwrap_or(0.0))
}

fn int(groups: &[(i32, &str)], code: i32) -> Result<i64, FormatError> {
    match groups.iter().find(|p| p.0 == code) {
        None => Ok(0),
        Some(p) => p.1.parse().map_err(|_| FormatError::Corrupt(format!("DXF: `{}` is not a whole number", clip(p.1)))),
    }
}

#[cfg(test)]
#[path = "dxf_tests.rs"]
mod tests;

/// A `TEXT`'s string without its `%%` control codes (`%%c` a diameter, `%%d` a degree, `%%p` plus
/// or minus, `%%u`/`%%o` under- and overlining).
fn text_plain(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' && chars.peek() == Some(&'%') {
            chars.next();
            match chars.next().map(|c| c.to_ascii_lowercase()) {
                Some('c') => out.push('Ø'),
                Some('d') => out.push('°'),
                Some('p') => out.push('±'),
                Some('%') => out.push('%'),
                Some('u' | 'o') | None => {}
                Some(other) => {
                    out.push_str("%%");
                    out.push(other);
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// An `MTEXT`'s string without its formatting: `\P` and `\X` break the line, `\~` is a space,
/// `{` and `}` group, `\S a^b;` stacks a fraction (`a/b`), codes with a value (`\f…;`, `\H…;`,
/// `\C…;` and the like) and the switches (`\L`, `\O`, `\K` …) are dropped, `\\`, `\{` and `\}`
/// are the characters themselves.
fn mtext_plain(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {}
            '\\' => match chars.next() {
                Some('P' | 'X' | 'n') => out.push(' '),
                Some('~') => out.push(' '),
                Some(c @ ('\\' | '{' | '}')) => out.push(c),
                Some('S') => {
                    for c in chars.by_ref() {
                        match c {
                            ';' => break,
                            '^' | '#' => out.push('/'),
                            c => out.push(c),
                        }
                    }
                }
                Some('f' | 'F' | 'H' | 'h' | 'C' | 'c' | 'T' | 't' | 'Q' | 'q' | 'W' | 'w' | 'A' | 'a' | 'p') => {
                    for c in chars.by_ref() {
                        if c == ';' {
                            break;
                        }
                    }
                }
                Some('L' | 'l' | 'O' | 'o' | 'K' | 'k') | None => {}
                Some(other) => out.push(other),
            },
            c => out.push(c),
        }
    }
    out
}
