//! The left panel: the open jobs and, under each, its items (one door or window style each, with
//! its quantity). Clicking switches job or selects an item, through the same commands as the CLI.

use egui::{RichText, ScrollArea};
use serde_json::json;

use crate::FrameApp;
use crate::i18n::{fmt, tr};
use crate::icons::Glyph;
use crate::ribbon::icon_button;

/// What a click in the tree asks for.
enum Action {
    Activate(u64),
    /// Select item `id` of job `uid`, switching to the job first when it is not in front.
    Select {
        uid: u64,
        id: u64,
        switch: bool,
    },
    Command(&'static str),
    Move {
        id: u64,
        to: usize,
    },
}

pub fn show(app: &mut FrameApp, ui: &mut egui::Ui) {
    let mut action = None;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Jobs")).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let selected = app.session.selection().position.is_some();
            for (id, glyph, tip, enabled) in [
                ("position.delete", Glyph::Delete, tr("Delete item"), selected),
                ("position.duplicate", Glyph::Copy, tr("Copy item"), selected),
                ("position.add", Glyph::NewWindow, tr("New door/window"), app.session.ds().is_ok()),
                ("file.new", Glyph::Page, tr("New estimate/job"), true),
            ] {
                if icon_button(ui, &app.tokens, glyph, tip, enabled) {
                    action = Some(Action::Command(id));
                }
            }
        });
    });
    ui.separator();
    ScrollArea::vertical().id_salt("tree").auto_shrink([false, false]).show(ui, |ui| {
        let active = app.session.ds().map(|d| d.uid).ok();
        for ds in &app.session.docs {
            let is_active = Some(ds.uid) == active;
            let job = &ds.doc.job;
            let title = format!("{}{}", ds.name(), if ds.dirty() { " *" } else { "" });
            let header = egui::CollapsingHeader::new(RichText::new(title).strong()).id_salt(("job", ds.uid)).default_open(true);
            let resp = header.show(ui, |ui| {
                if job.positions.is_empty() {
                    ui.label(RichText::new(tr("No items")).color(app.tokens.muted));
                }
                let n = job.positions.len();
                for (i, p) in job.positions.iter().enumerate() {
                    let selected = is_active && ds.selection.position == Some(p.id);
                    let text = format!(
                        "{}  ×{}  {} × {}",
                        if p.code.is_empty() { "—" } else { p.code.as_str() },
                        p.qty,
                        fmt::mm(p.style.width),
                        fmt::mm(p.style.height)
                    );
                    let r = ui.selectable_label(selected, text).on_hover_text(if p.description.is_empty() {
                        p.series.as_str()
                    } else {
                        p.description.as_str()
                    });
                    if r.clicked() {
                        action = Some(Action::Select { uid: ds.uid, id: p.id, switch: !is_active });
                    }
                    if is_active {
                        r.context_menu(|ui| {
                            if ui.add_enabled(i > 0, egui::Button::new(tr("Move up"))).clicked() {
                                action = Some(Action::Move { id: p.id, to: i.saturating_sub(1) });
                                ui.close();
                            }
                            if ui.add_enabled(i + 1 < n, egui::Button::new(tr("Move down"))).clicked() {
                                action = Some(Action::Move { id: p.id, to: i + 1 });
                                ui.close();
                            }
                        });
                    }
                }
            });
            if resp.header_response.clicked() && !is_active {
                action = Some(Action::Activate(ds.uid));
            }
        }
    });
    match action {
        Some(Action::Activate(uid)) => {
            let _ = app.run("file.activate", json!({"uid": uid}));
        }
        Some(Action::Select { uid, id, switch }) => {
            if !switch || app.run("file.activate", json!({"uid": uid})).is_ok() {
                let _ = app.run("position.select", json!({"id": id, "cell": ""}));
            }
        }
        Some(Action::Move { id, to }) => {
            let _ = app.run("position.move", json!({"id": id, "to": to}));
        }
        Some(Action::Command(id)) => {
            let _ = app.invoke(id);
        }
        None => {}
    }
}
