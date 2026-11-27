//! The Database archives: every table of a catalog (series, profiles, glass, panels, colours,
//! surface treatments, accessories, kits, labour costs, expenses, estimate configurations,
//! thermal values and CE certificates), listed and edited record by record, with an undo history
//! of their own. Also the job commands that take values from them (an estimate configuration, the
//! expenses), and the company's CE marking setup and the application options.
//!
//! A record is edited as JSON and the whole catalog is checked again before the edit is kept, so
//! an edit never leaves a catalog that does not load. Open jobs keep the copy of a catalog they
//! were made with until `catalog.use`.

use std::sync::Arc;

use framecraft_catalog::{Catalog, Phase};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::cmd::CommandSpec;
use crate::cmd::job::to_json;
use crate::params::{get, opt_string, req_string};
use crate::{EngineError, MAX_CATALOGS, Result, Session, bad, spec};

/// One table of a catalog as the Database window shows it.
#[derive(Debug, Clone, Copy)]
pub struct Table {
    /// The key in the catalog file (`glass`, `estimate_configs`).
    pub key: &'static str,
    /// The menu command that opens it.
    pub command: &'static str,
    /// Its name in the interface.
    pub label: &'static str,
    /// The fields the grid shows, in order; the first is the record's code.
    pub columns: &'static [&'static str],
    /// The fields that take one of a few values, with those values.
    pub choices: &'static [(&'static str, &'static [&'static str])],
    /// A new record before its code is filled in.
    template: fn() -> Value,
}

const ROLES: &[&str] = &["frame", "sash", "mullion", "transom", "bead", "threshold", "bottom_rail", "other"];
const JOINTS: &[&str] = &["mitre", "long", "short"];
const PHASES: &[&str] = &["cutting", "machining", "assembly", "installation"];

