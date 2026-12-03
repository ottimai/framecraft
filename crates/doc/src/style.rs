//! A style: the outer size of a window or door and the tree of lights inside it.
//!
//! Coordinates are millimetres from the top-left outer corner of the frame, y down. A split divides
//! its cell into parts along one axis; part sizes run from the cell's edge (the outer frame edge, or
//! a parent divider's axis) to the axis of the next divider, so dividers sit exactly on part
//! boundaries. Parts with a size keep it; the parts without one (at least one per split) share the
//! rest equally, so resizing the style moves only those.

use std::fmt;

use framecraft_geom::{MeetingKind, Rect, Side, check_range, limits};
use serde::{Deserialize, Serialize};

use crate::{DocError, Result};

/// The smallest part a split may leave (axis to axis, or edge to axis).
pub const MIN_PART_MM: f64 = 100.0;
/// The most cells (lights and splits) one style may hold. Depth and parts per split are capped
/// separately; this caps their product, which a hostile file could otherwise make astronomic.
pub const MAX_CELLS: usize = 1024;

/// Which side the hinges are on, as drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Hand {
    #[default]
    Left,
    Right,
}

impl Hand {
    pub fn side(self) -> Side {
        match self {
            Hand::Left => Side::Left,
            Hand::Right => Side::Right,
        }
    }

    /// The other hand.
    pub fn other(self) -> Hand {
        match self {
            Hand::Left => Hand::Right,
            Hand::Right => Hand::Left,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Hand::Left => "left",
            Hand::Right => "right",
        }
    }

    pub fn parse(s: &str) -> Option<Hand> {
        match s {
            "left" => Some(Hand::Left),
            "right" => Some(Hand::Right),
            _ => None,
        }
    }
}

fn right() -> Hand {
    Hand::Right
}

/// How a light opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Opening {
    /// Glazed straight into the frame or a divider; no sash.
    #[default]
    Fixed,
    /// A sash hinged on one side.
    Casement {
        hinge: Hand,
        #[serde(default)]
        outward: bool,
    },
    /// A sash that turns on its side hinges or tilts in from the bottom.
    TiltTurn { hinge: Hand },
    /// A sash hinged at the bottom that tilts in at the top.
    Hopper,
    /// A sash hinged at the top that swings out at the bottom.
    Awning,
    /// A door leaf hinged on one side: its own profiles, a bottom rail at its foot, and the
    /// frame's threshold under it.
    Door {
        hinge: Hand,
        #[serde(default)]
        outward: bool,
    },
}

impl Opening {
    /// Whether the light has a sash (any opening but fixed glass).
    pub fn has_sash(self) -> bool {
        !matches!(self, Opening::Fixed)
    }

    /// The side the sash is hinged on, if it opens at all.
    pub fn hinge_side(self) -> Option<Side> {
        match self {
            Opening::Fixed => None,
            Opening::Casement { hinge, .. } | Opening::TiltTurn { hinge } | Opening::Door { hinge, .. } => Some(hinge.side()),
            Opening::Hopper => Some(Side::Bottom),
            Opening::Awning => Some(Side::Top),
        }
    }

    /// Whether the light is a door leaf.
    pub fn is_door(self) -> bool {
        matches!(self, Opening::Door { .. })
    }

    /// Whether it opens outwards.
    pub fn is_outward(self) -> bool {
        matches!(self, Opening::Casement { outward: true, .. } | Opening::Door { outward: true, .. })
    }

    /// The same opening hinged on `hand`'s side, when it is hinged on a side at all.
    pub fn hinged(self, hand: Hand) -> Opening {
        match self {
            Opening::Casement { outward, .. } => Opening::Casement { hinge: hand, outward },
            Opening::TiltTurn { .. } => Opening::TiltTurn { hinge: hand },
            Opening::Door { outward, .. } => Opening::Door { hinge: hand, outward },
            o @ (Opening::Fixed | Opening::Hopper | Opening::Awning) => o,
        }
    }

