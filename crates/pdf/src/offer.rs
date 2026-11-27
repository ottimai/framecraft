//! The customer offer: the estimate dressed for the customer, after FP PRO's "Offerta per il
//! cliente". A cover in the theme colour with the logo, the title and a photo; a covering letter;
//! a page about the company; a block per position (its drawing, description, size, pieces, unit
//! price, the variants it is made in, the unit and total price) in the theme's bars; the totals; a
//! closing text; the terms of sale; a back cover with the company's details. Every part but the
//! positions and totals can be left out, and the theme colour, logo, pictures and texts come from
//! the offer setup ([`Offer`]).

use framecraft_calc::{JobCalc, PositionCalc};
use framecraft_catalog::Catalog;
use framecraft_doc::{Job, Position};
use framecraft_geom::{Point, Rect, Vec2};
use framecraft_i18n::{fmt, tr, trf};
use framecraft_render::{Align, Color, Picture, Scene, View, elevation, font, mm_label};

use crate::page::{Chrome, Head, INK, MARGIN, MUTED, OfferChrome, PAGE_H, PAGE_W, Pages, amount, content_w, num};
use crate::{MAX_PAGES, PdfError, to_pdf};

/// FP PRO's six document themes, by id: orange, light blue, grey, black, green and violet.
pub const THEMES: [(&str, Color); 6] = [
    ("orange", Color::rgb(0xE9, 0x88, 0x06)),
    ("light-blue", Color::rgb(0x65, 0xA8, 0xC2)),
    ("grey", Color::rgb(0x87, 0x87, 0x87)),
    ("black", Color::rgb(0x00, 0x00, 0x00)),
    ("green", Color::rgb(0xDC, 0xDC, 0x00)),
    ("violet", Color::rgb(0x2B, 0x2B, 0x69)),
];

/// The theme `id` names, or a `#RRGGBB` colour; `None` for anything else.
pub fn theme(id: &str) -> Option<Color> {
    let id = id.trim();
    if let Some(hex) = id.strip_prefix('#') {
        let byte = |i: usize| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
        return match (hex.len(), byte(0), byte(2), byte(4)) {
            (6, Some(r), Some(g), Some(b)) => Some(Color::rgb(r, g, b)),
            _ => None,
        };
    }
    THEMES.iter().find(|(k, _)| k.eq_ignore_ascii_case(id)).map(|(_, c)| *c)
}

/// The company the offer comes from, as its pages show it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Company {
    pub name: String,
    pub address: String,
    pub phone: String,
    pub email: String,
    pub web: String,
    /// The VAT or company registration number.
    pub vat_no: String,
}

impl Company {
    /// Address and contacts on one line, the empty ones left out.
    fn line(&self) -> String {
        let mut parts: Vec<String> =
            [&self.name, &self.address].into_iter().filter(|s| !s.trim().is_empty()).map(|s| s.replace('\n', ", ")).collect();
        if !self.phone.trim().is_empty() {
            parts.push(trf("Tel. {phone}", &[("phone", &self.phone)]));
        }
        parts.extend([&self.email, &self.web].into_iter().filter(|s| !s.trim().is_empty()).cloned());
        if !self.vat_no.trim().is_empty() {
            parts.push(trf("VAT no. {no}", &[("no", &self.vat_no)]));
        }
        parts.join(" · ")
    }
}

/// The cover: its title and the photo under it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cover {
    /// Empty: "Offer" in the printout's language.
    pub title: String,
    pub photo: Option<Picture>,
}

/// The page about the company.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct About {
    pub text: String,
    pub picture: Option<Picture>,
    /// The picture above the text (else below it).
    pub picture_first: bool,
}

/// How the customer offer looks and what it says besides the positions.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub theme: Color,
    pub company: Company,
    pub logo: Option<Picture>,
    /// `None`: no cover.
    pub cover: Option<Cover>,
    /// The covering letter's text (empty: a standard one); `None`: no letter.
    pub letter: Option<String>,
    /// `None`: no page about the company.
    pub about: Option<About>,
    /// The text after the totals (empty: a standard one); `None`: none.
    pub closing: Option<String>,
    /// The general terms of sale, on their own page; `None`: none.
    pub terms: Option<String>,
    pub back_cover: bool,
}

