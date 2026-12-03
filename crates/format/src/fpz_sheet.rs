//! A drawing of several profile sections, as suppliers publish their catalogue sheets: each
//! section found apart from the others, with the label written beside it.
//!
//! The drawing's segments are chained into polylines and the polylines grouped by touching boxes
//! (a section's outline, its chambers, the gaskets in its grooves), groups whose boxes overlap
//! merged (a piece loose in a chamber of an outline drawn in open pieces, as profile drawings
//! often are). A group is a section when it has a closed outline of some size or is drawn with
//! many lines, and is not a mere line; other groups (dimension lines, arrows) are left out and
//! counted. A closed rectangle round everything else, a sheet's border, is not a section. The
//! labels (`TEXT`, `MTEXT`) that read as a code go one to a section, nearest first, when near
//! enough; a section without one takes the tallest other label near it.

use std::collections::BTreeMap;

use crate::dxf::{Drawing, Segment, Text};

/// How far apart (mm) two polylines' boxes may be and still belong to one section.
const GAP: f64 = 0.5;
/// The smallest section: its longer side (mm).
const MIN_SIDE: f64 = 5.0;
/// The smallest closed outline that makes a section (mm²).
const MIN_AREA: f64 = 10.0;
/// A group drawn with this many segments is a section even when no outline of it closes.
const MIN_SEGMENTS: usize = 12;
/// The thinnest section (mm): a thinner group is a line.
const MIN_THICKNESS: f64 = 1.0;
/// The most rounds of merging overlapping groups.
const MAX_MERGES: usize = 64;
/// The most polylines a drawing is split by; a busier one is read whole.
const MAX_CHAINS: usize = 20_000;
/// The most box comparisons the grouping makes before giving up and reading the drawing whole.
const MAX_PAIRS: usize = 20_000_000;
/// How far (mm) a label may be from a section and still name it, at least.
const LABEL_REACH: f64 = 20.0;
/// The longest code taken from a label.
const MAX_CODE: usize = 40;

/// One section of a drawing: its own drawing (the section's segments alone, in the drawing's
/// units), its box, and the label that names it.
#[derive(Debug, Clone)]
pub(super) struct Part {
    pub drawing: Drawing,
    pub label: Option<String>,
}

/// A drawing split into its sections, in reading order (rows from the top, each from the left).
#[derive(Debug, Clone, Default)]
pub(super) struct Split {
    pub parts: Vec<Part>,
    /// Groups of lines that are not sections (no closed outline of some size), left out.
    pub left_out: usize,
    /// A rectangle round everything else was taken for the sheet's border and left out.
    pub border: bool,
}

/// The sections of `d`; none when it is too busy to split (it is then read whole).
pub(super) fn split(d: &Drawing, join: f64) -> Split {
    let mut chains = d.chains(join);
    if chains.len() > MAX_CHAINS {
        return Split::default();
    }
    let mut boxes: Vec<[f64; 4]> = chains.iter().map(|c| bbox(c)).collect();
    let mut split = Split::default();
    if let Some(at) = border(&chains, &boxes, join) {
        chains.remove(at);
        boxes.remove(at);
        split.border = true;
    }
    let Some(groups) = merged(&boxes) else { return Split::default() };
    let mut parts: Vec<([f64; 4], Vec<Segment>)> = Vec::new();
    for (bb, members) in &groups {
        let bb = *bb;
        let outline = members.iter().filter_map(|&i| chains.get(i)).any(|c| closed(c, join) && area(c).abs() >= MIN_AREA);
        let segments: usize = members.iter().filter_map(|&i| chains.get(i)).map(Vec::len).sum();
        let (w, h) = (bb[2] - bb[0], bb[3] - bb[1]);
        if (outline || segments >= MIN_SEGMENTS) && w.max(h) >= MIN_SIDE && w.min(h) >= MIN_THICKNESS {
            let segments = members.iter().filter_map(|&i| chains.get(i)).flatten().copied().collect();
            parts.push((bb, segments));
        } else {
            split.left_out += 1;
        }
    }
    let order = reading_order(&parts.iter().map(|p| p.0).collect::<Vec<_>>());
    let labels = labels(&d.texts, &parts.iter().map(|p| p.0).collect::<Vec<_>>());
    for i in order {
        let (Some((_, segments)), label) = (parts.get(i), labels.get(&i).cloned()) else { continue };
        let drawing = Drawing { segments: segments.clone(), mm_per_unit: d.mm_per_unit, ..Drawing::default() };
        split.parts.push(Part { drawing, label });
    }
    split
}

