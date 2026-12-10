use egui::RawInput;
use framecraft_engine::Session;
use framecraft_engine::cmd::database::TABLES;
use serde_json::{Value, json};

use super::*;
use crate::FrameApp;

fn frame(app: &mut FrameApp, ctx: &egui::Context) {
    let input = RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))), ..RawInput::default() };
    crate::frame(ctx, input, |ui| app.ui(ui));
}

fn app() -> FrameApp {
    let mut app = FrameApp::new(Session::new());
    app.run("position.add", json!({"width": 1200, "height": 1400})).unwrap();
    app
}

#[test]
fn every_table_opens_from_its_menu_item_and_draws() {
    let mut app = app();
    let ctx = egui::Context::default();
    for t in TABLES.iter() {
        let r = app.invoke(t.command).unwrap();
        assert_eq!(r["window"], "database", "{}", t.command);
        assert!(app.database.open);
        assert_eq!(app.database.table, t.key);
        frame(&mut app, &ctx);
        frame(&mut app, &ctx);
        assert!(app.ui.error.is_none(), "{}: {:?}", t.key, app.ui.error);
        assert!(app.database.error.is_none(), "{}: {:?}", t.key, app.database.error);
        assert!(app.database.catalog.is_some(), "{}", t.key);
        if t.in_series() {
            assert!(app.database.series.is_some(), "{}", t.key);
        }
        // Every record opens in the form and reads back as the same record.
        let v = view(&mut app).unwrap();
        for rec in v["records"].as_array().unwrap() {
            let code = rec["code"].as_str().map(str::to_string);
            let ed = editor(t, code, rec);
            let back = record_of(&ed).unwrap();
            for (k, val) in back {
                assert_eq!(rec.get(&k), Some(&val), "{}.{k}", t.key);
            }
        }
    }
}

#[test]
fn the_demo_is_read_only_and_a_copy_can_be_edited_through_the_window() {
    let mut app = app();
    let ctx = egui::Context::default();
    app.invoke("database.glasses").unwrap();
    frame(&mut app, &ctx);
    let v = view(&mut app).unwrap();
    assert_eq!(v["editable"], false);

    // Duplicate, then change the first glass's price through the form.
    let demo = app.database.catalog.clone().unwrap();
    assert!(act(&mut app, "catalog.duplicate", json!({"id": demo, "new_id": "mine"})));
    app.database.catalog = Some("mine".into());
    let v = view(&mut app).unwrap();
    assert_eq!(v["editable"], true);
    let t = app.database.table();
    let rec = v["records"][0].clone();
    let code = rec["code"].as_str().unwrap().to_string();
    let mut ed = editor(t, Some(code.clone()), &rec);
    let price = ed.fields.iter_mut().find(|f| f.name == "price_m2").unwrap();
    price.value = "123,5".into();
    let fields = record_of(&ed).unwrap();
    assert_eq!(fields["price_m2"], json!(123.5));
    assert!(act(&mut app, "catalog.setRecord", json!({"catalog": "mine", "table": "glass", "code": code, "fields": fields})));
    let v = view(&mut app).unwrap();
    assert_eq!(v["records"][0]["price_m2"], json!(123.5));
    frame(&mut app, &ctx);

    // A bad number names the field and nothing is sent.
    let mut ed = editor(t, Some(code), &v["records"][0]);
    ed.fields.iter_mut().find(|f| f.name == "thickness").unwrap().value = "thick".into();
    assert!(record_of(&ed).is_err());

    // Undo brings the old price back; the window follows.
    assert!(act(&mut app, "catalog.undo", json!({})));
    let v = view(&mut app).unwrap();
    assert_ne!(v["records"][0]["price_m2"], json!(123.5));

    // A failed edit shows in the window.
    assert!(!act(&mut app, "catalog.addRecord", json!({"catalog": "mine", "table": "glass", "record": {"code": rec["code"]}})));
    assert!(app.database.error.is_some());
}