/// Every table, in the order the Database window lists them.
pub const TABLES: [Table; 15] = [
    Table {
        key: "series",
        command: "database.series",
        label: "Series",
        columns: &["code", "name", "material", "price_kg", "uf"],
        choices: &[("material", &["aluminium", "pvc", "wood", "steel"])],
        template: || json!({"code": "", "name": "", "material": "aluminium", "price_kg": 0.0, "uf": 0.0, "defaults": {}}),
    },
    Table {
        key: "profiles",
        command: "database.profiles",
        label: "Profiles",
        columns: &[
            "code",
            "description",
            "role",
            "face",
            "wing",
            "depth",
            "glass_bite",
            "rebate",
            "overlap",
            "engagement",
            "joint",
            "bar_length",
            "price_m",
            "kg_m",
        ],
        choices: &[("role", ROLES), ("joint", JOINTS)],
        template: || json!({"code": "", "description": "", "role": "frame", "face": 50.0, "depth": 70.0, "bar_length": 6500.0}),
    },
    Table {
        key: "accessories",
        command: "database.fittings",
        label: "Fittings",
        columns: &["code", "description", "unit", "price"],
        choices: &[("unit", &["piece", "metre"])],
        template: || json!({"code": "", "description": "", "unit": "piece", "price": 0.0}),
    },
    Table {
        key: "glass",
        command: "database.glasses",
        label: "Glasses",
        columns: &["code", "description", "thickness", "price_m2", "kg_m2", "min_area_m2", "ug", "psi"],
        choices: &[],
        template: || json!({"code": "", "description": "", "thickness": 24.0, "price_m2": 0.0, "kg_m2": 0.0}),
    },
    Table {
        key: "panels",
        command: "database.panels",
        label: "Panels",
        columns: &["code", "description", "thickness", "price_m2", "kg_m2", "ug"],
        choices: &[],
        template: || json!({"code": "", "description": "", "thickness": 24.0, "price_m2": 0.0, "kg_m2": 0.0, "ug": 0.0}),
    },
    Table {
        key: "colours",
        command: "database.colours",
        label: "Colours",
        columns: &["code", "name", "price_kg", "treatment", "rgb"],
        choices: &[],
        template: || json!({"code": "", "name": "", "price_kg": 0.0}),
    },
    Table {
        key: "treatments",
        command: "database.treatments",
        label: "Surface treatments",
        columns: &["code", "name", "price_kg"],
        choices: &[],
        template: || json!({"code": "", "name": "", "price_kg": 0.0}),
    },
    Table {
        key: "kits",
        command: "database.kits",
        label: "Kits",
        columns: &["code", "description", "items"],
        choices: &[],
        template: || json!({"code": "", "description": "", "items": []}),
    },
    Table {
        key: "estimate_configs",
        command: "database.estimateConfigs",
        label: "Estimate configurations",
        columns: &[
            "code",
            "description",
            "waste_pct",
            "general_pct",
            "profit_pct",
            "commission_pct",
            "misc_pct",
            "discount_pct",
            "vat_pct",
            "labour",
            "expenses",
        ],
        choices: &[],
        template: || json!({"code": "", "description": ""}),
    },
    Table {
        key: "labour",
        command: "database.labour",
        label: "Labour costs",
        columns: &["code", "description", "phase", "rate_h"],
        choices: &[("phase", PHASES)],
        template: || json!({"code": "", "description": "", "phase": "assembly", "rate_h": 0.0}),
    },
    Table {
        key: "expenses",
        command: "database.expenses",
        label: "Misc. expenses",
        columns: &["code", "description", "amount", "basis"],
        choices: &[("basis", &["job", "position", "piece", "square_metre"])],
        template: || json!({"code": "", "description": "", "amount": 0.0, "basis": "job"}),
    },
    Table {
        key: "profile_thermal",
        command: "database.profileThermal",
        label: "Profile thermal transmittance",
        columns: &["code", "description", "uf"],
        choices: &[],
        template: || json!({"code": "", "description": "", "uf": 0.0}),
    },
    Table {
        key: "glass_thermal",
        command: "database.glassThermal",
        label: "Glass thermal transmittance",
        columns: &["code", "description", "ug", "psi"],
        choices: &[],
        template: || json!({"code": "", "description": "", "ug": 0.0, "psi": 0.0}),
    },
    Table {
        key: "ce_certificates",
        command: "database.ceCertificates",
        label: "CE Certificates",
        columns: &["code", "description", "series", "standard", "air", "water", "wind", "acoustic_db", "body", "report"],
        choices: &[],
        template: || json!({"code": "", "description": "", "series": "", "standard": "EN 14351-1"}),
    },
    Table {
        key: "price_lists",
        command: "catalog.priceLists",
        label: "Price lists",
        columns: &["code", "name", "series", "customer", "discount_pct", "widths", "heights"],
        choices: &[],
        template: || json!({"code": "", "name": "", "series": "", "customer": "", "discount_pct": 0.0, "widths": [], "heights": [], "prices": []}),
    },
];

impl Table {
    /// A new record of this table with `code`.
    pub fn template(&self, code: &str) -> Value {
        let mut v = (self.template)();
        if let Some(o) = v.as_object_mut() {
            o.insert("code".into(), Value::String(code.into()));
        }
        v
    }

    /// Whether the table's records belong to a series (profiles).
    pub fn in_series(&self) -> bool {
        self.key == "profiles"
    }
}

/// The table with catalog key `key`.
pub fn table(key: &str) -> Option<&'static Table> {
    TABLES.iter().find(|t| t.key == key)
}

/// The table menu command `id` opens.
pub fn table_of_command(id: &str) -> Option<&'static Table> {
    TABLES.iter().find(|t| t.command == id)
}

/// Catalog-level undo steps kept.
pub const CATALOG_UNDO_LIMIT: usize = 100;

const OPEN_DOC: &str = "{catalog? (default: the active job's), series? (profiles: default the first)}";

