//! A job's positions (its items): add, copy, delete and order them, select one, and set what it
//! is made of.

use framecraft_calc::bom;
use framecraft_catalog::{Catalog, Pick};
use framecraft_doc::{CellPath, KitPick, KitSwap, NewPosition, Position};
use framecraft_geom::limits;
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::cmd::job::to_json;
use crate::params::{get, opt_bool, opt_count, opt_id, opt_num, opt_string, req_index, req_num, req_string};
use crate::{EngineError, Result, Selection, Session, bad, spec};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!(
            "position.add",
            "New door/window",
            "{width (mm), height (mm), qty?, series? (default: the catalog's first), colour?, glass? (default: the series'), description?}",
            true,
            add
        ),
        spec!("position.duplicate", "Copy", "{id? (default: the selected position)}", true, duplicate),
        spec!("position.delete", "Delete", "{id?}", true, delete),
        spec!("position.move", "Sort items", "{id?, to (0-based index, below the number of positions)}", true, move_to),
        spec!("position.select", "Modify", "{id? (none: deselect), cell? (a cell path such as 0.1; \"\" is the whole style)}", false, select),
        spec!(
            "position.set",
            "Change quantity",
            "{id?, code?, description?, qty?, series?, colour? (\"\": the series' default), colourIn? (\"\": as outside), \
             glass? (\"\": the series' default), notes?}",
            true,
            set
        ),
        spec!("position.setTimes", "Production times", "{id?, cutting? (minutes per piece), machining?, assembly?, installation?}", true, set_times),
        spec!(
            "position.pickKit",
            "Optional fittings",
            "{id?, kit, group, items? (the accessory codes to take, as a list or comma-separated; \"\" takes none; \
             omitted: back to the kit's defaults)}",
            true,
            pick_kit
        ),
        spec!(
            "position.swapKit",
            "Kit groups",
            "{id?, kit (the kit the series' rule names), with? (the alternative to take instead; omitted or \"\": back to the \
             series' kit)}",
            true,
            swap_kit
        ),
        spec!(
            "position.pickOptionalKit",
            "Optional kits",
            "{id?, kit (one of the series' optional kits), picked? (default true; false takes it off)}",
            true,
            pick_optional_kit
        ),
        spec!(
            "position.setHardware",
            "Hardware set",
            "{id?, hardware? (a hardware set of the catalog; \"\": none), handle? (the handles' height, mm from the sash's foot; \
             0: each kit's own)}",
            true,
            set_hardware
        ),
        spec!("position.kitChoices", "Item fittings", "{id?}", false, kit_choices),
        spec!("position.list", "Items", "{}", false, list),
        spec!("position.info", "Item details", "{id?}", false, info),
    ]
}

/// The position `id` names, else the selected one.
pub(crate) fn target(s: &Session, cmd: &str, p: &Value) -> Result<u64> {
    let id = opt_id(cmd, p, "id")?;
    Ok(s.position_or_selected(cmd, id)?.id)
}

/// Check that the catalog has `what` `code` (an empty code is allowed: "none" or "the default").
fn check(cmd: &str, catalog: &Catalog, what: &str, code: &str) -> Result<()> {
    let found = match what {
        "series" => catalog.series(code).is_ok(),
        "colour" | "colourIn" => catalog.colour(code).is_ok(),
        _ => catalog.glass(code).is_ok(),
    };
    if code.is_empty() || found {
        return Ok(());
    }
    Err(bad(cmd, format!("catalog `{}` has no {what} `{code}` (see catalog.info)", catalog.id)))
}

fn select_position(s: &mut Session, id: Option<u64>) -> Result<()> {
    s.ds()?;
    s.set_selection(Selection { position: id, cell: CellPath::root() });
    Ok(())
}

