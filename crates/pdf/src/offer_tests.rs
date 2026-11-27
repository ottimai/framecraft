use framecraft_calc::calc_job;
use framecraft_doc::NewPosition;
use framecraft_geom::Rect;
use framecraft_i18n::{Lang, fmt, lookup, scoped};
use framecraft_render::{Color, Item, Picture, Scene};

use super::page::amount;
use super::tests::{job, texts};
use super::{About, Company, Cover, Offer, THEMES, check_picture, offer_pages, print_offer, theme};

/// A `w` × `h` PNG of one colour.
fn png(w: u32, h: u32, c: Color) -> Picture {
    let mut s = Scene::new(f64::from(w), f64::from(h));
    s.fill_rect(Rect::new(0.0, 0.0, f64::from(w), f64::from(h)), c);
    Picture::new(framecraft_render::png(&s, 1.0).unwrap()).unwrap()
}

/// An 8 × 8 mid-grey baseline JPEG, written by hand (as in render's picture tests).
fn jpeg() -> Picture {
    let mut j = vec![0xFF, 0xD8];
    j.extend([0xFF, 0xDB, 0x00, 0x43, 0x00]);
    j.extend([1u8; 64]);
    j.extend([0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x08, 0x00, 0x08, 0x01, 0x01, 0x11, 0x00]);
    for class in [0x00, 0x10] {
        j.extend([0xFF, 0xC4, 0x00, 0x14, class, 0x01]);
        j.extend([0u8; 15]);
        j.push(0x00);
    }
    j.extend([0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0x3F, 0xFF, 0xD9]);
    Picture::new(j).unwrap()
}

fn company() -> Company {
    Company {
        name: "Synthetic Windows Ltd".into(),
        address: "1 Test Street\nTestville".into(),
        phone: "+00 000 000".into(),
        email: "office@example.invalid".into(),
        web: "example.invalid".into(),
        vat_no: "XX0000000".into(),
    }
}

/// Every part of the offer, with a PNG logo, a JPEG cover photo and a PNG about picture.
fn full() -> Offer {
    Offer {
        theme: THEMES[0].1,
        company: company(),
        logo: Some(png(80, 40, Color::rgb(10, 20, 30))),
        cover: Some(Cover { title: String::new(), photo: Some(jpeg()) }),
        letter: Some(String::new()),
        about: Some(About { text: "We make windows.".into(), picture: Some(png(40, 30, Color::rgb(0, 128, 0))), picture_first: true }),
        closing: Some(String::new()),
        terms: Some("Payment on delivery.".into()),
        back_cover: true,
    }
}

fn images(s: &Scene) -> usize {
    s.items.iter().filter(|i| matches!(i, Item::Image { .. })).count()
}

fn fills(s: &Scene, c: Color) -> usize {
    s.items.iter().filter(|i| matches!(i, Item::Fill { color, .. } if *color == c)).count()
}

#[test]
fn the_offer_has_a_cover_a_letter_items_totals_terms_and_a_back_cover() {
    let (mut job, catalog) = job();
    job.date = chrono::NaiveDate::from_ymd_opt(2026, 11, 27);
    let calc = calc_job(&job, &catalog).unwrap();
    let ps = offer_pages(&job, &catalog, &calc, &full()).unwrap();
    // Cover, letter, about, the items with the totals, the terms, the back cover.
    assert_eq!(ps.len(), 6, "{:#?}", ps.iter().map(|s| s.texts().collect::<Vec<_>>()).collect::<Vec<_>>());
    let cover: Vec<&str> = ps[0].texts().collect();
    assert!(cover.contains(&"OFFER") && cover.contains(&"Synthetic Customer"), "{cover:?}");
    assert!(cover.contains(&"Date 2026-11-27 – Offer no. J1"), "{cover:?}");
    let back: Vec<&str> = ps[5].texts().collect();
    assert!(back.contains(&"Synthetic Windows Ltd") && back.contains(&"Tel. +00 000 000") && back.contains(&"VAT no. XX0000000"), "{back:?}");
    let letter: Vec<&str> = ps[1].texts().collect();
    assert!(letter.contains(&"To") && letter.contains(&"Synthetic Customer") && letter.contains(&"Dear customer,"), "{letter:?}");
    let all = texts(&ps);
    for want in [
        "About us",
        "We make windows.",
        "ITEM  1",
        "ITEM  2",
        "TYPE DESCRIPTION",
        "VARIANTS",
        "UNIT TOTAL",
        "TOTAL PRICE",
        "TOTAL",
        "General terms of sale",
        "Payment on delivery.",
        "Series D70 Demo 70 thermal casement",
    ] {
        assert!(all.iter().any(|t| t == want), "{want:?} not in {all:?}");
    }
    let total = amount(calc.cascade.shown().total, fmt::currency(&catalog.currency));
    assert!(all.contains(&total), "{total} {all:?}");
    // The inner pages are numbered among themselves and carry the company at the foot.
    let n = ps.len() - 2;
    for (i, s) in ps[1..=n].iter().enumerate() {
        let t: Vec<&str> = s.texts().collect();
        assert!(t.contains(&format!("Page {} / {n}", i + 1).as_str()), "{t:?}");
        assert!(t.iter().any(|l| l.starts_with("Synthetic Windows Ltd · 1 Test Street, Testville · Tel. +00 000 000")), "{t:?}");
    }
}

