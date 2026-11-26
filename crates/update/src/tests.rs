use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::*;

fn v(s: &str) -> Version {
    Version::parse(s).unwrap()
}

#[test]
fn versions_order_as_semver() {
    assert!(v("0.2.0") > v("0.1.9"));
    assert!(v("v1.0.0") == v("1.0.0"));
    assert!(v("1.0.0-beta.2") < v("1.0.0"));
    assert!(v("1.0.0-beta.2") < v("1.0.0-beta.11"));
    assert!(v("1.0.0-alpha") < v("1.0.0-alpha.1"));
    assert!(v("1.0.0-1") < v("1.0.0-alpha"));
    assert!(v("0.10.0") > v("0.9.0"));
    assert_eq!(v("1.2.3+build.5"), v("1.2.3"));
    assert_eq!(v("1.2.3-rc.1").to_string(), "1.2.3-rc.1");
    for bad in ["", "v", "1", "1.2", "1.2.3.4", "1.2.x", "-1.2.3", "1.2.3-", "1.2.3-a..b", "1.2.3-ü", "1.2.99999999999999999999999"] {
        assert_eq!(Version::parse(bad), None, "{bad:?}");
    }
    assert_eq!(Version::parse(&"9".repeat(200)), None);
}

fn release_json(tag: &str, assets: &str) -> String {
    format!(
        r#"{{"tag_name":"{tag}","name":"FrameCraft {tag}","html_url":"https://github.com/o/r/releases/tag/{tag}","body":"Notes","draft":false,"prerelease":false,"assets":[{assets}]}}"#
    )
}

