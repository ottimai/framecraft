//! What a job costs and sells for.
//!
//! The net cost of a position adds up its profiles (the raw metal by weight and length, the
//! surface treatment by the profile's own price in it where its price list gives one, else by
//! weight, and the scrap lost cutting them), glass, fittings, gaskets and labour. Profiles are
//! charged one of two ways ([`ProfileBasis`]): by the net cut lengths plus the job's waste
//! percentage, or by the whole bars the optimisation takes, shared among the positions cut from
//! them in proportion to their net length. Kept offcuts go back to stock and are not charged;
//! trims, kerfs and short remnants are, as scrap.
//!
//! The selling price follows FP PRO's estimate ([`cascade`]): the job's expenses come after the
//! total cost, outside the net cost that overheads, profit and commission are charged on.

use std::collections::BTreeMap;

use framecraft_catalog::{Catalog, ExpenseBasis, Profile, Series, Unit};
use framecraft_doc::{Job, MAX_COMMISSION_PCT, Position, Pricing, ProfileBasis};
use framecraft_optimize::{Piece, Plan, Stock, optimize};
use serde::Serialize;

use crate::{Bom, CalcError, bom, money};

/// Labour cost per production phase.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Default)]
pub struct Labour {
    pub cutting: f64,
    pub machining: f64,
    pub assembly: f64,
    pub installation: f64,
}

impl Labour {
    pub fn total(&self) -> f64 {
        self.cutting + self.machining + self.assembly + self.installation
    }
}

/// The net cost of a position or a job, by kind.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Default)]
pub struct Costs {
    /// The bare profiles: their weight at the series' metal price, plus any price per metre.
    pub profiles_raw: f64,
    /// The surface treatment (painting, anodising) by weight.
    pub profiles_treated: f64,
    /// The profile bought but thrown away: the waste percentage, or the bars' scrap.
    pub lost_scrap: f64,
    pub glass: f64,
    /// Accessories counted in pieces.
    pub fittings: f64,
    /// Accessories counted in metres.
    pub gaskets: f64,
    pub labour: f64,
    /// The catalog's miscellaneous expenses the job is charged (transport, scaffolding). Not part
    /// of the net cost: like FP PRO's misc. expenses they are added after the total cost, so no
    /// overheads, profit or commission are charged on them.
    pub expenses: f64,
}

impl Costs {
    /// The net ("pure") cost: the materials and the labour added up, without the expenses.
    pub fn pure(&self) -> f64 {
        self.profiles_raw + self.profiles_treated + self.lost_scrap + self.glass + self.fittings + self.gaskets + self.labour
    }

    pub(crate) fn add(&mut self, o: &Costs) {
        self.profiles_raw += o.profiles_raw;
        self.profiles_treated += o.profiles_treated;
        self.lost_scrap += o.lost_scrap;
        self.glass += o.glass;
        self.fittings += o.fittings;
        self.gaskets += o.gaskets;
        self.labour += o.labour;
        self.expenses += o.expenses;
    }
}

/// From the net cost to the selling price. Each step is the amount it adds; the cumulative values
/// (`industrial`, `total_cost`, `taxable`, `net`, `total`) are what each step leaves.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Default)]
pub struct Cascade {
    pub pure: f64,
    /// Overheads.
    pub general: f64,
    pub industrial: f64,
    pub profit: f64,
    pub commission: f64,
    pub total_cost: f64,
    /// Packaging, travel and other expenses, a percentage of the total cost.
    pub misc: f64,
    /// The catalog's expenses the job is charged, as they are ([`Costs::expenses`]).
    pub expenses: f64,
    pub taxable: f64,
    pub discount: f64,
    pub net: f64,
    pub vat: f64,
    pub total: f64,
}

impl Cascade {
    /// The cascade as printed: every cumulative value rounded to the cent, and every step the
    /// difference of the rounded values around it, so a printed column always adds up.
    pub fn shown(&self) -> Cascade {
        let pure = money(self.pure);
        let industrial = money(self.industrial);
        let with_profit = money(self.industrial + self.profit);
        let total_cost = money(self.total_cost);
        let with_misc = money(self.total_cost + self.misc);
        let taxable = money(self.taxable);
        let net = money(self.net);
        let total = money(self.total);
        Cascade {
            pure,
            general: money(industrial - pure),
            industrial,
            profit: money(with_profit - industrial),
            commission: money(total_cost - with_profit),
            total_cost,
            misc: money(with_misc - total_cost),
            expenses: money(taxable - with_misc),
            taxable,
            discount: money(taxable - net),
            net,
            vat: money(total - net),
            total,
        }
    }
}

/// A percentage as a fraction; not finite or negative: 0.
fn pct(v: f64, max: f64) -> f64 {
    if v.is_finite() { v.clamp(0.0, max) / 100.0 } else { 0.0 }
}

