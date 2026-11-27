//! The customer offer (the incumbent's FPOffer): how it looks and what it says besides the
//! positions — the colour theme, the company's details and logo, a cover with a title and a photo,
//! the covering letter, a page about the company, the text after the totals, the general terms of
//! sale and a back cover. `offer.setup` sets them once (the desktop app keeps them with its
//! settings, like the CE marking setup); `print.offer` prints the active job's offer as a PDF.
//!
//! Pictures are kept as paths and read again when the offer is printed, so a new logo saved over
//! the old file is the one printed. `offer.setup` reads each one it is given and refuses a file
//! that is not a PNG or JPEG a PDF can take; `print.offer` says which one went missing since.

/// The colour themes `offer.setup` takes by name.
pub use framecraft_pdf::THEMES;
use framecraft_pdf::{About, Company, Cover, Offer};
use framecraft_render::{MAX_PICTURE_BYTES, Picture};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cmd::CommandSpec;
use crate::cmd::export::print_lang;
use crate::cmd::file::path_param;
use crate::cmd::job::to_json;
use crate::params::{opt_bool, opt_string};
use crate::{Result, Session, bad, file_access, spec};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec!(
            "offer.setup",
            "Customer offer setup",
            "{theme? (orange | light-blue | grey | black | green | violet; or a #RRGGBB colour), company? (empty: the CE marking's manufacturer), address? (empty: the CE marking's address), phone?, email?, web?, vat_no?, logo? (.png or .jpg; \"\": none), cover?, cover_title? (empty: the word Offer in the printout's language), cover_photo? (.png or .jpg; \"\": none), letter?, letter_text? (empty: a standard letter), about?, about_text?, about_picture? (.png or .jpg; \"\": none), about_picture_first?, closing?, closing_text? (empty: a standard text), terms?, terms_text?, back_cover?}",
            false,
            setup
        ),
        spec!("print.offer", "Offer to customer", "{path (.pdf), lang? (en: English | it: Italiano)}", false, print),
    ]
}

/// The longest company name, phone, email, web address, VAT number, title or theme, in bytes.
pub const MAX_LINE: usize = 1024;
/// The longest address, in bytes.
pub const MAX_ADDRESS: usize = 4 * 1024;
/// The longest letter, page about the company, closing text or terms of sale, in bytes. Four of
/// them fit in the desktop app's settings file with room to spare.
pub const MAX_OFFER_TEXT: usize = 16 * 1024;
/// The longest picture path, in bytes.
pub const MAX_PICTURE_PATH: usize = 4 * 1024;

/// The theme a new setup has: light blue, the incumbent's first offer's.
pub const DEFAULT_THEME: &str = "light-blue";

/// What the customer offer looks like and says. Kept by the app with its settings, not in a
/// catalog or a job. Read leniently: a settings file written by a later version still loads, and
/// a hand-edited one is checked again when the offer is printed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OfferSetup {
    /// One of [`framecraft_pdf::THEMES`] or a `#RRGGBB` colour.
    pub theme: String,
    /// Empty: the CE marking's manufacturer.
    pub company: String,
    /// Empty: the CE marking's address.
    pub address: String,
    pub phone: String,
    pub email: String,
    pub web: String,
    pub vat_no: String,
    /// A PNG or JPEG file; empty: none.
    pub logo: String,
    pub cover: bool,
    /// Empty: "Offer" in the printout's language.
    pub cover_title: String,
    pub cover_photo: String,
    pub letter: bool,
    /// Empty: a standard letter.
    pub letter_text: String,
    pub about: bool,
    pub about_text: String,
    pub about_picture: String,
    pub about_picture_first: bool,
    pub closing: bool,
    /// Empty: a standard text.
    pub closing_text: String,
    pub terms: bool,
    pub terms_text: String,
    pub back_cover: bool,
}

impl Default for OfferSetup {
    /// A cover, the standard letter, the positions, the standard closing text and a back cover,
    /// in light blue.
    fn default() -> Self {
        OfferSetup {
            theme: DEFAULT_THEME.into(),
            company: String::new(),
            address: String::new(),
            phone: String::new(),
            email: String::new(),
            web: String::new(),
            vat_no: String::new(),
            logo: String::new(),
            cover: true,
            cover_title: String::new(),
            cover_photo: String::new(),
            letter: true,
            letter_text: String::new(),
            about: false,
            about_text: String::new(),
            about_picture: String::new(),
            about_picture_first: false,
            closing: true,
            closing_text: String::new(),
            terms: false,
            terms_text: String::new(),
            back_cover: true,
        }
    }
}

/// How a text field may look: its longest and whether it may run over several lines.
#[derive(Clone, Copy)]
enum Text {
    Line,
    Address,
    Long,
    Picture,
}

impl Text {
    fn max(self) -> usize {
        match self {
            Text::Line => MAX_LINE,
            Text::Address => MAX_ADDRESS,
            Text::Long => MAX_OFFER_TEXT,
            Text::Picture => MAX_PICTURE_PATH,
        }
    }

    fn lines(self) -> bool {
        matches!(self, Text::Address | Text::Long)
    }
}

/// Text `v` for field `key`, its line ends made `\n`: refused when longer than the field takes or
/// when it has control characters (line breaks only where the field has lines).
fn text(cmd: &str, key: &str, v: String, kind: Text) -> Result<String> {
    let v = if kind.lines() { v.replace("\r\n", "\n") } else { v };
    if v.len() > kind.max() {
        return Err(bad(cmd, format!("`{key}` is longer than {} bytes", kind.max())));
    }
    if v.chars().any(|c| c.is_control() && !(kind.lines() && c == '\n')) {
        let what = if kind.lines() { "control characters other than line breaks" } else { "line breaks or control characters" };
        return Err(bad(cmd, format!("`{key}` has {what}")));
    }
    Ok(v)
}

