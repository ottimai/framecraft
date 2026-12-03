use framecraft_doc::Opening;
use framecraft_engine::{Session, all_commands, param_names};
use serde_json::json;

use super::*;

/// A session with one 1200 × 1400 item, selected.
fn with_item() -> (Session, u64) {
    let mut s = Session::new();
    let v = s.execute("position.add", &json!({"width": 1200, "height": 1400})).unwrap();
    let id = v["id"].as_u64().unwrap();
    (s, id)
}

#[test]
fn new_item_form_sends_the_required_sizes() {
    let s = Session::new();
    let form = Form::for_command("position.add", &s).unwrap();
    let names: Vec<_> = form.fields.iter().map(|f| f.name).collect();
    assert_eq!(names, ["width", "height", "qty", "series", "colour", "glass", "description"]);
    assert_eq!(form.target, None);
    assert_eq!(form.params().unwrap(), json!({"width": 1200, "height": 1400}));
}

#[test]
fn changed_optional_fields_are_sent_and_bad_numbers_refused() {
    let s = Session::new();
    let mut form = Form::for_command("position.add", &s).unwrap();
    form.field_mut("qty").unwrap().value = "3".into();
    form.field_mut("width").unwrap().value = "1 250,5".into();
    let e = form.params().unwrap_err();
    assert!(e.contains("Width"), "{e}");
    form.field_mut("width").unwrap().value = "1250,5".into();
    assert_eq!(form.params().unwrap(), json!({"width": 1250.5, "height": 1400, "qty": 3}));
    form.field_mut("height").unwrap().value = String::new();
    assert!(form.params().unwrap_err().contains("Height"));
}

#[test]
fn style_forms_act_on_the_selected_item_and_cell() {
    let (mut s, id) = with_item();
    s.execute("style.split", &json!({"direction": "vertical"})).unwrap();
    s.execute("position.select", &json!({"id": id, "cell": "1"})).unwrap();
    let form = Form::for_command("style.setOpening", &s).unwrap();
    assert_eq!(form.target, Some(id));
    assert_eq!(form.cell.as_deref(), Some("1"));
    let opening = &form.fields[0];
    assert_eq!(opening.name, "opening");
    assert_eq!(opening.value, "fixed");
    let Kind::Choice(options) = &opening.kind else { panic!("{:?}", opening.kind) };
    let values: Vec<_> = options.iter().map(|(v, _)| v.as_str()).collect();
    assert_eq!(values, Opening::NAMES);
    assert!(options.iter().all(|(v, l)| l != v), "every opening has a label: {options:?}");
    assert_eq!(form.params().unwrap(), json!({"id": id, "cell": "1", "opening": "fixed"}));
}

/// The leaves-meeting form opens on either leaf with how they meet now and the leaf opening first,
/// each choice labelled.
#[test]
fn the_meeting_form_opens_with_the_current_meeting() {
    let (mut s, id) = with_item();
    s.execute("style.split", &json!({"direction": "vertical"})).unwrap();
    for (cell, opening) in [("0", "casement_left"), ("1", "casement_right")] {
        s.execute("style.setOpening", &json!({"id": id, "cell": cell, "opening": opening})).unwrap();
    }
    let values = |s: &Session| {
        let form = Form::for_command("style.setMeeting", s).unwrap();
        for f in &form.fields {
            let Kind::Choice(options) = &f.kind else { panic!("{}: {:?}", f.name, f.kind) };
            assert!(options.iter().all(|(v, l)| !l.is_empty() && l != v), "{options:?}");
        }
        form.fields.iter().map(|f| (f.name, f.value.clone())).collect::<Vec<_>>()
    };
    assert_eq!(values(&s), [("meeting", "none".to_string()), ("main", "right".to_string())]);
    s.execute("style.setMeeting", &json!({"id": id, "cell": "1", "meeting": "rebated", "main": "left"})).unwrap();
    // On the split itself or on either of its leaves.
    for cell in ["", "0", "1"] {
        s.execute("position.select", &json!({"id": id, "cell": cell})).unwrap();
        assert_eq!(values(&s), [("meeting", "rebated".to_string()), ("main", "left".to_string())], "{cell:?}");
    }
    assert_eq!(label("meeting"), tr("Meeting"));
    assert_eq!(choice_label("cover", "a cover strip on the second leaf"), tr("Cover strip, no mullion"));
}

