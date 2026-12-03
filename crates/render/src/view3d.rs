//! A 3D model seen through a camera turning round it, drawn into pixels by a small software
//! renderer: every triangle filled with a depth buffer and shaded by the light falling on it, the
//! glass blended over what lies behind it, an outline where the depth jumps (a member's edge
//! against what is behind it). It needs no graphics card, so the window, a PNG export, the CLI
//! and the browser build all draw the same picture.

use tiny_skia::Pixmap;

use crate::model3d::{Model, Tri};
use crate::{Color, MAX_PIXELS, MAX_SIDE, RenderError};

/// The camera's field of view, top to bottom (degrees).
const FOV_DEG: f64 = 28.0;
/// The steepest the camera looks down or up (degrees).
pub const MAX_PITCH: f64 = 89.0;
/// The nearest and farthest zoom.
pub const ZOOM: std::ops::RangeInclusive<f64> = 0.2..=20.0;
/// A pan as a share of the view's shorter side, at most.
pub const MAX_PAN: f64 = 5.0;
/// The share of light every face gets, lit or not.
const AMBIENT: f32 = 0.38;
/// How much darker an outline is.
const OUTLINE: f32 = 0.45;

/// Where the camera looks from: turned `yaw` degrees round the vertical axis from straight in
/// front of the window's inside (positive turns it to the right), tilted `pitch` degrees above
/// it, `zoom` times nearer than the view that fits the whole window, and its picture moved by
/// `pan` (a share of the view's shorter side, right and down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub yaw: f64,
    pub pitch: f64,
    pub zoom: f64,
    pub pan: [f64; 2],
}

impl Default for Camera {
    /// From the inside, a little to the right and above: the depth shows.
    fn default() -> Camera {
        Camera { yaw: 28.0, pitch: 16.0, zoom: 1.0, pan: [0.0, 0.0] }
    }
}

impl Camera {
    /// Straight in front of the inside, as the elevation is drawn.
    pub const INSIDE: Camera = Camera { yaw: 0.0, pitch: 0.0, zoom: 1.0, pan: [0.0, 0.0] };
    /// Straight in front of the outside.
    pub const OUTSIDE: Camera = Camera { yaw: 180.0, pitch: 0.0, zoom: 1.0, pan: [0.0, 0.0] };

    /// The camera with every value finite and in range: the yaw within ±180°, the pitch, zoom and
    /// pan within their limits.
    pub fn clamped(self) -> Camera {
        let finite = |v: f64, d: f64| if v.is_finite() { v } else { d };
        // Into (-180, 180]: straight in front of the outside reads 180, not -180.
        let yaw = 180.0 - (180.0 - finite(self.yaw, 0.0)).rem_euclid(360.0);
        let pitch = finite(self.pitch, 0.0).clamp(-MAX_PITCH, MAX_PITCH);
        let zoom = finite(self.zoom, 1.0).clamp(*ZOOM.start(), *ZOOM.end());
        let pan = [finite(self.pan[0], 0.0).clamp(-MAX_PAN, MAX_PAN), finite(self.pan[1], 0.0).clamp(-MAX_PAN, MAX_PAN)];
        Camera { yaw, pitch, zoom, pan }
    }
}

/// How the picture looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// The background, top to bottom.
    pub sky: [Color; 2],
    /// The glass drawn; else seen through as if it were not there.
    pub glass: bool,
    /// Outlines where the depth jumps.
    pub outlines: bool,
    /// Each pixel drawn from `samples` × `samples` samples (1–4): smoother edges, slower.
    pub samples: u32,
}

impl Default for Look {
    fn default() -> Look {
        Look { sky: [Color::rgb(246, 248, 251), Color::rgb(214, 220, 228)], glass: true, outlines: true, samples: 1 }
    }
}

/// A model point as the camera sees it: on the screen (px) and its distance from the camera.
#[derive(Debug, Clone, Copy)]
struct Seen {
    x: f32,
    y: f32,
    /// 1 / distance: larger is nearer.
    w: f32,
}

