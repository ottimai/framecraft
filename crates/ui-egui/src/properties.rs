//! The right panel: the active job's details, then the selected item's (its hardware set
//! included), its kits' optional fittings and the selected light's. Its buttons open the same forms as the ribbon; a light's
//! opening and glass and an item's fittings change in place, through their commands.

use egui::{CollapsingHeader, Grid, RichText, ScrollArea};
use framecraft_calc::{ChoiceGroup, ChoiceItem, KitChoices, KitGroupChoice, OptionalGroup};
use framecraft_catalog::{HardwareSet, Pick};
use framecraft_doc::{Cell, CellPath, Dir, Hand, JobKind, Opening, Position, SideProfiles, Split};
use framecraft_geom::{MeetingKind, Side};
use serde_json::{Value, json};

use crate::FrameApp;
use crate::forms::{choice_label, side_label};
use crate::i18n::{fmt, tr};

/// What a click in the panel asks for.
enum Action {
    /// Open the command's form (or run it when it takes nothing).
    Invoke(&'static str),
    Run(&'static str, Value),
}

/// A label and a value on one grid row. A long value is cut short with the whole of it on hover:
/// laid out in full, it would widen the panel and squeeze the drawing.
fn row(ui: &mut egui::Ui, muted: egui::Color32, label: &str, value: impl Into<egui::WidgetText>) {
    ui.label(RichText::new(label).color(muted));
    ui.add(egui::Label::new(value).truncate());
    ui.end_row();
}

/// The split of two side-by-side lights at `cell`, or the one `cell` is a leaf of, with its path:
/// the leaves that can meet with no mullion.
pub(crate) fn meeting_at<'a>(p: &'a Position, cell: &CellPath) -> Option<(CellPath, &'a Split)> {
    let two_leaves = |at: CellPath| match p.style.cell(&at).ok()? {
        Cell::Split(s) if s.dir == Dir::Vertical && s.parts.len() == 2 && s.parts.iter().all(|p| matches!(p.cell, Cell::Light(_))) => Some((at, s)),
        _ => None,
    };
    two_leaves(cell.clone()).or_else(|| two_leaves(cell.parent()?.0))
}

/// How a meeting shows: how the leaves meet and, with no mullion, the leaf opening first.
pub(crate) fn meeting_text(kind: Option<MeetingKind>, main: Hand) -> (String, Option<String>) {
    let leaf = match main {
        Hand::Left => tr("Left leaf"),
        Hand::Right => tr("Right leaf"),
    };
    match kind {
        None => (tr("Mullion").to_string(), None),
        Some(k) => (choice_label(k.name(), ""), Some(leaf.to_string())),
    }
}

/// The meeting rows of `split`, two leaves at `at`: how they meet (a mullion, a rebated stile or
/// a cover) and, when they meet with no mullion, the leaf opening first. `None` when nothing was
/// picked.
fn meeting(ui: &mut egui::Ui, muted: egui::Color32, id: u64, at: &CellPath, split: &Split) -> Option<Action> {
    let current = split.meeting.map(|m| m.kind);
    let main = split.meeting.map_or(Hand::Right, |m| m.main);
    let (shown, leaf) = meeting_text(current, main);
    let run = |kind: Option<MeetingKind>, main: Hand| {
        Action::Run(
            "style.setMeeting",
            json!({"id": id, "cell": at.to_string(), "meeting": kind.map_or("none", MeetingKind::name), "main": main.name()}),
        )
    };
    let mut action = None;
    ui.label(RichText::new(tr("Meeting")).color(muted));
    craft_ui::ComboBox::from_id_salt("props-meeting").selected_text(shown).width(180.0).show_ui(ui, |ui| {
        for kind in [None, Some(MeetingKind::Rebated), Some(MeetingKind::Cover)] {
            if ui.selectable_label(current == kind, meeting_text(kind, main).0).clicked() && current != kind {
                action = Some(run(kind, main));
            }
        }
    });
    ui.end_row();
    if let (Some(kind), Some(leaf)) = (current, leaf) {
        ui.label(RichText::new(tr("Main leaf")).color(muted));
        craft_ui::ComboBox::from_id_salt("props-main-leaf").selected_text(leaf).width(180.0).show_ui(ui, |ui| {
            for h in [Hand::Left, Hand::Right] {
                if ui.selectable_label(main == h, meeting_text(Some(kind), h).1.unwrap_or_default()).clicked() && main != h {
                    action = Some(run(Some(kind), h));
                }
            }
        });
        ui.end_row();
    }
    action
}

/// How the profiles chosen for a ring's sides read: the series' default, one code for every
/// side, or each side's.
pub(crate) fn profiles_text(sp: &SideProfiles) -> String {
    let shown = |code: &str| if code.is_empty() { format!("({})", tr("the series' default")) } else { code.to_string() };
    let top = sp.get(Side::Top);
    if Side::ALL.iter().all(|&x| sp.get(x) == top) {
        return shown(top);
    }
    let mut parts: Vec<String> = Side::ALL.iter().filter(|&&x| !sp.get(x).is_empty()).map(|&x| format!("{} {}", side_label(x), sp.get(x))).collect();
    if Side::ALL.iter().any(|&x| sp.get(x).is_empty()) {
        parts.push(format!("{} {}", tr("other sides"), shown("")));
    }
    parts.join(" · ")
}

/// How the profiles chosen for a split's dividers read, as [`profiles_text`] does.
pub(crate) fn dividers_text(split: &Split) -> String {
    let shown = |code: &str| if code.is_empty() { format!("({})", tr("the series' default")) } else { code.to_string() };
    let codes: Vec<&str> = (0..split.parts.len().saturating_sub(1)).map(|i| split.profiles.get(i).map_or("", String::as_str)).collect();
    match codes.first() {
        Some(first) if codes.iter().any(|c| c != first) => codes.iter().map(|c| shown(c)).collect::<Vec<_>>().join(" · "),
        Some(first) => shown(first),
        None => shown(""),
    }
}

/// A `—` for an empty value.
fn or_dash(s: &str) -> &str {
    if s.trim().is_empty() { "—" } else { s }
}

/// What a choice group lets a window take, as the selection screens describe it.
fn pick_text(pick: Pick) -> &'static str {
    match pick {
        Pick::One => tr("Exactly one"),
        Pick::UpToOne => tr("One or none"),
        Pick::Any => tr("Any, or none"),
    }
}

