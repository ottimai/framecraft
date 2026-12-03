//! The calculation lines of an archive's section drawings, and the nodes of its node files
//! (`Profili/<maker>/<system>/Nod/*.nod`): how far into a profile a light starts, how a sash sits
//! on its frame, where the glass stops and how far a mullion reaches into the frame. They set the
//! faces, overlaps, glass bites and engagements the cutting list is calculated with.
//!
//! **Calculation lines.** A section drawing marks two points on its elevation axis as attribute
//! definitions: `VC_START` and `VC_END` on a drawing whose face runs along y (the usual way, see
//! the `fpz` module), `HC_START` and `HC_END` on one drawn turned a quarter, its face along x.
//! Three more attribute definitions are the drawing's local frame: `FP_LCS_ORIG` the profile's
//! outer corner, `FP_LCS_INTERN` a point from it towards the light, `FP_LCS_HOT` one from it
//! towards the inside of the building. The outer edge is the extent's side the origin is on when
//! `FP_LCS_INTERN` runs along the elevation axis from it, else the extent's minimum; the depth
//! runs the way `FP_LCS_HOT` points along the other axis, else from the minimum. Most drawings
//! have their origin at the extent's minimum, but about one in fourteen has it at the maximum
//! (2,047 of 29,098 over 20 public archives, 1,193 of them turned), and the node files place
//! their profiles from that corner. Measured from the outer edge, a frame's or
//! sash's start is where its light or glass begins (its bead seat or rebate floor, not its outer
//! sightline), and a mullion's two lines are where the lights on its two sides begin. So the face
//! FrameCraft calculates with is the start for frames, thresholds, sashes, door leaves and bottom
//! rails, and the distance between the two lines for mullions and transoms. Other profiles, and
//! drawings without the markers, keep their extent. A bead's two lines are its two sides: its end
//! on the profile it is clipped to, its start where the glass is held.
//!
//! A frame's or threshold's end line is where the window is measured. For most it is the outer
//! edge, but a Z frame's wing, lapping the wall round the opening, lies outside it: the profile's
//! wing, by which the frame is cut longer at each end. FP Pro's style sections show it. In 145 of
//! the 149 one-light styles of seven archives whose frame has its end line off the edge, the
//! window's size is the section's box less the two end lines; for the 215 whose frame has it on
//! the edge, the size is the box.
//!
//! **Node files.** A node is two or three profiles drawn together, each named by its series
//! folder and drawing (`S70\F100.DXF`) with its use code, and placed relative to the first one's
//! outer corner. Only nodes of two profiles, the first one where it was drawn along the elevation
//! axis, are read:
//!
//! - A frame (8050) or threshold (8130) and the sash (8090) or bottom rail (8120) it carries:
//!   the sash's outer edge sits `v` from the frame's outer edge along the elevation axis, so the
//!   sash reaches past the light by the frame's start minus `v`, its overlap; negative for a sash
//!   that sits inside the light (a flush door). Where the two sit through the depth does not
//!   change it: an outward-opening sash is drawn with the frame moved through the depth, and
//!   some series draw both profiles moved. Those nodes count only for a sash without a usable
//!   node as drawn, as some are drawn loosely. Overlaps outside −20 to 30 mm, or not under the sash's face, are left out (they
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
//! - Two sashes (8090 both) meeting where a two-sash window has no mullion, one of them drawn
//!   mirrored (byte 147 set for the first, 173 for the second): the clear gap between their
//!   meeting edges is the second's place along the elevation axis less the first's when the first
//!   is mirrored, the first's less the second's when the second is. With a third profile (use 0
//!   or 1) and the same sash twice, the third is the cover closing the gap; without one, the
//!   first is the rebated meeting stile the second (the series' sash) closes against.
//!
//! Each profile takes the most common value of its nodes: a sash's overlap and a bar's engagement
//! on the series' default frame (a bottom rail's: on the default threshold, else the frame), else
//! of all its nodes; a profile's glass place over all its beads, each bead's glass at its most
//! common place; a sash's cover and rebated stile the most common of each with its gap, from the
//! profiles of its own series folder first, of as common ones the smaller gap.
//!
//! A node file is binary: after a 17-byte header (`FILE_VERSION=` and the version), each record
//! is 343 bytes plus 400 for each extra block it counts (a u16 at byte 341). From byte 4 come
//! three profile slots of 43 bytes, a 41-byte name and a u16 use code; the places are 80-bit
//! extended floats, the first profile's at bytes 149 (through the depth) and 159 (along the
//! elevation), the second's at 175 and 185, and at 221 how far the second's end line is from the
//! first one's start line along the elevation. Everything else in a record is left alone.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use framecraft_catalog::{BeadPlace, GlassSeat, MAX_GLASS_SEATS, MeetingRule, Profile, Role, Series};
use framecraft_geom::MeetingKind;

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
    /// The outer edge at the extent's maximum along the elevation axis, and the depth running
    /// from the maximum of the other axis: the drawing's local frame (`FP_LCS_*`) says so.
    pub face_from_max: bool,
    pub depth_from_max: bool,
}