/// The camera's view of a model: its turn, its distance and the screen's scale and centre.
struct Projection {
    rot: [[f64; 3]; 3],
    center: [f64; 3],
    distance: f64,
    focal: f64,
    origin: [f64; 2],
}

impl Projection {
    fn new(model: &Model, cam: Camera, w: u32, h: u32) -> Projection {
        let (yaw, pitch) = (cam.yaw.to_radians(), cam.pitch.to_radians());
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        // Turn the model by −yaw round y, then tilt it by pitch round x: the camera stays on +z.
        let ry = [[cy, 0.0, -sy], [0.0, 1.0, 0.0], [sy, 0.0, cy]];
        let rx = [[1.0, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]];
        let mut rot = [[0.0; 3]; 3];
        for (i, row) in rot.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|k| rx[i][k] * ry[k][j]).sum();
            }
        }
        let half = (FOV_DEG / 2.0).to_radians();
        let radius = model.radius().max(1.0);
        let distance = radius / half.sin();
        let short = f64::from(w.min(h));
        let focal = short / 2.0 / half.tan() * cam.zoom;
        let origin = [f64::from(w) / 2.0 + cam.pan[0] * short, f64::from(h) / 2.0 + cam.pan[1] * short];
        Projection { rot, center: model.center(), distance, focal, origin }
    }

    /// A model direction turned as the camera sees it.
    fn turn(&self, v: [f64; 3]) -> [f64; 3] {
        let r = &self.rot;
        [
            r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2],
            r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2],
            r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2],
        ]
    }

    fn see(&self, p: [f32; 3]) -> Option<Seen> {
        let v = self.turn([f64::from(p[0]) - self.center[0], f64::from(p[1]) - self.center[1], f64::from(p[2]) - self.center[2]]);
        let depth = self.distance - v[2];
        if !(depth.is_finite() && depth > 1e-3) {
            return None;
        }
        let x = self.origin[0] + self.focal * v[0] / depth;
        let y = self.origin[1] - self.focal * v[1] / depth;
        (x.is_finite() && y.is_finite()).then_some(Seen { x: x as f32, y: y as f32, w: (1.0 / depth) as f32 })
    }
}

/// The light a triangle gets, from its normal as the camera sees it: a key light from above, to
/// the left and in front, either side of the face lit alike.
fn shade(proj: &Projection, t: &Tri) -> f32 {
    let p = t.p.map(|v| v.map(f64::from));
    let u = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    let v = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    let n = proj.turn([u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]);
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if !(len.is_finite() && len > 0.0) {
        return AMBIENT;
    }
    let light = [-0.35, 0.55, 0.76];
    let fill = [0.5, -0.2, 0.84];
    let dot = |l: [f64; 3]| ((n[0] * l[0] + n[1] * l[1] + n[2] * l[2]) / len).abs();
    let lit = 0.62 * dot(light) + 0.18 * dot(fill);
    (AMBIENT + lit as f32).min(1.0)
}

/// The pixels one frame draws into: colour and depth (1 / distance, 0 where nothing is).
struct Frame {
    w: usize,
    h: usize,
    rgb: Vec<[f32; 3]>,
    depth: Vec<f32>,
}