/// Prices a net cost of `pure` and `expenses` with the job's percentages, as FP PRO's estimate
/// does: overheads on the net cost; profit and commission both on the industrial cost, the three
/// added up to the total cost; the expense percentage on the total cost and the expenses as they
/// are, added up to the taxable amount; the discount on the taxable amount, and tax on what is
/// left.
pub fn cascade(pure: f64, expenses: f64, pricing: &Pricing) -> Cascade {
    let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
    let (pure, expenses) = (finite(pure), finite(expenses));
    let general = pure * pct(pricing.general_pct, 1000.0);
    let industrial = pure + general;
    let profit = industrial * pct(pricing.profit_pct, 1000.0);
    let commission = industrial * pct(pricing.commission_pct, MAX_COMMISSION_PCT);
    let total_cost = industrial + profit + commission;
    let misc = total_cost * pct(pricing.misc_pct, 1000.0);
    let taxable = total_cost + misc + expenses;
    let discount = taxable * pct(pricing.discount_pct, 100.0);
    let net = taxable - discount;
    let vat = net * pct(pricing.vat_pct, 1000.0);
    Cascade { pure, general, industrial, profit, commission, total_cost, misc, expenses, taxable, discount, net, vat, total: net + vat }
}

/// One profile of a position, priced.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProfileCost {
    pub profile: String,
    pub colour: String,
    pub colour_in: String,
    /// Net, from the cutting list.
    pub metres: f64,
    pub kg: f64,
    pub raw: f64,
    pub treated: f64,
    pub lost_scrap: f64,
}

/// One position of a job, built and priced.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PositionCalc {
    pub id: u64,
    pub code: String,
    pub qty: u32,
    pub bom: Bom,
    pub profile_costs: Vec<ProfileCost>,
    pub labour: Labour,
    /// All `qty` windows.
    pub costs: Costs,
    /// All `qty` windows.
    pub cascade: Cascade,
    /// The selling price of one window, tax included.
    pub unit_price: f64,
}

/// The bars of one profile in one colour, for the whole job.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BarGroup {
    pub series: String,
    pub profile: String,
    pub description: String,
    pub colour: String,
    pub colour_in: String,
    pub kg_m: f64,
    /// Every cut, labelled with its position's code.
    pub pieces: Vec<Piece>,
    pub plan: Plan,
    /// The length bought (mm): the bars, plus any piece longer than a bar at its own length.
    pub gross: f64,
    /// The pieces' lengths added up (mm), including those longer than a bar.
    pub net: f64,
    /// What is bought and neither cut into pieces nor kept as an offcut (mm).
    pub scrap: f64,
    /// The cost of the bare length bought.
    pub raw: f64,
    /// The cost of treating the length bought.
    pub treated: f64,
}

/// A whole job, built and priced.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JobCalc {
    pub positions: Vec<PositionCalc>,
    pub bars: Vec<BarGroup>,
    pub costs: Costs,
    pub cascade: Cascade,
    /// kg.
    pub weight: f64,
    /// The positions' warnings, each with its position's code, and the job's own.
    pub warnings: Vec<String>,
}

/// What the finish costs one profile: a rate per kg, and per metre what the profile's own price
/// in a finish adds over its mill price.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct FinishCost {
    per_kg: f64,
    per_m: f64,
}

impl FinishCost {
    /// The cost on `metres` of the profile weighing `kg`.
    fn on(self, metres: f64, kg: f64) -> f64 {
        kg * self.per_kg + metres * self.per_m
    }
}

/// What the colour, and a different inside colour on top, cost `profile` of `series`. A colour is
/// priced by the profile's own price in it where the price list gives one, else by the profile's
/// price in the colour's surface treatment (with the colour's own rate per kg on top), else by the
/// colour's rate per kg, its treatment's included. A price in a finish below the mill price adds
/// nothing.
fn finish_cost(catalog: &Catalog, series: &Series, profile: &Profile, colour: &str, colour_in: &str) -> Result<FinishCost, CalcError> {
    let mill_m = profile.kg_m * series.price_kg + profile.price_m;
    let mut cost = FinishCost::default();
    let mut add = |code: &str| -> Result<(), CalcError> {
        let c = catalog.colour(code)?;
        let listed = |finish: &str| profile.finish_price(finish).map(|p| (p - mill_m).max(0.0));
        if let Some(m) = listed(&c.code) {
            cost.per_m += m;
        } else if let Some(m) = (!c.treatment.is_empty()).then(|| listed(&c.treatment)).flatten() {
            cost.per_m += m;
            cost.per_kg += c.price_kg;
        } else {
            cost.per_kg += catalog.colour_price_kg(code)?;
        }
        Ok(())
    };
    add(colour)?;
    if !colour_in.is_empty() && colour_in != colour {
        add(colour_in)?;
    }
    Ok(cost)
}

