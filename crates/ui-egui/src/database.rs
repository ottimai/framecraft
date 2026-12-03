//! The Database window: every table of a catalog (series, profiles, fittings, glass, panels,
//! colours, surface treatments, kits, estimate configurations, labour costs, expenses, thermal
//! values, CE certificates) in a grid, with a form to add, change and delete a record.
//!
//! It is thin like the rest of the UI: what it shows comes from the `database.*` commands and
//! every change goes through `catalog.addRecord`, `catalog.setRecord`, `catalog.deleteRecord`,
//! `catalog.duplicate`, `catalog.undo` and `catalog.redo`, so the control channel and the CLI do
//! the same things. The bundled demo catalog is read-only; the window offers to duplicate it.

use std::sync::Arc;

use egui::{Align2, Button, Label, RichText, ScrollArea, TextEdit};
use framecraft_engine::cmd::database::{TABLES, Table, table, table_of_command};
use serde_json::{Map, Value, json};

use crate::FrameApp;
use crate::i18n::{fmt, tr, trf};

/// The window's state between frames.
#[derive(Debug, Clone, Default)]
pub struct DatabaseWindow {
    pub open: bool,
    /// The table in front, by catalog key (`glass`).
    pub table: &'static str,
    /// The catalog shown; `None` until the first view names it (the active job's).
    pub catalog: Option<String>,
    /// The series whose profiles show.
    pub series: Option<String>,
    /// Rows whose cells hold this text (any case) show.
    pub filter: String,
    /// The column the rows are sorted by, and whether from the highest down; `None` keeps the
    /// catalog's order.
    pub sort: Option<(String, bool)>,
    /// The record in the form.
    pub editor: Option<Editor>,
    /// The id a duplicate of the catalog gets.
    pub new_id: String,
    pub error: Option<String>,
    /// A button the control channel pressed, acted on in the next frame.
    pub pending: Option<&'static str>,
    view: Option<(Key, Arc<Value>)>,
}

/// What a view was made from: the catalogs (by identity), the table, the catalog and the series.
type Key = (Vec<usize>, &'static str, Option<String>, Option<String>);

/// A record being edited: its fields as text.
#[derive(Debug, Clone, PartialEq)]
pub struct Editor {
    /// The record's code before the edit; `None` for a new record.
    pub code: Option<String>,
    pub fields: Vec<EditField>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EditField {
    pub name: String,
    pub value: String,
    pub kind: FieldKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FieldKind {
    Text,
    Number,
    Switch,
    /// A list or a table written as text (`Shape`).
    List(Shape),
    /// Anything else structured (a cross-section, a kit rule's quantity), typed as JSON.
    Json,
    Choice(&'static [&'static str]),
}

/// How a list field is written in the form: `;` between values, since `,` is a decimal comma in
/// some languages, and a line per row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// Numbers (`1000; 1200,5`).
    Numbers,
    /// Whole numbers (a colour's `230; 230; 230`).
    Whole,
    /// Codes (`L-CUT; L-ASM`).
    Codes,
    /// Records, one per line, their fields in this order.
    Rows(&'static [(&'static str, Cell)]),
    /// Rows of numbers, one per line (a price list's prices, a row per height).
    Grid,
    /// `name = text`, one per line (a series' default profiles).
    Pairs,
}

/// A field of a [`Shape::Rows`] line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cell {
    Text,
    Number,
    /// A number that may be left out at the end of the line (the record's default then stands).
    Optional,
    /// Text that may be left out, as an optional number may.
    OptionalText,
    /// Plain kit items that may be left out (a bead rule's glazing accessories): `code qty` or
    /// `code qty width height`, joined by `+`.
    Items,
}

impl Cell {
    fn optional(self) -> bool {
        matches!(self, Cell::Optional | Cell::OptionalText | Cell::Items)
    }
}

/// The keys a [`Cell::Items`] item may have; one with others is written as JSON.
const ITEM_KEYS: [&str; 4] = ["accessory", "qty", "width", "height"];

/// Kit items written as a [`Cell::Items`] cell; None when one isn't a plain item or its code
/// would not read back (empty, or with a space, `+` or `;`).
fn items_text(v: &Value) -> Option<String> {
    let item = |x: &Value| -> Option<String> {
        let o = x.as_object()?;
        if o.keys().any(|k| !ITEM_KEYS.contains(&k.as_str())) {
            return None;
        }
        let code = o.get("accessory")?.as_str()?;
        if code.is_empty() || code.contains(|c: char| c.is_whitespace() || c == '+' || c == ';') {
            return None;
        }
        let qty = number(o.get("qty")?.as_f64()?);
        let factor = |k: &str| o.get(k).map_or(Some(0.0), Value::as_f64);
        Some(match (factor("width")?, factor("height")?) {
            (w, h) if w == 0.0 && h == 0.0 => format!("{code} {qty}"),
            (w, h) => format!("{code} {qty} {} {}", number(w), number(h)),
        })
    };
    v.as_array()?.iter().map(item).collect::<Option<Vec<_>>>().map(|t| t.join(" + "))
}

/// A [`Cell::Items`] cell read back as kit items; an error names the part that doesn't read.
fn items_value(field: &str, cell: &str) -> Result<Value, String> {
    let bad = |part: &str| trf("`{field}`: write `{value}` as code quantity [width height]", &[("field", &field), ("value", &part)]);
    let mut items = Vec::new();
    for part in cell.split('+').map(str::trim).filter(|p| !p.is_empty()).take(MAX_LIST) {
        let words: Vec<&str> = part.split_whitespace().collect();
        let num = |w: &str| fmt::parse_num(w).ok_or_else(|| bad(part));
        let mut o = Map::new();
        match words[..] {
            [code, qty] => {
                o.insert("accessory".into(), Value::from(code));
                o.insert("qty".into(), Value::from(num(qty)?));
            }
            [code, qty, w, h] => {
                o.insert("accessory".into(), Value::from(code));
                o.insert("qty".into(), Value::from(num(qty)?));
                o.insert("width".into(), Value::from(num(w)?));
                o.insert("height".into(), Value::from(num(h)?));
            }
            _ => return Err(bad(part)),
        }
        items.push(Value::Object(o));
    }
    Ok(Value::Array(items))
}

