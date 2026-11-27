//! FrameCraft's built-in stroke font: an original, single-line sans drawn in code for labels on
//! drawings and printouts.
//!
//! Every glyph is a few strokes (lines and elliptic arcs) on a grid where the cap height is 10
//! units, the x-height 7 and descenders reach −3; the baseline is 0 and y points up. Strokes are
//! drawn with round caps and joins, at [`stroke_width`]. Digits are tabular (one width), so columns
//! of numbers line up. Accented Latin letters are a base letter and an accent; a character the
//! font lacks is drawn as an empty box.
//!
//! The same outlines feed the raster and PDF output, so a label measures and looks the same on the
//! screen and on paper on every platform, without a font file.

use std::sync::OnceLock;

use framecraft_geom::{BezPath, Point};

/// The longest text laid out in one call (chars); the rest is dropped.
pub const MAX_CHARS: usize = 2048;

/// Font units per em: `size` is the em, the cap height is 10 units = 0.7 em.
const UNITS_PER_EM: f64 = 10.0 / 0.7;
/// Space after every glyph (units).
const GAP: f64 = 2.0;
/// The advance of a glyph the font lacks (units).
const BOX_W: f64 = 5.0;

/// One glyph: strokes as polylines in font units (y up from the baseline), and its advance.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub advance: f64,
    pub strokes: Vec<Vec<(f64, f64)>>,
}

/// The stroke width that goes with text of em `size`.
pub fn stroke_width(size: f64) -> f64 {
    size * 0.075
}

/// The height of capitals and digits at em `size`.
pub fn cap_height(size: f64) -> f64 {
    size * 0.7
}

/// How wide `text` is at em `size` (from the first glyph's origin to the last one's advance,
/// without the trailing gap).
pub fn measure(text: &str, size: f64) -> f64 {
    let mut w = 0.0;
    let mut any = false;
    for c in text.chars().take(MAX_CHARS) {
        w += advance(c);
        any = true;
    }
    if any {
        w -= GAP;
    }
    (w.max(0.0) / UNITS_PER_EM) * size
}

/// The strokes of `text` at em `size`, the baseline starting at `origin`, in a y-down space (as
/// on screen and in the scene). `vertical` turns the text a quarter turn to read bottom to top.
pub fn outline(text: &str, size: f64, origin: Point, vertical: bool) -> BezPath {
    let k = size / UNITS_PER_EM;
    let mut path = BezPath::new();
    if !(k.is_finite() && k > 0.0 && origin.x.is_finite() && origin.y.is_finite()) {
        return path;
    }
    let mut pen = 0.0;
    for c in text.chars().take(MAX_CHARS) {
        for stroke in glyph(c).strokes {
            for (i, &(x, y)) in stroke.iter().enumerate() {
                // Along the reading direction `u`, up from the baseline `v`.
                let (u, v) = ((pen + x) * k, y * k);
                let p = if vertical { Point::new(origin.x - v, origin.y - u) } else { Point::new(origin.x + u, origin.y - v) };
                if i == 0 {
                    path.move_to(p);
                } else {
                    path.line_to(p);
                }
            }
        }
        pen += advance(c);
    }
    path
}

/// The longest prefix of `text` that fits in `width` at em `size`, with "…" when cut.
pub fn fit(text: &str, size: f64, width: f64) -> String {
    if measure(text, size) <= width {
        return text.chars().take(MAX_CHARS).collect();
    }
    let ellipsis = measure("…", size) + GAP * size / UNITS_PER_EM;
    let mut out = String::new();
    let mut w = 0.0;
    for c in text.chars().take(MAX_CHARS) {
        let a = advance(c) * size / UNITS_PER_EM;
        if w + a + ellipsis > width {
            break;
        }
        w += a;
        out.push(c);
    }
    let trimmed = out.trim_end().len();
    out.truncate(trimmed);
    out.push('…');
    out
}

/// The most lines [`wrap`] returns; the rest of the text is dropped.
pub const MAX_LINES: usize = 2_000;