#[test]
fn define_profiles_form_offers_the_series_profiles_for_the_selected_piece() {
    let (mut s, id) = with_item();
    let form = |s: &Session| Form::for_command("style.defineProfiles", s).unwrap();
    let value = |f: &Form, name: &str| f.fields.iter().find(|x| x.name == name).unwrap().value.clone();
    // The whole fixed window: the frame, on the series' default. The item and cell come from the
    // selection.
    let f = form(&s);
    let names: Vec<_> = f.fields.iter().map(|x| x.name).collect();
    assert_eq!(names, ["piece", "side", "divider", "profile"]);
    assert_eq!((value(&f, "piece"), value(&f, "profile")), ("frame".to_string(), String::new()));
    let Kind::Choice(profiles) = &f.fields[3].kind else { panic!("{:?}", f.fields[3].kind) };
    assert_eq!(profiles[0], (String::new(), format!("({})", tr("the series' default"))));
    let threshold = profiles.iter().find(|(v, _)| v == "D70-500").unwrap();
    assert!(threshold.1.starts_with("D70-500") && threshold.1.ends_with(&format!("({})", tr("Threshold"))), "{threshold:?}");
    let Kind::Choice(sides) = &f.fields[1].kind else { panic!("{:?}", f.fields[1].kind) };
    let sides: Vec<_> = sides.iter().map(|(v, _)| v.as_str()).collect();
    assert_eq!(sides, ["", "top", "right", "bottom", "left"]);
    assert!(matches!(f.fields[2].kind, Kind::Number));
    // Nothing but the piece and profile goes unless changed: every side.
    assert_eq!(f.params().unwrap(), json!({"id": id, "cell": "", "piece": "frame", "profile": ""}));
    // A split's dividers, then a sash with a code chosen for every side.
    s.execute("style.addMullion", &json!({"id": id})).unwrap();
    s.execute("position.select", &json!({"id": id, "cell": ""})).unwrap();
    assert_eq!(value(&form(&s), "piece"), "divider");
    s.execute("style.defineProfiles", &json!({"id": id, "piece": "divider", "profile": "D70-350"})).unwrap();
    assert_eq!(value(&form(&s), "profile"), "D70-350");
    s.execute("style.setOpening", &json!({"id": id, "cell": "1", "opening": "casement_left"})).unwrap();
    s.execute("position.select", &json!({"id": id, "cell": "1"})).unwrap();
    s.execute("style.defineProfiles", &json!({"id": id, "piece": "sash", "profile": "D70-400"})).unwrap();
    assert_eq!((value(&form(&s), "piece"), value(&form(&s), "profile")), ("sash".to_string(), "D70-400".to_string()));
    // One side apart: no single code to start on.
    s.execute("style.defineProfiles", &json!({"id": id, "piece": "sash", "side": "top", "profile": "D70-200"})).unwrap();
    assert_eq!(value(&form(&s), "profile"), "");
    assert_eq!((label("piece"), label("side"), label("profile")), (tr("Piece"), tr("Side"), tr("Profile")));
}

#[test]
fn edit_forms_open_with_the_current_values() {
    let (s, _) = with_item();
    let form = Form::for_command("style.resize", &s).unwrap();
    let values: Vec<_> = form.fields.iter().map(|f| (f.name, f.value.as_str())).collect();
    assert_eq!(values, [("width", "1200"), ("height", "1400")]);
    // Nothing changed: only the target goes.
    assert_eq!(form.params().unwrap().as_object().unwrap().len(), 1);
    let job = Form::for_command("job.set", &s).unwrap();
    assert_eq!(job.fields.iter().find(|f| f.name == "code").unwrap().value, s.job().unwrap().code);
    let new = Form::for_command("file.new", &s).unwrap();
    assert_eq!(new.fields[0].value, s.next_job_code());
}

