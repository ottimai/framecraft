//! How an archive's frames, sashes and glazing beads are joined at their corners, read from its
//! styles (`Profili/<maker>/<system>/str/<series>/…/*.STR`), the windows and doors it comes with.
//!
//! **Where it is drawn.** A style is XML (`<FP_TREE>`, windows-1252). Its `FP_PREVIEW` draws the
//! style at its saved size, one `FP_PREV_PIECE` polygon of `FP_VERTEX` points per piece; a
//! straight bar is four of them, its outer edge first: outer start, outer end, inner end, inner
//! start. The `FP_PIECE` elements of its node tree come in the same order, each with its section
//! drawing (`DXF="S70\F100.DXF"`) and use code (`Type`). Some previews leave out the glass and
//! panels (8510, 8500); a style whose pieces don't match its preview even without them is
//! skipped. Only the front of a file is read, up to its section drawings (`<FP_SECTIONS`).
//!
//! **What the drawing says.** At a mitred end the inner corner is set back along the bar from the
//! outer one; at a square end they are level. Of two square-ended bars of the same use that meet
//! at a corner, the one that spans the other runs through and the other butts against it. A bar
//! mitred at one end and square at the other is mitred: its square end stands on a threshold or
//! a bottom rail, as FrameCraft cuts it anyway. A square bar that meets no other square bar of
//! its use says nothing. A frame, sash or bead profile takes the most common of its bars: mitred,
//! or square with the horizontals running through ([`Joint::Long`]) or the verticals
//! ([`Joint::Short`]); a tie stays mitred. Bars drawn neither level nor plumb (arches, rakes) are
//! left out.
//!
//! **Meeting covers.** A two-sash window or door whose leaves meet with no mullion between them
//! may have a cover (`Type="8150"`) closing the gap, cut to the leaves' height plus its
//! `CFormula`: `-37` a window's cover 37 mm short of the leaves, `MAX-16.5` short of the taller
//! leaf. Its sash node's `FP_MACRO` says whether it is a door (`DoorWin="1"`), whose cover is cut
//! short by about half as much as the window's of the same series (ECO68 `-37` and `-18.5`, the
//! public series' `-33` and `-16.5`, `-26` and `-13`): at the top only, as it reaches down to the
//! leaf's foot. So a window's formula gives the series' trim as it is and a door's twice over;
//! each cover the series' meeting rules name takes the most common of its pieces.

use std::collections::BTreeMap;
use std::io::Read;

use framecraft_catalog::{Role, Series};
use framecraft_geom::{Joint, MeetingKind};

use super::calc_lines::{Key, key, mode, tally};
use crate::dxf;

/// What the styles gave, for the report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JointCounts {
    /// Styles read, and of those the ones whose preview matched their pieces.
    pub styles: usize,
    pub matched: usize,
    /// Styles not read once the archive's budget for them was spent.
    pub unread: usize,
    /// Frames, sashes and beads the styles show mitred, and cut square with the horizontals
    /// running through or with the verticals.
    pub mitred: usize,
    pub long: usize,
    pub short: usize,
    /// Meeting covers read with a length formula, and the series' meeting rules given their
    /// cover's trim by them.
    pub cover_pieces: usize,
    pub cover_trims: usize,
}

/// The use code of a cover between two leaves, and the largest formula read (mm).
const COVER: u16 = 8150;
const MAX_TRIM: f64 = 500.0;

/// Use codes of the bars whose corners are read: frame, sash, glazing beads.
const BARS: [u16; 4] = [8050, 8090, 8180, 8270];
/// Glass and panels, which some previews leave out.
const INFILLS: [u16; 2] = [8510, 8500];
/// How far apart two corners may be and still be level (mm).
const LEVEL: f64 = 0.5;
/// The most pieces read from one style, and the most square bars compared in one.
const MAX_PIECES: usize = 4096;
const MAX_SQUARE: usize = 512;
/// The most vertices kept for one preview piece: a straight bar has four.
const MAX_VERTICES: usize = 5;
/// The most read of one style: its pieces come before its section drawings, which are most of it.
const MAX_FRONT: usize = 4 * 1024 * 1024;
const SECTIONS: &[u8] = b"<FP_SECTIONS";
const CHUNK: usize = 64 * 1024;

/// How one end of a bar is cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Mitre,
    Square,
    /// The inner corner beyond the outer one: neither.
    Other,
}

/// A bar of a style's preview.
#[derive(Debug)]
struct Bar {
    key: Key,
    code: u16,
    horizontal: bool,
    ends: (End, End),
    /// Its extent: x0, x1, y0, y1.
    extent: [f64; 4],
}

/// Each profile's bars: mitred, square and spanning a neighbour at a corner (horizontal: running
/// through, so `long`), square and spanned by one.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Votes {
    pub mitre: usize,
    pub long: usize,
    pub short: usize,
}

