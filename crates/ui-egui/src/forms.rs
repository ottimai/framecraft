//! Parameter forms. A menu command that needs input opens a small window whose fields come from
//! the command's parameter doc ([`framecraft_engine::param_docs`]), filled in from the job and the
//! selection. OK runs the command through [`FrameApp::run`] with the required fields and the
//! optional ones the user changed; an error stays in the form so the input can be fixed.

use egui::{Align2, Grid, Key, RichText, TextEdit, Vec2};
use framecraft_doc::{Cell, CellPath, Hand, JobKind, Meeting, Opening, Position, ProfileBasis, SideProfiles};
use framecraft_engine::{ParamDoc, Session, find_command, needs_params, param_docs};
use framecraft_geom::Side;
use serde_json::{Map, Value};

use crate::i18n::{fmt, tr};
use crate::{Dialogs, FrameApp};

/// Commands that open their form although every parameter is optional: run with none, they
/// would change nothing.
pub const FORM_FIRST: &[&str] = &[
    "file.new",
    "job.set",
    "job.setCustomer",
    "job.setSite",
    "job.setPricing",
    "job.setCutting",
    "position.set",
    "position.setTimes",
    "position.setHardware",
    "style.resize",
    "style.split",
    "job.setExpenses",
    "ce.setup",
    "offer.setup",
    "app.options",
];

/// Parameter names whose value is a number.
pub const NUMBERS: &[&str] = &[
    "discount_pct",
    "width",
    "height",
    "qty",
    "parts",
    "size",
    "to",
    "scale",
    "kerf",
    "headTrim",
    "endTrim",
    "minOffcut",
    "cutting",
    "machining",
    "assembly",
    "installation",
    "handle",
    "waste",
    "general",
    "profit",
    "commission",
    "misc",
    "discount",
    "vat",
    "cuttingRate",
    "divider",
    "machiningRate",
    "assemblyRate",
    "installationRate",
    "next_dop",
];

/// Parameter names whose value is a yes or no.
pub const SWITCHES: &[&str] =
    &["discard", "dimensions", "cover", "letter", "about", "about_picture_first", "closing", "terms", "back_cover", "turned", "replace", "split"];

/// Parameters whose text runs over several lines: the customer offer's address and texts.
pub const LONG_TEXTS: &[&str] = &["address", "letter_text", "about_text", "closing_text", "terms_text"];

/// The customer offer's pictures, read from PNG or JPEG files.
const PICTURES: &[&str] = &["logo", "cover_photo", "about_picture"];

/// What a field asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Text,
    /// Text over several lines.
    LongText,
    Number,
    /// Yes or no; the field's value is `true` or `false`.
    Switch,
    /// One of these `(value, label)` pairs.
    Choice(Vec<(String, String)>),
    /// Some of these values; the field's value is a comma list of the ones ticked.
    Set(Vec<&'static str>),
    /// A file to write (`save`) or read, with the extensions its picker offers; with `folder`, a
    /// folder may be picked instead of a file.
    Path {
        save: bool,
        extensions: Vec<&'static str>,
        folder: bool,
    },
    /// Anything else: JSON when it parses, else the text itself.
    Json,
}

/// One input of a form.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: &'static str,
    pub optional: bool,
    /// The command doc's note on the parameter (units, choices, defaults).
    pub note: &'static str,
    pub kind: Kind,
    /// What the field shows: the text for most kinds, `true`/`false` for a switch, a comma list
    /// for a set.
    pub value: String,
    /// The value it opened with: an optional field still at it is left to the command.
    pub initial: String,
}

/// The form in front: a command waiting for its parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    pub id: &'static str,
    pub title: String,
    pub fields: Vec<Field>,
    /// Why the last OK did not go through.
    pub error: Option<String>,
    /// The item the command acts on (its `id`), fixed when the form opened.
    pub target: Option<u64>,
    /// The cell it acts on (its `cell`), fixed when the form opened.
    pub cell: Option<String>,
}

impl Form {
    /// The form for command `id`, filled in from the session; `None` when the command runs
    /// without one (it needs no parameters, or every one it takes comes from the selection).
    pub fn for_command(id: &str, session: &Session) -> Option<Form> {
        let spec = find_command(id)?;
        let docs = param_docs(spec.id)?;
        let dirty_close = spec.id == "file.close" && session.ds().is_ok_and(|d| d.dirty());
        if !(needs_params(spec.id) || FORM_FIRST.contains(&spec.id) || dirty_close) {
            return None;
        }
        let fields: Vec<Field> = docs.iter().filter(|d| !from_selection(spec.id, d.name)).map(|d| field(spec.id, d, session)).collect();
        if fields.is_empty() {
            return None;
        }
        let takes = |name: &str| docs.iter().any(|d| d.name == name && from_selection(spec.id, name));
        let selection = session.selection();
        Some(Form {
            id: spec.id,
            title: tr(spec.label).to_string(),
            fields,
            error: None,
            target: if takes("id") { selection.position } else { None },
            cell: (takes("cell") && selection.position.is_some()).then(|| selection.cell.to_string()),
        })
    }

