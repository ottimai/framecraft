//! Synthetic profile archives: invented maker, series, codes and shapes, laid out the way the
//! public archives are.

use std::io::Write;

use framecraft_catalog::Role;

use super::{CAPS, Caps, guess_role, import, import_with};
use crate::FormatError;

/// A section drawing in archive axes (x through the depth, y along the face), placed far from the
/// origin as the archives do: a `depth` × `face` outline with one rounded corner, plus `attrs`.
pub(super) fn section(depth: f64, face: f64, attrs: &[&str]) -> Vec<u8> {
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

pub(super) fn zip_of(members: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in members {
        z.start_file(name.as_str(), zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap().into_inner()
}

pub(super) fn dxf(series: &str, dir: &str, code: &str, data: Vec<u8>) -> (String, Vec<u8>) {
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
    for (kind, n) in [(".add", 1), (".dat", 1), ("fin", 1), (".db", 1), ("installer script", 1)] {
        assert_eq!(r.ignored.get(kind), Some(&n), "{kind}: {:?}", r.ignored);
    }
    // Node files are read: this one isn't one.
    assert!(!r.ignored.contains_key(".nod"));
    assert!(r.skipped.iter().any(|s| s == "Profili/ACME/S70/Nod/N1.NOD: not a node file"), "{:?}", r.skipped);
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
    assert_eq!(guess_role("Zoccolo porta 120"), Role::BottomRail);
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

/// An archive with the text tables of `Accessori/<maker>/`, in the public archives' layout.
fn archive_with_tables() -> Vec<u8> {
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70", "DENS:1.25"])),
        dxf("S70", "S70", "S200", section(78.0, 80.0, &["DESC:Anta"])),
        dxf("S70", "S70", "B24", section(20.0, 12.0, &["DESC:Fermavetro"])),
        dxf("S70", "S70", "K9", section(40.0, 30.0, &["DESC:Priced by weight", "DENS:2.7"])),
        // F100: a coloured price first, then the mill finish, which wins. S200 is listed under
        // another series name. B24 is listed without a price; K9 is priced by the kg.
        t(
            "pro",
            "S70;F100;14.5000;RAL 9010;;0.0000;;0.0000\nS70;F100;12.2500;GR;;0.0000;;0.0000\nOTHER;S200;9,75;GR;;0;;0\nS70;JUNK;abc;GR;;;;\nS70;NEG;-3;GR;;;;\nS70;K9;0.0000;GR;;8.5000;;0\nS70;B24;0;GR;;0;;0",
        ),
        // A screw sold by the piece in two finishes, a gasket by the metre, a linear item, a
        // square-metre item, an empty code and a price that doesn't parse.
        t(
            "fit",
            "ACME;SCREWS;A1;A1-W;Screw 4x20;ACC. PEZZO;1;100;RAL 9010;0.9000;;;;0;1;\n\
             ACME;SCREWS;A1;;Screw 4x20;ACC. PEZZO;1;100;GR;0.5000;;;;0;1;\n\
             ACME;GASKETS;G7;;Gasket 7 mm;GUARNIZIONE;4;1;GR;1.2000;;;;0;1;\n\
             ACME;CAPS;L2;;Cover strip;ACC. METRO LINEARE;2;1;GR;3.1000;;;;0;1;\n\
             ACME;PANELS;Q3;;Insulation;ACC. METRO QUADRO;3;1;GR;20.0000;;;;0;1;\n\
             ACME;SCREWS;;;No code;ACC. PEZZO;1;1;GR;1.0000;;;;0;1;\n\
             ACME;SCREWS;A9;;Bad price;ACC. PEZZO;1;1;GR;n/a;;;;0;1;",
        ),
        // Glass with a decimal comma in its weight, one without a thickness, one too thick.
        t(
            "glt",
            "GLASSES;4_16_4;Double glazing 4/16/4;20;24;1;0\nGLASSES;06MM;Single 6 mm;15,5;6;1;0\nGLASSES;X;No thickness;10;;1;0\nGLASSES;WALL;Too thick;10;900;1;0",
        ),
        t("gla", "Satin;;4_16_4;55.0000;;GLASSES;\nGR;;4_16_4;42.5000;;GLASSES;\nGR;;NOPE;9.0000;;GLASSES;"),
        t("clr", "9010;Pure white;1;0;0;0\nANOD;;1;1;0;0\n;Nameless;1;0;0;0\n9010;Again;1;0;0;0"),
        // A table this reader leaves alone.
        t("ktl", "ACME;KIT1;Kit"),
    ])
}

#[test]
fn the_archive_tables_price_profiles_and_add_accessories_glass_and_colours() {
    use framecraft_catalog::Unit;
    let import = import("acme.fpz", &archive_with_tables()).unwrap();
    let cat = &import.catalog;
    let s = cat.series("S70").unwrap();
    let price = |code: &str| s.profiles.iter().find(|p| p.code == code).unwrap().price_m;
    assert_eq!(price("F100"), 12.25, "the mill-finish row wins over the coloured one before it");
    assert_eq!(price("S200"), 9.75, "a profile listed under another series name, decimal comma");
    assert_eq!(price("B24"), 0.0, "listed without a price");
    assert_eq!(price("K9"), 22.95, "8.50 a kg at 2.7 kg/m, to the cent");

    let acc: Vec<(&str, Unit, f64)> = cat.accessories.iter().map(|a| (a.code.as_str(), a.unit, a.price)).collect();
    assert_eq!(acc, [("A1", Unit::Piece, 0.5), ("G7", Unit::Metre, 1.2), ("L2", Unit::Metre, 3.1), ("Q3", Unit::Piece, 20.0)]);
    assert_eq!(cat.accessories[0].description, "Screw 4x20");

    assert_eq!(cat.glass.len(), 2);
    let g = cat.glass.iter().find(|g| g.code == "4_16_4").unwrap();
    assert_eq!((g.thickness, g.kg_m2, g.price_m2), (24.0, 20.0, 42.5));
    assert_eq!(g.description, "Double glazing 4/16/4");
    let g = cat.glass.iter().find(|g| g.code == "06MM").unwrap();
    assert_eq!((g.thickness, g.kg_m2, g.price_m2), (6.0, 15.5, 0.0));

    let colours: Vec<(&str, &str)> = cat.colours.iter().map(|c| (c.code.as_str(), c.name.as_str())).collect();
    assert_eq!(colours, [("9010", "Pure white"), ("ANOD", "ANOD"), ("RAL 9010", "RAL 9010")], "the first row of a code stays; no name: the code");
    // F100's coloured row: (14.50 − 12.25) / 1.25 kg/m over the mill price.
    assert_eq!(cat.colour("RAL 9010").unwrap().price_kg, 1.8, "a priced finish becomes a colour");

    let r = &import.report;
    assert_eq!((r.tables.priced_profiles, r.tables.accessories, r.tables.glass, r.tables.colours), (3, 4, 2, 3));
    for table in ["profile prices: 2 rows", "accessories: 2 rows", "glass: 2 rows", "colours: 1 row "] {
        assert!(r.skipped.iter().any(|s| s.starts_with(table)), "{table} in {:?}", r.skipped);
    }
    assert_eq!(r.ignored.get(".ktl"), Some(&1));
    assert!(r.notes.iter().any(|n| n.contains("prices for 3 of 4 profiles, 4 accessories, 2 glass types and 3 colours")), "{:?}", r.notes);
    cat.validate().unwrap();
}

#[test]
fn damaged_tables_never_panic() {
    let rows = ["", ";", ";;;;;;;;;;;;", "\u{0}\u{1};\u{ff};NaN;inf;-inf;1e400", "a;b;1e308;GR", "é;ü;∞;GR;;;;;;;;;;;"];
    for ext in ["pro", "fit", "glt", "gla", "clr", "pru", "pri", "prt", "pns", "PNF", "kit", "kgo", "KPS", "KNF", "cls", "CCP"] {
        let text: String = rows.iter().map(|r| format!("{r}\n")).collect::<String>().repeat(3);
        let z = zip_of(&[dxf("S70", "S70", "F1", section(70.0, 60.0, &[])), (format!("Accessori/ACME/a.{ext}"), text.into_bytes())]);
        let import = import("acme.fpz", &z).unwrap();
        import.catalog.validate().unwrap();
    }
}

#[test]
fn a_table_too_large_is_reported_and_the_rest_imported() {
    let big = "ACME;G;A1;;Screw;ACC. PEZZO;1;1;GR;0.5\r\n".repeat(100);
    let z = zip_of(&[
        dxf("S70", "S70", "F1", section(70.0, 60.0, &[])),
        ("Accessori/ACME/Acme.fit".into(), big.into_bytes()),
        ("Accessori/ACME/Acme.clr".into(), b"9010;White;1".to_vec()),
    ]);
    let r = import_with("x.fpz", &z, Caps { table: 1_000, ..CAPS }).unwrap();
    assert!(r.catalog.accessories.is_empty());
    assert_eq!(r.catalog.colours.len(), 1);
    assert!(r.report.skipped.iter().any(|s| s.contains("Acme.fit") && s.contains("larger than")), "{:?}", r.report.skipped);
    // A table larger than other members are allowed is still read.
    let r = import_with("x.fpz", &z, Caps { member: 1_000, ..CAPS }).unwrap();
    assert_eq!(r.catalog.accessories.len(), 1);
}

/// An archive whose use, profile-list and glazing tables set a series up: a frame, sash and
/// mullion by use code, rebates, and beads by glass thickness, one kept in a common series.
fn archive_with_rules() -> Vec<u8> {
    zip_of(&members_with_rules())
}

fn members_with_rules() -> Vec<(String, Vec<u8>)> {
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    Vec::from([
        dxf("S70", "S70", "F050", section(70.0, 50.0, &["DESC:Telaio ridotto"])),
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70"])),
        dxf("S70", "S70", "S200", section(78.0, 80.0, &["DESC:Anta"])),
        dxf("S70", "S70", "M30", section(70.0, 84.0, &["DESC:Montante"])),
        dxf("S70", "S70", "B24", section(20.0, 12.0, &["DESC:Profilo"])),
        dxf("S70", "S70", "X1", section(20.0, 12.0, &["DESC:Telaio di servizio"])),
        dxf("S70", "S70", "T40", section(70.0, 40.0, &["DESC:Traverso"])),
        dxf("COM", "COM", "CB20", section(18.0, 14.0, &["DESC:Fermavetro comune"])),
        dxf("S70", "S70", "S250", section(78.0, 80.0, &["DESC:Anta portafinestra"])),
        dxf("S70", "S70", "S290", section(78.0, 95.0, &["DESC:Anta porta a ventola"])),
        dxf("S70", "S70", "S300", section(78.0, 95.0, &["DESC:Anta porta"])),
        dxf("S70", "S70", "Z05", section(78.0, 120.0, &["DESC:Zoccolo stretto"])),
        dxf("S70", "S70", "Z10", section(78.0, 140.0, &["DESC:Zoccolo"])),
        dxf("S70", "S70", "SG1", section(70.0, 20.0, &["DESC:Soglia"])),
        // F050 is listed first but its rebate has no beads; M30 is both mullion and transom;
        // B24 takes its use from the one-row table. X1 is not listed at all. T40, a transom with
        // another rebate, is not the default transom.
        t(
            "pru",
            "S70;F050;8050\nS70;F100;8050\nS70;S200;8090\nS70;S200;8410\nS70;M30;8070\nS70;M30;8060\nS70;T40;8070\nCOM;CB20;8180\nS70;BAD;x\n\
             S70;S250;8090\nS70;S290;8090\nS70;S300;8090\nS70;Z05;8120\nS70;Z10;8110\nS70;Z10;8120\nS70;SG1;8050\nS70;SG1;8130",
        ),
        t("pri", "S70;B24;0;;8270;0;0;0;0;0;0;0;0;0;;0.0000"),
        t(
            "prt",
            "S70;F050;Telaio ridotto;1;0;25;0\nS70;F100;Telaio 70;1;0;41,6;0\nS70;S200;Anta;1;0;41.6;0\nS70;M30;Montante;1;0;41,6;0\nS70;T40;Traverso;1;0;32;0\n\
             S70;S250;Anta portafinestra;1;0;41.6;0\nS70;S300;Anta porta;1;0;41.6;0\nS70;Z05;Zoccolo stretto;1;0;32;0\nS70;Z10;Zoccolo;1;0;41.6;0",
        ),
        // 4 and 5 mm: the common bead; 6 mm: the series' own; 20-24 mm: the common one again;
        // the 25 mm rebate holds glass slid in without a bead.
        t(
            "pns",
            "A1;Bead;F.IRD;0.5;S70;4.0000;41.6000;COM|CB20;;0\nA1;Bead;F.IRD;0.5;S70;5.0000;41.6000;COM|CB20;;0\n\
             A1;Bead;F.IRD;0.5;S70;6.0000;41.6000;S70|B24;;0\nA1;Bead;F.IRD;0.5;S70;20;41.6;COM|CB20;;0\n\
             A1;Bead;F.IRD;0.5;S70;21;41.6;COM|CB20;;0\nA1;Bead;F.IRD;0.5;S70;22;41.6;COM|CB20;;0\n\
             A1;Bead;F.IRD;0.5;S70;23;41.6;COM|CB20;;0\nA1;Bead;F.IRD;0.5;S70;24;41.6;COM|CB20;;0\n\
             A2;Slid in;F.IRD;0;S70;16;25;;;0\nA3;Bad;F.IRD;0;S70;n/a;25;COM|CB20;;0",
        ),
        t("pro", "S70;F100;12.0000;GR;;0;;0\nS70;F050;10.0000;GR;;0;;0"),
        t("glt", "GLASSES;06MM;Single 6 mm;15;6;1;0\nGLASSES;4_16_4;Double 4/16/4;20;24;1;0\nGLASSES;8_20_8;Triple;30;36;1;0"),
        t("gla", "GR;;4_16_4;42.5000;;GLASSES;\nGR;;8_20_8;80.0000;;GLASSES;"),
        t("clr", "9010;Pure white;1;0;0;0"),
    ])
}

#[test]
fn the_use_and_glazing_tables_set_a_series_up() {
    use framecraft_catalog::Role;
    let import = import("acme.fpz", &archive_with_rules()).unwrap();
    let cat = &import.catalog;
    let s = cat.series("S70").unwrap();
    let role = |code: &str| s.profiles.iter().find(|p| p.code == code).unwrap().role;
    assert_eq!(role("M30"), Role::Mullion, "the mullion use wins over the transom one");
    assert_eq!(role("B24"), Role::Bead, "from the one-row table");
    assert_eq!(role("X1"), Role::Frame, "not listed: the description's guess");
    assert_eq!(role("T40"), Role::Transom);
    let d = &s.defaults;
    assert_eq!(d.frame, "F100", "F050 is first but its rebate has no beads");
    assert_eq!((d.sash.as_str(), d.mullion.as_str(), d.transom.as_str()), ("S200", "M30", ""));
    // Doors: the leaf names a door (a French window's doesn't, and a double-action one comes
    // last), the rail has the leaf's rebate,
    // and the threshold wins over the frame use it also has.
    assert_eq!((d.door.as_str(), d.bottom_rail.as_str(), d.threshold.as_str()), ("S300", "Z10", "SG1"));
    assert_eq!((role("Z05"), role("Z10"), role("SG1")), (Role::BottomRail, Role::BottomRail, Role::Threshold));
    assert_eq!(d.colour, "GR", "the mill finish every imported price is for");
    assert_eq!(d.glass, "4_16_4", "the first priced glass a bead holds (8/20/8 is too thick)");
    let beads: Vec<(f64, f64, &str)> = s.beads.iter().map(|b| (b.min, b.max, b.profile.as_str())).collect();
    assert_eq!(beads, [(3.5, 5.49, "CB20"), (5.5, 6.49, "B24"), (19.5, 24.49, "CB20")]);
    assert_eq!(s.bead_for(24.0, 0.0).unwrap().code, "CB20");
    assert!(s.bead_for(12.0, 0.0).is_err());
    assert_eq!(role("CB20"), Role::Bead, "copied from the common series");
    assert_eq!(s.profiles.iter().find(|p| p.code == "CB20").unwrap().face, 14.0);
    assert!(cat.series("COM").unwrap().defaults.frame.is_empty(), "a series without a frame or sash gets no defaults");
    let colours: Vec<&str> = cat.colours.iter().map(|c| c.code.as_str()).collect();
    assert_eq!(colours, ["9010", "GR"]);
    let r = &import.report;
    assert_eq!((r.tables.roles, r.tables.defaults, r.tables.beads), (13, 1, 1));
    for table in ["profile uses: 1 row", "glazing: 1 row"] {
        assert!(r.skipped.iter().any(|s| s.starts_with(table)), "{table} in {:?}", r.skipped);
    }
    assert!(r.notes.iter().any(|n| n.contains("default profiles for 1 series and glazing beads for 1")), "{:?}", r.notes);
    cat.validate().unwrap();
}

#[test]
fn each_bead_family_keeps_its_rules_and_a_three_plus_one_row_its_bottom_bead() {
    use framecraft_geom::Side;
    let mut members = members_with_rules();
    let (_, pns) = members.iter_mut().find(|(name, _)| name.ends_with(".pns")).unwrap();
    // A clipped family: CB20 at the bottom (the first bead) under B24 (the second) on the other
    // sides, kind 2. A second bead on a row of another kind is not a bottom bead; of a row's two
    // beads, the one the archive has goes all round when it lacks the other.
    pns.extend_from_slice(
        b"\r\nA6;Clip 3+1;F.IRD;0.5;S70;24;41.6;COM|CB20;S70|B24;0;0;2\r\nA7;Square;F.IRD;0.5;S70;24;41.6;S70|B24;COM|CB20;0;0;0\r\n\
          A8;Lost;F.IRD;0.5;S70;24;41.6;S70|B24;COM|NOPE;0;0;2",
    );
    let import = import("acme.fpz", &zip_of(&members)).unwrap();
    let s = import.catalog.series("S70").unwrap();
    assert_eq!(s.bead_families(), ["Bead", "Clip 3+1", "Square", "Lost"], "in the table's order");
    let on = |family: &str, side: Side| s.bead_rule(24.0, 41.6, family).unwrap().bead_on(side).to_string();
    assert_eq!((on("", Side::Top), on("", Side::Bottom)), ("CB20".into(), "CB20".into()), "no family: the first family's");
    assert_eq!((on("Clip 3+1", Side::Top), on("Clip 3+1", Side::Bottom)), ("B24".into(), "CB20".into()));
    assert_eq!((on("Square", Side::Top), on("Square", Side::Bottom)), ("B24".into(), "B24".into()));
    assert_eq!((on("Lost", Side::Top), on("Lost", Side::Bottom)), ("B24".into(), "B24".into()));
    let clip = s.beads.iter().find(|b| b.family == "Clip 3+1").unwrap();
    assert_eq!((clip.min, clip.max, clip.rebate), (23.5, 24.49, 41.6));
    let text = import.catalog.to_toml().unwrap();
    assert_eq!(framecraft_catalog::Catalog::from_toml(&text).unwrap(), import.catalog);
    import.catalog.validate().unwrap();
}

/// A `.PNF` row: family id; thickness; rebate; kind; maker; series; code; description; quantity;
/// optional; measure; and the rest zero, with `set` written over them.
fn glazing_item_row(id: &str, t: &str, kind: &str, code: &str, qty: &str, measure: &str, set: &[(usize, &str)]) -> String {
    let mut f: Vec<String> = vec!["0".into(); 30];
    for (i, v) in [(0, id), (1, t), (2, "41.6"), (3, kind), (4, "ACME"), (5, "ACME"), (6, code), (7, "Item"), (8, qty), (10, measure), (11, "")] {
        f[i] = v.into();
    }
    for (i, v) in set {
        f[*i] = (*v).into();
    }
    f.join(";")
}

#[test]
fn a_glazing_row_takes_its_gaskets_and_corner_pieces_and_a_change_of_them_splits_the_rule() {
    use framecraft_catalog::KitItem;
    let mut members = members_with_rules();
    members.push((
        "Accessori/ACME/Acme.fit".into(),
        b"ACME;G;G1;;Inner gasket;GUARNIZIONE;4;1;GR;1.2\r\nACME;G;G2;;Outer gasket;GUARNIZIONE;4;1;GR;0.8\r\nACME;C;CN;;Corner;ACC. PEZZO;1;1;GR;0.3".to_vec(),
    ));
    // 20 mm glass: the inner gasket listed twice round the glass, and four corners; 21 and 22 mm:
    // one inner and one outer gasket; 23 and 24 mm: nothing taken (an optional row, one on a
    // size system, an unknown accessory, a profile, a length offset, a piece on a formula).
    let rows = [
        glazing_item_row("a1", "20", "4", "G1", "1", "3.0000", &[]),
        glazing_item_row("A1", "20.0000", "4", "G1", "1.0000", "3", &[]),
        glazing_item_row("A1", "20", "1", "CN", "4", "3", &[]),
        glazing_item_row("A1", "21", "4", "G1", "1", "3", &[]),
        glazing_item_row("A1", "21", "4", "G2", "1", "3", &[]),
        glazing_item_row("A1", "22", "4", "G1", "1", "3", &[]),
        glazing_item_row("A1", "22", "4", "G2", "1", "3", &[]),
        glazing_item_row("A1", "23", "4", "G1", "1", "3", &[(9, "1")]),
        glazing_item_row("A1", "23", "4", "G1", "1", "3", &[(26, "1")]),
        glazing_item_row("A1", "24", "4", "NOPE", "1", "3", &[]),
        glazing_item_row("A1", "24", "10", "B24", "2", "1", &[]),
        glazing_item_row("A1", "24", "4", "G2", "1", "3", &[(14, "-40")]),
        glazing_item_row("A1", "24", "1", "CN", "1", "5", &[(11, "L/2")]),
        glazing_item_row("A1", "x", "4", "G1", "1", "3", &[]),
    ];
    members.push(("Accessori/ACME/Acme.pnf".into(), rows.join("\r\n").into_bytes()));
    let import = import("acme.fpz", &zip_of(&members)).unwrap();
    let s = import.catalog.series("S70").unwrap();
    let rules: Vec<(f64, f64, &str, &[KitItem])> =
        s.beads.iter().filter(|b| b.min >= 19.0).map(|b| (b.min, b.max, b.profile.as_str(), &b.items[..])).collect();
    let round = |w: f64, h: f64, code: &str| KitItem::length(code, 1.0, w, h);
    assert_eq!(
        rules,
        [
            (19.5, 20.49, "CB20", &[round(4.0, 4.0, "G1"), KitItem::each("CN", 4.0)][..]),
            (20.5, 22.49, "CB20", &[round(2.0, 2.0, "G1"), round(2.0, 2.0, "G2")][..]),
            (22.5, 24.49, "CB20", &[][..]),
        ]
    );
    let r = &import.report.tables;
    assert_eq!((r.bead_rules_with_items, r.glazing_items_left_out), (2, 6));
    assert!(import.report.notes.iter().any(|n| n.contains("2 bead rules")), "{:?}", import.report.notes);
    assert!(import.report.skipped.iter().any(|n| n.starts_with("glazing accessories: 1 row")), "{:?}", import.report.skipped);
    let text = import.catalog.to_toml().unwrap();
    assert_eq!(framecraft_catalog::Catalog::from_toml(&text).unwrap(), import.catalog);
    import.catalog.validate().unwrap();
}

#[test]
fn junk_in_glazing_accessories_never_panics_and_validates() {
    let junk = ["", "x", "NaN", "inf", "-inf", "-1", "0", "1e308", "1e6", "4294967295", "3.5", "5", "\u{0}", "é∞", &"9".repeat(400)];
    let mut rows = Vec::new();
    for field in 0..30 {
        for (n, j) in junk.iter().enumerate() {
            let measure = ["3", "1", "5"][n % 3];
            let mut row: Vec<String> = glazing_item_row("A1", "20", ["4", "1"][n % 2], ["G1", "CN"][n % 2], "1", measure, &[(11, "L+H")])
                .split(';')
                .map(String::from)
                .collect();
            if let Some(f) = row.get_mut(field) {
                *f = (*j).to_string();
            }
            rows.push(row.join(";"));
        }
    }
    // The largest quantity a row may give, on every measure (a glass of its own each), once and
    // twice over for one accessory.
    let qty = framecraft_geom::limits::MAX_QTY.to_string();
    for (measure, t) in [("1", "4"), ("2", "5"), ("3", "6"), ("4", "21"), ("5", "22")] {
        rows.push(glazing_item_row("A1", t, "4", "G1", &qty, measure, &[(11, "2*L+2*H")]));
        rows.push(glazing_item_row("A1", t, "1", "CN", &qty, measure, &[]));
    }
    for _ in 0..2 {
        rows.push(glazing_item_row("A1", "23", "4", "G1", &qty, "3", &[]));
        rows.push(glazing_item_row("A1", "23", "1", "CN", &qty, "3", &[]));
    }
    let mut members = members_with_rules();
    members.push(("Accessori/ACME/Acme.fit".into(), b"ACME;G;G1;;Gasket;GUARNIZIONE;4;1;GR;1.2\r\nACME;C;CN;;Corner;ACC. PEZZO;1;1;GR;0.3".to_vec()));
    members.push(("Accessori/ACME/Acme.pnf".into(), rows.join("\r\n").into_bytes()));
    let import = import("acme.fpz", &zip_of(&members)).unwrap();
    import.catalog.validate().unwrap();
    let s = import.catalog.series("S70").unwrap();
    assert!(s.beads.iter().any(|b| !b.items.is_empty()), "the plain rows are still taken");
}

#[test]
fn every_rebate_keeps_its_bead_rules_and_every_profile_its_rebate() {
    let mut members = members_with_rules();
    let (_, pns) = members.iter_mut().find(|(name, _)| name.ends_with(".pns")).unwrap();
    // T40's 32 mm rebate takes B24 for 24 mm glass, and 30 mm glass any holder's CB20.
    pns.extend_from_slice(b"\r\nA4;Bead;F.IRD;0.5;S70;24;32;S70|B24;;0\r\nA5;Bead;F.IRD;0.5;S70;30;0;COM|CB20;;0");
    let import = import("acme.fpz", &zip_of(&members)).unwrap();
    let s = import.catalog.series("S70").unwrap();
    let rebate = |code: &str| s.profiles.iter().find(|p| p.code == code).unwrap().rebate;
    assert_eq!((rebate("S200"), rebate("T40"), rebate("F050"), rebate("B24")), (41.6, 32.0, 25.0, 0.0));
    let beads: Vec<(f64, f64, &str, f64)> = s.beads.iter().map(|b| (b.min, b.max, b.profile.as_str(), b.rebate)).collect();
    assert_eq!(
        beads,
        [
            // The sash's rebate first, then the others in order.
            (3.5, 5.49, "CB20", 41.6),
            (5.5, 6.49, "B24", 41.6),
            (19.5, 24.49, "CB20", 41.6),
            (29.5, 30.49, "CB20", 0.0),
            (23.5, 24.49, "B24", 32.0),
        ]
    );
    let bead = |thickness: f64, rebate: f64| s.bead_for(thickness, rebate).unwrap().code.as_str();
    assert_eq!((bead(24.0, 41.6), bead(24.0, 32.0), bead(24.0, 25.0), bead(30.0, 32.0)), ("CB20", "B24", "CB20", "CB20"));
    assert_eq!(s.defaults.glass, "4_16_4", "the default glass is held by a bead for the sash's rebate");
    let text = import.catalog.to_toml().unwrap();
    assert_eq!(framecraft_catalog::Catalog::from_toml(&text).unwrap(), import.catalog);
    import.catalog.validate().unwrap();
}

/// A kit row: maker; kit; description; ; ; kind; maker; series; code; description; quantity;
/// flag; measure; formula; and the condition fields, all zero unless given.
fn kit_row(kit: &str, kind: u8, code: &str, qty: &str, formula: &str, condition: Option<(usize, &str)>) -> String {
    let mut f: Vec<String> = vec!["0".into(); 36];
    for (i, v) in [(0, "ACME"), (1, kit), (2, "Kit"), (3, ""), (4, ""), (6, "ACME"), (7, "S70"), (8, code), (9, "Item"), (10, qty), (13, formula)] {
        f[i] = v.into();
    }
    f[5] = kind.to_string();
    if let Some((i, v)) = condition {
        f[i] = v.into();
    }
    f.join(";")
}

/// A gasket row whose length comes from `formula` (measure 5).
fn gasket_row(kit: &str, code: &str, qty: &str, formula: &str) -> String {
    measured_row(kit, code, qty, "5", formula)
}

/// A gasket row measured by `measure` (the thirteenth field).
fn measured_row(kit: &str, code: &str, qty: &str, measure: &str, formula: &str) -> String {
    let mut f: Vec<String> = kit_row(kit, 4, code, qty, formula, None).split(';').map(str::to_string).collect();
    f[12] = measure.into();
    f.join(";")
}

#[test]
fn a_gasket_formula_is_read_only_when_it_adds_width_and_height() {
    use super::kits::linear;
    assert_eq!(linear("2*L+3*H"), Some((2.0, 3.0)));
    assert_eq!(linear(" 2*l + 4*h "), Some((2.0, 4.0)));
    assert_eq!(linear("2H+L"), Some((1.0, 2.0)));
    assert_eq!(linear(" H"), Some((0.0, 1.0)));
    assert_eq!(linear("L+L+0,5*H"), Some((2.0, 0.5)));
    // The outer box: the window's outer width and height.
    assert_eq!(linear("2*LBOX+4*HBOX"), Some((2.0, 4.0)));
    assert_eq!(linear("2*lbox+2*hbox+4*H"), Some((2.0, 6.0)));
    for junk in [
        "",
        "SX",
        "50",
        "(H/61)*L",
        "H+AE-238",
        "L+AE+AE",
        "2*O1+4*AE+2*H",
        "2*L-H",
        "L+",
        "+H",
        "*H",
        "-2*L",
        "0*L",
        "1e400*H",
        "NAN*H",
        "INF*L",
        "101*H",
        "HL",
        "2**L",
        "LH",
        "é*L",
        &"L+".repeat(40),
    ] {
        assert_eq!(linear(junk), None, "{junk:?}");
    }
}

#[test]
fn a_size_formula_is_read_when_it_is_linear_in_width_and_height() {
    use super::kits::formula;
    use framecraft_catalog::KitDim;
    let d = |width: f64, height: f64, mm: f64| Some(KitDim { width, height, sash: 0.0, mm, ..KitDim::default() });
    assert_eq!(formula("L/2+45"), d(0.5, 0.0, 45.0));
    assert_eq!(formula("(4*L)+130"), d(4.0, 0.0, 130.0));
    assert_eq!(formula("H-300"), d(0.0, 1.0, -300.0));
    assert_eq!(formula("2*L+5*H+2000"), d(2.0, 5.0, 2000.0));
    assert_eq!(formula(" h - 2 * 150 "), d(0.0, 1.0, -300.0));
    assert_eq!(formula("P/4"), d(0.5, 0.5, 0.0));
    assert_eq!(formula("2*(L+H)-L"), d(1.0, 2.0, 0.0));
    assert_eq!(formula("0,5*L"), d(0.5, 0.0, 0.0));
    assert_eq!(formula("1000"), d(0.0, 0.0, 1000.0));
    assert_eq!(formula("L-L"), d(0.0, 0.0, 0.0));
    // The handle's height, by the manual's name and the archives' other one.
    let at = |height: f64, handle: f64, mm: f64| Some(KitDim { height, handle, mm, ..KitDim::default() });
    assert_eq!(formula(" HND"), at(0.0, 1.0, 0.0));
    assert_eq!(formula("H-HMAN-215"), at(1.0, -1.0, -215.0));
    assert_eq!(formula("(hnd-40)/2"), at(0.0, 0.5, -20.0));
    assert_eq!(formula("H+30-HMAN-238"), at(1.0, -1.0, -208.0));
    assert_eq!(formula("2HND-HND"), at(0.0, 1.0, 0.0));
    assert_eq!(formula("HND-HND+5"), at(0.0, 0.0, 5.0));
    // The outer box's width and height, the window's outer size.
    assert_eq!(formula("LBOX-98"), d(1.0, 0.0, -98.0));
    assert_eq!(formula("(LBOX/2)-28"), d(0.5, 0.0, -28.0));
    assert_eq!(formula("hbox-59"), d(0.0, 1.0, -59.0));
    assert_eq!(formula("2LBOX+4*HBOX"), d(2.0, 4.0, 0.0));
    assert_eq!(formula("4*H+4*LBOX"), d(4.0, 4.0, 0.0));
    for junk in [
        "",
        "HMAM-180",
        "HNDX",
        "HMAN2",
        "HND*H",
        "H/HND",
        "HND/(HND-HND)",
        "200*HND",
        "LBOX1",
        "LBOXX",
        "BOX",
        "LBOX*HBOX",
        "H/HBOX",
        "SX+HSX+HSX",
        "L1",
        "L*H",
        "L/H",
        "L/0",
        "L/(2-2)",
        "-L",
        "L--H",
        "L+",
        "()",
        "(L",
        "L)",
        "1.2.3*L",
        "1e5*L",
        "200*L",
        "9999999",
        "2**L",
        "((((((((((L))))))))))",
        "é*L",
        &"L+".repeat(40),
    ] {
        assert_eq!(formula(junk), None, "{junk:?}");
    }
}

/// A formula on the sash's size: the opening's, or the first sash's share of it (`O1`), and the
/// profiles' overlap `AE` once on each side, so twice for each side the formula names.
#[test]
fn a_size_formula_on_the_sash_is_read_when_it_names_the_overlap_on_both_sides() {
    use super::kits::formula;
    use framecraft_catalog::KitDim;
    let d = |width: f64, height: f64, mm: f64| Some(KitDim { width, height, mm, ..KitDim::default() });
    let on = |sash: f64, sash_height: f64, handle: f64, mm: f64| Some(KitDim { sash, sash_height, handle, mm, ..KitDim::default() });
    assert_eq!(formula("H+AE+AE"), on(0.0, 1.0, 0.0, 0.0));
    assert_eq!(formula("o1 + ae + ae"), on(1.0, 0.0, 0.0, 0.0));
    assert_eq!(formula("(O1+AE+AE)/2"), on(0.5, 0.0, 0.0, 0.0));
    assert_eq!(formula("(L+AE+AE)/2-110"), on(0.5, 0.0, 0.0, -110.0));
    assert_eq!(formula("H+AE+AE-HND-238"), on(0.0, 1.0, -1.0, -238.0));
    assert_eq!(formula("(H+AE+AE)-(HND*0.6)"), on(0.0, 1.0, -0.6, 0.0));
    assert_eq!(formula("((H+AE+AE)/3)*2"), on(0.0, 2.0 / 3.0, 0.0, 0.0));
    assert_eq!(formula("H+2AE"), on(0.0, 1.0, 0.0, 0.0));
    assert_eq!(formula("P+8*AE"), on(2.0, 2.0, 0.0, 0.0));
    assert_eq!(formula("O1+AE+AE+H+AE+AE"), on(1.0, 1.0, 0.0, 0.0));
    assert_eq!(formula("H+AE+AE+HBOX-HBOX"), on(0.0, 1.0, 0.0, 0.0));
    assert_eq!(formula("AE-AE+L"), d(1.0, 0.0, 0.0));
    for junk in [
        "H+AE",
        "AE-30",
        "AE+AE",
        "HND+AE-125",
        "H+AE-HND-125",
        "H-HND+AE-150",
        "L+H+AE+AE",
        "H-AE-AE",
        "O1",
        "O1/2",
        "O1+40",
        "O2+AE+AE",
        "O11+AE+AE",
        "AE1",
        "AEX+H",
        "H*AE",
        "AE/2+H",
        "LBOX+AE+AE",
        "H++AE+AE",
        "LBOX+AE",
    ] {
        assert_eq!(formula(junk), None, "{junk:?}");
    }
}

/// A kit row as the current archives write it (82 fields), zero or empty but for `set`.
fn sized_row(kit: &str, kind: u8, code: &str, qty: &str, set: &[(usize, &str)]) -> String {
    let mut f: Vec<String> =
        (0..82).map(|i| if [13, 15, 29, 44, 50, 56, 62, 68, 74, 80].contains(&i) { String::new() } else { "0".into() }).collect();
    for (i, v) in [(0, "ACME"), (1, kit), (2, "Kit"), (6, "ACME"), (7, "S70"), (8, code), (9, "Item"), (10, qty)] {
        f[i] = v.into();
    }
    f[5] = kind.to_string();
    for (i, v) in set {
        f[*i] = (*v).into();
    }
    f.join(";")
}

#[test]
fn kit_rows_by_size_and_by_distance_are_taken() {
    use framecraft_catalog::{KitDim, KitEvery, KitRange};
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let k = "S70 1ANTA FIN";
    let old: String = sized_row(k, 1, "H5", "1", &[(23, "1"), (27, "1000")]).split(';').take(40).collect::<Vec<_>>().join(";");
    let kits = [
        // Two hinges by height, in ranges that meet: two items, not one.
        sized_row(k, 1, "H5", "2", &[(23, "1"), (27, "1200")]),
        sized_row(k, 1, "H5", "3", &[(23, "1"), (26, "1200.1"), (27, "2400")]),
        // A formula in the first condition and the first sash's width in the second.
        sized_row(k, 1, "A1", "1", &[(23, "5"), (15, "L/2+45"), (26, "300"), (27, "9000"), (32, "101"), (30, "400"), (31, "800")]),
        // By distance: along three sides, at most 6; along a formula.
        sized_row(k, 1, "A1", "2", &[(24, "500"), (25, "6"), (81, "4")]),
        sized_row(k, 1, "A1", "1", &[(24, "300"), (81, "5"), (80, "H-300")]),
        // A gasket round the window only up to 1000 mm wide; a later plain row of it adds to
        // the plain one, not to it.
        sized_row(k, 4, "G7", "1", &[(12, "3"), (23, "2"), (27, "1000")]),
        sized_row(k, 4, "G7", "1", &[(12, "1")]),
        sized_row(k, 4, "G7", "1", &[(12, "2")]),
        // Plain rows still add up.
        sized_row(k, 1, "A1", "1", &[]),
        sized_row(k, 1, "A1", "1", &[]),
        // An old, shorter row reads as far as it goes.
        old,
        // Left out: a sash's weight, a sliding window's profile, a distance with no size, an
        // unknown formula variable, a length offset, an empty range, a range with no size, a
        // range upside down, a distance under 1 mm.
        sized_row(k, 1, "A1", "1", &[(23, "201"), (27, "130")]),
        sized_row(k, 1, "A1", "1", &[(47, "41")]),
        sized_row(k, 1, "A1", "1", &[(24, "500")]),
        sized_row(k, 1, "A1", "1", &[(23, "5"), (15, "H+AE"), (27, "900")]),
        sized_row(k, 1, "A1", "1", &[(16, "10")]),
        sized_row(k, 1, "A1", "1", &[(23, "1")]),
        sized_row(k, 1, "A1", "1", &[(26, "100"), (27, "200")]),
        sized_row(k, 1, "A1", "1", &[(23, "2"), (26, "900"), (27, "800")]),
        sized_row(k, 1, "A1", "1", &[(24, "0,5"), (81, "1")]),
    ]
    .join("\n");
    let z = zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70"])),
        t(
            "fit",
            "ACME;SCREWS;A1;;Screw 4x20;ACC. PEZZO;1;100;GR;0.5000;;;;0;1;\n\
             ACME;HINGES;H5;;Hinge;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;\n\
             ACME;GASKETS;G7;;Gasket 7 mm;GUARNIZIONE;4;1;GR;1.2000;;;;0;1;",
        ),
        t("kit", &kits),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let items = &cat.kits.iter().find(|x| x.code == k).unwrap().items;
    let range = |of: KitDim, min: f64, max: f64| KitRange { of, min, max };
    type Row<'a> = (&'a str, f64, f64, f64, &'a [KitRange], Option<KitEvery>);
    let got: Vec<Row> = items.iter().map(|i| (i.accessory.as_str(), i.qty, i.width, i.height, i.when.as_slice(), i.every)).collect();
    let three = KitDim { width: 1.0, height: 2.0, ..KitDim::default() };
    let half = KitDim { width: 0.5, mm: 45.0, ..KitDim::default() };
    let less = KitDim { height: 1.0, mm: -300.0, ..KitDim::default() };
    assert_eq!(
        got,
        [
            ("A1", 1.0, 0.0, 0.0, &[range(half, 300.0, 9000.0), range(KitDim::SASH, 400.0, 800.0)][..], None),
            ("A1", 2.0, 0.0, 0.0, &[][..], Some(KitEvery { of: three, mm: 500.0, max: 6.0 })),
            ("A1", 1.0, 0.0, 0.0, &[][..], Some(KitEvery { of: less, mm: 300.0, max: 0.0 })),
            ("A1", 2.0, 0.0, 0.0, &[][..], None),
            ("G7", 1.0, 2.0, 2.0, &[range(KitDim::WIDTH, 0.0, 1000.0)][..], None),
            ("G7", 1.0, 1.0, 1.0, &[][..], None),
            ("H5", 2.0, 0.0, 0.0, &[range(KitDim::HEIGHT, 0.0, 1200.0)][..], None),
            ("H5", 3.0, 0.0, 0.0, &[range(KitDim::HEIGHT, 1200.1, 2400.0)][..], None),
            ("H5", 1.0, 0.0, 0.0, &[range(KitDim::HEIGHT, 0.0, 1000.0)][..], None),
        ]
    );
    let r = &import.report.tables;
    assert_eq!((r.kits, r.kit_items_sized, r.kit_rows_left_out), (1, 7, 9));
    assert!(import.report.notes.iter().any(|n| n.contains("7 of their items only on some sizes")), "{:?}", import.report.notes);
    cat.validate().unwrap();
}

/// Kit rows of profiles cut to length (kind 10) and gaskets cut with an offset (kind 4) are
/// taken; the profiles are copied into the series that take their kits from the series each row
/// names, else from the first that has them.
#[test]
fn kit_profiles_cut_to_length_and_offsets_are_imported() {
    use framecraft_catalog::{Applies, KitDim};
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let (k, lock) = ("S70 1AR", "S70 SERRATURA");
    let kits = [
        sized_row(k, 1, "H5", "1", &[]),
        // Two drive rods of H - 57 from the range's common series, one of L + 43 - 238, one of
        // the series' own frame profile across the width; a gasket round the window less 40 mm.
        sized_row(k, 10, "R10", "2", &[(7, "COMUNE"), (12, "1"), (16, "-57")]),
        sized_row(k, 10, "R20", "1", &[(7, "COMUNE"), (12, "5"), (13, "L+43-238")]),
        sized_row(k, 10, "F100", "1", &[(12, "2")]),
        sized_row(k, 4, "G7", "2", &[(12, "3"), (16, "-40")]),
        // A profile no series has is dropped.
        sized_row(k, 10, "NOPE", "1", &[(12, "1")]),
        // Left out: the first sash's width, an unknown code, an offset that isn't a number, a
        // formula on a variable not read, a length out of bounds, an offset on a piece accessory
        // and on a gasket that isn't a number.
        sized_row(k, 10, "R10", "1", &[(12, "101")]),
        sized_row(k, 10, "R10", "1", &[(12, "9")]),
        sized_row(k, 10, "R10", "1", &[(12, "1"), (16, "x")]),
        sized_row(k, 10, "R10", "1", &[(12, "5"), (13, "AE-30")]),
        sized_row(k, 10, "R10", "1", &[(12, "1"), (16, "2e6")]),
        sized_row(k, 1, "H5", "1", &[(16, "10")]),
        sized_row(k, 4, "G7", "1", &[(12, "3"), (16, "x")]),
        // An optional lock's rod, from a series that doesn't have it: the first that does.
        sized_row(lock, 10, "R30", "1", &[(12, "1"), (16, "-100")]),
    ]
    .join("\n");
    let z = zip_of(&[
        dxf("A80", "A80", "R10", section(12.0, 6.0, &["DESC:Asta 80"])),
        dxf("COMUNE", "COMUNE", "R10", section(10.0, 4.0, &["DESC:Asta comune"])),
        dxf("COMUNE", "COMUNE", "R20", section(10.0, 4.0, &["DESC:Binario"])),
        dxf("COMUNE", "COMUNE", "R30", section(10.0, 4.0, &["DESC:Asta serratura"])),
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70"])),
        t(
            "fit",
            "ACME;HINGES;H5;;Hinge;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;\n\
             ACME;GASKETS;G7;;Gasket 7 mm;GUARNIZIONE;4;1;GR;1.2000;;;;0;1;",
        ),
        t("kit", &kits),
        t("kgo", "Chiusure;1;g2"),
        t("KNF", &format!("ACME;{lock};g2")),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let items: Vec<(&str, f64, bool, Option<KitDim>)> =
        cat.kits.iter().find(|x| x.code == k).unwrap().items.iter().map(|i| (i.accessory.as_str(), i.qty, i.profile, i.cut)).collect();
    let dim = |width: f64, height: f64, mm: f64| Some(KitDim { width, height, mm, ..KitDim::default() });
    assert_eq!(
        items,
        [
            ("F100", 1.0, true, dim(1.0, 0.0, 0.0)),
            ("G7", 2.0, false, dim(2.0, 2.0, -40.0)),
            ("H5", 1.0, false, None),
            ("R10", 2.0, true, dim(0.0, 1.0, -57.0)),
            ("R20", 1.0, true, dim(1.0, 0.0, -195.0)),
        ]
    );
    let s70 = cat.series("S70").unwrap();
    assert_eq!(s70.kits.iter().map(|r| (r.applies, r.accessory.as_str())).collect::<Vec<_>>(), [(Applies::TiltTurn, k)]);
    assert_eq!(s70.optional_kits.iter().flat_map(|g| &g.kits).collect::<Vec<_>>(), [lock]);
    let got: Vec<(&str, Role, &str)> = s70.profiles.iter().map(|p| (p.code.as_str(), p.role, p.description.as_str())).collect();
    assert_eq!(got[1..], [("R10", Role::Other, "Asta comune"), ("R20", Role::Other, "Binario"), ("R30", Role::Other, "Asta serratura")], "{got:?}");
    assert_eq!(got[0].0, "F100");
    assert_eq!(cat.series("COMUNE").unwrap().profiles.len(), 3, "the common series is as it was");
    let r = &import.report.tables;
    assert_eq!((r.kit_profile_items, r.kit_offset_items, r.kit_profiles_copied, r.kit_rows_left_out), (4, 1, 3, 7));
    assert!(import.report.notes.iter().any(|n| n.contains("4 kit items are profiles cut to length")), "{:?}", import.report.notes);
    cat.validate().unwrap();
}

/// Kit rows measured on the handle's height (`HND`, `HMAN`) are read: a drive rod above the
/// handle, one below it, one as long as the handle is high, with the row's length offset; a
/// gasket can't be measured on it, nor a row on another variable.
#[test]
fn kit_rows_on_the_handle_height_are_imported() {
    use framecraft_catalog::KitDim;
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let k = "S70 1AR";
    let kits = [
        sized_row(k, 1, "H5", "1", &[]),
        sized_row(k, 10, "R10", "1", &[(12, "5"), (13, "H-HMAN-215"), (16, "43")]),
        sized_row(k, 10, "R10", "1", &[(12, "5"), (13, "HMAN-123")]),
        sized_row(k, 10, "R10", "2", &[(12, "5"), (13, " HND")]),
        // Left out: a gasket on the handle's height, a rod on the sash's overlap as well.
        sized_row(k, 4, "G7", "1", &[(12, "5"), (13, "HND")]),
        sized_row(k, 10, "R10", "1", &[(12, "5"), (13, "H+AE-HND-125")]),
    ]
    .join("\n");
    let z = zip_of(&[
        dxf("S70", "S70", "R10", section(10.0, 4.0, &["DESC:Asta"])),
        t(
            "fit",
            "ACME;HINGES;H5;;Hinge;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;\n\
             ACME;GASKETS;G7;;Gasket 7 mm;GUARNIZIONE;4;1;GR;1.2000;;;;0;1;",
        ),
        t("kit", &kits),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let cuts: Vec<(&str, f64, Option<KitDim>)> =
        cat.kits.iter().find(|x| x.code == k).unwrap().items.iter().map(|i| (i.accessory.as_str(), i.qty, i.cut)).collect();
    let at = |height: f64, handle: f64, mm: f64| Some(KitDim { height, handle, mm, ..KitDim::default() });
    assert_eq!(cuts, [("H5", 1.0, None), ("R10", 1.0, at(1.0, -1.0, -172.0)), ("R10", 1.0, at(0.0, 1.0, -123.0)), ("R10", 2.0, at(0.0, 1.0, 0.0))]);
    let r = &import.report.tables;
    assert_eq!((r.kit_handle_items, r.kit_profile_items, r.kit_rows_left_out), (3, 3, 2));
    assert!(import.report.notes.iter().any(|n| n.contains("3 kit items are measured on the handle's height")), "{:?}", import.report.notes);
    cat.validate().unwrap();
}

/// Kit rows measured on the outer box (`LBOX`, `HBOX`: the window's outer width and height)
/// are read: a sliding frame's track across the width, its jambs' pieces with an offset, a gasket
/// round the frame and a row only up to a box width; a row on the box and another variable
/// isn't, nor one that multiplies the box's sizes.
#[test]
fn kit_rows_on_the_outer_box_are_imported() {
    use framecraft_catalog::{KitDim, KitRange};
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let k = "S70 1AR";
    let kits = [
        sized_row(k, 10, "R10", "1", &[(12, "5"), (13, "LBOX-98")]),
        sized_row(k, 10, "R10", "2", &[(12, "5"), (13, "HBOX"), (16, "-42")]),
        sized_row(k, 4, "G7", "1", &[(12, "5"), (13, "2*LBOX+4*HBOX")]),
        sized_row(k, 1, "H5", "1", &[(23, "5"), (15, "LBOX"), (26, "0"), (27, "1500")]),
        // Left out: the box and the sash's overlap, the box's area.
        sized_row(k, 10, "R10", "1", &[(12, "5"), (13, "LBOX+AE")]),
        sized_row(k, 4, "G7", "1", &[(12, "5"), (13, "LBOX*HBOX")]),
    ]
    .join("\n");
    let z = zip_of(&[
        dxf("S70", "S70", "R10", section(10.0, 4.0, &["DESC:Binario"])),
        t(
            "fit",
            "ACME;HINGES;H5;;Hinge;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;\n\
             ACME;GASKETS;G7;;Gasket 7 mm;GUARNIZIONE;4;1;GR;1.2000;;;;0;1;",
        ),
        t("kit", &kits),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    // An item's accessory, count, width and height factors, cut and conditions.
    type Item<'a> = (&'a str, f64, f64, f64, Option<KitDim>, &'a [KitRange]);
    let items: Vec<Item> = cat
        .kits
        .iter()
        .find(|x| x.code == k)
        .unwrap()
        .items
        .iter()
        .map(|i| (i.accessory.as_str(), i.qty, i.width, i.height, i.cut, i.when.as_slice()))
        .collect();
    let dim = |width: f64, height: f64, mm: f64| Some(KitDim { width, height, mm, ..KitDim::default() });
    let narrow = [KitRange { of: KitDim::WIDTH, min: 0.0, max: 1500.0 }];
    assert_eq!(
        items,
        [
            ("G7", 1.0, 2.0, 4.0, None, &[][..]),
            ("H5", 1.0, 0.0, 0.0, None, &narrow[..]),
            ("R10", 1.0, 0.0, 0.0, dim(1.0, 0.0, -98.0), &[][..]),
            ("R10", 2.0, 0.0, 0.0, dim(0.0, 1.0, -42.0), &[][..]),
        ]
    );
    let r = &import.report.tables;
    assert_eq!((r.kit_profile_items, r.kit_items_sized, r.kit_rows_left_out), (2, 1, 2));
    cat.validate().unwrap();
}

#[test]
fn kit_rows_on_the_sash_are_imported() {
    use framecraft_catalog::{KitDim, KitRange};
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let k = "S70 1AR";
    let kits = [
        sized_row(k, 10, "R10", "1", &[(12, "5"), (13, "O1+AE+AE"), (16, "-907")]),
        sized_row(k, 10, "R10", "2", &[(12, "5"), (13, "(O1+AE+AE)/2"), (16, "-154")]),
        sized_row(k, 10, "R10", "1", &[(12, "5"), (13, " H+AE+AE-HND"), (16, "-170.5")]),
        sized_row(k, 1, "H5", "1", &[(23, "5"), (15, "H+AE+AE"), (26, "1200.1"), (27, "6000")]),
        sized_row(k, 1, "H5", "1", &[(23, "5"), (15, "(L+AE+AE)/2-110"), (26, "0"), (27, "800")]),
        // Left out: the sash's overlap once, another sash's width, the first sash's share alone,
        // the box with the overlap, and a gasket measured on the sash.
        sized_row(k, 1, "H5", "1", &[(23, "5"), (15, "HND+AE-125"), (26, "0"), (27, "800")]),
        sized_row(k, 1, "H5", "1", &[(23, "5"), (15, "O2+AE+AE"), (26, "0"), (27, "800")]),
        sized_row(k, 10, "R10", "1", &[(12, "5"), (13, "O1-30")]),
        sized_row(k, 10, "R10", "1", &[(12, "5"), (13, "LBOX+AE+AE")]),
        sized_row(k, 4, "G7", "1", &[(12, "5"), (13, "L+AE+AE")]),
    ]
    .join("\n");
    let z = zip_of(&[
        dxf("S70", "S70", "R10", section(10.0, 4.0, &["DESC:Astina"])),
        t(
            "fit",
            "ACME;HINGES;H5;;Hinge;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;\n\
             ACME;GASKETS;G7;;Gasket 7 mm;GUARNIZIONE;4;1;GR;1.2000;;;;0;1;",
        ),
        t("kit", &kits),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    // An item's accessory, count, cut and conditions.
    type Item<'a> = (&'a str, f64, Option<KitDim>, &'a [KitRange]);
    let items: Vec<Item> =
        cat.kits.iter().find(|x| x.code == k).unwrap().items.iter().map(|i| (i.accessory.as_str(), i.qty, i.cut, i.when.as_slice())).collect();
    let on = |sash: f64, sash_height: f64, handle: f64, mm: f64| KitDim { sash, sash_height, handle, mm, ..KitDim::default() };
    let tall = [KitRange { of: KitDim::SASH_HEIGHT, min: 1200.1, max: 6000.0 }];
    let narrow = [KitRange { of: on(0.5, 0.0, 0.0, -110.0), min: 0.0, max: 800.0 }];
    assert_eq!(
        items,
        [
            ("H5", 1.0, None, &tall[..]),
            ("H5", 1.0, None, &narrow[..]),
            ("R10", 1.0, Some(on(1.0, 0.0, 0.0, -907.0)), &[][..]),
            ("R10", 2.0, Some(on(0.5, 0.0, 0.0, -154.0)), &[][..]),
            ("R10", 1.0, Some(on(0.0, 1.0, -1.0, -170.5)), &[][..]),
        ]
    );
    let r = &import.report.tables;
    assert_eq!((r.kit_profile_items, r.kit_items_sized, r.kit_handle_items, r.kit_rows_left_out), (3, 2, 1, 5));
    cat.validate().unwrap();
}

#[test]
fn junk_in_kit_sizes_never_panics_and_validates() {
    let junk = [
        "",
        "0",
        "1",
        "2",
        "3",
        "4",
        "5",
        "101",
        "201",
        "-1",
        "0,5",
        "1e308",
        "-1e308",
        "NaN",
        "inf",
        "9999999",
        "L",
        "(((((((((L)))))))))",
        "L*H",
        "L/0",
        "2*L+5*H+2000",
        "P/0,0001",
        "99*P-99*P+L",
        "H-HMAN-215",
        "HND",
        "99*HND-L",
        "LBOX-98",
        "2*LBOX+4*HBOX",
        "LBOX*HBOX",
        "é",
        "\u{0}",
    ];
    let fields = [10, 12, 13, 15, 16, 23, 24, 25, 26, 27, 29, 30, 31, 32, 34, 35, 38, 44, 45, 46, 47, 74, 75, 76, 77, 80, 81];
    let mut seed = 0x2545_f491_u32;
    let mut next = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) as usize
    };
    let mut rows = Vec::new();
    for n in 0..600 {
        // A few junk fields a row, on a gasket's measure and a plausible quantity.
        let (kind, code) = if n % 2 == 0 { (1, "A1") } else { (4, "G7") };
        let mut set = vec![(12, ["1", "2", "3", "4", "5"][n % 5]), (23, ["1", "5", "101"][n % 3]), (15, "L/2"), (27, "2000"), (24, "300"), (81, "2")];
        // Choice groups: listed, unlisted and a name shared by two ids, picked or not.
        set.extend([(38, ["", "{A}", "{B}", "{C}", "{D}"][n % 5]), (34, ["0", "1", "-1"][n % 3]), (35, ["", "Same", "Same"][n % 3])]);
        if kind == 4 {
            set.push((13, "2*L+H"));
        }
        set.extend((0..1 + n % 4).map(|_| (fields[next() % fields.len()], junk[next() % junk.len()])));
        rows.push(sized_row("S70 1ANTA FIN", kind, code, ["1", "2", "0,5"][n % 3], &set));
    }
    let z = zip_of(&[
        dxf("S70", "S70", "F1", section(70.0, 60.0, &[])),
        ("Accessori/ACME/a.fit".into(), b"ACME;S;A1;;Screw;ACC. PEZZO;1;1;GR;0.5\r\nACME;G;G7;;Gasket;GUARNIZIONE;4;1;GR;1.2".to_vec()),
        ("Accessori/ACME/a.kit".into(), rows.join("\r\n").into_bytes()),
        (
            "Accessori/ACME/a.kgo".into(),
            [";;", "Same;0;{A}", "Same;1;{B}", "x;2;{C}", "y;9;{D}", "z;-1;{D}", "\u{0};0;\u{0}", "Same;0;{A}", &"w".repeat(500), "0;0;0"]
                .join("\r\n")
                .into_bytes(),
        ),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    import.catalog.validate().unwrap();
    let r = &import.report.tables;
    assert!(r.kit_items_sized > 0 && r.kit_rows_left_out > 0 && r.kit_choice_items > 0, "{r:?}");
}

#[test]
fn kit_rows_in_choice_groups_are_alternatives_picked_by_default() {
    use framecraft_catalog::{KitChoice, Pick};
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let k = "S70 1ANTA FIN";
    let alt = |code: &str, qty: &str, id: &str, name: &str, default: &str, more: &[(usize, &str)]| {
        let mut set = vec![(38, id), (35, name), (34, default)];
        set.extend_from_slice(more);
        sized_row(k, 1, code, qty, &set)
    };
    let kits = [
        sized_row(k, 1, "A1", "2", &[]),
        // A handle in one of two finishes: exactly one, the silver one picked.
        alt("H5", "1", "{G-HANDLE}", "Row's name", "1", &[]),
        alt("H6", "1", "{G-HANDLE}", "", "0", &[]),
        // A group the table doesn't list: any, named by the row; not added to the plain screws.
        alt("A1", "4", "{G-CORNER}", "Corner", "0", &[]),
        // Another group with the same name, and a picked row only on some heights.
        alt("H5", "1", "{G-STOP}", "", "1", &[(23, "1"), (27, "1200")]),
        // A row with a group id of 0 is outside any group, as it is with none.
        sized_row(k, 1, "A1", "1", &[(38, "0"), (34, "1")]),
    ]
    .join("\n");
    let z = zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70"])),
        t(
            "fit",
            "ACME;SCREWS;A1;;Screw 4x20;ACC. PEZZO;1;100;GR;0.5000;;;;0;1;\n\
             ACME;HANDLES;H5;;Handle silver;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;\n\
             ACME;HANDLES;H6;;Handle bronze;ACC. PEZZO;1;1;GR;7.0000;;;;0;1;",
        ),
        t("kit", &kits),
        // The groups table may come after the kits; a row of an unknown count is bad.
        t("KGO", "Handle;0;{G-HANDLE}\nHandle;1;{G-STOP}\nOdd;7;{G-ODD}\n;2;"),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let items = &cat.kits.iter().find(|x| x.code == k).unwrap().items;
    let choice = |group: &str, pick: Pick, default: bool| Some(KitChoice { group: group.into(), pick, default, option: String::new() });
    let got: Vec<(&str, f64, Option<KitChoice>)> = items.iter().map(|i| (i.accessory.as_str(), i.qty, i.choice.clone())).collect();
    assert_eq!(
        got,
        [
            ("A1", 3.0, None),
            ("H5", 1.0, choice("Handle", Pick::One, true)),
            ("H6", 1.0, choice("Handle", Pick::One, false)),
            ("A1", 4.0, choice("Corner", Pick::Any, false)),
            ("H5", 1.0, choice("Handle 2", Pick::UpToOne, true)),
        ]
    );
    assert_eq!(items[4].when.len(), 1);
    let r = &import.report;
    assert_eq!((r.tables.kit_groups, r.tables.kit_choice_items, r.tables.kit_choice_picked), (3, 4, 2));
    assert!(r.skipped.iter().any(|s| s.starts_with("kit choice groups: 2 rows")), "{:?}", r.skipped);
    assert!(r.notes.iter().any(|n| n.contains("3 groups in the kits with 4 alternatives")), "{:?}", r.notes);
    cat.validate().unwrap();
    // A window takes the plain screws and the picked handle and stop.
    let at = framecraft_catalog::KitSizes { width: 1000.0, height: 1000.0, sash: 1000.0, ..framecraft_catalog::KitSizes::default() };
    let kit = cat.kit(k).unwrap();
    assert_eq!(kit.amounts(at, &framecraft_catalog::Chosen::new()), [3.0, 1.0, 0.0, 0.0, 1.0]);
}

#[test]
fn kits_take_their_plain_piece_rows_and_attach_by_name() {
    use framecraft_catalog::{Applies, Qty};
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let kits = [
        // Two rows of the same screw add up; a gasket by the metre, a row with a formula and
        // one with a size condition are left out, as is a code the catalog doesn't have.
        kit_row("S70 1ANTA FIN", 1, "A1", "2", "", None),
        kit_row("S70 1ANTA FIN", 1, "A1", "1", "", None),
        kit_row("S70 1ANTA FIN", 1, "H5", "1", "", None),
        kit_row("S70 1ANTA FIN", 4, "G7", "1", "", None),
        kit_row("S70 1ANTA FIN", 1, "A1", "1", "2H+L", None),
        kit_row("S70 1ANTA FIN", 1, "H5", "1", "", Some((26, "800"))),
        kit_row("S70 1ANTA FIN", 1, "NOPE", "1", "", None),
        // Gaskets by a width-and-height formula add up; other formulas are left out, and a
        // formula row naming a piece accessory is dropped.
        gasket_row("S70 1ANTA FIN", "G7", "2", "2*l + 3*H"),
        gasket_row("S70 1ANTA FIN", "G7", "1", "H"),
        gasket_row("S70 1ANTA FIN", "G7", "1", "SX"),
        gasket_row("S70 1ANTA FIN", "G7", "1", "50"),
        gasket_row("S70 1ANTA FIN", "A1", "1", "L"),
        // A longer name for the same window loses to the shorter one.
        kit_row("S70 1ANTA FIN EXTRA", 1, "H5", "3", "", None),
        kit_row("S70 1AR", 1, "H5", "1", "", None),
        kit_row("S70 VASISTAS", 1, "A1", "4", "", None),
        // One-leaf doors: the inward door's kit wins over a shorter outward one's, and a
        // double-action door's is not taken.
        kit_row("S70 1A PORTA EST", 1, "H5", "3", "", None),
        kit_row("S70 PORTA 1ANTA INTERNA", 1, "H5", "3", "", None),
        kit_row("S70 1ANTA PORTA VENTOLA", 1, "H5", "2", "", None),
        // A two-sash window, another series and a gasket-only kit: no rule.
        kit_row("S70 2ANTE", 1, "H5", "2", "", None),
        kit_row("S700 1ANTA", 1, "H5", "1", "", None),
        kit_row("S70 TEL01", 4, "G7", "1", "", None),
        gasket_row("S70 TEL02", "G7", "1", "2*L+2*H"),
        // Gaskets by a measure code: the perimeter once and the height twice (an old formula
        // under a code is ignored); an unknown code is left out.
        measured_row("S70 2ANTE FIN", "G7", "1", "3", "2L+H"),
        measured_row("S70 2ANTE FIN", "G7", "2", "1", ""),
        measured_row("S70 2ANTE FIN", "G7", "1", "2", ""),
        measured_row("S70 2ANTE FIN", "G7", "1", "4", "SX"),
        measured_row("S70 2ANTE FIN", "G7", "1", "101", ""),
        // Sliding windows are not casements, however short their name.
        kit_row("S70 SLIDE 1A", 1, "H5", "1", "", None),
        kit_row("S70 ALZ 1ANTA +2FISSE", 1, "H5", "1", "", None),
        "ACME;;No name;;;1;ACME;S70;A1;Screw;1".to_string(),
    ]
    .join("\n");
    let z = zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70"])),
        t(
            "fit",
            "ACME;SCREWS;A1;;Screw 4x20;ACC. PEZZO;1;100;GR;0.5000;;;;0;1;\n\
             ACME;HINGES;H5;;Hinge;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;\n\
             ACME;GASKETS;G7;;Gasket 7 mm;GUARNIZIONE;4;1;GR;1.2000;;;;0;1;",
        ),
        t("kit", &kits),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let kit = |code: &str| cat.kits.iter().find(|k| k.code == code);
    let items: Vec<(&str, f64, f64, f64)> =
        kit("S70 1ANTA FIN").unwrap().items.iter().map(|i| (i.accessory.as_str(), i.qty, i.width, i.height)).collect();
    assert_eq!(items, [("A1", 3.0, 0.0, 0.0), ("G7", 1.0, 4.0, 7.0), ("H5", 1.0, 0.0, 0.0)]);
    assert!(kit("S70 TEL01").is_none(), "a gasket without a formula is left out");
    let tel = &kit("S70 TEL02").unwrap().items;
    assert_eq!((tel.len(), tel[0].width, tel[0].height), (1, 2.0, 2.0));
    let two = &kit("S70 2ANTE FIN").unwrap().items;
    assert_eq!((two.len(), two[0].qty, two[0].width, two[0].height), (1, 1.0, 4.0, 6.0));
    let rules: Vec<(Applies, &str)> = cat.series("S70").unwrap().kits.iter().map(|r| (r.applies, r.accessory.as_str())).collect();
    assert_eq!(
        rules,
        [
            (Applies::Door, "S70 PORTA 1ANTA INTERNA"),
            (Applies::Casement, "S70 1ANTA FIN"),
            (Applies::TiltTurn, "S70 1AR"),
            (Applies::Hung, "S70 VASISTAS"),
        ]
    );
    assert!(cat.series("S70").unwrap().kits.iter().all(|r| r.qty == Qty::Each { n: 1.0 }));
    let r = &import.report;
    assert_eq!((r.tables.kits, r.tables.kit_rows_left_out, r.tables.kit_series), (13, 7, 1));
    assert!(r.skipped.iter().any(|s| s.starts_with("kits: 1 row")), "{:?}", r.skipped);
    assert!(r.notes.iter().any(|n| n.contains("13 kits") && n.contains("in 1 series")), "{:?}", r.notes);
    cat.validate().unwrap();
}

#[test]
fn kit_rules_skip_sliding_error_and_other_series_kits() {
    use framecraft_catalog::Applies;
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let desc = |text: &'static str| Some((2, text));
    let kits = [
        // Sliding windows' kits, by their description only, a handle's kit and one described as a
        // tilt-turn's lose to a longer casement kit.
        kit_row("S70 1A", 1, "H5", "1", "", desc("1 anta scorrevole su 1 binario")),
        kit_row("S70 1A 1B", 1, "H5", "1", "", desc("Accessori base per telaio 1 anta 1 binario")),
        // ... or by a count of tracks in the name alone (a drainage cover for one sash on one
        // track), and a track's (S70_X's, below).
        kit_row("S70 C 1A 1B", 1, "H5", "1", "", desc("Copertura drenaggio in alluminio")),
        kit_row("S70_X BINARIO 1A", 1, "H5", "1", "", desc("Profilo in acciaio")),
        kit_row("S70 MARTELLINA 1A", 1, "H5", "1", "", desc("Martellina interna")),
        // The transmission rods' kit alone, which as long a name and first by its letters would
        // take the casement's place.
        kit_row("S70 1A - ASTE", 1, "H5", "1", "", desc("Aste di trasmissione persiana 1 Anta")),
        kit_row("S70 A-R 1 A", 1, "H5", "1", "", desc("Kit base per 1 anta ribalta")),
        kit_row("S70 1ANTA FIN", 1, "H5", "1", "", desc("1 anta a battente")),
        kit_row("S70 1ANTA PORTA", 1, "H5", "1", "", desc("Porta alzante")),
        // A door's kit named like a casement's is the door's; a French window's (`Porta finestra`) isn't.
        kit_row("S70 1ANTA BATTENTE", 1, "H5", "1", "", desc("1 anta porta interna a battente")),
        kit_row("S70 1A PF", 1, "H5", "1", "", desc("Porta finestra 1 anta")),
        // A kit for a sash's sizing errors is no hopper's hardware.
        kit_row("S70 VASISTAS ERRORI", 1, "H5", "1", "", desc("Kit per gestione errori dimensionamento anta")),
        kit_row("S70 VASISTAS MARTELLINA", 1, "H5", "1", "", None),
        // Named after series S70_X, so not series S70's; an outward door's kit named like a
        // casement's is S70_X's door.
        kit_row("S70_X 1AR", 1, "H5", "1", "", None),
        kit_row("S70_X P 1AE", 1, "H5", "1", "", desc("Porta 1 anta apertura esterna")),
    ]
    .join("\n");
    let z = zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70"])),
        dxf("S70_X", "S70_X", "F200", section(70.0, 60.0, &["DESC:Telaio 70 X"])),
        t("fit", "ACME;HINGES;H5;;Hinge;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;"),
        t("kit", &kits),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let rules =
        |series: &str| -> Vec<(Applies, String)> { cat.series(series).unwrap().kits.iter().map(|r| (r.applies, r.accessory.clone())).collect() };
    let rule = |a: Applies, k: &str| (a, k.to_string());
    assert_eq!(
        rules("S70"),
        [rule(Applies::Door, "S70 1ANTA BATTENTE"), rule(Applies::Casement, "S70 1ANTA FIN"), rule(Applies::Hung, "S70 VASISTAS MARTELLINA")]
    );
    assert_eq!(rules("S70_X"), [rule(Applies::TiltTurn, "S70_X 1AR"), rule(Applies::Door, "S70_X P 1AE")]);
    cat.validate().unwrap();
}

#[test]
fn kits_named_by_the_name_an_eight_character_code_was_cut_from_are_the_series() {
    use framecraft_catalog::{Applies, OptionalKits, Pick};
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let desc = |text: &'static str| Some((2, text));
    let kits = [
        // AL_CONCE's kits keep the whole name, `-` for `_`: a side-hung sash (`1AB`), a tilt-turn,
        // a concealed-hinge alternative of the side-hung one, a two-sash kit and a lock.
        kit_row("AL-CONCEPT 1AB", 1, "H5", "1", "", desc("1 anta battente")),
        kit_row("AL-CONCEPT 1AB SCOMPARSA", 1, "H5", "1", "", desc("1 anta battente cerniere a scomparsa")),
        kit_row("AL-CONCEPT 1AR", 1, "H5", "1", "", desc("Concept 1 anta ribalta")),
        kit_row("AL-CONCEPT 2AB", 1, "H5", "1", "", desc("2 ante battente")),
        kit_row("AL-CONCEPT SERRATURA", 1, "H5", "1", "", None),
        // PNT75TTH's: a kit named by the code itself comes before a shorter one by the whole name.
        kit_row("PNT75TTHI 1ANTA FIN", 1, "H5", "1", "", desc("1 anta battente")),
        kit_row("PNT75TTHI 1AR", 1, "H5", "1", "", desc("1 anta ribalta")),
        kit_row("PNT75TTH 1AR TOPLINE", 1, "H5", "1", "", desc("1 anta ribalta")),
        kit_row("PNT75TTHI 1ANTA PORTA EST", 1, "H5", "1", "", desc("1 anta porta apertura esterna")),
        // A shorter code is a whole name: PNT50PI is another series than PNT50P.
        kit_row("PNT50PI 1ANTA", 1, "H5", "1", "", desc("1 anta porta interna")),
        // A name another series' code fits is that series': WS75THICK's, not WS75THIC's cut short
        // (as `AL-CONCEPT …` is not series AL's).
        kit_row("WS75THICK 1ANTA FIN", 1, "H5", "1", "", None),
    ]
    .join("\n");
    let z = zip_of(&[
        dxf("AL", "AL", "F050", section(45.0, 50.0, &["DESC:Telaio"])),
        dxf("AL_CONCE", "AL_CONCE", "F100", section(70.0, 60.0, &["DESC:Telaio Concept"])),
        dxf("PNT75TTH", "PNT75TTH", "F200", section(75.0, 60.0, &["DESC:Telaio 75"])),
        dxf("PNT50P", "PNT50P", "F300", section(50.0, 60.0, &["DESC:Telaio porta 50"])),
        dxf("WS75THIC", "WS75THIC", "F400", section(75.0, 60.0, &["DESC:Telaio WS"])),
        dxf("WS75THICK", "WS75THICK", "F500", section(75.0, 60.0, &["DESC:Telaio WS"])),
        t("fit", "ACME;HINGES;H5;;Hinge;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;"),
        t("kit", &kits),
        t("kgo", "Ferramenta;0;g1\nChiusure;1;g2"),
        t("KNF", "ACME;AL-CONCEPT 1AB;g1\nACME;AL-CONCEPT 1AB SCOMPARSA;g1\nACME;AL-CONCEPT 2AB;g1\nACME;AL-CONCEPT SERRATURA;g2"),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let rules =
        |series: &str| -> Vec<(Applies, String)> { cat.series(series).unwrap().kits.iter().map(|r| (r.applies, r.accessory.clone())).collect() };
    let rule = |a: Applies, k: &str| (a, k.to_string());
    assert_eq!(rules("AL_CONCE"), [rule(Applies::Casement, "AL-CONCEPT 1AB"), rule(Applies::TiltTurn, "AL-CONCEPT 1AR")]);
    let concept = cat.series("AL_CONCE").unwrap();
    assert_eq!(concept.kits[0].alternatives.as_ref().map(|a| a.kits.clone()), Some(vec!["AL-CONCEPT 1AB SCOMPARSA".to_string()]));
    assert_eq!(concept.optional_kits, [OptionalKits { group: "Chiusure".into(), pick: Pick::UpToOne, kits: vec!["AL-CONCEPT SERRATURA".into()] }]);
    assert_eq!(
        rules("PNT75TTH"),
        [
            rule(Applies::TiltTurn, "PNT75TTH 1AR TOPLINE"),
            rule(Applies::Casement, "PNT75TTHI 1ANTA FIN"),
            rule(Applies::Door, "PNT75TTHI 1ANTA PORTA EST")
        ]
    );
    assert_eq!(rules("AL"), []);
    assert_eq!(rules("PNT50P"), []);
    assert_eq!(rules("WS75THIC"), []);
    assert_eq!(rules("WS75THICK"), [rule(Applies::Casement, "WS75THICK 1ANTA FIN")]);
    cat.validate().unwrap();
}

#[test]
fn kits_linked_to_a_series_attach_when_none_is_named_for_it() {
    use framecraft_catalog::Applies;
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let kits = [
        // Named after a hardware line, not a series.
        kit_row("PLANET 1ANTA FIN", 1, "H5", "1", "", None),
        kit_row("PLANET TOPLINE 1ANTA FIN", 1, "H5", "1", "", None),
        kit_row("PLANET 1AR", 1, "H5", "1", "", None),
        kit_row("PLANET CREMONESE 1A", 1, "H5", "1", "", None),
        kit_row("PLANET 1A SC PAR", 1, "H5", "1", "", Some((2, "1 anta scorrevole parallela"))),
        kit_row("PLANET VASISTAS", 1, "H5", "1", "", Some((2, "1 anta finestra a vasistas"))),
        kit_row("VASISTAS", 1, "H5", "1", "", Some((2, ""))),
        kit_row("SERRATURA 1 ANTA", 1, "H5", "1", "", None),
        kit_row("PORTA/FINESTRA 1 A", 1, "H5", "1", "", None),
        kit_row("S70 1ANTA FIN", 1, "H5", "1", "", None),
    ]
    .join("\n");
    // AL_62 takes the shorter of two linked casement kits, the linked tilt-turn kit and the
    // described hopper kit, not the handle's, the lock's, the French window's or the sliding
    // window's; AL_45, linked to a lock's and a French window's kit only, takes none. S70 keeps
    // the kit named after it over a linked one.
    let links = "ACME;PLANET 1ANTA FIN;g1;AL_62\nACME;PLANET TOPLINE 1ANTA FIN;g2;al_62\nACME;PLANET 1AR;g3;AL_62\n\
                 ACME;PLANET CREMONESE 1A;g4;AL_62\nACME;PLANET 1A SC PAR;g5;AL_62\nACME;PLANET 1ANTA FIN;g1;S70\n\
                 ACME;PLANET 1AR;g3;S70\nACME;VASISTAS;g8;AL_62\nACME;PLANET VASISTAS;g9;AL_62\n\
                 ACME;SERRATURA 1 ANTA;g10;AL_62\nACME;PORTA/FINESTRA 1 A;g11;AL_62\nACME;SERRATURA 1 ANTA;g10;AL_45\n\
                 ACME;PORTA/FINESTRA 1 A;g11;AL_45\nACME;;g6;AL_62\nACME;PLANET 1AR;g7;";
    let z = zip_of(&[
        dxf("AL_62", "AL_62", "F100", section(70.0, 60.0, &["DESC:Telaio 62"])),
        dxf("AL_45", "AL_45", "F300", section(45.0, 50.0, &["DESC:Telaio 45"])),
        dxf("S70", "S70", "F200", section(70.0, 60.0, &["DESC:Telaio 70"])),
        t("fit", "ACME;HINGES;H5;;Hinge;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;"),
        t("kit", &kits),
        t("KPS", links),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let rules =
        |series: &str| -> Vec<(Applies, String)> { cat.series(series).unwrap().kits.iter().map(|r| (r.applies, r.accessory.clone())).collect() };
    let rule = |a: Applies, k: &str| (a, k.to_string());
    assert_eq!(
        rules("AL_62"),
        [rule(Applies::Casement, "PLANET 1ANTA FIN"), rule(Applies::TiltTurn, "PLANET 1AR"), rule(Applies::Hung, "PLANET VASISTAS")]
    );
    assert_eq!(rules("S70"), [rule(Applies::Casement, "S70 1ANTA FIN"), rule(Applies::TiltTurn, "PLANET 1AR")]);
    assert_eq!(rules("AL_45"), []);
    let r = &import.report;
    assert_eq!((r.tables.kit_series, r.tables.kit_series_linked), (2, 2));
    assert!(r.skipped.iter().any(|s| s.contains("kit series links: 2 rows")), "{:?}", r.skipped);
    cat.validate().unwrap();
}

#[test]
fn kit_groups_give_a_series_kit_rule_its_alternatives() {
    use framecraft_catalog::{Applies, KitAlternatives};
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let kit = |name: &str| kit_row(name, 1, "H5", "1", "", None);
    let kits = [
        kit("S70 1ANTA FIN"),
        kit("S70 1ANTA SCOMPARSA"),
        kit("S70 2ANTE FIN"),
        kit("S70 1AR"),
        kit("S70 1AR SCOMPARSA"),
        kit_row("S70 1A SC", 1, "H5", "1", "", Some((2, "1 anta scorrevole"))),
        kit("S70_X 1ANTA FIN"),
        kit("PLANET 1ANTA FIN"),
        kit("S70 VASISTAS"),
        kit("S70 VASISTAS MAN"),
        kit("S70 SERRATURA A"),
        kit("S70 SERRATURA B"),
    ]
    .join("\n");
    // g1 picks exactly one: every one-sash kit of both series, a two-sash one, a sliding one, a
    // hardware line's and one the archive has no rows for; a kit listed twice stays in its first
    // group. g2 takes any (add-ons: S70's optional kits, but for its rule's kit), and no rule's
    // kit is in g3.
    let knf = "ACME;S70 1ANTA FIN;g1;0;0;0\nACME;S70 1ANTA SCOMPARSA;g1;0;0;0\nACME;S70 2ANTE FIN;g1;0;0;0\nACME;S70 1AR;g1;0;0;0\n\
               ACME;S70 1A SC;g1;0;0;0\nACME;S70_X 1ANTA FIN;g1;0;0;0\nACME;s70 1ar scomparsa;g1;0;0;0\nACME;NOT IMPORTED;g1;0;0;0\n\
               ACME;PLANET 1ANTA FIN;g1;0;0;0\nACME;S70 1ANTA FIN;g3;0;0;0\nACME;S70 VASISTAS;g2;0;0;0\nACME;S70 VASISTAS MAN;g2;0;0;0\n\
               ACME;S70 SERRATURA A;g3;0;0;0\nACME;S70 SERRATURA B;g3;0;0;0\nACME;S70 1ANTA FIN;;0;0;0\nACME;;g1;0;0;0";
    let z = zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70"])),
        dxf("S70_X", "S70_X", "F200", section(70.0, 60.0, &["DESC:Telaio 70 X"])),
        t("fit", "ACME;HINGES;H5;;Hinge;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;"),
        t("kit", &kits),
        t("kgo", "Ferramenta;0;g1\nAccessori;2;g2\nSerrature;0;g3"),
        t("KNF", knf),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let rules = |series: &str| -> Vec<(Applies, String, Option<KitAlternatives>)> {
        cat.series(series).unwrap().kits.iter().map(|r| (r.applies, r.accessory.clone(), r.alternatives.clone())).collect()
    };
    let of = |kits: &[&str]| Some(KitAlternatives { group: "Ferramenta".into(), kits: kits.iter().map(|k| k.to_string()).collect() });
    assert_eq!(
        rules("S70"),
        [
            (Applies::Casement, "S70 1ANTA FIN".into(), of(&["S70 1ANTA SCOMPARSA", "PLANET 1ANTA FIN"])),
            (Applies::TiltTurn, "S70 1AR".into(), of(&["S70 1AR SCOMPARSA"])),
            (Applies::Hung, "S70 VASISTAS".into(), None),
        ]
    );
    assert_eq!(rules("S70_X"), [(Applies::Casement, "S70_X 1ANTA FIN".into(), of(&["PLANET 1ANTA FIN"]))]);
    let optional = |series: &str| cat.series(series).unwrap().optional_kits.iter().map(|g| (g.group.clone(), g.kits.clone())).collect::<Vec<_>>();
    assert_eq!(optional("S70"), [("Accessori".to_string(), vec!["S70 VASISTAS MAN".to_string()])]);
    assert_eq!(optional("S70_X"), []);
    let r = &import.report;
    assert_eq!((r.tables.kit_group_rules, r.tables.kit_alternatives, r.tables.kit_groups_left_out), (3, 4, 1));
    assert!(r.skipped.iter().any(|s| s.starts_with("kit groups: 1 row")), "{:?}", r.skipped);
    assert!(r.notes.iter().any(|n| n.contains("3 kit rules given 4 alternatives") && n.contains("1 groups left out")), "{:?}", r.notes);
    cat.validate().unwrap();
}

#[test]
fn kit_groups_of_one_or_none_or_any_are_a_series_optional_kits() {
    use framecraft_catalog::{OptionalKits, Pick};
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let names = [
        "S70 1ANTA FIN",
        "S70 1ANTA SCOMPARSA",
        "S70 RC2",
        "S70 RC3",
        "S70_X RC2",
        "GUARN 3LATI",
        "GUARN 4LATI",
        "NOT LINKED",
        "S70 MANIGLIA A",
        "S70 MANIGLIA B",
        "S70 ZANZARIERA",
        "S70 GOCCIOLATOIO",
        "S70 UNLISTED",
    ];
    let kits = names.iter().map(|n| kit_row(n, 1, "H5", "1", "", None)).collect::<Vec<_>>().join("\n");
    // g1 picks exactly one (the casement rule's alternatives); g2 and g3 one or none, g4 to g6
    // any, one of them nameless and one named as g2; g7 is not in the groups table. The
    // anti-burglary sets are named after their series (S70_X's is not S70's), the gaskets are
    // shared and linked by the kit–series table, and an archive's kit it has no rows for, a
    // repeat and a kit neither named after a series nor linked are left out.
    let knf = "ACME;S70 1ANTA FIN;g1\nACME;S70 1ANTA SCOMPARSA;g1\nACME;S70 RC2;g2\nACME;S70 RC3;g2\nACME;S70_X RC2;g2\n\
               ACME;NOT IMPORTED;g2\nACME;S70 1ANTA FIN;g2\nACME;GUARN 3LATI;g3\nACME;GUARN 4LATI;g3\nACME;NOT LINKED;g3\n\
               ACME;S70 MANIGLIA A;g4\nACME;S70 MANIGLIA B;g4\nACME;s70 maniglia a;g4\nACME;S70 ZANZARIERA;g5\n\
               ACME;S70 GOCCIOLATOIO;g6\nACME;S70 UNLISTED;g7";
    let links = "ACME;GUARN 3LATI;l1;S70\nACME;GUARN 4LATI;l2;s70\nACME;GUARN 3LATI;l1;AL_62";
    let z = zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70"])),
        dxf("S70_X", "S70_X", "F200", section(70.0, 60.0, &["DESC:Telaio 70 X"])),
        dxf("AL_62", "AL_62", "F300", section(70.0, 60.0, &["DESC:Telaio 62"])),
        dxf("AL_45", "AL_45", "F400", section(45.0, 50.0, &["DESC:Telaio 45"])),
        t("fit", "ACME;HINGES;H5;;Hinge;ACC. PEZZO;1;1;GR;6.0000;;;;0;1;"),
        t("kit", &kits),
        t("kgo", "Ferramenta;0;g1\nAntieffrazione;1;g2\nGuarnizioni;1;g3\nManiglie;2;g4\n;2;g5\nAntieffrazione;2;g6"),
        t("KNF", knf),
        t("KPS", links),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let group = |name: &str, pick: Pick, kits: &[&str]| OptionalKits { group: name.into(), pick, kits: kits.iter().map(|k| k.to_string()).collect() };
    assert_eq!(
        cat.series("S70").unwrap().optional_kits,
        [
            group("Antieffrazione", Pick::UpToOne, &["S70 RC2", "S70 RC3"]),
            group("Guarnizioni", Pick::UpToOne, &["GUARN 3LATI", "GUARN 4LATI"]),
            group("Maniglie", Pick::Any, &["S70 MANIGLIA A", "S70 MANIGLIA B"]),
            group("Kit", Pick::Any, &["S70 ZANZARIERA"]),
            group("Antieffrazione 2", Pick::Any, &["S70 GOCCIOLATOIO"]),
        ]
    );
    assert_eq!(cat.series("S70").unwrap().kits[0].accessory, "S70 1ANTA FIN");
    assert_eq!(cat.series("S70_X").unwrap().optional_kits, [group("Antieffrazione", Pick::UpToOne, &["S70_X RC2"])]);
    assert_eq!(cat.series("AL_62").unwrap().optional_kits, [group("Guarnizioni", Pick::UpToOne, &["GUARN 3LATI"])]);
    assert_eq!(cat.series("AL_45").unwrap().optional_kits, []);
    let r = &import.report.tables;
    assert_eq!((r.optional_series, r.optional_groups, r.optional_kits, r.kit_groups_left_out), (3, 7, 10, 1));
    assert!(
        import.report.notes.iter().any(|n| n.contains("3 series given 7 groups of optional kits") && n.contains("(10 kits between them")),
        "{:?}",
        import.report.notes
    );
    cat.validate().unwrap();
}

#[test]
fn without_use_tables_nothing_is_picked() {
    let import = import("acme.fpz", &archive_with_tables()).unwrap();
    let s = import.catalog.series("S70").unwrap();
    assert!(s.defaults.frame.is_empty() && s.beads.is_empty());
    assert!(import.catalog.colours.iter().all(|c| c.code != "GR"));
}

#[test]
fn finishes_and_colour_groups_are_priced_per_kg_over_the_mill_finish() {
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let z = zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70", "DENS:1.0"])),
        dxf("S70", "S70", "F200", section(70.0, 60.0, &["DESC:Telaio 90", "DENS:2.0"])),
        dxf("S70", "S70", "F300", section(70.0, 60.0, &["DESC:Telaio 50", "DENS:1.0"])),
        // Group A costs 2 a kg more than mill on both profiles; F300's mill row is spelled out.
        // A colour code, a finish of its own and a finish cheaper than mill.
        t(
            "pro",
            "S70;F100;10.00;GR;;0;;0\nS70;F100;12.00;ACME GROUP A;;0;;0\nS70;F200;20.00;GR;;0;;0\nS70;F200;24.00;ACME GROUP A;;0;;0\n\
             S70;F300;7.00;MILL FINISH;;0;;0\nS70;F300;9.00;ACME GROUP A;;0;;0\n\
             S70;F100;11.00;RAL9010;;0;;0\nS70;F100;15.00;WOOD OAK;;0;;0\nS70;F100;9.00;CHEAP;;0;;0",
        ),
        t("clr", "RAL9010;White;1;0;0;0\nRAL9016;Traffic white;1;0;0;0"),
        // RAL9016 is in groups A and C (C has no prices); RAL7016 is not in the colour list; a
        // thermal class row is not a colour group; one group row lacks its colour.
        t(
            "cls",
            ";;RAL9016;5;ACME GROUP C;gid-c\n;;RAL9016;5;ACME GROUP A;gid-a\n;;RAL7016;5;ACME GROUP B;gid-b\n;;RAL9010;5;ACME GROUP B;gid-b\n\
             ;S70;F100;2;THERMAL BREAK;gid-t\n;;;5;ACME GROUP A;gid-a",
        ),
        // Group B priced only per group: 3 a kg over mill. A row without a code.
        t("CCP", "S70;F100;13,00;gid-b;;0;;0\nS70;;1;gid-b;;0;;0"),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let treatments: Vec<(&str, f64)> = cat.treatments.iter().map(|t| (t.code.as_str(), t.price_kg)).collect();
    assert_eq!(treatments, [("ACME GROUP A", 2.0), ("ACME GROUP B", 3.0)]);
    assert_eq!(cat.series("S70").unwrap().profile("F300").unwrap().price_m, 7.0, "MILL FINISH is the mill price");
    let colour = |code: &str| cat.colour(code).unwrap();
    assert_eq!((colour("RAL9016").treatment.as_str(), colour("RAL9016").name.as_str()), ("ACME GROUP A", "Traffic white"));
    assert_eq!(colour("RAL7016").treatment, "ACME GROUP B");
    assert_eq!((colour("RAL9010").price_kg, colour("RAL9010").treatment.as_str()), (1.0, ""), "its own price, not its group's");
    assert_eq!(colour("WOOD OAK").price_kg, 5.0);
    assert!(cat.colour("CHEAP").is_err() && cat.colour("ACME GROUP A").is_err());
    assert_eq!(cat.colour_price_kg("RAL9016").unwrap(), 2.0);
    let r = &import.report.tables;
    assert_eq!((r.priced_finishes, r.unpriced_finishes, r.treatments, r.grouped_colours), (4, 1, 2, 2));
    let skipped = &import.report.skipped;
    assert!(skipped.iter().any(|s| s.starts_with("colour groups: 1 row")), "{skipped:?}");
    assert!(skipped.iter().any(|s| s.starts_with("colour-group prices: 1 row")), "{skipped:?}");
    assert!(import.report.notes.iter().any(|n| n.contains("4 finishes priced per kg")), "{:?}", import.report.notes);
    cat.validate().unwrap();
}

#[test]
fn each_profile_keeps_its_own_price_in_each_finish() {
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    let z = zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70", "DENS:1.0"])),
        dxf("S70", "S70", "F200", section(70.0, 60.0, &["DESC:Telaio 90", "DENS:2.0"])),
        dxf("S70", "S70", "F300", section(70.0, 60.0, &["DESC:Telaio 50", "DENS:1.0"])),
        dxf("S70", "S70", "F400", section(70.0, 60.0, &["DESC:Telaio 40", "DENS:1.0"])),
        dxf("S70", "S70", "F500", section(70.0, 60.0, &["DESC:Telaio 30"])),
        // F200 lists white below its mill price; F300 is priced in group A per group only; F400 per
        // kg in white. WOOD OAK becomes a colour of its own; UNWEIGHED, listed only on F500, which
        // has no weight, can't be priced per kg, so it becomes no colour.
        t(
            "pro",
            "S70;F100;10.00;GR;;0;;0\nS70;F100;12.00;ACME GROUP A;;0;;0\nS70;F100;13.00;RAL9010;;0;;0\n\
             S70;F200;20.00;GR;;0;;0\nS70;F200;26.00;ACME GROUP A;;0;;0\nS70;F200;18.00;RAL9010;;0;;0\n\
             S70;F300;7.00;GR;;0;;0\nS70;F400;5.00;GR;;0;;0\nS70;F400;0;RAL9010;;6.50;;0\nS70;F100;30.00;WOOD OAK;;0;;0\n\
             S70;F500;8.00;GR;;0;;0\nS70;F500;9.00;UNWEIGHED;;0;;0",
        ),
        t("clr", "RAL9010;White;1;0;0;0\nRAL9016;Traffic white;1;0;0;0"),
        t("cls", ";;RAL9016;5;ACME GROUP A;gid-a"),
        t("CCP", "S70;F300;9,00;gid-a;;0;;0"),
    ]);
    let import = import("acme.fpz", &z).unwrap();
    let cat = &import.catalog;
    let listed = |code: &str| -> Vec<(String, f64)> {
        let p = cat.series("S70").unwrap().profile(code).unwrap();
        p.finish_prices.iter().map(|f| (f.finish.clone(), f.price_m)).collect()
    };
    let own = |v: &[(&str, f64)]| v.iter().map(|&(f, p)| (f.to_string(), p)).collect::<Vec<_>>();
    // Group A is a surface treatment, so its prices are under the treatment's code.
    assert_eq!(cat.colour("RAL9016").unwrap().treatment, "ACME GROUP A");
    assert_eq!(listed("F100"), own(&[("ACME GROUP A", 12.0), ("RAL9010", 13.0), ("WOOD OAK", 30.0)]));
    assert_eq!(listed("F200"), own(&[("ACME GROUP A", 26.0)]), "below the mill price: the rate prices it");
    assert_eq!(listed("F300"), own(&[("ACME GROUP A", 9.0)]), "a colour group's price per metre (.CCP)");
    assert_eq!(listed("F400"), own(&[("RAL9010", 6.5)]), "a price per kg in a finish, by the weight");
    assert!(cat.colour("UNWEIGHED").is_err());
    assert!(listed("F500").is_empty(), "a finish the catalog has no colour or treatment for");
    assert_eq!(import.report.tables.finish_prices, 6);
    assert!(import.report.notes.iter().any(|n| n.contains("6 prices of a profile in a finish kept")), "{:?}", import.report.notes);
    cat.validate().unwrap();
    // The catalog keeps them through its own file.
    let again = framecraft_catalog::Catalog::from_toml(&cat.to_toml().unwrap()).unwrap();
    assert_eq!(
        again.series("S70").unwrap().profile("F100").unwrap().finish_prices,
        cat.series("S70").unwrap().profile("F100").unwrap().finish_prices
    );
}

/// One row of a hardware maker's selection table: 175 fields, the ones read set from `set`.
fn hardware_row(set: &[(usize, &str)]) -> String {
    let mut f = vec![String::new(); 175];
    for (i, v) in set {
        f[*i] = (*v).to_string();
    }
    f.join(";")
}

#[test]
fn a_selection_table_becomes_hardware_sets_with_a_kit_for_each_hand() {
    use framecraft_catalog::{Applies, KitDim, KitSizes, Pick};
    // A one-sash tilt-turn type, a one-sash casement one with no hands, a hopper, and a two-sash
    // type, which is left out.
    let tt = |more: &[(usize, &str)]| {
        let mut set = vec![(0, "1"), (2, "Finestra 1 anta DK"), (3, "F1-dk")];
        set.extend_from_slice(more);
        hardware_row(&set)
    };
    let rows = [
        tt(&[(158, "H-BASE"), (166, "1")]),
        tt(&[(18, "DX"), (158, "H-DX"), (166, "1")]),
        tt(&[(18, "SX"), (158, "H-SX"), (166, "1")]),
        tt(&[(12, "0"), (13, "1100"), (158, "H-CR1"), (166, "1")]),
        tt(&[(12, "1100,1"), (13, "2400"), (158, "H-CR2"), (166, "1")]),
        tt(&[(12, "0"), (13, "1100"), (14, "400"), (15, "400"), (158, "H-LCK"), (166, "2")]),
        tt(&[(19, "Scelta SC"), (20, "Scontro standard"), (158, "H-STD"), (166, "1")]),
        tt(&[(19, "Scelta SC"), (20, "Scontro sicurezza"), (158, "H-SEC"), (166, "2")]),
        tt(&[(11, "BIANCO"), (158, "H-CVW"), (166, "1")]),
        tt(&[(11, "MARRONE"), (158, "H-CVB"), (166, "1")]),
        // Not an accessory of the archive, and a quantity that doesn't parse.
        tt(&[(158, "H-NOPE"), (166, "1")]),
        tt(&[(158, "H-BASE"), (166, "many")]),
        hardware_row(&[(0, "1"), (2, "Finestra 1 anta"), (3, "F1-bat"), (158, "H-BASE"), (166, "1")]),
        hardware_row(&[(0, "1"), (2, "Vasistas"), (3, "was-mar"), (16, "900"), (17, "2000"), (158, "H-CR1"), (166, "1")]),
        hardware_row(&[(0, "2"), (2, "Finestra 2 ante DK"), (3, "F2-dk"), (158, "H-BASE"), (166, "1")]),
    ];
    let fit: String = ["H-BASE", "H-DX", "H-SX", "H-CR1", "H-CR2", "H-LCK", "H-STD", "H-SEC", "H-CVW", "H-CVB"]
        .iter()
        .map(|c| format!("ACME;HARDWARE;{c};;Fitting {c};ACC. PEZZO;1;1;GR;2.0000;;;;0;1;\r\n"))
        .collect();
    let bytes = zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70"])),
        ("Accessori/ACME/Acme.fit".into(), fit.into_bytes()),
        ("Accessori/ACME/Acme_tt.gu".into(), rows.join("\r\n").into_bytes()),
    ]);
    let import = import("acme.fpz", &bytes).unwrap();
    let cat = &import.catalog;
    cat.validate().unwrap();
    let sets: Vec<(&str, Applies, &str, &str)> =
        cat.hardware.iter().map(|h| (h.code.as_str(), h.applies, h.left.as_str(), h.right.as_str())).collect();
    assert_eq!(
        sets,
        [
            ("ACME_TT F1-bat", Applies::Casement, "ACME_TT F1-bat", "ACME_TT F1-bat"),
            ("ACME_TT F1-dk", Applies::TiltTurn, "ACME_TT F1-dk SX", "ACME_TT F1-dk DX"),
            ("ACME_TT was-mar", Applies::Hung, "ACME_TT was-mar", "ACME_TT was-mar"),
        ],
        "one set per one-sash type, a kit per hand where the rows tell them apart"
    );
    let set = cat.hardware_set("ACME_TT F1-dk").unwrap();
    assert_eq!((set.maker.as_str(), set.description.as_str()), ("GU", "Finestra 1 anta DK"));

    let left = cat.kit("ACME_TT F1-dk SX").unwrap();
    assert_eq!(left.description, "Finestra 1 anta DK SX");
    let codes: Vec<&str> = left.items.iter().map(|i| i.accessory.as_str()).collect();
    assert_eq!(codes, ["H-BASE", "H-SX", "H-CR1", "H-CR2", "H-LCK", "H-STD", "H-SEC", "H-CVW", "H-CVB"], "the left hand's rows and both hands'");
    assert!(cat.kit("ACME_TT F1-dk DX").unwrap().items.iter().any(|i| i.accessory == "H-DX"));

    // Sizes: the sash's height and the handle's, a decimal comma.
    let item = |code: &str| left.items.iter().find(|i| i.accessory == code).unwrap();
    let on = |sash_height: f64, handle: f64| KitSizes { width: 1000.0, height: 1500.0, sash: 870.0, sash_height, handle };
    assert_eq!((item("H-CR1").amount(on(1000.0, 0.0)), item("H-CR2").amount(on(1000.0, 0.0))), (1.0, 0.0));
    assert_eq!((item("H-CR1").amount(on(1100.1, 0.0)), item("H-CR2").amount(on(1100.1, 0.0))), (0.0, 1.0));
    assert_eq!(item("H-LCK").amount(on(1000.0, 400.0)), 2.0);
    assert_eq!(item("H-LCK").amount(on(1000.0, 500.0)), 0.0, "a handle height is a point");
    assert!(item("H-LCK").when.iter().any(|r| r.of == KitDim::HANDLE && (r.min, r.max) == (400.0, 400.0)));
    assert_eq!(left.handle_height(on(1000.0, 0.0)), Some(400.0), "the handle height its fittings are made for");
    assert_eq!(left.handle_height(on(1500.0, 0.0)), None);

    // The option is a group of one or none, its standard value picked; the colours one of exactly
    // one, the first picked.
    let choice = |code: &str| item(code).choice.clone().unwrap();
    let c = choice("H-STD");
    assert_eq!((c.group.as_str(), c.pick, c.default, c.option.as_str()), ("Scelta SC", Pick::UpToOne, true, "Scontro standard"));
    let c = choice("H-SEC");
    assert_eq!((c.pick, c.default, c.option.as_str()), (Pick::UpToOne, false, "Scontro sicurezza"));
    let c = choice("H-CVW");
    assert_eq!((c.group.as_str(), c.pick, c.default), ("Handle colour", Pick::One, true));
    assert!(!choice("H-CVB").default);
    assert!(item("H-BASE").choice.is_none());

    let hopper = cat.kit("ACME_TT was-mar").unwrap();
    assert!(hopper.items[0].when.iter().any(|r| r.of == KitDim::SASH && (r.min, r.max) == (900.0, 2000.0)));

    let t = &import.report.tables;
    assert_eq!((t.hardware_tables, t.hardware_sets, t.hardware_kits, t.hardware_items), (1, 3, 4, 20));
    assert_eq!((t.hardware_rows_left_out, t.hardware_multi_sash), (2, 1));
    assert!(import.report.notes.iter().any(|n| n.contains("1 tables gave 3 hardware sets")), "{:?}", import.report.notes);
}

#[test]
fn junk_in_a_selection_table_never_panics() {
    let rows = [
        hardware_row(&[(0, "1"), (3, "F1-dk"), (12, "2000"), (13, "100"), (158, "H1"), (166, "1")]),
        hardware_row(&[(0, "1"), (3, "F1-dk"), (12, "NaN"), (158, "H1"), (166, "1")]),
        hardware_row(&[(0, "1"), (3, "F1-dk"), (18, "XX"), (158, "H1"), (166, "1")]),
        hardware_row(&[(0, "1"), (3, "F1-dk"), (158, "H1"), (166, "-1")]),
        hardware_row(&[(0, "1"), (3, "F1-dk"), (158, "H1"), (166, "1e300")]),
        hardware_row(&[(0, "1"), (3, ""), (158, "H1"), (166, "1")]),
        hardware_row(&[(0, "1"), (3, "F1-dk"), (158, ""), (166, "1")]),
        "1;;F1-dk".to_string(),
        ";;;;".to_string(),
        "\u{0}\u{1}é;;".to_string(),
    ];
    let bytes = zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio 70"])),
        ("Accessori/ACME/Acme.fit".into(), b"ACME;HW;H1;;Hinge;ACC. PEZZO;1;1;GR;2.0000;;;;0;1;".to_vec()),
        ("Accessori/ACME/junk.roto".into(), rows.join("\n").into_bytes()),
        ("Accessori/ACME/empty.gu".into(), Vec::new()),
    ]);
    let import = import("acme.fpz", &bytes).unwrap();
    import.catalog.validate().unwrap();
    assert!(import.catalog.hardware.is_empty(), "{:?}", import.catalog.hardware);
    assert_eq!(import.report.tables.hardware_tables, 2);
    assert_eq!(import.report.tables.hardware_rows_left_out, 10);
}