#[test]
fn each_item_shows_its_size_pieces_variants_and_prices_on_one_page() {
    let (job, catalog) = job();
    let calc = calc_job(&job, &catalog).unwrap();
    let ps = offer_pages(&job, &catalog, &calc, &Offer::default()).unwrap();
    let all = texts(&ps);
    let cur = fmt::currency(&catalog.currency);
    let pc = &calc.positions[0];
    let taxable = pc.cascade.shown().taxable;
    for want in [
        "01 – Kitchen".to_string(),
        "W × H: 1200 × 1400".to_string(),
        "Pieces 2".to_string(),
        amount(taxable / 2.0, cur),
        amount(taxable, cur),
        "• Colour: RAL9010 White RAL 9010".to_string(),
    ] {
        assert!(all.contains(&want), "{want:?} not in {all:?}");
    }
    assert!(all.iter().any(|t| t.starts_with("• Glass: ") && t.ends_with(" mm")), "{all:?}");
    assert!(all.iter().any(|t| t.starts_with("• Thermal transmittance Uw ") && t.ends_with(" W/m²K")), "{all:?}");
    // A block never splits across pages, however many there are.
    let (mut job, catalog) = (job, catalog);
    for _ in 0..12 {
        let new = NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: 600.0, height: 900.0, qty: 3 };
        job.add_position(new).unwrap();
    }
    let calc = calc_job(&job, &catalog).unwrap();
    let ps = offer_pages(&job, &catalog, &calc, &Offer::default()).unwrap();
    let mut items = 0;
    for s in &ps {
        let t: Vec<&str> = s.texts().collect();
        let heads = t.iter().filter(|l| l.starts_with("ITEM  ")).count();
        assert_eq!(heads, t.iter().filter(|l| **l == "TOTAL PRICE").count(), "{t:?}");
        items += heads;
    }
    assert_eq!(items, 14);
    assert!(ps.len() >= 4, "{}", ps.len());
}

#[test]
fn every_part_but_the_items_can_be_left_out() {
    let (job, catalog) = job();
    let calc = calc_job(&job, &catalog).unwrap();
    let bare = Offer { cover: None, letter: None, about: None, closing: None, terms: None, back_cover: false, ..full() };
    let ps = offer_pages(&job, &catalog, &calc, &bare).unwrap();
    assert_eq!(ps.len(), 1);
    let t = texts(&ps);
    for gone in ["OFFER", "To", "About us", "General terms of sale", "Dear customer,"] {
        assert!(!t.iter().any(|l| l == gone), "{gone:?} in {t:?}");
    }
    assert!(t.iter().any(|l| l == "ITEM  1") && t.iter().any(|l| l == "TOTAL"), "{t:?}");
    // Own texts replace the standard ones.
    let own = Offer { letter: Some("Hello there.".into()), closing: Some("See you soon.".into()), ..bare };
    let t = texts(&offer_pages(&job, &catalog, &calc, &own).unwrap());
    assert!(t.contains(&"Hello there.".to_string()) && t.contains(&"See you soon.".to_string()), "{t:?}");
    assert!(!t.contains(&"Dear customer,".to_string()), "{t:?}");
}

