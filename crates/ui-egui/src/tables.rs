//! The tables under the drawing: the job's cutting list, glass list, accessories, bar plan and
//! costs. They read the calculation (the same one the printouts use), redone only when the job
//! changes.

use std::sync::Arc;

use egui::{Grid, RichText, ScrollArea};
use framecraft_calc::{JobCalc, calc_job};

use crate::i18n::{fmt, tr};
use crate::{BottomTab, FrameApp};

/// The calculation of the job in front, kept until it changes.
#[derive(Default)]
pub struct Cache {
    key: Option<(u64, u64)>,
    calc: Option<Result<Arc<JobCalc>, String>>,
}

/// The calculation of the active job (`None` without a job), recomputed when the job changed.
pub fn job_calc(app: &mut FrameApp) -> Option<Result<Arc<JobCalc>, String>> {
    let ds = app.session.ds().ok()?;
    let key = (ds.uid, ds.revision);
    if app.tables.key != Some(key) {
        let calc = calc_job(&ds.doc.job, &ds.doc.catalog).map(Arc::new).map_err(|e| e.to_string());
        app.tables = Cache { key: Some(key), calc: Some(calc) };
    }
    app.tables.calc.clone()
}

/// mm to one decimal, without a trailing `.0`.
fn mm(v: f64) -> String {
    fmt::mm(v)
}

fn money(v: f64, currency: &str) -> String {
    fmt::money(v, currency)
}

pub fn show(app: &mut FrameApp, ui: &mut egui::Ui) {
    // Wrapped: a row wider than the panel would widen the panel under its neighbours.
    ui.horizontal_wrapped(|ui| {
        for t in BottomTab::ALL {
            if ui.selectable_label(app.ui.bottom == t, t.label()).clicked() {
                app.ui.bottom = t;
            }
        }
    });
    ui.separator();
    let currency = app.session.doc().map(|d| d.catalog.currency.clone()).unwrap_or_default();
    let calc = match job_calc(app) {
        None => {
            ui.label(RichText::new(tr("No job is open.")).color(app.tokens.muted));
            return;
        }
        Some(Err(e)) => {
            ui.colored_label(app.tokens.error, e);
            return;
        }
        Some(Ok(c)) => c,
    };
    if calc.positions.is_empty() {
        ui.label(RichText::new(tr("Add an item to see its materials.")).color(app.tokens.muted));
        return;
    }
    if !calc.warnings.is_empty() {
        let shown: Vec<String> = calc.warnings.iter().map(|w| crate::errors::message(w)).collect();
        let first = shown.first().cloned().unwrap_or_default();
        let more = shown.len() - 1;
        let text = if more == 0 { first } else { format!("{first} (+{more})") };
        ui.colored_label(app.tokens.error, text).on_hover_text(shown.join("\n"));
    }
    let muted = app.tokens.muted;
    ScrollArea::both().id_salt("tables").auto_shrink([false, false]).show(ui, |ui| match app.ui.bottom {
        BottomTab::Cuts => cuts(ui, &calc, muted),
        BottomTab::Glass => glass(ui, &calc, &currency, muted),
        BottomTab::Accessories => accessories(ui, &calc, &currency, muted),
        BottomTab::Bars => bars(ui, &calc, muted),
        BottomTab::Costs => costs(ui, &calc, &currency),
    });
}

fn header(ui: &mut egui::Ui, cols: &[&str], muted: egui::Color32) {
    for c in cols {
        ui.label(RichText::new(*c).strong().color(muted));
    }
    ui.end_row();
}

fn cuts(ui: &mut egui::Ui, calc: &JobCalc, muted: egui::Color32) {
    Grid::new("cuts").striped(true).num_columns(6).spacing([16.0, 4.0]).show(ui, |ui| {
        header(ui, &[tr("Item"), tr("Profile"), tr("Role"), tr("Length (mm)"), tr("Angles (°)"), tr("Qty")], muted);
        for p in &calc.positions {
            for c in &p.bom.cuts {
                ui.label(&p.code);
                ui.label(&c.profile);
                ui.label(c.role.label());
                ui.label(mm(c.length));
                ui.label(format!("{} / {}", mm(c.angles[0]), mm(c.angles[1])));
                ui.label(c.qty.to_string());
                ui.end_row();
            }
        }
    });
}

