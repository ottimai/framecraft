//! A4 pages: the running header and footer, flowing text and tables across page breaks.

use framecraft_geom::{Point, Rect};
use framecraft_i18n::{fmt, tr, trf};
use framecraft_render::{Align, Color, Picture, Scene, font};

use crate::PdfError;

/// A4 portrait, in points.
pub const PAGE_W: f64 = 595.28;
pub const PAGE_H: f64 = 841.89;
/// The margin all round.
pub const MARGIN: f64 = 36.0;
/// The most pages one printout makes.
pub const MAX_PAGES: usize = 5_000;

/// Where the content starts under the header, and ends above the footer.
const TOP: f64 = MARGIN + 46.0;
const BOTTOM: f64 = PAGE_H - MARGIN - 18.0;

pub const INK: Color = Color::rgb(0x1f, 0x23, 0x28);
pub const MUTED: Color = Color::rgb(0x5f, 0x66, 0x6d);
pub const RULE: Color = Color::rgb(0xb8, 0xbe, 0xc4);
pub const SHADE: Color = Color::rgb(0xec, 0xee, 0xf1);

/// The content's width.
pub fn content_w() -> f64 {
    PAGE_W - 2.0 * MARGIN
}

/// What every page of a printout says at its top and bottom.
#[derive(Debug, Clone, Default)]
pub struct Head {
    /// The printout ("Cutting list").
    pub title: String,
    /// The job's code, kind and date ("J1 · Estimate · 2026-11-14").
    pub job: String,
    /// The customer and the job's description.
    pub subject: String,
}

/// How a printout's pages are dressed.
#[derive(Debug, Clone, Default)]
pub enum Chrome {
    /// The title, job and subject over a rule; the job and page number under one.
    #[default]
    Plain,
    /// The customer offer's: a band in the theme colour with the logo at the top right, the
    /// offer's lines at the top left, the company's details and the page number at the foot.
    Offer(OfferChrome),
}

/// The customer offer's page dress.
#[derive(Debug, Clone)]
pub struct OfferChrome {
    pub theme: Color,
    pub logo: Option<Picture>,
    /// At the top left ("Date 2026-11-27 – Offer no. J1", "Series D70").
    pub lines: Vec<String>,
    /// At the foot (the company's name, address and contacts).
    pub footer: String,
}

/// Where an offer page's content starts.
const OFFER_TOP: f64 = 124.0;

/// The pages of one printout, filled top to bottom.
pub struct Pages {
    head: Head,
    chrome: Chrome,
    /// Where the content starts under the header.
    top: f64,
    pages: Vec<Scene>,
    /// The next free line on the last page.
    y: f64,
    /// Past [`MAX_PAGES`]: drawing goes to `spare` and is thrown away.
    overflow: bool,
    spare: Scene,
}

impl Pages {
    pub fn new(head: Head) -> Pages {
        Pages::with_chrome(head, Chrome::Plain)
    }

    pub fn with_chrome(head: Head, chrome: Chrome) -> Pages {
        let top = match chrome {
            Chrome::Plain => TOP,
            Chrome::Offer(_) => OFFER_TOP,
        };
        Pages { head, chrome, top, pages: Vec::new(), y: top, overflow: false, spare: Scene::new(PAGE_W, PAGE_H) }
    }

    /// Starts a page unless the current one is still empty.
    pub fn fresh_page(&mut self) {
        if self.pages.is_empty() || self.y > self.top {
            self.new_page();
        }
    }

    /// Starts a page with the header; past [`MAX_PAGES`] the content is dropped and
    /// [`Pages::finish`] fails.
    pub fn new_page(&mut self) {
        if self.pages.len() >= MAX_PAGES {
            // Callers keep drawing without checking; what they draw is never returned.
            self.overflow = true;
            self.spare.items.clear();
            self.y = self.top;
            return;
        }
        let mut s = Scene::new(PAGE_W, PAGE_H);
        let right = PAGE_W - MARGIN;
        match &self.chrome {
            Chrome::Plain => {
                s.text(font::fit(&self.head.title, 14.0, content_w() * 0.6), Point::new(MARGIN, MARGIN + 14.0), 14.0, INK, Align::Start);
                s.text(font::fit(&self.head.job, 8.0, content_w() * 0.38), Point::new(right, MARGIN + 10.0), 8.0, INK, Align::End);
                s.text(font::fit(&self.head.subject, 8.0, content_w()), Point::new(MARGIN, MARGIN + 30.0), 8.0, MUTED, Align::Start);
                s.line(Point::new(MARGIN, MARGIN + 36.0), Point::new(right, MARGIN + 36.0), INK, 0.8);
            }
            Chrome::Offer(o) => offer_head(&mut s, o),
        }
        self.pages.push(s);
        self.y = self.top;
    }

    /// The page being filled (started if there is none).
    pub fn scene(&mut self) -> &mut Scene {
        if self.pages.is_empty() {
            self.new_page();
        }
        match self.pages.last_mut() {
            Some(s) if !self.overflow => s,
            _ => &mut self.spare,
        }
    }