#[test]
fn numbers_show_short_and_fields_keep_the_table_order() {
    assert_eq!(framecraft_i18n::scoped(framecraft_i18n::Lang::It, || number(0.4)), "0,4");
    assert_eq!(framecraft_i18n::scoped(framecraft_i18n::Lang::En, || number(28.0)), "28");
    let t = framecraft_engine::cmd::database::table("panels").unwrap();
    let ed = editor(t, None, &t.template(""));
    let names: Vec<&str> = ed.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(&names[..t.columns.len()], t.columns);
    assert_eq!(cell_text(&Value::Null), "");
}

#[test]
fn a_catalog_undone_away_does_not_stick() {
    let mut app = app();
    let ctx = egui::Context::default();
    app.invoke("database.panels").unwrap();
    assert!(act(&mut app, "catalog.duplicate", json!({"new_id": "gone"})));
    app.database.catalog = Some("gone".into());
    frame(&mut app, &ctx);
    assert!(act(&mut app, "catalog.undo", json!({})));
    assert!(view(&mut app).is_err());
    // The next frame falls back to the active job's catalog.
    frame(&mut app, &ctx);
    assert!(view(&mut app).is_ok());
}

#[test]
fn the_control_channel_drives_the_window() {
    let mut app = app();
    let ctx = egui::Context::default();
    assert!(set(&mut app, &json!({"table": "nope"})).unwrap_err().contains("no table `nope`"));
    set(&mut app, &json!({"table": "database.expenses"})).unwrap();
    assert_eq!(app.database.table, "expenses");
    frame(&mut app, &ctx);
    app.run("catalog.duplicate", json!({"new_id": "mine"})).unwrap();
    set(&mut app, &json!({"catalog": "mine", "record": "E-TRN", "fields": {"amount": "150,5"}, "press": "save"})).unwrap();
    frame(&mut app, &ctx);
    let v = view(&mut app).unwrap();
    let rec = v["records"].as_array().unwrap().iter().find(|r| r["code"] == "E-TRN").unwrap().clone();
    assert_eq!(rec["amount"], json!(150.5));
    let shown = crate::control::inspect(&app);
    assert_eq!(shown["database"]["record"], "E-TRN");
    assert_eq!(shown["database"]["catalog"], "mine");
    // A new record, then delete it.
    set(&mut app, &json!({"record": null, "fields": {"code": "E-NEW", "amount": "5"}, "press": "save"})).unwrap();
    frame(&mut app, &ctx);
    assert!(app.database.error.is_none(), "{:?}", app.database.error);
    set(&mut app, &json!({"record": "E-NEW", "press": "delete"})).unwrap();
    frame(&mut app, &ctx);
    assert!(app.database.editor.is_none());
    assert!(set(&mut app, &json!({"record": "E-NEW"})).is_err());
    assert!(set(&mut app, &json!({"fields": {"zzz": 1}})).is_err());
}

#[test]
fn a_price_list_is_made_from_its_form_and_shown_as_a_grid() {
    let mut app = app();
    app.run("catalog.duplicate", json!({"new_id": "mine"})).unwrap();
    app.run("catalog.use", json!({"id": "mine"})).unwrap();
    // The form takes the selected window and starts with sizes around it.
    assert_eq!(app.invoke("catalog.createPriceList").unwrap()["form"], "catalog.createPriceList");
    let form = app.form.clone().unwrap();
    assert!(form.target.is_some());
    assert!(form.fields.iter().all(|f| f.name != "id"));
    let widths = form.fields.iter().find(|f| f.name == "widths").map(|f| f.value.clone());
    assert_eq!(widths.as_deref(), Some("800-1600/200"));
    app.run("catalog.createPriceList", json!({"code": "PL", "widths": "1000 1200", "heights": "1400", "discount_pct": 10})).unwrap();
    app.invoke("catalog.priceLists").unwrap();
    let ctx = egui::Context::default();
    frame(&mut app, &ctx);
    let v = app.session.execute("catalog.priceLists", &json!({})).unwrap();
    let rec = &v["records"][0];
    let ed = editor(table("price_lists").unwrap(), Some("PL".into()), rec);
    let (w, h, p) = price_rows(&ed).unwrap();
    assert_eq!((w, h), (vec![1000.0, 1200.0], vec![1400.0]));
    assert!(p[0][1] > p[0][0]);
    app.database.editor = Some(ed);
    frame(&mut app, &ctx);
    frame(&mut app, &ctx);
}

