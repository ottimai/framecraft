use framecraft_catalog::{Catalog, FinishPrice, Role, demo70};
use framecraft_doc::{CellPath, Dir, Hand, Job, Meeting, NewPosition, Opening, PieceRef, Pricing, ProfileBasis};
use framecraft_geom::{MeetingKind, Rect, Side, limits};

use super::{CalcError, Cascade, bom, calc_job, cascade, mm1, money, uw};

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[track_caller]
fn assert_close(a: f64, b: f64) {
    assert!(close(a, b, 1e-9), "{a} ≠ {b}");
}

#[track_caller]
fn assert_rect(r: Rect, x0: f64, y0: f64, x1: f64, y1: f64) {
    assert!(close(r.x0, x0, 1e-9) && close(r.y0, y0, 1e-9) && close(r.x1, x1, 1e-9) && close(r.y1, y1, 1e-9), "{r:?} ≠ ({x0}, {y0}) – ({x1}, {y1})");
}

fn p(s: &str) -> CellPath {
    CellPath::parse(s).unwrap()
}

fn window(width: f64, height: f64, qty: u32) -> NewPosition {
    NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width, height, qty }
}

/// The hand-checked window: 1200 × 1400 in Demo 70, split into two equal lights by a mullion, the
/// left one fixed and the right one a casement hinged on the right, in white with 24 mm glass.
fn two_light_job(qty: u32) -> Job {
    let mut job = Job::new("J1", "demo");
    let id = job.add_position(window(1200.0, 1400.0, qty)).unwrap();
    job.update_position(id, |pos| {
        pos.style.split(&CellPath::root(), Dir::Vertical, 2)?;
        pos.style.set_opening(&p("1"), Opening::Casement { hinge: Hand::Right, outward: false })
    })
    .unwrap();
    job
}

fn cat() -> Catalog {
    demo70().unwrap()
}

#[test]
fn hand_checked_members_and_lights() {
    let job = two_light_job(1);
    let b = bom(job.positions.front().unwrap(), &cat()).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);

    // Frame: 50 mm face, mitred: each side cut at its outer length, 45° at both ends.
    let frame: Vec<f64> = b.members.iter().filter(|m| m.role == Role::Frame).map(|m| m.length).collect();
    assert_eq!(frame, [1200.0, 1400.0, 1200.0, 1400.0]);
    assert!(b.members.iter().filter(|m| m.role == Role::Frame).all(|m| m.angles == [45.0, 45.0]));

    // Mullion: 80 mm face on the 600 axis, from the frame's inner face to the frame's inner face.
    let mullion: Vec<_> = b.members.iter().filter(|m| m.role == Role::Mullion).collect();
    assert_eq!(mullion.len(), 1);
    assert_eq!(mullion[0].length, 1300.0);
    assert_eq!(mullion[0].angles, [90.0, 90.0]);
    assert_eq!(mullion[0].outline[0].x, 560.0);
    assert_eq!(mullion[0].outline[2].x, 640.0);
    assert_eq!(mullion[0].outline[0].y, 50.0);
    assert_eq!(mullion[0].outline[2].y, 1350.0);

    // Left light: the opening between frame and mullion is 510 × 1300; the fixed pane goes 14 mm
    // into each member around it: 538 × 1328.
    let fixed = &b.lights[0];
    assert_eq!(fixed.opening, Opening::Fixed);
    assert_rect(fixed.rect, 50.0, 50.0, 560.0, 1350.0);
    assert_eq!(fixed.sash, None);
    assert_rect(fixed.visible, 50.0, 50.0, 560.0, 1350.0);
    assert_rect(fixed.pane, 36.0, 36.0, 574.0, 1364.0);
    assert_eq!(fixed.bead, "D70-B24");

    // Right light: the sash overlaps the opening by 8 mm all round (526 × 1316); inside its 60 mm
    // face 406 × 1196 is glass, and the pane bites 14 mm into the sash: 434 × 1224.
    let sash = &b.lights[1];
    assert_rect(sash.rect, 640.0, 50.0, 1150.0, 1350.0);
    assert_rect(sash.sash.unwrap(), 632.0, 42.0, 1158.0, 1358.0);
    assert_rect(sash.visible, 692.0, 102.0, 1098.0, 1298.0);
    assert_rect(sash.pane, 678.0, 88.0, 1112.0, 1312.0);
    let sash_members: Vec<f64> = b.members.iter().filter(|m| m.role == Role::Sash).map(|m| m.length).collect();
    assert_eq!(sash_members, [526.0, 1316.0, 526.0, 1316.0]);
}

#[test]
fn a_z_frames_wing_lies_outside_the_window() {
    let job = two_light_job(1);
    let mut cat = cat();
    // A Z frame 72 wide whose wing laps the wall 22 outside the window: it takes 50 from the
    // window, as the hand-checked window's 50 mm L frame does.
    let frame = cat.series[0].profiles.iter_mut().find(|p| p.code == "D70-100").unwrap();
    (frame.face, frame.wing) = (72.0, 22.0);
    cat.validate().unwrap();
    let b = bom(job.positions.front().unwrap(), &cat).unwrap();
    // The frame is cut round the window grown by the wings: 1244 × 1444, mitred.
    let frame: Vec<_> = b.members.iter().filter(|m| m.role == Role::Frame).collect();
    assert_eq!(frame.iter().map(|m| m.length).collect::<Vec<_>>(), [1244.0, 1444.0, 1244.0, 1444.0]);
    assert_eq!((frame[0].outline[0].x, frame[0].outline[0].y, frame[0].outline[3].y), (-22.0, -22.0, 50.0));
    // Inside, the window is the hand-checked one: the same mullion, lights, sash and glass.
    let mullion = b.members.iter().find(|m| m.role == Role::Mullion).unwrap();
    assert_eq!((mullion.length, mullion.outline[0].y, mullion.outline[2].y), (1300.0, 50.0, 1350.0));
    assert_rect(b.lights[0].rect, 50.0, 50.0, 560.0, 1350.0);
    assert_rect(b.lights[0].pane, 36.0, 36.0, 574.0, 1364.0);
    assert_rect(b.lights[1].sash.unwrap(), 632.0, 42.0, 1158.0, 1358.0);
    assert_rect(b.lights[1].pane, 678.0, 88.0, 1112.0, 1312.0);
    // The window's size is still what the frame's rules and the thermal area are measured on.
    assert_close(b.thermal.area, 1.2 * 1.4);
    // A wing as wide as the frame leaves it nothing inside the window.
    let mut cat = cat.clone();
    cat.series[0].profiles.iter_mut().find(|p| p.code == "D70-100").unwrap().wing = 72.0;
    assert!(cat.validate().unwrap_err().to_string().contains("wing must be smaller than the face"));
}

#[test]
fn a_flush_sash_is_cut_smaller_than_its_light() {
    let job = two_light_job(1);
    let mut cat = cat();
    cat.series[0].profiles.iter_mut().find(|p| p.code == "D70-200").unwrap().overlap = -3.0;
    cat.validate().unwrap();
    let b = bom(job.positions.front().unwrap(), &cat).unwrap();
    // The light is 510 × 1300; a sash with a negative overlap stops 3 mm short of it all round.
    let sash = &b.lights[1];
    assert_rect(sash.sash.unwrap(), 643.0, 53.0, 1147.0, 1347.0);
    let sash_members: Vec<f64> = b.members.iter().filter(|m| m.role == Role::Sash).map(|m| m.length).collect();
    assert_eq!(sash_members, [504.0, 1294.0, 504.0, 1294.0]);
}

#[test]
fn glass_set_back_from_its_members_is_smaller_than_its_light() {
    let job = two_light_job(1);
    let mut cat = cat();
    for p in cat.series[0].profiles.iter_mut().filter(|p| ["D70-100", "D70-200", "D70-300"].contains(&p.code.as_str())) {
        p.glass_bite = -7.0;
    }
    cat.validate().unwrap();
    let b = bom(job.positions.front().unwrap(), &cat).unwrap();
    // The fixed light is 510 × 1300 and its glass stops 7 mm short of the frame and the mullion
    // all round: 496 × 1286. The sash's 406 × 1196 glass space takes 392 × 1182.
    assert_rect(b.lights[0].pane, 57.0, 57.0, 553.0, 1343.0);
    assert_rect(b.lights[1].visible, 692.0, 102.0, 1098.0, 1298.0);
    assert_rect(b.lights[1].pane, 699.0, 109.0, 1091.0, 1291.0);
    // The beads still go round the light and the sash's glass space.
    let mut beads: Vec<f64> = b.members.iter().filter(|m| m.role == Role::Bead).map(|m| m.length).collect();
    beads.sort_by(f64::total_cmp);
    assert_eq!(beads, [406.0, 406.0, 510.0, 510.0, 1196.0, 1196.0, 1300.0, 1300.0]);
    // Set back further than half the light: an error, never a pane of no size.
    for code in ["D70-100", "D70-200"] {
        let mut cat = cat.clone();
        for p in cat.series[0].profiles.iter_mut().filter(|p| p.code == code || p.code == "D70-300") {
            p.glass_bite = -200.0;
        }
        let mut job = Job::new("J1", "demo");
        let id = job.add_position(window(900.0, 1400.0, 1)).unwrap();
        job.update_position(id, |pos| {
            pos.style.split(&CellPath::root(), Dir::Vertical, 2)?;
            pos.style.set_opening(&p("1"), Opening::Casement { hinge: Hand::Right, outward: false })
        })
        .unwrap();
        let err = bom(job.positions.front().unwrap(), &cat).unwrap_err().to_string();
        assert!(err.contains("too small for its glass"), "{code}: {err}");
    }
}

#[test]
fn each_light_takes_the_bead_for_its_holders_rebate() {
    use framecraft_catalog::BeadRule;
    let job = two_light_job(1);
    let mut cat = cat();
    let s = &mut cat.series[0];
    // The frame and mullion have a 30 mm rebate, the sash a 40 mm one; 24 mm glass takes B24 in
    // the one, B28 in the other.
    let rule = |profile: &str, rebate: f64| BeadRule {
        min: 22.0,
        max: 26.0,
        profile: profile.into(),
        rebate,
        family: String::new(),
        bottom: String::new(),
        items: Vec::new(),
    };
    s.beads = vec![rule("D70-B24", 30.0), rule("D70-B28", 40.0)];
    for p in s.profiles.iter_mut() {
        match p.code.as_str() {
            "D70-100" | "D70-300" => (p.rebate, p.glass_bite) = (30.0, -7.0),
            "D70-200" => (p.rebate, p.glass_bite) = (40.0, -5.0),
            _ => {}
        }
    }
    cat.validate().unwrap();
    let b = bom(job.positions.front().unwrap(), &cat).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let beads: Vec<&str> = b.lights.iter().map(|l| l.bead.as_str()).collect();
    assert_eq!(beads, ["D70-B24", "D70-B28"]);
    // The fixed light's glass stops 7 mm short of the frame and the mullion, the sash's 5 mm short
    // of the sash.
    assert_rect(b.lights[0].pane, 57.0, 57.0, 553.0, 1343.0);
    assert_rect(b.lights[1].visible, 692.0, 102.0, 1098.0, 1298.0);
    assert_rect(b.lights[1].pane, 697.0, 107.0, 1093.0, 1293.0);
    let mut members: Vec<(&str, f64)> = b.members.iter().filter(|m| m.role == Role::Bead).map(|m| (m.profile.as_str(), m.length)).collect();
    members.sort_by(|a, b| a.0.cmp(b.0).then(a.1.total_cmp(&b.1)));
    assert_eq!(
        members,
        [
            ("D70-B24", 510.0),
            ("D70-B24", 510.0),
            ("D70-B24", 1300.0),
            ("D70-B24", 1300.0),
            ("D70-B28", 406.0),
            ("D70-B28", 406.0),
            ("D70-B28", 1196.0),
            ("D70-B28", 1196.0)
        ]
    );
}