fn add(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.add";
    let (width, height) = (req_num(cmd, p, "width")?, req_num(cmd, p, "height")?);
    let qty = opt_count(cmd, p, "qty", u64::from(limits::MAX_QTY))?.unwrap_or(1);
    let description = opt_string(cmd, p, "description")?;
    let catalog = s.doc()?.catalog.clone();
    let series = match opt_string(cmd, p, "series")? {
        Some(code) => catalog.series(code.trim()).map_err(|e| bad(cmd, e.to_string()))?,
        None => catalog
            .series
            .first()
            .ok_or_else(|| EngineError::Disabled(cmd.into(), format!("catalog `{}` has no series: import one and run catalog.use", catalog.id)))?,
    };
    let colour = opt_string(cmd, p, "colour")?.filter(|c| !c.trim().is_empty()).unwrap_or_else(|| series.defaults.colour.clone());
    let glass = opt_string(cmd, p, "glass")?.filter(|c| !c.trim().is_empty()).unwrap_or_else(|| series.defaults.glass.clone());
    check(cmd, &catalog, "colour", &colour)?;
    check(cmd, &catalog, "glass", &glass)?;
    let new = NewPosition { series: series.code.clone(), colour, glass, width, height, qty: u32::try_from(qty).unwrap_or(1) };
    let job = s.job_mut()?;
    let id = job.add_position(new).map_err(crate::refused(cmd))?;
    if let Some(d) = description {
        job.update_position(id, |pos| {
            pos.description = d;
            Ok(())
        })
        .map_err(crate::refused(cmd))?;
    }
    let code = job.position(id)?.code.clone();
    select_position(s, Some(id))?;
    Ok(json!({"id": id, "code": code}))
}

fn duplicate(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.duplicate";
    let id = target(s, cmd, p)?;
    let job = s.job_mut()?;
    let new = job.duplicate_position(id).map_err(crate::refused(cmd))?;
    let code = job.position(new)?.code.clone();
    select_position(s, Some(new))?;
    Ok(json!({"id": new, "code": code}))
}

fn delete(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.delete";
    let id = target(s, cmd, p)?;
    let job = s.job_mut()?;
    let i = job.index_of(id)?;
    job.remove_position(id)?;
    // The position that took its place is selected, else the one before.
    let next = job.positions.get(i).or_else(|| job.positions.back()).map(|p| p.id);
    if s.selection().position == Some(id) {
        select_position(s, next)?;
    }
    Ok(json!({"deleted": id, "positions": s.job()?.positions.len()}))
}

fn move_to(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.move";
    let id = target(s, cmd, p)?;
    let to = req_index(cmd, p, "to")?;
    let job = s.job_mut()?;
    let last = job.positions.len().saturating_sub(1);
    if to > last {
        return Err(bad(cmd, format!("`to` must be from 0 to {last}")));
    }
    job.move_position(id, to)?;
    Ok(json!({"id": id, "index": job.index_of(id)?}))
}