#[test]
fn a_heading_sorts_its_column_numbers_by_value_and_empty_cells_last() {
    let rows = vec![json!(["B", 10.0, "x"]), json!(["a", 9.5, ""]), json!(["C", 100.0, "y"]), json!(["10", "", "z"]), json!(["9", 2.0, "w"])];
    let mut shown: Vec<usize> = (0..rows.len()).collect();
    sort_rows(&rows, &mut shown, 0, false);
    // Numbers first by value, then text whatever its case.
    assert_eq!(shown, vec![4, 3, 1, 0, 2]);
    sort_rows(&rows, &mut shown, 1, false);
    assert_eq!(shown, vec![4, 1, 0, 2, 3]);
    sort_rows(&rows, &mut shown, 1, true);
    assert_eq!(shown, vec![2, 0, 1, 4, 3]);
    // Through the control channel, by column name; a new table starts unsorted.
    let mut app = app();
    let ctx = egui::Context::default();
    set(&mut app, &json!({"table": "glass", "sort": {"column": "code", "descending": true}})).unwrap();
    assert_eq!(crate::control::inspect(&app)["database"]["sort"], json!({"column": "code", "descending": true}));
    frame(&mut app, &ctx);
    assert!(set(&mut app, &json!({"sort": 3})).is_err());
    assert!(set(&mut app, &json!({"sort": {"column": "code", "descending": "yes"}})).is_err());
    set(&mut app, &json!({"sort": null})).unwrap();
    assert!(app.database.sort.is_none());
    set(&mut app, &json!({"sort": {"column": "code"}, "table": "colours"})).unwrap();
    set(&mut app, &json!({"table": "panels"})).unwrap();
    assert!(app.database.sort.is_none());
}

#[test]
fn a_profile_shows_its_section_drawing() {
    let mut app = app();
    let ctx = egui::Context::default();
    set(&mut app, &json!({"table": "profiles"})).unwrap();
    let v = view(&mut app).unwrap();
    let rec = v["records"].as_array().unwrap().iter().find(|r| r.get("section").is_some()).unwrap().clone();
    let code = rec["code"].as_str().unwrap().to_string();
    set(&mut app, &json!({"record": code})).unwrap();
    let ed = app.database.editor.clone().unwrap();
    let paths = section_paths(&ed).unwrap();
    let (scale, lo, span) = section_fit(&paths, [240.0, 150.0]).unwrap();
    // It fits the box with its margin, at its own proportions.
    assert!(span[0] * scale <= 224.0 + 1e-6 && span[1] * scale <= 134.0 + 1e-6);
    assert!((span[0] * scale - 224.0).abs() < 1e-6 || (span[1] * scale - 134.0).abs() < 1e-6);
    assert_eq!(lo, [0.0, 0.0]);
    frame(&mut app, &ctx);
    // No drawing, a broken one or junk points: nothing to draw, and no crash.
    let mut bad = ed.clone();
    for (value, drawn) in [("[]", false), ("not json", false), ("[[[0,0]]]", false), ("[[[0,0],[1e308,1e308]]]", true)] {
        if let Some(f) = bad.fields.iter_mut().find(|f| f.name == "section") {
            f.value = value.into();
        }
        assert_eq!(section_paths(&bad).is_some(), drawn, "{value}");
        app.database.editor = Some(bad.clone());
        frame(&mut app, &ctx);
    }
    // A single point repeated: a degenerate box still gets a finite scale.
    assert!(section_fit(&[vec![[5.0, 5.0], [5.0, 5.0]]], [240.0, 150.0]).is_some_and(|f| f.0.is_finite()));
}