    /// The command-parameter spelling: `fixed`, `casement_left`, `casement_right_out`, `tilt_turn_left`,
    /// `hopper`, `awning`, `door_left`, `door_right_out`.
    pub fn name(self) -> String {
        let hand = |h: Hand| if h == Hand::Left { "left" } else { "right" };
        match self {
            Opening::Fixed => "fixed".into(),
            Opening::Casement { hinge, outward } => format!("casement_{}{}", hand(hinge), if outward { "_out" } else { "" }),
            Opening::TiltTurn { hinge } => format!("tilt_turn_{}", hand(hinge)),
            Opening::Hopper => "hopper".into(),
            Opening::Awning => "awning".into(),
            Opening::Door { hinge, outward } => format!("door_{}{}", hand(hinge), if outward { "_out" } else { "" }),
        }
    }

    pub fn parse(s: &str) -> Option<Opening> {
        Some(match s {
            "fixed" => Opening::Fixed,
            "casement_left" => Opening::Casement { hinge: Hand::Left, outward: false },
            "casement_right" => Opening::Casement { hinge: Hand::Right, outward: false },
            "casement_left_out" => Opening::Casement { hinge: Hand::Left, outward: true },
            "casement_right_out" => Opening::Casement { hinge: Hand::Right, outward: true },
            "tilt_turn_left" => Opening::TiltTurn { hinge: Hand::Left },
            "tilt_turn_right" => Opening::TiltTurn { hinge: Hand::Right },
            "hopper" => Opening::Hopper,
            "awning" => Opening::Awning,
            "door_left" => Opening::Door { hinge: Hand::Left, outward: false },
            "door_right" => Opening::Door { hinge: Hand::Right, outward: false },
            "door_left_out" => Opening::Door { hinge: Hand::Left, outward: true },
            "door_right_out" => Opening::Door { hinge: Hand::Right, outward: true },
            _ => return None,
        })
    }

    /// Every spelling [`Opening::parse`] accepts.
    pub const NAMES: [&'static str; 13] = [
        "fixed",
        "casement_left",
        "casement_right",
        "casement_left_out",
        "casement_right_out",
        "tilt_turn_left",
        "tilt_turn_right",
        "hopper",
        "awning",
        "door_left",
        "door_right",
        "door_left_out",
        "door_right_out",
    ];
}

/// A piece of a style whose profile can be chosen: a side of the frame, a side of the sash of the
/// light at a path, or a divider of the split at a path (`None`: every side, or every divider).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PieceRef {
    Frame(Option<Side>),
    Sash(CellPath, Option<Side>),
    /// A light's glazing bead on a side, or on every side.
    Bead(CellPath, Option<Side>),
    Divider(CellPath, Option<usize>),
}

/// The profile chosen for each side of a ring of members (a frame or a sash), by code; an empty
/// code takes the series' default for that piece.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct SideProfiles {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub top: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub right: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bottom: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub left: String,
}

impl SideProfiles {
    /// Whether every side takes the default.
    pub fn is_empty(&self) -> bool {
        Side::ALL.iter().all(|&s| self.get(s).is_empty())
    }

    /// The code chosen for `side` ("" for the default).
    pub fn get(&self, side: Side) -> &str {
        match side {
            Side::Top => &self.top,
            Side::Right => &self.right,
            Side::Bottom => &self.bottom,
            Side::Left => &self.left,
        }
    }

    pub fn set(&mut self, side: Side, code: String) {
        match side {
            Side::Top => self.top = code,
            Side::Right => self.right = code,
            Side::Bottom => self.bottom = code,
            Side::Left => self.left = code,
        }
    }
}

/// A light: one glazed opening, fixed or in a sash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Light {
    #[serde(default)]
    pub opening: Opening,
    /// The glass code; empty means the position's glass.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub glass: String,
    /// The profiles of its sash's sides, where they are not the series' defaults. A fixed light
    /// keeps them for when it opens again.
    #[serde(default, skip_serializing_if = "SideProfiles::is_empty")]
    pub sash: SideProfiles,
    /// The glazing bead family its beads come from (one the series' bead rules name); empty: the
    /// series' first that holds the glass.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bead_family: String,
    /// The glazing beads of its sides, where they are not the ones its family gives.
    #[serde(default, skip_serializing_if = "SideProfiles::is_empty")]
    pub beads: SideProfiles,
}

/// The axis along which a split lays its parts out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    /// Parts side by side, left to right, with vertical dividers (mullions) between them.
    Vertical,
    /// Parts stacked top to bottom, with horizontal dividers (transoms) between them.
    Horizontal,
}

