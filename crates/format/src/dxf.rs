//! A small reader for ASCII DXF drawings, enough for a profile's cross-section.
//!
//! Only the `ENTITIES` section is read, and in it only what a section drawing is made of: `LINE`,
//! `ARC`, `CIRCLE`, `LWPOLYLINE`, `POLYLINE`/`VERTEX`/`SEQEND`, plus `ATTDEF`/`ATTRIB` (profile
//! archives keep their data in attribute tags). Other sections and entity kinds are skipped and
//! counted. Every curve is kept as a [`Segment`]: a straight piece or a circular arc given by its
//! bulge, the tangent of a quarter of its sweep (positive counter-clockwise), the way DXF
//! polylines store arcs. [`Drawing::paths`] chains the segments into polylines.
//!
//! A drawing is hostile input: numbers are checked finite and bounded, entities and segments are
//! capped, and binary DXF is refused.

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
    /// Entities of kinds this reader does not use, by kind, counted.
    pub skipped: BTreeMap<String, usize>,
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
    let mut drawing = Drawing::default();
    let mut i = 0;
    while let Some(&(code, value)) = pairs.get(i) {
        i += 1;
        if code == 0 && value == "SECTION" && pairs.get(i) == Some(&(2, "ENTITIES")) {
            i += 1;
            i = read_entities(&pairs, i, &mut drawing)?;
        }
    }
    Ok(drawing)
}

fn clip(s: &str) -> String {
    s.chars().take(40).collect()
}

/// An open `POLYLINE`, filled by the `VERTEX` entities that follow it.
struct OpenPolyline {
    closed: bool,
    /// Mesh and polyface polylines hold no outline: their vertices are skipped.
    skip: bool,
    vertices: Vec<([f64; 2], f64)>,
    mirrored: bool,
}

/// Read entities from `pairs[i..]` up to `ENDSEC`; returns where reading stopped.
fn read_entities(pairs: &[(i32, &str)], mut i: usize, d: &mut Drawing) -> Result<usize, FormatError> {
    let mut entities = 0usize;
    let mut poly: Option<OpenPolyline> = None;
    while let Some(&(code, kind)) = pairs.get(i) {
        i += 1;
        if code != 0 {
            continue;
        }
        if kind == "ENDSEC" {
            break;
        }
        let start = i;
        while pairs.get(i).is_some_and(|p| p.0 != 0) {
            i += 1;
        }
        let groups = pairs.get(start..i).unwrap_or_default();
        entities += 1;
        if entities > MAX_ENTITIES {
            return Err(FormatError::Corrupt(format!("the drawing has more than {MAX_ENTITIES} entities")));
        }
        match kind {
            "LINE" => {
                let a = [num(groups, 10)?, num(groups, 20)?];
                let b = [num(groups, 11)?, num(groups, 21)?];
                push(d, Segment { a, b, bulge: 0.0 })?;
            }
            "ARC" => {
                let (c, r) = ([num(groups, 10)?, num(groups, 20)?], num(groups, 40)?);
                let (s, e) = (num(groups, 50)?.to_radians(), num(groups, 51)?.to_radians());
                let mut sweep = (e - s).rem_euclid(TAU);
                if sweep < 1e-9 {
                    sweep = TAU;
                }
                arc(d, c, r, s, sweep, mirrored(groups)?)?;
            }
            "CIRCLE" => {
                let (c, r) = ([num(groups, 10)?, num(groups, 20)?], num(groups, 40)?);
                arc(d, c, r, 0.0, TAU, mirrored(groups)?)?;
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
                polyline(d, &vertices, flags & 1 != 0, mirrored(groups)?)?;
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
                    polyline(d, &p.vertices, p.closed, p.mirrored)?;
                }
            }
            "ATTDEF" | "ATTRIB" => {
                let text = |c: i32| groups.iter().find(|p| p.0 == c).map(|p| p.1.chars().take(1000).collect::<String>()).unwrap_or_default();
                let at = [opt(groups, 10)?.unwrap_or(0.0), opt(groups, 20)?.unwrap_or(0.0)];
                d.attributes.push(Attribute { tag: text(2), text: text(1), at });
            }
            other => {
                let name: String = other.chars().take(32).collect();
                *d.skipped.entry(name).or_default() += 1;
            }
        }
    }
    if let Some(p) = poly.take() {
        polyline(d, &p.vertices, p.closed, p.mirrored)?;
    }
    Ok(i)
}

fn push(d: &mut Drawing, s: Segment) -> Result<(), FormatError> {
    if d.segments.len() >= MAX_SEGMENTS {
        return Err(FormatError::Corrupt(format!("the drawing has more than {MAX_SEGMENTS} segments")));
    }
    d.segments.push(s);
    Ok(())
}

/// An arc of `sweep` (radians, counter-clockwise in its own coordinates) from `start`, in pieces
/// of at most half a turn. `mirrored`: the entity's extrusion points down, so its x is flipped.
fn arc(d: &mut Drawing, c: [f64; 2], r: f64, start: f64, sweep: f64, mirrored: bool) -> Result<(), FormatError> {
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
        push(d, if mirrored { mirror(s) } else { s })?;
    }
    Ok(())
}

fn polyline(d: &mut Drawing, v: &[([f64; 2], f64)], closed: bool, mirrored: bool) -> Result<(), FormatError> {
    let mut add = |a: ([f64; 2], f64), b: [f64; 2]| {
        let s = Segment { a: a.0, b, bulge: a.1 };
        push(d, if mirrored { mirror(s) } else { s })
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