pub fn specs() -> Vec<CommandSpec> {
    let mut v: Vec<CommandSpec> = vec![
        spec!("database.series", "Series", OPEN_DOC, false, |s, p| open(s, p, "database.series")),
        spec!("database.profiles", "Profiles", OPEN_DOC, false, |s, p| open(s, p, "database.profiles")),
        spec!("database.fittings", "Fittings", OPEN_DOC, false, |s, p| open(s, p, "database.fittings")),
        spec!("database.glasses", "Glasses", OPEN_DOC, false, |s, p| open(s, p, "database.glasses")),
        spec!("database.panels", "Panels", OPEN_DOC, false, |s, p| open(s, p, "database.panels")),
        spec!("database.colours", "Colours", OPEN_DOC, false, |s, p| open(s, p, "database.colours")),
        spec!("database.treatments", "Surface treatments", OPEN_DOC, false, |s, p| open(s, p, "database.treatments")),
        spec!("database.kits", "Kits", OPEN_DOC, false, |s, p| open(s, p, "database.kits")),
        spec!("database.estimateConfigs", "Estimate configurations", OPEN_DOC, false, |s, p| open(s, p, "database.estimateConfigs")),
        spec!("database.labour", "Labour costs", OPEN_DOC, false, |s, p| open(s, p, "database.labour")),
        spec!("database.expenses", "Misc. expenses", OPEN_DOC, false, |s, p| open(s, p, "database.expenses")),
        spec!("database.profileThermal", "Profile thermal transmittance", OPEN_DOC, false, |s, p| open(s, p, "database.profileThermal")),
        spec!("database.glassThermal", "Glass thermal transmittance", OPEN_DOC, false, |s, p| open(s, p, "database.glassThermal")),
        spec!("database.ceCertificates", "CE Certificates", OPEN_DOC, false, |s, p| open(s, p, "database.ceCertificates")),
    ];
    v.extend([
        spec!(
            "catalog.addRecord",
            "Add record",
            "{catalog, table (series | profiles | accessories | glass | panels | colours | treatments | kits | estimate_configs | labour | expenses | profile_thermal | glass_thermal | ce_certificates | price_lists), series? (profiles: default the first), record (an object with at least a code)}",
            false,
            add_record
        ),
        spec!(
            "catalog.setRecord",
            "Edit record",
            "{catalog, table (series | profiles | accessories | glass | panels | colours | treatments | kits | estimate_configs | labour | expenses | profile_thermal | glass_thermal | ce_certificates | price_lists), series? (profiles: default the first), code, fields (an object: the fields to change)}",
            false,
            set_record
        ),
        spec!(
            "catalog.deleteRecord",
            "Delete record",
            "{catalog, table (series | profiles | accessories | glass | panels | colours | treatments | kits | estimate_configs | labour | expenses | profile_thermal | glass_thermal | ce_certificates | price_lists), series? (profiles: default the first), code}",
            false,
            delete_record
        ),
        spec!(
            "catalog.duplicate",
            "Duplicate catalog",
            "{id? (default: the active job's catalog), new_id, name?}",
            false,
            duplicate
        ),
        spec!("catalog.undo", "Undo catalog edit", "{}", false, undo),
        spec!("catalog.redo", "Redo catalog edit", "{}", false, redo),
        spec!("job.applyEstimateConfig", "Apply estimate configuration", "{code (an estimate configuration of the job's catalog)}", true, apply_config),
        spec!("job.setExpenses", "Misc. expenses", "{codes (expenses of the job's catalog, as a list or comma-separated)}", true, set_expenses),
        spec!(
            "ce.setup",
            "CE Marking Setup",
            "{manufacturer?, address?, notified_body?, dop_prefix? (declarations of performance are numbered prefix-number), next_dop? (the next number)}",
            false,
            ce_setup
        ),
    ]);
    v
}

/// The catalog `catalog` names, else the active job's, else the first loaded.
fn chosen(s: &mut Session, cmd: &str, p: &Value) -> Result<Arc<Catalog>> {
    match opt_string(cmd, p, "catalog")? {
        Some(id) => s.catalog(id.trim()),
        None => match s.doc().map(|d| d.catalog.clone()) {
            Ok(own) => s.catalog(&own.id).or(Ok(own)),
            Err(_) => s.catalogs.first().cloned().ok_or_else(|| EngineError::Other("no catalog is loaded".into())),
        },
    }
}

/// Whether `c` is the bundled demo catalog, which is never edited.
fn is_builtin(c: &Arc<Catalog>) -> bool {
    Arc::ptr_eq(c, &crate::demo_catalog())
}

