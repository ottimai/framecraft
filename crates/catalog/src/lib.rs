//! FrameCraft profile catalogs.
//!
//! A [`Catalog`] is one supplier's (or one workshop's) price list: profile [`Series`], each with
//! its [`Profile`]s and hardware [`KitRule`]s, plus the [`Glass`] types, [`Colour`]s and
//! [`Accessory`] items its series share. Jobs refer to catalog items by code only; the calculation
//! looks them up here. Catalogs are authored as TOML (`data/catalogs/*.toml`) and checked by
//! [`Catalog::validate`] before use: a catalog file is hostile input like any other.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use framecraft_geom::{Joint, MeetingKind, Side, check_mm, check_range, limits};
use serde::{Deserialize, Serialize};

mod demo;
mod tables;
pub use demo::{DEMO70_TOML, demo70};
pub use tables::{
    CeCertificate, Chosen, EstimateConfig, Expense, ExpenseBasis, GlassThermal, HardwareSet, Kit, KitChoice, KitDim, KitEvery, KitGroup, KitItem,
    KitRange, KitSizes, LabourRate, MAX_KIT_CONDITIONS, MAX_KIT_SIZE, MAX_PRICE_LIST_SIZES, Panel, Phase, Pick, PriceList, ProfileThermal, Treatment,
};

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
    /// The deep bottom member of a door leaf.
    BottomRail,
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
            Role::BottomRail => "bottom_rail",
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
            Role::BottomRail => "Bottom rail",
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
    /// Frame and threshold only: how far the outer edge lies outside the window's size (mm), the
    /// wing of a Z frame lapping the wall round the opening. The window is measured where the
    /// wing starts, so the frame is cut that much longer at each end and takes `face − wing` from
    /// the window's size.
    #[serde(default)]
    pub wing: f64,
    /// Depth through the wall (mm).
    #[serde(default)]
    pub depth: f64,
    /// How far the glass enters the profile past its inner edge (mm), clearance taken off.
    /// Negative stops the glass that far short of the inner edge: a face measured to the
    /// rebate floor or bead seat, with the glass on setting blocks in front of it.
    #[serde(default)]
    pub glass_bite: f64,
    /// A profile holding glass: where each glazing bead's start line is from this profile's start
    /// line (mm), as the incumbent's nodes draw the bead on it. With the seat the bead gives the
    /// light's glass ([`Profile::seat_for`]) it places the glass ([`Profile::bite_with`]) more
    /// closely than `glass_bite`, which serves without them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bead_places: Vec<BeadPlace>,
    /// A glazing bead, or a profile holding its glass with no bead (a slide-in sash): where the
    /// glass's edge is from its start line (mm), glass by glass, in the order the incumbent's
    /// node files give them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub glass_seats: Vec<GlassSeat>,
    /// The depth of the profile's glazing rebate (mm), the seat the glass, its gaskets and the
    /// glazing bead fill through the wall. With the glass's thickness it picks the bead: the
    /// series' bead rules for this rebate. 0: not given, so any rule serves.
    #[serde(default)]
    pub rebate: f64,
    /// Sash only: how far the sash reaches past the edge of the light it closes, behind the frame
    /// or mullion (mm, per side). Negative for a sash that sits inside the light, that far from
    /// its edge (a flush door leaf).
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
    /// The profile's own price per metre in a finish, as a supplier's price list gives it, the
    /// mill price included: it prices that finish on this profile in place of the finish's rate
    /// per kg. Optional; see [`Profile::finish_price`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub finish_prices: Vec<FinishPrice>,
    /// The cross-section drawing, for printouts: polylines in mm, x along the face from the outer
    /// edge, y through the depth from the outside. A path whose last point repeats its first is
    /// closed. Optional.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub section: Vec<Vec<[f64; 2]>>,
}

fn default_bar() -> f64 {
    6500.0
}

/// Where a glazing bead's start line is on the profile holding the glass: see
/// [`Profile::bead_places`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeadPlace {
    pub bead: String,
    /// From the holder's start line (mm), positive short of it.
    pub at: f64,
}

/// A profile's price in one finish: see [`Profile::finish_prices`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FinishPrice {
    /// The code of the colour or surface treatment it prices.
    pub finish: String,
    /// The price per metre in that finish, the mill price included.
    pub price_m: f64,
}

/// The most finishes one profile lists its own price in.
pub const MAX_FINISH_PRICES: usize = 1000;

/// Where a glass sits in a glazing bead: see [`Profile::glass_seats`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlassSeat {
    /// The glass's code in the incumbent's glass archive (`24MM`, `6_12_6`).
    pub glass: String,
    /// Its thickness (mm), read from the code; 0: the code does not say.
    #[serde(default)]
    pub thickness: f64,
    /// Where the glass's edge is from the bead's start line (mm).
    pub seat: f64,
}