fn select(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.select";
    let id = opt_id(cmd, p, "id")?;
    let cell = opt_string(cmd, p, "cell")?;
    let position = match (id, &cell) {
        (Some(id), _) => Some(s.job()?.position(id)?.id),
        // A cell alone picks it in the selected position.
        (None, Some(_)) => Some(s.position_or_selected(cmd, None)?.id),
        (None, None) => None,
    };
    let path = match position {
        Some(id) => s.cell_or_selected(cmd, id, cell.as_deref().or(Some("")))?,
        None => CellPath::root(),
    };
    s.set_selection(Selection { position, cell: path });
    let sel = s.selection();
    Ok(json!({"position": sel.position, "cell": sel.cell.to_string()}))
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.set";
    let id = target(s, cmd, p)?;
    let catalog = s.doc()?.catalog.clone();
    let code = opt_string(cmd, p, "code")?.map(|c| c.trim().to_string());
    let description = opt_string(cmd, p, "description")?;
    let notes = opt_string(cmd, p, "notes")?;
    let qty = opt_count(cmd, p, "qty", u64::from(limits::MAX_QTY))?;
    let series = opt_string(cmd, p, "series")?.map(|c| c.trim().to_string());
    if let Some(code) = &series {
        if code.is_empty() {
            return Err(bad(cmd, "`series` is empty"));
        }
        check(cmd, &catalog, "series", code)?;
    }
    let mut codes = Vec::new();
    for key in ["colour", "colourIn", "glass"] {
        if let Some(c) = opt_string(cmd, p, key)? {
            let c = c.trim().to_string();
            check(cmd, &catalog, key, &c)?;
            codes.push((key, c));
        }
    }
    if let Some(c) = &code
        && s.job()?.positions.iter().any(|q| q.id != id && &q.code == c)
    {
        return Err(bad(cmd, format!("another position already has code `{c}`")));
    }
    s.job_mut()?
        .update_position(id, |pos| {
            if let Some(c) = code {
                pos.code = c;
            }
            if let Some(d) = description {
                pos.description = d;
            }
            if let Some(n) = notes {
                pos.notes = n;
            }
            if let Some(q) = qty {
                pos.qty = u32::try_from(q).unwrap_or(pos.qty);
            }
            if let Some(sr) = series {
                pos.series = sr;
            }
            // An empty colour or glass falls back to the series' default (looked up after a
            // series change); an empty inside colour means "as outside".
            let defaults = catalog.series(&pos.series).map(|sr| sr.defaults.clone()).ok();
            for (key, c) in codes {
                match key {
                    "colour" => pos.colour = if c.is_empty() { defaults.as_ref().map(|d| d.colour.clone()).unwrap_or_default() } else { c },
                    "colourIn" => pos.colour_in = c,
                    _ => pos.glass = if c.is_empty() { defaults.as_ref().map(|d| d.glass.clone()).unwrap_or_default() } else { c },
                }
            }
            Ok(())
        })
        .map_err(crate::refused(cmd))?;
    crate::cmd::ok()
}

fn set_times(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.setTimes";
    let id = target(s, cmd, p)?;
    let mut values = Vec::new();
    for key in ["cutting", "machining", "assembly", "installation"] {
        if let Some(v) = opt_num(cmd, p, key)? {
            values.push((key, v));
        }
    }
    s.job_mut()?
        .update_position(id, |pos| {
            for (key, v) in values {
                let field = match key {
                    "cutting" => &mut pos.times.cutting,
                    "machining" => &mut pos.times.machining,
                    "assembly" => &mut pos.times.assembly,
                    _ => &mut pos.times.installation,
                };
                *field = v;
            }
            Ok(())
        })
        .map_err(crate::refused(cmd))?;
    crate::cmd::ok()
}

/// The hardware set a position's sashes take (each the set's kit for its hand) and the height of
/// their handles.
fn set_hardware(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.setHardware";
    let id = target(s, cmd, p)?;
    let hardware = opt_string(cmd, p, "hardware")?.map(|h| h.trim().to_string());
    let handle = opt_num(cmd, p, "handle")?;
    if let Some(code) = hardware.as_deref().filter(|h| !h.is_empty()) {
        s.doc()?.catalog.hardware_set(code).map_err(|e| bad(cmd, format!("{e} (the catalog's hardware sets are in catalog.info)")))?;
    }
    if let Some(h) = handle.filter(|h| !(0.0..=limits::MAX_LENGTH_MM).contains(h)) {
        return Err(bad(cmd, format!("handle must be 0 to {} mm, not {h}", limits::MAX_LENGTH_MM)));
    }
    s.job_mut()?
        .update_position(id, |pos| {
            if let Some(h) = hardware {
                pos.hardware = h;
            }
            if let Some(h) = handle {
                pos.handle = h;
            }
            Ok(())
        })
        .map_err(crate::refused(cmd))?;
    let pos = s.job()?.position(id)?;
    Ok(json!({"id": id, "hardware": pos.hardware, "handle": pos.handle}))
}

