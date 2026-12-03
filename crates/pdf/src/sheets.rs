//! The printouts, each a run of [`Pages`].

use std::collections::{BTreeMap, HashMap};

use framecraft_calc::{BarGroup, JobCalc, PositionCalc};
use framecraft_catalog::Catalog;
use framecraft_doc::{Job, JobKind, Position};
use framecraft_geom::{Point, Rect, Vec2};
use framecraft_i18n::{fmt, message, tr, trf};
use framecraft_optimize::Bar;
use framecraft_render::{Align, Color, View, elevation, font, mm_label};

use crate::page::{Col, Head, INK, MARGIN, MUTED, PAGE_W, Pages, Table, amount, angles, content_w, money, num, pairs, pct};
use crate::{PdfError, Printout};

/// The header every page of `printout` for `job` carries.
pub(crate) fn head(job: &Job, printout: Printout) -> Head {
    let kind = match job.kind {
        JobKind::Estimate => "Estimate",
        JobKind::Order => "Order",
    };
    let mut parts = vec![trf("Job {code}", &[("code", &job.code)]), tr(kind).to_string()];
    if let Some(d) = job.date {
        parts.push(fmt::date(d));
    }
    let subject: Vec<&str> = [job.customer.name.as_str(), job.description.as_str()].into_iter().filter(|s| !s.trim().is_empty()).collect();
    let title = match (printout, job.kind) {
        (Printout::Estimate, JobKind::Order) => "Order confirmation",
        _ => printout.title(),
    };
    Head { title: tr(title).into(), job: parts.join(" · "), subject: subject.join(" · ") }
}

/// The job's positions with their calculations, matched by id.
fn positions<'a>(job: &'a Job, calc: &'a JobCalc) -> impl Iterator<Item = (&'a Position, &'a PositionCalc)> {
    job.positions.iter().zip(&calc.positions).filter(|(p, c)| p.id == c.id)
}

fn colour_name(catalog: &Catalog, code: &str) -> String {
    catalog.colour(code).map(|c| format!("{} {}", c.code, c.name)).unwrap_or_else(|_| code.to_string())
}

fn colours(colour: &str, colour_in: &str) -> String {
    if colour_in.is_empty() || colour_in == colour { colour.to_string() } else { format!("{colour} / {colour_in}") }
}

fn size(w: f64, h: f64) -> String {
    format!("{} × {} mm", mm_label(w), mm_label(h))
}

/// The height of the drawing and facts block on a style sheet.
const BLOCK_H: f64 = 300.0;