fn at(position: &Position, error: CalcError) -> CalcError {
    CalcError::Position { code: position.code.clone(), error: Box::new(error) }
}

/// (series, profile, colour, inside colour): the profiles that are cut from the same bars.
type GroupKey = (String, String, String, String);

#[derive(Default)]
struct Gathered {
    pieces: Vec<Piece>,
    /// (position index, net mm of that position in this group).
    shares: Vec<(usize, f64)>,
}

/// Cut shares of one position in one group: (raw, treated, lost scrap).
type Share = (f64, f64, f64);

/// Every position's share of every group, by (position index, profile).
type Shares = BTreeMap<(usize, String), Share>;

/// Optimises the bars of every profile and colour across the job, and shares their cost among the
/// positions.
fn bar_groups(job: &Job, catalog: &Catalog, boms: &[Bom], warnings: &mut Vec<String>) -> Result<(Vec<BarGroup>, Shares), CalcError> {
    let mut gathered: BTreeMap<GroupKey, Gathered> = BTreeMap::new();
    for (i, (b, p)) in boms.iter().zip(job.positions.iter()).enumerate() {
        for c in &b.cuts {
            let g = gathered.entry((b.series.clone(), c.profile.clone(), b.colour.clone(), b.colour_in.clone())).or_default();
            // More than u32::MAX of one cut is refused by the optimiser's piece cap.
            g.pieces.push(Piece { length: c.length, qty: u32::try_from(c.qty).unwrap_or(u32::MAX), label: p.code.clone() });
            let net = c.length * c.qty as f64;
            match g.shares.last_mut() {
                Some((j, n)) if *j == i => *n += net,
                _ => g.shares.push((i, net)),
            }
        }
    }
    let by_bars = job.pricing.profile_basis == ProfileBasis::Bars;
    let cutting = &job.cutting;
    let mut groups = Vec::with_capacity(gathered.len());
    let mut shares = BTreeMap::new();
    for ((series_code, code, colour, colour_in), g) in gathered {
        let series = catalog.series(&series_code)?;
        let profile = series.profile(&code)?;
        let stock = Stock {
            bar_length: profile.bar_length,
            kerf: cutting.kerf,
            head_trim: cutting.head_trim,
            end_trim: cutting.end_trim,
            min_offcut: cutting.min_offcut,
        };
        let plan = match optimize(&g.pieces, &stock) {
            Ok(plan) => plan,
            Err(e) if by_bars => return Err(CalcError::Invalid(format!("the bars of {code} in {colour} cannot be optimised: {e}"))),
            Err(e) => {
                warnings.push(format!("the bars of {code} in {colour} cannot be optimised: {e}"));
                continue;
            }
        };
        let long: f64 = plan.unplaced.iter().map(|&(i, n)| g.pieces.get(i).map_or(0.0, |p| p.length) * f64::from(n)).sum();
        let too_long: u64 = plan.unplaced.iter().map(|&(_, n)| u64::from(n)).sum();
        if too_long > 0 {
            warnings
                .push(format!("{too_long} pieces of {code} are longer than its {} mm bar and are charged at their own length", profile.bar_length));
        }
        let gross = plan.gross + long;
        let net = plan.net + long;
        let scrap = (gross - net - plan.offcuts).max(0.0);
        let finish = finish_cost(catalog, series, profile, &colour, &colour_in)?;
        let gross_m = gross / 1000.0;
        let raw = gross_m * profile.kg_m * series.price_kg + gross_m * profile.price_m;
        let treated = finish.on(gross_m, gross_m * profile.kg_m);
        // What is charged is net + scrap: the kept offcuts go back to stock at their own length,
        // and all the scrap (trims, kerfs, short remnants) is the pieces' to pay, shared by their
        // net length.
        for &(i, n) in &g.shares {
            if gross <= 0.0 || net <= 0.0 {
                continue;
            }
            let f = n / gross;
            let (r, t) = (raw * f, treated * f);
            shares.insert((i, code.clone()), (r, t, (r + t) * scrap / net));
        }
        groups.push(BarGroup {
            series: series_code,
            profile: code,
            description: profile.description.clone(),
            colour,
            colour_in,
            kg_m: profile.kg_m,
            pieces: g.pieces,
            plan,
            gross,
            net,
            scrap,
            raw,
            treated,
        });
    }
    Ok((groups, shares))
}