/// The list fields of the tables and how each is written.
const SHAPES: &[(&str, Shape)] = &[
    ("rgb", Shape::Whole),
    ("sash_min", Shape::Numbers),
    ("sash_max", Shape::Numbers),
    ("widths", Shape::Numbers),
    ("heights", Shape::Numbers),
    ("labour", Shape::Codes),
    ("expenses", Shape::Codes),
    ("items", Shape::Rows(&[("accessory", Cell::Text), ("qty", Cell::Number), ("width", Cell::Optional), ("height", Cell::Optional)])),
    (
        "beads",
        Shape::Rows(&[
            ("profile", Cell::Text),
            ("min", Cell::Number),
            ("max", Cell::Number),
            ("rebate", Cell::Optional),
            ("family", Cell::OptionalText),
            ("bottom", Cell::OptionalText),
            ("items", Cell::Items),
        ]),
    ),
    ("prices", Shape::Grid),
    ("defaults", Shape::Pairs),
];

/// The most lines or values a list field reads.
const MAX_LIST: usize = 10_000;

/// `v` written as `shape`; `None` when it doesn't have that shape (it is then typed as JSON).
fn list_text(shape: Shape, v: &Value) -> Option<String> {
    let join = |a: &[Value], f: &dyn Fn(&Value) -> Option<String>| a.iter().map(f).collect::<Option<Vec<String>>>().map(|t| t.join("; "));
    let num = |x: &Value| x.as_f64().map(number);
    let code = |x: &Value| x.as_str().map(str::to_string);
    match shape {
        Shape::Numbers => join(v.as_array()?, &num),
        Shape::Whole => join(v.as_array()?, &|x: &Value| x.as_i64().map(|i| i.to_string())),
        Shape::Codes => join(v.as_array()?, &code),
        Shape::Grid => v.as_array()?.iter().map(|r| join(r.as_array()?, &num)).collect::<Option<Vec<_>>>().map(|l| l.join("\n")),
        Shape::Rows(keys) => v
            .as_array()?
            .iter()
            .map(|r| {
                let o = r.as_object()?;
                if o.keys().any(|k| keys.iter().all(|(key, _)| key != k)) {
                    return None;
                }
                let cells: Option<Vec<String>> = keys
                    .iter()
                    .map(|(k, c)| match c {
                        Cell::Text | Cell::OptionalText => Some(o.get(*k).and_then(code).unwrap_or_default()),
                        Cell::Number | Cell::Optional => o.get(*k).map_or(Some(String::new()), num),
                        Cell::Items => o.get(*k).map_or(Some(String::new()), items_text),
                    })
                    .collect();
                // Optional numbers left out at the end (a kit item's factors) are not written.
                let mut cells = cells?;
                while cells.len() > required(keys) && cells.last().is_some_and(String::is_empty) {
                    cells.pop();
                }
                Some(cells.join("; "))
            })
            .collect::<Option<Vec<_>>>()
            .map(|l| l.join("\n")),
        Shape::Pairs => v.as_object()?.iter().map(|(k, x)| Some(format!("{k} = {}", x.as_str()?))).collect::<Option<Vec<_>>>().map(|l| l.join("\n")),
    }
}

/// The JSON `text` written as `shape` stands for; an error says what doesn't read.
fn list_value(shape: Shape, name: &str, text: &str) -> Result<Value, String> {
    let field = column(name);
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).take(MAX_LIST).collect();
    let split = |t: &str| -> Vec<String> { t.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).take(MAX_LIST).collect() };
    let nums = |t: &str| -> Result<Vec<Value>, String> {
        split(t)
            .iter()
            .map(|x| {
                fmt::parse_num(x).map(Value::from).ok_or_else(|| trf("`{field}`: `{value}` is not a number", &[("field", &field), ("value", x)]))
            })
            .collect()
    };
    Ok(match shape {
        Shape::Numbers => Value::Array(nums(&lines.join(";"))?),
        Shape::Whole => Value::Array(
            split(&lines.join(";"))
                .iter()
                .map(|x| {
                    x.parse::<i64>()
                        .map(Value::from)
                        .map_err(|_| trf("`{field}`: `{value}` is not a whole number", &[("field", &field), ("value", x)]))
                })
                .collect::<Result<_, _>>()?,
        ),
        Shape::Codes => Value::Array(split(&lines.join(";")).into_iter().map(Value::String).collect()),
        Shape::Grid => Value::Array(lines.iter().map(|l| nums(l).map(Value::Array)).collect::<Result<_, _>>()?),
        Shape::Rows(keys) => {
            let heads = row_heads(keys);
            let mut rows = Vec::new();
            for (i, line) in lines.iter().enumerate() {
                let cells: Vec<&str> = line.split(';').map(str::trim).collect();
                // Optional numbers at the end may be left out; the record's default stands for them.
                if !(required(keys)..=keys.len()).contains(&cells.len()) || cells.first().is_none_or(|c| c.is_empty()) {
                    let n = i + 1;
                    return Err(trf("`{field}` line {n}: write {columns}", &[("field", &field), ("n", &n), ("columns", &heads)]));
                }
                let mut o = Map::new();
                for ((k, kind), cell) in keys.iter().zip(cells) {
                    if kind.optional() && cell.is_empty() {
                        continue;
                    }
                    let v = if *kind == Cell::Items {
                        items_value(&field, cell)?
                    } else if !matches!(kind, Cell::Text | Cell::OptionalText) {
                        Value::from(
                            fmt::parse_num(cell)
                                .ok_or_else(|| trf("`{field}`: `{value}` is not a number", &[("field", &field), ("value", &cell)]))?,
                        )
                    } else {
                        Value::String(cell.to_string())
                    };
                    o.insert((*k).to_string(), v);
                }
                rows.push(Value::Object(o));
            }
            Value::Array(rows)
        }
        Shape::Pairs => {
            let mut o = Map::new();
            for line in lines {
                let (k, v) = line.split_once('=').ok_or_else(|| trf("`{field}`: write one `name = value` per line", &[("field", &field)]))?;
                o.insert(k.trim().to_string(), Value::String(v.trim().to_string()));
            }
            Value::Object(o)
        }
    })
}