#[test]
fn the_theme_colours_the_pages_and_the_pictures_are_placed() {
    let (job, catalog) = job();
    let calc = calc_job(&job, &catalog).unwrap();
    for (_, c) in THEMES {
        let ps = offer_pages(&job, &catalog, &calc, &Offer { theme: c, ..full() }).unwrap();
        for s in &ps[1..ps.len() - 1] {
            assert!(fills(s, c) >= 1, "an inner page has the theme's band");
        }
        assert!(ps[0].items.iter().any(|i| matches!(i, Item::Fill { color, .. } if *color == c)), "the cover starts in the theme colour");
    }
    let ps = offer_pages(&job, &catalog, &calc, &full()).unwrap();
    assert_eq!(images(&ps[0]), 2, "the cover has the logo and the photo");
    assert_eq!(images(&ps[2]), 2, "the about page has the logo and its picture");
    assert!(ps[1..ps.len() - 1].iter().all(|s| images(s) >= 1), "every inner page has the logo");
    assert_eq!(images(&ps[ps.len() - 1]), 1, "the back cover has the logo");
    let no_logo = Offer { logo: None, cover: Some(Cover::default()), about: None, ..full() };
    assert!(offer_pages(&job, &catalog, &calc, &no_logo).unwrap().iter().all(|s| images(s) == 0));
}