/// One page (or more) per position: its drawing, facts, cuts, glass and accessories.
pub(crate) fn style_sheets(p: &mut Pages, job: &Job, catalog: &Catalog, calc: &JobCalc) -> Result<(), PdfError> {
    let cur = fmt::currency(&catalog.currency);
    let mut any = false;
    for (pos, pc) in positions(job, calc) {
        any = true;
        let b = &pc.bom;
        p.new_page();
        let title = if pos.description.trim().is_empty() {
            trf("Position {code}", &[("code", &pos.code)])
        } else {
            trf("Position {code} · {description}", &[("code", &pos.code), ("description", &pos.description)])
        };
        p.heading(&title, BLOCK_H);
        let top = p.room(BLOCK_H);
        let ew = content_w() * 0.58;
        let view = View { text: 8.0, line: 0.6, ..View::new(ew, BLOCK_H) };
        let drawing = elevation(&pos.style, Some(b), &view)?;
        let series = catalog.series(&b.series).map(|s| format!("{} {}", s.code, s.name)).unwrap_or_else(|_| b.series.clone());
        let glass = catalog.glass(&pos.glass).map(|g| format!("{} {}", g.code, g.description)).unwrap_or_else(|_| pos.glass.clone());
        let qty = f64::from(pc.qty);
        let shown = pc.cascade.shown();
        let mut facts = vec![
            ("Quantity", pc.qty.to_string()),
            ("Size", size(b.width, b.height)),
            ("Series", series),
            ("Colour", colour_name(catalog, &b.colour)),
        ];
        if !b.colour_in.is_empty() && b.colour_in != b.colour {
            facts.push(("Inside colour", colour_name(catalog, &b.colour_in)));
        }
        facts.extend([
            ("Glass", glass),
            ("Uw", format!("{} W/m²K", num(b.thermal.uw, 2))),
            ("Weight", trf("{kg} kg each", &[("kg", &num(b.weight / qty.max(1.0), 1))])),
            // As on the estimate: before the job's discount and tax.
            ("Price each", amount(shown.taxable / qty.max(1.0), cur)),
            ("Amount", amount(shown.taxable, cur)),
            ("With tax", amount(shown.total, cur)),
        ]);
        let s = p.scene();
        s.place(&drawing.scene, Vec2::new(MARGIN, top));
        pairs(s, MARGIN + ew + 14.0, top + 6.0, content_w() - ew - 14.0, &facts);
        if !pos.notes.trim().is_empty() {
            let x = MARGIN + ew + 14.0;
            let y = top + 6.0 + 13.0 * facts.len() as f64 + 10.0;
            s.text(font::fit(pos.notes.lines().next().unwrap_or(""), 7.5, content_w() - ew - 14.0), Point::new(x, y), 7.5, MUTED, Align::Start);
        }
        p.advance(BLOCK_H + 6.0);

        p.heading(tr("Cuts"), 26.0);
        let mut t = Table::new(vec![
            Col::left(tr("Profile"), 1.3),
            Col::left(tr("Description"), 2.6),
            Col::left(tr("Role"), 1.0),
            Col::right(tr("Length mm"), 1.0),
            Col::right(tr("Angles"), 1.2),
            Col::right(tr("Qty"), 0.6),
        ]);
        for c in &b.cuts {
            let desc = catalog.series(&b.series).and_then(|s| s.profile(&c.profile)).map(|p| p.description.clone()).unwrap_or_default();
            t.row(vec![c.profile.clone(), desc, c.role.label().into(), mm_label(c.length), angles(c.angles), c.qty.to_string()]);
        }
        p.table(&t);

        if !b.glass.is_empty() {
            p.heading(tr("Glass"), 26.0);
            let mut t = Table::new(vec![
                Col::left(tr("Glass"), 1.0),
                Col::left(tr("Description"), 2.6),
                Col::right(tr("Width mm"), 1.0),
                Col::right(tr("Height mm"), 1.0),
                Col::right(tr("Qty"), 0.6),
                Col::right(tr("m² charged"), 1.0),
                Col::right(&trf("Price {currency}", &[("currency", &cur)]), 1.1),
            ]);
            for g in &b.glass {
                t.row(vec![
                    g.code.clone(),
                    g.description.clone(),
                    mm_label(g.width),
                    mm_label(g.height),
                    g.qty.to_string(),
                    num(g.charged_m2, 2),
                    money(g.price),
                ]);
            }
            p.table(&t);
        }
        if !b.accessories.is_empty() {
            p.heading(tr("Accessories"), 26.0);
            let mut t = Table::new(vec![
                Col::left(tr("Code"), 1.2),
                Col::left(tr("Description"), 3.4),
                Col::right(tr("Qty"), 0.8),
                Col::left(tr("Unit"), 0.5),
                Col::right(&trf("Price {currency}", &[("currency", &cur)]), 1.1),
            ]);
            for a in &b.accessories {
                t.row(vec![a.code.clone(), a.description.clone(), num(a.qty, 2), a.unit.label().into(), money(a.price)]);
            }
            p.table(&t);
        }
        warnings(p, &b.warnings);
    }
    if !any {
        p.line(tr("The job has no positions."), 9.0, MUTED);
    }
    Ok(())
}

fn warnings(p: &mut Pages, list: &[String]) {
    if list.is_empty() {
        return;
    }
    p.heading(tr("Warnings"), 12.0);
    for w in list.iter().take(500) {
        p.line(&format!("• {}", message(w)), 7.5, INK);
    }
}

/// Glass totals of one code across the job.
#[derive(Default)]
struct GlassSum {
    description: String,
    panes: u64,
    area: f64,
    charged: f64,
    kg: f64,
    price: f64,
}

/// Accessory totals of one code across the job.
#[derive(Default)]
struct AccessorySum {
    description: String,
    unit: &'static str,
    qty: f64,
    price: f64,
}

