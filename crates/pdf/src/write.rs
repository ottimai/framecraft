//! Scenes to PDF pages with krilla: every fill, stroke and label stays vector.

use framecraft_geom::BezPath;
use framecraft_geom::kurbo::PathEl;
use framecraft_render::{Color, Item, Scene};
use krilla::color::rgb;
use krilla::geom::{Path, PathBuilder};
use krilla::num::NormalizedF32;
use krilla::paint::{Fill, FillRule, LineCap, LineJoin, Stroke, StrokeDash};
use krilla::surface::Surface;

use crate::PdfError;

/// The longest page side PDF readers handle (pt; the PDF limit is 14 400).
pub const MAX_PAGE_SIDE: f64 = 14_400.0;

/// `pages` as a PDF, one page each, sized in points.
pub fn to_pdf(pages: &[Scene], title: &str) -> Result<Vec<u8>, PdfError> {
    if pages.is_empty() {
        return Err(PdfError::Empty);
    }
    let mut pdf = krilla::Document::new();
    let mut meta = krilla::metadata::Metadata::new().creator("FrameCraft".into()).producer("FrameCraft".into());
    let title: String = title.chars().take(1024).collect();
    if !title.trim().is_empty() {
        meta = meta.title(title);
    }
    pdf.set_metadata(meta);
    for scene in pages {
        let (w, h) = (scene.width, scene.height);
        if !(w.is_finite() && h.is_finite() && w >= 1.0 && h >= 1.0 && w <= MAX_PAGE_SIDE && h <= MAX_PAGE_SIDE) {
            return Err(PdfError::PageSize(w, h));
        }
        let size = krilla::geom::Size::from_wh(w as f32, h as f32).ok_or(PdfError::PageSize(w, h))?;
        let mut page = pdf.start_page_with(krilla::page::PageSettings::new(size));
        let mut s = page.surface();
        for item in &scene.items {
            draw(&mut s, item);
        }
        s.finish();
        page.finish();
    }
    pdf.finish().map_err(|e| PdfError::Write(format!("{e:?}")))
}

fn draw(s: &mut Surface, item: &Item) {
    match item {
        Item::Fill { path, color } => {
            let Some(p) = to_path(path) else { return };
            s.set_stroke(None);
            s.set_fill(Some(Fill { paint: paint(*color), opacity: opacity(*color), rule: FillRule::NonZero }));
            s.draw_path(&p);
            s.set_fill(None);
        }
        Item::Stroke { path, color, width, dash, round } => {
            let dash = dash.filter(|d| d.on.is_finite() && d.off.is_finite() && d.on > 0.0 && d.off >= 0.0);
            let dash = dash.map(|d| StrokeDash { array: vec![d.on as f32, d.off as f32], offset: 0.0 });
            stroke(s, path, *color, *width, dash, *round);
        }
        Item::Text { color, .. } => {
            if let Some((path, width)) = item.text_strokes() {
                stroke(s, &path, *color, width, None, true);
            }
        }
    }
}

fn stroke(s: &mut Surface, path: &BezPath, color: Color, width: f64, dash: Option<StrokeDash>, round: bool) {
    if !(width.is_finite() && width > 0.0 && width < 1e4) {
        return;
    }
    let Some(p) = to_path(path) else { return };
    let (line_cap, line_join) = if round { (LineCap::Round, LineJoin::Round) } else { (LineCap::Butt, LineJoin::Miter) };
    s.set_fill(None);
    s.set_stroke(Some(Stroke { paint: paint(color), width: width as f32, line_cap, line_join, opacity: opacity(color), dash, ..Stroke::default() }));
    s.draw_path(&p);
    s.set_stroke(None);
}

fn paint(c: Color) -> krilla::paint::Paint {
    rgb::Color::new(c.r, c.g, c.b).into()
}

fn opacity(c: Color) -> NormalizedF32 {
    NormalizedF32::new(f32::from(c.a) / 255.0).unwrap_or(NormalizedF32::ONE)
}

/// kurbo → krilla; `None` when empty or a point is not finite or out of range.
fn to_path(p: &BezPath) -> Option<Path> {
    let ok = |pts: &[framecraft_geom::Point]| pts.iter().all(|q| q.x.is_finite() && q.y.is_finite() && q.x.abs() < 1e7 && q.y.abs() < 1e7);
    let mut b = PathBuilder::new();
    for el in p.elements() {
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
