//! Corner joints from styles' previews: hand-built styles with known answers.

use framecraft_geom::Joint;

use super::styles::Styles;
use super::tests::{dxf, section, zip_of};
use super::{CAPS, Caps, import, import_with};

/// How a drawn ring's bars meet.
#[derive(Clone, Copy)]
enum Cut {
    Mitre,
    /// Square, the horizontals running through.
    Long,
    /// Square, the verticals running through.
    Short,
}

/// A ring of four bars `w` wide inside the box `x0..x1` × `y0..y1` (y down), each as the preview
/// draws it: outer start, outer end, inner end, inner start; top, right, bottom, left.
fn ring(b: [f64; 4], w: f64, cut: Cut) -> Vec<Vec<[f64; 2]>> {
    let [x0, y0, x1, y1] = b;
    // Each bar: outer start and end, the inward normal, and how far each end is set in (outer
    // and inner) along it.
    let bar = |a: [f64; 2], e: [f64; 2], n: [f64; 2], outer: f64, inner: f64| {
        let len = (e[0] - a[0]).hypot(e[1] - a[1]);
        let u = [(e[0] - a[0]) / len, (e[1] - a[1]) / len];
        let at = |p: [f64; 2], along: f64, across: f64| [p[0] + u[0] * along + n[0] * across, p[1] + u[1] * along + n[1] * across];
        vec![at(a, outer, 0.0), at(e, -outer, 0.0), at(e, -outer - inner, w), at(a, outer + inner, w)]
    };
    // A horizontal's and a vertical's outer set-in and inner set-in at each end.
    let (h, v) = match cut {
        Cut::Mitre => ((0.0, w), (0.0, w)),
        Cut::Long => ((0.0, 0.0), (w, 0.0)),
        Cut::Short => ((w, 0.0), (0.0, 0.0)),
    };
    vec![
        bar([x0, y0], [x1, y0], [0.0, 1.0], h.0, h.1),
        bar([x1, y0], [x1, y1], [-1.0, 0.0], v.0, v.1),
        bar([x1, y1], [x0, y1], [0.0, -1.0], h.0, h.1),
        bar([x0, y1], [x0, y0], [1.0, 0.0], v.0, v.1),
    ]
}

/// A style file: its preview's polygons, then its pieces (drawing, use code), then the section
/// drawings with `after` in them.
fn style(polygons: &[Vec<[f64; 2]>], pieces: &[(&str, u16)], after: &str) -> Vec<u8> {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"windows-1252\"?>\r\n<FP_TREE Version=\"9\">\r\n<FP_PREVIEW Width=\"1000\">\r\n");
    for poly in polygons {
        s.push_str("<FP_PREV_PIECE Color=\"0\">");
        for [x, y] in poly {
            s.push_str(&format!("<FP_VERTEX x=\"{x}\" y=\"{y}\"/>"));
        }
        s.push_str("</FP_PREV_PIECE>\r\n");
    }
    s.push_str("</FP_PREVIEW>\r\n<FP_NODE Kind=\"1\"><FP_PIECES_LIST Count=\"0\"/>\r\n");
    for (name, code) in pieces {
        s.push_str(&format!("<FP_PIECE Shape=\"1\" DXF=\"{name}\" Type=\"{code}\"/>\r\n"));
    }
    s.push_str(&format!("</FP_NODE>\r\n<FP_SECTIONS>{after}</FP_SECTIONS>\r\n</FP_TREE>\r\n"));
    s.into_bytes()
}

/// A ring's four pieces of one profile.
fn four(name: &str, code: u16) -> Vec<(&str, u16)> {
    vec![(name, code); 4]
}

/// A window with a frame and a sash mitred and a bead cut square with its horizontals through,
/// its glass in the pieces but not the preview, and a section list that would spoil the count.
fn window() -> Vec<u8> {
    let mut polys = ring([0.0, 0.0, 1000.0, 1200.0], 60.0, Cut::Mitre);
    polys.extend(ring([40.0, 40.0, 960.0, 1160.0], 80.0, Cut::Mitre));
    polys.extend(ring([120.0, 120.0, 880.0, 1080.0], 20.0, Cut::Long));
    let mut pieces = four("S70\\F100.DXF", 8050);
    pieces.extend(four("S70\\S200.DXF", 8090));
    pieces.extend(four("S70\\B24.dxf", 8180));
    pieces.push(("", 8510));
    style(&polys, &pieces, "<FP_PIECE DXF=\"S70\\F100.DXF\" Type=\"8050\"/>")
}

/// A fixed light whose frame is cut square with its verticals through, with the same bead.
fn fixed() -> Vec<u8> {
    let mut polys = ring([0.0, 0.0, 800.0, 800.0], 50.0, Cut::Short);
    polys.extend(ring([50.0, 50.0, 750.0, 750.0], 20.0, Cut::Long));
    let mut pieces = four("S70\\F200.DXF", 8050);
    pieces.extend(four("S70\\B24.DXF", 8180));
    style(&polys, &pieces, "")
}

