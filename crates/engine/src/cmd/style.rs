//! The style designer: split a position's frame with mullions and transoms, pick each light's
//! opening and glass, size the parts and the whole.
//!
//! A command names its position with `id` (default: the selected one) and its cell with `cell`, a
//! path such as `0.1` (default: the selected cell; `""` is the whole style).

use framecraft_doc::{Cell, CellPath, Dir, Hand, Meeting, Opening, PieceRef, Style};
use framecraft_geom::{MeetingKind, Side, limits};
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::cmd::job::to_json;
use crate::cmd::position::target;
use crate::params::{get, opt_count, opt_index, opt_num, opt_string, req_num, req_string};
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
        spec!(
            "style.setMeeting",
            "Leaves meeting with no mullion",
            "{id?, cell? (a split of two side-hung lights, or one of them), meeting (none: a mullion between the leaves | rebated: a rebated stile on the second leaf | cover: a cover strip on the second leaf), main? (left: the left leaf opens first | right: the right leaf opens first)}",
            true,
            set_meeting
        ),
        spec!("style.changeOpeningSide", "Change opening side", "{id?, cell?}", true, change_side),
        spec!("style.setGlass", "Glass", "{id?, cell?, glass (a catalog glass code; \"\": the position's glass)}", true, set_glass),
        spec!(
            "style.glazingBead",
            "Glazing bead",
            "{id?, cell? (a light), family (one of the series' bead families, see style.info; \"\": the first holding the glass)}",
            true,
            glazing_bead
        ),
        spec!("style.setPartSize", "Part size", "{id?, cell?, size (mm; 0 shares what the sized parts leave)}", true, set_part_size),
        spec!("style.resize", "Change sizes", "{id?, width? (mm), height? (mm)}", true, resize),
        spec!("style.reset", "4-sided right-angle opening", "{id?, width?, height? (default: the current size)}", true, reset),
        spec!("style.threshold", "Threshold", "{id?, threshold (auto: under a door | always | never)}", true, threshold),
        spec!(
            "style.defineProfiles",
            "Define profiles",
            "{id?, piece (frame: Frame | sash: Sash | bead: Glazing bead | divider: Mullion or transom), cell? (default: the \
             selected cell; a sash's or a bead's light, or a divider's split or one of its lights), side? (top | right | bottom | \
             left; \"\": every side of the piece), divider? (its number in the split, from 0; default: every one), \
             profile (a profile of the position's series; \"\": the series' default, for a bead its family's)}",
            true,
            define_profiles
        ),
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
    let (id, cell) = place(s, cmd, p)?;
    // A light stands for the split it is part of.
    let cell = split_of(s, cmd, id, cell, "there is nothing to merge")?;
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

/// The split `cell` names: itself, or the split a light is part of (`what` says why the whole
/// style being one light won't do).
fn split_of(s: &Session, cmd: &str, id: u64, cell: CellPath, what: &str) -> Result<CellPath> {
    if !matches!(s.job()?.position(id)?.style.cell(&cell).map_err(crate::refused(cmd))?, Cell::Light(_)) {
        return Ok(cell);
    }
    cell.parent().map(|(parent, _)| parent).ok_or_else(|| EngineError::Disabled(cmd.into(), format!("the style is one light: {what}")))
}