/// How far from its holder's start line a glass's edge may be, placed by its bead (mm): beyond it
/// the nodes draw the bead on another face of the profile.
const BEAD_GLASS_PLACE: std::ops::RangeInclusive<f64> = -5.0..=20.0;
/// How near a seat's glass must be in thickness to stand for another glass (mm): laminated panes'
/// interlayers are left out of the incumbent's codes.
const SEAT_THICKNESS_TOLERANCE_MM: f64 = 1.0;
/// The most bead places and glass seats one profile keeps.
pub const MAX_GLASS_SEATS: usize = 500;

impl Profile {
    /// The profile's own price per metre in finish `code` (a colour's or a surface treatment's),
    /// if its price list gives one.
    pub fn finish_price(&self, code: &str) -> Option<f64> {
        self.finish_prices.iter().find(|f| f.finish == code).map(|f| f.price_m)
    }

    /// The seat this bead gives glass `code`, `thickness` mm thick: the glass's own, else the
    /// one of the nearest thickness within a millimetre, a glass coded by its panes (`6_12_6`)
    /// before one coded by its thickness alone (`24MM`), as most of the incumbent's saved styles
    /// glaze with the former, then the first of equals.
    pub fn seat_for(&self, code: &str, thickness: f64) -> Option<f64> {
        let code = code.trim();
        if let Some(s) = self.glass_seats.iter().find(|s| !code.is_empty() && s.glass.eq_ignore_ascii_case(code)) {
            return Some(s.seat);
        }
        let rank = |s: &GlassSeat| (((s.thickness - thickness).abs() * 10.0).round() as i64, s.glass.to_ascii_uppercase().ends_with("MM"));
        self.glass_seats
            .iter()
            .filter(|s| s.thickness > 0.0 && (s.thickness - thickness).abs() <= SEAT_THICKNESS_TOLERANCE_MM)
            .min_by_key(|s| rank(s))
            .map(|s| s.seat)
    }

    /// How far glass `glass` enters this profile, held by `bead`: from where the bead's nodes
    /// place the bead on it and the glass in the bead when both are known and plausible, else
    /// where the profile's own nodes hold that glass (a slide-in sash, whose start line may be
    /// its sightline, so the glass may run into it as far as its outer edge), else
    /// [`Profile::glass_bite`].
    pub fn bite_with(&self, bead: Option<&Profile>, glass: &Glass) -> f64 {
        let by_bead = bead.and_then(|b| {
            let at = self.bead_places.iter().find(|p| p.bead.eq_ignore_ascii_case(&b.code))?.at;
            let place = ((at + b.seat_for(&glass.code, glass.thickness)?) * 100.0).round() / 100.0;
            BEAD_GLASS_PLACE.contains(&place).then_some(place)
        });
        let own = || self.seat_for(&glass.code, glass.thickness).filter(|v| *v >= -self.face && *v <= *BEAD_GLASS_PLACE.end());
        by_bead.or_else(own).map_or(self.glass_bite, |p| -p)
    }
}

/// How close a bead rule's rebate and a profile's must be to match (mm): the tables give them to
/// a tenth.
const REBATE_TOLERANCE_MM: f64 = 0.05;

/// The most paths, and points over all paths, in one profile's section drawing.
pub const MAX_SECTION_PATHS: usize = 2_000;
pub const MAX_SECTION_POINTS: usize = 50_000;

/// The largest width or height factor of a kit item's length (a gasket run this many times
/// along each side).
pub const MAX_KIT_FACTOR: f64 = 100.0;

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
    /// The [`Treatment`] the colour is made with (its price per kg adds to `price_kg`); empty: none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub treatment: String,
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

/// Which glazing bead holds glass of a thickness, `min..=max` mm, in a profile of a glazing
/// rebate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeadRule {
    pub min: f64,
    pub max: f64,
    pub profile: String,
    /// The holding profile's glazing rebate ([`Profile::rebate`], mm) the rule is for; 0: any.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rebate: f64,
    /// The bead family the rule belongs to (the incumbent's glazing table names one per row, such
    /// as a rounded or a square bead); empty: none named.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub family: String,
    /// The bead at a light's bottom, when the family puts another one there (a clipped bottom bead
    /// under three snap-in ones); empty: `profile` all round.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bottom: String,
    /// What the glazing takes with it for each light (the incumbent's glazing-table accessories:
    /// the glass gaskets that fill the rebate round this glass, corner pieces): accessories by the
    /// piece, and lengths whose width and height factors measure the light's glass. Plain items
    /// only: no conditions, counts by distance, choices, profiles or cut lengths.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<KitItem>,
}

impl BeadRule {
    /// The bead on `side` of a light: the bottom bead at the bottom, when there is one.
    pub fn bead_on(&self, side: Side) -> &str {
        if side == Side::Bottom && !self.bottom.is_empty() { &self.bottom } else { &self.profile }
    }
}