/// The scalar text of field `key` for the grid; lists and tables as a short summary.
fn cell(key: &str, v: Option<&Value>) -> Value {
    match v {
        None | Some(Value::Null) => Value::String(String::new()),
        // A colour's red, green and blue, each listed (`230, 230, 230`), not as a size range.
        Some(Value::Array(a)) if key == "rgb" => {
            Value::String(a.iter().map(|x| x.as_f64().map(|f| format!("{f}")).unwrap_or_default()).collect::<Vec<_>>().join(", "))
        }
        Some(Value::Array(a)) if a.iter().all(|x| x.is_string()) => Value::String(a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")),
        // Sizes: the first and last, and how many (`800–1600 (5)`).
        Some(Value::Array(a)) if !a.is_empty() && a.iter().all(Value::is_number) => {
            let n = |x: Option<&Value>| x.and_then(Value::as_f64).map(|f| format!("{f}")).unwrap_or_default();
            Value::String(if a.len() == 1 { n(a.first()) } else { format!("{}–{} ({})", n(a.first()), n(a.last()), a.len()) })
        }
        // Records (a kit's items, a series' bead rules): how many.
        Some(Value::Array(a)) => Value::from(a.len()),
        Some(Value::Object(_)) => Value::String("{…}".into()),
        Some(v) => v.clone(),
    }
}

/// The series `series` names (default: the first) in a catalog's JSON, for the profiles table.
fn series_index(cat: &Value, cmd: &str, series: Option<&str>) -> Result<usize> {
    let list = cat.get("series").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    match series {
        None if list.is_empty() => Err(bad(cmd, "the catalog has no series to hold profiles")),
        None => Ok(0),
        Some(code) => list
            .iter()
            .position(|s| s.get("code").and_then(Value::as_str) == Some(code))
            .ok_or_else(|| bad(cmd, format!("the catalog has no series `{code}`"))),
    }
}

/// The records of `table` in a catalog's JSON, created empty when the file left it out.
fn records_mut<'a>(cat: &'a mut Value, cmd: &str, table: &Table, series: Option<&str>) -> Result<&'a mut Vec<Value>> {
    let holder = if table.in_series() {
        let i = series_index(cat, cmd, series)?;
        cat.get_mut("series").and_then(|s| s.get_mut(i)).ok_or_else(|| bad(cmd, "no such series"))?
    } else {
        cat
    };
    let obj = holder.as_object_mut().ok_or_else(|| EngineError::Other("a catalog is not an object".into()))?;
    let key = if table.in_series() { "profiles" } else { table.key };
    let slot = obj.entry(key).or_insert_with(|| Value::Array(Vec::new()));
    slot.as_array_mut().ok_or_else(|| EngineError::Other(format!("`{key}` is not a list")))
}

fn records<'a>(cat: &'a Value, cmd: &str, table: &Table, series: Option<&str>) -> Result<&'a [Value]> {
    let holder = if table.in_series() {
        let i = series_index(cat, cmd, series)?;
        cat.get("series").and_then(|s| s.get(i)).ok_or_else(|| bad(cmd, "no such series"))?
    } else {
        cat
    };
    let key = if table.in_series() { "profiles" } else { table.key };
    Ok(holder.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default())
}

fn code_of(v: &Value) -> &str {
    v.get("code").and_then(Value::as_str).unwrap_or_default()
}

/// Opens table `cmd` of a catalog: its columns and rows, for the Database window.
pub(crate) fn open(s: &mut Session, p: &Value, cmd: &str) -> Result<Value> {
    let table = table_of_command(cmd).ok_or_else(|| EngineError::Other(format!("`{cmd}` opens no table")))?;
    let c = chosen(s, cmd, p)?;
    let series = opt_string(cmd, p, "series")?;
    let cat = to_json(c.as_ref())?;
    let (series, list) = if table.in_series() {
        if c.series.is_empty() {
            (None, &[][..])
        } else {
            let i = series_index(&cat, cmd, series.as_deref())?;
            (c.series.get(i).map(|s| s.code.clone()), records(&cat, cmd, table, series.as_deref())?)
        }
    } else {
        (None, records(&cat, cmd, table, None)?)
    };
    let rows: Vec<Value> = list.iter().map(|r| Value::Array(table.columns.iter().map(|k| cell(k, r.get(*k))).collect())).collect();
    // A series' profiles are a table of their own.
    let records: Vec<Value> = list
        .iter()
        .map(|r| match r {
            Value::Object(o) if table.key == "series" => {
                Value::Object(o.iter().filter(|(k, _)| *k != "profiles").map(|(k, v)| (k.clone(), v.clone())).collect())
            }
            r => r.clone(),
        })
        .collect();
    let choices: Map<String, Value> = table.choices.iter().map(|(k, v)| ((*k).to_string(), json!(v))).collect();
    Ok(json!({
        "catalog": c.id,
        "editable": !is_builtin(&c),
        "table": table.key,
        "label": table.label,
        "series": series,
        "seriesList": c.series.iter().map(|s| s.code.as_str()).collect::<Vec<_>>(),
        "columns": table.columns,
        "choices": choices,
        "rows": rows,
        "records": records,
    }))
}