#[test]
fn commands_without_input_run_directly() {
    let (s, _) = with_item();
    for id in ["calc.calculate", "style.merge", "style.addMullion", "file.save", "edit.undo", "position.nope"] {
        assert!(Form::for_command(id, &s).is_none(), "{id}");
    }
    // Closing a job without changes asks nothing.
    assert!(Form::for_command("file.close", &Session::new()).is_none());
}

#[test]
fn closing_a_changed_job_asks_whether_to_discard() {
    let (s, _) = with_item();
    let form = Form::for_command("file.close", &s).unwrap();
    assert_eq!(form.fields.len(), 1);
    assert_eq!(form.fields[0].kind, Kind::Switch);
    assert_eq!(form.params().unwrap(), json!({}));
}

#[test]
fn paths_printouts_and_choices_come_from_the_docs() {
    let (s, _) = with_item();
    let pdf = Form::for_command("export.pdf", &s).unwrap();
    assert_eq!(pdf.fields[0].kind, Kind::Path { save: true, extensions: vec!["pdf"], folder: false });
    let Kind::Set(printouts) = &pdf.fields[1].kind else { panic!() };
    assert_eq!(printouts.len(), 5);
    assert_eq!(pdf.params().unwrap_err(), format!("{}: {}", label("path"), tr("this is required")));
    let import = Form::for_command("catalog.import", &s).unwrap();
    assert_eq!(import.fields[0].kind, Kind::Path { save: false, extensions: vec!["fpz", "toml"], folder: false });
    assert_eq!(import.fields[1].kind, Kind::Text);
    // DXF drawings: a file or a whole folder (a USB stick's), into a catalog and series named.
    let dxf = Form::for_command("catalog.importDxf", &s).unwrap();
    let kind = |name: &str| dxf.fields.iter().find(|f| f.name == name).map(|f| f.kind.clone()).unwrap();
    assert_eq!(kind("path"), Kind::Path { save: false, extensions: vec!["dxf"], folder: true });
    assert_eq!((kind("catalog"), kind("series")), (Kind::Text, Kind::Text));
    assert_eq!((kind("turned"), kind("replace")), (Kind::Switch, Kind::Switch));
    assert!(matches!(kind("role"), Kind::Choice(ref c) if c.iter().any(|(v, _)| v == "bottom_rail")));
    let status = Form::for_command("job.setStatus", &s).unwrap();
    let Kind::Choice(options) = &status.fields[0].kind else { panic!() };
    assert_eq!(options.len(), 5);
    let split = Form::for_command("style.split", &s).unwrap();
    let Kind::Choice(dirs) = &split.fields[0].kind else { panic!() };
    assert_eq!(dirs.iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>(), ["vertical", "horizontal"]);
}

/// Every command's form opens on a job with a selected item, with a label for each field and
/// starting values of the right kind.
#[test]
fn every_form_opens_with_labelled_fields() {
    let (s, _) = with_item();
    for spec in all_commands() {
        let Some(form) = Form::for_command(spec.id, &s) else { continue };
        for f in &form.fields {
            assert_ne!(label(f.name), f.name, "{}: {} has no label", spec.id, f.name);
            match &f.kind {
                Kind::Number => assert!(f.value.is_empty() || f.value.parse::<f64>().is_ok(), "{}: {} = {}", spec.id, f.name, f.value),
                Kind::Choice(options) => assert!(options.iter().any(|(v, _)| *v == f.value), "{}: {}", spec.id, f.name),
                Kind::Switch => assert!(f.value == "true" || f.value == "false", "{}: {} = {}", spec.id, f.name, f.value),
                _ => {}
            }
        }
    }
}

/// The name lists only hold parameters some command takes.
#[test]
fn number_and_switch_names_are_parameters() {
    for name in NUMBERS.iter().chain(SWITCHES) {
        assert!(all_commands().iter().any(|c| param_names(c.id).unwrap_or_default().contains(name)), "{name}");
    }
    for id in FORM_FIRST {
        assert!(find_command(id).is_some(), "{id}");
    }
}

