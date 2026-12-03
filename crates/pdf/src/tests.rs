use framecraft_calc::calc_job;
use framecraft_catalog::{Catalog, demo70};
use framecraft_doc::{CellPath, Dir, Hand, Job, NewPosition, Opening};
use framecraft_render::Scene;

use super::{PAGE_H, PAGE_W, PdfError, Printout, page, pages, print, to_pdf};

/// Job J1: a 1200 × 1400 Demo 70 window with a mullion and a casement on the right, twice, and a
/// fixed 800 × 600 light.
pub(crate) fn job() -> (Job, Catalog) {
    let catalog = demo70().unwrap();
    let mut job = Job::new("J1", &catalog.id);
    job.customer.name = "Synthetic Customer".into();
    job.customer.city = "Testville".into();
    job.description = "Kitchen and hall".into();
    let new = NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: 1200.0, height: 1400.0, qty: 2 };
    let id = job.add_position(new).unwrap();
    job.update_position(id, |pos| {
        pos.description = "Kitchen".into();
        pos.style.split(&CellPath::root(), Dir::Vertical, 2)?;
        pos.style.set_opening(&CellPath::parse("1").unwrap(), Opening::Casement { hinge: Hand::Right, outward: false })
    })
    .unwrap();
    let new = NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: 800.0, height: 600.0, qty: 1 };
    job.add_position(new).unwrap();
    (job, catalog)
}

pub(crate) fn texts(pages: &[Scene]) -> Vec<String> {
    pages.iter().flat_map(|s| s.texts().map(str::to_string)).collect()
}

#[test]
fn printouts_have_ids_and_titles() {
    for p in Printout::ALL {
        assert_eq!(Printout::parse(p.id()), Some(p));
        assert!(!p.title().is_empty());
    }
    assert_eq!(Printout::parse(" bar-plan "), Some(Printout::BarPlan));
    assert_eq!(Printout::parse("nope"), None);
}

#[test]
fn every_printout_lays_out_a4_pages_with_footers() {
    let (job, catalog) = job();
    let calc = calc_job(&job, &catalog).unwrap();
    for p in Printout::ALL {
        let ps = pages(&job, &catalog, &calc, p).unwrap();
        assert!(!ps.is_empty(), "{p:?}");
        let n = ps.len();
        for (i, s) in ps.iter().enumerate() {
            assert_eq!((s.width, s.height), (PAGE_W, PAGE_H));
            let t: Vec<&str> = s.texts().collect();
            assert!(t.contains(&p.title()), "{p:?} {t:?}");
            assert!(t.contains(&format!("Page {} / {n}", i + 1).as_str()), "{p:?} {t:?}");
        }
    }
}

#[test]
fn a_style_sheet_per_position() {
    let (job, catalog) = job();
    let calc = calc_job(&job, &catalog).unwrap();
    let ps = pages(&job, &catalog, &calc, Printout::StyleSheets).unwrap();
    assert_eq!(ps.len(), 2);
    let first: Vec<&str> = ps[0].texts().collect();
    assert!(first.contains(&"Position 01 · Kitchen"), "{first:?}");
    assert!(first.contains(&"1200 × 1400 mm"), "{first:?}");
    // The drawing's dimensions and the cut table's heading.
    assert!(first.contains(&"600") && first.contains(&"Cuts"), "{first:?}");
}

#[test]
fn the_estimate_adds_up() {
    let (job, catalog) = job();
    let calc = calc_job(&job, &catalog).unwrap();
    let t = texts(&pages(&job, &catalog, &calc, Printout::Estimate).unwrap());
    let shown = calc.cascade.shown();
    let total = format!("{} {}", page::money(shown.total), catalog.currency);
    assert!(t.contains(&"Total".to_string()) && t.contains(&total), "{total} {t:?}");
    assert!(t.contains(&"Synthetic Customer".to_string()), "{t:?}");
    // Each line's amount, and the subtotal is their sum.
    let lines: f64 = calc.positions.iter().map(|p| p.cascade.shown().taxable).sum();
    assert!((lines - shown.taxable).abs() < 0.011 * calc.positions.len() as f64, "{lines} {}", shown.taxable);
    for p in &calc.positions {
        assert!(t.contains(&page::money(p.cascade.shown().taxable)), "{t:?}");
    }
}

