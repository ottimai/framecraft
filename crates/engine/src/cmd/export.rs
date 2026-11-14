//! Printouts and pictures: the job's PDF printouts (style sheets, materials, cutting list, bar
//! plan, estimate), one at a time or together, and a position's elevation as a PNG.

use std::path::PathBuf;

use framecraft_calc::bom;
use framecraft_pdf::Printout;
use framecraft_render::{MAX_SIDE, View, elevation, png};
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::cmd::file::path_param;
use crate::cmd::position::target;
use crate::params::{get, opt_bool, opt_num, shown};
use crate::{Result, Session, bad, file_access, spec};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!(
            "export.pdf",
            "Print",
            "{path (.pdf), printouts? (a list of style-sheets|materials|cutting-list|bar-plan|estimate; default: all)}",
            false,
            pdf
        ),
        spec!(
            "export.png",
            "Export picture…",
            "{path (.png), id? (default: the selected position), width? (px, default 800), height? (px, default 800), \
             scale? (default 1), dimensions? (default true)}",
            false,
            picture
        ),
        spec!("print.styleSheets", "Style drawings", "{path (.pdf)}", false, style_sheets),
        spec!("print.materials", "BOM per item", "{path (.pdf)}", false, materials),
        spec!("print.cuttingList", "Cutting list", "{path (.pdf)}", false, cutting_list),
        spec!("print.barPlan", "Optimized cutting list", "{path (.pdf)}", false, bar_plan),
        spec!("print.estimate", "Estimate", "{path (.pdf)}", false, estimate),
    ]
}

/// The printouts `printouts` lists (an array of ids, or one id), else all of them.
fn printouts(cmd: &str, p: &Value) -> Result<Vec<Printout>> {
    let ids: Vec<String> = match get(p, "printouts") {
        None => return Ok(Printout::ALL.to_vec()),
        Some(Value::String(one)) => one.split(',').map(str::to_string).collect(),
        Some(Value::Array(list)) => list.iter().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| shown(v))).collect(),
        Some(v) => return Err(bad(cmd, format!("`printouts` must be a list of printout ids (got {})", shown(v)))),
    };
    let known = || Printout::ALL.iter().map(|k| k.id()).collect::<Vec<_>>().join(", ");
    let mut out = Vec::new();
    for id in ids.iter().take(Printout::ALL.len() * 4) {
        let printout = Printout::parse(id)
            .ok_or_else(|| bad(cmd, format!("no printout `{}` (there are {})", id.chars().take(64).collect::<String>(), known())))?;
        if !out.contains(&printout) {
            out.push(printout);
        }
    }
    if out.is_empty() {
        return Err(bad(cmd, format!("`printouts` is empty (there are {})", known())));
    }
    Ok(out)
}

/// Print `which` of the active job to `path`.
fn print_to(s: &Session, path: PathBuf, which: &[Printout]) -> Result<Value> {
    let doc = s.doc()?;
    let bytes = framecraft_pdf::print(&doc.job, &doc.catalog, which)?;
    file_access::write(&path, &bytes)?;
    let ids: Vec<&str> = which.iter().map(|k| k.id()).collect();
    Ok(json!({"path": crate::session::path_text(Some(&path)), "printouts": ids, "bytes": bytes.len()}))
}

fn pdf(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "export.pdf";
    let path = path_param(cmd, p)?;
    let which = printouts(cmd, p)?;
    print_to(s, path, &which)
}

fn one(s: &Session, cmd: &str, p: &Value, which: Printout) -> Result<Value> {
    let path = path_param(cmd, p)?;
    print_to(s, path, &[which])
}

fn style_sheets(s: &mut Session, p: &Value) -> Result<Value> {
    one(s, "print.styleSheets", p, Printout::StyleSheets)
}

fn materials(s: &mut Session, p: &Value) -> Result<Value> {
    one(s, "print.materials", p, Printout::Materials)
}

fn cutting_list(s: &mut Session, p: &Value) -> Result<Value> {
    one(s, "print.cuttingList", p, Printout::CuttingList)
}

fn bar_plan(s: &mut Session, p: &Value) -> Result<Value> {
    one(s, "print.barPlan", p, Printout::BarPlan)
}

fn estimate(s: &mut Session, p: &Value) -> Result<Value> {
    one(s, "print.estimate", p, Printout::Estimate)
}

/// A side of the picture in pixels: a whole-ish number from 16 to the raster cap.
fn side(cmd: &str, p: &Value, key: &str) -> Result<f64> {
    let v = opt_num(cmd, p, key)?.unwrap_or(800.0);
    if !(16.0..=f64::from(MAX_SIDE)).contains(&v) {
        return Err(bad(cmd, format!("`{key}` must be from 16 to {MAX_SIDE} pixels")));
    }
    Ok(v.round())
}

fn picture(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "export.png";
    let path = path_param(cmd, p)?;
    let id = target(s, cmd, p)?;
    let (width, height) = (side(cmd, p, "width")?, side(cmd, p, "height")?);
    let scale = opt_num(cmd, p, "scale")?.unwrap_or(1.0);
    if !(0.1..=8.0).contains(&scale) {
        return Err(bad(cmd, "`scale` must be from 0.1 to 8"));
    }
    let doc = s.doc()?;
    let pos = doc.job.position(id)?;
    let mut view = View::new(width, height);
    view.dimensions = opt_bool(cmd, p, "dimensions")?.unwrap_or(true);
    // Without a calculation (a series the catalog lacks) the drawing is a schematic.
    let calc = bom(pos, &doc.catalog).ok();
    let drawing = elevation(&pos.style, calc.as_ref(), &view)?;
    let bytes = png(&drawing.scene, scale)?;
    file_access::write(&path, &bytes)?;
    Ok(json!({
        "path": crate::session::path_text(Some(&path)),
        "id": id,
        "width": (width * scale).ceil(),
        "height": (height * scale).ceil(),
        "toScale": calc.is_some(),
        "bytes": bytes.len(),
    }))
}
