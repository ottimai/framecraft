use framecraft_calc::{Bom, bom};
use framecraft_catalog::{Catalog, Role, demo70};
use framecraft_doc::{CellPath, Dir, Hand, Job, NewPosition, Opening};

use super::{MAX_TRIANGLES, Model, Part, model};

/// 1200 × 1400 Demo 70, a mullion in the middle, the right light a casement hinged on the right.
fn two_light(cat: &Catalog) -> Bom {
    let mut job = Job::new("J1", "demo");
    let new = NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: 1200.0, height: 1400.0, qty: 1 };
    let id = job.add_position(new).unwrap();
    job.update_position(id, |pos| {
        pos.style.split(&CellPath::root(), Dir::Vertical, 2)?;
        pos.style.set_opening(&CellPath::parse("1").unwrap(), Opening::Casement { hinge: Hand::Right, outward: false })
    })
    .unwrap();
    bom(job.positions.front().unwrap(), cat).unwrap()
}

/// The extent of the triangles of `part`, as (min, max).
fn extent(m: &Model, keep: impl Fn(Part) -> bool) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in m.tris.iter().filter(|t| keep(t.part)) {
        for v in &t.p {
            for k in 0..3 {
                lo[k] = lo[k].min(f64::from(v[k]));
                hi[k] = hi[k].max(f64::from(v[k]));
            }
        }
    }
    (lo, hi)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn a_window_is_its_size_across_and_its_frames_depth_through_the_wall() {
    let cat = demo70().unwrap();
    let b = two_light(&cat);
    let m = model(&b, &cat).unwrap();
    let frame = cat.series("D70").unwrap().default_profile(Role::Frame).unwrap().depth;
    let (lo, hi) = extent(&m, |p| p == Part::Profile);
    // Across: the window's 1200 × 1400 (y up from its top edge at 0); through the wall: the
    // frame's outer face at 0, the sash standing proud of its inner face.
    assert!(close(lo[0], 0.0) && close(hi[0], 1200.0) && close(lo[1], -1400.0) && close(hi[1], 0.0), "{lo:?} {hi:?}");
    assert!(close(lo[2], 0.0) && hi[2] > frame, "{lo:?} {hi:?} frame {frame}");
    // Two lights of 24 mm insulating glass: two panes and a spacer each; the casement's handle.
    assert_eq!(m.count(Part::Glass), 2 * 2 * 12);
    assert_eq!(m.count(Part::Spacer), 2 * 4 * 12);
    assert_eq!(m.count(Part::Hardware), 3 * 12);
    assert!(m.notes.is_empty(), "{:?}", m.notes);
    // The handle is on the inside of the sash, on the side away from its hinges (the left).
    let (hlo, hhi) = extent(&m, |p| p == Part::Hardware);
    assert!(hlo[2] > frame && hhi[0] < 900.0 && hlo[0] > 600.0, "{hlo:?} {hhi:?}");
}

#[test]
fn the_glass_sits_against_its_bead_inside_the_member_holding_it() {
    let cat = demo70().unwrap();
    let b = two_light(&cat);
    let m = model(&b, &cat).unwrap();
    let thickness = cat.glass("G24").unwrap().thickness;
    let (_, hi) = extent(&m, |p| p == Part::Profile);
    let mut depths = Vec::new();
    for l in &b.lights {
        let pane = l.pane;
        let inside = |t: &super::Tri| t.p.iter().all(|v| f64::from(v[0]) >= pane.x0 - 0.01 && f64::from(v[0]) <= pane.x1 + 0.01);
        let (mut lo, mut gh) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for t in m.tris.iter().filter(|t| t.part == Part::Glass && inside(t)) {
            for v in &t.p {
                for k in 0..3 {
                    lo[k] = lo[k].min(f64::from(v[k]));
                    gh[k] = gh[k].max(f64::from(v[k]));
                }
            }
        }
        // The pane as ordered, its thickness through the wall, inside the window's depth.
        assert!(close(lo[0], pane.x0) && close(gh[0], pane.x1) && close(-gh[1], pane.y0) && close(-lo[1], pane.y1), "{lo:?} {gh:?} {pane:?}");
        assert!(close(gh[2] - lo[2], thickness) && lo[2] > 0.0 && gh[2] < hi[2], "{lo:?} {gh:?}");
        depths.push(lo[2]);
    }
    // The casement's glass is in its sash, which stands further in than the frame.
    assert!(depths[1] > depths[0], "{depths:?}");
}

#[test]
fn a_profiles_section_drawing_is_drawn_along_its_members() {
    let mut cat = demo70().unwrap();
    let plain = model(&two_light(&cat), &cat).unwrap();
    // The frame drawn as an L: a 70 × 10 face at the outside and a 10 deep return.
    let series = cat.series.iter_mut().find(|s| s.code == "D70").unwrap();
    let code = series.defaults.frame.clone();
    let p = series.profiles.iter_mut().find(|p| p.code == code).unwrap();
    let (f, d) = (p.face, p.depth);
    p.section = vec![vec![[0.0, 0.0], [f, 0.0], [f, 10.0], [10.0, 10.0], [10.0, d], [0.0, d], [0.0, 0.0]]];
    let drawn = model(&two_light(&cat), &cat).unwrap();
    // The L's six faces where the box had four and two ends: as many triangles or more.
    assert!(drawn.count(Part::Profile) >= plain.count(Part::Profile));
    // Its faces follow the drawing: points at depth 10 mm across the whole face.
    let at10 = drawn.tris.iter().filter(|t| t.part == Part::Profile).flat_map(|t| t.p).filter(|v| (v[2] - 10.0).abs() < 1e-3).count();
    assert!(at10 > 0);
    assert_eq!(drawn.min, plain.min);
}

#[test]
fn a_section_too_detailed_for_the_budget_is_drawn_as_a_box() {
    let mut cat = demo70().unwrap();
    let series = cat.series.iter_mut().find(|s| s.code == "D70").unwrap();
    let code = series.defaults.frame.clone();
    let p = series.profiles.iter_mut().find(|p| p.code == code).unwrap();
    // A zigzag no simplification can drop, MAX_TRIANGLES points long.
    p.section = vec![(0..MAX_TRIANGLES).map(|i| [i as f64 * 1e-4, if i % 2 == 0 { 0.0 } else { 50.0 }]).collect()];
    let m = model(&two_light(&cat), &cat).unwrap();
    assert!(m.tris.len() < 10_000, "{}", m.tris.len());
    assert!(m.notes.iter().any(|n| n.contains("boxes")), "{:?}", m.notes);
}

#[test]
fn junk_sections_never_panic() {
    let mut cat = demo70().unwrap();
    let series = cat.series.iter_mut().find(|s| s.code == "D70").unwrap();
    for p in &mut series.profiles {
        p.section = vec![vec![], vec![[f64::NAN, 1.0]], vec![[0.0, 0.0], [f64::INFINITY, 2.0], [1.0, 1.0]], vec![[1e300, -1e300], [0.0, 0.0]]];
    }
    let m = model(&two_light(&cat), &cat).unwrap();
    assert!(m.min.iter().chain(&m.max).all(|v| v.is_finite()));
}
