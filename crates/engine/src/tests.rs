//! Engine tests: every command against junk parameters, undo and redo, batches, repeat, the menu
//! mirror, and the commands of the first vertical slice from job to printout.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};

use super::*;
use crate::cmd::{doc_items, item_names};
use crate::file_access::{Roots, confined};

/// A fresh folder for one test, `<tmp>/framecraft-engine-<name>-<pid>/root`, which is the only
/// folder the commands may read or write while confined to it. `outside/` is next to it.
struct Fixture {
    dir: PathBuf,
    roots: Arc<Roots>,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("framecraft-engine-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("root")).unwrap();
        std::fs::create_dir_all(dir.join("outside")).unwrap();
        std::fs::write(dir.join("root/demo.toml"), framecraft_catalog::DEMO70_TOML).unwrap();
        let roots = Arc::new(Roots::new(&[], &[dir.join("root").to_string_lossy().into_owned()]).unwrap());
        Self { dir, roots }
    }

    /// `rel` inside the root, as a param.
    fn p(&self, rel: &str) -> String {
        self.dir.join("root").join(rel).to_string_lossy().into_owned()
    }

    fn outside(&self, rel: &str) -> String {
        self.dir.join("outside").join(rel).to_string_lossy().into_owned()
    }

    /// Run `f` with file access confined to the root.
    fn run<R>(&self, f: impl FnOnce() -> R) -> R {
        confined(Some(&self.roots), f)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[track_caller]
fn ex(s: &mut Session, id: &str, p: Value) -> Value {
    match s.execute(id, &p) {
        Ok(v) => v,
        Err(e) => panic!("{id} {p}: {e}"),
    }
}

fn id_of(v: &Value) -> u64 {
    v["id"].as_u64().unwrap()
}

/// A 1200 × 1400 window on the demo series.
fn window(s: &mut Session) -> u64 {
    id_of(&ex(s, "position.add", json!({"width": 1200, "height": 1400})))
}

fn positions(s: &Session) -> usize {
    s.job().unwrap().positions.len()
}

fn lights(s: &Session, id: u64) -> usize {
    s.job().unwrap().position(id).unwrap().style.layout().unwrap().regions.len()
}

/// What a failed command must leave as it was: every open job and its content, and the catalogs.
fn state(s: &Session) -> (Vec<(u64, Arc<Doc>)>, Vec<String>) {
    (s.docs.iter().map(|d| (d.uid, d.doc.clone())).collect(), s.catalogs.iter().map(|c| c.id.clone()).collect())
}

/// A value that lets command `cmd` get past parameter `name` (so junk in another parameter reaches
/// its parser), or `None` to leave the name out.
fn good(cmd: &str, name: &str, f: &Fixture, pos: u64) -> Option<Value> {
    Some(match name {
        "path" => json!(match cmd {
            "file.open" => f.p("job.framecraft"),
            "catalog.import" => f.p("demo.toml"),
            "catalog.export" => f.p("out.toml"),
            "export.png" => f.p("out.png"),
            "export.stl" => f.p("out.stl"),
            "file.saveAs" => f.p("saved.framecraft"),
            _ => f.p("out.pdf"),
        }),
        "id" if cmd.starts_with("catalog.") => json!("demo"),
        // An editable copy the sweep's session makes (`uses_copy`).
        "catalog" => json!("mine"),
        "table" => json!("panels"),
        "code" if cmd.starts_with("job.") => json!("C-STD"),
        "code" => json!("P24"),
        "record" => json!({"code": "P30", "thickness": 30}),
        "fields" => json!({"price_m2": 50}),
        "new_id" => json!("mine2"),
        "codes" => json!(["E-TRN"]),
        "kit" => json!("K-TT"),
        "group" => json!("Handle"),
        "items" => json!(["A-HDB"]),
        // No set: the demo catalog has none, and "" lets junk reach `handle`.
        "hardware" => json!(""),
        "handle" => json!(0),
        "id" => json!(pos),
        "uid" => json!(1),
        "width" => json!(1200),
        "height" => json!(1400),
        "to" => json!(0),
        "direction" => json!("vertical"),
        "opening" => json!(if cmd == "style.setOpening" { "door_left" } else { "casement_left" }),
        "threshold" => json!("always"),
        "meeting" => json!("none"),
        // The frame, back to the series' default: junk in `side` or `divider` reaches its parser.
        "piece" => json!("frame"),
        "profile" => json!(""),
        "main" => json!("right"),
        "glass" => json!(""),
        "size" => json!(0),
        "status" => json!("order"),
        "commands" => json!([]),
        _ => return None,
    })
}

/// Whether the sweep gives command `cmd` an editable copy of the demo catalog, `mine`.
fn uses_copy(cmd: &str) -> bool {
    ["catalog.", "database.", "app.options"].iter().any(|p| cmd.starts_with(p))
}

/// No command panics on junk parameters, and one that fails leaves the jobs as they were.
#[test]
fn every_command_survives_junk_params() {
    let f = Fixture::new("junk");
    let long = "x".repeat(70_000);
    let deep = vec!["0"; 40].join(".");
    let values = [
        json!(null),
        json!(-1),
        json!(0),
        json!(2.5),
        json!(1e9),
        json!(1e308),
        json!(-1e308),
        json!(u64::MAX),
        json!("NaN"),
        json!("inf"),
        json!(""),
        json!(" "),
        json!("\u{0}"),
        json!(long),
        json!(deep),
        json!("../outside/x"),
        json!([]),
        json!([1, "a", null]),
        json!({}),
        json!(true),
        json!({"$step": 0}),
    ];
    // Junk for the whole params, and for the steps of a batch.
    let whole = [json!(null), json!(7), json!("x"), json!([1, 2, 3]), json!({"": 1})];
    let batches = [
        json!({"commands": [
            {"command": "position.add", "params": {"width": 1000, "height": 1000}},
            {"command": "style.addMullion", "params": {"id": {"$step": 0}}},
            {"command": "style.setOpening", "params": {"id": {"$step": 5}, "opening": "hopper"}}]}),
        json!({"commands": [{"command": "edit.undo"}, {"command": "edit.undo"}, {"command": "edit.redo"}, {"command": "nope"}]}),
        json!({"commands": [{"command": "file.close", "params": {"discard": true}}, {"command": "position.add", "params": {"width": 1}}]}),
        json!({"commands": [{"command": "command.batch", "params": {"commands": [{"command": "position.delete"}, {"command": "position.delete"}]}}]}),
        json!({"onError": "continue", "commands": [{"command": "nope"}, {"command": "position.delete"}, {"command": "position.delete"}]}),
        json!({"commands": [{"command": "position.add", "as": "a", "params": {"width": 900, "height": 900}},
            {"command": "position.set", "params": {"id": {"$ref": "a", "field": "id/x/y"}, "qty": 2}}]}),
        json!({"commands": [{"command": "file.new"}, {"command": "file.new"}, {"command": "style.split", "params": {"direction": "sideways"}}]}),
        json!({"commands": [{"command": "edit.repeat"}, {"command": "edit.repeat"}, {"command": "catalog.use", "params": {"id": "nope"}}]}),
    ];
    for spec in all_commands() {
        let names = param_names(spec.id).unwrap_or_default();
        let mut s = Session::new();
        let pos = window(&mut s);
        let mut base = json!({});
        for name in names {
            if let Some(v) = good(spec.id, name, &f, pos) {
                base[*name] = v;
            }
        }
        let mut cases: Vec<Value> = whole.to_vec();
        cases.push(base.clone());
        for name in names {
            for v in &values {
                let mut p = base.clone();
                p[*name] = v.clone();
                cases.push(p);
            }
        }
        if spec.id == "command.batch" {
            cases.extend(batches.iter().cloned());
        }
        // Catalog commands run with a catalog library too (a new folder each case).
        let with_library = spec.id.starts_with("catalog.") || spec.id.starts_with("database.");
        for (i, params) in cases.iter().enumerate() {
            let mut s = Session::new();
            f.run(|| {
                if with_library {
                    s.library = Some(crate::library::Library::open(f.p(&format!("lib-{}-{i}", spec.id))).unwrap());
                }
                let pos = window(&mut s);
                ex(&mut s, "style.addMullion", json!({"id": pos}));
                if uses_copy(spec.id) {
                    ex(&mut s, "catalog.duplicate", json!({"new_id": "mine"}));
                }
                if spec.id.starts_with("file.") {
                    ex(&mut s, "file.saveAs", json!({"path": f.p("job.framecraft")}));
                }
                let before = state(&s);
                match s.execute(spec.id, params) {
                    Err(EngineError::Internal { cmd, msg }) => panic!("{cmd} panicked on {params}: {msg}"),
                    Err(e) => assert!(before == state(&s), "{} failed on {params} ({e}) but changed the jobs", spec.id),
                    Ok(_) => {}
                }
            });
        }
    }
}

/// Every command id is unique, has a label and a params doc that parses, and is in the menu
/// mirror (`command.batch`, for scripts, is the one that isn't).
#[test]
fn commands_are_listed_once_with_docs() {
    let mut ids = std::collections::HashSet::new();
    for spec in all_commands() {
        assert!(ids.insert(spec.id), "{} is registered twice", spec.id);
        assert!(!spec.label.trim().is_empty(), "{} has no label", spec.id);
        let items = doc_items(spec.params).unwrap_or_else(|| panic!("{}: the params doc `{}` doesn't parse", spec.id, spec.params));
        for item in items.iter().filter(|i| !i.trim().is_empty()) {
            assert!(!item_names(item).is_empty(), "{}: `{item}` names no parameter", spec.id);
        }
        assert!(param_names(spec.id).is_some(), "{}", spec.id);
        if spec.id != "command.batch" {
            assert!(catalog::items().any(|m| m.id == spec.id), "{} is not in the menu mirror", spec.id);
        }
    }
    assert!(ids.len() >= 50, "{} commands", ids.len());
}

/// The parity count: FrameCraft's own items are commands, and the share of the incumbent's menu
/// items with a command doesn't fall. Raise the floor as commands land.
#[test]
fn parity_does_not_fall() {
    const FLOOR: usize = 35;
    let (done, total, missing) = catalog::parity(&[]);
    assert!(total > 100, "{total} menu items");
    assert!(done >= FLOOR, "{done}/{total}; missing: {missing:?}");
    assert_eq!(done + missing.len(), total);
    for m in catalog::items().filter(|m| catalog::is_own(m.id)) {
        assert!(find_command(m.id).is_some(), "own item {} has no command", m.id);
    }
}

/// FrameCraft's interface never shows the incumbent's or its maker's name: not in a command's
/// label, its parameter help, nor a menu item's shown label.
#[test]
fn labels_never_name_the_incumbent() {
    let named = |s: &str| {
        let l = s.to_lowercase().replace(['_', '-', ' '], "");
        l.contains("fppro") || l.contains("emmegi")
    };
    for spec in all_commands() {
        assert!(!named(spec.label) && !named(spec.params), "{}: {:?}", spec.id, spec.label);
    }
    for m in catalog::items() {
        assert!(!named(m.shown()), "{} shows {:?}", m.id, m.shown());
    }
}

#[test]
fn unknown_and_misspelt_params_are_refused() {
    let mut s = Session::new();
    let e = s.execute("position.add", &json!({"widht": 1200, "height": 1400})).unwrap_err().to_string();
    assert!(e.contains("`widht`") && e.contains("width"), "{e}");
    assert!(matches!(s.execute("position.nope", &json!({})), Err(EngineError::UnknownCommand(_))));
    assert_eq!(positions(&s), 0);
    assert!(needs_params("position.add") && needs_params("export.pdf"));
    assert!(!needs_params("calc.calculate") && !needs_params("style.merge"));
}

/// The forms' view of a params doc: one entry per item, named as the registry names it, with the
/// `?` and the bracketed note.
#[test]
fn param_docs_follow_the_params_doc() {
    for spec in all_commands() {
        let docs = param_docs(spec.id).unwrap_or_else(|| panic!("{}", spec.id));
        let names = param_names(spec.id).unwrap_or_default();
        for d in &docs {
            assert!(names.contains(&d.name), "{}: {} is not a parameter", spec.id, d.name);
        }
        assert_eq!(docs.iter().any(|d| !d.optional), needs_params(spec.id), "{}", spec.id);
    }
    let add = param_docs("position.add").unwrap();
    assert_eq!(add[0], ParamDoc { name: "width", optional: false, note: "mm" });
    assert_eq!(add[2], ParamDoc { name: "qty", optional: true, note: "" });
    let split = param_docs("style.split").unwrap();
    assert_eq!(split[2].note, "vertical: side by side, with mullions | horizontal: stacked, with transoms");
    assert_eq!(param_docs("job.setStatus").unwrap()[0].note, "new|estimate|order|in_production|produced");
    assert!(param_docs("position.nope").is_none());
}

#[test]
fn add_undo_redo() {
    let mut s = Session::new();
    let id = window(&mut s);
    assert_eq!(s.selection().position, Some(id));
    assert_eq!(s.undo_depth(), (1, 0));
    assert!(s.ds().unwrap().dirty());
    assert!(s.undo().unwrap());
    assert_eq!(positions(&s), 0);
    assert!(!s.ds().unwrap().dirty());
    assert!(s.redo().unwrap());
    assert_eq!(positions(&s), 1);
    assert!(!s.redo().unwrap(), "nothing left to redo");
    assert_eq!(ex(&mut s, "edit.undo", json!({})), json!({"undone": true}));
    assert_eq!(ex(&mut s, "edit.undo", json!({})), json!({"undone": false}));
}

#[test]
fn reads_and_no_ops_are_not_undo_steps() {
    let mut s = Session::new();
    let id = window(&mut s);
    for cmd in ["position.list", "position.info", "style.info", "calc.calculate", "calc.optimize", "calc.estimate", "job.info"] {
        ex(&mut s, cmd, json!({}));
    }
    // Setting a quantity to the one it has changes nothing.
    ex(&mut s, "position.set", json!({"id": id, "qty": 1}));
    assert_eq!(s.undo_depth(), (1, 0));
    ex(&mut s, "position.set", json!({"id": id, "qty": 3}));
    assert_eq!(s.undo_depth(), (2, 0));
    assert_eq!(s.undo_labels(1), vec!["Change quantity".to_string()]);
}

#[test]
fn a_failed_command_changes_nothing() {
    let mut s = Session::new();
    let id = window(&mut s);
    let before = state(&s);
    // Past the size caps, a code the catalog lacks, a cell that doesn't exist.
    assert!(s.execute("style.resize", &json!({"id": id, "width": 1e9})).is_err());
    assert!(s.execute("position.set", &json!({"id": id, "colour": "NOPE"})).is_err());
    assert!(s.execute("style.setOpening", &json!({"id": id, "cell": "3.1", "opening": "hopper"})).is_err());
    assert!(matches!(s.execute("position.info", &json!({"id": 999})), Err(EngineError::NoPosition(999))));
    assert!(before == state(&s));
    assert_eq!(s.undo_depth(), (1, 0));
}

#[test]
fn repeat_runs_the_last_edit_again() {
    let mut s = Session::new();
    assert!(matches!(s.execute("edit.repeat", &json!({})), Err(EngineError::Disabled(..))));
    window(&mut s);
    ex(&mut s, "edit.repeat", json!({}));
    ex(&mut s, "edit.repeat", json!({}));
    assert_eq!(positions(&s), 3);
    assert_eq!(s.last_command, Some(("position.add".to_string(), json!({"width": 1200, "height": 1400}))));
    assert_eq!(s.undo_depth(), (3, 0));
    assert!(s.undo().unwrap());
    assert_eq!(positions(&s), 2);
    // A read in between doesn't change what repeats.
    ex(&mut s, "calc.calculate", json!({}));
    ex(&mut s, "edit.repeat", json!({}));
    assert_eq!(positions(&s), 3);
}

#[test]
fn a_batch_is_one_undo_step_and_refers_to_earlier_steps() {
    let mut s = Session::new();
    let r = ex(
        &mut s,
        "command.batch",
        json!({"label": "Two-light window", "commands": [
            {"command": "position.add", "params": {"width": 1200, "height": 1400}, "as": "w"},
            {"command": "style.addMullion", "params": {"id": {"$ref": "w"}}},
            {"command": "style.setOpening", "params": {"id": {"$step": 0}, "cell": "1", "opening": "casement_left"}},
        ]}),
    );
    let id = id_of(&r[0]);
    assert_eq!(lights(&s, id), 2);
    assert_eq!(s.undo_depth(), (1, 0));
    assert_eq!(s.undo_labels(1), vec!["Two-light window".to_string()]);
    assert!(s.undo().unwrap());
    assert_eq!(positions(&s), 0);
}

#[test]
fn a_failing_batch_rolls_everything_back() {
    let mut s = Session::new();
    window(&mut s);
    let before = state(&s);
    let e = s
        .execute(
            "command.batch",
            &json!({"commands": [
                {"command": "position.add", "params": {"width": 900, "height": 900}},
                {"command": "file.new"},
                {"command": "style.split", "params": {"direction": "sideways"}},
            ]}),
        )
        .unwrap_err();
    assert!(e.to_string().contains("step 2"), "{e}");
    assert!(before == state(&s));
    assert_eq!(s.undo_depth(), (1, 0));
    // `continue` keeps the steps that worked and says which failed, still as one step.
    let r = ex(
        &mut s,
        "command.batch",
        json!({"onError": "continue", "commands": [
            {"command": "position.add", "params": {"width": 900, "height": 900}},
            {"command": "style.setOpening", "params": {"opening": "sideways"}},
            {"command": "position.duplicate"},
        ]}),
    );
    let ok: Vec<bool> = r.as_array().unwrap().iter().map(|o| o["ok"].as_bool().unwrap()).collect();
    assert_eq!(ok, [true, false, true]);
    assert_eq!(positions(&s), 3);
    assert_eq!(s.undo_depth(), (2, 0));
}

#[test]
fn nested_batches_are_bounded() {
    let add = json!({"commands": [{"command": "position.add", "params": {"width": 900, "height": 900}}]});
    let nest = |levels: usize| {
        let mut p = add.clone();
        for _ in 0..levels {
            p = json!({"commands": [{"command": "command.batch", "params": p}]});
        }
        p
    };
    let mut s = Session::new();
    ex(&mut s, "command.batch", nest(crate::cmd::edit::MAX_BATCH_NESTING - 1));
    assert_eq!(positions(&s), 1);
    // Built in code, so no parser limited the depth.
    let e = s.execute("command.batch", &nest(500)).unwrap_err();
    assert!(e.to_string().contains("nest"), "{e}");
    assert_eq!(positions(&s), 1);
    assert_eq!(s.group_depth, 0);
}

#[test]
fn split_merge_and_openings() {
    let mut s = Session::new();
    let id = window(&mut s);
    let r = ex(&mut s, "style.addMullion", json!({}));
    assert_eq!(r["cells"], json!(["0", "1"]));
    assert_eq!(r["selected"], "0");
    assert_eq!(lights(&s, id), 2);
    // The right light opens; its hinge side flips; a fixed light has none to flip.
    ex(&mut s, "style.setOpening", json!({"cell": "1", "opening": "casement_left"}));
    let r = ex(&mut s, "style.changeOpeningSide", json!({"cell": "1"}));
    assert_eq!(r["opening"], "casement_right");
    assert!(matches!(s.execute("style.changeOpeningSide", &json!({"cell": "0"})), Err(EngineError::Disabled(..))));
    // Stack the left light in three; the transoms are dividers of the left split.
    ex(&mut s, "style.addTransom", json!({"cell": "0", "parts": 3}));
    assert_eq!(lights(&s, id), 4);
    let info = ex(&mut s, "style.info", json!({}));
    let kinds: Vec<&str> = info["dividers"].as_array().unwrap().iter().map(|d| d["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds.iter().filter(|k| **k == "mullion").count(), 1);
    assert_eq!(kinds.iter().filter(|k| **k == "transom").count(), 2);
    assert_eq!(info["selectedCell"], "0.0");
    // Merging a light merges its split.
    ex(&mut s, "style.merge", json!({"cell": "0.2"}));
    assert_eq!(lights(&s, id), 2);
    ex(&mut s, "style.merge", json!({"cell": ""}));
    assert_eq!(lights(&s, id), 1);
    assert!(matches!(s.execute("style.merge", &json!({})), Err(EngineError::Disabled(..))));
    assert!(s.execute("style.split", &json!({"direction": "vertical", "parts": 1})).is_err());
    assert!(s.execute("style.split", &json!({"direction": "vertical", "parts": 33})).is_err());
    // Each edit was one step.
    assert_eq!(s.undo_depth(), (7, 0));
    // A reset gives one fixed light of the size asked.
    ex(&mut s, "style.addMullion", json!({}));
    ex(&mut s, "style.reset", json!({"width": 800}));
    let info = ex(&mut s, "style.info", json!({}));
    assert_eq!((info["width"].as_f64(), info["height"].as_f64()), (Some(800.0), Some(1400.0)));
    assert_eq!(info["lights"].as_array().unwrap().len(), 1);
}

#[test]
fn two_leaves_meet_with_no_mullion() {
    let mut s = Session::new();
    window(&mut s);
    ex(&mut s, "style.addMullion", json!({}));
    // Two fixed lights can't meet: nothing changes.
    let before = state(&s);
    let e = s.execute("style.setMeeting", &json!({"cell": "", "meeting": "cover"})).unwrap_err();
    assert!(e.to_string().contains("side hinges"), "{e}");
    assert_eq!(state(&s), before);
    ex(&mut s, "style.setOpening", json!({"cell": "0", "opening": "casement_right"}));
    ex(&mut s, "style.setOpening", json!({"cell": "1", "opening": "tilt_turn_left"}));
    // Named by one of its lights, the split takes a cover; each leaf is hinged on its outer side.
    let r = ex(&mut s, "style.setMeeting", json!({"cell": "1", "meeting": "stulp"}));
    assert_eq!((r["split"].as_str(), r["meeting"].as_str(), r["main"].as_str()), (Some(""), Some("cover"), Some("right")));
    let info = ex(&mut s, "style.info", json!({}));
    let d = &info["dividers"][0];
    assert_eq!((d["kind"].as_str(), d["meeting"].as_str(), d["main"].as_str()), (Some("meeting"), Some("cover"), Some("right")));
    let openings: Vec<&str> = info["lights"].as_array().unwrap().iter().map(|l| l["opening"].as_str().unwrap()).collect();
    assert_eq!(openings, ["casement_left", "tilt_turn_right"]);
    let cuts = |s: &mut Session| {
        let b = ex(s, "calc.position", json!({}));
        b["cuts"].as_array().unwrap().iter().map(|c| (c["profile"].as_str().unwrap().to_string(), c["length"].as_f64().unwrap())).collect::<Vec<_>>()
    };
    let with_cover = cuts(&mut s);
    assert!(with_cover.iter().any(|(p, _)| p == "D70-600"), "{with_cover:?}");
    assert!(!with_cover.iter().any(|(p, _)| p == "D70-300"), "no mullion: {with_cover:?}");
    // The rebated stile instead, the left leaf opening first.
    let r = ex(&mut s, "style.setMeeting", json!({"meeting": "rebated", "main": "left"}));
    assert_eq!((r["meeting"].as_str(), r["main"].as_str()), (Some("rebated"), Some("left")));
    let rebated = cuts(&mut s);
    assert!(rebated.iter().any(|(p, _)| p == "D70-210") && !rebated.iter().any(|(p, _)| p == "D70-600"), "{rebated:?}");
    // A mullion again.
    let r = ex(&mut s, "style.setMeeting", json!({"meeting": "none"}));
    assert_eq!((r["meeting"].as_str(), r["main"].as_str()), (Some("none"), None));
    let info = ex(&mut s, "style.info", json!({}));
    assert_eq!(info["dividers"][0]["kind"], "mullion");
    // The window, the mullion, two openings and three meetings.
    assert_eq!(s.undo_depth(), (7, 0));
    for bad in [json!({"meeting": "mullion"}), json!({"meeting": "cover", "main": "middle"}), json!({}), json!({"meeting": 3})] {
        assert!(s.execute("style.setMeeting", &bad).is_err(), "{bad}");
    }
    ex(&mut s, "style.reset", json!({}));
    assert!(matches!(s.execute("style.setMeeting", &json!({"meeting": "cover"})), Err(EngineError::Disabled(..))));
}

/// Define profiles: a profile of the position's series on a frame side, a sash, a divider; each
/// one undo step, shown by `style.info` and cut by the calculation.
#[test]
fn pieces_take_the_profiles_defined_for_them() {
    let mut s = Session::new();
    window(&mut s);
    ex(&mut s, "style.addMullion", json!({}));
    ex(&mut s, "style.setOpening", json!({"cell": "1", "opening": "casement_right"}));
    let r = ex(&mut s, "style.defineProfiles", json!({"piece": "frame", "side": "bottom", "profile": " D70-500 "}));
    assert_eq!((r["side"].as_str(), r["profile"].as_str(), r["role"].as_str()), (Some("bottom"), Some("D70-500"), Some("threshold")));
    let r = ex(&mut s, "style.defineProfiles", json!({"piece": "sash", "cell": "1", "profile": "D70-400"}));
    assert_eq!((r["cell"].as_str(), &r["side"], r["role"].as_str()), (Some("1"), &Value::Null, Some("sash")));
    // A divider named by a light of its split.
    let r = ex(&mut s, "style.defineProfiles", json!({"piece": "divider", "cell": "0", "divider": 0, "profile": "D70-350"}));
    assert_eq!((r["cell"].as_str(), r["divider"].as_u64()), (Some(""), Some(0)));
    let info = ex(&mut s, "style.info", json!({}));
    assert_eq!(info["frameProfiles"], json!({"bottom": "D70-500"}));
    assert_eq!(info["lights"][1]["sashProfiles"]["left"], "D70-400");
    assert_eq!(info["dividers"][0]["profile"], "D70-350");
    let b = ex(&mut s, "calc.position", json!({}));
    let cut = |code: &str| b["cuts"].as_array().unwrap().iter().any(|c| c["profile"] == code);
    assert!(cut("D70-500") && cut("D70-400") && cut("D70-350") && !cut("D70-200") && !cut("D70-300"), "{}", b["cuts"]);
    // The window, the mullion, the opening and three choices; "" is the default again.
    assert_eq!(s.undo_depth(), (6, 0));
    ex(&mut s, "style.defineProfiles", json!({"piece": "frame", "profile": ""}));
    assert_eq!(ex(&mut s, "style.info", json!({}))["frameProfiles"], json!({}));

    // Refused, and nothing changed: a code the series lacks, a fixed light's sash, a side of a
    // divider, a divider of a frame, a divider the split lacks, an unknown piece or side.
    let before = state(&s);
    for bad in [
        json!({"piece": "frame", "profile": "NOPE"}),
        json!({"piece": "sash", "cell": "0", "profile": "D70-200"}),
        json!({"piece": "divider", "side": "top", "profile": "D70-300"}),
        json!({"piece": "frame", "divider": 0, "profile": "D70-100"}),
        json!({"piece": "divider", "cell": "", "divider": 1, "profile": "D70-300"}),
        json!({"piece": "bead", "divider": 0, "profile": "D70-B24"}),
        json!({"piece": "frame", "side": "middle", "profile": "D70-100"}),
        json!({"piece": "frame"}),
    ] {
        assert!(s.execute("style.defineProfiles", &bad).is_err(), "{bad}");
    }
    assert!(matches!(s.execute("style.defineProfiles", &json!({"piece": "sash", "cell": "0", "profile": ""})), Err(EngineError::Disabled(..))));
    assert_eq!(state(&s), before);
    // Leaves meeting with no mullion have no divider to cut.
    ex(&mut s, "style.setOpening", json!({"cell": "0", "opening": "casement_left"}));
    ex(&mut s, "style.setMeeting", json!({"cell": "", "meeting": "rebated"}));
    let e = s.execute("style.defineProfiles", &json!({"piece": "divider", "cell": "", "profile": "D70-300"})).unwrap_err();
    assert!(matches!(e, EngineError::Disabled(..)) && e.to_string().contains("meeting stiles"), "{e}");
    ex(&mut s, "style.reset", json!({}));
    assert!(matches!(s.execute("style.defineProfiles", &json!({"piece": "divider", "profile": ""})), Err(EngineError::Disabled(..))));
}

/// Glazing beads: a light's bead family (the incumbent's glazing-bead and glass combination) and a
/// bead chosen for a side, each one undo step, shown by `style.info` and cut by the calculation.
#[test]
fn a_light_takes_its_bead_family_and_the_beads_defined_for_its_sides() {
    let mut s = Session::new();
    window(&mut s);
    {
        let doc = s.doc_mut().unwrap();
        let mut c = (*doc.catalog).clone();
        let beads = &mut c.series[0].beads;
        let mut clip = beads[0].clone();
        beads[0].family = "Plain".into();
        (clip.family, clip.profile, clip.bottom) = ("Clip 3+1".into(), "D70-B28".into(), "D70-B24".into());
        beads.insert(1, clip);
        c.validate().unwrap();
        doc.catalog = std::sync::Arc::new(c);
    }
    let info = ex(&mut s, "style.info", json!({}));
    assert_eq!(info["beadFamilies"], json!(["Plain", "Clip 3+1"]));
    // The bead pieces cut, by profile.
    let beads = |s: &mut Session| -> Vec<(String, u64)> {
        let b = ex(s, "calc.position", json!({}));
        let mut by: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
        for c in b["cuts"].as_array().unwrap().iter().filter(|c| c["role"] == "bead") {
            *by.entry(c["profile"].as_str().unwrap().to_string()).or_default() += c["qty"].as_u64().unwrap();
        }
        by.into_iter().collect()
    };
    let n = |v: &[(&str, u64)]| v.iter().map(|(c, q)| ((*c).to_string(), *q)).collect::<Vec<_>>();
    assert_eq!(beads(&mut s), n(&[("D70-B24", 4)]), "the first family's");
    let r = ex(&mut s, "style.glazingBead", json!({"family": " clip 3+1 "}));
    assert_eq!(r["family"], "Clip 3+1", "named as the series names it");
    assert_eq!(beads(&mut s), n(&[("D70-B24", 1), ("D70-B28", 3)]), "its bottom bead at the bottom");
    let r = ex(&mut s, "style.defineProfiles", json!({"piece": "bead", "side": "left", "profile": "D70-B32"}));
    assert_eq!((r["piece"].as_str(), r["side"].as_str(), r["role"].as_str()), (Some("bead"), Some("left"), Some("bead")));
    assert_eq!(beads(&mut s), n(&[("D70-B24", 1), ("D70-B28", 2), ("D70-B32", 1)]));
    let info = ex(&mut s, "style.info", json!({}));
    assert_eq!((&info["lights"][0]["beadFamily"], &info["lights"][0]["beads"]), (&json!("Clip 3+1"), &json!({"left": "D70-B32"})));
    // The window and two choices; "" is the default again.
    assert_eq!(s.undo_depth(), (3, 0));
    ex(&mut s, "style.defineProfiles", json!({"piece": "bead", "profile": ""}));
    ex(&mut s, "style.glazingBead", json!({"family": ""}));
    assert_eq!(beads(&mut s), n(&[("D70-B24", 4)]));
    // Refused, and nothing changed: a family the series lacks, no family, a split's beads.
    let before = state(&s);
    assert!(s.execute("style.glazingBead", &json!({"family": "Square"})).unwrap_err().to_string().contains("Plain, Clip 3+1"));
    assert!(s.execute("style.glazingBead", &json!({})).is_err());
    ex(&mut s, "style.addMullion", json!({}));
    let before_split = state(&s);
    assert!(s.execute("style.glazingBead", &json!({"cell": "", "family": "Plain"})).is_err(), "a split has no beads");
    assert!(s.execute("style.defineProfiles", &json!({"piece": "bead", "cell": "", "profile": "D70-B24"})).is_err());
    assert_eq!(state(&s), before_split);
    ex(&mut s, "edit.undo", json!({}));
    assert_eq!(state(&s), before);
}

#[test]
fn doors_and_thresholds() {
    let mut s = Session::new();
    let id = window(&mut s);
    ex(&mut s, "style.resize", json!({"width": 1000, "height": 2200}));
    let info = ex(&mut s, "style.info", json!({}));
    assert_eq!((info["threshold"].as_str(), info["hasThreshold"].as_bool()), (Some("auto"), Some(false)));
    // A door on the frame's bottom stands on a threshold; its hinge side flips like a casement's.
    ex(&mut s, "style.setOpening", json!({"opening": "door_left_out"}));
    let info = ex(&mut s, "style.info", json!({}));
    assert_eq!(info["hasThreshold"], true);
    let r = ex(&mut s, "style.changeOpeningSide", json!({}));
    assert_eq!(r["opening"], "door_right_out");
    let roles = ex(&mut s, "calc.position", json!({})).to_string();
    assert!(roles.contains("\"threshold\"") && roles.contains("\"bottom_rail\""), "{roles}");
    // Asked for never, the frame goes all round; undo puts the threshold back.
    let r = ex(&mut s, "style.threshold", json!({"threshold": "never"}));
    assert_eq!((r["threshold"].as_str(), r["hasThreshold"].as_bool()), (Some("never"), Some(false)));
    s.execute("edit.undo", &json!({})).unwrap();
    assert_eq!(ex(&mut s, "style.info", json!({}))["hasThreshold"], true);
    for bad in [json!({"threshold": "sometimes"}), json!({"threshold": 1}), json!({}), json!({"threshold": "always", "x": 1})] {
        assert!(s.execute("style.threshold", &bad).is_err(), "{bad}");
    }
    assert_eq!(lights(&s, id), 1);
}

#[test]
fn part_sizes_resize_and_glass() {
    let mut s = Session::new();
    let id = window(&mut s);
    ex(&mut s, "style.addMullion", json!({}));
    ex(&mut s, "style.setPartSize", json!({"cell": "0", "size": 400}));
    let info = ex(&mut s, "style.info", json!({}));
    let widths: Vec<f64> = info["lights"].as_array().unwrap().iter().map(|l| l["width"].as_f64().unwrap()).collect();
    assert_eq!(widths.len(), 2);
    assert!((widths[0] + widths[1] - 1200.0).abs() < 1e-6, "{widths:?}");
    assert!(widths[0] < widths[1], "{widths:?}");
    assert!(s.execute("style.resize", &json!({})).is_err());
    ex(&mut s, "style.resize", json!({"height": 1000}));
    assert_eq!(s.job().unwrap().position(id).unwrap().style.height, 1000.0);
    ex(&mut s, "style.setGlass", json!({"cell": "1", "glass": "G32"}));
    assert!(s.execute("style.setGlass", &json!({"cell": "1", "glass": "NOPE"})).is_err());
    let info = ex(&mut s, "style.info", json!({}));
    assert_eq!(info["lights"][1]["glass"], "G32");
}

#[test]
fn positions_add_copy_move_delete() {
    let mut s = Session::new();
    let a = window(&mut s);
    let b = id_of(&ex(&mut s, "position.duplicate", json!({"id": a})));
    let c = id_of(&ex(&mut s, "position.add", json!({"width": 800, "height": 600, "qty": 4, "description": "Bathroom"})));
    let order = |s: &Session| s.job().unwrap().positions.iter().map(|p| p.id).collect::<Vec<_>>();
    assert_eq!(order(&s), [a, b, c]);
    ex(&mut s, "position.move", json!({"id": c, "to": 0}));
    assert_eq!(order(&s), [c, a, b]);
    assert!(s.execute("position.move", &json!({"id": c, "to": 3})).is_err());
    ex(&mut s, "position.select", json!({"id": a}));
    ex(&mut s, "position.delete", json!({}));
    assert_eq!(order(&s), [c, b]);
    assert_eq!(s.selection().position, Some(b), "the position that took its place is selected");
    let list = ex(&mut s, "position.list", json!({}));
    assert_eq!(list.as_array().unwrap().len(), 2);
    assert!(s.execute("position.add", &json!({"width": 1200, "height": 1400, "qty": 0})).is_err());
    assert!(s.execute("position.add", &json!({"width": 1200, "height": 1400, "series": "NOPE"})).is_err());
    assert!(s.execute("position.add", &json!({"width": -5, "height": 1400})).is_err());
}

#[test]
fn calculation_figures() {
    let mut s = Session::new();
    let id = window(&mut s);
    ex(&mut s, "style.addMullion", json!({}));
    ex(&mut s, "style.setOpening", json!({"cell": "1", "opening": "casement_left"}));
    ex(&mut s, "position.set", json!({"id": id, "qty": 2}));
    let c = ex(&mut s, "calc.calculate", json!({}));
    assert_eq!(c["currency"], "EUR");
    let p = &c["positions"][0];
    assert_eq!(p["qty"], 2);
    assert!(p["cuts"].as_u64().unwrap() >= 4 + 1 + 4, "frame, mullion, sash: {p}");
    assert_eq!(p["glass"], 2 * 2, "two lights in each of two windows: {p}");
    assert!(p["unitPrice"].as_f64().unwrap() > 0.0, "{p}");
    assert!(c["total"].as_f64().unwrap() > p["unitPrice"].as_f64().unwrap(), "{c}");
    assert!(c["bars"].as_u64().unwrap() > 0);
    let o = ex(&mut s, "calc.optimize", json!({}));
    for g in o["groups"].as_array().unwrap() {
        assert_eq!(g["unplaced"], 0, "{g}");
        assert!(g["usedPct"].as_f64().unwrap() > 0.0 && g["usedPct"].as_f64().unwrap() <= 100.0, "{g}");
    }
    let e = ex(&mut s, "calc.estimate", json!({}));
    assert_eq!(e["positions"][0]["amount"].as_f64(), Some(framecraft_calc::money(p["unitPrice"].as_f64().unwrap() * 2.0)));
    let m = ex(&mut s, "calc.position", json!({}));
    assert_eq!((m["width"].as_f64(), m["height"].as_f64()), (Some(1200.0), Some(1400.0)));
    let t = ex(&mut s, "calc.thermal", json!({}));
    let uw = t["uw"].as_f64().unwrap();
    assert!(uw.is_finite() && uw > 0.0 && uw < 10.0, "{t}");
    // Reads only.
    assert_eq!(s.undo_depth(), (4, 0));
}

/// A tilt-turn window takes the demo kit's plain handle until the item picks another; its extras
/// are added and taken off, a pick the kit doesn't allow is refused, and each pick is one undo step.
#[test]
fn an_item_picks_its_kits_optional_fittings() {
    let mut s = Session::new();
    let id = window(&mut s);
    let qty = |s: &mut Session, code: &str| {
        let m = ex(s, "calc.position", json!({"id": id}));
        m["accessories"].as_array().unwrap().iter().find(|a| a["code"] == code).map_or(0.0, |a| a["qty"].as_f64().unwrap())
    };
    // A fixed light uses no kit with choice groups.
    assert_eq!(ex(&mut s, "position.kitChoices", json!({}))["kits"], json!([]));
    let e = s.execute("position.pickKit", &json!({"kit": "K-TT", "group": "Handle", "items": ["A-HDB"]})).unwrap_err();
    assert!(e.to_string().contains("position.kitChoices"), "{e}");
    ex(&mut s, "style.setOpening", json!({"id": id, "opening": "tilt_turn_left"}));
    let k = ex(&mut s, "position.kitChoices", json!({"id": id}));
    let kit = &k["kits"][0];
    assert_eq!(kit["kit"], "K-TT");
    let groups: Vec<_> = kit["groups"].as_array().unwrap().iter().map(|g| (g["group"].clone(), g["pick"].clone())).collect();
    assert_eq!(groups, [(json!("Handle"), json!("one")), (json!("Extras"), json!("any"))]);
    assert_eq!(kit["groups"][0]["items"][0], json!({"accessory": "A-HDL", "description": "Window handle", "default": true, "taken": true}));
    assert_eq!([qty(&mut s, "A-HDL"), qty(&mut s, "A-HDB"), qty(&mut s, "A-CSL")], [1.0, 0.0, 0.0]);

    let before = s.undo_depth().0;
    ex(&mut s, "position.pickKit", json!({"kit": "K-TT", "group": "Handle", "items": ["A-HDB"]}));
    ex(&mut s, "position.pickKit", json!({"kit": "K-TT", "group": "Extras", "items": "A-CSL, A-VNT"}));
    assert_eq!([qty(&mut s, "A-HDL"), qty(&mut s, "A-HDB"), qty(&mut s, "A-CSL"), qty(&mut s, "A-VNT")], [0.0, 1.0, 1.0, 1.0]);
    assert_eq!(s.undo_depth().0, before + 2);
    assert_eq!(s.job().unwrap().position(id).unwrap().picks.len(), 2);
    let k = ex(&mut s, "position.kitChoices", json!({}));
    assert_eq!(k["kits"][0]["groups"][0]["picked"], true);
    // "" takes none of a group that allows none; omitted goes back to the defaults.
    ex(&mut s, "position.pickKit", json!({"kit": "K-TT", "group": "Extras", "items": ""}));
    assert_eq!([qty(&mut s, "A-CSL"), qty(&mut s, "A-VNT")], [0.0, 0.0]);
    ex(&mut s, "position.pickKit", json!({"kit": "K-TT", "group": "Handle"}));
    assert_eq!([qty(&mut s, "A-HDL"), qty(&mut s, "A-HDB")], [1.0, 0.0]);
    assert_eq!(s.job().unwrap().position(id).unwrap().picks.len(), 1);
    ex(&mut s, "edit.undo", json!({}));
    assert_eq!(qty(&mut s, "A-HDB"), 1.0);

    // Refused: no handle for a group that takes one, two of them, an unknown alternative, group or kit.
    for (group, items, says) in [
        ("Handle", json!([]), "takes exactly one"),
        ("Handle", json!(["A-HDL", "A-HDB"]), "takes exactly one"),
        ("Handle", json!(["A-GOLD"]), "no alternative `A-GOLD`"),
        ("Colour", json!(["A-HDL"]), "no choice group `Colour`"),
        ("Colour", json!(null), "no choice group `Colour`"),
        ("Handle", json!([1]), "must be text"),
        ("Handle", json!({"a": 1}), "list of accessory codes"),
    ] {
        let state = state(&s);
        let e = s.execute("position.pickKit", &json!({"kit": "K-TT", "group": group, "items": items})).unwrap_err();
        assert!(e.to_string().contains(says), "{group} {items}: {e}");
        assert!(state == self::state(&s));
    }
    let e = s.execute("position.pickKit", &json!({"kit": "K-NONE", "group": "Handle"})).unwrap_err();
    assert!(e.to_string().contains("uses no kit `K-NONE`"), "{e}");
    let many: Vec<String> = (0..=framecraft_doc::MAX_KIT_PICKS).map(|n| format!("A-{n}")).collect();
    assert!(s.execute("position.pickKit", &json!({"kit": "K-TT", "group": "Extras", "items": many})).is_err());

    // The pick goes with the job to its file and back.
    let saved = s.job().unwrap().position(id).unwrap().picks.clone();
    let text = serde_json::to_string(s.job().unwrap()).unwrap();
    assert_eq!(serde_json::from_str::<framecraft_doc::Job>(&text).unwrap().position(id).unwrap().picks, saved);
}

/// A tilt-turn window takes the series' kit K-TT until the item swaps in K-TTC from the rule's
/// kit group; the swapped kit's own choice groups are then the ones offered, an alternative the
/// group doesn't list is refused, and each swap is one undo step.
#[test]
fn an_item_swaps_a_kit_from_its_kit_group() {
    let mut s = Session::new();
    let id = window(&mut s);
    let qty = |s: &mut Session, code: &str| {
        let m = ex(s, "calc.position", json!({"id": id}));
        m["accessories"].as_array().unwrap().iter().find(|a| a["code"] == code).map_or(0.0, |a| a["qty"].as_f64().unwrap())
    };
    // A fixed light uses no rule with a kit group.
    assert_eq!(ex(&mut s, "position.kitChoices", json!({}))["groups"], json!([]));
    let e = s.execute("position.swapKit", &json!({"kit": "K-TT", "with": "K-TTC"})).unwrap_err();
    assert!(e.to_string().contains("position.kitChoices"), "{e}");
    ex(&mut s, "style.setOpening", json!({"id": id, "opening": "tilt_turn_left"}));
    let k = ex(&mut s, "position.kitChoices", json!({"id": id}));
    let group = &k["groups"][0];
    assert_eq!((&group["kit"], &group["group"], &group["picked"]), (&json!("K-TT"), &json!("Hinges"), &json!(false)));
    let items: Vec<_> =
        group["items"].as_array().unwrap().iter().map(|i| (i["accessory"].clone(), i["default"].clone(), i["taken"].clone())).collect();
    assert_eq!(items, [(json!("K-TT"), json!(true), json!(true)), (json!("K-TTC"), json!(false), json!(false))]);
    assert_eq!([qty(&mut s, "A-TTG"), qty(&mut s, "A-TTC")], [1.0, 0.0]);

    let before = s.undo_depth().0;
    let r = ex(&mut s, "position.swapKit", json!({"kit": "K-TT", "with": "K-TTC"}));
    assert_eq!(r, json!({"id": id, "kit": "K-TT", "with": "K-TTC"}));
    assert_eq!([qty(&mut s, "A-TTG"), qty(&mut s, "A-TTC"), qty(&mut s, "A-HDL")], [0.0, 1.0, 1.0]);
    let k = ex(&mut s, "position.kitChoices", json!({}));
    assert_eq!((&k["groups"][0]["picked"], &k["groups"][0]["items"][1]["taken"]), (&json!(true), &json!(true)));
    assert_eq!(k["kits"][0]["kit"], "K-TTC");
    // The swapped-in kit's fittings are picked as any kit's.
    ex(&mut s, "position.pickKit", json!({"kit": "K-TTC", "group": "Handle", "items": ["A-HDK"]}));
    assert_eq!([qty(&mut s, "A-HDL"), qty(&mut s, "A-HDK")], [0.0, 1.0]);
    assert_eq!(s.undo_depth().0, before + 2);
    // Omitted, "" or the series' own kit go back to it.
    for back in [json!({"kit": "K-TT"}), json!({"kit": "K-TT", "with": ""}), json!({"kit": "K-TT", "with": "K-TT"})] {
        ex(&mut s, "position.swapKit", json!({"kit": "K-TT", "with": "K-TTC"}));
        assert_eq!(ex(&mut s, "position.swapKit", back.clone())["with"], "K-TT", "{back}");
        assert!(s.job().unwrap().position(id).unwrap().swaps.is_empty(), "{back}");
        assert_eq!([qty(&mut s, "A-TTG"), qty(&mut s, "A-TTC")], [1.0, 0.0], "{back}");
    }
    ex(&mut s, "edit.undo", json!({}));
    assert_eq!(qty(&mut s, "A-TTC"), 1.0);

    // Refused: an alternative the group doesn't list, a kit without a group, junk.
    for (params, says) in [
        (json!({"kit": "K-TT", "with": "K-NONE"}), "no alternative `K-NONE`"),
        (json!({"kit": "K-TTC", "with": "K-TT"}), "uses no kit `K-TTC`"),
        (json!({"kit": "A-HDL"}), "uses no kit `A-HDL`"),
        (json!({"kit": "K-TT", "with": 3}), "no alternative `3`"),
        (json!({"kit": "K-TT", "with": [1]}), "must be a string"),
        (json!({"with": "K-TTC"}), "kit"),
    ] {
        let state = state(&s);
        let e = s.execute("position.swapKit", &params).unwrap_err();
        assert!(e.to_string().contains(says), "{params}: {e}");
        assert!(state == self::state(&s));
    }

    // The swap goes with the job to its file and back.
    let saved = s.job().unwrap().position(id).unwrap().swaps.clone();
    assert_eq!(saved.len(), 1);
    let text = serde_json::to_string(s.job().unwrap()).unwrap();
    assert_eq!(serde_json::from_str::<framecraft_doc::Job>(&text).unwrap().position(id).unwrap().swaps, saved);
}

/// The series' optional kits are offered on every window and none is taken until the item picks
/// one: a group of one or none swaps its pick, a group of any adds each, a kit the series doesn't
/// offer is refused (but one it no longer offers can be taken off), and each pick is one undo step.
#[test]
fn an_item_picks_the_series_optional_kits() {
    let mut s = Session::new();
    let id = window(&mut s);
    let qty = |s: &mut Session, code: &str| {
        let m = ex(s, "calc.position", json!({"id": id}));
        m["accessories"].as_array().unwrap().iter().find(|a| a["code"] == code).map_or(0.0, |a| a["qty"].as_f64().unwrap())
    };
    let taken = |s: &mut Session| {
        let k = ex(s, "position.kitChoices", json!({"id": id}));
        k["optional"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["items"].as_array().unwrap().iter().filter(|i| i["taken"] == true).map(|i| i["accessory"].as_str().unwrap().to_string()))
            .collect::<Vec<_>>()
    };
    let k = ex(&mut s, "position.kitChoices", json!({"id": id}));
    let shape: Vec<_> =
        k["optional"].as_array().unwrap().iter().map(|g| (g["group"].clone(), g["pick"].clone(), g["items"].as_array().unwrap().len())).collect();
    assert_eq!(shape, [(json!("Security"), json!("up_to_one"), 2), (json!("Add-ons"), json!("any"), 2)]);
    assert!(taken(&mut s).is_empty());
    assert_eq!([qty(&mut s, "A-RCP"), qty(&mut s, "A-RCG")], [0.0, 0.0]);

    let before = s.undo_depth().0;
    let r = ex(&mut s, "position.pickOptionalKit", json!({"kit": "K-RC1"}));
    assert_eq!(r, json!({"id": id, "kit": "K-RC1", "group": "Security", "picked": true, "optional_kits": ["K-RC1"]}));
    assert_eq!([qty(&mut s, "A-RCP"), qty(&mut s, "A-RCG")], [2.0, 0.0]);
    // One or none: RC2 replaces RC1. Any: the drip rail and the stay are both added.
    ex(&mut s, "position.pickOptionalKit", json!({"id": id, "kit": "K-RC2", "picked": true}));
    ex(&mut s, "position.pickOptionalKit", json!({"kit": "K-DRP"}));
    ex(&mut s, "position.pickOptionalKit", json!({"kit": "A-VNT"}));
    assert_eq!(taken(&mut s), ["K-RC2", "K-DRP", "A-VNT"]);
    assert_eq!([qty(&mut s, "A-RCP"), qty(&mut s, "A-RCG"), qty(&mut s, "A-DRP"), qty(&mut s, "A-VNT")], [4.0, 1.0, 1.2, 1.0]);
    let r = ex(&mut s, "position.pickOptionalKit", json!({"kit": "K-DRP", "picked": false}));
    assert_eq!(r["optional_kits"], json!(["K-RC2", "A-VNT"]));
    assert_eq!(qty(&mut s, "A-DRP"), 0.0);
    assert_eq!(s.undo_depth().0, before + 5);
    ex(&mut s, "edit.undo", json!({}));
    assert_eq!(taken(&mut s), ["K-RC2", "K-DRP", "A-VNT"]);

    // Refused: a kit the series doesn't offer as optional, junk.
    for (params, says) in [
        (json!({"kit": "K-TT"}), "no optional kit `K-TT`"),
        (json!({"kit": "K-NONE", "picked": false}), "no optional kit `K-NONE`"),
        (json!({"kit": "K-RC1", "picked": "maybe"}), "picked"),
        (json!({"kit": 3}), "kit"),
        (json!({"picked": true}), "kit"),
    ] {
        let state = state(&s);
        let e = s.execute("position.pickOptionalKit", &params).unwrap_err();
        assert!(e.to_string().contains(says), "{params}: {e}");
        assert!(state == self::state(&s));
    }
    // A kit the series no longer offers is left out of the bill, and can be taken off.
    s.job_mut()
        .unwrap()
        .update_position(id, |p| {
            p.optional_kits.push("K-OLD".into());
            Ok(())
        })
        .unwrap();
    assert!(ex(&mut s, "calc.position", json!({"id": id}))["warnings"].to_string().contains("K-OLD"));
    assert_eq!(ex(&mut s, "position.pickOptionalKit", json!({"kit": "K-OLD", "picked": false}))["optional_kits"], json!(["K-RC2", "K-DRP", "A-VNT"]));

    // The picks go with the job to its file and back.
    let text = serde_json::to_string(s.job().unwrap()).unwrap();
    assert_eq!(serde_json::from_str::<framecraft_doc::Job>(&text).unwrap().position(id).unwrap().optional_kits, ["K-RC2", "K-DRP", "A-VNT"]);
}

/// A job item takes one of the catalog's hardware sets: each sash the set fits takes the set's kit
/// for its hand, measured at the kit's own handle height unless the item gives one; a set or a
/// height the catalog can't use is refused, and each change is one undo step.
#[test]
fn an_item_takes_a_hardware_set() {
    let mut s = Session::new();
    let id = window(&mut s);
    let qty = |s: &mut Session, code: &str| {
        let m = ex(s, "calc.position", json!({"id": id}));
        m["accessories"].as_array().unwrap().iter().find(|a| a["code"] == code).map_or(0.0, |a| a["qty"].as_f64().unwrap())
    };
    let warned = |s: &mut Session, says: &str| ex(s, "calc.position", json!({"id": id}))["warnings"].to_string().contains(says);
    let hardware = ex(&mut s, "catalog.info", json!({}))["hardware"].clone();
    assert_eq!(hardware, json!([{"code": "HW-TT", "description": "Tilt-turn hardware by sash size", "maker": "Demo", "applies": "tilt_turn"}]));

    let before = s.undo_depth().0;
    assert_eq!(ex(&mut s, "position.setHardware", json!({"hardware": " HW-TT "})), json!({"id": id, "hardware": "HW-TT", "handle": 0.0}));
    // A fixed light takes none of it.
    assert_eq!(qty(&mut s, "A-TTL"), 0.0);
    assert!(warned(&mut s, "hardware set HW-TT fits none of the item's sashes"));
    ex(&mut s, "style.setOpening", json!({"id": id, "opening": "tilt_turn_left"}));
    assert_eq!([qty(&mut s, "A-TTL"), qty(&mut s, "A-TTR"), qty(&mut s, "A-RCP"), qty(&mut s, "A-VNT")], [1.0, 0.0, 3.0, 0.0]);
    ex(&mut s, "style.setOpening", json!({"id": id, "opening": "tilt_turn_right"}));
    assert_eq!([qty(&mut s, "A-TTL"), qty(&mut s, "A-TTR"), qty(&mut s, "A-RCP")], [0.0, 1.0, 3.0]);
    assert!(!warned(&mut s, "hardware set"));
    // Its option is picked like any kit's.
    let k = ex(&mut s, "position.kitChoices", json!({}));
    assert!(k["kits"].as_array().unwrap().iter().any(|k| k["kit"] == "K-HWR" && k["groups"][0]["group"] == "Ventilation"), "{k}");
    ex(&mut s, "position.pickKit", json!({"kit": "K-HWR", "group": "Ventilation", "items": ["A-VNT"]}));
    assert_eq!(qty(&mut s, "A-VNT"), 1.0);

    // A handle the kit has nothing for at this size takes no locking points, and says so.
    ex(&mut s, "position.setHardware", json!({"handle": 400}));
    assert_eq!((qty(&mut s, "A-RCP"), qty(&mut s, "A-TTR")), (0.0, 1.0));
    assert!(warned(&mut s, "kit K-HWR has nothing for a handle at 400 mm"));
    ex(&mut s, "position.setHardware", json!({"id": id, "handle": 500}));
    assert_eq!(qty(&mut s, "A-RCP"), 3.0);
    ex(&mut s, "position.setHardware", json!({"handle": 0}));
    // Taller than the kit's table: no handle height to measure it at.
    ex(&mut s, "style.resize", json!({"id": id, "height": 3000}));
    assert_eq!(qty(&mut s, "A-RCP"), 0.0);
    assert!(warned(&mut s, "kit K-HWR has no handle height for a"));
    ex(&mut s, "edit.undo", json!({}));
    assert_eq!(qty(&mut s, "A-RCP"), 3.0);
    ex(&mut s, "position.setHardware", json!({"handle": 500}));

    // Refused: a set the catalog doesn't have, a handle out of range, junk.
    for (params, says) in [
        (json!({"hardware": "HW-NONE"}), "catalog.info"),
        (json!({"handle": -1}), "handle must be 0 to"),
        (json!({"handle": 1e9}), "handle must be 0 to"),
        (json!({"hardware": 3}), "hardware"),
        (json!({"handle": "high"}), "handle"),
    ] {
        let state = state(&s);
        let e = s.execute("position.setHardware", &params).unwrap_err();
        assert!(e.to_string().contains(says), "{params}: {e}");
        assert!(state == self::state(&s));
    }

    // The set and the height go with the job to its file and back; "" takes the set off.
    let text = serde_json::to_string(s.job().unwrap()).unwrap();
    let back = serde_json::from_str::<framecraft_doc::Job>(&text).unwrap();
    assert_eq!((back.position(id).unwrap().hardware.as_str(), back.position(id).unwrap().handle), ("HW-TT", 500.0));
    ex(&mut s, "position.setHardware", json!({"hardware": ""}));
    assert_eq!((qty(&mut s, "A-TTR"), qty(&mut s, "A-RCP")), (0.0, 0.0));
    assert_eq!(s.undo_depth().0, before + 9);
}

#[test]
fn printouts_and_pictures_are_written() {
    let f = Fixture::new("export");
    let mut s = Session::new();
    window(&mut s);
    ex(&mut s, "style.addMullion", json!({}));
    ex(&mut s, "style.setOpening", json!({"cell": "1", "opening": "tilt_turn_right"}));
    f.run(|| {
        let r = ex(&mut s, "export.pdf", json!({"path": f.p("job.pdf")}));
        assert_eq!(r["printouts"].as_array().unwrap().len(), framecraft_pdf::Printout::ALL.len());
        let r = ex(&mut s, "export.pdf", json!({"path": f.p("two.pdf"), "printouts": "estimate,cutting-list,estimate"}));
        assert_eq!(r["printouts"], json!(["estimate", "cutting-list"]));
        assert!(s.execute("export.pdf", &json!({"path": f.p("x.pdf"), "printouts": ["receipt"]})).is_err());
        assert!(s.execute("export.pdf", &json!({"path": f.p("x.pdf"), "printouts": []})).is_err());
        for (cmd, name) in [
            ("print.styleSheets", "s.pdf"),
            ("print.materials", "m.pdf"),
            ("print.cuttingList", "c.pdf"),
            ("print.barPlan", "b.pdf"),
            ("print.estimate", "e.pdf"),
        ] {
            ex(&mut s, cmd, json!({"path": f.p(name)}));
            assert!(std::fs::read(f.p(name)).unwrap().starts_with(b"%PDF"), "{cmd}");
        }
        let r = ex(&mut s, "export.png", json!({"path": f.p("w.png"), "width": 400, "height": 300, "scale": 2}));
        assert_eq!((r["width"].as_f64(), r["height"].as_f64()), (Some(800.0), Some(600.0)));
        assert_eq!(r["toScale"], true);
        assert!(std::fs::read(f.p("w.png")).unwrap().starts_with(b"\x89PNG"));
        assert!(s.execute("export.png", &json!({"path": f.p("w.png"), "width": 1e9})).is_err());
        // Outside the root: refused, nothing written.
        assert!(s.execute("export.pdf", &json!({"path": f.outside("job.pdf")})).is_err());
        assert!(!std::path::Path::new(&f.outside("job.pdf")).exists());
    });
    assert!(std::fs::read(f.p("job.pdf")).unwrap().starts_with(b"%PDF"));
    assert_eq!(s.undo_depth(), (3, 0), "printing is no edit");
}

#[test]
fn catalogs_export_import_and_switch() {
    let f = Fixture::new("catalogs");
    let mut s = Session::new();
    let id = window(&mut s);
    f.run(|| {
        let list = ex(&mut s, "catalog.list", json!({}));
        assert_eq!(list[0]["id"], "demo");
        assert_eq!(list[0]["active"], true);
        ex(&mut s, "catalog.export", json!({"path": f.p("copy.toml")}));
        let r = ex(&mut s, "catalog.import", json!({"path": f.p("copy.toml"), "id": "copy"}));
        assert_eq!((r["id"].as_str(), r["replaced"].as_bool()), (Some("copy"), Some(false)));
        let r = ex(&mut s, "catalog.import", json!({"path": f.p("copy.toml"), "id": "copy"}));
        assert_eq!(r["replaced"], true);
        assert!(s.execute("catalog.import", &json!({"path": f.p("missing.fpz")})).is_err());
        assert!(s.execute("catalog.import", &json!({"path": f.outside("x.toml")})).is_err());
    });
    assert_eq!(s.catalogs.len(), 2);
    // Importing is no edit of the job; switching is, and the same codes resolve in the copy.
    assert_eq!(s.undo_depth(), (1, 0));
    let r = ex(&mut s, "catalog.use", json!({"id": "copy"}));
    assert_eq!(r["missing"], json!([]));
    assert_eq!(s.doc().unwrap().catalog.id, "copy");
    assert_eq!(s.job().unwrap().catalog, "copy");
    assert_eq!(s.undo_depth(), (2, 0));
    let info = ex(&mut s, "catalog.info", json!({}));
    assert_eq!(info["series"][0]["code"], "D70");
    ex(&mut s, "calc.position", json!({"id": id}));
    assert!(s.undo().unwrap());
    assert_eq!(s.doc().unwrap().catalog.id, "demo");
    assert!(s.execute("catalog.use", &json!({"id": "nope"})).is_err());
}

#[test]
fn a_catalog_without_the_jobs_codes_says_which_are_missing() {
    let f = Fixture::new("missing");
    let other = framecraft_catalog::DEMO70_TOML.replace("id = \"demo\"", "id = \"other\"").replace("\"G32\"", "\"G33\"");
    std::fs::write(f.p("other.toml"), other).unwrap();
    let mut s = Session::new();
    let id = window(&mut s);
    ex(&mut s, "position.set", json!({"id": id, "glass": "G32"}));
    f.run(|| ex(&mut s, "catalog.import", json!({"path": f.p("other.toml")})));
    let r = ex(&mut s, "catalog.use", json!({"id": "other"}));
    let missing = r["missing"].as_array().unwrap();
    assert_eq!(missing.len(), 1, "{r}");
    assert!(missing[0].as_str().unwrap().contains("glass `G32`"), "{r}");
}

#[test]
fn jobs_save_open_and_close() {
    let f = Fixture::new("files");
    let mut s = Session::new();
    window(&mut s);
    ex(&mut s, "job.set", json!({"description": "Synthetic house"}));
    f.run(|| {
        let r = ex(&mut s, "file.saveAs", json!({"path": f.p("house")}));
        assert!(r["path"].as_str().unwrap().ends_with("house.framecraft"), "{r}");
        assert!(!s.ds().unwrap().dirty());
        // Already open: brought to the front, not opened twice.
        let r = ex(&mut s, "file.open", json!({"path": f.p("house.framecraft")}));
        assert_eq!(r["alreadyOpen"], true);
        ex(&mut s, "file.new", json!({}));
        assert_eq!(s.docs.len(), 2);
        assert_eq!(positions(&s), 0);
        ex(&mut s, "file.close", json!({"uid": 1}));
        assert_eq!(s.docs.len(), 1);
        let r = ex(&mut s, "file.open", json!({"path": f.p("house.framecraft")}));
        assert_eq!(r["positions"], 1);
        assert_eq!(s.job().unwrap().description, "Synthetic house");
        assert!(s.execute("file.open", &json!({"path": f.p("demo.toml")})).is_err());
        assert!(s.execute("file.saveAs", &json!({"path": f.outside("house.framecraft")})).is_err());
    });
    // An unsaved change keeps the job open unless discarded.
    window(&mut s);
    let uid = s.ds().unwrap().uid;
    assert!(s.execute("file.close", &json!({})).is_err());
    ex(&mut s, "file.close", json!({"discard": true}));
    assert!(s.docs.iter().all(|d| d.uid != uid));
    ex(&mut s, "file.close", json!({}));
    assert!(s.docs.is_empty());
    // With no job open, job commands say so.
    assert!(matches!(s.execute("position.list", &json!({})), Err(EngineError::NoDocument)));
}

#[test]
fn job_data_pricing_and_status() {
    let mut s = Session::new();
    ex(&mut s, "job.setCustomer", json!({"name": "Synthetic Customer", "city": "Testville"}));
    ex(&mut s, "job.setStatus", json!({"status": "order"}));
    assert!(s.execute("job.setStatus", &json!({"status": "lost"})).is_err());
    ex(&mut s, "job.setPricing", json!({"discount": 10, "vat": 22}));
    assert!(s.execute("job.setPricing", &json!({"discount": 250})).is_err());
    ex(&mut s, "job.setCutting", json!({"kerf": 3}));
    assert!(s.execute("job.setCutting", &json!({"kerf": -1})).is_err());
    let info = ex(&mut s, "job.info", json!({}));
    assert_eq!(info["customer"]["name"], "Synthetic Customer");
    assert_eq!(s.undo_depth(), (4, 0));
}

#[test]
fn set_language_switches_the_interface_and_refuses_unknown_codes() {
    let mut s = Session::new();
    let r = s.execute("app.setLanguage", &json!({"lang": "it-IT"})).unwrap();
    assert_eq!(r, json!({"language": "it", "name": "Italiano"}));
    assert_eq!(framecraft_i18n::current(), framecraft_i18n::Lang::It);
    s.execute("app.setLanguage", &json!({"lang": "en"})).unwrap();
    assert_eq!(framecraft_i18n::current(), framecraft_i18n::Lang::En);
    assert!(s.execute("app.setLanguage", &json!({"lang": "klingon"})).is_err());
    assert!(s.execute("app.setLanguage", &json!({})).is_err());
}

#[test]
fn a_printout_takes_its_own_language() {
    let dir = std::env::temp_dir().join(format!("framecraft-lang-pdf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::new();
    s.execute("position.add", &json!({"width": 1200, "height": 1400})).unwrap();
    let path = dir.join("j.pdf").to_string_lossy().into_owned();
    let it = s.execute("export.pdf", &json!({"path": path, "lang": "it", "printouts": ["estimate"]})).unwrap();
    assert_eq!(it["language"], "it");
    let en = s.execute("print.estimate", &json!({"path": path, "lang": "en"})).unwrap();
    assert_eq!(en["language"], "en");
    assert_ne!(it["bytes"], en["bytes"], "the Italian estimate reads differently");
    for junk in [json!("klingon"), json!(3)] {
        assert!(s.execute("export.pdf", &json!({"path": path, "lang": junk})).is_err());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
