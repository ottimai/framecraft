//! From one position's style to the members, cuts, glass, accessories and Uw of that position.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use framecraft_catalog::{
    Applies, Catalog, Chosen, Glass, HardwareSet, Kit, KitAlternatives, KitDim, KitItem, KitRule, KitSizes, Measure, MeetingRule, Pick, Profile,
    Role, Series, Unit,
};
use framecraft_doc::{CellPath, Edge, Hand, Layout, Light, Opening, Position, Region, SideProfiles};
use framecraft_geom::{Joint, MeetingKind, Point, Rect, Side, Sides, cut_length, inset, joint_angle, member_outline};
use serde::Serialize;

use crate::{CalcError, tenths};

/// One bar of the window as drawn and cut: a frame side, a mullion or transom, a sash side or a
/// glazing bead.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Member {
    pub role: Role,
    pub profile: String,
    /// The side of the frame, sash or bead ring it lies on; none for a mullion, a transom or a
    /// meeting cover.
    pub side: Option<Side>,
    /// The light a sash or bead member belongs to, or the leaf a meeting cover is fixed on.
    pub light: Option<CellPath>,
    /// A mullion's or transom's index in the style's layout, or, for a meeting cover, the
    /// divider's where its two leaves meet.
    pub divider: Option<usize>,
    /// Its corners in the elevation (mm, y down). Ring members go outer start, outer end, inner
    /// end, inner start, clockwise round the ring; dividers and covers go round their rectangle.
    pub outline: [Point; 4],
    /// The length to cut (mm): point to point for a mitre, engagement included for a divider.
    pub length: f64,
    /// The saw angle at each end (degrees from the bar's axis; 90 is a square cut).
    pub angles: [f64; 2],
}

/// One light as built.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LightCalc {
    pub path: CellPath,
    pub opening: Opening,
    /// The opening between the frame and divider members around the light (mm).
    pub rect: Rect,
    /// The sash's outer edge, when the light opens.
    pub sash: Option<Rect>,
    /// The glass that can be seen: the opening, or the inside of the sash.
    pub visible: Rect,
    pub glass: String,
    /// The pane as ordered: the visible glass and the bite of the members holding it.
    pub pane: Rect,
    /// The glazing bead's profile code; empty when the series has none for this glass.
    pub bead: String,
}

/// Identical pieces on the cutting list, for the position's whole quantity.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CutLine {
    pub role: Role,
    pub profile: String,
    /// mm, to 0.1.
    pub length: f64,
    /// Degrees, to 0.1.
    pub angles: [f64; 2],
    pub qty: u64,
}

/// Identical panes, for the position's whole quantity.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GlassLine {
    pub code: String,
    pub description: String,
    /// mm, to 0.1.
    pub width: f64,
    pub height: f64,
    pub qty: u64,
    /// One pane's area.
    pub area_m2: f64,
    /// The area charged for all the panes: each at least the glass's minimum area.
    pub charged_m2: f64,
    pub kg: f64,
    pub price: f64,
}

/// An accessory, for the position's whole quantity.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AccessoryLine {
    pub code: String,
    pub description: String,
    pub unit: Unit,
    /// Pieces or metres.
    pub qty: f64,
    pub price: f64,
}

/// How much of a profile the cutting list takes, net, for the position's whole quantity.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProfileUse {
    pub profile: String,
    pub description: String,
    pub role: Role,
    pub metres: f64,
    pub kg: f64,
}

/// The thermal transmittance of one window (EN ISO 10077-1, simplified): areas in m², lengths in
/// m, U in W/m²K.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Default)]
pub struct Thermal {
    /// The whole window.
    pub area: f64,
    /// Visible glass.
    pub ag: f64,
    /// Profiles: the rest of the area.
    pub af: f64,
    /// The visible glass's perimeter.
    pub lg: f64,
    /// The glass's Ug, weighted by area (one glass type: that glass's Ug).
    pub ug: f64,
    /// The glass edge's Ψ, weighted by length.
    pub psi: f64,
    pub uf: f64,
    pub uw: f64,
}

/// `Uw = (Ag·Ug + Af·Uf + Lg·Ψg) / (Ag + Af)`; 0 for no area.
pub fn uw(ag: f64, ug: f64, af: f64, uf: f64, lg: f64, psi: f64) -> f64 {
    let area = ag + af;
    let u = (ag * ug + af * uf + lg * psi) / area;
    if area > 0.0 && u.is_finite() { u } else { 0.0 }
}

/// One of a kit choice group's alternatives, as the window takes it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChoiceItem {
    pub accessory: String,
    pub description: String,
    /// The kit picks it by default.
    pub default: bool,
    /// The window takes it.
    pub taken: bool,
}

/// A choice group of a kit the window uses.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChoiceGroup {
    pub group: String,
    pub pick: Pick,
    /// The position picks in this group itself; otherwise the kit's defaults are taken.
    pub picked: bool,
    pub items: Vec<ChoiceItem>,
}

/// The choice groups of a kit the window uses (the incumbent's optional kits and fittings).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KitChoices {
    pub kit: String,
    pub description: String,
    pub groups: Vec<ChoiceGroup>,
}

/// A kit group of a rule the window uses: the series' kit and the kits it may take instead,
/// exactly one (the incumbent's kit groups).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KitGroupChoice {
    /// The kit the series' rule names.
    pub kit: String,
    pub group: String,
    /// The position picks the kit itself; otherwise the series' is taken.
    pub picked: bool,
    /// The series' kit (`default`) and then its alternatives, by code; `taken` marks the one the
    /// window takes.
    pub items: Vec<ChoiceItem>,
}

/// The kit (or accessory) a rule's item takes, and whether the position picked it: the one the
/// position swaps in from the rule's group, else the rule's own. A swap the rule no longer allows
/// (the catalog changed) is warned about and left out.
fn swapped<'a>(position: &Position, rule: &'a KitRule, warnings: &mut Vec<String>) -> (&'a str, bool) {
    let Some(swap) = position.swaps.iter().find(|s| s.kit == rule.accessory) else { return (&rule.accessory, false) };
    let alternatives = rule.alternatives.as_ref().map_or(&[][..], |a| a.kits.as_slice());
    match alternatives.iter().find(|k| **k == swap.with) {
        Some(k) => (k, true),
        None => {
            let w = format!("kit {} cannot be swapped for {}: the series' kit is taken", rule.accessory, swap.with);
            if !warnings.contains(&w) {
                warnings.push(w);
            }
            (&rule.accessory, false)
        }
    }
}

/// A rule's kit group, with the kit `taken` of it.
fn kit_group(rule: &KitRule, group: &KitAlternatives, taken: &str, picked: bool, catalog: &Catalog) -> KitGroupChoice {
    let items = std::iter::once(rule.accessory.as_str())
        .chain(group.kits.iter().map(String::as_str))
        .map(|code| ChoiceItem {
            accessory: code.to_string(),
            description: describe(catalog, code),
            default: code == rule.accessory,
            taken: code == taken,
        })
        .collect();
    KitGroupChoice { kit: rule.accessory.clone(), group: group.group.clone(), picked, items }
}

