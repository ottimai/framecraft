//! The ribbon: the application menu, quick-access buttons and one tab per top-level menu of the
//! menu mirror (`framecraft_engine::catalog::MENU`), each tab's panels holding its commands as icon
//! buttons. Items whose command is not written yet show disabled.

use std::sync::OnceLock;

use egui::{Align, FontId, Layout, RichText, Sense, Stroke, vec2};
use framecraft_engine::catalog::{MENU, MenuItem, SEP};

use crate::i18n::tr;
use crate::icons::{self, Glyph};
use crate::{FrameApp, shortcuts, theme};

/// The menu-mirror name of the application menu (the menu behind the application button).
pub const APP_MENU: &str = "Application";

/// One thing in a panel or a menu.
#[derive(Debug)]
pub enum Entry {
    Item(&'static MenuItem),
    Sep,
    /// A dropdown (in a panel) or a submenu (in the application menu).
    Group {
        name: &'static str,
        entries: Vec<Entry>,
    },
}

#[derive(Debug)]
pub struct Panel {
    pub name: &'static str,
    pub entries: Vec<Entry>,
}

#[derive(Debug)]
pub struct Tab {
    pub name: &'static str,
    pub panels: Vec<Panel>,
}

/// The application menu and the tabs, in menu-mirror order.
#[derive(Debug, Default)]
pub struct Ribbon {
    pub app: Vec<Entry>,
    pub tabs: Vec<Tab>,
}

impl Ribbon {
    pub fn tab(&self, name: &str) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.name == name)
    }

    /// Every item, in order (a command may sit in several places).
    pub fn items(&self) -> Vec<&'static MenuItem> {
        fn walk(entries: &[Entry], out: &mut Vec<&'static MenuItem>) {
            for e in entries {
                match e {
                    Entry::Item(m) => out.push(m),
                    Entry::Sep => {}
                    Entry::Group { entries, .. } => walk(entries, out),
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.app, &mut out);
        for t in &self.tabs {
            for p in &t.panels {
                walk(&p.entries, &mut out);
            }
        }
        out
    }
}

fn entry(m: &'static MenuItem) -> Entry {
    if m.label == SEP { Entry::Sep } else { Entry::Item(m) }
}

/// Add `e` to the group called `name` in `entries`, starting the group when there is none.
fn push_into(entries: &mut Vec<Entry>, name: &'static str, e: Entry) {
    for x in entries.iter_mut() {
        if let Entry::Group { name: n, entries: inner } = x
            && *n == name
        {
            inner.push(e);
            return;
        }
    }
    entries.push(Entry::Group { name, entries: vec![e] });
}

/// Lay the menu mirror out as a ribbon. Menu paths: `Tab`, `Tab/Panel` or `Tab/Panel/Dropdown`;
/// the application menu's `Application/Submenu`.
pub fn build(menu: &'static [MenuItem]) -> Ribbon {
    let mut r = Ribbon::default();
    for m in menu {
        let mut parts = m.menu.split('/');
        let top = parts.next().unwrap_or_default();
        let second = parts.next();
        let third = parts.next();
        if top == APP_MENU {
            match second {
                Some(sub) => push_into(&mut r.app, sub, entry(m)),
                None => r.app.push(entry(m)),
            }
            continue;
        }
        let ti = match r.tabs.iter().position(|t| t.name == top) {
            Some(i) => i,
            None => {
                r.tabs.push(Tab { name: top, panels: Vec::new() });
                r.tabs.len() - 1
            }
        };
        let Some(tab) = r.tabs.get_mut(ti) else { continue };
        let pname = second.unwrap_or(top);
        let pi = match tab.panels.iter().position(|p| p.name == pname) {
            Some(i) => i,
            None => {
                tab.panels.push(Panel { name: pname, entries: Vec::new() });
                tab.panels.len() - 1
            }
        };
        let Some(panel) = tab.panels.get_mut(pi) else { continue };
        match third {
            Some(dropdown) => push_into(&mut panel.entries, dropdown, entry(m)),
            None => panel.entries.push(entry(m)),
        }
    }
    r
}

/// The ribbon for FrameCraft's menu mirror.
pub fn ribbon() -> &'static Ribbon {
    static RIBBON: OnceLock<Ribbon> = OnceLock::new();
    RIBBON.get_or_init(|| build(MENU))
}

/// The tooltip for an item: its label, its shortcut and, when it does nothing yet, why.
fn tooltip(ctx: &egui::Context, m: &MenuItem) -> String {
    let mut s = tr(m.shown()).to_string();
    if let Some(k) = shortcuts::text(ctx, m.id) {
        s.push_str(&format!("  ({k})"));
    }
    if !FrameApp::implemented(m.id) {
        s.push_str(&format!("\n{}", tr("Not implemented yet.")));
    }
    s
}

