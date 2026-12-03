use super::{DxfOptions, profiles_from_dxf};
use framecraft_catalog::Role;

/// An ASCII DXF of the given entities (each a list of group code/value pairs).
fn sheet(ents: &[Vec<(i32, String)>]) -> Vec<u8> {
    let mut s = String::from("  0\nSECTION\n  2\nENTITIES\n");
    for e in ents {
        for (c, v) in e {
            s.push_str(&format!("{c:>3}\n{v}\n"));
        }
    }
    s.push_str("  0\nENDSEC\n  0\nEOF\n");
    s.into_bytes()
}

fn line(a: [f64; 2], b: [f64; 2]) -> Vec<(i32, String)> {
    vec![(0, "LINE".into()), (10, a[0].to_string()), (20, a[1].to_string()), (11, b[0].to_string()), (21, b[1].to_string())]
}

/// A closed rectangle from `(x, y)`, `w` × `h`, of four lines.
fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<Vec<(i32, String)>> {
    let p = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
    (0..4).map(|i| line(p[i], p[(i + 1) % 4])).collect()
}

fn text(x: f64, y: f64, h: f64, s: &str) -> Vec<(i32, String)> {
    vec![(0, "TEXT".into()), (10, x.to_string()), (20, y.to_string()), (40, h.to_string()), (1, s.into())]
}

#[test]
fn a_sheet_of_sections_reads_as_one_profile_each_named_by_its_label() {
    let mut ents = Vec::new();
    // Top row: a 60 × 70 frame with a chamber inside it, and a 40 × 80 sash; bottom row: a
    // 20 × 30 bead with no label. A dimension line under the frame and a sheet border round all.
    ents.extend(rect(0.0, 100.0, 60.0, 70.0));
    ents.extend(rect(10.0, 110.0, 20.0, 20.0));
    ents.extend(rect(100.0, 90.0, 40.0, 80.0));
    ents.extend(rect(0.0, 0.0, 20.0, 30.0));
    ents.push(line([0.0, 92.0], [60.0, 92.0]));
    ents.extend(rect(-20.0, -20.0, 200.0, 220.0));
    ents.push(text(0.0, 175.0, 5.0, "TR5938 Telaio fisso"));
    ents.push(text(0.0, 180.0, 2.0, "scala 1:1"));
    ents.push(text(100.0, 175.0, 5.0, "AB-12 Anta"));
    let read = profiles_from_dxf("CATALOGO", &sheet(&ents), DxfOptions::default()).unwrap();
    let codes: Vec<&str> = read.profiles.iter().map(|p| p.profile.code.as_str()).collect();
    assert_eq!(codes, ["TR5938", "AB-12", "CATALOGO-3"]);
    let p = |i: usize| &read.profiles[i].profile;
    assert_eq!((p(0).face, p(0).depth, p(0).role, p(0).description.as_str()), (70.0, 60.0, Role::Frame, "Telaio fisso"));
    // The frame keeps its chamber: two closed paths, each measured from the section's own corner.
    assert_eq!(p(0).section.len(), 2);
    assert!(p(0).section.iter().flatten().all(|q| (0.0..=70.0).contains(&q[0]) && (0.0..=60.0).contains(&q[1])));
    assert_eq!((p(1).face, p(1).depth, p(1).role), (80.0, 40.0, Role::Sash));
    assert_eq!((p(2).face, p(2).depth, p(2).role, p(2).description.as_str()), (30.0, 20.0, Role::Other, ""));
    let notes = read.notes.join("; ");
    assert!(notes.contains("3 sections") && notes.contains("border") && notes.contains("1 groups"), "{notes}");
}

#[test]
fn a_drawing_of_one_section_keeps_its_file_name_and_its_dimension_lines_go() {
    let mut ents = rect(0.0, 0.0, 50.0, 65.0);
    ents.push(line([0.0, -10.0], [50.0, -10.0]));
    let read = profiles_from_dxf("P100", &sheet(&ents), DxfOptions::default()).unwrap();
    assert_eq!(read.profiles.len(), 1);
    let p = &read.profiles[0].profile;
    // The dimension line under it is left out, so the section is its outline alone.
    assert_eq!((p.code.as_str(), p.face, p.depth), ("P100", 65.0, 50.0));
}

#[test]
fn an_archive_drawing_is_never_split() {
    // Two outlines apart, but the drawing carries FP attributes: one profile, the file's.
    let mut ents = rect(0.0, 0.0, 50.0, 65.0);
    ents.extend(rect(80.0, 0.0, 20.0, 20.0));
    ents.push(vec![(0, "ATTDEF".into()), (10, "0".into()), (20, "0".into()), (1, "".into()), (2, "DESC:Telaio".into())]);
    let read = profiles_from_dxf("TR1", &sheet(&ents), DxfOptions::default()).unwrap();
    assert_eq!(read.profiles.len(), 1);
    assert_eq!((read.profiles[0].profile.face, read.profiles[0].profile.depth), (65.0, 100.0));
}

#[test]
fn two_labels_with_one_code_get_told_apart() {
    let mut ents = rect(0.0, 0.0, 30.0, 30.0);
    ents.extend(rect(100.0, 0.0, 30.0, 30.0));
    ents.extend(rect(200.0, 0.0, 30.0, 30.0));
    for x in [0.0, 100.0, 200.0] {
        ents.push(text(x, 35.0, 3.0, "X12"));
    }
    let read = profiles_from_dxf("S", &sheet(&ents), DxfOptions::default()).unwrap();
    let codes: Vec<&str> = read.profiles.iter().map(|p| p.profile.code.as_str()).collect();
    assert_eq!(codes, ["X12", "X12-2", "X12-3"]);
}