/// `text` as lines no wider than `width` at em `size`: broken at its own line breaks, then between
/// words; a word longer than a line is broken between letters. A blank line stays an empty line.
/// A width that is not a positive number keeps the text's own lines.
pub fn wrap(text: &str, size: f64, width: f64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let usable = width.is_finite() && width > 0.0 && size.is_finite() && size > 0.0;
    for para in text.lines() {
        if out.len() >= MAX_LINES {
            break;
        }
        if !usable {
            out.push(para.chars().take(MAX_CHARS).collect());
            continue;
        }
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if measure(&candidate, size) <= width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            line = word.chars().take(MAX_CHARS).collect();
            while measure(&line, size) > width && line.chars().count() > 1 && out.len() < MAX_LINES {
                let mut head = String::new();
                for c in line.chars() {
                    head.push(c);
                    if head.chars().count() > 1 && measure(&head, size) > width {
                        head.pop();
                        break;
                    }
                }
                let rest: String = line.chars().skip(head.chars().count()).collect();
                out.push(head);
                line = rest;
            }
        }
        out.push(line);
    }
    out.truncate(MAX_LINES);
    out
}

fn advance(c: char) -> f64 {
    table().get(&c).map_or_else(|| compose(c).map_or(BOX_W + GAP, |(base, _)| advance(base)), |g| g.advance)
}

/// The glyph for `c`: the table, or a base letter with an accent, or a box.
pub fn glyph(c: char) -> Glyph {
    if let Some(g) = table().get(&c) {
        return g.clone();
    }
    if let Some((base, accent)) = compose(c) {
        let mut g = glyph(base);
        let w = g.advance - GAP;
        let top = if base.is_uppercase() { 10.0 } else { 7.0 };
        g.strokes.extend(accent_strokes(accent, w / 2.0, top));
        return g;
    }
    Glyph { advance: BOX_W + GAP, strokes: vec![vec![(0.0, 0.0), (0.0, 10.0), (BOX_W, 10.0), (BOX_W, 0.0), (0.0, 0.0)]] }
}

