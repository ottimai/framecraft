//! The style designer: split a position's frame with mullions and transoms, pick each light's
//! opening and glass, size the parts and the whole.
//!
//! A command names its position with `id` (default: the selected one) and its cell with `cell`, a
//! path such as `0.1` (default: the selected cell; `""` is the whole style).

use framecraft_doc::{Cell, CellPath, Dir, Hand, Opening, Style};
use framecraft_geom::limits;
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::cmd::job::to_json;
use crate::cmd::position::target;
use crate::params::{get, opt_count, opt_num, opt_string, req_num, req_string};
use crate::{EngineError, Result, Selection, Session, bad, spec};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!(
            "style.split",
            "Split",
            "{id?, cell?, direction (vertical: side by side, with mullions | horizontal: stacked, with transoms), parts? (default 2)}",
            true,
            split
        ),
        spec!("style.addMullion", "Mullion", "{id?, cell?, parts? (default 2: one mullion)}", true, add_mullion),
        spec!("style.addTransom", "Transom", "{id?, cell?, parts? (default 2: one transom)}", true, add_transom),
        spec!("style.merge", "Merge", "{id?, cell? (a split, or a light: its split)}", true, merge),
        spec!("style.setOpening", "Swing casement", OPENING_DOC, true, set_opening),
        spec!("style.changeOpeningSide", "Change opening side", "{id?, cell?}", true, change_side),
        spec!("style.setGlass", "Glass", "{id?, cell?, glass (a catalog glass code; \"\": the position's glass)}", true, set_glass),
        spec!("style.setPartSize", "Part size", "{id?, cell?, size (mm; 0 shares what the sized parts leave)}", true, set_part_size),
        spec!("style.resize", "Change sizes", "{id?, width? (mm), height? (mm)}", true, resize),
        spec!("style.reset", "4-sided right-angle opening", "{id?, width?, height? (default: the current size)}", true, reset),
        spec!("style.threshold", "Threshold", "{id?, threshold (auto: under a door | always | never)}", true, threshold),
        spec!("style.info", "Style details", "{id?}", false, info),
    ]
}

const OPENING_DOC: &str = "{id?, cell?, opening (fixed|casement_left|casement_right|casement_left_out|casement_right_out|\
                           tilt_turn_left|tilt_turn_right|hopper|awning|door_left|door_right|door_left_out|door_right_out)}";

/// The position and cell a command acts on.
fn place(s: &Session, cmd: &str, p: &Value) -> Result<(u64, CellPath)> {
    let id = target(s, cmd, p)?;
    let cell = opt_string(cmd, p, "cell")?;
    Ok((id, s.cell_or_selected(cmd, id, cell.as_deref())?))
}

/// Edit position `id`'s style with `f`, keeping the change only when the position stays valid.
fn edit(s: &mut Session, cmd: &str, id: u64, f: impl FnOnce(&mut Style) -> framecraft_doc::Result<()>) -> Result<()> {
    s.job_mut()?.update_position(id, |pos| f(&mut pos.style)).map_err(crate::refused(cmd))
}

fn select(s: &mut Session, id: u64, cell: CellPath) {
    s.set_selection(Selection { position: Some(id), cell });
}

fn parts(cmd: &str, p: &Value) -> Result<usize> {
    let n = opt_count(cmd, p, "parts", limits::MAX_SPLIT_PARTS as u64)?.unwrap_or(2);
    if n < 2 {
        return Err(bad(cmd, format!("`parts` must be from 2 to {}", limits::MAX_SPLIT_PARTS)));
    }
    Ok(usize::try_from(n).unwrap_or(2))
}

/// Split the cell into `parts` copies of its light, and select the first.
fn split_cell(s: &mut Session, cmd: &str, p: &Value, dir: Dir) -> Result<Value> {
    let (id, cell) = place(s, cmd, p)?;
    let n = parts(cmd, p)?;
    edit(s, cmd, id, |st| st.split(&cell, dir, n))?;
    let first = cell.child(0);
    select(s, id, first.clone());
    let cells: Vec<String> = (0..n).map(|i| cell.child(i).to_string()).collect();
    Ok(json!({"id": id, "split": cell.to_string(), "cells": cells, "selected": first.to_string()}))
}

fn split(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.split";
    let text = req_string(cmd, p, "direction")?;
    let dir = Dir::parse(text.trim()).ok_or_else(|| bad(cmd, "`direction` must be \"vertical\" or \"horizontal\""))?;
    split_cell(s, cmd, p, dir)
}

fn add_mullion(s: &mut Session, p: &Value) -> Result<Value> {
    split_cell(s, "style.addMullion", p, Dir::Vertical)
}

fn add_transom(s: &mut Session, p: &Value) -> Result<Value> {
    split_cell(s, "style.addTransom", p, Dir::Horizontal)
}

fn merge(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.merge";
    let (id, mut cell) = place(s, cmd, p)?;
    // A light stands for the split it is part of.
    if matches!(s.job()?.position(id)?.style.cell(&cell)?, Cell::Light(_)) {
        cell = cell
            .parent()
            .map(|(parent, _)| parent)
            .ok_or_else(|| EngineError::Disabled(cmd.into(), "the style is one light: there is nothing to merge".into()))?;
    }
    edit(s, cmd, id, |st| st.merge(&cell))?;
    select(s, id, cell.clone());
    Ok(json!({"id": id, "cell": cell.to_string()}))
}