/// The table a record command names.
fn table_param(cmd: &str, p: &Value) -> Result<&'static Table> {
    let key = req_string(cmd, p, "table")?;
    table(key.trim()).ok_or_else(|| {
        let keys: Vec<&str> = TABLES.iter().map(|t| t.key).collect();
        bad(cmd, format!("`table` must be one of {}", keys.join(", ")))
    })
}

/// Applies `f` to the JSON of catalog `catalog`, checks the result and puts it in place of the
/// loaded one. The bundled demo is refused.
pub(crate) fn edit(s: &mut Session, cmd: &str, p: &Value, f: impl FnOnce(&mut Value) -> Result<Value>) -> Result<Value> {
    let id = req_string(cmd, p, "catalog")?;
    let c = s.catalog(id.trim())?;
    if is_builtin(&c) {
        return Err(bad(cmd, format!("catalog `{}` is the bundled demo and cannot be changed: duplicate it first (catalog.duplicate)", c.id)));
    }
    let mut cat = to_json(c.as_ref())?;
    let out = f(&mut cat)?;
    let new: Catalog = serde_json::from_value(cat).map_err(|e| bad(cmd, e.to_string()))?;
    if new.id != c.id {
        return Err(bad(cmd, "a record edit cannot change the catalog's id"));
    }
    new.validate().map_err(|e| bad(cmd, e.to_string()))?;
    let slot = s.catalogs.iter_mut().find(|x| Arc::ptr_eq(x, &c)).ok_or_else(|| EngineError::Other("the catalog went away".into()))?;
    *slot = Arc::new(new);
    Ok(out)
}

fn object_param(cmd: &str, p: &Value, key: &str) -> Result<Map<String, Value>> {
    match get(p, key) {
        Some(Value::Object(o)) => Ok(o.clone()),
        Some(Value::String(t)) => match serde_json::from_str::<Value>(t) {
            Ok(Value::Object(o)) => Ok(o),
            _ => Err(bad(cmd, format!("`{key}` must be an object"))),
        },
        Some(_) => Err(bad(cmd, format!("`{key}` must be an object"))),
        None => Err(bad(cmd, format!("`{key}` is required"))),
    }
}

fn add_record(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "catalog.addRecord";
    let table = table_param(cmd, p)?;
    let series = opt_string(cmd, p, "series")?;
    let record = object_param(cmd, p, "record")?;
    let code = record.get("code").and_then(Value::as_str).map(str::trim).unwrap_or_default().to_string();
    if code.is_empty() {
        return Err(bad(cmd, "the record needs a code"));
    }
    // What the record leaves out comes from the table's template.
    let mut full = table.template(&code);
    if let Some(o) = full.as_object_mut() {
        for (k, v) in record {
            o.insert(k, v);
        }
        o.insert("code".into(), Value::String(code.clone()));
    }
    edit(s, cmd, p, |cat| {
        let list = records_mut(cat, cmd, table, series.as_deref())?;
        if list.iter().any(|r| code_of(r) == code) {
            return Err(bad(cmd, format!("{} already has a record `{code}`", table.key)));
        }
        if list.len() >= framecraft_geom::limits::MAX_CATALOG_ITEMS {
            return Err(bad(cmd, format!("{} is full", table.key)));
        }
        list.push(full);
        Ok(json!({"table": table.key, "code": code}))
    })
}

