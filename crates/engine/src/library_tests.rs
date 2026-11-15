//! The catalog library: catalogs duplicated or imported are kept in a folder, read again the first
//! time a later session uses them, and their edits written back.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::Session;
use crate::library::{self, Library};

fn ex(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

/// A fresh folder for one test, removed afterwards.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("framecraft-library-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    fn lib(&self) -> PathBuf {
        self.0.join("lib")
    }

    /// A session with a job open and the library in this folder.
    fn session(&self) -> Session {
        let mut s = Session::new();
        s.library = Some(Library::open(self.lib()).unwrap());
        s
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn rate(s: &mut Session, id: &str) -> f64 {
    s.catalog(id).unwrap().treatment("T-PWD").unwrap().price_kg
}

#[test]
fn a_duplicate_and_its_edits_outlive_the_session() {
    let d = Dir::new("keep");
    let mut s = d.session();
    assert_eq!(ex(&mut s, "catalog.duplicate", json!({"new_id": "mine", "name": "My catalog"}))["saved"], true);
    ex(&mut s, "catalog.setRecord", json!({"catalog": "mine", "table": "treatments", "code": "T-PWD", "fields": {"price_kg": 0.9}}));
    drop(s);
    assert!(!d.lib().join("demo.toml").exists(), "the bundled demo is never written");

    let mut s = d.session();
    let listed = ex(&mut s, "catalog.list", json!({}));
    let row = listed.as_array().unwrap().iter().find(|r| r["id"] == "mine").unwrap().clone();
    assert_eq!(row["loaded"], false);
    assert_eq!(row["name"], "My catalog");
    assert_eq!(s.catalog_choices().iter().filter(|(id, _)| id == "mine").count(), 1);
    // Used by name, it is read from its file: the edit is there, and reading it is no edit.
    assert_eq!(rate(&mut s, "mine"), 0.9);
    assert!(s.execute("catalog.undo", &json!({})).is_err(), "loading a catalog is not an undo step");
    let listed = ex(&mut s, "catalog.list", json!({}));
    assert_eq!(listed.as_array().unwrap().iter().filter(|r| r["id"] == "mine").count(), 1);
    assert_eq!(listed.as_array().unwrap().iter().find(|r| r["id"] == "mine").unwrap()["loaded"], true);

    // An undone edit is written back too.
    ex(&mut s, "catalog.setRecord", json!({"catalog": "mine", "table": "treatments", "code": "T-PWD", "fields": {"price_kg": 1.5}}));
    ex(&mut s, "catalog.undo", json!({}));
    drop(s);
    let mut s = d.session();
    assert_eq!(rate(&mut s, "mine"), 0.9);
}

#[test]
fn loading_inside_a_command_keeps_the_catalog_after_undo() {
    let d = Dir::new("undo");
    let mut s = d.session();
    ex(&mut s, "catalog.duplicate", json!({"new_id": "a"}));
    ex(&mut s, "catalog.duplicate", json!({"new_id": "b"}));
    drop(s);
    let mut s = d.session();
    // `catalog.setRecord` on `a` loads it, then edits it: the undo restores the old copy, loaded.
    ex(&mut s, "catalog.setRecord", json!({"catalog": "a", "table": "treatments", "code": "T-PWD", "fields": {"price_kg": 2.0}}));
    // `b` is loaded after the edit: the undo must not unload it.
    ex(&mut s, "database.treatments", json!({"catalog": "b"}));
    ex(&mut s, "catalog.undo", json!({}));
    assert!(s.catalogs.iter().any(|c| c.id == "a"));
    assert!(s.catalogs.iter().any(|c| c.id == "b"));
    assert_eq!(rate(&mut s, "a"), 0.4);
    ex(&mut s, "catalog.redo", json!({}));
    assert_eq!(rate(&mut s, "a"), 2.0);
    assert!(s.catalogs.iter().any(|c| c.id == "b"));
}

#[test]
fn a_new_job_and_catalog_use_reach_the_library() {
    let d = Dir::new("use");
    let mut s = d.session();
    ex(&mut s, "catalog.duplicate", json!({"new_id": "shop"}));
    drop(s);
    let mut s = d.session();
    ex(&mut s, "catalog.use", json!({"id": "shop"}));
    assert_eq!(s.doc().unwrap().catalog.id, "shop");
    ex(&mut s, "file.new", json!({"catalog": "shop"}));
    assert_eq!(s.doc().unwrap().catalog.id, "shop");
    assert!(s.execute("catalog.use", &json!({"id": "nowhere"})).is_err());
}

#[test]
fn importing_the_same_file_again_changes_nothing() {
    let d = Dir::new("import");
    let file = d.0.join("Supplier 2024.toml");
    std::fs::write(&file, framecraft_catalog::DEMO70_TOML).unwrap();
    let path = file.to_string_lossy().into_owned();
    let mut s = d.session();
    let id = library::id_from_name("Supplier 2024");
    assert_eq!(id, "supplier-2024");
    let r = ex(&mut s, "catalog.import", json!({"path": path, "id": id}));
    assert_eq!(r["saved"], true);
    assert!(r.get("unchanged").is_none());
    let again = ex(&mut s, "catalog.import", json!({"path": path, "id": id}));
    assert_eq!(again["unchanged"], true);
    let entry = s.library.as_ref().unwrap().entry(&id).unwrap().clone();
    assert_eq!(entry.source, "Supplier 2024.toml");
    let digest = library::digest(framecraft_catalog::DEMO70_TOML.as_bytes());
    assert_eq!(entry.hash, format!("{digest}-v{}", framecraft_format::IMPORT_VERSION));
    // The same file read by an older importer (its digest has no version) is read again.
    let c = s.catalog(&id).unwrap();
    s.library.as_mut().unwrap().save(&c, Some(("Supplier 2024.toml", &digest))).unwrap();
    let newer = ex(&mut s, "catalog.import", json!({"path": path, "id": id}));
    assert!(newer.get("unchanged").is_none());
    // A changed file is imported again.
    std::fs::write(&file, framecraft_catalog::DEMO70_TOML.replace("Demo", "Changed")).unwrap();
    let changed = ex(&mut s, "catalog.import", json!({"path": path, "id": id}));
    assert!(changed.get("unchanged").is_none());
    // Without a library nothing is saved.
    let mut bare = Session::new();
    assert_eq!(ex(&mut bare, "catalog.import", json!({"path": path, "id": "x"}))["saved"], false);
}

#[test]
fn ids_that_cant_name_a_file_are_refused() {
    let d = Dir::new("ids");
    let mut s = d.session();
    for bad in ["../up", "a/b", "a\\b", ".hidden", "", "con sole", "è"] {
        assert!(s.execute("catalog.duplicate", &json!({"new_id": bad})).is_err(), "{bad:?}");
    }
    assert!(!d.0.join("up.toml").exists());
    ex(&mut s, "catalog.duplicate", json!({"new_id": "ok-1.2_x"}));
    assert!(s.execute("catalog.duplicate", &json!({"new_id": "ok-1.2_x"})).is_err(), "taken");
    for (name, id) in [("MAKER_SERIES GIU19", "maker-series-giu19"), ("..", "catalog"), ("--A--b--", "a-b"), ("Ünïcode", "n-code")] {
        assert_eq!(library::id_from_name(name), id);
        assert!(library::valid_id(&library::id_from_name(name)));
    }
}

#[test]
fn a_damaged_library_is_reported_not_overwritten() {
    let d = Dir::new("damaged");
    std::fs::create_dir_all(d.lib()).unwrap();
    std::fs::write(d.lib().join("index.json"), "{ not json").unwrap();
    assert!(Library::open(d.lib()).is_err());
    // Bad and repeated ids in the index are left out; a file that holds another catalog is an error.
    let index = json!({"catalogs": [{"id": "../x"}, {"id": "a"}, {"id": "a"}, {"id": "gone"}]});
    std::fs::write(d.lib().join("index.json"), index.to_string()).unwrap();
    std::fs::write(d.lib().join("a.toml"), framecraft_catalog::DEMO70_TOML).unwrap();
    let mut lib = Library::open(d.lib()).unwrap();
    assert_eq!(lib.entries().iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["a", "gone"]);
    assert!(lib.load("a").unwrap_err().to_string().contains("holds catalog `demo`"));
    assert!(lib.load("gone").is_err());
    let mut s = Session::new();
    s.library = Some(lib);
    assert!(s.catalog("gone").is_err());
    assert!(s.execute("database.profiles", &json!({"catalog": "gone"})).is_err());
}