/// What an archive's styles show, by profile.
#[derive(Debug, Default)]
pub(super) struct Styles {
    votes: BTreeMap<Key, Votes>,
    /// By cover: the trim each of its pieces gives (a window's formula as it is, a door's twice).
    trims: BTreeMap<Key, Vec<f64>>,
    cover_pieces: usize,
    files: usize,
    matched: usize,
    unread: usize,
    /// Bytes still to be read from the archive's styles.
    left: u64,
}

impl Styles {
    /// Styles read up to `budget` bytes between them, then counted unread.
    pub(super) fn new(budget: u64) -> Self {
        Self { left: budget, ..Self::default() }
    }

    /// Reads one style file's front, up to its section drawings, then what it shows.
    pub(super) fn take(&mut self, mut r: impl Read) -> std::io::Result<()> {
        let mut front = Vec::new();
        let mut chunk = vec![0u8; CHUNK];
        loop {
            let want = chunk.len().min(usize::try_from(self.left).unwrap_or(usize::MAX));
            if want == 0 {
                self.left = 0;
                self.unread += 1;
                return Ok(());
            }
            let n = r.read(chunk.get_mut(..want).unwrap_or_default())?;
            if n == 0 {
                break;
            }
            self.left = self.left.saturating_sub(n as u64);
            let from = front.len().saturating_sub(SECTIONS.len() - 1);
            front.extend_from_slice(chunk.get(..n).unwrap_or_default());
            let tail = front.get(from..).unwrap_or_default();
            if let Some(at) = tail.windows(SECTIONS.len()).position(|w| w == SECTIONS) {
                front.truncate(from + at);
                break;
            }
            if front.len() >= MAX_FRONT {
                break;
            }
        }
        self.read(&super::decode(front));
        Ok(())
    }

    /// Reads the front of one style file.
    pub(super) fn read(&mut self, text: &str) {
        self.files += 1;
        for (cover, trim) in cover_trims(text) {
            self.trims.entry(cover).or_default().push(trim);
            self.cover_pieces += 1;
        }
        let Some((preview, tree)) = text.split_once("</FP_PREVIEW>") else { return };
        let (Some(polygons), Some(pieces)) = (polygons(preview), pieces(tree)) else { return };
        let pieces = if pieces.len() == polygons.len() {
            pieces
        } else {
            let solid: Vec<_> = pieces.into_iter().filter(|(_, code)| !INFILLS.contains(code)).collect();
            if solid.len() != polygons.len() {
                return;
            }
            solid
        };
        self.matched += 1;
        let bars: Vec<Bar> = pieces.into_iter().zip(polygons).filter_map(|((name, code), poly)| bar(name, code, &poly)).collect();
        let square: Vec<&Bar> = bars.iter().filter(|b| b.ends == (End::Square, End::Square)).take(MAX_SQUARE).collect();
        for b in &bars {
            let v = self.votes.entry(b.key.clone()).or_default();
            match b.ends {
                (End::Mitre, End::Mitre | End::Square) | (End::Square, End::Mitre) => v.mitre += 1,
                (End::Square, End::Square) => {
                    let (mut spans, mut spanned) = (0usize, 0usize);
                    for o in square.iter().filter(|o| o.code == b.code && o.horizontal != b.horizontal) {
                        match corner(b, o) {
                            Some(true) => spans += 1,
                            Some(false) => spanned += 1,
                            None => {}
                        }
                    }
                    // The profile is cut long (its horizontals running through) when this
                    // horizontal spans the verticals it meets, or this vertical is spanned.
                    let long = if b.horizontal { spans > spanned } else { spanned > spans };
                    let short = if b.horizontal { spanned > spans } else { spans > spanned };
                    v.long += usize::from(long);
                    v.short += usize::from(short);
                }
                _ => {}
            }
        }
    }

    /// The bars seen of one profile.
    #[cfg(test)]
    pub(super) fn votes(&self, series: &str, code: &str) -> Votes {
        self.votes.get(&(series.to_string(), code.to_string())).copied().unwrap_or_default()
    }

    /// The trims read of one cover, piece by piece.
    #[cfg(test)]
    pub(super) fn trims(&self, series: &str, code: &str) -> Vec<f64> {
        self.trims.get(&(series.to_string(), code.to_string())).cloned().unwrap_or_default()
    }
}

