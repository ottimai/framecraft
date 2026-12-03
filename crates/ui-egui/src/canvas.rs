//! The style designer: the selected item's elevation, drawn by the renderer (the single source of
//! pixels) into a texture, with clicks mapped back to the light under the pointer; or, while the
//! 3D view is on (`view.3d`), the item in 3D ([`crate::view3d`]).

use egui::{Align2, Color32, ColorImage, FontId, Rect, Sense, TextureOptions, pos2, vec2};
use framecraft_doc::{CellPath, Position};
use framecraft_render::{Fit, MAX_SIDE, View, elevation, light_at, rasterize};
use serde_json::json;

use crate::FrameApp;
use crate::i18n::{fmt, tr};

/// What the texture was drawn from: when any of it changes, the drawing is redone.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    uid: u64,
    revision: u64,
    position: u64,
    cell: CellPath,
    px: [usize; 2],
    dark: bool,
}

/// The last drawing, kept until the job, the selection, the size or the theme changes.
#[derive(Default)]
pub struct Cache {
    key: Option<Key>,
    texture: Option<egui::TextureHandle>,
    /// The texture's size in pixels.
    size: [usize; 2],
    fit: Option<Fit>,
    error: Option<String>,
}

/// The canvas's smallest side worth drawing into (points).
const MIN_SIDE: f32 = 24.0;

/// The selected item of the active job, if any.
pub fn selected_position(app: &FrameApp) -> Option<Position> {
    let ds = app.session.ds().ok()?;
    let id = ds.selection.position?;
    ds.doc.job.positions.iter().find(|p| p.id == id).cloned()
}

/// The pixel size for a `rect` of points at `ppp` pixels per point, inside the texture limits.
pub fn pixel_size(rect: Rect, ppp: f32, max_side: usize) -> Option<[usize; 2]> {
    let cap = max_side.min(MAX_SIDE as usize).max(1) as f32;
    let side = |pt: f32| {
        let px = (pt * ppp).round();
        (px.is_finite() && px >= 1.0).then(|| px.min(cap) as usize)
    };
    Some([side(rect.width())?, side(rect.height())?])
}

/// Where point `mm` of the selected item's style (millimetres from its top left corner) was drawn
/// in the last frame, in window points; `None` before the drawing is shown.
pub fn screen_of(app: &FrameApp, mm: kurbo::Point) -> Option<egui::Pos2> {
    let rect = app.ui.canvas_rect?;
    let fit = app.canvas.fit?;
    let v = fit.to_view(mm);
    let p = pos2(rect.min.x + v.x as f32, rect.min.y + v.y as f32);
    p.is_finite().then_some(p)
}