/// A kit whose items the list text can't hold edits them as JSON, and saves them back unchanged.
fn kit_items_stay_json(record: &serde_json::Value) {
    let kit = editor(table("kits").unwrap(), record["code"].as_str().map(str::to_string), record);
    assert!(matches!(kit.fields.iter().find(|f| f.name == "items").map(|f| &f.kind), Some(FieldKind::Json)));
    assert_eq!(record_of(&kit).unwrap().get("items"), record.get("items"));
}

/// List fields read as text a fabricator types, a value per `;` and a row per line, in Italian
/// too (decimal commas), and save back as the same record; a line that doesn't read says which.
#[test]
fn list_fields_are_written_as_text_not_json() {
    framecraft_i18n::scoped(framecraft_i18n::Lang::It, || {
        let mut app = app();
        let ctx = egui::Context::default();
        app.run("catalog.duplicate", json!({"new_id": "mine"})).unwrap();
        set(&mut app, &json!({"table": "kits", "catalog": "mine"})).unwrap();
        let v = view(&mut app).unwrap();
        let code = v["records"][0]["code"].as_str().unwrap().to_string();
        set(&mut app, &json!({"record": code})).unwrap();
        let items = |app: &FrameApp| app.database.editor.as_ref().unwrap().fields.iter().find(|f| f.name == "items").unwrap().clone();
        // The demo kit has choice groups, which the list text can't hold; without them it can.
        assert_eq!(items(&app).kind, FieldKind::Json);
        let plain = json!([{"accessory": "A-TTG", "qty": 1.0}, {"accessory": "A-HDL", "qty": 1.0}]);
        app.run("catalog.setRecord", json!({"catalog": "mine", "table": "kits", "code": code, "fields": {"items": plain}})).unwrap();
        set(&mut app, &json!({"record": code})).unwrap();
        assert_eq!(items(&app).kind, FieldKind::List(SHAPES[7].1));
        assert_eq!(items(&app).value, "A-TTG; 1\nA-HDL; 1");
        frame(&mut app, &ctx);
        set(&mut app, &json!({"fields": {"items": "A-TTG; 2,5\n\n  A-HDL ; 1  \n"}, "press": "save"})).unwrap();
        frame(&mut app, &ctx);
        assert!(app.database.error.is_none(), "{:?}", app.database.error);
        let v = view(&mut app).unwrap();
        assert_eq!(v["records"][0]["items"], json!([{"accessory": "A-TTG", "qty": 2.5}, {"accessory": "A-HDL", "qty": 1.0}]));
        // A length item writes its factors after the quantity; a piece item leaves them out.
        set(&mut app, &json!({"fields": {"items": "A-TTG; 2,5\nA-HDL; 1; 2; 1,5"}, "press": "save"})).unwrap();
        frame(&mut app, &ctx);
        assert!(app.database.error.is_none(), "{:?}", app.database.error);
        let v = view(&mut app).unwrap();
        assert_eq!(
            v["records"][0]["items"],
            json!([{"accessory": "A-TTG", "qty": 2.5}, {"accessory": "A-HDL", "qty": 1.0, "width": 2.0, "height": 1.5}])
        );
        assert_eq!(items(&app).value, "A-TTG; 2,5\nA-HDL; 1; 2; 1,5");
        // A line without its quantity, or a quantity that isn't a number: refused, saying where.
        let mut ed = app.database.editor.clone().unwrap();
        for (text, says) in [
            ("A-TTG; 1\nA-HDL", "riga 2: scrivi Accessorio; Quantità"),
            ("A-TTG; uno", "`uno` non è un numero"),
            ("; 1", "riga 1"),
            ("A-TTG; 1; 2; 3; 4", "riga 1: scrivi Accessorio; Quantità; [Fattore larghezza]; [Fattore altezza]"),
        ] {
            ed.fields.iter_mut().find(|f| f.name == "items").unwrap().value = text.into();
            let e = record_of(&ed).unwrap_err();
            assert!(e.contains(says), "{text}: {e}");
        }
        // The other shapes, each read back as written.
        let series = table("series").unwrap();
        let s = &app.session.execute("database.series", &json!({"catalog": "mine"})).unwrap()["records"][0];
        let ed = editor(series, s["code"].as_str().map(str::to_string), s);
        let kind = |name: &str| ed.fields.iter().find(|f| f.name == name).map(|f| (f.kind.clone(), f.value.clone()));
        assert!(matches!(kind("defaults"), Some((FieldKind::List(Shape::Pairs), t)) if t.contains("frame = ")));
        assert!(matches!(kind("sash_min"), Some((FieldKind::List(Shape::Numbers), _))));
        // A kit rule's quantity is a choice of formulas: still JSON.
        assert!(matches!(kind("kits"), Some((FieldKind::Json, _))));
        // So are a kit's items when one hangs on the window's size or is one of a choice
        // group's alternatives: the conditions and the group are kept.
        let sized = json!({"code": "K-S", "description": "", "items": [
            {"accessory": "A-HDL", "qty": 1.0, "when": [{"of": {"height": 1.0}, "min": 1200.0, "max": 2400.0}]},
            {"accessory": "A-TTG", "qty": 2.0, "every": {"of": {"width": 1.0, "height": 2.0}, "mm": 500.0}},
        ]});
        let grouped = json!({"code": "K-G", "description": "", "items": [
            {"accessory": "A-HDL", "qty": 1.0, "choice": {"group": "Handle", "pick": "one", "default": true}},
        ]});
        kit_items_stay_json(&sized);
        kit_items_stay_json(&grouped);
        let back = record_of(&ed).unwrap();
        for k in ["defaults", "sash_min", "sash_max", "beads"] {
            assert_eq!(back.get(k), s.get(k), "{k}");
        }
        let colour = &app.session.execute("database.colours", &json!({"catalog": "mine"})).unwrap()["records"][0];
        let ed = editor(table("colours").unwrap(), None, colour);
        assert_eq!(ed.fields.iter().find(|f| f.name == "rgb").map(|f| f.kind.clone()), Some(FieldKind::List(Shape::Whole)));
        assert_eq!(record_of(&ed).unwrap()["rgb"], colour["rgb"]);
        for (shape, text, json) in [
            (Shape::Numbers, "1000; 1.200,5", json!([1000.0, 1200.5])),
            (Shape::Codes, "L-CUT;L-ASM; ", json!(["L-CUT", "L-ASM"])),
            (Shape::Grid, "1; 2\n3; 4", json!([[1.0, 2.0], [3.0, 4.0]])),
            (Shape::Numbers, "", json!([])),
            (Shape::Whole, "230; 230;230", json!([230, 230, 230])),
        ] {
            assert_eq!(list_value(shape, "x", text).unwrap(), json, "{text}");
            assert_eq!(list_text(shape, &json).map(|t| list_value(shape, "x", &t).unwrap()), Some(json));
        }
        assert!(list_value(Shape::Pairs, "defaults", "frame").is_err());
        assert!(list_value(Shape::Grid, "prices", "1; x").is_err());
        assert!(list_value(Shape::Whole, "rgb", "230,5").is_err());
    });
}