/// Makes a split's two leaves meet with no mullion between them, or puts the mullion back.
fn set_meeting(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.setMeeting";
    let (id, cell) = place(s, cmd, p)?;
    let name = req_string(cmd, p, "meeting")?;
    let kind = match name.trim() {
        "none" => None,
        other => Some(MeetingKind::parse(other).ok_or_else(|| bad(cmd, "`meeting` must be one of none, rebated, cover"))?),
    };
    let main = match opt_string(cmd, p, "main")? {
        None => Hand::Right,
        Some(h) => Hand::parse(h.trim()).ok_or_else(|| bad(cmd, "`main` must be left or right"))?,
    };
    let split = split_of(s, cmd, id, cell, "two leaves need a split side by side")?;
    edit(s, cmd, id, |st| st.set_meeting(&split, kind.map(|kind| Meeting { kind, main })))?;
    select(s, id, split.clone());
    Ok(json!({
        "id": id,
        "split": split.to_string(),
        "meeting": kind.map_or("none", MeetingKind::name),
        "main": kind.map(|_| main.name()),
    }))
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

/// Chooses the bead family a light's glazing beads come from (the incumbent's glazing-bead and
/// glass combination, picked from the series' glazing table): its beads for the light's glass,
/// a three-plus-one family's bottom bead at the bottom. Beads chosen for its sides stay.
fn glazing_bead(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.glazingBead";
    let (id, cell) = place(s, cmd, p)?;
    let family = req_string(cmd, p, "family")?.trim().to_string();
    let doc = s.doc()?;
    let series = doc.catalog.series(&doc.job.position(id)?.series).map_err(|e| bad(cmd, e.to_string()))?;
    let families = series.bead_families();
    let family = match families.iter().find(|f| f.eq_ignore_ascii_case(&family)) {
        Some(f) => (*f).to_string(),
        None if family.is_empty() => family,
        None => {
            let known = if families.is_empty() { "none".to_string() } else { families.join(", ") };
            return Err(bad(cmd, format!("series {} has no bead family `{family}` (it has: {known})", series.code)));
        }
    };
    let mut light = s.job()?.position(id)?.style.light(&cell).map_err(crate::refused(cmd))?.clone();
    light.bead_family.clone_from(&family);
    edit(s, cmd, id, |st| st.set_light(&cell, light))?;
    Ok(json!({"id": id, "cell": cell.to_string(), "family": family}))
}

fn set_part_size(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.setPartSize";
    let (id, cell) = place(s, cmd, p)?;
    let size = req_num(cmd, p, "size")?;
    let size = if size == 0.0 { None } else { Some(size) };
    edit(s, cmd, id, |st| st.set_part_size(&cell, size))?;
    crate::cmd::ok()
}

/// Chooses the profile of a piece, or of a ring's sides or a split's dividers at once, from the
/// position's series (the incumbent's Define profiles, which assigns a code to the pieces picked).
/// Any of the series' profiles is taken, whatever its role: the incumbent's filter by use only
/// narrows the list it offers.
fn define_profiles(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "style.defineProfiles";
    let (id, cell) = place(s, cmd, p)?;
    let kind = req_string(cmd, p, "piece")?;
    let side = match opt_string(cmd, p, "side")? {
        None => None,
        Some(t) => Some(Side::ALL.into_iter().find(|d| d.name() == t.trim()).ok_or_else(|| bad(cmd, "`side` must be top, right, bottom or left"))?),
    };
    let divider = opt_index(cmd, p, "divider")?;
    let profile = req_string(cmd, p, "profile")?.trim().to_string();
    let piece = match kind.trim() {
        "frame" => PieceRef::Frame(side),
        "sash" => {
            let light = s.job()?.position(id)?.style.light(&cell).map_err(crate::refused(cmd))?;
            if !light.opening.has_sash() {
                return Err(EngineError::Disabled(cmd.into(), format!("light `{cell}` is fixed: it has no sash")));
            }
            PieceRef::Sash(cell.clone(), side)
        }
        "bead" => {
            s.job()?.position(id)?.style.light(&cell).map_err(crate::refused(cmd))?;
            PieceRef::Bead(cell.clone(), side)
        }
        "divider" => {
            let split = split_of(s, cmd, id, cell, "it has no dividers")?;
            if let Ok(Cell::Split(sp)) = s.job()?.position(id)?.style.cell(&split)
                && sp.meeting.is_some()
            {
                let why = format!("the leaves of split `{split}` meet with no mullion: choose their meeting stiles as sash profiles");
                return Err(EngineError::Disabled(cmd.into(), why));
            }
            PieceRef::Divider(split, divider)
        }
        _ => return Err(bad(cmd, "`piece` must be frame, sash, bead or divider")),
    };
    if side.is_some() && matches!(piece, PieceRef::Divider(..)) {
        return Err(bad(cmd, "a divider has no sides: name it with `divider`"));
    }
    if divider.is_some() && !matches!(piece, PieceRef::Divider(..)) {
        return Err(bad(cmd, "`divider` names a divider of a split; frames, sashes and beads take `side`"));
    }
    let doc = s.doc()?;
    let series = doc.catalog.series(&doc.job.position(id)?.series).map_err(|e| bad(cmd, e.to_string()))?;
    let role = match profile.as_str() {
        "" => None,
        code => Some(
            series
                .profile(code)
                .map_err(|_| bad(cmd, format!("series {} has no profile `{code}` (see database.profiles)", series.code)))?
                .role
                .name(),
        ),
    };
    edit(s, cmd, id, |st| st.define_profile(&piece, &profile))?;
    let (cell, side, divider) = match &piece {
        PieceRef::Frame(d) => (None, *d, None),
        PieceRef::Sash(c, d) | PieceRef::Bead(c, d) => (Some(c.to_string()), *d, None),
        PieceRef::Divider(c, i) => (Some(c.to_string()), None, *i),
    };
    Ok(json!({
        "id": id,
        "piece": kind.trim(),
        "cell": cell,
        "side": side.map(Side::name),
        "divider": divider,
        "profile": profile,
        "role": role,
    }))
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
            Ok(json!({
                "cell": r.path.to_string(),
                "x": r.rect.x0, "y": r.rect.y0, "width": r.rect.width(), "height": r.rect.height(),
                "opening": r.light.opening.name(),
                "glass": r.light.glass,
                "sashProfiles": to_json(&r.light.sash)?,
                "beadFamily": r.light.bead_family,
                "beads": to_json(&r.light.beads)?,
            }))
        })
        .collect::<Result<_>>()?;
    let dividers: Vec<Value> = layout
        .dividers
        .iter()
        .map(|d| {
            json!({
                "kind": match (d.meeting, d.is_vertical()) {
                    (Some(_), _) => "meeting",
                    (None, true) => "mullion",
                    (None, false) => "transom",
                },
                "meeting": d.meeting.map(|m| m.kind.name()),
                "main": d.meeting.map(|m| m.main.name()),
                "split": d.split.to_string(),
                "index": d.index,
                "at": d.at,
                "from": d.from,
                "to": d.to,
                "profile": d.profile,
            })
        })
        .collect();
    let sel = s.selection();
    let doc = s.doc()?;
    let families: Vec<&str> = doc.catalog.series(&doc.job.position(id)?.series).map(|se| se.bead_families()).unwrap_or_default();
    Ok(json!({
        "id": id,
        "beadFamilies": families,
        "width": style.width,
        "height": style.height,
        "tree": to_json(&style.root)?,
        "frameProfiles": to_json(&style.frame)?,
        "lights": lights,
        "dividers": dividers,
        "threshold": style.threshold_name(),
        "hasThreshold": style.has_threshold(&layout),
        "selectedCell": (sel.position == Some(id)).then(|| sel.cell.to_string()),
    }))
}