#[test]
fn the_glass_sits_where_its_bead_seats_that_glass() {
    use framecraft_catalog::{BeadPlace, BeadRule, GlassSeat};
    let job = two_light_job(1);
    let mut cat = cat();
    let thickness = cat.glass.first().unwrap().thickness;
    let s = &mut cat.series[0];
    let rule = |profile: &str, rebate: f64| BeadRule {
        min: thickness - 2.0,
        max: thickness + 2.0,
        profile: profile.into(),
        rebate,
        family: String::new(),
        bottom: String::new(),
        items: Vec::new(),
    };
    s.beads = vec![rule("D70-B24", 30.0), rule("D70-B28", 40.0)];
    let at = |bead: &str, at: f64| vec![BeadPlace { bead: bead.into(), at }];
    let seats = |seat: f64| {
        vec![GlassSeat { glass: "OTHER".into(), thickness: thickness + 8.0, seat: -1.0 }, GlassSeat { glass: "G".into(), thickness, seat }]
    };
    for p in s.profiles.iter_mut() {
        match p.code.as_str() {
            // The frame's bead starts 17 in front of its start line and seats this glass 12
            // further back: the glass stops 5 short. The mullion's nodes say nothing: its bite.
            "D70-100" => (p.rebate, p.glass_bite, p.bead_places) = (30.0, -7.0, at("D70-B24", 17.0)),
            "D70-300" => (p.rebate, p.glass_bite) = (30.0, -7.0),
            // The sash: 12 − 10, 2 short.
            "D70-200" => (p.rebate, p.glass_bite, p.bead_places) = (40.0, -5.0, at("D70-B28", 12.0)),
            "D70-B24" => p.glass_seats = seats(-12.0),
            "D70-B28" => p.glass_seats = seats(-10.0),
            _ => {}
        }
    }
    cat.validate().unwrap();
    let b = bom(job.positions.front().unwrap(), &cat).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    // The fixed light (50..560 × 50..1350): 5 in from the frame, 7 from the mullion.
    assert_rect(b.lights[0].pane, 55.0, 55.0, 553.0, 1345.0);
    // The sash's glass space 692..1098 × 102..1298: 2 in all round.
    assert_rect(b.lights[1].pane, 694.0, 104.0, 1096.0, 1296.0);
    // A glass no seat is near takes the bites again.
    for p in cat.series[0].profiles.iter_mut().filter(|p| p.code.starts_with("D70-B")) {
        p.glass_seats.retain(|g| g.glass == "OTHER");
    }
    let b = bom(job.positions.front().unwrap(), &cat).unwrap();
    assert_rect(b.lights[0].pane, 57.0, 57.0, 553.0, 1343.0);
    assert_rect(b.lights[1].pane, 697.0, 107.0, 1093.0, 1293.0);
}

/// A bead family whose bottom bead differs (the incumbent's three-plus-one glazing rows): each side
/// of the light takes its own bead, and its glass sits where that side's bead seats it. A bead
/// chosen for a side wins over the family's.
#[test]
fn each_side_of_a_light_takes_its_own_bead_and_sits_where_it_seats_the_glass() {
    use framecraft_catalog::{BeadPlace, BeadRule, GlassSeat};
    use framecraft_geom::Side;
    let mut job = two_light_job(1);
    let mut cat = cat();
    let thickness = cat.glass.first().unwrap().thickness;
    let s = &mut cat.series[0];
    let rule = |family: &str, profile: &str, bottom: &str| BeadRule {
        min: thickness - 2.0,
        max: thickness + 2.0,
        profile: profile.into(),
        rebate: 0.0,
        family: family.into(),
        bottom: bottom.into(),
        items: Vec::new(),
    };
    s.beads = vec![rule("Plain", "D70-B28", ""), rule("Clip 3+1", "D70-B28", "D70-B24")];
    let seat = |seat: f64| vec![GlassSeat { glass: "G".into(), thickness, seat }];
    for p in s.profiles.iter_mut() {
        match p.code.as_str() {
            // The sash holds B28 12 in front of its start line, B24 17: B28 seats this glass 10
            // further back (2 short of the start line), B24 12 (5 short).
            "D70-200" => {
                (p.glass_bite, p.bead_places) =
                    (-5.0, vec![BeadPlace { bead: "D70-B28".into(), at: 12.0 }, BeadPlace { bead: "D70-B24".into(), at: 17.0 }])
            }
            "D70-B28" => p.glass_seats = seat(-10.0),
            "D70-B24" => p.glass_seats = seat(-12.0),
            _ => {}
        }
    }
    cat.validate().unwrap();
    let id = job.positions.front().unwrap().id;
    let set = |job: &mut Job, f: &dyn Fn(&mut framecraft_doc::Light)| {
        job.update_position(id, |pos| {
            let mut light = pos.style.light(&p("1"))?.clone();
            f(&mut light);
            pos.style.set_light(&p("1"), light)
        })
        .unwrap();
    };
    let beads = |b: &crate::Bom| -> Vec<(Side, String)> {
        b.members.iter().filter(|m| m.role == Role::Bead && m.light == Some(p("1"))).map(|m| (m.side.unwrap(), m.profile.clone())).collect()
    };
    // No family: the first, B28 all round, 2 short on every side of 692..1098 × 102..1298.
    let b = bom(job.positions.front().unwrap(), &cat).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    assert_rect(b.lights[1].pane, 694.0, 104.0, 1096.0, 1296.0);
    assert!(beads(&b).iter().all(|(_, code)| code == "D70-B28"), "{:?}", beads(&b));
    // The clipped family: B24 at the bottom, where the glass stops 5 short.
    set(&mut job, &|l| l.bead_family = "clip 3+1".into());
    let b = bom(job.positions.front().unwrap(), &cat).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    assert_rect(b.lights[1].pane, 694.0, 104.0, 1096.0, 1293.0);
    let got = beads(&b);
    assert!(got.contains(&(Side::Bottom, "D70-B24".into())) && got.iter().filter(|(_, c)| c == "D70-B28").count() == 3, "{got:?}");
    assert_eq!(b.lights[1].bead, "D70-B28", "the light's bead is its top one");
    // B32 chosen on the left: no place for it on the sash, so the sash's bite (5 short) there.
    set(&mut job, &|l| l.beads.set(Side::Left, "D70-B32".into()));
    let b = bom(job.positions.front().unwrap(), &cat).unwrap();
    assert_rect(b.lights[1].pane, 697.0, 104.0, 1096.0, 1293.0);
    assert!(beads(&b).contains(&(Side::Left, "D70-B32".into())));
    // A family the series lacks: the first holding the glass, warned.
    set(&mut job, &|l| {
        l.bead_family = "Square".into();
        l.beads = Default::default();
    });
    let b = bom(job.positions.front().unwrap(), &cat).unwrap();
    assert_rect(b.lights[1].pane, 694.0, 104.0, 1096.0, 1296.0);
    assert!(b.warnings.iter().any(|w| w.contains("no bead of family `Square`")), "{:?}", b.warnings);
}

#[test]
fn each_light_takes_its_glazings_gaskets_round_its_glass_and_its_corner_pieces() {
    use framecraft_catalog::KitItem;
    let job = two_light_job(2);
    let mut cat = cat();
    let before = bom(job.positions.front().unwrap(), &cat).unwrap();
    for b in &mut cat.series[0].beads {
        b.items = vec![KitItem::length("A-GSG", 1.0, 2.0, 2.0), KitItem::each("A-CLF", 4.0)];
    }
    cat.validate().unwrap();
    let after = bom(job.positions.front().unwrap(), &cat).unwrap();
    let qty = |b: &crate::Bom, code: &str| b.accessories.iter().find(|l| l.code == code).map_or(0.0, |l| l.qty);
    // Two windows, each with a fixed light and a sash light: a gasket round each glass and four
    // corners per light.
    let round: f64 = after.lights.iter().map(|l| 2.0 * (l.pane.width() + l.pane.height()) / 1000.0).sum();
    assert_eq!(after.lights.len(), 2);
    assert!((qty(&after, "A-GSG") - qty(&before, "A-GSG") - 2.0 * round).abs() < 1e-9, "{} {}", qty(&after, "A-GSG"), qty(&before, "A-GSG"));
    assert_eq!(qty(&after, "A-CLF") - qty(&before, "A-CLF"), 2.0 * 2.0 * 4.0);
    assert_eq!(after.lights.iter().map(|l| l.pane).collect::<Vec<_>>(), before.lights.iter().map(|l| l.pane).collect::<Vec<_>>());
}

#[test]
fn hand_checked_cutting_list_glass_and_hardware() {
    let job = two_light_job(1);
    let b = bom(job.positions.front().unwrap(), &cat()).unwrap();
    let cuts: Vec<(&str, f64, [f64; 2], u64)> = b.cuts.iter().map(|c| (c.profile.as_str(), c.length, c.angles, c.qty)).collect();
    assert_eq!(
        cuts,
        [
            ("D70-100", 1400.0, [45.0, 45.0], 2),
            ("D70-100", 1200.0, [45.0, 45.0], 2),
            ("D70-300", 1300.0, [90.0, 90.0], 1),
            ("D70-200", 1316.0, [45.0, 45.0], 2),
            ("D70-200", 526.0, [45.0, 45.0], 2),
            ("D70-B24", 1300.0, [45.0, 45.0], 2),
            ("D70-B24", 1196.0, [45.0, 45.0], 2),
            ("D70-B24", 510.0, [45.0, 45.0], 2),
            ("D70-B24", 406.0, [45.0, 45.0], 2),
        ]
    );

    let glass: Vec<(f64, f64, u64)> = b.glass.iter().map(|g| (g.width, g.height, g.qty)).collect();
    assert_eq!(glass, [(434.0, 1224.0, 1), (538.0, 1328.0, 1)]);
    assert_close(b.glass[0].price, 0.434 * 1.224 * 38.0);
    assert_close(b.glass[1].price, 0.538 * 1.328 * 38.0);

    let acc = |code: &str| b.accessories.iter().find(|a| a.code == code).map_or(0.0, |a| a.qty);
    for (code, n) in [("A-CLF", 4.0), ("A-DRN", 2.0), ("A-MCN", 2.0), ("A-CLS", 4.0), ("A-HNG", 3.0), ("A-HDL", 1.0), ("A-TTG", 0.0), ("A-STY", 0.0)]
    {
        assert_close(acc(code), n);
    }
    // Two gaskets round each pane: 2 × (3.732 + 3.316) m. One weatherstrip round the sash.
    assert_close(acc("A-GSG"), 14.096);
    assert_close(acc("A-GSW"), 3.684);

    // Net profile: frame 5.2 m, mullion 1.3 m, sash 3.684 m, beads 6.824 m.
    let codes: Vec<&str> = b.profiles.iter().map(|u| u.profile.as_str()).collect();
    assert_eq!(codes, ["D70-100", "D70-300", "D70-200", "D70-B24"]);
    for (u, metres) in b.profiles.iter().zip([5.2, 1.3, 3.684, 6.824]) {
        assert_close(u.metres, metres);
    }
    let kg: f64 = b.profiles.iter().map(|u| u.kg).sum();
    assert_close(kg, 5.2 * 1.42 + 1.3 * 1.88 + 3.684 * 1.65 + 6.824 * 0.21);
    assert_close(kg, 17.33964);
    assert_close(b.weight, 17.33964 + (0.538 * 1.328 + 0.434 * 1.224) * 20.0);
}

#[test]
fn hand_checked_uw() {
    let job = two_light_job(1);
    let t = bom(job.positions.front().unwrap(), &cat()).unwrap().thermal;
    assert_close(t.area, 1.68);
    assert_close(t.ag, 0.663 + 0.485576);
    assert_close(t.af, 1.68 - 1.148576);
    assert_close(t.lg, 6.824);
    assert_close(t.ug, 1.1);
    assert_close(t.psi, 0.04);
    assert_close(t.uw, (1.148576 * 1.1 + 0.531424 * 2.8 + 6.824 * 0.04) / 1.68);
    assert!(close(t.uw, 1.80023, 1e-5), "{}", t.uw);
    assert_close(t.uw, uw(t.ag, t.ug, t.af, t.uf, t.lg, t.psi));
}

#[test]
fn uw_worked_example() {
    // A larger window: Ag 3.917335 m², Af 1.482665 m², Lg 15.562 m.
    assert!(close(uw(3.917335, 1.10, 1.482665, 3.2558, 15.5620, 0.02), 1.7496, 1e-4));
    assert_eq!(uw(0.0, 1.0, 0.0, 1.0, 1.0, 1.0), 0.0);
    assert_eq!(uw(f64::NAN, 1.0, 1.0, 1.0, 1.0, 1.0), 0.0);
}

#[test]
fn hand_checked_costs_by_the_piece() {
    let job = two_light_job(1);
    let calc = calc_job(&job, &cat()).unwrap();
    assert!(calc.warnings.is_empty(), "{:?}", calc.warnings);
    let c = calc.positions[0].costs;
    // 17.33964 kg at 4.10 / kg of metal and 0.95 / kg of white paint, plus 10 % waste.
    assert_close(c.profiles_raw, 71.092524);
    assert_close(c.profiles_treated, 16.472658);
    assert_close(c.lost_scrap, 8.7565182);
    assert_close(c.glass, 27.149632 + 20.186208);
    assert_close(c.fittings, 4.0 * 1.20 + 2.0 * 0.30 + 2.0 * 2.40 + 4.0 * 1.10 + 3.0 * 6.80 + 14.50);
    assert_close(c.gaskets, 14.096 * 0.85 + 3.684 * 1.10);
    assert_close(c.labour, 0.0);
    assert_close(c.pure(), 209.1915402);

    let shown = calc.positions[0].cascade.shown();
    assert_eq!((shown.pure, shown.general, shown.industrial), (209.19, 31.38, 240.57));
    assert_eq!((shown.profit, shown.total_cost), (72.17, 312.74));
    assert_eq!((shown.vat, shown.total), (68.80, 381.54));
    assert_eq!(calc.cascade, calc.positions[0].cascade);
    assert_eq!(calc.costs, c);
}