/// A label's code and the rest of it: its first word, without the punctuation round it, when that
/// reads as a code (letters, digits and `-` `.` `/` `_`, a digit among them); the rest is the
/// description.
pub(super) fn code_of(label: &str) -> Option<(String, String)> {
    let mut words = label.split_whitespace();
    let first = words.next()?.trim_matches(|c: char| matches!(c, ':' | ',' | ';' | '(' | ')' | '"' | '\''));
    let ok = (2..=MAX_CODE).contains(&first.chars().count())
        && first.chars().any(|c| c.is_ascii_digit())
        && first.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '.' | '/' | '_'));
    ok.then(|| (first.to_string(), words.collect::<Vec<_>>().join(" ").trim_start_matches(['-', ':', ' ']).to_string()))
}

fn bbox(chain: &[Segment]) -> [f64; 4] {
    let mut bb = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for s in chain {
        s.extend_bbox(&mut bb);
    }
    bb
}

fn closed(chain: &[Segment], join: f64) -> bool {
    match (chain.first(), chain.last()) {
        (Some(a), Some(b)) => chain.len() > 1 && (a.a[0] - b.b[0]).hypot(a.a[1] - b.b[1]) <= join * 3.0,
        _ => false,
    }
}

/// The signed area of a closed chain's straight-line polygon (arcs as chords: enough to tell an
/// outline from a speck).
fn area(chain: &[Segment]) -> f64 {
    chain.iter().map(|s| s.a[0] * s.b[1] - s.b[0] * s.a[1]).sum::<f64>() / 2.0
}

/// The chain that is a sheet's border: a closed rectangle of straight lines whose box holds every
/// other chain's, when there are at least two others.
fn border(chains: &[Vec<Segment>], boxes: &[[f64; 4]], join: f64) -> Option<usize> {
    if chains.len() < 3 {
        return None;
    }
    let size = |b: &[f64; 4]| (b[2] - b[0]) * (b[3] - b[1]);
    let (at, bb) = boxes.iter().enumerate().max_by(|a, b| size(a.1).total_cmp(&size(b.1)))?;
    let chain = chains.get(at)?;
    let straight =
        chain.len() <= 8 && chain.iter().all(|s| s.bulge.abs() < 1e-9 && ((s.a[0] - s.b[0]).abs() < join || (s.a[1] - s.b[1]).abs() < join));
    let holds = boxes.iter().enumerate().all(|(i, b)| i == at || (b[0] > bb[0] && b[1] > bb[1] && b[2] < bb[2] && b[3] < bb[3]));
    (straight && closed(chain, join) && holds).then_some(at)
}

/// The chains grouped by touching boxes (within [`GAP`]), each group's members by its smallest;
/// `None` when that takes too many comparisons.
fn groups(boxes: &[[f64; 4]]) -> Option<BTreeMap<usize, Vec<usize>>> {
    let mut parent: Vec<usize> = (0..boxes.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while let Some(&p) = parent.get(i) {
            if p == i {
                break;
            }
            let up = parent.get(p).copied().unwrap_or(p);
            if let Some(slot) = parent.get_mut(i) {
                *slot = up;
            }
            i = p;
        }
        i
    }
    let mut by_x: Vec<usize> = (0..boxes.len()).collect();
    by_x.sort_by(|&a, &b| boxes.get(a).map_or(0.0, |x| x[0]).total_cmp(&boxes.get(b).map_or(0.0, |x| x[0])));
    let mut pairs = 0usize;
    for (k, &i) in by_x.iter().enumerate() {
        let Some(a) = boxes.get(i) else { continue };
        for &j in by_x.iter().skip(k + 1) {
            let Some(b) = boxes.get(j) else { continue };
            if b[0] > a[2] + GAP {
                break;
            }
            pairs += 1;
            if pairs > MAX_PAIRS {
                return None;
            }
            if b[1] <= a[3] + GAP && a[1] <= b[3] + GAP {
                let (ri, rj) = (root(&mut parent, i), root(&mut parent, j));
                if ri != rj
                    && let Some(slot) = parent.get_mut(ri.max(rj))
                {
                    *slot = ri.min(rj);
                }
            }
        }
    }
    let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..boxes.len() {
        let r = root(&mut parent, i);
        out.entry(r).or_default().push(i);
    }
    Some(out)
}

