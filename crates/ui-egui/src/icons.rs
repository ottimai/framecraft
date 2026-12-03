//! Ribbon and tree icons, drawn in code from lines, rectangles and circles. No image files and
//! nothing traced from another product: each glyph is a plain pictogram of what its command does.

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2};

/// The pictograms the commands share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Page,
    Folder,
    Floppy,
    Close,
    NewWindow,
    Copy,
    Delete,
    Reorder,
    Pointer,
    Form,
    Mullion,
    Transom,
    Split,
    Merge,
    Opening,
    Glass,
    Dimension,
    Undo,
    Redo,
    Grid,
    Bars,
    Printer,
    Picture,
    Book,
    Clipboard,
    Database,
    Exit,
    /// A plain rectangle: a rectangular opening or a frame.
    Square,
    Scissors,
    /// A tick in a box: a check or a quality record.
    Check,
    /// A small filled triangle pointing down, after a dropdown's label.
    DropDown,
    /// An arrow down into a tray: a download (the update check).
    Download,
    /// A box seen from a corner: the 3D view and the 3D model.
    Cube,
    Dot,
}

/// The glyph for command `id`.
pub fn glyph(id: &str) -> Glyph {
    match id {
        "file.new" | "job.new" => Glyph::Page,
        "file.open" | "block.open" | "file.list" | "file.activate" => Glyph::Folder,
        "file.save" | "file.saveAs" | "style.saveAs" => Glyph::Floppy,
        "file.close" => Glyph::Close,
        "position.add" | "position.wizard" | "facade.new" => Glyph::NewWindow,
        "position.duplicate" => Glyph::Copy,
        "position.delete" => Glyph::Delete,
        "position.move" => Glyph::Reorder,
        "position.select" | "block.select" => Glyph::Pointer,
        "block.save" => Glyph::Floppy,
        "block.cut" => Glyph::Scissors,
        "block.copy" => Glyph::Copy,
        "block.paste" => Glyph::Clipboard,
        "quality.fpc" => Glyph::Check,
        "style.reset" | "style.frame" => Glyph::Square,
        "style.addMullion" => Glyph::Mullion,
        "style.addTransom" => Glyph::Transom,
        "style.split" => Glyph::Split,
        "style.merge" => Glyph::Merge,
        "style.setOpening" | "style.changeOpeningSide" => Glyph::Opening,
        "style.setGlass" => Glyph::Glass,
        "style.resize" | "style.setPartSize" => Glyph::Dimension,
        "edit.undo" => Glyph::Undo,
        "edit.redo" | "edit.repeat" => Glyph::Redo,
        "calc.optimize" => Glyph::Bars,
        "export.png" => Glyph::Picture,
        "view.3d" | "export.stl" => Glyph::Cube,
        "export.pdf" => Glyph::Printer,
        "catalog.list" => Glyph::Database,
        "app.quit" => Glyph::Exit,
        "app.checkForUpdates" => Glyph::Download,
        "app.setLanguage" | "app.options" | "ce.setup" | "offer.setup" => Glyph::Form,
        "database.glasses" | "database.glassThermal" => Glyph::Glass,
        "database.profiles" | "database.series" | "database.profileThermal" => Glyph::Bars,
        _ if id.starts_with("database.") => Glyph::Database,
        _ if id.starts_with("print.") => Glyph::Printer,
        _ if id.starts_with("calc.") => Glyph::Grid,
        _ if id.starts_with("catalog.") => Glyph::Book,
        _ if id.starts_with("job.") => Glyph::Clipboard,
        _ if id.starts_with("position.") || id.starts_with("style.") => Glyph::Form,
        _ => Glyph::Dot,
    }
}

/// Paint command `id`'s icon into `rect` in `color`.
pub fn paint(painter: &Painter, rect: Rect, id: &str, color: Color32) {
    draw(painter, rect, glyph(id), color);
}