#[test]
fn quantity_and_labour_scale_the_position() {
    let mut job = two_light_job(3);
    let id = job.positions.front().unwrap().id;
    job.update_position(id, |pos| {
        pos.times.assembly = 90.0;
        pos.times.installation = 30.0;
        Ok(())
    })
    .unwrap();
    let calc = calc_job(&job, &cat()).unwrap();
    let pc = &calc.positions[0];
    assert!(pc.bom.cuts.iter().take(2).all(|c| c.qty == 6));
    assert_eq!(pc.bom.glass[0].qty, 3);
    // 3 × 1.5 h at 30 and 3 × 0.5 h at 35.
    assert_close(pc.labour.assembly, 135.0);
    assert_close(pc.labour.installation, 52.5);
    assert_close(pc.costs.pure(), 3.0 * 209.1915402 + 187.5);
    assert_close(pc.unit_price * 3.0, pc.cascade.total);
}

#[test]
fn costs_by_the_bar_share_the_bars_and_their_scrap() {
    let mut job = two_light_job(1);
    job.pricing.profile_basis = ProfileBasis::Bars;
    let calc = calc_job(&job, &cat()).unwrap();
    let frame = calc.bars.iter().find(|g| g.profile == "D70-100").unwrap();
    // 1400 + 1400 + 1200 + 1200 and four kerfs from the 6480 mm a 6500 bar gives: 1264 left, kept.
    assert_eq!(frame.plan.bars.len(), 1);
    assert_eq!(frame.plan.bars[0].remnant, 1264.0);
    assert!(frame.plan.bars[0].offcut);
    assert_close(frame.gross, 6500.0);
    assert_close(frame.net, 5200.0);
    assert_close(frame.scrap, 36.0);
    assert_close(frame.raw, 6.5 * 1.42 * 4.10);
    assert_close(frame.treated, 6.5 * 1.42 * 0.95);
    // The one position takes the bar's cost less the kept offcut, at its own length: its 5200 mm
    // and the 36 mm of trims and kerfs.
    let pc = &calc.positions[0].profile_costs[0];
    assert_eq!(pc.profile, "D70-100");
    assert_close(pc.raw + pc.treated + pc.lost_scrap, (frame.raw + frame.treated) * (5200.0 + 36.0) / 6500.0);
    assert_close(pc.lost_scrap, (pc.raw + pc.treated) * 36.0 / 5200.0);
}

#[test]
fn positions_sharing_bars_split_their_cost_by_length() {
    let mut job = two_light_job(1);
    job.pricing.profile_basis = ProfileBasis::Bars;
    job.add_position(window(1200.0, 1400.0, 2)).unwrap();
    let calc = calc_job(&job, &cat()).unwrap();
    let frame = calc.bars.iter().find(|g| g.profile == "D70-100").unwrap();
    // 3 × 5200 mm of frame, labelled with the positions' codes.
    assert_close(frame.net, 15_600.0);
    assert!(frame.pieces.iter().any(|p| p.label == job.positions[0].code));
    assert!(frame.pieces.iter().any(|p| p.label == job.positions[1].code));
    let cost = |i: usize| {
        let c = calc.positions[i].profile_costs.iter().find(|c| c.profile == "D70-100").unwrap();
        c.raw + c.treated + c.lost_scrap
    };
    assert_close(cost(1), 2.0 * cost(0));
    let kept = frame.plan.offcuts;
    assert_close(cost(0) + cost(1), (frame.raw + frame.treated) * (frame.gross - kept) / frame.gross);
    let mut sum = super::Costs::default();
    for pc in &calc.positions {
        sum.add(&pc.costs);
    }
    assert_eq!(sum, calc.costs);
}

#[test]
fn cascade_worked_examples() {
    let pricing = |general: f64, profit: f64, commission: f64, misc: f64, vat: f64| Pricing {
        general_pct: general,
        profit_pct: profit,
        commission_pct: commission,
        misc_pct: misc,
        vat_pct: vat,
        ..Pricing::default()
    };
    // FP PRO 9.5's own estimate of its demo door (user manual, "Dettagli Preventivo"): net cost
    // 758.63, industrial cost 872.42, total cost 1134.15, misc. expenses 226.83 (four lines of
    // 5 %), taxable 1360.98, total 1633.18.
    let s = cascade(758.63, 0.0, &pricing(15.0, 30.0, 0.0, 20.0, 20.0)).shown();
    assert_eq!((s.pure, s.industrial, s.total_cost), (758.63, 872.42, 1134.15));
    assert_eq!((s.misc, s.taxable, s.total), (226.83, 1360.98, 1633.18));
    let s = cascade(1151.991, 0.0, &pricing(15.0, 30.0, 0.0, 20.0, 20.0)).shown();
    assert_eq!((s.pure, s.industrial, s.total_cost), (1151.99, 1324.79, 1722.23));
    assert_eq!((s.misc, s.taxable, s.total), (344.44, 2066.67, 2480.01));

    // Commission is on the industrial cost, like profit, and the three add up to the total cost
    // ("Costo Industriale + Utile + Provvigioni = Costo Totale").
    let s = cascade(942.586, 0.0, &pricing(15.0, 30.0, 10.0, 20.0, 0.0)).shown();
    assert_eq!((s.industrial, s.total_cost, s.misc, s.taxable), (1083.97, 1517.56, 303.52, 1821.08));
    // The shown commission is the total cost less the rounded industrial cost with profit
    // (1083.9739 × 1.3 = 1409.17), not a rounding of rounded steps.
    assert_eq!(s.commission, 108.39);
    let raw = cascade(942.586, 0.0, &pricing(15.0, 30.0, 10.0, 20.0, 0.0));
    assert_close(raw.commission, raw.industrial * 0.1);
    assert_close(raw.total_cost, raw.industrial + raw.profit + raw.commission);

    // FP PRO 8.0's (user manual): 759.88 → 873.86 → 1136.02 → 1363.22.
    for (pure, industrial, total_cost, total) in [(759.88, 873.86, 1136.02, 1363.22), (593.58, 682.62, 887.40, 1064.88)] {
        let s = cascade(pure, 0.0, &pricing(15.0, 30.0, 0.0, 0.0, 20.0)).shown();
        assert_eq!((s.pure, s.industrial, s.total_cost, s.total), (pure, industrial, total_cost, total));
    }

    // The discount comes off the taxable amount, before tax.
    let c = cascade(100.0, 0.0, &Pricing { general_pct: 0.0, profit_pct: 0.0, discount_pct: 10.0, vat_pct: 20.0, ..Pricing::default() });
    assert_close(c.net, 90.0);
    assert_close(c.total, 108.0);
}

#[test]
fn expenses_come_after_the_total_cost_without_mark_ups() {
    let pricing =
        Pricing { general_pct: 15.0, profit_pct: 30.0, commission_pct: 10.0, misc_pct: 20.0, discount_pct: 5.0, vat_pct: 22.0, ..Pricing::default() };
    let c = cascade(1000.0, 100.0, &pricing);
    let none = cascade(1000.0, 0.0, &pricing);
    // Overheads, profit, commission and the expense percentage don't see them …
    assert_close(c.industrial, 1150.0);
    assert_close(c.total_cost, 1150.0 + 345.0 + 115.0);
    assert_close(c.misc, 322.0);
    assert_close(c.expenses, 100.0);
    // … the taxable amount takes them as they are, and the discount and tax follow.
    assert_close(c.taxable, none.taxable + 100.0);
    assert_close(c.net, 2032.0 * 0.95);
    assert_close(c.total, 2032.0 * 0.95 * 1.22);
}

#[test]
fn shown_cascade_columns_add_up() {
    let c = cascade(1234.5678, 55.555, &Pricing { commission_pct: 7.0, misc_pct: 3.0, discount_pct: 5.0, ..Pricing::default() });
    let s = c.shown();
    assert_close(money(s.pure + s.general), s.industrial);
    assert_close(money(s.industrial + s.profit + s.commission), s.total_cost);
    assert_close(money(s.total_cost + s.misc + s.expenses), s.taxable);
    assert_close(money(s.taxable - s.discount), s.net);
    assert_close(money(s.net + s.vat), s.total);
    // Hostile values are clamped or dropped rather than spreading.
    let wild = cascade(100.0, f64::NAN, &Pricing { commission_pct: 100.0, profit_pct: f64::NAN, ..Pricing::default() });
    assert!(wild.total.is_finite());
    assert_eq!(cascade(f64::INFINITY, f64::INFINITY, &Pricing::default()), Cascade::default());
}

#[test]
fn rounding() {
    assert_eq!(money(1.005), 1.01);
    assert_eq!(money(2.675), 2.68);
    assert_eq!(money(-1.005), -1.01);
    assert_eq!(money(240.570_271), 240.57);
    assert_eq!(money(f64::NAN), 0.0);
    assert_eq!(mm1(1316.04), 1316.0);
    assert_eq!(mm1(f64::INFINITY), 0.0);
}

#[test]
fn sizes_the_series_cannot_make_are_errors_or_warnings() {
    let c = cat();
    // No room inside the frame.
    let mut job = Job::new("J", "demo");
    job.add_position(window(100.0, 1400.0, 1)).unwrap();
    assert!(matches!(calc_job(&job, &c), Err(CalcError::Position { .. })));

    // A casement too narrow for its own sash.
    let mut job = Job::new("J", "demo");
    let id = job.add_position(window(200.0, 1400.0, 1)).unwrap();
    job.update_position(id, |pos| pos.style.set_opening(&CellPath::root(), Opening::TiltTurn { hinge: Hand::Left })).unwrap();
    let err = calc_job(&job, &c).unwrap_err();
    assert!(err.to_string().contains("too small"), "{err}");

    // A light with no room between members: a mullion wider than the parts beside it.
    let mut wide = c.clone();
    let series = wide.series.iter_mut().find(|s| s.code == "D70").unwrap();
    series.profiles.iter_mut().find(|p| p.code == "D70-300").unwrap().face = 250.0;
    let mut job = Job::new("J", "demo");
    let id = job.add_position(window(300.0, 1400.0, 1)).unwrap();
    job.update_position(id, |pos| pos.style.split(&CellPath::root(), Dir::Vertical, 2)).unwrap();
    let err = calc_job(&job, &wide).unwrap_err();
    assert!(err.to_string().contains("no room"), "{err}");

    // A sash bigger than the series allows is made, with a warning.
    let mut job = Job::new("J", "demo");
    let id = job.add_position(window(3000.0, 1400.0, 1)).unwrap();
    job.update_position(id, |pos| pos.style.set_opening(&CellPath::root(), Opening::Awning)).unwrap();
    let calc = calc_job(&job, &c).unwrap();
    assert!(calc.warnings.iter().any(|w| w.contains("larger than the series allows")), "{:?}", calc.warnings);
    // Awnings take the hung kit.
    assert!(calc.positions[0].bom.accessories.iter().any(|a| a.code == "A-STY"));
}

#[test]
fn unknown_catalog_items_are_errors() {
    let c = cat();
    for (series, colour, glass) in [("NOPE", "RAL9010", "G24"), ("D70", "NOPE", "G24"), ("D70", "RAL9010", "NOPE")] {
        let mut job = Job::new("J", "demo");
        job.add_position(NewPosition { series: series.into(), colour: colour.into(), glass: glass.into(), ..window(1200.0, 1400.0, 1) }).unwrap();
        assert!(calc_job(&job, &c).is_err(), "{series} {colour} {glass}");
    }
    let mut job = two_light_job(1);
    job.catalog = "other".into();
    assert!(calc_job(&job, &c).unwrap().warnings.iter().any(|w| w.contains("other")));
}

