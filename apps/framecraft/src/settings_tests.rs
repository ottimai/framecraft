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
        offer: Some(framecraft_engine::cmd::offer::OfferSetup { company: "Synthetic Windows Ltd".into(), about: true, ..Default::default() }),
        update_source: Some("someone/fork".into()),
        assistant: Some(crate::settings::AssistantSettings {
            endpoint: "http://localhost:11434/v1".into(),
            model: "llama3.1".into(),
            key: String::new(),
        }),
    };
    s.save(&dir).unwrap();
    assert_eq!(Settings::load(&dir), s);
    std::fs::write(dir.join("settings.toml"), "language = 3\n").unwrap();
    assert_eq!(Settings::load(&dir), Settings::default());
    std::fs::write(dir.join("settings.toml"), "language = \"en\"\nfuture = true\n").unwrap();
    assert_eq!(Settings::load(&dir).language.as_deref(), Some("en"), "unknown keys are ignored");
    std::fs::write(dir.join("settings.toml"), vec![b'#'; crate::settings::MAX_BYTES as usize + 1]).unwrap();
    assert_eq!(Settings::load(&dir), Settings::default(), "too big");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The longest offer `offer.setup` takes, every text full of characters the file escapes, is
/// saved and read back: the size cap doesn't drop it.
#[test]
fn the_longest_offer_setup_fits_in_the_file() {
    use framecraft_engine::cmd::offer::{MAX_ADDRESS, MAX_LINE, MAX_OFFER_TEXT, MAX_PICTURE_PATH, OfferSetup};
    let dir = std::env::temp_dir().join(format!("framecraft-settings-offer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let text = |n: usize| "\"\\".repeat(n / 2);
    let offer = OfferSetup {
        company: text(MAX_LINE),
        address: "\n".repeat(MAX_ADDRESS),
        phone: text(MAX_LINE),
        email: text(MAX_LINE),
        web: text(MAX_LINE),
        vat_no: text(MAX_LINE),
        cover_title: text(MAX_LINE),
        logo: text(MAX_PICTURE_PATH),
        cover_photo: text(MAX_PICTURE_PATH),
        about_picture: text(MAX_PICTURE_PATH),
        letter_text: text(MAX_OFFER_TEXT),
        about_text: text(MAX_OFFER_TEXT),
        closing_text: text(MAX_OFFER_TEXT),
        terms_text: text(MAX_OFFER_TEXT),
        ..OfferSetup::default()
    };
    let s = Settings { offer: Some(offer), ..Settings::default() };
    s.save(&dir).unwrap();
    assert_eq!(Settings::load(&dir), s);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_assistant_defaults_to_deepseek_on_openrouter_and_never_shows_its_key() {
    use crate::settings::AssistantSettings;
    use framecraft_assistant::Config;
    assert_eq!(AssistantSettings::default().config(), Config::default());
    assert_eq!(Config::default().model, "deepseek/deepseek-v4.1-flash");
    assert_eq!(Config::default().endpoint, "https://openrouter.ai/api/v1");
    assert_eq!(AssistantSettings::of(&Config::default()), None, "nothing to keep");
    let mine = Config { endpoint: "https://api.openai.com/v1".into(), model: "gpt-5-mini".into(), key: "sk-proj-1".into() };
    let kept = AssistantSettings::of(&mine).unwrap();
    assert_eq!(kept.config(), mine);
    let shown = format!("{kept:?} {:?}", crate::settings::Settings { assistant: Some(kept.clone()), ..Default::default() });
    assert!(!shown.contains("sk-proj"), "{shown}");
    let read: crate::settings::Settings = toml::from_str("[assistant]\nmodel = \" qwen/qwen3-coder \"\n").unwrap();
    assert_eq!(read.assistant.unwrap().config(), Config { model: "qwen/qwen3-coder".into(), ..Config::default() });
}