pub fn show(app: &mut FrameApp, ui: &mut egui::Ui) {
    let r = ribbon();
    egui::Panel::top("ribbon").show(ui, |ui| {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.menu_button(RichText::new(tr("File")).strong(), |ui| menu_entries(app, ui, &r.app));
            ui.separator();
            quick_access(app, ui);
            ui.separator();
            for tab in &r.tabs {
                let active = app.ui.tab == tab.name;
                let text = RichText::new(tr(tab.name));
                let text = if active { text.color(app.tokens.accent).strong() } else { text };
                if ui.selectable_label(active, text).clicked() {
                    app.ui.tab = tab.name;
                }
            }
            // One small menu at the right, so the tabs keep their room in a narrow window; with
            // no room left it follows the tabs instead of covering them.
            let view = |app: &mut FrameApp, ui: &mut egui::Ui| ui.menu_button(tr("View"), |ui| view_toggles(app, ui));
            if ui.available_width() >= VIEW_MENU_ROOM {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| view(app, ui));
            } else {
                view(app, ui);
            }
        });
        ui.add_space(2.0);
        let Some(tab) = r.tab(app.ui.tab).or_else(|| r.tabs.first()) else { return };
        egui::ScrollArea::horizontal().id_salt("ribbon-panels").auto_shrink([false, true]).show(ui, |ui| {
            // The panels scroll sideways, so text never wraps to fit what's left of the row: a
            // dropdown at the right edge broke its name one letter per line.
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.horizontal(|ui| {
                for panel in &tab.panels {
                    panel_ui(app, ui, panel);
                    ui.separator();
                }
            });
        });
        ui.add_space(2.0);
    });
}

fn quick_access(app: &mut FrameApp, ui: &mut egui::Ui) {
    let (undo, redo) = app.session.ds().map(|d| (!d.history.undo.is_empty(), !d.history.redo.is_empty())).unwrap_or((false, false));
    let has_job = app.session.ds().is_ok();
    for (id, glyph, tip, enabled) in [
        ("file.save", Glyph::Floppy, tr("Save"), has_job),
        ("edit.undo", Glyph::Undo, tr("Undo"), undo),
        ("edit.redo", Glyph::Redo, tr("Redo"), redo),
    ] {
        let tip = match shortcuts::text(ui.ctx(), id) {
            Some(k) => format!("{tip}  ({k})"),
            None => tip.to_string(),
        };
        if icon_button(ui, &app.tokens, glyph, &tip, enabled) {
            let _ = app.invoke(id);
        }
    }
}

/// The width the View menu needs at the right of the tab row.
const VIEW_MENU_ROOM: f32 = 64.0;

/// The View menu: which panels show, and the theme.
fn view_toggles(app: &mut FrameApp, ui: &mut egui::Ui) {
    ui.checkbox(&mut app.ui.show_tree, tr("Tree"));
    ui.checkbox(&mut app.ui.show_properties, tr("Properties"));
    ui.checkbox(&mut app.ui.show_tables, tr("Tables"));
    ui.checkbox(&mut app.ui.show_assistant, tr("Assistant"));
    // The 3D view, here too: the Design tab's last panel is off the edge of a narrow window.
    let mut three_d = app.session.view3d.show;
    if ui.checkbox(&mut three_d, tr("3D view")).changed() {
        let _ = app.run("view.3d", serde_json::json!({"show": three_d}));
    }
    ui.separator();
    let theme = if app.tokens.dark { tr("Light theme") } else { tr("Dark theme") };
    if ui.button(theme).clicked() {
        app.tokens = if app.tokens.dark { theme::Tokens::light() } else { theme::Tokens::dark() };
    }
    ui.menu_button(tr("Language"), |ui| {
        for lang in framecraft_i18n::Lang::ALL {
            // Each language by its own name, so a reader of the other one can find theirs.
            if ui.radio(framecraft_i18n::current() == lang, lang.name()).clicked() {
                let _ = app.run("app.setLanguage", serde_json::json!({"lang": lang.code()}));
                ui.close();
            }
        }
    });
}

/// A small icon-only button; `true` when clicked.
pub fn icon_button(ui: &mut egui::Ui, tokens: &theme::Tokens, glyph: Glyph, tip: &str, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    icons::draw(ui.painter(), rect.shrink(3.0), glyph, if enabled { tokens.text } else { tokens.muted });
    enabled && resp.on_hover_text(tip).clicked()
}

fn panel_ui(app: &mut FrameApp, ui: &mut egui::Ui, panel: &Panel) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            let mut last_sep = true;
            for e in &panel.entries {
                match e {
                    Entry::Item(m) => {
                        last_sep = false;
                        if big_button(ui, &app.tokens, m) {
                            let _ = app.invoke(m.id);
                        }
                    }
                    Entry::Sep => {
                        if !last_sep {
                            ui.separator();
                        }
                        last_sep = true;
                    }
                    Entry::Group { name, entries } => {
                        last_sep = false;
                        ui.vertical(|ui| {
                            ui.add_space(18.0);
                            dropdown(app, ui, name, entries);
                        });
                    }
                }
            }
        });
        ui.label(RichText::new(tr(panel.name)).small().color(app.tokens.muted));
    });
}