fn glass(ui: &mut egui::Ui, calc: &JobCalc, currency: &str, muted: egui::Color32) {
    Grid::new("glass").striped(true).num_columns(7).spacing([16.0, 4.0]).show(ui, |ui| {
        header(ui, &[tr("Item"), tr("Glass"), tr("Width (mm)"), tr("Height (mm)"), tr("Qty"), tr("Charged (m²)"), tr("Price")], muted);
        for p in &calc.positions {
            for g in &p.bom.glass {
                ui.label(&p.code);
                ui.label(&g.code).on_hover_text(&g.description);
                ui.label(mm(g.width));
                ui.label(mm(g.height));
                ui.label(g.qty.to_string());
                ui.label(fmt::num(g.charged_m2, 3));
                ui.label(money(g.price, currency));
                ui.end_row();
            }
        }
    });
}

fn accessories(ui: &mut egui::Ui, calc: &JobCalc, currency: &str, muted: egui::Color32) {
    Grid::new("accessories").striped(true).num_columns(5).spacing([16.0, 4.0]).show(ui, |ui| {
        header(ui, &[tr("Item"), tr("Code"), tr("Description"), tr("Qty"), tr("Price")], muted);
        for p in &calc.positions {
            for a in &p.bom.accessories {
                ui.label(&p.code);
                ui.label(&a.code);
                ui.label(&a.description);
                ui.label(format!("{} {}", mm(a.qty), a.unit.label()));
                ui.label(money(a.price, currency));
                ui.end_row();
            }
        }
    });
}

fn bars(ui: &mut egui::Ui, calc: &JobCalc, muted: egui::Color32) {
    Grid::new("bars").striped(true).num_columns(7).spacing([16.0, 4.0]).show(ui, |ui| {
        header(ui, &[tr("Profile"), tr("Colour"), tr("Bars"), tr("Bar (mm)"), tr("Net (m)"), tr("Scrap (m)"), tr("Yield")], muted);
        for g in &calc.bars {
            ui.label(&g.profile).on_hover_text(&g.description);
            ui.label(if g.colour_in.is_empty() || g.colour_in == g.colour { g.colour.clone() } else { format!("{} / {}", g.colour, g.colour_in) });
            ui.label(g.plan.bars.len().to_string());
            ui.label(mm(g.plan.stock.bar_length));
            ui.label(fmt::num(g.net / 1000.0, 2));
            ui.label(fmt::num(g.scrap / 1000.0, 2));
            ui.label(fmt::pct(g.plan.efficiency() * 100.0, 1));
            ui.end_row();
        }
    });
}

fn costs(ui: &mut egui::Ui, calc: &JobCalc, currency: &str) {
    let c = &calc.costs;
    let k = calc.cascade.shown();
    ui.horizontal_top(|ui| {
        Grid::new("costs").num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
            for (label, v) in [
                (tr("Profiles"), c.profiles_raw),
                (tr("Surface treatment"), c.profiles_treated),
                (tr("Waste and scrap"), c.lost_scrap),
                (tr("Glass"), c.glass),
                (tr("Fittings"), c.fittings),
                (tr("Gaskets"), c.gaskets),
                (tr("Labour"), c.labour),
                (tr("Net cost"), c.pure()),
            ] {
                ui.label(label);
                ui.label(money(v, currency));
                ui.end_row();
            }
        });
        ui.separator();
        Grid::new("cascade").num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
            for (label, v) in [
                (tr("General expenses"), k.general),
                (tr("Profit"), k.profit),
                (tr("Commission"), k.commission),
                (tr("Total cost"), k.total_cost),
                (tr("Misc. expenses"), k.misc),
                (tr("Fixed expenses"), k.expenses),
                (tr("Discount"), k.discount),
                (tr("Net price"), k.net),
                (tr("VAT"), k.vat),
                (tr("Total"), k.total),
            ] {
                ui.label(label);
                ui.label(money(v, currency));
                ui.end_row();
            }
            ui.label(tr("Weight"));
            ui.label(format!("{} kg", fmt::num(calc.weight, 1)));
            ui.end_row();
        });
    });
}