fn exe_asset(digest: Option<&str>, size: u64) -> String {
    let d = digest.map(|d| format!(r#","digest":"sha256:{d}""#)).unwrap_or_default();
    format!(
        r#"{{"name":"framecraft-windows-x64.exe","url":"https://api.github.com/repos/o/r/releases/assets/7","browser_download_url":"https://github.com/o/r/releases/download/v9.0.0/framecraft-windows-x64.exe","size":{size}{d}}}"#
    )
}

#[test]
fn parses_a_github_release() {
    let digest = "AB".repeat(32);
    let r = Release::parse(release_json("v9.0.0", &exe_asset(Some(&digest), 12)).as_bytes()).unwrap();
    assert_eq!(r.version, v("9.0.0"));
    assert_eq!(r.name, "FrameCraft v9.0.0");
    assert_eq!(r.page, "https://github.com/o/r/releases/tag/v9.0.0");
    assert_eq!(r.notes, "Notes");
    let a = r.asset(WINDOWS_ASSET).unwrap();
    // The API address, which a token can reach in a private repository.
    assert_eq!(a.url, "https://api.github.com/repos/o/r/releases/assets/7");
    assert_eq!(a.size, 12);
    assert_eq!(a.sha256.as_deref(), Some("ab".repeat(32).as_str()));
}

#[test]
fn refuses_what_is_not_a_published_release() {
    assert!(Release::parse(b"not json").is_err());
    assert!(Release::parse(br#"{"tag_name":"nightly"}"#).is_err());
    assert!(Release::parse(br#"{"name":"no tag"}"#).is_err());
    assert!(Release::parse(br#"{"tag_name":"v1.0.0","draft":true}"#).is_err());
    assert!(Release::parse(br#"{"tag_name":"v1.0.0","prerelease":true}"#).is_err());
    // An asset with a plain-http or odd address is left out; a bad digest is no digest.
    let r = Release::parse(br#"{"tag_name":"v1.0.0","html_url":"http://x","assets":[{"name":"a","browser_download_url":"http://x/a"},{"name":"b","browser_download_url":"https://x/b c"},{"name":"c","browser_download_url":"https://x/c","digest":"sha256:zz"},{"url":"https://api.github.com/x"}]}"#).unwrap();
    assert_eq!(r.page, "");
    assert_eq!(r.assets.len(), 1);
    assert_eq!(r.assets[0].name, "c");
    assert_eq!(r.assets[0].sha256, None);
}

#[test]
fn sources() {
    assert_eq!(Source::parse("owner/repo").unwrap(), Source::GitHub("owner/repo".into()));
    assert_eq!(Source::parse(" ").unwrap(), Source::default());
    assert_eq!(Source::default().latest_url(), format!("https://api.github.com/repos/{DEFAULT_REPO}/releases/latest"));
    assert_eq!(Source::parse("https://mirror.example/latest.json").unwrap().latest_url(), "https://mirror.example/latest.json");
    for bad in ["owner", "a/b/c", "../x", "o/..", "http://x/y", "o/r?x", "https://a b", "o w/r"] {
        assert!(Source::parse(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn assess_compares_with_the_running_version() {
    let r = Release::parse(release_json("v9.0.0", &exe_asset(None, 1)).as_bytes()).unwrap();
    assert!(matches!(assess(&v("9.0.0"), r.clone(), Some(WINDOWS_ASSET)), Check::UpToDate { .. }));
    assert!(matches!(assess(&v("10.0.0"), r.clone(), Some(WINDOWS_ASSET)), Check::UpToDate { .. }));
    let Check::Available { asset, .. } = assess(&v("8.9.9"), r.clone(), Some(WINDOWS_ASSET)) else { panic!() };
    assert_eq!(asset.unwrap().name, WINDOWS_ASSET);
    // A system releases carry nothing for still hears of the release.
    let Check::Available { asset, .. } = assess(&v("8.9.9"), r, None) else { panic!() };
    assert_eq!(asset, None);
    assert_eq!(asset_name_for("windows", "x86_64"), Some(WINDOWS_ASSET));
    assert_eq!(asset_name_for("windows", "aarch64"), Some(WINDOWS_ASSET));
    assert_eq!(asset_name_for("windows", "x86"), None);
    assert_eq!(asset_name_for("linux", "x86_64"), None);
}

/// Answers from memory; records what was asked.
#[derive(Default)]
struct Fake {
    bodies: BTreeMap<String, Vec<u8>>,
    asked: RefCell<Vec<String>>,
}

impl Fetch for Fake {
    fn get(&self, url: &str, _accept: &str, max: u64) -> Result<Vec<u8>, Error> {
        self.asked.borrow_mut().push(url.to_string());
        let b = self.bodies.get(url).cloned().ok_or(Error::NoRelease)?;
        if b.len() as u64 > max { Err(Error::Fetch("too big".into())) } else { Ok(b) }
    }
    fn download(&self, url: &str, accept: &str, dest: &Path, max: u64, progress: &AtomicU64, cancel: &AtomicBool) -> Result<(), Error> {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let b = self.get(url, accept, max)?;
        std::fs::write(dest, &b).map_err(|e| Error::Io(e.to_string()))?;
        progress.store(b.len() as u64, Ordering::Relaxed);
        Ok(())
    }
}

fn sha_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("framecraft-update-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const NEW_EXE: &[u8] = b"MZ new version";
const ASSET_URL: &str = "https://api.github.com/repos/o/r/releases/assets/7";

fn fake_with(release: &str) -> Fake {
    let mut f = Fake::default();
    f.bodies.insert("https://api.github.com/repos/o/r/releases/latest".into(), release.as_bytes().to_vec());
    f.bodies.insert(ASSET_URL.into(), NEW_EXE.to_vec());
    f
}

#[test]
fn check_reads_the_latest_release() {
    let f = fake_with(&release_json("v99.0.0", &exe_asset(None, 1)));
    let c = check(&f, &Source::GitHub("o/r".into()), &v("0.1.0")).unwrap();
    assert!(matches!(c, Check::Available { ref release, .. } if release.tag == "v99.0.0"));
    assert_eq!(check(&Fake::default(), &Source::GitHub("o/r".into()), &v("0.1.0")), Err(Error::NoRelease));
}

#[test]
fn install_swaps_in_a_verified_download() {
    let d = dir("install");
    let exe = d.join("framecraft.exe");
    std::fs::write(&exe, b"MZ old version").unwrap();
    let f = fake_with(&release_json("v99.0.0", &exe_asset(Some(&sha_hex(NEW_EXE)), NEW_EXE.len() as u64)));
    let r = Release::parse(&f.bodies["https://api.github.com/repos/o/r/releases/latest"]).unwrap();
    let a = r.asset(WINDOWS_ASSET).unwrap().clone();
    let progress = AtomicU64::new(0);
    install(&f, &r, &a, &exe, &progress, &AtomicBool::new(false)).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), NEW_EXE);
    assert_eq!(progress.load(Ordering::Relaxed), NEW_EXE.len() as u64);
    assert!(!d.join("framecraft.exe.download").exists());
    // Unix removes the old file at once (Windows would keep it for `cleanup`).
    #[cfg(unix)]
    assert!(!d.join("framecraft.exe.old").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&exe).unwrap().permissions().mode() & 0o777, 0o755);
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn install_refuses_a_download_that_does_not_match() {
    let d = dir("mismatch");
    let exe = d.join("framecraft.exe");
    let old = b"MZ old version";
    let progress = AtomicU64::new(0);
    let no = AtomicBool::new(false);
    type Want = fn(&Error) -> bool;
    let cases: Vec<(String, Want)> = vec![
        // Wrong checksum.
        (exe_asset(Some(&"0".repeat(64)), NEW_EXE.len() as u64), |e| matches!(e, Error::Checksum { .. })),
        // Wrong size.
        (exe_asset(Some(&sha_hex(NEW_EXE)), 3), |e| matches!(e, Error::Size { .. })),
        // No checksum anywhere.
        (exe_asset(None, NEW_EXE.len() as u64), |e| *e == Error::NoChecksum),
    ];
    for (asset, want) in cases {
        std::fs::write(&exe, old).unwrap();
        let f = fake_with(&release_json("v99.0.0", &asset));
        let r = Release::parse(&f.bodies["https://api.github.com/repos/o/r/releases/latest"]).unwrap();
        let a = r.asset(WINDOWS_ASSET).unwrap().clone();
        let e = install(&f, &r, &a, &exe, &progress, &no).unwrap_err();
        assert!(want(&e), "{e:?}");
        assert_eq!(std::fs::read(&exe).unwrap(), old, "the running executable is kept");
        assert!(!d.join("framecraft.exe.download").exists());
    }
    // Not an executable, though the checksum matches.
    let text = b"<html>error page</html>";
    let mut f = fake_with(&release_json("v99.0.0", &exe_asset(Some(&sha_hex(text)), text.len() as u64)));
    f.bodies.insert(ASSET_URL.into(), text.to_vec());
    let r = Release::parse(&f.bodies["https://api.github.com/repos/o/r/releases/latest"]).unwrap();
    let a = r.asset(WINDOWS_ASSET).unwrap().clone();
    assert_eq!(install(&f, &r, &a, &exe, &progress, &no), Err(Error::NotExecutable));
    assert_eq!(std::fs::read(&exe).unwrap(), old);
    // Cancelled.
    assert_eq!(install(&f, &r, &a, &exe, &progress, &AtomicBool::new(true)), Err(Error::Cancelled));
    assert_eq!(std::fs::read(&exe).unwrap(), old);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_checksum_may_come_from_a_sha256_file() {
    let sums = format!("{}  framecraft-windows-x64.exe\n", sha_hex(NEW_EXE).to_uppercase());
    let assets = format!(
        r#"{},{{"name":"framecraft-windows-x64.exe.sha256","url":"https://api.github.com/repos/o/r/releases/assets/8","size":{}}}"#,
        exe_asset(None, NEW_EXE.len() as u64),
        sums.len()
    );
    let mut f = fake_with(&release_json("v99.0.0", &assets));
    f.bodies.insert("https://api.github.com/repos/o/r/releases/assets/8".into(), sums.into_bytes());
    let r = Release::parse(&f.bodies["https://api.github.com/repos/o/r/releases/latest"]).unwrap();
    let a = r.asset(WINDOWS_ASSET).unwrap();
    assert_eq!(expected_sha256(&f, &r, a).unwrap(), sha_hex(NEW_EXE));
}

#[test]
fn a_build_from_source_is_not_replaced() {
    let d = dir("dev");
    let exe = d.join("release").join("framecraft");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"old").unwrap();
    assert!(!dev_build(&exe));
    std::fs::write(d.join("CACHEDIR.TAG"), b"Signature: 8a477f597d28d172789f06886806bc55").unwrap();
    assert!(dev_build(&exe));
    let f = fake_with(&release_json("v99.0.0", &exe_asset(Some(&sha_hex(NEW_EXE)), NEW_EXE.len() as u64)));
    let r = Release::parse(&f.bodies["https://api.github.com/repos/o/r/releases/latest"]).unwrap();
    let a = r.asset(WINDOWS_ASSET).unwrap().clone();
    assert_eq!(install(&f, &r, &a, &exe, &AtomicU64::new(0), &AtomicBool::new(false)), Err(Error::DevBuild));
    assert!(f.asked.borrow().is_empty(), "nothing is downloaded");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn swap_and_cleanup() {
    let d = dir("swap");
    let exe = d.join("app.exe");
    std::fs::write(&exe, b"old").unwrap();
    // Leftovers of an earlier update.
    std::fs::write(d.join("app.exe.old"), b"older").unwrap();
    std::fs::write(d.join("app.exe.old.3"), b"older").unwrap();
    std::fs::write(d.join("app.exe.download"), b"partial").unwrap();
    let new = d.join("incoming");
    std::fs::write(&new, b"new").unwrap();
    swap(&exe, &new).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"new");
    assert!(!new.exists());
    cleanup(&exe);
    let left: Vec<String> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, vec!["app.exe".to_string()]);
    // A missing new file leaves the old executable in place.
    assert!(swap(&exe, &d.join("missing")).is_err());
    assert_eq!(std::fs::read(&exe).unwrap(), b"new");
    let _ = std::fs::remove_dir_all(&d);
}

/// The variable that makes [`sleeps_until_told`] wait (it names the file that ends the wait).
const WAIT_VAR: &str = "FRAMECRAFT_UPDATE_TEST_WAIT";

/// Run by [`a_running_executable_is_swapped_out`] in a copy of this test binary: it stays running
/// until told. On its own it returns at once.
#[test]
#[ignore = "a helper process, run by a_running_executable_is_swapped_out"]
fn sleeps_until_told() {
    let Some(stop) = std::env::var_os(WAIT_VAR).map(PathBuf::from) else { return };
    std::fs::write(stop.with_extension("started"), b"").unwrap();
    let start = std::time::Instant::now();
    while !stop.exists() && start.elapsed() < std::time::Duration::from_secs(30) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn a_running_executable_is_swapped_out() {
    // What an update does to FrameCraft while it runs: Windows refuses to overwrite or delete a
    // running executable, but lets it be renamed.
    let d = dir("running");
    let exe = d.join(if cfg!(windows) { "app.exe" } else { "app" });
    std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
    let stop = d.join("stop");
    let mut child = std::process::Command::new(&exe)
        .args(["--ignored", "--exact", "tests::sleeps_until_told", "--test-threads=1"])
        .env(WAIT_VAR, &stop)
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let start = std::time::Instant::now();
    while !stop.with_extension("started").exists() && start.elapsed() < std::time::Duration::from_secs(30) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(stop.with_extension("started").exists(), "the copy did not start");
    let new = d.join("incoming");
    std::fs::write(&new, b"MZ new version").unwrap();
    swap(&exe, &new).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"MZ new version", "the new version has the name");
    let old = d.join(format!("{}.old", exe.file_name().unwrap().to_string_lossy()));
    if cfg!(windows) {
        assert!(old.exists(), "Windows keeps the running file until it exits");
    }
    std::fs::write(&stop, b"").unwrap();
    assert!(child.wait().unwrap().success());
    cleanup(&exe);
    assert!(!old.exists(), "the next start removes the old file");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn curl_never_puts_the_token_on_its_command_line() {
    let c = Curl::new().with_token(Some("ghp_secretTOKEN123"));
    assert!(c.has_token());
    let api = "https://api.github.com/repos/o/r/releases/latest";
    let args: Vec<String> = c.args(api, ACCEPT_JSON, 10, None, 5).iter().map(|a| a.to_string_lossy().into_owned()).collect();
    assert!(!args.iter().any(|a| a.contains("secret")), "{args:?}");
    assert!(args.windows(2).any(|w| w[0] == "--config" && w[1] == "-"));
    assert!(args.windows(2).any(|w| w[0] == "--proto" && w[1] == "=https"));
    assert!(args.windows(2).any(|w| w[0] == "--max-filesize" && w[1] == "10"));
    assert_eq!(args.last().map(String::as_str), Some(api));
    assert_eq!(c.config(api).as_deref(), Some("header = \"Authorization: Bearer ghp_secretTOKEN123\"\n"));
    // Not to another host.
    let other = "https://mirror.example/latest.json";
    assert_eq!(c.config(other), None);
    assert!(!c.args(other, ACCEPT_JSON, 10, None, 5).iter().any(|a| a == "--config"));
    // A token that could break out of the configuration line is ignored.
    assert!(!Curl::new().with_token(Some("abc\"\nurl = \"https://evil")).has_token());
    assert!(!Curl::new().with_token(Some("")).has_token());
}

#[test]
fn curl_failures_read_well() {
    use crate::curl::failure_for_test as failure;
    assert_eq!(
        failure("https://api.github.com/repos/o/r/releases/latest", Some(22), b"curl: (22) The requested URL returned error: 404"),
        Error::NoRelease
    );
    assert!(
        matches!(failure("https://x/y", Some(6), b"curl: (6) Could not resolve host: x"), Error::Fetch(m) if m.starts_with("the server's name could not be resolved"))
    );
    assert!(matches!(failure("https://x/y", None, b""), Error::Fetch(m) if m == "curl exited with a signal"));
    let long = vec![b'a'; 5000];
    assert!(matches!(failure("https://x/y", Some(1), &long), Error::Fetch(m) if m.len() == 300));
}

#[test]
fn curl_refuses_addresses_that_are_not_https() {
    let c = Curl::new();
    for bad in ["http://example.com/x", "file:///etc/passwd", "https://a b", "https://x/\n-o"] {
        assert!(c.get(bad, ACCEPT_JSON, 10).is_err(), "{bad:?}");
    }
}