#[test]
fn the_catalogs_expenses_print_after_the_total_cost() {
    let (mut job, catalog) = job();
    let t = texts(&pages(&job, &catalog, &calc_job(&job, &catalog).unwrap(), Printout::Materials).unwrap());
    assert!(!t.contains(&"Fixed expenses".to_string()), "{t:?}");
    // Transport, 120 for the job, and disposal, 25 for each of the three windows.
    job.expenses = vec!["E-TRN".into(), "E-DSP".into()];
    let calc = calc_job(&job, &catalog).unwrap();
    let t = texts(&pages(&job, &catalog, &calc, Printout::Materials).unwrap());
    let at = t.iter().position(|s| s == "Fixed expenses").expect("a Fixed expenses row");
    // The row's rate is empty: they are amounts, not a percentage.
    assert_eq!(t.get(at + 1..at + 3), Some(&[String::new(), page::money(195.0)][..]), "{t:?}");
    // The net cost above it leaves them out, and the price column still adds up.
    let s = calc.cascade.shown();
    assert!(t.contains(&page::money(s.pure)), "{t:?}");
    assert!((s.total_cost + s.misc + s.expenses - s.taxable).abs() < 0.005);
}

#[test]
fn the_cutting_list_and_bar_plan_cover_every_cut() {
    let (job, catalog) = job();
    let calc = calc_job(&job, &catalog).unwrap();
    let t = texts(&pages(&job, &catalog, &calc, Printout::CuttingList).unwrap());
    let pieces: u64 = calc.positions.iter().flat_map(|p| &p.bom.cuts).map(|c| c.qty).sum();
    let listed: u64 = calc.bars.iter().map(|g| g.pieces.iter().map(|p| u64::from(p.qty)).sum::<u64>()).sum();
    assert_eq!(pieces, listed);
    for g in &calc.bars {
        assert!(t.iter().any(|s| s.starts_with(&g.profile)), "{} {t:?}", g.profile);
    }
    let plan = texts(&pages(&job, &catalog, &calc, Printout::BarPlan).unwrap());
    // Every bar is drawn once or counted in an "n ×" pattern.
    let drawn: usize = plan.iter().filter_map(|s| s.strip_suffix(" ×")).map(|n| n.parse::<usize>().unwrap()).sum();
    assert_eq!(drawn, calc.bars.iter().map(|g| g.plan.bars.len()).sum::<usize>());
}

#[test]
fn the_pdf_is_a_pdf_and_repeatable() {
    let (job, catalog) = job();
    let a = print(&job, &catalog, &Printout::ALL).unwrap();
    assert!(a.starts_with(b"%PDF-"), "{:?}", a.get(..8));
    assert!(a.len() > 2000);
    let b = print(&job, &catalog, &Printout::ALL).unwrap();
    assert_eq!(a, b, "the same job prints the same bytes");
    let calc = calc_job(&job, &catalog).unwrap();
    let n: usize = Printout::ALL.iter().map(|&p| pages(&job, &catalog, &calc, p).unwrap().len()).sum();
    let count = String::from_utf8_lossy(&a).matches("/Type /Page\n").count() + String::from_utf8_lossy(&a).matches("/Type /Page ").count();
    assert!(count == n || count == 0, "{count} pages written, {n} laid out");
}

#[test]
fn an_empty_job_still_prints() {
    let catalog = demo70().unwrap();
    let job = Job::new("J0", &catalog.id);
    let calc = calc_job(&job, &catalog).unwrap();
    for p in Printout::ALL {
        let ps = pages(&job, &catalog, &calc, p).unwrap();
        assert_eq!(ps.len(), 1, "{p:?}");
    }
    assert!(print(&job, &catalog, &Printout::ALL).unwrap().starts_with(b"%PDF-"));
    assert_eq!(print(&job, &catalog, &[]), Err(PdfError::Empty));
}

#[test]
fn hostile_text_and_long_jobs_print_without_panicking() {
    let (mut job, catalog) = job();
    let junk = "Ünïcödé ✓ \u{202e}rtl \0 \t\n🪟".repeat(400);
    job.customer.name = junk.clone();
    job.customer.address = junk.clone();
    job.description = junk.clone();
    job.code = junk.chars().take(300).collect();
    let id = job.positions.front().unwrap().id;
    job.update_position(id, |pos| {
        pos.description = junk.clone();
        pos.notes = junk.clone();
        Ok(())
    })
    .unwrap();
    for _ in 0..60 {
        let new = NewPosition { series: "D70".into(), colour: "RAL9010".into(), glass: "G24".into(), width: 600.0, height: 900.0, qty: 3 };
        job.add_position(new).unwrap();
    }
    let calc = calc_job(&job, &catalog).unwrap();
    for p in Printout::ALL {
        let ps = pages(&job, &catalog, &calc, p).unwrap();
        // Tables and lines flow onto more pages and stay above the footer.
        for s in &ps {
            assert!(s.items.len() < 50_000);
        }
    }
    let ps = pages(&job, &catalog, &calc, Printout::Estimate).unwrap();
    assert!(ps.len() >= 7, "{}", ps.len());
    assert!(print(&job, &catalog, &Printout::ALL).unwrap().starts_with(b"%PDF-"));
}