/// How many fields a [`Shape::Rows`] line needs: up to the last that isn't optional.
fn required(keys: &[(&str, Cell)]) -> usize {
    keys.iter().rposition(|(_, c)| !c.optional()).map_or(0, |i| i + 1)
}

/// The fields of a [`Shape::Rows`] line as a hint writes them, optional ones in brackets.
fn row_heads(keys: &[(&str, Cell)]) -> String {
    keys.iter().map(|(k, c)| if c.optional() { format!("[{}]", column(k)) } else { column(k) }).collect::<Vec<_>>().join("; ")
}

/// What to write in a list field, shown while it is empty and on hover.
fn list_hint(shape: Shape) -> String {
    match shape {
        Shape::Numbers | Shape::Whole | Shape::Codes => tr("values separated by ;").to_string(),
        Shape::Grid => tr("one row per line, values separated by ;").to_string(),
        Shape::Rows(keys) => {
            let heads = row_heads(keys);
            trf("one per line: {columns}", &[("columns", &heads)])
        }
        Shape::Pairs => tr("one `name = value` per line").to_string(),
    }
}

impl DatabaseWindow {
    /// Open the window on the table menu command `id` opens.
    pub fn open_on(&mut self, id: &str) -> bool {
        let Some(t) = table_of_command(id) else { return false };
        if self.table != t.key {
            self.editor = None;
            self.filter.clear();
            self.sort = None;
        }
        self.table = t.key;
        self.open = true;
        self.error = None;
        true
    }

    fn table(&self) -> &'static Table {
        table(self.table).or_else(|| TABLES.first()).unwrap_or(&TABLES[0])
    }
}

/// The window's state for `ui.inspect`.
pub fn inspect(app: &FrameApp) -> Value {
    let w = &app.database;
    let fields: Option<Vec<Value>> = w.editor.as_ref().map(|e| e.fields.iter().map(|f| json!({"name": f.name, "value": f.value})).collect());
    json!({
        "open": w.open,
        "table": w.table().key,
        "catalog": w.catalog,
        "series": w.series,
        "filter": w.filter,
        "sort": w.sort.as_ref().map(|(c, d)| json!({"column": c, "descending": d})),
        "record": w.editor.as_ref().map(|e| e.code.clone()),
        "fields": fields,
        "error": w.error,
    })
}