impl Default for Offer {
    fn default() -> Offer {
        Offer {
            theme: THEMES[1].1,
            company: Company::default(),
            logo: None,
            cover: Some(Cover::default()),
            letter: Some(String::new()),
            about: None,
            closing: Some(String::new()),
            terms: None,
            back_cover: true,
        }
    }
}

/// The page dress' darker grey ("ITEM n", "TOTAL PRICE") and lighter grey ("UNIT TOTAL").
const DARK: Color = Color::rgb(0x80, 0x80, 0x80);
const LIGHT: Color = Color::rgb(0xD9, 0xD9, 0xD9);

/// Text that reads on `bg`: white on a dark colour, ink on a light one.
fn on(bg: Color) -> Color {
    let l = 0.2126 * f64::from(bg.r) + 0.7152 * f64::from(bg.g) + 0.0722 * f64::from(bg.b);
    if l > 170.0 { INK } else { Color::WHITE }
}

/// `c` darkened by `k` (0 keeps it, 1 is black).
fn darker(c: Color, k: f64) -> Color {
    let f = |v: u8| (f64::from(v) * (1.0 - k.clamp(0.0, 1.0))).round().clamp(0.0, 255.0) as u8;
    Color::rgb(f(c.r), f(c.g), f(c.b))
}

/// A full page from `top` to `bottom` colour in horizontal bands.
fn gradient(s: &mut Scene, top: Color, bottom: Color) {
    const BANDS: usize = 64;
    let mix = |a: u8, b: u8, t: f64| (f64::from(a) + (f64::from(b) - f64::from(a)) * t).round().clamp(0.0, 255.0) as u8;
    let h = PAGE_H / BANDS as f64;
    for i in 0..BANDS {
        let t = i as f64 / (BANDS - 1) as f64;
        let c = Color::rgb(mix(top.r, bottom.r, t), mix(top.g, bottom.g, t), mix(top.b, bottom.b, t));
        // Each band runs to the foot and the next one covers it: two anti-aliased edges meeting
        // in one pixel row would let the paper show through as a hairline.
        s.fill_rect(Rect::new(0.0, h * i as f64, PAGE_W, PAGE_H), c);
    }
}

/// The job's positions with their calculations, matched by id.
fn positions<'a>(job: &'a Job, calc: &'a JobCalc) -> impl Iterator<Item = (&'a Position, &'a PositionCalc)> {
    job.positions.iter().zip(&calc.positions).filter(|(p, c)| p.id == c.id)
}

/// "Date 27/11/2026 – Offer no. J1".
fn offer_line(job: &Job) -> String {
    match job.date {
        Some(d) => trf("Date {date} – Offer no. {code}", &[("date", &fmt::date(d)), ("code", &job.code)]),
        None => trf("Offer no. {code}", &[("code", &job.code)]),
    }
}

/// The series the job's positions are made in: "Series D70 Demo 70".
fn series_line(job: &Job, catalog: &Catalog) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for p in &job.positions {
        if !seen.contains(&p.series.as_str()) {
            seen.push(&p.series);
        }
    }
    let names: Vec<String> = seen.iter().map(|c| catalog.series(c).map(|s| format!("{c} {}", s.name)).unwrap_or_else(|_| c.to_string())).collect();
    if names.is_empty() { String::new() } else { trf("Series {names}", &[("names", &names.join(", "))]) }
}

