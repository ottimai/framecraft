//! Profile catalogs: list and inspect the loaded ones, import a supplier's archive (`.fpz`) or a
//! FrameCraft catalog (TOML), switch the active job to another catalog and export one as TOML.
//!
//! Importing only reads data: an archive's installer programs and scripts are never run.

use std::sync::Arc;

use framecraft_catalog::Catalog;
use framecraft_geom::limits;
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::cmd::file::path_param;
use crate::cmd::job::to_json;
use crate::params::{opt_string, req_string};
use crate::{EngineError, MAX_CATALOGS, Result, Session, bad, file_access, spec};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!("catalog.list", "Profile database", "{}", false, list),
        spec!("catalog.info", "Catalog details", "{id? (default: the active job's catalog)}", false, info),
        spec!(
            "catalog.import",
            "Import catalog…",
            "{path (a .fpz profile archive or a FrameCraft catalog .toml), id? (default: the catalog's own; the same id replaces it)}",
            false,
            import
        ),
        spec!("catalog.use", "Use catalog", "{id (a loaded catalog: the active job's codes then refer to it)}", true, use_catalog),
        spec!("catalog.export", "Export catalog…", "{path (.toml), id? (default: the active job's catalog)}", false, export),
    ]
}

/// The most missing codes `catalog.use` lists one by one.
const MAX_LISTED: usize = 100;

/// The catalog `id` names, else the active job's, else the first loaded.
fn chosen(s: &mut Session, cmd: &str, p: &Value) -> Result<Arc<Catalog>> {
    match opt_string(cmd, p, "id")? {
        Some(id) => s.catalog(id.trim()),
        None => match s.doc() {
            Ok(d) => Ok(d.catalog.clone()),
            Err(_) => s.catalogs.first().cloned().ok_or_else(|| EngineError::Other("no catalog is loaded".into())),
        },
    }
}

fn list(s: &mut Session, _p: &Value) -> Result<Value> {
    let active = s.doc().ok().map(|d| d.catalog.id.clone());
    let rows: Vec<Value> = s
        .catalogs
        .iter()
        .map(|c| {
            let jobs: Vec<&str> = s.docs.iter().filter(|d| d.doc.catalog.id == c.id).map(|d| d.doc.job.code.as_str()).collect();
            json!({
                "id": c.id,
                "name": c.name,
                "maker": c.maker,
                "currency": c.currency,
                "series": c.series.len(),
                "glass": c.glass.len(),
                "colours": c.colours.len(),
                "accessories": c.accessories.len(),
                "jobs": jobs,
                "loaded": true,
                "active": active.as_deref() == Some(c.id.as_str()),
            })
        })
        .collect();
    let mut rows = rows;
    // The library's catalogs not loaded yet: loaded the first time something uses them.
    if let Some(lib) = &s.library {
        for e in lib.entries().iter().filter(|e| !s.catalogs.iter().any(|c| c.id == e.id)) {
            rows.push(json!({
                "id": e.id,
                "name": e.name,
                "maker": e.maker,
                "series": e.series,
                "profiles": e.profiles,
                "source": e.source,
                "loaded": false,
                "jobs": [],
                "active": false,
            }));
        }
    }
    Ok(Value::Array(rows))
}

fn info(s: &mut Session, p: &Value) -> Result<Value> {
    let c = chosen(s, "catalog.info", p)?;
    let series: Vec<Value> = c
        .series
        .iter()
        .map(|sr| {
            Ok(json!({
                "code": sr.code,
                "name": sr.name,
                "material": to_json(sr.material)?,
                "uf": sr.uf,
                "profiles": sr.profiles.len(),
                "defaults": to_json(&sr.defaults)?,
                "sashMin": sr.sash_min,
                "sashMax": sr.sash_max,
            }))
        })
        .collect::<Result<_>>()?;
    let glass: Vec<Value> = c.glass.iter().map(|g| json!({"code": g.code, "description": g.description})).collect();
    let colours: Vec<Value> = c.colours.iter().map(|k| json!({"code": k.code, "name": k.name})).collect();
    let hardware: Vec<Value> = c
        .hardware
        .iter()
        .map(|h| Ok(json!({"code": h.code, "description": h.description, "maker": h.maker, "applies": to_json(h.applies)?})))
        .collect::<Result<_>>()?;
    Ok(json!({
        "id": c.id,
        "name": c.name,
        "maker": c.maker,
        "currency": c.currency,
        "series": series,
        "glass": glass,
        "colours": colours,
        "accessories": c.accessories.len(),
        "hardware": hardware,
    }))
}