/// The job's materials (profiles as bought, glass, accessories) and how it is priced.
pub(crate) fn materials(p: &mut Pages, job: &Job, catalog: &Catalog, calc: &JobCalc) {
    let cur = fmt::currency(&catalog.currency);
    p.heading(tr("Profiles"), 26.0);
    let mut t = Table::new(vec![
        Col::left(tr("Profile"), 1.2),
        Col::left(tr("Description"), 2.0),
        Col::left(tr("Colour"), 1.2),
        Col::right(tr("Bars"), 1.1),
        Col::right(tr("Net m"), 0.8),
        Col::right(tr("Bought m"), 0.9),
        Col::right(tr("Scrap"), 0.8),
        Col::right("kg", 0.7),
        Col::right(&trf("Cost {currency}", &[("currency", &cur)]), 1.0),
    ]);
    let (mut net, mut gross, mut kg, mut cost) = (0.0, 0.0, 0.0, 0.0);
    for g in &calc.bars {
        let g_kg = g.gross / 1000.0 * g.kg_m;
        t.row(vec![
            g.profile.clone(),
            g.description.clone(),
            colours(&g.colour, &g.colour_in),
            format!("{} × {}", g.plan.bars.len(), mm_label(g.plan.stock.bar_length)),
            num(g.net / 1000.0, 2),
            num(g.gross / 1000.0, 2),
            pct(g.scrap, g.gross),
            num(g_kg, 1),
            money(g.raw + g.treated),
        ]);
        net += g.net;
        gross += g.gross;
        kg += g_kg;
        cost += g.raw + g.treated;
    }
    let scrap: f64 = calc.bars.iter().map(|g| g.scrap).sum();
    t.total = Some(vec![
        tr("Total").into(),
        String::new(),
        String::new(),
        String::new(),
        num(net / 1000.0, 2),
        num(gross / 1000.0, 2),
        pct(scrap, gross),
        num(kg, 1),
        money(cost),
    ]);
    p.table(&t);

    let mut glass: BTreeMap<&str, GlassSum> = BTreeMap::new();
    let mut accessories: BTreeMap<(&str, &str), AccessorySum> = BTreeMap::new();
    for pc in &calc.positions {
        for g in &pc.bom.glass {
            let e = glass.entry(g.code.as_str()).or_default();
            e.description.clone_from(&g.description);
            e.panes = e.panes.saturating_add(g.qty);
            e.area += g.area_m2 * g.qty as f64;
            e.charged += g.charged_m2;
            e.kg += g.kg;
            e.price += g.price;
        }
        for a in &pc.bom.accessories {
            let e = accessories.entry((a.code.as_str(), a.unit.symbol())).or_default();
            e.description.clone_from(&a.description);
            e.unit = a.unit.label();
            e.qty += a.qty;
            e.price += a.price;
        }
    }
    if !glass.is_empty() {
        p.heading(tr("Glass"), 26.0);
        let mut t = Table::new(vec![
            Col::left(tr("Glass"), 1.0),
            Col::left(tr("Description"), 2.8),
            Col::right(tr("Panes"), 0.7),
            Col::right("m²", 0.8),
            Col::right(tr("m² charged"), 1.0),
            Col::right("kg", 0.8),
            Col::right(&trf("Cost {currency}", &[("currency", &cur)]), 1.0),
        ]);
        for (code, g) in &glass {
            t.row(vec![
                code.to_string(),
                g.description.clone(),
                g.panes.to_string(),
                num(g.area, 2),
                num(g.charged, 2),
                num(g.kg, 1),
                money(g.price),
            ]);
        }
        p.table(&t);
    }
    if !accessories.is_empty() {
        p.heading(tr("Accessories"), 26.0);
        let mut t = Table::new(vec![
            Col::left(tr("Code"), 1.2),
            Col::left(tr("Description"), 3.4),
            Col::right(tr("Qty"), 0.8),
            Col::left(tr("Unit"), 0.5),
            Col::right(&trf("Cost {currency}", &[("currency", &cur)]), 1.0),
        ]);
        for ((code, _), a) in &accessories {
            t.row(vec![code.to_string(), a.description.clone(), num(a.qty, 2), a.unit.into(), money(a.price)]);
        }
        p.table(&t);
    }

    let c = &calc.costs;
    p.heading(tr("Costs"), 26.0);
    let mut t = Table::new(vec![Col::left("", 4.0), Col::right(&trf("Amount {currency}", &[("currency", &cur)]), 1.2)]);
    for (k, v) in [
        ("Profiles", c.profiles_raw),
        ("Surface treatment", c.profiles_treated),
        ("Profile scrap", c.lost_scrap),
        ("Glass", c.glass),
        ("Fittings", c.fittings),
        ("Gaskets", c.gaskets),
        ("Labour", c.labour),
    ] {
        t.row(vec![tr(k).into(), money(v)]);
    }
    t.total = Some(vec![tr("Net cost").into(), money(c.pure())]);
    p.table(&t);

    let s = calc.cascade.shown();
    let r = &job.pricing;
    let rate = |v: f64| if v.is_finite() && v != 0.0 { fmt::pct(v, 1) } else { String::new() };
    p.heading(tr("Price"), 26.0);
    let mut t = Table::new(vec![Col::left("", 3.2), Col::right(tr("Rate"), 0.8), Col::right(&trf("Amount {currency}", &[("currency", &cur)]), 1.2)]);
    for (k, pc, v) in [
        ("Net cost", String::new(), s.pure),
        ("Overheads", rate(r.general_pct), s.general),
        ("Industrial cost", String::new(), s.industrial),
        ("Profit", rate(r.profit_pct), s.profit),
        ("Commission", rate(r.commission_pct), s.commission),
        ("Total cost", String::new(), s.total_cost),
        ("Expenses", rate(r.misc_pct), s.misc),
        ("Fixed expenses", String::new(), s.expenses),
        ("Taxable amount", String::new(), s.taxable),
        ("Discount", rate(r.discount_pct), -s.discount),
        ("Net amount", String::new(), s.net),
        ("Tax", rate(r.vat_pct), s.vat),
    ] {
        // A job without the catalog's expenses prints no row for them.
        if k == "Fixed expenses" && v == 0.0 {
            continue;
        }
        t.row(vec![tr(k).into(), pc, money(v)]);
    }
    t.total = Some(vec![tr("Total").into(), String::new(), money(s.total)]);
    p.table(&t);
    p.line(&trf("Weight {kg} kg", &[("kg", &num(calc.weight, 1))]), 8.0, INK);
    warnings(p, &calc.warnings);
}