#[test]
fn junk_sheets_never_panic() {
    let mut seed = 7u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..200 {
        let mut ents = Vec::new();
        for _ in 0..(next() % 40) {
            let v = |n: u64| ((n % 4000) as f64 - 2000.0) / 7.0;
            let (a, b) = ([v(next()), v(next())], [v(next()), v(next())]);
            match next() % 4 {
                0 => ents.push(line(a, b)),
                1 => ents.extend(rect(a[0], a[1], (b[0] - a[0]).abs(), (b[1] - a[1]).abs())),
                2 => ents.push(text(a[0], a[1], b[0], "Z9 x")),
                _ => ents.push(text(a[0], a[1], 1.0, "")),
            }
        }
        let _ = profiles_from_dxf("J", &sheet(&ents), DxfOptions::default());
    }
}

#[test]
fn sections_apart_without_labels_are_one_profile_unless_split_is_asked() {
    // An aluminium-wood profile: the metal section and its wooden cover drawn 4 mm beside it.
    let mut ents = rect(0.0, 0.0, 50.0, 154.0);
    ents.extend(rect(54.0, 0.0, 14.0, 132.0));
    let bytes = sheet(&ents);
    let read = profiles_from_dxf("K342", &bytes, DxfOptions::default()).unwrap();
    assert_eq!(read.profiles.len(), 1);
    assert_eq!((read.profiles[0].profile.code.as_str(), read.profiles[0].profile.face, read.profiles[0].profile.depth), ("K342", 154.0, 68.0));
    assert!(read.notes.join(";").contains("2 sections apart"), "{:?}", read.notes);

    let read = profiles_from_dxf("K342", &bytes, DxfOptions { split: Some(true), ..DxfOptions::default() }).unwrap();
    let got: Vec<(&str, f64, f64)> = read.profiles.iter().map(|p| (p.profile.code.as_str(), p.profile.face, p.profile.depth)).collect();
    assert_eq!(got, [("K342-1", 154.0, 50.0), ("K342-2", 132.0, 14.0)]);

    // A labelled sheet is read whole when asked to.
    let mut ents = rect(0.0, 0.0, 30.0, 30.0);
    ents.extend(rect(100.0, 0.0, 30.0, 30.0));
    ents.push(text(0.0, 35.0, 3.0, "A1"));
    ents.push(text(100.0, 35.0, 3.0, "A2"));
    let read = profiles_from_dxf("S", &sheet(&ents), DxfOptions { split: Some(false), ..DxfOptions::default() }).unwrap();
    assert_eq!((read.profiles.len(), read.profiles[0].profile.depth), (1, 130.0));
    assert!(read.notes.is_empty(), "{:?}", read.notes);
}

/// A `w` × `h` outline from `(x, y)` drawn as open pieces with 0.3 mm gaps, the way profile
/// drawings often are, and a gasket loose in its middle.
fn open_section(x: f64, y: f64, w: f64, h: f64) -> Vec<Vec<(i32, String)>> {
    let mut out = Vec::new();
    for k in 0..4 {
        let (a, b) = (k as f64 * w / 4.0, (k + 1) as f64 * w / 4.0 - 0.3);
        out.push(line([x + a, y], [x + b, y]));
        out.push(line([x + a, y + h], [x + b, y + h]));
    }
    for k in 0..4 {
        let (a, b) = (k as f64 * h / 4.0, (k + 1) as f64 * h / 4.0 - 0.3);
        out.push(line([x, y + a], [x, y + b]));
        out.push(line([x + w, y + a], [x + w, y + b]));
    }
    out.push(line([x + w / 2.0 - 2.0, y + h / 2.0], [x + w / 2.0 + 2.0, y + h / 2.0]));
    out
}

#[test]
fn sections_drawn_in_open_pieces_are_sections_and_keep_what_lies_inside_them() {
    let mut ents = open_section(0.0, 0.0, 40.0, 60.0);
    ents.extend(open_section(100.0, 0.0, 50.0, 70.0));
    ents.push(text(0.0, 65.0, 3.0, "OP-1"));
    ents.push(text(100.0, 75.0, 3.0, "OP-2"));
    let read = profiles_from_dxf("S", &sheet(&ents), DxfOptions::default()).unwrap();
    let got: Vec<(&str, f64, f64)> = read.profiles.iter().map(|p| (p.profile.code.as_str(), p.profile.face, p.profile.depth)).collect();
    assert_eq!(got, [("OP-1", 60.0, 40.0), ("OP-2", 70.0, 50.0)]);
    // The loose gasket is kept with its section, not left out: a 4 mm line across the middle.
    for p in &read.profiles {
        let middle = p.profile.face / 2.0;
        assert!(p.profile.section.iter().any(|path| path.len() == 2 && path.iter().all(|q| (q[0] - middle).abs() < 1e-6)), "{:?}", p.profile.section);
    }
    assert_eq!(read.notes, ["the drawing holds 2 sections, read as one profile each"]);
}

#[test]
fn each_code_label_names_one_section_even_nearer_another() {
    // B's label sits nearer A than B (it is 30 mm over B and 25 mm right of A): A keeps its own,
    // nearer still, and B takes the one left.
    let mut ents = rect(0.0, 0.0, 60.0, 60.0);
    ents.extend(rect(85.0, -40.0, 60.0, 60.0));
    ents.push(text(10.0, 65.0, 3.0, "A-1"));
    ents.push(text(85.0, 50.0, 3.0, "B-2"));
    let read = profiles_from_dxf("S", &sheet(&ents), DxfOptions::default()).unwrap();
    let codes: Vec<&str> = read.profiles.iter().map(|p| p.profile.code.as_str()).collect();
    assert_eq!(codes, ["A-1", "B-2"]);
}
