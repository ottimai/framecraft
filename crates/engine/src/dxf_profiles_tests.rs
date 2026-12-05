//! Profiles from a folder of DXF drawings (`catalog.importDxf`): invented codes and shapes, laid
//! out the way a profile system's drawing folder is.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::Session;

fn ex(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

/// A folder of its own for test `name`.
fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("framecraft-dxf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A `depth` × `face` section described as `desc`, with its start (and end) calculation line
/// that far up the face.
fn drawing(depth: f64, face: f64, desc: &str, start: f64, end: Option<f64>) -> String {
    let (x0, y0) = (100.0, 50.0);
    let (x1, y1) = (x0 + depth, y0 + face);
    let mut s = String::from("  0\r\nSECTION\r\n  2\r\nENTITIES\r\n");
    for (a, b) in [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))] {
        s.push_str(&format!("  0\r\nLINE\r\n  8\r\n0\r\n 10\r\n{}\r\n 20\r\n{}\r\n 11\r\n{}\r\n 21\r\n{}\r\n", a.0, a.1, b.0, b.1));
    }
    let mut attr = |tag: String, y: f64| s.push_str(&format!("  0\r\nATTDEF\r\n 10\r\n{x0}\r\n 20\r\n{}\r\n  1\r\n\r\n  2\r\n{tag}\r\n", y0 + y));
    attr(format!("DESC:{desc}"), 0.0);
    attr("DENS:1.25".into(), 0.0);
    attr("VC_START".into(), start);
    if let Some(e) = end {
        attr("VC_END".into(), e);
    }
    s.push_str("  0\r\nENDSEC\r\n  0\r\nEOF\r\n");
    s
}

/// A drawing folder named `TS_70` holding a frame, a sash, a mullion, a bead in a subfolder, an
/// additional drawing with its `.ADD` record and a file that is no drawing.
fn system(name: &str) -> PathBuf {
    let root = dir(name).join("TS_70");
    std::fs::create_dir_all(root.join("more")).unwrap();
    let put = |p: &Path, text: &str| std::fs::write(p, text).unwrap();
    put(&root.join("TS7001.DXF"), &drawing(70.0, 52.0, "Telaio Z", 45.0, Some(20.0)));
    put(&root.join("TS7002.dxf"), &drawing(78.0, 60.0, "Anta", 50.0, None));
    put(&root.join("TS7003.DXF"), &drawing(70.0, 84.0, "Montante", 70.0, Some(10.0)));
    put(&root.join("more").join("TS7004.DXF"), &drawing(20.0, 25.0, "Fermavetro", 25.0, None));
    put(&root.join("TS7002A.DXF"), &drawing(78.0, 90.0, "TS7002 - AZ1", 50.0, None));
    put(&root.join("TS7002A.ADD"), "additional");
    put(&root.join("readme.txt"), "not a drawing");
    root
}

