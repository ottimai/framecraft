//! Calculation lines and node files: hand-built drawings and node records, with known answers.

use framecraft_catalog::Role;
use framecraft_geom::MeetingKind;

use super::calc_lines::{Nodes, calc_of, glass_thickness};
use super::import;
use super::tests::{dxf, zip_of};
use crate::dxf as drawing;

/// A `depth` × `face` box drawn the usual way (x through the depth, y along the face) from
/// (1500, −820), or turned (x along the face), with an attribute definition at each given point.
fn drawn(depth: f64, face: f64, turned: bool, desc: &str, marks: &[(&str, [f64; 2])]) -> Vec<u8> {
    let (x0, y0) = (1500.0, -820.0);
    let (w, h) = if turned { (face, depth) } else { (depth, face) };
    let (x1, y1) = (x0 + w, y0 + h);
    let mut s = String::from("  0\r\nSECTION\r\n  2\r\nENTITIES\r\n");
    for (a, b) in [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))] {
        s.push_str(&format!("  0\r\nLINE\r\n  8\r\n0\r\n 10\r\n{}\r\n 20\r\n{}\r\n 11\r\n{}\r\n 21\r\n{}\r\n", a.0, a.1, b.0, b.1));
    }
    s.push_str(&format!("  0\r\nATTDEF\r\n 10\r\n{x0}\r\n 20\r\n{y0}\r\n  1\r\n\r\n  2\r\nDESC:{desc}\r\n"));
    for (tag, [x, y]) in marks {
        s.push_str(&format!("  0\r\nATTDEF\r\n 10\r\n{}\r\n 20\r\n{}\r\n  1\r\n\r\n  2\r\n{tag}\r\n", x0 + x, y0 + y));
    }
    s.push_str("  0\r\nENDSEC\r\n  0\r\nEOF\r\n");
    s.into_bytes()
}

/// `v` as an 80-bit extended float, little-endian.
fn ext80(v: f64) -> [u8; 10] {
    let mut out = [0u8; 10];
    if v == 0.0 {
        return out;
    }
    let bits = v.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023 + 16383;
    let mantissa = (1u64 << 63) | ((bits & ((1u64 << 52) - 1)) << 11);
    out[..8].copy_from_slice(&mantissa.to_le_bytes());
    let se = (exp as u16) | if v < 0.0 { 0x8000 } else { 0 };
    out[8..].copy_from_slice(&se.to_le_bytes());
    out
}

/// A node record: the profiles in its slots (name, use code), the first one's place and the
/// second's along the elevation, and `extra` 400-byte blocks after it.
fn record(slots: &[(&str, u16)], first: [f64; 2], second: f64, extra: u16) -> Vec<u8> {
    let mut r = vec![0u8; 343 + 400 * usize::from(extra)];
    for (i, (name, code)) in slots.iter().enumerate() {
        let base = 4 + 43 * i;
        r[base..base + name.len()].copy_from_slice(name.as_bytes());
        r[base + 41..base + 43].copy_from_slice(&code.to_le_bytes());
    }
    r[149..159].copy_from_slice(&ext80(first[0]));
    r[159..169].copy_from_slice(&ext80(first[1]));
    r[185..195].copy_from_slice(&ext80(second));
    r[341..343].copy_from_slice(&extra.to_le_bytes());
    r
}

/// A node record placing glass in its bead or a bead on its profile: the first profile moved
/// `depth` through the depth, and the second's end line `result` from the first's start line.
fn seated(slots: &[(&str, u16)], depth: f64, result: f64) -> Vec<u8> {
    let mut r = record(slots, [depth, 0.0], 0.0, 0);
    r[221..231].copy_from_slice(&ext80(result));
    r
}

fn node_file(records: &[Vec<u8>]) -> Vec<u8> {
    let mut b = b"FILE_VERSION=3.0".to_vec();
    b.resize(17, 0);
    for r in records {
        b.extend_from_slice(r);
    }
    b
}

#[test]
fn extended_floats_round_trip() {
    for v in [0.0, 1.0, -1.0, 52.5, -7.25, 0.03125, 1234.75, 66.66] {
        let mut b = vec![0u8; 3];
        b.extend_from_slice(&ext80(v));
        let mut nodes = Nodes::default();
        // Read back through a node: the second profile's place is the value.
        let rec = record(&[("S\\F.DXF", 8050), ("S\\A.DXF", 8090)], [0.0, 0.0], v, 0);
        nodes.read(&node_file(&[rec])).unwrap();
        assert_eq!(nodes.places("S", "A"), vec![(("S".to_string(), "F".to_string()), v)], "{v}");
    }
}

#[test]
fn the_markers_give_the_lines_on_the_elevation_axis() {
    let d = drawing::parse(&drawn(70.0, 66.0, false, "Telaio", &[("VC_START", [10.0, 41.5]), ("VC_END", [10.0, 3.0])])).unwrap();
    let c = calc_of(&d, d.bbox().unwrap()).unwrap();
    assert_eq!((c.start, c.end, c.extent, c.turned), (41.5, Some(3.0), 66.0, false));
    // Turned a quarter: the lines are on x.
    let d = drawing::parse(&drawn(70.0, 66.0, true, "Telaio", &[("HC_START", [41.5, 10.0])])).unwrap();
    let c = calc_of(&d, d.bbox().unwrap()).unwrap();
    assert_eq!((c.start, c.end, c.extent, c.turned), (41.5, None, 66.0, true));
    // No start marker: no lines.
    let d = drawing::parse(&drawn(70.0, 66.0, false, "Telaio", &[("VC_END", [0.0, 3.0])])).unwrap();
    assert_eq!(calc_of(&d, d.bbox().unwrap()), None);
}

#[test]
fn nodes_keep_only_a_sash_on_its_frame_as_drawn() {
    let ok = record(&[("S70\\F100.DXF", 8050), ("S70\\S200.dxf", 8090)], [0.0, 0.0], 33.5, 0);
    let threshold = record(&[("S70/SG1.DXF", 8130), ("S70\\Z10.DXF", 8120)], [0.0, 0.0], 10.0, 1);
    // The frame moved along the elevation axis: left out. Moved through the depth only: kept.
    let moved = record(&[("S70\\F100.DXF", 8050), ("S70\\S200.DXF", 8090)], [0.0, 5.0], 30.0, 0);
    let deep = record(&[("S70\\F100.DXF", 8050), ("S70\\S200.DXF", 8090)], [5.0, 0.0], 31.0, 0);
    let three = record(&[("S70\\F100.DXF", 8050), ("S70\\S200.DXF", 8090), ("S70\\M30.DXF", 8060)], [0.0, 0.0], 30.0, 0);
    let mullion = record(&[("S70\\F100.DXF", 8050), ("S70\\M30.DXF", 8060)], [0.0, 0.0], 30.0, 0);
    let mut nodes = Nodes::default();
    nodes.read(&node_file(&[ok, threshold, moved, deep, three, mullion])).unwrap();
    let f100 = || ("S70".to_string(), "F100".to_string());
    assert_eq!(nodes.places("S70", "S200"), vec![(f100(), 33.5)]);
    assert_eq!(nodes.deep_places("S70", "S200"), vec![(f100(), 31.0)]);
    assert_eq!(nodes.places("S70", "Z10"), vec![(("S70".to_string(), "SG1".to_string()), 10.0)]);
    assert!(nodes.places("S70", "M30").is_empty());
    // Not a node file, and one cut short: an error each, never a panic.
    assert_eq!(Nodes::default().read(b"x").unwrap_err(), "not a node file");
    let mut short = node_file(&[record(&[("S\\F.DXF", 8050), ("S\\A.DXF", 8090)], [0.0, 0.0], 1.0, 2)]);
    short.truncate(17 + 343 + 10);
    assert!(Nodes::default().read(&short).unwrap_err().starts_with("cut short"));
}

