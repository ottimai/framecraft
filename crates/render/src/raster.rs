//! A scene to pixels on tiny-skia.

use framecraft_geom::BezPath;
use framecraft_geom::kurbo::PathEl;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, StrokeDash, Transform};

use crate::{Color, Item, RenderError, Scene};

/// The longest side of an image (px).
pub const MAX_SIDE: u32 = 16_384;
/// The most pixels in one image: 64 Mpx (256 MiB).
pub const MAX_PIXELS: u64 = 64 * 1024 * 1024;

/// Draws `scene` at `scale` pixels per scene unit on `background` (transparent when `None`).
pub fn rasterize(scene: &Scene, scale: f64, background: Option<Color>) -> Result<Pixmap, RenderError> {
    let (w, h) = pixel_size(scene, scale)?;
    let mut pix = Pixmap::new(w, h).ok_or(RenderError::TooLarge(w, h))?;
    if let Some(bg) = background {
        pix.fill(ts_color(bg));
    }
    let t = Transform::from_scale(scale as f32, scale as f32);
    for item in &scene.items {
        draw(&mut pix, item, t);
    }
    Ok(pix)
}

/// [`rasterize`] on white, encoded as PNG.
pub fn png(scene: &Scene, scale: f64) -> Result<Vec<u8>, RenderError> {
    rasterize(scene, scale, Some(Color::WHITE))?.encode_png().map_err(|e| RenderError::Encode(e.to_string()))
}

fn pixel_size(scene: &Scene, scale: f64) -> Result<(u32, u32), RenderError> {
    let side = |v: f64| {
        let px = (v * scale).ceil();
        if px.is_finite() && px >= 1.0 && px <= f64::from(MAX_SIDE) { Some(px as u32) } else { None }
    };
    let (Some(w), Some(h)) = (side(scene.width), side(scene.height)) else {
        return Err(RenderError::Invalid(format!("cannot draw {} × {} at scale {scale}", scene.width, scene.height)));
    };
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(RenderError::TooLarge(w, h));
    }
    Ok((w, h))
}

fn draw(pix: &mut Pixmap, item: &Item, t: Transform) {
    match item {
        Item::Fill { path, color } => {
            if let Some(p) = to_path(path) {
                pix.fill_path(&p, &paint(*color), FillRule::Winding, t, None);
            }
        }
        Item::Stroke { path, color, width, dash, round } => {
            let dash = dash.and_then(|d| StrokeDash::new(vec![d.on as f32, d.off as f32], 0.0));
            stroke(pix, path, *color, *width, dash, *round, t);
        }
        Item::Text { color, .. } => {
            if let Some((path, width)) = item.text_strokes() {
                stroke(pix, &path, *color, width, None, true, t);
            }
        }
    }
}

fn stroke(pix: &mut Pixmap, path: &BezPath, color: Color, width: f64, dash: Option<StrokeDash>, round: bool, t: Transform) {
    let Some(p) = to_path(path) else { return };
    if !(width.is_finite() && width > 0.0) {
        return;
    }
    let (line_cap, line_join) = if round { (LineCap::Round, LineJoin::Round) } else { (LineCap::Butt, LineJoin::Miter) };
    let s = Stroke { width: width as f32, line_cap, line_join, dash, ..Stroke::default() };
    pix.stroke_path(&p, &paint(color), &s, t, None);
}

fn paint(c: Color) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(ts_color(c));
    p.anti_alias = true;
    p
}

fn ts_color(c: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c.r, c.g, c.b, c.a)
}

/// kurbo → tiny-skia; `None` when empty or not finite.
fn to_path(p: &BezPath) -> Option<tiny_skia::Path> {
    let mut b = PathBuilder::new();
    for el in p.elements() {
        let ok = |pts: &[framecraft_geom::Point]| pts.iter().all(|q| q.x.is_finite() && q.y.is_finite() && q.x.abs() < 1e7 && q.y.abs() < 1e7);
        match *el {
            PathEl::MoveTo(a) if ok(&[a]) => b.move_to(a.x as f32, a.y as f32),
            PathEl::LineTo(a) if ok(&[a]) => b.line_to(a.x as f32, a.y as f32),
            PathEl::QuadTo(c, a) if ok(&[c, a]) => b.quad_to(c.x as f32, c.y as f32, a.x as f32, a.y as f32),
            PathEl::CurveTo(c1, c2, a) if ok(&[c1, c2, a]) => b.cubic_to(c1.x as f32, c1.y as f32, c2.x as f32, c2.y as f32, a.x as f32, a.y as f32),
            PathEl::ClosePath => b.close(),
            _ => return None,
        }
    }
    b.finish()
}