/// Whether the font draws `c` itself (not as a box).
pub fn has(c: char) -> bool {
    table().contains_key(&c) || compose(c).is_some()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Accent {
    Acute,
    Grave,
    Circumflex,
    Diaeresis,
    Tilde,
    Ring,
    Cedilla,
    Caron,
}

/// A letter as a base glyph and an accent. `ı` (dotless i) is the base of the accented i's.
fn compose(c: char) -> Option<(char, Accent)> {
    use Accent::*;
    Some(match c {
        'à' => ('a', Grave),
        'á' => ('a', Acute),
        'â' => ('a', Circumflex),
        'ã' => ('a', Tilde),
        'ä' => ('a', Diaeresis),
        'å' => ('a', Ring),
        'è' => ('e', Grave),
        'é' => ('e', Acute),
        'ê' => ('e', Circumflex),
        'ë' => ('e', Diaeresis),
        'ě' => ('e', Caron),
        'ì' => ('ı', Grave),
        'í' => ('ı', Acute),
        'î' => ('ı', Circumflex),
        'ï' => ('ı', Diaeresis),
        'ò' => ('o', Grave),
        'ó' => ('o', Acute),
        'ô' => ('o', Circumflex),
        'õ' => ('o', Tilde),
        'ö' => ('o', Diaeresis),
        'ù' => ('u', Grave),
        'ú' => ('u', Acute),
        'û' => ('u', Circumflex),
        'ü' => ('u', Diaeresis),
        'ů' => ('u', Ring),
        'ý' => ('y', Acute),
        'ÿ' => ('y', Diaeresis),
        'ñ' => ('n', Tilde),
        'ň' => ('n', Caron),
        'ç' => ('c', Cedilla),
        'č' => ('c', Caron),
        'ć' => ('c', Acute),
        'š' => ('s', Caron),
        'ś' => ('s', Acute),
        'ž' => ('z', Caron),
        'ź' => ('z', Acute),
        'ř' => ('r', Caron),
        'À' => ('A', Grave),
        'Á' => ('A', Acute),
        'Â' => ('A', Circumflex),
        'Ã' => ('A', Tilde),
        'Ä' => ('A', Diaeresis),
        'Å' => ('A', Ring),
        'È' => ('E', Grave),
        'É' => ('E', Acute),
        'Ê' => ('E', Circumflex),
        'Ë' => ('E', Diaeresis),
        'Ě' => ('E', Caron),
        'Ì' => ('I', Grave),
        'Í' => ('I', Acute),
        'Î' => ('I', Circumflex),
        'Ï' => ('I', Diaeresis),
        'Ò' => ('O', Grave),
        'Ó' => ('O', Acute),
        'Ô' => ('O', Circumflex),
        'Õ' => ('O', Tilde),
        'Ö' => ('O', Diaeresis),
        'Ù' => ('U', Grave),
        'Ú' => ('U', Acute),
        'Û' => ('U', Circumflex),
        'Ü' => ('U', Diaeresis),
        'Ů' => ('U', Ring),
        'Ý' => ('Y', Acute),
        'Ñ' => ('N', Tilde),
        'Ň' => ('N', Caron),
        'Ç' => ('C', Cedilla),
        'Č' => ('C', Caron),
        'Ć' => ('C', Acute),
        'Š' => ('S', Caron),
        'Ś' => ('S', Acute),
        'Ž' => ('Z', Caron),
        'Ź' => ('Z', Acute),
        'Ř' => ('R', Caron),
        _ => return None,
    })
}

/// An accent centred on `cx`, over a letter whose top is `top` (or under the baseline, for a
/// cedilla).
fn accent_strokes(accent: Accent, cx: f64, top: f64) -> Vec<Vec<(f64, f64)>> {
    let b = top + 1.2;
    match accent {
        Accent::Acute => vec![vec![(cx - 0.6, b), (cx + 1.0, b + 1.8)]],
        Accent::Grave => vec![vec![(cx + 0.6, b), (cx - 1.0, b + 1.8)]],
        Accent::Circumflex => vec![vec![(cx - 1.4, b), (cx, b + 1.6), (cx + 1.4, b)]],
        Accent::Caron => vec![vec![(cx - 1.4, b + 1.6), (cx, b), (cx + 1.4, b + 1.6)]],
        Accent::Diaeresis => vec![vec![(cx - 1.2, b + 0.6), (cx - 1.2, b + 1.0)], vec![(cx + 1.2, b + 0.6), (cx + 1.2, b + 1.0)]],
        Accent::Tilde => {
            let mut s = arc(cx - 0.9, b + 0.7, 0.9, 0.6, 180.0, 0.0);
            s.extend(arc(cx + 0.9, b + 0.7, 0.9, 0.6, 180.0, 360.0));
            vec![s]
        }
        Accent::Ring => vec![arc(cx, b + 0.9, 0.9, 0.9, 0.0, 360.0)],
        Accent::Cedilla => vec![vec![(cx, 0.0), (cx, -0.9), (cx + 1.0, -1.7), (cx - 0.6, -2.8)]],
    }
}

/// An elliptic arc from `a0` to `a1` degrees (counter-clockwise when `a1 > a0`, y up), as points
/// about 10° apart.
fn arc(cx: f64, cy: f64, rx: f64, ry: f64, a0: f64, a1: f64) -> Vec<(f64, f64)> {
    let sweep = a1 - a0;
    let n = ((sweep.abs() / 10.0).ceil() as usize).clamp(2, 72);
    (0..=n)
        .map(|i| {
            let a = (a0 + sweep * i as f64 / n as f64).to_radians();
            (cx + rx * a.cos(), cy + ry * a.sin())
        })
        .collect()
}

/// The glyph table, parsed once from [`GLYPHS`].
fn table() -> &'static std::collections::HashMap<char, Glyph> {
    static TABLE: OnceLock<std::collections::HashMap<char, Glyph>> = OnceLock::new();
    TABLE.get_or_init(|| GLYPHS.iter().filter_map(|&(c, w, spec)| parse(w, spec).map(|g| (c, g))).collect())
}

/// Reads a glyph's strokes: `M x y` starts a stroke, `L x y` draws a line, `A cx cy rx ry a0 a1`
/// an arc (joined to the stroke so far, or starting one). `None` for a malformed spec; the tests
/// check every glyph parses.
fn parse(width: f64, spec: &str) -> Option<Glyph> {
    let mut strokes: Vec<Vec<(f64, f64)>> = Vec::new();
    // An operator may be glued to its first number ("M0 10").
    let mut words = spec
        .split_whitespace()
        .flat_map(|w| match w.strip_prefix(['M', 'L', 'A']) {
            Some(rest) => [w.get(..1).unwrap_or(""), rest],
            None => [w, ""],
        })
        .filter(|w| !w.is_empty());
    while let Some(op) = words.next() {
        let mut num = || words.next().and_then(|w| w.parse::<f64>().ok()).filter(|v| v.is_finite());
        match op {
            "M" => strokes.push(vec![(num()?, num()?)]),
            "L" => {
                let p = (num()?, num()?);
                strokes.last_mut()?.push(p);
            }
            "A" => {
                let pts = arc(num()?, num()?, num()?, num()?, num()?, num()?);
                match strokes.last_mut() {
                    Some(s) if !s.is_empty() => s.extend(pts),
                    _ => strokes.push(pts),
                }
            }
            _ => return None,
        }
    }
    Some(Glyph { advance: width + GAP, strokes })
}

