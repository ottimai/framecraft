//! Command-line parsing: jobs, the control port and the automation roots.

use crate::args::{Args, file_url_path, parse};

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(ToString::to_string).collect()
}

#[test]
fn files_and_the_control_port() {
    assert_eq!(parse(&args(&[])), Args::default());
    let a = parse(&args(&["--control", "4242", "a.framecraft", "b.framecraft"]));
    assert_eq!(a, Args { control: Some(4242), files: args(&["a.framecraft", "b.framecraft"]), ..Args::default() });
    // A missing or bad port is ignored, not taken as a file.
    assert_eq!(parse(&args(&["--control"])), Args::default());
    assert_eq!(parse(&args(&["--control", "nope"])).control, None);
    assert_eq!(parse(&args(&["--control", "70000"])).control, None, "not a port");
}

#[test]
fn the_control_port_accepts_the_equals_form() {
    let a = parse(&args(&["--control=7980", "a.framecraft"]));
    assert_eq!(a, Args { control: Some(7980), files: args(&["a.framecraft"]), ..Args::default() });
    assert_eq!(parse(&args(&["--control=nope"])), Args::default());
}

#[test]
fn automation_roots_repeat_and_are_never_files() {
    let a = parse(&args(&["--automation-read-root", "in", "--automation-write-root=out", "--automation-read-root=more", "a.framecraft"]));
    assert_eq!(a.read_roots, args(&["in", "more"]));
    assert_eq!(a.write_roots, args(&["out"]));
    assert_eq!(a.files, args(&["a.framecraft"]));
    // A flag without its folder is kept as an empty one, which startup refuses.
    assert_eq!(parse(&args(&["--automation-write-root"])).write_roots, args(&[""]));
}

#[test]
fn unknown_flags_are_refused_never_ignored() {
    let a = parse(&args(&["--automation-write-roots", "out", "--automation-write-dir=out", "--verbose", "a.framecraft"]));
    assert_eq!(a.unknown, args(&["--automation-write-roots", "--automation-write-dir=out", "--verbose"]));
    assert!(a.write_roots.is_empty());
    // Single-dash arguments are files; after `--` everything is a file.
    let a = parse(&args(&["--control", "1", "--", "--odd.framecraft", "--automation-write-root=x"]));
    assert_eq!(a.files, args(&["--odd.framecraft", "--automation-write-root=x"]));
    assert!(a.unknown.is_empty() && a.write_roots.is_empty());
}

#[test]
fn file_urls_are_paths() {
    let a = parse(&args(&["file:///home/demo/My%20Jobs/a+b.framecraft", "FILE://localhost/tmp/x.framecraft"]));
    assert_eq!(a.files, args(&["/home/demo/My Jobs/a+b.framecraft", "/tmp/x.framecraft"]), "spaces decoded, plus signs kept");
    assert_eq!(file_url_path("file:///%E2%82%AC.framecraft").as_deref(), Some("/€.framecraft"));
    let win = file_url_path("file:///C:/Jobs/a.framecraft");
    assert_eq!(win.as_deref(), Some(if cfg!(windows) { "C:/Jobs/a.framecraft" } else { "/C:/Jobs/a.framecraft" }));
    for bad in ["file://server/share/a.framecraft", "file:///broken%2", "file:///bad%zz", "file:///%FF", "file:", "fi", "ü€file:///x"] {
        assert_eq!(file_url_path(bad), None, "{bad}");
    }
}

#[test]
fn lang_takes_a_code_either_way() {
    assert_eq!(parse(&args(&["--lang", "it", "a.framecraft"])).lang.as_deref(), Some("it"));
    assert_eq!(parse(&args(&["--lang=en"])).lang.as_deref(), Some("en"));
    assert_eq!(parse(&args(&["--lang"])).lang, None);
}
