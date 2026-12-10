use egui::{Event, RawInput};
use framecraft_engine::Session;
use serde_json::json;

use super::*;

/// One whole frame of the window.
fn frame(app: &mut FrameApp, ctx: &egui::Context) {
    sized_frame(app, ctx, egui::vec2(1440.0, 900.0));
}

/// One whole frame of a window `size` points big.
fn sized_frame(app: &mut FrameApp, ctx: &egui::Context, size: egui::Vec2) {
    let input = RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..RawInput::default() };
    crate::frame(ctx, input, |ui| app.ui(ui));
}

fn app_with_item() -> FrameApp {
    let mut app = FrameApp::new(Session::new());
    app.run("position.add", json!({"width": 1200, "height": 1400})).unwrap();
    app
}

#[test]
fn a_language_switch_reports_itself_in_the_new_language() {
    // The status was built from the label looked up before the switch: "Lingua: done".
    use framecraft_i18n::{Lang, scoped};
    let mut app = FrameApp::new(Session::new());
    scoped(Lang::It, || {
        app.run("app.setLanguage", json!({"lang": "en"})).unwrap();
        assert_eq!(framecraft_i18n::current(), Lang::En);
        assert_eq!(app.ui.status, "Language: done");
    });
    scoped(Lang::It, || {
        app.run("app.options", json!({"language": "en"})).unwrap();
        assert_eq!(app.ui.status, "Options: done");
    });
}

#[test]
fn run_shows_the_outcome_in_the_status_bar() {
    let mut app = FrameApp::new(Session::new());
    app.run("position.add", json!({"width": 1200, "height": 1400})).unwrap();
    assert!(app.ui.status.ends_with("done"), "{}", app.ui.status);
    assert!(app.ui.error.is_none());

    // The window names the command and the field by their labels; the caller (the control
    // channel) gets the engine's own text.
    let e = framecraft_i18n::scoped(framecraft_i18n::Lang::En, || app.run("position.add", json!({"width": "wide"}))).unwrap_err();
    assert_eq!(e, "invalid parameters for `position.add`: `width` must be a number");
    assert_eq!(app.ui.error.as_deref(), Some("New door/window: Width: must be a number"));
    assert!(app.ui.status.is_empty());

    // The next success clears the error.
    app.run("position.add", json!({"width": 900, "height": 900})).unwrap();
    assert!(app.ui.error.is_none());
}

#[test]
fn execute_drops_only_the_dialog_requests_it_queued() {
    let mut app = FrameApp::new(Session::new());
    app.session.request_ui("earlier", json!({}));
    app.execute("position.add", &json!({"width": 1200, "height": 1400})).unwrap();
    assert_eq!(app.session.ui_requests.len(), 1);
    assert_eq!(app.session.ui_requests[0].kind, "earlier");
}

#[test]
fn invoke_opens_a_form_or_says_what_is_missing() {
    let mut app = FrameApp::new(Session::new());
    assert_eq!(app.invoke("position.add").unwrap(), json!({"form": "position.add"}));
    assert_eq!(app.form.as_ref().map(|f| f.id), Some("position.add"));
    let e = app.invoke("app.printerSetup").unwrap_err();
    assert!(e.contains("not implemented"), "{e}");
    assert!(!FrameApp::implemented("app.printerSetup"));
    assert!(FrameApp::implemented("app.quit"));
    assert!(FrameApp::implemented("position.add"));
}

#[test]
fn quitting_with_unsaved_changes_asks_first() {
    let mut app = FrameApp::new(Session::new());
    app.request_quit(false);
    assert!(app.quit, "nothing to lose");

    let mut app = app_with_item();
    app.request_quit(false);
    assert!(!app.quit);
    assert!(app.ui.confirm_quit);
    app.request_quit(true);
    assert!(app.quit);
}

#[test]
fn the_title_names_the_job_and_marks_changes() {
    let mut app = FrameApp::new(Session::new());
    let clean = app.title();
    assert!(clean.ends_with("— FrameCraft"), "{clean}");
    assert!(!clean.contains('*'), "{clean}");
    app.run("position.add", json!({"width": 1200, "height": 1400})).unwrap();
    assert!(app.title().contains(" *"), "{}", app.title());

    let app = FrameApp::new(Session::empty());
    assert_eq!(app.title(), "FrameCraft");
}