/// `ui.set {database: {...}}`: open the window on a table (`table`: its key or menu command),
/// pick the catalog, series and filter, sort the rows (`sort`: `{column, descending?}`, or null
/// for the catalog's order), open a record in the form (`record`: its code, or null
/// for a new one), change the form's fields (`fields`) and press a button (`press`: save,
/// delete, close).
pub fn set(app: &mut FrameApp, p: &Value) -> Result<(), String> {
    let obj = p.as_object().ok_or("`database` is an object")?;
    if let Some(t) = obj.get("table") {
        let name = t.as_str().ok_or("`table` is a table key or a database command")?;
        let command = table(name).map_or(name, |t| t.command);
        if !app.database.open_on(command) {
            let keys: Vec<&str> = TABLES.iter().map(|t| t.key).collect();
            return Err(format!("no table `{name}` (one of {})", keys.join(", ")));
        }
    }
    let text = |k: &str| obj.get(k).map(|v| v.as_str().map(str::to_string).ok_or_else(|| format!("`{k}` is text")));
    if let Some(c) = text("catalog") {
        app.database.catalog = Some(c?);
        app.database.series = None;
        app.database.editor = None;
    }
    if let Some(sr) = text("series") {
        app.database.series = Some(sr?);
        app.database.editor = None;
    }
    if let Some(f) = text("filter") {
        app.database.filter = f?;
    }
    match obj.get("sort") {
        None => {}
        Some(Value::Null) => app.database.sort = None,
        Some(Value::Object(o)) => {
            let c = o.get("column").and_then(Value::as_str).ok_or("`sort.column` is a column name")?;
            let desc = match o.get("descending") {
                None => false,
                Some(d) => d.as_bool().ok_or("`sort.descending` is true or false")?,
            };
            app.database.sort = Some((c.to_string(), desc));
        }
        Some(_) => return Err("`sort` is {column, descending?} or null".into()),
    }
    if let Some(open) = obj.get("open") {
        app.database.open = open.as_bool().ok_or("`open` is true or false")?;
    }
    if let Some(r) = obj.get("record") {
        let v = view(app)?;
        let t = app.database.table();
        app.database.editor = Some(match r {
            Value::Null => editor(t, None, &t.template("")),
            Value::String(code) => {
                let rec = v["records"]
                    .as_array()
                    .and_then(|a| a.iter().find(|x| x["code"].as_str() == Some(code)))
                    .ok_or_else(|| format!("no record `{code}` in {}", t.key))?;
                editor(t, Some(code.clone()), rec)
            }
            _ => return Err("`record` is a code, or null for a new record".into()),
        });
    }
    if let Some(fields) = obj.get("fields") {
        let fields = fields.as_object().ok_or("`fields` maps field names to values")?;
        let ed = app.database.editor.as_mut().ok_or("no record is open (set `record` first)")?;
        for (name, value) in fields {
            let f = ed.fields.iter_mut().find(|f| f.name == *name).ok_or_else(|| format!("the record has no field `{name}`"))?;
            f.value = match value {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
        }
    }
    if let Some(press) = obj.get("press") {
        let press = press.as_str().ok_or("`press` is save, delete or close")?;
        app.database.pending = Some(match press {
            "save" => "save",
            "delete" => "delete",
            "close" => "close",
            _ => return Err(format!("`press` is save, delete or close, not `{press}`")),
        });
    }
    Ok(())
}

/// The view of the current table, fetched again when a catalog, the table or the series changed.
fn view(app: &mut FrameApp) -> Result<Arc<Value>, String> {
    let w = &app.database;
    let key: Key = (app.session.catalogs.iter().map(|c| Arc::as_ptr(c) as usize).collect(), w.table().key, w.catalog.clone(), w.series.clone());
    if let Some((k, v)) = &w.view
        && *k == key
    {
        return Ok(v.clone());
    }
    let mut p = Map::new();
    if let Some(c) = &w.catalog {
        p.insert("catalog".into(), json!(c));
    }
    if let Some(sr) = &w.series
        && w.table().in_series()
    {
        p.insert("series".into(), json!(sr));
    }
    let command = w.table().command;
    let v = match app.execute(command, &Value::Object(p)) {
        Ok(v) => v,
        // A catalog undone away or a series renamed: start again on the defaults.
        Err(e) if key.2.is_some() || key.3.is_some() => {
            app.database.catalog = None;
            app.database.series = None;
            return Err(e);
        }
        Err(e) => return Err(e),
    };
    let v = Arc::new(v);
    let w = &mut app.database;
    w.catalog = v["catalog"].as_str().map(str::to_string);
    w.series = v["series"].as_str().map(str::to_string);
    let key: Key = (key.0, key.1, w.catalog.clone(), w.series.clone());
    w.view = Some((key, v.clone()));
    Ok(v)
}

/// A cell's text: numbers in the interface's format.
fn cell_text(v: &Value) -> String {
    match v {
        Value::Number(n) => n.as_f64().map(number).unwrap_or_default(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => if *b { tr("Yes") } else { tr("No") }.to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A number as short as it reads exactly, in the interface's format.
fn number(v: f64) -> String {
    for places in 0..=6 {
        let t = format!("{v:.places$}");
        if t.parse::<f64>().ok() == Some(v) {
            return fmt::num(v, places);
        }
    }
    fmt::num(v, 6)
}

/// The form for `record` of `table`: its fields in the table's column order, then the rest.
pub fn editor(table: &Table, code: Option<String>, record: &Value) -> Editor {
    let obj = record.as_object().cloned().unwrap_or_default();
    let mut names: Vec<String> = table.columns.iter().map(|c| (*c).to_string()).collect();
    for k in obj.keys() {
        if !names.contains(k) && k != "profiles" {
            names.push(k.clone());
        }
    }
    let fields = names
        .into_iter()
        .map(|name| {
            let v = obj.get(&name);
            let choice = table.choices.iter().find(|(k, _)| *k == name).map(|(_, c)| *c);
            let (kind, value) = match (choice, v) {
                (Some(c), v) => (FieldKind::Choice(c), v.and_then(Value::as_str).unwrap_or_default().to_string()),
                (None, Some(Value::Number(n))) => (FieldKind::Number, n.as_f64().map(number).unwrap_or_default()),
                (None, Some(Value::Bool(b))) => (FieldKind::Switch, b.to_string()),
                (None, Some(x @ (Value::Array(_) | Value::Object(_)))) => {
                    let shape = SHAPES.iter().find(|(k, _)| *k == name).map(|(_, s)| *s);
                    match shape.and_then(|s| Some((s, list_text(s, x)?))) {
                        Some((s, text)) => (FieldKind::List(s), text),
                        None => (FieldKind::Json, x.to_string()),
                    }
                }
                (None, Some(Value::String(s))) => (FieldKind::Text, s.clone()),
                (None, _) => (FieldKind::Text, String::new()),
            };
            EditField { name, value, kind }
        })
        .collect();
    Editor { code, fields }
}

/// The record the form describes, as JSON; an error names the first field that doesn't read.
pub fn record_of(ed: &Editor) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    for f in &ed.fields {
        let v = match f.kind {
            FieldKind::Number => {
                Value::from(fmt::parse_num(&f.value).ok_or_else(|| trf("`{field}` must be a number", &[("field", &column(&f.name))]))?)
            }
            FieldKind::Switch => Value::Bool(f.value == "true"),
            FieldKind::List(shape) => list_value(shape, &f.name, &f.value)?,
            FieldKind::Json => {
                serde_json::from_str(&f.value).map_err(|_| trf("`{field}` is not valid: write it as JSON", &[("field", &column(&f.name))]))?
            }
            FieldKind::Text | FieldKind::Choice(_) => {
                // A field the record left out (empty, so not written) stays out.
                if f.value.is_empty() && f.name != "code" {
                    continue;
                }
                Value::String(f.value.trim().to_string())
            }
        };
        out.insert(f.name.clone(), v);
    }
    Ok(out)
}

/// A field's name as a column heading.
pub fn column(name: &str) -> String {
    let shown = match name {
        "code" => tr("Code"),
        "name" => tr("Name"),
        "description" => tr("Description"),
        "material" => tr("Material"),
        "price_kg" => tr("Price/kg"),
        "uf" => tr("Uf (W/m²K)"),
        "ug" => tr("Ug (W/m²K)"),
        "psi" => tr("Ψ (W/mK)"),
        "role" => tr("Role"),
        "face" => tr("Face (mm)"),
        "depth" => tr("Depth (mm)"),
        "glass_bite" => tr("Glass bite (mm)"),
        "rebate" => tr("Glazing rebate (mm)"),
        "overlap" => tr("Overlap (mm)"),
        "wing" => tr("Wing (mm)"),
        "engagement" => tr("Engagement (mm)"),
        "joint" => tr("Joint"),
        "bar_length" => tr("Bar length (mm)"),
        "price_m" => tr("Price/m"),
        "kg_m" => tr("kg/m"),
        "unit" => tr("Unit"),
        "price" => tr("Price"),
        "thickness" => tr("Thickness (mm)"),
        "price_m2" => tr("Price/m²"),
        "kg_m2" => tr("kg/m²"),
        "min_area_m2" => tr("Minimum area (m²)"),
        "treatment" => tr("Surface treatment"),
        "rgb" => tr("Colour (RGB)"),
        "items" => tr("Kit items"),
        "waste_pct" => tr("Waste %"),
        "general_pct" => tr("General expenses %"),
        "profit_pct" => tr("Profit %"),
        "commission_pct" => tr("Commission %"),
        "misc_pct" => tr("Misc. %"),
        "discount_pct" => tr("Discount %"),
        "vat_pct" => tr("VAT %"),
        "labour" => tr("Labour"),
        "expenses" => tr("Expenses"),
        "phase" => tr("Phase"),
        "rate_h" => tr("Rate/hour"),
        "amount" => tr("Amount"),
        "basis" => tr("Charged per"),
        "series" => tr("Series"),
        "standard" => tr("Standard"),
        "air" => tr("Air permeability"),
        "water" => tr("Watertightness"),
        "wind" => tr("Wind load"),
        "acoustic_db" => tr("Sound reduction (dB)"),
        "body" => tr("Notified body"),
        "report" => tr("Test report"),
        "defaults" => tr("Default profiles"),
        "beads" => tr("Glazing beads"),
        "kits" => tr("Kits"),
        "sash_min" => tr("Smallest sash (mm)"),
        "sash_max" => tr("Largest sash (mm)"),
        "section" => tr("Section"),
        "widths" => tr("Widths"),
        "heights" => tr("Heights"),
        "customer" => tr("Customer"),
        "source" => tr("Priced from"),
        "prices" => tr("Prices"),
        "accessory" => tr("Accessory"),
        "qty" => tr("Quantity"),
        "width" => tr("Width factor"),
        "height" => tr("Height factor"),
        "profile" => tr("Profile"),
        "min" => tr("Glass from (mm)"),
        "family" => tr("Bead family"),
        "bottom" => tr("Bottom bead"),
        "max" => tr("Glass to (mm)"),
        other => return other.replace('_', " "),
    };
    shown.to_string()
}

/// A table's name in the interface.
pub fn table_label(t: &Table) -> &'static str {
    tr(t.label)
}

/// Run a catalog command from the window; its error shows in the window.
fn act(app: &mut FrameApp, id: &str, params: Value) -> bool {
    match app.run(id, params) {
        Ok(_) => {
            app.database.error = None;
            true
        }
        Err(_) => {
            app.database.error = app.ui.error.clone();
            false
        }
    }
}

pub fn show(app: &mut FrameApp, ctx: &egui::Context) {
    if !app.database.open {
        return;
    }
    let mut open = true;
    let (muted, error) = (app.tokens.muted, app.tokens.error);
    egui::Window::new(tr("Database"))
        .id(egui::Id::unique("database-window"))
        .default_size([960.0, 700.0])
        .min_size([520.0, 320.0])
        .pivot(Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
        .collapsible(false)
        .open(&mut open)
        .show(ctx, |ui| {
            let v = view(app);
            toolbar(app, ui, v.as_ref().ok(), muted);
            if let Some(e) = app.database.error.clone() {
                ui.colored_label(error, e);
            }
            ui.separator();
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(200.0);
                    for t in TABLES.iter() {
                        if ui.selectable_label(app.database.table == t.key, table_label(t)).clicked() {
                            app.database.open_on(t.command);
                        }
                    }
                });
                ui.separator();
                ui.vertical(|ui| match &v {
                    Ok(v) => body(app, ui, v, muted),
                    Err(e) => {
                        ui.colored_label(error, crate::errors::message(e));
                    }
                });
            });
        });
    if !open {
        app.database.open = false;
    }
}

