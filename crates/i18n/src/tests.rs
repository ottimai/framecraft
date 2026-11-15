use super::fmt::{date_in, grouped_in, mm_in, money_in, num_in, parse_num, pct_in};
use super::*;

#[test]
fn english_shows_keys_as_written() {
    assert_eq!(tr_in(Lang::En, "Properties"), "Properties");
    assert_eq!(Lang::En.name(), "English");
}

#[test]
fn italian_translates_and_falls_back() {
    assert_eq!(Lang::It.name(), "Italiano");
    assert_eq!(tr_in(Lang::It, "Properties"), "Proprietà");
    assert_eq!(tr_in(Lang::It, "no such key, surely"), "no such key, surely");
}

#[test]
fn tables_are_sorted_for_the_binary_search() {
    for lang in Lang::ALL {
        let keys: Vec<_> = keys(lang).collect();
        assert!(keys.windows(2).all(|w| w[0] < w[1]), "{lang:?} keys out of order");
    }
}

#[test]
fn every_italian_key_is_translated() {
    for k in keys(Lang::It) {
        assert!(!tr_in(Lang::It, k).trim().is_empty(), "`{k}` is empty in it.toml");
    }
}

#[test]
fn placeholders_are_filled() {
    assert_eq!(fill("Page {page} of {pages}", &[("page", &2), ("pages", &5)]), "Page 2 of 5");
    assert_eq!(fill("{missing} stays, { alone", &[("x", &1)]), "{missing} stays, { alone");
    assert_eq!(fill("ends with {", &[]), "ends with {");
    assert_eq!(fill("città {n}", &[("n", &"è")]), "città è");
}

#[test]
fn a_scoped_language_applies_to_this_thread_only_and_is_restored() {
    let outer = current();
    scoped(Lang::It, || {
        assert_eq!(current(), Lang::It);
        assert_eq!(tr("Properties"), "Proprietà");
        scoped(Lang::En, || assert_eq!(current(), Lang::En));
        assert_eq!(current(), Lang::It);
        let other = std::thread::spawn(current).join().unwrap();
        assert_eq!(other, Lang::from_index(CURRENT.load(Ordering::Relaxed)));
    });
    assert_eq!(current(), outer);
}

#[test]
fn codes_and_os_locales_name_a_language() {
    for (code, lang) in [("it", Lang::It), ("it-IT", Lang::It), ("it_CH.UTF-8", Lang::It), ("IT", Lang::It), ("en_GB", Lang::En), ("C", Lang::En)] {
        assert_eq!(Lang::from_code(code), Some(lang), "{code}");
    }
    assert_eq!(Lang::from_code("de-DE"), None);
    assert_eq!(Lang::from_code(""), None);
    for lang in Lang::ALL {
        assert_eq!(Lang::from_code(lang.code()), Some(lang));
    }
}

#[test]
fn numbers_follow_the_language() {
    assert_eq!(num_in(Lang::En, 612.5, 1), "612.5");
    assert_eq!(num_in(Lang::It, 612.5, 1), "612,5");
    assert_eq!(num_in(Lang::It, f64::NAN, 1), "–");
    assert_eq!(grouped_in(Lang::En, 1_234_567.891, 2), "1,234,567.89");
    assert_eq!(grouped_in(Lang::It, 1_234_567.891, 2), "1.234.567,89");
    assert_eq!(grouped_in(Lang::It, 999.0, 0), "999");
    assert_eq!(grouped_in(Lang::It, -1234.5, 1), "-1.234,5");
    assert_eq!(grouped_in(Lang::En, -0.001, 2), "0.00");
    assert_eq!(grouped_in(Lang::En, 1e20, 2), "–");
    assert_eq!(mm_in(Lang::It, 1200.0), "1200");
    assert_eq!(mm_in(Lang::It, 612.54), "612,5");
    assert_eq!(mm_in(Lang::En, 612.54), "612.5");
    assert_eq!(pct_in(Lang::It, 12.5, 1), "12,5 %");
}

#[test]
fn money_reads_as_the_language_writes_it() {
    assert_eq!(money_in(Lang::It, 213.93, "EUR"), "213,93 €");
    assert_eq!(money_in(Lang::It, 12345.6, "EUR"), "12.345,60 €");
    assert_eq!(money_in(Lang::En, 12345.6, "EUR"), "12,345.60 EUR");
    assert_eq!(money_in(Lang::It, 5.0, "CHF"), "5,00 CHF");
    assert_eq!(money_in(Lang::En, 5.0, ""), "5.00");
}

#[test]
fn dates_follow_the_language() {
    let d = chrono::NaiveDate::from_ymd_opt(2026, 11, 5).unwrap();
    assert_eq!(date_in(Lang::En, d), "2026-11-05");
    assert_eq!(date_in(Lang::It, d), "05/11/2026");
}

#[test]
fn typed_numbers_parse_in_either_convention() {
    for (text, v) in [
        ("1200", 1200.0),
        ("1200.5", 1200.5),
        ("1200,5", 1200.5),
        ("1,234.5", 1234.5),
        ("1.234,5", 1234.5),
        ("1.234.567", 1_234_567.0),
        ("1,234,567", 1_234_567.0),
        (" 45 mm", 45.0),
        ("12,5%", 12.5),
        ("-3,25", -3.25),
    ] {
        assert_eq!(parse_num(text), Some(v), "{text}");
    }
    for junk in ["", "abc", "1,2,3.4.5", "inf", "NaN", "1e400", ",", "mm"] {
        assert_eq!(parse_num(junk), None, "{junk}");
    }
}

#[test]
fn unfill_reads_the_values_back() {
    assert_eq!(unfill("position {code}: {why}", "position P1: light 0: x"), Some(vec![("code", "P1"), ("why", "light 0: x")]));
    assert_eq!(unfill("{n} pieces", "12 pieces"), Some(vec![("n", "12")]));
    assert_eq!(unfill("{n} pieces", " pieces"), None, "an empty value does not fit");
    assert_eq!(unfill("{a}{b}", "xy"), None, "two placeholders in a row do not fit");
    assert_eq!(unfill("exact", "exact"), Some(vec![]));
    assert_eq!(unfill("a {x} b", "a 1 c"), None);
}

#[test]
fn messages_translate_by_their_placeholder_key_at_every_level() {
    let en = "position P1: the light: the series has no glazing bead for 24 mm glass";
    assert_eq!(message_in(Lang::En, en), en);
    assert_eq!(message_in(Lang::It, en), "posizione P1: la luce: la serie non ha un fermavetro per vetro da 24 mm");
    assert_eq!(
        message_in(Lang::It, "light 0.1: the 300 × 400 mm sash is smaller than the series allows (350 × 450 mm)"),
        "luce 0.1: l'anta di 300 × 400 mm è più piccola di quanto la serie consenta (350 × 450 mm)"
    );
    assert_eq!(message_in(Lang::It, "nothing anybody wrote a key for"), "nothing anybody wrote a key for");
    assert_eq!(message_in(Lang::It, "no open job"), "nessuna commessa aperta");
}
