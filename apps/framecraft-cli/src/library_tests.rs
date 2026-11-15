use std::process::ExitCode;

use framecraft_engine::library::Library;

use super::{id_of, import};

fn demo() -> String {
    format!("{}/../../data/catalogs/demo70.toml", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn ids_come_from_file_names() {
    assert_eq!(id_of("suppliers/SUPPLIER_2024 (v2).FPZ"), "supplier-2024-v2");
    assert_eq!(id_of("___.fpz"), "catalog");
}

#[test]
fn import_fills_the_library_and_a_bad_file_fails_alone() {
    let dir = std::env::temp_dir().join(format!("framecraft-cli-lib-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let lib = dir.to_string_lossy().into_owned();
    let missing = dir.join("no-such-file.fpz").to_string_lossy().into_owned();

    assert_eq!(import(&[demo()], Some(&lib)).unwrap(), ExitCode::SUCCESS);
    let l = Library::open(&dir).unwrap();
    assert_eq!(l.entries().len(), 1);
    assert_eq!(l.entries()[0].id, "demo70");
    assert_eq!(l.entries()[0].source, "demo70.toml");

    // Again, plus a file that can't be read: the good one is unchanged, the run fails.
    assert_eq!(import(&[demo(), missing], Some(&lib)).unwrap(), ExitCode::FAILURE);
    let mut l = Library::open(&dir).unwrap();
    assert_eq!(l.entries().len(), 1);
    assert!(l.load("demo70").unwrap().series.iter().any(|s| !s.profiles.is_empty()));
    let _ = std::fs::remove_dir_all(&dir);
}