    /// The field named `name`.
    pub fn field_mut(&mut self, name: &str) -> Option<&mut Field> {
        self.fields.iter_mut().find(|f| f.name == name)
    }

    /// The command's parameters: the target, the required fields and the optional fields that
    /// changed. An error names the field to fix.
    pub fn params(&self) -> Result<Value, String> {
        let mut m = Map::new();
        if let Some(id) = self.target {
            m.insert("id".into(), Value::from(id));
        }
        if let Some(cell) = &self.cell {
            m.insert("cell".into(), Value::from(cell.as_str()));
        }
        for f in &self.fields {
            if f.optional && f.value == f.initial {
                continue;
            }
            let text = f.value.trim();
            let missing = || format!("{}: {}", label(f.name), tr("this is required"));
            let value = match &f.kind {
                Kind::Number if text.is_empty() && f.optional => continue,
                Kind::Number if text.is_empty() => return Err(missing()),
                Kind::Number => number(text).ok_or_else(|| format!("{}: {}", label(f.name), tr("enter a number")))?,
                Kind::Path { .. } if text.is_empty() && !f.optional => return Err(missing()),
                Kind::Switch => Value::Bool(text == "true"),
                Kind::Set(_) => Value::Array(text.split(',').map(str::trim).filter(|s| !s.is_empty()).map(Value::from).collect()),
                Kind::Json => serde_json::from_str(text).unwrap_or_else(|_| Value::from(text)),
                Kind::Text | Kind::LongText | Kind::Choice(_) | Kind::Path { .. } => Value::from(text),
            };
            m.insert(f.name.into(), value);
        }
        Ok(Value::Object(m))
    }
}

/// Whether parameter `name` of command `cmd` comes from the selection rather than a field: the
/// item (`id`, except a catalog's id), the cell and the job (`uid`).
fn from_selection(cmd: &str, name: &str) -> bool {
    match name {
        "id" => !cmd.starts_with("catalog.") || cmd == "catalog.createPriceList",
        "cell" | "uid" => true,
        _ => false,
    }
}

/// A number field's text as JSON: whole numbers as integers. Either `,` or `.` may be the decimal
/// point ([`fmt::parse_num`]).
fn number(text: &str) -> Option<Value> {
    let n = fmt::parse_num(text)?;
    if n.fract() == 0.0 && n.abs() < 9.0e15 {
        // Whole and inside the exactly representable range, so the cast is exact.
        return Some(Value::from(n as i64));
    }
    serde_json::Number::from_f64(n).map(Value::Number)
}

/// A number as a field shows it, with the interface's decimal point: `1200`, `0.5`, `0,5`.
fn shown(v: f64) -> String {
    let s = format!("{v}");
    if framecraft_i18n::current() == framecraft_i18n::Lang::It { s.replace('.', ",") } else { s }
}

/// The selected item of the active job.
fn selected(s: &Session) -> Option<&Position> {
    let id = s.ds().ok()?.selection.position?;
    s.job().ok()?.positions.iter().find(|p| p.id == id)
}

fn field(cmd: &'static str, d: &ParamDoc, s: &Session) -> Field {
    let initial = initial(cmd, d.name, s).unwrap_or_default();
    let mut kind = kind(cmd, d, s);
    if let Kind::Choice(options) = &mut kind {
        // A choice whose doc gives `""` a meaning, or an optional one that starts empty, offers it.
        if d.note.contains("\"\"") || (d.optional && initial.is_empty()) {
            options.insert(0, (String::new(), empty_label(d.note)));
        }
        if !options.iter().any(|(v, _)| *v == initial) {
            options.push((initial.clone(), initial.clone()));
        }
    }
    let value = initial.clone();
    Field { name: d.name, optional: d.optional, note: d.note, kind, value, initial }
}

/// How the empty choice reads: what the doc says `""` means, or "(default)".
pub fn empty_label(note: &str) -> String {
    let meaning = note.split_once("\"\":").map(|(_, m)| m.split([';', ',']).next().unwrap_or_default().trim()).filter(|m| !m.is_empty());
    match meaning {
        Some(m) => format!("({})", tr(m)),
        None => tr("(default)").to_string(),
    }
}