#[test]
fn text_on_a_light_theme_is_dark() {
    let (job, catalog) = job();
    let calc = calc_job(&job, &catalog).unwrap();
    let ink = |theme: Color| {
        let ps = offer_pages(&job, &catalog, &calc, &Offer { theme, ..full() }).unwrap();
        ps.iter()
            .flat_map(|s| &s.items)
            .find_map(|i| match i {
                Item::Text { text, color, .. } if text == "VARIANTS" => Some(*color),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(ink(theme("violet").unwrap()), Color::WHITE);
    assert_ne!(ink(theme("green").unwrap()), Color::WHITE);
}

#[test]
fn themes_are_named_or_written_in_hex() {
    assert_eq!(theme("orange"), Some(Color::rgb(0xE9, 0x88, 0x06)));
    assert_eq!(theme(" Light-Blue "), Some(THEMES[1].1));
    assert_eq!(theme("#102030"), Some(Color::rgb(0x10, 0x20, 0x30)));
    for bad in ["", "pink", "#12345", "#1234567", "#zzzzzz", "#ééé", "102030"] {
        assert_eq!(theme(bad), None, "{bad:?}");
    }
}

#[test]
fn the_offer_pdf_embeds_png_and_jpeg_pictures() {
    let (job, catalog) = job();
    let with = print_offer(&job, &catalog, &full()).unwrap();
    assert!(with.starts_with(b"%PDF-"));
    assert_eq!(with, print_offer(&job, &catalog, &full()).unwrap(), "the same offer prints the same bytes");
    let pdf = String::from_utf8_lossy(&with);
    assert!(pdf.contains("/DCTDecode"), "the JPEG is passed through");
    assert!(pdf.contains("/Subtype /Image") || pdf.contains("/Subtype/Image"), "pictures are image objects");
    let without = print_offer(&job, &catalog, &Offer { logo: None, cover: Some(Cover::default()), about: None, ..full() }).unwrap();
    assert!(!String::from_utf8_lossy(&without).contains("/DCTDecode"));
    assert!(check_picture(&jpeg()).is_ok() && check_picture(&png(3, 3, Color::BLACK)).is_ok());
}

#[test]
fn hostile_offer_text_and_long_jobs_print_without_panicking() {
    let (mut job, catalog) = job();
    let junk = "Ünïcödé ✓ \u{202e}rtl \0 \t\n🪟 ".repeat(400);
    job.customer.name = junk.clone();
    job.customer.address = junk.clone();
    job.customer.reference = junk.clone();
    job.site.name = junk.clone();
    job.code = junk.chars().take(300).collect();
    for _ in 0..40 {
        let new = NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: 600.0, height: 900.0, qty: 3 };
        job.add_position(new).unwrap();
    }
    let id = job.positions.front().unwrap().id;
    job.update_position(id, |pos| {
        pos.notes = junk.clone();
        pos.description = junk.clone();
        Ok(())
    })
    .unwrap();
    let k = Company { name: junk.clone(), address: junk.clone(), phone: junk.clone(), email: junk.clone(), web: junk.clone(), vat_no: junk.clone() };
    let offer = Offer {
        company: k,
        cover: Some(Cover { title: junk.clone(), photo: Some(jpeg()) }),
        letter: Some(junk.repeat(3)),
        about: Some(About { text: "word ".repeat(5_000), picture: Some(png(4000, 2, Color::BLACK)), picture_first: false }),
        closing: Some(junk.clone()),
        terms: Some("x\n".repeat(3_000)),
        ..full()
    };
    let calc = calc_job(&job, &catalog).unwrap();
    let ps = offer_pages(&job, &catalog, &calc, &offer).unwrap();
    for s in &ps {
        assert!(s.items.len() < 50_000);
        for i in &s.items {
            if let Item::Text { at, .. } = i {
                assert!(at.x.is_finite() && at.y.is_finite() && at.y <= s.height + 1.0, "{at:?}");
            }
        }
    }
    assert!(print_offer(&job, &catalog, &offer).unwrap().starts_with(b"%PDF-"));
}

#[test]
fn an_italian_offer_has_no_english_left() {
    let (mut job, catalog) = job();
    job.date = chrono::NaiveDate::from_ymd_opt(2026, 11, 27);
    job.pricing.discount_pct = 5.0;
    let calc = calc_job(&job, &catalog).unwrap();
    scoped(Lang::It, || {
        let ps = offer_pages(&job, &catalog, &calc, &full()).unwrap();
        let t = texts(&ps);
        for l in &t {
            if let Some(it) = lookup(Lang::It, l) {
                assert_eq!(it, l, "printed in English: {l:?}");
            }
        }
        for want in [
            "OFFERTA",
            "Spett.le",
            "Gentile cliente,",
            "POSIZIONE  1",
            "PREZZO TOTALE",
            "TOTALE",
            "Chi siamo",
            "Condizioni generali di vendita",
            "Pagina 1 di 4",
        ] {
            assert!(t.iter().any(|l| l == want), "{want:?} not in {t:?}");
        }
        assert!(t.iter().any(|l| l.starts_with("Data 27/11/2026 – Offerta n. J1")), "{t:?}");
        assert!(t.iter().any(|l| l.starts_with("Sconto (")), "{t:?}");
    });
}

/// Writes the full offer to `FRAMECRAFT_OFFER_PDF`, and each page beside it as a PNG, to look at by
/// eye; in the language `FRAMECRAFT_LANG` names, English by default.
#[test]
fn offer_shot() {
    let Ok(path) = std::env::var("FRAMECRAFT_OFFER_PDF") else { return };
    let lang = std::env::var("FRAMECRAFT_LANG").ok().and_then(|c| Lang::from_code(&c)).unwrap_or_default();
    scoped(lang, || {
        let (mut job, catalog) = job();
        job.date = chrono::NaiveDate::from_ymd_opt(2026, 11, 27);
        job.pricing.discount_pct = 5.0;
        let offer = Offer { theme: THEMES[1].1, ..full() };
        std::fs::write(&path, print_offer(&job, &catalog, &offer).unwrap()).unwrap();
        let calc = calc_job(&job, &catalog).unwrap();
        for (i, s) in offer_pages(&job, &catalog, &calc, &offer).unwrap().iter().enumerate() {
            let mut bg = Scene::new(s.width, s.height);
            bg.fill_rect(Rect::new(0.0, 0.0, s.width, s.height), Color::WHITE);
            bg.place(s, framecraft_geom::Vec2::ZERO);
            std::fs::write(format!("{path}.{}.png", i + 1), framecraft_render::png(&bg, 1.2).unwrap()).unwrap();
        }
    });
}