#[test]
fn damaged_node_files_never_panic() {
    let good = node_file(&[record(&[("S70\\F100.DXF", 8050), ("S70\\S200.DXF", 8090)], [0.0, 0.0], 33.5, 0)]);
    for cut in 0..good.len() {
        let _ = Nodes::default().read(&good[..cut]);
    }
    let mut junk = good.clone();
    for (i, b) in junk.iter_mut().enumerate().skip(17) {
        *b = (i * 37 % 251) as u8;
    }
    let _ = Nodes::default().read(&junk);
    // Infinite, NaN and absurd places are not read.
    for se in [0x7fffu16, 0xffff, 0x4100] {
        let mut b = good.clone();
        b[17 + 185 + 8..17 + 185 + 10].copy_from_slice(&se.to_le_bytes());
        let mut n = Nodes::default();
        n.read(&b).unwrap();
        assert!(n.places("S70", "S200").is_empty(), "{se:#x}");
    }
}

/// S70: frame F100 (66 mm drawn, its light from 41.5), a reduced frame F050, a sash S200 that
/// overlaps F100 by 8 on most of its nodes and F050 by 6 on more of them, mullion M30 (84 mm drawn,
/// 64 between its lines), a flush door leaf S300 (−5 on the frame), threshold SG1 and bottom
/// rail Z10 (turned), and a bead that keeps its extent.
fn archive_with_nodes() -> Vec<u8> {
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let node = |outer: &str, uo: u16, inner: &str, ui: u16, v: f64| record(&[(outer, uo), (inner, ui)], [0.0, 0.0], v, 0);
    let mut records = vec![
        node("S70\\F100.DXF", 8050, "S70\\S200.DXF", 8090, 33.5),
        node("S70\\F100.DXF", 8050, "S70\\S200.DXF", 8090, 33.5),
        node("S70\\F100.DXF", 8050, "S70\\S200.DXF", 8090, 31.5),
        node("S70\\F100.DXF", 8050, "S70\\S300.DXF", 8090, 46.5),
        // A sliding track listed as a frame: far out of range, left out.
        node("S70\\F100.DXF", 8050, "S70\\S300.DXF", 8090, 0.0),
        node("S70\\SG1.DXF", 8130, "S70\\Z10.DXF", 8120, 14.0),
        node("S70\\F100.DXF", 8050, "S70\\Z10.DXF", 8120, 33.5),
    ];
    records.extend((0..3).map(|_| node("S70\\F050.DXF", 8050, "S70\\S200.DXF", 8090, 24.0)));
    zip_of(&[
        dxf("S70", "S70", "F100", drawn(70.0, 66.0, false, "Telaio 70", &[("VC_START", [10.0, 41.5]), ("VC_END", [10.0, 3.0])])),
        dxf("S70", "S70", "F050", drawn(70.0, 50.0, false, "Telaio ridotto", &[("VC_START", [10.0, 30.0])])),
        dxf("S70", "S70", "S200", drawn(78.0, 80.0, false, "Anta", &[("VC_START", [10.0, 52.0])])),
        dxf("S70", "S70", "S300", drawn(78.0, 95.0, false, "Anta porta", &[("VC_START", [10.0, 70.0])])),
        dxf("S70", "S70", "M30", drawn(70.0, 84.0, false, "Montante", &[("VC_START", [10.0, 74.0]), ("VC_END", [10.0, 10.0])])),
        dxf("S70", "S70", "SG1", drawn(70.0, 20.0, false, "Soglia", &[("VC_START", [10.0, 18.0])])),
        dxf("S70", "S70", "Z10", drawn(78.0, 140.0, true, "Zoccolo", &[("HC_START", [110.0, 10.0])])),
        dxf("S70", "S70", "B24", drawn(20.0, 12.0, false, "Fermavetro", &[("VC_START", [5.0, 6.0])])),
        // A start past the drawing: the extent stays.
        dxf("S70", "S70", "F900", drawn(70.0, 40.0, false, "Telaio largo", &[("VC_START", [10.0, 400.0])])),
        ("Profili/ACME/S70/Nod/S70.NOD".into(), node_file(&records)),
        ("Profili/ACME/S70/nod/JUNK.nod".into(), b"not one".to_vec()),
        t("pru", "S70;F100;8050\nS70;F050;8050\nS70;F900;8050\nS70;S200;8090\nS70;S300;8090\nS70;M30;8060\nS70;B24;8180\nS70;Z10;8120\nS70;SG1;8130"),
        t("prt", "S70;F100;Telaio 70;1;0;41,6;0\nS70;S200;Anta;1;0;41.6;0\nS70;S300;Anta porta;1;0;41.6;0\nS70;Z10;Zoccolo;1;0;41.6;0"),
        t("pns", "A1;Bead;F.IRD;0.5;S70;24;41.6;S70|B24;;0"),
    ])
}

#[test]
fn calculation_lines_and_nodes_set_faces_and_overlaps() {
    let import = import("acme.fpz", &archive_with_nodes()).unwrap();
    let s = import.catalog.series("S70").unwrap();
    let p = |code: &str| s.profiles.iter().find(|p| p.code == code).unwrap();
    assert_eq!((s.defaults.frame.as_str(), s.defaults.sash.as_str(), s.defaults.threshold.as_str()), ("F100", "S200", "SG1"));
    // Faces: up to the light's start for frames, sashes, thresholds and rails; between the lines
    // for the mullion; the bead and the frame whose line is off the drawing keep their extent.
    let faces: Vec<(&str, f64)> = ["F100", "F050", "S200", "S300", "M30", "SG1", "Z10", "B24", "F900"].iter().map(|c| (*c, p(c).face)).collect();
    assert_eq!(
        faces,
        [("F100", 41.5), ("F050", 30.0), ("S200", 52.0), ("S300", 70.0), ("M30", 64.0), ("SG1", 18.0), ("Z10", 110.0), ("B24", 12.0), ("F900", 40.0)]
    );
    // The turned rail is read with its face along x: 140 long, 78 deep.
    assert_eq!(p("Z10").depth, 78.0);
    // Overlaps: S200 on the default frame F100 (8 twice, 10 once), even though the reduced
    // frame's nodes are more; the flush leaf sits 5 inside its light; the rail on the threshold.
    assert_eq!(p("S200").overlap, 8.0);
    assert_eq!(p("S300").overlap, -5.0);
    assert_eq!(p("Z10").overlap, 4.0);
    let c = import.report.calc;
    assert_eq!((c.drawings, c.turned, c.faces, c.wings), (9, 1, 7, 1));
    assert_eq!(p("F100").wing, 3.0);
    assert_eq!((c.node_files, c.joints, c.overlaps, c.overlaps_default), (1, 10, 3, 3));
    assert!(import.report.skipped.iter().any(|s| s == "Profili/ACME/S70/nod/JUNK.nod: not a node file"), "{:?}", import.report.skipped);
    assert!(import.report.notes.iter().any(|n| n.contains("7 profiles take their face") && n.contains("gave 3 sashes")), "{:?}", import.report.notes);
    import.catalog.validate().unwrap();
}