impl Frame {
    /// Fills triangle `s` with `color` where it is nearer than what is there, or blends it over
    /// what is there by `alpha` (then the depth is kept).
    fn fill(&mut self, s: [Seen; 3], color: [f32; 3], alpha: Option<f32>) {
        let [a, b, c] = s;
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if !(area.is_finite() && area.abs() > 1e-9) {
            return;
        }
        let (w, h) = (self.w as f32, self.h as f32);
        let x0 = a.x.min(b.x).min(c.x).floor().max(0.0);
        let x1 = a.x.max(b.x).max(c.x).ceil().min(w - 1.0);
        let y0 = a.y.min(b.y).min(c.y).floor().max(0.0);
        let y1 = a.y.max(b.y).max(c.y).ceil().min(h - 1.0);
        if !(x0 <= x1 && y0 <= y1) {
            return;
        }
        let edge = |p: Seen, q: Seen, x: f32, y: f32| (q.x - p.x) * (y - p.y) - (q.y - p.y) * (x - p.x);
        for py in (y0 as usize)..=(y1 as usize) {
            let y = py as f32 + 0.5;
            for px in (x0 as usize)..=(x1 as usize) {
                let x = px as f32 + 0.5;
                let (l0, l1, l2) = (edge(b, c, x, y) / area, edge(c, a, x, y) / area, edge(a, b, x, y) / area);
                if l0 < 0.0 || l1 < 0.0 || l2 < 0.0 {
                    continue;
                }
                let depth = l0 * a.w + l1 * b.w + l2 * c.w;
                let i = py * self.w + px;
                let (Some(d), Some(rgb)) = (self.depth.get_mut(i), self.rgb.get_mut(i)) else { continue };
                if depth <= *d {
                    continue;
                }
                match alpha {
                    None => {
                        *d = depth;
                        *rgb = color;
                    }
                    Some(al) => {
                        for k in 0..3 {
                            rgb[k] = rgb[k] * (1.0 - al) + color[k] * al;
                        }
                    }
                }
            }
        }
    }
}

fn linear(c: Color) -> [f32; 3] {
    [f32::from(c.r) / 255.0, f32::from(c.g) / 255.0, f32::from(c.b) / 255.0]
}

/// The model drawn `width` × `height` pixels through `cam`.
pub fn render(model: &Model, cam: Camera, width: u32, height: u32, look: &Look) -> Result<Pixmap, RenderError> {
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
        return Err(RenderError::Invalid(format!("a {width} × {height} px view cannot be drawn")));
    }
    let n = look.samples.clamp(1, 4);
    let (w, h) = (width * n, height * n);
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(RenderError::TooLarge(width, height));
    }
    let cam = cam.clamped();
    let proj = Projection::new(model, cam, w, h);
    let (wu, hu) = (w as usize, h as usize);
    let mut frame = Frame { w: wu, h: hu, rgb: Vec::with_capacity(wu * hu), depth: vec![0.0; wu * hu] };
    let (top, bottom) = (linear(look.sky[0]), linear(look.sky[1]));
    for y in 0..hu {
        let t = y as f32 / (hu.max(2) - 1) as f32;
        let c = [0, 1, 2].map(|k| top[k] + (bottom[k] - top[k]) * t);
        frame.rgb.extend(std::iter::repeat_n(c, wu));
    }
    let seen = |t: &Tri| -> Option<[Seen; 3]> { Some([proj.see(t.p[0])?, proj.see(t.p[1])?, proj.see(t.p[2])?]) };
    for t in model.tris.iter().filter(|t| !t.part.is_clear()) {
        if let Some(s) = seen(t) {
            let k = shade(&proj, t);
            frame.fill(s, linear(t.color).map(|c| c * k), None);
        }
    }
    if look.outlines {
        outline(&mut frame, n, proj.distance);
    }
    if look.glass {
        // Far to near, each blended over what is behind it.
        let mut clear: Vec<(f32, [Seen; 3], &Tri)> =
            model.tris.iter().filter(|t| t.part.is_clear()).filter_map(|t| seen(t).map(|s| ((s[0].w + s[1].w + s[2].w) / 3.0, s, t))).collect();
        clear.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, s, t) in clear {
            let k = shade(&proj, t);
            let alpha = f32::from(t.color.a) / 255.0;
            frame.fill(s, linear(t.color).map(|c| (c * (0.55 + 0.45 * k)).min(1.0)), Some(alpha));
        }
    }
    let mut pix = Pixmap::new(width, height).ok_or(RenderError::TooLarge(width, height))?;
    let data = pix.data_mut();
    let (nu, inv) = (n as usize, 1.0 / (n * n) as f32);
    for y in 0..height as usize {
        for x in 0..width as usize {
            let mut sum = [0.0f32; 3];
            for sy in 0..nu {
                for sx in 0..nu {
                    if let Some(c) = frame.rgb.get((y * nu + sy) * wu + x * nu + sx) {
                        for k in 0..3 {
                            sum[k] += c[k];
                        }
                    }
                }
            }
            let i = (y * width as usize + x) * 4;
            if let Some(px) = data.get_mut(i..i + 4) {
                for k in 0..3 {
                    px[k] = (sum[k] * inv * 255.0).round().clamp(0.0, 255.0) as u8;
                }
                px[3] = 255;
            }
        }
    }
    Ok(pix)
}