/// The catalog picker, and what can be done with the catalog.
fn toolbar(app: &mut FrameApp, ui: &mut egui::Ui, v: Option<&Arc<Value>>, muted: egui::Color32) {
    let editable = v.and_then(|v| v["editable"].as_bool()).unwrap_or(false);
    let current = app.database.catalog.clone().unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Catalog"));
        // The loaded catalogs, then the library's (read from disk when chosen).
        let choices = app.session.catalog_choices();
        let shown = choices.iter().find(|(id, _)| *id == current).map_or(current.clone(), |(_, label)| label.clone());
        let mut pick = None;
        craft_ui::ComboBox::from_id_salt("database-catalog").selected_text(shown).width(320.0).height(420.0).show_ui(ui, |ui| {
            for (id, label) in &choices {
                if ui.selectable_label(*id == current, label).clicked() {
                    pick = Some(id.clone());
                }
            }
        });
        if let Some(id) = pick {
            app.database.catalog = Some(id);
            app.database.series = None;
            app.database.editor = None;
        }
        // The job already works from this very catalog (not an older copy of it).
        let listed = app.session.catalogs.iter().find(|c| c.id == current).cloned();
        let in_use = match (app.session.doc(), &listed) {
            (Ok(d), Some(c)) => Arc::ptr_eq(&d.catalog, c),
            _ => true,
        };
        if ui.add_enabled(!in_use, Button::new(tr("Use in the active job"))).clicked() {
            act(app, "catalog.use", json!({"id": current}));
        }
        let (undo, redo) = (!app.session.catalog_history.undo.is_empty(), !app.session.catalog_history.redo.is_empty());
        if ui.add_enabled(undo, Button::new(tr("Undo"))).on_hover_text(tr("Undo catalog edit")).clicked() {
            act(app, "catalog.undo", json!({}));
            app.database.editor = None;
        }
        if ui.add_enabled(redo, Button::new(tr("Redo"))).on_hover_text(tr("Redo catalog edit")).clicked() {
            act(app, "catalog.redo", json!({}));
            app.database.editor = None;
        }
    });
    ui.horizontal_wrapped(|ui| {
        if !editable {
            ui.label(RichText::new(tr("This catalog is read-only: duplicate it to change it.")).color(muted));
        }
        ui.label(tr("New catalog id"));
        ui.add(TextEdit::singleline(&mut app.database.new_id).desired_width(140.0).id_salt("database-new-id"));
        let new_id = app.database.new_id.trim().to_string();
        if ui.add_enabled(!new_id.is_empty(), Button::new(tr("Duplicate catalog"))).clicked()
            && act(app, "catalog.duplicate", json!({"id": current, "new_id": new_id}))
        {
            app.database.catalog = Some(new_id);
            app.database.new_id.clear();
            app.database.editor = None;
        }
    });
}