/// Paint `glyph` into `rect` (square or not: it is drawn in the largest centred square).
pub fn draw(painter: &Painter, rect: Rect, glyph: Glyph, color: Color32) {
    let side = rect.width().min(rect.height());
    if !(side.is_finite() && side > 1.0) {
        return;
    }
    let r = Rect::from_center_size(rect.center(), vec2(side, side)).shrink(side * 0.12);
    let s = Stroke::new((side / 14.0).clamp(1.0, 2.5), color);
    // Points in the unit square of `r`.
    let at = |x: f32, y: f32| pos2(r.left() + x * r.width(), r.top() + y * r.height());
    let line = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([at(a.0, a.1), at(b.0, b.1)], s);
    };
    let frame = |x0: f32, y0: f32, x1: f32, y1: f32| {
        painter.rect_stroke(Rect::from_min_max(at(x0, y0), at(x1, y1)), 1.0, s, StrokeKind::Middle);
    };
    match glyph {
        Glyph::Page => {
            painter.line(vec![at(0.2, 0.0), at(0.62, 0.0), at(0.85, 0.24), at(0.85, 1.0), at(0.2, 1.0), at(0.2, 0.0)], s);
            painter.line(vec![at(0.62, 0.0), at(0.62, 0.24), at(0.85, 0.24)], s);
        }
        Glyph::Folder => {
            painter.line(vec![at(0.0, 0.2), at(0.35, 0.2), at(0.45, 0.32), at(1.0, 0.32), at(1.0, 0.9), at(0.0, 0.9), at(0.0, 0.2)], s);
        }
        Glyph::Floppy => {
            frame(0.05, 0.05, 0.95, 0.95);
            frame(0.25, 0.05, 0.75, 0.35);
            frame(0.2, 0.6, 0.8, 0.95);
        }
        Glyph::Close | Glyph::Delete => {
            line((0.15, 0.15), (0.85, 0.85));
            line((0.85, 0.15), (0.15, 0.85));
        }
        Glyph::NewWindow => {
            frame(0.0, 0.1, 0.7, 1.0);
            line((0.35, 0.1), (0.35, 1.0));
            line((0.85, 0.0), (0.85, 0.3));
            line((0.7, 0.15), (1.0, 0.15));
        }
        Glyph::Copy => {
            frame(0.0, 0.25, 0.65, 1.0);
            painter.line(vec![at(0.3, 0.25), at(0.3, 0.0), at(1.0, 0.0), at(1.0, 0.7), at(0.65, 0.7)], s);
        }
        Glyph::Reorder => {
            painter.arrow(at(0.3, 0.95), vec2(0.0, -0.85 * r.height()), s);
            painter.arrow(at(0.7, 0.05), vec2(0.0, 0.85 * r.height()), s);
        }
        Glyph::Pointer => {
            painter.add(Shape::convex_polygon(vec![at(0.2, 0.0), at(0.75, 0.55), at(0.45, 0.58), at(0.2, 0.9)], Color32::TRANSPARENT, s));
            line((0.45, 0.58), (0.7, 1.0));
        }
        Glyph::Form => {
            for y in [0.15, 0.5, 0.85] {
                line((0.0, y), (0.25, y));
                line((0.4, y), (1.0, y));
            }
        }
        Glyph::Mullion => {
            frame(0.0, 0.0, 1.0, 1.0);
            line((0.5, 0.0), (0.5, 1.0));
        }
        Glyph::Transom => {
            frame(0.0, 0.0, 1.0, 1.0);
            line((0.0, 0.5), (1.0, 0.5));
        }
        Glyph::Split => {
            frame(0.0, 0.0, 1.0, 1.0);
            line((0.5, 0.0), (0.5, 1.0));
            line((0.0, 0.5), (1.0, 0.5));
        }
        Glyph::Merge => {
            frame(0.0, 0.0, 1.0, 1.0);
            painter.extend(Shape::dashed_line(&[at(0.5, 0.0), at(0.5, 1.0)], s, 2.0, 2.0));
        }
        Glyph::Opening => {
            frame(0.0, 0.0, 1.0, 1.0);
            painter.line(vec![at(0.1, 0.1), at(0.9, 0.5), at(0.1, 0.9)], Stroke::new(s.width * 0.7, color));
        }
        Glyph::Glass => {
            frame(0.0, 0.0, 1.0, 1.0);
            line((0.2, 0.55), (0.55, 0.2));
            line((0.4, 0.8), (0.8, 0.4));
        }
        Glyph::Dimension => {
            painter.arrow(at(0.5, 0.5), vec2(0.5 * r.width(), 0.0), s);
            painter.arrow(at(0.5, 0.5), vec2(-0.5 * r.width(), 0.0), s);
            line((0.0, 0.2), (0.0, 0.8));
            line((1.0, 0.2), (1.0, 0.8));
        }
        Glyph::Undo | Glyph::Redo => {
            // A half circle with an arrowhead at its start; Redo is the mirror image.
            let flip = |x: f32| if glyph == Glyph::Redo { 1.0 - x } else { x };
            let pts: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let a = std::f32::consts::PI * (i as f32 / 12.0);
                    at(flip(0.5 + 0.4 * a.cos()), 0.55 - 0.4 * a.sin())
                })
                .collect();
            painter.line(pts, s);
            let tip = at(flip(0.1), 0.55);
            painter.line(vec![at(flip(-0.05), 0.35), tip, at(flip(0.25), 0.4)], s);
        }
        Glyph::Grid => {
            frame(0.0, 0.0, 1.0, 1.0);
            for t in [1.0 / 3.0, 2.0 / 3.0] {
                line((t, 0.0), (t, 1.0));
                line((0.0, t), (1.0, t));
            }
        }
        Glyph::Bars => {
            for (y, cuts) in [(0.2, &[0.45, 0.8][..]), (0.5, &[0.3, 0.65][..]), (0.8, &[0.55][..])] {
                frame(0.0, y - 0.1, 1.0, y + 0.1);
                for &x in cuts {
                    line((x, y - 0.1), (x, y + 0.1));
                }
            }
        }
        Glyph::Printer => {
            frame(0.0, 0.35, 1.0, 0.8);
            frame(0.2, 0.0, 0.8, 0.35);
            frame(0.2, 0.65, 0.8, 1.0);
        }
        Glyph::Cube => {
            // The front face, the back face up and to the right, and the edges joining them.
            frame(0.0, 0.3, 0.7, 1.0);
            painter.line(vec![at(0.0, 0.3), at(0.3, 0.0), at(1.0, 0.0), at(1.0, 0.7), at(0.7, 1.0)], s);
            line((0.7, 0.3), (1.0, 0.0));
        }
        Glyph::Picture => {
            frame(0.0, 0.1, 1.0, 0.9);
            painter.line(vec![at(0.05, 0.85), at(0.4, 0.45), at(0.6, 0.65), at(0.75, 0.5), at(0.95, 0.75)], s);
            painter.circle_stroke(at(0.72, 0.3), r.width() * 0.08, s);
        }
        Glyph::Book => {
            painter.line(vec![at(0.5, 0.15), at(0.0, 0.05), at(0.0, 0.9), at(0.5, 1.0), at(1.0, 0.9), at(1.0, 0.05), at(0.5, 0.15)], s);
            line((0.5, 0.15), (0.5, 1.0));
        }
        Glyph::Clipboard => {
            frame(0.1, 0.1, 0.9, 1.0);
            frame(0.35, 0.0, 0.65, 0.2);
            for y in [0.45, 0.65, 0.85] {
                line((0.3, y), (0.7, y));
            }
        }
        Glyph::Database => {
            let ry = r.height() * 0.12;
            for y in [0.12, 0.88] {
                painter.add(Shape::ellipse_stroke(at(0.5, y), vec2(r.width() * 0.5, ry), s));
            }
            line((0.0, 0.12), (0.0, 0.88));
            line((1.0, 0.12), (1.0, 0.88));
        }
        Glyph::Exit => {
            painter.line(vec![at(0.55, 0.1), at(0.1, 0.1), at(0.1, 0.9), at(0.55, 0.9)], s);
            painter.arrow(at(0.35, 0.5), vec2(0.65 * r.width(), 0.0), s);
        }
        Glyph::Square => {
            frame(0.0, 0.0, 1.0, 1.0);
            frame(0.18, 0.18, 0.82, 0.82);
        }
        Glyph::Scissors => {
            line((0.3, 0.0), (0.62, 0.68));
            line((0.7, 0.0), (0.38, 0.68));
            for x in [0.25, 0.75] {
                painter.circle_stroke(at(x, 0.82), r.width() * 0.16, s);
            }
        }
        Glyph::Check => {
            frame(0.0, 0.0, 1.0, 1.0);
            painter.line(vec![at(0.2, 0.5), at(0.42, 0.75), at(0.82, 0.25)], s);
        }
        Glyph::DropDown => {
            painter.add(Shape::convex_polygon(vec![at(0.1, 0.3), at(0.9, 0.3), at(0.5, 0.75)], color, Stroke::NONE));
        }
        Glyph::Download => {
            painter.line(vec![at(0.05, 0.62), at(0.05, 0.95), at(0.95, 0.95), at(0.95, 0.62)], s);
            painter.arrow(at(0.5, 0.0), vec2(0.0, 0.75 * r.height()), s);
        }
        Glyph::Dot => {
            painter.circle_filled(r.center(), side * 0.12, color);
        }
    }
}

#[cfg(test)]
#[path = "icons_tests.rs"]
mod tests;
