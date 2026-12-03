//! The 3D view (`view.3d`): the selected item's window drawn in 3D in place of its elevation,
//! seen through a camera that turns round it, as the incumbent's 3D preview (its View3D program)
//! shows a style. The camera is kept in the session, so an agent or a script can set the view,
//! take a screenshot and get the same picture again; it is not part of the job.

use framecraft_render::Camera;
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::params::{get, opt_bool, opt_num, opt_string, shown};
use crate::{Result, Session, bad, spec};

/// Whether the 3D view is shown, and how.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View3d {
    pub show: bool,
    pub camera: Camera,
    /// The glass drawn (else the window is seen as if unglazed).
    pub glass: bool,
}

impl Default for View3d {
    fn default() -> View3d {
        View3d { show: false, camera: Camera::default(), glass: true }
    }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![spec!(
        "view.3d",
        "3D view",
        "{show? (true shows the 3D view and false the elevation; default: shown when the camera is set, else switches between them), \
         view? (inside: in front of the inside | outside: in front of the outside | corner: from a corner, inside), \
         yaw? (°; turned round the vertical from in front of the inside, positive to the right), pitch? (°; above the horizontal, at most 89), \
         zoom? (default 1: the whole window; 0.2–20), pan? (two numbers: right then down, as shares of the view's shorter side; each within ±5), \
         glass? (whether the glass shows; default true)}",
        false,
        view_3d
    )]
}

fn view_3d(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "view.3d";
    let mut v = s.view3d;
    // Setting the camera shows the view; `view.3d` alone switches between it and the elevation.
    let setting = ["view", "yaw", "pitch", "zoom", "pan", "glass"].iter().any(|k| get(p, k).is_some());
    v.show = opt_bool(cmd, p, "show")?.unwrap_or(setting || !v.show);
    match opt_string(cmd, p, "view")?.as_deref().map(str::trim) {
        None | Some("") => {}
        Some("inside") => v.camera = Camera::INSIDE,
        Some("outside") => v.camera = Camera::OUTSIDE,
        Some("corner") => v.camera = Camera::default(),
        Some(other) => return Err(bad(cmd, format!("`view` must be inside, outside or corner (got `{other}`)"))),
    }
    let mut cam = v.camera;
    for (key, slot) in [("yaw", &mut cam.yaw), ("pitch", &mut cam.pitch), ("zoom", &mut cam.zoom)] {
        if let Some(n) = opt_num(cmd, p, key)? {
            if !n.is_finite() {
                return Err(bad(cmd, format!("`{key}` must be a finite number")));
            }
            *slot = n;
        }
    }
    if let Some(n) = opt_num(cmd, p, "zoom")?
        && !(framecraft_render::view3d::ZOOM.contains(&n))
    {
        return Err(bad(cmd, "`zoom` must be from 0.2 to 20"));
    }
    if let Some(pan) = get(p, "pan") {
        let xy = pan.as_array().filter(|a| a.len() == 2).and_then(|a| Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?]));
        match xy {
            Some(xy) if xy.iter().all(|c| c.is_finite() && c.abs() <= framecraft_render::view3d::MAX_PAN) => cam.pan = xy,
            _ => return Err(bad(cmd, format!("`pan` must be [right, down], each from -5 to 5 (got {})", shown(pan)))),
        }
    }
    v.camera = cam.clamped();
    if let Some(g) = opt_bool(cmd, p, "glass")? {
        v.glass = g;
    }
    s.view3d = v;
    Ok(describe(&v))
}

/// The view as a command's result.
pub fn describe(v: &View3d) -> Value {
    let c = v.camera;
    json!({"show": v.show, "yaw": c.yaw, "pitch": c.pitch, "zoom": c.zoom, "pan": c.pan, "glass": v.glass})
}