fn path(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

#[test]
fn a_folder_of_drawings_becomes_a_series_a_window_calculates_with() {
    let root = system("folder");
    let mut s = Session::new();
    let catalogs = s.catalogs.len();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme"}));
    assert_eq!((r["catalog"].as_str(), r["new_catalog"].as_bool()), (Some("acme"), Some(true)));
    assert_eq!((r["series"].as_str(), r["new_series"].as_bool()), (Some("TS_70"), Some(true)), "named after the folder");
    let imported: Vec<(&str, &str, f64, f64)> = r["imported"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["code"].as_str().unwrap(), p["role"].as_str().unwrap(), p["face"].as_f64().unwrap(), p["wing"].as_f64().unwrap()))
        .collect();
    assert_eq!(
        imported,
        [("TS7001", "frame", 45.0, 20.0), ("TS7002", "sash", 50.0, 0.0), ("TS7003", "mullion", 60.0, 0.0), ("TS7004", "bead", 25.0, 0.0)],
        "faces from the calculation lines, the subfolder's drawing included"
    );
    let skipped = r["skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 1);
    assert!(skipped[0]["file"].as_str().unwrap().ends_with("TS7002A.DXF") && skipped[0]["why"].as_str().unwrap().contains(".ADD"));
    assert_eq!(s.catalogs.len(), catalogs + 1);

    // The defaults are what it has, glass and colours the demo's: a window calculates with it.
    let d = &r["defaults"];
    assert_eq!((d["frame"].as_str(), d["sash"].as_str(), d["mullion"].as_str()), (Some("TS7001"), Some("TS7002"), Some("TS7003")));
    let c = s.catalog("acme").unwrap();
    let demo = crate::demo_catalog();
    assert_eq!((c.glass.len(), c.colours.len()), (demo.glass.len(), demo.colours.len()));
    assert_eq!(c.series("TS_70").unwrap().profile("TS7001").unwrap().kg_m, 1.25);
    ex(&mut s, "catalog.use", json!({"id": "acme"}));
    ex(&mut s, "position.add", json!({"width": 1200, "height": 1400, "series": "TS_70"}));
    ex(&mut s, "style.split", json!({"direction": "vertical"}));
    ex(&mut s, "style.setOpening", json!({"cell": "1", "opening": "casement_left"}));
    let calc = ex(&mut s, "calc.calculate", json!({}));
    assert!(calc["positions"][0]["cuts"].as_u64().unwrap() > 0, "{calc}");

    // One catalog undo step takes it all back.
    ex(&mut s, "catalog.undo", json!({}));
    assert!(s.catalogs.iter().all(|c| c.id != "acme"));
}

#[test]
fn drawings_already_in_the_series_are_kept_unless_replaced() {
    let root = system("again");
    let mut s = Session::new();
    ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme", "series_name": "Test series 70"}));
    let before = s.catalog("acme").unwrap();
    assert_eq!(before.series[0].name, "Test series 70");
    let err = s.execute("catalog.importDxf", &json!({"path": path(&root), "catalog": "acme"})).unwrap_err().to_string();
    assert!(err.contains("every profile already") && err.contains("replace"), "{err}");
    // One drawing changed on disk and read again: the others are kept as they were.
    std::fs::write(root.join("TS7002.dxf"), drawing(78.0, 64.0, "Anta maggiorata", 55.0, None)).unwrap();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root.join("TS7002.dxf")), "catalog": "acme", "series": "TS_70", "replace": true}));
    assert_eq!(r["replaced"][0]["face"], 55.0);
    assert_eq!(r["new_catalog"], false);
    let sash = s.catalog("acme").unwrap().series[0].profile("TS7002").unwrap().clone();
    assert_eq!((sash.description.as_str(), sash.face), ("Anta maggiorata", 55.0));
    assert_eq!(s.catalog("acme").unwrap().series[0].profiles.len(), before.series[0].profiles.len());
}

#[test]
fn a_list_of_drawings_with_a_role_goes_into_the_series_named() {
    let root = system("list");
    let mut s = Session::new();
    let files = [path(&root.join("TS7001.DXF")), path(&root.join("TS7003.DXF"))];
    let r = ex(&mut s, "catalog.importDxf", json!({"path": files, "catalog": "acme", "series": "X1", "role": "Transom"}));
    assert_eq!(r["series"], "X1");
    let roles: Vec<&str> = r["imported"].as_array().unwrap().iter().map(|p| p["role"].as_str().unwrap()).collect();
    assert_eq!(roles, ["transom", "transom"]);
    // A transom's face is between its two lines.
    assert_eq!(r["imported"][1]["face"], 60.0);
}