/// A group of optional kits the window's series offers, with what the window adds of it (the
/// incumbent's optional kits).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OptionalGroup {
    pub group: String,
    pub pick: Pick,
    /// The group's kits, by code; `taken` marks those the window adds (none is a default).
    pub items: Vec<ChoiceItem>,
}

/// The series' optional kit groups with what the position adds of each: of a group that takes one
/// or none, the first it picks. A pick of a kit no group offers (the catalog or the series
/// changed), or a second of a group that takes one, is warned about and left out.
fn optional_groups(position: &Position, series: &Series, catalog: &Catalog, warnings: &mut Vec<String>) -> Vec<OptionalGroup> {
    let mut warn = |w: String| {
        if !warnings.contains(&w) {
            warnings.push(w);
        }
    };
    for k in &position.optional_kits {
        if !series.optional_kits.iter().any(|g| g.kits.contains(k)) {
            warn(format!("optional kit {k} is not one series {} offers: it is left out", series.code));
        }
    }
    series
        .optional_kits
        .iter()
        .map(|g| {
            let mut took = 0;
            let items = g
                .kits
                .iter()
                .map(|code| {
                    let mut taken = position.optional_kits.contains(code);
                    if taken && g.pick != Pick::Any {
                        took += 1;
                        if took > 1 {
                            warn(format!("optional kit group {} takes one kit or none: {code} is left out", g.group));
                            taken = false;
                        }
                    }
                    ChoiceItem { accessory: code.clone(), description: describe(catalog, code), default: false, taken }
                })
                .collect();
            OptionalGroup { group: g.group.clone(), pick: g.pick, items }
        })
        .collect()
}

/// A kit's description, or an accessory's when `code` names no kit.
fn describe(catalog: &Catalog, code: &str) -> String {
    match catalog.kit(code) {
        Ok(k) => k.description.clone(),
        Err(_) => catalog.accessory(code).map(|a| a.description.clone()).unwrap_or_default(),
    }
}

/// What one kit item (or a rule naming an accessory) adds to a window: `n` of an accessory
/// (pieces, or metres of a length), or with `cut`, `n` pieces of a profile that long (mm).
struct Take<'a> {
    code: &'a str,
    n: f64,
    cut: Option<f64>,
}

/// A kit's profile pieces: the profile, the length of a piece (mm) and how many, over all the
/// item's windows.
type Pieces = Vec<(String, f64, f64)>;

/// Adds what a kit rule (or an optional kit, or a hardware set) takes to the window's lines: its
/// accessories, and its profiles' pieces. A profile the window's series lacks and a piece longer
/// than any bar can be are warned about and left out.
fn add_lines(out: &mut Lines<'_>, items: Vec<Take<'_>>, catalog: &Catalog, series: &Series) -> Result<(), CalcError> {
    for t in items.into_iter().filter(|t| t.n > 0.0 && t.n.is_finite()) {
        let Some(mm) = t.cut else {
            let a = catalog.accessory(t.code)?;
            if let Some(line) = out.accessories.iter_mut().find(|l| l.code == a.code) {
                line.qty += t.n;
            } else {
                out.accessories.push(AccessoryLine { code: a.code.clone(), description: a.description.clone(), unit: a.unit, qty: t.n, price: 0.0 });
            }
            continue;
        };
        let w = if series.profile(t.code).is_err() {
            format!("kit profile {} is not in series {}: its pieces are left out", t.code, series.code)
        } else if !(mm > 0.0 && mm <= framecraft_geom::limits::MAX_LENGTH_MM) {
            format!("a {mm:.1} mm piece of kit profile {} is left out", t.code)
        } else {
            out.pieces.push((t.code.to_string(), mm, t.n));
            continue;
        };
        if !out.warnings.contains(&w) {
            out.warnings.push(w);
        }
    }
    Ok(())
}

/// One kit rule on one part of a window: `n` of what it names, at these sizes.
struct Used<'a> {
    position: &'a Position,
    catalog: &'a Catalog,
    sizes: KitSizes,
    n: f64,
}

impl<'a> Used<'a> {
    /// The accessories and amounts, and the profile pieces, a rule naming `code` adds. A rule
    /// names an accessory, or a kit of them: of a choice group, the items the position picks,
    /// else the kit's defaults. A kit with choice groups is listed in `choices` once. Without a
    /// handle height of the position's own, a kit is measured on the highest one it has items
    /// for ([`Kit::handle_height`]); with neither, the items measured on the handle's height
    /// are left out, with a warning (the incumbent asks for the height when a window goes into a
    /// job, and an archive gives none).
    fn items(&self, code: &'a str, choices: &mut Vec<KitChoices>, warnings: &mut Vec<String>) -> Vec<Take<'a>> {
        let Ok(kit) = self.catalog.kit(code) else { return vec![Take { code, n: self.n, cut: None }] };
        let mut sizes = self.sizes;
        let mut handle = sizes.handle > 0.0;
        if !handle && let Some(h) = kit.handle_height(sizes) {
            sizes.handle = h;
            handle = true;
        }
        let chosen = chosen(self.position, kit, warnings);
        let mut taken = kit.taken(sizes, &chosen);
        if !handle {
            let mut left: Vec<&str> = Vec::new();
            for (i, t) in kit.items.iter().zip(taken.iter_mut()) {
                if !i.on_handle() {
                    continue;
                }
                // Named only when the window's other sizes would take it.
                if *t && i.when.iter().filter(|r| r.of.handle == 0.0).all(|r| r.holds(sizes)) && !left.contains(&i.accessory.as_str()) {
                    left.push(&i.accessory);
                }
                *t = false;
            }
            if !left.is_empty() {
                let w = format!("kit {} measures {} on the handle's height, and the position gives none: left out", kit.code, left.join(", "));
                if !warnings.contains(&w) {
                    warnings.push(w);
                }
            }
        }
        if kit.items.iter().any(|i| i.choice.is_some()) && !choices.iter().any(|c| c.kit == kit.code) {
            choices.push(kit_choices(kit, &chosen, &taken, self.catalog));
        }
        let handled = |i: &framecraft_catalog::KitItem| i.when.iter().any(|r| r.of == KitDim::HANDLE);
        if kit.items.iter().any(handled) && !kit.items.iter().zip(&taken).any(|(i, t)| *t && handled(i) && i.amount(sizes) > 0.0) {
            let w = if self.position.handle > 0.0 {
                format!(
                    "kit {} has nothing for a handle at {} mm on a {} × {} mm sash",
                    kit.code, self.position.handle, sizes.sash, sizes.sash_height
                )
            } else {
                format!("kit {} has no handle height for a {} × {} mm sash", kit.code, sizes.sash, sizes.sash_height)
            };
            if !warnings.contains(&w) {
                warnings.push(w);
            }
        }
        kit.items
            .iter()
            .zip(taken)
            .map(|(i, t)| Take {
                code: &i.accessory,
                n: if t { self.n * i.amount(sizes) } else { 0.0 },
                cut: if i.profile { i.piece(sizes) } else { None },
            })
            .collect()
    }
}

/// Whether a hardware set fits a sash that opens like this: the makers' tables are for sashes
/// that open inwards (a hopper tilts in; an awning swings out).
fn hardware_fits(set: &HardwareSet, opening: Opening) -> bool {
    match (set.applies, opening) {
        (Applies::Casement, Opening::Casement { outward, .. }) | (Applies::Door, Opening::Door { outward, .. }) => !outward,
        (Applies::TiltTurn, Opening::TiltTurn { .. }) | (Applies::Hung, Opening::Hopper) => true,
        _ => false,
    }
}

/// The hardware set's kit for a sash that opens like this: the right-hand kit for a sash hinged
/// on the right, the left-hand one otherwise.
fn hardware_kit(set: &HardwareSet, opening: Opening) -> &str {
    match opening {
        Opening::Casement { hinge: Hand::Right, .. } | Opening::TiltTurn { hinge: Hand::Right } | Opening::Door { hinge: Hand::Right, .. } => {
            &set.right
        }
        _ => &set.left,
    }
}

/// The position's picks for `kit`'s groups that the kit allows. One it no longer allows (the
/// catalog changed) is warned about and left out, so its group takes the defaults.
fn chosen<'a>(position: &'a Position, kit: &Kit, warnings: &mut Vec<String>) -> Chosen<'a> {
    let mut chosen = Chosen::new();
    for p in position.picks.iter().filter(|p| p.kit == kit.code) {
        match kit.check_pick(&p.group, &p.items) {
            Ok(()) => {
                chosen.insert(p.group.as_str(), p.items.as_slice());
            }
            Err(e) => {
                let w = format!("{e}: the item's pick is left out and the kit's defaults are taken");
                if !warnings.contains(&w) {
                    warnings.push(w);
                }
            }
        }
    }
    chosen
}