/// The customer offer for `job`, already calculated as `calc`: the cover, the dressed pages and
/// the back cover, in order.
pub fn offer_pages(job: &Job, catalog: &Catalog, calc: &JobCalc, offer: &Offer) -> Result<Vec<Scene>, PdfError> {
    let chrome = OfferChrome {
        theme: offer.theme,
        logo: offer.logo.clone(),
        lines: [offer_line(job), series_line(job, catalog)].into_iter().filter(|l| !l.is_empty()).collect(),
        footer: offer.company.line(),
    };
    let head = Head { title: tr("Customer offer").into(), job: job.code.clone(), subject: job.customer.name.clone() };
    let mut p = Pages::with_chrome(head, Chrome::Offer(chrome));
    if let Some(text) = &offer.letter {
        letter(&mut p, job, offer, text);
    }
    if let Some(about) = &offer.about {
        about_page(&mut p, offer, about);
    }
    p.fresh_page();
    items(&mut p, job, catalog, calc, offer)?;
    totals(&mut p, job, catalog, calc, offer);
    if let Some(text) = &offer.closing {
        let text = if text.trim().is_empty() { tr(STANDARD_CLOSING) } else { text.as_str() };
        p.advance(10.0);
        p.paragraph(text, 9.5, INK);
    }
    if let Some(terms) = &offer.terms {
        p.fresh_page();
        theme_heading(&mut p, offer, tr("General terms of sale"));
        p.paragraph(terms, 8.0, INK);
    }
    let inner = p.finish()?;
    let mut all = Vec::with_capacity(inner.len() + 2);
    if let Some(c) = &offer.cover {
        all.push(cover(job, offer, c));
    }
    all.extend(inner);
    if offer.back_cover {
        all.push(back_cover(offer));
    }
    if all.len() > MAX_PAGES {
        return Err(PdfError::TooManyPages(MAX_PAGES));
    }
    Ok(all)
}

/// The customer offer for `job`, calculated with `catalog`, as a PDF.
pub fn print_offer(job: &Job, catalog: &Catalog, offer: &Offer) -> Result<Vec<u8>, PdfError> {
    let calc = framecraft_calc::calc_job(job, catalog)?;
    let pages = offer_pages(job, catalog, &calc, offer)?;
    to_pdf(&pages, &format!("{} – {}", job.code, tr("Customer offer")))
}

const STANDARD_LETTER: &str = "Dear customer,\n\nthank you for your enquiry. We are pleased to submit our offer for the windows and doors described in the following pages, made to measure in the series, colours and glazing listed for each item.\n\nWe remain at your disposal for any clarification and look forward to working with you.\n\nKind regards";
const STANDARD_CLOSING: &str = "Prices are valid for 30 days from the date of this offer. Delivery times are agreed on order confirmation. Installation, sills and building work are excluded unless listed above.";

/// A heading in the theme colour.
fn theme_heading(p: &mut Pages, offer: &Offer, text: &str) {
    let top = p.room(30.0);
    let colour = if on(offer.theme) == INK { darker(offer.theme, 0.35) } else { offer.theme };
    p.scene().text(font::fit(text, 15.0, content_w()), Point::new(MARGIN, top + 15.0), 15.0, colour, Align::Start);
    p.advance(28.0);
}