#[test]
fn a_series_without_a_sash_or_mullion_still_cuts_its_fixed_windows() {
    // Fixed glazing series have no sash, and some no mullion: their fixed windows calculate.
    let mut c = cat();
    let d = &mut c.series[0].defaults;
    (d.sash, d.mullion, d.transom) = (String::new(), String::new(), String::new());
    c.validate().unwrap();
    let mut job = Job::new("J", "demo");
    let fixed = job.add_position(window(1200.0, 1400.0, 1)).unwrap();
    let b = bom(job.position(fixed).unwrap(), &c).unwrap();
    let mut frame: Vec<f64> = b.members.iter().filter(|m| m.role == Role::Frame).map(|m| m.length).collect();
    frame.sort_by(f64::total_cmp);
    assert_eq!(frame, [1200.0, 1200.0, 1400.0, 1400.0]);
    assert!(b.members.iter().all(|m| matches!(m.role, Role::Frame | Role::Bead)), "{:?}", b.members);
    // What a window does take and the series lacks is an error naming it.
    let err = bom(two_light_job(1).positions.front().unwrap(), &c).unwrap_err().to_string();
    assert!(err.contains("no default mullion profile"), "{err}");
    let casement = job.add_position(window(1200.0, 1400.0, 1)).unwrap();
    job.update_position(casement, |pos| pos.style.set_opening(&CellPath::root(), Opening::Casement { hinge: Hand::Left, outward: false })).unwrap();
    let err = bom(job.position(casement).unwrap(), &c).unwrap_err().to_string();
    assert!(err.contains("no default sash profile"), "{err}");
}

#[test]
fn too_many_pieces_warn_by_the_piece_and_fail_by_the_bar() {
    // 32 lights × 4 beads × 8000 windows: more pieces of bead than one optimisation takes.
    let mut job = Job::new("J", "demo");
    let id = job.add_position(window(3200.0, 1000.0, 8000)).unwrap();
    job.update_position(id, |pos| pos.style.split(&CellPath::root(), Dir::Vertical, limits::MAX_SPLIT_PARTS)).unwrap();
    let calc = calc_job(&job, &cat()).unwrap();
    assert!(calc.warnings.iter().any(|w| w.contains("D70-B24")), "{:?}", calc.warnings);
    job.pricing.profile_basis = ProfileBasis::Bars;
    assert!(calc_job(&job, &cat()).is_err());
}

#[test]
fn odd_styles_never_panic() {
    let c = cat();
    let openings = [
        Opening::Fixed,
        Opening::Casement { hinge: Hand::Left, outward: true },
        Opening::TiltTurn { hinge: Hand::Right },
        Opening::Hopper,
        Opening::Awning,
    ];
    let sizes = [100.0, 101.0, 150.0, 199.0, 200.0, 201.0, 260.0, 999.9, 4321.0, limits::MAX_LENGTH_MM];
    for &w in &sizes {
        for &h in &sizes {
            for (k, opening) in openings.iter().enumerate() {
                let mut job = Job::new("J", "demo");
                let id = job.add_position(window(w, h, 1)).unwrap();
                let _ = job.update_position(id, |pos| {
                    pos.style.split(&CellPath::root(), if k % 2 == 0 { Dir::Vertical } else { Dir::Horizontal }, 2 + k)?;
                    pos.style.split(&p("0"), Dir::Horizontal, 2)?;
                    pos.style.set_opening(&p("0.1"), *opening)?;
                    pos.style.set_opening(&p("1"), *opening)
                });
                for basis in [ProfileBasis::Pieces, ProfileBasis::Bars] {
                    job.pricing.profile_basis = basis;
                    if let Ok(calc) = calc_job(&job, &c) {
                        assert!(calc.cascade.total.is_finite());
                        assert!(calc.positions[0].bom.thermal.uw.is_finite());
                    }
                }
            }
        }
    }
}

#[test]
fn results_serialize() {
    let calc = calc_job(&two_light_job(1), &cat()).unwrap();
    let json = serde_json::to_value(&calc).unwrap();
    assert_eq!(json["positions"][0]["bom"]["cuts"][0]["profile"], "D70-100");
    assert_eq!(json["positions"][0]["bom"]["lights"][0]["path"], "0");
    assert_eq!(json["positions"][0]["bom"]["members"][0]["side"], "top");
}

#[test]
fn a_colours_surface_treatment_adds_its_price() {
    let mut c = cat();
    c.colours.iter_mut().find(|c| c.code == "RAL9010").unwrap().treatment = "T-PWD".into();
    c.validate().unwrap();
    let calc = calc_job(&two_light_job(1), &c).unwrap();
    assert_close(calc.positions[0].costs.profiles_treated, 17.33964 * (0.95 + 0.40));
}

/// Demo 70 with frame profile D70-100 listing its own price per metre in `finishes`.
fn with_finish_prices(finishes: &[(&str, f64)]) -> Catalog {
    let mut c = cat();
    let frame = c.series.iter_mut().flat_map(|s| s.profiles.iter_mut()).find(|p| p.code == "D70-100").unwrap();
    frame.finish_prices = finishes.iter().map(|&(finish, price_m)| FinishPrice { finish: finish.into(), price_m }).collect();
    c.validate().unwrap();
    c
}

#[test]
fn a_profiles_own_price_in_a_finish_comes_before_the_rate_per_kg() {
    // D70-100 in the mill finish: 1.42 kg/m at 4.10/kg. White paint is 0.95/kg.
    let mill = 1.42 * 4.10;
    let cost = |c: &Catalog, job: &Job| {
        let calc = calc_job(job, c).unwrap();
        let p = &calc.positions[0];
        let frame = p.profile_costs.iter().find(|u| u.profile == "D70-100").unwrap().clone();
        (frame, p.costs.profiles_treated)
    };
    let job = two_light_job(1);
    let (before, all_before) = cost(&cat(), &job);
    assert_close(before.treated, before.kg * 0.95);
    // Listed at 8.00 a metre in white: the paint costs the frame what the list adds over mill,
    // and every other profile keeps the rate.
    let (frame, all) = cost(&with_finish_prices(&[("RAL9010", 8.0)]), &job);
    assert_close(frame.metres, 5.2);
    assert_close(frame.raw, before.raw);
    assert_close(frame.treated, 5.2 * (8.0 - mill));
    assert_close(all, all_before - before.treated + frame.treated);
    // A colour made with a surface treatment: the profile's price in the treatment, the colour's
    // own rate on top.
    let mut c = with_finish_prices(&[("T-PWD", 7.0)]);
    c.colours.iter_mut().find(|c| c.code == "RAL9010").unwrap().treatment = "T-PWD".into();
    let (frame, _) = cost(&c, &job);
    assert_close(frame.treated, 5.2 * (7.0 - mill) + frame.kg * 0.95);
    // The colour's own price wins over its treatment's.
    let mut c = with_finish_prices(&[("T-PWD", 7.0), ("RAL9010", 8.0)]);
    c.colours.iter_mut().find(|c| c.code == "RAL9010").unwrap().treatment = "T-PWD".into();
    assert_close(cost(&c, &job).0.treated, 5.2 * (8.0 - mill));
    // A different inside colour adds its own: anthracite has no listed price, so its rate.
    let mut two_tone = two_light_job(1);
    let id = two_tone.positions.front().unwrap().id;
    two_tone
        .update_position(id, |p| {
            p.colour_in = "RAL7016".into();
            Ok(())
        })
        .unwrap();
    let (frame, _) = cost(&with_finish_prices(&[("RAL9010", 8.0)]), &two_tone);
    assert_close(frame.treated, 5.2 * (8.0 - mill) + frame.kg * 1.20);
    // A listed price below the mill price adds nothing.
    assert_close(cost(&with_finish_prices(&[("RAL9010", 5.0)]), &job).0.treated, 0.0);
    // By whole bars, the bars' metres are priced the same way.
    let mut bars = two_light_job(1);
    bars.pricing.profile_basis = ProfileBasis::Bars;
    let calc = calc_job(&bars, &with_finish_prices(&[("RAL9010", 8.0)])).unwrap();
    let group = calc.bars.iter().find(|g| g.profile == "D70-100").unwrap();
    assert_close(group.treated, group.gross / 1000.0 * (8.0 - mill));
}

#[test]
fn a_panel_fills_a_light_like_glass() {
    let mut job = two_light_job(1);
    let id = job.positions.front().unwrap().id;
    job.update_position(id, |pos| {
        pos.glass = "P24".into();
        Ok(())
    })
    .unwrap();
    let b = bom(job.positions.front().unwrap(), &cat()).unwrap();
    assert_eq!(b.glass.len(), 2);
    assert!(b.glass.iter().all(|g| g.code == "P24"));
    assert_close(b.glass[0].price, 0.434 * 1.224 * 45.0);
    assert_close(b.thermal.ug, 0.9);
}

#[test]
fn a_kit_rule_adds_every_item_of_the_kit() {
    let mut c = cat();
    let rule = c.series[0].kits.iter_mut().find(|k| k.accessory == "A-HNG").unwrap();
    rule.accessory = "K-TT".into();
    c.validate().unwrap();
    let b = bom(two_light_job(1).positions.front().unwrap(), &c).unwrap();
    let acc = |code: &str| b.accessories.iter().find(|a| a.code == code).map_or(0.0, |a| a.qty);
    // The hinge rule's three steps now add three kits: a gear set and a handle each.
    assert_close(acc("A-HNG"), 0.0);
    assert_close(acc("A-TTG"), 3.0);
    assert_close(acc("A-HDL"), 4.0);
}

#[test]
fn a_kit_length_item_follows_the_window() {
    let mut c = cat();
    let rule = c.series[0].kits.iter_mut().find(|k| k.accessory == "A-HNG").unwrap();
    rule.accessory = "K-TT".into();
    rule.qty = framecraft_catalog::Qty::Each { n: 1.0 };
    let kit = c.kits.iter_mut().find(|k| k.code == "K-TT").unwrap();
    kit.items.push(framecraft_catalog::KitItem::length("A-GSW", 2.0, 1.0, 1.5));
    c.validate().unwrap();
    let base = bom(two_light_job(1).positions.front().unwrap(), &cat()).unwrap();
    let b = bom(two_light_job(1).positions.front().unwrap(), &c).unwrap();
    let acc = |b: &crate::Bom, code: &str| b.accessories.iter().find(|a| a.code == code).map_or(0.0, |a| a.qty);
    // Two runs of (one width + one and a half heights) of the 1200 × 1400 window, for the one
    // tilt-turn sash: 2 × (1.2 + 2.1) m on top of what the series' own rules add.
    assert_close(acc(&b, "A-GSW") - acc(&base, "A-GSW"), 6.6);
    assert_close(acc(&b, "A-TTG"), 1.0);
    // Twice the windows, twice the metres.
    let b2 = bom(two_light_job(2).positions.front().unwrap(), &c).unwrap();
    assert_close(acc(&b2, "A-GSW") - acc(&bom(two_light_job(2).positions.front().unwrap(), &cat()).unwrap(), "A-GSW"), 13.2);

    // Junk factors are refused.
    for v in [-1.0, f64::NAN, f64::INFINITY, 101.0] {
        let mut bad = c.clone();
        bad.kits.iter_mut().find(|k| k.code == "K-TT").unwrap().items.last_mut().unwrap().height = v;
        assert!(bad.validate().is_err(), "{v}");
    }
}

#[test]
fn a_kit_item_on_the_window_size_counts_only_on_its_sizes() {
    use framecraft_catalog::{Accessory, KitDim, KitEvery, KitItem, KitRange, Qty, Unit};
    let mut c = cat();
    let rule = c.series[0].kits.iter_mut().find(|k| k.accessory == "A-HNG").unwrap();
    rule.accessory = "K-TT".into();
    rule.qty = Qty::Each { n: 1.0 };
    for code in ["X-TALL", "X-LOW", "X-NARROW", "X-WIDE", "X-EVERY"] {
        c.accessories.push(Accessory { code: code.into(), description: String::new(), unit: Unit::Piece, price: 1.0 });
    }
    let on = |code: &str, of: KitDim, min: f64, max: f64| KitItem { when: vec![KitRange { of, min, max }], ..KitItem::each(code, 1.0) };
    let kit = c.kits.iter_mut().find(|k| k.code == "K-TT").unwrap();
    kit.items.extend([
        on("X-TALL", KitDim::HEIGHT, 1200.1, 2400.0),
        on("X-LOW", KitDim::HEIGHT, 0.0, 1200.0),
        // The 1200 mm window has two lights: the sash is about half as wide.
        on("X-NARROW", KitDim::SASH, 400.0, 700.0),
        on("X-WIDE", KitDim::SASH, 700.0, 1200.0),
        KitItem { every: Some(KitEvery { of: KitDim::HEIGHT, mm: 500.0, max: 0.0 }), ..KitItem::each("X-EVERY", 1.0) },
    ]);
    c.validate().unwrap();
    let acc = |b: &crate::Bom, code: &str| b.accessories.iter().find(|a| a.code == code).map_or(0.0, |a| a.qty);
    let b = bom(two_light_job(1).positions.front().unwrap(), &c).unwrap();
    assert_eq!(
        ["X-TALL", "X-LOW", "X-NARROW", "X-WIDE", "X-EVERY"].map(|x| acc(&b, x)),
        // Two whole 500 mm distances along the 1400 mm height.
        [1.0, 0.0, 1.0, 0.0, 2.0]
    );
    // A lower window takes the other item, and the count by distance falls to the quantity.
    let mut low = two_light_job(1);
    let id = low.positions.front().unwrap().id;
    low.update_position(id, |pos| pos.style.resize(1200.0, 900.0)).unwrap();
    let b = bom(low.positions.front().unwrap(), &c).unwrap();
    assert_eq!(["X-TALL", "X-LOW", "X-EVERY"].map(|x| acc(&b, x)), [0.0, 1.0, 1.0]);
}