impl Dir {
    pub fn name(self) -> &'static str {
        match self {
            Dir::Vertical => "vertical",
            Dir::Horizontal => "horizontal",
        }
    }

    pub fn parse(s: &str) -> Option<Dir> {
        match s {
            "vertical" | "mullion" => Some(Dir::Vertical),
            "horizontal" | "transom" => Some(Dir::Horizontal),
            _ => None,
        }
    }
}

/// One part of a split.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    /// Edge or axis to axis, mm; `None` shares what the sized parts leave.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    pub cell: Cell,
}

/// How the two leaves of a two-sash window meet: a vertical split of two lights, each a sash
/// hinged on its outer side, with no mullion between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Meeting {
    pub kind: MeetingKind,
    /// The leaf that opens first and carries the handle. The other one, the secondary leaf,
    /// carries the rebated meeting stile or the cover.
    #[serde(default = "right")]
    pub main: Hand,
}

/// A cell divided into parts by dividers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub dir: Dir,
    pub parts: Vec<Part>,
    /// Two leaves meeting with no mullion between them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meeting: Option<Meeting>,
    /// The profile of each divider (0 lies between parts 0 and 1), where it is not the series'
    /// default; missing and empty entries take the default.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<String>,
}

/// A light, or a split into more cells.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cell {
    Light(Light),
    Split(Split),
}

impl Default for Cell {
    fn default() -> Self {
        Cell::Light(Light::default())
    }
}

/// The address of a cell: the part index at each split from the root. Written `0.1` (the second
/// part of the first part); the root is the empty path, written `` or `root`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct CellPath(pub Vec<usize>);

impl CellPath {
    pub fn root() -> CellPath {
        CellPath(Vec::new())
    }

    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }

    pub fn child(&self, i: usize) -> CellPath {
        let mut v = self.0.clone();
        v.push(i);
        CellPath(v)
    }

    /// The parent split's path and this cell's index in it.
    pub fn parent(&self) -> Option<(CellPath, usize)> {
        let (last, rest) = self.0.split_last()?;
        Some((CellPath(rest.to_vec()), *last))
    }

    pub fn parse(s: &str) -> Result<CellPath> {
        let s = s.trim();
        if s.is_empty() || s == "root" {
            return Ok(CellPath::root());
        }
        let mut v = Vec::new();
        for part in s.split('.') {
            if v.len() > limits::MAX_SPLIT_DEPTH {
                return Err(DocError::NoCell(s.chars().take(64).collect()));
            }
            v.push(part.parse::<usize>().map_err(|_| DocError::NoCell(s.chars().take(64).collect()))?);
        }
        Ok(CellPath(v))
    }
}

impl fmt::Display for CellPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, n) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(".")?;
            }
            write!(f, "{n}")?;
        }
        Ok(())
    }
}

impl Serialize for CellPath {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for CellPath {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        CellPath::parse(&s).map_err(serde::de::Error::custom)
    }
}

/// What bounds one side of a light or one end of a divider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "index", rename_all = "snake_case")]
pub enum Edge {
    /// The outer frame.
    Frame,
    /// The divider at this index in [`Layout::dividers`].
    Divider(usize),
}

/// A light where it sits in the style.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Region {
    pub path: CellPath,
    /// From the outer frame edge or divider axis on each side.
    pub rect: Rect,
    /// What bounds each side: top, right, bottom, left.
    pub edges: [Edge; 4],
    pub light: Light,
}

impl Region {
    pub fn edge(&self, side: Side) -> Edge {
        self.edges[side_index(side)]
    }
}

/// A mullion (in a vertical split) or a transom (in a horizontal one).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Divider {
    /// The split it belongs to, and its index there (0 lies between parts 0 and 1).
    pub split: CellPath,
    pub index: usize,
    pub dir: Dir,
    /// The axis: x for a mullion, y for a transom.
    pub at: f64,
    /// Where it starts and ends along its length (y for a mullion, x for a transom), at the edges
    /// it meets.
    pub from: f64,
    pub to: f64,
    /// What it meets at its start (top or left) and end (bottom or right).
    pub ends: (Edge, Edge),
    /// Where two leaves meet with no mullion: the place where it would stand.
    pub meeting: Option<Meeting>,
    /// Its profile, where the split chooses one ("" takes the series' default).
    pub profile: String,
}

impl Divider {
    /// Whether it lies vertically (a mullion).
    pub fn is_vertical(&self) -> bool {
        self.dir == Dir::Vertical
    }