#[test]
fn the_demo_job_imports_into_a_new_catalog_named_after_the_series() {
    let root = system("demo");
    let mut s = Session::new();
    ex(&mut s, "position.add", json!({"width": 1000, "height": 1000}));
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root)}));
    assert_eq!((r["catalog"].as_str(), r["new_catalog"].as_bool()), (Some("ts-70"), Some(true)));
    // The job has an item drawn with the demo: it keeps the demo.
    assert_eq!(r["in_job"], false);
    assert!(Arc::ptr_eq(&s.doc().unwrap().catalog, &crate::demo_catalog()));
    // The demo itself is never changed, even when named.
    let demo = crate::demo_catalog();
    let err = s.execute("catalog.importDxf", &json!({"path": path(&root), "catalog": demo.id})).unwrap_err().to_string();
    assert!(err.contains("demo"), "{err}");
}

#[test]
fn the_job_draws_at_once_with_what_it_imports() {
    let root = system("in-job");
    let mut s = Session::new();
    // A job with nothing drawn yet takes the new catalog.
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme"}));
    assert_eq!(r["in_job"], true);
    assert_eq!(s.doc().unwrap().catalog.id, "acme");
    ex(&mut s, "position.add", json!({"width": 1200, "height": 1400, "series": "TS_70"}));
    let first = s.ds().unwrap().uid;
    let other = ex(&mut s, "file.new", json!({}))["uid"].clone();
    ex(&mut s, "file.activate", json!({"uid": first}));
    // Into the job's own catalog: the next item takes the new series, with no catalog.use.
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "series": "TS_80"}));
    assert_eq!((r["catalog"].as_str(), r["new_catalog"].as_bool(), r["in_job"].as_bool()), (Some("acme"), Some(false), Some(true)));
    ex(&mut s, "position.add", json!({"width": 1000, "height": 1000, "series": "TS_80"}));
    let calc = ex(&mut s, "calc.calculate", json!({}));
    assert_eq!(calc["positions"].as_array().unwrap().len(), 2, "{calc}");
    // Another open job keeps the copy it had until catalog.use, as after any catalog edit.
    ex(&mut s, "file.activate", json!({"uid": other}));
    assert!(s.doc().unwrap().catalog.series("TS_80").is_err());
    assert!(s.catalog("acme").unwrap().series("TS_80").is_ok());
}

#[test]
fn bad_imports_are_refused_and_change_nothing() {
    let root = system("bad");
    let empty = dir("bad-empty");
    std::fs::write(empty.join("notes.txt"), "no drawings").unwrap();
    let junk = dir("bad-junk");
    std::fs::write(junk.join("J1.DXF"), "not a drawing at all").unwrap();
    let mut s = Session::new();
    let before = s.catalogs.len();
    for bad in [
        json!({}),
        json!({"path": ""}),
        json!({"path": 12}),
        json!({"path": [1, 2]}),
        json!({"path": path(&root.join("missing"))}),
        json!({"path": path(&empty), "catalog": "x"}),
        json!({"path": path(&junk), "catalog": "x"}),
        json!({"path": path(&root), "catalog": "x", "role": "door"}),
        json!({"path": path(&root), "catalog": "x", "replace": "perhaps"}),
    ] {
        assert!(s.execute("catalog.importDxf", &bad).is_err(), "{bad}");
        assert_eq!(s.catalogs.len(), before, "{bad}");
    }
    let err = s.execute("catalog.importDxf", &json!({"path": path(&junk), "catalog": "x"})).unwrap_err().to_string();
    assert!(err.contains("no drawing could be read"), "{err}");
}