#[test]
fn notes_parse() {
    assert_eq!(extensions("a .fpz profile archive or a FrameCraft catalog .toml"), ["fpz", "toml"]);
    assert_eq!(extensions(".framecraft is added when the name has no extension"), ["framecraft"]);
    assert_eq!(list_of("a list of a|b-c|d; default: all"), ["a", "b-c", "d"]);
    assert_eq!(choices_of("estimate|order"), Some(vec![("estimate", ""), ("order", "")]));
    assert_eq!(choices_of("mm"), None);
    assert_eq!(choices_of("elevation | 3d: in 3D"), Some(vec![("elevation", ""), ("3d", "in 3D")]));
    assert_eq!(choices_of("0|90|180"), None);
    assert_eq!(choices_of("a list of x|y"), None);
    assert_eq!(empty_label("\"\": the series' default"), "(the series' default)");
    assert_eq!(unit("YYYY-MM-DD, \"\" for none"), "YYYY-MM-DD");
    assert_eq!(number("12"), Some(json!(12)));
    assert_eq!(number("0,5"), Some(json!(0.5)));
    assert_eq!(number("1e999"), None);
}

#[test]
fn ok_runs_the_command_and_errors_keep_the_form() {
    let mut app = FrameApp::new(Session::new());
    app.invoke("position.add").unwrap();
    assert!(app.form.is_some());
    app.form.as_mut().unwrap().field_mut("width").unwrap().value = "-5".into();
    submit(&mut app);
    let form = app.form.as_ref().expect("a refused size keeps the form open");
    assert!(form.error.is_some());
    app.form.as_mut().unwrap().field_mut("width").unwrap().value = "900".into();
    submit(&mut app);
    assert!(app.form.is_none(), "{:?}", app.form.as_ref().and_then(|f| f.error.clone()));
    assert_eq!(app.session.job().unwrap().positions.len(), 1);
    assert_eq!(app.session.job().unwrap().positions[0].style.width, 900.0);
}

/// The customer offer's setup opens on what is set: the theme from the six, the parts as
/// switches, the texts over several lines and the pictures with a file picker. OK sends only what
/// changed, and the session keeps it.
#[test]
fn the_offer_setup_form_opens_on_the_setup_and_sends_what_changed() {
    let mut s = Session::new();
    s.execute("offer.setup", &json!({"theme": "violet", "company": "Synthetic Windows Ltd", "about": true})).unwrap();
    let mut form = Form::for_command("offer.setup", &s).unwrap();
    let get = |form: &Form, name: &str| form.fields.iter().find(|f| f.name == name).cloned().unwrap();
    let theme = get(&form, "theme");
    let Kind::Choice(themes) = &theme.kind else { panic!("{:?}", theme.kind) };
    assert_eq!(themes.len(), 6);
    assert_eq!(theme.value, "violet");
    assert_eq!((get(&form, "company").value.as_str(), get(&form, "about").value.as_str()), ("Synthetic Windows Ltd", "true"));
    assert_eq!(get(&form, "back_cover").kind, Kind::Switch);
    assert_eq!(get(&form, "letter_text").kind, Kind::LongText);
    assert_eq!(get(&form, "address").kind, Kind::LongText);
    assert!(
        matches!(get(&form, "logo").kind, Kind::Path { save: false, ref extensions, .. } if extensions.contains(&"png") && extensions.contains(&"jpg"))
    );
    assert_eq!(form.params().unwrap(), json!({}), "nothing changed");

    form.field_mut("letter_text").unwrap().value = "Dear customer,\n\nhere is our offer.\n".into();
    form.field_mut("terms").unwrap().value = "true".into();
    form.field_mut("theme").unwrap().value = "orange".into();
    let p = form.params().unwrap();
    assert_eq!(p, json!({"theme": "orange", "letter_text": "Dear customer,\n\nhere is our offer.", "terms": true}));
    s.execute("offer.setup", &p).unwrap();
    assert_eq!((s.offer.theme.as_str(), s.offer.terms), ("orange", true));
    assert_eq!(s.offer.letter_text, "Dear customer,\n\nhere is our offer.");
    // The CE marking form keeps its one-line address.
    let ce = Form::for_command("ce.setup", &s).unwrap();
    assert_eq!(get(&ce, "address").kind, Kind::Text);
}