/// The covering letter: who it goes to, the offer's references and the text, signed by the company.
fn letter(p: &mut Pages, job: &Job, offer: &Offer, text: &str) {
    p.fresh_page();
    let c = &job.customer;
    let city = [c.postcode.as_str(), c.city.as_str()].into_iter().filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join(" ");
    let to: Vec<String> =
        [c.address.as_str(), city.as_str(), c.country.as_str()].into_iter().filter(|s| !s.trim().is_empty()).map(str::to_string).collect();
    let site = &job.site;
    let site_line =
        [site.name.as_str(), site.address.as_str(), site.city.as_str()].into_iter().filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join(", ");
    let mut refs: Vec<(&str, String)> = vec![("Offer no.", job.code.clone())];
    if !site_line.is_empty() {
        refs.insert(0, ("Site", site_line));
    }
    if !c.reference.trim().is_empty() {
        refs.push(("Your reference", c.reference.clone()));
    }
    let top = p.room(110.0);
    let half = content_w() / 2.0;
    let s = p.scene();
    s.text(tr("To"), Point::new(MARGIN, top + 10.0), 9.0, MUTED, Align::Start);
    let name = if c.name.trim().is_empty() { tr("Customer").to_string() } else { c.name.clone() };
    s.text(font::fit(&name, 12.0, half - 10.0), Point::new(MARGIN, top + 28.0), 12.0, INK, Align::Start);
    for (i, l) in to.iter().enumerate() {
        s.text(font::fit(l, 9.5, half - 10.0), Point::new(MARGIN, top + 44.0 + 13.0 * i as f64), 9.5, INK, Align::Start);
    }
    let rx = MARGIN + half + 10.0;
    let rw = half - 10.0;
    for (i, (k, v)) in refs.iter().enumerate() {
        let y = top + 10.0 + 16.0 * i as f64;
        s.text(font::fit(tr(k), 8.5, rw * 0.4), Point::new(rx, y), 8.5, MUTED, Align::Start);
        s.text(font::fit(v, 9.0, rw * 0.6), Point::new(rx + rw * 0.4, y), 9.0, INK, Align::Start);
    }
    p.advance(44.0 + 13.0 * to.len().max(3) as f64 + 24.0);
    let text = if text.trim().is_empty() { tr(STANDARD_LETTER) } else { text };
    p.paragraph(text, 10.0, INK);
    if !offer.company.name.trim().is_empty() {
        p.advance(14.0);
        let top = p.room(16.0);
        p.scene().text(font::fit(&offer.company.name, 10.5, content_w()), Point::new(PAGE_W - MARGIN, top + 10.5), 10.5, INK, Align::End);
        p.advance(16.0);
    }
}

/// The page about the company: a heading, its picture above or below its text.
fn about_page(p: &mut Pages, offer: &Offer, about: &About) {
    p.fresh_page();
    theme_heading(p, offer, tr("About us"));
    let picture = |p: &mut Pages| {
        if let Some(pic) = &about.picture {
            let h = (content_w() * f64::from(pic.height()) / f64::from(pic.width())).min(300.0);
            let top = p.room(h + 12.0);
            p.scene().image(pic, Rect::new(MARGIN, top, PAGE_W - MARGIN, top + h));
            p.advance(h + 12.0);
        }
    };
    if about.picture_first {
        picture(p);
    }
    p.paragraph(&about.text, 10.0, INK);
    if !about.picture_first {
        p.advance(8.0);
        picture(p);
    }
}

/// The columns of an item block: the drawing, the description, the quantity and the unit price.
struct Cols {
    thumb: (f64, f64),
    desc: (f64, f64),
    qty: (f64, f64),
    price: (f64, f64),
}

const GAP: f64 = 2.0;
const BAR: f64 = 14.0;

fn cols() -> Cols {
    let r = PAGE_W - MARGIN;
    let thumb = (MARGIN, MARGIN + 118.0);
    let price = (r - 84.0, r);
    let qty = (price.0 - GAP - 66.0, price.0 - GAP);
    let desc = (thumb.1 + GAP, qty.0 - GAP);
    Cols { thumb, desc, qty, price }
}

/// A bar from `x.0` to `x.1` at `y`, `h` high, with `text` at its start or end.
fn bar(s: &mut Scene, x: (f64, f64), y: f64, h: f64, color: Color, text: &str, size: f64, align: Align) {
    s.fill_rect(Rect::new(x.0, y, x.1, y + h), color);
    if text.is_empty() {
        return;
    }
    let base = y + h / 2.0 + font::cap_height(size) / 2.0;
    let w = (x.1 - x.0 - 8.0).max(0.0);
    let text = font::fit(text, size, w);
    let at = match align {
        Align::Start => x.0 + 4.0,
        Align::Middle => (x.0 + x.1) / 2.0,
        Align::End => x.1 - 4.0,
    };
    s.text(text, Point::new(at, base), size, on(color), align);
}