/// A dropdown's button text: its name, and room for the arrow drawn after it (the default fonts
/// have no arrow character).
pub fn dropdown_text(name: &'static str) -> String {
    format!("{}   ", tr(name))
}

/// A panel's dropdown: its name and a drawn arrow.
fn dropdown(app: &mut FrameApp, ui: &mut egui::Ui, name: &'static str, entries: &[Entry]) {
    let resp = ui.menu_button(dropdown_text(name), |ui| menu_entries(app, ui, entries)).response;
    let r = resp.rect;
    let arrow = egui::Rect::from_center_size(egui::pos2(r.right() - 9.0, r.center().y), vec2(9.0, 9.0));
    icons::draw(ui.painter(), arrow, Glyph::DropDown, app.tokens.text);
}

/// The width of a ribbon button and its label's wrap width (points). A label that would take a
/// third line wraps at the wider width instead, since the button only has room for two.
const BUTTON_W: f32 = 76.0;
const BUTTON_W_WIDE: f32 = 112.0;
const BUTTON_H: f32 = 60.0;
const ICON: f32 = 24.0;
const LABEL_FONT: f32 = 11.0;

/// A ribbon button's label, laid out in at most two lines when the wider width allows it, and at
/// the wider width when a word is too long for the narrow one (it would be split inside the word:
/// "Configurazion / e").
pub fn label_galley(painter: &egui::Painter, text: &str, color: egui::Color32) -> std::sync::Arc<egui::Galley> {
    let font = FontId::proportional(LABEL_FONT);
    let galley = painter.layout(text.to_string(), font.clone(), color, BUTTON_W - 6.0);
    let word_fits = |w: &str| painter.layout_no_wrap(w.to_string(), font.clone(), color).size().x <= BUTTON_W - 6.0;
    if galley.rows.len() <= 2 && text.split_whitespace().all(word_fits) {
        return galley;
    }
    painter.layout(text.to_string(), font, color, BUTTON_W_WIDE - 6.0)
}

/// A ribbon button: the icon above a label of up to two lines. `true` when clicked.
fn big_button(ui: &mut egui::Ui, tokens: &theme::Tokens, m: &MenuItem) -> bool {
    let enabled = FrameApp::implemented(m.id);
    let color = if enabled { tokens.text } else { tokens.muted };
    let galley = label_galley(ui.painter(), tr(m.shown()), color);
    let w = galley.size().x.max(ICON) + 10.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w.min(BUTTON_W_WIDE + 4.0), BUTTON_H), if enabled { Sense::click() } else { Sense::hover() });
    let painter = ui.painter_at(rect);
    if enabled && resp.hovered() {
        painter.rect_filled(rect, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
        painter.rect_stroke(rect, 4.0, Stroke::new(1.0, tokens.border), egui::StrokeKind::Inside);
    }
    let icon = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 4.0 + ICON / 2.0), vec2(ICON, ICON));
    icons::paint(&painter, icon, m.id, if enabled { tokens.accent } else { tokens.muted });
    let text_pos = egui::pos2(rect.center().x - galley.size().x / 2.0, icon.bottom() + 3.0);
    painter.galley(text_pos, galley, color);
    let tip = tooltip(ui.ctx(), m);
    let clicked = resp.on_hover_text(tip).clicked();
    enabled && clicked
}

/// The entries of a menu (the application menu or a dropdown), with submenus for groups.
fn menu_entries(app: &mut FrameApp, ui: &mut egui::Ui, entries: &[Entry]) {
    let mut last_sep = true;
    for e in entries {
        match e {
            Entry::Item(m) => {
                last_sep = false;
                let enabled = FrameApp::implemented(m.id);
                let mut b = egui::Button::new(tr(m.shown()));
                if let Some(k) = shortcuts::text(ui.ctx(), m.id) {
                    b = b.shortcut_text(k);
                }
                let resp = ui.add_enabled(enabled, b).on_disabled_hover_text(tr("Not implemented yet."));
                if resp.clicked() {
                    let _ = app.invoke(m.id);
                    ui.close();
                }
            }
            Entry::Sep => {
                if !last_sep {
                    ui.separator();
                }
                last_sep = true;
            }
            Entry::Group { name, entries } => {
                last_sep = false;
                ui.menu_button(tr(name), |ui| menu_entries(app, ui, entries));
            }
        }
    }
}

/// Where a ribbon item would be found, for `ui.inspect`: `Tab/Panel`.
pub fn place(id: &str) -> Option<String> {
    let r = ribbon();
    fn has(entries: &[Entry], id: &str) -> bool {
        entries.iter().any(|e| match e {
            Entry::Item(m) => m.id == id,
            Entry::Sep => false,
            Entry::Group { entries, .. } => has(entries, id),
        })
    }
    if has(&r.app, id) {
        return Some(APP_MENU.to_string());
    }
    r.tabs.iter().find_map(|t| t.panels.iter().find(|p| has(&p.entries, id)).map(|p| format!("{}/{}", t.name, p.name)))
}

#[cfg(test)]
#[path = "ribbon_tests.rs"]
mod tests;
