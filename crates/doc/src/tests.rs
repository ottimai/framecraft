use super::{
    Cell, CellPath, Dir, DocError, Edge, Hand, Job, JobStatus, KitPick, KitSwap, Light, MAX_CELLS, MAX_KIT_PICKS, Meeting, NewPosition, Opening,
    PieceRef, Style,
};
use framecraft_geom::{MeetingKind, Rect, Side, limits};

fn p(s: &str) -> CellPath {
    CellPath::parse(s).unwrap()
}

fn window(w: f64, h: f64) -> NewPosition {
    NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: w, height: h, qty: 1 }
}

/// 1200 × 1400 split into two equal lights, the right one a casement hinged on the right.
fn two_light() -> Style {
    let mut s = Style::new(1200.0, 1400.0);
    s.split(&CellPath::root(), Dir::Vertical, 2).unwrap();
    s.set_opening(&p("1"), Opening::Casement { hinge: Hand::Right, outward: false }).unwrap();
    s
}

#[test]
fn cell_paths_parse_and_print() {
    assert_eq!(p(""), CellPath::root());
    assert_eq!(p("root"), CellPath::root());
    assert_eq!(p("0.12.3").0, vec![0, 12, 3]);
    assert_eq!(p("0.12.3").to_string(), "0.12.3");
    assert_eq!(p("2").parent(), Some((CellPath::root(), 2)));
    assert_eq!(CellPath::root().parent(), None);
    for junk in ["a", "1..2", "-1", "1.", "99999999999999999999999", &"0.".repeat(100)] {
        assert!(CellPath::parse(junk).is_err(), "{junk:?}");
    }
}

#[test]
fn equal_split_lays_out_axis_to_axis() {
    let s = two_light();
    let l = s.layout().unwrap();
    assert_eq!(l.dividers.len(), 1);
    let d = &l.dividers[0];
    assert!(d.is_vertical());
    assert_eq!((d.at, d.from, d.to, d.span()), (600.0, 0.0, 1400.0, 1400.0));
    assert_eq!(d.ends, (Edge::Frame, Edge::Frame));
    assert_eq!(l.regions.len(), 2);
    assert_eq!(l.regions[0].rect, Rect::new(0.0, 0.0, 600.0, 1400.0));
    assert_eq!(l.regions[1].rect, Rect::new(600.0, 0.0, 1200.0, 1400.0));
    assert_eq!(l.regions[0].edge(Side::Right), Edge::Divider(0));
    assert_eq!(l.regions[0].edge(Side::Left), Edge::Frame);
    assert_eq!(l.regions[1].edge(Side::Left), Edge::Divider(0));
    assert_eq!(l.regions[0].light.opening, Opening::Fixed);
    assert_eq!(l.regions[1].light.opening.hinge_side(), Some(Side::Right));
}

#[test]
fn nested_split_bounds_name_their_dividers() {
    // A transom 400 mm from the top across the whole width, the lower part split by a mullion.
    let mut s = Style::new(1500.0, 2000.0);
    s.split(&CellPath::root(), Dir::Horizontal, 2).unwrap();
    s.set_part_size(&p("0"), Some(400.0)).unwrap();
    s.split(&p("1"), Dir::Vertical, 2).unwrap();
    s.set_part_size(&p("1.1"), Some(500.0)).unwrap();
    let l = s.layout().unwrap();
    assert_eq!(l.dividers.len(), 2);
    let (t, m) = (&l.dividers[0], &l.dividers[1]);
    assert_eq!((t.dir, t.at, t.from, t.to), (Dir::Horizontal, 400.0, 0.0, 1500.0));
    assert_eq!((m.dir, m.at, m.from, m.to), (Dir::Vertical, 1000.0, 400.0, 2000.0));
    assert_eq!(m.ends, (Edge::Divider(0), Edge::Frame));
    let paths: Vec<String> = l.regions.iter().map(|r| r.path.to_string()).collect();
    assert_eq!(paths, ["0", "1.0", "1.1"]);
    assert_eq!(l.regions[1].rect, Rect::new(0.0, 400.0, 1000.0, 2000.0));
    assert_eq!(l.regions[1].edges, [Edge::Divider(0), Edge::Divider(1), Edge::Frame, Edge::Frame]);
    // Resizing moves only the parts without a size.
    s.resize(1800.0, 2100.0).unwrap();
    let l = s.layout().unwrap();
    assert_eq!(l.dividers[0].at, 400.0);
    assert_eq!(l.dividers[1].at, 1300.0);
}

