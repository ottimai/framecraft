use serde_json::Value;

use super::{CliError, RootArgs, commands, roots_of};

#[test]
fn the_command_list_has_every_command() {
    let text = commands(false, None);
    let all = framecraft_engine::all_commands();
    for c in all.iter() {
        assert!(text.contains(&format!("{}{}  {}", c.id, if c.history { "*" } else { "" }, c.label)), "{}", c.id);
    }
    let v: Value = serde_json::from_str(&commands(true, None)).unwrap();
    assert_eq!(v.as_array().map(Vec::len), Some(all.len()));
    assert!(v[0]["id"].is_string() && v[0]["undoable"].is_boolean());
}

#[test]
fn the_filter_matches_ids_labels_and_params_in_any_case() {
    let v: Value = serde_json::from_str(&commands(true, Some("STYLE.SPLIT"))).unwrap();
    assert!(v.as_array().unwrap().iter().any(|c| c["id"] == "style.split"));
    assert!(v.as_array().unwrap().iter().all(|c| {
        let hay = format!("{} {} {}", c["id"], c["label"], c["params"]).to_lowercase();
        hay.contains("style.split")
    }));
    assert_eq!(commands(false, Some("no command has this text")), "");
    assert_eq!(serde_json::from_str::<Value>(&commands(true, Some("no command has this text"))).unwrap(), Value::Array(vec![]));
}

#[test]
fn roots_are_optional_and_must_exist() {
    let none = RootArgs { automation_read_root: vec![], automation_write_root: vec![] };
    assert!(roots_of(&none).unwrap().is_none());
    let dir = std::env::temp_dir().to_string_lossy().into_owned();
    let some = RootArgs { automation_read_root: vec![], automation_write_root: vec![dir] };
    assert!(roots_of(&some).unwrap().is_some());
    let missing = RootArgs { automation_read_root: vec!["no/such/folder/anywhere".into()], automation_write_root: vec![] };
    assert!(matches!(roots_of(&missing), Err(CliError::Failed(_))));
}

#[test]
fn errors_become_failures() {
    assert_eq!(CliError::from("broke".to_string()), CliError::Failed("broke".into()));
    let e = framecraft_engine::EngineError::NoDocument;
    assert_eq!(CliError::from(e), CliError::Failed(framecraft_engine::EngineError::NoDocument.to_string()));
}