/// The chains grouped by touching boxes, then groups whose boxes overlap merged until none do:
/// each group's box and members. `None` when that takes too many comparisons.
fn merged(boxes: &[[f64; 4]]) -> Option<Vec<([f64; 4], Vec<usize>)>> {
    let union = |members: &[usize]| {
        let mut bb = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        for b in members.iter().filter_map(|&i| boxes.get(i)) {
            bb = [bb[0].min(b[0]), bb[1].min(b[1]), bb[2].max(b[2]), bb[3].max(b[3])];
        }
        bb
    };
    let mut out: Vec<([f64; 4], Vec<usize>)> = groups(boxes)?.into_values().map(|m| (union(&m), m)).collect();
    for _ in 0..MAX_MERGES {
        let outer: Vec<[f64; 4]> = out.iter().map(|g| g.0).collect();
        let joined = groups(&outer)?;
        if joined.len() == out.len() {
            break;
        }
        out = joined
            .into_values()
            .map(|gs| {
                let members: Vec<usize> = gs.iter().filter_map(|&g| out.get(g)).flat_map(|g| g.1.iter().copied()).collect();
                (union(&members), members)
            })
            .collect();
    }
    Some(out)
}

/// The order a reader takes the boxes in: rows from the top (a box joins the row whose first box
/// it overlaps across), each row from the left.
fn reading_order(boxes: &[[f64; 4]]) -> Vec<usize> {
    let mut by_top: Vec<usize> = (0..boxes.len()).collect();
    by_top.sort_by(|&a, &b| boxes.get(b).map_or(0.0, |x| x[3]).total_cmp(&boxes.get(a).map_or(0.0, |x| x[3])));
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for i in by_top {
        let Some(b) = boxes.get(i) else { continue };
        let joins = rows.last().and_then(|r| r.first()).and_then(|&f| boxes.get(f)).is_some_and(|f| b[3] >= f[1] && b[1] <= f[3]);
        match rows.last_mut() {
            Some(row) if joins => row.push(i),
            _ => rows.push(vec![i]),
        }
    }
    for row in &mut rows {
        row.sort_by(|&a, &b| boxes.get(a).map_or(0.0, |x| x[0]).total_cmp(&boxes.get(b).map_or(0.0, |x| x[0])));
    }
    rows.concat()
}

/// How far a point is from a box (0 inside it).
fn distance(p: [f64; 2], b: &[f64; 4]) -> f64 {
    let dx = (b[0] - p[0]).max(p[0] - b[2]).max(0.0);
    let dy = (b[1] - p[1]).max(p[1] - b[3]).max(0.0);
    dx.hypot(dy)
}

/// Each box's label. The texts that read as a code go one to a box: of every text and box within
/// reach of each other ([`LABEL_REACH`], or three quarters of the box's longer side), the nearest
/// pair first, the taller text first at the same distance, each text and box taken once. A box
/// left without one takes the tallest other text within reach. No labels when there are too many
/// texts and boxes to pair.
fn labels(texts: &[Text], boxes: &[[f64; 4]]) -> BTreeMap<usize, String> {
    let mut out = BTreeMap::new();
    if texts.len().saturating_mul(boxes.len()) > MAX_PAIRS {
        return out;
    }
    let reach = |b: &[f64; 4]| LABEL_REACH.max(0.75 * (b[2] - b[0]).max(b[3] - b[1]));
    let mut pairs: Vec<(bool, f64, f64, usize, usize)> = Vec::new();
    for (ti, t) in texts.iter().enumerate() {
        for (bi, b) in boxes.iter().enumerate() {
            let d = distance(t.at, b);
            if d <= reach(b) {
                pairs.push((code_of(&t.text).is_some(), d, t.height, ti, bi));
            }
        }
    }
    // Codes first, then the nearest, then the tallest.
    pairs.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)).then(b.2.total_cmp(&a.2)));
    let mut used = vec![false; texts.len()];
    for &(code, _, _, ti, bi) in &pairs {
        if !code || out.contains_key(&bi) || used.get(ti).copied().unwrap_or(true) {
            continue;
        }
        if let (Some(u), Some(t)) = (used.get_mut(ti), texts.get(ti)) {
            *u = true;
            out.insert(bi, t.text.clone());
        }
    }
    let mut other: Vec<&(bool, f64, f64, usize, usize)> = pairs.iter().filter(|p| !p.0).collect();
    other.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.1.total_cmp(&b.1)));
    for &&(_, _, _, ti, bi) in &other {
        if out.contains_key(&bi) || used.get(ti).copied().unwrap_or(true) {
            continue;
        }
        if let (Some(u), Some(t)) = (used.get_mut(ti), texts.get(ti)) {
            *u = true;
            out.insert(bi, t.text.clone());
        }
    }
    out
}