fn kind(cmd: &str, d: &ParamDoc, s: &Session) -> Kind {
    let catalog = s.doc().ok().map(|d| d.catalog.clone());
    match d.name {
        "path" => Kind::Path {
            save: !matches!(cmd, "file.open" | "catalog.import" | "catalog.importDxf"),
            extensions: extensions(d.note),
            folder: cmd == "catalog.importDxf",
        },
        // A new catalog or series is named here: typed, not picked.
        "catalog" | "series" if cmd == "catalog.importDxf" => Kind::Text,
        "theme" if cmd == "offer.setup" => {
            Kind::Choice(framecraft_engine::cmd::offer::THEMES.iter().map(|(id, _)| (id.to_string(), theme_label(id).to_string())).collect())
        }
        n if cmd == "offer.setup" && PICTURES.contains(&n) => Kind::Path { save: false, extensions: vec!["png", "jpg", "jpeg"], folder: false },
        n if cmd == "offer.setup" && LONG_TEXTS.contains(&n) => Kind::LongText,
        "printouts" => Kind::Set(list_of(d.note)),
        "series" => {
            Kind::Choice(catalog.map(|c| c.series.iter().map(|x| (x.code.clone(), format!("{} — {}", x.code, x.name))).collect()).unwrap_or_default())
        }
        "colour" | "colourIn" => Kind::Choice(
            catalog.map(|c| c.colours.iter().map(|x| (x.code.clone(), format!("{} — {}", x.code, x.name))).collect()).unwrap_or_default(),
        ),
        "glass" => Kind::Choice(
            catalog.map(|c| c.glass.iter().map(|x| (x.code.clone(), format!("{} — {}", x.code, x.description))).collect()).unwrap_or_default(),
        ),
        "catalog" => Kind::Choice(catalogs(s)),
        "id" if cmd != "catalog.import" => Kind::Choice(catalogs(s)),
        "commands" | "record" | "fields" => Kind::Json,
        "hardware" => Kind::Choice(
            catalog.map(|c| c.hardware.iter().map(|x| (x.code.clone(), format!("{} — {}", x.code, x.description))).collect()).unwrap_or_default(),
        ),
        "code" if cmd == "job.applyEstimateConfig" => Kind::Choice(
            catalog
                .map(|c| c.estimate_configs.iter().map(|x| (x.code.clone(), format!("{} — {}", x.code, x.description))).collect())
                .unwrap_or_default(),
        ),
        "profile" if cmd == "style.defineProfiles" => Kind::Choice(series_profiles(s)),
        "family" if cmd == "style.glazingBead" => Kind::Choice(bead_families(s)),
        "side" if cmd == "style.defineProfiles" => {
            Kind::Choice(Side::ALL.iter().map(|&x| (x.name().to_string(), side_label(x).to_string())).collect())
        }
        n if NUMBERS.contains(&n) => Kind::Number,
        n if SWITCHES.contains(&n) => Kind::Switch,
        _ => match choices_of(d.note) {
            Some(c) => Kind::Choice(c.into_iter().map(|(v, desc)| (v.to_string(), choice_label(v, desc))).collect()),
            None => Kind::Text,
        },
    }
}

/// How one of the customer offer's colour themes reads.
pub fn theme_label(id: &str) -> &str {
    match id {
        "orange" => tr("Orange"),
        "light-blue" => tr("Light blue"),
        "grey" => tr("Grey"),
        "black" => tr("Black"),
        "green" => tr("Green"),
        "violet" => tr("Violet"),
        other => other,
    }
}

/// The profiles of the selected item's series, each by its code, description and role: any of
/// them can be cut for any piece.
fn series_profiles(s: &Session) -> Vec<(String, String)> {
    let Some(code) = selected(s).map(|p| p.series.clone()) else { return Vec::new() };
    let Ok(doc) = s.doc() else { return Vec::new() };
    let Some(series) = doc.catalog.series.iter().find(|x| x.code == code) else { return Vec::new() };
    series
        .profiles
        .iter()
        .map(|p| {
            let text = if p.description.trim().is_empty() {
                format!("{} ({})", p.code, p.role.label())
            } else {
                format!("{} — {} ({})", p.code, p.description, p.role.label())
            };
            (p.code.clone(), text)
        })
        .collect()
}

/// The bead families of the selected position's series, after the choice of none (the first
/// holding the glass).
fn bead_families(s: &Session) -> Vec<(String, String)> {
    let mut out = vec![(String::new(), format!("({})", tr("the first for the glass")))];
    let Some(code) = selected(s).map(|p| p.series.clone()) else { return out };
    let Ok(doc) = s.doc() else { return out };
    if let Some(series) = doc.catalog.series.iter().find(|x| x.code == code) {
        out.extend(series.bead_families().into_iter().map(|f| (f.to_string(), f.to_string())));
    }
    out
}

/// How a side of a frame or sash reads.
pub fn side_label(side: Side) -> &'static str {
    match side {
        Side::Top => tr("Top"),
        Side::Right => tr("Right"),
        Side::Bottom => tr("Bottom"),
        Side::Left => tr("Left"),
    }
}

/// The loaded catalogs as choices.
fn catalogs(s: &Session) -> Vec<(String, String)> {
    s.catalog_choices()
}

/// The extensions a path note names (`a .fpz archive or a .toml` → `fpz`, `toml`).
fn extensions(note: &'static str) -> Vec<&'static str> {
    let mut out = Vec::new();
    for word in note.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ')' | '(')) {
        if let Some(ext) = word.strip_prefix('.').filter(|e| !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric()))
            && !out.contains(&ext)
        {
            out.push(ext);
        }
    }
    out
}