/// The table's grid and the form of the record being edited.
fn body(app: &mut FrameApp, ui: &mut egui::Ui, v: &Value, muted: egui::Color32) {
    let t = app.database.table();
    let editable = v["editable"].as_bool().unwrap_or(false);
    let columns: Vec<&str> = v["columns"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let rows = v["rows"].as_array().cloned().unwrap_or_default();
    let records = v["records"].as_array().cloned().unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.heading(table_label(t));
        if t.in_series() {
            let series: Vec<String> =
                v["seriesList"].as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let current = app.database.series.clone().unwrap_or_default();
            ui.label(tr("Series"));
            craft_ui::ComboBox::from_id_salt("database-series").selected_text(current.as_str()).width(160.0).show_ui(ui, |ui| {
                for s in &series {
                    if ui.selectable_label(*s == current, s.as_str()).clicked() {
                        app.database.series = Some(s.clone());
                        app.database.editor = None;
                    }
                }
            });
        }
        ui.label(tr("Filter"));
        ui.add(TextEdit::singleline(&mut app.database.filter).desired_width(160.0).id_salt("database-filter"));
        if t.key == "price_lists" {
            // Priced from the job, not typed in: the form takes the window and the sizes.
            if ui.button(tr("Create price list")).clicked()
                && let Err(e) = app.invoke("catalog.createPriceList")
            {
                app.database.error = Some(e);
            }
        } else if editable && ui.button(tr("Add")).clicked() {
            app.database.editor = Some(editor(t, None, &t.template("")));
        }
    });
    let needle = app.database.filter.trim().to_lowercase();
    let mut shown: Vec<usize> = (0..rows.len())
        .filter(|i| needle.is_empty() || rows[*i].as_array().is_some_and(|r| r.iter().any(|c| cell_text(c).to_lowercase().contains(&needle))))
        .collect();
    if let Some((c, desc)) = &app.database.sort
        && let Some(col) = columns.iter().position(|x| x == c)
    {
        sort_rows(&rows, &mut shown, col, *desc);
    }
    ui.label(RichText::new(trf("{n} of {total} records", &[("n", &shown.len()), ("total", &rows.len())])).color(muted));
    let widths: Vec<f32> = columns.iter().map(|c| if matches!(*c, "code" | "name" | "description") { 150.0 } else { 96.0 }).collect();
    let row_h = ui.text_style_height(&egui::TextStyle::Body) + 6.0;
    let selected = app.database.editor.as_ref().and_then(|e| e.code.clone());
    // Room under the grid for the form, and for the drawing or price grid it shows.
    let extra = if matches!(t.key, "profiles" | "price_lists") { 140.0 } else { 0.0 };
    let editor_h = if app.database.editor.is_some() { 230.0 + extra } else { 0.0 };
    let mut clicked = None;
    ScrollArea::horizontal().id_salt("database-grid-h").show(ui, |ui| {
        ui.horizontal(|ui| {
            // A heading sorts by its column: up, then down. The fonts have no arrows, so the
            // sorted column gets a triangle drawn at its left, ahead of a text that may be cut.
            for (c, w) in columns.iter().zip(&widths) {
                let order = app.database.sort.as_ref().filter(|(s, _)| s == c).map(|(_, d)| *d);
                let pad = if order.is_some() { "    " } else { "" };
                let head = RichText::new(format!("{pad}{}", column(c))).strong().color(muted);
                let r = ui.add_sized([*w, row_h], Button::new(head).frame(false).truncate()).on_hover_text(tr("Sort by this column"));
                if let Some(desc) = order {
                    sort_arrow(ui.painter(), r.rect, desc, muted);
                }
                if r.clicked() {
                    let desc = order == Some(false);
                    app.database.sort = Some(((*c).to_string(), desc));
                }
            }
        });
        let height = (ui.available_height() - editor_h).max(row_h * 4.0);
        ScrollArea::vertical().id_salt("database-grid-v").max_height(height).auto_shrink([false, true]).show_rows(
            ui,
            row_h,
            shown.len(),
            |ui, range| {
                for i in range {
                    let Some(row) = shown.get(i).and_then(|r| rows.get(*r)).and_then(Value::as_array) else { continue };
                    let code = row.first().map(cell_text).unwrap_or_default();
                    ui.horizontal(|ui| {
                        for (j, ((c, w), name)) in row.iter().zip(&widths).zip(&columns).enumerate() {
                            let chosen = t.choices.iter().any(|(k, _)| k == name);
                            let text = if chosen { crate::forms::choice_label(&cell_text(c), "") } else { cell_text(c) };
                            let r = if j == 0 {
                                ui.add_sized([*w, row_h], Button::selectable(selected.as_deref() == Some(code.as_str()), text.as_str()).truncate())
                            } else {
                                ui.add_sized([*w, row_h], Label::new(text.as_str()).truncate().sense(egui::Sense::click()))
                            };
                            if r.clicked() {
                                clicked = shown.get(i).copied();
                            }
                        }
                    });
                }
            },
        );
    });
    if let Some(i) = clicked
        && let Some(rec) = records.get(i)
    {
        let code = rec.get("code").and_then(Value::as_str).unwrap_or_default().to_string();
        app.database.editor = Some(editor(t, Some(code), rec));
    }
    if app.database.editor.is_some() {
        ui.separator();
        edit_form(app, ui, editable);
    }
}

/// A small triangle at the left of a heading: pointing up for an ascending sort, down otherwise.
fn sort_arrow(painter: &egui::Painter, rect: egui::Rect, descending: bool, color: egui::Color32) {
    let (x, y, h) = (rect.left() + 8.0, rect.center().y, 3.5);
    let points = if descending {
        vec![egui::pos2(x - h, y - h * 0.6), egui::pos2(x + h, y - h * 0.6), egui::pos2(x, y + h * 0.8)]
    } else {
        vec![egui::pos2(x - h, y + h * 0.6), egui::pos2(x + h, y + h * 0.6), egui::pos2(x, y - h * 0.8)]
    };
    painter.add(egui::Shape::convex_polygon(points, color, egui::Stroke::NONE));
}