#[test]
fn a_bead_rules_glazing_items_are_a_cell_of_its_row() {
    framecraft_i18n::scoped(framecraft_i18n::Lang::It, || {
        let beads = SHAPES.iter().find(|(k, _)| *k == "beads").map(|(_, s)| *s).unwrap();
        let rules = json!([
            {"profile": "B24", "min": 3.5, "max": 5.49, "rebate": 41.6, "family": "Tondo", "items": [
                {"accessory": "G1", "qty": 1.0, "width": 2.0, "height": 2.0},
                {"accessory": "CN", "qty": 4.0},
            ]},
            {"profile": "B28", "min": 5.5, "max": 6.49},
        ]);
        let text = list_text(beads, &rules).unwrap();
        assert_eq!(text, "B24; 3,5; 5,49; 41,6; Tondo; ; G1 1 2 2 + CN 4\nB28; 5,5; 6,49");
        assert_eq!(list_value(beads, "beads", &text).unwrap(), rules);
        // Written by hand: spaces and pluses round the items are free.
        let typed = list_value(beads, "beads", "B24; 3,5; 5,49; ; ; ;  G1 1 2 2+  CN 4 ").unwrap();
        assert_eq!(typed[0]["items"], rules[0]["items"]);
        // An item that isn't a code and a quantity, or a quantity and both factors, doesn't read.
        for bad in ["B24; 3,5; 5,49; ; ; ; G1", "B24; 3,5; 5,49; ; ; ; G1 1 2", "B24; 3,5; 5,49; ; ; ; G1 x"] {
            let e = list_value(beads, "beads", bad).unwrap_err();
            assert!(e.contains("come codice quantità [larghezza altezza]"), "{bad}: {e}");
        }
        // An item the cell can't hold (a sized row, a code with a space) leaves the list as JSON.
        let sized = json!([{"profile": "B24", "min": 3.5, "max": 5.49, "items": [{"accessory": "G1", "qty": 1.0, "every": {"of": {"width": 1.0}, "mm": 500.0}}]}]);
        let spaced = json!([{"profile": "B24", "min": 3.5, "max": 5.49, "items": [{"accessory": "G 1", "qty": 1.0}]}]);
        assert_eq!((list_text(beads, &sized), list_text(beads, &spaced)), (None, None));
    });
}