#[test]
fn refused_edits_leave_the_style_unchanged() {
    let mut s = two_light();
    let before = s.clone();
    // Too small for its parts, too big, not finite.
    for (w, h) in [(150.0, 1400.0), (60_000.0, 1400.0), (f64::NAN, 1400.0), (1200.0, f64::INFINITY)] {
        assert!(s.resize(w, h).is_err(), "{w}x{h}");
    }
    // Every part sized; a size that leaves too little for the other part; a negative size.
    assert!(s.set_part_size(&p("0"), Some(600.0)).is_ok());
    assert!(s.set_part_size(&p("1"), Some(600.0)).is_err());
    assert!(s.set_part_size(&p("0"), Some(1150.0)).is_err());
    assert!(s.set_part_size(&p("0"), Some(-5.0)).is_err());
    assert!(s.set_part_size(&CellPath::root(), Some(500.0)).is_err());
    s.set_part_size(&p("0"), None).unwrap();
    assert_eq!(s, before);
    // Bad addresses and kinds of cell.
    assert!(matches!(s.set_opening(&p("7"), Opening::Hopper), Err(DocError::NoCell(_))));
    assert!(matches!(s.set_opening(&p("0.0"), Opening::Hopper), Err(DocError::NoCell(_))));
    assert!(s.set_opening(&CellPath::root(), Opening::Hopper).is_err());
    assert!(s.split(&CellPath::root(), Dir::Horizontal, 2).is_err());
    assert!(s.split(&p("0"), Dir::Horizontal, 1).is_err());
    assert!(s.split(&p("0"), Dir::Horizontal, limits::MAX_SPLIT_PARTS + 1).is_err());
    // 1400 high leaves 100 mm parts at most 14 to a split.
    assert!(s.split(&p("0"), Dir::Horizontal, 15).is_err());
    assert!(s.merge(&p("0")).is_err());
    assert_eq!(s, before);
}

#[test]
fn merge_keeps_the_first_light() {
    let mut s = two_light();
    s.set_opening(&p("0"), Opening::TiltTurn { hinge: Hand::Left }).unwrap();
    s.split(&p("0"), Dir::Horizontal, 3).unwrap();
    assert_eq!(s.layout().unwrap().regions.len(), 4);
    s.merge(&CellPath::root()).unwrap();
    assert_eq!(s.root, Cell::Light(Light { opening: Opening::TiltTurn { hinge: Hand::Left }, ..Light::default() }));
}

#[test]
fn split_depth_and_cell_count_are_capped() {
    let mut s = Style::new(limits::MAX_LENGTH_MM, limits::MAX_LENGTH_MM);
    let mut path = CellPath::root();
    for depth in 0..limits::MAX_SPLIT_DEPTH {
        s.split(&path, if depth % 2 == 0 { Dir::Vertical } else { Dir::Horizontal }, 2).unwrap();
        path = path.child(0);
    }
    assert!(s.split(&path, Dir::Vertical, 2).is_err());
    // A wide flat tree runs into the cell cap instead.
    let mut wide = Style::new(limits::MAX_LENGTH_MM, limits::MAX_LENGTH_MM);
    wide.split(&CellPath::root(), Dir::Vertical, limits::MAX_SPLIT_PARTS).unwrap();
    let mut refused = false;
    for i in 0..limits::MAX_SPLIT_PARTS {
        refused |= wide.split(&p(&i.to_string()), Dir::Horizontal, limits::MAX_SPLIT_PARTS).is_err();
    }
    assert!(refused, "{MAX_CELLS} cells should stop 32 × 32 lights");
}

#[test]
fn opening_names_round_trip() {
    for name in Opening::NAMES {
        assert_eq!(Opening::parse(name).unwrap().name(), name);
    }
    assert_eq!(Opening::parse("sideways"), None);
    assert!(!Opening::Fixed.has_sash());
    assert!(Opening::Awning.has_sash());
    assert_eq!(Opening::Hopper.hinge_side(), Some(Side::Bottom));
    assert_eq!(Dir::parse("transom"), Some(Dir::Horizontal));
    assert_eq!(Dir::parse(Dir::Vertical.name()), Some(Dir::Vertical));
    let door = Opening::parse("door_right_out").unwrap();
    assert!(door.is_door() && door.has_sash());
    assert_eq!(door.hinge_side(), Some(Side::Right));
}