fn group_title(g: &BarGroup) -> String {
    let desc = if g.description.is_empty() { String::new() } else { format!(" {}", g.description) };
    format!("{}{desc} · {}", g.profile, colours(&g.colour, &g.colour_in))
}

/// Every cut of the job, by profile and colour.
pub(crate) fn cutting_list(p: &mut Pages, job: &Job, calc: &JobCalc) {
    if calc.bars.is_empty() {
        p.line(tr("Nothing to cut."), 9.0, MUTED);
    }
    for g in &calc.bars {
        p.heading(&group_title(g), 26.0);
        let mut t = Table::new(vec![
            Col::left(tr("Position"), 0.8),
            Col::left(tr("Description"), 2.6),
            Col::left(tr("Role"), 1.0),
            Col::right(tr("Length mm"), 1.0),
            Col::right(tr("Angles"), 1.2),
            Col::right(tr("Qty"), 0.6),
        ]);
        let (mut pieces, mut net) = (0u64, 0.0);
        for (pos, pc) in positions(job, calc) {
            let b = &pc.bom;
            if b.series != g.series || b.colour != g.colour || b.colour_in != g.colour_in {
                continue;
            }
            for c in b.cuts.iter().filter(|c| c.profile == g.profile) {
                t.row(vec![
                    pos.code.clone(),
                    pos.description.clone(),
                    c.role.label().into(),
                    mm_label(c.length),
                    angles(c.angles),
                    c.qty.to_string(),
                ]);
                pieces = pieces.saturating_add(c.qty);
                net += c.length * c.qty as f64;
            }
        }
        t.total =
            Some(vec![tr("Total").into(), String::new(), String::new(), format!("{} m", num(net / 1000.0, 2)), String::new(), pieces.to_string()]);
        p.table(&t);
    }
}

