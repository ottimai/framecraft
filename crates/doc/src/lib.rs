//! FrameCraft's job model.
//!
//! A [`Job`] (an estimate or an order for one customer) holds [`Position`]s: one window or door
//! design each, made `qty` times in one series, colour and glass. The design is a [`Style`]: an
//! outer width × height whose inside is a tree of [`Cell`]s. A cell is either a light (glazed in the
//! frame, or closed by a sash that opens one of the [`Opening`] ways) or a [`Split`] into parts by
//! mullions (vertical bars) or transoms (horizontal bars).
//!
//! The model names catalog items by code only and knows no profile sizes: the calculation turns it
//! into members, cuts and glass with a catalog. Everything here is plain data with persistent
//! collections, so an undo step costs only what changed.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use framecraft_geom::{check_range, limits};
use serde::{Deserialize, Serialize};

mod style;
pub use style::{
    Cell, CellPath, Dir, Divider, Edge, Hand, Layout, Light, MAX_CELLS, MIN_PART_MM, Meeting, Opening, Part, PieceRef, Region, SideProfiles, Split,
    Style,
};

/// Why an edit or a loaded job was refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DocError {
    #[error("{0}")]
    Invalid(String),
    #[error("no position with id {0}")]
    NoPosition(u64),
    #[error("no cell at `{0}`")]
    NoCell(String),
}

impl From<framecraft_geom::GeomError> for DocError {
    fn from(e: framecraft_geom::GeomError) -> Self {
        DocError::Invalid(e.to_string())
    }
}

pub type Result<T, E = DocError> = std::result::Result<T, E>;

/// Whether a job is still a quote or a firm order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    #[default]
    Estimate,
    Order,
}

/// Where a job is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    #[default]
    New,
    Estimate,
    Order,
    InProduction,
    Produced,
}

impl JobStatus {
    pub const ALL: [JobStatus; 5] = [JobStatus::New, JobStatus::Estimate, JobStatus::Order, JobStatus::InProduction, JobStatus::Produced];

    pub fn name(self) -> &'static str {
        match self {
            JobStatus::New => "new",
            JobStatus::Estimate => "estimate",
            JobStatus::Order => "order",
            JobStatus::InProduction => "in_production",
            JobStatus::Produced => "produced",
        }
    }

    pub fn parse(s: &str) -> Option<JobStatus> {
        JobStatus::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// A customer or a site address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Contact {
    pub name: String,
    pub address: String,
    pub city: String,
    pub postcode: String,
    pub country: String,
    pub phone: String,
    pub email: String,
    pub reference: String,
}

impl Contact {
    fn fields(&self) -> [(&'static str, &str); 8] {
        [
            ("name", &self.name),
            ("address", &self.address),
            ("city", &self.city),
            ("postcode", &self.postcode),
            ("country", &self.country),
            ("phone", &self.phone),
            ("email", &self.email),
            ("reference", &self.reference),
        ]
    }
}

/// How profiles are charged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProfileBasis {
    /// The net cut lengths, plus the waste percentage.
    #[default]
    Pieces,
    /// Whole stock bars from the bar optimisation.
    Bars,
}

/// Hourly labour rates per production phase.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rates {
    pub cutting: f64,
    pub machining: f64,
    pub assembly: f64,
    pub installation: f64,
}

impl Default for Rates {
    fn default() -> Self {
        Rates { cutting: 30.0, machining: 30.0, assembly: 30.0, installation: 35.0 }
    }
}

/// The most miscellaneous expenses one job is charged.
pub const MAX_EXPENSES: usize = 100;

/// The highest sales commission a job takes (%).
pub const MAX_COMMISSION_PCT: f64 = 90.0;

/// The most kit choice groups one position picks for, and the most accessories one pick names.
pub const MAX_KIT_PICKS: usize = 1_000;

/// A kit choice group's alternatives a position takes instead of the ones the kit picks by default
/// (the incumbent's optional kits and fittings, asked when a style goes into a job).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitPick {
    /// The kit's code.
    pub kit: String,
    /// The group's name in the kit.
    pub group: String,
    /// The accessories taken, by code; none takes none of the group.
    #[serde(default)]
    pub items: Vec<String>,
}

/// A kit a position takes instead of the one its series' rule names, from the rule's kit group
/// (the incumbent's kit groups, asked when a style goes into a job).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitSwap {
    /// The kit the series' rule names.
    pub kit: String,
    /// The alternative taken instead.
    pub with: String,
}