/// What an alternative of a choice group is: its accessory's description, or for a named option,
/// the descriptions of the accessories it takes (the first few).
fn describe_key(kit: &Kit, group: &str, key: &str, catalog: &Catalog) -> String {
    const SHOWN: usize = 3;
    let mut names: Vec<&str> = Vec::new();
    let mut more = false;
    for i in kit.items.iter().filter(|i| i.key() == key && i.choice.as_ref().is_some_and(|c| c.group == group)) {
        if i.accessory == key {
            return catalog.accessory(key).map(|a| a.description.clone()).unwrap_or_default();
        }
        let Ok(a) = catalog.accessory(&i.accessory) else { continue };
        if names.contains(&a.description.as_str()) || a.description.trim().is_empty() {
            continue;
        }
        if names.len() == SHOWN {
            more = true;
            break;
        }
        names.push(&a.description);
    }
    let mut text = names.join("; ");
    if more {
        text.push_str("; …");
    }
    text
}

/// `kit`'s choice groups with what a window takes of them (`taken`, per item).
fn kit_choices(kit: &Kit, chosen: &Chosen<'_>, taken: &[bool], catalog: &Catalog) -> KitChoices {
    let took: BTreeSet<(&str, &str)> =
        kit.items.iter().zip(taken).filter(|(_, t)| **t).filter_map(|(i, _)| i.choice.as_ref().map(|c| (c.group.as_str(), i.key()))).collect();
    let groups = kit
        .groups()
        .into_iter()
        .map(|g| ChoiceGroup {
            group: g.name.to_string(),
            pick: g.pick,
            picked: chosen.contains_key(g.name),
            items: g
                .keys
                .iter()
                .map(|a| ChoiceItem {
                    accessory: (*a).to_string(),
                    description: describe_key(kit, g.name, a, catalog),
                    default: g.defaults.contains(a),
                    taken: took.contains(&(g.name, *a)),
                })
                .collect(),
        })
        .collect();
    KitChoices { kit: kit.code.clone(), description: kit.description.clone(), groups }
}

/// What a position is made of.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bom {
    pub width: f64,
    pub height: f64,
    pub qty: u32,
    pub series: String,
    pub colour: String,
    pub colour_in: String,
    /// One window's members and lights, for drawing.
    pub members: Vec<Member>,
    pub lights: Vec<LightCalc>,
    /// Frame, mullions, transoms, sashes, beads; longest first within a profile.
    pub cuts: Vec<CutLine>,
    pub glass: Vec<GlassLine>,
    pub accessories: Vec<AccessoryLine>,
    /// The choice groups of the kits the window uses, each kit once.
    pub choices: Vec<KitChoices>,
    /// The kit groups of the series' rules the window uses, each rule's kit once.
    pub kit_groups: Vec<KitGroupChoice>,
    /// The optional kit groups the window's series offers, with what the window adds.
    pub optional_kits: Vec<OptionalGroup>,
    pub profiles: Vec<ProfileUse>,
    /// One window.
    pub thermal: Thermal,
    /// Profiles and glass, all windows (kg).
    pub weight: f64,
    pub warnings: Vec<String>,
}

/// The sizes a kit rule's quantity is measured on (mm).
#[derive(Debug, Clone, Copy)]
struct Measures {
    width: f64,
    height: f64,
    glass_perimeter: f64,
}

impl Measures {
    fn of(r: Rect, glass_perimeter: f64) -> Measures {
        Measures { width: r.width(), height: r.height(), glass_perimeter }
    }

    fn get(&self, m: Measure) -> f64 {
        match m {
            Measure::Width => self.width,
            Measure::Height => self.height,
            Measure::Perimeter => 2.0 * (self.width + self.height),
            Measure::GlassPerimeter => self.glass_perimeter,
        }
    }
}

/// How identical cuts are grouped and ordered: role, profile, longest first (in tenths of a mm),
/// then the two saw angles (in tenths of a degree).
type CutKey = (u8, String, Reverse<i64>, i64, i64);

fn role_rank(role: Role) -> u8 {
    match role {
        Role::Frame => 0,
        Role::Threshold => 1,
        Role::Mullion => 2,
        Role::Transom => 3,
        Role::Sash => 4,
        Role::BottomRail => 5,
        Role::Bead => 6,
        Role::Other => 7,
    }
}

/// How a ring member ends: horizontals take the profile's joint, verticals the opposite one, so a
/// `long` frame has horizontals running through.
fn side_joint(joint: Joint, side: Side) -> Joint {
    match (joint, side.is_horizontal()) {
        (Joint::Mitre, _) => Joint::Mitre,
        (j, true) => j,
        (Joint::Long, false) => Joint::Short,
        (Joint::Short, false) => Joint::Long,
    }
}

fn grow(r: Rect, by: Sides) -> Rect {
    Rect::new(r.x0 - by.left, r.y0 - by.top, r.x1 + by.right, r.y1 + by.bottom)
}

fn has_room(r: Rect) -> bool {
    r.width() > 0.0 && r.height() > 0.0 && r.width().is_finite() && r.height().is_finite()
}

fn perimeter(r: Rect) -> f64 {
    2.0 * (r.width() + r.height())
}

fn light_name(path: &CellPath) -> String {
    if path.is_root() { "the light".into() } else { format!("light {path}") }
}

/// A light's glazing beads, one per side in [`Side::ALL`] order.
type Beads<'a> = [&'a Profile; 4];

/// How a light is glazed: its beads, when it has any, and what its glazing takes with it for the
/// light (the bead rule's items: gaskets round the glass, corner pieces).
struct Glazed<'a> {
    beads: Option<Beads<'a>>,
    items: &'a [KitItem],
}

