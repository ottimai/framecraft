//! The 3D view: `view.3d` keeps the camera in the session and switches the canvas between the
//! elevation and the 3D view; `export.png` draws through that camera and `export.stl` writes the
//! model.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::Session;

fn ex(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

/// A folder of its own for test `name`.
fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("framecraft-view3d-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn at(d: &std::path::Path, name: &str) -> String {
    d.join(name).to_string_lossy().into_owned()
}

/// A session whose job has one window with a casement on the right of a mullion.
fn job() -> Session {
    let mut s = Session::new();
    ex(&mut s, "position.add", json!({"width": 1200, "height": 1400}));
    ex(&mut s, "style.split", json!({"direction": "vertical"}));
    ex(&mut s, "style.setOpening", json!({"cell": "1", "opening": "casement_right"}));
    s
}

#[test]
fn view_3d_alone_switches_and_setting_the_camera_shows_it() {
    let mut s = Session::new();
    assert!(!s.view3d.show, "the elevation comes first");
    assert_eq!(ex(&mut s, "view.3d", json!({}))["show"], true);
    assert_eq!(ex(&mut s, "view.3d", json!({}))["show"], false);
    let r = ex(&mut s, "view.3d", json!({"yaw": 40, "pitch": 20, "zoom": 2, "pan": [0.5, -0.25]}));
    assert_eq!(r["show"], true);
    assert_eq!((r["yaw"].as_f64(), r["pitch"].as_f64(), r["zoom"].as_f64()), (Some(40.0), Some(20.0), Some(2.0)));
    assert_eq!(r["pan"], json!([0.5, -0.25]));
    // The presets: straight in front of either face, or back to the corner.
    let r = ex(&mut s, "view.3d", json!({"view": "outside"}));
    assert_eq!((r["yaw"].as_f64(), r["pitch"].as_f64(), r["zoom"].as_f64()), (Some(180.0), Some(0.0), Some(1.0)));
    let r = ex(&mut s, "view.3d", json!({"view": "inside"}));
    assert_eq!((r["yaw"].as_f64(), r["pitch"].as_f64()), (Some(0.0), Some(0.0)));
    let r = ex(&mut s, "view.3d", json!({"view": "corner", "glass": false}));
    assert_eq!((r["yaw"].as_f64(), r["pitch"].as_f64(), r["glass"].as_bool()), (Some(28.0), Some(16.0), Some(false)));
    assert_eq!(ex(&mut s, "view.3d", json!({"show": false}))["show"], false);
    // Turning past a full circle comes round; looking from under the window is as far as 89°.
    let r = ex(&mut s, "view.3d", json!({"yaw": 370, "pitch": 120}));
    assert_eq!((r["yaw"].as_f64(), r["pitch"].as_f64()), (Some(10.0), Some(89.0)));
    // The camera is not part of the job: nothing to undo or save.
    assert_eq!(s.undo_depth(), (0, 0));
}

#[test]
fn view_3d_refuses_a_bad_camera_and_keeps_the_last_one() {
    let mut s = Session::new();
    let before = ex(&mut s, "view.3d", json!({"yaw": 12}));
    for p in [
        json!({"zoom": 0.1}),
        json!({"zoom": 50}),
        json!({"pan": [1, 9]}),
        json!({"pan": [1]}),
        json!({"pan": "left"}),
        json!({"view": "above"}),
        json!({"yaw": "east"}),
        json!({"glass": [true]}),
    ] {
        assert!(s.execute("view.3d", &p).is_err(), "{p}");
        assert_eq!(crate::cmd::view::describe(&s.view3d), before, "{p} changed the view");
    }
}

#[test]
fn export_png_draws_the_3d_view_through_its_camera() {
    let d = dir("png");
    let mut s = job();
    let r = ex(&mut s, "export.png", json!({"path": at(&d, "e.png"), "width": 200, "height": 160}));
    assert!(r.get("triangles").is_none(), "the elevation by default");
    ex(&mut s, "view.3d", json!({"view": "outside"}));
    let r = ex(&mut s, "export.png", json!({"path": at(&d, "o.png"), "width": 200, "height": 160, "view": "3d"}));
    assert_eq!(r["view"], "3d");
    assert_eq!(r["camera"]["yaw"].as_f64(), Some(180.0));
    assert!(r["triangles"].as_u64().unwrap() > 100, "{r}");
    let outside = std::fs::read(at(&d, "o.png")).unwrap();
    assert!(outside.starts_with(b"\x89PNG"));
    ex(&mut s, "view.3d", json!({"view": "inside"}));
    ex(&mut s, "export.png", json!({"path": at(&d, "i.png"), "width": 200, "height": 160, "view": "3d"}));
    assert_ne!(std::fs::read(at(&d, "i.png")).unwrap(), outside, "the inside differs from the outside (the handle, the sash proud)");
    assert!(s.execute("export.png", &json!({"path": at(&d, "x.png"), "view": "plan"})).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn export_stl_writes_the_window_as_a_solid_in_millimetres() {
    let d = dir("stl");
    let mut s = job();
    let r = ex(&mut s, "export.stl", json!({"path": at(&d, "w.stl")}));
    let bytes = std::fs::read(at(&d, "w.stl")).unwrap();
    let n = r["triangles"].as_u64().unwrap();
    // Binary STL: an 80-byte header, the count, 50 bytes a triangle.
    assert_eq!(bytes.len() as u64, 84 + 50 * n);
    assert_eq!(u64::from(u32::from_le_bytes(bytes[80..84].try_into().unwrap())), n);
    let size = r["size"].as_array().unwrap();
    assert_eq!((size[0].as_f64(), size[1].as_f64()), (Some(1200.0), Some(1400.0)));
    assert!(size[2].as_f64().unwrap() > 40.0, "a frame has depth: {r}");
    let without = ex(&mut s, "export.stl", json!({"path": at(&d, "bare.stl"), "glass": false}));
    assert!(without["triangles"].as_u64().unwrap() < n, "the glass left out");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_3d_commands_need_a_calculated_item() {
    let d = dir("nocalc");
    let mut s = Session::new();
    // No item at all.
    assert!(s.execute("export.stl", &json!({"path": at(&d, "w.stl")})).is_err());
    // A series the catalog no longer has: no calculation, so no model; nothing written.
    ex(&mut s, "position.add", json!({"width": 1000, "height": 1000}));
    if let Ok(doc) = s.doc_mut() {
        std::sync::Arc::make_mut(&mut doc.catalog).series.clear();
    }
    let e = s.execute("export.stl", &json!({"path": at(&d, "w.stl")}));
    assert!(e.is_err(), "{e:?}");
    assert!(s.execute("export.png", &json!({"path": at(&d, "w.png"), "view": "3d"})).is_err());
    assert!(!d.join("w.stl").exists() && !d.join("w.png").exists());
    let _ = std::fs::remove_dir_all(&d);
}