    /// Edge to edge, mm.
    pub fn span(&self) -> f64 {
        self.to - self.from
    }
}

/// Where every light and divider of a style sits.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Layout {
    pub regions: Vec<Region>,
    /// Parents before children, in split order.
    pub dividers: Vec<Divider>,
}

fn side_index(side: Side) -> usize {
    match side {
        Side::Top => 0,
        Side::Right => 1,
        Side::Bottom => 2,
        Side::Left => 3,
    }
}

/// A window or door design: its outer size and what is inside the frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Style {
    /// Outer frame width, mm.
    pub width: f64,
    /// Outer frame height, mm.
    pub height: f64,
    pub root: Cell,
    /// Whether the frame's bottom is a threshold: `None` decides by the lights (a door standing
    /// on the frame's bottom puts a threshold there), `Some` is the designer's choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<bool>,
    /// The profiles of the frame's sides, where they are not the series' defaults.
    #[serde(default, skip_serializing_if = "SideProfiles::is_empty")]
    pub frame: SideProfiles,
}

impl Style {
    /// One fixed light.
    pub fn new(width: f64, height: f64) -> Style {
        Style { width, height, root: Cell::default(), threshold: None, frame: SideProfiles::default() }
    }

    pub fn cell(&self, path: &CellPath) -> Result<&Cell> {
        let mut c = &self.root;
        for &i in &path.0 {
            c = match c {
                Cell::Split(s) => s.parts.get(i).map(|p| &p.cell),
                Cell::Light(_) => None,
            }
            .ok_or_else(|| DocError::NoCell(path.to_string()))?;
        }
        Ok(c)
    }

    fn cell_mut(&mut self, path: &CellPath) -> Result<&mut Cell> {
        let mut c = &mut self.root;
        for &i in &path.0 {
            c = match c {
                Cell::Split(s) => s.parts.get_mut(i).map(|p| &mut p.cell),
                Cell::Light(_) => None,
            }
            .ok_or_else(|| DocError::NoCell(path.to_string()))?;
        }
        Ok(c)
    }

    /// The light at `path`.
    pub fn light(&self, path: &CellPath) -> Result<&Light> {
        match self.cell(path)? {
            Cell::Light(l) => Ok(l),
            Cell::Split(_) => Err(DocError::Invalid(format!("cell `{path}` is split, not a light"))),
        }
    }

    /// Applies `f` to a copy and keeps it only when the result is valid, so a refused edit leaves
    /// the style as it was.
    fn edit(&mut self, f: impl FnOnce(&mut Style) -> Result<()>) -> Result<()> {
        let mut s = self.clone();
        f(&mut s)?;
        s.validate()?;
        *self = s;
        Ok(())
    }

    /// Splits the light at `path` into `parts` equal parts, each a copy of the light.
    pub fn split(&mut self, path: &CellPath, dir: Dir, parts: usize) -> Result<()> {
        if !(2..=limits::MAX_SPLIT_PARTS).contains(&parts) {
            return Err(DocError::Invalid(format!("a split has 2 to {} parts", limits::MAX_SPLIT_PARTS)));
        }
        self.edit(|s| {
            let cell = s.cell_mut(path)?;
            let Cell::Light(light) = cell else {
                return Err(DocError::Invalid(format!("cell `{path}` is already split")));
            };
            let light = light.clone();
            let parts = (0..parts).map(|_| Part { size: None, cell: Cell::Light(light.clone()) }).collect();
            *cell = Cell::Split(Split { dir, parts, meeting: None, profiles: Vec::new() });
            Ok(())
        })
    }

    /// Replaces the split at `path` with one light: its first light.
    pub fn merge(&mut self, path: &CellPath) -> Result<()> {
        self.edit(|s| {
            let cell = s.cell_mut(path)?;
            if matches!(cell, Cell::Light(_)) {
                return Err(DocError::Invalid(format!("cell `{path}` is not split")));
            }
            let mut first = &*cell;
            while let Cell::Split(sp) = first {
                first = &sp.parts.first().ok_or_else(|| DocError::Invalid("a split has no parts".into()))?.cell;
            }
            *cell = first.clone();
            Ok(())
        })
    }