/// The values of an `a list of a|b|c; …` note.
pub fn list_of(note: &'static str) -> Vec<&'static str> {
    let list = note.strip_prefix("a list of ").unwrap_or(note);
    let list = list.split(';').next().unwrap_or_default();
    list.split('|').map(str::trim).filter(|v| !v.is_empty()).collect()
}

/// The choices of a `a|b|c` note, each value with what follows its `:` (`vertical: side by side
/// | horizontal: stacked`); `None` when the note is not such a list.
pub fn choices_of(note: &'static str) -> Option<Vec<(&'static str, &'static str)>> {
    // A value is a lowercase word, digits allowed (`3d`), not a bare number.
    let is_value = |v: &str| v.chars().any(|c| c.is_ascii_lowercase()) && v.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    let choices: Vec<_> = note
        .split('|')
        .map(|part| match part.split_once(':') {
            Some((v, desc)) => (v.trim(), desc.trim()),
            None => (part.trim(), ""),
        })
        .collect();
    (choices.len() >= 2 && choices.iter().all(|(v, _)| is_value(v))).then_some(choices)
}

/// How choice `value` reads in a form or the properties panel.
pub fn choice_label(value: &str, desc: &str) -> String {
    let known = match value {
        "fixed" => tr("Fixed"),
        "casement_left" => tr("Casement, hinged left"),
        "casement_right" => tr("Casement, hinged right"),
        "casement_left_out" => tr("Outward casement, hinged left"),
        "casement_right_out" => tr("Outward casement, hinged right"),
        "tilt_turn_left" => tr("Tilt and turn, hinged left"),
        "tilt_turn_right" => tr("Tilt and turn, hinged right"),
        "hopper" => tr("Hopper (hinged at the bottom)"),
        "awning" => tr("Awning (hinged at the top)"),
        "door_left" => tr("Door, hinged left"),
        "door_right" => tr("Door, hinged right"),
        "door_left_out" => tr("Outward door, hinged left"),
        "door_right_out" => tr("Outward door, hinged right"),
        "rebated" => tr("Rebated stile, no mullion"),
        "cover" => tr("Cover strip, no mullion"),
        "vertical" => tr("Side by side (mullions)"),
        "horizontal" => tr("Stacked (transoms)"),
        "new" => tr("New"),
        "estimate" => tr("Estimate"),
        "order" => tr("Order"),
        "in_production" => tr("In production"),
        "produced" => tr("Produced"),
        "pieces" => tr("Cut pieces plus waste"),
        "bars" => tr("Whole bars"),
        "abort" => tr("Stop at the first error"),
        "continue" => tr("Carry on after an error"),
        _ if !desc.is_empty() => return tr(desc).to_string(),
        _ => {
            let words = value.replace('_', " ");
            return framecraft_i18n::lookup(framecraft_i18n::current(), &words).map_or(words, str::to_string);
        }
    };
    known.to_string()
}

/// A field's label.
pub fn label(name: &str) -> &str {
    match name {
        "width" => tr("Width"),
        "height" => tr("Height"),
        "qty" => tr("Quantity"),
        "series" => tr("Series"),
        "colour" => tr("Colour"),
        "colourIn" => tr("Inside colour"),
        "glass" => tr("Glass"),
        "view" => tr("What to draw"),
        "meeting" => tr("Meeting"),
        "main" => tr("Main leaf"),
        "description" => tr("Description"),
        "code" => tr("Code"),
        "notes" => tr("Notes"),
        "to" => tr("New place (from 0)"),
        "cutting" => tr("Cutting"),
        "machining" => tr("Machining"),
        "assembly" => tr("Assembly"),
        "installation" => tr("Installation"),
        "direction" => tr("Direction"),
        "piece" => tr("Piece"),
        "family" => tr("Bead family"),
        "side" => tr("Side"),
        "divider" => tr("Divider"),
        "profile" => tr("Profile"),
        "parts" => tr("Parts"),
        "opening" => tr("Opening"),
        "threshold" => tr("Threshold"),
        "size" => tr("Size"),
        "path" => tr("File"),
        "printouts" => tr("Printouts"),
        "scale" => tr("Scale"),
        "dimensions" => tr("Dimension lines"),
        "id" => tr("Catalog"),
        "discard" => tr("Discard unsaved changes"),
        "kind" => tr("Type"),
        "date" => tr("Date"),
        "delivery" => tr("Delivery"),
        "name" => tr("Name"),
        "address" => tr("Address"),
        "city" => tr("City"),
        "postcode" => tr("Postcode"),
        "country" => tr("Country"),
        "phone" => tr("Phone"),
        "email" => tr("Email"),
        "reference" => tr("Reference"),
        "waste" => tr("Waste"),
        "general" => tr("General expenses"),
        "profit" => tr("Profit"),
        "commission" => tr("Commission"),
        "misc" => tr("Misc. expenses"),
        "discount" => tr("Discount"),
        "vat" => tr("VAT"),
        "basis" => tr("Profile cost from"),
        "cuttingRate" => tr("Cutting rate"),
        "machiningRate" => tr("Machining rate"),
        "assemblyRate" => tr("Assembly rate"),
        "installationRate" => tr("Installation rate"),
        "kerf" => tr("Saw kerf"),
        "headTrim" => tr("Head trim"),
        "endTrim" => tr("End trim"),
        "minOffcut" => tr("Shortest offcut kept"),
        "status" => tr("Status"),
        "catalog" => tr("Catalog"),
        "label" => tr("Label"),
        "onError" => tr("On error"),
        "commands" => tr("Commands"),
        "lang" | "language" => tr("Language"),
        "table" => tr("Table"),
        "record" => tr("Record"),
        "fields" => tr("Fields to change"),
        "new_id" => tr("New catalog id"),
        "codes" => tr("Expenses"),
        "kit" => tr("Kit"),
        "hardware" => tr("Hardware set"),
        "handle" => tr("Handle height"),
        "group" => tr("Choice group"),
        "items" => tr("Accessories"),
        "with" => tr("Take instead"),
        "picked" => tr("Picked"),
        "manufacturer" => tr("Manufacturer"),
        "notified_body" => tr("Notified body"),
        "dop_prefix" => tr("DoP number prefix"),
        "next_dop" => tr("Next DoP number"),
        "theme" => tr("Theme"),
        "company" => tr("Company"),
        "web" => tr("Website"),
        "vat_no" => tr("VAT number"),
        "logo" => tr("Logo"),
        "cover" => tr("Cover"),
        "cover_title" => tr("Cover title"),
        "cover_photo" => tr("Cover photo"),
        "letter" => tr("Covering letter"),
        "letter_text" => tr("Letter text"),
        "about" => tr("About us page"),
        "about_text" => tr("About us text"),
        "about_picture" => tr("About us picture"),
        "about_picture_first" => tr("Picture above the text"),
        "closing" => tr("Text after the totals"),
        "closing_text" => tr("Closing text"),
        "terms" => tr("General terms of sale"),
        "terms_text" => tr("Terms text"),
        "back_cover" => tr("Back cover"),
        "widths" => tr("Widths"),
        "heights" => tr("Heights"),
        "customer" => tr("Customer"),
        "discount_pct" => tr("Customer discount %"),
        "series_name" => tr("Series name"),
        "role" => tr("Role"),
        "turned" => tr("Drawn with the face along x"),
        "replace" => tr("Replace profiles already there"),
        "split" => tr("One profile per section, labelled or not"),
        other => other,
    }
}

/// What field `name` of the customer offer's setup form opens with.
fn offer_initial(name: &str, o: &framecraft_engine::cmd::offer::OfferSetup) -> Option<String> {
    let on = |b: bool| Some(b.to_string());
    let text = match name {
        "cover" => return on(o.cover),
        "letter" => return on(o.letter),
        "about" => return on(o.about),
        "about_picture_first" => return on(o.about_picture_first),
        "closing" => return on(o.closing),
        "terms" => return on(o.terms),
        "back_cover" => return on(o.back_cover),
        "theme" => &o.theme,
        "company" => &o.company,
        "address" => &o.address,
        "phone" => &o.phone,
        "email" => &o.email,
        "web" => &o.web,
        "vat_no" => &o.vat_no,
        "logo" => &o.logo,
        "cover_title" => &o.cover_title,
        "cover_photo" => &o.cover_photo,
        "letter_text" => &o.letter_text,
        "about_text" => &o.about_text,
        "about_picture" => &o.about_picture,
        "closing_text" => &o.closing_text,
        "terms_text" => &o.terms_text,
        _ => return None,
    };
    Some(text.clone())
}

/// A short unit or format to show after a number or text field (`mm`, `%`, `YYYY-MM-DD`).
pub fn unit(note: &'static str) -> &'static str {
    let first = note.split([';', ',']).next().unwrap_or_default().trim();
    if first.len() <= 20 && !first.contains('"') { first } else { "" }
}

/// The sizes a new price list starts with: around the selected window's, every 200 mm.
fn price_list_sizes(name: &str, pos: Option<&Position>) -> Option<String> {
    let around = |v: f64| {
        let mid = (v / 200.0).round() * 200.0;
        format!("{}-{}/200", (mid - 400.0).max(200.0), mid + 400.0)
    };
    match name {
        "widths" => Some(pos.map_or_else(|| "800-1600/200".into(), |p| around(p.style.width))),
        "heights" => Some(pos.map_or_else(|| "1000-1800/200".into(), |p| around(p.style.height))),
        _ => None,
    }
}

/// What field `name` of command `cmd` opens with, from the job and the selection.
/// The starting value of a style command's field `name`, for the selected position `pos` and
/// light `cell`.
fn style_initial(cmd: &str, name: &str, pos: Option<&Position>, cell: &CellPath) -> Option<String> {
    match cmd {
        "style.resize" | "style.reset" => {
            let st = &pos?.style;
            Some(shown(match name {
                "width" => st.width,
                "height" => st.height,
                _ => return None,
            }))
        }
        "style.setOpening" if name == "opening" => pos?.style.light(cell).ok().map(|l| l.opening.name()).or_else(|| Some(Opening::Fixed.name())),
        "style.threshold" if name == "threshold" => Some(pos?.style.threshold_name().into()),
        "style.setGlass" if name == "glass" => Some(pos.and_then(|p| p.style.light(cell).ok()).map(|l| l.glass.clone()).unwrap_or_default()),
        "style.glazingBead" if name == "family" => {
            Some(pos.and_then(|p| p.style.light(cell).ok()).map(|l| l.bead_family.clone()).unwrap_or_default())
        }
        "style.setPartSize" if name == "size" => Some(shown(part_size(pos?, cell).unwrap_or(0.0))),
        "style.setMeeting" => {
            let meeting = meeting_of(pos?, cell);
            match name {
                "meeting" => Some(meeting.map_or("none", |m| m.kind.name()).into()),
                "main" => Some(meeting.map_or(Hand::Right, |m| m.main).name().into()),
                _ => None,
            }
        }
        "style.defineProfiles" => {
            let (piece, chosen) = piece_at(pos?, cell);
            match name {
                "piece" => Some(piece.into()),
                "profile" => Some(chosen),
                _ => None,
            }
        }
        "style.split" => match name {
            "direction" => Some("vertical".into()),
            "parts" => Some("2".into()),
            _ => None,
        },
        _ => None,
    }
}

fn initial(cmd: &str, name: &str, s: &Session) -> Option<String> {
    let job = s.job().ok();
    let pos = selected(s);
    let cell = s.ds().ok().map(|d| d.selection.cell.clone()).unwrap_or_else(CellPath::root);
    let contact = |c: &framecraft_doc::Contact| -> Option<String> {
        Some(
            match name {
                "name" => &c.name,
                "address" => &c.address,
                "city" => &c.city,
                "postcode" => &c.postcode,
                "country" => &c.country,
                "phone" => &c.phone,
                "email" => &c.email,
                "reference" => &c.reference,
                _ => return None,
            }
            .clone(),
        )
    };
    match cmd {
        "app.setLanguage" => Some(framecraft_i18n::current().code().into()),
        "app.options" => match name {
            "language" => Some(framecraft_i18n::current().code().into()),
            "theme" => Some(s.options.theme.clone().unwrap_or_else(|| "light".into())),
            "catalog" => s.options.catalog.clone().or_else(|| s.doc().ok().map(|d| d.catalog.id.clone())),
            _ => None,
        },
        "offer.setup" => offer_initial(name, &s.offer),
        "ce.setup" => Some(match name {
            "manufacturer" => s.ce.manufacturer.clone(),
            "address" => s.ce.address.clone(),
            "notified_body" => s.ce.notified_body.clone(),
            "dop_prefix" => s.ce.dop_prefix.clone(),
            "next_dop" => s.ce.next_dop.to_string(),
            _ => return None,
        }),
        "catalog.createPriceList" => price_list_sizes(name, pos),
        "job.setExpenses" if name == "codes" => job.map(|j| j.expenses.join(", ")),
        "position.add" => match name {
            "width" => Some("1200".into()),
            "height" => Some("1400".into()),
            _ => None,
        },
        "position.set" => {
            let p = pos?;
            Some(match name {
                "code" => p.code.clone(),
                "description" => p.description.clone(),
                "qty" => p.qty.to_string(),
                "series" => p.series.clone(),
                "colour" => p.colour.clone(),
                "colourIn" => p.colour_in.clone(),
                "glass" => p.glass.clone(),
                "notes" => p.notes.clone(),
                _ => return None,
            })
        }
        "position.setTimes" => {
            let t = pos?.times;
            Some(shown(match name {
                "cutting" => t.cutting,
                "machining" => t.machining,
                "assembly" => t.assembly,
                "installation" => t.installation,
                _ => return None,
            }))
        }
        "position.setHardware" => {
            let p = pos?;
            match name {
                "hardware" => Some(p.hardware.clone()),
                "handle" => Some(shown(p.handle)),
                _ => None,
            }
        }
        "position.move" if name == "to" => {
            let p = pos?;
            job?.positions.iter().position(|q| q.id == p.id).map(|i| i.to_string())
        }
        _ if cmd.starts_with("style.") => style_initial(cmd, name, pos, &cell),
        "job.set" => {
            let j = job?;
            Some(match name {
                "code" => j.code.clone(),
                "description" => j.description.clone(),
                "notes" => j.notes.clone(),
                "kind" => match j.kind {
                    JobKind::Estimate => "estimate".into(),
                    JobKind::Order => "order".into(),
                },
                "date" => j.date.map(|d| d.to_string()).unwrap_or_default(),
                "delivery" => j.delivery.map(|d| d.to_string()).unwrap_or_default(),
                _ => return None,
            })
        }
        "job.setCustomer" => contact(&job?.customer),
        "job.setSite" => contact(&job?.site),
        "job.setPricing" => {
            let p = &job?.pricing;
            if name == "basis" {
                return Some(
                    match p.profile_basis {
                        ProfileBasis::Pieces => "pieces",
                        ProfileBasis::Bars => "bars",
                    }
                    .into(),
                );
            }
            Some(shown(match name {
                "waste" => p.waste_pct,
                "general" => p.general_pct,
                "profit" => p.profit_pct,
                "commission" => p.commission_pct,
                "misc" => p.misc_pct,
                "discount" => p.discount_pct,
                "vat" => p.vat_pct,
                "cuttingRate" => p.rates.cutting,
                "machiningRate" => p.rates.machining,
                "assemblyRate" => p.rates.assembly,
                "installationRate" => p.rates.installation,
                _ => return None,
            }))
        }
        "job.setCutting" => {
            let c = &job?.cutting;
            Some(shown(match name {
                "kerf" => c.kerf,
                "headTrim" => c.head_trim,
                "endTrim" => c.end_trim,
                "minOffcut" => c.min_offcut,
                _ => return None,
            }))
        }
        "job.setStatus" if name == "status" => Some(job?.status.name().into()),
        "file.new" => match name {
            "code" => Some(s.next_job_code()),
            "catalog" => s.doc().ok().map(|d| d.catalog.id.clone()),
            _ => None,
        },
        "file.close" if name == "discard" => Some("false".into()),
        "catalog.importDxf" if matches!(name, "turned" | "replace" | "split") => Some("false".into()),
        "catalog.use" | "catalog.info" | "catalog.export" if name == "id" => s.doc().ok().map(|d| d.catalog.id.clone()),
        "export.png" => match name {
            "width" | "height" => Some("800".into()),
            "scale" => Some("1".into()),
            "dimensions" => Some("true".into()),
            _ => None,
        },
        "export.pdf" if name == "printouts" => {
            let note = param_docs(cmd)?.into_iter().find(|d| d.name == "printouts")?.note;
            Some(list_of(note).join(","))
        }
        _ => None,
    }
}

/// The set size of the part at `cell` in its split (`0` shares what the sized parts leave).
fn part_size(p: &Position, cell: &CellPath) -> Option<f64> {
    let (last, parent) = cell.0.split_last()?;
    match p.style.cell(&CellPath(parent.to_vec())).ok()? {
        Cell::Split(s) => s.parts.get(*last)?.size,
        Cell::Light(_) => None,
    }
}

/// The piece "Define profiles" starts on for the selection `cell` of `p` (a light's sash, a
/// split's dividers, else the frame) and the profile chosen for it, when every one of its sides
/// or dividers takes the same ("" for the default).
fn piece_at(p: &Position, cell: &CellPath) -> (&'static str, String) {
    let same = |codes: Vec<&str>| {
        let first = codes.first().copied().unwrap_or_default();
        if codes.iter().all(|&c| c == first) { first.to_string() } else { String::new() }
    };
    let sides = |sp: &SideProfiles| same(Side::ALL.iter().map(|&x| sp.get(x)).collect());
    match p.style.cell(cell) {
        Ok(Cell::Light(l)) if l.opening.has_sash() => ("sash", sides(&l.sash)),
        Ok(Cell::Split(sp)) if sp.meeting.is_none() => {
            let n = sp.parts.len().saturating_sub(1);
            ("divider", same((0..n).map(|i| sp.profiles.get(i).map_or("", String::as_str)).collect()))
        }
        _ => ("frame", sides(&p.style.frame)),
    }
}

/// The meeting of the split at `cell`, or of the split `cell` is a part of.
pub fn meeting_of(p: &Position, cell: &CellPath) -> Option<Meeting> {
    let own = |c: &CellPath| match p.style.cell(c).ok()? {
        Cell::Split(s) => s.meeting,
        Cell::Light(_) => None,
    };
    own(cell).or_else(|| own(&cell.parent()?.0))
}

/// The name a save dialog suggests: the job's code with the first extension.
fn suggested(form: &Form, s: &Session) -> String {
    let code = s.job().ok().map(|j| j.code.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| tr("job").into());
    let ext = form.fields.iter().find_map(|f| match &f.kind {
        Kind::Path { extensions, .. } => extensions.first().copied(),
        _ => None,
    });
    match ext {
        Some(e) => format!("{code}.{e}"),
        None => code,
    }
}

/// Run the form's command; it closes when the command goes through.
pub fn submit(app: &mut FrameApp) {
    let Some(mut form) = app.form.take() else { return };
    let result = form.params().and_then(|p| app.run(form.id, p));
    if let Err(e) = result {
        form.error = Some(e);
        app.form = Some(form);
    }
}

/// Draw the form in front, if any.
pub fn show(app: &mut FrameApp, ctx: &egui::Context) {
    let Some(mut form) = app.form.take() else { return };
    let name = suggested(&form, &app.session);
    let (error, muted) = (app.tokens.error, app.tokens.muted);
    let dialogs = &mut *app.dialogs;
    let mut open = true;
    let mut answer = None;
    // Enter in a multi-line field is a new line, not OK.
    let mut typing_lines = false;
    let title = form.title.clone();
    // A long form (the customer offer's) scrolls inside the window.
    let max_height = (ctx.content_rect().height() - 160.0).max(200.0);
    egui::Window::new(title.as_str())
        .id(egui::Id::unique(("form", form.id)))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .open(&mut open)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(max_height).show(ui, |ui| {
                Grid::new(("form-grid", form.id)).num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
                    for f in &mut form.fields {
                        let r = ui.label(label(f.name));
                        if !f.note.is_empty() {
                            r.on_hover_text(tr(f.note));
                        }
                        typing_lines |= field_ui(ui, f, dialogs, &title, &name);
                        let u = if matches!(f.kind, Kind::Number | Kind::Text) { unit(f.note) } else { "" };
                        ui.label(RichText::new(tr(u)).color(muted));
                        ui.end_row();
                    }
                });
            });
            if let Some(e) = &form.error {
                ui.colored_label(error, e.as_str());
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(tr("OK")).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr("Cancel")).clicked() {
                    answer = Some(false);
                }
            });
        });
    if ctx.input(|i| i.key_pressed(Key::Escape)) || !open {
        answer = Some(false);
    } else if answer.is_none() && !typing_lines && ctx.input(|i| i.key_pressed(Key::Enter)) {
        answer = Some(true);
    }
    match answer {
        Some(false) => {}
        Some(true) => {
            app.form = Some(form);
            submit(app);
        }
        None => app.form = Some(form),
    }
}