/// A profile by its series folder and code, both uppercase.
pub(super) type Key = (String, String);

/// Profiles' calculation lines by profile.
pub(super) type Calcs = BTreeMap<Key, Calc>;

/// What the calculation lines and node files gave, for the report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CalcCounts {
    /// Section drawings with calculation lines, of those the ones drawn turned (`HC_*`), and the
    /// ones whose local frame puts the outer edge at the extent's maximum.
    pub drawings: usize,
    pub turned: usize,
    pub from_max: usize,
    /// Profiles that took their face from their lines.
    pub faces: usize,
    /// Frames and thresholds that took a wing: their end line off the outer edge.
    pub wings: usize,
    /// Node files read, and the frame–sash nodes in them.
    pub node_files: usize,
    pub joints: usize,
    /// Sashes and bottom rails given an overlap by their nodes, and of those the ones on the
    /// series' default frame or threshold.
    pub overlaps: usize,
    pub overlaps_default: usize,
    /// Profile–bead, bead–glass and profile–glass nodes read, and the profiles given their glass's
    /// place by them.
    pub glass_nodes: usize,
    pub glass_bites: usize,
    /// Beads given where they seat each glass by their nodes.
    pub glass_seats: usize,
    /// Frame–mullion and frame–transom nodes read, the mullions and transoms given how far they
    /// reach into the frame by them, and of those the ones on the series' default frame or
    /// threshold.
    pub divider_nodes: usize,
    pub engagements: usize,
    pub engagements_default: usize,
    /// Sash–sash nodes read (two leaves meeting with no mullion), and the meeting rules made from
    /// them.
    pub meeting_nodes: usize,
    pub meetings: usize,
}

/// The overlaps a node may give (mm): beyond them it is a sliding track, a folding door or a
/// frame listed as a sash, not a sash on its frame.
const OVERLAP: std::ops::RangeInclusive<f64> = -20.0..=30.0;
/// How far in front of its profile's start line the glass's edge may be (mm): beyond it the bead
/// is drawn on another face of the profile (a bead on a door's panel, a second glazing).
const GLASS_PLACE: std::ops::RangeInclusive<f64> = -5.0..=GLASS_SHORT;
/// How far short of its profile's start line the glass's edge may stop (mm).
const GLASS_SHORT: f64 = 20.0;
/// The wings a frame's end line may give (mm): under half a millimetre is its outer edge.
const WING: std::ops::RangeInclusive<f64> = 0.5..=150.0;
/// How far a mullion or transom may reach into its frame (mm): beyond it the node is of a
/// coupling or a bar on another face.
const REACH: std::ops::RangeInclusive<f64> = -10.0..=20.0;
/// The clear gaps a meeting node may give between two leaves (mm).
const MEETING_GAP: std::ops::RangeInclusive<f64> = -100.0..=100.0;
/// How far off its holder's start line a bead's end line may be drawn and still be on it (mm).
const BEAD_ON_LINE: f64 = 0.5;
/// The most nodes kept from one archive.
const MAX_NODES: usize = 200_000;
/// How near the extent's side a local frame's origin must be to be the profile's outer edge (mm).
const EDGE: f64 = 0.05;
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
const SASH: u16 = 8090;