fn set_opening(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.setOpening";
    let (id, cell) = place(s, cmd, p)?;
    let name = req_string(cmd, p, "opening")?;
    let opening = Opening::parse(name.trim()).ok_or_else(|| bad(cmd, format!("`opening` must be one of {}", Opening::NAMES.join(", "))))?;
    edit(s, cmd, id, |st| st.set_opening(&cell, opening))?;
    Ok(json!({"id": id, "cell": cell.to_string(), "opening": opening.name()}))
}

fn change_side(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.changeOpeningSide";
    let (id, cell) = place(s, cmd, p)?;
    let light = s.job()?.position(id)?.style.light(&cell).map_err(crate::refused(cmd))?.clone();
    let flip = |h: Hand| match h {
        Hand::Left => Hand::Right,
        Hand::Right => Hand::Left,
    };
    let opening = match light.opening {
        Opening::Casement { hinge, outward } => Opening::Casement { hinge: flip(hinge), outward },
        Opening::TiltTurn { hinge } => Opening::TiltTurn { hinge: flip(hinge) },
        Opening::Door { hinge, outward } => Opening::Door { hinge: flip(hinge), outward },
        other => {
            let why = format!("the light opens as `{}`, which has no hinge side to change", other.name());
            return Err(EngineError::Disabled(cmd.into(), why));
        }
    };
    edit(s, cmd, id, |st| st.set_opening(&cell, opening))?;
    Ok(json!({"id": id, "cell": cell.to_string(), "opening": opening.name()}))
}

fn set_glass(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.setGlass";
    let (id, cell) = place(s, cmd, p)?;
    let glass = req_string(cmd, p, "glass")?.trim().to_string();
    let catalog = s.doc()?.catalog.clone();
    if !glass.is_empty() && catalog.glass(&glass).is_err() {
        return Err(bad(cmd, format!("catalog `{}` has no glass `{glass}` (see catalog.info)", catalog.id)));
    }
    let mut light = s.job()?.position(id)?.style.light(&cell).map_err(crate::refused(cmd))?.clone();
    light.glass = glass;
    edit(s, cmd, id, |st| st.set_light(&cell, light))?;
    crate::cmd::ok()
}

fn set_part_size(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.setPartSize";
    let (id, cell) = place(s, cmd, p)?;
    let size = req_num(cmd, p, "size")?;
    let size = if size == 0.0 { None } else { Some(size) };
    edit(s, cmd, id, |st| st.set_part_size(&cell, size))?;
    crate::cmd::ok()
}

/// The size `p` gives, else the style's own.
fn size(cmd: &str, p: &Value, style: &Style) -> Result<(f64, f64)> {
    let width = opt_num(cmd, p, "width")?.unwrap_or(style.width);
    let height = opt_num(cmd, p, "height")?.unwrap_or(style.height);
    Ok((width, height))
}

fn resize(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.resize";
    let id = target(s, cmd, p)?;
    if get(p, "width").is_none() && get(p, "height").is_none() {
        return Err(bad(cmd, "give `width`, `height` or both"));
    }
    let (w, h) = size(cmd, p, &s.job()?.position(id)?.style)?;
    edit(s, cmd, id, |st| st.resize(w, h))?;
    Ok(json!({"id": id, "width": w, "height": h}))
}

fn reset(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.reset";
    let id = target(s, cmd, p)?;
    let (w, h) = size(cmd, p, &s.job()?.position(id)?.style)?;
    edit(s, cmd, id, |st| {
        *st = Style::new(w, h);
        Ok(())
    })?;
    select(s, id, CellPath::root());
    crate::cmd::ok()
}

/// Whether the frame's bottom is a threshold: under a door (the default), always or never.
fn threshold(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.threshold";
    let id = target(s, cmd, p)?;
    let choice = match req_string(cmd, p, "threshold")?.trim() {
        "auto" => None,
        "always" => Some(true),
        "never" => Some(false),
        _ => return Err(bad(cmd, "`threshold` must be one of auto, always, never")),
    };
    edit(s, cmd, id, |st| {
        st.threshold = choice;
        Ok(())
    })?;
    let style = &s.job()?.position(id)?.style;
    let on = style.layout().is_ok_and(|l| style.has_threshold(&l));
    Ok(json!({"id": id, "threshold": style.threshold_name(), "hasThreshold": on}))
}

fn info(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.info";
    let id = target(s, cmd, p)?;
    let style = &s.job()?.position(id)?.style;
    let layout = style.layout().map_err(crate::refused(cmd))?;
    let lights: Vec<Value> = layout
        .regions
        .iter()
        .map(|r| {
            json!({
                "cell": r.path.to_string(),
                "x": r.rect.x0, "y": r.rect.y0, "width": r.rect.width(), "height": r.rect.height(),
                "opening": r.light.opening.name(),
                "glass": r.light.glass,
            })
        })
        .collect();
    let dividers: Vec<Value> = layout
        .dividers
        .iter()
        .map(|d| {
            json!({
                "kind": if d.is_vertical() { "mullion" } else { "transom" },
                "split": d.split.to_string(),
                "index": d.index,
                "at": d.at,
                "from": d.from,
                "to": d.to,
            })
        })
        .collect();
    let sel = s.selection();
    Ok(json!({
        "id": id,
        "width": style.width,
        "height": style.height,
        "tree": to_json(&style.root)?,
        "lights": lights,
        "dividers": dividers,
        "threshold": style.threshold_name(),
        "hasThreshold": style.has_threshold(&layout),
        "selectedCell": (sel.position == Some(id)).then(|| sel.cell.to_string()),
    }))
}