/// An alternative by its code and description.
fn item_text(i: &ChoiceItem) -> String {
    if i.description.trim().is_empty() { i.accessory.clone() } else { format!("{} — {}", i.accessory, i.description) }
}

/// A group's heading: its name and what it is or allows, wrapped. Groups are laid out with the
/// heading above the choices, not beside them: the makers' names are long, and in a column of
/// their own they would widen the panel and squeeze the drawing.
fn heading(ui: &mut egui::Ui, muted: egui::Color32, name: &str, what: &str) {
    ui.add(egui::Label::new(RichText::new(format!("{name} · {what}")).color(muted)).wrap());
}

/// A list of `items` showing `shown`, cut short to the panel's width with the whole of it on
/// hover, and the item clicked, if any. With `none`, the list starts with it, and clicking it
/// gives `Some(None)`.
fn choice_list<'a>(
    ui: &mut egui::Ui,
    salt: impl egui::AsIdSalt,
    shown: &str,
    none: Option<(&str, bool)>,
    items: &'a [ChoiceItem],
) -> Option<Option<&'a ChoiceItem>> {
    let mut clicked = None;
    let combo = craft_ui::ComboBox::from_id_salt(salt).selected_text(shown).width(ui.available_width()).truncate().show_ui(ui, |ui| {
        if let Some((text, selected)) = none
            && ui.selectable_label(selected, text).clicked()
        {
            clicked = Some(None);
        }
        for i in items {
            if ui.selectable_label(i.taken, item_text(i)).clicked() {
                clicked = Some(Some(i));
            }
        }
    });
    combo.response.on_hover_text(shown);
    clicked
}

/// Ticks for `items`, scrolling past a few, and the item ticked or unticked, if any, with its
/// new state.
fn choice_ticks<'a>(ui: &mut egui::Ui, salt: impl egui::AsIdSalt, items: &'a [ChoiceItem]) -> Option<(&'a ChoiceItem, bool)> {
    let mut changed = None;
    ScrollArea::vertical().id_salt(salt).max_height(160.0).show(ui, |ui| {
        for i in items {
            let mut on = i.taken;
            if ui.checkbox(&mut on, item_text(i)).changed() {
                changed = Some((i, on));
            }
        }
    });
    changed
}