#[test]
fn a_sash_without_nodes_on_the_default_frame_takes_the_most_common_overlap() {
    let node = |outer: &str, v: f64| record(&[(outer, 8050), ("S70\\S200.DXF", 8090)], [0.0, 0.0], v, 0);
    let mut records = vec![node("S70\\F050.DXF", 24.0), node("S70\\F050.DXF", 24.0), node("S70\\F050.DXF", 22.0)];
    // A frame without lines gives nothing.
    records.push(node("S70\\X9.DXF", 1.0));
    let zip = zip_of(&[
        dxf("S70", "S70", "F100", drawn(70.0, 66.0, false, "Telaio 70", &[("VC_START", [10.0, 41.5])])),
        dxf("S70", "S70", "F050", drawn(70.0, 50.0, false, "Telaio ridotto", &[("VC_START", [10.0, 30.0])])),
        dxf("S70", "S70", "X9", drawn(70.0, 50.0, false, "Telaio X", &[])),
        dxf("S70", "S70", "S200", drawn(78.0, 80.0, false, "Anta", &[("VC_START", [10.0, 52.0])])),
        ("Profili/ACME/S70/Nod/S70.NOD".into(), node_file(&records)),
        ("Accessori/ACME/Acme.pru".into(), b"S70;F050;8050\r\nS70;F100;8050\r\nS70;X9;8050\r\nS70;S200;8090".to_vec()),
        // F100 has the sash's rebate: the default frame.
        ("Accessori/ACME/Acme.prt".into(), b"S70;F100;Telaio 70;1;0;41,6;0\r\nS70;S200;Anta;1;0;41.6;0".to_vec()),
    ]);
    let import = import("acme.fpz", &zip).unwrap();
    let s = import.catalog.series("S70").unwrap();
    assert_eq!(s.defaults.frame, "F100");
    let sash = s.profiles.iter().find(|p| p.code == "S200").unwrap();
    assert_eq!((sash.role, sash.overlap), (Role::Sash, 6.0));
    assert_eq!((import.report.calc.overlaps, import.report.calc.overlaps_default), (1, 0));
}

#[test]
fn a_frames_end_line_off_its_edge_is_its_wing() {
    let zip = zip_of(&[
        // A Z frame: the light starts 50 from the edge, the window is measured 22 in.
        dxf("S70", "S70", "F100", drawn(70.0, 66.0, false, "Telaio Z", &[("VC_START", [10.0, 50.0]), ("VC_END", [10.0, 22.0])])),
        // An L frame's end line is its edge, within half a millimetre.
        dxf("S70", "S70", "F050", drawn(70.0, 30.0, false, "Telaio L", &[("VC_START", [10.0, 28.0]), ("VC_END", [10.0, 0.2])])),
        // An end line at the start is not a wing.
        dxf("S70", "S70", "F070", drawn(70.0, 40.0, false, "Telaio", &[("VC_START", [10.0, 30.0]), ("VC_END", [10.0, 29.5])])),
        dxf("S70", "S70", "SG1", drawn(70.0, 20.0, false, "Soglia", &[("VC_START", [10.0, 18.0]), ("VC_END", [10.0, 4.0])])),
        // A sash's and a mullion's end lines are not where the window is measured.
        dxf("S70", "S70", "S200", drawn(78.0, 80.0, false, "Anta", &[("VC_START", [10.0, 48.0]), ("VC_END", [10.0, 17.5])])),
        dxf("S70", "S70", "M30", drawn(70.0, 84.0, false, "Montante", &[("VC_START", [10.0, 74.0]), ("VC_END", [10.0, 10.0])])),
        (
            "Accessori/ACME/Acme.pru".into(),
            b"S70;F100;8050\r\nS70;F050;8050\r\nS70;F070;8050\r\nS70;SG1;8130\r\nS70;S200;8090\r\nS70;M30;8060".to_vec(),
        ),
    ]);
    let import = import("acme.fpz", &zip).unwrap();
    let s = import.catalog.series("S70").unwrap();
    let got: Vec<(&str, f64, f64)> = ["F100", "F050", "F070", "SG1", "S200", "M30"]
        .iter()
        .map(|c| s.profiles.iter().find(|p| p.code == *c).map(|p| (*c, p.face, p.wing)).unwrap())
        .collect();
    assert_eq!(got, [("F100", 50.0, 22.0), ("F050", 28.0, 0.0), ("F070", 30.0, 0.0), ("SG1", 18.0, 4.0), ("S200", 48.0, 0.0), ("M30", 64.0, 0.0)]);
    assert_eq!(import.report.calc.wings, 2);
    assert!(import.report.notes.iter().any(|n| n.contains("2 frames and thresholds have their end line off")), "{:?}", import.report.notes);
    import.catalog.validate().unwrap();
}

#[test]
fn nodes_keep_beads_glass_and_bars_on_their_frames() {
    let key = |s: &str, c: &str| (s.to_string(), c.to_string());
    let records = [
        seated(&[("S70\\S200.DXF", 8090), ("COM\\B24.DXF", 8180)], 0.0, 1.5),
        // Glass in a bead drawn moved through the depth: still read.
        seated(&[("COM\\B24.DXF", 8180), ("S70\\V24.DXF", 8510)], 23.5, -12.5),
        seated(&[("COM\\B24.DXF", 8270), ("S70\\P24.DXF", 8500)], 0.0, -13.0),
        record(&[("S70\\F100.DXF", 8050), ("S70\\M30.DXF", 8060)], [0.0, 0.0], 37.0, 0),
        record(&[("S70\\SG1.DXF", 8130), ("S70\\T40.DXF", 8070)], [12.0, 0.0], 14.0, 0),
        // Moved along the elevation, or with a third profile: left out.
        record(&[("S70\\F100.DXF", 8050), ("S70\\M30.DXF", 8060)], [0.0, 3.0], 30.0, 0),
        seated(&[("S70\\S200.DXF", 8090), ("COM\\B24.DXF", 8180), ("S70\\V24.DXF", 8510)], 0.0, 9.0),
        // A frame moved through the depth on its sash (an outward-opening sash): read.
        record(&[("S70\\F100.DXF", 8050), ("S70\\S200.DXF", 8090)], [78.0, 0.0], 30.0, 0),
    ];
    let mut nodes = Nodes::default();
    nodes.read(&node_file(&records)).unwrap();
    assert_eq!(nodes.bead_places("S70", "S200"), vec![(key("COM", "B24"), 1.5)]);
    assert_eq!(nodes.seat_places("COM", "B24"), vec![-12.5, -13.0]);
    assert_eq!(nodes.reaches("S70", "M30"), vec![(key("S70", "F100"), 37.0)]);
    assert_eq!(nodes.reaches("S70", "T40"), vec![(key("S70", "SG1"), 14.0)]);
    assert!(nodes.places("S70", "S200").is_empty());
    assert_eq!(nodes.deep_places("S70", "S200"), vec![(key("S70", "F100"), 30.0)]);
}

