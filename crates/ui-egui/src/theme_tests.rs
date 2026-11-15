use super::*;

#[test]
fn themes_differ_and_keep_text_readable() {
    let (l, d) = (Tokens::light(), Tokens::dark());
    assert!(!l.dark && d.dark);
    assert_ne!(l.canvas, d.canvas);
    // Text is darker than the canvas in the light theme and lighter in the dark one.
    let luma = |c: Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
    assert!(luma(l.text) < luma(l.canvas));
    assert!(luma(d.text) > luma(d.canvas));
}

#[test]
fn dark_palette_draws_light_lines() {
    let p = Tokens::dark().palette();
    let q = Tokens::light().palette();
    assert!(u32::from(p.outline.r) > u32::from(q.outline.r));
    assert_eq!(q.selection.b, Tokens::light().accent.b());
}

#[test]
fn apply_switches_the_theme() {
    let ctx = egui::Context::default();
    Tokens::dark().apply(&ctx);
    assert_eq!(ctx.theme(), egui::Theme::Dark);
    assert_eq!(ctx.global_style().visuals.panel_fill, Tokens::dark().panel);
    Tokens::light().apply(&ctx);
    assert_eq!(ctx.theme(), egui::Theme::Light);
}