/// Percentages and rates that turn material and labour into a price.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pricing {
    /// Added to net profile lengths when profiles are charged by the piece (%).
    pub waste_pct: f64,
    /// Overheads on the net cost (%).
    pub general_pct: f64,
    /// Profit on the industrial cost (%).
    pub profit_pct: f64,
    /// Sales commission (%) on the industrial cost, like profit: the total cost is the industrial
    /// cost plus both.
    pub commission_pct: f64,
    /// Packaging, travel and other expenses on the total cost (%). Taxable, like the catalog's
    /// expenses the job is charged, which come after the total cost too.
    pub misc_pct: f64,
    /// The customer's discount on the taxable amount (%).
    pub discount_pct: f64,
    /// Sales tax on the taxable amount less the discount (%).
    pub vat_pct: f64,
    pub profile_basis: ProfileBasis,
    pub rates: Rates,
}

impl Default for Pricing {
    fn default() -> Self {
        Pricing {
            waste_pct: 10.0,
            general_pct: 15.0,
            profit_pct: 30.0,
            commission_pct: 0.0,
            misc_pct: 0.0,
            discount_pct: 0.0,
            vat_pct: 22.0,
            profile_basis: ProfileBasis::Pieces,
            rates: Rates::default(),
        }
    }
}

/// The saw and stock allowances of the bar optimisation (mm).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cutting {
    /// The saw blade's kerf.
    pub kerf: f64,
    /// Cut off the head of every bar.
    pub head_trim: f64,
    /// Left at the end of every bar (the clamp).
    pub end_trim: f64,
    /// Offcuts at least this long are kept for reuse; shorter ones are waste.
    pub min_offcut: f64,
}

impl Default for Cutting {
    fn default() -> Self {
        Cutting { kerf: 4.0, head_trim: 10.0, end_trim: 10.0, min_offcut: 500.0 }
    }
}

/// Production minutes per piece of a position.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Times {
    pub cutting: f64,
    pub machining: f64,
    pub assembly: f64,
    pub installation: f64,
}

/// One design in a job, made `qty` times.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Position {
    /// Stable within the job; never reused.
    pub id: u64,
    /// The position's mark on drawings and lists ("01").
    pub code: String,
    #[serde(default)]
    pub description: String,
    pub qty: u32,
    pub series: String,
    /// The profile colour (outside, and inside unless `colour_in` is set).
    pub colour: String,
    #[serde(default)]
    pub colour_in: String,
    /// The glass of every light that does not name its own.
    pub glass: String,
    #[serde(default)]
    pub times: Times,
    #[serde(default)]
    pub notes: String,
    pub style: Style,
    /// The kit choice groups this position picks for itself; the others take their defaults.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picks: Vec<KitPick>,
    /// The kits this position takes instead of its series' ones; the others take the series'.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swaps: Vec<KitSwap>,
    /// The optional kits this position adds on, by code, from its series' optional kit groups.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub optional_kits: Vec<String>,
    /// The catalog's hardware set (code) the position's sashes take, each the set's kit for its
    /// hand; empty: none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hardware: String,
    /// The height of the sashes' handles (mm; the incumbent's HND). 0: each kit's own, the
    /// highest its items are made for at the sash's size.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub handle: f64,
}

/// A quote or an order: who it is for and what they get.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Job {
    pub code: String,
    #[serde(default)]
    pub kind: JobKind,
    #[serde(default)]
    pub status: JobStatus,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub customer: Contact,
    #[serde(default)]
    pub site: Contact,
    #[serde(default)]
    pub date: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub delivery: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub notes: String,
    /// The id of the catalog the positions' codes refer to.
    pub catalog: String,
    #[serde(default)]
    pub pricing: Pricing,
    #[serde(default)]
    pub cutting: Cutting,
    /// The catalog's miscellaneous expenses (codes) the job is charged, once each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expenses: Vec<String>,
    #[serde(default)]
    pub positions: imbl::Vector<Position>,
    /// The id the next new position gets.
    #[serde(default)]
    pub next_id: u64,
}

/// What a new position starts as.
#[derive(Debug, Clone, PartialEq)]
pub struct NewPosition {
    pub series: String,
    pub colour: String,
    pub glass: String,
    pub width: f64,
    pub height: f64,
    pub qty: u32,
}

impl Job {
    pub fn new(code: impl Into<String>, catalog: impl Into<String>) -> Job {
        Job {
            code: code.into(),
            kind: JobKind::default(),
            status: JobStatus::default(),
            description: String::new(),
            customer: Contact::default(),
            site: Contact::default(),
            date: None,
            delivery: None,
            notes: String::new(),
            catalog: catalog.into(),
            pricing: Pricing::default(),
            cutting: Cutting::default(),
            expenses: Vec::new(),
            positions: imbl::Vector::new(),
            next_id: 1,
        }
    }