    pub fn y(&self) -> f64 {
        self.y
    }

    /// The pages started so far.
    pub fn count(&self) -> usize {
        self.pages.len()
    }

    /// Makes room for `h` points: a new page when the rest of this one is shorter. Returns the top
    /// of the room.
    pub fn room(&mut self, h: f64) -> f64 {
        if self.pages.is_empty() || self.y + h > BOTTOM {
            self.new_page();
        }
        self.y
    }

    /// Moves the next free line down by `h`.
    pub fn advance(&mut self, h: f64) {
        self.y += h.max(0.0);
    }

    /// A section heading, kept with at least `keep` points of what follows it.
    pub fn heading(&mut self, text: &str, keep: f64) {
        let top = self.room(26.0 + keep);
        let y = if top > self.top { top + 8.0 } else { top };
        let s = self.scene();
        s.text(font::fit(text, 10.5, content_w()), Point::new(MARGIN, y + 10.5), 10.5, INK, Align::Start);
        self.y = y + 18.0;
    }

    /// `text` wrapped to the content width and flowed across pages, a line every
    /// `size × 1.4`.
    pub fn paragraph(&mut self, text: &str, size: f64, color: Color) {
        let lead = size * 1.4;
        for line in font::wrap(text, size, content_w()) {
            let top = self.room(lead);
            if !line.is_empty() {
                self.scene().text(line, Point::new(MARGIN, top + size), size, color, Align::Start);
            }
            self.advance(lead);
        }
    }

    /// A line of plain text.
    pub fn line(&mut self, text: &str, size: f64, color: Color) {
        let top = self.room(size * 1.5);
        self.scene().text(font::fit(text, size, content_w()), Point::new(MARGIN, top + size), size, color, Align::Start);
        self.advance(size * 1.5);
    }

    /// `table`, across pages as needed, its header repeated on each.
    pub fn table(&mut self, table: &Table) {
        if table.cols.is_empty() {
            return;
        }
        let total: f64 = table.cols.iter().map(|c| c.weight.max(0.0)).sum();
        if total <= 0.0 {
            return;
        }
        let mut xs = vec![MARGIN];
        for c in &table.cols {
            let last = xs.last().copied().unwrap_or(MARGIN);
            xs.push(last + content_w() * c.weight.max(0.0) / total);
        }
        let mut header = true;
        let rows = table.rows.iter().map(|r| (r, false)).chain(table.total.iter().map(|r| (r, true)));
        for (row, is_total) in rows {
            let need = if header { HEAD_H + ROW_H } else { ROW_H };
            let before = self.pages.len();
            self.room(need);
            if header || self.pages.len() != before {
                self.header_row(table, &xs);
            }
            header = false;
            let y = self.y;
            let s = self.scene();
            if is_total {
                s.line(Point::new(MARGIN, y), Point::new(PAGE_W - MARGIN, y), INK, 0.6);
            }
            cells(s, table, &xs, row, y, ROW_H, TEXT, INK);
            if !is_total {
                s.line(Point::new(MARGIN, y + ROW_H), Point::new(PAGE_W - MARGIN, y + ROW_H), SHADE, 0.4);
            }
            self.y += ROW_H;
        }
        if header {
            // No rows: the header alone, so the reader sees the section is empty.
            self.room(HEAD_H);
            self.header_row(table, &xs);
        }
        self.advance(6.0);
    }

    fn header_row(&mut self, table: &Table, xs: &[f64]) {
        let y = self.y;
        let s = self.scene();
        s.fill_rect(Rect::new(MARGIN, y, PAGE_W - MARGIN, y + HEAD_H), SHADE);
        let titles: Vec<String> = table.cols.iter().map(|c| c.title.clone()).collect();
        cells(s, table, xs, &titles, y, HEAD_H, HEAD_TEXT, MUTED);
        self.y += HEAD_H;
    }

    /// The pages with their footers ("page 2 / 5"), or an error when they ran past
    /// [`MAX_PAGES`].
    pub fn finish(self) -> Result<Vec<Scene>, PdfError> {
        if self.overflow {
            return Err(PdfError::TooManyPages(MAX_PAGES));
        }
        let n = self.pages.len();
        let mut pages = self.pages;
        let (rule, foot) = match &self.chrome {
            Chrome::Plain => (RULE, self.head.job.as_str()),
            Chrome::Offer(o) => (o.theme, o.footer.as_str()),
        };
        for (i, s) in pages.iter_mut().enumerate() {
            let y = PAGE_H - MARGIN;
            s.line(Point::new(MARGIN, y - 10.0), Point::new(PAGE_W - MARGIN, y - 10.0), rule, 0.5);
            s.text(font::fit(foot, 7.0, content_w() * 0.8), Point::new(MARGIN, y), 7.0, MUTED, Align::Start);
            s.text(trf("Page {page} / {pages}", &[("page", &(i + 1)), ("pages", &n)]), Point::new(PAGE_W - MARGIN, y), 7.0, MUTED, Align::End);
        }
        Ok(pages)
    }
}

