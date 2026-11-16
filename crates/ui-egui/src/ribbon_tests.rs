use framecraft_engine::catalog::{MENU, MenuItem, SEP};

use super::*;

static SAMPLE: &[MenuItem] = &[
    MenuItem { menu: "Application", label: "Open…", id: "file.open" },
    MenuItem { menu: "Application", label: SEP, id: "" },
    MenuItem { menu: "Application/Options", label: "Units", id: "app.units" },
    MenuItem { menu: "Home/Style", label: "New", id: "position.add" },
    MenuItem { menu: "Home/Style", label: SEP, id: "" },
    MenuItem { menu: "Home/Style/More", label: "Wizard", id: "position.wizard" },
    MenuItem { menu: "Home/Tools", label: "Check", id: "job.check" },
    MenuItem { menu: "Job", label: "Modify", id: "job.set" },
    MenuItem { menu: "Home/Style/More", label: "Copy", id: "position.copy" },
];

#[test]
fn build_lays_out_tabs_panels_and_dropdowns_in_order() {
    let r = build(SAMPLE);
    assert_eq!(r.tabs.iter().map(|t| t.name).collect::<Vec<_>>(), ["Home", "Job"]);
    let home = r.tab("Home").unwrap();
    assert_eq!(home.panels.iter().map(|p| p.name).collect::<Vec<_>>(), ["Style", "Tools"]);
    let style = &home.panels[0].entries;
    assert!(matches!(style[0], Entry::Item(m) if m.id == "position.add"));
    assert!(matches!(style[1], Entry::Sep));
    match &style[2] {
        Entry::Group { name, entries } => {
            assert_eq!(*name, "More");
            let ids: Vec<_> = entries.iter().filter_map(|e| if let Entry::Item(m) = e { Some(m.id) } else { None }).collect();
            assert_eq!(ids, ["position.wizard", "position.copy"], "a dropdown gathers its items wherever they sit");
        }
        other => panic!("{other:?}"),
    }
    // A top-level item without a panel gets a panel named after its tab.
    assert_eq!(r.tab("Job").unwrap().panels[0].name, "Job");
    assert!(r.tab("Nope").is_none());
}

#[test]
fn the_application_menu_keeps_its_submenus() {
    let r = build(SAMPLE);
    assert!(matches!(r.app[0], Entry::Item(m) if m.id == "file.open"));
    assert!(matches!(r.app[1], Entry::Sep));
    assert!(matches!(&r.app[2], Entry::Group { name: "Options", entries } if entries.len() == 1));
}

#[test]
fn items_lists_every_item_once_per_place() {
    let r = build(SAMPLE);
    let ids: Vec<_> = r.items().iter().map(|m| m.id).collect();
    assert_eq!(ids, ["file.open", "app.units", "position.add", "position.wizard", "position.copy", "job.check", "job.set"]);
}

#[test]
fn junk_menu_paths_never_panic() {
    static JUNK: &[MenuItem] = &[
        MenuItem { menu: "", label: "Empty", id: "a" },
        MenuItem { menu: "/", label: "Slash", id: "b" },
        MenuItem { menu: "A/B/C/D/E", label: "Deep", id: "c" },
        MenuItem { menu: "Application/", label: SEP, id: "" },
    ];
    let r = build(JUNK);
    assert_eq!(r.items().len(), 3);
}

/// The real ribbon holds every menu-mirror item that is not a separator.
#[test]
fn the_ribbon_shows_the_whole_menu_mirror() {
    let r = ribbon();
    let items = MENU.iter().filter(|m| m.label != SEP).count();
    assert_eq!(r.items().len(), items);
    assert_eq!(r.tabs.first().map(|t| t.name), Some("Home"));
    for t in &r.tabs {
        assert!(!t.panels.is_empty(), "{} has no panels", t.name);
    }
}

#[test]
fn place_finds_the_first_home_of_an_item() {
    assert_eq!(place("file.open").as_deref(), Some(APP_MENU));
    assert_eq!(place("job.info").as_deref(), Some("Home/Management"));
    assert_eq!(place("position.nope"), None);
}

/// Every string the ribbon shows: tab and panel names, dropdown buttons and the item labels.
fn shown_strings() -> Vec<String> {
    fn walk(entries: &[Entry], out: &mut Vec<String>) {
        for e in entries {
            match e {
                Entry::Item(m) => out.push(tr(m.shown()).to_string()),
                Entry::Sep => {}
                Entry::Group { name, entries } => {
                    out.push(dropdown_text(name));
                    walk(entries, out);
                }
            }
        }
    }
    let r = ribbon();
    let mut out = vec![tr("File").to_string(), tr("View").to_string()];
    walk(&r.app, &mut out);
    for t in &r.tabs {
        out.push(tr(t.name).to_string());
        for p in &t.panels {
            out.push(tr(p.name).to_string());
            walk(&p.entries, &mut out);
        }
    }
    out
}

#[test]
fn the_fonts_have_every_character_the_ribbon_shows() {
    // A character the fonts lack draws as an empty box: the dropdowns' arrow did.
    let ctx = egui::Context::default();
    crate::frame(&ctx, egui::RawInput::default(), |ui| {
        let font = egui::FontId::proportional(11.0);
        let missing: Vec<_> = shown_strings().into_iter().filter(|s| !ui.ctx().fonts_mut(|f| f.has_glyphs(&font, s))).collect();
        assert!(missing.is_empty(), "no glyph for some character of {missing:?}");
    });
}

#[test]
fn every_ribbon_label_fits_its_button() {
    // A button has room for two lines under its icon; a third was cut off, and so was a word
    // wider than the button ("Nuovo preventivo/commessa" lost its last word), in either language.
    for lang in framecraft_i18n::Lang::ALL {
        framecraft_i18n::scoped(lang, || {
            let ctx = egui::Context::default();
            crate::frame(&ctx, egui::RawInput::default(), |ui| {
                let mut long = Vec::new();
                for m in ribbon().items() {
                    let g = label_galley(ui.painter(), tr(m.shown()), egui::Color32::BLACK);
                    // Rows break between words, never inside one.
                    let words: Vec<&str> = tr(m.shown()).split_whitespace().collect();
                    let split = g.rows.iter().any(|r| {
                        let row: String = r.glyphs.iter().map(|c| c.chr).collect();
                        row.split_whitespace().any(|w| !words.contains(&w))
                    });
                    if g.rows.len() > 2 || g.size().x > super::BUTTON_W_WIDE || split {
                        long.push((tr(m.shown()).to_string(), g.rows.len(), g.size().x));
                    }
                }
                assert!(long.is_empty(), "{lang:?}: labels that don't fit: {long:?}");
            });
        });
    }
}

/// Every text the frame painted, with its row count.
fn painted_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, usize)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(String, usize)>) {
        match s {
            egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.rows.len())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

#[test]
fn no_word_on_the_ribbon_is_broken_across_lines() {
    // At the right edge of a full ribbon the last dropdown had almost no width left, and its
    // name wrapped one letter per line. The panels scroll sideways instead.
    let ctx = egui::Context::default();
    for tab in &ribbon().tabs {
        let mut app = FrameApp::new(framecraft_engine::Session::new());
        app.ui.tab = tab.name;
        for width in [1440.0, 800.0] {
            let input =
                egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 900.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| show(&mut app, ui));
            out.textures_delta.clear();
            let broken: Vec<_> =
                painted_texts(&out.shapes).into_iter().filter(|(t, rows)| *rows > 1 && !t.trim().contains(char::is_whitespace)).collect();
            assert!(broken.is_empty(), "{} tab at {width} pt: {broken:?}", tab.name);
        }
    }
}