/// The meeting covers of a style's node tree (after its preview, before its section drawings),
/// each with the trim its length formula gives: in the order its tags come, a cover is a door's
/// when the last `FP_MACRO` before it to say says `DoorWin="1"`. At most [`MAX_PIECES`] are read.
fn cover_trims(text: &str) -> Vec<(Key, f64)> {
    let mut out = Vec::new();
    let mut door = false;
    let tree = text.split_once("</FP_PREVIEW>").map_or(text, |(_, t)| t);
    let mut rest = tree.split_once("<FP_SECTIONS").map_or(tree, |(t, _)| t);
    let mut pieces = 0usize;
    while let Some(at) = rest.find("<FP_") {
        let Some(after) = rest.get(at + 4..) else { break };
        let close = after.find('>').unwrap_or(after.len());
        let tag = after.get(..close).unwrap_or_default();
        rest = after.get(close..).unwrap_or_default();
        let named = |name: &str| tag.strip_prefix(name).filter(|t| t.chars().next().is_none_or(|c| c.is_ascii_whitespace() || c == '/'));
        if let Some(t) = named("MACRO") {
            if let Some(dw) = attr(t, "DoorWin") {
                door = dw.trim() == "1";
            }
        } else if let Some(t) = named("PIECE") {
            pieces += 1;
            if pieces > MAX_PIECES {
                break;
            }
            if attr(t, "Type").and_then(|v| v.trim().parse::<u16>().ok()) != Some(COVER) {
                continue;
            }
            let (Some(cover), Some(n)) = (attr(t, "DXF").and_then(key), attr(t, "CFormula").and_then(formula)) else { continue };
            out.push((cover, if door { -2.0 * n } else { -n }));
        }
    }
    out
}

/// A cover's length formula, the millimetres it adds to the leaves' height: a signed number,
/// after `MAX` (of the two leaves' heights) or not.
fn formula(f: &str) -> Option<f64> {
    let f = f.trim();
    let n = match f.get(..3) {
        Some(head) if head.eq_ignore_ascii_case("max") => f.get(3..)?,
        _ => f,
    };
    n.trim().parse::<f64>().ok().filter(|n| n.is_finite() && n.abs() <= MAX_TRIM)
}

/// Whether `b` spans `o` at a corner they meet at (`Some(true)`), `o` spans `b` (`Some(false)`),
/// or they don't meet at one.
fn corner(b: &Bar, o: &Bar) -> Option<bool> {
    let ([bx0, bx1, by0, by1], [ox0, ox1, oy0, oy1]) = (b.extent, o.extent);
    let touch = bx0 - LEVEL <= ox1 && ox0 <= bx1 + LEVEL && by0 - LEVEL <= oy1 && oy0 <= by1 + LEVEL;
    if !touch {
        return None;
    }
    // Across a bar is y for a horizontal, x for a vertical.
    let within = |a0: f64, a1: f64, c0: f64, c1: f64| a0 >= c0 - LEVEL && a1 <= c1 + LEVEL;
    let (b_spans, o_spans) = if b.horizontal {
        (within(ox0, ox1, bx0, bx1), within(by0, by1, oy0, oy1))
    } else {
        (within(oy0, oy1, by0, by1), within(bx0, bx1, ox0, ox1))
    };
    match (b_spans, o_spans) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// A frame, sash or bead piece drawn as a straight level or plumb bar.
fn bar(name: Option<Key>, code: u16, poly: &[[f64; 2]]) -> Option<Bar> {
    if !BARS.contains(&code) {
        return None;
    }
    let key = name?;
    let [a, b, c, d] = <[[f64; 2]; 4]>::try_from(poly).ok()?;
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    if !(len.is_finite() && len > 1.0) {
        return None;
    }
    let (ux, uy) = (dx / len, dy / len);
    let horizontal = ux.abs() > 0.999;
    if !horizontal && uy.abs() <= 0.999 {
        return None;
    }
    let along = |p: [f64; 2]| (p[0] - a[0]) * ux + (p[1] - a[1]) * uy;
    let end = |set_in: f64| {
        if set_in.abs() <= LEVEL {
            End::Square
        } else if set_in > 0.0 {
            End::Mitre
        } else {
            End::Other
        }
    };
    let ends = (end(along(d)), end(len - along(c)));
    let xs = [a[0], b[0], c[0], d[0]];
    let ys = [a[1], b[1], c[1], d[1]];
    let min = |v: [f64; 4]| v.into_iter().fold(f64::INFINITY, f64::min);
    let max = |v: [f64; 4]| v.into_iter().fold(f64::NEG_INFINITY, f64::max);
    Some(Bar { key, code, horizontal, ends, extent: [min(xs), max(xs), min(ys), max(ys)] })
}

/// The preview's pieces, each as its first few vertices; `None` past [`MAX_PIECES`].
fn polygons(preview: &str) -> Option<Vec<Vec<[f64; 2]>>> {
    const OPEN: &str = "<FP_PREV_PIECE";
    let mut out = Vec::new();
    let mut rest = preview;
    while let Some(at) = rest.find(OPEN) {
        rest = rest.get(at + OPEN.len()..)?;
        let end = rest.find("</FP_PREV_PIECE>").unwrap_or(rest.len());
        let body = rest.get(..end)?;
        let mut poly = Vec::new();
        for tag in tags(body, "<FP_VERTEX").take(MAX_VERTICES) {
            let coord =
                |name: &str| attr(tag, name).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite() && v.abs() <= dxf::MAX_COORD);
            match (coord("x"), coord("y")) {
                (Some(x), Some(y)) => poly.push([x, y]),
                // A vertex that doesn't read spoils the piece.
                _ => poly.push([f64::NAN, f64::NAN]),
            }
        }
        out.push(poly);
        if out.len() > MAX_PIECES {
            return None;
        }
        rest = rest.get(end..)?;
    }
    Some(out)
}