    /// The index of the position with `id`.
    pub fn index_of(&self, id: u64) -> Result<usize> {
        self.positions.iter().position(|p| p.id == id).ok_or(DocError::NoPosition(id))
    }

    pub fn position(&self, id: u64) -> Result<&Position> {
        let i = self.index_of(id)?;
        self.positions.get(i).ok_or(DocError::NoPosition(id))
    }

    /// Applies `f` to the position with `id`, keeping the change only when the result is valid.
    pub fn update_position(&mut self, id: u64, f: impl FnOnce(&mut Position) -> Result<()>) -> Result<()> {
        let i = self.index_of(id)?;
        let mut p = self.positions.get(i).cloned().ok_or(DocError::NoPosition(id))?;
        f(&mut p)?;
        validate_position(&p)?;
        self.positions.set(i, p);
        Ok(())
    }

    /// Adds a single-light position at the end and returns its id.
    pub fn add_position(&mut self, new: NewPosition) -> Result<u64> {
        if self.positions.len() >= limits::MAX_POSITIONS {
            return Err(DocError::Invalid(format!("a job holds at most {} positions", limits::MAX_POSITIONS)));
        }
        let mut p = Position {
            id: 0,
            code: self.next_code(),
            description: String::new(),
            qty: new.qty,
            series: new.series,
            colour: new.colour,
            colour_in: String::new(),
            glass: new.glass,
            times: Times::default(),
            notes: String::new(),
            style: Style::new(new.width, new.height),
            picks: Vec::new(),
            swaps: Vec::new(),
            optional_kits: Vec::new(),
            hardware: String::new(),
            handle: 0.0,
        };
        validate_position(&p)?;
        // Only a position that is kept takes an id.
        let id = self.fresh_id();
        p.id = id;
        self.positions.push_back(p);
        Ok(id)
    }

    /// Copies a position (new id and code) right after it and returns the copy's id.
    pub fn duplicate_position(&mut self, id: u64) -> Result<u64> {
        if self.positions.len() >= limits::MAX_POSITIONS {
            return Err(DocError::Invalid(format!("a job holds at most {} positions", limits::MAX_POSITIONS)));
        }
        let i = self.index_of(id)?;
        let mut p = self.positions.get(i).cloned().ok_or(DocError::NoPosition(id))?;
        p.id = self.fresh_id();
        p.code = self.next_code();
        let new_id = p.id;
        self.positions.insert(i + 1, p);
        Ok(new_id)
    }

    pub fn remove_position(&mut self, id: u64) -> Result<Position> {
        let i = self.index_of(id)?;
        Ok(self.positions.remove(i))
    }

    /// Moves a position to index `to` (clamped to the list).
    pub fn move_position(&mut self, id: u64, to: usize) -> Result<()> {
        let i = self.index_of(id)?;
        let p = self.positions.remove(i);
        let to = to.min(self.positions.len());
        self.positions.insert(to, p);
        Ok(())
    }

    fn fresh_id(&mut self) -> u64 {
        let max = self.positions.iter().map(|p| p.id).max().unwrap_or(0);
        let id = self.next_id.max(max.saturating_add(1)).max(1);
        self.next_id = id.saturating_add(1);
        id
    }

    /// The first two-digit code ("01", "02", …) no position uses.
    fn next_code(&self) -> String {
        (1..=self.positions.len() + 1).map(|n| format!("{n:02}")).find(|c| !self.positions.iter().any(|p| &p.code == c)).unwrap_or_default()
    }

