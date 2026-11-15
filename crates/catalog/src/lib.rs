//! FrameCraft profile catalogs.
//!
//! A [`Catalog`] is one supplier's (or one workshop's) price list: profile [`Series`], each with
//! its [`Profile`]s and hardware [`KitRule`]s, plus the [`Glass`] types, [`Colour`]s and
//! [`Accessory`] items its series share. Jobs refer to catalog items by code only; the calculation
//! looks them up here. Catalogs are authored as TOML (`data/catalogs/*.toml`) and checked by
//! [`Catalog::validate`] before use: a catalog file is hostile input like any other.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use framecraft_geom::{Joint, check_mm, check_range, limits};
use serde::{Deserialize, Serialize};

mod demo;
pub use demo::{DEMO70_TOML, demo70};

/// Why a catalog cannot be used.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CatalogError {
    #[error("catalog TOML: {0}")]
    Toml(String),
    #[error("{0}")]
    Invalid(String),
    #[error("{kind} `{code}` is not in the catalog")]
    Missing { kind: &'static str, code: String },
}

impl From<framecraft_geom::GeomError> for CatalogError {
    fn from(e: framecraft_geom::GeomError) -> Self {
        CatalogError::Invalid(e.to_string())
    }
}

/// What a profile does in a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The fixed outer frame fixed to the wall.
    Frame,
    /// The moving frame of an opening light.
    Sash,
    /// A vertical bar dividing a frame or a sash.
    Mullion,
    /// A horizontal bar dividing a frame or a sash.
    Transom,
    /// The clip-in strip holding the glass in its rebate.
    Bead,
    /// The low sill of a door frame.
    Threshold,
    /// Anything else (couplers, extensions, covers).
    Other,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Frame => "frame",
            Role::Sash => "sash",
            Role::Mullion => "mullion",
            Role::Transom => "transom",
            Role::Bead => "bead",
            Role::Threshold => "threshold",
            Role::Other => "other",
        }
    }

    /// The role as a person reads it, in the interface language.
    pub fn label(self) -> &'static str {
        framecraft_i18n::tr(match self {
            Role::Frame => "Frame",
            Role::Sash => "Sash",
            Role::Mullion => "Mullion",
            Role::Transom => "Transom",
            Role::Bead => "Glazing bead",
            Role::Threshold => "Threshold",
            Role::Other => "Other",
        })
    }
}

/// The material of a series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Material {
    #[default]
    Aluminium,
    Pvc,
    Wood,
    Steel,
}

/// A bar profile: an extrusion sold by the metre in stock bars.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub code: String,
    #[serde(default)]
    pub description: String,
    pub role: Role,
    /// Width in the elevation (mm): outer edge to inner edge, overlap included.
    pub face: f64,
    /// Depth through the wall (mm).
    #[serde(default)]
    pub depth: f64,
    /// How far the glass enters the profile past its inner edge (mm), clearance taken off.
    #[serde(default)]
    pub glass_bite: f64,
    /// Sash only: how far the sash reaches past the edge of the light it closes, behind the frame
    /// or mullion (mm, per side).
    #[serde(default)]
    pub overlap: f64,
    /// Mullion and transom only: how far the bar reaches into the member it butts against at each
    /// end (mm; negative leaves a gap).
    #[serde(default)]
    pub engagement: f64,
    /// How the profile meets its neighbours at a corner.
    #[serde(default)]
    pub joint: Joint,
    /// The stock bar length (mm).
    #[serde(default = "default_bar")]
    pub bar_length: f64,
    /// Price per metre in the catalog's currency, on top of the series' price per kg.
    #[serde(default)]
    pub price_m: f64,
    /// Weight per metre (kg).
    #[serde(default)]
    pub kg_m: f64,
    /// The cross-section drawing, for printouts: polylines in mm, x along the face from the outer
    /// edge, y through the depth from the outside. A path whose last point repeats its first is
    /// closed. Optional.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub section: Vec<Vec<[f64; 2]>>,
}

fn default_bar() -> f64 {
    6500.0
}

/// The most paths, and points over all paths, in one profile's section drawing.
pub const MAX_SECTION_PATHS: usize = 2_000;
pub const MAX_SECTION_POINTS: usize = 50_000;

