use super::{MAX_ENTITIES, Segment, parse};
use crate::FormatError;

/// DXF text from group code/value pairs, CRLF line ends and indented codes as AutoCAD writes them.
fn dxf(pairs: &[(i32, &str)]) -> Vec<u8> {
    let mut s = String::new();
    for (c, v) in pairs {
        s.push_str(&format!("{c:>3}\r\n{v}\r\n"));
    }
    s.into_bytes()
}

fn entities(body: &[(i32, &str)]) -> Vec<u8> {
    let mut all = vec![(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1009"), (0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")];
    all.extend_from_slice(body);
    all.extend_from_slice(&[(0, "ENDSEC"), (0, "EOF")]);
    dxf(&all)
}

fn line(x0: &'static str, y0: &'static str, x1: &'static str, y1: &'static str) -> Vec<(i32, &'static str)> {
    vec![(0, "LINE"), (8, "0"), (10, x0), (20, y0), (30, "0"), (11, x1), (21, y1), (31, "0")]
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn lines_chain_into_a_closed_outline_whatever_their_order_and_direction() {
    // A 60 × 70 rectangle far from the origin: bottom, right reversed, left, top reversed.
    let mut body = line("1000", "2000", "1060", "2000");
    body.extend(line("1060", "2070", "1060", "2000"));
    body.extend(line("1000", "2070", "1000", "2000"));
    body.extend(line("1000", "2070", "1060", "2070.004"));
    let d = parse(&entities(&body)).unwrap();
    assert_eq!(d.segments.len(), 4);
    assert_eq!(d.bbox(), Some([1000.0, 2000.0, 1060.0, 2070.004]));
    let paths = d.paths(0.05, 0.01);
    assert_eq!(paths.len(), 1);
    assert!(paths[0].closed);
    assert_eq!(paths[0].points.len(), 5);
    assert_eq!(paths[0].points.first(), paths[0].points.last());
}

#[test]
fn arcs_bound_and_flatten_within_tolerance() {
    // A quarter arc from 0° to 90° of radius 10 around (5, 5), and a half arc from 90° to 270°.
    let body =
        [(0, "ARC"), (10, "5"), (20, "5"), (40, "10"), (50, "0"), (51, "90"), (0, "ARC"), (10, "5"), (20, "5"), (40, "10"), (50, "90"), (51, "270")];
    let d = parse(&entities(&body)).unwrap();
    assert_eq!(d.segments.len(), 2);
    let [x0, y0, x1, y1] = d.bbox().unwrap();
    // The half arc reaches x = -5 at 180°; neither arc reaches y = -5 except the half arc's end.
    assert!(close(x0, -5.0) && close(y0, -5.0) && close(x1, 15.0) && close(y1, 15.0), "{x0} {y0} {x1} {y1}");
    let paths = d.paths(0.05, 0.01);
    assert_eq!(paths.len(), 1);
    for p in &paths[0].points {
        let r = (p[0] - 5.0).hypot(p[1] - 5.0);
        assert!(close(r, 10.0), "{p:?} is off the circle");
    }
    // Chords stay within the tolerance: adjacent points subtend at most 2·acos(1 − 0.05/10).
    let max = 2.0 * (1.0_f64 - 0.05 / 10.0).acos() + 1e-9;
    for w in paths[0].points.windows(2) {
        let a = (w[0][1] - 5.0).atan2(w[0][0] - 5.0);
        let b = (w[1][1] - 5.0).atan2(w[1][0] - 5.0);
        let d = (b - a).rem_euclid(std::f64::consts::TAU);
        assert!(d <= max, "{d}");
    }
}

#[test]
fn an_arc_wrapping_past_zero_degrees_takes_the_short_way() {
    let d = parse(&entities(&[(0, "ARC"), (10, "0"), (20, "0"), (40, "1"), (50, "350"), (51, "10")])).unwrap();
    let [x0, _, x1, _] = d.bbox().unwrap();
    // Through 0° (x = 1), not round through 180° (x = -1).
    assert!(close(x1, 1.0) && x0 > 0.98, "{x0} {x1}");
}

#[test]
fn circles_and_bulged_polylines_close() {
    let circle = parse(&entities(&[(0, "CIRCLE"), (10, "0"), (20, "0"), (40, "3")])).unwrap();
    let [x0, y0, x1, y1] = circle.bbox().unwrap();
    assert!(close(x0, -3.0) && close(y0, -3.0) && close(x1, 3.0) && close(y1, 3.0), "{x0} {y0} {x1} {y1}");
    assert!(circle.paths(0.05, 0.01)[0].closed);
    // A closed LWPOLYLINE of two vertices with bulge 1 each is a circle of radius 2 round (2, 0).
    let lw = [(0, "LWPOLYLINE"), (90, "2"), (70, "1"), (10, "0"), (20, "0"), (42, "1"), (10, "4"), (20, "0"), (42, "1")];
    let d = parse(&entities(&lw)).unwrap();
    assert_eq!(d.segments.len(), 2);
    let [x0, y0, x1, y1] = d.bbox().unwrap();
    assert!(close(x0, 0.0) && close(y0, -2.0) && close(x1, 4.0) && close(y1, 2.0), "{x0} {y0} {x1} {y1}");
    assert!(d.paths(0.05, 0.01)[0].closed);
}

#[test]
fn old_style_polylines_read_their_vertices() {
    let body = [
        (0, "POLYLINE"),
        (66, "1"),
        (70, "1"),
        (0, "VERTEX"),
        (10, "0"),
        (20, "0"),
        (0, "VERTEX"),
        (10, "10"),
        (20, "0"),
        (0, "VERTEX"),
        (10, "10"),
        (20, "5"),
        (0, "SEQEND"),
    ];
    let d = parse(&entities(&body)).unwrap();
    assert_eq!(d.segments.len(), 3);
    let p = &d.paths(0.05, 0.01)[0];
    assert!(p.closed);
    assert_eq!(p.points.len(), 4);
}

#[test]
fn a_downward_extrusion_mirrors_x() {
    let d = parse(&entities(&[(0, "CIRCLE"), (10, "5"), (20, "0"), (40, "1"), (210, "0"), (220, "0"), (230, "-1")])).unwrap();
    let [x0, _, x1, _] = d.bbox().unwrap();
    assert!(close(x0, -6.0) && close(x1, -4.0), "{x0} {x1}");
}

#[test]
fn attributes_hold_key_value_tags() {
    let body = [
        (0, "ATTDEF"),
        (10, "3"),
        (20, "4"),
        (1, ""),
        (2, "DESC:Telaio 70"),
        (0, "ATTDEF"),
        (1, "6500"),
        (2, "BL01"),
        (0, "ATTDEF"),
        (1, ""),
        (2, "dens:1.25"),
        (0, "TEXT"),
        (1, "ignored"),
    ];
    let d = parse(&entities(&body)).unwrap();
    assert_eq!(d.attribute("DESC"), Some("Telaio 70"));
    assert_eq!(d.attribute("bl01"), Some("6500"));
    assert_eq!(d.attribute("DENS"), Some("1.25"));
    assert_eq!(d.attribute("NONE"), None);
    assert_eq!(d.attributes[0].at, [3.0, 4.0]);
    // A label is not an attribute.
    assert_eq!(d.attribute("ignored"), None);
    assert_eq!(d.texts.len(), 1);
    assert_eq!(d.bbox(), None);
}

#[test]
fn latin1_text_decodes() {
    let mut bytes = entities(&[(0, "ATTDEF"), (1, ""), (2, "DESC:Profilo X")]);
    let at = bytes.windows(9).position(|w| w == b"Profilo X").unwrap();
    bytes[at + 8] = 0xe0; // 'à' in Latin-1, not valid UTF-8 on its own
    assert_eq!(parse(&bytes).unwrap().attribute("DESC"), Some("Profilo à"));
}

#[test]
fn only_the_entities_section_is_read() {
    let mut all = vec![(0, "SECTION"), (2, "BLOCKS"), (0, "BLOCK")];
    all.extend(line("0", "0", "999", "999"));
    all.extend([(0, "ENDBLK"), (0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")]);
    all.extend(line("0", "0", "1", "1"));
    all.extend([(0, "ENDSEC"), (0, "EOF")]);
    let d = parse(&dxf(&all)).unwrap();
    assert_eq!(d.segments.len(), 1);
    assert_eq!(d.bbox(), Some([0.0, 0.0, 1.0, 1.0]));
}

#[test]
fn hostile_drawings_are_refused_not_panicking() {
    assert!(matches!(parse(b"AutoCAD Binary DXF\r\n\x1a\0rest"), Err(FormatError::Corrupt(_))));
    assert!(parse(&entities(&[(0, "LINE"), (10, "nan"), (20, "0")])).is_err());
    assert!(parse(&entities(&[(0, "LINE"), (10, "1e300"), (20, "0")])).is_err());
    assert!(parse(&entities(&[(0, "LINE"), (10, "x")])).is_err());
    assert!(parse(&entities(&[(0, "LWPOLYLINE"), (70, "z")])).is_err());
    assert!(parse(b"abc\n0\n").is_err());
    assert!(parse(b"  0\nSECTION\n  2\nENTITIES\n 10").is_err());
    // An empty file and one without entities are empty drawings.
    assert_eq!(parse(b"").unwrap().segments.len(), 0);
    assert_eq!(parse(&dxf(&[(0, "EOF")])).unwrap().bbox(), None);
    // Zero radius, zero-length lines: nothing to draw, no division by zero.
    let d = parse(&entities(&[(0, "CIRCLE"), (40, "0"), (0, "LINE")])).unwrap();
    assert!(d.paths(0.05, 0.01).is_empty());
    // Too many entities.
    let mut many = vec![(0, "SECTION"), (2, "ENTITIES")];
    many.extend(std::iter::repeat_n((0, "POINT"), MAX_ENTITIES + 1));
    assert!(matches!(parse(&dxf(&many)), Err(FormatError::Corrupt(_))));
}

#[test]
fn many_endpoints_in_one_place_chain_quickly() {
    // 50 000 zero-area spokes all meeting at the origin: chaining must stay near linear.
    let segs: Vec<Segment> = (0..50_000).map(|i| Segment { a: [0.0, 0.0], b: [f64::from(i % 7 + 1), 1.0], bulge: 0.0 }).collect();
    let d = super::Drawing { segments: segs, ..Default::default() };
    let t = std::time::Instant::now();
    let paths = d.paths(0.05, 0.01);
    assert!(!paths.is_empty());
    assert!(t.elapsed().as_secs() < 10);
}

#[test]
fn truncated_and_flipped_drawings_never_panic() {
    let mut body = line("0", "0", "60", "0");
    body.extend([(0, "ARC"), (10, "30"), (20, "0"), (40, "30"), (50, "0"), (51, "180")]);
    body.extend([(0, "LWPOLYLINE"), (90, "3"), (70, "1"), (10, "0"), (20, "0"), (42, "-0.4"), (10, "5"), (20, "5"), (10, "9"), (20, "1")]);
    body.extend([(0, "POLYLINE"), (70, "1"), (0, "VERTEX"), (10, "1"), (20, "1"), (42, "3")]);
    let good = entities(&body);
    for cut in 0..good.len() {
        if let Ok(d) = parse(&good[..cut]) {
            let _ = d.paths(0.05, 0.01);
            let _ = d.bbox();
        }
    }
    let mut seed = 7_u32;
    for _ in 0..2000 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mut b = good.clone();
        let at = seed as usize % b.len();
        b[at] = b"0123456789.-eE \r\nX"[(seed >> 27) as usize % 18];
        if let Ok(d) = parse(&b) {
            let _ = d.paths(0.05, 0.01);
            let _ = d.bbox();
        }
    }
}

/// A drawing with a `BLOCKS` section holding `blocks` (name, base, body) and `body` as its
/// entities.
/// A block definition for [`with_blocks`]: its name, base point and entities.
type BlockDef = (&'static str, [&'static str; 2], Vec<(i32, &'static str)>);

fn with_blocks(blocks: &[BlockDef], body: &[(i32, &'static str)]) -> Vec<u8> {
    let mut all = vec![(0, "SECTION"), (2, "BLOCKS")];
    for (name, base, ents) in blocks {
        all.extend([(0, "BLOCK"), (8, "0"), (2, *name), (70, "0"), (10, base[0]), (20, base[1]), (30, "0")]);
        all.extend_from_slice(ents);
        all.extend([(0, "ENDBLK"), (8, "0")]);
    }
    all.extend([(0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")]);
    all.extend_from_slice(body);
    all.extend([(0, "ENDSEC"), (0, "EOF")]);
    dxf(&all)
}

/// A 10 × 10 square from its base corner (5, 5), with an attribute prompt.
fn square() -> Vec<(i32, &'static str)> {
    let mut v = line("5", "5", "15", "5");
    v.extend(line("15", "5", "15", "15"));
    v.extend(line("15", "15", "5", "15"));
    v.extend(line("5", "15", "5", "5"));
    v.extend([(0, "ATTDEF"), (10, "5"), (20, "5"), (1, ""), (2, "PROMPT")]);
    v
}

fn bbox_close(d: &super::Drawing, want: [f64; 4]) -> bool {
    d.bbox().is_some_and(|b| b.iter().zip(want).all(|(a, w)| (a - w).abs() < 1e-6))
}

#[test]
fn blocks_are_drawn_where_inserted_scaled_turned_and_repeated() {
    let sq = ("SQ", ["5", "5"], square());
    // Scaled twice on (100, 50).
    let d = parse(&with_blocks(std::slice::from_ref(&sq), &[(0, "INSERT"), (2, "sq"), (10, "100"), (20, "50"), (41, "2"), (42, "2")])).unwrap();
    assert_eq!(d.segments.len(), 4);
    assert!(bbox_close(&d, [100.0, 50.0, 120.0, 70.0]), "{:?}", d.bbox());
    assert!(d.attributes.is_empty(), "a block's attribute prompts are not the drawing's data");
    assert_eq!(d.paths(0.05, 0.01).len(), 1);
    // Turned a quarter: the square now runs to the left of the point.
    let d = parse(&with_blocks(std::slice::from_ref(&sq), &[(0, "INSERT"), (2, "SQ"), (10, "0"), (20, "0"), (50, "90")])).unwrap();
    assert!(bbox_close(&d, [-10.0, 0.0, 0.0, 10.0]), "{:?}", d.bbox());
    // Three columns 20 apart, and an insert of a block within a block.
    let two = ("TWO", ["0", "0"], vec![(0, "INSERT"), (2, "SQ"), (10, "0"), (20, "0"), (0, "INSERT"), (2, "SQ"), (10, "0"), (20, "30")]);
    let d = parse(&with_blocks(&[sq.clone(), two], &[(0, "INSERT"), (2, "TWO"), (10, "0"), (20, "0"), (70, "3"), (44, "20")])).unwrap();
    assert_eq!(d.segments.len(), 4 * 2 * 3);
    assert!(bbox_close(&d, [0.0, 0.0, 50.0, 40.0]), "{:?}", d.bbox());
    // An insert of a block not defined is skipped and counted; an attribute after an insert kept.
    let d = parse(&with_blocks(&[sq], &[(0, "INSERT"), (2, "NOPE"), (0, "ATTRIB"), (10, "1"), (20, "2"), (1, "x"), (2, "DESC:Telaio")])).unwrap();
    assert_eq!((d.segments.len(), d.skipped.get("INSERT").copied()), (0, Some(1)));
    assert_eq!(d.attribute("DESC"), Some("Telaio"));
}

#[test]
fn an_arc_scaled_one_way_becomes_an_ellipse_of_lines() {
    let circle = ("C", ["0", "0"], vec![(0, "CIRCLE"), (10, "0"), (20, "0"), (40, "10")]);
    let d = parse(&with_blocks(std::slice::from_ref(&circle), &[(0, "INSERT"), (2, "C"), (41, "2"), (42, "1")])).unwrap();
    assert!(d.segments.iter().all(|s| s.bulge == 0.0));
    let b = d.bbox().unwrap();
    assert!((b[0] + 20.0).abs() < 0.05 && (b[2] - 20.0).abs() < 0.05 && (b[1] + 10.0).abs() < 0.05 && (b[3] - 10.0).abs() < 0.05, "{b:?}");
    // Mirrored, it stays a circle, its arcs sweeping the other way.
    let d = parse(&with_blocks(&[circle], &[(0, "INSERT"), (2, "C"), (41, "-1"), (42, "1")])).unwrap();
    assert!(d.segments.iter().all(|s| s.bulge < 0.0));
    assert!(bbox_close(&d, [-10.0, -10.0, 10.0, 10.0]));
}

#[test]
fn blocks_inserted_into_themselves_or_too_often_are_refused_not_looping() {
    let me = ("ME", ["0", "0"], vec![(0, "INSERT"), (2, "ME")]);
    assert!(matches!(parse(&with_blocks(&[me], &[(0, "INSERT"), (2, "ME")])), Err(FormatError::Corrupt(_))));
    // 1000 copies of 1000 copies of 1000 lines.
    let mut lines = Vec::new();
    for _ in 0..1000 {
        lines.extend(line("0", "0", "1", "1"));
    }
    let a = ("A", ["0", "0"], lines);
    let b = ("B", ["0", "0"], vec![(0, "INSERT"), (2, "A"), (70, "1000"), (44, "1")]);
    let t = std::time::Instant::now();
    assert!(parse(&with_blocks(&[a.clone(), b.clone()], &[(0, "INSERT"), (2, "B"), (70, "1000"), (44, "1")])).is_err());
    assert!(t.elapsed().as_secs() < 10);
    // More copies than one insert may make, a block scaled out of range.
    assert!(parse(&with_blocks(std::slice::from_ref(&a), &[(0, "INSERT"), (2, "A"), (70, "100"), (71, "100")])).is_err());
    let far = ("FAR", ["0", "0"], line("0", "0", "10", "10"));
    assert!(parse(&with_blocks(&[far], &[(0, "INSERT"), (2, "FAR"), (41, "1e7"), (42, "1e7")])).is_err());
}

#[test]
fn splines_follow_their_curve() {
    // A quadratic Bézier from (0, 0) over (10, 10) to (20, 0): its top is (10, 5).
    let bezier = [(0, "SPLINE"), (70, "8"), (71, "2"), (72, "6"), (73, "3"), (40, "0"), (40, "0"), (40, "0"), (40, "1"), (40, "1"), (40, "1")];
    let mut body = bezier.to_vec();
    body.extend([(10, "0"), (20, "0"), (10, "10"), (20, "10"), (10, "20"), (20, "0")]);
    let d = parse(&entities(&body)).unwrap();
    assert!(bbox_close(&d, [0.0, 0.0, 20.0, 5.0]), "{:?}", d.bbox());
    // A quarter of the unit circle as a rational spline: every point on the circle.
    let mut body = vec![(0, "SPLINE"), (71, "2"), (40, "0"), (40, "0"), (40, "0"), (40, "1"), (40, "1"), (40, "1")];
    body.extend([(10, "1"), (20, "0"), (41, "1"), (10, "1"), (20, "1"), (41, "0.7071067811865476"), (10, "0"), (20, "1"), (41, "1")]);
    let d = parse(&entities(&body)).unwrap();
    assert!(d.segments.len() >= 4);
    for s in &d.segments {
        assert!((s.a[0].hypot(s.a[1]) - 1.0).abs() < 1e-9 && (s.b[0].hypot(s.b[1]) - 1.0).abs() < 1e-9, "{s:?}");
    }
    // Fit points only, closed: the outline through them.
    let d = parse(&entities(&[(0, "SPLINE"), (70, "1"), (71, "3"), (11, "0"), (21, "0"), (11, "10"), (21, "0"), (11, "10"), (21, "10")])).unwrap();
    assert_eq!(d.segments.len(), 3);
    assert!(d.paths(0.05, 0.01).first().is_some_and(|p| p.closed));
    // Knots that don't match: its control polygon. Junk degrees and weights never panic.
    let d = parse(&entities(&[(0, "SPLINE"), (71, "3"), (40, "0"), (10, "0"), (20, "0"), (10, "5"), (20, "5")])).unwrap();
    assert_eq!(d.segments.len(), 1);
    for junk in ["-1", "0", "99", "x"] {
        let _ = parse(&entities(&[(0, "SPLINE"), (71, junk), (40, "0"), (40, "1"), (10, "0"), (20, "0"), (41, "-5")]));
    }
}

#[test]
fn ellipses_flatten_on_their_curve() {
    let d = parse(&entities(&[(0, "ELLIPSE"), (10, "0"), (20, "0"), (11, "20"), (21, "0"), (40, "0.5")])).unwrap();
    assert!(bbox_close(&d, [-20.0, -10.0, 20.0, 10.0]), "{:?}", d.bbox());
    assert!(d.paths(0.05, 0.01).first().is_some_and(|p| p.closed));
    // The upper half only.
    let d =
        parse(&entities(&[(0, "ELLIPSE"), (10, "0"), (20, "0"), (11, "20"), (21, "0"), (40, "0.5"), (41, "0"), (42, "3.141592653589793")])).unwrap();
    let b = d.bbox().unwrap();
    assert!(b[1] > -1e-9 && (b[3] - 10.0).abs() < 1e-6, "{b:?}");
    // A flat or a degenerate one draws nothing.
    assert!(parse(&entities(&[(0, "ELLIPSE"), (11, "0"), (21, "0"), (40, "0.5")])).unwrap().segments.is_empty());
    assert!(parse(&entities(&[(0, "ELLIPSE"), (11, "5"), (21, "0"), (40, "7")])).unwrap().segments.is_empty());
}

#[test]
fn the_header_gives_the_units() {
    let with = |unit: &'static str| {
        let mut all = vec![(0, "SECTION"), (2, "HEADER"), (9, "$INSUNITS"), (70, unit), (0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")];
        all.extend(line("0", "0", "1", "1"));
        all.extend([(0, "ENDSEC"), (0, "EOF")]);
        parse(&dxf(&all)).unwrap().mm_per_unit
    };
    assert_eq!((with("4"), with("1"), with("5"), with("6")), (Some(1.0), Some(25.4), Some(10.0), Some(1000.0)));
    assert_eq!((with("0"), with("99"), with("x")), (None, None, None));
    assert_eq!(parse(&entities(&line("0", "0", "1", "1"))).unwrap().mm_per_unit, None);
    let mut d = parse(&entities(&line("1", "2", "3", "4"))).unwrap();
    d.scale(10.0);
    assert!(bbox_close(&d, [10.0, 20.0, 30.0, 40.0]));
}

#[test]
fn text_and_mtext_labels_are_kept_without_their_formatting() {
    let d = parse(&entities(&[
        (0, "TEXT"),
        (8, "0"),
        (10, "5"),
        (20, "-8"),
        (40, "2.5"),
        (1, "%%uTR5938%%u %%c12"),
        (0, "MTEXT"),
        (8, "0"),
        (10, "40"),
        (20, "-8"),
        (40, "3.5"),
        (3, "{\\fArial|b1;AB-1200}\\PTelaio\\~"),
        (1, "fisso \\S1^2; \\~mm"),
    ]))
    .unwrap();
    assert_eq!(d.texts.len(), 2);
    assert_eq!(d.texts[0].text, "TR5938 Ø12");
    assert!(close(d.texts[0].height, 2.5) && close(d.texts[0].at[0], 5.0) && close(d.texts[0].at[1], -8.0));
    assert_eq!(d.texts[1].text, "AB-1200 Telaio fisso 1/2 mm");
    assert!(close(d.texts[1].height, 3.5));
    // Labels make no segments, and are scaled with the drawing.
    assert!(d.segments.is_empty());
    let mut d = d;
    d.scale(2.0);
    assert!(close(d.texts[1].at[0], 80.0) && close(d.texts[1].height, 7.0));
}

#[test]
fn a_label_in_a_block_is_placed_with_the_insert() {
    let bytes = dxf(&[
        (0, "SECTION"),
        (2, "BLOCKS"),
        (0, "BLOCK"),
        (2, "TAG"),
        (10, "0"),
        (20, "0"),
        (0, "TEXT"),
        (10, "1"),
        (20, "0"),
        (40, "1"),
        (1, "P-1"),
        (0, "ENDBLK"),
        (0, "ENDSEC"),
        (0, "SECTION"),
        (2, "ENTITIES"),
        (0, "INSERT"),
        (2, "TAG"),
        (10, "100"),
        (20, "50"),
        (41, "2"),
        (42, "2"),
        (0, "ENDSEC"),
        (0, "EOF"),
    ]);
    let d = parse(&bytes).unwrap();
    assert_eq!(d.texts.len(), 1);
    assert!(close(d.texts[0].at[0], 102.0) && close(d.texts[0].at[1], 50.0) && close(d.texts[0].height, 2.0));
}
