//! The calculation lines of an archive's section drawings, and the frame–sash joints of its node
//! files (`Profili/<maker>/<system>/Nod/*.nod`): how far into a profile a light starts, and how a
//! sash sits on its frame. They set the faces and overlaps the cutting list is calculated with.
//!
//! **Calculation lines.** A section drawing marks two points on its elevation axis as attribute
//! definitions: `VC_START` and `VC_END` on a drawing whose face runs along y (the usual way, see
//! the `fpz` module), `HC_START` and `HC_END` on one drawn turned a quarter, its face along x. On
//! either axis the profile's outer edge is the extent's minimum. Measured from it, a frame's or
//! sash's start is where its light or glass begins (its bead seat or rebate floor, not its outer
//! sightline), and a mullion's two lines are where the lights on its two sides begin. So the face
//! FrameCraft calculates with is the start for frames, thresholds, sashes, door leaves and bottom
//! rails, and the distance between the two lines for mullions and transoms. Other profiles, and
//! drawings without the markers, keep their extent.
//!
//! **Node files.** A node is two or three profiles drawn together, each named by its series
//! folder and drawing (`S70\F100.DXF`) with its use code, and placed relative to the first one's
//! outer corner. For a frame (8050) or threshold (8130) and the sash (8090) or bottom rail (8120)
//! it carries, the second profile's outer edge sits `v` from the frame's outer edge along the
//! elevation axis, so the sash reaches past the light by the frame's start minus `v`: its
//! overlap, negative for a sash that sits inside the light (a flush door). A node with the first
//! profile itself moved or turned is not read. A sash takes the most common overlap of its
//! nodes on the series' default frame (a bottom rail: on the default threshold, else the frame),
//! else of all its frame nodes; overlaps outside −20 to 30 mm, or not under the sash's face, are
//! left out (they come from sliding tracks, folding doors and frames listed as sashes).
//!
//! A node file is binary: after a 17-byte header (`FILE_VERSION=` and the version), each record
//! is 343 bytes plus 400 for each extra block it counts (a u16 at byte 341). From byte 4 come
//! three profile slots of 43 bytes, a 41-byte name and a u16 use code; the places are 80-bit
//! extended floats, the first profile's at bytes 149 and 159 and the second's at 175 (through the
//! depth) and 185 (along the elevation). Everything else in a record is left alone.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use framecraft_catalog::{Role, Series};

use super::round2;
use crate::dxf;

/// A profile's calculation lines on its elevation axis, from its outer edge (mm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Calc {
    pub start: f64,
    pub end: Option<f64>,
    /// The drawing's extent along the elevation axis.
    pub extent: f64,
    /// Drawn turned a quarter (`HC_*`): the face along the drawing's x.
    pub turned: bool,
}

/// A profile by its series folder and code, both uppercase.
pub(super) type Key = (String, String);

/// Profiles' calculation lines by profile.
pub(super) type Calcs = BTreeMap<Key, Calc>;

/// What the calculation lines and node files gave, for the report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CalcCounts {
    /// Section drawings with calculation lines, and of those the ones drawn turned (`HC_*`).
    pub drawings: usize,
    pub turned: usize,
    /// Profiles that took their face from their lines.
    pub faces: usize,
    /// Node files read, and the frame–sash nodes in them.
    pub node_files: usize,
    pub joints: usize,
    /// Sashes and bottom rails given an overlap by their nodes, and of those the ones on the
    /// series' default frame or threshold.
    pub overlaps: usize,
    pub overlaps_default: usize,
}

/// The overlaps a node may give (mm): beyond them it is a sliding track, a folding door or a
/// frame listed as a sash, not a sash on its frame.
const OVERLAP: std::ops::RangeInclusive<f64> = -20.0..=30.0;
/// The most frame–sash nodes kept from one archive.
const MAX_JOINTS: usize = 200_000;
const HEADER: usize = 17;
const RECORD: usize = 343;
const BLOCK: usize = 400;
const SLOT: usize = 43;
const NAME: usize = 41;
/// Use codes of the outer member (frame, threshold) and of the inner one (sash, bottom rail).
const OUTER: [u16; 2] = [8050, 8130];
const INNER: [u16; 2] = [8090, 8120];