#[test]
fn input_batches_come_out_one_per_frame_oldest_first() {
    let mut app = FrameApp::new(Session::new());
    assert!(!app.has_input());
    assert!(app.take_input().is_empty());
    app.push_input(vec![vec![Event::Text("a".into())], vec![Event::Text("b".into())]]);
    assert!(app.has_input());
    assert_eq!(app.take_input(), vec![Event::Text("a".into())]);
    assert_eq!(app.take_input(), vec![Event::Text("b".into())]);
    assert!(!app.has_input());
}

#[test]
fn the_input_queue_is_capped_dropping_the_oldest() {
    let mut app = FrameApp::new(Session::new());
    let batches: Vec<Vec<Event>> = (0..MAX_INPUT_BATCHES + 5).map(|i| vec![Event::Text(i.to_string())]).collect();
    app.push_input(batches);
    assert_eq!(app.take_input(), vec![Event::Text("5".into())]);
}

#[test]
fn a_panicking_frame_becomes_an_error_not_a_crash() {
    let ctx = egui::Context::default();
    let mut app = FrameApp::new(Session::new());
    guard(&mut app, &ctx, |_| std::panic::panic_any("synthetic failure"));
    let e = app.ui.error.clone().unwrap();
    assert!(e.contains("synthetic failure"), "{e}");
}

#[test]
fn bottom_tabs_round_trip_their_names() {
    for t in BottomTab::ALL {
        assert_eq!(BottomTab::parse(t.name()), Some(t));
        assert!(!t.label().is_empty());
    }
    assert_eq!(BottomTab::parse("nope"), None);
}

/// Every panel draws, with and without an item, in both themes and with every table in front.
#[test]
fn whole_frames_draw_in_every_state() {
    let ctx = egui::Context::default();
    let mut app = FrameApp::new(Session::empty());
    frame(&mut app, &ctx);
    let mut app = FrameApp::new(Session::new());
    frame(&mut app, &ctx);
    let mut app = app_with_item();
    app.run("calc.calculate", json!({})).unwrap();
    for dark in [false, true] {
        app.tokens = if dark { theme::Tokens::dark() } else { theme::Tokens::light() };
        for t in BottomTab::ALL {
            app.ui.bottom = t;
            frame(&mut app, &ctx);
            frame(&mut app, &ctx);
        }
    }
    assert!(app.ui.error.is_none(), "{:?}", app.ui.error);
    assert!(app.ui.canvas_rect.is_some());
    assert!(app.frame >= 10);
}

#[test]
fn panels_can_be_hidden() {
    let ctx = egui::Context::default();
    let mut app = app_with_item();
    app.ui.show_tree = false;
    app.ui.show_properties = false;
    app.ui.show_tables = false;
    frame(&mut app, &ctx);
    let wide = app.ui.canvas_rect.unwrap();
    app.ui.show_tree = true;
    app.ui.show_properties = true;
    frame(&mut app, &ctx);
    let narrow = app.ui.canvas_rect.unwrap();
    assert!(narrow.width() < wide.width(), "{narrow:?} vs {wide:?}");
}

/// In a small window the panels still tile: the tables stop where the properties begin, and
/// nothing runs off the window. The tables' tab row once widened the bottom panel under the
/// properties panel at 735×624.
#[test]
fn panels_tile_in_a_small_window() {
    let ctx = egui::Context::default();
    let mut app = app_with_item();
    app.run("calc.calculate", json!({})).unwrap();
    for size in [egui::vec2(735.0, 624.0), egui::vec2(640.0, 480.0), egui::vec2(1440.0, 900.0)] {
        for t in BottomTab::ALL {
            app.ui.bottom = t;
            sized_frame(&mut app, &ctx, size);
            sized_frame(&mut app, &ctx, size);
            let rect = |name: &str| app.ui.panel_rects.iter().find(|(n, _)| *n == name).map(|(_, r)| *r).unwrap();
            let (tree, props, tables) = (rect("tree"), rect("properties"), rect("tables"));
            assert!(tables.max.x <= props.min.x + 1.0, "{size:?} {t:?}: tables {tables:?} under properties {props:?}");
            assert!(tables.min.x >= tree.max.x - 1.0, "{size:?} {t:?}: tables {tables:?} under tree {tree:?}");
            for (name, r) in &app.ui.panel_rects {
                assert!(r.max.x <= size.x + 1.0 && r.max.y <= size.y + 1.0, "{size:?}: {name} {r:?} runs off the window");
            }
        }
    }
    assert!(app.ui.error.is_none(), "{:?}", app.ui.error);
}