/// A glass (or panel) type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Glass {
    pub code: String,
    #[serde(default)]
    pub description: String,
    /// Total thickness (mm): picks the glazing bead.
    pub thickness: f64,
    #[serde(default)]
    pub price_m2: f64,
    #[serde(default)]
    pub kg_m2: f64,
    /// The smallest area charged for one pane (m²).
    #[serde(default)]
    pub min_area_m2: f64,
    /// Thermal transmittance of the glass centre, Ug (W/m²K).
    #[serde(default)]
    pub ug: f64,
    /// Linear thermal transmittance of the glass edge and spacer, Ψg (W/mK).
    #[serde(default)]
    pub psi: f64,
}

/// A finish for the profiles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colour {
    pub code: String,
    #[serde(default)]
    pub name: String,
    /// The colour drawn in the elevation.
    #[serde(default = "default_rgb")]
    pub rgb: [u8; 3],
    /// The surface treatment's cost per kg of profile.
    #[serde(default)]
    pub price_kg: f64,
}

fn default_rgb() -> [u8; 3] {
    [230, 230, 230]
}

/// How an accessory is counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    #[default]
    Piece,
    Metre,
}

impl Unit {
    pub fn symbol(self) -> &'static str {
        match self {
            Unit::Piece => "pc",
            Unit::Metre => "m",
        }
    }

    /// The unit as a person reads it after a quantity, in the interface language: `pc`/`pz`, `m`.
    pub fn label(self) -> &'static str {
        match self {
            Unit::Piece => framecraft_i18n::tr("pc"),
            Unit::Metre => "m",
        }
    }
}

/// Hardware, gaskets and other items that are not bars.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accessory {
    pub code: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub unit: Unit,
    /// Price per piece or per metre.
    #[serde(default)]
    pub price: f64,
}

/// Which glazing bead holds glass of a thickness: `min..=max` mm.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeadRule {
    pub min: f64,
    pub max: f64,
    pub profile: String,
}

/// The kinds of light a kit rule can apply to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Applies {
    /// Once per position (the frame).
    Frame,
    /// Once per mullion or transom.
    Divider,
    /// Once per light glazed in the frame.
    Fixed,
    /// Once per sash of any kind.
    Sash,
    /// Once per side-hung casement sash.
    Casement,
    /// Once per tilt-turn sash.
    TiltTurn,
    /// Once per bottom-hung (tilt) or top-hung sash.
    Hung,
}

/// What a quantity is measured on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    /// The outer width of the item (frame, sash or light).
    Width,
    /// The outer height.
    Height,
    /// The outer perimeter.
    Perimeter,
    /// The perimeter of the glass.
    GlassPerimeter,
}

/// How many of an item a kit rule adds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Qty {
    /// A fixed count.
    Each { n: f64 },
    /// Metres of a measure, times `factor` (two gaskets around the glass: 2).
    Metres {
        of: Measure,
        #[serde(default = "one")]
        factor: f64,
    },
    /// A count picked by a measure: the first step whose `upto` (mm) is at least the measure, else
    /// the last step's count.
    Steps { of: Measure, steps: Vec<Step> },
}

fn one() -> f64 {
    1.0
}

/// One step of [`Qty::Steps`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub upto: f64,
    pub n: f64,
}

impl Qty {
    /// The quantity for an item measuring `m` (mm).
    pub fn eval(&self, m: impl Fn(Measure) -> f64) -> f64 {
        let q = match self {
            Qty::Each { n } => *n,
            Qty::Metres { of, factor } => m(*of) / 1000.0 * factor,
            Qty::Steps { of, steps } => {
                let v = m(*of);
                steps.iter().find(|s| v <= s.upto).or(steps.last()).map_or(0.0, |s| s.n)
            }
        };
        if q.is_finite() && q > 0.0 { q } else { 0.0 }
    }
}

/// An accessory a kind of light (or every frame) takes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitRule {
    pub applies: Applies,
    pub accessory: String,
    pub qty: Qty,
}