/// What a position is made in: the glass, the colours, the hardware, the thermal transmittance and
/// its notes.
fn variants(pos: &Position, pc: &PositionCalc, catalog: &Catalog, width: f64) -> Vec<String> {
    let b = &pc.bom;
    let mut out = Vec::new();
    let glass = match catalog.glass(&pos.glass) {
        Ok(g) if g.thickness > 0.0 => format!("{} – {} mm", g.description, mm_label(g.thickness)),
        Ok(g) if !g.description.trim().is_empty() => g.description.clone(),
        _ => pos.glass.clone(),
    };
    if !glass.trim().is_empty() {
        out.push(trf("Glass: {glass}", &[("glass", &glass)]));
    }
    let colour = |code: &str| catalog.colour(code).map(|c| format!("{} {}", c.code, c.name)).unwrap_or_else(|_| code.to_string());
    if !b.colour.trim().is_empty() {
        if b.colour_in.is_empty() || b.colour_in == b.colour {
            out.push(trf("Colour: {colour}", &[("colour", &colour(&b.colour))]));
        } else {
            out.push(trf("Colour outside: {colour}", &[("colour", &colour(&b.colour))]));
            out.push(trf("Colour inside: {colour}", &[("colour", &colour(&b.colour_in))]));
        }
    }
    if !pos.hardware.trim().is_empty() {
        let hw = catalog.hardware_set(&pos.hardware).map(|h| if h.description.trim().is_empty() { h.code.clone() } else { h.description.clone() });
        out.push(trf("Hardware: {set}", &[("set", &hw.unwrap_or_else(|_| pos.hardware.clone()))]));
    }
    if b.thermal.uw.is_finite() && b.thermal.uw > 0.0 {
        out.push(format!("{} {} W/m²K", tr("Thermal transmittance Uw"), num(b.thermal.uw, 2)));
    }
    for line in font::wrap(&pos.notes, 8.5, width).into_iter().filter(|l| !l.trim().is_empty()).take(12) {
        out.push(line);
    }
    out.into_iter().map(|v| format!("• {v}")).collect()
}

