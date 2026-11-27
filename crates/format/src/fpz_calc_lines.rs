//! The calculation lines of an archive's section drawings, and the nodes of its node files
//! (`Profili/<maker>/<system>/Nod/*.nod`): how far into a profile a light starts, how a sash sits
//! on its frame, where the glass stops and how far a mullion reaches into the frame. They set the
//! faces, overlaps, glass bites and engagements the cutting list is calculated with.
//!
//! **Calculation lines.** A section drawing marks two points on its elevation axis as attribute
//! definitions: `VC_START` and `VC_END` on a drawing whose face runs along y (the usual way, see
//! the `fpz` module), `HC_START` and `HC_END` on one drawn turned a quarter, its face along x. On
//! either axis the profile's outer edge is the extent's minimum. Measured from it, a frame's or
//! sash's start is where its light or glass begins (its bead seat or rebate floor, not its outer
//! sightline), and a mullion's two lines are where the lights on its two sides begin. So the face
//! FrameCraft calculates with is the start for frames, thresholds, sashes, door leaves and bottom
//! rails, and the distance between the two lines for mullions and transoms. Other profiles, and
//! drawings without the markers, keep their extent. A bead's two lines are its two sides: its end
//! on the profile it is clipped to, its start where the glass is held.
//!
//! **Node files.** A node is two or three profiles drawn together, each named by its series
//! folder and drawing (`S70\F100.DXF`) with its use code, and placed relative to the first one's
//! outer corner. Only nodes of two profiles, the first one where it was drawn along the elevation
//! axis, are read:
//!
//! - A frame (8050) or threshold (8130) and the sash (8090) or bottom rail (8120) it carries,
//!   with the frame not moved through the depth either: the sash's outer edge sits `v` from the
//!   frame's outer edge along the elevation axis, so the sash reaches past the light by the
//!   frame's start minus `v`, its overlap; negative for a sash that sits inside the light (a
//!   flush door). Overlaps outside −20 to 30 mm, or not under the sash's face, are left out (they
//!   come from sliding tracks, folding doors and frames listed as sashes).
//! - A frame or threshold and a mullion (8060) or transom (8070) butting against it: the bar's
//!   end sits `v` from the frame's outer edge, so it reaches into the frame by the frame's start
//!   minus `v`, its engagement (−10 to 20 mm kept).
//! - A frame, threshold, sash, bottom rail, mullion or transom and a glazing bead (8180, 8270) on
//!   it, and a bead and the glass (8510) or panel (8500) it holds: each gives how far the second
//!   profile's end line is from the first one's start line. From the profile's start to its
//!   bead's end, across the bead to its start, then to the glass's edge, is how far in front of
//!   the line the profile's face ends at the glass stops: 5 to 9.5 mm on the public series. It is
//!   kept as a negative glass bite, −5 to 20 mm of it read (a bead drawn on another face of the
//!   profile is further away).
//!
//! Each profile takes the most common value of its nodes: a sash's overlap and a bar's engagement
//! on the series' default frame (a bottom rail's: on the default threshold, else the frame), else
//! of all its nodes; a profile's glass place over all its beads, each bead's glass at its most
//! common place.
//!
//! A node file is binary: after a 17-byte header (`FILE_VERSION=` and the version), each record
//! is 343 bytes plus 400 for each extra block it counts (a u16 at byte 341). From byte 4 come
//! three profile slots of 43 bytes, a 41-byte name and a u16 use code; the places are 80-bit
//! extended floats, the first profile's at bytes 149 (through the depth) and 159 (along the
//! elevation), the second's at 175 and 185, and at 221 how far the second's end line is from the
//! first one's start line along the elevation. Everything else in a record is left alone.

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
    /// Profile–bead and bead–glass nodes read, and the profiles given their glass's place by them.
    pub glass_nodes: usize,
    pub glass_bites: usize,
    /// Frame–mullion and frame–transom nodes read, the mullions and transoms given how far they
    /// reach into the frame by them, and of those the ones on the series' default frame or
    /// threshold.
    pub divider_nodes: usize,
    pub engagements: usize,
    pub engagements_default: usize,
}