/// The calculation lines of a drawing whose extent is `[x0, y0, x1, y1]`; `None` without a start
/// marker. Vertical markers win over turned ones.
pub(super) fn calc_of(d: &dxf::Drawing, [x0, y0, x1, y1]: [f64; 4]) -> Option<Calc> {
    let lines = |start: &str, end: &str, axis: usize, lo: f64, hi: f64, turned: bool| {
        let at = |tag: &str| marker(d, tag).and_then(|p| p.get(axis).copied()).filter(|v| v.is_finite()).map(|v| round2(v - lo));
        Some(Calc { start: at(start)?, end: at(end), extent: round2(hi - lo), turned })
    };
    lines("VC_START", "VC_END", 1, y0, y1, false).or_else(|| lines("HC_START", "HC_END", 0, x0, x1, true))
}

/// Where the attribute `tag` (any case, any `:VALUE` after it) is.
fn marker(d: &dxf::Drawing, tag: &str) -> Option<[f64; 2]> {
    d.attributes.iter().find(|a| a.tag.split(':').next().is_some_and(|k| k.trim().eq_ignore_ascii_case(tag))).map(|a| a.at)
}

/// The frame–sash nodes of an archive's node files: by the sash's key, the frame's key and where
/// the sash's outer edge is from the frame's along the elevation axis.
#[derive(Debug, Default)]
pub(super) struct Nodes {
    joints: BTreeMap<Key, Vec<(Key, f64)>>,
    kept: usize,
    files: usize,
}

impl Nodes {
    /// Reads one node file; an error says why it is not one.
    pub(super) fn read(&mut self, bytes: &[u8]) -> Result<(), String> {
        if !bytes.starts_with(b"FILE_VERSION=") {
            return Err("not a node file".into());
        }
        self.files += 1;
        let mut at = HEADER;
        while let Some(rec) = bytes.get(at..at.saturating_add(RECORD)) {
            let extra = u16_at(rec, 341).map_or(0, usize::from);
            let end = at.saturating_add(RECORD).saturating_add(BLOCK.saturating_mul(extra));
            if end > bytes.len() {
                return Err(format!("cut short at byte {at}"));
            }
            self.take(rec);
            at = end;
        }
        Ok(())
    }

    /// Keeps a record that places a sash on its frame, the frame where it was drawn.
    fn take(&mut self, rec: &[u8]) {
        if self.kept >= MAX_JOINTS {
            return;
        }
        let (Some((outer, uo)), Some((inner, ui)), Some((third, _))) = (slot(rec, 0), slot(rec, 1), slot(rec, 2)) else { return };
        if !third.is_empty() || !OUTER.contains(&uo) || !INNER.contains(&ui) {
            return;
        }
        let (Some(fx), Some(fy), Some(v)) = (extended(rec, 149), extended(rec, 159), extended(rec, 185)) else { return };
        if fx.abs() > 1e-6 || fy.abs() > 1e-6 {
            return;
        }
        let (Some(outer), Some(inner)) = (key(&outer), key(&inner)) else { return };
        self.joints.entry(inner).or_default().push((outer, v));
        self.kept += 1;
    }
}

#[cfg(test)]
impl Nodes {
    /// The nodes kept for one sash: the frame and the sash's place on it.
    pub(super) fn places(&self, series: &str, code: &str) -> Vec<(Key, f64)> {
        self.joints.get(&(series.to_string(), code.to_string())).cloned().unwrap_or_default()
    }
}