const PIECE: Color = Color::rgb(0xdd, 0xe7, 0xf0);
const OFFCUT: Color = Color::rgb(0xd5, 0xec, 0xd4);
const WASTE: Color = Color::rgb(0xa9, 0xaf, 0xb5);
const REMNANT: Color = Color::rgb(0xf3, 0xf4, 0xf5);

/// How every bar is cut, identical bars drawn once with their count.
pub(crate) fn bar_plan(p: &mut Pages, calc: &JobCalc) {
    if calc.bars.is_empty() {
        p.line(tr("Nothing to cut."), 9.0, MUTED);
    }
    for g in &calc.bars {
        p.heading(&group_title(g), 46.0);
        let st = &g.plan.stock;
        let n = g.plan.bars.len();
        let bars = if n == 1 { tr("1 bar").to_string() } else { trf("{n} bars", &[("n", &n)]) };
        p.line(
            &trf(
                "Bar {bar} mm · kerf {kerf} · trims {head} + {end} · {bars} · net {net} m · bought {bought} m · scrap {scrap}",
                &[
                    ("bar", &mm_label(st.bar_length)),
                    ("kerf", &mm_label(st.kerf)),
                    ("head", &mm_label(st.head_trim)),
                    ("end", &mm_label(st.end_trim)),
                    ("bars", &bars),
                    ("net", &num(g.net / 1000.0, 2)),
                    ("bought", &num(g.gross / 1000.0, 2)),
                    ("scrap", &pct(g.scrap, g.gross)),
                ],
            ),
            7.5,
            MUTED,
        );
        // Identical bars (the same cuts, labels and remnant) are drawn once, in first-seen order.
        let mut seen: HashMap<Vec<(i64, i64, usize)>, usize> = HashMap::new();
        let mut patterns: Vec<(usize, usize)> = Vec::new();
        for (i, bar) in g.plan.bars.iter().enumerate() {
            let key: Vec<(i64, i64, usize)> = bar.cuts.iter().map(|c| (tenths(c.at), tenths(c.length), label_id(g, c.piece))).collect();
            match seen.get(&key) {
                Some(&k) => {
                    if let Some(pat) = patterns.get_mut(k) {
                        pat.1 += 1;
                    }
                }
                None => {
                    seen.insert(key, patterns.len());
                    patterns.push((i, 1));
                }
            }
        }
        for &(i, count) in &patterns {
            if let Some(bar) = g.plan.bars.get(i) {
                draw_bar(p, g, bar, count);
            }
        }
        for &(i, n) in &g.plan.unplaced {
            let (label, len) = g.pieces.get(i).map_or((String::new(), 0.0), |pc| (pc.label.clone(), pc.length));
            p.line(
                &trf("Longer than a bar: position {code}, {length} mm × {n}", &[("code", &label), ("length", &mm_label(len)), ("n", &n)]),
                7.5,
                INK,
            );
        }
    }
}

fn tenths(v: f64) -> i64 {
    let t = (v * 10.0).round();
    if t.is_finite() { t as i64 } else { 0 }
}

/// Pieces with the same label and length look the same in the plan; key them by the first such.
fn label_id(g: &BarGroup, piece: usize) -> usize {
    match g.pieces.get(piece) {
        Some(pc) => g.pieces.iter().position(|o| o.label == pc.label && tenths(o.length) == tenths(pc.length)).unwrap_or(piece),
        None => piece,
    }
}