/// A light's glazing beads in [`Side::ALL`] order, for glass `glass` in a holder of glazing
/// rebate `rebate` mm: each side's chosen bead, else its family's (the incumbent's glazing-table
/// combination, whose bottom bead may differ from the other three); a side with neither takes the
/// top's, else any side's. None when no side has one. A family with no bead for the glass gives
/// way to the first that has one, warned. The items are those of the rule the family gives.
fn light_beads<'a>(series: &'a Series, light: &Light, glass: &Glass, rebate: f64, name: &str, warnings: &mut Vec<String>) -> Glazed<'a> {
    let rule = series.bead_rule(glass.thickness, rebate, &light.bead_family);
    let family = light.bead_family.trim();
    if !family.is_empty() && rule.is_some_and(|r| !r.family.eq_ignore_ascii_case(family)) {
        let w = format!("{name}: series {} has no bead of family `{family}` for {} mm glass; another family's is used", series.code, glass.thickness);
        if !warnings.contains(&w) {
            warnings.push(w);
        }
    }
    let what = format!("{name} glazing bead");
    let mut beads: [Option<&'a Profile>; 4] = [None; 4];
    for (slot, side) in beads.iter_mut().zip(Side::ALL) {
        let chosen = picked(series, light.beads.get(side), &what, warnings);
        *slot = chosen.or_else(|| rule.and_then(|r| series.profile(r.bead_on(side)).ok()));
    }
    let items = rule.map_or(&[][..], |r| &r.items[..]);
    let beads = beads.iter().flatten().next().copied().map(|first| beads.map(|b| b.unwrap_or(first)));
    Glazed { beads, items }
}

/// The bead on `side` of a light's beads given in [`Side::ALL`] order.
fn bead_on<'p>(beads: Option<&Beads<'p>>, side: Side) -> Option<&'p Profile> {
    let [top, right, bottom, left] = *beads?;
    Some(match side {
        Side::Top => top,
        Side::Right => right,
        Side::Bottom => bottom,
        Side::Left => left,
    })
}

/// The profile chosen for a piece (`what`, for the warning), when it names one the series has.
/// A code the series lacks (the position's series changed since) takes the default, warned.
fn picked<'a>(series: &'a Series, code: &str, what: &str, warnings: &mut Vec<String>) -> Option<&'a Profile> {
    if code.is_empty() {
        return None;
    }
    let found = series.profile(code).ok();
    let w = format!("{what}: series {} has no profile {code}; the default is used", series.code);
    if found.is_none() && !warnings.contains(&w) {
        warnings.push(w);
    }
    found
}

/// A ring's sides in [`Side::ALL`] order: each the profile chosen for it, else `default` gives it.
/// A bottom chosen of the ring's rail kind or its main kind (a threshold or a frame profile under
/// a frame, a bottom rail or a sash profile under a sash) takes that profile's role, so a
/// threshold chosen under a window butts between the jambs and a frame profile under a door
/// mitres with them.
fn sides_of<'a>(
    series: &'a Series,
    chosen: &SideProfiles,
    what: &str,
    default: impl Fn(Side) -> (&'a Profile, Role),
    warnings: &mut Vec<String>,
) -> [(&'a Profile, Role); 4] {
    Side::ALL.map(|side| {
        let (p, role) = default(side);
        match picked(series, chosen.get(side), &format!("{what} {}", side.name()), warnings) {
            None => (p, role),
            Some(q) if side == Side::Bottom && same_ring(role, q.role) => (q, q.role),
            Some(q) => (q, role),
        }
    })
}

/// Whether roles `a` and `b` are both a frame's (frame, threshold) or both a sash's (sash,
/// bottom rail).
fn same_ring(a: Role, b: Role) -> bool {
    let frame = |r| matches!(r, Role::Frame | Role::Threshold);
    let sash = |r| matches!(r, Role::Sash | Role::BottomRail);
    (frame(a) && frame(b)) || (sash(a) && sash(b))
}

/// The faces (mm) round a ring of `sides`.
fn faces_of(sides: &[(&Profile, Role); 4]) -> Sides {
    per_side(sides, |p| p.face)
}

/// `f` of the profile on each side of a ring of `sides`.
fn per_side(sides: &[(&Profile, Role); 4], f: impl Fn(&Profile) -> f64) -> Sides {
    Sides {
        top: f(on_side(sides, Side::Top).0),
        right: f(on_side(sides, Side::Right).0),
        bottom: f(on_side(sides, Side::Bottom).0),
        left: f(on_side(sides, Side::Left).0),
    }
}

/// Whether a ring's bottom is a rail of its own (`role`: a threshold or a bottom rail) that butts
/// square between the sides, which run down past it to the outer edge: a door frame's jambs
/// standing on the floor beside the threshold, a leaf's stiles beside its bottom rail.
fn is_rail(sides: &[(&Profile, Role); 4], role: Role) -> bool {
    let (bottom, r) = on_side(sides, Side::Bottom);
    r == role && bottom.code != on_side(sides, Side::Top).0.code
}

/// The profile and role on `side` of a ring given in [`Side::ALL`] order.
fn on_side<'p>(sides: &[(&'p Profile, Role); 4], side: Side) -> (&'p Profile, Role) {
    let [top, right, bottom, left] = *sides;
    match side {
        Side::Top => top,
        Side::Right => right,
        Side::Bottom => bottom,
        Side::Left => left,
    }
}

/// Four members round the inside of `outer`, each side's profile in its role (`sides`, in
/// [`Side::ALL`] order), their corners cut by `joint` against the neighbours' faces. With `rail`
/// the bottom is a rail that butts square between the sides, which run down past it.
fn ring_of(members: &mut Vec<Member>, outer: Rect, joint: Joint, sides: [(&Profile, Role); 4], rail: bool, light: Option<&CellPath>) {
    for side in Side::ALL {
        let (p, role) = on_side(&sides, side);
        let corner = |n: Side| -> (Joint, f64) {
            let nface = on_side(&sides, n).0.face;
            if rail && side == Side::Bottom {
                (Joint::Short, nface)
            } else if rail && n == Side::Bottom {
                (Joint::Long, nface)
            } else {
                (side_joint(joint, side), nface)
            }
        };
        let (n0, n1) = side.neighbours();
        let (start, end) = (corner(n0), corner(n1));
        let outline = member_outline(outer, side, p.face, start, end);
        members.push(Member {
            role,
            profile: p.code.clone(),
            side: Some(side),
            light: light.cloned(),
            divider: None,
            outline,
            length: cut_length(&outline),
            angles: [joint_angle(start.0, p.face, start.1), joint_angle(end.0, p.face, end.1)],
        });
    }
}

/// Where a leaf of a two-sash window meets the other leaf: its sash's side there, the outer edge
/// of that side and the stile on it, and the cover when it is the secondary leaf of a pair closed
/// by one.
struct Meet<'a> {
    side: Side,
    edge: f64,
    stile: &'a Profile,
    cover: Option<Cover<'a>>,
}

/// The cover closing the gap between two leaves, fixed on the secondary one.
struct Cover<'a> {
    profile: &'a Profile,
    rule: &'a MeetingRule,
    divider: usize,
    at: f64,
}