    /// Sets the size of the part at `path` (`None` makes it share the rest).
    pub fn set_part_size(&mut self, path: &CellPath, size: Option<f64>) -> Result<()> {
        let (parent, i) = path.parent().ok_or_else(|| DocError::Invalid("the whole style is not a part; resize it instead".into()))?;
        self.edit(|s| {
            let Cell::Split(sp) = s.cell_mut(&parent)? else {
                return Err(DocError::NoCell(path.to_string()));
            };
            sp.parts.get_mut(i).ok_or_else(|| DocError::NoCell(path.to_string()))?.size = size;
            Ok(())
        })
    }

    pub fn set_light(&mut self, path: &CellPath, light: Light) -> Result<()> {
        self.edit(|s| match s.cell_mut(path)? {
            Cell::Light(l) => {
                *l = light;
                Ok(())
            }
            Cell::Split(_) => Err(DocError::Invalid(format!("cell `{path}` is split, not a light"))),
        })
    }

    /// Makes the split at `path` two leaves meeting with no mullion (`None`: a mullion again).
    /// Each leaf hinged on a side is hinged on its outer side, the first leaf on the left and the
    /// second on the right.
    pub fn set_meeting(&mut self, path: &CellPath, meeting: Option<Meeting>) -> Result<()> {
        self.edit(|s| {
            let Cell::Split(sp) = s.cell_mut(path)? else {
                return Err(DocError::Invalid(format!("cell `{path}` is a light, not a split")));
            };
            sp.meeting = meeting;
            if meeting.is_some() {
                for (part, hand) in sp.parts.iter_mut().zip([Hand::Left, Hand::Right]) {
                    if let Cell::Light(l) = &mut part.cell {
                        l.opening = l.opening.hinged(hand);
                    }
                }
            }
            Ok(())
        })
    }

    pub fn set_opening(&mut self, path: &CellPath, opening: Opening) -> Result<()> {
        let light = Light { opening, ..self.light(path)?.clone() };
        self.set_light(path, light)
    }

    /// Chooses the profile of `piece` (an empty code takes the series' default again). A sash's
    /// piece needs a light, a divider's a split.
    pub fn define_profile(&mut self, piece: &PieceRef, code: &str) -> Result<()> {
        let code = code.trim();
        if code.len() > limits::MAX_TEXT {
            return Err(DocError::Invalid("profile code is too long".into()));
        }
        let sides = |side: Option<Side>| side.map_or(Side::ALL.to_vec(), |s| vec![s]);
        self.edit(|s| {
            match piece {
                PieceRef::Frame(side) => sides(*side).into_iter().for_each(|d| s.frame.set(d, code.to_string())),
                PieceRef::Sash(path, side) => match s.cell_mut(path)? {
                    Cell::Light(l) => sides(*side).into_iter().for_each(|d| l.sash.set(d, code.to_string())),
                    Cell::Split(_) => return Err(DocError::Invalid(format!("cell `{path}` is split: its lights have the sashes"))),
                },
                PieceRef::Bead(path, side) => match s.cell_mut(path)? {
                    Cell::Light(l) => sides(*side).into_iter().for_each(|d| l.beads.set(d, code.to_string())),
                    Cell::Split(_) => return Err(DocError::Invalid(format!("cell `{path}` is split: its lights have the beads"))),
                },
                PieceRef::Divider(path, index) => {
                    let Cell::Split(sp) = s.cell_mut(path)? else {
                        return Err(DocError::Invalid(format!("cell `{path}` is a light: it has no dividers")));
                    };
                    let n = sp.parts.len().saturating_sub(1);
                    let which: Vec<usize> = match index {
                        Some(i) if *i < n => vec![*i],
                        Some(i) => return Err(DocError::Invalid(format!("split `{path}` has {n} dividers, numbered from 0; there is no {i}"))),
                        None => (0..n).collect(),
                    };
                    sp.profiles.resize(n, String::new());
                    for i in which {
                        if let Some(p) = sp.profiles.get_mut(i) {
                            *p = code.to_string();
                        }
                    }
                    while sp.profiles.last().is_some_and(String::is_empty) {
                        sp.profiles.pop();
                    }
                }
            }
            Ok(())
        })
    }

    pub fn resize(&mut self, width: f64, height: f64) -> Result<()> {
        self.edit(|s| {
            s.width = width;
            s.height = height;
            Ok(())
        })
    }