/// Draw the canvas into the rest of `ui`.
pub fn show(app: &mut FrameApp, ui: &mut egui::Ui) {
    let rect = ui.available_rect_before_wrap();
    let three_d = app.session.view3d.show;
    let response = ui.allocate_rect(rect, if three_d { Sense::click_and_drag() } else { Sense::click() });
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, app.tokens.canvas);
    app.ui.canvas_rect = Some(rect);
    let Some(position) = selected_position(app) else {
        app.canvas = Cache::default();
        let hint = if app.session.ds().is_ok_and(|ds| ds.doc.job.positions.is_empty()) {
            tr("This job has no items yet. Add one with New door/window on the Home tab.")
        } else {
            tr("Select an item in the tree to design its style.")
        };
        painter.text(rect.center(), Align2::CENTER_CENTER, hint, FontId::proportional(14.0), app.tokens.muted);
        return;
    };
    if rect.width() < MIN_SIDE || rect.height() < MIN_SIDE {
        return;
    }
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let max_side = ctx.input(|i| i.max_texture_side);
    let Some(px) = pixel_size(rect, ppp, max_side) else { return };
    if three_d {
        crate::view3d::show(app, ui, rect, &response, &position, px);
        return;
    }
    let (uid, revision, cell) = match app.session.ds() {
        Ok(ds) => (ds.uid, ds.revision, ds.selection.cell.clone()),
        Err(_) => return,
    };
    let key = Key { uid, revision, position: position.id, cell: cell.clone(), px, dark: app.tokens.dark };
    if app.canvas.key.as_ref() != Some(&key) {
        redraw(app, &ctx, &position, &cell, px, key);
    }
    let cache = &app.canvas;
    if let Some(tex) = &cache.texture {
        let size = vec2(cache.size[0] as f32 / ppp, cache.size[1] as f32 / ppp);
        painter.image(tex.id(), Rect::from_min_size(rect.min, size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    if let Some(e) = &cache.error {
        painter.text(rect.center(), Align2::CENTER_CENTER, e.as_str(), FontId::proportional(14.0), app.tokens.error);
    }
    let caption = format!("{}  {}  ·  {} × {} mm", position.code, position.series, fmt::mm(position.style.width), fmt::mm(position.style.height));
    painter.text(rect.left_top() + vec2(8.0, 6.0), Align2::LEFT_TOP, caption, FontId::proportional(12.0), app.tokens.muted);

    let fit = app.canvas.fit;
    let hit = |p: egui::Pos2| -> Option<CellPath> {
        let fit = fit?;
        let at = kurbo::Point::new(f64::from(p.x - rect.min.x), f64::from(p.y - rect.min.y));
        if let Some(cell) = light_at(&position.style, &fit, at) {
            return Some(cell);
        }
        // Inside the outline but not on a light (a frame or a divider): the whole style.
        let outline = fit.rect(kurbo::Rect::new(0.0, 0.0, position.style.width, position.style.height));
        outline.contains(at).then(CellPath::root)
    };
    if (response.clicked() || response.secondary_clicked())
        && let Some(cell) = response.interact_pointer_pos().and_then(hit)
    {
        let _ = app.run("position.select", json!({"id": position.id, "cell": cell.to_string()}));
    }
    if response.double_clicked() {
        let _ = app.invoke("style.setOpening");
    }
    response.context_menu(|ui| context_menu(app, ui));
}

/// The right-click menu: the style commands for the light under the pointer.
fn context_menu(app: &mut FrameApp, ui: &mut egui::Ui) {
    let items: [(&str, &str); 11] = [
        ("style.addMullion", tr("Add mullion")),
        ("style.addTransom", tr("Add transom")),
        ("style.split", tr("Split…")),
        ("style.merge", tr("Merge with neighbours")),
        ("style.setOpening", tr("Opening…")),
        ("style.changeOpeningSide", tr("Change opening side")),
        ("style.setMeeting", tr("Leaves meeting…")),
        ("style.setGlass", tr("Glass…")),
        ("style.defineProfiles", tr("Define profiles…")),
        ("style.setPartSize", tr("Part size…")),
        ("style.resize", tr("Overall size…")),
    ];
    for (id, label) in items {
        if ui.button(label).clicked() {
            let _ = app.invoke(id);
            ui.close();
        }
    }
}

fn redraw(app: &mut FrameApp, ctx: &egui::Context, position: &Position, cell: &CellPath, px: [usize; 2], key: Key) {
    let ppp = f64::from(ctx.pixels_per_point());
    let cache = &mut app.canvas;
    cache.key = Some(key);
    cache.error = None;
    let catalog = match app.session.doc() {
        Ok(d) => d.catalog.clone(),
        Err(e) => {
            cache.error = Some(e.to_string());
            return;
        }
    };
    // A style the catalog cannot build still draws, as a schematic without profile widths.
    let bom = framecraft_calc::bom(position, &catalog).ok();
    let mut view = View::new(px[0] as f64 / ppp, px[1] as f64 / ppp);
    view.palette = app.tokens.palette();
    view.selected = Some(cell.clone());
    let bg = app.tokens.canvas;
    let drawn = elevation(&position.style, bom.as_ref(), &view).map_err(|e| e.to_string()).and_then(|el| {
        Ok((rasterize(&el.scene, ppp, Some(framecraft_render::Color::rgb(bg.r(), bg.g(), bg.b()))).map_err(|e| e.to_string())?, el.fit))
    });
    match drawn {
        Ok((pixmap, fit)) => {
            let size = [pixmap.width() as usize, pixmap.height() as usize];
            let data = pixmap.data();
            if data.len() != size[0] * size[1] * 4 {
                cache.error = Some(tr("The drawing could not be shown.").to_string());
                return;
            }
            // Both are premultiplied RGBA.
            let pixels = data.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| Color32::from_rgba_premultiplied(r, g, b, a)).collect();
            let image = ColorImage::new(size, pixels);
            cache.texture = Some(ctx.load_texture("framecraft-elevation", image, TextureOptions::LINEAR));
            cache.size = size;
            cache.fit = Some(fit);
        }
        Err(e) => {
            cache.texture = None;
            cache.fit = None;
            cache.error = Some(e);
        }
    }
}

#[cfg(test)]
#[path = "canvas_tests.rs"]
mod tests;