/// The item's hardware set on a grid row: a list of the catalog's sets, with "none", each by its
/// code and what it is for. The set's kits size themselves on each sash it fits.
fn hardware(ui: &mut egui::Ui, muted: egui::Color32, p: &Position, sets: &[HardwareSet]) -> Option<Action> {
    let mut action = None;
    let text = |h: &HardwareSet| if h.description.trim().is_empty() { h.code.clone() } else { format!("{} — {}", h.code, h.description) };
    let none = format!("({})", tr("none"));
    let shown =
        if p.hardware.is_empty() { none.clone() } else { sets.iter().find(|h| h.code == p.hardware).map_or_else(|| p.hardware.clone(), text) };
    ui.label(RichText::new(tr("Hardware set")).color(muted));
    let combo = craft_ui::ComboBox::from_id_salt("props-hardware").selected_text(shown.as_str()).width(180.0).truncate().show_ui(ui, |ui| {
        let run = |code: &str| Action::Run("position.setHardware", json!({"id": p.id, "hardware": code}));
        if ui.selectable_label(p.hardware.is_empty(), none.as_str()).clicked() && !p.hardware.is_empty() {
            action = Some(run(""));
        }
        for h in sets {
            let label = if h.maker.trim().is_empty() { text(h) } else { format!("{} · {}", text(h), h.maker) };
            if ui.selectable_label(p.hardware == h.code, label).clicked() && p.hardware != h.code {
                action = Some(run(&h.code));
            }
        }
    });
    combo.response.on_hover_text(shown);
    ui.end_row();
    action
}

/// The kit groups of the selected item's series rules: a list of the series' kit and its
/// alternatives, and a way back to the series' kit when the item took another.
fn kit_groups(ui: &mut egui::Ui, muted: egui::Color32, id: u64, groups: &[KitGroupChoice]) -> Option<Action> {
    let mut action = None;
    for g in groups {
        let run = |with: Option<&str>| Action::Run("position.swapKit", json!({"id": id, "kit": g.kit, "with": with}));
        heading(ui, muted, &g.group, tr("Kit group"));
        ui.indent(("props-kit-group", g.kit.as_str()), |ui| {
            let shown = g.items.iter().find(|i| i.taken).map_or_else(|| g.kit.clone(), item_text);
            if let Some(Some(i)) = choice_list(ui, ("props-kit-group", g.kit.as_str()), &shown, None, &g.items)
                && !i.taken
            {
                action = Some(run(Some(i.accessory.as_str())));
            }
            if g.picked && ui.small_button(tr("Series' kit")).on_hover_text(tr("Take the series' kit again")).clicked() {
                action = Some(run(None));
            }
        });
    }
    action
}

/// The optional kit groups of the selected item's series, each with what the item adds of it: a
/// list with "none" for a group that takes one or none, ticks for one that takes any.
fn optional_kits(ui: &mut egui::Ui, muted: egui::Color32, id: u64, groups: &[OptionalGroup]) -> Option<Action> {
    let mut action = None;
    ui.label(RichText::new(tr("Optional kits")).strong());
    for g in groups {
        let run = |kit: &str, picked: bool| Action::Run("position.pickOptionalKit", json!({"id": id, "kit": kit, "picked": picked}));
        heading(ui, muted, &g.group, pick_text(g.pick));
        ui.indent(("props-optional", g.group.as_str()), |ui| {
            if g.pick == Pick::Any {
                if let Some((i, on)) = choice_ticks(ui, ("props-optional-any", g.group.as_str()), &g.items) {
                    action = Some(run(&i.accessory, on));
                }
                return;
            }
            let none = format!("({})", tr("none"));
            let current = g.items.iter().find(|i| i.taken);
            let shown = current.map_or_else(|| none.clone(), item_text);
            match choice_list(ui, ("props-optional-one", g.group.as_str()), &shown, Some((&none, current.is_none())), &g.items) {
                Some(None) => action = current.map(|c| run(&c.accessory, false)),
                Some(Some(i)) if !i.taken => action = Some(run(&i.accessory, true)),
                _ => {}
            }
        });
    }
    action
}