/// A kit's pieces cut on the sash's size (the incumbent's `O1+AE+AE`, `H+AE+AE`: the opening, or
/// the first sash's share of it, with the profiles' overlap on both sides): the outer size of the
/// sash the kit is fitted to.
#[test]
fn kit_pieces_on_the_sash_are_cut_to_its_outer_size() {
    use framecraft_catalog::{KitDim, KitItem, Qty};
    let mut c = cat();
    let rule = c.series[0].kits.iter_mut().find(|k| k.accessory == "A-HNG").unwrap();
    rule.accessory = "K-TT".into();
    rule.qty = Qty::Each { n: 1.0 };
    let on = |sash: f64, sash_height: f64, handle: f64, mm: f64| KitDim { sash, sash_height, handle, mm, ..KitDim::default() };
    c.kits.iter_mut().find(|k| k.code == "K-TT").unwrap().items.extend([
        KitItem::pieces("D70-350", 1.0, on(1.0, 0.0, 0.0, -307.0)),
        KitItem::pieces("D70-350", 2.0, on(0.0, 0.5, 0.0, -58.0)),
        KitItem::pieces("D70-350", 1.0, on(0.0, 1.0, -1.0, -170.5)),
    ]);
    c.validate().unwrap();
    let mut job = two_light_job(1);
    job.positions[0].handle = 1000.0;
    let b = bom(job.positions.front().unwrap(), &c).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let mut got: Vec<(f64, u64)> = b.cuts.iter().filter(|l| l.profile == "D70-350").map(|l| (l.length, l.qty)).collect();
    got.sort_by(|a, b| a.0.total_cmp(&b.0));
    // The casement is 526 × 1316 mm (hand_checked_members_and_lights): 526 - 307, 1316 - 1000 -
    // 170.5 and two of 1316 / 2 - 58, not the window's 1200 × 1400.
    assert_eq!(got, [(145.5, 1), (219.0, 1), (600.0, 2)]);
}

#[test]
fn a_kit_takes_the_picked_items_of_its_choice_groups() {
    use framecraft_catalog::{Accessory, KitChoice, KitItem, Pick, Qty, Unit};
    use framecraft_doc::KitPick;
    let mut c = cat();
    let rule = c.series[0].kits.iter_mut().find(|k| k.accessory == "A-HNG").unwrap();
    rule.accessory = "K-TT".into();
    rule.qty = Qty::Each { n: 1.0 };
    for code in ["X-SILVER", "X-BRONZE", "X-CLEAT", "X-WELD", "X-STOP"] {
        c.accessories.push(Accessory { code: code.into(), description: String::new(), unit: Unit::Piece, price: 1.0 });
    }
    let alt = |code: &str, group: &str, pick: Pick, default: bool| KitItem {
        choice: Some(KitChoice { group: group.into(), pick, default, option: String::new() }),
        ..KitItem::each(code, 1.0)
    };
    // The demo kit's own groups are left out, so these are the kit's only ones.
    let kit = c.kits.iter_mut().find(|k| k.code == "K-TT").unwrap();
    kit.items.retain(|i| i.choice.is_none());
    kit.items.extend([
        alt("X-SILVER", "Handle", Pick::One, false),
        alt("X-BRONZE", "Handle", Pick::One, true),
        alt("X-CLEAT", "Corner", Pick::One, false),
        alt("X-WELD", "Corner", Pick::One, false),
        alt("X-STOP", "Stop", Pick::UpToOne, false),
    ]);
    c.validate().unwrap();
    let acc = |b: &crate::Bom, code: &str| b.accessories.iter().find(|a| a.code == code).map_or(0.0, |a| a.qty);
    let b = bom(two_light_job(1).positions.front().unwrap(), &c).unwrap();
    assert_eq!(["X-SILVER", "X-BRONZE", "X-CLEAT", "X-WELD", "X-STOP"].map(|x| acc(&b, x)), [0.0, 1.0, 1.0, 0.0, 0.0]);
    // An alternative left out is not a line at all.
    assert!(!b.accessories.iter().any(|a| a.code == "X-SILVER"));
    // The window lists the kit's groups once, with what it takes.
    assert_eq!(b.choices.len(), 1);
    let groups = &b.choices[0].groups;
    let names: Vec<(&str, Pick, bool)> = groups.iter().map(|g| (g.group.as_str(), g.pick, g.picked)).collect();
    assert_eq!(names, [("Handle", Pick::One, false), ("Corner", Pick::One, false), ("Stop", Pick::UpToOne, false)]);
    let items = |g: usize| groups[g].items.iter().map(|i| (i.accessory.as_str(), i.default, i.taken)).collect::<Vec<_>>();
    assert_eq!(items(0), [("X-SILVER", false, false), ("X-BRONZE", true, true)]);
    assert_eq!(items(1), [("X-CLEAT", false, true), ("X-WELD", false, false)]);

    // The position picks the silver handle, the welded corner and the stop.
    let mut job = two_light_job(1);
    let pick =
        |group: &str, items: &[&str]| KitPick { kit: "K-TT".into(), group: group.into(), items: items.iter().map(|i| i.to_string()).collect() };
    job.positions[0].picks = vec![pick("Handle", &["X-SILVER"]), pick("Corner", &["X-WELD"]), pick("Stop", &["X-STOP"])];
    let b = bom(job.positions.front().unwrap(), &c).unwrap();
    assert_eq!(["X-SILVER", "X-BRONZE", "X-CLEAT", "X-WELD", "X-STOP"].map(|x| acc(&b, x)), [1.0, 0.0, 0.0, 1.0, 1.0]);
    assert!(b.choices[0].groups.iter().all(|g| g.picked));
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    // A pick the kit no longer allows is left out, said once, and its group takes the defaults.
    job.positions[0].picks = vec![pick("Handle", &["X-GOLD"]), pick("Stop", &[])];
    let b = bom(job.positions.front().unwrap(), &c).unwrap();
    assert_eq!(["X-SILVER", "X-BRONZE", "X-CLEAT", "X-WELD", "X-STOP"].map(|x| acc(&b, x)), [0.0, 1.0, 1.0, 0.0, 0.0]);
    assert_eq!(b.warnings.len(), 1, "{:?}", b.warnings);
    assert!(b.warnings[0].contains("no alternative `X-GOLD`"), "{:?}", b.warnings);
    // A pick for a kit the window doesn't use changes nothing.
    job.positions[0].picks = vec![KitPick { kit: "K-NONE".into(), ..pick("Handle", &["X-SILVER"]) }];
    assert_eq!(
        bom(job.positions.front().unwrap(), &c).unwrap().accessories,
        bom(two_light_job(1).positions.front().unwrap(), &c).unwrap().accessories
    );
}

/// A tilt-turn window in Demo 70: the rule's kit K-TT, with K-TTC in its kit group.
fn tilt_turn_job() -> Job {
    let mut job = Job::new("J", "demo");
    let id = job.add_position(window(900.0, 1300.0, 2)).unwrap();
    job.update_position(id, |pos| pos.style.set_opening(&CellPath::root(), Opening::TiltTurn { hinge: Hand::Left })).unwrap();
    job
}

#[test]
fn a_kit_group_swaps_the_rules_kit_for_the_picked_one() {
    use framecraft_doc::{KitPick, KitSwap};
    let c = cat();
    let acc = |b: &crate::Bom, code: &str| b.accessories.iter().find(|a| a.code == code).map_or(0.0, |a| a.qty);
    let groups = |b: &crate::Bom| {
        b.kit_groups
            .iter()
            .map(|g| {
                (g.kit.clone(), g.group.clone(), g.picked, g.items.iter().map(|i| (i.accessory.clone(), i.default, i.taken)).collect::<Vec<_>>())
            })
            .collect::<Vec<_>>()
    };
    let item = |code: &str, default: bool, taken: bool| (code.to_string(), default, taken);
    // By default the window takes the rule's kit, and lists the group with it taken.
    let b = bom(tilt_turn_job().positions.front().unwrap(), &c).unwrap();
    assert_eq!([acc(&b, "A-TTG"), acc(&b, "A-TTC"), acc(&b, "A-HDL")], [2.0, 0.0, 2.0]);
    assert_eq!(groups(&b), [("K-TT".into(), "Hinges".into(), false, vec![item("K-TT", true, true), item("K-TTC", false, false)])]);
    assert_eq!(b.kit_groups[0].items[1].description, "Tilt-turn hardware set, concealed hinges");
    assert_eq!(b.choices.iter().map(|k| k.kit.as_str()).collect::<Vec<_>>(), ["K-TT"]);

    // Swapped: the other kit's items, its choice groups, and the item's picks for them.
    let mut job = tilt_turn_job();
    job.positions[0].swaps = vec![KitSwap { kit: "K-TT".into(), with: "K-TTC".into() }];
    job.positions[0].picks = vec![KitPick { kit: "K-TTC".into(), group: "Handle".into(), items: vec!["A-HDB".into()] }];
    let b = bom(job.positions.front().unwrap(), &c).unwrap();
    assert_eq!([acc(&b, "A-TTG"), acc(&b, "A-TTC"), acc(&b, "A-HDL"), acc(&b, "A-HDB")], [0.0, 2.0, 0.0, 2.0]);
    assert_eq!(groups(&b), [("K-TT".into(), "Hinges".into(), true, vec![item("K-TT", true, false), item("K-TTC", false, true)])]);
    assert_eq!(b.choices.iter().map(|k| k.kit.as_str()).collect::<Vec<_>>(), ["K-TTC"]);
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);

    // A swap the rule no longer allows is left out, said once, and the rule's kit is taken.
    let mut stale = c.clone();
    stale.series[0].kits.iter_mut().find(|k| k.accessory == "K-TT").unwrap().alternatives = None;
    let b = bom(job.positions.front().unwrap(), &stale).unwrap();
    assert_eq!([acc(&b, "A-TTG"), acc(&b, "A-TTC")], [2.0, 0.0]);
    assert!(b.kit_groups.is_empty());
    assert_eq!(b.warnings, ["kit K-TT cannot be swapped for K-TTC: the series' kit is taken"]);
    // A swap for a kit the window doesn't use changes nothing, and a casement has no kit group.
    job.positions[0].swaps = vec![KitSwap { kit: "K-NONE".into(), with: "K-TTC".into() }];
    job.positions[0].picks.clear();
    assert_eq!(bom(job.positions.front().unwrap(), &c).unwrap(), bom(tilt_turn_job().positions.front().unwrap(), &c).unwrap());
    assert!(bom(two_light_job(1).positions.front().unwrap(), &c).unwrap().kit_groups.is_empty());
}

#[test]
fn listed_transmittances_override_the_series_and_glass() {
    let base = bom(two_light_job(1).positions.front().unwrap(), &cat()).unwrap();
    let mut c = cat();
    c.profile_thermal.push(framecraft_catalog::ProfileThermal { code: "D70-100".into(), description: String::new(), uf: 2.0 });
    c.glass_thermal.push(framecraft_catalog::GlassThermal { code: "G24".into(), description: String::new(), ug: 0.9, psi: 0.03 });
    c.validate().unwrap();
    let b = bom(two_light_job(1).positions.front().unwrap(), &c).unwrap();
    let t = &b.thermal;
    // The frame is the largest part of the visible profile, so Uf falls well toward 2.0.
    assert!(t.uf > 2.0 && t.uf < 2.8, "{}", t.uf);
    assert_close(t.ug, 0.9);
    assert_close(t.psi, 0.03);
    assert!(t.uw < base.thermal.uw);
    assert_close(t.uw, uw(t.ag, t.ug, t.af, t.uf, t.lg, t.psi));

    // Every profile listed at the series' Uf: the same Uf.
    let mut same = cat();
    for p in &same.series[0].profiles.clone() {
        same.profile_thermal.push(framecraft_catalog::ProfileThermal { code: p.code.clone(), description: String::new(), uf: 2.8 });
    }
    let b = bom(two_light_job(1).positions.front().unwrap(), &same).unwrap();
    assert!(close(b.thermal.uf, 2.8, 1e-9));
}

