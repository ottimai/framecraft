//! What an archive's use codes, glazing rebates and glazing rows make of its series: profile
//! roles, the default frame, sash and mullion, the glazing-bead rules, and a default colour and
//! glass, so an imported series calculates without anything entered by hand.
//!
//! Use codes, as the public archives use them: 8050 frame, 8090 sash, 8060 mullion, 8070
//! transom, 8130 threshold, 8120 a door leaf's bottom rail, 8180 and 8270 glazing bead. A
//! profile with other codes only (bands, meeting stiles and so on) is `Other`. A profile the use
//! tables don't list keeps the role guessed from its description, but is never picked as a
//! default. Door leaves have no code of their own: they are listed as sashes (8090), and told
//! apart by a description naming a door (*porta*, *portoncino*, *door*).
//!
//! Archives don't name the defaults, so they are picked: the sash is the first (by code) whose
//! rebate has beads in the glazing table, preferring a priced one; the frame and the mullion are
//! the first with the sash's rebate on the same terms, and a transom of its own is set only when
//! one has that rebate too. The door leaf is the first sash naming a door (a double-action one
//! last), the bottom rail the first with the leaf's rebate (else the sash's), and the threshold
//! the first threshold, each preferring a priced one. Every profile keeps its glazing rebate, and
//! the bead rules come from the glazing rows of every rebate, each rule marked with its own, as FP
//! Pro picks a light's bead by the rebate of the profile holding the glass: those for the sash's
//! rebate come first (else the frame's, else the rebate with the most rows), for a profile of a
//! rebate the table has no rows for. A bead kept in another series (suppliers keep shared
//! profiles in a common series) is copied into the series. The colour is the mill finish, the
//! basis of every imported price, and the glass is the first priced one a bead for the first
//! rebate holds.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use framecraft_catalog::{BeadRule, Colour, Glass, Profile, Role, Series};
use framecraft_geom::limits;

/// The beads of one series' glazing table: by rebate, then by glass thickness (both in tenths
/// of a mm), the bead's series (empty: not given) and code.
pub(super) type Rows = BTreeMap<i64, BTreeMap<i64, (String, String)>>;
/// The glazing tables of every series, by series code.
pub(super) type Glazing = BTreeMap<String, Rows>;
type Uses = BTreeMap<(String, String), BTreeSet<u32>>;
type Rebates = BTreeMap<(String, String), f64>;

/// The colour code of the mill finish, the base price of everything an archive lists.
pub(super) const MILL_COLOUR: &str = "GR";

/// What `set_up` did, for the report.
#[derive(Default)]
pub(super) struct SetupCounts {
    pub roles: usize,
    pub defaults: usize,
    pub beads: usize,
}

/// A length in tenths of a millimetre, the key of the glazing rows. Callers pass values already
/// bounded to the tables' limits.
pub(super) fn tenths(mm: f64) -> i64 {
    (mm * 10.0).round() as i64
}

/// The role a profile's uses give it.
fn role_of(uses: &BTreeSet<u32>) -> Role {
    const ORDER: &[(u32, Role)] = &[
        (8180, Role::Bead),
        (8270, Role::Bead),
        (8130, Role::Threshold),
        (8050, Role::Frame),
        (8090, Role::Sash),
        (8120, Role::BottomRail),
        (8060, Role::Mullion),
        (8070, Role::Transom),
    ];
    ORDER.iter().find(|(u, _)| uses.contains(u)).map_or(Role::Other, |&(_, r)| r)
}

/// A bead rule before its profile is found: thickness range, the bead's series and code, and the
/// holder's rebate (mm, 0: any).
struct Rule {
    min: f64,
    max: f64,
    series: String,
    code: String,
    rebate: f64,
}

/// What one series gets.
#[derive(Default)]
struct Plan {
    frame: String,
    sash: String,
    mullion: String,
    transom: String,
    door: String,
    bottom_rail: String,
    threshold: String,
    beads: Vec<Rule>,
    /// The rebate whose rules come first (mm), the default glass's.
    rebate: f64,
}

/// Whether a door profile's description names a double-action door (*a ventola*), which swings
/// both ways on its own hinges: a plain leaf is picked before it.
fn swings_both_ways(description: &str) -> bool {
    description.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| w == "ventola")
}

/// Whether a profile's description names a door: a whole word, so a French window
/// (*portafinestra*) is not one.
fn names_door(description: &str) -> bool {
    const WORDS: [&str; 5] = ["porta", "porte", "portoncino", "door", "doors"];
    description.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| WORDS.contains(&w))
}

fn key(series: &Series, p: &Profile) -> (String, String) {
    (series.code.clone(), p.code.clone())
}