/// Orders `shown` (indexes into `rows`) by column `col`: numbers by value, text by its letters
/// whatever their case, empty cells last; rows that tie keep their order.
pub fn sort_rows(rows: &[Value], shown: &mut [usize], col: usize, descending: bool) {
    let key = |i: &usize| -> (u8, f64, String) {
        let cell = rows.get(*i).and_then(|r| r.get(col));
        let text = cell.map(cell_text).unwrap_or_default();
        let n = match cell {
            Some(Value::Number(n)) => n.as_f64(),
            _ => text.trim().parse::<f64>().ok(),
        }
        .filter(|f| f.is_finite());
        match n {
            Some(f) => (0, f, String::new()),
            None if text.trim().is_empty() => (2, 0.0, String::new()),
            None => (1, 0.0, text.to_lowercase()),
        }
    };
    shown.sort_by(|a, b| {
        let (ka, kb) = (key(a), key(b));
        // Empty cells stay last either way.
        if ka.0 == 2 || kb.0 == 2 {
            return ka.0.cmp(&kb.0);
        }
        let o = ka.0.cmp(&kb.0).then(ka.1.total_cmp(&kb.1)).then_with(|| ka.2.cmp(&kb.2));
        if descending { o.reverse() } else { o }
    });
}

/// The form of the record being edited, with Save, Delete and Close.
fn edit_form(app: &mut FrameApp, ui: &mut egui::Ui, editable: bool) {
    let Some(mut ed) = app.database.editor.take() else { return };
    let title = match &ed.code {
        Some(c) => trf("Record {code}", &[("code", c)]),
        None => tr("New record").to_string(),
    };
    ui.strong(title);
    let mut action = app.database.pending.take();
    ScrollArea::vertical().id_salt("database-form").max_height(170.0).show(ui, |ui| {
        egui::Grid::new(("database-form-grid", app.database.table)).num_columns(4).spacing([12.0, 4.0]).show(ui, |ui| {
            for (i, f) in ed.fields.iter_mut().enumerate() {
                ui.label(column(&f.name));
                ui.add_enabled_ui(editable, |ui| field(ui, f));
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
    });
    if app.database.table == "price_lists" {
        price_grid(ui, &ed);
    }
    if app.database.table == "profiles" {
        section_view(ui, &ed, app.tokens.text, app.tokens.muted);
    }
    ui.horizontal(|ui| {
        if editable && ui.button(tr("Save")).clicked() {
            action = Some("save");
        }
        if editable && ed.code.is_some() && ui.button(tr("Delete")).clicked() {
            action = Some("delete");
        }
        if ui.button(tr("Close")).clicked() {
            action = Some("close");
        }
    });
    let t = app.database.table();
    let mut base = Map::new();
    base.insert("catalog".into(), json!(app.database.catalog.clone().unwrap_or_default()));
    base.insert("table".into(), json!(t.key));
    if t.in_series()
        && let Some(s) = &app.database.series
    {
        base.insert("series".into(), json!(s));
    }
    match action {
        Some("close") => return,
        Some("delete") => {
            let mut p = base;
            p.insert("code".into(), json!(ed.code.clone().unwrap_or_default()));
            if act(app, "catalog.deleteRecord", Value::Object(p)) {
                return;
            }
        }
        Some("save") => match record_of(&ed) {
            Err(e) => app.database.error = Some(e),
            Ok(rec) => {
                let new_code = rec.get("code").and_then(Value::as_str).unwrap_or_default().to_string();
                let mut p = base;
                let id = match &ed.code {
                    Some(code) => {
                        p.insert("code".into(), json!(code));
                        p.insert("fields".into(), Value::Object(rec));
                        "catalog.setRecord"
                    }
                    None => {
                        p.insert("record".into(), Value::Object(rec));
                        "catalog.addRecord"
                    }
                };
                if act(app, id, Value::Object(p)) {
                    ed.code = Some(new_code);
                }
            }
        },
        _ => {}
    }
    app.database.editor = Some(ed);
}

/// The most points of a section drawn.
const MAX_SECTION_POINTS: usize = 20_000;

/// A profile's cross-section from its form: the polylines (mm), each of at least two points, all
/// finite. `None` when the profile has no drawing.
pub fn section_paths(ed: &Editor) -> Option<Vec<Vec<[f64; 2]>>> {
    let f = ed.fields.iter().find(|f| f.name == "section")?;
    let paths: Vec<Vec<[f64; 2]>> = serde_json::from_str(&f.value).ok()?;
    let mut budget = MAX_SECTION_POINTS;
    let mut out = Vec::new();
    for p in paths {
        let p: Vec<[f64; 2]> = p.into_iter().filter(|[x, y]| x.is_finite() && y.is_finite()).take(budget).collect();
        budget = budget.saturating_sub(p.len());
        if p.len() >= 2 {
            out.push(p);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// Where a section lands in a box `size` wide and high, with a margin: the scale (px per mm) and
/// the offset of the drawing's lowest x and y. The drawing keeps its proportions and is centred.
pub fn section_fit(paths: &[Vec<[f64; 2]>], size: [f32; 2]) -> Option<(f64, [f64; 2], [f64; 2])> {
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for [x, y] in paths.iter().flatten() {
        lo = [lo[0].min(*x), lo[1].min(*y)];
        hi = [hi[0].max(*x), hi[1].max(*y)];
    }
    let span = [(hi[0] - lo[0]).max(1e-6), (hi[1] - lo[1]).max(1e-6)];
    let room = [f64::from(size[0]) - 16.0, f64::from(size[1]) - 16.0];
    let scale = (room[0] / span[0]).min(room[1] / span[1]);
    (scale.is_finite() && scale > 0.0).then_some((scale, lo, span))
}

/// The profile's cross-section, as drawn in its catalog, with its face and depth.
fn section_view(ui: &mut egui::Ui, ed: &Editor, ink: egui::Color32, muted: egui::Color32) {
    let Some(paths) = section_paths(ed) else {
        ui.label(RichText::new(tr("No section drawing")).color(muted));
        return;
    };
    let size = [240.0_f32, 130.0];
    let Some((scale, lo, span)) = section_fit(&paths, size) else { return };
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size[0], size[1]), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_stroke(rect, 2.0, egui::Stroke::new(1.0, muted.gamma_multiply(0.4)), egui::StrokeKind::Inside);
        // x along the face to the right, y through the depth from the outside, drawn downward.
        let pad = [(f64::from(size[0]) - span[0] * scale) / 2.0, (f64::from(size[1]) - span[1] * scale) / 2.0];
        let at =
            |[x, y]: [f64; 2]| egui::pos2(rect.left() + (pad[0] + (x - lo[0]) * scale) as f32, rect.top() + (pad[1] + (y - lo[1]) * scale) as f32);
        for p in &paths {
            painter.add(egui::Shape::line(p.iter().map(|q| at(*q)).collect(), egui::Stroke::new(1.0, ink)));
        }
        ui.vertical(|ui| {
            ui.strong(tr("Section"));
            ui.label(RichText::new(trf("{w} × {d} mm", &[("w", &fmt::num(span[0], 1)), ("d", &fmt::num(span[1], 1))])).color(muted));
        });
    });
}

/// A price list's widths, heights and one row of prices per height.
pub type PriceGrid = (Vec<f64>, Vec<f64>, Vec<Vec<f64>>);

/// The sizes and prices of a price list being looked at: widths across, heights down.
pub fn price_rows(ed: &Editor) -> Option<PriceGrid> {
    let get = |name: &str| {
        let f = ed.fields.iter().find(|f| f.name == name)?;
        match f.kind {
            FieldKind::List(shape) => list_value(shape, name, &f.value).ok(),
            _ => serde_json::from_str::<Value>(&f.value).ok(),
        }
    };
    let nums = |v: &Value| v.as_array().map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<f64>>());
    let widths = nums(&get("widths")?)?;
    let heights = nums(&get("heights")?)?;
    let prices: Vec<Vec<f64>> = get("prices")?.as_array()?.iter().map(|r| nums(r).unwrap_or_default()).collect();
    (!widths.is_empty() && prices.len() == heights.len()).then_some((widths, heights, prices))
}

fn price_grid(ui: &mut egui::Ui, ed: &Editor) {
    let Some((widths, heights, prices)) = price_rows(ed) else { return };
    let discount = ed.fields.iter().find(|f| f.name == "discount_pct").and_then(|f| fmt::parse_num(&f.value)).unwrap_or(0.0);
    let net = discount > 0.0;
    ui.strong(if net {
        trf("Prices each, tax included, after the {pct} discount", &[("pct", &fmt::pct(discount, 1))])
    } else {
        tr("Prices each, tax included").to_string()
    });
    ScrollArea::both().id_salt("database-price-grid").max_height(160.0).show(ui, |ui| {
        egui::Grid::new("database-price-grid-cells").striped(true).spacing([14.0, 2.0]).show(ui, |ui| {
            ui.label(RichText::new(tr("Height × width (mm)")).strong());
            for w in &widths {
                ui.label(RichText::new(fmt::num(*w, 0)).strong());
            }
            ui.end_row();
            for (h, row) in heights.iter().zip(&prices) {
                ui.label(RichText::new(fmt::num(*h, 0)).strong());
                for p in row {
                    let v = if net { p * (1.0 - discount.clamp(0.0, 100.0) / 100.0) } else { *p };
                    ui.label(fmt::num(v, 2));
                }
                ui.end_row();
            }
        });
    });
}

fn field(ui: &mut egui::Ui, f: &mut EditField) {
    const WIDTH: f32 = 220.0;
    match f.kind {
        FieldKind::List(shape) if matches!(shape, Shape::Rows(_) | Shape::Grid | Shape::Pairs) => {
            let lines = f.value.lines().count().clamp(2, 8);
            let hint = list_hint(shape);
            let height = ui.spacing().interact_size.y * lines as f32;
            // A box of at most eight rows that scrolls: a long list (an imported series' bead
            // rules) would otherwise grow its grid row past the form and hide the fields round it.
            ScrollArea::vertical().id_salt(("database-field-scroll", f.name.as_str())).max_height(height).min_scrolled_height(height).show(
                ui,
                |ui| {
                    ui.add_sized(
                        [WIDTH, height],
                        TextEdit::multiline(&mut f.value).id_salt(("database-field", f.name.as_str())).desired_width(WIDTH).hint_text(hint.as_str()),
                    )
                    .on_hover_text(hint);
                },
            );
        }
        FieldKind::List(shape) => {
            let h = ui.spacing().interact_size.y;
            let hint = list_hint(shape);
            ui.add_sized([WIDTH, h], TextEdit::singleline(&mut f.value).id_salt(("database-field", f.name.as_str())).hint_text(hint.as_str()))
                .on_hover_text(hint);
        }
        FieldKind::Text | FieldKind::Number | FieldKind::Json => {
            // Sized, not just a desired width: a grid cell would squeeze it to the last frame's.
            let h = ui.spacing().interact_size.y;
            ui.add_sized([WIDTH, h], TextEdit::singleline(&mut f.value).id_salt(("database-field", f.name.as_str())));
        }
        FieldKind::Switch => {
            let mut on = f.value == "true";
            if ui.checkbox(&mut on, "").changed() {
                f.value = on.to_string();
            }
        }
        FieldKind::Choice(options) => {
            let shown = crate::forms::choice_label(&f.value, "");
            craft_ui::ComboBox::from_id_salt(("database-choice", f.name.as_str())).selected_text(shown).width(WIDTH).show_ui(ui, |ui| {
                for o in options {
                    if ui.selectable_label(f.value == *o, crate::forms::choice_label(o, "")).clicked() {
                        f.value = (*o).to_string();
                    }
                }
            });
        }
    }
}

#[cfg(test)]
#[path = "database_tests.rs"]
mod tests;
