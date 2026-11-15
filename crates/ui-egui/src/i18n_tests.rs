use super::*;

#[test]
fn english_shows_keys_as_written() {
    assert_eq!(language(), "English");
    assert_eq!(tr("Properties"), "Properties");
}

#[test]
fn a_locale_maps_keys_and_falls_back() {
    let l = parse("[meta]\nname = \"Test\"\n[ui]\n\"Save\" = \"Keep\"\n");
    assert_eq!(l.name, "Test");
    assert_eq!(l.text.get("Save").map(String::as_str), Some("Keep"));
    assert!(!l.text.contains_key("Open"));
}

#[test]
fn a_broken_locale_is_empty() {
    let l = parse("[ui\n=");
    assert_eq!(l.name, "English");
    assert!(l.text.is_empty());
}