/// How the two leaves of a two-sash window of one leaf profile meet, with no mullion between
/// them: the secondary leaf's rebated stile, or the cover fixed on it, and where the leaves'
/// meeting edges are from each other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeetingRule {
    /// The leaf profile (a sash or a door leaf), the same on both leaves.
    pub sash: String,
    pub kind: MeetingKind,
    /// The secondary leaf's meeting stile ([`MeetingKind::Rebated`]) or the cover
    /// ([`MeetingKind::Cover`]).
    pub profile: String,
    /// The clear gap between the two leaves' meeting edges (mm), the left leaf's to the right
    /// one's: negative where one passes the other (a rebated stile closing over the other leaf).
    pub gap: f64,
    /// How much shorter than the leaf's outer height a window's cover is cut (mm). A door's is
    /// cut short by half as much, at the top only.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub trim: f64,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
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
    /// Once per door leaf.
    Door,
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
    /// An accessory's code, or a [`Kit`]'s: then every item of the kit, `qty` times.
    pub accessory: String,
    pub qty: Qty,
    /// What a window may take instead of `accessory` (the incumbent's kit groups).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alternatives: Option<KitAlternatives>,
}

/// The most alternatives one kit rule lists.
pub const MAX_KIT_ALTERNATIVES: usize = 100;

/// A kit group of a [`KitRule`]: other kits (or accessories) a window may take instead of the
/// rule's own, exactly one of them. The rule's own is taken unless the item picks another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KitAlternatives {
    /// The group's name, as the choice is offered.
    pub group: String,
    /// The alternatives' codes, in the order they are offered; the rule's own is not one of them.
    pub kits: Vec<String>,
}

/// The most optional kit groups one series offers.
pub const MAX_OPTIONAL_GROUPS: usize = 100;

/// A group of optional kits a series offers (the incumbent's optional kits, asked when a style
/// goes into a job): kits (or accessories) a window may add on, one or none of them or any. None
/// is taken unless the item picks it; a picked one counts once per window, measured on the frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptionalKits {
    /// The group's name, as the choice is offered.
    pub group: String,
    /// How many a window may take: [`Pick::UpToOne`] or [`Pick::Any`].
    pub pick: Pick,
    /// The kits' codes, in the order they are offered.
    pub kits: Vec<String>,
}

impl KitRule {
    /// Whether an item of this rule may take `code`: the rule's own, or one of its alternatives.
    pub fn allows(&self, code: &str) -> bool {
        code == self.accessory || self.alternatives.as_ref().is_some_and(|a| a.kits.iter().any(|k| k == code))
    }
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
    /// The door leaf; the sash's when empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub door: String,
    /// The bottom member of a door leaf; the leaf's own profile when empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bottom_rail: String,
    /// The frame's bottom under a door; the frame's own profile when empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub threshold: String,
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
    /// How two leaves meet in a two-sash window, by leaf profile and kind.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meetings: Vec<MeetingRule>,
    #[serde(default)]
    pub kits: Vec<KitRule>,
    /// The groups of optional kits a window of the series may add on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub optional_kits: Vec<OptionalKits>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<Panel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub treatments: Vec<Treatment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kits: Vec<Kit>,
    /// The hardware makers' sets a job item can take, each a kit per hand.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hardware: Vec<HardwareSet>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub labour: Vec<LabourRate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expenses: Vec<Expense>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub estimate_configs: Vec<EstimateConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profile_thermal: Vec<ProfileThermal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub glass_thermal: Vec<GlassThermal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ce_certificates: Vec<CeCertificate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub price_lists: Vec<PriceList>,
}

