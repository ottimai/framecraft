//! The 3D view: the selected item's window in 3D, in the canvas in place of its elevation
//! (`view.3d`). Dragging turns the camera round the window, a right or middle drag moves the
//! picture, the wheel zooms and a double click goes back to the starting view; buttons set the
//! camera straight in front of the inside or the outside, or at the corner, show or hide the
//! glass and go back to the elevation. The camera is the session's, set through `view.3d`, so the
//! picture is the one an agent's `export.png` with `view: 3d` draws.

use std::sync::Arc;

use egui::{Align2, Color32, ColorImage, FontId, Rect, Response, TextureOptions, pos2, vec2};
use framecraft_doc::Position;
use framecraft_render::view3d::{self, Look};
use framecraft_render::{Camera, Color, Model};
use serde_json::json;

use crate::FrameApp;
use crate::i18n::{fmt, tr};

/// How far the camera turns for a point dragged (degrees).
const TURN_PER_POINT: f64 = 0.45;
/// How much one point of wheel scrolling zooms (as an exponent).
const ZOOM_PER_POINT: f64 = 0.0025;
/// Samples a pixel takes a side: smooth edges when the picture stands still, one while it is
/// dragged round so it follows the pointer.
const SAMPLES_STILL: u32 = 2;
const SAMPLES_MOVING: u32 = 1;

/// What the model was built from.
#[derive(Debug, Clone, PartialEq)]
struct ModelKey {
    uid: u64,
    revision: u64,
    position: u64,
}

/// What the picture was drawn from.
#[derive(Debug, Clone, PartialEq)]
struct PictureKey {
    model: ModelKey,
    px: [usize; 2],
    camera: [u64; 5],
    glass: bool,
    dark: bool,
    samples: u32,
}

/// The last model and picture, kept until the item, the camera, the size or the theme changes.
#[derive(Default)]
pub struct Cache {
    model_key: Option<ModelKey>,
    model: Option<Arc<Model>>,
    key: Option<PictureKey>,
    texture: Option<egui::TextureHandle>,
    size: [usize; 2],
    error: Option<String>,
}

impl Cache {
    /// Why the 3D view shows no picture, if it doesn't.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// How many triangles the model has; `None` before it is built.
    pub fn triangles(&self) -> Option<usize> {
        self.model.as_ref().map(|m| m.tris.len())
    }
}

fn camera_bits(c: Camera) -> [u64; 5] {
    [c.yaw.to_bits(), c.pitch.to_bits(), c.zoom.to_bits(), c.pan[0].to_bits(), c.pan[1].to_bits()]
}