/// The calculation lines of a drawing whose extent is `[x0, y0, x1, y1]`; `None` without a start
/// marker. Vertical markers win over turned ones.
pub(super) fn calc_of(d: &dxf::Drawing, [x0, y0, x1, y1]: [f64; 4]) -> Option<Calc> {
    let lines = |start: &str, end: &str, turned: bool| {
        let (lo, hi) = if turned { (x0, x1) } else { (y0, y1) };
        let (face_from_max, depth_from_max) = frame(d, turned, hi);
        let at = |tag: &str| {
            let [x, y] = marker(d, tag)?;
            let v = Some(if turned { x } else { y }).filter(|v| v.is_finite())?;
            Some(round2(if face_from_max { hi - v } else { v - lo }))
        };
        Some(Calc { start: at(start)?, end: at(end), extent: round2(hi - lo), turned, face_from_max, depth_from_max })
    };
    lines("VC_START", "VC_END", false).or_else(|| lines("HC_START", "HC_END", true))
}

/// Which way a drawing's local frame runs, its elevation along x when `turned` (else along y) up
/// to `hi`: the outer edge at `hi` (the origin there, the light towards the minimum), and the
/// depth from the other axis's maximum (the inside towards its minimum). Without the frame, or
/// with one that does not run along the drawing's axes, both from the minimum.
fn frame(d: &dxf::Drawing, turned: bool, hi: f64) -> (bool, bool) {
    let (Some(o), Some(i), Some(h)) = (marker(d, "FP_LCS_ORIG"), marker(d, "FP_LCS_INTERN"), marker(d, "FP_LCS_HOT")) else {
        return (false, false);
    };
    // A point's offset from the origin along the elevation axis, and across it.
    let split = |p: [f64; 2]| {
        let (dx, dy) = (p[0] - o[0], p[1] - o[1]);
        if turned { (dx, dy) } else { (dy, dx) }
    };
    let ((intern, off), (across, hot)) = (split(i), split(h));
    let on_axis = |v: f64, off: f64| v.is_finite() && off.is_finite() && v.abs() > 1e-6 && off.abs() <= 1e-6;
    let origin = if turned { o[0] } else { o[1] };
    let face_from_max = on_axis(intern, off) && intern < 0.0 && (origin - hi).abs() <= EDGE;
    let depth_from_max = on_axis(hot, across) && hot < 0.0;
    (face_from_max, depth_from_max)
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
    /// The same with the frame moved through the depth (an outward-opening sash).
    deep_joints: BTreeMap<Key, Vec<(Key, f64)>>,
    /// By mullion or transom: the frame, and where the bar's end is from the frame's outer edge.
    reach: BTreeMap<Key, Vec<(Key, f64)>>,
    /// By profile: the bead, and where its end line is from the profile's start line.
    beads: BTreeMap<Key, Vec<(Key, f64)>>,
    /// By bead: the glass (its code), and where the glass's edge is from the bead's start line,
    /// in file order.
    seats: BTreeMap<Key, Vec<(String, f64)>>,
    /// By profile holding its glass with no bead (a slide-in sash): the glass (its code), and
    /// where the glass's edge is from the profile's start line, in file order.
    glazed: BTreeMap<Key, Vec<(String, f64)>>,
    /// By sash: the cover closing the gap between two of its leaves, and the gap.
    covers: BTreeMap<Key, Vec<(Key, f64)>>,
    /// By sash: the rebated meeting stile it closes against, and the gap between them.
    rebated: BTreeMap<Key, Vec<(Key, f64)>>,
    sash_nodes: usize,
    meeting_nodes: usize,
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

    /// Keeps a record of two profiles the first one drawn where it is along the elevation axis
    /// (it may be moved through the depth): a sash on its frame, a mullion or transom on its
    /// frame, a bead on the profile holding it, or glass in its bead or in the profile holding it.
    fn take(&mut self, rec: &[u8]) {
        if self.kept() >= MAX_NODES {
            return;
        }
        let (Some((a, ua)), Some((b, ub)), Some((third, uc))) = (slot(rec, 0), slot(rec, 1), slot(rec, 2)) else { return };
        if ua == SASH && ub == SASH {
            return self.take_meeting(rec, &a, &b, &third, uc);
        }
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
            (Some(v), _) if OUTER.contains(&ua) && INNER.contains(&ub) => {
                let joints = if depth.abs() <= 1e-6 { &mut self.joints } else { &mut self.deep_joints };
                joints.entry(b).or_default().push((a, v));
                self.sash_nodes += 1;
            }
            (Some(v), _) if OUTER.contains(&ua) && DIVIDERS.contains(&ub) => {
                self.reach.entry(b).or_default().push((a, v));
                self.divider_nodes += 1;
            }
            (_, Some(v)) if BEADS.contains(&ua) && INFILLS.contains(&ub) => {
                self.seats.entry(a).or_default().push((b.1, v));
                self.glass_nodes += 1;
            }
            (_, Some(v)) if HOLDERS.contains(&ua) && BEADS.contains(&ub) => {
                self.beads.entry(a).or_default().push((b, v));
                self.glass_nodes += 1;
            }
            (_, Some(v)) if HOLDERS.contains(&ua) && INFILLS.contains(&ub) => {
                self.glazed.entry(a).or_default().push((b.1, v));
                self.glass_nodes += 1;
            }
            _ => {}
        }
    }

    /// Keeps a record of two leaves meeting, one drawn mirrored: the cover between two leaves
    /// of one sash, or the rebated stile (the first) a sash (the second) closes against.
    fn take_meeting(&mut self, rec: &[u8], a: &str, b: &str, third: &str, third_use: u16) {
        let (Some(&fa), Some(&fb), Some(pa), Some(pb)) = (rec.get(147), rec.get(173), extended(rec, 159), extended(rec, 185)) else { return };
        let gap = match (fa, fb) {
            (1, 0) => round2(pb - pa),
            (0, 1) => round2(pa - pb),
            _ => return,
        };
        let (Some(ka), Some(kb)) = (key(a), key(b)) else { return };
        if !MEETING_GAP.contains(&gap) {
            return;
        }
        if third.is_empty() {
            if ka != kb {
                self.rebated.entry(kb).or_default().push((ka, gap));
                self.meeting_nodes += 1;
            }
        } else if ka == kb && third_use <= 1 {
            let Some(kc) = key(third) else { return };
            self.covers.entry(ka).or_default().push((kc, gap));
            self.meeting_nodes += 1;
        }
    }

    fn kept(&self) -> usize {
        self.sash_nodes + self.divider_nodes + self.glass_nodes + self.meeting_nodes
    }
}