/// A block per position, kept on one page each.
fn items(p: &mut Pages, job: &Job, catalog: &Catalog, calc: &JobCalc, offer: &Offer) -> Result<(), PdfError> {
    let cur = fmt::currency(&catalog.currency);
    let c = cols();
    let theme = offer.theme;
    let mut any = false;
    for (n, (pos, pc)) in positions(job, calc).enumerate() {
        any = true;
        let vs = variants(pos, pc, catalog, c.desc.1 - c.desc.0 - 12.0);
        const THUMB_H: f64 = 112.0;
        let body = (BAR + 30.0 + BAR + 11.0 * vs.len() as f64 + 8.0).max(BAR + THUMB_H + 8.0);
        let block = body + 13.0 + GAP + 14.0;
        let top = p.room(block + 16.0);
        let b = &pc.bom;
        let shown = pc.cascade.shown();
        let qty = f64::from(pc.qty.max(1));
        let unit = shown.taxable / qty;
        let thumb = View { text: 5.5, line: 0.4, ..View::new(c.thumb.1 - c.thumb.0 - 8.0, THUMB_H - 8.0) };
        let drawing = elevation(&pos.style, Some(b), &thumb)?;
        let s = p.scene();
        bar(s, c.thumb, top, BAR, DARK, &format!("{}  {}", tr("ITEM"), n + 1), 8.5, Align::Start);
        bar(s, c.desc, top, BAR, theme, tr("TYPE DESCRIPTION"), 8.0, Align::Start);
        bar(s, c.qty, top, BAR, theme, tr("QUANTITY"), 8.0, Align::End);
        bar(s, c.price, top, BAR, theme, tr("UNIT PRICE"), 8.0, Align::End);
        s.place(&drawing.scene, Vec2::new(c.thumb.0 + 4.0, top + BAR + 6.0));
        let dw = c.desc.1 - c.desc.0 - 8.0;
        let title = if pos.description.trim().is_empty() { tr("Window").to_string() } else { pos.description.clone() };
        let title = if pos.code.trim().is_empty() { title } else { format!("{} – {title}", pos.code) };
        s.text(font::fit(&title, 9.5, dw), Point::new(c.desc.0 + 4.0, top + BAR + 12.0), 9.5, INK, Align::Start);
        let size = trf("W × H: {w} × {h}", &[("w", &mm_label(b.width)), ("h", &mm_label(b.height))]);
        s.text(font::fit(&size, 9.0, dw), Point::new(c.desc.0 + 4.0, top + BAR + 25.0), 9.0, INK, Align::Start);
        s.text(trf("Pieces {n}", &[("n", &pc.qty)]), Point::new(c.qty.1 - 4.0, top + BAR + 12.0), 9.0, INK, Align::End);
        s.text(font::fit(&amount(unit, cur), 9.0, c.price.1 - c.price.0 - 6.0), Point::new(c.price.1 - 4.0, top + BAR + 12.0), 9.0, INK, Align::End);
        let vy = top + BAR + 30.0;
        bar(s, (c.desc.0, c.qty.1), vy, 12.0, theme, tr("VARIANTS"), 7.5, Align::Start);
        bar(s, c.price, vy, 12.0, theme, tr("UNIT PRICE"), 7.5, Align::End);
        for (i, v) in vs.iter().enumerate() {
            s.text(font::fit(v, 8.5, dw), Point::new(c.desc.0 + 4.0, vy + 12.0 + 10.0 + 11.0 * i as f64), 8.5, INK, Align::Start);
        }
        let ty = top + body;
        bar(s, (c.desc.0, c.qty.1), ty, 13.0, LIGHT, tr("UNIT TOTAL"), 8.0, Align::End);
        s.text(font::fit(&amount(unit, cur), 8.5, c.price.1 - c.price.0 - 6.0), Point::new(c.price.1 - 4.0, ty + 9.5), 8.5, INK, Align::End);
        let gy = ty + 13.0 + GAP;
        bar(s, (c.thumb.0, c.qty.1), gy, 14.0, DARK, tr("TOTAL PRICE"), 9.0, Align::End);
        bar(s, c.price, gy, 14.0, LIGHT, &amount(shown.taxable, cur), 9.0, Align::End);
        p.advance(block + 16.0);
    }
    if !any {
        p.line(tr("The job has no positions."), 9.0, MUTED);
    }
    Ok(())
}

/// The totals: subtotal, discount, net, tax and the total in the theme's bar.
fn totals(p: &mut Pages, job: &Job, catalog: &Catalog, calc: &JobCalc, offer: &Offer) {
    if job.positions.is_empty() {
        return;
    }
    let cur = fmt::currency(&catalog.currency);
    let s = calc.cascade.shown();
    let r = &job.pricing;
    let rate = |label: &str, v: f64| if v.is_finite() && v != 0.0 { format!("{} ({})", tr(label), fmt::pct(v, 1)) } else { tr(label).to_string() };
    let mut rows = vec![(tr("Subtotal").to_string(), s.taxable)];
    if s.discount != 0.0 {
        rows.push((rate("Discount", r.discount_pct), -s.discount));
        rows.push((tr("Net amount").to_string(), s.net));
    }
    rows.push((rate("Tax", r.vat_pct), s.vat));
    let c = cols();
    let top = p.room(14.0 * rows.len() as f64 + 30.0);
    let sc = p.scene();
    let mut y = top;
    for (k, v) in &rows {
        bar(sc, (c.desc.0, c.qty.1), y, 12.0, LIGHT, k, 8.0, Align::End);
        sc.text(amount(*v, cur), Point::new(c.price.1 - 4.0, y + 9.0), 8.5, INK, Align::End);
        y += 12.0 + GAP;
    }
    bar(sc, (c.thumb.0, c.qty.1), y, 16.0, offer.theme, tr("TOTAL"), 10.0, Align::End);
    bar(sc, c.price, y, 16.0, LIGHT, &amount(s.total, cur), 10.0, Align::End);
    p.advance(y + 16.0 - top + 8.0);
}