#[test]
fn an_outward_sash_takes_its_overlap_from_the_frame_moved_through_the_depth() {
    // Outward-opening sashes are drawn with the frame moved through the depth (by its own
    // depth); some series move both profiles. Either way S200's outer edge is 35.5 from the
    // frame's outer edge, so it overlaps F100's light (from 41.5) by 6.
    let node = |sash: &str, depth: f64, v: f64| record(&[("S70\\F100.DXF", 8050), (sash, 8090)], [depth, 0.0], v, 0);
    let records = [
        node("S70\\S200.DXF", 70.0, 35.5),
        node("S70\\S200.DXF", 47.2, 35.5),
        // S300 has a node as drawn (overlap 8): it wins over two moved through the depth (2).
        node("S70\\S300.DXF", 0.0, 33.5),
        node("S70\\S300.DXF", 60.0, 39.5),
        node("S70\\S300.DXF", 60.0, 39.5),
    ];
    let zip = zip_of(&[
        dxf("S70", "S70", "F100", drawn(70.0, 66.0, false, "Telaio 70", &[("VC_START", [10.0, 41.5])])),
        dxf("S70", "S70", "S200", drawn(78.0, 80.0, false, "Anta", &[("VC_START", [10.0, 52.0])])),
        dxf("S70", "S70", "S300", drawn(78.0, 80.0, false, "Anta", &[("VC_START", [10.0, 52.0])])),
        ("Profili/ACME/S70/Nod/S70.NOD".into(), node_file(&records)),
        ("Accessori/ACME/Acme.pru".into(), b"S70;F100;8050\r\nS70;S200;8090\r\nS70;S300;8090".to_vec()),
    ]);
    let import = import("acme.fpz", &zip).unwrap();
    let s = import.catalog.series("S70").unwrap();
    let overlap = |code: &str| s.profiles.iter().find(|p| p.code == code).map(|p| (p.role, p.overlap));
    assert_eq!(overlap("S200"), Some((Role::Sash, 6.0)));
    assert_eq!(overlap("S300"), Some((Role::Sash, 8.0)));
    assert_eq!(import.report.calc.overlaps, 2);
    import.catalog.validate().unwrap();
}

/// S70 again: sash S200 (its glass from 52), frame F100 (from 41.5) and the reduced F050 (from
/// 30), mullion M30 and transom T40, and beads B24 (lines at 18 and 2.5, so 15.5 across) and B30
/// (20 and 0) kept in the common series.
fn archive_with_glass_nodes() -> Vec<u8> {
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let bead = |holder: &str, use_code: u16, bead: &str, v: f64| seated(&[(holder, use_code), (bead, 8180)], 0.0, v);
    let reach = |frame: &str, bar: &str, use_code: u16, v: f64| record(&[(frame, 8050), (bar, use_code)], [0.0, 0.0], v, 0);
    let mut records = vec![
        // The glass sits 12.5 in front of B24's start, 13 of B30's (once 15).
        seated(&[("COM\\B24.DXF", 8180), ("S70\\V24.DXF", 8510)], 23.5, -12.5),
        seated(&[("COM\\B24.DXF", 8180), ("S70\\V24.DXF", 8510)], 23.5, -12.5),
        seated(&[("COM\\B30.DXF", 8180), ("S70\\V24.DXF", 8510)], 0.0, -13.0),
        seated(&[("COM\\B30.DXF", 8180), ("S70\\V24.DXF", 8510)], 0.0, -15.0),
        // S200: B24 on its start line (glass 3 in front of it) twice, B30 1 in front (glass 8).
        bead("S70\\S200.DXF", 8090, "COM\\B24.DXF", 0.0),
        bead("S70\\S200.DXF", 8090, "COM\\B24.DXF", 0.0),
        bead("S70\\S200.DXF", 8090, "COM\\B30.DXF", 1.0),
        // A bead on another face of the frame: the glass 25 away, left out.
        bead("S70\\F100.DXF", 8050, "COM\\B24.DXF", 22.0),
        bead("S70\\F100.DXF", 8050, "COM\\B30.DXF", 1.0),
        // A bead the drawings don't have: nothing.
        bead("S70\\M30.DXF", 8060, "COM\\B99.DXF", 0.0),
        // M30 reaches 4.5 into the default frame twice; on the reduced frame flush, three times.
        reach("S70\\F100.DXF", "S70\\M30.DXF", 8060, 37.0),
        reach("S70\\F100.DXF", "S70\\M30.DXF", 8060, 37.0),
        // A coupling bar far into the frame: left out.
        reach("S70\\F100.DXF", "S70\\M30.DXF", 8060, 2.0),
    ];
    records.extend((0..3).map(|_| reach("S70\\F050.DXF", "S70\\M30.DXF", 8060, 30.0)));
    // T40 only on the reduced frame: 5 more often than 3.
    records.extend([28.0, 25.0, 25.0].map(|v| reach("S70\\F050.DXF", "S70\\T40.DXF", 8070, v)));
    zip_of(&[
        dxf("S70", "S70", "F100", drawn(70.0, 66.0, false, "Telaio 70", &[("VC_START", [10.0, 41.5])])),
        dxf("S70", "S70", "F050", drawn(70.0, 50.0, false, "Telaio ridotto", &[("VC_START", [10.0, 30.0])])),
        dxf("S70", "S70", "S200", drawn(78.0, 80.0, false, "Anta", &[("VC_START", [10.0, 52.0])])),
        dxf("S70", "S70", "M30", drawn(70.0, 84.0, false, "Montante", &[("VC_START", [10.0, 74.0]), ("VC_END", [10.0, 10.0])])),
        dxf("S70", "S70", "T40", drawn(70.0, 84.0, false, "Traverso", &[("VC_START", [10.0, 74.0]), ("VC_END", [10.0, 10.0])])),
        dxf("COM", "COM", "B24", drawn(20.0, 20.0, false, "Fermavetro", &[("VC_START", [5.0, 18.0]), ("VC_END", [5.0, 2.5])])),
        dxf("COM", "COM", "B30", drawn(20.0, 20.0, false, "Fermavetro", &[("VC_START", [5.0, 20.0]), ("VC_END", [5.0, 0.0])])),
        ("Profili/ACME/S70/Nod/S70.NOD".into(), node_file(&records)),
        t("pru", "S70;F100;8050\nS70;F050;8050\nS70;S200;8090\nS70;M30;8060\nS70;T40;8070\nCOM;B24;8180\nCOM;B30;8180"),
        t("prt", "S70;F100;Telaio 70;1;0;41,6;0\nS70;S200;Anta;1;0;41.6;0"),
        t("pns", "A1;Bead;F.IRD;0.5;S70;24;41.6;COM|B24;;0"),
    ])
}

#[test]
fn glass_and_bar_nodes_set_glass_bites_and_reaches() {
    let import = import("acme.fpz", &archive_with_glass_nodes()).unwrap();
    let s = import.catalog.series("S70").unwrap();
    let p = |code: &str| s.profiles.iter().find(|p| p.code == code).unwrap();
    assert_eq!(s.defaults.frame, "F100");
    // S200: the glass 3 in front of its start line by B24 twice (0 + 15.5 − 12.5), 8 by B30
    // once (1 + 20 − 13): it stops 3 short. F100 has only B30 in range: 8.
    assert_eq!((p("S200").glass_bite, p("F100").glass_bite), (-3.0, -8.0));
    // No usable bead node: the bite stays.
    assert_eq!((p("M30").glass_bite, p("F050").glass_bite), (0.0, 0.0));
    // M30 reaches 4.5 into the default frame, though its reduced-frame nodes are more; T40 has
    // only reduced-frame nodes and takes their most common.
    assert_eq!((p("M30").engagement, p("T40").engagement), (4.5, 5.0));
    let c = import.report.calc;
    assert_eq!((c.glass_nodes, c.glass_bites), (10, 2));
    assert_eq!((c.divider_nodes, c.engagements, c.engagements_default), (9, 2, 1));
    assert!(
        import.report.notes.iter().any(|n| n.contains("gave 2 profiles where their glass") && n.contains("gave 2 mullions")),
        "{:?}",
        import.report.notes
    );
    import.catalog.validate().unwrap();
}