/// The offer's page head: the theme's band sweeping down to the top right corner with the logo
/// on it, and the offer's lines at the top left.
fn offer_head(s: &mut Scene, o: &OfferChrome) {
    let mut band = framecraft_geom::BezPath::new();
    band.move_to(Point::new(PAGE_W * 0.40, 0.0));
    band.line_to(Point::new(PAGE_W, 0.0));
    band.line_to(Point::new(PAGE_W, 112.0));
    band.curve_to(Point::new(PAGE_W * 0.80, 70.0), Point::new(PAGE_W * 0.58, 22.0), Point::new(PAGE_W * 0.40, 0.0));
    band.close_path();
    s.fill(band, o.theme);
    if let Some(logo) = &o.logo {
        s.image(logo, Rect::new(PAGE_W - MARGIN - 120.0, 14.0, PAGE_W - MARGIN, 62.0));
    }
    for (i, line) in o.lines.iter().take(3).enumerate() {
        let size = if i == 0 { 9.5 } else { 8.5 };
        s.text(font::fit(line, size, content_w() * 0.5), Point::new(MARGIN, 58.0 + 13.0 * i as f64), size, INK, Align::Start);
    }
}

const ROW_H: f64 = 12.0;
const HEAD_H: f64 = 13.0;
const TEXT: f64 = 7.5;
const HEAD_TEXT: f64 = 7.0;
const PAD: f64 = 3.0;

fn cells(s: &mut Scene, table: &Table, xs: &[f64], row: &[String], y: f64, h: f64, size: f64, color: Color) {
    for (i, (col, text)) in table.cols.iter().zip(row).enumerate() {
        let (Some(&x0), Some(&x1)) = (xs.get(i), xs.get(i + 1)) else { continue };
        let text = font::fit(text, size, (x1 - x0 - 2.0 * PAD).max(0.0));
        let base = y + h / 2.0 + font::cap_height(size) / 2.0;
        let x = match col.align {
            Align::Start => x0 + PAD,
            Align::Middle => (x0 + x1) / 2.0,
            Align::End => x1 - PAD,
        };
        s.text(text, Point::new(x, base), size, color, col.align);
    }
}

/// One column: its title, its share of the width and where its text sits.
#[derive(Debug, Clone)]
pub struct Col {
    pub title: String,
    pub weight: f64,
    pub align: Align,
}

impl Col {
    pub fn left(title: &str, weight: f64) -> Col {
        Col { title: title.into(), weight, align: Align::Start }
    }

    pub fn right(title: &str, weight: f64) -> Col {
        Col { title: title.into(), weight, align: Align::End }
    }
}

/// A table: columns, rows and an optional total row under a rule.
#[derive(Debug, Clone, Default)]
pub struct Table {
    pub cols: Vec<Col>,
    pub rows: Vec<Vec<String>>,
    pub total: Option<Vec<String>>,
}

impl Table {
    pub fn new(cols: Vec<Col>) -> Table {
        Table { cols, rows: Vec::new(), total: None }
    }

    pub fn row(&mut self, cells: Vec<String>) {
        self.rows.push(cells);
    }
}

/// Label–value pairs in two columns at `(x, y)`, `w` wide, the labels translated; returns the
/// height used.
pub fn pairs(s: &mut Scene, x: f64, y: f64, w: f64, items: &[(&str, String)]) -> f64 {
    let key_w = w * 0.38;
    let mut yy = y;
    for (k, v) in items {
        s.text(font::fit(tr(k), 7.5, key_w - PAD), Point::new(x, yy + 9.0), 7.5, MUTED, Align::Start);
        s.text(font::fit(v, 8.0, w - key_w), Point::new(x + key_w, yy + 9.0), 8.0, INK, Align::Start);
        yy += 13.0;
    }
    yy - y
}

/// `v` rounded to the cent with thousands separated, as the interface language writes it:
/// "12,345.60", "12.345,60". Not finite: "–".
pub fn money(v: f64) -> String {
    fmt::grouped(framecraft_calc::money(v), 2)
}

/// `v` rounded to the cent, then the currency: "12,345.60 EUR", "12.345,60 €".
pub fn amount(v: f64, currency: &str) -> String {
    fmt::money(framecraft_calc::money(v), currency)
}

/// `v` with `places` decimals; not finite: "–".
pub fn num(v: f64, places: usize) -> String {
    fmt::num(v, places)
}

/// A pair of saw angles: "45° / 90°".
pub fn angles(a: [f64; 2]) -> String {
    format!("{}° / {}°", fmt::mm(a[0]), fmt::mm(a[1]))
}

/// A percentage of `part` in `whole`, one decimal; "–" for no whole.
pub fn pct(part: f64, whole: f64) -> String {
    let p = part / whole * 100.0;
    if whole > 0.0 && p.is_finite() { fmt::pct(p, 1) } else { fmt::NONE.into() }
}