/// Every glyph: the character, its ink width (units) and its strokes. Original designs for
/// FrameCraft.
const GLYPHS: &[(char, f64, &str)] = &[
    (' ', 2.0, ""),
    ('!', 0.0, "M0 10 L0 3 M0 0 L0 0.4"),
    ('"', 2.0, "M0 10 L0 7.5 M2 10 L2 7.5"),
    ('#', 6.3, "M1.5 0 L2.5 10 M4 0 L5 10 M0 3.3 L6 3.3 M0.3 6.7 L6.3 6.7"),
    ('$', 5.5, "A2.75 7.5 2.75 2.5 20 270 A2.75 2.5 2.75 2.5 90 -160 M2.75 -1 L2.75 11"),
    ('%', 7.0, "A1.5 8.3 1.5 1.7 0 360 M7 1.7 A5.5 1.7 1.5 1.7 0 360 M6.5 10 L0.5 0"),
    ('&', 6.4, "M6.4 0 L1.4 6.3 A2.6 8.2 1.6 1.8 220 -40 L0.5 3.5 A2.6 2.3 2.5 2.3 150 380 L6.2 4.4"),
    ('\'', 0.0, "M0 10 L0 7.5"),
    ('(', 3.5, "A6 3.5 6 7.5 115 245"),
    (')', 3.5, "A-2.5 3.5 6 7.5 65 -65"),
    ('*', 5.0, "M2.5 10 L2.5 5 M0.3 8.8 L4.7 6.2 M0.3 6.2 L4.7 8.8"),
    ('+', 6.0, "M3 1.5 L3 8.5 M0 5 L6 5"),
    (',', 1.0, "M0.8 0.6 L0.8 0 L0 -2"),
    ('-', 4.0, "M0 4 L4 4"),
    ('.', 0.0, "M0 0 L0 0.4"),
    ('/', 5.0, "M0 -1 L5 11"),
    ('0', 5.5, "A2.75 5 2.75 5 0 360"),
    ('1', 5.5, "M0.8 8 L3 10 L3 0"),
    ('2', 5.5, "A2.75 7.25 2.6 2.75 160 -30 L0 0 L5.5 0"),
    ('3', 5.5, "A2.75 7.6 2.5 2.4 150 -90 A2.75 2.6 2.75 2.6 90 -150"),
    ('4', 5.5, "M4 0 L4 10 L0 3 L5.5 3"),
    ('5', 5.5, "M5 10 L0.8 10 L0.5 5.5 A2.8 3.2 2.8 3.2 145 -150"),
    ('6', 5.5, "A2.75 3.1 2.75 3.1 0 360 M4.1 9.5 A2.9 5 2.9 5 65 190 L0 3.1"),
    ('7', 5.5, "M0 10 L5.5 10 L1.8 0"),
    ('8', 5.5, "A2.75 7.6 2.3 2.4 0 360 M5.5 2.6 A2.75 2.6 2.75 2.6 0 360"),
    ('9', 5.5, "A2.75 6.9 2.75 3.1 0 360 M1.4 0.5 A2.6 5 2.9 5 245 370 L5.5 6.9"),
    (':', 0.0, "M0 0 L0 0.4 M0 6.6 L0 7"),
    (';', 1.0, "M0.8 6.6 L0.8 7 M0.8 0.6 L0.8 0 L0 -2"),
    ('<', 5.5, "M5.5 9 L0 5 L5.5 1"),
    ('=', 6.0, "M0 3.5 L6 3.5 M0 6.5 L6 6.5"),
    ('>', 5.5, "M0 9 L5.5 5 L0 1"),
    ('?', 5.0, "A2.5 7.5 2.5 2.5 160 -60 L2.5 4 L2.5 2.8 M2.5 0 L2.5 0.4"),
    ('@', 9.0, "A4.6 4.4 1.8 2.1 0 360 M6.4 6.5 L6.4 3.2 A7.4 3.2 1 1.2 180 360 L8.4 4.6 A4.5 4.6 4 5 0 300"),
    ('A', 6.0, "M0 0 L3 10 L6 0 M1 3.3 L5 3.3"),
    ('B', 6.0, "M0 5 L3.5 5 A3.5 7.5 2 2.5 -90 90 L0 10 L0 0 L3.8 0 A3.8 2.5 2.2 2.5 -90 90 L0 5"),
    ('C', 6.0, "A3.3 5 3.3 5 45 315"),
    ('D', 6.0, "M0 0 L0 10 L2.5 10 A2.5 5 3.5 5 90 -90 L0 0"),
    ('E', 5.0, "M5 10 L0 10 L0 0 L5 0 M0 5 L4 5"),
    ('F', 5.0, "M5 10 L0 10 L0 0 M0 5 L4 5"),
    ('G', 6.4, "A3.2 5 3.2 5 50 355 L3.8 4.5"),
    ('H', 6.0, "M0 0 L0 10 M6 0 L6 10 M0 5 L6 5"),
    ('I', 0.0, "M0 0 L0 10"),
    ('J', 4.5, "M4.5 10 L4.5 2.5 A2.25 2.5 2.25 2.5 0 -170"),
    ('K', 5.5, "M0 0 L0 10 M5.5 10 L0 3.5 M1.8 5.3 L5.5 0"),
    ('L', 5.0, "M0 10 L0 0 L5 0"),
    ('M', 7.0, "M0 0 L0 10 L3.5 3 L7 10 L7 0"),
    ('N', 6.0, "M0 0 L0 10 L6 0 L6 10"),
    ('O', 7.0, "A3.5 5 3.5 5 0 360"),
    ('P', 5.5, "M0 0 L0 10 L3 10 A3 7.3 2.5 2.7 90 -90 L0 4.6"),
    ('Q', 7.0, "A3.5 5 3.5 5 0 360 M4.2 2 L7 -0.5"),
    ('R', 5.5, "M0 0 L0 10 L3 10 A3 7.3 2.5 2.7 90 -90 L0 4.6 M3 4.6 L5.5 0"),
    ('S', 5.5, "A2.75 7.5 2.75 2.5 20 270 A2.75 2.5 2.75 2.5 90 -160"),
    ('T', 6.0, "M0 10 L6 10 M3 10 L3 0"),
    ('U', 6.0, "M0 10 L0 3 A3 3 3 3 180 360 L6 10"),
    ('V', 6.0, "M0 10 L3 0 L6 10"),
    ('W', 8.5, "M0 10 L2.1 0 L4.25 10 L6.4 0 L8.5 10"),
    ('X', 6.0, "M0 0 L6 10 M0 10 L6 0"),
    ('Y', 6.0, "M0 10 L3 5 L6 10 M3 5 L3 0"),
    ('Z', 6.0, "M0 10 L6 10 L0 0 L6 0"),
    ('[', 2.5, "M2.5 11 L0 11 L0 -2 L2.5 -2"),
    ('\\', 5.0, "M0 11 L5 -1"),
    (']', 2.5, "M0 11 L2.5 11 L2.5 -2 L0 -2"),
    ('^', 5.0, "M0 6 L2.5 10 L5 6"),
    ('_', 6.0, "M0 -1.5 L6 -1.5"),
    ('`', 2.0, "M0 10.5 L1.6 8.6"),
    ('a', 5.0, "A2.5 3.5 2.5 3.5 0 360 M5 7 L5 0"),
    ('b', 5.0, "A2.5 3.5 2.5 3.5 0 360 M0 10 L0 0"),
    ('c', 5.0, "A2.6 3.5 2.6 3.5 45 315"),
    ('d', 5.0, "A2.5 3.5 2.5 3.5 0 360 M5 10 L5 0"),
    ('e', 5.0, "M0 3.5 L5 3.5 A2.5 3.5 2.5 3.5 0 320"),
    ('f', 3.9, "M1.5 0 L1.5 8 A3.1 8 1.6 2 180 60 M0 7 L3.5 7"),
    ('g', 5.0, "A2.5 3.5 2.5 3.5 0 360 M5 7 L5 -1 A2.5 -1 2.5 2 0 -160"),
    ('h', 5.0, "M0 10 L0 0 M0 4.5 A2.5 4.5 2.5 2.5 180 0 L5 0"),
    ('i', 0.0, "M0 7 L0 0 M0 9.4 L0 9.8"),
    ('ı', 0.0, "M0 7 L0 0"),
    ('j', 2.2, "M2.2 7 L2.2 -1.2 A0.9 -1.2 1.3 1.8 0 -170 M2.2 9.4 L2.2 9.8"),
    ('k', 5.0, "M0 10 L0 0 M4.8 7 L0 2.4 M1.7 3.8 L5 0"),
    ('l', 0.0, "M0 10 L0 0"),
    ('m', 8.0, "M0 7 L0 0 M0 4.8 A2 4.8 2 2.2 180 0 L4 0 M4 4.8 A6 4.8 2 2.2 180 0 L8 0"),
    ('n', 5.0, "M0 7 L0 0 M0 4.5 A2.5 4.5 2.5 2.5 180 0 L5 0"),
    ('o', 5.4, "A2.7 3.5 2.7 3.5 0 360"),
    ('p', 5.0, "A2.5 3.5 2.5 3.5 0 360 M0 7 L0 -3"),
    ('q', 5.0, "A2.5 3.5 2.5 3.5 0 360 M5 7 L5 -3"),
    ('r', 3.6, "M0 7 L0 0 M0 4 A3 4 3 3 180 80"),
    ('s', 4.5, "A2.25 5.25 2.25 1.75 20 270 A2.25 1.75 2.25 1.75 90 -160"),
    ('t', 3.5, "M1.3 9.5 L1.3 1.4 A2.8 1.4 1.5 1.4 180 300 M0 7 L3.4 7"),
    ('u', 5.0, "M0 7 L0 2.5 A2.5 2.5 2.5 2.5 180 360 M5 7 L5 0"),
    ('v', 5.0, "M0 7 L2.5 0 L5 7"),
    ('w', 7.5, "M0 7 L1.9 0 L3.75 7 L5.6 0 L7.5 7"),
    ('x', 5.0, "M0 7 L5 0 M0 0 L5 7"),
    ('y', 5.0, "M0 7 L2.6 0.2 M5 7 L1.5 -3"),
    ('z', 5.0, "M0 7 L5 7 L0 0 L5 0"),
    ('{', 3.5, "M3.5 11 L2.5 11 L1.8 10.3 L1.8 6 L0 4.5 L1.8 3 L1.8 -1.3 L2.5 -2 L3.5 -2"),
    ('|', 0.0, "M0 11 L0 -2"),
    ('}', 3.5, "M0 11 L1 11 L1.7 10.3 L1.7 6 L3.5 4.5 L1.7 3 L1.7 -1.3 L1 -2 L0 -2"),
    ('~', 6.0, "A1.5 4.6 1.5 1.3 180 0 A4.5 4.6 1.5 1.3 180 360"),
    ('×', 4.5, "M0 2.5 L4.5 7 M0 7 L4.5 2.5"),
    ('°', 3.0, "A1.5 8.5 1.5 1.5 0 360"),
    ('±', 6.0, "M3 2.5 L3 8.5 M0 5.5 L6 5.5 M0 1 L6 1"),
    ('²', 3.0, "A1.5 9.2 1.4 1.3 160 -30 L0 5.8 L3 5.8"),
    ('³', 3.0, "A1.5 9.4 1.3 1.0 150 -90 A1.5 7.1 1.5 1.3 90 -150"),
    ('·', 0.0, "M0 4.8 L0 5.2"),
    ('•', 2.0, "A1 5 1 1 0 360 M0.5 5 L1.5 5"),
    ('–', 5.0, "M0 4 L5 4"),
    ('—', 8.0, "M0 4 L8 4"),
    ('‘', 1.0, "M1 7.5 L0 9.5 L0 10"),
    ('’', 1.0, "M0 7.5 L1 9.5 L1 10"),
    ('“', 3.0, "M1 7.5 L0 9.5 L0 10 M3 7.5 L2 9.5 L2 10"),
    ('”', 3.0, "M0 7.5 L1 9.5 L1 10 M2 7.5 L3 9.5 L3 10"),
    ('…', 5.0, "M0 0 L0 0.4 M2.5 0 L2.5 0.4 M5 0 L5 0.4"),
    ('€', 6.5, "A3.9 5 3.4 5 50 310 M0 6 L4.6 6 M0 4 L4.2 4"),
    ('£', 5.5, "M5 8.6 A3.2 7.8 1.8 2.2 20 180 L1.4 0 M0 0 L5.5 0 M0 5 L3.8 5"),
    ('µ', 5.0, "M0 7 L0 -3 M0 2.5 A2.5 2.5 2.5 2.5 180 360 M5 7 L5 0"),
    ('ß', 5.0, "M0 0 L0 7.5 A2.2 7.5 2.2 2.5 180 0 A2.4 6.25 2 1.25 0 -90 A2.4 2.5 2.6 2.5 90 -110"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_parses_and_stays_in_its_box() {
        for &(c, w, spec) in GLYPHS {
            let g = parse(w, spec).unwrap_or_else(|| panic!("{c:?} does not parse"));
            if c != ' ' {
                assert!(!g.strokes.is_empty(), "{c:?} draws nothing");
            }
            for s in &g.strokes {
                for &(x, y) in s {
                    assert!((-1.0..=w + 1.0).contains(&x), "{c:?}: x {x} outside 0..{w}");
                    assert!((-3.5..=11.5).contains(&y), "{c:?}: y {y}");
                }
            }
        }
        assert_eq!(table().len(), GLYPHS.len(), "a glyph is listed twice or failed to parse");
    }

    #[test]
    fn an_arc_joined_to_a_stroke_starts_where_it_ends() {
        // An arc continues the stroke before it, so one that starts elsewhere drew a stray line:
        // "p" and "b" had a diagonal from the stem into the bowl, "%" and "8" one between their
        // rings. Such an arc starts a stroke of its own (`M` at its first point).
        for &(c, _, spec) in GLYPHS {
            let words: Vec<String> = spec
                .split_whitespace()
                .flat_map(|w| match w.strip_prefix(['M', 'L', 'A']) {
                    Some(rest) => vec![w[..1].to_string(), rest.to_string()],
                    None => vec![w.to_string()],
                })
                .filter(|w| !w.is_empty())
                .collect();
            let n = |i: usize| words[i].parse::<f64>().unwrap();
            let (mut i, mut last) = (0, None);
            while i < words.len() {
                match words[i].as_str() {
                    "M" | "L" => {
                        last = Some((n(i + 1), n(i + 2)));
                        i += 3;
                    }
                    _ => {
                        let pts = arc(n(i + 1), n(i + 2), n(i + 3), n(i + 4), n(i + 5), n(i + 6));
                        if let (Some((x, y)), Some(&(ax, ay))) = (last, pts.first()) {
                            let gap = (x - ax).hypot(y - ay);
                            assert!(gap <= 1.3, "{c:?}: an arc starts {gap:.2} away from its stroke");
                        }
                        last = pts.last().copied();
                        i += 7;
                    }
                }
            }
        }
    }

    #[test]
    fn printable_ascii_and_common_accents_are_covered() {
        for c in (0x20u8..0x7f).map(char::from) {
            assert!(has(c), "{c:?}");
        }
        for c in "àéìòùçñÄÖÜßšžčřĚÅ×°€²".chars() {
            assert!(has(c), "{c:?}");
        }
        assert!(!has('漢'));
        assert_eq!(glyph('漢').strokes.len(), 1);
    }

    #[test]
    fn digits_are_tabular_and_measuring_scales() {
        let w = measure("0", 10.0);
        for d in '1'..='9' {
            assert_eq!(measure(&d.to_string(), 10.0), w);
        }
        assert_eq!(measure("", 10.0), 0.0);
        assert!((measure("1200", 20.0) - 2.0 * measure("1200", 10.0)).abs() < 1e-9);
        assert_eq!(measure("é", 10.0), measure("e", 10.0));
    }

    #[test]
    fn fitting_cuts_with_an_ellipsis() {
        assert_eq!(fit("short", 10.0, 1000.0), "short");
        let cut = fit("a rather long description", 10.0, 60.0);
        assert!(cut.ends_with('…'), "{cut}");
        assert!(measure(&cut, 10.0) <= 60.0 + 1e-9, "{cut}");
        assert_eq!(fit("abc", 10.0, 0.0), "…");
    }

    #[test]
    fn hostile_input_draws_bounded_or_nothing() {
        let long = "W".repeat(MAX_CHARS * 4);
        let p = outline(&long, 10.0, Point::ORIGIN, false);
        assert!(p.elements().len() < MAX_CHARS * 8);
        assert!(outline("x", f64::NAN, Point::ORIGIN, false).elements().is_empty());
        assert!(outline("x", 10.0, Point::new(f64::INFINITY, 0.0), true).elements().is_empty());
        assert!(measure("x", f64::NAN).is_nan());
    }
}
