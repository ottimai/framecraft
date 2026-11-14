use std::io::Write;

use framecraft_catalog::demo70;
use framecraft_doc::{CellPath, Dir, Hand, Job, NewPosition, Opening};

use super::{FormatError, VERSION, from_json, import_catalog, load_bytes, read_member, save_bytes, to_json};

fn job() -> Job {
    let mut job = Job::new("J1", "demo");
    job.description = "Kitchen and hall — ground floor".into();
    let id = job
        .add_position(NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: 1200.0, height: 1400.0, qty: 2 })
        .unwrap();
    job.update_position(id, |p| {
        p.style.split(&CellPath::root(), Dir::Vertical, 2)?;
        p.style.set_opening(&CellPath::parse("1").unwrap(), Opening::Casement { hinge: Hand::Right, outward: false })
    })
    .unwrap();
    job
}

fn zip_of(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in members {
        z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap().into_inner()
}

#[test]
fn job_and_catalog_round_trip() {
    let (job, cat) = (job(), demo70().unwrap());
    let bytes = save_bytes(&job, Some(&cat)).unwrap();
    assert!(bytes.starts_with(b"PK"));
    let loaded = load_bytes(&bytes).unwrap();
    assert_eq!(loaded.job, job);
    assert_eq!(loaded.catalog.as_ref(), Some(&cat));
    assert!(loaded.issues.is_empty(), "{:?}", loaded.issues);
    // Without a snapshot.
    let loaded = load_bytes(&save_bytes(&job, None).unwrap()).unwrap();
    assert_eq!((loaded.job, loaded.catalog), (job, None));
}

#[test]
fn saving_is_deterministic() {
    let (job, cat) = (job(), demo70().unwrap());
    assert_eq!(save_bytes(&job, Some(&cat)).unwrap(), save_bytes(&job, Some(&cat)).unwrap());
}

#[test]
fn bare_json_opens() {
    let job = job();
    let text = to_json(&job).unwrap();
    assert!(text.contains("\"format\": \"framecraft\""));
    assert_eq!(load_bytes(text.as_bytes()).unwrap().job, job);
    let bom = format!("\u{feff}{text}");
    assert_eq!(load_bytes(bom.as_bytes()).unwrap().job, job);
}

#[test]
fn newer_and_foreign_files_are_refused() {
    let text = to_json(&job()).unwrap().replacen(&format!("\"version\": {VERSION}"), "\"version\": 99", 1);
    assert_eq!(load_bytes(text.as_bytes()), Err(FormatError::Newer(99)));
    let archive = zip_of(&[("job.json", text.as_bytes())]);
    assert_eq!(load_bytes(&archive), Err(FormatError::Newer(99)));
    for junk in [r#"{"format":"figcraft","version":1,"job":{}}"#, r#"{"version":1}"#, r#"{"format":"framecraft"}"#, "[]", "", "not json"] {
        assert!(matches!(from_json(junk), Err(FormatError::Corrupt(_))), "{junk:?}");
    }
    // A zip without job.json.
    assert!(matches!(load_bytes(&zip_of(&[("other.txt", b"x")])), Err(FormatError::Corrupt(_))));
    // Not UTF-8, not a zip.
    assert!(matches!(load_bytes(&[0xff, 0xfe, 0x00]), Err(FormatError::Corrupt(_))));
}

#[test]
fn an_invalid_job_is_refused_on_save_and_open() {
    let mut bad = job();
    bad.code = String::new();
    assert!(matches!(save_bytes(&bad, None), Err(FormatError::Doc(_))));
    let text = to_json(&job()).unwrap().replacen("\"code\": \"J1\"", "\"code\": \"\"", 1);
    assert!(matches!(load_bytes(text.as_bytes()), Err(FormatError::Doc(_))));
    let text = to_json(&job()).unwrap().replacen("\"width\": 1200.0", "\"width\": -5.0", 1);
    assert!(load_bytes(text.as_bytes()).is_err());
}

#[test]
fn a_damaged_catalog_snapshot_is_left_out_and_reported() {
    let json = to_json(&job()).unwrap();
    for snapshot in [&b"id = 3"[..], b"\xff\xfe", b"id = \"demo\"\n[[glass]]\ncode = \"g\"\nthickness = -1.0"] {
        let loaded = load_bytes(&zip_of(&[("job.json", json.as_bytes()), ("catalog.toml", snapshot)])).unwrap();
        assert_eq!(loaded.catalog, None);
        assert_eq!(loaded.issues.len(), 1, "{:?}", loaded.issues);
    }
    // A snapshot of another catalog opens, with a remark.
    let other = "id = \"other\"\n";
    let loaded = load_bytes(&zip_of(&[("job.json", json.as_bytes()), ("catalog.toml", other.as_bytes())])).unwrap();
    assert!(loaded.catalog.is_some());
    assert!(loaded.issues[0].contains("`other`"), "{:?}", loaded.issues);
}

#[test]
fn oversized_members_are_refused() {
    let bytes = zip_of(&[("big", &[b'x'; 100])]);
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(&bytes[..])).unwrap();
    assert!(matches!(read_member(&mut z, "big", 99), Err(FormatError::Corrupt(_))));
    assert_eq!(read_member(&mut z, "big", 100).unwrap().len(), 100);
}

#[test]
fn junk_never_panics() {
    let good = save_bytes(&job(), Some(&demo70().unwrap())).unwrap();
    // Every prefix and a spread of single-byte corruptions of a real file.
    for cut in (0..good.len()).step_by(7) {
        let _ = load_bytes(&good[..cut]);
    }
    let mut seed = 0x9e37_79b9_u32;
    for _ in 0..300 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let mut b = good.clone();
        let at = seed as usize % b.len();
        b[at] ^= (seed >> 24) as u8 | 1;
        let _ = load_bytes(&b);
        let _ = import_catalog("x.fpz", &b);
    }
}

#[test]
fn import_catalog_reads_toml_and_refuses_junk() {
    let text = demo70().unwrap().to_toml().unwrap();
    let import = import_catalog("demo70.toml", text.as_bytes()).unwrap();
    assert_eq!(import.catalog, demo70().unwrap());
    assert_eq!((import.report.series, import.report.profiles), (1, import.catalog.series[0].profiles.len()));
    assert!(import_catalog("x", &[0xff, 0x00]).is_err());
    assert!(matches!(import_catalog("x", b"id = 1"), Err(FormatError::Catalog(_))));
    assert!(matches!(import_catalog("x.fpz", b"PK\x03\x04junk"), Err(FormatError::Corrupt(_))));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn files_save_atomically_and_open() {
    let dir = std::env::temp_dir().join(format!("framecraft-format-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("job.framecraft");
    let (job, cat) = (job(), demo70().unwrap());
    super::save_file(&job, Some(&cat), &path).unwrap();
    // Saving again replaces the file.
    super::save_file(&job, None, &path).unwrap();
    let loaded = super::load_file(&path).unwrap();
    assert_eq!((loaded.job, loaded.catalog), (job, None));
    assert!(matches!(super::load_file(&dir.join("missing.framecraft")), Err(FormatError::Io(_))));
    let _ = std::fs::remove_dir_all(&dir);
}