/// The cover: the theme's gradient, a grey band down the left with the logo and the company's
/// name, the title, the customer and the photo.
fn cover(job: &Job, offer: &Offer, c: &Cover) -> Scene {
    let mut s = Scene::new(PAGE_W, PAGE_H);
    gradient(&mut s, offer.theme, darker(offer.theme, 0.30));
    let band = 132.0;
    s.fill_rect(Rect::new(0.0, 0.0, band, PAGE_H), Color::rgb(0x6B, 0x6B, 0x6B));
    if let Some(logo) = &offer.logo {
        s.fill_rect(Rect::new(12.0, 24.0, band - 12.0, 104.0), Color::WHITE);
        s.image(logo, Rect::new(18.0, 30.0, band - 18.0, 98.0));
    }
    if !offer.company.name.trim().is_empty() {
        let name = font::fit(&offer.company.name, 18.0, PAGE_H * 0.5);
        s.text_vertical(name, Point::new(band / 2.0 + 6.0, PAGE_H - 40.0), 18.0, Color::WHITE, Align::Start);
    }
    let ink = on(offer.theme);
    let x = band + 34.0;
    let w = PAGE_W - x - MARGIN;
    let title = if c.title.trim().is_empty() { tr("Offer").to_uppercase() } else { c.title.clone() };
    let mut y = 96.0;
    for line in font::wrap(&title, 36.0, w).into_iter().take(5) {
        s.text(line, Point::new(x, y), 36.0, ink, Align::Start);
        y += 46.0;
    }
    s.line(Point::new(x, y - 18.0), Point::new(x + 80.0, y - 18.0), ink, 1.0);
    if !job.customer.name.trim().is_empty() {
        s.text(font::fit(&job.customer.name, 15.0, w), Point::new(x, y + 8.0), 15.0, ink, Align::Start);
        y += 22.0;
    }
    s.text(font::fit(&offer_line(job), 10.0, w), Point::new(x, y + 8.0), 10.0, ink, Align::Start);
    if let Some(photo) = &c.photo {
        s.image(photo, Rect::new(x, y + 32.0, PAGE_W - MARGIN, PAGE_H - 60.0));
    }
    s
}

/// The back cover: the theme's gradient, the logo and the company's details at the foot.
fn back_cover(offer: &Offer) -> Scene {
    let mut s = Scene::new(PAGE_W, PAGE_H);
    gradient(&mut s, darker(offer.theme, 0.30), offer.theme);
    let ink = on(offer.theme);
    let k = &offer.company;
    let mut lines: Vec<String> = Vec::new();
    for l in [&k.name, &k.address].into_iter().filter(|v| !v.trim().is_empty()) {
        lines.extend(l.lines().map(str::to_string));
    }
    if !k.phone.trim().is_empty() {
        lines.push(trf("Tel. {phone}", &[("phone", &k.phone)]));
    }
    lines.extend([&k.email, &k.web].into_iter().filter(|v| !v.trim().is_empty()).cloned());
    if !k.vat_no.trim().is_empty() {
        lines.push(trf("VAT no. {no}", &[("no", &k.vat_no)]));
    }
    lines.truncate(10);
    let mut y = PAGE_H - 60.0 - 15.0 * lines.len() as f64;
    if let Some(logo) = &offer.logo {
        let room = Rect::new(PAGE_W / 2.0 - 90.0, y - 130.0, PAGE_W / 2.0 + 90.0, y - 30.0);
        s.fill_rect(room.inflate(8.0, 8.0), Color::WHITE);
        s.image(logo, room);
    }
    for (i, l) in lines.iter().enumerate() {
        let size = if i == 0 { 12.0 } else { 9.5 };
        s.text(font::fit(l, size, content_w()), Point::new(PAGE_W / 2.0, y), size, ink, Align::Middle);
        y += 15.0;
    }
    s
}