    /// Checks everything a job file or a command could have got wrong.
    pub fn validate(&self) -> Result<()> {
        text("job code", &self.code, true)?;
        text("job description", &self.description, false)?;
        text("job notes", &self.notes, false)?;
        text("catalog id", &self.catalog, false)?;
        if self.expenses.len() > MAX_EXPENSES {
            return Err(DocError::Invalid(format!("a job is charged at most {MAX_EXPENSES} expenses")));
        }
        for e in &self.expenses {
            text("expense", e, true)?;
        }
        for (who, c) in [("customer", &self.customer), ("site", &self.site)] {
            for (field, v) in c.fields() {
                text(&format!("{who} {field}"), v, false)?;
            }
        }
        let pr = &self.pricing;
        for (what, v) in [
            ("waste %", pr.waste_pct),
            ("general expenses %", pr.general_pct),
            ("profit %", pr.profit_pct),
            ("misc. expenses %", pr.misc_pct),
            ("VAT %", pr.vat_pct),
        ] {
            check_range(what, v, 0.0, 1000.0)?;
        }
        // Kept below 100 %: versions before 0.13.1 divided by 1 − commission and refuse a job
        // above the cap, so a job saved now still opens in them.
        check_range("commission %", pr.commission_pct, 0.0, MAX_COMMISSION_PCT)?;
        check_range("discount %", pr.discount_pct, 0.0, 100.0)?;
        for (what, v) in [
            ("cutting rate", pr.rates.cutting),
            ("machining rate", pr.rates.machining),
            ("assembly rate", pr.rates.assembly),
            ("installation rate", pr.rates.installation),
        ] {
            check_range(what, v, 0.0, limits::MAX_PRICE)?;
        }
        let c = &self.cutting;
        for (what, v) in [("kerf", c.kerf), ("head trim", c.head_trim), ("end trim", c.end_trim), ("minimum offcut", c.min_offcut)] {
            check_range(what, v, 0.0, 10_000.0)?;
        }
        if self.positions.len() > limits::MAX_POSITIONS {
            return Err(DocError::Invalid(format!("a job holds at most {} positions", limits::MAX_POSITIONS)));
        }
        let mut ids = std::collections::HashSet::new();
        for p in &self.positions {
            if !ids.insert(p.id) {
                return Err(DocError::Invalid(format!("position id {} is used twice", p.id)));
            }
            validate_position(p)?;
        }
        Ok(())
    }
}

/// Checks one position's fields and style.
fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

pub fn validate_position(p: &Position) -> Result<()> {
    text("position code", &p.code, true)?;
    text("position description", &p.description, false)?;
    text("position notes", &p.notes, false)?;
    text("series", &p.series, true)?;
    text("colour", &p.colour, false)?;
    text("inside colour", &p.colour_in, false)?;
    text("glass", &p.glass, false)?;
    if p.qty == 0 || p.qty > limits::MAX_QTY {
        return Err(DocError::Invalid(format!("quantity must be 1 to {}", limits::MAX_QTY)));
    }
    for (what, v) in
        [("cutting", p.times.cutting), ("machining", p.times.machining), ("assembly", p.times.assembly), ("installation", p.times.installation)]
    {
        check_range(&format!("{what} minutes"), v, 0.0, 100_000.0)?;
    }
    if p.picks.len() > MAX_KIT_PICKS {
        return Err(DocError::Invalid(format!("a position picks for at most {MAX_KIT_PICKS} kit choice groups")));
    }
    let mut groups = std::collections::HashSet::new();
    for k in &p.picks {
        text("picked kit", &k.kit, true)?;
        text("picked kit group", &k.group, true)?;
        if !groups.insert((k.kit.as_str(), k.group.as_str())) {
            return Err(DocError::Invalid(format!("kit {}'s group {} is picked twice", k.kit, k.group)));
        }
        if k.items.len() > MAX_KIT_PICKS {
            return Err(DocError::Invalid(format!("a pick names at most {MAX_KIT_PICKS} accessories")));
        }
        for i in &k.items {
            text("picked accessory", i, true)?;
        }
    }
    if p.swaps.len() > MAX_KIT_PICKS {
        return Err(DocError::Invalid(format!("a position swaps at most {MAX_KIT_PICKS} kits")));
    }
    let mut swapped = std::collections::HashSet::new();
    for k in &p.swaps {
        text("swapped kit", &k.kit, true)?;
        text("kit taken instead", &k.with, true)?;
        if !swapped.insert(k.kit.as_str()) {
            return Err(DocError::Invalid(format!("kit {} is swapped twice", k.kit)));
        }
    }
    text("hardware set", &p.hardware, false)?;
    check_range("handle height", p.handle, 0.0, limits::MAX_LENGTH_MM)?;
    if p.optional_kits.len() > MAX_KIT_PICKS {
        return Err(DocError::Invalid(format!("a position adds at most {MAX_KIT_PICKS} optional kits")));
    }
    let mut added = std::collections::HashSet::new();
    for k in &p.optional_kits {
        text("optional kit", k, true)?;
        if !added.insert(k.as_str()) {
            return Err(DocError::Invalid(format!("optional kit {k} is added twice")));
        }
    }
    p.style.validate()
}

fn text(what: &str, s: &str, required: bool) -> Result<()> {
    if required && s.trim().is_empty() {
        return Err(DocError::Invalid(format!("{what} is empty")));
    }
    if s.len() > limits::MAX_TEXT {
        return Err(DocError::Invalid(format!("{what} is longer than {} bytes", limits::MAX_TEXT)));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
