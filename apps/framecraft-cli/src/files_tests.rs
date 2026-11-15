use std::path::PathBuf;
use std::process::ExitCode;

use framecraft_engine::Session;
use serde_json::{Value, json};

use super::{Picture, job_summary, open, parse_script, picture_params, plain, run_script, run_steps, summary_text};
use crate::CliError;

/// A fresh folder for one test.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("framecraft-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn p(&self, rel: &str) -> String {
        self.0.join(rel).to_string_lossy().into_owned()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A saved job with a two-light window (a fixed light and a left casement) and a door-sized item.
fn saved_job(dir: &Dir) -> String {
    let mut s = Session::new();
    s.execute("job.setCustomer", &json!({"name": "Synthetic Customer", "city": "Testville"})).unwrap();
    s.execute("position.add", &json!({"width": 1200, "height": 1400})).unwrap();
    s.execute("style.split", &json!({"direction": "vertical"})).unwrap();
    s.execute("style.setOpening", &json!({"cell": "1", "opening": "casement_left"})).unwrap();
    s.execute("position.add", &json!({"width": 900, "height": 2100, "qty": 2})).unwrap();
    let path = dir.p("job.framecraft");
    s.execute("file.saveAs", &json!({"path": path})).unwrap();
    path
}

fn steps(text: &str) -> Vec<(String, Value, Option<String>)> {
    parse_script(text).unwrap().into_iter().map(|s| (s.command, s.params, s.name)).collect()
}