/// The picture in file `path`, read and checked as the offer will print it.
fn picture(path: &str) -> std::result::Result<Picture, String> {
    let bytes = file_access::read_capped(path, MAX_PICTURE_BYTES as u64).map_err(|e| e.to_string())?;
    let picture = Picture::new(bytes).map_err(|e| e.to_string())?;
    framecraft_pdf::check_picture(&picture).map_err(|e| e.to_string())?;
    Ok(picture)
}

fn setup(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "offer.setup";
    let mut o = s.offer.clone();
    if let Some(v) = opt_string(cmd, p, "theme")? {
        let v = text(cmd, "theme", v, Text::Line)?.trim().to_ascii_lowercase();
        if framecraft_pdf::theme(&v).is_none() {
            let names: Vec<&str> = framecraft_pdf::THEMES.iter().map(|(k, _)| *k).collect();
            return Err(bad(cmd, format!("`theme` must be one of {} or a #RRGGBB colour", names.join(", "))));
        }
        o.theme = v;
    }
    for (key, slot, kind) in [
        ("company", &mut o.company, Text::Line),
        ("address", &mut o.address, Text::Address),
        ("phone", &mut o.phone, Text::Line),
        ("email", &mut o.email, Text::Line),
        ("web", &mut o.web, Text::Line),
        ("vat_no", &mut o.vat_no, Text::Line),
        ("cover_title", &mut o.cover_title, Text::Line),
        ("letter_text", &mut o.letter_text, Text::Long),
        ("about_text", &mut o.about_text, Text::Long),
        ("closing_text", &mut o.closing_text, Text::Long),
        ("terms_text", &mut o.terms_text, Text::Long),
    ] {
        if let Some(v) = opt_string(cmd, p, key)? {
            *slot = text(cmd, key, v, kind)?;
        }
    }
    for (key, slot) in [("logo", &mut o.logo), ("cover_photo", &mut o.cover_photo), ("about_picture", &mut o.about_picture)] {
        if let Some(v) = opt_string(cmd, p, key)? {
            let v = text(cmd, key, v, Text::Picture)?.trim().to_string();
            if !v.is_empty() {
                picture(&v).map_err(|e| bad(cmd, format!("`{key}`: {e}")))?;
            }
            *slot = v;
        }
    }
    for (key, slot) in [
        ("cover", &mut o.cover),
        ("letter", &mut o.letter),
        ("about", &mut o.about),
        ("about_picture_first", &mut o.about_picture_first),
        ("closing", &mut o.closing),
        ("terms", &mut o.terms),
        ("back_cover", &mut o.back_cover),
    ] {
        if let Some(v) = opt_bool(cmd, p, key)? {
            *slot = v;
        }
    }
    s.offer = o;
    to_json(&s.offer)
}

/// The offer `s`'s setup describes, its pictures read now. The company is the CE marking's
/// manufacturer when the setup names none.
pub(crate) fn offer_of(cmd: &str, s: &Session) -> Result<Offer> {
    let o = &s.offer;
    let theme = framecraft_pdf::theme(&o.theme)
        .ok_or_else(|| bad(cmd, format!("the offer's theme `{}` is not one of the themes; change it with offer.setup", o.theme)))?;
    let pic = |key: &str, path: &str| -> Result<Option<Picture>> {
        let path = path.trim();
        if path.is_empty() {
            return Ok(None);
        }
        picture(path).map(Some).map_err(|e| bad(cmd, format!("the offer's {key} can't be printed: {e}; change it with offer.setup")))
    };
    let or = |own: &str, ce: &str| if own.trim().is_empty() { ce.to_string() } else { own.to_string() };
    let company = Company {
        name: or(&o.company, &s.ce.manufacturer),
        address: or(&o.address, &s.ce.address),
        phone: o.phone.clone(),
        email: o.email.clone(),
        web: o.web.clone(),
        vat_no: o.vat_no.clone(),
    };
    let cover = if o.cover { Some(Cover { title: o.cover_title.clone(), photo: pic("cover photo", &o.cover_photo)? }) } else { None };
    let about = if o.about {
        Some(About { text: o.about_text.clone(), picture: pic("picture about the company", &o.about_picture)?, picture_first: o.about_picture_first })
    } else {
        None
    };
    Ok(Offer {
        theme,
        company,
        logo: pic("logo", &o.logo)?,
        cover,
        letter: o.letter.then(|| o.letter_text.clone()),
        about,
        closing: o.closing.then(|| o.closing_text.clone()),
        // Terms with no text would be an empty page.
        terms: (o.terms && !o.terms_text.trim().is_empty()).then(|| o.terms_text.clone()),
        back_cover: o.back_cover,
    })
}

fn print(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "print.offer";
    let path = path_param(cmd, p)?;
    let lang = print_lang(cmd, p)?;
    let offer = offer_of(cmd, s)?;
    let doc = s.doc()?;
    let bytes = framecraft_i18n::scoped(lang, || framecraft_pdf::print_offer(&doc.job, &doc.catalog, &offer))?;
    file_access::write(&path, &bytes)?;
    Ok(json!({"path": crate::session::path_text(Some(&path)), "language": lang.code(), "bytes": bytes.len()}))
}