/// A supplier's catalogue sheet: a frame, a sash and a mullion side by side with their labels,
/// a bead with no label below them, a dimension line and the sheet's border.
fn catalogue_sheet() -> String {
    let mut s = String::from("  0\nSECTION\n  2\nENTITIES\n");
    let mut line = |a: (f64, f64), b: (f64, f64)| s.push_str(&format!("  0\nLINE\n 10\n{}\n 20\n{}\n 11\n{}\n 21\n{}\n", a.0, a.1, b.0, b.1));
    let mut rect = |x: f64, y: f64, w: f64, h: f64| {
        let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
        for i in 0..4 {
            line(p[i], p[(i + 1) % 4]);
        }
    };
    rect(0.0, 200.0, 70.0, 60.0);
    rect(150.0, 200.0, 78.0, 75.0);
    rect(300.0, 200.0, 70.0, 84.0);
    rect(0.0, 50.0, 20.0, 25.0);
    rect(-50.0, -50.0, 500.0, 400.0);
    s.push_str("  0\nLINE\n 10\n0\n 20\n190\n 11\n70\n 21\n190\n");
    for (x, label) in [(0.0, "QX70-01 Telaio"), (150.0, "QX70-02 Anta"), (300.0, "QX70-03 Montante")] {
        s.push_str(&format!("  0\nMTEXT\n 10\n{x}\n 20\n{}\n 40\n5\n  1\n{{\\fArial;{label}}}\n", 300.0));
    }
    s.push_str("  0\nENDSEC\n  0\nEOF\n");
    s
}

#[test]
fn a_catalogue_sheet_imports_one_profile_per_section_named_by_its_labels() {
    let root = dir("sheet").join("QX_70");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("QX70 sheet.dxf"), catalogue_sheet()).unwrap();
    let mut s = Session::new();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme"}));
    let imported: Vec<(&str, &str, f64, f64)> = r["imported"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["code"].as_str().unwrap(), p["role"].as_str().unwrap(), p["face"].as_f64().unwrap(), p["depth"].as_f64().unwrap()))
        .collect();
    assert_eq!(
        imported,
        [
            ("QX70-01", "frame", 60.0, 70.0),
            ("QX70-02", "sash", 75.0, 78.0),
            ("QX70-03", "mullion", 84.0, 70.0),
            ("QX70 sheet-4", "other", 25.0, 20.0)
        ],
        "{r}"
    );
    let notes = r["notes"].to_string();
    assert!(notes.contains("4 sections") && notes.contains("border"), "{notes}");
    // A window calculates with the sheet's profiles.
    ex(&mut s, "catalog.use", json!({"id": "acme"}));
    ex(&mut s, "position.add", json!({"width": 1200, "height": 1400, "series": "QX_70"}));
    ex(&mut s, "style.split", json!({"direction": "vertical"}));
    ex(&mut s, "style.setOpening", json!({"cell": "1", "opening": "casement_left"}));
    let calc = ex(&mut s, "calc.calculate", json!({}));
    assert!(calc["positions"][0]["cuts"].as_u64().unwrap() > 0, "{calc}");
}

/// A use table (`SHAPES.DAT`) of `records`: each a code, a shape number and its use codes. The
/// bytes nothing reads are filled as the real files leave them, with whatever was in memory.
fn shapes(records: &[(&str, u16, &[u16])]) -> Vec<u8> {
    let mut b = Vec::new();
    for (code, form, uses) in records {
        let mut r = vec![0xcdu8; 65];
        r[..code.len()].copy_from_slice(code.as_bytes());
        r[code.len()] = 0;
        r[41..43].copy_from_slice(&form.to_le_bytes());
        r[43..45].copy_from_slice(&(uses.len() as u16).to_le_bytes());
        b.extend(r);
        for u in *uses {
            b.extend(u.to_le_bytes());
        }
    }
    b
}