fn import(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "catalog.import";
    let path = path_param(cmd, p)?;
    let id = opt_string(cmd, p, "id")?.map(|i| i.trim().to_string());
    let bytes = file_access::read_capped(&path, limits::MAX_FILE_BYTES)?;
    let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let source = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // The importer's version is part of the digest, so a better importer reads the file again.
    let hash = format!("{}-v{}", crate::library::digest(&bytes), framecraft_format::IMPORT_VERSION);
    // The same file imported under the same id again: the library has it already.
    if let Some(e) = id.as_deref().and_then(|id| s.library.as_ref().and_then(|l| l.entry(id))).filter(|e| e.hash == hash) {
        return Ok(json!({"id": e.id, "name": e.name, "unchanged": true, "saved": true, "series": e.series, "profiles": e.profiles}));
    }
    let framecraft_format::Import { mut catalog, report } = framecraft_format::import_catalog(&name, &bytes)?;
    if let Some(id) = id {
        catalog.id = id;
    }
    catalog.validate().map_err(|e| bad(cmd, e.to_string()))?;
    if s.library.is_some() && !crate::library::valid_id(&catalog.id) {
        return Err(bad(
            cmd,
            format!("catalog id `{}`: use letters, digits, `-`, `_` and `.`, so it can be kept in the library (give `id`)", catalog.id),
        ));
    }
    let replaced = s.catalogs.iter().position(|c| c.id == catalog.id);
    if replaced.is_none() && s.catalogs.len() >= MAX_CATALOGS {
        return Err(EngineError::Other(format!("at most {MAX_CATALOGS} catalogs can be loaded at once")));
    }
    let id = catalog.id.clone();
    let catalog = Arc::new(catalog);
    match replaced {
        // Open jobs keep the copy they were made with until catalog.use.
        Some(i) => {
            if let Some(slot) = s.catalogs.get_mut(i) {
                *slot = catalog.clone();
            }
        }
        None => s.catalogs.push(catalog.clone()),
    }
    // Kept in the library with the file it came from; a failed write fails the import.
    let saved = match s.library.as_mut() {
        Some(lib) => {
            lib.save(&catalog, Some((&source, &hash)))?;
            true
        }
        None => false,
    };
    let mut result = json!({
        "id": id,
        "name": catalog.name,
        "replaced": replaced.is_some(),
        "saved": saved,
        "series": report.series,
        "profiles": report.profiles,
        "glass": catalog.glass.len(),
        "colours": catalog.colours.len(),
        "accessories": catalog.accessories.len(),
        "priced_profiles": report.tables.priced_profiles,
        "series_with_defaults": report.tables.defaults,
        "series_with_beads": report.tables.beads,
        "kits": catalog.kits.len(),
        "series_with_kits": report.tables.kit_series,
        "series_with_linked_kits": report.tables.kit_series_linked,
        "kit_rules_with_alternatives": report.tables.kit_group_rules,
        "kit_alternatives": report.tables.kit_alternatives,
        "series_with_optional_kits": report.tables.optional_series,
        "optional_kit_groups": report.tables.optional_groups,
        "optional_kits": report.tables.optional_kits,
        "kit_profile_items": report.tables.kit_profile_items,
        "kit_offset_items": report.tables.kit_offset_items,
        "kit_handle_items": report.tables.kit_handle_items,
        "kit_profiles_copied": report.tables.kit_profiles_copied,
        "hardware_sets": catalog.hardware.len(),
        "hardware_kits": report.tables.hardware_kits,
        "hardware_rows_left_out": report.tables.hardware_rows_left_out,
        "treatments": catalog.treatments.len(),
        "priced_finishes": report.tables.priced_finishes,
        "finish_prices": report.tables.finish_prices,
        "skipped": report.skipped,
        "ignored": report.ignored,
        "notes": report.notes,
    });
    // What the calculation lines and node files gave, kept apart: one object this long is past
    // what the json! macro expands.
    let calc = json!({
        "calc_line_drawings": report.calc.drawings,
        "turned_drawings": report.calc.turned,
        "drawings_from_far_side": report.calc.from_max,
        "faces_from_calc_lines": report.calc.faces,
        "wings_from_calc_lines": report.calc.wings,
        "node_files": report.calc.node_files,
        "frame_sash_nodes": report.calc.joints,
        "overlaps_from_nodes": report.calc.overlaps,
        "overlaps_on_default_frame": report.calc.overlaps_default,
        "glass_nodes": report.calc.glass_nodes,
        "glass_bites_from_nodes": report.calc.glass_bites,
        "glass_seats_from_nodes": report.calc.glass_seats,
        "frame_divider_nodes": report.calc.divider_nodes,
        "engagements_from_nodes": report.calc.engagements,
        "engagements_on_default_frame": report.calc.engagements_default,
        "sash_sash_nodes": report.calc.meeting_nodes,
        "meeting_rules_from_nodes": report.calc.meetings,
        "styles_read": report.joints.styles,
        "styles_matched": report.joints.matched,
        "styles_unread": report.joints.unread,
        "mitred_from_styles": report.joints.mitred,
        "long_from_styles": report.joints.long,
        "short_from_styles": report.joints.short,
        "cover_pieces_from_styles": report.joints.cover_pieces,
        "cover_trims_from_styles": report.joints.cover_trims,
    });
    if let (Some(out), Value::Object(calc)) = (result.as_object_mut(), calc) {
        out.extend(calc);
    }
    Ok(result)
}