/// The 3D view of `position` in `rect` (`px` pixels), answering the canvas's `response`.
pub fn show(app: &mut FrameApp, ui: &mut egui::Ui, rect: Rect, response: &Response, position: &Position, px: [usize; 2]) {
    let painter = ui.painter_at(rect);
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let (uid, revision) = match app.session.ds() {
        Ok(ds) => (ds.uid, ds.revision),
        Err(_) => return,
    };
    let model_key = ModelKey { uid, revision, position: position.id };
    if app.view3d.model_key.as_ref() != Some(&model_key) {
        app.view3d.model_key = Some(model_key.clone());
        app.view3d.key = None;
        app.view3d.model = None;
        app.view3d.error = None;
        match build(app, position) {
            Ok(m) => app.view3d.model = Some(Arc::new(m)),
            Err(e) => app.view3d.error = Some(e),
        }
    }
    steer(app, response, rect);
    let view = app.session.view3d;
    let moving = response.dragged() || response.is_pointer_button_down_on();
    let samples = if moving { SAMPLES_MOVING } else { SAMPLES_STILL };
    let key = PictureKey { model: model_key, px, camera: camera_bits(view.camera), glass: view.glass, dark: app.tokens.dark, samples };
    if app.view3d.key.as_ref() != Some(&key)
        && let Some(model) = app.view3d.model.clone()
    {
        app.view3d.key = Some(key);
        draw(app, &ctx, &model, px, samples);
    }
    let cache = &app.view3d;
    if let (Some(tex), None) = (&cache.texture, &cache.error) {
        let size = vec2(cache.size[0] as f32 / ppp, cache.size[1] as f32 / ppp);
        painter.image(tex.id(), Rect::from_min_size(rect.min, size), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
    if let Some(e) = &cache.error {
        painter.text(rect.center(), Align2::CENTER_CENTER, e.as_str(), FontId::proportional(14.0), app.tokens.error);
    }
    let caption =
        format!("{}  {}  ·  {} × {} mm  ·  3D", position.code, position.series, fmt::mm(position.style.width), fmt::mm(position.style.height));
    painter.text(rect.left_top() + vec2(8.0, 6.0), Align2::LEFT_TOP, caption, FontId::proportional(12.0), app.tokens.muted);
    // The hint on a band of the background, so it reads over the drawing too.
    let hint = painter.layout_no_wrap(
        tr("Drag to turn, right-drag to move, scroll to zoom, double-click for the starting view").to_string(),
        FontId::proportional(11.0),
        app.tokens.muted,
    );
    let at = rect.left_bottom() + vec2(8.0, -6.0 - hint.size().y);
    painter.rect_filled(Rect::from_min_size(at, hint.size()).expand(3.0), 3.0, app.tokens.canvas.gamma_multiply(0.85));
    painter.galley(at, hint, app.tokens.muted);
    buttons(app, ui, rect);
}

/// The model of `position` from its calculation, or why there is none.
fn build(app: &FrameApp, position: &Position) -> Result<Model, String> {
    let catalog = app.session.doc().map_err(|e| e.to_string())?.catalog.clone();
    let bom = framecraft_calc::bom(position, &catalog).map_err(|e| format!("{}: {e}", tr("The 3D view needs the item calculated")))?;
    framecraft_render::model(&bom, &catalog).map_err(|e| e.to_string())
}

/// Turns, moves and zooms the camera from the pointer: through `view.3d`, without a status line.
fn steer(app: &mut FrameApp, response: &Response, rect: Rect) {
    let mut cam = app.session.view3d.camera;
    let before = cam;
    if response.double_clicked() {
        cam = Camera::default();
    } else if response.dragged_by(egui::PointerButton::Primary) {
        let d = response.drag_delta();
        cam.yaw -= f64::from(d.x) * TURN_PER_POINT;
        cam.pitch += f64::from(d.y) * TURN_PER_POINT;
    } else if response.dragged_by(egui::PointerButton::Secondary) || response.dragged_by(egui::PointerButton::Middle) {
        let d = response.drag_delta();
        let short = f64::from(rect.width().min(rect.height())).max(1.0);
        cam.pan[0] += f64::from(d.x) / short;
        cam.pan[1] += f64::from(d.y) / short;
    }
    if response.hovered() {
        let scroll = response.ctx.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            cam.zoom *= (f64::from(scroll) * ZOOM_PER_POINT).exp();
        }
    }
    let cam = cam.clamped();
    if cam != before {
        let _ = app.execute("view.3d", &json!({"show": true, "yaw": cam.yaw, "pitch": cam.pitch, "zoom": cam.zoom, "pan": cam.pan}));
        response.ctx.request_repaint();
    }
}

/// The picture of `model` through the session's camera, `px` pixels, into the texture.
fn draw(app: &mut FrameApp, ctx: &egui::Context, model: &Model, px: [usize; 2], samples: u32) {
    let view = app.session.view3d;
    let bg = app.tokens.canvas;
    let base = Color::rgb(bg.r(), bg.g(), bg.b());
    let shade = |c: Color, k: f32| Color::rgb((f32::from(c.r) * k) as u8, (f32::from(c.g) * k) as u8, (f32::from(c.b) * k) as u8);
    let look = Look { sky: [base, shade(base, if app.tokens.dark { 0.75 } else { 0.88 })], glass: view.glass, outlines: true, samples };
    let (w, h) = (u32::try_from(px[0]).unwrap_or(1), u32::try_from(px[1]).unwrap_or(1));
    match view3d::render(model, view.camera, w, h, &look) {
        Ok(pixmap) => {
            let size = [pixmap.width() as usize, pixmap.height() as usize];
            let data = pixmap.data();
            if data.len() != size[0] * size[1] * 4 {
                app.view3d.error = Some(tr("The drawing could not be shown.").to_string());
                return;
            }
            let pixels = data.as_chunks::<4>().0.iter().map(|&[r, g, b, a]| Color32::from_rgba_premultiplied(r, g, b, a)).collect();
            let image = ColorImage::new(size, pixels);
            app.view3d.texture = Some(ctx.load_texture("framecraft-3d", image, TextureOptions::LINEAR));
            app.view3d.size = size;
            app.view3d.error = None;
        }
        Err(e) => {
            app.view3d.texture = None;
            app.view3d.error = Some(e.to_string());
        }
    }
}

/// The view's buttons, at the top right: the camera's presets, the glass and the way back.
fn buttons(app: &mut FrameApp, ui: &mut egui::Ui, rect: Rect) {
    let area = Rect::from_min_max(pos2(rect.max.x - 460.0, rect.min.y + 4.0), pos2(rect.max.x - 8.0, rect.min.y + 32.0));
    let glass = app.session.view3d.glass;
    let mut chosen: Option<serde_json::Value> = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        if ui.button(tr("Elevation")).on_hover_text(tr("Back to the elevation")).clicked() {
            chosen = Some(json!({"show": false}));
        }
        if ui.selectable_label(glass, tr("Glass")).on_hover_text(tr("Show or hide the glass")).clicked() {
            chosen = Some(json!({"glass": !glass}));
        }
        for (view, label) in [("outside", tr("Outside")), ("inside", tr("Inside")), ("corner", tr("Corner"))] {
            if ui.button(label).clicked() {
                chosen = Some(json!({"view": view}));
            }
        }
    });
    if let Some(p) = chosen {
        let _ = app.run("view.3d", p);
    }
}