#[test]
fn a_door_on_the_frame_bottom_takes_a_threshold() {
    // A door beside a fixed side light: the door stands on the frame's bottom.
    let mut s = two_light();
    assert!(!s.has_threshold(&s.layout().unwrap()));
    s.set_opening(&p("0"), Opening::Door { hinge: Hand::Left, outward: false }).unwrap();
    assert!(s.has_threshold(&s.layout().unwrap()));
    s.threshold = Some(false);
    assert!(!s.has_threshold(&s.layout().unwrap()), "the designer's choice wins");
    // A door above a transom does not stand on the frame.
    let mut t = Style::new(1000.0, 2400.0);
    t.split(&CellPath::root(), Dir::Horizontal, 2).unwrap();
    t.set_opening(&p("0"), Opening::Door { hinge: Hand::Left, outward: false }).unwrap();
    assert!(!t.has_threshold(&t.layout().unwrap()));
    t.threshold = Some(true);
    assert!(t.has_threshold(&t.layout().unwrap()));
    // The flag survives a round trip and is left out when undecided.
    let json = serde_json::to_string(&t).unwrap();
    assert!(json.contains("\"threshold\":true"));
    assert_eq!(serde_json::from_str::<Style>(&json).unwrap(), t);
    assert!(!serde_json::to_string(&two_light()).unwrap().contains("threshold"));
}

#[test]
fn positions_get_fresh_ids_and_codes() {
    let mut job = Job::new("2026-001", "demo");
    let a = job.add_position(window(1200.0, 1400.0)).unwrap();
    let b = job.add_position(window(800.0, 600.0)).unwrap();
    assert_eq!((a, b), (1, 2));
    assert_eq!(job.position(b).unwrap().code, "02");
    let c = job.duplicate_position(a).unwrap();
    assert_eq!(c, 3);
    let codes: Vec<&str> = job.positions.iter().map(|p| p.code.as_str()).collect();
    assert_eq!(codes, ["01", "03", "02"]);
    job.remove_position(a).unwrap();
    // Ids are never reused, codes fill the first gap.
    let d = job.add_position(window(900.0, 900.0)).unwrap();
    assert_eq!(d, 4);
    assert_eq!(job.position(d).unwrap().code, "01");
    job.move_position(d, 0).unwrap();
    assert_eq!(job.positions[0].id, d);
    job.move_position(d, 99).unwrap();
    assert_eq!(job.positions.back().unwrap().id, d);
    assert!(matches!(job.remove_position(99), Err(DocError::NoPosition(99))));
    job.validate().unwrap();
}

#[test]
fn position_edits_are_validated() {
    let mut job = Job::new("J", "demo");
    let id = job.add_position(window(1200.0, 1400.0)).unwrap();
    let before = job.clone();
    assert!(
        job.update_position(id, |p| {
            p.qty = 0;
            Ok(())
        })
        .is_err()
    );
    assert!(
        job.update_position(id, |p| {
            p.series.clear();
            Ok(())
        })
        .is_err()
    );
    assert!(
        job.update_position(id, |p| {
            p.times.cutting = f64::NAN;
            Ok(())
        })
        .is_err()
    );
    assert!(
        job.update_position(id, |p| {
            p.style.width = 20.0;
            Ok(())
        })
        .is_err()
    );
    assert!(job.add_position(window(50.0, 1400.0)).is_err());
    assert_eq!(job, before);
    job.update_position(id, |p| p.style.split(&CellPath::root(), Dir::Vertical, 2)).unwrap();
    assert_eq!(job.position(id).unwrap().style.layout().unwrap().regions.len(), 2);
}