/// The profiles, colour and glass a series uses by default. Any may be empty (a series imported
/// from a profile archive has none yet); a position cannot be calculated in a series until the
/// defaults it needs are set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Defaults {
    #[serde(default)]
    pub frame: String,
    #[serde(default)]
    pub sash: String,
    #[serde(default)]
    pub mullion: String,
    /// The transom profile; the mullion's when empty.
    #[serde(default)]
    pub transom: String,
    /// The mullion dividing a sash; the series mullion when empty.
    #[serde(default)]
    pub sash_mullion: String,
    #[serde(default)]
    pub colour: String,
    #[serde(default)]
    pub glass: String,
}

/// A profile system: profiles designed to work together, with the rules that combine them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Series {
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub material: Material,
    /// The raw (untreated) profile price per kg; profiles may add a price per metre.
    #[serde(default)]
    pub price_kg: f64,
    /// Thermal transmittance of the frame, Uf (W/m²K), used for every profile.
    #[serde(default)]
    pub uf: f64,
    pub defaults: Defaults,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub beads: Vec<BeadRule>,
    #[serde(default)]
    pub kits: Vec<KitRule>,
    /// The smallest and largest sash (outer width × height, mm) the hardware allows.
    #[serde(default)]
    pub sash_min: [f64; 2],
    #[serde(default = "big")]
    pub sash_max: [f64; 2],
}

fn big() -> [f64; 2] {
    [limits::MAX_LENGTH_MM, limits::MAX_LENGTH_MM]
}

/// A supplier's price list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub maker: String,
    #[serde(default = "eur")]
    pub currency: String,
    #[serde(default)]
    pub series: Vec<Series>,
    #[serde(default)]
    pub glass: Vec<Glass>,
    #[serde(default)]
    pub colours: Vec<Colour>,
    #[serde(default)]
    pub accessories: Vec<Accessory>,
}

fn eur() -> String {
    "EUR".into()
}

impl Series {
    pub fn profile(&self, code: &str) -> Result<&Profile, CatalogError> {
        self.profiles.iter().find(|p| p.code == code).ok_or_else(|| CatalogError::Missing { kind: "profile", code: code.to_string() })
    }

    /// The default profile for `role` (mullion for an empty transom default).
    pub fn default_profile(&self, role: Role) -> Result<&Profile, CatalogError> {
        let d = &self.defaults;
        let code = match role {
            Role::Frame => &d.frame,
            Role::Sash => &d.sash,
            Role::Transom if !d.transom.is_empty() => &d.transom,
            Role::Mullion | Role::Transom => &d.mullion,
            _ => return Err(CatalogError::Missing { kind: "default profile", code: role.name().into() }),
        };
        if code.is_empty() {
            return Err(CatalogError::Invalid(format!("series {} has no default {} profile", self.code, role.name())));
        }
        self.profile(code)
    }

    /// The divider inside a sash (the sash mullion, else the series mullion).
    pub fn sash_divider(&self) -> Result<&Profile, CatalogError> {
        if self.defaults.sash_mullion.is_empty() { self.default_profile(Role::Mullion) } else { self.profile(&self.defaults.sash_mullion) }
    }

    /// The bead for glass `thickness` mm thick.
    pub fn bead_for(&self, thickness: f64) -> Result<&Profile, CatalogError> {
        let rule = self
            .beads
            .iter()
            .find(|b| thickness >= b.min && thickness <= b.max)
            .ok_or_else(|| CatalogError::Missing { kind: "bead for glass thickness", code: format!("{thickness} mm") })?;
        self.profile(&rule.profile)
    }
}

impl Catalog {
    /// Parses and validates a catalog written as TOML.
    pub fn from_toml(text: &str) -> Result<Catalog, CatalogError> {
        if text.len() > limits::MAX_FILE_BYTES as usize {
            return Err(CatalogError::Invalid("catalog file too large".into()));
        }
        let cat: Catalog = toml::from_str(text).map_err(|e| CatalogError::Toml(e.to_string()))?;
        cat.validate()?;
        Ok(cat)
    }

    /// The catalog as TOML.
    pub fn to_toml(&self) -> Result<String, CatalogError> {
        toml::to_string(self).map_err(|e| CatalogError::Toml(e.to_string()))
    }

