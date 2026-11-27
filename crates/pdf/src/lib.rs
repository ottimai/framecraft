//! FrameCraft printouts.
//!
//! A job prints as A4 pages: a style sheet per position (its drawing, facts, cuts, glass and
//! accessories), the materials and costs of the whole job, the cutting list, the bar plan and the
//! customer's estimate. Each printout is laid out as render [`Scene`]s ([`pages`]), so the same
//! pages can be previewed on screen; [`to_pdf`] writes scenes to a PDF with krilla, all vector.
//! Labels are drawn with render's stroke font, so the text is not selectable in a PDF reader.
//!
//! Printouts are in the calling thread's interface language (`framecraft_i18n::current`): its
//! labels, number, money and date formats. Catalog text (descriptions, colour names) prints as the
//! supplier wrote it. Run under `framecraft_i18n::scoped` to print in another language.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod offer;
mod page;
mod sheets;
mod write;

use framecraft_calc::{CalcError, JobCalc, calc_job};
use framecraft_catalog::Catalog;
use framecraft_doc::Job;
use framecraft_render::{RenderError, Scene};

pub use offer::{About, Company, Cover, Offer, THEMES, offer_pages, print_offer, theme};
pub use page::{MAX_PAGES, PAGE_H, PAGE_W};
pub use write::{MAX_PAGE_SIDE, check_picture, to_pdf};

/// Why a printout could not be made.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PdfError {
    #[error("there is nothing to print")]
    Empty,
    #[error("a {0} × {1} pt page cannot be printed")]
    PageSize(f64, f64),
    #[error("the printout is longer than {0} pages")]
    TooManyPages(usize),
    #[error("cannot write the PDF: {0}")]
    Write(String),
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error(transparent)]
    Calc(#[from] CalcError),
}

/// One of the printouts of a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Printout {
    /// A page per position: its drawing, facts, cuts, glass and accessories.
    StyleSheets,
    /// The job's profiles as bought, glass, accessories, costs and price.
    Materials,
    /// Every cut by profile and colour.
    CuttingList,
    /// How each stock bar is cut.
    BarPlan,
    /// What the customer is offered: a line per position and the totals.
    Estimate,
}

impl Printout {
    /// Every printout, in the order a full printout uses.
    pub const ALL: [Printout; 5] = [Printout::StyleSheets, Printout::Materials, Printout::CuttingList, Printout::BarPlan, Printout::Estimate];

    /// The id used by commands and the command line ("cutting-list").
    pub fn id(self) -> &'static str {
        match self {
            Printout::StyleSheets => "style-sheets",
            Printout::Materials => "materials",
            Printout::CuttingList => "cutting-list",
            Printout::BarPlan => "bar-plan",
            Printout::Estimate => "estimate",
        }
    }

    /// The printout with `id`.
    pub fn parse(id: &str) -> Option<Printout> {
        Printout::ALL.into_iter().find(|p| p.id() == id.trim())
    }

    /// The title on its pages, in English (the key of its translation).
    pub fn title(self) -> &'static str {
        match self {
            Printout::StyleSheets => "Style sheets",
            Printout::Materials => "Materials and costs",
            Printout::CuttingList => "Cutting list",
            Printout::BarPlan => "Bar plan",
            Printout::Estimate => "Estimate",
        }
    }
}

/// The A4 pages of `printout` for `job`, already calculated as `calc`, numbered on their own.
pub fn pages(job: &Job, catalog: &Catalog, calc: &JobCalc, printout: Printout) -> Result<Vec<Scene>, PdfError> {
    let mut p = page::Pages::new(sheets::head(job, printout));
    match printout {
        Printout::StyleSheets => sheets::style_sheets(&mut p, job, catalog, calc)?,
        Printout::Materials => sheets::materials(&mut p, job, catalog, calc),
        Printout::CuttingList => sheets::cutting_list(&mut p, job, calc),
        Printout::BarPlan => sheets::bar_plan(&mut p, calc),
        Printout::Estimate => sheets::estimate(&mut p, job, catalog, calc)?,
    }
    p.finish()
}

/// `printouts` of `job` one after the other, calculated with `catalog`, as a PDF.
pub fn print(job: &Job, catalog: &Catalog, printouts: &[Printout]) -> Result<Vec<u8>, PdfError> {
    let calc = calc_job(job, catalog)?;
    let mut all = Vec::new();
    for &printout in printouts {
        let more = pages(job, catalog, &calc, printout)?;
        if all.len() + more.len() > MAX_PAGES {
            return Err(PdfError::TooManyPages(MAX_PAGES));
        }
        all.extend(more);
    }
    let what = match printouts {
        [one] => one.title(),
        _ => "Printout",
    };
    let what = framecraft_i18n::tr(what);
    to_pdf(&all, &format!("{} – {what}", job.code))
}

#[cfg(test)]
mod offer_tests;
#[cfg(test)]
mod tests;