#[test]
fn a_long_list_field_scrolls_in_a_box_of_eight_rows() {
    let beads = SHAPES.iter().find(|(k, _)| *k == "beads").map(|(_, s)| *s).unwrap();
    let row = "D3290034; 15; 16,99; 60,5; FERMAVETRO STONDATO A SCATTO TOP65/GARDTB75; ; D4010003 1 2 2 + D4210043 1 2 2";
    let mut f = EditField { name: "beads".into(), kind: FieldKind::List(beads), value: vec![row; 300].join("\n") };
    let ctx = egui::Context::default();
    let mut height = 0.0;
    let mut row_height = 0.0;
    for _ in 0..3 {
        let input = RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0))), ..RawInput::default() };
        crate::frame(&ctx, input, |ui| {
            row_height = ui.spacing().interact_size.y;
            height = ui.scope(|ui| field(ui, &mut f)).response.rect.height();
        });
    }
    assert!(height > 0.0 && height <= 8.0 * row_height + 1.0, "{height} > 8 × {row_height}");
}

#[test]
fn the_profile_database_item_opens_the_database_window() {
    // Home ▸ Tools ▸ Profile database stands for the incumbent's separate archive program. It ran
    // the catalog list, which opens nothing, so the button seemed not to work.
    let item = framecraft_engine::catalog::items().find(|m| m.shown() == "Profile database").unwrap();
    assert!(crate::FrameApp::implemented(item.id));
    let mut app = app();
    let r = app.invoke(item.id).unwrap();
    assert_eq!(r, json!({"window": "database", "table": "profiles"}));
    assert!(app.database.open);
    let ctx = egui::Context::default();
    frame(&mut app, &ctx);
    frame(&mut app, &ctx);
    assert!(app.ui.error.is_none() && app.database.error.is_none(), "{:?} {:?}", app.ui.error, app.database.error);
}
