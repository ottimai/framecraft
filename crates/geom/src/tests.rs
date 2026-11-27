use super::{Joint, Point, Rect, Side, Sides, check_mm, check_range, cut_length, inset, joint_angle, member_outline, mitre_angle, round_to};

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn checks_reject_nan_infinity_and_out_of_range() {
    assert!(check_mm("w", f64::NAN).is_err());
    assert!(check_mm("w", f64::INFINITY).is_err());
    assert!(check_mm("w", -1.0).is_err());
    assert!(check_mm("w", 60_000.0).is_err());
    assert_eq!(check_mm("w", 1200.0), Ok(1200.0));
    assert!(check_range("q", 5.0, 1.0, 4.0).is_err());
}

#[test]
fn rounding_to_tenths_and_negative_zero() {
    assert!(close(round_to(1234.56, 0.1), 1234.6));
    assert!(close(round_to(-0.04, 0.1), 0.0));
    assert!(round_to(-0.04, 0.1).is_sign_positive());
    assert!(close(round_to(7.0, 0.0), 7.0));
}

#[test]
fn inset_never_inverts() {
    let r = Rect::new(0.0, 0.0, 100.0, 50.0);
    assert_eq!(inset(r, Sides::all(10.0)), Rect::new(10.0, 10.0, 90.0, 40.0));
    let squashed = inset(r, Sides::all(40.0));
    assert!(squashed.width() >= 0.0 && squashed.height() >= 0.0);
    assert!(close(squashed.y0, 25.0) && close(squashed.y1, 25.0));
}

#[test]
fn mitred_top_member_of_a_1200_frame() {
    let outer = Rect::new(0.0, 0.0, 1200.0, 1400.0);
    let o = member_outline(outer, Side::Top, 70.0, (Joint::Mitre, 70.0), (Joint::Mitre, 70.0));
    assert_eq!(o[0], Point::new(0.0, 0.0));
    assert_eq!(o[1], Point::new(1200.0, 0.0));
    assert_eq!(o[2], Point::new(1130.0, 70.0));
    assert_eq!(o[3], Point::new(70.0, 70.0));
    assert!(close(cut_length(&o), 1200.0));
    assert!(close(mitre_angle(70.0, 70.0), 45.0));
}

#[test]
fn square_cut_members_run_through_or_stop() {
    let outer = Rect::new(0.0, 0.0, 1200.0, 1400.0);
    // Sides run through (long), top and bottom stop between them (short).
    let left = member_outline(outer, Side::Left, 60.0, (Joint::Long, 60.0), (Joint::Long, 60.0));
    let top = member_outline(outer, Side::Top, 60.0, (Joint::Short, 60.0), (Joint::Short, 60.0));
    assert!(close(cut_length(&left), 1400.0));
    assert!(close(cut_length(&top), 1080.0));
    assert!(close(joint_angle(Joint::Short, 60.0, 60.0), 90.0));
}

#[test]
fn outlines_on_every_side_stay_inside_the_rect() {
    let outer = Rect::new(10.0, 20.0, 510.0, 820.0);
    for side in Side::ALL {
        let o = member_outline(outer, side, 50.0, (Joint::Mitre, 50.0), (Joint::Mitre, 50.0));
        for p in o {
            assert!(p.x >= outer.x0 - 1e-9 && p.x <= outer.x1 + 1e-9 && p.y >= outer.y0 - 1e-9 && p.y <= outer.y1 + 1e-9, "{side:?} {p:?}");
        }
        let expect = if side.is_horizontal() { 500.0 } else { 800.0 };
        assert!(close(cut_length(&o), expect), "{side:?}");
    }
}

#[test]
fn unequal_faces_give_an_unequal_mitre() {
    let a = mitre_angle(80.0, 50.0);
    assert!(a > 45.0 && a < 90.0);
    assert!(close(mitre_angle(50.0, 80.0) + a, 90.0));
    assert!(close(mitre_angle(f64::NAN, 1.0), 90.0));
}

#[test]
fn neighbours_go_clockwise() {
    assert_eq!(Side::Top.neighbours(), (Side::Left, Side::Right));
    assert_eq!(Side::Bottom.neighbours(), (Side::Right, Side::Left));
}

#[test]
fn meeting_kinds_parse_by_either_name() {
    use crate::MeetingKind;
    for (text, kind) in
        [("rebated", MeetingKind::Rebated), ("ZT", MeetingKind::Rebated), (" cover ", MeetingKind::Cover), ("Stulp", MeetingKind::Cover)]
    {
        assert_eq!(MeetingKind::parse(text), Some(kind), "{text}");
    }
    for kind in [MeetingKind::Rebated, MeetingKind::Cover] {
        assert_eq!(MeetingKind::parse(kind.name()), Some(kind));
    }
    for junk in ["", "mullion", "zt2", "\u{0}"] {
        assert_eq!(MeetingKind::parse(junk), None, "{junk:?}");
    }
}