/// The selected item's kits that have choice groups, each group with what the item takes of it:
/// a list for a group that takes one, ticks for one that takes any. A group the item picks itself
/// can go back to the kit's defaults.
fn fittings(ui: &mut egui::Ui, muted: egui::Color32, id: u64, kits: &[KitChoices]) -> Option<Action> {
    let mut action = None;
    for kit in kits {
        ui.add(egui::Label::new(RichText::new(format!("{} — {}", kit.kit, or_dash(&kit.description))).strong()).wrap());
        for g in &kit.groups {
            if let Some(a) = group(ui, muted, id, &kit.kit, g) {
                action = Some(a);
            }
        }
    }
    action
}

/// One choice group: its name and what it allows, then its alternatives and a way back to the
/// defaults.
fn group(ui: &mut egui::Ui, muted: egui::Color32, id: u64, kit: &str, g: &ChoiceGroup) -> Option<Action> {
    let mut action = None;
    let run = |items: Option<Vec<&str>>| Action::Run("position.pickKit", json!({"id": id, "kit": kit, "group": g.group, "items": items}));
    heading(ui, muted, &g.group, pick_text(g.pick));
    ui.indent(("props-pick", kit, g.group.as_str()), |ui| {
        match g.pick {
            Pick::One | Pick::UpToOne => {
                let none = format!("({})", tr("none"));
                let current = g.items.iter().find(|i| i.taken);
                let shown = current.map_or_else(|| none.clone(), item_text);
                let none = (g.pick == Pick::UpToOne).then_some((none.as_str(), current.is_none()));
                match choice_list(ui, ("props-pick", kit, g.group.as_str()), &shown, none, &g.items) {
                    Some(None) if current.is_some() => action = Some(run(Some(Vec::new()))),
                    Some(Some(i)) if !i.taken => action = Some(run(Some(vec![i.accessory.as_str()]))),
                    _ => {}
                }
            }
            Pick::Any => {
                if let Some((i, on)) = choice_ticks(ui, ("props-pick-any", kit, g.group.as_str()), &g.items) {
                    let keep = |x: &&ChoiceItem| if x.accessory == i.accessory { on } else { x.taken };
                    action = Some(run(Some(g.items.iter().filter(keep).map(|x| x.accessory.as_str()).collect())));
                }
            }
        }
        if g.picked && ui.small_button(tr("Defaults")).on_hover_text(tr("Take the kit's defaults again")).clicked() {
            action = Some(run(None));
        }
    });
    action
}