/// Sets roles, defaults and beads on every series, and adds the mill-finish colour to `colours`
/// when a series takes it as its default.
pub(super) fn set_up(
    series: &mut [Series],
    uses: &Uses,
    rebates: &Rebates,
    glazing: &Glazing,
    glass: &[Glass],
    colours: &mut Vec<Colour>,
) -> SetupCounts {
    let mut counts = SetupCounts::default();
    let mut plans = Vec::with_capacity(series.len());
    for s in series.iter_mut() {
        counts.roles += assign_roles(s, uses);
        let code = s.code.clone();
        for p in &mut s.profiles {
            if let Some(r) = rebates.get(&(code.clone(), p.code.clone())) {
                p.rebate = *r;
            }
        }
        plans.push(plan(s, uses, rebates, glazing.get(&s.code)));
    }
    let (exact, any) = bead_profiles(series, &plans);
    let mut colour: Option<String> = None;
    for (s, plan) in series.iter_mut().zip(plans) {
        if !plan.frame.is_empty() {
            counts.defaults += 1;
        }
        let rebate = plan.rebate;
        add_beads(s, plan, &exact, &any);
        if !s.beads.is_empty() {
            counts.beads += 1;
        }
        if !s.defaults.frame.is_empty() {
            s.defaults.colour.clone_from(colour.get_or_insert_with(|| mill_colour(colours)));
            s.defaults.glass = default_glass(s, rebate, glass);
        }
    }
    counts
}

/// Roles from the use tables; returns how many profiles got one.
fn assign_roles(s: &mut Series, uses: &Uses) -> usize {
    let code = s.code.clone();
    let mut n = 0;
    for p in &mut s.profiles {
        if let Some(u) = uses.get(&(code.clone(), p.code.clone())) {
            p.role = role_of(u);
            n += 1;
        }
    }
    n
}

/// The defaults and bead rules of one series.
fn plan(s: &Series, uses: &Uses, rebates: &Rebates, rows: Option<&Rows>) -> Plan {
    let listed = |p: &Profile| uses.contains_key(&key(s, p));
    let rebate = |p: &Profile| rebates.get(&key(s, p)).copied().map(tenths);
    let glazed: BTreeSet<i64> = rows.map(|g| g.keys().copied().collect()).unwrap_or_default();
    let pick = |roles: &[Role], want: Option<i64>| {
        s.profiles.iter().filter(|p| roles.contains(&p.role) && listed(p)).min_by_key(|p| {
            let r = rebate(p);
            (want.is_some() && r != want, !r.is_some_and(|r| glazed.contains(&r)), p.price_m <= 0.0)
        })
    };
    let sash = pick(&[Role::Sash], None);
    let frame = pick(&[Role::Frame], sash.and_then(rebate));
    let want = sash.and_then(rebate).or_else(|| frame.and_then(rebate));
    let mullion = pick(&[Role::Mullion, Role::Transom], want);
    // A transom of its own only with the same rebate; otherwise the mullion serves.
    let transom = pick(&[Role::Transom], want).filter(|p| want.is_none() || rebate(p) == want);
    let door = s
        .profiles
        .iter()
        .filter(|p| p.role == Role::Sash && listed(p) && names_door(&p.description))
        .min_by_key(|p| (swings_both_ways(&p.description), !rebate(p).is_some_and(|r| glazed.contains(&r)), p.price_m <= 0.0));
    let bottom_rail = pick(&[Role::BottomRail], door.and_then(rebate).or(want));
    let threshold = pick(&[Role::Threshold], None);
    let code = |p: Option<&Profile>| p.map(|p| p.code.clone()).unwrap_or_default();
    let mut plan = Plan {
        frame: code(frame),
        sash: code(sash),
        mullion: code(mullion),
        transom: code(transom),
        door: code(door),
        bottom_rail: code(bottom_rail),
        threshold: code(threshold),
        beads: Vec::new(),
        rebate: 0.0,
    };
    let Some(rows) = rows else { return plan };
    let chosen = [sash.and_then(rebate), frame.and_then(rebate)]
        .into_iter()
        .flatten()
        .find(|r| glazed.contains(r))
        .or_else(|| rows.iter().max_by_key(|(r, t)| (t.len(), Reverse(**r))).map(|(r, _)| *r));
    plan.rebate = chosen.map_or(0.0, millimetres);
    let rest = rows.keys().copied().filter(|r| Some(*r) != chosen);
    plan.beads = chosen
        .into_iter()
        .chain(rest)
        .filter_map(|r| Some((r, rows.get(&r)?)))
        .flat_map(|(r, t)| rules(t, r))
        .take(limits::MAX_CATALOG_ITEMS)
        .collect();
    plan
}