/// A list of codes: a JSON list, or text with commas between them.
fn codes(cmd: &str, p: &Value, key: &str) -> Result<Option<Vec<String>>> {
    match get(p, key) {
        None => Ok(None),
        Some(Value::Array(a)) => {
            if a.len() > framecraft_doc::MAX_KIT_PICKS {
                return Err(bad(cmd, format!("`{key}` names at most {} codes", framecraft_doc::MAX_KIT_PICKS)));
            }
            a.iter()
                .map(|v| v.as_str().map(|t| t.trim().to_string()).ok_or_else(|| bad(cmd, format!("`{key}` must be text"))))
                .collect::<Result<_>>()
                .map(Some)
        }
        Some(Value::String(t)) => Ok(Some(t.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect())),
        Some(_) => Err(bad(cmd, format!("`{key}` must be a list of accessory codes"))),
    }
}

/// Picks a kit choice group's alternatives for one position, or puts the group back on the kit's
/// defaults. The kit must be one the position uses, and the pick one its group allows.
fn pick_kit(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.pickKit";
    let id = target(s, cmd, p)?;
    let kit = req_string(cmd, p, "kit")?.trim().to_string();
    let group = req_string(cmd, p, "group")?;
    let items = codes(cmd, p, "items")?;
    let doc = s.doc()?;
    let pos = doc.job.position(id)?;
    let used = bom(pos, &doc.catalog)?.choices;
    if !used.iter().any(|c| c.kit == kit) {
        return Err(bad(cmd, format!("item {} uses no kit `{kit}` with choice groups (see position.kitChoices)", pos.code)));
    }
    let k = doc.catalog.kit(&kit).map_err(|e| bad(cmd, e.to_string()))?;
    match &items {
        Some(items) => k.check_pick(&group, items).map_err(|e| bad(cmd, e))?,
        None if !k.groups().iter().any(|g| g.name == group) => return Err(bad(cmd, format!("kit {kit} has no choice group `{group}`"))),
        None => {}
    }
    s.job_mut()?
        .update_position(id, |pos| {
            let at = pos.picks.iter().position(|k| k.kit == kit && k.group == group);
            match (at, items.clone()) {
                (Some(i), Some(items)) => {
                    if let Some(pick) = pos.picks.get_mut(i) {
                        pick.items = items;
                    }
                }
                (Some(i), None) => {
                    pos.picks.remove(i);
                }
                (None, Some(items)) => pos.picks.push(KitPick { kit: kit.clone(), group: group.clone(), items }),
                (None, None) => {}
            }
            Ok(())
        })
        .map_err(crate::refused(cmd))?;
    Ok(json!({"id": id, "kit": kit, "group": group, "items": items}))
}

/// Takes one of a kit group's alternatives for one position instead of the kit its series' rule
/// names, or goes back to the series' kit. The kit must be one with a kit group the position uses,
/// and the alternative one of that group's.
fn swap_kit(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.swapKit";
    let id = target(s, cmd, p)?;
    let kit = req_string(cmd, p, "kit")?.trim().to_string();
    let with = opt_string(cmd, p, "with")?.map(|w| w.trim().to_string()).filter(|w| !w.is_empty() && *w != kit);
    let doc = s.doc()?;
    let pos = doc.job.position(id)?;
    let groups = bom(pos, &doc.catalog)?.kit_groups;
    let Some(group) = groups.iter().find(|g| g.kit == kit) else {
        return Err(bad(cmd, format!("item {} uses no kit `{kit}` with a kit group (see position.kitChoices)", pos.code)));
    };
    if let Some(w) = &with
        && !group.items.iter().any(|i| i.accessory == *w)
    {
        return Err(bad(cmd, format!("kit {kit}'s group {} has no alternative `{w}`", group.group)));
    }
    s.job_mut()?
        .update_position(id, |pos| {
            let at = pos.swaps.iter().position(|k| k.kit == kit);
            match (at, with.clone()) {
                (Some(i), Some(w)) => {
                    if let Some(swap) = pos.swaps.get_mut(i) {
                        swap.with = w;
                    }
                }
                (Some(i), None) => {
                    pos.swaps.remove(i);
                }
                (None, Some(w)) => pos.swaps.push(KitSwap { kit: kit.clone(), with: w }),
                (None, None) => {}
            }
            Ok(())
        })
        .map_err(crate::refused(cmd))?;
    Ok(json!({"id": id, "kit": kit, "with": with.as_deref().unwrap_or(&kit)}))
}