/// The overlaps a node may give (mm): beyond them it is a sliding track, a folding door or a
/// frame listed as a sash, not a sash on its frame.
const OVERLAP: std::ops::RangeInclusive<f64> = -20.0..=30.0;
/// How far in front of its profile's start line the glass's edge may be (mm): beyond it the bead
/// is drawn on another face of the profile (a bead on a door's panel, a second glazing).
const GLASS_PLACE: std::ops::RangeInclusive<f64> = -5.0..=20.0;
/// How far a mullion or transom may reach into its frame (mm): beyond it the node is of a
/// coupling or a bar on another face.
const REACH: std::ops::RangeInclusive<f64> = -10.0..=20.0;
/// The most nodes kept from one archive.
const MAX_NODES: usize = 200_000;
const HEADER: usize = 17;
const RECORD: usize = 343;
const BLOCK: usize = 400;
const SLOT: usize = 43;
const NAME: usize = 41;
/// Use codes of the outer member (frame, threshold), of the inner one (sash, bottom rail), of
/// mullions and transoms, of glazing beads and of what they hold (glass, panel), and of every
/// profile a bead goes on.
const OUTER: [u16; 2] = [8050, 8130];
const INNER: [u16; 2] = [8090, 8120];
const DIVIDERS: [u16; 2] = [8060, 8070];
const BEADS: [u16; 2] = [8180, 8270];
const INFILLS: [u16; 2] = [8510, 8500];
const HOLDERS: [u16; 6] = [8050, 8130, 8090, 8120, 8060, 8070];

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

/// What an archive's node files give, by the second profile's key (glass: by its bead's).
#[derive(Debug, Default)]
pub(super) struct Nodes {
    /// By sash: the frame, and where the sash's outer edge is from the frame's along the
    /// elevation axis.
    joints: BTreeMap<Key, Vec<(Key, f64)>>,
    /// By mullion or transom: the frame, and where the bar's end is from the frame's outer edge.
    reach: BTreeMap<Key, Vec<(Key, f64)>>,
    /// By profile: the bead, and where its end line is from the profile's start line.
    beads: BTreeMap<Key, Vec<(Key, f64)>>,
    /// By bead: where the glass's edge is from the bead's start line.
    seats: BTreeMap<Key, Vec<f64>>,
    sash_nodes: usize,
    divider_nodes: usize,
    glass_nodes: usize,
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

    /// Keeps a record of two profiles the first one drawn where it is (not moved along the
    /// elevation axis): a sash on its frame (not moved through the depth either), a mullion or
    /// transom on its frame, a bead on the profile holding it, or glass in its bead.
    fn take(&mut self, rec: &[u8]) {
        if self.kept() >= MAX_NODES {
            return;
        }
        let (Some((a, ua)), Some((b, ub)), Some((third, _))) = (slot(rec, 0), slot(rec, 1), slot(rec, 2)) else { return };
        if !third.is_empty() {
            return;
        }
        let (Some(depth), Some(along)) = (extended(rec, 149), extended(rec, 159)) else { return };
        if along.abs() > 1e-6 {
            return;
        }
        let (Some(a), Some(b)) = (key(&a), key(&b)) else { return };
        // The second profile's place along the elevation axis, and how far its end line is from
        // the first one's start line.
        let (place, result) = (extended(rec, 185), extended(rec, 221));
        match (place, result) {
            (Some(v), _) if OUTER.contains(&ua) && INNER.contains(&ub) && depth.abs() <= 1e-6 => {
                self.joints.entry(b).or_default().push((a, v));
                self.sash_nodes += 1;
            }
            (Some(v), _) if OUTER.contains(&ua) && DIVIDERS.contains(&ub) => {
                self.reach.entry(b).or_default().push((a, v));
                self.divider_nodes += 1;
            }
            (_, Some(v)) if BEADS.contains(&ua) && INFILLS.contains(&ub) => {
                self.seats.entry(a).or_default().push(v);
                self.glass_nodes += 1;
            }
            (_, Some(v)) if HOLDERS.contains(&ua) && BEADS.contains(&ub) => {
                self.beads.entry(a).or_default().push((b, v));
                self.glass_nodes += 1;
            }
            _ => {}
        }
    }

    fn kept(&self) -> usize {
        self.sash_nodes + self.divider_nodes + self.glass_nodes
    }
}

#[cfg(test)]
impl Nodes {
    /// The nodes kept for one sash: the frame and the sash's place on it.
    pub(super) fn places(&self, series: &str, code: &str) -> Vec<(Key, f64)> {
        self.joints.get(&(series.to_string(), code.to_string())).cloned().unwrap_or_default()
    }

    /// The beads kept for one profile, and where each one's end line is from its start line.
    pub(super) fn bead_places(&self, series: &str, code: &str) -> Vec<(Key, f64)> {
        self.beads.get(&(series.to_string(), code.to_string())).cloned().unwrap_or_default()
    }

