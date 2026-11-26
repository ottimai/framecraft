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
    assert_eq!(glyph("app.checkForUpdates"), Glyph::Download);
    assert_eq!(glyph("print.cuttingList"), Glyph::Printer);
}

#[test]
fn the_home_tab_has_no_placeholder_icons() {
    // The first screen a user sees: every item there gets a pictogram, live or not.
    let home = crate::ribbon::ribbon().tab("Home").unwrap();
    let mut dots = Vec::new();
    for p in &home.panels {
        for e in &p.entries {
            if let crate::ribbon::Entry::Item(m) = e
                && glyph(m.id) == Glyph::Dot
            {
                dots.push(m.id);
            }
        }
    }
    assert!(dots.is_empty(), "Home items drawn as a dot: {dots:?}");
}

#[test]
fn a_rectangular_opening_is_not_drawn_as_undo() {
    // The Design tab's first item makes the style a plain rectangle; an undo arrow there read as
    // a second Undo button.
    assert_eq!(glyph("style.reset"), Glyph::Square);
    assert_eq!(glyph("edit.undo"), Glyph::Undo);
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
        Glyph::Square,
        Glyph::Scissors,
        Glyph::Check,
        Glyph::DropDown,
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