/// The default sash ring of a light opening as `opening`, in [`Side::ALL`] order: a door leaf's
/// profile with its bottom rail, else the series' sash all round.
fn default_leaf(series: &Series, opening: Opening) -> Result<[(&Profile, Role); 4], CalcError> {
    let (leaf, rail) = if opening.is_door() {
        series.door_profiles()?
    } else {
        let sash = series.default_profile(Role::Sash)?;
        (sash, sash)
    };
    let low = if rail.code == leaf.code { (leaf, Role::Sash) } else { (rail, Role::BottomRail) };
    Ok([(leaf, Role::Sash), (leaf, Role::Sash), low, (leaf, Role::Sash)])
}

/// The sash ring of `light`: each side the profile chosen for it, else the default leaf's.
fn leaf_sides<'a>(series: &'a Series, light: &Light, path: &CellPath, warnings: &mut Vec<String>) -> Result<[(&'a Profile, Role); 4], CalcError> {
    let default = default_leaf(series, light.opening)?;
    Ok(sides_of(series, &light.sash, &format!("{} sash", light_name(path)), |side| on_side(&default, side), warnings))
}

/// How the light `r` meets the other leaf of its pair, when it is one. The two leaves' meeting
/// stiles leave the series' gap between their outer edges, and their glass is set symmetrically
/// about the axis where a mullion would stand: the inner faces are half of the gap and both
/// stiles' faces from it. Each leaf's stile there is the profile chosen for that side of its sash,
/// else its leaf's (a rebated pair's second leaf: the rule's rebated stile). The rule is the main
/// leaf's stile's, else the second leaf's, else the series' leaf's.
fn meet_for<'a>(layout: &Layout, r: &Region, series: &'a Series, warnings: &mut Vec<String>) -> Result<Option<Meet<'a>>, CalcError> {
    for (side, hand) in [(Side::Right, Hand::Left), (Side::Left, Hand::Right)] {
        let Edge::Divider(j) = r.edge(side) else { continue };
        let Some((d, m)) = layout.dividers.get(j).and_then(|d| d.meeting.map(|m| (d, m))) else { continue };
        let across = match side {
            Side::Right => Side::Left,
            _ => Side::Right,
        };
        let other = layout.regions.iter().find(|o| o.edge(across) == Edge::Divider(j)).unwrap_or(r);
        // Each leaf's stile at the meeting, and whether it was chosen for the piece.
        let stile_of = |region: &Region, at: Side, warnings: &mut Vec<String>| -> Result<(&'a Profile, bool), CalcError> {
            let chosen = series.profile(region.light.sash.get(at)).is_ok();
            Ok((on_side(&leaf_sides(series, &region.light, &region.path, warnings)?, at).0, chosen))
        };
        let secondary = hand != m.main;
        let ((main_stile, _), (second, second_chosen)) = if secondary {
            (stile_of(other, across, warnings)?, stile_of(r, side, warnings)?)
        } else {
            (stile_of(r, side, warnings)?, stile_of(other, across, warnings)?)
        };
        let main_region = if secondary { other } else { r };
        let fallback = on_side(&default_leaf(series, main_region.light.opening)?, Side::Top).0;
        let (rule, p) = series
            .meeting(main_stile, m.kind)
            .or_else(|e| series.meeting(second, m.kind).or_else(|_| series.meeting(fallback, m.kind)).map_err(|_| e))?;
        let second_stile = if m.kind == MeetingKind::Rebated && !second_chosen { p } else { second };
        let stile = if secondary { second_stile } else { main_stile };
        let half = (rule.gap + second_stile.face + main_stile.face) / 2.0;
        let edge = if side == Side::Right { d.at - half + stile.face } else { d.at + half - stile.face };
        let cover = (secondary && m.kind == MeetingKind::Cover).then_some(Cover { profile: p, rule, divider: j, at: d.at });
        return Ok(Some(Meet { side, edge, stile, cover }));
    }
    Ok(None)
}

/// The cover of a pair of leaves of outer height `so`, on the axis between them: a window's is
/// the rule's trim shorter than the leaves, half of it at each end, a door's half the trim
/// shorter, at the top.
fn cover_member(members: &mut Vec<Member>, so: Rect, cover: &Cover<'_>, door: bool, path: &CellPath) -> Result<(), CalcError> {
    let trim = cover.rule.trim;
    let (y0, y1) = if door { (so.y0 + trim / 2.0, so.y1) } else { (so.y0 + trim / 2.0, so.y1 - trim / 2.0) };
    if y1 <= y0 {
        return Err(CalcError::Invalid(format!("{}: the leaves are too short for the {} cover", light_name(path), cover.profile.code)));
    }
    let h = cover.profile.face / 2.0;
    let outline = [Point::new(cover.at - h, y0), Point::new(cover.at + h, y0), Point::new(cover.at + h, y1), Point::new(cover.at - h, y1)];
    members.push(Member {
        role: Role::Other,
        profile: cover.profile.code.clone(),
        side: None,
        light: Some(path.clone()),
        divider: Some(cover.divider),
        outline,
        length: y1 - y0,
        angles: [90.0, 90.0],
    });
    Ok(())
}

/// Where a position's accessory lines, kit choices and warnings go.
struct Lines<'l> {
    accessories: &'l mut Vec<AccessoryLine>,
    choices: &'l mut Vec<KitChoices>,
    pieces: &'l mut Pieces,
    warnings: &'l mut Vec<String>,
}

/// The accessories the position's hardware set adds, `n` windows: each sash in `sashes` it fits
/// takes the set's kit for its hand, sized by `on` on that sash. A set the catalog doesn't have,
/// one that fits none of the sashes and one with nothing for a sash's size are warned about.
fn hardware_lines(
    position: &Position,
    catalog: &Catalog,
    series: &Series,
    sashes: &[(Opening, Measures)],
    n: f64,
    on: impl Fn(Option<&Measures>) -> KitSizes,
    out: &mut Lines<'_>,
) -> Result<(), CalcError> {
    if position.hardware.is_empty() {
        return Ok(());
    }
    let Ok(set) = catalog.hardware_set(&position.hardware) else {
        out.warnings.push(format!("hardware set {} is not in the catalog: the item takes none", position.hardware));
        return Ok(());
    };
    let mut fitted = false;
    for (opening, m) in sashes.iter().filter(|(o, _)| hardware_fits(set, *o)) {
        let used = Used { position, catalog, sizes: on(Some(m)), n };
        let lines = used.items(hardware_kit(set, *opening), out.choices, out.warnings);
        // The makers' tables are made for a range of sizes: outside it, nothing.
        let w = format!("hardware set {} has nothing for a {} × {} mm sash", set.code, m.width, m.height);
        if lines.iter().all(|t| t.n <= 0.0) && !out.warnings.contains(&w) {
            out.warnings.push(w);
        }
        add_lines(out, lines, catalog, series)?;
        fitted = true;
    }
    if !fitted {
        out.warnings.push(format!("hardware set {} fits none of the item's sashes", set.code));
    }
    Ok(())
}