/// Slot `i` of a record: the profile's name and its use code.
fn slot(rec: &[u8], i: usize) -> Option<(String, u16)> {
    let base = 4 + SLOT * i;
    let name: String = rec.get(base..base + NAME)?.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect();
    Some((name.trim().to_string(), u16_at(rec, base + NAME)?))
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

/// A node's profile name (`S70\F100.DXF`) as the series folder and code, uppercase.
fn key(name: &str) -> Option<Key> {
    let mut parts = name.rsplit(['\\', '/']).filter(|p| !p.trim().is_empty());
    let file = parts.next()?.trim();
    let series = parts.next()?.trim();
    let code = match file.len().checked_sub(4).and_then(|n| file.get(n..)) {
        Some(ext) if ext.eq_ignore_ascii_case(".dxf") => file.get(..file.len() - 4)?,
        _ => file,
    };
    let code = code.trim();
    (!code.is_empty()).then(|| (series.to_ascii_uppercase(), code.to_ascii_uppercase()))
}

/// An 80-bit extended float (x87, little-endian) at `at`; `None` when it is not a number a
/// drawing could hold (infinite, not a number, unnormal, or beyond the largest coordinate).
fn extended(b: &[u8], at: usize) -> Option<f64> {
    let m = u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?);
    let se = u16_at(b, at + 8)?;
    let e = i32::from(se & 0x7fff);
    if e == 0 {
        // Zero, or a denormal far below anything measured.
        return Some(0.0);
    }
    // Every normal number has the integer bit set; an all-ones exponent is infinite or NaN.
    if m >> 63 == 0 || e == 0x7fff {
        return None;
    }
    let v = (m as f64) / 2f64.powi(63) * 2f64.powi(e - 0x3fff);
    let v = if se & 0x8000 != 0 { -v } else { v };
    (v.is_finite() && v.abs() <= dxf::MAX_COORD).then_some(v)
}

/// Sets faces from the calculation lines (by the roles the profiles have by now), then sash and
/// bottom-rail overlaps from the nodes (on the series' defaults).
pub(super) fn apply(series: &mut [Series], calcs: &Calcs, nodes: &Nodes) -> CalcCounts {
    let mut counts = CalcCounts {
        drawings: calcs.len(),
        turned: calcs.values().filter(|c| c.turned).count(),
        node_files: nodes.files,
        joints: nodes.kept,
        ..CalcCounts::default()
    };
    for s in series.iter_mut() {
        let sk = s.code.to_ascii_uppercase();
        for p in &mut s.profiles {
            let Some(c) = calcs.get(&(sk.clone(), p.code.to_ascii_uppercase())) else { continue };
            let face = match p.role {
                Role::Frame | Role::Threshold | Role::Sash | Role::BottomRail => Some(c.start),
                Role::Mullion | Role::Transom => c.end.map(|e| round2((c.start - e).abs())),
                Role::Bead | Role::Other => None,
            };
            if let Some(f) = face.filter(|f| *f >= 1.0 && *f <= c.extent + 0.01) {
                p.face = f.min(c.extent);
                counts.faces += 1;
            }
        }
        let frame = (sk.clone(), s.defaults.frame.to_ascii_uppercase());
        let threshold = (sk.clone(), s.defaults.threshold.to_ascii_uppercase());
        for p in s.profiles.iter_mut().filter(|p| matches!(p.role, Role::Sash | Role::BottomRail)) {
            let Some(joints) = nodes.joints.get(&(sk.clone(), p.code.to_ascii_uppercase())) else { continue };
            let preferred = if p.role == Role::BottomRail && !threshold.1.is_empty() { &threshold } else { &frame };
            let mut all: BTreeMap<i64, usize> = BTreeMap::new();
            let mut on_default: BTreeMap<i64, usize> = BTreeMap::new();
            for (outer, v) in joints {
                let Some(start) = calcs.get(outer).map(|c| c.start) else { continue };
                let overlap = round2(start - v);
                if !OVERLAP.contains(&overlap) || overlap >= p.face {
                    continue;
                }
                let hundredths = (overlap * 100.0).round() as i64;
                *all.entry(hundredths).or_default() += 1;
                if outer == preferred {
                    *on_default.entry(hundredths).or_default() += 1;
                }
            }
            // The most common; of as common ones the smallest, a sash over its light before one inside it.
            let mode = |m: &BTreeMap<i64, usize>| m.iter().max_by_key(|&(h, n)| (*n, Reverse(h.abs()), *h)).map(|(h, _)| *h);
            let Some(h) = mode(&on_default).or_else(|| mode(&all)) else { continue };
            p.overlap = h as f64 / 100.0;
            counts.overlaps += 1;
            if !on_default.is_empty() {
                counts.overlaps_default += 1;
            }
        }
    }
    counts
}
