use framecraft_calc::{Bom, bom};
use framecraft_catalog::{Catalog, demo70};
use framecraft_doc::{CellPath, Dir, Hand, Job, Meeting, NewPosition, Opening, Style};
use framecraft_geom::MeetingKind;
use framecraft_geom::{Point, Vec2};

use super::{Color, Item, Palette, RenderError, Scene, View, elevation, light_at, mm_label, png, rasterize};

fn p(s: &str) -> CellPath {
    CellPath::parse(s).unwrap()
}

/// 1200 × 1400 Demo 70, a mullion in the middle, the right light a casement hinged on the right.
fn two_light() -> (Style, Bom) {
    two_light_in(&demo70().unwrap())
}

fn two_light_in(cat: &Catalog) -> (Style, Bom) {
    let mut job = Job::new("J1", "demo");
    let new = NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: 1200.0, height: 1400.0, qty: 1 };
    let id = job.add_position(new).unwrap();
    job.update_position(id, |pos| {
        pos.style.split(&CellPath::root(), Dir::Vertical, 2)?;
        pos.style.set_opening(&p("1"), Opening::Casement { hinge: Hand::Right, outward: false })
    })
    .unwrap();
    let pos = job.positions.front().unwrap().clone();
    let b = bom(&pos, cat).unwrap();
    (pos.style, b)
}

fn texts(s: &Scene) -> Vec<&str> {
    s.texts().collect()
}

#[test]
fn mm_labels() {
    assert_eq!(mm_label(1200.0), "1200");
    assert_eq!(mm_label(612.5), "612.5");
    assert_eq!(mm_label(600.04), "600");
    assert_eq!(mm_label(-3.25), "-3.3");
    assert_eq!(mm_label(f64::NAN), "?");
    assert_eq!(mm_label(f64::INFINITY), "?");
    assert_eq!(mm_label(1e300), "?");
}

#[test]
fn two_light_window_is_dimensioned() {
    let (style, b) = two_light();
    let e = elevation(&style, Some(&b), &View::new(800.0, 900.0)).unwrap();
    let t = texts(&e.scene);
    // The chain along the bottom (600 + 600) and the overall width; one light high, so only the
    // overall height on the right.
    assert_eq!(t.iter().filter(|s| **s == "600").count(), 2, "{t:?}");
    assert_eq!(t.iter().filter(|s| **s == "1200").count(), 1, "{t:?}");
    assert_eq!(t.iter().filter(|s| **s == "1400").count(), 1, "{t:?}");
    // Every member is filled and outlined; both lights have glass.
    let fills = e.scene.items.iter().filter(|i| matches!(i, Item::Fill { .. })).count();
    assert!(fills >= b.members.len() + b.lights.len(), "{fills}");
    // The window keeps its proportions and stays inside the view.
    let tl = e.fit.to_view(Point::new(0.0, 0.0));
    let br = e.fit.to_view(Point::new(1200.0, 1400.0));
    assert!(tl.x >= 0.0 && tl.y >= 0.0 && br.x <= 800.0 && br.y <= 900.0, "{tl:?} {br:?}");
    assert!(((br.x - tl.x) / (br.y - tl.y) - 1200.0 / 1400.0).abs() < 1e-9);
}

#[test]
fn a_z_frames_wings_are_drawn_inside_the_view() {
    let mut cat = demo70().unwrap();
    let frame = cat.series[0].profiles.iter_mut().find(|p| p.code == "D70-100").unwrap();
    (frame.face, frame.wing) = (72.0, 22.0);
    let (style, b) = two_light_in(&cat);
    let e = elevation(&style, Some(&b), &View::new(800.0, 900.0)).unwrap();
    // The frame reaches 22 mm outside the window on every side, and all of it is in the view.
    for m in &b.members {
        for q in m.outline.map(|q| e.fit.to_view(q)) {
            assert!(q.x >= 0.0 && q.y >= 0.0 && q.x <= 800.0 && q.y <= 900.0, "{:?} {q:?}", m.role);
        }
    }
    // The window's size is dimensioned, below and right of the wings.
    let at = |label: &str| {
        e.scene.items.iter().find_map(|i| match i {
            Item::Text { text, at, .. } if text == label => Some(*at),
            _ => None,
        })
    };
    let corner = e.fit.to_view(Point::new(1222.0, 1422.0));
    assert!(at("1200").unwrap().y > corner.y && at("1400").unwrap().x > corner.x);
}