    /// Where the glass is from one bead's start line, node by node.
    pub(super) fn seat_places(&self, series: &str, code: &str) -> Vec<f64> {
        self.seats.get(&(series.to_string(), code.to_string())).cloned().unwrap_or_default()
    }

    /// The frames kept for one mullion or transom, and where its end is on each.
    pub(super) fn reaches(&self, series: &str, code: &str) -> Vec<(Key, f64)> {
        self.reach.get(&(series.to_string(), code.to_string())).cloned().unwrap_or_default()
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
pub(super) fn key(name: &str) -> Option<Key> {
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
/// bottom-rail overlaps, glass places and mullion and transom reaches from the nodes (on the
/// series' defaults).
pub(super) fn apply(series: &mut [Series], calcs: &Calcs, nodes: &Nodes) -> CalcCounts {
    let mut counts = CalcCounts {
        drawings: calcs.len(),
        turned: calcs.values().filter(|c| c.turned).count(),
        node_files: nodes.files,
        joints: nodes.sash_nodes,
        glass_nodes: nodes.glass_nodes,
        divider_nodes: nodes.divider_nodes,
        ..CalcCounts::default()
    };
    // Where each bead's glass is, most often, from the bead's start line.
    let seats: BTreeMap<&Key, f64> = nodes.seats.iter().filter_map(|(bead, v)| mode(&tally(v.iter().copied())).map(|m| (bead, m))).collect();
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
            let face = p.face;
            let overlaps = joints.iter().filter_map(|(outer, v)| {
                let overlap = round2(calcs.get(outer)?.start - v);
                (OVERLAP.contains(&overlap) && overlap < face).then_some((outer == preferred, overlap))
            });
            let Some((h, on_default)) = preferring(overlaps) else { continue };
            p.overlap = h;
            counts.overlaps += 1;
            counts.overlaps_default += usize::from(on_default);
        }
        for p in s.profiles.iter_mut().filter(|p| !matches!(p.role, Role::Bead | Role::Other)) {
            let Some(beads) = nodes.beads.get(&(sk.clone(), p.code.to_ascii_uppercase())) else { continue };
            // The glass's edge from the profile's start line: to the bead's end line, across the
            // bead to its start line, then to the glass.
            let places = beads.iter().filter_map(|(bead, to_bead)| {
                let c = calcs.get(bead)?;
                let place = round2(to_bead + (c.start - c.end?) + seats.get(bead)?);
                GLASS_PLACE.contains(&place).then_some(place)
            });
            let Some(place) = mode(&tally(places)) else { continue };
            // The face ends at the start line, so the glass stops short of it: a negative bite.
            p.glass_bite = round2(-place);
            counts.glass_bites += 1;
        }
        for p in s.profiles.iter_mut().filter(|p| matches!(p.role, Role::Mullion | Role::Transom)) {
            let Some(ends) = nodes.reach.get(&(sk.clone(), p.code.to_ascii_uppercase())) else { continue };
            let reaches = ends.iter().filter_map(|(outer, v)| {
                let reach = round2(calcs.get(outer)?.start - v);
                REACH.contains(&reach).then_some((outer == &frame || outer == &threshold, reach))
            });
            let Some((reach, on_default)) = preferring(reaches) else { continue };
            p.engagement = reach;
            counts.engagements += 1;
            counts.engagements_default += usize::from(on_default);
        }
    }
    counts
}

/// Values in hundredths of a millimetre, counted.
fn tally(values: impl IntoIterator<Item = f64>) -> BTreeMap<i64, usize> {
    let mut m = BTreeMap::new();
    for v in values {
        *m.entry((v * 100.0).round() as i64).or_default() += 1;
    }
    m
}

/// The most common value; of as common ones the smallest, a positive one first (a sash over its
/// light before one inside it).
fn mode(m: &BTreeMap<i64, usize>) -> Option<f64> {
    m.iter().max_by_key(|&(h, n)| (*n, Reverse(h.abs()), *h)).map(|(h, _)| *h as f64 / 100.0)
}

/// The most common of the values marked preferred (on the series' default frame), else of all
/// of them, and whether it came from the preferred ones.
fn preferring(values: impl IntoIterator<Item = (bool, f64)>) -> Option<(f64, bool)> {
    let (preferred, all): (Vec<_>, Vec<_>) = values.into_iter().partition(|(p, _)| *p);
    let preferred = mode(&tally(preferred.into_iter().map(|(_, v)| v)));
    match preferred {
        Some(v) => Some((v, true)),
        None => mode(&tally(all.into_iter().map(|(_, v)| v))).map(|v| (v, false)),
    }
}