#[test]
fn job_expenses_are_shared_or_counted_per_window() {
    let mut job = two_light_job(1);
    job.add_position(window(1000.0, 1000.0, 3)).unwrap();
    job.expenses = vec!["E-TRN".into(), "E-DSP".into()];
    let calc = calc_job(&job, &cat()).unwrap();
    assert!(calc.warnings.is_empty(), "{:?}", calc.warnings);
    // 120 for the job over 4 windows; 25 per window.
    assert_close(calc.positions[0].costs.expenses, 30.0 + 25.0);
    assert_close(calc.positions[1].costs.expenses, 90.0 + 75.0);
    assert_close(calc.costs.expenses, 220.0);
    // Not part of the net cost: the job's price takes them after the total cost.
    assert_close(calc.cascade.expenses, 220.0);
    assert_close(calc.cascade.pure, calc.costs.pure());
    assert_close(calc.cascade.taxable, calc.cascade.total_cost + calc.cascade.misc + 220.0);

    job.expenses = vec!["GONE".into()];
    let calc = calc_job(&job, &cat()).unwrap();
    assert_eq!(calc.costs.expenses, 0.0);
    assert_eq!(calc.warnings.len(), 1);
}

/// A 1000 × 2200 door in Demo 70: one inward leaf hinged on the left, on a threshold.
fn door_job() -> Job {
    let mut job = Job::new("J1", "demo");
    let id = job.add_position(window(1000.0, 2200.0, 1)).unwrap();
    job.update_position(id, |pos| pos.style.set_opening(&CellPath::root(), Opening::Door { hinge: Hand::Left, outward: false })).unwrap();
    job
}

#[test]
fn hand_checked_door() {
    let b = bom(door_job().positions.front().unwrap(), &cat()).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let of = |role: Role| -> Vec<(&str, f64, [f64; 2])> {
        b.members.iter().filter(|m| m.role == role).map(|m| (m.profile.as_str(), m.length, m.angles)).collect()
    };
    // The frame's jambs stand on the floor beside the 25 mm threshold, which butts square
    // between them: 1000 − 2 × 50.
    assert_eq!(of(Role::Frame), [("D70-100", 1000.0, [45.0, 45.0]), ("D70-100", 2200.0, [45.0, 90.0]), ("D70-100", 2200.0, [90.0, 45.0])]);
    assert_eq!(of(Role::Threshold), [("D70-500", 900.0, [90.0, 90.0])]);
    // The opening is 900 × 2125; the leaf overlaps it by 8 mm all round (916 × 2141), its
    // stiles run past the 140 mm bottom rail, which fits between them: 916 − 2 × 80.
    let door = &b.lights[0];
    assert_rect(door.rect, 50.0, 50.0, 950.0, 2175.0);
    assert_rect(door.sash.unwrap(), 42.0, 42.0, 958.0, 2183.0);
    assert_eq!(of(Role::Sash), [("D70-400", 916.0, [45.0, 45.0]), ("D70-400", 2141.0, [45.0, 90.0]), ("D70-400", 2141.0, [90.0, 45.0])]);
    assert_eq!(of(Role::BottomRail), [("D70-450", 756.0, [90.0, 90.0])]);
    // Glass inside the leaf: 756 × 1921, and the pane bites 14 mm into each member.
    assert_rect(door.visible, 122.0, 122.0, 878.0, 2043.0);
    assert_rect(door.pane, 108.0, 108.0, 892.0, 2057.0);
    // The door's own hardware: three hinges up to 2400 mm and a lock, and none of the casement's.
    let acc = |code: &str| b.accessories.iter().find(|a| a.code == code).map_or(0.0, |a| a.qty);
    assert_close(acc("A-DHG"), 3.0);
    assert_close(acc("A-LCK"), 1.0);
    assert_close(acc("A-HNG"), 0.0);
    // The rest of a sash's kit still applies: four corner cleats.
    assert_close(acc("A-CLS"), 4.0);
}

#[test]
fn a_door_threshold_follows_the_style() {
    let mut job = door_job();
    let pos = job.positions.front_mut().unwrap();
    pos.style.threshold = Some(false);
    let b = bom(pos, &cat()).unwrap();
    assert!(b.members.iter().all(|m| m.role != Role::Threshold), "the frame goes all round");
    assert_eq!(b.members.iter().filter(|m| m.role == Role::Frame).count(), 4);
    // A window asked for a threshold gets one under its fixed light, and its glass bites into it.
    let mut job = Job::new("J1", "demo");
    let id = job.add_position(window(1200.0, 1400.0, 1)).unwrap();
    job.update_position(id, |pos| {
        pos.style.threshold = Some(true);
        Ok(())
    })
    .unwrap();
    let b = bom(job.positions.front().unwrap(), &cat()).unwrap();
    assert_eq!(b.members.iter().filter(|m| m.role == Role::Threshold).map(|m| m.length).collect::<Vec<_>>(), [1100.0]);
    assert_rect(b.lights[0].rect, 50.0, 50.0, 1150.0, 1375.0);
    // A door too short for its frame and threshold is an error, not a panic.
    let mut job = door_job();
    job.positions.front_mut().unwrap().style.height = 70.0;
    assert!(bom(job.positions.front().unwrap(), &cat()).is_err());
}