/// A long value cannot widen the properties panel.
#[test]
fn long_values_do_not_widen_the_properties() {
    let size = egui::vec2(735.0, 624.0);
    let width = |description: &str| {
        let ctx = egui::Context::default();
        let mut app = app_with_item();
        app.run("job.set", json!({"description": description})).unwrap();
        sized_frame(&mut app, &ctx, size);
        sized_frame(&mut app, &ctx, size);
        app.ui.panel_rects.iter().find(|(n, _)| *n == "properties").map(|(_, r)| r.width()).unwrap()
    };
    let short = width("Short");
    let long = width(&"A very long job description ".repeat(10));
    assert!(long <= short + 1.0, "{long} vs {short}");
}

/// Long kit, group and accessory names cannot widen the properties panel: an item's kit group,
/// optional kits and its kit's choice groups each put their name above their choices. Beside
/// them, in a grid column of their own, a supplier's group names (`PAREGGIO SPESSORE VETRO
/// FACCIATA`) once widened the panel from 280 to 455 points.
#[test]
fn long_choice_names_do_not_widen_the_properties() {
    let size = egui::vec2(1440.0, 900.0);
    let width = |name: &str| {
        let mut toml = framecraft_catalog::DEMO70_TOML.to_string();
        for g in ["Handle", "Extras", "Hinges", "Security", "Add-ons"] {
            toml = toml.replace(&format!("group = \"{g}\""), &format!("group = \"{g}{name}\""));
        }
        toml = toml.replace("description = \"", &format!("description = \"{name} ")).replace("id = \"demo\"", "id = \"long\"");
        let mut session = Session::new();
        session.catalogs.push(std::sync::Arc::new(framecraft_catalog::Catalog::from_toml(&toml).unwrap()));
        let mut app = FrameApp::new(session);
        app.run("catalog.use", json!({"id": "long"})).unwrap();
        let id = app.run("position.add", json!({"width": 1200, "height": 1400})).unwrap()["id"].as_u64().unwrap();
        app.run("style.setOpening", json!({"id": id, "opening": "tilt_turn_left"})).unwrap();
        app.run("position.pickOptionalKit", json!({"id": id, "kit": "K-RC2"})).unwrap();
        app.run("position.pickOptionalKit", json!({"id": id, "kit": "K-DRP"})).unwrap();
        // The item shows its kit group, both optional groups and its kit's choice groups.
        let calc = crate::tables::job_calc(&mut app).unwrap().unwrap();
        let bom = &calc.positions[0].bom;
        assert_eq!([bom.kit_groups.len(), bom.optional_kits.len(), bom.choices.len()], [1, 2, 1]);
        assert_eq!(bom.kit_groups[0].group, format!("Hinges{name}"));
        let ctx = egui::Context::default();
        for _ in 0..3 {
            sized_frame(&mut app, &ctx, size);
        }
        assert!(app.ui.error.is_none(), "{:?}", app.ui.error);
        app.ui.panel_rects.iter().find(|(n, _)| *n == "properties").map(|(_, r)| r.width()).unwrap()
    };
    let short = width("");
    let long = width(&" WITH A VERY LONG SUPPLIER NAME".repeat(4));
    assert!(long <= short + 1.0, "{long} vs {short}");
}

/// A light of two leaves meeting with no mullion shows how they meet and the leaf opening first
/// in the properties; picking another meeting there runs the command.
#[test]
fn the_properties_show_a_leaves_meeting() {
    let ctx = egui::Context::default();
    let mut app = app_with_item();
    let id = app.session.job().unwrap().positions[0].id;
    app.run("style.split", json!({"id": id, "direction": "vertical"})).unwrap();
    for (cell, opening) in [("0", "casement_left"), ("1", "casement_right")] {
        app.run("style.setOpening", json!({"id": id, "cell": cell, "opening": opening})).unwrap();
    }
    app.run("style.setMeeting", json!({"id": id, "cell": "0", "meeting": "cover"})).unwrap();
    app.run("position.select", json!({"id": id, "cell": "1"})).unwrap();
    for _ in 0..3 {
        frame(&mut app, &ctx);
    }
    assert!(app.ui.error.is_none(), "{:?}", app.ui.error);
    let shown = |app: &FrameApp| {
        let cell = app.session.ds().unwrap().selection.cell.clone();
        let job = app.session.job().unwrap();
        let (at, split) = crate::properties::meeting_at(&job.positions[0], &cell).unwrap();
        (
            at.to_string(),
            crate::properties::meeting_text(split.meeting.map(|m| m.kind), split.meeting.map_or(framecraft_doc::Hand::Right, |m| m.main)),
        )
    };
    let cover = (tr("Cover strip, no mullion").to_string(), Some(tr("Right leaf").to_string()));
    assert_eq!(shown(&app), (String::new(), cover));
    app.run("style.setMeeting", json!({"id": id, "cell": "1", "meeting": "none"})).unwrap();
    assert_eq!(shown(&app).1, (tr("Mullion").to_string(), None));
    // A light of another split, or the whole style, has no meeting to show.
    app.run("style.split", json!({"id": id, "cell": "1", "direction": "horizontal"})).unwrap();
    assert!(crate::properties::meeting_at(&app.session.job().unwrap().positions[0], &framecraft_doc::CellPath::parse("1.0").unwrap()).is_none());
}