#[test]
fn scripts_come_in_four_shapes() {
    let one = vec![("position.add".to_string(), json!({"width": 1, "height": 2}), None)];
    assert_eq!(steps(r#"[{"command": "position.add", "params": {"width": 1, "height": 2}}]"#), one);
    assert_eq!(steps(r#"{"commands": [{"command": "position.add", "params": {"width": 1, "height": 2}}]}"#), one);
    assert_eq!(steps(r#"{"command": "position.add", "params": {"width": 1, "height": 2}}"#), one);
    let lines = "// a window\n\n{\"command\": \"position.add\", \"params\": {\"width\": 1, \"height\": 2}}\n  // done\n{\"command\": \"calc.calculate\", \"as\": \"bom\"}\n";
    let got = steps(lines);
    assert_eq!(got.len(), 2);
    assert_eq!(got[0], one[0]);
    assert_eq!(got[1], ("calc.calculate".to_string(), json!({}), Some("bom".to_string())));
    assert!(steps("[]").is_empty());
    assert!(steps("").is_empty());
}

#[test]
fn bad_scripts_say_where() {
    let err = |text: &str| parse_script(text).unwrap_err();
    assert!(err("42").contains("array"), "{}", err("42"));
    assert!(err(r#"{"commands": 3}"#).contains("`commands`"));
    assert!(err(r#"[{"params": {}}]"#).contains("step 0"));
    assert!(err(r#"[{"command": 7}]"#).contains("`command`"));
    let e = err(r#"[{"command": "a"}, {"command": "b", "args": {}}]"#);
    assert!(e.contains("step 1") && e.contains("`args`"), "{e}");
    assert!(err(r#"[{"command": "a", "params": [1]}]"#).contains("`params` must be an object"));
    assert!(err(r#"[{"command": "a", "as": ""}]"#).contains("`as`"));
    let e = err("{\"command\": \"a\"}\n{not json\n");
    assert!(e.starts_with("line 2:"), "{e}");
}

#[test]
fn a_script_runs_as_one_step_and_refers_back() {
    let mut s = Session::new();
    let script = parse_script(
        r#"[{"command": "position.add", "params": {"width": 1200, "height": 1400}, "as": "w"},
            {"command": "style.split", "params": {"id": {"$ref": "w"}, "direction": "vertical"}},
            {"command": "position.info", "params": {"id": {"$step": 0, "field": "id"}}}]"#,
    )
    .unwrap();
    let run = run_steps(&mut s, "run test", &script).unwrap();
    assert!(run.ok, "{:?}", run.lines);
    assert_eq!(run.lines.len(), 3);
    assert_eq!(run.lines[2]["command"], "position.info");
    assert_eq!(run.lines[2]["ok"], true);
    assert_eq!(s.job().unwrap().positions.len(), 1);
    // The whole script is one undo step.
    s.execute("edit.undo", &json!({})).unwrap();
    assert!(s.job().unwrap().positions.is_empty());
}

#[test]
fn a_failing_step_rolls_the_script_back() {
    let mut s = Session::new();
    let script = parse_script(
        "{\"command\": \"position.add\", \"params\": {\"width\": 1200, \"height\": 1400}}\n\
         {\"command\": \"position.add\", \"params\": {\"width\": -5, \"height\": 1400}}\n",
    )
    .unwrap();
    let run = run_steps(&mut s, "run test", &script).unwrap();
    assert!(!run.ok);
    assert_eq!(run.lines.len(), 1, "no line reports work that was rolled back");
    let line = &run.lines[0];
    assert_eq!((line["step"].clone(), line["command"].clone(), line["ok"].clone()), (json!(1), json!("position.add"), json!(false)));
    assert_eq!(line["rolledBack"], true);
    assert!(s.job().unwrap().positions.is_empty());
    // Duplicate names fail before anything runs.
    let twice = parse_script(r#"[{"command": "job.info", "as": "a"}, {"command": "job.info", "as": "a"}]"#).unwrap();
    assert!(matches!(run_steps(&mut s, "run", &twice), Err(CliError::Failed(_))));
}

#[test]
fn scripts_never_leave_dialog_requests() {
    let mut s = Session::new();
    let script = parse_script(r#"[{"command": "file.open"}]"#).unwrap();
    let _ = run_steps(&mut s, "run", &script);
    assert!(s.ui_requests.is_empty());
}

#[test]
fn run_script_reads_runs_and_saves() {
    let dir = Dir::new("run");
    let script = dir.p("s.jsonl");
    std::fs::write(&script, "{\"command\": \"position.add\", \"params\": {\"width\": 800, \"height\": 600}}\n").unwrap();
    let out = dir.p("out.framecraft");
    assert_eq!(run_script(&script, None, Some(&out)), Ok(ExitCode::SUCCESS));
    let mut s = open(&out).unwrap();
    let v = job_summary(&mut s).unwrap();
    assert_eq!(v["positions"], 1);
    assert_eq!((v["items"][0]["width"].clone(), v["items"][0]["height"].clone()), (json!(800.0), json!(600.0)));
    // Again, onto the saved job.
    let again = dir.p("again.framecraft");
    assert_eq!(run_script(&script, Some(&out), Some(&again)), Ok(ExitCode::SUCCESS));
    assert_eq!(job_summary(&mut open(&again).unwrap()).unwrap()["positions"], 2);
    // A failing script exits 1 and saves nothing.
    std::fs::write(&script, "[{\"command\": \"position.delete\", \"params\": {\"id\": 999}}]").unwrap();
    let none = dir.p("none.framecraft");
    assert_eq!(run_script(&script, None, Some(&none)), Ok(ExitCode::from(1)));
    assert!(!std::path::Path::new(&none).exists());
    // Scripts that are missing, not UTF-8 or not JSON.
    assert!(matches!(run_script(&dir.p("missing.json"), None, None), Err(CliError::Failed(_))));
    std::fs::write(&script, [0xff, 0xfe, 0x00]).unwrap();
    assert!(matches!(run_script(&script, None, None), Err(CliError::Failed(m)) if m.contains("UTF-8")));
}

#[test]
fn info_lists_the_items() {
    let dir = Dir::new("info");
    let path = saved_job(&dir);
    let mut s = open(&path).unwrap();
    let v = job_summary(&mut s).unwrap();
    assert_eq!((v["positions"].clone(), v["pieces"].clone()), (json!(2), json!(3)));
    assert_eq!(v["customer"]["name"], "Synthetic Customer");
    let text = summary_text(&v);
    assert!(text.contains("Customer: Synthetic Customer"), "{text}");
    assert!(text.contains("2 items, 3 pieces"), "{text}");
    assert!(text.contains("1200 × 1400 mm  × 1"), "{text}");
    assert!(text.contains("900 × 2100 mm  × 2"), "{text}");
    match open(&dir.p("missing.framecraft")) {
        Err(CliError::Failed(m)) => assert!(m.starts_with("can't open "), "{m}"),
        _ => panic!("opened a missing job"),
    }
}

#[test]
fn job_text_cannot_drive_the_terminal() {
    assert_eq!(plain("a\x1b[2Jb\nc"), "a\\u{1b}[2Jb\\nc");
    let v = json!({"code": "J\x07", "status": "new", "catalog": "demo70", "customer": {"name": "\x1b]0;x\x07"}, "positions": 0, "pieces": 0, "items": []});
    let text = summary_text(&v);
    assert!(!text.contains('\x1b') && !text.contains('\x07'), "{text:?}");
}

#[test]
fn export_writes_the_pdf_and_the_png() {
    let dir = Dir::new("export");
    let path = saved_job(&dir);
    let pdf = dir.p("job.pdf");
    let png = dir.p("w.png");
    let picture = Picture { position: None, width: Some(400), height: Some(300), scale: None, dimensions: true };
    assert_eq!(super::export(&path, Some(&pdf), &[], None, Some(&png), &picture), Ok(ExitCode::SUCCESS));
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    assert!(std::fs::read(&png).unwrap().starts_with(b"\x89PNG"));
    let only = dir.p("cuts.pdf");
    assert_eq!(super::export(&path, Some(&only), &["cutting-list".into()], Some("it"), None, &picture), Ok(ExitCode::SUCCESS));
    assert!(std::fs::metadata(&only).unwrap().len() < std::fs::metadata(&pdf).unwrap().len());
    assert!(matches!(super::export(&path, Some(&only), &["posters".into()], None, None, &picture), Err(CliError::Failed(_))));
}

#[test]
fn the_picture_is_of_the_first_item_unless_one_is_named() {
    let mut s = Session::new();
    let none = Picture { position: None, width: None, height: None, scale: None, dimensions: false };
    assert!(matches!(picture_params(&s, "a.png", &none), Err(CliError::Failed(m)) if m.contains("no items")));
    s.execute("position.add", &json!({"width": 1000, "height": 1000})).unwrap();
    s.execute("position.add", &json!({"width": 500, "height": 500})).unwrap();
    let first = s.job().unwrap().positions.iter().next().map(|p| p.id).unwrap();
    assert_eq!(picture_params(&s, "a.png", &none).unwrap(), json!({"path": "a.png", "id": first, "dimensions": false}));
    let named = Picture { position: Some(7), width: Some(320), height: None, scale: Some(2.0), dimensions: true };
    assert_eq!(picture_params(&s, "a.png", &named).unwrap(), json!({"path": "a.png", "id": 7, "dimensions": true, "width": 320.0, "scale": 2.0}));
}