/// A drawing folder `TS_70` as the incumbent keeps one: drawings and their use table. The
/// descriptions alone would name other roles than the table does.
fn system_with_uses(name: &str) -> PathBuf {
    let root = dir(name).join("TS_70");
    std::fs::create_dir_all(&root).unwrap();
    let put = |file: &str, text: &str| std::fs::write(root.join(file), text).unwrap();
    put("TS7000.DXF", &drawing(60.0, 80.0, "Zoccolo", 70.0, None));
    put("TS7001.DXF", &drawing(70.0, 52.0, "Telaio Z", 45.0, Some(20.0)));
    put("TS7002.DXF", &drawing(78.0, 60.0, "Anta", 50.0, None));
    put("TS7003.DXF", &drawing(70.0, 84.0, "Montante", 70.0, Some(10.0)));
    put("TS7005.DXF", &drawing(70.0, 84.0, "Traverso", 70.0, Some(10.0)));
    put("TS7006.DXF", &drawing(78.0, 60.0, "", 50.0, None));
    put("TS7007.DXF", &drawing(60.0, 90.0, "Fascia vetro infilare", 80.0, None));
    put("TS7008.DXF", &drawing(30.0, 40.0, "Telaio per bilico", 30.0, None));
    put("TS7009.DXF", &drawing(60.0, 70.0, "Zoccolo riportato", 60.0, None));
    let table = shapes(&[
        ("TS7001", 1, &[8050]),
        ("TS7002", 0, &[8090, 8170]),
        // A multi-purpose profile: no role of its own.
        ("TS7003", 0, &[8170]),
        ("TS7005", 2, &[8060, 8070, 8550]),
        ("TS7006", 3, &[8090]),
        ("TS7007", 0, &[8120, 8110]),
        ("TS7008", 0, &[8250]),
        ("TS7009", 0, &[8120]),
        // A profile with no drawing here.
        ("TS7099", 0, &[8050]),
    ]);
    std::fs::write(root.join("SHAPES.DAT"), table).unwrap();
    root
}

/// Each imported profile's code, role and where the role came from.
fn roles(r: &Value) -> Vec<(String, String, String)> {
    r["imported"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["code"].as_str().unwrap().to_string(), p["role"].as_str().unwrap().to_string(), p["role_from"].as_str().unwrap().to_string()))
        .collect()
}

fn triple(code: &str, role: &str, from: &str) -> (String, String, String) {
    (code.to_string(), role.to_string(), from.to_string())
}

#[test]
fn the_folders_use_table_names_the_roles() {
    let root = system_with_uses("uses");
    let mut s = Session::new();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme"}));
    assert_eq!(
        roles(&r),
        [
            triple("TS7000", "bottom_rail", "description"),
            triple("TS7001", "frame", "uses"),
            triple("TS7002", "sash", "uses"),
            // Multi-purpose: what its description says.
            triple("TS7003", "mullion", "description"),
            // Described as a transom, listed as a mullion first.
            triple("TS7005", "mullion", "uses"),
            // No description at all.
            triple("TS7006", "sash", "uses"),
            triple("TS7007", "bottom_rail", "uses"),
            // Its only use is none of FrameCraft's roles: the description's.
            triple("TS7008", "frame", "description"),
            triple("TS7009", "bottom_rail", "uses"),
        ]
    );
    let row = |code: &str| r["imported"].as_array().unwrap().iter().find(|p| p["code"] == code).unwrap().clone();
    assert_eq!(row("TS7005")["uses"], json!([8060, 8070, 8550]));
    assert_eq!(
        (row("TS7001")["shape"].as_str(), row("TS7005")["shape"].as_str(), row("TS7006")["shape"].as_str()),
        (Some("Z"), Some("T"), Some("L"))
    );
    assert_eq!(
        (row("TS7002")["shape"].clone(), row("TS7000")["uses"].clone(), row("TS7000")["shape"].clone()),
        (Value::Null, Value::Null, Value::Null)
    );
    // The role is there before the face is read: a sash's face is at its start line, where a
    // profile of no role has the drawing's whole extent.
    assert_eq!(row("TS7006")["face"], 50.0);

    // The table it read, and what it did with it.
    let t = &r["use_tables"];
    assert_eq!(t.as_array().unwrap().len(), 1);
    assert!(t[0]["file"].as_str().unwrap().ends_with("SHAPES.DAT"));
    assert_eq!((t[0]["profiles"].as_u64(), t[0]["drawings"].as_u64(), t[0]["roles"].as_u64()), (Some(9), Some(8), Some(6)));
    assert_eq!(r["notes"], json!([]));

    // The defaults are the profiles the table lists for the role, before the ones described so.
    let d = &r["defaults"];
    assert_eq!((d["frame"].as_str(), d["sash"].as_str()), (Some("TS7001"), Some("TS7002")));
    assert_eq!(d["mullion"].as_str(), Some("TS7005"), "not the multi-purpose TS7003, which comes first");
    assert_eq!(d["bottom_rail"].as_str(), Some("TS7009"), "listed and described as one: before TS7007 (listed only) and TS7000 (described only)");
    let c = s.catalog("acme").unwrap();
    assert_eq!(c.series("TS_70").unwrap().profile("TS7006").unwrap().role, framecraft_catalog::Role::Sash);
}