/// A fixed light whose bead is taken from the range's folder of common profiles.
fn common() -> Vec<u8> {
    let mut polys = ring([0.0, 0.0, 800.0, 800.0], 50.0, Cut::Mitre);
    polys.extend(ring([50.0, 50.0, 750.0, 750.0], 20.0, Cut::Long));
    let mut pieces = four("S70\\F100.DXF", 8050);
    pieces.extend(four("COMUNI\\B40.DXF", 8180));
    style(&polys, &pieces, "")
}

/// A style whose pieces don't match its preview: a bead drawn square, said nothing of.
fn spoiled() -> Vec<u8> {
    let polys = ring([0.0, 0.0, 600.0, 600.0], 20.0, Cut::Long);
    let mut pieces = four("S70\\B30.DXF", 8180);
    pieces.push(("S70\\F100.DXF", 8050));
    style(&polys, &pieces, "")
}

fn archive() -> Vec<u8> {
    let t = |ext: &str, rows: &str| (format!("Accessori/ACME/Acme.{ext}"), rows.replace('\n', "\r\n").into_bytes());
    zip_of(&[
        dxf("S70", "S70", "F100", section(70.0, 60.0, &["DESC:Telaio"])),
        dxf("S70", "S70", "F200", section(70.0, 50.0, &["DESC:Telaio fisso"])),
        dxf("S70", "S70", "S200", section(78.0, 80.0, &["DESC:Anta"])),
        dxf("S70", "S70", "B24", section(20.0, 20.0, &["DESC:Fermavetro"])),
        dxf("S70", "S70", "B30", section(20.0, 20.0, &["DESC:Fermavetro"])),
        dxf("S70", "S70", "B40", section(20.0, 20.0, &["DESC:Fermavetro"])),
        t("pru", "S70;F100;8050\nS70;F200;8050\nS70;S200;8090\nS70;B24;8180\nS70;B30;8180\nS70;B40;8180"),
        ("Profili/ACME/S70/str/S70/Finestre/F1A.STR".into(), window()),
        ("Profili/ACME/S70/Str/S70/FISSO.str".into(), fixed()),
        ("Profili/ACME/S70/str/S70/FISSO_COMUNE.STR".into(), common()),
        ("Profili/ACME/S70/str/S70/Varie/Altro/X.STR".into(), spoiled()),
        ("Profili/ACME/S70/str/S70/Varie/Altro/JUNK.STR".into(), b"<FP_TREE><FP_PREV".to_vec()),
    ])
}

#[test]
fn styles_give_the_profiles_their_corner_joints() {
    let r = import("acme.fpz", &archive()).unwrap();
    let s = &r.catalog.series[0];
    let joint = |code: &str| s.profiles.iter().find(|p| p.code == code).unwrap().joint;
    assert_eq!(joint("F100"), Joint::Mitre);
    assert_eq!(joint("S200"), Joint::Mitre);
    assert_eq!(joint("B24"), Joint::Long);
    assert_eq!(joint("F200"), Joint::Short);
    // Named only in the common profiles' folder: this series' copy takes it.
    assert_eq!(joint("B40"), Joint::Long);
    // Its style didn't match its pieces.
    assert_eq!(joint("B30"), Joint::Mitre);
    let j = r.report.joints;
    assert_eq!((j.styles, j.matched, j.unread), (5, 3, 0));
    assert_eq!((j.mitred, j.long, j.short), (2, 2, 1));
    assert!(r.report.notes.iter().any(|n| n.contains("3 of 5 styles matched their pieces")), "{:?}", r.report.notes);
    assert!(!r.report.ignored.contains_key(".str"), "{:?}", r.report.ignored);
}

#[test]
fn a_bead_ring_votes_per_bar() {
    let mut st = Styles::new(u64::MAX);
    st.take(&window()[..]).unwrap();
    let v = st.votes("S70", "B24");
    assert_eq!((v.mitre, v.long, v.short), (0, 4, 0));
    let v = st.votes("S70", "F100");
    assert_eq!((v.mitre, v.long, v.short), (4, 0, 0));
    st.take(&fixed()[..]).unwrap();
    let v = st.votes("S70", "F200");
    assert_eq!((v.mitre, v.long, v.short), (0, 0, 4));
}

#[test]
fn two_sashes_meeting_keep_their_own_corners() {
    // Two sashes side by side, square with the horizontals through, the second shorter: its top
    // and bottom butt against the first one's side, which alone would say the verticals run
    // through. That side is left a tie; the second's top and bottom still span their own sides.
    let mut polys = ring([0.0, 0.0, 500.0, 1000.0], 80.0, Cut::Long);
    polys.extend(ring([500.0, 100.0, 1000.0, 900.0], 80.0, Cut::Long));
    let mut st = Styles::new(u64::MAX);
    st.read(std::str::from_utf8(&style(&polys, &four("S70\\S300.DXF", 8090).repeat(2), "")).unwrap());
    let v = st.votes("S70", "S300");
    assert_eq!((v.mitre, v.long, v.short), (0, 7, 0));
}