#[test]
fn a_profile_holding_its_glass_takes_its_place_from_its_own_glass_nodes() {
    let glass = |holder: &str, v: f64| seated(&[(holder, 8090), ("S70\\V24.DXF", 8510)], 0.0, v);
    let records = [
        // A slide-in sash: its glass 10 short of its start line, twice; a thicker glass 7.84.
        glass("S70\\S203.DXF", 10.0),
        glass("S70\\S203.DXF", 10.0),
        glass("S70\\S203.DXF", 7.84),
        // Its start line at its sightline: the glass runs 16.75 into it.
        glass("S70\\S204.DXF", -16.75),
        glass("S70\\S204.DXF", -16.75),
        // Beyond its outer edge (its face is 52): of another face, left out.
        glass("S70\\S205.DXF", -60.0),
        // S200's bead gives its place (3 short, as B24 holds it): its own glass node is not used.
        seated(&[("S70\\S200.DXF", 8090), ("COM\\B24.DXF", 8180)], 0.0, 0.0),
        seated(&[("COM\\B24.DXF", 8180), ("S70\\V24.DXF", 8510)], 0.0, -12.5),
        glass("S70\\S200.DXF", 10.0),
    ];
    let sash = |code: &str, face: f64| dxf("S70", "S70", code, drawn(78.0, 80.0, false, "Anta", &[("VC_START", [10.0, face])]));
    let zip = zip_of(&[
        dxf("S70", "S70", "F100", drawn(70.0, 66.0, false, "Telaio 70", &[("VC_START", [10.0, 41.5])])),
        sash("S200", 52.0),
        sash("S203", 43.0),
        sash("S204", 72.0),
        sash("S205", 52.0),
        dxf("COM", "COM", "B24", drawn(20.0, 20.0, false, "Fermavetro", &[("VC_START", [5.0, 18.0]), ("VC_END", [5.0, 2.5])])),
        ("Profili/ACME/S70/Nod/S70.NOD".into(), node_file(&records)),
        (
            "Accessori/ACME/Acme.pru".into(),
            b"S70;F100;8050\r\nS70;S200;8090\r\nS70;S203;8090\r\nS70;S204;8090\r\nS70;S205;8090\r\nCOM;B24;8180".to_vec(),
        ),
    ]);
    let import = import("acme.fpz", &zip).unwrap();
    let s = import.catalog.series("S70").unwrap();
    let bite = |code: &str| s.profiles.iter().find(|p| p.code == code).map(|p| p.glass_bite);
    assert_eq!(bite("S203"), Some(-10.0));
    assert_eq!(bite("S204"), Some(16.75));
    assert_eq!(bite("S205"), Some(0.0));
    assert_eq!(bite("S200"), Some(-3.0));
    let c = import.report.calc;
    assert_eq!((c.glass_nodes, c.glass_bites), (9, 3));
    import.catalog.validate().unwrap();
}