#[test]
fn a_role_given_goes_before_the_use_table() {
    let root = system_with_uses("uses-role");
    let mut s = Session::new();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme", "role": "other"}));
    assert!(roles(&r).iter().all(|(_, role, from)| role == "other" && from == "role"), "{:?}", roles(&r));
    assert_eq!(r["use_tables"][0]["roles"], 0);
    // What the table says is still reported.
    assert_eq!(r["imported"][1]["uses"], json!([8050]));
}

#[test]
fn a_drawing_on_its_own_is_read_with_its_folders_use_table() {
    let root = system_with_uses("uses-single");
    let mut s = Session::new();
    // Twice the same folder: its table is read once.
    let files = [path(&root.join("TS7005.DXF")), path(&root.join("TS7006.DXF"))];
    let r = ex(&mut s, "catalog.importDxf", json!({"path": files, "catalog": "acme", "series": "X1"}));
    assert_eq!(roles(&r), [triple("TS7005", "mullion", "uses"), triple("TS7006", "sash", "uses")]);
    assert_eq!(r["use_tables"].as_array().unwrap().len(), 1);
    assert_eq!((r["use_tables"][0]["drawings"].as_u64(), r["use_tables"][0]["roles"].as_u64()), (Some(2), Some(2)));
}

#[test]
fn a_use_table_is_found_in_any_case_and_only_for_its_own_folder() {
    let root = system_with_uses("uses-case");
    std::fs::rename(root.join("SHAPES.DAT"), root.join("Shapes.dat")).unwrap();
    // A subfolder's drawing of the same code as a listed profile: the table is not its folder's.
    std::fs::create_dir_all(root.join("more")).unwrap();
    std::fs::write(root.join("more").join("TS7099.DXF"), drawing(78.0, 60.0, "Anta", 50.0, None)).unwrap();
    let mut s = Session::new();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme"}));
    let got = roles(&r);
    assert!(got.contains(&triple("TS7005", "mullion", "uses")), "{got:?}");
    assert!(got.contains(&triple("TS7099", "sash", "description")), "{got:?}");
}

#[test]
fn a_folder_without_a_use_table_is_read_as_before() {
    let root = system_with_uses("uses-none");
    std::fs::remove_file(root.join("SHAPES.DAT")).unwrap();
    let mut s = Session::new();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme"}));
    assert_eq!(
        roles(&r),
        [
            triple("TS7000", "bottom_rail", "description"),
            triple("TS7001", "frame", "description"),
            triple("TS7002", "sash", "description"),
            triple("TS7003", "mullion", "description"),
            triple("TS7005", "transom", "description"),
            triple("TS7006", "other", "description"),
            triple("TS7007", "other", "description"),
            triple("TS7008", "frame", "description"),
            triple("TS7009", "bottom_rail", "description"),
        ]
    );
    assert_eq!(r["imported"][5]["face"], 60.0, "a profile of no role has the drawing's extent");
    assert_eq!(r["use_tables"], json!([]));
    let d = &r["defaults"];
    assert_eq!((d["mullion"].as_str(), d["transom"].as_str(), d["bottom_rail"].as_str()), (Some("TS7003"), Some("TS7005"), Some("TS7000")));
}