#[test]
fn a_bar_mitred_at_one_end_is_mitred_and_odd_ones_say_nothing() {
    let mut polys = ring([0.0, 0.0, 1000.0, 1000.0], 60.0, Cut::Mitre);
    // The left jamb stands square on a threshold.
    polys[3][0] = [0.0, 1000.0];
    polys[3][3] = [60.0, 1000.0];
    // The top drawn on a rake, the bottom with its inner corners beyond its outer ones.
    polys[0][1] = [1000.0, 200.0];
    polys[2][2] = [-20.0, 940.0];
    let mut st = Styles::new(u64::MAX);
    st.read(std::str::from_utf8(&style(&polys, &four("S70\\F100.DXF", 8050), "")).unwrap());
    let v = st.votes("S70", "F100");
    assert_eq!((v.mitre, v.long, v.short), (2, 0, 0));
}

#[test]
fn styles_past_their_budget_are_left_unread() {
    let r = import_with("acme.fpz", &archive(), Caps { styles: 100, ..CAPS }).unwrap();
    let j = r.report.joints;
    assert_eq!((j.styles, j.matched, j.unread), (0, 0, 5));
    let s = &r.catalog.series[0];
    assert!(s.profiles.iter().all(|p| p.joint == Joint::Mitre));
    assert!(r.report.notes.iter().any(|n| n.contains("5 styles were left unread")), "{:?}", r.report.notes);
}

#[test]
fn a_style_is_read_only_up_to_its_section_drawings() {
    // Reading stops at the section drawings, whatever follows them; a style cut short before
    // them reads the same.
    let endless = window().into_iter().chain(std::iter::repeat_n(b'x', 8 * 1024 * 1024)).collect::<Vec<_>>();
    let mut front = window();
    let at = front.windows(12).position(|w| w == b"<FP_SECTIONS").unwrap();
    front.truncate(at);
    let mut st = Styles::new(u64::MAX);
    st.take(&endless[..]).unwrap();
    st.take(&front[..]).unwrap();
    assert_eq!(st.votes("S70", "B24").long, 8);
    // With no section list a style is read only to the cap: what is left of the budget still
    // reads the next one.
    let mut st = Styles::new(5 * 1024 * 1024);
    st.take(std::io::Read::take(std::io::repeat(b'<'), 64 * 1024 * 1024)).unwrap();
    assert_eq!(st.votes("S70", "B24"), Default::default());
    st.take(&window()[..]).unwrap();
    assert_eq!(st.votes("S70", "B24").long, 4);
}

/// A piece of a style's node tree: its drawing, use code and length formula.
type Piece<'a> = (&'a str, u16, &'a str);

/// A style whose node tree has the given sash macros and pieces in order: `Some(door)` a sash
/// node's macro saying whether it is a door's (`None` saying nothing), then pieces as (drawing,
/// use code, length formula).
fn covers(items: &[(Option<bool>, &[Piece])]) -> String {
    let mut s = String::from("<FP_TREE Version=\"9\">\r\n<FP_PREVIEW Width=\"1000\">\r\n</FP_PREVIEW>\r\n");
    for (door, pieces) in items {
        let dw = door.map_or(String::new(), |d| format!(" DoorWin=\"{}\"", u8::from(d)));
        s.push_str(&format!("<FP_NODE ElementType=\"8610\"><FP_MACRO CentralProfile=\"1\"{dw}/>\r\n"));
        for (name, code, f) in *pieces {
            s.push_str(&format!("<FP_PIECE DXF=\"{name}\" Type=\"{code}\" CFormula=\"{f}\"/>\r\n"));
        }
        s.push_str("</FP_NODE>\r\n");
    }
    s.push_str("<FP_SECTIONS><FP_PIECE DXF=\"S70\\C67.DXF\" Type=\"8150\" CFormula=\"-1\"/></FP_SECTIONS>\r\n</FP_TREE>\r\n");
    s
}

#[test]
fn a_door_cover_is_trimmed_half_as_much_as_a_window_cover() {
    let c = "S70\\C67.DXF";
    let text = covers(&[
        (Some(false), &[(c, 8150, "-35"), ("S70\\S200.DXF", 8090, "-35")]),
        // A door's, cut short of the taller leaf: twice its formula is the window's trim.
        (Some(true), &[(c, 8150, "MAX-17.5")]),
        // A macro saying nothing leaves the last one's word; formulas past any cover or not a
        // number say nothing.
        (None, &[(c, 8150, " max -17.5 "), (c, 8150, "-9999"), (c, 8150, "HEIGHT-35"), (c, 8150, "NaN"), (c, 8150, "")]),
        (Some(false), &[(c, 8150, "+3"), ("S70\\Q.DXF", 8150, "-5"), ("junk", 8150, "-5")]),
    ]);
    let mut st = Styles::new(u64::MAX);
    st.read(&text);
    assert_eq!(st.trims("S70", "C67"), [35.0, 35.0, 35.0, -3.0]);
    assert_eq!(st.trims("S70", "Q"), [5.0]);
    assert_eq!(st.trims("S70", "S200"), Vec::<f64>::new());
    // Cut short of its preview: the same tree read.
    let mut st = Styles::new(u64::MAX);
    st.read(text.split_once("</FP_PREVIEW>").unwrap().1);
    assert_eq!(st.trims("S70", "C67").len(), 4);
}