    pub fn series(&self, code: &str) -> Result<&Series, CatalogError> {
        self.series.iter().find(|s| s.code == code).ok_or_else(|| CatalogError::Missing { kind: "series", code: code.to_string() })
    }

    pub fn glass(&self, code: &str) -> Result<&Glass, CatalogError> {
        self.glass.iter().find(|g| g.code == code).ok_or_else(|| CatalogError::Missing { kind: "glass", code: code.to_string() })
    }

    pub fn colour(&self, code: &str) -> Result<&Colour, CatalogError> {
        self.colours.iter().find(|c| c.code == code).ok_or_else(|| CatalogError::Missing { kind: "colour", code: code.to_string() })
    }

    pub fn accessory(&self, code: &str) -> Result<&Accessory, CatalogError> {
        self.accessories.iter().find(|a| a.code == code).ok_or_else(|| CatalogError::Missing { kind: "accessory", code: code.to_string() })
    }

    /// Checks every number is finite and inside the limits, codes are unique and non-empty, and
    /// everything a series names exists.
    pub fn validate(&self) -> Result<(), CatalogError> {
        text("catalog id", &self.id, true)?;
        text("catalog name", &self.name, false)?;
        text("catalog maker", &self.maker, false)?;
        text("currency", &self.currency, false)?;
        count("series", self.series.len())?;
        count("glass types", self.glass.len())?;
        count("colours", self.colours.len())?;
        count("accessories", self.accessories.len())?;
        unique("series", self.series.iter().map(|s| s.code.as_str()))?;
        unique("glass", self.glass.iter().map(|g| g.code.as_str()))?;
        unique("colour", self.colours.iter().map(|c| c.code.as_str()))?;
        unique("accessory", self.accessories.iter().map(|a| a.code.as_str()))?;
        for g in &self.glass {
            text("glass code", &g.code, true)?;
            text("glass description", &g.description, false)?;
            check_mm(&format!("glass {} thickness", g.code), g.thickness)?;
            price(&format!("glass {} price", g.code), g.price_m2)?;
            price(&format!("glass {} weight", g.code), g.kg_m2)?;
            check_range(&format!("glass {} minimum area", g.code), g.min_area_m2, 0.0, 1.0e4)?;
            check_range(&format!("glass {} Ug", g.code), g.ug, 0.0, 100.0)?;
            check_range(&format!("glass {} psi", g.code), g.psi, 0.0, 100.0)?;
        }
        for c in &self.colours {
            text("colour code", &c.code, true)?;
            text("colour name", &c.name, false)?;
            price(&format!("colour {} price", c.code), c.price_kg)?;
        }
        for a in &self.accessories {
            text("accessory code", &a.code, true)?;
            text("accessory description", &a.description, false)?;
            price(&format!("accessory {} price", a.code), a.price)?;
        }
        for s in &self.series {
            self.validate_series(s)?;
        }
        Ok(())
    }