#[cfg(test)]
impl Nodes {
    /// The nodes kept for one sash: the frame and the sash's place on it.
    pub(super) fn places(&self, series: &str, code: &str) -> Vec<(Key, f64)> {
        self.joints.get(&(series.to_string(), code.to_string())).cloned().unwrap_or_default()
    }

    /// The same, from the nodes with the frame moved through the depth.
    pub(super) fn deep_places(&self, series: &str, code: &str) -> Vec<(Key, f64)> {
        self.deep_joints.get(&(series.to_string(), code.to_string())).cloned().unwrap_or_default()
    }

    /// The beads kept for one profile, and where each one's end line is from its start line.
    pub(super) fn bead_places(&self, series: &str, code: &str) -> Vec<(Key, f64)> {
        self.beads.get(&(series.to_string(), code.to_string())).cloned().unwrap_or_default()
    }

    /// Where the glass is from one bead's start line, node by node.
    pub(super) fn seat_places(&self, series: &str, code: &str) -> Vec<f64> {
        self.seats.get(&(series.to_string(), code.to_string())).into_iter().flatten().map(|(_, v)| *v).collect()
    }

    /// The frames kept for one mullion or transom, and where its end is on each.
    pub(super) fn reaches(&self, series: &str, code: &str) -> Vec<(Key, f64)> {
        self.reach.get(&(series.to_string(), code.to_string())).cloned().unwrap_or_default()
    }