fn set_record(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "catalog.setRecord";
    let table = table_param(cmd, p)?;
    let series = opt_string(cmd, p, "series")?;
    let code = req_string(cmd, p, "code")?;
    let fields = object_param(cmd, p, "fields")?;
    edit(s, cmd, p, |cat| {
        let list = records_mut(cat, cmd, table, series.as_deref())?;
        let r = list.iter_mut().find(|r| code_of(r) == code).ok_or_else(|| bad(cmd, format!("{} has no record `{code}`", table.key)))?;
        let o = r.as_object_mut().ok_or_else(|| EngineError::Other("a record is not an object".into()))?;
        let new_code = fields.get("code").and_then(Value::as_str).map(str::trim).map(str::to_string);
        for (k, v) in fields {
            o.insert(k, v);
        }
        if let Some(c) = &new_code {
            o.insert("code".into(), Value::String(c.clone()));
        }
        let code = new_code.unwrap_or(code.clone());
        if list.iter().filter(|r| code_of(r) == code).count() > 1 {
            return Err(bad(cmd, format!("{} already has a record `{code}`", table.key)));
        }
        Ok(json!({"table": table.key, "code": code}))
    })
}

fn delete_record(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "catalog.deleteRecord";
    let table = table_param(cmd, p)?;
    let series = opt_string(cmd, p, "series")?;
    let code = req_string(cmd, p, "code")?;
    edit(s, cmd, p, |cat| {
        let list = records_mut(cat, cmd, table, series.as_deref())?;
        let before = list.len();
        list.retain(|r| code_of(r) != code);
        if list.len() == before {
            return Err(bad(cmd, format!("{} has no record `{code}`", table.key)));
        }
        Ok(json!({"table": table.key, "deleted": code}))
    })
}

fn duplicate(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "catalog.duplicate";
    let from = match opt_string(cmd, p, "id")? {
        Some(id) => s.catalog(id.trim())?,
        None => chosen(s, cmd, &json!({}))?,
    };
    let new_id = req_string(cmd, p, "new_id")?.trim().to_string();
    if s.catalogs.iter().any(|c| c.id == new_id) || s.library.as_ref().is_some_and(|l| l.entry(&new_id).is_some()) {
        return Err(bad(cmd, format!("there is a catalog `{new_id}` already")));
    }
    if s.library.is_some() && !crate::library::valid_id(&new_id) {
        return Err(bad(cmd, format!("catalog id `{new_id}`: use letters, digits, `-`, `_` and `.`, so it can be kept in the library")));
    }
    if s.catalogs.len() >= MAX_CATALOGS {
        return Err(EngineError::Other(format!("at most {MAX_CATALOGS} catalogs can be loaded at once")));
    }
    let mut c = (*from).clone();
    c.id = new_id.clone();
    c.name = match opt_string(cmd, p, "name")? {
        Some(n) => n,
        None => format!("{} (copy)", from.name),
    };
    c.validate().map_err(|e| bad(cmd, e.to_string()))?;
    let name = c.name.clone();
    let c = Arc::new(c);
    s.catalogs.push(c.clone());
    // The copy is kept in the library, where its edits then go.
    let saved = match s.library.as_mut() {
        Some(lib) => {
            lib.save(&c, None)?;
            true
        }
        None => false,
    };
    Ok(json!({"id": new_id, "name": name, "from": from.id, "saved": saved}))
}

fn undo(s: &mut Session, _p: &Value) -> Result<Value> {
    let prev = s.catalog_history.undo.pop().ok_or_else(|| EngineError::Other("there is no catalog edit to undo".into()))?;
    let now = std::mem::replace(&mut s.catalogs, prev);
    s.catalog_history.redo.push(now);
    Ok(json!({"undo": s.catalog_history.undo.len(), "redo": s.catalog_history.redo.len()}))
}

fn redo(s: &mut Session, _p: &Value) -> Result<Value> {
    let next = s.catalog_history.redo.pop().ok_or_else(|| EngineError::Other("there is no catalog edit to redo".into()))?;
    let now = std::mem::replace(&mut s.catalogs, next);
    s.catalog_history.undo.push(now);
    Ok(json!({"undo": s.catalog_history.undo.len(), "redo": s.catalog_history.redo.len()}))
}

/// The loaded catalogs as they were before each catalog edit, and after each one undone.
#[derive(Debug, Clone, Default)]
pub struct CatalogHistory {
    pub undo: Vec<Vec<Arc<Catalog>>>,
    pub redo: Vec<Vec<Arc<Catalog>>>,
}

