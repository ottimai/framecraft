//! Synthetic profile archives: invented maker, series, codes and shapes, laid out the way the
//! public archives are.

use std::io::Write;

use framecraft_catalog::Role;

use super::{CAPS, Caps, guess_role, import, import_with};
use crate::FormatError;

/// A section drawing in archive axes (x through the depth, y along the face), placed far from the
/// origin as the archives do: a `depth` × `face` outline with one rounded corner, plus `attrs`.
fn section(depth: f64, face: f64, attrs: &[&str]) -> Vec<u8> {
    let (x0, y0) = (1500.0, -820.0);
    let (x1, y1) = (x0 + depth, y0 + face);
    let r = 2.0;
    let mut s = String::from("  0\r\nSECTION\r\n  2\r\nENTITIES\r\n");
    let mut line = |a: (f64, f64), b: (f64, f64)| {
        s.push_str(&format!("  0\r\nLINE\r\n  8\r\n0\r\n 10\r\n{}\r\n 20\r\n{}\r\n 11\r\n{}\r\n 21\r\n{}\r\n", a.0, a.1, b.0, b.1));
    };
    line((x0, y0), (x1 - r, y0));
    line((x1, y0 + r), (x1, y1));
    line((x1, y1), (x0, y1));
    line((x0, y1), (x0, y0));
    // The rounded corner, from 270° to 360° round (x1 − r, y0 + r).
    s.push_str(&format!("  0\r\nARC\r\n 10\r\n{}\r\n 20\r\n{}\r\n 40\r\n{r}\r\n 50\r\n270\r\n 51\r\n0\r\n", x1 - r, y0 + r));
    for a in attrs {
        s.push_str(&format!("  0\r\nATTDEF\r\n 10\r\n{x0}\r\n 20\r\n{y0}\r\n  1\r\n\r\n  2\r\n{a}\r\n"));
    }
    s.push_str("  0\r\nENDSEC\r\n  0\r\nEOF\r\n");
    s.into_bytes()
}