/// Warnings for a sash `so` outside the sizes the series' hardware allows.
fn sash_size_warnings(name: &str, so: Rect, series: &Series, warnings: &mut Vec<String>) {
    let [wmin, hmin] = series.sash_min;
    let [wmax, hmax] = series.sash_max;
    if so.width() < wmin || so.height() < hmin {
        warnings.push(format!(
            "{name}: the {:.0} × {:.0} mm sash is smaller than the series allows ({wmin:.0} × {hmin:.0} mm)",
            so.width(),
            so.height()
        ));
    }
    if so.width() > wmax || so.height() > hmax {
        warnings.push(format!(
            "{name}: the {:.0} × {:.0} mm sash is larger than the series allows ({wmax:.0} × {hmax:.0} mm)",
            so.width(),
            so.height()
        ));
    }
}

/// The sash of an opening light `rect` (`path`) glazed with `glass`: its
/// members, and the sash's outer rect, the visible glass inside it, the pane and the glazing bead
/// (none when the series has none for it). A door leaf has its own profile and a bottom rail; a
/// window sash is the series' sash all round; a side with a profile chosen for it takes that one,
/// overlapping the light by its own overlap. A leaf meeting another (`meet`) has its outer edge
/// there where the pair puts it, and its meeting stile on that side. The corners are cut the way
/// the top profile's are, and the beads are the ones for the top profile's rebate.
fn sash_ring<'a>(
    members: &mut Vec<Member>,
    rect: Rect,
    path: &CellPath,
    light: &Light,
    glass: &Glass,
    series: &'a Series,
    meet: Option<&Meet<'_>>,
    warnings: &mut Vec<String>,
) -> Result<(Rect, Rect, Rect, Glazed<'a>), CalcError> {
    let opening = light.opening;
    let mut sides = leaf_sides(series, light, path, warnings)?;
    let mut so = grow(rect, per_side(&sides, |p| p.overlap));
    let leaf = on_side(&sides, Side::Top).0;
    if let Some(m) = meet {
        match m.side {
            Side::Left => (so.x0, sides[3]) = (m.edge, (m.stile, Role::Sash)),
            _ => (so.x1, sides[1]) = (m.edge, (m.stile, Role::Sash)),
        }
    }
    if !has_room(so) {
        return Err(CalcError::Invalid(format!("{} has no room for its leaf beside the other one", light_name(path))));
    }
    ring_of(members, so, leaf.joint, sides, is_rail(&sides, Role::BottomRail), Some(path));
    let inner = inset(so, faces_of(&sides));
    if !has_room(inner) {
        return Err(CalcError::Invalid(format!("{} is too small for a {} mm sash", light_name(path), leaf.face)));
    }
    // The beads first: where the glass sits on each side is where that side's bead holds it.
    let glazed = light_beads(series, light, glass, leaf.rebate, &light_name(path), warnings);
    let bite = |side: Side| on_side(&sides, side).0.bite_with(bead_on(glazed.beads.as_ref(), side), glass);
    let pane = grow(inner, Sides { top: bite(Side::Top), right: bite(Side::Right), bottom: bite(Side::Bottom), left: bite(Side::Left) });
    if !has_room(pane) {
        return Err(CalcError::Invalid(format!("{} is too small for its glass, set back from the sash", light_name(path))));
    }
    // The series' sash limits are the window hardware's; a door's hinges and lock carry their own.
    if !opening.is_door() {
        sash_size_warnings(&light_name(path), so, series, warnings);
    }
    Ok((so, inner, pane, glazed))
}

/// The kit rules an opening sash of this kind takes, beside the ones every sash takes.
fn kit_kind(opening: Opening) -> Applies {
    match opening {
        Opening::Casement { .. } => Applies::Casement,
        Opening::TiltTurn { .. } => Applies::TiltTurn,
        Opening::Door { .. } => Applies::Door,
        Opening::Hopper | Opening::Awning | Opening::Fixed => Applies::Hung,
    }
}

/// The cutting list: identical pieces together, frame first, longest first. Each member is cut
/// once per window (`qty`); the kits' profile pieces are square cuts after the members.
fn cut_list(members: &[Member], pieces: &Pieces, qty: u64) -> Vec<CutLine> {
    let mut cut_map: BTreeMap<CutKey, (Role, u64)> = BTreeMap::new();
    for m in members {
        let key = (role_rank(m.role), m.profile.clone(), Reverse(tenths(m.length)), tenths(m.angles[0]), tenths(m.angles[1]));
        let line = cut_map.entry(key).or_insert((m.role, 0));
        line.1 = line.1.saturating_add(qty);
    }
    for (profile, mm, n) in pieces {
        // Whole pieces: part of one is still a piece cut.
        let n = (n - 1e-9).ceil().clamp(0.0, f64::from(framecraft_geom::limits::MAX_QTY)) as u64;
        let line = cut_map.entry((role_rank(Role::Other), profile.clone(), Reverse(tenths(*mm)), 900, 900)).or_insert((Role::Other, 0));
        line.1 = line.1.saturating_add(n);
    }
    cut_map
        .into_iter()
        .map(|((_, profile, Reverse(len), a0, a1), (role, n))| CutLine {
            role,
            profile,
            length: len as f64 / 10.0,
            angles: [a0 as f64 / 10.0, a1 as f64 / 10.0],
            qty: n,
        })
        .collect()
}

/// Net profile use, from the cutting list so every figure agrees with it.
fn profile_use(cuts: &[CutLine], series: &Series) -> Result<Vec<ProfileUse>, CalcError> {
    let mut profiles: Vec<ProfileUse> = Vec::new();
    for c in cuts {
        let metres = c.length * c.qty as f64 / 1000.0;
        if let Some(u) = profiles.iter_mut().find(|u| u.profile == c.profile) {
            u.metres += metres;
        } else {
            let p = series.profile(&c.profile)?;
            profiles.push(ProfileUse { profile: p.code.clone(), description: p.description.clone(), role: c.role, metres, kg: 0.0 });
        }
    }
    for u in &mut profiles {
        u.kg = u.metres * series.profile(&u.profile).map_or(0.0, |p| p.kg_m);
    }
    Ok(profiles)
}

/// Members, cuts, glass, accessories and Uw of `position` built from `catalog`.
/// The frame transmittance Uf of a position: the series' own, unless the catalog lists a Uf for
/// any of its profiles. Then each frame, sash and divider member counts by its visible area (face
/// × length), at its profile's listed Uf or else the series'.
fn frame_uf(members: &[Member], series: &Series, catalog: &Catalog) -> f64 {
    if catalog.profile_thermal.is_empty() {
        return series.uf;
    }
    let (mut area, mut sum) = (0.0, 0.0);
    for m in members.iter().filter(|m| m.role != Role::Bead) {
        let Ok(p) = series.profile(&m.profile) else { continue };
        let a = p.face * m.length;
        if a.is_finite() && a > 0.0 {
            area += a;
            sum += a * catalog.profile_uf(&m.profile).unwrap_or(series.uf);
        }
    }
    if area > 0.0 { sum / area } else { series.uf }
}