/// Field `f`'s input. True when it is a multi-line field being typed in.
fn field_ui(ui: &mut egui::Ui, f: &mut Field, dialogs: &mut dyn Dialogs, title: &str, name: &str) -> bool {
    const WIDTH: f32 = 240.0;
    match &f.kind {
        Kind::Text | Kind::Number | Kind::Json => {
            // Sized, not just a desired width: a grid cell would squeeze an empty field to a few
            // characters.
            ui.add_sized([WIDTH, ui.spacing().interact_size.y], TextEdit::singleline(&mut f.value).id_salt(("form-field", f.name)));
        }
        Kind::LongText => {
            let r = ui.add_sized([WIDTH, 4.0 * ui.spacing().interact_size.y], TextEdit::multiline(&mut f.value).id_salt(("form-field", f.name)));
            return r.has_focus();
        }
        Kind::Switch => {
            let mut on = f.value == "true";
            if ui.checkbox(&mut on, "").changed() {
                f.value = on.to_string();
            }
        }
        Kind::Choice(options) => {
            let text = options.iter().find(|(v, _)| *v == f.value).map_or_else(|| f.value.clone(), |(_, l)| l.clone());
            craft_ui::ComboBox::from_id_salt(("form-choice", f.name)).selected_text(text).width(WIDTH).show_ui(ui, |ui| {
                for (v, l) in options {
                    if ui.selectable_label(f.value == *v, l.as_str()).clicked() {
                        f.value = v.clone();
                    }
                }
            });
        }
        Kind::Set(options) => {
            ui.vertical(|ui| {
                let mut ticked: Vec<&str> = f.value.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
                let mut changed = false;
                for o in options {
                    let mut on = ticked.contains(o);
                    if ui.checkbox(&mut on, choice_label(o, "")).changed() {
                        changed = true;
                        if on {
                            ticked.push(*o);
                        } else {
                            ticked.retain(|t| t != o);
                        }
                    }
                }
                if changed {
                    // Keep the doc's order.
                    let value = options.iter().filter(|o| ticked.contains(*o)).copied().collect::<Vec<_>>().join(",");
                    f.value = value;
                }
            });
        }
        Kind::Path { save, extensions, folder } => {
            ui.horizontal(|ui| {
                // As wide as the other fields, the buttons beside it: a path is long. The whole of
                // it shows on hover.
                let edit = TextEdit::singleline(&mut f.value).id_salt(("form-field", f.name));
                let shown = ui.add_sized([WIDTH, ui.spacing().interact_size.y], edit);
                if !f.value.is_empty() {
                    shown.on_hover_text(f.value.clone());
                }
                if ui.button(tr("Browse…")).clicked() {
                    let picked = if *save { dialogs.save(title, extensions, name) } else { dialogs.open(title, extensions) };
                    if let Some(p) = picked {
                        f.value = p;
                    }
                }
                if *folder
                    && ui.button(tr("Folder…")).clicked()
                    && let Some(p) = dialogs.folder(title)
                {
                    f.value = p;
                }
            });
        }
    }
    false
}

#[cfg(test)]
#[path = "forms_tests.rs"]
mod tests;