fn draw_bar(p: &mut Pages, g: &BarGroup, bar: &Bar, count: usize) {
    const H: f64 = 32.0;
    let len = g.plan.stock.bar_length;
    if !(len.is_finite() && len > 0.0) {
        return;
    }
    let top = p.room(H);
    let (x0, x1) = (MARGIN + 30.0, PAGE_W - MARGIN);
    let k = (x1 - x0) / len;
    let (y0, y1) = (top + 6.0, top + 20.0);
    let x = |mm: f64| x0 + mm.clamp(0.0, len) * k;
    let s = p.scene();
    s.text(format!("{count} ×"), Point::new(MARGIN, y1 - 3.5), 8.0, INK, Align::Start);
    s.fill_rect(Rect::new(x0, y0, x1, y1), WASTE);
    let rem_end = len - g.plan.stock.end_trim;
    let rem = Rect::new(x(rem_end - bar.remnant), y0, x(rem_end), y1);
    if rem.width() > 0.0 {
        s.fill_rect(rem, if bar.offcut { OFFCUT } else { REMNANT });
        let label = if bar.offcut { trf("offcut {length}", &[("length", &mm_label(bar.remnant))]) } else { mm_label(bar.remnant) };
        // A remnant too short for its length is left unlabelled.
        if font::measure(&label, 6.5) <= rem.width() - 2.0 {
            s.text(label, Point::new(rem.center().x, y1 - 4.5), 6.5, MUTED, Align::Middle);
        }
    }
    for c in &bar.cuts {
        let r = Rect::new(x(c.at), y0, x(c.at + c.length), y1);
        s.fill_rect(r, PIECE);
        s.stroke_rect(r, INK, 0.5);
        let mid = r.center().x;
        s.text(font::fit(&mm_label(c.length), 7.0, r.width() - 2.0), Point::new(mid, y1 - 4.5), 7.0, INK, Align::Middle);
        if let Some(pc) = g.pieces.get(c.piece) {
            s.text(font::fit(&pc.label, 6.0, r.width() - 2.0), Point::new(mid, y1 + 8.0), 6.0, MUTED, Align::Middle);
        }
    }
    s.stroke_rect(Rect::new(x0, y0, x1, y1), INK, 0.7);
    p.advance(H);
}

