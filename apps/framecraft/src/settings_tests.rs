use framecraft_i18n::Lang;

use crate::settings::{Settings, start_language};

#[test]
fn the_flag_beats_the_environment_beats_the_saved_choice_beats_the_system() {
    assert_eq!(start_language(Some("it"), Some("en"), Some("en"), Some("en-US")), Lang::It);
    assert_eq!(start_language(None, Some("it"), Some("en"), Some("en-US")), Lang::It);
    assert_eq!(start_language(None, None, Some("it"), Some("en-US")), Lang::It);
    assert_eq!(start_language(None, None, None, Some("it-IT")), Lang::It);
    assert_eq!(start_language(None, None, Some("en"), Some("it-IT")), Lang::En);
    assert_eq!(start_language(None, None, None, None), Lang::En);
}

#[test]
fn a_language_the_app_does_not_have_is_passed_over() {
    assert_eq!(start_language(None, None, Some("xx"), Some("it_IT.UTF-8")), Lang::It);
    assert_eq!(start_language(None, None, None, Some("de-DE")), Lang::En);
}

#[test]
fn settings_round_trip_and_a_bad_file_gives_the_defaults() {
    let dir = std::env::temp_dir().join(format!("framecraft-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(Settings::load(&dir), Settings::default(), "no folder yet");
    let ce = framecraft_engine::cmd::database::CeSetup { dop_prefix: "DoP-".into(), next_dop: 12, ..Default::default() };
    let s = Settings {
        language: Some("it".into()),
        theme: Some("dark".into()),
        catalog: Some("mine".into()),
        ce: Some(ce),
        update_source: Some("someone/fork".into()),
    };
    s.save(&dir).unwrap();
    assert_eq!(Settings::load(&dir), s);
    std::fs::write(dir.join("settings.toml"), "language = 3\n").unwrap();
    assert_eq!(Settings::load(&dir), Settings::default());
    std::fs::write(dir.join("settings.toml"), "language = \"en\"\nfuture = true\n").unwrap();
    assert_eq!(Settings::load(&dir).language.as_deref(), Some("en"), "unknown keys are ignored");
    std::fs::write(dir.join("settings.toml"), vec![b'#'; 65 * 1024]).unwrap();
    assert_eq!(Settings::load(&dir), Settings::default(), "too big");
    let _ = std::fs::remove_dir_all(&dir);
}