#[test]
fn no_dimensions_means_no_labels() {
    let (style, b) = two_light();
    let view = View { dimensions: false, ..View::new(400.0, 400.0) };
    let e = elevation(&style, Some(&b), &view).unwrap();
    assert_eq!(texts(&e.scene).len(), 0);
}

#[test]
fn a_transom_adds_a_chain_on_the_right() {
    let (mut style, _) = two_light();
    style.split(&p("0"), Dir::Horizontal, 2).unwrap();
    let e = elevation(&style, None, &View::new(800.0, 900.0)).unwrap();
    let t = texts(&e.scene);
    assert!(t.contains(&"700") && t.contains(&"1400"), "{t:?}");
}

#[test]
fn fit_round_trips_and_finds_lights() {
    let (style, b) = two_light();
    let e = elevation(&style, Some(&b), &View::new(640.0, 480.0)).unwrap();
    let m = Point::new(321.5, 987.25);
    let back = e.fit.to_model(e.fit.to_view(m));
    assert!((back - m).hypot() < 1e-9);
    assert_eq!(light_at(&style, &e.fit, e.fit.to_view(Point::new(300.0, 700.0))), Some(p("0")));
    assert_eq!(light_at(&style, &e.fit, e.fit.to_view(Point::new(900.0, 700.0))), Some(p("1")));
    assert_eq!(light_at(&style, &e.fit, Point::new(-10.0, -10.0)), None);
}

#[test]
fn the_selection_is_drawn_over_the_light() {
    let (style, b) = two_light();
    let plain = elevation(&style, Some(&b), &View::new(600.0, 600.0)).unwrap();
    let view = View { selected: Some(p("1")), ..View::new(600.0, 600.0) };
    let sel = elevation(&style, Some(&b), &view).unwrap();
    assert_eq!(sel.scene.items.len(), plain.scene.items.len() + 2);
    let missing = View { selected: Some(p("7")), ..View::new(600.0, 600.0) };
    assert_eq!(elevation(&style, Some(&b), &missing).unwrap().scene.items.len(), plain.scene.items.len());
}

#[test]
fn a_schematic_without_a_bom() {
    let (style, _) = two_light();
    let e = elevation(&style, None, &View::new(500.0, 500.0)).unwrap();
    let t = texts(&e.scene);
    assert!(t.contains(&"1200") && t.contains(&"1400"), "{t:?}");
    // Two glass fills, the casement's symbol, the mullion and the outline.
    let strokes = e.scene.items.iter().filter(|i| matches!(i, Item::Stroke { .. })).count();
    assert!(strokes >= 3, "{strokes}");
}

#[test]
fn every_opening_draws() {
    for opening in [
        Opening::Fixed,
        Opening::Casement { hinge: Hand::Left, outward: true },
        Opening::TiltTurn { hinge: Hand::Left },
        Opening::Hopper,
        Opening::Awning,
        Opening::Door { hinge: Hand::Right, outward: false },
        Opening::Door { hinge: Hand::Left, outward: true },
    ] {
        let mut job = Job::new("J", "demo");
        let new = NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: 900.0, height: 1200.0, qty: 1 };
        let id = job.add_position(new).unwrap();
        job.update_position(id, |pos| pos.style.set_opening(&CellPath::root(), opening)).unwrap();
        let pos = job.positions.front().unwrap().clone();
        let b = bom(&pos, &demo70().unwrap()).unwrap();
        let e = elevation(&pos.style, Some(&b), &View::new(300.0, 400.0)).unwrap();
        let dashed = e.scene.items.iter().any(|i| matches!(i, Item::Stroke { dash: Some(_), .. }));
        assert_eq!(dashed, matches!(opening, Opening::Casement { outward: true, .. } | Opening::Door { outward: true, .. }), "{opening:?}");
        png(&e.scene, 1.0).unwrap();
    }
}