fn millimetres(tenths: i64) -> f64 {
    tenths as f64 / 10.0
}

/// Thickness rows of the rebate `rebate` (tenths of a mm) grouped into ranges: neighbouring rows
/// (up to 1 mm apart) with the same bead make one rule, from half a millimetre below the first
/// to just under half above the last.
fn rules(rows: &BTreeMap<i64, (String, String)>, rebate: i64) -> Vec<Rule> {
    let mut groups: Vec<(i64, i64, &(String, String))> = Vec::new();
    for (&t, bead) in rows {
        match groups.last_mut() {
            Some((_, last, b)) if *b == bead && t - *last <= 10 => *last = t,
            _ => groups.push((t, t, bead)),
        }
    }
    groups
        .into_iter()
        .take(limits::MAX_CATALOG_ITEMS)
        .map(|(first, last, (series, code))| Rule {
            min: (millimetres(first) - 0.5).max(0.0),
            max: millimetres(last) + 0.49,
            series: series.clone(),
            code: code.clone(),
            rebate: millimetres(rebate),
        })
        .collect()
}

type ByKey = BTreeMap<(String, String), Profile>;
type ByCode = BTreeMap<String, Profile>;

/// Every profile a bead rule names, by series and code, and by code alone (the first found).
fn bead_profiles(series: &[Series], plans: &[Plan]) -> (ByKey, ByCode) {
    let wanted: BTreeSet<&str> = plans.iter().flat_map(|p| p.beads.iter().map(|b| b.code.as_str())).collect();
    let mut exact = ByKey::new();
    let mut any = ByCode::new();
    for s in series {
        for p in s.profiles.iter().filter(|p| wanted.contains(p.code.as_str())) {
            exact.insert(key(s, p), p.clone());
            any.entry(p.code.clone()).or_insert_with(|| p.clone());
        }
    }
    (exact, any)
}

/// Sets the plan's defaults and adds its bead rules whose profile is found, copying a bead from
/// another series when the series lacks it.
fn add_beads(s: &mut Series, plan: Plan, exact: &ByKey, any: &ByCode) {
    let defaults = [plan.frame, plan.sash, plan.mullion, plan.transom, plan.door, plan.bottom_rail, plan.threshold];
    for rule in plan.beads {
        if defaults.contains(&rule.code) {
            continue;
        }
        if let Some(p) = s.profiles.iter_mut().find(|p| p.code == rule.code) {
            p.role = Role::Bead;
        } else {
            let found = exact.get(&(rule.series.clone(), rule.code.clone())).or_else(|| any.get(&rule.code));
            let Some(p) = found.filter(|_| s.profiles.len() < limits::MAX_CATALOG_ITEMS) else { continue };
            let mut p = p.clone();
            p.role = Role::Bead;
            s.profiles.push(p);
        }
        s.beads.push(BeadRule { min: rule.min, max: rule.max, profile: rule.code, rebate: rule.rebate });
    }
    let [frame, sash, mullion, transom, door, bottom_rail, threshold] = defaults;
    s.defaults.door = door;
    s.defaults.bottom_rail = bottom_rail;
    s.defaults.threshold = threshold;
    s.defaults.frame = frame;
    s.defaults.sash = sash;
    s.defaults.mullion = mullion;
    s.defaults.transom = transom;
}

/// The mill-finish colour's code, added to `colours` (kept sorted) if missing; the first colour
/// when the list is full.
fn mill_colour(colours: &mut Vec<Colour>) -> String {
    if colours.iter().any(|c| c.code == MILL_COLOUR) {
        return MILL_COLOUR.into();
    }
    if colours.len() >= limits::MAX_CATALOG_ITEMS {
        return colours.first().map(|c| c.code.clone()).unwrap_or_default();
    }
    let at = colours.partition_point(|c| c.code.as_str() < MILL_COLOUR);
    let mill = Colour { code: MILL_COLOUR.into(), name: "Mill finish".into(), rgb: [192, 192, 192], price_kg: 0.0, treatment: String::new() };
    colours.insert(at, mill);
    MILL_COLOUR.into()
}

/// The first priced glass a bead of the series for the rebate `rebate` (mm) holds, else the first
/// it holds; without such beads, the first priced glass.
fn default_glass(s: &Series, rebate: f64, glass: &[Glass]) -> String {
    let beads: Vec<&BeadRule> = s.beads.iter().filter(|b| (b.rebate - rebate).abs() < 0.05).collect();
    let held = |g: &&Glass| beads.is_empty() || beads.iter().any(|b| g.thickness >= b.min && g.thickness <= b.max);
    glass.iter().filter(held).min_by_key(|g| g.price_m2 <= 0.0).map(|g| g.code.clone()).unwrap_or_default()
}