pub fn bom(position: &Position, catalog: &Catalog) -> Result<Bom, CalcError> {
    framecraft_doc::validate_position(position)?;
    let series = catalog.series(&position.series)?;
    let colour = if position.colour.is_empty() { series.defaults.colour.clone() } else { position.colour.clone() };
    if colour.is_empty() {
        return Err(CalcError::Invalid(format!("no colour is chosen and series {} has no default colour", series.code)));
    }
    catalog.colour(&colour)?;
    if !position.colour_in.is_empty() {
        catalog.colour(&position.colour_in)?;
    }
    let position_glass = if position.glass.is_empty() { series.defaults.glass.as_str() } else { position.glass.as_str() };
    // The sash, mullion and transom are looked up where a light or a divider takes them: a series
    // of fixed glazing has none, and its fixed windows still calculate.
    let frame = series.default_profile(Role::Frame)?;
    let style = &position.style;
    let layout = style.layout()?;
    let qty = u64::from(position.qty);
    let mut warnings = Vec::new();
    // Under a door, the frame's bottom is the threshold (the frame's own profile without one).
    // A side with a profile chosen for it takes that one; the corners are cut the way the top
    // profile's are.
    let sill = if style.has_threshold(&layout) { (series.threshold_profile()?, Role::Threshold) } else { (frame, Role::Frame) };
    let fsides = sides_of(series, &style.frame, "frame", |side| if side == Side::Bottom { sill } else { (frame, Role::Frame) }, &mut warnings);
    // The window is measured where each side's wing starts (a Z frame's, lapping the wall; most
    // frames have none): the frame is cut round the window grown by the wings, and takes its face
    // less its wing from the window's size.
    let wing = per_side(&fsides, |p| p.wing);
    let frame_face = per_side(&fsides, |p| p.face - p.wing);

    let outer = Rect::new(0.0, 0.0, style.width, style.height);
    if style.width <= frame_face.left + frame_face.right || style.height <= frame_face.top + frame_face.bottom {
        return Err(CalcError::Invalid(format!("{} × {} mm leaves no room inside the {} mm frame", style.width, style.height, frame_face.top)));
    }
    let mut members = Vec::new();
    let cut = Rect::new(-wing.left, -wing.top, style.width + wing.right, style.height + wing.bottom);
    ring_of(&mut members, cut, on_side(&fsides, Side::Top).0.joint, fsides, is_rail(&fsides, Role::Threshold), None);

    // Mullions and transoms. A divider stops at the inner face of the frame, or at the axis of a
    // divider less half that divider's face. Where two leaves meet there is none.
    let div: Vec<Option<&Profile>> = layout
        .dividers
        .iter()
        .map(|d| match d.meeting {
            Some(_) => Ok(None),
            None => {
                let what = format!(
                    "{} {} of split {}",
                    if d.is_vertical() { "mullion" } else { "transom" },
                    d.index,
                    if d.split.is_root() { "root".into() } else { d.split.to_string() }
                );
                match picked(series, &d.profile, &what, &mut warnings) {
                    Some(p) => Ok(Some(p)),
                    None => series.default_profile(if d.is_vertical() { Role::Mullion } else { Role::Transom }).map(Some),
                }
            }
        })
        .collect::<Result<_, _>>()?;
    // What bounds a light or a divider's end on `side`: the frame member there, or a divider.
    let inset_for = |e: Edge, side: Side| -> f64 {
        match e {
            Edge::Frame => frame_face.get(side),
            Edge::Divider(j) => div.get(j).copied().flatten().map_or(0.0, |p| p.face / 2.0),
        }
    };
    // The profile holding a light's glass on `side`: the frame member there, or a divider.
    let holder_for = |e: Edge, side: Side| -> Option<&Profile> {
        match e {
            Edge::Frame => Some(on_side(&fsides, side).0),
            Edge::Divider(j) => div.get(j).copied().flatten(),
        }
    };
    // How far a light's glass, held by `bead`, enters the profile on `side`.
    let bite_for = |e: Edge, side: Side, bead: Option<&Profile>, glass: &Glass| holder_for(e, side).map_or(0.0, |p| p.bite_with(bead, glass));
    let mut kit_items: Vec<(Applies, Measures)> = Vec::new();
    // Each glazed light's bead-rule items and its glass.
    let mut glazing: Vec<(&[KitItem], Rect)> = Vec::new();
    for (i, d) in layout.dividers.iter().enumerate() {
        let Some(p) = div.get(i).copied().flatten() else { continue };
        let (role, what) = if d.is_vertical() { (Role::Mullion, "mullion") } else { (Role::Transom, "transom") };
        let (near, far) = if d.is_vertical() { (Side::Top, Side::Bottom) } else { (Side::Left, Side::Right) };
        let start = d.from + inset_for(d.ends.0, near);
        let end = d.to - inset_for(d.ends.1, far);
        let length = end - start + 2.0 * p.engagement;
        if end <= start || length <= 0.0 {
            return Err(CalcError::Invalid(format!("the {what} at {} mm has no room between the members it meets", d.at)));
        }
        let h = p.face / 2.0;
        let outline = if d.is_vertical() {
            [Point::new(d.at - h, start), Point::new(d.at + h, start), Point::new(d.at + h, end), Point::new(d.at - h, end)]
        } else {
            [Point::new(start, d.at - h), Point::new(end, d.at - h), Point::new(end, d.at + h), Point::new(start, d.at + h)]
        };
        members.push(Member { role, profile: p.code.clone(), side: None, light: None, divider: Some(i), outline, length, angles: [90.0, 90.0] });
        kit_items.push((Applies::Divider, Measures { width: p.face, height: length, glass_perimeter: 0.0 }));
    }

    // Lights.
    let mut lights = Vec::with_capacity(layout.regions.len());
    let mut panes: BTreeMap<(String, i64, i64), u64> = BTreeMap::new();
    let mut thermal = Thermal { area: style.width * style.height / 1e6, uf: series.uf, ..Thermal::default() };
    let (mut ag_ug, mut lg_psi) = (0.0, 0.0);
    let mut glass_perimeter = 0.0;
    // Each sash, as it opens, for the position's hardware set.
    let mut sashes: Vec<(Opening, Measures)> = Vec::new();
    for r in &layout.regions {
        let name = light_name(&r.path);
        let by = Sides {
            top: inset_for(r.edge(Side::Top), Side::Top),
            right: inset_for(r.edge(Side::Right), Side::Right),
            bottom: inset_for(r.edge(Side::Bottom), Side::Bottom),
            left: inset_for(r.edge(Side::Left), Side::Left),
        };
        let rect = Rect::new(r.rect.x0 + by.left, r.rect.y0 + by.top, r.rect.x1 - by.right, r.rect.y1 - by.bottom);
        if !has_room(rect) {
            return Err(CalcError::Invalid(format!("{name} has no room inside its frame and dividers")));
        }
        let code = if r.light.glass.is_empty() { position_glass } else { r.light.glass.as_str() };
        if code.is_empty() {
            return Err(CalcError::Invalid(format!("{name} has no glass and series {} has no default glass", series.code)));
        }
        let glass = catalog.infill(code)?;
        let opening = r.light.opening;
        // The glazing beads are the series' ones for the glass in the rebate of the profile at the
        // light's top; the light's bead is its top one.
        let (sash_rect, visible, pane, glazed) = if opening.has_sash() {
            let meet = meet_for(&layout, r, series, &mut warnings)?;
            let (so, inner, pane, glazed) = sash_ring(&mut members, rect, &r.path, &r.light, &glass, series, meet.as_ref(), &mut warnings)?;
            if let Some(cover) = meet.as_ref().and_then(|m| m.cover.as_ref()) {
                cover_member(&mut members, so, cover, opening.is_door(), &r.path)?;
            }
            (Some(so), inner, pane, glazed)
        } else {
            let rebate = holder_for(r.edge(Side::Top), Side::Top).map_or(0.0, |p| p.rebate);
            let glazed = light_beads(series, &r.light, &glass, rebate, &name, &mut warnings);
            let on = |side: Side| bite_for(r.edge(side), side, bead_on(glazed.beads.as_ref(), side), &glass);
            let bite = Sides { top: on(Side::Top), right: on(Side::Right), bottom: on(Side::Bottom), left: on(Side::Left) };
            let pane = grow(rect, bite);
            if !has_room(pane) {
                return Err(CalcError::Invalid(format!("{name} is too small for its glass, set back from the members round it")));
            }
            (None, rect, pane, glazed)
        };
        // What the glazing takes with it is measured round this light's glass.
        if !glazed.items.is_empty() {
            glazing.push((glazed.items, pane));
        }
        let bead = match glazed.beads {
            Some(b) => {
                let [top, ..] = b;
                ring_of(&mut members, visible, top.joint, b.map(|p| (p, Role::Bead)), false, Some(&r.path));
                top.code.clone()
            }
            None => {
                warnings.push(format!("{name}: the series has no glazing bead for {} mm glass", glass.thickness));
                String::new()
            }
        };
        let pane_perimeter = perimeter(pane);
        glass_perimeter += pane_perimeter;
        *panes.entry((glass.code.clone(), tenths(pane.width()), tenths(pane.height()))).or_insert(0) += 1;
        let area = visible.width() * visible.height() / 1e6;
        let edge = perimeter(visible) / 1e3;
        thermal.ag += area;
        thermal.lg += edge;
        ag_ug += area * glass.ug;
        lg_psi += edge * glass.psi;
        match (opening, sash_rect) {
            (Opening::Fixed, _) | (_, None) => kit_items.push((Applies::Fixed, Measures::of(rect, pane_perimeter))),
            (_, Some(so)) => {
                let m = Measures::of(so, pane_perimeter);
                kit_items.push((Applies::Sash, m));
                kit_items.push((kit_kind(opening), m));
                sashes.push((opening, m));
            }
        }
        lights.push(LightCalc { path: r.path.clone(), opening, rect, sash: sash_rect, visible, glass: glass.code.clone(), pane, bead });
    }
    kit_items.insert(0, (Applies::Frame, Measures::of(outer, glass_perimeter)));
    thermal.uf = frame_uf(&members, series, catalog);
    thermal.af = (thermal.area - thermal.ag).max(0.0);
    thermal.ug = if thermal.ag > 0.0 { ag_ug / thermal.ag } else { 0.0 };
    thermal.psi = if thermal.lg > 0.0 { lg_psi / thermal.lg } else { 0.0 };
    thermal.uw = if thermal.area > 0.0 { (ag_ug + thermal.af * thermal.uf + lg_psi) / thermal.area } else { 0.0 };

    let mut glass_lines = Vec::with_capacity(panes.len());
    for ((code, w, h), n) in panes {
        let g = catalog.infill(&code)?;
        let (width, height) = (w as f64 / 10.0, h as f64 / 10.0);
        let count = n.saturating_mul(qty);
        let area = width * height / 1e6;
        let charged = count as f64 * area.max(g.min_area_m2);
        glass_lines.push(GlassLine {
            code,
            description: g.description.clone(),
            width,
            height,
            qty: count,
            area_m2: area,
            charged_m2: charged,
            kg: count as f64 * area * g.kg_m2,
            price: charged * g.price_m2,
        });
    }

    let mut accessories: Vec<AccessoryLine> = Vec::new();
    let mut choices: Vec<KitChoices> = Vec::new();
    let mut kit_groups: Vec<KitGroupChoice> = Vec::new();
    let mut pieces = Pieces::new();
    let mut out = Lines { accessories: &mut accessories, choices: &mut choices, pieces: &mut pieces, warnings: &mut warnings };
    // A kit's size conditions read the window's width and height, the size of the sash it is
    // fitted to and the position's handle height; a kit on the frame or a fixed light reads the
    // first sash's size.
    let is_sash = |a: Applies| matches!(a, Applies::Sash | Applies::Casement | Applies::TiltTurn | Applies::Hung | Applies::Door);
    let first_sash = kit_items.iter().find(|(a, _)| is_sash(*a)).map_or((0.0, 0.0), |(_, m)| (m.width, m.height));
    let on = |m: Option<&Measures>| {
        let (sash, sash_height) = m.map_or(first_sash, |m| (m.width, m.height));
        KitSizes { width: style.width, height: style.height, sash, sash_height, handle: position.handle }
    };
    for (applies, m) in &kit_items {
        let sizes = on(is_sash(*applies).then_some(m));
        for rule in series.kits.iter().filter(|k| k.applies == *applies) {
            let n = rule.qty.eval(|what| m.get(what)) * qty as f64;
            if n <= 0.0 {
                continue;
            }
            let (taken, picked) = swapped(position, rule, out.warnings);
            if let Some(group) = rule.alternatives.as_ref().filter(|_| !kit_groups.iter().any(|g| g.kit == rule.accessory)) {
                kit_groups.push(kit_group(rule, group, taken, picked, catalog));
            }
            let used = Used { position, catalog, sizes, n };
            let items = used.items(taken, out.choices, out.warnings);
            add_lines(&mut out, items, catalog, series)?;
        }
    }
    // Each light's glazing accessories, on its glass's width and height.
    for (items, pane) in &glazing {
        let sizes = KitSizes { width: pane.width(), height: pane.height(), ..KitSizes::default() };
        let takes = items.iter().map(|i| Take { code: &i.accessory, n: qty as f64 * i.amount(sizes), cut: None }).collect();
        add_lines(&mut out, takes, catalog, series)?;
    }
    // The hardware set the position takes: each sash it fits takes the set's kit for its hand.
    hardware_lines(position, catalog, series, &sashes, qty as f64, on, &mut out)?;
    // The optional kits the position adds on: once per window, on the frame's sizes.
    let optional_kits = optional_groups(position, series, catalog, out.warnings);
    let used = Used { position, catalog, sizes: on(None), n: qty as f64 };
    for code in optional_kits.iter().flat_map(|g| &g.items).filter(|i| i.taken).map(|i| i.accessory.as_str()) {
        let items = used.items(code, out.choices, out.warnings);
        add_lines(&mut out, items, catalog, series)?;
    }
    for line in &mut accessories {
        line.price = line.qty * catalog.accessory(&line.code).map_or(0.0, |a| a.price);
    }
    let cuts = cut_list(&members, &pieces, qty);
    let profiles = profile_use(&cuts, series)?;

    let weight = profiles.iter().map(|u| u.kg).sum::<f64>() + glass_lines.iter().map(|g| g.kg).sum::<f64>();
    Ok(Bom {
        width: style.width,
        height: style.height,
        qty: position.qty,
        series: series.code.clone(),
        colour,
        colour_in: position.colour_in.clone(),
        members,
        lights,
        cuts,
        glass: glass_lines,
        accessories,
        choices,
        kit_groups,
        optional_kits,
        profiles,
        thermal,
        weight,
        warnings,
    })
}