fn zip_of(members: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in members {
        z.start_file(name.as_str(), zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap().into_inner()
}

fn dxf(series: &str, dir: &str, code: &str, data: Vec<u8>) -> (String, Vec<u8>) {
    (format!("Profili/ACME/{dir}/Dxf/{series}/{code}.DXF"), data)
}

fn archive() -> Vec<u8> {
    zip_of(&[
        ("ARCHIVE_REQUEST.XML".into(), b"<?xml_version version=\"1.0\"?>\r\n<archive_request><profiles brand=\"ACME\" serie=\"S80\" ext_serie=\"Acme Eighty\"/></archive_request>\r\n".to_vec()),
        ("SETUP_MANIFEST.XML".into(), b"<PROFILES ver=\"2\"><Series/><Serie name=\"S70\" ext_name=\"Acme 70 &amp; more\"><DXF name=\"F100.DXF\" chamber=\"0\"/></Serie></PROFILES>".to_vec()),
        ("FPP_INSTALLER.XML".into(), b"<installer><run exe=\"SETUP.EXE\"/></installer>".to_vec()),
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70", "BL01:6000.000000,,1", "DENS:1.25", "FP_LCS_ORIG:1500,-820"])),
        dxf("S70", "S70", "S200", section(78.0, 80.0, &["DESC:Anta a battente", "BL01:junk"])),
        dxf("S70", "S70", "M300", section(70.0, 84.0, &["DESC:Montante"])),
        dxf("S70", "S70", "T301", section(70.0, 84.0, &["DESC:Traverso fisso"])),
        dxf("S70", "S70", "B24", section(20.0, 12.0, &["DESC:Fermavetro 24"])),
        dxf("S70", "S70", "X1", section(40.0, 30.0, &["DESC:Profilo di incrocio"])),
        dxf("S70", "S70", "EMPTY", b"  0\r\nSECTION\r\n  2\r\nENTITIES\r\n  0\r\nATTDEF\r\n  2\r\nDESC:nothing\r\n  0\r\nENDSEC\r\n  0\r\nEOF\r\n".to_vec()),
        dxf("S70", "S70", "HUGE", section(70.0, 2000.0, &[])),
        dxf("S70", "S70", "BAD", b"  0\r\nSECTION\r\n  2\r\nENTITIES\r\n  0\r\nLINE\r\n 10\r\nnot-a-number\r\n".to_vec()),
        // A second, underscore-prefixed copy of the series, as some archives hold.
        dxf("S70", "_S70", "F100", section(10.0, 10.0, &["DESC:old copy"])),
        dxf("S80", "S80", "F1", section(80.0, 70.0, &["DESC:Frame 80"])),
        ("Profili/ACME/S70/F100.ADD".into(), b"data".to_vec()),
        ("Profili/ACME/S70/SHAPES.DAT".into(), vec![0, 1, 2, 3]),
        ("Profili/ACME/S70/Nod/N1.NOD".into(), b"x".to_vec()),
        ("Profili/ACME/S70/Str/S70/FIN".into(), b"x".to_vec()),
        ("Profili/ACME/S70/Dxf/S70/Thumbs.db".into(), b"x".to_vec()),
    ])
}

#[test]
fn an_archive_becomes_a_catalog_of_series_and_profiles() {
    let import = import("acme.fpz", &archive()).unwrap();
    let cat = &import.catalog;
    assert_eq!((cat.id.as_str(), cat.name.as_str(), cat.maker.as_str()), ("acme", "ACME", "ACME"));
    let codes: Vec<&str> = cat.series.iter().map(|s| s.code.as_str()).collect();
    assert_eq!(codes, ["S70", "S80"]);
    let s70 = cat.series("S70").unwrap();
    assert_eq!(s70.name, "Acme 70 & more");
    assert_eq!(cat.series("S80").unwrap().name, "Acme Eighty");
    let codes: Vec<&str> = s70.profiles.iter().map(|p| p.code.as_str()).collect();
    assert_eq!(codes, ["B24", "F100", "M300", "S200", "T301", "X1"]);

    // The frame: face along the drawing's y, depth along its x, data from its attributes.
    let f = s70.profile("F100").unwrap();
    assert_eq!((f.role, f.face, f.depth, f.bar_length, f.kg_m), (Role::Frame, 60.0, 70.0, 6000.0, 1.25));
    assert_eq!(f.description, "Telaio 70");
    assert_eq!(f.section.len(), 1);
    let outline = &f.section[0];
    assert_eq!(outline.first(), outline.last(), "closed");
    assert!(outline.iter().all(|p| (0.0..=60.0).contains(&p[0]) && (0.0..=70.0).contains(&p[1])), "{outline:?}");
    // The rounded corner sits at the drawing's (max x, min y): face 0, full depth.
    assert!(!outline.contains(&[0.0, 70.0]));
    assert!(outline.contains(&[2.0, 70.0]) && outline.contains(&[0.0, 68.0]));

    let role = |c: &str| s70.profile(c).unwrap().role;
    assert_eq!(
        [role("S200"), role("M300"), role("T301"), role("B24"), role("X1")],
        [Role::Sash, Role::Mullion, Role::Transom, Role::Bead, Role::Other]
    );
    // A bar length that does not parse falls back to the usual 6.5 m.
    assert_eq!(s70.profile("S200").unwrap().bar_length, 6500.0);
    // Imported series have no defaults until they are set up.
    assert!(s70.defaults.frame.is_empty() && s70.default_profile(Role::Frame).is_err());

    let r = &import.report;
    assert_eq!((r.series, r.profiles), (2, 7));
    for want in ["EMPTY.DXF: the drawing has no lines", "HUGE.DXF: a section of 2000", "BAD.DXF: ", "folder _S70 skipped"] {
        assert!(r.skipped.iter().any(|s| s.contains(want)), "{want:?} not in {:?}", r.skipped);
    }
    for (kind, n) in [(".add", 1), (".dat", 1), (".nod", 1), ("fin", 1), (".db", 1), ("installer script", 1)] {
        assert_eq!(r.ignored.get(kind), Some(&n), "{kind}: {:?}", r.ignored);
    }
    assert!(!r.ignored.contains_key(".xml"));
    assert!(r.notes.iter().any(|n| n.contains("nothing in an archive is run")));
}

#[test]
fn the_maker_folder_or_else_the_file_name_names_the_catalog() {
    let bytes = zip_of(&[("profili/x/s1/DXF/s1/p1.dxf".into(), section(60.0, 50.0, &["DESC:Anta"]))]);
    let got = import("C:\\catalogs\\My Supplier 2.FPZ", &bytes).unwrap();
    assert_eq!((got.catalog.id.as_str(), got.catalog.series[0].profiles[0].code.as_str()), ("x", "p1"));
    // A blank maker folder: the file name names it.
    let bytes = zip_of(&[("profili/ /s1/DXF/s1/p1.dxf".into(), section(60.0, 50.0, &[]))]);
    let got = import("C:\\catalogs\\My Supplier 2.FPZ", &bytes).unwrap();
    assert_eq!((got.catalog.id.as_str(), got.catalog.name.as_str(), got.catalog.maker.as_str()), ("my-supplier-2", "My Supplier 2", ""));
    let got = import("---.fpz", &bytes).unwrap();
    assert_eq!(got.catalog.id, "imported");
}

#[test]
fn role_guesses_take_the_first_whole_word() {
    assert_eq!(guess_role("Telaio anta"), Role::Frame);
    assert_eq!(guess_role("Anta scorrevole"), Role::Sash);
    assert_eq!(guess_role("Coprifilo"), Role::Other);
    assert_eq!(guess_role("Santa Lucia"), Role::Other);
    assert_eq!(guess_role("PVC 140X01 - R 229023"), Role::Other);
    assert_eq!(guess_role("Glazing BEAD 24"), Role::Bead);
    assert_eq!(guess_role(""), Role::Other);
}

#[test]
fn a_too_detailed_section_is_left_out_but_the_profile_kept() {
    let mut s = String::from("  0\r\nSECTION\r\n  2\r\nENTITIES\r\n");
    for i in 0..=framecraft_catalog::MAX_SECTION_PATHS {
        let x = (i % 50) as f64;
        let y = (i / 50) as f64;
        s.push_str(&format!("  0\r\nLINE\r\n 10\r\n{x}\r\n 20\r\n{y}\r\n 11\r\n{}\r\n 21\r\n{y}\r\n", x + 0.5));
    }
    s.push_str("  0\r\nENDSEC\r\n  0\r\nEOF\r\n");
    let bytes = zip_of(&[dxf("S1", "S1", "P1", s.into_bytes())]);
    let import = import("x.fpz", &bytes).unwrap();
    let p = &import.catalog.series[0].profiles[0];
    assert!(p.section.is_empty());
    assert!(p.face > 0.0);
    assert!(import.report.skipped.iter().any(|s| s.contains("too detailed")), "{:?}", import.report.skipped);
}

#[test]
fn archive_caps_hold() {
    let bytes = archive();
    let tight = |c: Caps| import_with("x.fpz", &bytes, c);
    assert!(matches!(tight(Caps { entries: 5, ..CAPS }), Err(FormatError::Corrupt(_))));
    assert!(matches!(tight(Caps { total: 1_000, ..CAPS }), Err(FormatError::Corrupt(_))));
    // Members over the per-member cap are skipped, not read: here the frame, with its four tags.
    let small = tight(Caps { member: 500, ..CAPS }).unwrap();
    assert!(small.report.skipped.iter().any(|s| s.contains("F100.DXF: larger than 500 bytes")), "{:?}", small.report.skipped);
    assert_eq!(small.report.profiles, 6);
    // A member that would unpack to far more than the cap is skipped too.
    let bomb = zip_of(&[dxf("S1", "S1", "BOMB", vec![b' '; 8 * 1024 * 1024]), dxf("S1", "S1", "OK", section(60.0, 50.0, &[]))]);
    let r = import_with("x.fpz", &bomb, Caps { member: 1024 * 1024, ..CAPS }).unwrap();
    assert_eq!(r.report.profiles, 1);
}

#[test]
fn archives_without_sections_or_not_zips_are_refused() {
    let none = zip_of(&[("README.TXT".into(), b"hello".to_vec())]);
    assert!(matches!(import("x.fpz", &none), Err(FormatError::Corrupt(_))));
    assert!(matches!(import("x.fpz", b"PK\x03\x04"), Err(FormatError::Corrupt(_))));
    assert!(matches!(import("x.fpz", b""), Err(FormatError::Corrupt(_))));
}

#[test]
fn damaged_archives_never_panic() {
    let good = archive();
    let mut seed = 0x1234_5678_u32;
    for _ in 0..400 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mut b = good.clone();
        for k in 0..3 {
            let at = (seed as usize).wrapping_add(k * 7919) % b.len();
            b[at] = b[at].wrapping_add((seed >> 24) as u8 | 1);
        }
        let _ = import("x.fpz", &b);
    }
    for cut in (0..good.len()).step_by(97) {
        let _ = import("x.fpz", &good[..cut]);
    }
}