/// Prices one built position.
fn price_position(
    i: usize,
    position: &Position,
    bom: Bom,
    catalog: &Catalog,
    pricing: &Pricing,
    shares: &Shares,
    expenses: f64,
) -> Result<PositionCalc, CalcError> {
    let series = catalog.series(&bom.series)?;
    let waste = pct(pricing.waste_pct, 1000.0);
    let mut costs = Costs::default();
    let mut profile_costs = Vec::with_capacity(bom.profiles.len());
    for u in &bom.profiles {
        let (raw, treated, lost_scrap) = match pricing.profile_basis {
            ProfileBasis::Pieces => {
                let profile = series.profile(&u.profile)?;
                let raw = u.kg * series.price_kg + u.metres * profile.price_m;
                let treated = finish_cost(catalog, series, profile, &bom.colour, &bom.colour_in)?.on(u.metres, u.kg);
                (raw, treated, (raw + treated) * waste)
            }
            ProfileBasis::Bars => shares.get(&(i, u.profile.clone())).copied().unwrap_or_default(),
        };
        costs.profiles_raw += raw;
        costs.profiles_treated += treated;
        costs.lost_scrap += lost_scrap;
        profile_costs.push(ProfileCost {
            profile: u.profile.clone(),
            colour: bom.colour.clone(),
            colour_in: bom.colour_in.clone(),
            metres: u.metres,
            kg: u.kg,
            raw,
            treated,
            lost_scrap,
        });
    }
    costs.glass = bom.glass.iter().map(|g| g.price).sum();
    for a in &bom.accessories {
        match a.unit {
            Unit::Piece => costs.fittings += a.price,
            Unit::Metre => costs.gaskets += a.price,
        }
    }
    let qty = f64::from(position.qty);
    let (t, r) = (&position.times, &pricing.rates);
    let labour = Labour {
        cutting: qty * t.cutting / 60.0 * r.cutting,
        machining: qty * t.machining / 60.0 * r.machining,
        assembly: qty * t.assembly / 60.0 * r.assembly,
        installation: qty * t.installation / 60.0 * r.installation,
    };
    costs.labour = labour.total();
    costs.expenses = expenses;
    let cascade = cascade(costs.pure(), costs.expenses, pricing);
    let unit_price = if qty > 0.0 { cascade.total / qty } else { 0.0 };
    Ok(PositionCalc { id: position.id, code: position.code.clone(), qty: position.qty, bom, profile_costs, labour, costs, cascade, unit_price })
}

/// What each position is charged of the job's miscellaneous expenses: an expense per job is
/// shared by the windows made, the others are counted on each position. An expense the catalog
/// no longer has is left out with a warning.
fn job_expenses(job: &Job, catalog: &Catalog, boms: &[Bom], warnings: &mut Vec<String>) -> Vec<f64> {
    let mut out = vec![0.0; boms.len()];
    let pieces: f64 = job.positions.iter().map(|p| f64::from(p.qty)).sum();
    for code in &job.expenses {
        let Ok(e) = catalog.expense(code) else {
            warnings.push(format!("the expense `{code}` is not in the catalog and is not charged"));
            continue;
        };
        for ((slot, p), b) in out.iter_mut().zip(job.positions.iter()).zip(boms) {
            let qty = f64::from(p.qty);
            let v = match e.basis {
                ExpenseBasis::Job if pieces > 0.0 => e.amount * qty / pieces,
                ExpenseBasis::Job => 0.0,
                ExpenseBasis::Position => e.amount,
                ExpenseBasis::Piece => e.amount * qty,
                ExpenseBasis::SquareMetre => e.amount * qty * b.width * b.height / 1e6,
            };
            if v.is_finite() {
                *slot += v;
            }
        }
    }
    out
}

/// Builds and prices every position of `job` from `catalog`.
pub fn calc_job(job: &Job, catalog: &Catalog) -> Result<JobCalc, CalcError> {
    job.validate()?;
    let mut warnings = Vec::new();
    if !job.catalog.is_empty() && job.catalog != catalog.id {
        warnings.push(format!("the job was made with the catalog `{}`, not `{}`", job.catalog, catalog.id));
    }
    let mut boms = Vec::with_capacity(job.positions.len());
    for p in &job.positions {
        let b = bom(p, catalog).map_err(|e| at(p, e))?;
        warnings.extend(b.warnings.iter().map(|w| format!("position {}: {w}", p.code)));
        boms.push(b);
    }
    let (bars, shares) = bar_groups(job, catalog, &boms, &mut warnings)?;
    let expenses = job_expenses(job, catalog, &boms, &mut warnings);
    let mut positions = Vec::with_capacity(boms.len());
    let mut costs = Costs::default();
    let mut weight = 0.0;
    for (i, (b, p)) in boms.into_iter().zip(job.positions.iter()).enumerate() {
        weight += b.weight;
        let e = expenses.get(i).copied().unwrap_or_default();
        let pc = price_position(i, p, b, catalog, &job.pricing, &shares, e).map_err(|e| at(p, e))?;
        costs.add(&pc.costs);
        positions.push(pc);
    }
    let cascade = cascade(costs.pure(), costs.expenses, &job.pricing);
    Ok(JobCalc { positions, bars, costs, cascade, weight, warnings })
}