impl Default for Catalog {
    fn default() -> Self {
        Catalog {
            id: String::new(),
            name: String::new(),
            maker: String::new(),
            currency: eur(),
            series: Vec::new(),
            glass: Vec::new(),
            colours: Vec::new(),
            accessories: Vec::new(),
            panels: Vec::new(),
            treatments: Vec::new(),
            kits: Vec::new(),
            hardware: Vec::new(),
            labour: Vec::new(),
            expenses: Vec::new(),
            estimate_configs: Vec::new(),
            profile_thermal: Vec::new(),
            glass_thermal: Vec::new(),
            ce_certificates: Vec::new(),
            price_lists: Vec::new(),
        }
    }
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
            Role::Threshold if !d.threshold.is_empty() => &d.threshold,
            Role::BottomRail if !d.bottom_rail.is_empty() => &d.bottom_rail,
            _ => return Err(CatalogError::Missing { kind: "default profile", code: role.name().into() }),
        };
        if code.is_empty() {
            return Err(CatalogError::Invalid(format!("series {} has no default {} profile", self.code, role.name())));
        }
        self.profile(code)
    }

    /// The door leaf's profiles: the leaf (the door default, else the sash) and its bottom member
    /// (the bottom rail, else the leaf).
    pub fn door_profiles(&self) -> Result<(&Profile, &Profile), CatalogError> {
        let leaf = if self.defaults.door.is_empty() { self.default_profile(Role::Sash)? } else { self.profile(&self.defaults.door)? };
        let rail = if self.defaults.bottom_rail.is_empty() { leaf } else { self.profile(&self.defaults.bottom_rail)? };
        Ok((leaf, rail))
    }

    /// The frame's bottom member under a door: the threshold, else the frame.
    pub fn threshold_profile(&self) -> Result<&Profile, CatalogError> {
        if self.defaults.threshold.is_empty() { self.default_profile(Role::Frame) } else { self.profile(&self.defaults.threshold) }
    }

    /// The divider inside a sash (the sash mullion, else the series mullion).
    pub fn sash_divider(&self) -> Result<&Profile, CatalogError> {
        if self.defaults.sash_mullion.is_empty() { self.default_profile(Role::Mullion) } else { self.profile(&self.defaults.sash_mullion) }
    }

    /// How two leaves of `leaf` meet the `kind` way: the rule and its stile or cover.
    pub fn meeting(&self, leaf: &Profile, kind: MeetingKind) -> Result<(&MeetingRule, &Profile), CatalogError> {
        let rule = self.meetings.iter().find(|m| m.sash == leaf.code && m.kind == kind).ok_or_else(|| {
            let what = match kind {
                MeetingKind::Rebated => "rebated meeting stile",
                MeetingKind::Cover => "meeting cover",
            };
            CatalogError::Invalid(format!("series {} has no {what} for two leaves of {}", self.code, leaf.code))
        })?;
        Ok((rule, self.profile(&rule.profile)?))
    }

    /// The bead for glass `thickness` mm thick in a profile of glazing rebate `rebate` mm (0: not
    /// known): the first rule for that rebate, else the first for any profile, else the first
    /// that holds the glass.
    pub fn bead_for(&self, thickness: f64, rebate: f64) -> Result<&Profile, CatalogError> {
        let rule = self
            .bead_rule(thickness, rebate, "")
            .ok_or_else(|| CatalogError::Missing { kind: "bead for glass thickness", code: format!("{thickness} mm") })?;
        self.profile(&rule.profile)
    }

    /// The bead rule for glass `thickness` mm thick in a profile of glazing rebate `rebate` mm (0:
    /// not known), of bead family `family` when that family has one (empty, or a family with no
    /// rule for the glass: any family): the first for that rebate, else the first for any
    /// profile, else the first that holds the glass.
    pub fn bead_rule(&self, thickness: f64, rebate: f64, family: &str) -> Option<&BeadRule> {
        let rank = |b: &&BeadRule| {
            if rebate > 0.0 && (b.rebate - rebate).abs() < REBATE_TOLERANCE_MM {
                0
            } else if b.rebate <= 0.0 {
                1
            } else {
                2
            }
        };
        let holds = |b: &&BeadRule| thickness >= b.min && thickness <= b.max;
        let family = family.trim();
        let of_family = |b: &&BeadRule| family.is_empty() || b.family.eq_ignore_ascii_case(family);
        self.beads.iter().filter(holds).filter(of_family).min_by_key(rank).or_else(|| self.beads.iter().filter(holds).min_by_key(rank))
    }

    /// The bead families the series' rules name, each once, in the rules' order.
    pub fn bead_families(&self) -> Vec<&str> {
        let mut seen = std::collections::HashSet::new();
        self.beads.iter().filter(|b| !b.family.is_empty() && seen.insert(b.family.to_lowercase())).map(|b| b.family.as_str()).collect()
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

    pub fn panel(&self, code: &str) -> Result<&Panel, CatalogError> {
        self.panels.iter().find(|p| p.code == code).ok_or_else(|| CatalogError::Missing { kind: "panel", code: code.to_string() })
    }

    pub fn treatment(&self, code: &str) -> Result<&Treatment, CatalogError> {
        self.treatments.iter().find(|t| t.code == code).ok_or_else(|| CatalogError::Missing { kind: "surface treatment", code: code.to_string() })
    }

    pub fn kit(&self, code: &str) -> Result<&Kit, CatalogError> {
        self.kits.iter().find(|k| k.code == code).ok_or_else(|| CatalogError::Missing { kind: "kit", code: code.to_string() })
    }

    pub fn hardware_set(&self, code: &str) -> Result<&HardwareSet, CatalogError> {
        self.hardware.iter().find(|h| h.code == code).ok_or_else(|| CatalogError::Missing { kind: "hardware set", code: code.to_string() })
    }

    pub fn labour_rate(&self, code: &str) -> Result<&LabourRate, CatalogError> {
        self.labour.iter().find(|l| l.code == code).ok_or_else(|| CatalogError::Missing { kind: "labour cost", code: code.to_string() })
    }

    pub fn expense(&self, code: &str) -> Result<&Expense, CatalogError> {
        self.expenses.iter().find(|e| e.code == code).ok_or_else(|| CatalogError::Missing { kind: "expense", code: code.to_string() })
    }

    pub fn estimate_config(&self, code: &str) -> Result<&EstimateConfig, CatalogError> {
        self.estimate_configs
            .iter()
            .find(|e| e.code == code)
            .ok_or_else(|| CatalogError::Missing { kind: "estimate configuration", code: code.to_string() })
    }

    /// What a light glazed with `code` takes: a glass type, else a panel as one (no edge loss, no
    /// smallest area), with any [`GlassThermal`] row for the code in place of its own Ug and Ψg.
    pub fn infill(&self, code: &str) -> Result<Glass, CatalogError> {
        let mut g = match self.glass(code) {
            Ok(g) => g.clone(),
            Err(e) => match self.panel(code) {
                Ok(p) => Glass {
                    code: p.code.clone(),
                    description: p.description.clone(),
                    thickness: p.thickness,
                    price_m2: p.price_m2,
                    kg_m2: p.kg_m2,
                    min_area_m2: 0.0,
                    ug: p.ug,
                    psi: 0.0,
                },
                Err(_) => return Err(e),
            },
        };
        if let Some(t) = self.glass_thermal.iter().find(|t| t.code == code) {
            g.ug = t.ug;
            g.psi = t.psi;
        }
        Ok(g)
    }

    /// The surface treatment's cost per kg of a colour: its own price and its treatment's.
    pub fn colour_price_kg(&self, code: &str) -> Result<f64, CatalogError> {
        let c = self.colour(code)?;
        let t = if c.treatment.is_empty() { 0.0 } else { self.treatment(&c.treatment)?.price_kg };
        Ok(c.price_kg + t)
    }

    /// The frame transmittance listed for profile `code`, if any.
    pub fn profile_uf(&self, code: &str) -> Option<f64> {
        self.profile_thermal.iter().find(|t| t.code == code).map(|t| t.uf)
    }

    /// Whether any series has a profile `code`.
    fn has_profile(&self, code: &str) -> bool {
        self.series.iter().any(|s| s.profiles.iter().any(|p| p.code == code))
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
            if !c.treatment.is_empty() {
                self.treatment(&c.treatment)?;
            }
        }
        for a in &self.accessories {
            text("accessory code", &a.code, true)?;
            text("accessory description", &a.description, false)?;
            price(&format!("accessory {} price", a.code), a.price)?;
        }
        self.validate_tables()?;
        for s in &self.series {
            self.validate_series(s)?;
        }
        Ok(())
    }

    fn validate_tables(&self) -> Result<(), CatalogError> {
        count("panels", self.panels.len())?;
        count("surface treatments", self.treatments.len())?;
        count("kits", self.kits.len())?;
        count("hardware sets", self.hardware.len())?;
        count("labour costs", self.labour.len())?;
        count("expenses", self.expenses.len())?;
        count("estimate configurations", self.estimate_configs.len())?;
        count("profile transmittances", self.profile_thermal.len())?;
        count("glass transmittances", self.glass_thermal.len())?;
        count("CE certificates", self.ce_certificates.len())?;
        count("price lists", self.price_lists.len())?;
        // A light names glass and panels alike.
        unique("glass or panel", self.glass.iter().map(|g| g.code.as_str()).chain(self.panels.iter().map(|p| p.code.as_str())))?;
        unique("surface treatment", self.treatments.iter().map(|t| t.code.as_str()))?;
        // A kit rule names accessories and kits alike.
        unique("accessory or kit", self.accessories.iter().map(|a| a.code.as_str()).chain(self.kits.iter().map(|k| k.code.as_str())))?;
        unique("hardware set", self.hardware.iter().map(|h| h.code.as_str()))?;
        unique("labour cost", self.labour.iter().map(|l| l.code.as_str()))?;
        unique("expense", self.expenses.iter().map(|e| e.code.as_str()))?;
        unique("estimate configuration", self.estimate_configs.iter().map(|e| e.code.as_str()))?;
        unique("profile transmittance", self.profile_thermal.iter().map(|t| t.code.as_str()))?;
        unique("glass transmittance", self.glass_thermal.iter().map(|t| t.code.as_str()))?;
        unique("CE certificate", self.ce_certificates.iter().map(|c| c.code.as_str()))?;
        unique("price list", self.price_lists.iter().map(|l| l.code.as_str()))?;
        for p in &self.panels {
            text("panel code", &p.code, true)?;
            text("panel description", &p.description, false)?;
            check_mm(&format!("panel {} thickness", p.code), p.thickness)?;
            price(&format!("panel {} price", p.code), p.price_m2)?;
            price(&format!("panel {} weight", p.code), p.kg_m2)?;
            check_range(&format!("panel {} Up", p.code), p.ug, 0.0, 100.0)?;
        }
        for t in &self.treatments {
            text("surface treatment code", &t.code, true)?;
            text("surface treatment name", &t.name, false)?;
            price(&format!("surface treatment {} price", t.code), t.price_kg)?;
        }
        // A kit is the catalog's, not one series': its profiles must be some series'.
        let kit_profiles: std::collections::BTreeSet<&str> = if self.kits.iter().any(|k| k.items.iter().any(|i| i.profile)) {
            self.series.iter().flat_map(|s| s.profiles.iter().map(|p| p.code.as_str())).collect()
        } else {
            Default::default()
        };
        for k in &self.kits {
            text("kit code", &k.code, true)?;
            text("kit description", &k.description, false)?;
            count("kit items", k.items.len())?;
            let mut picks: std::collections::BTreeMap<&str, Pick> = std::collections::BTreeMap::new();
            for i in &k.items {
                if let Some(c) = &i.choice {
                    text(&format!("kit {} choice group", k.code), &c.group, true)?;
                    text(&format!("kit {} choice", k.code), &c.option, false)?;
                    if *picks.entry(&c.group).or_insert(c.pick) != c.pick {
                        return Err(CatalogError::Invalid(format!("kit {}: choice group {} mixes how many to pick", k.code, c.group)));
                    }
                }
                if i.profile {
                    if i.cut.is_none() {
                        return Err(CatalogError::Invalid(format!("kit {}: profile {} has no length to cut", k.code, i.accessory)));
                    }
                    if !kit_profiles.contains(i.accessory.as_str()) {
                        return Err(CatalogError::Invalid(format!("kit {}: no series has profile {}", k.code, i.accessory)));
                    }
                } else {
                    self.accessory(&i.accessory)?;
                }
                if let Some(cut) = &i.cut {
                    if i.width != 0.0 || i.height != 0.0 {
                        return Err(CatalogError::Invalid(format!("kit {}: {} has a length and width and height factors", k.code, i.accessory)));
                    }
                    check_kit_dim(&format!("kit {} length of {}", k.code, i.accessory), cut)?;
                }
                check_range(&format!("kit {} quantity", k.code), i.qty, 0.0, f64::from(limits::MAX_QTY))?;
                check_range(&format!("kit {} width factor", k.code), i.width, 0.0, MAX_KIT_FACTOR)?;
                check_range(&format!("kit {} height factor", k.code), i.height, 0.0, MAX_KIT_FACTOR)?;
                if i.when.len() > MAX_KIT_CONDITIONS {
                    return Err(CatalogError::Invalid(format!("kit {}: {} has more than {MAX_KIT_CONDITIONS} size conditions", k.code, i.accessory)));
                }
                let what = |s: &str| format!("kit {} {s} of {}", k.code, i.accessory);
                for r in &i.when {
                    check_kit_dim(&what("condition"), &r.of)?;
                    check_range(&what("condition minimum"), r.min, -MAX_KIT_SIZE, MAX_KIT_SIZE)?;
                    check_range(&what("condition maximum"), r.max, r.min, MAX_KIT_SIZE)?;
                }
                if let Some(e) = &i.every {
                    check_kit_dim(&what("distance"), &e.of)?;
                    check_range(&what("distance"), e.mm, 1.0, limits::MAX_LENGTH_MM)?;
                    check_range(&what("most by distance"), e.max, 0.0, f64::from(limits::MAX_QTY))?;
                }
            }
        }
        for h in &self.hardware {
            text("hardware set code", &h.code, true)?;
            text("hardware set description", &h.description, false)?;
            text("hardware set maker", &h.maker, false)?;
            if !matches!(h.applies, Applies::Casement | Applies::TiltTurn | Applies::Hung | Applies::Door) {
                return Err(CatalogError::Invalid(format!("hardware set {} must fit a kind of sash", h.code)));
            }
            self.kit(&h.left)?;
            self.kit(&h.right)?;
        }
        for l in &self.labour {
            text("labour cost code", &l.code, true)?;
            text("labour cost description", &l.description, false)?;
            price(&format!("labour cost {} rate", l.code), l.rate_h)?;
        }
        for e in &self.expenses {
            text("expense code", &e.code, true)?;
            text("expense description", &e.description, false)?;
            price(&format!("expense {} amount", e.code), e.amount)?;
        }
        for c in &self.estimate_configs {
            text("estimate configuration code", &c.code, true)?;
            text("estimate configuration description", &c.description, false)?;
            let w = |what: &str| format!("estimate configuration {} {what}", c.code);
            for (what, v, max) in [
                ("waste", c.waste_pct, 1000.0),
                ("overheads", c.general_pct, 1000.0),
                ("profit", c.profit_pct, 1000.0),
                ("commission", c.commission_pct, 90.0),
                ("expenses", c.misc_pct, 1000.0),
                ("discount", c.discount_pct, 100.0),
                ("tax", c.vat_pct, 1000.0),
            ] {
                check_range(&w(what), v, 0.0, max)?;
            }
            count("labour costs", c.labour.len())?;
            count("expenses", c.expenses.len())?;
            for code in &c.labour {
                self.labour_rate(code)?;
            }
            for code in &c.expenses {
                self.expense(code)?;
            }
        }
        for t in &self.profile_thermal {
            text("profile transmittance description", &t.description, false)?;
            if !self.has_profile(&t.code) {
                return Err(CatalogError::Missing { kind: "profile", code: t.code.clone() });
            }
            check_range(&format!("profile {} Uf", t.code), t.uf, 0.0, 100.0)?;
        }
        for t in &self.glass_thermal {
            text("glass transmittance description", &t.description, false)?;
            if self.glass(&t.code).is_err() && self.panel(&t.code).is_err() {
                return Err(CatalogError::Missing { kind: "glass or panel", code: t.code.clone() });
            }
            check_range(&format!("glass {} Ug", t.code), t.ug, 0.0, 100.0)?;
            check_range(&format!("glass {} psi", t.code), t.psi, 0.0, 100.0)?;
        }
        for c in &self.ce_certificates {
            text("CE certificate code", &c.code, true)?;
            for (what, v) in [
                ("description", &c.description),
                ("standard", &c.standard),
                ("air permeability", &c.air),
                ("watertightness", &c.water),
                ("wind resistance", &c.wind),
                ("notified body", &c.body),
                ("report", &c.report),
            ] {
                text(&format!("CE certificate {} {what}", c.code), v, false)?;
            }
            if !c.series.is_empty() {
                self.series(&c.series)?;
            }
            check_range(&format!("CE certificate {} sound reduction", c.code), c.acoustic_db, 0.0, 100.0)?;
        }
        for l in &self.price_lists {
            self.validate_price_list(l)?;
        }
        Ok(())
    }

    fn validate_price_list(&self, l: &PriceList) -> Result<(), CatalogError> {
        text("price list code", &l.code, true)?;
        for (what, v) in [("name", &l.name), ("series", &l.series), ("source", &l.source), ("customer", &l.customer)] {
            text(&format!("price list {} {what}", l.code), v, false)?;
        }
        check_range(&format!("price list {} discount", l.code), l.discount_pct, 0.0, 100.0)?;
        for (what, sizes) in [("widths", &l.widths), ("heights", &l.heights)] {
            if sizes.len() > MAX_PRICE_LIST_SIZES {
                return Err(CatalogError::Invalid(format!("price list {} has more than {MAX_PRICE_LIST_SIZES} {what}", l.code)));
            }
            for v in sizes {
                check_range(&format!("price list {} {what}", l.code), *v, 1.0, limits::MAX_LENGTH_MM)?;
            }
            if sizes.windows(2).any(|w| matches!(w, [a, b] if b <= a)) {
                return Err(CatalogError::Invalid(format!("price list {} {what} are not in ascending order", l.code)));
            }
        }
        if l.prices.len() != l.heights.len() || l.prices.iter().any(|r| r.len() != l.widths.len()) {
            return Err(CatalogError::Invalid(format!(
                "price list {}: the prices are not one row per height of one price per width ({} × {})",
                l.code,
                l.heights.len(),
                l.widths.len()
            )));
        }
        for v in l.prices.iter().flatten() {
            price(&format!("price list {} price", l.code), *v)?;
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
        count("meeting rules", s.meetings.len())?;
        count("kit rules", s.kits.len())?;
        unique(&format!("series {} profile", s.code), s.profiles.iter().map(|p| p.code.as_str()))?;
        for p in &s.profiles {
            let w = |what: &str| format!("profile {} {what}", p.code);
            text("profile code", &p.code, true)?;
            text("profile description", &p.description, false)?;
            check_range(&w("face"), p.face, 1.0, 1000.0)?;
            check_range(&w("wing"), p.wing, 0.0, 200.0)?;
            check_range(&w("depth"), p.depth, 0.0, 1000.0)?;
            check_range(&w("glass bite"), p.glass_bite, -200.0, 200.0)?;
            if p.bead_places.len() > MAX_GLASS_SEATS || p.glass_seats.len() > MAX_GLASS_SEATS {
                return Err(CatalogError::Invalid(format!("profile {} has more than {MAX_GLASS_SEATS} bead places or glass seats", p.code)));
            }
            for b in &p.bead_places {
                text("bead place's bead", &b.bead, true)?;
                check_range(&w("bead place"), b.at, -200.0, 200.0)?;
            }
            for g in &p.glass_seats {
                text("glass seat's glass", &g.glass, true)?;
                check_range(&w("glass seat's thickness"), g.thickness, 0.0, 200.0)?;
                check_range(&w("glass seat"), g.seat, -200.0, 200.0)?;
            }
            check_range(&w("glazing rebate"), p.rebate, 0.0, 1000.0)?;
            check_range(&w("overlap"), p.overlap, -200.0, 200.0)?;
            check_range(&w("engagement"), p.engagement, -200.0, 200.0)?;
            check_range(&w("bar length"), p.bar_length, 100.0, limits::MAX_LENGTH_MM)?;
            price(&w("price"), p.price_m)?;
            price(&w("weight"), p.kg_m)?;
            if p.finish_prices.len() > MAX_FINISH_PRICES {
                return Err(CatalogError::Invalid(format!("profile {} lists a price in more than {MAX_FINISH_PRICES} finishes", p.code)));
            }
            unique(&w("finish price"), p.finish_prices.iter().map(|f| f.finish.as_str()))?;
            for f in &p.finish_prices {
                text("finish price's finish", &f.finish, true)?;
                price(&w("price in a finish"), f.price_m)?;
            }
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
            if p.wing > 0.0 && p.wing >= p.face {
                return Err(CatalogError::Invalid(w("wing must be smaller than the face")));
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
        // The door profiles may have any role: archives list some leaves and thresholds as frames.
        for code in [&d.sash_mullion, &d.door, &d.bottom_rail, &d.threshold].into_iter().filter(|c| !c.is_empty()) {
            s.profile(code)?;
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
            check_range("bead rule rebate", b.rebate, 0.0, 1000.0)?;
            if b.family.len() > limits::MAX_TEXT {
                return Err(CatalogError::Invalid(format!("series {}: a bead family's name is too long", s.code)));
            }
            let named = if b.bottom.is_empty() { vec![&b.profile] } else { vec![&b.profile, &b.bottom] };
            for code in named {
                let p = s.profile(code)?;
                if p.role != Role::Bead {
                    return Err(CatalogError::Invalid(format!("series {}: bead rule names `{}`, a {}", s.code, p.code, p.role.name())));
                }
            }
            count("bead rule items", b.items.len())?;
            for i in &b.items {
                let what = |w: &str| format!("series {} bead rule {} {w} of {}", s.code, b.profile, i.accessory);
                if i.profile || i.cut.is_some() || i.choice.is_some() || i.every.is_some() || !i.when.is_empty() {
                    return Err(CatalogError::Invalid(format!(
                        "series {}: bead rule {} item {} must be an accessory by the piece or a length",
                        s.code, b.profile, i.accessory
                    )));
                }
                self.accessory(&i.accessory)?;
                check_range(&what("quantity"), i.qty, 0.0, f64::from(limits::MAX_QTY))?;
                check_range(&what("width factor"), i.width, 0.0, MAX_KIT_FACTOR)?;
                check_range(&what("height factor"), i.height, 0.0, MAX_KIT_FACTOR)?;
            }
        }
        let mut meetings = std::collections::BTreeSet::new();
        for m in &s.meetings {
            let w = |what: &str| format!("series {} meeting of {} {what}", s.code, m.sash);
            s.profile(&m.sash)?;
            s.profile(&m.profile)?;
            check_range(&w("gap"), m.gap, -200.0, 200.0)?;
            check_range(&w("trim"), m.trim, -1000.0, 1000.0)?;
            if !meetings.insert((m.sash.as_str(), m.kind)) {
                return Err(CatalogError::Invalid(w(&format!("is given twice ({})", m.kind.name()))));
            }
        }
        for k in &s.kits {
            if self.kit(&k.accessory).is_err() {
                self.accessory(&k.accessory)?;
            }
            if let Some(a) = &k.alternatives {
                let what = format!("series {}: kit {}'s group", s.code, k.accessory);
                text(&what, &a.group, true)?;
                if a.kits.is_empty() || a.kits.len() > MAX_KIT_ALTERNATIVES {
                    return Err(CatalogError::Invalid(format!("{what} {} needs 1 to {MAX_KIT_ALTERNATIVES} alternatives", a.group)));
                }
                unique(&what, a.kits.iter().map(String::as_str).chain([k.accessory.as_str()]))?;
                for code in &a.kits {
                    if self.kit(code).is_err() {
                        self.accessory(code)?;
                    }
                }
            }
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
        if s.optional_kits.len() > MAX_OPTIONAL_GROUPS {
            return Err(CatalogError::Invalid(format!("series {} offers at most {MAX_OPTIONAL_GROUPS} optional kit groups", s.code)));
        }
        unique(&format!("series {}'s optional kit groups", s.code), s.optional_kits.iter().map(|g| g.group.as_str()))?;
        for g in &s.optional_kits {
            let what = format!("series {}: optional kit group", s.code);
            text(&what, &g.group, true)?;
            if g.pick == Pick::One {
                return Err(CatalogError::Invalid(format!("{what} {} picks one or none, or any", g.group)));
            }
            if g.kits.is_empty() || g.kits.len() > MAX_KIT_ALTERNATIVES {
                return Err(CatalogError::Invalid(format!("{what} {} needs 1 to {MAX_KIT_ALTERNATIVES} kits", g.group)));
            }
            unique(&what, g.kits.iter().map(String::as_str))?;
            for code in &g.kits {
                if self.kit(code).is_err() {
                    self.accessory(code)?;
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

/// A kit size's factors stay small and its constant inside a size.
fn check_kit_dim(what: &str, d: &KitDim) -> Result<(), CatalogError> {
    for v in [d.width, d.height, d.sash, d.sash_height, d.handle] {
        check_range(what, v, -MAX_KIT_FACTOR, MAX_KIT_FACTOR)?;
    }
    check_range(what, d.mm, -MAX_KIT_SIZE, MAX_KIT_SIZE)?;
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