    /// The covers kept for one sash, with the gap each leaves, and its rebated stiles.
    pub(super) fn meetings(&self, series: &str, code: &str) -> (Vec<Gapped>, Vec<Gapped>) {
        let k = (series.to_string(), code.to_string());
        (self.covers.get(&k).cloned().unwrap_or_default(), self.rebated.get(&k).cloned().unwrap_or_default())
    }
}

/// A profile kept for a sash's meeting, with the gap it leaves between the leaves.
#[cfg(test)]
type Gapped = (Key, f64);

/// Slot `i` of a record: the profile's name and its use code.
fn slot(rec: &[u8], i: usize) -> Option<(String, u16)> {
    let base = 4 + SLOT * i;
    let name: String = rec.get(base..base + NAME)?.iter().take_while(|&&c| c != 0).map(|&c| char::from(c)).collect();
    Some((name.trim().to_string(), u16_at(rec, base + NAME)?))
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

/// A glass's thickness (mm) from its code in the incumbent's glass archive, 0 when the code does
/// not say: `24MM`, `R30_6_18_6` (30), or the panes and gaps (`6_12_6`, 24), where a laminated
/// pane is written with its two sheets (`33` for 3 + 3).
pub(super) fn glass_thickness(code: &str) -> f64 {
    // No glazing is thicker than this: a code reading more names something else.
    let t = read_thickness(code);
    if (0.0..=MAX_GLASS_MM).contains(&t) { t } else { 0.0 }
}

/// The most a glass may be thick (mm), read from its code.
const MAX_GLASS_MM: f64 = 100.0;

fn read_thickness(code: &str) -> f64 {
    let code = code.trim().to_ascii_uppercase();
    let number = |s: &str| (!s.is_empty() && s.len() <= 3 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<f64>().ok()).flatten();
    if let Some(n) = code.strip_suffix("MM").and_then(number) {
        return n;
    }
    if let Some(n) = code.strip_prefix('R').and_then(|r| r.split_once('_')).and_then(|(n, _)| number(n)) {
        return n;
    }
    let parts: Option<Vec<f64>> = code
        .split('_')
        .map(|p| {
            let b = p.as_bytes();
            match b {
                [x, y] if x == y => number(p).map(|_| f64::from(2 * (x - b'0'))),
                _ => number(p),
            }
        })
        .collect();
    parts.map_or(0.0, |v| v.iter().sum::<f64>())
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

/// Sets `p`'s face from its calculation lines `c`, by the role it has by now, and a frame's wing:
/// whether each was set.
pub(super) fn face_from(p: &mut Profile, c: &Calc) -> (bool, bool) {
    let face = match p.role {
        Role::Frame | Role::Threshold | Role::Sash | Role::BottomRail => Some(c.start),
        Role::Mullion | Role::Transom => c.end.map(|e| round2((c.start - e).abs())),
        Role::Bead | Role::Other => None,
    };
    let face = face.filter(|f| *f >= 1.0 && *f <= c.extent + 0.01).inspect(|f| p.face = f.min(c.extent)).is_some();
    // A frame's end line is where the window is measured: a Z frame's wing lies outside it.
    let wing = (matches!(p.role, Role::Frame | Role::Threshold)
        && c.end.map(round2).filter(|e| WING.contains(e) && *e <= p.face - 1.0).inspect(|w| p.wing = *w).is_some());
    (face, wing)
}

/// Sets faces from the calculation lines (by the roles the profiles have by now), then sash and
/// bottom-rail overlaps, glass places and mullion and transom reaches from the nodes (on the
/// series' defaults).
pub(super) fn apply(series: &mut [Series], calcs: &Calcs, nodes: &Nodes) -> CalcCounts {
    let mut counts = CalcCounts {
        drawings: calcs.len(),
        turned: calcs.values().filter(|c| c.turned).count(),
        from_max: calcs.values().filter(|c| c.face_from_max).count(),
        node_files: nodes.files,
        joints: nodes.sash_nodes,
        glass_nodes: nodes.glass_nodes,
        divider_nodes: nodes.divider_nodes,
        meeting_nodes: nodes.meeting_nodes,
        ..CalcCounts::default()
    };
    // Where each bead's glass is, most often, from the bead's start line.
    let seats: BTreeMap<&Key, f64> = nodes.seats.iter().filter_map(|(bead, v)| mode(&tally(v.iter().map(|(_, s)| *s))).map(|m| (bead, m))).collect();
    // Each bead's seats glass by glass, by its code: the first node of a glass that gives one (a
    // seat of exactly 0 is a node never calculated).
    let mut glass_seats: BTreeMap<&str, Vec<GlassSeat>> = BTreeMap::new();
    for ((_, code), v) in &nodes.seats {
        let list = glass_seats.entry(code.as_str()).or_default();
        for (glass, seat) in v {
            if *seat != 0.0 && list.len() < MAX_GLASS_SEATS && !list.iter().any(|g| &g.glass == glass) {
                list.push(GlassSeat { glass: glass.clone(), thickness: glass_thickness(glass), seat: round2(*seat) });
            }
        }
    }
    for s in series.iter_mut() {
        let sk = s.code.to_ascii_uppercase();
        for p in &mut s.profiles {
            let Some(c) = calcs.get(&(sk.clone(), p.code.to_ascii_uppercase())) else { continue };
            let (face, wing) = face_from(p, c);
            counts.faces += usize::from(face);
            counts.wings += usize::from(wing);
        }
        let frame = (sk.clone(), s.defaults.frame.to_ascii_uppercase());
        let threshold = (sk.clone(), s.defaults.threshold.to_ascii_uppercase());
        for p in s.profiles.iter_mut().filter(|p| matches!(p.role, Role::Sash | Role::BottomRail)) {
            let key = (sk.clone(), p.code.to_ascii_uppercase());
            let preferred = if p.role == Role::BottomRail && !threshold.1.is_empty() { &threshold } else { &frame };
            let face = p.face;
            let overlap_on = |joints: Option<&Vec<(Key, f64)>>| {
                preferring(joints?.iter().filter_map(|(outer, v)| {
                    let overlap = round2(calcs.get(outer)?.start - v);
                    (OVERLAP.contains(&overlap) && overlap < face).then_some((outer == preferred, overlap))
                }))
            };
            // The nodes as drawn first: those moved through the depth only when they give nothing.
            let found = overlap_on(nodes.joints.get(&key)).or_else(|| overlap_on(nodes.deep_joints.get(&key)));
            let Some((h, on_default)) = found else { continue };
            p.overlap = h;
            counts.overlaps += 1;
            counts.overlaps_default += usize::from(on_default);
        }
        for p in s.profiles.iter_mut().filter(|p| !matches!(p.role, Role::Bead | Role::Other)) {
            let key = (sk.clone(), p.code.to_ascii_uppercase());
            // The glass's edge from the profile's start line: to the bead's end line, across the
            // bead to its start line, then to the glass.
            let places = nodes.beads.get(&key).into_iter().flatten().filter_map(|(bead, to_bead)| {
                let c = calcs.get(bead)?;
                let place = round2(to_bead + (c.start - c.end?) + seats.get(bead)?);
                GLASS_PLACE.contains(&place).then_some(place)
            });
            // A profile no bead's nodes give a place for holds its glass itself (a slide-in sash,
            // a structural-glazing vent): the glass's edge from its own nodes. Its start line may
            // be its sightline, so the glass may run into it as far as its outer edge; a node
            // putting the glass beyond that edge is of another face.
            let face = p.face;
            let glazed = || {
                let places = nodes.glazed.get(&key)?.iter().map(|(_, v)| round2(*v)).filter(|v| (-face..=GLASS_SHORT).contains(v));
                mode(&tally(places))
            };
            // Holding the glass itself, where it holds each glass (the first node of a glass
            // that gives a place in reach).
            let mut own: Vec<GlassSeat> = Vec::new();
            for (glass, v) in nodes.glazed.get(&key).into_iter().flatten() {
                let v = round2(*v);
                if v != 0.0 && (-face..=GLASS_SHORT).contains(&v) && own.len() < MAX_GLASS_SEATS && !own.iter().any(|g| &g.glass == glass) {
                    own.push(GlassSeat { glass: glass.clone(), thickness: glass_thickness(glass), seat: v });
                }
            }
            p.glass_seats = own;
            // With each bead its nodes draw on it, the bead's start line from the profile's: the
            // glass's place once the bead's seat for the light's glass is known. The first node
            // of a pair counts, as the incumbent reads them (a later one may draw the bead on
            // another variant of the profile).
            let mut at: Vec<BeadPlace> = Vec::new();
            for (bead, to_bead) in nodes.beads.get(&key).into_iter().flatten() {
                let Some(c) = calcs.get(bead) else { continue };
                let (Some(end), true) = (c.end, glass_seats.contains_key(bead.1.as_str())) else { continue };
                if at.len() < MAX_GLASS_SEATS && !at.iter().any(|b| b.bead == bead.1) {
                    // A bead drawn a few hundredths off the start line is on it.
                    let off = if to_bead.abs() < BEAD_ON_LINE { 0.0 } else { *to_bead };
                    at.push(BeadPlace { bead: bead.1.clone(), at: round2(off + (c.start - end)) });
                }
            }
            p.bead_places = at;
            let Some(place) = mode(&tally(places)).or_else(glazed) else { continue };
            // The face ends at the start line: the glass stops short of it (a negative bite) or
            // runs into the profile past it (a positive one).
            p.glass_bite = round2(-place);
            counts.glass_bites += 1;
        }
        for p in &mut s.profiles {
            if let Some(g) = glass_seats.get(p.code.to_ascii_uppercase().as_str()) {
                p.glass_seats = g.clone();
                counts.glass_seats += 1;
            }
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
        let mut meetings = Vec::new();
        for p in s.profiles.iter().filter(|p| p.role == Role::Sash) {
            let key = (sk.clone(), p.code.to_ascii_uppercase());
            for (kind, found) in [(MeetingKind::Rebated, nodes.rebated.get(&key)), (MeetingKind::Cover, nodes.covers.get(&key))] {
                let Some((profile, gap)) = found.and_then(|f| meeting_profile(f, &sk, &s.profiles)) else { continue };
                meetings.push(MeetingRule { sash: p.code.clone(), kind, profile, gap, trim: 0.0 });
            }
        }
        if !meetings.is_empty() {
            counts.meetings += meetings.len();
            s.meetings = meetings;
        }
    }
    counts
}

/// A sash's cover or rebated stile from its meeting nodes: the profile of the series (by code),
/// from its own folder `sk` first, and the gap, the most common together; of as common ones the
/// smaller gap, then the first code.
fn meeting_profile(found: &[(Key, f64)], sk: &str, profiles: &[Profile]) -> Option<(String, f64)> {
    let code = |k: &Key| profiles.iter().find(|p| p.code.eq_ignore_ascii_case(&k.1)).map(|p| p.code.clone());
    let known: Vec<(bool, String, f64)> = found.iter().filter_map(|(k, gap)| Some((k.0 == sk, code(k)?, *gap))).collect();
    let own = known.iter().any(|(own, ..)| *own);
    let mut tally: BTreeMap<(&str, i64), usize> = BTreeMap::new();
    for (_, code, gap) in known.iter().filter(|(o, ..)| *o == own) {
        *tally.entry((code.as_str(), (gap * 100.0).round() as i64)).or_default() += 1;
    }
    let ((code, h), _) = tally.into_iter().max_by_key(|&((code, h), n)| (n, Reverse(h.abs()), Reverse(code)))?;
    Some((code.to_string(), h as f64 / 100.0))
}

/// Values in hundredths of a millimetre, counted.
pub(super) fn tally(values: impl IntoIterator<Item = f64>) -> BTreeMap<i64, usize> {
    let mut m = BTreeMap::new();
    for v in values {
        *m.entry((v * 100.0).round() as i64).or_default() += 1;
    }
    m
}

/// The most common value; of as common ones the smallest, a positive one first (a sash over its
/// light before one inside it).
pub(super) fn mode(m: &BTreeMap<i64, usize>) -> Option<f64> {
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