/// The local frame's three markers with the origin at `origin`, the light towards `intern` and
/// the inside towards `hot` (each a unit step from the origin), relative to the drawing's corner.
fn lcs(origin: [f64; 2], intern: [f64; 2], hot: [f64; 2]) -> [(&'static str, [f64; 2]); 3] {
    let step = |d: [f64; 2]| [origin[0] + 10.0 * d[0], origin[1] + 10.0 * d[1]];
    [("FP_LCS_ORIG", origin), ("FP_LCS_INTERN", step(intern)), ("FP_LCS_HOT", step(hot))]
}

#[test]
fn the_local_frame_says_which_side_the_lines_are_measured_from() {
    let calc = |depth: f64, face: f64, turned: bool, marks: &[(&str, [f64; 2])]| {
        let d = drawing::parse(&drawn(depth, face, turned, "Telaio", marks)).unwrap();
        let c = calc_of(&d, d.bbox().unwrap()).unwrap();
        (c.start, c.end, c.extent, c.turned, c.face_from_max, c.depth_from_max)
    };
    // Drawn the usual way with the origin at the extent's top right, the light below it and the
    // inside to its left (Aluk's PL80 frame K154): the start is 78 down from the top, not 36 up.
    let mut marks = vec![("VC_START", [10.0, 36.0]), ("VC_END", [10.0, 114.0])];
    marks.extend(lcs([140.0, 114.0], [0.0, -1.0], [-1.0, 0.0]));
    assert_eq!(calc(140.0, 114.0, false, &marks), (78.0, Some(0.0), 114.0, false, true, true));
    // Turned, the origin at the extent's right (Aluk's 45N sash K1345): 69 from the right.
    let mut marks = vec![("HC_START", [22.0, 0.3]), ("HC_END", [69.5, 44.7])];
    marks.extend(lcs([91.0, 45.0], [-1.0, 0.0], [0.0, -1.0]));
    assert_eq!(calc(45.0, 91.0, true, &marks), (69.0, Some(21.5), 91.0, true, true, true));
    // The origin at the minimum, the inside the other way: the lines from the minimum.
    let mut marks = vec![("VC_START", [10.0, 41.5])];
    marks.extend(lcs([0.0, 0.0], [0.0, 1.0], [1.0, 0.0]));
    assert_eq!(calc(70.0, 66.0, false, &marks), (41.5, None, 66.0, false, false, false));
    let mut marks = vec![("VC_START", [10.0, 41.5])];
    marks.extend(lcs([70.0, 0.0], [0.0, 1.0], [-1.0, 0.0]));
    assert_eq!(calc(70.0, 66.0, false, &marks), (41.5, None, 66.0, false, false, true));
    // A frame off the extent's side, or not along the drawing's axes, or cut short: from the
    // minimum, as without one.
    for frame in
        [lcs([140.0, 100.0], [0.0, -1.0], [-1.0, 0.0]), lcs([140.0, 114.0], [-1.0, -1.0], [-1.0, 0.0]), lcs([140.0, 114.0], [-1.0, 0.0], [0.0, -1.0])]
    {
        let mut marks = vec![("VC_START", [10.0, 36.0])];
        marks.extend(frame);
        let (start, _, _, _, from_max, _) = calc(140.0, 114.0, false, &marks);
        assert_eq!((start, from_max), (36.0, false), "{frame:?}");
    }
    let marks = [("VC_START", [10.0, 36.0]), ("FP_LCS_ORIG", [140.0, 114.0]), ("FP_LCS_INTERN", [140.0, 104.0])];
    assert!(!calc(140.0, 114.0, false, &marks).4);
}

#[test]
fn a_profile_drawn_from_its_far_side_takes_its_face_and_section_from_it() {
    // PL80-like: a 140 deep, 114 wide frame drawn with its outer edge at the top and its inside
    // to the left, a notch drawn at the bottom left: the inside of the light, near the warm side.
    let mut marks = vec![("VC_START", [10.0, 36.0]), ("VC_END", [10.0, 114.0])];
    marks.extend(lcs([140.0, 114.0], [0.0, -1.0], [-1.0, 0.0]));
    let mut frame = String::from_utf8(drawn(140.0, 114.0, false, "Telaio", &marks)).unwrap();
    let notch = "  0\r\nLINE\r\n  8\r\n0\r\n 10\r\n1505\r\n 20\r\n-815\r\n 11\r\n1510\r\n 21\r\n-815\r\n";
    frame = frame.replacen("  0\r\nATTDEF", &format!("{notch}  0\r\nATTDEF"), 1);
    let zip = zip_of(&[
        dxf("P80", "P80", "K154", frame.into_bytes()),
        ("Accessori/ACME/Acme.pru".into(), b"P80;K154;8050\r\n".to_vec()),
        ("Accessori/ACME/Acme.prt".into(), b"P80;K154;Telaio;1;0;41.6;0\r\n".to_vec()),
    ]);
    let import = import("acme.fpz", &zip).unwrap();
    let p = import.catalog.series("P80").unwrap().profiles.iter().find(|p| p.code == "K154").unwrap().clone();
    assert_eq!((p.face, p.depth), (78.0, 140.0));
    // The notch, 5 to 10 mm in from the drawing's left and 5 up from its bottom, is 109 from the
    // outer edge along the face and 130 to 135 from the outside through the depth.
    assert!(p.section.iter().any(|path| path == &vec![[109.0, 135.0], [109.0, 130.0]]), "{:?}", p.section);
    assert_eq!((import.report.calc.drawings, import.report.calc.from_max), (1, 1));
}

/// A sash–sash node: the two leaves and an optional third profile, the first leaf at `a` and the
/// second at `b` along the elevation axis, with the mirror flags of the first (byte 147) and the
/// second (173).
fn meeting(slots: &[(&str, u16)], a: f64, b: f64, mirrored: [u8; 2]) -> Vec<u8> {
    let mut r = record(slots, [0.0, a], b, 0);
    r[147] = mirrored[0];
    r[173] = mirrored[1];
    r
}

#[test]
fn sash_sash_nodes_give_the_cover_and_the_rebated_stile() {
    let key = |s: &str, c: &str| (s.to_string(), c.to_string());
    let (s200, z210, c67) = (("S70\\S200.DXF", 8090), ("S70\\Z210.DXF", 8090), ("S70\\C67.DXF", 0));
    let records = [
        // ECO68's two: the cover's leaves 5 apart, the first mirrored; the rebated stile passing
        // the sash by 31, the second mirrored.
        meeting(&[s200, s200, c67], -33.5, -28.5, [1, 0]),
        meeting(&[z210, s200], 12.0, 43.0, [0, 1]),
        // Neither or both mirrored, a third profile of another use, two different leaves with a
        // cover, the same leaf without one, a gap past any window: left out.
        meeting(&[s200, s200, c67], 0.0, 5.0, [0, 0]),
        meeting(&[s200, s200, c67], 0.0, 5.0, [1, 1]),
        meeting(&[s200, s200, ("S70\\M30.DXF", 8060)], 0.0, 5.0, [1, 0]),
        meeting(&[z210, s200, c67], 0.0, 5.0, [1, 0]),
        meeting(&[s200, s200], 0.0, 5.0, [1, 0]),
        meeting(&[z210, s200], 0.0, 500.0, [1, 0]),
    ];
    let mut nodes = Nodes::default();
    nodes.read(&node_file(&records)).unwrap();
    assert_eq!(nodes.meetings("S70", "S200"), (vec![(key("S70", "C67"), 5.0)], vec![(key("S70", "Z210"), -31.0)]));
    assert_eq!(nodes.meetings("S70", "Z210"), (vec![], vec![]));
}

#[test]
fn a_sash_takes_its_meeting_rules_from_its_own_series_first() {
    let (s200, z210, c67) = (("S70\\S200.DXF", 8090), ("S70\\Z210.DXF", 8090), ("S70\\C67.DXF", 0));
    let mut records = vec![
        meeting(&[s200, s200, c67], 0.0, 5.0, [1, 0]),
        meeting(&[s200, s200, c67], 0.0, 5.0, [1, 0]),
        meeting(&[s200, s200, c67], 0.0, 4.0, [1, 0]),
        meeting(&[z210, s200], 31.0, 0.0, [1, 0]),
        // A cover the series doesn't have: no rule.
        meeting(&[("S70\\S300.DXF", 8090), ("S70\\S300.DXF", 8090), ("S70\\C99.DXF", 0)], 0.0, 5.0, [1, 0]),
    ];
    // The same stile code drawn in another series' folder, more often: the series' own wins.
    records.extend((0..3).map(|_| meeting(&[("S80\\Z210.DXF", 8090), s200], 20.0, 0.0, [1, 0])));
    // Two-sash styles with the cover: a window's 35 short of its leaves and a door's 17.5, the
    // same cover drawn in another folder more often 20 short.
    let style = |pieces: &[(&str, &str)]| {
        let mut s = String::from("<FP_TREE><FP_PREVIEW></FP_PREVIEW>");
        for (door, f) in pieces {
            s.push_str(&format!("<FP_MACRO DoorWin=\"{door}\"/><FP_PIECE DXF=\"S70\\C67.DXF\" Type=\"8150\" CFormula=\"{f}\"/>"));
        }
        s.replace("S70\\C67", if pieces.len() > 2 { "COMUNI\\C67" } else { "S70\\C67" }).into_bytes()
    };
    let zip = |own: bool| {
        let mut files = vec![
            dxf("S70", "S70", "F100", drawn(70.0, 66.0, false, "Telaio 70", &[("VC_START", [10.0, 41.5])])),
            dxf("S70", "S70", "S200", drawn(78.0, 80.0, false, "Anta", &[("VC_START", [10.0, 52.0])])),
            dxf("S70", "S70", "S300", drawn(78.0, 80.0, false, "Anta", &[("VC_START", [10.0, 52.0])])),
            dxf("S70", "S70", "Z210", drawn(78.0, 95.0, false, "Anta a Z", &[("VC_START", [10.0, 65.0])])),
            dxf("S70", "S70", "C67", drawn(20.0, 67.0, false, "Riporto", &[])),
            ("Profili/ACME/S70/Nod/S70.NOD".into(), node_file(&records)),
            ("Accessori/ACME/Acme.pru".into(), b"S70;F100;8050\r\nS70;S200;8090\r\nS70;S300;8090\r\nS70;Z210;8090\r\nS70;C67;8150".to_vec()),
            ("Profili/ACME/S70/str/S70/Varie/COMUNE.STR".into(), style(&[("0", "-20"), ("0", "-20"), ("1", "MAX-10")])),
        ];
        if own {
            files.push(("Profili/ACME/S70/str/S70/Finestre/F2A.STR".into(), style(&[("0", "-35"), ("1", "MAX-17.5")])));
        }
        zip_of(&files)
    };
    let fallback = import("acme.fpz", &zip(false)).unwrap();
    let cover = |i: &super::Import| i.catalog.series("S70").unwrap().meetings.iter().map(|m| m.trim).collect::<Vec<_>>();
    assert_eq!(cover(&fallback), [0.0, 20.0]);
    let import = import("acme.fpz", &zip(true)).unwrap();
    assert_eq!(cover(&import), [0.0, 35.0]);
    let j = import.report.joints;
    assert_eq!((j.cover_pieces, j.cover_trims), (5, 1));
    assert!(import.report.notes.iter().any(|n| n.contains("5 meeting covers in the styles gave 1 meeting rules")), "{:?}", import.report.notes);
    let s = import.catalog.series("S70").unwrap();
    let rules: Vec<_> = s.meetings.iter().map(|m| (m.sash.as_str(), m.kind, m.profile.as_str(), m.gap)).collect();
    assert_eq!(rules, [("S200", MeetingKind::Rebated, "Z210", -31.0), ("S200", MeetingKind::Cover, "C67", 5.0)]);
    let c = import.report.calc;
    assert_eq!((c.meeting_nodes, c.meetings), (8, 2));
    assert!(import.report.notes.iter().any(|n| n.contains("8 sash–sash nodes gave 2 meeting rules")), "{:?}", import.report.notes);
    import.catalog.validate().unwrap();
}

#[test]
fn a_drawing_of_its_own_takes_its_role_and_face_from_its_description_and_calc_lines() {
    use super::{DxfOptions, profile_from_dxf};
    // A Z frame: 59 deep, 49.1 across, measured from its start line 40 in; its wing is the 18
    // outside the end line.
    let frame = drawn(59.0, 49.1, false, "Telaio Z", &[("VC_START", [10.0, 40.0]), ("VC_END", [10.0, 18.0]), ("BL01:6000.0,,1", [0.0, 0.0])]);
    let r = profile_from_dxf(" TR5901 ", &frame, DxfOptions::default()).unwrap();
    assert!(r.calc_lines);
    let p = &r.profile;
    assert_eq!((p.code.as_str(), p.description.as_str(), p.role), ("TR5901", "Telaio Z", Role::Frame));
    assert_eq!((p.face, p.wing, p.depth, p.bar_length), (40.0, 18.0, 59.0, 6000.0));
    assert_eq!(p.section.len(), 1, "the outline");

    // A drawing with no markers: its extent, either way round, with the role it is given.
    let plain = drawn(60.0, 45.0, false, "", &[]);
    let r = profile_from_dxf("P1", &plain, DxfOptions::default()).unwrap();
    assert!(!r.calc_lines);
    assert_eq!((r.profile.role, r.profile.face, r.profile.depth), (Role::Other, 45.0, 60.0));
    let r = profile_from_dxf("P1", &plain, DxfOptions { role: Some(Role::Sash), turned: true, split: None }).unwrap();
    assert_eq!((r.profile.role, r.profile.face, r.profile.depth), (Role::Sash, 60.0, 45.0));
    // Turned only applies to a drawing without calculation lines: the frame says how it is drawn.
    let r = profile_from_dxf("TR5901", &frame, DxfOptions { role: None, turned: true, split: None }).unwrap();
    assert_eq!((r.profile.face, r.profile.depth), (40.0, 59.0));
}

#[test]
fn a_drawing_without_a_code_or_lines_is_refused_never_panicking() {
    use super::{DxfOptions, profile_from_dxf};
    use crate::FormatError;
    let frame = drawn(59.0, 49.1, false, "Telaio", &[]);
    assert!(matches!(profile_from_dxf("  ", &frame, DxfOptions::default()), Err(FormatError::Drawing(_))));
    for junk in [&b""[..], b"0\nSECTION\n2\nENTITIES\n0\nENDSEC\n0\nEOF\n", b"\xff\xfe garbage", b"AutoCAD Binary DXF\r\n\x1a\x00"] {
        assert!(matches!(profile_from_dxf("X", junk, DxfOptions::default()), Err(FormatError::Drawing(_))), "{junk:?}");
    }
    // Cut short anywhere: an error or a profile, never a panic.
    for n in (0..frame.len()).step_by(7) {
        let _ = profile_from_dxf("X", frame.get(..n).unwrap_or_default(), DxfOptions::default());
    }
}

#[test]
fn a_drawing_in_other_units_is_read_in_millimetres_when_that_makes_sense() {
    use super::{DxfOptions, profile_from_dxf};
    let header = |unit: &str| format!("  0\r\nSECTION\r\n  2\r\nHEADER\r\n  9\r\n$INSUNITS\r\n 70\r\n{unit}\r\n  0\r\nENDSEC\r\n").into_bytes();
    // In metres: 0.06 × 0.045 is 60 × 45 mm.
    let mut metres = header("6");
    metres.extend(drawn(0.06, 0.045, false, "Anta", &[]));
    let r = profile_from_dxf("M1", &metres, DxfOptions::default()).unwrap();
    assert_eq!((r.profile.face, r.profile.depth, r.note.as_deref()), (45.0, 60.0, None));
    // Drawn in millimetres on an inch template: 60 inches would be 1.5 m, so millimetres.
    let mut inches = header("1");
    inches.extend(drawn(60.0, 45.0, false, "Anta", &[]));
    let r = profile_from_dxf("I1", &inches, DxfOptions::default()).unwrap();
    assert_eq!((r.profile.face, r.profile.depth), (45.0, 60.0));
    assert!(r.note.as_deref().is_some_and(|n| n.contains("read as millimetres")), "{:?}", r.note);
}

#[test]
fn glass_codes_say_how_thick_the_glass_is() {
    let cases = [
        ("24MM", 24.0),
        ("06mm", 6.0),
        ("R30_6_18_6", 30.0),
        ("6_12_6", 24.0),
        ("33_12_33", 24.0),
        ("44_16_44", 32.0),
        ("10_16_10", 36.0),
        ("4_12_4", 20.0),
        // Codes that say nothing, or more than any glazing.
        ("ST5_5", 0.0),
        ("BLIND38", 0.0),
        ("405MM", 0.0),
        ("4124124", 0.0),
        ("", 0.0),
        ("_", 0.0),
    ];
    for (code, want) in cases {
        assert_eq!(glass_thickness(code), want, "{code}");
    }
}

#[test]
fn a_bead_seats_each_glass_by_its_own_nodes_and_its_holder_knows_where_the_bead_is() {
    use framecraft_catalog::{BeadPlace, Glass, GlassSeat};
    let seat = |glass: &str, v: f64| seated(&[("COM\\B24.DXF", 8180), (glass, 8510)], 0.0, v);
    let records = [
        seat("GLASSES\\6_12_6.DXF", -12.5),
        // A node never calculated (its result 0), then the glass's second node: the first kept.
        seat("GLASSES\\32MM.DXF", 0.0),
        seat("GLASSES\\32MM.DXF", -15.0),
        seat("GLASSES\\6_12_6.DXF", -11.0),
        seat("GLASSES\\33_12_33.DXF", -13.0),
        seated(&[("COM\\B30.DXF", 8180), ("GLASSES\\24MM.DXF", 8510)], 0.0, -14.0),
        // S200: B24 on its start line (drawn 0.04 off it; 15.5 across), then 4 in front of it
        // twice: the first node of a pair counts. B30 1 in front of it (20 across).
        seated(&[("S70\\S200.DXF", 8090), ("COM\\B24.DXF", 8180)], 0.0, 0.04),
        seated(&[("S70\\S200.DXF", 8090), ("COM\\B24.DXF", 8180)], 0.0, -4.0),
        seated(&[("S70\\S200.DXF", 8090), ("COM\\B24.DXF", 8180)], 0.0, -4.0),
        seated(&[("S70\\S200.DXF", 8090), ("COM\\B30.DXF", 8180)], 0.0, 1.0),
    ];
    let mut members = vec![
        dxf("S70", "S70", "F100", drawn(70.0, 66.0, false, "Telaio 70", &[("VC_START", [10.0, 41.5])])),
        dxf("S70", "S70", "S200", drawn(78.0, 80.0, false, "Anta", &[("VC_START", [10.0, 52.0])])),
        dxf("COM", "COM", "B24", drawn(20.0, 20.0, false, "Fermavetro", &[("VC_START", [5.0, 18.0]), ("VC_END", [5.0, 2.5])])),
        dxf("COM", "COM", "B30", drawn(20.0, 20.0, false, "Fermavetro", &[("VC_START", [5.0, 20.0]), ("VC_END", [5.0, 0.0])])),
        ("Profili/ACME/S70/Nod/S70.NOD".into(), node_file(&records)),
        ("Accessori/ACME/Acme.pru".into(), b"S70;F100;8050\r\nS70;S200;8090\r\nCOM;B24;8180\r\nCOM;B30;8180".to_vec()),
        ("Accessori/ACME/Acme.prt".into(), b"S70;S200;Anta;1;0;41.6;0".to_vec()),
        ("Accessori/ACME/Acme.pns".into(), b"A1;Bead;F.IRD;0.5;S70;24;41.6;COM|B24;;0\r\nA2;Bead;F.IRD;0.5;S70;32;41.6;COM|B30;;0".to_vec()),
    ];
    let import = import("acme.fpz", &zip_of(&members)).unwrap();
    let s = import.catalog.series("S70").unwrap();
    // The beads are copied into the series from the common one, their seats with them.
    let p = |code: &str| s.profiles.iter().find(|p| p.code == code).unwrap();
    let g = |glass: &str, thickness: f64, seat: f64| GlassSeat { glass: glass.into(), thickness, seat };
    assert_eq!(p("B24").glass_seats, vec![g("6_12_6", 24.0, -12.5), g("32MM", 32.0, -15.0), g("33_12_33", 24.0, -13.0)]);
    assert_eq!(p("B30").glass_seats, vec![g("24MM", 24.0, -14.0)]);
    let at = |bead: &str, at: f64| BeadPlace { bead: bead.into(), at };
    assert_eq!(p("S200").bead_places, vec![at("B24", 15.5), at("B30", 21.0)]);
    assert!(p("F100").bead_places.is_empty());
    // B24 and B30, in the common series and their copies in S70.
    assert_eq!(import.report.calc.glass_seats, 4);
    // The glass's place in S200 now follows the glass: 24 mm in B24 stops 3 short of the start
    // line, its own code 33_12_33 2.5, 32 mm 0.5; in B30, 7; a glass no node has, the bite.
    let glass = |code: &str, thickness: f64| Glass {
        code: code.into(),
        description: String::new(),
        thickness,
        price_m2: 0.0,
        kg_m2: 0.0,
        min_area_m2: 0.0,
        ug: 0.0,
        psi: 0.0,
    };
    let bite = |bead: &str, gl: &Glass| p("S200").bite_with(Some(p(bead)), gl);
    assert_eq!(bite("B24", &glass("G24", 24.0)), -3.0);
    assert_eq!(bite("B24", &glass("33_12_33", 24.76)), -2.5);
    assert_eq!(bite("B24", &glass("G32", 32.0)), -0.5);
    assert_eq!(bite("B30", &glass("G24", 24.0)), -7.0);
    assert_eq!(bite("B24", &glass("G40", 40.0)), p("S200").glass_bite);
    assert_eq!(p("S200").bite_with(None, &glass("G24", 24.0)), p("S200").glass_bite);
    import.catalog.validate().unwrap();
    // Node files go in the order of their paths, as the incumbent meets them listing its series
    // folders: COM's seat for 6/12/6 wins over S70's, though the archive packs S70's first.
    members.push(("Profili/ACME/COM/Nod/COM.NOD".into(), node_file(&[seat("GLASSES\\6_12_6.DXF", -11.5)])));
    let again = super::import("acme.fpz", &zip_of(&members)).unwrap();
    let b24 = again.catalog.series("S70").unwrap().profiles.iter().find(|p| p.code == "B24").unwrap().clone();
    assert_eq!(b24.glass_seats, vec![g("6_12_6", 24.0, -11.5), g("32MM", 32.0, -15.0), g("33_12_33", 24.0, -13.0)]);
}

#[test]
fn a_profile_holding_its_glass_keeps_where_it_holds_each_glass() {
    use framecraft_catalog::{Glass, GlassSeat};
    let glass = |holder: &str, glass: &str, v: f64| seated(&[(holder, 8090), (glass, 8510)], 0.0, v);
    let records = [
        // A slide-in sash: a 33_9_33 unit 5.25 short of its start line, a 20 mm pane 10 short
        // (once 0, a node never calculated), and one beyond its outer edge, of another face.
        glass("S70\\S203.DXF", "GLASSES\\33_9_33.DXF", 5.25),
        glass("S70\\S203.DXF", "GLASSES\\20MM.DXF", 0.0),
        glass("S70\\S203.DXF", "GLASSES\\20MM.DXF", 10.0),
        glass("S70\\S203.DXF", "GLASSES\\20MM.DXF", 7.0),
        glass("S70\\S203.DXF", "GLASSES\\40MM.DXF", -60.0),
    ];
    let zip = zip_of(&[
        dxf("S70", "S70", "F100", drawn(70.0, 66.0, false, "Telaio 70", &[("VC_START", [10.0, 41.5])])),
        dxf("S70", "S70", "S203", drawn(78.0, 80.0, false, "Anta", &[("VC_START", [10.0, 43.0])])),
        ("Profili/ACME/S70/Nod/S70.NOD".into(), node_file(&records)),
        ("Accessori/ACME/Acme.pru".into(), b"S70;F100;8050\r\nS70;S203;8090".to_vec()),
    ]);
    let import = import("acme.fpz", &zip).unwrap();
    let s = import.catalog.series("S70").unwrap();
    let p = s.profiles.iter().find(|p| p.code == "S203").unwrap();
    let g = |glass: &str, thickness: f64, seat: f64| GlassSeat { glass: glass.into(), thickness, seat };
    assert_eq!(p.glass_seats, vec![g("33_9_33", 21.0, 5.25), g("20MM", 20.0, 10.0)]);
    // Its one bite stays the most common place; a glass it holds is placed as it holds it.
    let pane = |code: &str, thickness: f64| Glass {
        code: code.into(),
        description: String::new(),
        thickness,
        price_m2: 0.0,
        kg_m2: 0.0,
        min_area_m2: 0.0,
        ug: 0.0,
        psi: 0.0,
    };
    assert_eq!(p.bite_with(None, &pane("20MM", 20.0)), -10.0);
    assert_eq!(p.bite_with(None, &pane("G21", 21.0)), -5.25);
    assert_eq!(p.bite_with(None, &pane("G30", 30.0)), p.glass_bite);
    import.catalog.validate().unwrap();
}