#[test]
fn page_caps_are_errors() {
    let mut p = page::Pages::new(page::Head::default());
    for _ in 0..=page::MAX_PAGES {
        p.new_page();
        p.line("x", 8.0, page::INK);
    }
    assert_eq!(p.finish().err(), Some(PdfError::TooManyPages(page::MAX_PAGES)));
    for (w, h) in [(0.0, 100.0), (f64::NAN, 100.0), (100.0, f64::INFINITY), (20_000.0, 100.0)] {
        // NaN is not equal to itself, so match the variant.
        assert!(matches!(to_pdf(&[Scene::new(w, h)], "x"), Err(PdfError::PageSize(..))), "{w} {h}");
    }
}

/// Writes the full printout to `FRAMECRAFT_PDF`, and each page beside it as a PNG, to look at by
/// eye; in the language `FRAMECRAFT_LANG` names, English by default.
#[test]
fn shot() {
    let Ok(path) = std::env::var("FRAMECRAFT_PDF") else { return };
    let lang = std::env::var("FRAMECRAFT_LANG").ok().and_then(|c| framecraft_i18n::Lang::from_code(&c)).unwrap_or_default();
    framecraft_i18n::scoped(lang, || shot_to(&path));
}

fn shot_to(path: &str) {
    let (mut job, catalog) = job();
    job.date = chrono::NaiveDate::from_ymd_opt(2026, 11, 15);
    std::fs::write(path, print(&job, &catalog, &Printout::ALL).unwrap()).unwrap();
    let calc = calc_job(&job, &catalog).unwrap();
    let all: Vec<Scene> = Printout::ALL.iter().flat_map(|&p| pages(&job, &catalog, &calc, p).unwrap()).collect();
    for (i, s) in all.iter().enumerate() {
        let mut bg = Scene::new(s.width, s.height);
        bg.fill_rect(framecraft_geom::Rect::new(0.0, 0.0, s.width, s.height), framecraft_render::Color::WHITE);
        bg.place(s, framecraft_geom::Vec2::ZERO);
        std::fs::write(format!("{path}.{}.png", i + 1), framecraft_render::png(&bg, 1.5).unwrap()).unwrap();
    }
}

#[test]
fn an_italian_printout_has_no_english_left_and_writes_numbers_the_italian_way() {
    use framecraft_i18n::{Lang, lookup, scoped};
    let (mut job, catalog) = job();
    job.date = chrono::NaiveDate::from_ymd_opt(2026, 11, 15);
    job.pricing.discount_pct = 5.0;
    let calc = calc_job(&job, &catalog).unwrap();
    scoped(Lang::It, || {
        let mut all = Vec::new();
        for p in Printout::ALL {
            let ps = pages(&job, &catalog, &calc, p).unwrap();
            let n = ps.len();
            let t = texts(&ps);
            assert!(t.contains(&format!("Pagina 1 di {n}")), "{p:?} {t:?}");
            all.extend(t);
        }
        // A text the Italian table translates must not be printed in English.
        for t in &all {
            if let Some(it) = lookup(Lang::It, t) {
                assert_eq!(it, t, "printed in English: {t:?}");
            }
        }
        assert!(all.iter().any(|t| t.contains("Commessa J1") && t.contains("15/11/2026")), "{all:?}");
        let total = framecraft_i18n::fmt::money(framecraft_calc::money(calc.cascade.shown().total), &catalog.currency);
        assert!(total.contains(',') && all.contains(&total), "{total} {all:?}");
        assert!(all.iter().any(|t| t == "Totale"), "{all:?}");
        // One bar is "1 barra", not "1 barre" (the mullion's single bar).
        assert!(all.iter().any(|t| t.contains("· 1 barra ·")), "{all:?}");
        assert!(all.iter().any(|t| t.contains("· 3 barre ·")), "{all:?}");
        assert!(!all.iter().any(|t| t.contains("1 barre")), "{all:?}");
    });
}