/// Darkens the pixels where the depth jumps (a member's edge against what lies behind it, or
/// against the background). The depth buffer holds 1 / distance, which runs evenly across any
/// flat face on the screen, so its second difference is about nothing on a face, however slanted,
/// and large where one face ends in front of another: a jump of a few millimetres at the camera's
/// `distance` is an outline. With `samples` per pixel the outline is widened to stay a pixel wide.
fn outline(frame: &mut Frame, samples: u32, distance: f64) {
    let (w, h) = (frame.w, frame.h);
    let k = (2.0 / distance.max(1.0)) as f32;
    let depth = |x: usize, y: usize| frame.depth.get(y * w + x).copied().unwrap_or(0.0);
    let jump = |a: f32, b: f32, c: f32| {
        let m = a.max(b).max(c);
        m > 0.0 && (a - 2.0 * b + c).abs() > k * m
    };
    let mut edge = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let b = depth(x, y);
            let across = x > 0 && x + 1 < w && jump(depth(x - 1, y), b, depth(x + 1, y));
            let down = y > 0 && y + 1 < h && jump(depth(x, y - 1), b, depth(x, y + 1));
            if (across || down)
                && let Some(e) = edge.get_mut(y * w + x)
            {
                *e = true;
            }
        }
    }
    let reach = samples.saturating_sub(1) as usize;
    for y in 0..h {
        for x in 0..w {
            let near = (y.saturating_sub(reach)..=(y + reach).min(h - 1))
                .any(|ny| (x.saturating_sub(reach)..=(x + reach).min(w - 1)).any(|nx| edge.get(ny * w + nx).copied().unwrap_or(false)));
            if near && let Some(c) = frame.rgb.get_mut(y * w + x) {
                for v in c.iter_mut() {
                    *v *= 1.0 - OUTLINE;
                }
            }
        }
    }
}

/// The model drawn as a PNG.
pub fn png(model: &Model, cam: Camera, width: u32, height: u32, look: &Look) -> Result<Vec<u8>, RenderError> {
    render(model, cam, width, height, look)?.encode_png().map_err(|e| RenderError::Encode(e.to_string()))
}

/// The model as a binary STL file (millimetres, z up: x along the window, y through the wall from
/// the inside out, z up), without the glass when `glass` is false.
pub fn stl(model: &Model, glass: bool) -> Vec<u8> {
    let tris: Vec<&Tri> = model.tris.iter().filter(|t| glass || !t.part.is_clear()).collect();
    let mut out = Vec::with_capacity(84 + tris.len() * 50);
    let mut header = [b' '; 80];
    let name = b"FrameCraft 3D model, mm";
    if let Some(h) = header.get_mut(..name.len()) {
        h.copy_from_slice(name);
    }
    out.extend_from_slice(&header);
    out.extend_from_slice(&u32::try_from(tris.len()).unwrap_or(u32::MAX).to_le_bytes());
    for t in tris {
        // Model x right, y up, z inwards → x right, y outwards, z up (right-handed both).
        let p = t.p.map(|v| [v[0], -v[2], v[1]]);
        let u = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let v = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let n = if len > 0.0 && len.is_finite() { n.map(|c| c / len) } else { [0.0; 3] };
        for c in n.iter().chain(p.iter().flatten()) {
            out.extend_from_slice(&c.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

#[cfg(test)]
#[path = "view3d_tests.rs"]
mod tests;