/// The node tree's pieces: each one's profile (by its drawing) and use code; `None` past
/// [`MAX_PIECES`].
fn pieces(tree: &str) -> Option<Vec<(Option<Key>, u16)>> {
    let mut out = Vec::new();
    for tag in tags(tree, "<FP_PIECE") {
        let code = attr(tag, "Type").and_then(|t| t.trim().parse::<u16>().ok()).unwrap_or(0);
        out.push((attr(tag, "DXF").and_then(key), code));
        if out.len() > MAX_PIECES {
            return None;
        }
    }
    Some(out)
}

/// The text inside each `open` tag (`<NAME`, exactly that name) up to its `>`.
fn tags<'t>(text: &'t str, open: &'static str) -> impl Iterator<Item = &'t str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        loop {
            let at = rest.find(open)?;
            let after = rest.get(at + open.len()..)?;
            let name_ends = after.chars().next().is_none_or(|c| c.is_ascii_whitespace() || c == '>' || c == '/');
            let close = after.find('>').unwrap_or(after.len());
            let tag = after.get(..close)?;
            rest = after.get(close..)?;
            if name_ends {
                return Some(tag);
            }
        }
    })
}

/// The value of attribute `name` in a tag's text.
fn attr<'t>(tag: &'t str, name: &str) -> Option<&'t str> {
    let mut rest = tag;
    loop {
        let at = rest.find(name)?;
        let before = rest.get(..at)?.chars().next_back();
        let after = rest.get(at + name.len()..)?;
        if before.is_some_and(|c| c.is_ascii_whitespace())
            && let Some(value) = after.trim_start().strip_prefix('=').map(str::trim_start).and_then(|v| v.strip_prefix('"'))
        {
            return value.split('"').next();
        }
        rest = after;
    }
}

/// Gives the frames, sashes and beads the joint their styles show. A profile no style names in
/// its own series folder takes what the styles show of its code in the others: a range's styles
/// often take their beads from a folder of common profiles, of which a series has its own copy.
pub(super) fn apply(series: &mut [Series], styles: &Styles) -> JointCounts {
    let mut counts = JointCounts {
        styles: styles.files,
        matched: styles.matched,
        unread: styles.unread,
        cover_pieces: styles.cover_pieces,
        ..JointCounts::default()
    };
    let mut trims_by_code: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for ((_, code), t) in &styles.trims {
        trims_by_code.entry(code.as_str()).or_default().extend(t);
    }
    for s in series.iter_mut() {
        let sk = s.code.to_ascii_uppercase();
        for m in s.meetings.iter_mut().filter(|m| m.kind == MeetingKind::Cover) {
            let code = m.profile.to_ascii_uppercase();
            let Some(trims) = styles.trims.get(&(sk.clone(), code.clone())).or_else(|| trims_by_code.get(code.as_str())) else { continue };
            let Some(trim) = mode(&tally(trims.iter().copied())) else { continue };
            m.trim = trim;
            counts.cover_trims += 1;
        }
    }
    let mut by_code: BTreeMap<&str, Votes> = BTreeMap::new();
    for ((_, code), v) in &styles.votes {
        let all = by_code.entry(code.as_str()).or_default();
        (all.mitre, all.long, all.short) = (all.mitre + v.mitre, all.long + v.long, all.short + v.short);
    }
    for s in series.iter_mut() {
        let sk = s.code.to_ascii_uppercase();
        for p in s.profiles.iter_mut().filter(|p| matches!(p.role, Role::Frame | Role::Sash | Role::Bead)) {
            let code = p.code.to_ascii_uppercase();
            let Some(v) = styles.votes.get(&(sk.clone(), code.clone())).or_else(|| by_code.get(code.as_str())) else { continue };
            if v.long + v.short > v.mitre {
                p.joint = if v.long >= v.short { Joint::Long } else { Joint::Short };
                if p.joint == Joint::Long {
                    counts.long += 1;
                } else {
                    counts.short += 1;
                }
            } else if v.mitre > 0 {
                p.joint = Joint::Mitre;
                counts.mitred += 1;
            }
        }
    }
    counts
}
