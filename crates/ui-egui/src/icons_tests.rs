use super::*;

#[test]
fn every_command_has_a_glyph() {
    let mut missing = Vec::new();
    for c in framecraft_engine::all_commands() {
        if glyph(c.id) == Glyph::Dot && c.id != "command.batch" {
            missing.push(c.id);
        }
    }
    assert!(missing.is_empty(), "commands without an icon: {missing:?}");
    assert_eq!(glyph("app.quit"), Glyph::Exit);
    assert_eq!(glyph("print.cuttingList"), Glyph::Printer);
}

#[test]
fn every_glyph_paints_at_any_size() {
    let ctx = egui::Context::default();
    let all = [
        Glyph::Page,
        Glyph::Folder,
        Glyph::Floppy,
        Glyph::Close,
        Glyph::NewWindow,
        Glyph::Copy,
        Glyph::Delete,
        Glyph::Reorder,
        Glyph::Pointer,
        Glyph::Form,
        Glyph::Mullion,
        Glyph::Transom,
        Glyph::Split,
        Glyph::Merge,
        Glyph::Opening,
        Glyph::Glass,
        Glyph::Dimension,
        Glyph::Undo,
        Glyph::Redo,
        Glyph::Grid,
        Glyph::Bars,
        Glyph::Printer,
        Glyph::Picture,
        Glyph::Book,
        Glyph::Clipboard,
        Glyph::Database,
        Glyph::Exit,
        Glyph::Dot,
    ];
    crate::frame(&ctx, egui::RawInput::default(), |ui| {
        let painter = ui.painter().clone();
        for g in all {
            for side in [0.0, 0.5, 16.0, 48.0, f32::NAN] {
                draw(&painter, Rect::from_min_size(pos2(10.0, 10.0), vec2(side, side)), g, Color32::BLACK);
            }
        }
    });
}