/// A door's handle sits at lock height on a tall leaf, and inside the leaf on one too short for
/// that, with or without the materials worked out.
#[test]
fn door_handles_stay_inside_the_leaf() {
    for (w, h) in [(1000.0, 2200.0), (500.0, 600.0), (420.0, 360.0), (2000.0, 3000.0)] {
        let mut job = Job::new("J", "demo");
        let new = NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: w, height: h, qty: 1 };
        let id = job.add_position(new).unwrap();
        job.update_position(id, |pos| pos.style.set_opening(&CellPath::root(), Opening::Door { hinge: Hand::Left, outward: false })).unwrap();
        let pos = job.positions.front().unwrap().clone();
        let b = bom(&pos, &demo70().unwrap()).ok();
        for b in [b.as_ref(), None] {
            let e = elevation(&pos.style, b, &View::new(300.0, 500.0)).unwrap();
            png(&e.scene, 1.0).unwrap();
        }
    }
}

/// Two leaves meeting with a cover: the cover is drawn over both leaves, not hidden under them.
#[test]
fn a_meeting_cover_is_drawn_over_the_leaves() {
    let mut job = Job::new("J1", "demo");
    let new = NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: 1200.0, height: 1400.0, qty: 1 };
    let id = job.add_position(new).unwrap();
    job.update_position(id, |pos| {
        pos.style.split(&CellPath::root(), Dir::Vertical, 2)?;
        pos.style.set_opening(&p("0"), Opening::Casement { hinge: Hand::Left, outward: false })?;
        pos.style.set_opening(&p("1"), Opening::Casement { hinge: Hand::Right, outward: false })?;
        pos.style.set_meeting(&CellPath::root(), Some(Meeting { kind: MeetingKind::Cover, main: Hand::Right }))
    })
    .unwrap();
    let pos = job.positions.front().unwrap().clone();
    let b = bom(&pos, &demo70().unwrap()).unwrap();
    let e = elevation(&pos.style, Some(&b), &View::new(600.0, 700.0)).unwrap();
    // Each member's fill, by where its outline's first corner lands.
    let at = |m: &framecraft_calc::Member| {
        let first = e.fit.to_view(m.outline[0]);
        e.scene
            .items
            .iter()
            .position(|i| matches!(i, Item::Fill { path, .. } if path.elements().first().and_then(|el| el.end_point()).is_some_and(|q| q.distance(first) < 1e-9)))
            .unwrap()
    };
    let cover = b.members.iter().find(|m| m.profile == "D70-600").unwrap();
    let sashes: Vec<usize> = b.members.iter().filter(|m| m.role == framecraft_catalog::Role::Sash).map(at).collect();
    assert_eq!(sashes.len(), 8);
    assert!(sashes.iter().all(|&s| s < at(cover)), "{sashes:?} {}", at(cover));
}