impl CatalogHistory {
    /// Records that the catalogs were `before` an edit.
    pub(crate) fn push(&mut self, before: Vec<Arc<Catalog>>) {
        self.undo.push(before);
        if self.undo.len() > CATALOG_UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
}

/// Whether two lists of catalogs are the same ones.
pub(crate) fn same_catalogs(a: &[Arc<Catalog>], b: &[Arc<Catalog>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| Arc::ptr_eq(x, y))
}

/// The catalog the active job's codes refer to: its own copy, which catalog edits reach only
/// through `catalog.use`.
fn job_catalog(s: &Session) -> Result<Arc<Catalog>> {
    let d = s.doc()?;
    Ok(d.catalog.clone())
}

fn apply_config(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "job.applyEstimateConfig";
    let code = req_string(cmd, p, "code")?;
    let cat = job_catalog(s)?;
    let c = cat.estimate_config(code.trim()).map_err(|e| bad(cmd, e.to_string()))?.clone();
    let mut rates = Vec::new();
    let doc = s.doc_mut()?;
    let pr = &mut doc.job.pricing;
    pr.waste_pct = c.waste_pct;
    pr.general_pct = c.general_pct;
    pr.profit_pct = c.profit_pct;
    pr.commission_pct = c.commission_pct;
    pr.misc_pct = c.misc_pct;
    pr.discount_pct = c.discount_pct;
    pr.vat_pct = c.vat_pct;
    for l in &c.labour {
        let l = cat.labour_rate(l).map_err(|e| bad(cmd, e.to_string()))?;
        let slot = match l.phase {
            Phase::Cutting => &mut pr.rates.cutting,
            Phase::Machining => &mut pr.rates.machining,
            Phase::Assembly => &mut pr.rates.assembly,
            Phase::Installation => &mut pr.rates.installation,
        };
        *slot = l.rate_h;
        rates.push(json!({"phase": l.phase.name(), "rate": l.rate_h}));
    }
    doc.job.expenses = c.expenses.clone();
    doc.job.validate().map_err(|e| bad(cmd, e.to_string()))?;
    Ok(json!({"config": c.code, "rates": rates, "expenses": c.expenses}))
}

fn set_expenses(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "job.setExpenses";
    let codes: Vec<String> = match get(p, "codes") {
        Some(Value::Array(a)) => {
            a.iter().map(|v| v.as_str().map(|t| t.trim().to_string()).ok_or_else(|| bad(cmd, "`codes` must be text"))).collect::<Result<_>>()?
        }
        Some(Value::String(t)) => t.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect(),
        Some(_) => return Err(bad(cmd, "`codes` must be a list of expense codes")),
        None => return Err(bad(cmd, "`codes` is required")),
    };
    let cat = job_catalog(s)?;
    for c in &codes {
        cat.expense(c).map_err(|e| bad(cmd, e.to_string()))?;
    }
    let doc = s.doc_mut()?;
    doc.job.expenses = codes.clone();
    doc.job.validate().map_err(|e| bad(cmd, e.to_string()))?;
    Ok(json!({"expenses": codes}))
}

/// The company's details for the CE marking: who makes the windows and how declarations of
/// performance are numbered. Kept by the app with its settings, not in a catalog or a job.
/// Read leniently: a settings file written by a later version still loads.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CeSetup {
    pub manufacturer: String,
    pub address: String,
    pub notified_body: String,
    pub dop_prefix: String,
    pub next_dop: u64,
}

fn ce_setup(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "ce.setup";
    let mut ce = s.ce.clone();
    for (key, slot) in [
        ("manufacturer", &mut ce.manufacturer),
        ("address", &mut ce.address),
        ("notified_body", &mut ce.notified_body),
        ("dop_prefix", &mut ce.dop_prefix),
    ] {
        if let Some(v) = opt_string(cmd, p, key)? {
            if v.len() > framecraft_geom::limits::MAX_TEXT || v.chars().any(|c| c.is_control() && c != '\n') {
                return Err(bad(cmd, format!("`{key}` is too long or has control characters")));
            }
            *slot = v;
        }
    }
    if let Some(n) = crate::params::opt_count(cmd, p, "next_dop", u64::from(u32::MAX))? {
        ce.next_dop = n;
    }
    s.ce = ce;
    to_json(&s.ce)
}