/// The series' optional kits: none unless the item adds them, each once per window and measured
/// on the frame; a group that takes one or none keeps the first, and a kit the series doesn't
/// offer is left out, each said once.
#[test]
fn an_item_adds_the_optional_kits_it_picks() {
    use framecraft_catalog::Pick;
    let c = cat();
    let acc = |b: &crate::Bom, code: &str| b.accessories.iter().find(|a| a.code == code).map_or(0.0, |a| a.qty);
    let groups = |b: &crate::Bom| {
        b.optional_kits
            .iter()
            .map(|g| (g.group.clone(), g.pick, g.items.iter().map(|i| (i.accessory.clone(), i.taken)).collect::<Vec<_>>()))
            .collect::<Vec<_>>()
    };
    let item = |code: &str, taken: bool| (code.to_string(), taken);
    let added = ["A-RCP", "A-RCG", "A-DRP", "A-DRE", "A-VNT"];
    // By default none is taken, and the window lists the series' groups.
    let base = calc_job(&two_light_job(2), &c).unwrap();
    let b = &base.positions[0].bom;
    assert_eq!(added.map(|a| acc(b, a)), [0.0; 5]);
    assert_eq!(
        groups(b),
        [
            ("Security".into(), Pick::UpToOne, vec![item("K-RC1", false), item("K-RC2", false)]),
            ("Add-ons".into(), Pick::Any, vec![item("K-DRP", false), item("A-VNT", false)])
        ]
    );
    assert_eq!(b.optional_kits[0].items[1].description, "Anti-burglary set RC2");
    assert_eq!(b.optional_kits[1].items[1].description, "Ventilation stay");

    // Two windows with RC2, the drip rail (along the frame's 1200 mm) and a bare accessory.
    let mut job = two_light_job(2);
    job.positions[0].optional_kits = vec!["K-RC2".into(), "K-DRP".into(), "A-VNT".into()];
    let calc = calc_job(&job, &c).unwrap();
    let b = &calc.positions[0].bom;
    assert_eq!(added.map(|a| acc(b, a)), [8.0, 2.0, 2.4, 4.0, 2.0]);
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    assert_eq!(groups(b)[0].2, [item("K-RC1", false), item("K-RC2", true)]);
    let price = |code: &str| c.accessory(code).unwrap().price;
    let (was, now) = (&base.positions[0].costs, &calc.positions[0].costs);
    assert_close(now.fittings - was.fittings, 8.0 * price("A-RCP") + 2.0 * price("A-RCG") + 4.0 * price("A-DRE") + 2.0 * price("A-VNT"));
    assert!(close(now.gaskets - was.gaskets, 2.4 * price("A-DRP"), 1e-9), "{} {}", now.gaskets, was.gaskets);
    assert!(calc.positions[0].unit_price > base.positions[0].unit_price);

    // Both security sets: the group keeps the first. A kit the series doesn't offer: left out.
    job.positions[0].optional_kits = vec!["K-RC2".into(), "K-RC1".into(), "K-TT".into()];
    let b = bom(job.positions.front().unwrap(), &c).unwrap();
    assert_eq!(added.map(|a| acc(&b, a)), [4.0, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(groups(&b)[0].2, [item("K-RC1", true), item("K-RC2", false)]);
    assert_eq!(
        b.warnings,
        ["optional kit K-TT is not one series D70 offers: it is left out", "optional kit group Security takes one kit or none: K-RC2 is left out"]
    );
    // A series without optional kits lists none, and takes none of the item's.
    let mut bare = c.clone();
    bare.series[0].optional_kits.clear();
    let b = bom(job.positions.front().unwrap(), &bare).unwrap();
    assert!(b.optional_kits.is_empty());
    assert_eq!(added.map(|a| acc(&b, a)), [0.0; 5]);
}

/// A hardware set taken by hand: each sash it fits takes its kit for the sash's hand, sized on the
/// sash and on the handle's height (the kit's own when the item gives none); a named option is
/// one alternative of its items; a set that fits nothing, or has nothing for the sizes, says so.
#[test]
fn an_item_takes_a_hardware_set_for_each_sash_it_fits() {
    use framecraft_catalog::{KitChoice, KitItem, Pick};
    use framecraft_doc::KitPick;
    let c = cat();
    let acc = |b: &crate::Bom, code: &str| b.accessories.iter().find(|a| a.code == code).map_or(0.0, |a| a.qty);
    let job_of = |opening: Opening, hardware: &str, handle: f64| {
        let mut job = Job::new("J", "demo");
        let id = job.add_position(window(1000.0, 1400.0, 2)).unwrap();
        job.update_position(id, |pos| {
            pos.hardware = hardware.into();
            pos.handle = handle;
            pos.style.set_opening(&CellPath::root(), opening)
        })
        .unwrap();
        job
    };
    let left = Opening::TiltTurn { hinge: Hand::Left };
    let codes = ["A-TTL", "A-TTR", "A-RCP", "A-VNT"];
    let base = bom(job_of(left, "", 0.0).positions.front().unwrap(), &c).unwrap();
    let added = |b: &crate::Bom| codes.map(|a| acc(b, a) - acc(&base, a));
    assert!(base.choices.iter().all(|k| k.kit != "K-HWL"));

    // The left hand's kit, two windows: the stays for the sash's height at the handle height the
    // kit is made for (500 mm on a sash over 1100 mm).
    let job = job_of(left, "HW-TT", 0.0);
    let b = bom(job.positions.front().unwrap(), &c).unwrap();
    assert_eq!(added(&b), [2.0, 0.0, 6.0, 0.0]);
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let kit = b.choices.iter().find(|k| k.kit == "K-HWL").unwrap();
    assert_eq!(kit.groups[0].group, "Ventilation");
    assert_eq!(kit.groups[0].items.iter().map(|i| (i.accessory.as_str(), i.taken)).collect::<Vec<_>>(), [("A-VNT", false)]);
    let calc = calc_job(&job, &c).unwrap();
    let was = calc_job(&job_of(left, "", 0.0), &c).unwrap();
    let price = |code: &str| c.accessory(code).unwrap().price;
    assert_close(calc.positions[0].costs.fittings - was.positions[0].costs.fittings, 2.0 * price("A-TTL") + 6.0 * price("A-RCP"));

    // Its option, picked; the right hand; a handle height given.
    let mut picked = job.clone();
    picked.positions[0].picks = vec![KitPick { kit: "K-HWL".into(), group: "Ventilation".into(), items: vec!["A-VNT".into()] }];
    assert_eq!(added(&bom(picked.positions.front().unwrap(), &c).unwrap()), [2.0, 0.0, 6.0, 2.0]);
    let b = bom(job_of(Opening::TiltTurn { hinge: Hand::Right }, "HW-TT", 500.0).positions.front().unwrap(), &c).unwrap();
    assert_eq!(added(&b), [0.0, 2.0, 6.0, 0.0]);
    let b = bom(job_of(left, "HW-TT", 400.0).positions.front().unwrap(), &c).unwrap();
    assert_eq!(added(&b), [2.0, 0.0, 0.0, 0.0], "the stays for a 400 mm handle are for a lower sash");
    assert_eq!(b.warnings.len(), 1, "{:?}", b.warnings);
    assert!(b.warnings[0].starts_with("kit K-HWL has nothing for a handle at 400 mm on a "), "{:?}", b.warnings);

    // A sash it doesn't fit, a set the catalog doesn't have.
    let b = bom(job_of(Opening::Casement { hinge: Hand::Left, outward: false }, "HW-TT", 0.0).positions.front().unwrap(), &c).unwrap();
    assert_eq!(b.warnings, ["hardware set HW-TT fits none of the item's sashes"]);
    let b = bom(job_of(left, "HW-NONE", 0.0).positions.front().unwrap(), &c).unwrap();
    assert_eq!(b.warnings, ["hardware set HW-NONE is not in the catalog: the item takes none"]);
    assert_eq!(added(&b), [0.0; 4]);

    // A kit made only for some sizes: outside them, nothing, said once for the set.
    let mut sized = c.clone();
    let k = sized.kits.iter_mut().find(|k| k.code == "K-HWL").unwrap();
    k.items.retain(|i| i.accessory == "A-RCP");
    let b = bom(job_of(left, "HW-TT", 450.0).positions.front().unwrap(), &sized).unwrap();
    assert_eq!(added(&b), [0.0; 4]);
    assert!(b.warnings.iter().any(|w| w.starts_with("hardware set HW-TT has nothing for a ") && w.ends_with(" mm sash")), "{:?}", b.warnings);

    // Named options: the standard one by default, all its items; the other picked by its name.
    let mut options = c.clone();
    let k = options.kits.iter_mut().find(|k| k.code == "K-HWL").unwrap();
    let opt = |code: &str, option: &str, default: bool| KitItem {
        choice: Some(KitChoice { group: "Strikers".into(), pick: Pick::UpToOne, default, option: option.into() }),
        ..KitItem::each(code, 1.0)
    };
    k.items.extend([opt("A-DRE", "Strikers standard", true), opt("A-RCG", "Strikers RC2", false), opt("A-RCG", "Strikers RC2", false)]);
    options.validate().unwrap();
    let strikers = |b: &crate::Bom| ["A-DRE", "A-RCG"].map(|a| acc(b, a) - acc(&base, a));
    let job = job_of(left, "HW-TT", 0.0);
    let b = bom(job.positions.front().unwrap(), &options).unwrap();
    assert_eq!(strikers(&b), [2.0, 0.0]);
    let group = b.choices.iter().find(|k| k.kit == "K-HWL").unwrap().groups.iter().find(|g| g.group == "Strikers").unwrap();
    let items: Vec<(&str, bool, bool)> = group.items.iter().map(|i| (i.accessory.as_str(), i.default, i.taken)).collect();
    assert_eq!(items, [("Strikers standard", true, true), ("Strikers RC2", false, false)]);
    assert_eq!(group.items[1].description, options.accessory("A-RCG").unwrap().description, "an option reads as its fittings");
    let mut picked = job.clone();
    picked.positions[0].picks = vec![KitPick { kit: "K-HWL".into(), group: "Strikers".into(), items: vec!["Strikers RC2".into()] }];
    assert_eq!(strikers(&bom(picked.positions.front().unwrap(), &options).unwrap()), [0.0, 4.0]);
}

/// A kit's profile cut to length: so many pieces a window, each as long as its size, square cut
/// in the cutting list after the members and in the profile use, weight and price; a gasket cut
/// to runs of the window's perimeter less an offset; a profile the series lacks and a piece no bar
/// can be are warned about once and left out.
#[test]
fn a_kits_profile_pieces_are_cut_weighed_and_priced() {
    use framecraft_catalog::{KitDim, KitItem};
    let acc = |b: &crate::Bom, code: &str| b.accessories.iter().find(|a| a.code == code).map_or(0.0, |a| a.qty);
    let job = {
        let mut job = Job::new("J", "demo");
        let id = job.add_position(window(1000.0, 1400.0, 3)).unwrap();
        job.update_position(id, |pos| pos.style.set_opening(&CellPath::root(), Opening::TiltTurn { hinge: Hand::Left })).unwrap();
        job.pricing.profile_basis = ProfileBasis::Pieces;
        job
    };
    let with = |items: Vec<KitItem>| {
        let mut c = cat();
        c.kits.iter_mut().find(|k| k.code == "K-TT").unwrap().items.extend(items);
        c
    };
    let rod = |profile: &str, mm: f64| KitItem::pieces(profile, 2.0, KitDim { height: 1.0, mm, ..KitDim::default() });
    let run = KitItem { cut: Some(KitDim { width: 2.0, height: 2.0, mm: -40.0, ..KitDim::default() }), ..KitItem::each("A-GSW", 1.0) };
    let c = with(vec![rod("D70-350", -57.0), run]);
    c.validate().unwrap();
    let base = bom(job.positions.front().unwrap(), &cat()).unwrap();
    let b = bom(job.positions.front().unwrap(), &c).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);

    // Two pieces of H - 57 a window, three windows; square cut, after the members.
    let line = b.cuts.last().unwrap();
    assert_eq!((line.role, line.profile.as_str(), line.length, line.angles, line.qty), (Role::Other, "D70-350", 1343.0, [90.0, 90.0], 6));
    assert_eq!(b.cuts.len(), base.cuts.len() + 1);
    let used = b.profiles.iter().find(|u| u.profile == "D70-350").unwrap();
    assert_close(used.metres, 6.0 * 1.343);
    assert_close(used.kg, 6.0 * 1.343 * 1.70);
    assert_close(b.weight - base.weight, used.kg);
    // The gasket: a run of 2L + 2H - 40 a window.
    assert_close(acc(&b, "A-GSW") - acc(&base, "A-GSW"), 3.0 * 4.76);

    let calc = calc_job(&job, &c).unwrap();
    let cost = calc.positions[0].profile_costs.iter().find(|p| p.profile == "D70-350").unwrap();
    let p = c.series[0].profile("D70-350").unwrap();
    assert_close(cost.metres, 6.0 * 1.343);
    assert_close(cost.raw, used.kg * c.series[0].price_kg + used.metres * p.price_m);
    assert!(cost.raw > 0.0);

    // A profile the series lacks, twice; a piece longer than any bar.
    let b = bom(job.positions.front().unwrap(), &with(vec![rod("X-ROD", -57.0), rod("X-ROD", 0.0), rod("D70-350", 60_000.0)])).unwrap();
    assert_eq!(
        b.warnings,
        ["kit profile X-ROD is not in series D70: its pieces are left out", "a 61400.0 mm piece of kit profile D70-350 is left out"]
    );
    assert_eq!(b.cuts, base.cuts);
    // A piece of no length is no piece, and says nothing.
    let b = bom(job.positions.front().unwrap(), &with(vec![rod("D70-350", -1400.0)])).unwrap();
    assert!(b.warnings.is_empty() && b.cuts == base.cuts, "{:?}", b.warnings);
}

/// A kit's pieces cut on the handle's height (the incumbent's HND or HMAN, asked for when a
/// window goes into a job): measured on the position's handle height, else on the kit's own,
/// else left out with one warning that names those the window's other sizes would take.
#[test]
fn kit_pieces_on_the_handle_height_take_the_positions_or_the_kits_or_are_left_out() {
    use framecraft_catalog::{KitDim, KitItem, KitRange};
    let job_at = |handle: f64| {
        let mut job = Job::new("J", "demo");
        let id = job.add_position(window(1000.0, 1400.0, 3)).unwrap();
        job.update_position(id, |pos| {
            pos.handle = handle;
            pos.style.set_opening(&CellPath::root(), Opening::TiltTurn { hinge: Hand::Left })
        })
        .unwrap();
        job
    };
    let with = |items: Vec<KitItem>| {
        let mut c = cat();
        c.kits.iter_mut().find(|k| k.code == "K-TT").unwrap().items.extend(items);
        c.validate().unwrap();
        c
    };
    // The rod above the handle (H - HMAN - 215) and the one below it (HMAN - 123); one only on
    // windows 2 to 3 m wide.
    let above = KitItem::pieces("D70-350", 1.0, KitDim { height: 1.0, handle: -1.0, mm: -215.0, ..KitDim::default() });
    let below = KitItem::pieces("D70-350", 1.0, KitDim { handle: 1.0, mm: -123.0, ..KitDim::default() });
    let wide = KitItem {
        when: vec![KitRange { of: KitDim::WIDTH, min: 2000.0, max: 3000.0 }],
        ..KitItem::pieces("D70-300", 1.0, KitDim { handle: 1.0, ..KitDim::default() })
    };
    let c = with(vec![above.clone(), below.clone(), wide]);
    let pieces = |b: &crate::Bom| -> Vec<(String, f64, u64)> {
        b.cuts.iter().filter(|l| l.role == Role::Other).map(|l| (l.profile.clone(), l.length, l.qty)).collect()
    };
    let base = bom(job_at(0.0).positions.front().unwrap(), &cat()).unwrap();

    // The position's handle at 1000 mm: 1400 - 1000 - 215 and 1000 - 123, three windows.
    let b = bom(job_at(1000.0).positions.front().unwrap(), &c).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let mut got = pieces(&b);
    got.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(got, [("D70-350".to_string(), 185.0, 3), ("D70-350".to_string(), 877.0, 3)]);

    // None given: left out, said once, naming only what the window's width would take.
    let b = bom(job_at(0.0).positions.front().unwrap(), &c).unwrap();
    assert_eq!(b.warnings, ["kit K-TT measures D70-350 on the handle's height, and the position gives none: left out"]);
    assert_eq!(b.cuts, base.cuts);
    assert!(pieces(&b).is_empty());

    // The kit's own: an item made for handles from 600 mm.
    let own = KitItem { when: vec![KitRange { of: KitDim::HANDLE, min: 600.0, max: 1000.0 }], ..KitItem::each("A-RCP", 1.0) };
    let b = bom(job_at(0.0).positions.front().unwrap(), &with(vec![above, below, own])).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let mut got = pieces(&b);
    got.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(got, [("D70-350".to_string(), 477.0, 3), ("D70-350".to_string(), 585.0, 3)]);
}

/// A two-sash window as Gastaldello's ECO68 makes it: a 28 mm frame, 46 mm sashes overlapping
/// it by 6 mm, glass set 8 mm back from every member, a 59 mm rebated meeting stile with the
/// leaves' outer edges passing by 31 mm, or a 67 mm cover with a 5 mm gap between the leaves.
fn eco68() -> Catalog {
    let mut cat = cat();
    let s = &mut cat.series[0];
    s.sash_min = [0.0, 0.0];
    let set = |p: &mut framecraft_catalog::Profile, face: f64, overlap: f64| {
        (p.face, p.overlap, p.glass_bite) = (face, overlap, -8.0);
    };
    for p in &mut s.profiles {
        match p.code.as_str() {
            "D70-100" => set(p, 28.0, 0.0),
            "D70-200" => set(p, 46.0, 6.0),
            _ => {}
        }
    }
    let mut zt = s.profile("D70-200").unwrap().clone();
    (zt.code, zt.face) = ("ZT59".into(), 59.0);
    let mut cover = s.profile("D70-300").unwrap().clone();
    (cover.code, cover.role, cover.face, cover.glass_bite) = ("COVER67".into(), Role::Other, 67.0, 0.0);
    s.profiles.extend([zt, cover]);
    let rule = |kind, profile: &str, gap, trim| framecraft_catalog::MeetingRule { sash: "D70-200".into(), kind, profile: profile.into(), gap, trim };
    s.meetings = vec![rule(MeetingKind::Rebated, "ZT59", -31.0, 0.0), rule(MeetingKind::Cover, "COVER67", 5.0, 37.0)];
    cat.validate().unwrap();
    cat
}

fn two_sash_job(kind: MeetingKind, main: Hand) -> Job {
    let mut job = Job::new("J1", "demo");
    let id = job.add_position(window(1400.0, 1500.0, 1)).unwrap();
    job.update_position(id, |pos| {
        pos.style.set_opening(&CellPath::root(), Opening::TiltTurn { hinge: Hand::Left })?;
        pos.style.split(&CellPath::root(), Dir::Vertical, 2)?;
        pos.style.set_meeting(&CellPath::root(), Some(Meeting { kind, main }))
    })
    .unwrap();
    job
}

/// The ECO68 two-sash window at 1400 × 1500 against FP Pro's own glass sizes for the same style
/// (`FIN 2AR` with the rebated "T" stile, and `FIN 2AR - STULP`): 579 × 1348 and 567.5 × 1348.
#[test]
fn two_leaves_meeting_without_a_mullion_match_the_incumbents_glass() {
    let cat = eco68();
    // Rebated: the secondary (left) leaf's 59 mm stile and the main leaf's 46 mm one leave 74 mm
    // between the glass, symmetric about the 700 axis, their outer edges 31 mm past each other.
    let b = bom(two_sash_job(MeetingKind::Rebated, Hand::Right).positions.front().unwrap(), &cat).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    assert!(b.members.iter().all(|m| m.role != Role::Mullion), "no mullion between the leaves");
    let (left, right) = (&b.lights[0], &b.lights[1]);
    assert_rect(left.sash.unwrap(), 22.0, 22.0, 722.0, 1478.0);
    assert_rect(right.sash.unwrap(), 691.0, 22.0, 1378.0, 1478.0);
    assert_rect(left.visible, 68.0, 68.0, 663.0, 1432.0);
    assert_rect(right.visible, 737.0, 68.0, 1332.0, 1432.0);
    for l in [left, right] {
        assert_close(l.pane.width(), 579.0);
        assert_close(l.pane.height(), 1348.0);
    }
    // The left leaf's meeting stile is the "T", mitred to its rails: 46 mm rails meeting a 59 mm
    // stile are cut at atan(46 / 59) there.
    let leaf = |path: &str| -> Vec<(&str, f64, [f64; 2])> {
        b.members.iter().filter(|m| m.role == Role::Sash && m.light == Some(p(path))).map(|m| (m.profile.as_str(), m.length, m.angles)).collect()
    };
    let (a, c) = (46f64.atan2(59.0).to_degrees(), 59f64.atan2(46.0).to_degrees());
    let l = leaf("0");
    assert_eq!(l.iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(), [("D70-200", 700.0), ("ZT59", 1456.0), ("D70-200", 700.0), ("D70-200", 1456.0)]);
    assert_close(l[0].2[1], a);
    assert_close(l[1].2[0], c);
    assert_close(l[2].2[0], a);
    assert_eq!(
        leaf("1").iter().map(|m| (m.0, m.1)).collect::<Vec<_>>(),
        [("D70-200", 687.0), ("D70-200", 1456.0), ("D70-200", 687.0), ("D70-200", 1456.0)]
    );
    // The left leaf main instead: the "T" goes on the right leaf, and the glass stays the same.
    let b = bom(two_sash_job(MeetingKind::Rebated, Hand::Left).positions.front().unwrap(), &cat).unwrap();
    assert_rect(b.lights[0].sash.unwrap(), 22.0, 22.0, 709.0, 1478.0);
    assert_rect(b.lights[1].sash.unwrap(), 678.0, 22.0, 1378.0, 1478.0);
    assert!(b.members.iter().any(|m| m.profile == "ZT59" && m.light == Some(p("1"))));
    assert!(b.lights.iter().all(|l| close(l.pane.width(), 579.0, 1e-9)));

    // Cover: both leaves keep their 46 mm stile with 5 mm between their outer edges, and the
    // 67 mm cover on the axis is cut 37 mm shorter than the leaves.
    let b = bom(two_sash_job(MeetingKind::Cover, Hand::Right).positions.front().unwrap(), &cat).unwrap();
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    assert_rect(b.lights[0].sash.unwrap(), 22.0, 22.0, 697.5, 1478.0);
    assert_rect(b.lights[1].sash.unwrap(), 702.5, 22.0, 1378.0, 1478.0);
    for l in &b.lights {
        assert_close(l.pane.width(), 567.5);
        assert_close(l.pane.height(), 1348.0);
    }
    let covers: Vec<_> = b.members.iter().filter(|m| m.profile == "COVER67").collect();
    assert_eq!(covers.len(), 1);
    assert_eq!((covers[0].role, covers[0].length, covers[0].angles, covers[0].divider), (Role::Other, 1419.0, [90.0, 90.0], Some(0)));
    assert_eq!(covers[0].light, Some(p("0")), "fixed on the secondary leaf");
    assert_eq!((covers[0].outline[0].x, covers[0].outline[2].x, covers[0].outline[0].y), (666.5, 733.5, 40.5));
    assert!(b.cuts.iter().any(|c| c.profile == "COVER67" && c.length == 1419.0));

    // A series without the rule says so.
    let mut none = eco68();
    none.series[0].meetings.clear();
    let e = bom(two_sash_job(MeetingKind::Cover, Hand::Right).positions.front().unwrap(), &none).unwrap_err();
    assert!(e.to_string().contains("series D70 has no meeting cover for two leaves of D70-200"), "{e}");
}

/// Two door leaves meeting with a cover: no mullion, the door leaf all round each, a threshold
/// under both, and the cover cut short by half the trim at the top only, down to the leaves' foot.
#[test]
fn two_door_leaves_meet_with_a_cover_cut_short_at_the_top() {
    let cat = demo70().unwrap();
    let mut job = Job::new("J1", "demo");
    let id = job.add_position(window(1600.0, 2300.0, 1)).unwrap();
    job.update_position(id, |pos| {
        pos.style.split(&CellPath::root(), Dir::Vertical, 2)?;
        pos.style.set_opening(&p("0"), Opening::Door { hinge: Hand::Left, outward: false })?;
        pos.style.set_opening(&p("1"), Opening::Door { hinge: Hand::Right, outward: false })?;
        pos.style.set_meeting(&CellPath::root(), Some(Meeting { kind: MeetingKind::Cover, main: Hand::Right }))
    })
    .unwrap();
    let b = bom(job.positions.front().unwrap(), &cat).unwrap();
    assert!(b.members.iter().all(|m| m.role != Role::Mullion), "no mullion between the leaves");
    assert!(b.members.iter().any(|m| m.role == Role::Threshold));
    for l in &b.lights {
        assert!(b.members.iter().filter(|m| m.role == Role::Sash && m.light.as_ref() == Some(&l.path)).all(|m| m.profile == "D70-400"));
    }
    let (left, right) = (b.lights[0].sash.unwrap(), b.lights[1].sash.unwrap());
    assert_close(right.x0 - left.x1, 4.0);
    assert_close(b.lights[0].pane.width(), b.lights[1].pane.width());
    let cover = b.members.iter().find(|m| m.profile == "D70-600").unwrap();
    assert_eq!(cover.light, Some(p("0")), "fixed on the secondary leaf");
    assert_close(cover.length, left.height() - 15.0);
    assert_close(cover.outline[0].y, left.y0 + 15.0);
    assert_close(cover.outline[2].y, left.y1);
}

/// The hand-checked window with `pieces` given the profiles chosen for them.
fn chosen(pieces: &[(PieceRef, &str)]) -> super::Bom {
    let mut job = two_light_job(1);
    let id = job.positions.front().unwrap().id;
    job.update_position(id, |pos| pieces.iter().try_for_each(|(piece, code)| pos.style.define_profile(piece, code))).unwrap();
    bom(job.positions.front().unwrap(), &cat()).unwrap()
}

fn member(b: &super::Bom, role: Role, side: Side) -> &super::Member {
    b.members.iter().find(|m| m.role == role && m.side == Some(side)).unwrap()
}

/// Define profiles on the frame: a 25 mm threshold chosen for the bottom of the hand-checked
/// window butts square between the jambs, which run down to the floor; the light, the mullion and
/// the glass end 25 mm from the bottom, not 50.
#[test]
fn a_frame_side_takes_the_profile_chosen_for_it() {
    let b = chosen(&[(PieceRef::Frame(Some(Side::Bottom)), "D70-500")]);
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let sill = member(&b, Role::Threshold, Side::Bottom);
    assert_eq!((sill.profile.as_str(), sill.length, sill.angles), ("D70-500", 1100.0, [90.0, 90.0]));
    let top = member(&b, Role::Frame, Side::Top);
    assert_eq!((top.profile.as_str(), top.length, top.angles), ("D70-100", 1200.0, [45.0, 45.0]));
    let jamb = member(&b, Role::Frame, Side::Left);
    assert_eq!(jamb.length, 1400.0);
    assert!(jamb.angles.contains(&45.0) && jamb.angles.contains(&90.0), "{:?}", jamb.angles);
    assert_rect(b.lights[0].rect, 50.0, 50.0, 560.0, 1375.0);
    assert_rect(b.lights[0].pane, 36.0, 36.0, 574.0, 1389.0);
    let mullion = b.members.iter().find(|m| m.role == Role::Mullion).unwrap();
    assert_eq!(mullion.length, 1325.0);
    // The same code all round is the default ring again: mitred, with no threshold.
    let all = chosen(&[(PieceRef::Frame(None), "D70-100")]);
    assert_eq!(all.members.iter().filter(|m| m.role == Role::Frame).map(|m| m.length).collect::<Vec<_>>(), [1200.0, 1400.0, 1200.0, 1400.0]);
}

/// Define profiles on a sash: the 72 mm meeting sash on its right side narrows the glass by 12 mm
/// there, and a 140 mm bottom rail under it butts between the stiles like a door leaf's.
#[test]
fn a_sash_side_takes_the_profile_chosen_for_it() {
    let right = PieceRef::Sash(p("1"), Some(Side::Right));
    let b = chosen(&[(right.clone(), "D70-210")]);
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let sash = &b.lights[1];
    assert_rect(sash.sash.unwrap(), 632.0, 42.0, 1158.0, 1358.0);
    assert_rect(sash.visible, 692.0, 102.0, 1086.0, 1298.0);
    assert_rect(sash.pane, 678.0, 88.0, 1100.0, 1312.0);
    // Mitred to the 60 mm rails through the inner corner: atan(72 / 60) at both ends.
    let stile = member(&b, Role::Sash, Side::Right);
    assert_eq!((stile.profile.as_str(), stile.length), ("D70-210", 1316.0));
    let mitre = (72.0f64 / 60.0).atan().to_degrees();
    assert!(stile.angles.iter().all(|a| close(*a, mitre, 1e-9)), "{:?}", stile.angles);

    let b = chosen(&[(right, "D70-210"), (PieceRef::Sash(p("1"), Some(Side::Bottom)), "D70-450")]);
    let rail = member(&b, Role::BottomRail, Side::Bottom);
    assert_eq!((rail.profile.as_str(), rail.length, rail.angles), ("D70-450", 526.0 - 60.0 - 72.0, [90.0, 90.0]));
    assert_close(b.lights[1].visible.y1, 1358.0 - 140.0);
    assert_eq!(member(&b, Role::Sash, Side::Left).length, 1316.0, "the stiles run down past the rail");
}

/// Define profiles on a divider: the 72 mm sash mullion chosen for the hand-checked window's
/// mullion gives both lights 4 mm more.
#[test]
fn a_divider_takes_the_profile_chosen_for_it() {
    let b = chosen(&[(PieceRef::Divider(CellPath::root(), Some(0)), "D70-350")]);
    assert!(b.warnings.is_empty(), "{:?}", b.warnings);
    let mullion = b.members.iter().find(|m| m.role == Role::Mullion).unwrap();
    assert_eq!((mullion.profile.as_str(), mullion.outline[0].x, mullion.outline[2].x), ("D70-350", 564.0, 636.0));
    assert_rect(b.lights[0].rect, 50.0, 50.0, 564.0, 1350.0);
    assert_rect(b.lights[1].rect, 636.0, 50.0, 1150.0, 1350.0);
}

/// A code the position's series doesn't have (the series changed since it was chosen) takes the
/// default, warned once.
#[test]
fn a_chosen_profile_the_series_lacks_takes_the_default() {
    let b = chosen(&[(PieceRef::Frame(None), "NOPE"), (PieceRef::Divider(CellPath::root(), None), "NOPE2")]);
    assert_eq!(b.members.iter().filter(|m| m.role == Role::Frame).map(|m| m.length).collect::<Vec<_>>(), [1200.0, 1400.0, 1200.0, 1400.0]);
    assert!(b.members.iter().any(|m| m.profile == "D70-300"));
    assert!(b.warnings.iter().any(|w| w == "frame top: series D70 has no profile NOPE; the default is used"), "{:?}", b.warnings);
    assert!(b.warnings.iter().any(|w| w.contains("mullion 0 of split root") && w.contains("NOPE2")), "{:?}", b.warnings);
    assert_eq!(b.warnings.len(), 5, "{:?}", b.warnings);
}

/// A profile chosen for the second leaf's meeting stile wins over the rule's rebated one: two
/// plain 60 mm stiles, the glass still symmetric about the axis.
#[test]
fn a_meeting_stile_chosen_for_the_second_leaf_wins_over_the_rules() {
    let mut job = Job::new("J1", "demo");
    let id = job.add_position(window(1400.0, 1500.0, 1)).unwrap();
    job.update_position(id, |pos| {
        pos.style.set_opening(&CellPath::root(), Opening::Casement { hinge: Hand::Left, outward: false })?;
        pos.style.split(&CellPath::root(), Dir::Vertical, 2)?;
        pos.style.set_meeting(&CellPath::root(), Some(Meeting { kind: MeetingKind::Rebated, main: Hand::Right }))
    })
    .unwrap();
    let rule = bom(job.positions.front().unwrap(), &cat()).unwrap();
    let left = |b: &super::Bom| b.members.iter().find(|m| m.light == Some(p("0")) && m.side == Some(Side::Right)).unwrap().profile.clone();
    assert_eq!(left(&rule), "D70-210");
    job.update_position(id, |pos| pos.style.define_profile(&PieceRef::Sash(p("0"), Some(Side::Right)), "D70-200")).unwrap();
    let b = bom(job.positions.front().unwrap(), &cat()).unwrap();
    assert_eq!(left(&b), "D70-200");
    assert_close(b.lights[0].pane.width(), b.lights[1].pane.width());
    assert_close(b.lights[1].sash.unwrap().x0 - b.lights[0].sash.unwrap().x1, -30.0);
}