/// A position's kit picks name a kit, a group and accessories, each group once, within the caps;
/// a job file without them reads, and one with them writes them back.
#[test]
fn kit_picks_are_validated() {
    let mut job = Job::new("J", "demo");
    let id = job.add_position(window(1200.0, 1400.0)).unwrap();
    let pick = |kit: &str, group: &str, items: &[&str]| KitPick {
        kit: kit.into(),
        group: group.into(),
        items: items.iter().map(|i| i.to_string()).collect(),
    };
    let fine = vec![pick("K-TT", "Handle", &["H-SILVER"]), pick("K-TT", "Corner", &[]), pick("K-AR", "Handle", &["H-BRONZE"])];
    job.update_position(id, |p| {
        p.picks = fine.clone();
        Ok(())
    })
    .unwrap();
    let before = job.clone();
    let long = "x".repeat(limits::MAX_TEXT + 1);
    let broken = [
        vec![pick(" ", "Handle", &[])],
        vec![pick("K-TT", "", &[])],
        vec![pick("K-TT", "Handle", &[""])],
        vec![pick("K-TT", "Handle", &[&long])],
        vec![pick("K-TT", "Handle", &[]), pick("K-TT", "Handle", &["H-SILVER"])],
        (0..=MAX_KIT_PICKS).map(|n| pick("K-TT", &n.to_string(), &[])).collect(),
        vec![KitPick { items: vec!["A".into(); MAX_KIT_PICKS + 1], ..pick("K-TT", "Handle", &[]) }],
    ];
    for (n, picks) in broken.into_iter().enumerate() {
        let r = job.update_position(id, |p| {
            p.picks = picks;
            Ok(())
        });
        assert!(r.is_err(), "{n}");
        assert_eq!(job, before, "{n}");
    }
    let text = serde_json::to_string(&job).unwrap();
    assert_eq!(serde_json::from_str::<Job>(&text).unwrap(), job);
    let mut bare = Job::new("J", "demo");
    bare.add_position(window(1200.0, 1400.0)).unwrap();
    assert!(!serde_json::to_string(&bare).unwrap().contains("picks"));
    assert!(serde_json::from_str::<KitPick>(r#"{"kit": "K", "group": "G", "extra": 1}"#).is_err());
}

/// A position's kit swaps name a kit and what it takes instead, each kit once, within the cap; a
/// job file without them reads, and one with them writes them back.
#[test]
fn kit_swaps_are_validated() {
    let mut job = Job::new("J", "demo");
    let id = job.add_position(window(1200.0, 1400.0)).unwrap();
    let swap = |kit: &str, with: &str| KitSwap { kit: kit.into(), with: with.into() };
    let fine = vec![swap("K-TT", "K-TTC"), swap("K-AR", "K-AR2")];
    job.update_position(id, |p| {
        p.swaps = fine.clone();
        Ok(())
    })
    .unwrap();
    let before = job.clone();
    let long = "x".repeat(limits::MAX_TEXT + 1);
    let broken = [
        vec![swap(" ", "K-TTC")],
        vec![swap("K-TT", "")],
        vec![swap("K-TT", &long)],
        vec![swap("K-TT", "K-TTC"), swap("K-TT", "K-TT2")],
        (0..=MAX_KIT_PICKS).map(|n| swap(&n.to_string(), "K")).collect(),
    ];
    for (n, swaps) in broken.into_iter().enumerate() {
        let r = job.update_position(id, |p| {
            p.swaps = swaps;
            Ok(())
        });
        assert!(r.is_err(), "{n}");
        assert_eq!(job, before, "{n}");
    }
    let text = serde_json::to_string(&job).unwrap();
    assert!(text.contains(r#""swaps":[{"kit":"K-TT","with":"K-TTC"}"#), "{text}");
    assert_eq!(serde_json::from_str::<Job>(&text).unwrap(), job);
    let mut bare = Job::new("J", "demo");
    bare.add_position(window(1200.0, 1400.0)).unwrap();
    assert!(!serde_json::to_string(&bare).unwrap().contains("swaps"));
    assert!(serde_json::from_str::<KitSwap>(r#"{"kit": "K", "with": "L", "extra": 1}"#).is_err());
}

#[test]
fn json_round_trips_and_hostile_jobs_are_rejected() {
    let mut job = Job::new("2026-001", "demo");
    job.customer.name = "Synthetic Customer".into();
    job.date = chrono::NaiveDate::from_ymd_opt(2026, 11, 14);
    job.status = JobStatus::Estimate;
    let id = job.add_position(window(1200.0, 1400.0)).unwrap();
    job.update_position(id, |p| {
        p.style = two_light();
        Ok(())
    })
    .unwrap();
    let text = serde_json::to_string(&job).unwrap();
    let back: Job = serde_json::from_str(&text).unwrap();
    assert_eq!(back, job);
    back.validate().unwrap();

    let mut dup = job.clone();
    let first = dup.positions[0].clone();
    dup.positions.push_back(first);
    assert!(dup.validate().is_err());
    let mut neg = job.clone();
    neg.pricing.vat_pct = -1.0;
    assert!(neg.validate().is_err());
    let mut kerf = job.clone();
    kerf.cutting.kerf = f64::INFINITY;
    assert!(kerf.validate().is_err());
    let mut long = job;
    long.notes = "x".repeat(limits::MAX_TEXT + 1);
    assert!(long.validate().is_err());

    // A split with no parts parses but neither validates nor lays out.
    let empty = r#"{"width":1000,"height":1000,"root":{"split":{"dir":"vertical","parts":[]}}}"#;
    let s: Style = serde_json::from_str(empty).unwrap();
    assert!(s.validate().is_err());
    assert!(s.layout().is_err());
    for junk in [r#"{"width":1000}"#, r#"{"width":"x","height":1,"root":"light"}"#, r#"{"width":1,"height":1,"root":{"leaf":{}}}"#] {
        assert!(serde_json::from_str::<Style>(junk).is_err(), "{junk}");
    }
    assert_eq!(JobStatus::parse("in_production"), Some(JobStatus::InProduction));
    assert_eq!(JobStatus::parse("lost"), None);
}

/// A position's optional kits are named once each, within the cap; a job file without them reads,
/// and one with them writes them back.
#[test]
fn optional_kits_are_validated() {
    let mut job = Job::new("J", "demo");
    let id = job.add_position(window(1200.0, 1400.0)).unwrap();
    job.update_position(id, |p| {
        p.optional_kits = vec!["K-RC2".into(), "K-DRP".into()];
        Ok(())
    })
    .unwrap();
    let before = job.clone();
    let broken = [
        vec![" ".to_string()],
        vec!["x".repeat(limits::MAX_TEXT + 1)],
        vec!["K-RC2".into(), "K-RC2".into()],
        (0..=MAX_KIT_PICKS).map(|n| n.to_string()).collect(),
    ];
    for (n, kits) in broken.into_iter().enumerate() {
        let r = job.update_position(id, |p| {
            p.optional_kits = kits;
            Ok(())
        });
        assert!(r.is_err(), "{n}");
        assert_eq!(job, before, "{n}");
    }
    let text = serde_json::to_string(&job).unwrap();
    assert!(text.contains(r#""optional_kits":["K-RC2","K-DRP"]"#), "{text}");
    assert_eq!(serde_json::from_str::<Job>(&text).unwrap(), job);
    let mut bare = Job::new("J", "demo");
    bare.add_position(window(1200.0, 1400.0)).unwrap();
    assert!(!serde_json::to_string(&bare).unwrap().contains("optional_kits"));
}

#[test]
fn an_items_hardware_set_and_handle_height_are_validated() {
    let mut job = Job::new("J", "demo");
    let id = job.add_position(window(1200.0, 1400.0)).unwrap();
    let bare = serde_json::to_string(&job).unwrap();
    assert!(!bare.contains("hardware") && !bare.contains("handle"), "an item without them is written as before: {bare}");
    job.update_position(id, |p| {
        p.hardware = "HW-TT".into();
        p.handle = 500.0;
        Ok(())
    })
    .unwrap();
    let before = job.clone();
    let broken: [fn(&mut super::Position); 5] = [
        |p| p.hardware = "x".repeat(limits::MAX_TEXT + 1),
        |p| p.handle = -1.0,
        |p| p.handle = f64::NAN,
        |p| p.handle = f64::INFINITY,
        |p| p.handle = limits::MAX_LENGTH_MM + 1.0,
    ];
    for (n, f) in broken.into_iter().enumerate() {
        let r = job.update_position(id, |p| {
            f(p);
            Ok(())
        });
        assert!(r.is_err(), "{n}");
        assert_eq!(job, before, "{n}");
    }
    let text = serde_json::to_string(&job).unwrap();
    assert!(text.contains(r#""hardware":"HW-TT""#) && text.contains(r#""handle":500.0"#), "{text}");
    assert_eq!(serde_json::from_str::<Job>(&text).unwrap(), job);
    // An older job has neither: none and each kit's own.
    let old: Job = serde_json::from_str(&bare).unwrap();
    assert_eq!((old.positions[0].hardware.as_str(), old.positions[0].handle), ("", 0.0));
}

/// Two side-by-side lights made two leaves meeting with no mullion: the leaves are hinged on their
/// outer sides, the divider says where they meet, and edits that would break the pair are refused.
#[test]
fn two_leaves_meet_without_a_mullion() {
    let mut s = Style::new(1400.0, 1500.0);
    s.set_opening(&CellPath::root(), Opening::TiltTurn { hinge: Hand::Left }).unwrap();
    s.split(&CellPath::root(), Dir::Vertical, 2).unwrap();
    let zt = Meeting { kind: MeetingKind::Rebated, main: Hand::Right };
    s.set_meeting(&CellPath::root(), Some(zt)).unwrap();
    assert_eq!(s.light(&p("0")).unwrap().opening, Opening::TiltTurn { hinge: Hand::Left });
    assert_eq!(s.light(&p("1")).unwrap().opening, Opening::TiltTurn { hinge: Hand::Right }, "the right leaf is hinged on the right");
    let layout = s.layout().unwrap();
    assert_eq!(layout.dividers.len(), 1);
    assert_eq!(layout.dividers[0].meeting, Some(zt));
    assert_eq!(layout.dividers[0].at, 700.0);

    // The file says so, and an older one without it reads as a mullion.
    let json = serde_json::to_string(&s).unwrap();
    assert!(json.contains(r#""meeting":{"kind":"rebated","main":"right"}"#), "{json}");
    assert_eq!(serde_json::from_str::<Style>(&json).unwrap(), s);
    let old = json.replace(r#","meeting":{"kind":"rebated","main":"right"}"#, "");
    assert!(!old.contains("meeting"), "{old}");
    assert_eq!(serde_json::from_str::<Style>(&old).unwrap().layout().unwrap().dividers[0].meeting, None);
    let main_left = json.replace(r#""main":"right""#, r#""main":"left""#);
    let left: Style = serde_json::from_str(&main_left).unwrap();
    assert_eq!(left.layout().unwrap().dividers[0].meeting, Some(Meeting { kind: MeetingKind::Rebated, main: Hand::Left }));
    let defaulted = json.replace(r#","main":"right""#, "");
    assert_eq!(serde_json::from_str::<Style>(&defaulted).unwrap(), s, "the main leaf is the right one by default");

    // A leaf that no longer opens on its outer side, a window beside a door, one opening out and
    // one in, a leaf split again: each refused, and the style left as it was.
    let before = s.clone();
    assert!(s.set_opening(&p("1"), Opening::Fixed).is_err());
    assert!(s.set_opening(&p("1"), Opening::Hopper).is_err());
    assert!(s.set_opening(&p("1"), Opening::Casement { hinge: Hand::Left, outward: false }).is_err());
    assert!(s.set_opening(&p("1"), Opening::Door { hinge: Hand::Right, outward: false }).is_err());
    assert!(s.set_opening(&p("1"), Opening::Casement { hinge: Hand::Right, outward: true }).is_err());
    assert!(s.split(&p("1"), Dir::Horizontal, 2).is_err());
    assert_eq!(s, before);
    // Casement and tilt-turn leaves pair, and two doors opening out do.
    s.set_opening(&p("0"), Opening::Casement { hinge: Hand::Left, outward: false }).unwrap();
    let mut doors = s.clone();
    doors.set_meeting(&CellPath::root(), None).unwrap();
    doors.set_opening(&p("0"), Opening::Door { hinge: Hand::Right, outward: true }).unwrap();
    doors.set_opening(&p("1"), Opening::Door { hinge: Hand::Right, outward: true }).unwrap();
    doors.set_meeting(&CellPath::root(), Some(Meeting { kind: MeetingKind::Cover, main: Hand::Left })).unwrap();
    assert_eq!(doors.light(&p("0")).unwrap().opening, Opening::Door { hinge: Hand::Left, outward: true });

    // Only a vertical split of two lights takes it.
    let mut stacked = Style::new(1400.0, 1500.0);
    stacked.set_opening(&CellPath::root(), Opening::Casement { hinge: Hand::Left, outward: false }).unwrap();
    stacked.split(&CellPath::root(), Dir::Horizontal, 2).unwrap();
    let e = stacked.set_meeting(&CellPath::root(), Some(zt)).unwrap_err();
    assert!(e.to_string().contains("vertical"), "{e}");
    let mut three = Style::new(1800.0, 1500.0);
    three.set_opening(&CellPath::root(), Opening::Casement { hinge: Hand::Left, outward: false }).unwrap();
    three.split(&CellPath::root(), Dir::Vertical, 3).unwrap();
    assert!(three.set_meeting(&CellPath::root(), Some(zt)).is_err());
    let mut fixed = Style::new(1400.0, 1500.0);
    fixed.split(&CellPath::root(), Dir::Vertical, 2).unwrap();
    let e = fixed.set_meeting(&CellPath::root(), Some(zt)).unwrap_err();
    assert!(e.to_string().contains("side hinges"), "{e}");
    assert!(fixed.set_meeting(&p("0"), Some(zt)).is_err(), "a light is not a split");

    // Merged, the leaves are one light again and the meeting goes with the split.
    s.merge(&CellPath::root()).unwrap();
    assert!(s.layout().unwrap().dividers.is_empty());
    s.split(&CellPath::root(), Dir::Vertical, 2).unwrap();
    assert_eq!(s.layout().unwrap().dividers[0].meeting, None);
}

/// Define profiles: a code on a frame side, a sash side or a divider, all four sides or every
/// divider at once, and "" back to the series' default; the file keeps only what was chosen.
#[test]
fn pieces_take_the_profiles_chosen_for_them() {
    let mut s = Style::new(1800.0, 1400.0);
    let plain = serde_json::to_string(&s).unwrap();
    s.split(&CellPath::root(), Dir::Vertical, 3).unwrap();
    s.set_opening(&p("1"), Opening::Casement { hinge: Hand::Left, outward: false }).unwrap();
    s.define_profile(&PieceRef::Frame(Some(Side::Bottom)), " SILL ").unwrap();
    assert_eq!((s.frame.get(Side::Bottom), s.frame.get(Side::Top)), ("SILL", ""));
    s.define_profile(&PieceRef::Frame(None), "F2").unwrap();
    assert!(Side::ALL.iter().all(|d| s.frame.get(*d) == "F2"));
    s.define_profile(&PieceRef::Sash(p("1"), Some(Side::Left)), "S2").unwrap();
    assert_eq!(s.light(&p("1")).unwrap().sash.get(Side::Left), "S2");
    s.define_profile(&PieceRef::Divider(CellPath::root(), Some(1)), "M2").unwrap();
    assert_eq!(s.layout().unwrap().dividers.iter().map(|d| d.profile.as_str()).collect::<Vec<_>>(), ["", "M2"]);
    s.define_profile(&PieceRef::Divider(CellPath::root(), None), "M3").unwrap();
    assert!(s.layout().unwrap().dividers.iter().all(|d| d.profile == "M3"));
    // A copy of a light keeps its sash's profiles.
    s.split(&p("1"), Dir::Horizontal, 2).unwrap();
    assert_eq!(s.light(&p("1.1")).unwrap().sash.get(Side::Left), "S2");
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<Style>(&json).unwrap(), s);

    // Refused, and the style left as it was: a sash on a split, dividers on a light, a divider the
    // split doesn't have, a code too long.
    let before = s.clone();
    assert!(s.define_profile(&PieceRef::Sash(p("1"), None), "S").is_err());
    assert!(s.define_profile(&PieceRef::Divider(p("0"), None), "M").is_err());
    let e = s.define_profile(&PieceRef::Divider(CellPath::root(), Some(2)), "M").unwrap_err();
    assert!(e.to_string().contains("has 2 dividers"), "{e}");
    assert!(s.define_profile(&PieceRef::Frame(None), &"x".repeat(limits::MAX_TEXT + 1)).is_err());
    assert!(s.define_profile(&PieceRef::Sash(p("9"), None), "S").is_err());
    assert_eq!(s, before);
    // A file whose split lists more profiles than it has dividers is refused.
    let hostile = json.replace(r#""profiles":["M3","M3"]"#, r#""profiles":["M3","M3","M3"]"#);
    assert_ne!(hostile, json);
    assert!(serde_json::from_str::<Style>(&hostile).unwrap().validate().is_err());

    // "" is the series' default again, and a style with nothing chosen writes as before.
    s.merge(&p("1")).unwrap();
    s.define_profile(&PieceRef::Frame(None), "").unwrap();
    s.define_profile(&PieceRef::Divider(CellPath::root(), None), "").unwrap();
    s.merge(&CellPath::root()).unwrap();
    s.define_profile(&PieceRef::Sash(CellPath::root(), None), "").unwrap();
    let mut fresh = Style::new(1800.0, 1400.0);
    fresh.set_opening(&CellPath::root(), s.light(&CellPath::root()).unwrap().opening).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), serde_json::to_string(&fresh).unwrap());
    assert!(!plain.contains("profiles") && !plain.contains("sash") && !plain.contains("frame"), "{plain}");
}
