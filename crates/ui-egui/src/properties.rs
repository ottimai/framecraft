//! The right panel: the active job's details, then the selected item's and the selected light's.
//! Its buttons open the same forms as the ribbon; a light's opening and glass change in place,
//! through their commands.

use egui::{CollapsingHeader, Grid, RichText, ScrollArea};
use framecraft_doc::{Cell, JobKind, Opening};
use serde_json::{Value, json};

use crate::FrameApp;
use crate::forms::choice_label;
use crate::i18n::tr;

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

/// A `—` for an empty value.
fn or_dash(s: &str) -> &str {
    if s.trim().is_empty() { "—" } else { s }
}

pub fn show(app: &mut FrameApp, ui: &mut egui::Ui) {
    // The selected item's price, from the calculation the tables share.
    let selected = app.session.selection().position;
    let unit_price = match crate::tables::job_calc(app) {
        Some(Ok(calc)) => selected.and_then(|id| calc.positions.iter().find(|p| p.id == id)).map(|p| p.unit_price),
        _ => None,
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
                row(ui, muted, tr("Date"), job.date.map_or_else(|| "—".to_string(), |d| d.to_string()));
                row(ui, muted, tr("Delivery"), job.delivery.map_or_else(|| "—".to_string(), |d| d.to_string()));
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
                let colour =
                    |code: &str| catalog.colours.iter().find(|c| c.code == code).map_or_else(|| or_dash(code).to_string(), |c| c.name.clone());
                row(ui, muted, tr("Colour"), colour(&p.colour));
                if !p.colour_in.is_empty() && p.colour_in != p.colour {
                    row(ui, muted, tr("Inside colour"), colour(&p.colour_in));
                }
                row(ui, muted, tr("Glass"), or_dash(&p.glass));
                row(
                    ui,
                    muted,
                    tr("Size"),
                    format!("{} × {} mm", framecraft_render::mm_label(p.style.width), framecraft_render::mm_label(p.style.height)),
                );
                if let Some(price) = unit_price {
                    row(ui, muted, tr("Unit price"), format!("{price:.2} {currency}"));
                    row(ui, muted, tr("Total"), format!("{:.2} {currency}", price * f64::from(p.qty)));
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (id, text) in [("position.set", tr("Item data…")), ("style.resize", tr("Size…")), ("position.setTimes", tr("Times…"))] {
                    if ui.small_button(text).clicked() {
                        action = Some(Action::Invoke(id));
                    }
                }
            });
        });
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
                    });
                }
                Ok(Cell::Split(split)) => {
                    Grid::new("props-cell-grid").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                        row(ui, muted, tr("Split"), place.as_str());
                        row(ui, muted, tr("Parts"), split.parts.len().to_string());
                        row(ui, muted, tr("Direction"), choice_label(split.dir.name(), ""));
                    });
                    if ui.small_button(tr("Merge")).clicked() {
                        action = Some(Action::Run("style.merge", json!({"id": p.id, "cell": cell.to_string()})));
                    }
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
