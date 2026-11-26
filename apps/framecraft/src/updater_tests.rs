use framecraft_update::Source;

use crate::args::parse;
use crate::updater::{relaunch_args, source};

#[test]
fn the_environment_beats_the_settings_beat_the_default() {
    assert_eq!(source(Some("a/b"), Some("c/d")), Ok(Source::GitHub("a/b".into())));
    assert_eq!(source(None, Some("c/d")), Ok(Source::GitHub("c/d".into())));
    assert_eq!(source(Some("  "), Some("c/d")), Ok(Source::GitHub("c/d".into())), "a blank variable is passed over");
    assert_eq!(source(None, None), Ok(Source::default()));
    assert!(source(Some("not a repo"), None).is_err(), "a bad source is reported, not replaced by the default");
}

#[test]
fn a_restart_keeps_the_jobs_and_roots_but_not_the_control_port() {
    let raw: Vec<String> = ["--control", "9000", "--lang", "it", "--automation-read-root=/r", "a.framecraft", "--", "--odd name.framecraft"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let args = parse(&raw);
    let again = relaunch_args(&args);
    assert_eq!(again, ["--lang=it", "--automation-read-root=/r", "--", "a.framecraft", "--odd name.framecraft"]);
    assert_eq!(parse(&again).files, args.files, "the jobs come back as they were");
    assert_eq!(parse(&again).control, None);
    assert!(relaunch_args(&parse(&[])).is_empty());
}