pub fn show(app: &mut FrameApp, ui: &mut egui::Ui) {
    // The selected item's price, from the calculation the tables share.
    let selected = app.session.selection().position;
    let (unit_price, kits, groups, optional) = match crate::tables::job_calc(app) {
        Some(Ok(calc)) => {
            selected.and_then(|id| calc.positions.iter().find(|p| p.id == id)).map_or((None, Vec::new(), Vec::new(), Vec::new()), |p| {
                (Some(p.unit_price), p.bom.choices.clone(), p.bom.kit_groups.clone(), p.bom.optional_kits.clone())
            })
        }
        _ => (None, Vec::new(), Vec::new(), Vec::new()),
    };
    let muted = app.tokens.muted;
    let mut action = None;
    ScrollArea::vertical().id_salt("properties").auto_shrink([false, false]).show(ui, |ui| {
        let Ok(ds) = app.session.ds() else {
            ui.label(RichText::new(tr("No job is open.")).color(muted));
            return;
        };
        let job = &ds.doc.job;
        let catalog = &ds.doc.catalog;
        let currency = catalog.currency.as_str();
        CollapsingHeader::new(RichText::new(tr("Job")).strong()).id_salt("props-job").default_open(true).show(ui, |ui| {
            Grid::new("props-job-grid").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                row(ui, muted, tr("Code"), or_dash(&job.code));
                row(ui, muted, tr("Description"), or_dash(&job.description));
                let kind = match job.kind {
                    JobKind::Estimate => tr("Estimate"),
                    JobKind::Order => tr("Order"),
                };
                row(ui, muted, tr("Type"), kind);
                row(ui, muted, tr("Status"), choice_label(job.status.name(), ""));
                row(ui, muted, tr("Customer"), or_dash(&job.customer.name));
                row(ui, muted, tr("Date"), job.date.map_or_else(|| "—".to_string(), fmt::date));
                row(ui, muted, tr("Delivery"), job.delivery.map_or_else(|| "—".to_string(), fmt::date));
                row(ui, muted, tr("Catalog"), catalog.name.as_str());
                row(ui, muted, tr("Items"), job.positions.len().to_string());
            });
            ui.horizontal_wrapped(|ui| {
                for (id, text) in [
                    ("job.set", tr("General data…")),
                    ("job.setCustomer", tr("Customer…")),
                    ("job.setPricing", tr("Pricing…")),
                    ("job.setStatus", tr("Status…")),
                ] {
                    if ui.small_button(text).clicked() {
                        action = Some(Action::Invoke(id));
                    }
                }
            });
        });
        let Some(p) = ds.selection.position.and_then(|id| job.positions.iter().find(|p| p.id == id)) else {
            ui.add_space(8.0);
            ui.label(RichText::new(tr("Select an item to see its details.")).color(muted));
            return;
        };
        CollapsingHeader::new(RichText::new(tr("Item")).strong()).id_salt("props-item").default_open(true).show(ui, |ui| {
            Grid::new("props-item-grid").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                row(ui, muted, tr("Code"), or_dash(&p.code));
                row(ui, muted, tr("Description"), or_dash(&p.description));
                row(ui, muted, tr("Quantity"), p.qty.to_string());
                let series =
                    catalog.series.iter().find(|s| s.code == p.series).map_or_else(|| p.series.clone(), |s| format!("{} — {}", s.code, s.name));
                row(ui, muted, tr("Series"), series);
                row(ui, muted, tr("Frame profiles"), profiles_text(&p.style.frame));
                let colour =
                    |code: &str| catalog.colours.iter().find(|c| c.code == code).map_or_else(|| or_dash(code).to_string(), |c| c.name.clone());
                row(ui, muted, tr("Colour"), colour(&p.colour));
                if !p.colour_in.is_empty() && p.colour_in != p.colour {
                    row(ui, muted, tr("Inside colour"), colour(&p.colour_in));
                }
                row(ui, muted, tr("Glass"), or_dash(&p.glass));
                if !catalog.hardware.is_empty() || !p.hardware.is_empty() {
                    if let Some(a) = hardware(ui, muted, p, &catalog.hardware) {
                        action = Some(a);
                    }
                    let handle = if p.handle > 0.0 { format!("{} mm", fmt::mm(p.handle)) } else { format!("({})", tr("each kit's own")) };
                    row(ui, muted, tr("Handle height"), handle);
                }
                row(ui, muted, tr("Size"), format!("{} × {} mm", fmt::mm(p.style.width), fmt::mm(p.style.height)));
                if let Some(price) = unit_price {
                    row(ui, muted, tr("Unit price"), fmt::money(price, currency));
                    row(ui, muted, tr("Total"), fmt::money(price * f64::from(p.qty), currency));
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (id, text) in [("position.set", tr("Item data…")), ("style.resize", tr("Size…")), ("position.setTimes", tr("Times…"))] {
                    if ui.small_button(text).clicked() {
                        action = Some(Action::Invoke(id));
                    }
                }
                if !catalog.hardware.is_empty() && ui.small_button(tr("Hardware set…")).clicked() {
                    action = Some(Action::Invoke("position.setHardware"));
                }
            });
        });
        if !kits.is_empty() || !groups.is_empty() || !optional.is_empty() {
            CollapsingHeader::new(RichText::new(tr("Optional fittings")).strong()).id_salt("props-fittings").default_open(true).show(ui, |ui| {
                if let Some(a) = kit_groups(ui, muted, p.id, &groups) {
                    action = Some(a);
                }
                if !optional.is_empty()
                    && let Some(a) = optional_kits(ui, muted, p.id, &optional)
                {
                    action = Some(a);
                }
                if let Some(a) = fittings(ui, muted, p.id, &kits) {
                    action = Some(a);
                }
            });
        }
        let cell = &ds.selection.cell;
        let place = if cell.0.is_empty() { tr("Whole style").to_string() } else { cell.to_string() };
        CollapsingHeader::new(RichText::new(tr("Selection")).strong()).id_salt("props-cell").default_open(true).show(ui, |ui| {
            match p.style.cell(cell) {
                Ok(Cell::Light(light)) => {
                    Grid::new("props-cell-grid").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                        row(ui, muted, tr("Light"), place.as_str());
                        ui.label(RichText::new(tr("Opening")).color(muted));
                        let current = light.opening.name();
                        craft_ui::ComboBox::from_id_salt("props-opening").selected_text(choice_label(&current, "")).width(180.0).show_ui(ui, |ui| {
                            for name in Opening::NAMES {
                                if ui.selectable_label(current == name, choice_label(name, "")).clicked() && current != name {
                                    action = Some(Action::Run("style.setOpening", json!({"id": p.id, "cell": cell.to_string(), "opening": name})));
                                }
                            }
                        });
                        ui.end_row();
                        ui.label(RichText::new(tr("Glass")).color(muted));
                        let shown = if light.glass.is_empty() { format!("({})", tr("the item's glass")) } else { light.glass.clone() };
                        craft_ui::ComboBox::from_id_salt("props-glass").selected_text(shown).width(180.0).show_ui(ui, |ui| {
                            let mut choices = vec![(String::new(), format!("({})", tr("the item's glass")))];
                            choices.extend(catalog.glass.iter().map(|g| (g.code.clone(), format!("{} — {}", g.code, g.description))));
                            for (code, text) in choices {
                                if ui.selectable_label(light.glass == code, text).clicked() && light.glass != code {
                                    action = Some(Action::Run("style.setGlass", json!({"id": p.id, "cell": cell.to_string(), "glass": code})));
                                }
                            }
                        });
                        ui.end_row();
                        // The bead family (the incumbent's glazing-bead and glass combination),
                        // when the series' glazing table names more than one.
                        let families = catalog.series(&p.series).map(|s| s.bead_families()).unwrap_or_default();
                        if families.len() > 1 || !light.bead_family.is_empty() {
                            ui.label(RichText::new(tr("Glazing bead")).color(muted));
                            let first = format!("({})", tr("the first for the glass"));
                            let shown = if light.bead_family.is_empty() { first.clone() } else { light.bead_family.clone() };
                            craft_ui::ComboBox::from_id_salt("props-bead-family").selected_text(shown).width(180.0).show_ui(ui, |ui| {
                                let choices =
                                    std::iter::once((String::new(), first)).chain(families.iter().map(|f| ((*f).to_string(), (*f).to_string())));
                                for (family, text) in choices {
                                    if ui.selectable_label(light.bead_family == family, text).clicked() && light.bead_family != family {
                                        action =
                                            Some(Action::Run("style.glazingBead", json!({"id": p.id, "cell": cell.to_string(), "family": family})));
                                    }
                                }
                            });
                            ui.end_row();
                        }
                        if light.opening.has_sash() {
                            row(ui, muted, tr("Sash profiles"), profiles_text(&light.sash));
                        }
                        if !light.beads.is_empty() {
                            row(ui, muted, tr("Glazing beads"), profiles_text(&light.beads));
                        }
                        if let Some((at, split)) = meeting_at(p, cell)
                            && let Some(a) = meeting(ui, muted, p.id, &at, split)
                        {
                            action = Some(a);
                        }
                    });
                    if ui.small_button(tr("Define profiles…")).clicked() {
                        action = Some(Action::Invoke("style.defineProfiles"));
                    }
                }
                Ok(Cell::Split(split)) => {
                    Grid::new("props-cell-grid").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                        row(ui, muted, tr("Split"), place.as_str());
                        row(ui, muted, tr("Parts"), split.parts.len().to_string());
                        row(ui, muted, tr("Direction"), choice_label(split.dir.name(), ""));
                        if split.meeting.is_none() {
                            let what = if split.dir == Dir::Vertical { tr("Mullion profiles") } else { tr("Transom profiles") };
                            row(ui, muted, what, dividers_text(split));
                        }
                        if let Some((at, split)) = meeting_at(p, cell)
                            && let Some(a) = meeting(ui, muted, p.id, &at, split)
                        {
                            action = Some(a);
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button(tr("Merge")).clicked() {
                            action = Some(Action::Run("style.merge", json!({"id": p.id, "cell": cell.to_string()})));
                        }
                        if ui.small_button(tr("Define profiles…")).clicked() {
                            action = Some(Action::Invoke("style.defineProfiles"));
                        }
                    });
                }
                Err(e) => {
                    ui.colored_label(app.tokens.error, e.to_string());
                }
            }
        });
    });
    match action {
        Some(Action::Invoke(id)) => {
            let _ = app.invoke(id);
        }
        Some(Action::Run(id, params)) => {
            let _ = app.run(id, params);
        }
        None => {}
    }
}