/// Adds one of its series' optional kits to a position, or takes it off. Of a group that takes one
/// or none, adding a kit takes the group's others off.
fn pick_optional_kit(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.pickOptionalKit";
    let id = target(s, cmd, p)?;
    let kit = req_string(cmd, p, "kit")?.trim().to_string();
    let picked = opt_bool(cmd, p, "picked")?.unwrap_or(true);
    let doc = s.doc()?;
    let pos = doc.job.position(id)?;
    let groups = bom(pos, &doc.catalog)?.optional_kits;
    // A kit the series no longer offers can still be taken off the item.
    let (name, others) = match groups.iter().find(|g| g.items.iter().any(|i| i.accessory == kit)) {
        Some(g) if g.pick == Pick::Any => (g.group.clone(), Vec::new()),
        Some(g) => (g.group.clone(), g.items.iter().filter(|i| i.accessory != kit).map(|i| i.accessory.clone()).collect::<Vec<_>>()),
        None if !picked && pos.optional_kits.contains(&kit) => (String::new(), Vec::new()),
        None => return Err(bad(cmd, format!("item {}'s series offers no optional kit `{kit}` (see position.kitChoices)", pos.code))),
    };
    s.job_mut()?
        .update_position(id, |pos| {
            pos.optional_kits.retain(|k| *k != kit && !(picked && others.contains(k)));
            if picked {
                pos.optional_kits.push(kit.clone());
            }
            Ok(())
        })
        .map_err(crate::refused(cmd))?;
    let taken = s.job()?.position(id)?.optional_kits.clone();
    Ok(json!({"id": id, "kit": kit, "group": name, "picked": picked, "optional_kits": taken}))
}

/// The kit groups of the rules a position uses, its series' optional kits and the choice groups
/// of the kits it takes, with what it takes of each.
fn kit_choices(s: &mut Session, p: &Value) -> Result<Value> {
    let id = target(s, "position.kitChoices", p)?;
    let doc = s.doc()?;
    let b = bom(doc.job.position(id)?, &doc.catalog)?;
    Ok(json!({"id": id, "groups": to_json(&b.kit_groups)?, "optional": to_json(&b.optional_kits)?, "kits": to_json(&b.choices)?}))
}

/// The style's lights, counted.
fn lights(p: &Position) -> usize {
    p.style.layout().map(|l| l.regions.len()).unwrap_or(0)
}

fn list(s: &mut Session, _p: &Value) -> Result<Value> {
    let selected = s.selection().position;
    let rows: Vec<Value> = s
        .job()?
        .positions
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "code": p.code,
                "description": p.description,
                "qty": p.qty,
                "series": p.series,
                "colour": p.colour,
                "glass": p.glass,
                "width": p.style.width,
                "height": p.style.height,
                "lights": lights(p),
                "selected": selected == Some(p.id),
            })
        })
        .collect();
    Ok(Value::Array(rows))
}

fn info(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "position.info";
    let id = opt_id(cmd, p, "id")?;
    let pos = s.position_or_selected(cmd, id)?;
    let mut v = to_json(pos)?;
    if let Some(o) = v.as_object_mut() {
        o.insert("lights".into(), json!(lights(pos)));
        o.insert("index".into(), json!(s.job()?.index_of(pos.id)?));
        let sel = s.selection();
        if sel.position == Some(pos.id) {
            o.insert("selectedCell".into(), json!(sel.cell.to_string()));
        }
    }
    Ok(v)
}