#[test]
fn closing_the_window_with_unsaved_changes_asks() {
    let ctx = egui::Context::default();
    let mut app = app_with_item();
    let mut input = RawInput::default();
    input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    crate::frame(&ctx, input, |ui| app.ui(ui));
    assert!(!app.quit);
    assert!(app.ui.confirm_quit);
}

#[test]
fn profile_rows_name_only_the_sides_chosen() {
    use framecraft_doc::SideProfiles;
    use framecraft_geom::Side;
    let default = format!("({})", tr("the series' default"));
    let mut sp = SideProfiles::default();
    assert_eq!(crate::properties::profiles_text(&sp), default);
    sp.set(Side::Bottom, "D70-500".into());
    assert_eq!(crate::properties::profiles_text(&sp), format!("{} D70-500 · {} {default}", tr("Bottom"), tr("other sides")));
    for side in Side::ALL {
        sp.set(side, "D70-100".into());
    }
    assert_eq!(crate::properties::profiles_text(&sp), "D70-100");
    sp.set(Side::Top, "D70-200".into());
    assert_eq!(
        crate::properties::profiles_text(&sp),
        format!("{} D70-200 · {} D70-100 · {} D70-100 · {} D70-100", tr("Top"), tr("Right"), tr("Bottom"), tr("Left"))
    );
}

#[test]
fn a_dxf_import_says_what_it_read_and_where_it_went() {
    let v = json!({
        "series": "TS_70",
        "catalog": "acme",
        "in_job": true,
        "imported": [{"code": "A"}, {"code": "B"}],
        "replaced": [{"code": "C"}],
        "skipped": [{"file": "X.DXF"}],
    });
    assert_eq!(done_message("catalog.importDxf", &v, "Import"), "Import: series TS_70, profiles read: 3, drawings left out: 1");
    let none_left = json!({"series": "TS_70", "catalog": "acme", "in_job": true, "imported": [{"code": "A"}], "skipped": []});
    assert_eq!(done_message("catalog.importDxf", &none_left, "Import"), "Import: series TS_70, profiles read: 1");
    let elsewhere = json!({"series": "TS_70", "catalog": "ts-70", "in_job": false, "imported": [{"code": "A"}]});
    let line = done_message("catalog.importDxf", &elsewhere, "Import");
    assert!(line.contains("of catalog ts-70") && line.contains("Use in the active job"), "{line}");
    assert_eq!(done_message("position.add", &json!({}), "New door/window"), "New door/window: done");
}

#[test]
fn the_catalog_list_says_how_many_and_which_one_the_job_uses() {
    // It used to say only "done", so the button seemed to do nothing.
    let rows = json!([{"name": "Demo", "active": true}, {"name": "TR_590TH", "active": false}]);
    assert_eq!(done_message("catalog.list", &rows, "Catalogs"), "Catalogs: 2; the job uses Demo");
    let none_active = json!([{"name": "TR_590TH", "active": false}]);
    assert_eq!(done_message("catalog.list", &none_active, "Catalogs"), "Catalogs: 1");
    assert_eq!(done_message("catalog.list", &json!({}), "Catalogs"), "Catalogs: 0");
    let mut app = FrameApp::new(Session::new());
    app.invoke("catalog.list").unwrap();
    assert!(app.ui.status.starts_with("Catalogs: ") && app.ui.status.contains("the job uses"), "{}", app.ui.status);
}