/// The customer's estimate: one line per position with its drawing, then the totals.
pub(crate) fn estimate(p: &mut Pages, job: &Job, catalog: &Catalog, calc: &JobCalc) -> Result<(), PdfError> {
    let cur = fmt::currency(&catalog.currency);
    let c = &job.customer;
    let mut to: Vec<(&str, String)> = Vec::new();
    let city = [c.postcode.as_str(), c.city.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    for (k, v) in
        [("Customer", c.name.clone()), ("Address", c.address.clone()), ("", city), ("", c.country.clone()), ("Reference", c.reference.clone())]
    {
        if !v.trim().is_empty() {
            to.push((k, v));
        }
    }
    let mut about: Vec<(&str, String)> = vec![("Job", job.code.clone())];
    if let Some(d) = job.date {
        about.push(("Date", fmt::date(d)));
    }
    if let Some(d) = job.delivery {
        about.push(("Delivery", fmt::date(d)));
    }
    if !job.description.trim().is_empty() {
        about.push(("Description", job.description.clone()));
    }
    let top = p.room(13.0 * to.len().max(about.len()) as f64 + 10.0);
    let half = content_w() / 2.0;
    let s = p.scene();
    let h = pairs(s, MARGIN, top, half - 10.0, &to).max(pairs(s, MARGIN + half + 10.0, top, half - 10.0, &about));
    p.advance(h + 12.0);

    const ROW: f64 = 92.0;
    let cols = [
        ("Pos.", 0.5, Align::Start),
        ("", 1.5, Align::Start),
        ("Description", 3.4, Align::Start),
        ("Qty", 0.5, Align::End),
        ("Price each", 1.1, Align::End),
        ("Amount", 1.2, Align::End),
    ];
    let total_w: f64 = cols.iter().map(|c| c.1).sum();
    let mut xs = vec![MARGIN];
    for c in &cols {
        let last = xs.last().copied().unwrap_or(MARGIN);
        xs.push(last + content_w() * c.1 / total_w);
    }
    let at = |i: usize| xs.get(i).copied().unwrap_or(MARGIN);
    let cell_x = |i: usize, align: Align| match align {
        Align::Start => at(i) + 3.0,
        Align::Middle => (at(i) + at(i + 1)) / 2.0,
        Align::End => at(i + 1) - 3.0,
    };
    let mut page = usize::MAX;
    let mut any = false;
    for (pos, pc) in positions(job, calc) {
        any = true;
        let top = p.room(ROW + 14.0);
        if p.count() != page {
            page = p.count();
            let s = p.scene();
            s.fill_rect(Rect::new(MARGIN, top, PAGE_W - MARGIN, top + 13.0), crate::page::SHADE);
            for (i, (title, _, align)) in cols.iter().enumerate() {
                let title = if i >= 4 && !title.is_empty() { format!("{} {cur}", tr(title)) } else { tr(title).to_string() };
                s.text(title, Point::new(cell_x(i, *align), top + 9.0), 7.0, MUTED, *align);
            }
            p.advance(13.0);
        }
        let top = p.y();
        let b = &pc.bom;
        let shown = pc.cascade.shown();
        let qty = f64::from(pc.qty.max(1));
        let thumb = View { text: 5.5, line: 0.4, ..View::new(at(2) - at(1) - 4.0, ROW - 8.0) };
        let drawing = elevation(&pos.style, Some(b), &thumb)?;
        let series = catalog.series(&b.series).map(|s| s.name.clone()).unwrap_or_default();
        let lines = [
            if pos.description.trim().is_empty() { tr("Window").to_string() } else { pos.description.clone() },
            size(b.width, b.height),
            format!("{} {series}", b.series),
            trf("Colour {colour}", &[("colour", &colours(&b.colour, &b.colour_in))]),
            trf("Glass {glass}", &[("glass", &pos.glass)]),
            format!("Uw {} W/m²K", num(b.thermal.uw, 2)),
        ];
        let s = p.scene();
        s.text(font::fit(&pos.code, 8.0, at(1) - at(0) - 4.0), Point::new(cell_x(0, Align::Start), top + 12.0), 8.0, INK, Align::Start);
        s.place(&drawing.scene, Vec2::new(at(1) + 2.0, top + 4.0));
        let dw = at(3) - at(2) - 6.0;
        for (i, l) in lines.iter().enumerate() {
            let (size, color) = if i == 0 { (8.5, INK) } else { (7.5, MUTED) };
            s.text(font::fit(l, size, dw), Point::new(cell_x(2, Align::Start), top + 12.0 + 11.0 * i as f64), size, color, Align::Start);
        }
        s.text(pc.qty.to_string(), Point::new(cell_x(3, Align::End), top + 12.0), 8.0, INK, Align::End);
        s.text(money(shown.taxable / qty), Point::new(cell_x(4, Align::End), top + 12.0), 8.0, INK, Align::End);
        s.text(money(shown.taxable), Point::new(cell_x(5, Align::End), top + 12.0), 8.0, INK, Align::End);
        s.line(Point::new(MARGIN, top + ROW), Point::new(PAGE_W - MARGIN, top + ROW), crate::page::RULE, 0.4);
        p.advance(ROW);
    }
    if !any {
        p.line(tr("The job has no positions."), 9.0, MUTED);
        return Ok(());
    }
    let s = calc.cascade.shown();
    let r = &job.pricing;
    let rate = |label: &str, v: f64| if v.is_finite() && v != 0.0 { format!("{} ({})", tr(label), fmt::pct(v, 1)) } else { tr(label).to_string() };
    let mut rows = vec![(tr("Subtotal").to_string(), s.taxable)];
    if s.discount != 0.0 {
        rows.push((rate("Discount", r.discount_pct), -s.discount));
        rows.push((tr("Net amount").to_string(), s.net));
    }
    rows.push((rate("Tax", r.vat_pct), s.vat));
    let top = p.room(14.0 * (rows.len() + 1) as f64 + 10.0) + 6.0;
    let (kx, vx) = (at(3), PAGE_W - MARGIN - 3.0);
    let sc = p.scene();
    let mut y = top;
    for (k, v) in &rows {
        sc.text(k.clone(), Point::new(kx, y + 10.0), 8.0, MUTED, Align::Start);
        sc.text(amount(*v, cur), Point::new(vx, y + 10.0), 8.0, INK, Align::End);
        y += 14.0;
    }
    sc.line(Point::new(kx, y + 2.0), Point::new(PAGE_W - MARGIN, y + 2.0), INK, 0.8);
    sc.text(tr("Total"), Point::new(kx, y + 15.0), 10.0, INK, Align::Start);
    sc.text(amount(s.total, cur), Point::new(vx, y + 15.0), 10.0, INK, Align::End);
    p.advance(y + 22.0 - top + 6.0);
    Ok(())
}