    /// Checks the size, the tree's limits and that every part fits.
    pub fn validate(&self) -> Result<()> {
        check_range("style width", self.width, limits::MIN_STYLE_MM, limits::MAX_LENGTH_MM)?;
        check_range("style height", self.height, limits::MIN_STYLE_MM, limits::MAX_LENGTH_MM)?;
        check_codes(&self.frame)?;
        let mut cells = 0;
        check_cell(&self.root, 0, &mut cells)?;
        self.layout().map(|_| ())
    }

    /// Where every light and divider sits.
    pub fn layout(&self) -> Result<Layout> {
        let mut out = Layout::default();
        let rect = Rect::new(0.0, 0.0, self.width, self.height);
        lay_out(&self.root, CellPath::root(), rect, [Edge::Frame; 4], 0, &mut out)?;
        Ok(out)
    }

    /// The threshold choice by name: `auto` (under a door), `always` or `never`.
    pub fn threshold_name(&self) -> &'static str {
        match self.threshold {
            None => "auto",
            Some(true) => "always",
            Some(false) => "never",
        }
    }

    /// Whether the frame's bottom is a threshold, for this style laid out as `layout`: the
    /// designer's choice, else whether a door stands on the frame's bottom.
    pub fn has_threshold(&self, layout: &Layout) -> bool {
        self.threshold.unwrap_or_else(|| layout.regions.iter().any(|r| r.light.opening.is_door() && r.edge(Side::Bottom) == Edge::Frame))
    }
}

fn check_cell(cell: &Cell, depth: usize, cells: &mut usize) -> Result<()> {
    *cells += 1;
    if *cells > MAX_CELLS {
        return Err(DocError::Invalid(format!("a style holds at most {MAX_CELLS} cells")));
    }
    match cell {
        Cell::Light(l) => {
            if l.glass.len() > limits::MAX_TEXT {
                return Err(DocError::Invalid("glass code is too long".into()));
            }
            if l.bead_family.len() > limits::MAX_TEXT {
                return Err(DocError::Invalid("bead family is too long".into()));
            }
            check_codes(&l.sash)?;
            check_codes(&l.beads)
        }
        Cell::Split(sp) => {
            if depth >= limits::MAX_SPLIT_DEPTH {
                return Err(DocError::Invalid(format!("splits nest at most {} deep", limits::MAX_SPLIT_DEPTH)));
            }
            if !(2..=limits::MAX_SPLIT_PARTS).contains(&sp.parts.len()) {
                return Err(DocError::Invalid(format!("a split has 2 to {} parts", limits::MAX_SPLIT_PARTS)));
            }
            if sp.profiles.len() >= sp.parts.len() {
                return Err(DocError::Invalid(format!(
                    "a split of {} parts has {} dividers, not {}",
                    sp.parts.len(),
                    sp.parts.len().saturating_sub(1),
                    sp.profiles.len()
                )));
            }
            if sp.profiles.iter().any(|c| c.len() > limits::MAX_TEXT) {
                return Err(DocError::Invalid("profile code is too long".into()));
            }
            if sp.parts.iter().all(|p| p.size.is_some()) {
                return Err(DocError::Invalid("at least one part of a split must take the remaining size".into()));
            }
            for p in &sp.parts {
                if let Some(v) = p.size {
                    check_range("part size", v, MIN_PART_MM, limits::MAX_LENGTH_MM)?;
                }
                check_cell(&p.cell, depth + 1, cells)?;
            }
            if sp.meeting.is_some() {
                check_meeting(sp)?;
            }
            Ok(())
        }
    }
}

/// Profile codes are text of bounded length.
fn check_codes(sides: &SideProfiles) -> Result<()> {
    if Side::ALL.iter().any(|&d| sides.get(d).len() > limits::MAX_TEXT) {
        return Err(DocError::Invalid("profile code is too long".into()));
    }
    Ok(())
}