fn use_catalog(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "catalog.use";
    let id = req_string(cmd, p, "id")?;
    let catalog = s.catalog(id.trim())?;
    // Codes the new catalog lacks are kept, and reported: calc.calculate names them too.
    let mut missing = Vec::new();
    for pos in s.job()?.positions.iter() {
        if catalog.series(&pos.series).is_err() {
            missing.push(format!("position {}: series `{}`", pos.code, pos.series));
        }
        for (what, code) in [("colour", &pos.colour), ("inside colour", &pos.colour_in)] {
            if !code.is_empty() && catalog.colour(code).is_err() {
                missing.push(format!("position {}: {what} `{code}`", pos.code));
            }
        }
        if !pos.glass.is_empty() && catalog.infill(&pos.glass).is_err() {
            missing.push(format!("position {}: glass `{}`", pos.code, pos.glass));
        }
    }
    for code in &s.job()?.expenses {
        if catalog.expense(code).is_err() {
            missing.push(format!("expense `{code}`"));
        }
    }
    if missing.len() > MAX_LISTED {
        let more = missing.len() - MAX_LISTED;
        missing.truncate(MAX_LISTED);
        missing.push(format!("and {more} more"));
    }
    let doc = s.doc_mut()?;
    doc.job.catalog = catalog.id.clone();
    doc.catalog = catalog;
    Ok(json!({"catalog": doc.catalog.id, "missing": missing}))
}

fn export(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "catalog.export";
    let path = path_param(cmd, p)?;
    let catalog = chosen(s, cmd, p)?;
    let text = catalog.to_toml()?;
    file_access::write(&path, text.as_bytes())?;
    Ok(json!({"id": catalog.id, "path": crate::session::path_text(Some(&path)), "bytes": text.len()}))
}