    fn validate_series(&self, s: &Series) -> Result<(), CatalogError> {
        text("series code", &s.code, true)?;
        text("series name", &s.name, false)?;
        price(&format!("series {} price", s.code), s.price_kg)?;
        check_range(&format!("series {} Uf", s.code), s.uf, 0.0, 100.0)?;
        count("profiles", s.profiles.len())?;
        count("bead rules", s.beads.len())?;
        count("kit rules", s.kits.len())?;
        unique(&format!("series {} profile", s.code), s.profiles.iter().map(|p| p.code.as_str()))?;
        for p in &s.profiles {
            let w = |what: &str| format!("profile {} {what}", p.code);
            text("profile code", &p.code, true)?;
            text("profile description", &p.description, false)?;
            check_range(&w("face"), p.face, 1.0, 1000.0)?;
            check_range(&w("depth"), p.depth, 0.0, 1000.0)?;
            check_range(&w("glass bite"), p.glass_bite, 0.0, 200.0)?;
            check_range(&w("overlap"), p.overlap, 0.0, 200.0)?;
            check_range(&w("engagement"), p.engagement, -200.0, 200.0)?;
            check_range(&w("bar length"), p.bar_length, 100.0, limits::MAX_LENGTH_MM)?;
            price(&w("price"), p.price_m)?;
            price(&w("weight"), p.kg_m)?;
            if p.section.len() > MAX_SECTION_PATHS || p.section.iter().map(Vec::len).sum::<usize>() > MAX_SECTION_POINTS {
                return Err(CatalogError::Invalid(w("section has too many paths or points")));
            }
            for pt in p.section.iter().flatten() {
                check_range(&w("section x"), pt[0], -1000.0, 1000.0)?;
                check_range(&w("section y"), pt[1], -1000.0, 1000.0)?;
            }
            if p.role == Role::Sash && p.overlap >= p.face {
                return Err(CatalogError::Invalid(w("overlap must be smaller than the face")));
            }
        }
        let d = &s.defaults;
        let roles = [(Role::Frame, &d.frame), (Role::Sash, &d.sash), (Role::Mullion, &d.mullion)];
        for (role, code) in roles.into_iter().filter(|(_, code)| !code.is_empty()) {
            let p = s.profile(code)?;
            let ok = p.role == role || (role == Role::Mullion && p.role == Role::Transom);
            if !ok {
                return Err(CatalogError::Invalid(format!("series {}: default {} `{code}` is a {}", s.code, role.name(), p.role.name())));
            }
        }
        if !d.transom.is_empty() {
            s.profile(&d.transom)?;
        }
        if !d.sash_mullion.is_empty() {
            s.profile(&d.sash_mullion)?;
        }
        if !d.colour.is_empty() {
            self.colour(&d.colour)?;
        }
        if !d.glass.is_empty() {
            self.glass(&d.glass)?;
        }
        for b in &s.beads {
            check_mm("bead rule min", b.min)?;
            check_mm("bead rule max", b.max)?;
            let p = s.profile(&b.profile)?;
            if p.role != Role::Bead {
                return Err(CatalogError::Invalid(format!("series {}: bead rule names `{}`, a {}", s.code, p.code, p.role.name())));
            }
        }
        for k in &s.kits {
            self.accessory(&k.accessory)?;
            match &k.qty {
                Qty::Each { n } => {
                    check_range("kit quantity", *n, 0.0, f64::from(limits::MAX_QTY))?;
                }
                Qty::Metres { factor, .. } => {
                    check_range("kit factor", *factor, 0.0, 1000.0)?;
                }
                Qty::Steps { steps, .. } => {
                    if steps.is_empty() || steps.len() > 1000 {
                        return Err(CatalogError::Invalid(format!("series {}: kit {} needs 1 to 1000 steps", s.code, k.accessory)));
                    }
                    for st in steps {
                        check_mm("kit step", st.upto)?;
                        check_range("kit step quantity", st.n, 0.0, f64::from(limits::MAX_QTY))?;
                    }
                }
            }
        }
        for v in s.sash_min.iter().chain(s.sash_max.iter()) {
            check_mm(&format!("series {} sash size limit", s.code), *v)?;
        }
        Ok(())
    }
}

fn text(what: &str, s: &str, required: bool) -> Result<(), CatalogError> {
    if required && s.trim().is_empty() {
        return Err(CatalogError::Invalid(format!("{what} is empty")));
    }
    if s.len() > limits::MAX_TEXT {
        return Err(CatalogError::Invalid(format!("{what} is longer than {} bytes", limits::MAX_TEXT)));
    }
    Ok(())
}

fn count(what: &str, n: usize) -> Result<(), CatalogError> {
    if n > limits::MAX_CATALOG_ITEMS {
        return Err(CatalogError::Invalid(format!("more than {} {what}", limits::MAX_CATALOG_ITEMS)));
    }
    Ok(())
}

fn price(what: &str, v: f64) -> Result<(), CatalogError> {
    check_range(what, v, 0.0, limits::MAX_PRICE).map(|_| ()).map_err(CatalogError::from)
}

fn unique<'a>(what: &str, codes: impl Iterator<Item = &'a str>) -> Result<(), CatalogError> {
    let mut seen = std::collections::HashSet::new();
    for c in codes {
        if !seen.insert(c) {
            return Err(CatalogError::Invalid(format!("{what} `{c}` is listed twice")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