/// Two leaves meeting with no mullion: a vertical split of two lights, the left one hinged on
/// the left and the right one on the right, both windows or both doors, opening the same way.
fn check_meeting(sp: &Split) -> Result<()> {
    let refuse = |why: &str| Err(DocError::Invalid(format!("two leaves meeting with no mullion need {why}")));
    if sp.dir != Dir::Vertical {
        return refuse("a vertical split (side by side)");
    }
    let [Part { cell: Cell::Light(left), .. }, Part { cell: Cell::Light(right), .. }] = sp.parts.as_slice() else {
        return refuse("a split into two lights");
    };
    let side_hung = |o: Opening| matches!(o, Opening::Casement { .. } | Opening::TiltTurn { .. } | Opening::Door { .. });
    if !side_hung(left.opening) || !side_hung(right.opening) {
        return refuse("both lights opening on side hinges (casement, tilt-turn or door)");
    }
    if left.opening.hinge_side() != Some(Side::Left) || right.opening.hinge_side() != Some(Side::Right) {
        return refuse("the left leaf hinged on the left and the right leaf on the right");
    }
    if left.opening.is_door() != right.opening.is_door() {
        return refuse("two window sashes or two door leaves");
    }
    if left.opening.is_outward() != right.opening.is_outward() {
        return refuse("both leaves opening the same way");
    }
    Ok(())
}

/// Lays out `cell` in `rect`, bounded by `edges` (top, right, bottom, left). Recursion is bounded by
/// the tree's depth, which [`check_cell`] caps; layout of an unchecked tree is bounded the same way.
fn lay_out(cell: &Cell, path: CellPath, rect: Rect, edges: [Edge; 4], depth: usize, out: &mut Layout) -> Result<()> {
    match cell {
        Cell::Light(light) => {
            out.regions.push(Region { path, rect, edges, light: light.clone() });
            Ok(())
        }
        Cell::Split(sp) => {
            if depth >= limits::MAX_SPLIT_DEPTH {
                return Err(DocError::Invalid(format!("splits nest at most {} deep", limits::MAX_SPLIT_DEPTH)));
            }
            let vertical = sp.dir == Dir::Vertical;
            let (start, len) = if vertical { (rect.x0, rect.width()) } else { (rect.y0, rect.height()) };
            let fixed: f64 = sp.parts.iter().filter_map(|p| p.size).sum();
            let flex = sp.parts.iter().filter(|p| p.size.is_none()).count();
            if flex == 0 {
                return Err(DocError::Invalid("at least one part of a split must take the remaining size".into()));
            }
            let share = (len - fixed) / flex as f64;
            if !share.is_finite() || share < MIN_PART_MM - 1e-9 {
                return Err(DocError::Invalid(format!(
                    "cell `{path}` is {len:.1} mm; its sized parts take {fixed:.1} mm and leave less than {MIN_PART_MM} mm for each other part"
                )));
            }
            // The split's dividers first, so a part's edges can name them.
            let first = out.dividers.len();
            let mut at = start;
            let mut bounds = Vec::with_capacity(sp.parts.len() + 1);
            bounds.push(start);
            for (i, p) in sp.parts.iter().enumerate() {
                at += p.size.unwrap_or(share);
                if i + 1 < sp.parts.len() {
                    let (from, to, ends) = if vertical {
                        (rect.y0, rect.y1, (edges[side_index(Side::Top)], edges[side_index(Side::Bottom)]))
                    } else {
                        (rect.x0, rect.x1, (edges[side_index(Side::Left)], edges[side_index(Side::Right)]))
                    };
                    let profile = sp.profiles.get(i).cloned().unwrap_or_default();
                    out.dividers.push(Divider { split: path.clone(), index: i, dir: sp.dir, at, from, to, ends, meeting: sp.meeting, profile });
                }
                bounds.push(at);
            }
            for (i, p) in sp.parts.iter().enumerate() {
                let (a, b) = (bounds.get(i).copied().unwrap_or(start), bounds.get(i + 1).copied().unwrap_or(start + len));
                let before = if i == 0 { None } else { Some(Edge::Divider(first + i - 1)) };
                let after = if i + 1 == sp.parts.len() { None } else { Some(Edge::Divider(first + i)) };
                let mut e = edges;
                let r = if vertical {
                    if let Some(d) = before {
                        e[side_index(Side::Left)] = d;
                    }
                    if let Some(d) = after {
                        e[side_index(Side::Right)] = d;
                    }
                    Rect::new(a, rect.y0, b, rect.y1)
                } else {
                    if let Some(d) = before {
                        e[side_index(Side::Top)] = d;
                    }
                    if let Some(d) = after {
                        e[side_index(Side::Bottom)] = d;
                    }
                    Rect::new(rect.x0, a, rect.x1, b)
                };
                lay_out(&p.cell, path.child(i), r, e, depth + 1, out)?;
            }
            Ok(())
        }
    }
}
