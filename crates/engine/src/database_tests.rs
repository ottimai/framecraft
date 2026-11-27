//! The Database archives: tables listed and edited record by record in a copy of the demo
//! catalog, the catalog undo history, and the job commands that take values from them.

use serde_json::{Value, json};

use crate::Session;

fn ex(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

fn copy() -> Session {
    let mut s = Session::new();
    ex(&mut s, "catalog.duplicate", json!({"new_id": "mine", "name": "My catalog"}));
    s
}

#[test]
fn every_menu_table_opens_with_its_columns() {
    let mut s = Session::new();
    for t in crate::cmd::database::TABLES {
        let r = ex(&mut s, t.command, json!({}));
        assert_eq!(r["table"], t.key);
        assert_eq!(r["catalog"], "demo");
        assert_eq!(r["editable"], false, "the bundled demo is read-only");
        let cols = r["columns"].as_array().unwrap();
        assert_eq!(cols[0], "code", "{}", t.key);
        for row in r["rows"].as_array().unwrap() {
            assert_eq!(row.as_array().unwrap().len(), cols.len(), "{}", t.key);
        }
    }
    let p = ex(&mut s, "database.profiles", json!({"series": "D70"}));
    assert_eq!(p["series"], "D70");
    assert!(!p["rows"].as_array().unwrap().is_empty());
    assert!(s.execute("database.profiles", &json!({"series": "nope"})).is_err());
    let k = ex(&mut s, "database.estimateConfigs", json!({}));
    let row = &k["rows"][1];
    assert_eq!(row[0], "C-INS");
    assert_eq!(row[10], "E-TRN, E-DSP", "lists of codes read as text");
    let c = ex(&mut s, "database.colours", json!({}));
    let rgb = c["columns"].as_array().unwrap().iter().position(|k| k == "rgb").unwrap();
    assert!(c["rows"].as_array().unwrap().iter().any(|r| r[rgb] == "244, 244, 236"), "a colour's red, green and blue, not a size range");
    let k = ex(&mut s, "database.kits", json!({}));
    assert_eq!(k["rows"][0][2], 6, "a kit's items: how many");
}

#[test]
fn the_demo_is_refused_and_a_copy_is_edited() {
    let mut s = Session::new();
    let err = s.execute("catalog.addRecord", &json!({"catalog": "demo", "table": "panels", "record": {"code": "P30", "thickness": 30}})).unwrap_err();
    assert!(err.to_string().contains("duplicate it first"), "{err}");

    let mut s = copy();
    assert_eq!(s.catalogs.len(), 2);
    assert!(ex(&mut s, "database.panels", json!({"catalog": "mine"}))["editable"].as_bool().unwrap());
    // A new record takes what it leaves out from the table's template.
    ex(&mut s, "catalog.addRecord", json!({"catalog": "mine", "table": "panels", "record": {"code": "P30", "price_m2": 41.5}}));
    let c = s.catalog("mine").unwrap();
    let p = c.panel("P30").unwrap();
    assert_eq!((p.thickness, p.price_m2), (24.0, 41.5));
    // The demo is untouched.
    assert!(s.catalog("demo").unwrap().panel("P30").is_err());
    ex(&mut s, "catalog.setRecord", json!({"catalog": "mine", "table": "panels", "code": "P30", "fields": {"thickness": 32, "code": "P32"}}));
    assert_eq!(s.catalog("mine").unwrap().panel("P32").unwrap().thickness, 32.0);
    ex(&mut s, "catalog.deleteRecord", json!({"catalog": "mine", "table": "panels", "code": "P32"}));
    assert!(s.catalog("mine").unwrap().panel("P32").is_err());
    // Profiles live in a series.
    ex(&mut s, "catalog.setRecord", json!({"catalog": "mine", "table": "profiles", "series": "D70", "code": "D70-100", "fields": {"price_m": 99}}));
    let c = s.catalog("mine").unwrap();
    let price = c.series.iter().flat_map(|x| &x.profiles).find(|p| p.code == "D70-100").map(|p| p.price_m);
    assert_eq!(price, Some(99.0));
}

#[test]
fn an_edit_that_breaks_the_catalog_is_refused() {
    let mut s = copy();
    let before = s.catalog("mine").unwrap();
    for (id, p) in [
        ("catalog.addRecord", json!({"catalog": "mine", "table": "panels", "record": {"code": "P24"}})),
        ("catalog.addRecord", json!({"catalog": "mine", "table": "panels", "record": {"code": "  "}})),
        ("catalog.addRecord", json!({"catalog": "mine", "table": "panels", "record": {"code": "P9", "colour": 1}})),
        ("catalog.setRecord", json!({"catalog": "mine", "table": "panels", "code": "P24", "fields": {"thickness": -5}})),
        ("catalog.setRecord", json!({"catalog": "mine", "table": "labour", "code": "L-CUT", "fields": {"phase": "lunch"}})),
        ("catalog.setRecord", json!({"catalog": "mine", "table": "kits", "code": "K-TT", "fields": {"items": [{"accessory": "nope", "qty": 1}]}})),
        ("catalog.setRecord", json!({"catalog": "mine", "table": "estimate_configs", "code": "C-INS", "fields": {"code": "C-STD"}})),
        ("catalog.setRecord", json!({"catalog": "mine", "table": "panels", "code": "nope", "fields": {}})),
        ("catalog.deleteRecord", json!({"catalog": "mine", "table": "accessories", "code": "A-TTG"})),
        ("catalog.deleteRecord", json!({"catalog": "mine", "table": "nope", "code": "A-TTG"})),
    ] {
        assert!(s.execute(id, &p).is_err(), "{id} {p}");
        assert!(std::sync::Arc::ptr_eq(&before, &s.catalog("mine").unwrap()), "{id} {p} changed the catalog");
    }
}

#[test]
fn catalog_edits_undo_and_redo() {
    let mut s = copy();
    ex(&mut s, "catalog.setRecord", json!({"catalog": "mine", "table": "treatments", "code": "T-PWD", "fields": {"price_kg": 0.9}}));
    let rate = |s: &mut Session| s.catalog("mine").unwrap().treatment("T-PWD").unwrap().price_kg;
    assert_eq!(rate(&mut s), 0.9);
    // The job's undo history is not where catalog edits go.
    assert_eq!(s.undo_depth(), (0, 0));
    ex(&mut s, "catalog.undo", json!({}));
    assert_eq!(rate(&mut s), 0.4);
    ex(&mut s, "catalog.redo", json!({}));
    assert_eq!(rate(&mut s), 0.9);
    ex(&mut s, "catalog.undo", json!({}));
    ex(&mut s, "catalog.undo", json!({}));
    assert!(s.catalog("mine").is_err(), "the duplicate is undone too");
    assert!(s.execute("catalog.undo", &json!({})).is_err());
    ex(&mut s, "catalog.redo", json!({}));
    assert!(s.catalog("mine").is_ok());
    // A new edit drops what was undone.
    ex(&mut s, "catalog.deleteRecord", json!({"catalog": "mine", "table": "treatments", "code": "T-ANO"}));
    assert!(s.execute("catalog.redo", &json!({})).is_err());
}

#[test]
fn duplicating_needs_a_new_id() {
    let mut s = copy();
    assert!(s.execute("catalog.duplicate", &json!({"new_id": "mine"})).is_err());
    assert!(s.execute("catalog.duplicate", &json!({"new_id": "demo"})).is_err());
    assert!(s.execute("catalog.duplicate", &json!({"new_id": ""})).is_err());
    let r = ex(&mut s, "catalog.duplicate", json!({"id": "mine", "new_id": "mine2"}));
    assert_eq!(r["name"], "My catalog (copy)");
}

#[test]
fn an_estimate_configuration_sets_the_job_pricing() {
    let mut s = Session::new();
    ex(&mut s, "position.add", json!({"width": 1200, "height": 1400}));
    let r = ex(&mut s, "job.applyEstimateConfig", json!({"code": "C-INS"}));
    assert_eq!(r["expenses"], json!(["E-TRN", "E-DSP"]));
    let pr = s.job().unwrap().pricing;
    assert_eq!((pr.general_pct, pr.profit_pct, pr.vat_pct), (18.0, 25.0, 10.0));
    assert_eq!((pr.rates.cutting, pr.rates.assembly, pr.rates.installation), (28.0, 52.0, 38.0));
    assert_eq!(s.job().unwrap().expenses, ["E-TRN", "E-DSP"]);
    assert_eq!(s.undo_labels(1), ["Apply estimate configuration"]);
    let est = ex(&mut s, "calc.estimate", json!({}));
    assert!(est.to_string().contains("expenses"), "{est}");
    ex(&mut s, "job.setExpenses", json!({"codes": "E-TRN"}));
    assert_eq!(s.job().unwrap().expenses, ["E-TRN"]);
    ex(&mut s, "job.setExpenses", json!({"codes": []}));
    assert!(s.job().unwrap().expenses.is_empty());
    assert!(s.execute("job.setExpenses", &json!({"codes": ["nope"]})).is_err());
    assert!(s.execute("job.applyEstimateConfig", &json!({"code": "nope"})).is_err());
}

#[test]
fn ce_setup_and_options_are_kept_by_the_session() {
    let mut s = Session::new();
    ex(&mut s, "ce.setup", json!({"manufacturer": "Synthetic Windows Ltd", "dop_prefix": "DoP", "next_dop": 12}));
    ex(&mut s, "ce.setup", json!({"address": "1 Example Road"}));
    assert_eq!(s.ce.manufacturer, "Synthetic Windows Ltd");
    assert_eq!((s.ce.address.as_str(), s.ce.next_dop), ("1 Example Road", 12));
    assert!(s.execute("ce.setup", &json!({"manufacturer": "a\u{0}b"})).is_err());

    ex(&mut s, "catalog.duplicate", json!({"new_id": "mine"}));
    let r = ex(&mut s, "app.options", json!({"theme": "dark", "catalog": "mine"}));
    assert_eq!((r["theme"].as_str(), r["catalog"].as_str()), (Some("dark"), Some("mine")));
    let uid = ex(&mut s, "file.new", json!({}));
    assert!(uid["uid"].is_u64());
    assert_eq!(s.doc().unwrap().catalog.id, "mine", "new jobs start on the chosen catalog");
    assert!(s.execute("app.options", &json!({"theme": "purple"})).is_err());
    assert!(s.execute("app.options", &json!({"catalog": "nope"})).is_err());
    ex(&mut s, "app.options", json!({"catalog": ""}));
    assert_eq!(s.options.catalog, None);
}

#[test]
fn a_price_list_prices_each_size_like_an_estimate() {
    let mut s = copy();
    ex(&mut s, "catalog.use", json!({"id": "mine"}));
    let id = ex(&mut s, "position.add", json!({"width": 1200, "height": 1400}))["id"].clone();
    let one = ex(&mut s, "calc.calculate", json!({}))["positions"][0]["unitPrice"].as_f64().unwrap();
    let depth = s.undo_depth();
    let r = ex(
        &mut s,
        "catalog.createPriceList",
        json!({"code": "PL1", "id": id, "widths": "1000-1400/200", "heights": [1400, "1200 mm"], "customer": "Rossi", "discount_pct": 10}),
    );
    assert_eq!(r["replaced"], false);
    assert_eq!(r["widths"], json!([1000.0, 1200.0, 1400.0]));
    assert_eq!(r["heights"], json!([1200.0, 1400.0]), "sorted");
    let c = s.catalog("mine").unwrap();
    let l = &c.price_lists[0];
    assert_eq!((l.code.as_str(), l.customer.as_str()), ("PL1", "Rossi"));
    // The size the position has costs what the estimate says; bigger costs more.
    let at = l.prices[1][1];
    assert!((at - one).abs() < 0.01, "{at} vs {one}");
    assert!(l.prices[1][2] > at && l.prices[0][1] < at);
    assert!((l.net(1200.0, 1400.0).unwrap() - at * 0.9).abs() < 1e-9);
    assert_eq!(l.net(1300.0, 1400.0), None);
    assert!(l.source.starts_with("position 01 (1200 × 1400 mm): series D70"), "{}", l.source);
    // The note is written in the interface language.
    framecraft_i18n::scoped(framecraft_i18n::Lang::It, || {
        let mut s = s.clone();
        ex(&mut s, "catalog.createPriceList", json!({"code": "PL2", "widths": [800], "heights": [900]}));
        let c = s.catalog("mine").unwrap();
        let l = c.price_lists.iter().find(|l| l.code == "PL2").unwrap();
        assert!(l.source.starts_with("posizione 01 (1200 × 1400 mm): serie D70, colore RAL9010, vetro G24"), "{}", l.source);
    });
    // The job is untouched; the same code prices it again.
    assert_eq!(s.job().unwrap().positions.len(), 1);
    assert_eq!(s.undo_depth(), depth, "the job's history is not touched");
    assert_eq!(ex(&mut s, "catalog.createPriceList", json!({"code": "PL1", "widths": [800], "heights": [900]}))["replaced"], true);
    assert_eq!(s.catalog("mine").unwrap().price_lists[0].widths, vec![800.0]);
    ex(&mut s, "catalog.undo", json!({}));
    assert_eq!(s.catalog("mine").unwrap().price_lists[0].widths.len(), 3);
    let t = ex(&mut s, "catalog.priceLists", json!({}));
    assert_eq!(t["table"], "price_lists");
    assert_eq!(t["rows"][0][0], "PL1");
    assert_eq!(t["rows"][0][5], "1000–1400 (3)");
    assert_eq!(t["rows"][0][6], "1200–1400 (2)");
}

#[test]
fn a_price_list_needs_sizes_a_position_and_an_editable_catalog() {
    let mut s = Session::new();
    ex(&mut s, "position.add", json!({"width": 1200, "height": 1400}));
    let err = s.execute("catalog.createPriceList", &json!({"code": "PL", "widths": [1000], "heights": [1000]})).unwrap_err();
    assert!(err.to_string().contains("duplicate it first"), "{err}");
    let mut s = copy();
    assert!(
        s.execute("catalog.createPriceList", &json!({"code": "PL", "catalog": "mine", "widths": [1000], "heights": [1000]})).is_err(),
        "no position"
    );
    ex(&mut s, "position.add", json!({"width": 1200, "height": 1400}));
    for p in [
        json!({"code": "", "widths": [1000], "heights": [1000]}),
        json!({"code": "PL", "heights": [1000]}),
        json!({"code": "PL", "widths": "", "heights": [1000]}),
        json!({"code": "PL", "widths": "abc", "heights": [1000]}),
        json!({"code": "PL", "widths": "1000-600/100", "heights": [1000]}),
        json!({"code": "PL", "widths": "100-9000/1", "heights": [1000]}),
        json!({"code": "PL", "widths": [0], "heights": [1000]}),
        json!({"code": "PL", "widths": [1e12], "heights": [1000]}),
        json!({"code": "PL", "widths": {"a": 1}, "heights": [1000]}),
        json!({"code": "PL", "widths": [1000], "heights": [1000], "discount_pct": 120}),
        json!({"code": "PL", "widths": [1000], "heights": [1000], "catalog": "nope"}),
    ] {
        let mut p = p;
        if p.get("catalog").is_none() {
            p["catalog"] = json!("mine");
        }
        assert!(s.execute("catalog.createPriceList", &p).is_err(), "{p}");
    }
    assert!(s.catalog("mine").unwrap().price_lists.is_empty());
}

/// An edit refused because it names a record that isn't there reads in Italian whole, kind
/// included, for every kind of record the catalog can say is missing.
#[test]
fn a_missing_record_reads_in_italian_for_every_kind() {
    let source = include_str!("../../catalog/src/lib.rs");
    let kinds: Vec<&str> = source.split("kind: \"").skip(1).filter_map(|rest| rest.split('"').next()).collect();
    assert!(kinds.len() >= 10, "{kinds:?}");
    for kind in kinds {
        let en = framecraft_catalog::CatalogError::Missing { kind, code: "C1".into() }.to_string();
        let it = framecraft_i18n::message_in(framecraft_i18n::Lang::It, &en);
        assert!(it.ends_with(" `C1` non è nel catalogo") && !it.starts_with(kind), "{kind}: {it}");
    }
    let mut s = copy();
    // The window shows a refused edit's reason, translated (`ui-egui::errors`).
    let e = s.execute("catalog.addRecord", &json!({"catalog": "mine", "table": "glass_thermal", "record": {"code": "NONE", "ug": 1.1}})).unwrap_err();
    let crate::EngineError::BadParams { msg, .. } = e else { panic!("{e}") };
    assert_eq!(framecraft_i18n::message_in(framecraft_i18n::Lang::It, &msg), "il vetro o pannello `NONE` non è nel catalogo");
}