/// Of two leaves meeting with no mullion only the main one has a handle: the secondary leaf is
/// opened from its edge. Two leaves either side of a mullion have one each.
#[test]
fn only_the_main_leaf_of_a_meeting_has_a_handle() {
    let handles = |meeting: Option<Meeting>| {
        let mut job = Job::new("J1", "demo");
        let new = NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: 1200.0, height: 1400.0, qty: 1 };
        let id = job.add_position(new).unwrap();
        job.update_position(id, |pos| {
            pos.style.split(&CellPath::root(), Dir::Vertical, 2)?;
            pos.style.set_opening(&p("0"), Opening::Casement { hinge: Hand::Left, outward: false })?;
            pos.style.set_opening(&p("1"), Opening::Casement { hinge: Hand::Right, outward: false })?;
            pos.style.set_meeting(&CellPath::root(), meeting)
        })
        .unwrap();
        let pos = job.positions.front().unwrap().clone();
        let b = bom(&pos, &demo70().unwrap()).unwrap();
        let e = elevation(&pos.style, Some(&b), &View::new(600.0, 700.0)).unwrap();
        let ink = Palette::default().outline;
        // Each handle is a filled rectangle: its path's points, one of them on the main leaf.
        let rects: Vec<f64> = e
            .scene
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Fill { path, color } if *color == ink => path.elements().first().and_then(|el| el.end_point()).map(|q| q.x),
                _ => None,
            })
            .collect();
        (rects, e.fit.to_view(Point::new(600.0, 0.0)).x)
    };
    let (two, _) = handles(None);
    assert_eq!(two.len(), 2, "{two:?}");
    for (kind, main) in [(MeetingKind::Cover, Hand::Right), (MeetingKind::Cover, Hand::Left), (MeetingKind::Rebated, Hand::Right)] {
        let (one, axis) = handles(Some(Meeting { kind, main }));
        assert_eq!(one.len(), 1, "{kind:?} {main:?} {one:?}");
        assert_eq!(one[0] > axis, main == Hand::Right, "{kind:?} {main:?} {one:?} {axis}");
    }
}

#[test]
fn the_png_has_the_view_size_and_ink() {
    let (style, b) = two_light();
    let e = elevation(&style, Some(&b), &View::new(320.0, 240.0)).unwrap();
    let bytes = png(&e.scene, 2.0).unwrap();
    let pix = tiny_skia::Pixmap::decode_png(&bytes).unwrap();
    assert_eq!((pix.width(), pix.height()), (640, 480));
    let dark = pix.pixels().iter().filter(|c| c.red() < 100 && c.alpha() == 255).count();
    assert!(dark > 500, "{dark}");
    // Transparent without a background.
    let clear = rasterize(&Scene::new(4.0, 4.0), 1.0, None).unwrap();
    assert!(clear.pixels().iter().all(|c| c.alpha() == 0));
}

#[test]
fn hostile_views_and_scenes_error_without_panicking() {
    let (style, b) = two_light();
    for (w, h) in [(0.0, 0.0), (10.0, 10.0), (f64::NAN, 100.0), (100.0, f64::INFINITY), (-50.0, 300.0)] {
        assert!(elevation(&style, Some(&b), &View::new(w, h)).is_err(), "{w} × {h}");
    }
    let odd = View { text: f64::NAN, line: -1.0, ..View::new(400.0, 400.0) };
    assert!(elevation(&style, Some(&b), &odd).is_ok());
    for (w, h, scale) in [(1e9, 10.0, 1.0), (10.0, 10.0, f64::NAN), (10.0, 10.0, 0.0), (20_000.0, 20_000.0, 1.0)] {
        assert!(matches!(png(&Scene::new(w, h), scale), Err(RenderError::Invalid(_) | RenderError::TooLarge(..))), "{w} {h} {scale}");
    }
    // Items with junk coordinates are skipped, not drawn.
    let mut s = Scene::new(20.0, 20.0);
    s.line(Point::new(f64::NAN, 0.0), Point::new(5.0, 5.0), Color::BLACK, 1.0);
    s.line(Point::new(0.0, 0.0), Point::new(1e12, 5.0), Color::BLACK, 1.0);
    s.line(Point::new(0.0, 0.0), Point::new(5.0, 5.0), Color::BLACK, f64::NAN);
    s.text("x".repeat(100_000), Point::new(0.0, 10.0), 8.0, Color::BLACK, super::Align::Start);
    s.place(&s.clone(), Vec2::new(f64::NAN, 1.0));
    png(&s, 1.0).unwrap();
}

/// Writes the two-light elevation to `FRAMECRAFT_SHOT` to look at by eye.
#[test]
fn shot() {
    let Ok(path) = std::env::var("FRAMECRAFT_SHOT") else { return };
    let (style, b) = two_light();
    let view = View { selected: Some(p("0")), ..View::new(700.0, 760.0) };
    let e = elevation(&style, Some(&b), &view).unwrap();
    std::fs::write(path, png(&e.scene, 1.5).unwrap()).unwrap();
}
