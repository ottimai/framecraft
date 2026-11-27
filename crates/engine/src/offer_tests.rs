//! The customer offer: its setup kept by the session, checked as it is given, and printed with
//! the job's positions.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::Session;
use crate::cmd::offer::{MAX_OFFER_TEXT, OfferSetup, offer_of};

fn ex(s: &mut Session, id: &str, p: Value) -> Value {
    s.execute(id, &p).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

/// A folder of its own for test `name`.
fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("framecraft-offer-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A small white PNG at `dir/name`, as a param.
fn png(dir: &std::path::Path, name: &str) -> String {
    let bytes = framecraft_render::png(&framecraft_render::Scene::new(8.0, 6.0), 1.0).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path.to_string_lossy().into_owned()
}

/// A session whose job has one window.
fn job() -> Session {
    let mut s = Session::new();
    ex(&mut s, "position.add", json!({"width": 1200, "height": 1400}));
    s
}

#[test]
fn a_new_setup_has_a_cover_the_standard_texts_and_a_back_cover() {
    let s = Session::new();
    assert_eq!(s.offer, OfferSetup::default());
    let o = offer_of("print.offer", &s).unwrap();
    assert_eq!(o.theme, framecraft_pdf::theme("light-blue").unwrap());
    assert!(o.cover.is_some() && o.back_cover);
    assert_eq!((o.letter.as_deref(), o.closing.as_deref()), (Some(""), Some("")), "empty: the standard texts");
    assert!(o.about.is_none() && o.terms.is_none() && o.logo.is_none());
}

#[test]
fn the_setup_is_kept_field_by_field() {
    let mut s = Session::new();
    let r = ex(&mut s, "offer.setup", json!({"theme": " Orange ", "company": "Synthetic Windows Ltd", "phone": "+00 000 000", "about": true}));
    assert_eq!((r["theme"].as_str(), r["company"].as_str(), r["about"].as_bool()), (Some("orange"), Some("Synthetic Windows Ltd"), Some(true)));
    ex(
        &mut s,
        "offer.setup",
        json!({"address": "1 Test Street\r\nTestville", "letter": false, "terms": "yes", "terms_text": "Payment on delivery."}),
    );
    assert_eq!(s.offer.company, "Synthetic Windows Ltd", "a field left out stays");
    assert_eq!(s.offer.address, "1 Test Street\nTestville");
    let o = offer_of("print.offer", &s).unwrap();
    assert_eq!(o.theme, framecraft_pdf::theme("orange").unwrap());
    assert_eq!((o.company.name.as_str(), o.company.phone.as_str()), ("Synthetic Windows Ltd", "+00 000 000"));
    assert_eq!((o.letter, o.terms.as_deref()), (None, Some("Payment on delivery.")));
    assert!(o.about.is_some());
    ex(&mut s, "offer.setup", json!({"theme": "#2b2b69"}));
    assert_eq!(offer_of("print.offer", &s).unwrap().theme, framecraft_pdf::theme("violet").unwrap());
}

#[test]
fn bad_setups_are_refused_and_change_nothing() {
    let mut s = Session::new();
    ex(&mut s, "offer.setup", json!({"company": "Kept"}));
    let before = s.offer.clone();
    for bad in [
        json!({"theme": "purple"}),
        json!({"theme": "#12345"}),
        json!({"theme": "#GGGGGG"}),
        json!({"company": "two\nlines"}),
        json!({"phone": "a\u{0}b"}),
        json!({"letter_text": "tab\there"}),
        json!({"letter_text": "x".repeat(MAX_OFFER_TEXT + 1)}),
        json!({"company": "x".repeat(2000)}),
        json!({"cover": "perhaps"}),
        json!({"company": "New", "theme": "purple"}),
        json!({"colour": "red"}),
    ] {
        assert!(s.execute("offer.setup", &bad).is_err(), "{bad}");
        assert_eq!(s.offer, before, "{bad}");
    }
    // Line breaks are fine where the field has lines.
    ex(&mut s, "offer.setup", json!({"about_text": "We make windows.\n\nSince 1990."}));
}

#[test]
fn pictures_are_read_when_given_and_again_when_printed() {
    let d = dir("pictures");
    let logo = png(&d, "logo.png");
    let mut s = job();
    ex(&mut s, "offer.setup", json!({"logo": logo, "cover_photo": png(&d, "photo.png")}));
    assert_eq!(s.offer.logo, logo);
    let o = offer_of("print.offer", &s).unwrap();
    assert_eq!(o.logo.as_ref().map(|p| (p.width(), p.height())), Some((8, 6)));
    assert!(o.cover.as_ref().is_some_and(|c| c.photo.is_some()));

    // Not a picture, a folder, a file that isn't there: refused, the old logo kept.
    std::fs::write(d.join("notes.png"), b"not a picture").unwrap();
    for bad in [d.join("notes.png"), d.clone(), d.join("missing.png")] {
        assert!(s.execute("offer.setup", &json!({"logo": bad.to_string_lossy()})).is_err(), "{}", bad.display());
        assert_eq!(s.offer.logo, logo);
    }

    // A logo gone since the setup stops the print, and says which picture it was.
    std::fs::remove_file(&logo).unwrap();
    let err = s.execute("print.offer", &json!({"path": d.join("offer.pdf").to_string_lossy()})).unwrap_err().to_string();
    assert!(err.contains("logo") && err.contains("offer.setup"), "{err}");
    assert!(!d.join("offer.pdf").exists());

    // "" clears it.
    ex(&mut s, "offer.setup", json!({"logo": ""}));
    assert!(offer_of("print.offer", &s).unwrap().logo.is_none());
}

#[test]
fn the_company_is_the_ce_manufacturer_unless_the_offer_names_one() {
    let mut s = job();
    ex(&mut s, "ce.setup", json!({"manufacturer": "CE Windows", "address": "2 CE Road"}));
    let o = offer_of("print.offer", &s).unwrap();
    assert_eq!((o.company.name.as_str(), o.company.address.as_str()), ("CE Windows", "2 CE Road"));
    ex(&mut s, "offer.setup", json!({"company": "Offer Windows"}));
    let o = offer_of("print.offer", &s).unwrap();
    assert_eq!((o.company.name.as_str(), o.company.address.as_str()), ("Offer Windows", "2 CE Road"));
}

#[test]
fn terms_with_no_text_print_no_page() {
    let mut s = Session::new();
    ex(&mut s, "offer.setup", json!({"terms": true, "terms_text": "  "}));
    assert!(offer_of("print.offer", &s).unwrap().terms.is_none());
}

#[test]
fn the_offer_prints_as_a_pdf_in_either_language() {
    let d = dir("print");
    let mut s = job();
    ex(&mut s, "offer.setup", json!({"company": "Synthetic Windows Ltd", "logo": png(&d, "logo.png"), "about": true, "about_text": "Us."}));
    let path = d.join("offer.pdf");
    let r = ex(&mut s, "print.offer", json!({"path": path.to_string_lossy()}));
    assert_eq!(r["language"], "en");
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"%PDF"));
    assert_eq!(r["bytes"].as_u64(), Some(bytes.len() as u64));
    let it = d.join("offerta.pdf");
    let r = ex(&mut s, "print.offer", json!({"path": it.to_string_lossy(), "lang": "it"}));
    assert_eq!(r["language"], "it");
    assert!(std::fs::read(&it).unwrap().starts_with(b"%PDF"));
    // Fewer parts, a shorter file.
    ex(&mut s, "offer.setup", json!({"cover": false, "letter": false, "about": false, "closing": false, "back_cover": false, "logo": ""}));
    ex(&mut s, "print.offer", json!({"path": path.to_string_lossy()}));
    assert!(std::fs::read(&path).unwrap().len() < bytes.len());
    // Refused: no path, a language it doesn't print in.
    assert!(s.execute("print.offer", &json!({})).is_err());
    assert!(s.execute("print.offer", &json!({"path": path.to_string_lossy(), "lang": "klingon"})).is_err());
    // A job with no positions still prints, and says so on its page.
    ex(&mut s, "file.new", json!({}));
    ex(&mut s, "print.offer", json!({"path": d.join("empty.pdf").to_string_lossy()}));
}

#[test]
fn a_hand_edited_theme_is_refused_when_printing() {
    let d = dir("theme");
    let mut s = job();
    s.offer.theme = "nonsense".into();
    let err = s.execute("print.offer", &json!({"path": d.join("x.pdf").to_string_lossy()})).unwrap_err().to_string();
    assert!(err.contains("theme"), "{err}");
}