#[test]
fn a_damaged_use_table_is_said_so_and_the_drawings_are_still_read() {
    // Cut inside its third record: the two whole ones still count.
    let root = system_with_uses("uses-cut");
    let whole = std::fs::read(root.join("SHAPES.DAT")).unwrap();
    std::fs::write(root.join("SHAPES.DAT"), &whole[..67 + 69 + 30]).unwrap();
    let mut s = Session::new();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme"}));
    let got = roles(&r);
    assert!(got.contains(&triple("TS7001", "frame", "uses")) && got.contains(&triple("TS7002", "sash", "uses")), "{got:?}");
    assert!(got.contains(&triple("TS7005", "transom", "description")), "{got:?}");
    assert_eq!(r["use_tables"][0]["profiles"], 2);
    let notes = r["notes"].as_array().unwrap();
    assert!(notes.iter().any(|n| n.as_str().unwrap().contains("SHAPES.DAT") && n.as_str().unwrap().contains("read 2 records")), "{notes:?}");

    // Not a table at all (a text file, random bytes, nothing, a folder of that name): the
    // import goes on from the descriptions.
    let junk: Vec<u8> = (0u32..5000).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    for (n, bytes) in [b"not a table\r\n".to_vec(), junk, Vec::new()].into_iter().enumerate() {
        let root = system_with_uses(&format!("uses-junk-{n}"));
        std::fs::write(root.join("SHAPES.DAT"), bytes).unwrap();
        let mut s = Session::new();
        let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme"}));
        assert_eq!(r["imported"].as_array().unwrap().len(), 9);
        assert!(roles(&r).iter().all(|(_, _, from)| from == "description"), "{:?}", roles(&r));
        assert_eq!(r["use_tables"], json!([]));
    }
    let root = system_with_uses("uses-folder");
    std::fs::remove_file(root.join("SHAPES.DAT")).unwrap();
    std::fs::create_dir_all(root.join("SHAPES.DAT")).unwrap();
    let mut s = Session::new();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme"}));
    assert_eq!((r["imported"].as_array().unwrap().len(), r["use_tables"].clone()), (9, json!([])));
}

#[test]
fn a_profile_replaced_takes_its_role_from_the_use_table() {
    let root = system_with_uses("uses-replace");
    let table = std::fs::read(root.join("SHAPES.DAT")).unwrap();
    std::fs::remove_file(root.join("SHAPES.DAT")).unwrap();
    let mut s = Session::new();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme"}));
    assert_eq!(r["defaults"]["mullion"], "TS7003");
    // The table arrives, and the folder is read again over the series.
    std::fs::write(root.join("SHAPES.DAT"), table).unwrap();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme", "replace": true}));
    let got: Vec<(&str, &str)> =
        r["replaced"].as_array().unwrap().iter().map(|p| (p["code"].as_str().unwrap(), p["role"].as_str().unwrap())).collect();
    assert!(got.contains(&("TS7005", "mullion")) && got.contains(&("TS7006", "sash")), "{got:?}");
    // Defaults already set are the user's: they stay.
    assert_eq!(r["defaults"]["mullion"], "TS7003");
}

#[test]
fn a_use_table_too_large_is_not_read() {
    let root = system_with_uses("uses-large");
    std::fs::write(root.join("SHAPES.DAT"), vec![b'A'; framecraft_format::MAX_SHAPES_BYTES as usize + 1]).unwrap();
    let mut s = Session::new();
    let r = ex(&mut s, "catalog.importDxf", json!({"path": path(&root), "catalog": "acme"}));
    assert!(roles(&r).iter().all(|(_, _, from)| from == "description"), "{:?}", roles(&r));
    assert_eq!(r["use_tables"], json!([]));
    let notes = r["notes"].as_array().unwrap();
    assert!(
        notes.iter().any(|n| n.as_str().unwrap().contains("the use table was not read") && n.as_str().unwrap().contains("SHAPES.DAT")),
        "{notes:?}"
    );
    // It is 8 MiB: not left behind.
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
