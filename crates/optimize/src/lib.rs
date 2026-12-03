//! FrameCraft bar optimisation: which pieces to cut from which stock bar.
//!
//! One-dimensional cutting stock, solved by best-fit decreasing: pieces are taken longest first,
//! and each goes into the open bar it leaves the least room in, or a new bar when none has room.
//! When that takes more bars than the pieces' length could need, a bounded exhaustive search looks
//! for a plan with fewer (best-fit takes one bar too many in about one small job in fifty).
//! A bar loses its head trim (squaring the end) and its end trim (the clamp) to waste, and every
//! cut takes the saw's kerf. What is left after the last cut is an offcut worth keeping when it is
//! at least the minimum offcut length, and waste otherwise.
//!
//! Lengths are millimetres. Internally they are whole hundredths of a millimetre, so the result is
//! the same on every platform and placing a piece never drifts by rounding.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

/// The most pieces one optimisation takes (all quantities added up).
pub const MAX_PIECES: u64 = 1_000_000;
/// The longest stock bar or piece (mm).
pub const MAX_LENGTH: f64 = 50_000.0;
/// The most pieces of one optimisation the search for fewer bars takes on; above it best-fit's
/// plan stands.
pub const MAX_SEARCH_PIECES: usize = 200;
/// How many placements the search for fewer bars tries before it settles for what it has: it keeps
/// an optimisation well under a second and the plan the same on every machine.
pub const SEARCH_BUDGET: u64 = 100_000;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum OptimizeError {
    #[error("{0}")]
    Invalid(String),
}

/// A length to cut, `qty` times.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub length: f64,
    pub qty: u32,
    /// Whatever identifies the piece to the caller (position and member); copied into the plan.
    pub label: String,
}

/// The stock bar and the saw.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Stock {
    pub bar_length: f64,
    pub kerf: f64,
    pub head_trim: f64,
    pub end_trim: f64,
    pub min_offcut: f64,
}

/// One piece cut from a bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cut {
    /// Where the piece starts, from the bar's head (mm).
    pub at: f64,
    pub length: f64,
    /// The index of the piece in the input.
    pub piece: usize,
}

/// One stock bar and what is cut from it, in cutting order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bar {
    pub cuts: Vec<Cut>,
    /// The pieces' lengths added up (mm).
    pub used: f64,
    /// What is left between the last cut and the end trim (mm).
    pub remnant: f64,
    /// Whether the remnant is long enough to keep.
    pub offcut: bool,
}

/// The result of an optimisation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plan {
    pub stock: Stock,
    pub bars: Vec<Bar>,
    /// Pieces longer than a bar can give, with how many of each.
    pub unplaced: Vec<(usize, u32)>,
    /// The placed pieces' lengths added up (mm).
    pub net: f64,
    /// The bars' lengths added up (mm).
    pub gross: f64,
    /// The kept offcuts' lengths added up (mm).
    pub offcuts: f64,
}

impl Plan {
    /// Everything bought that is neither a piece nor a kept offcut: trims, kerfs, short remnants (mm).
    pub fn waste(&self) -> f64 {
        (self.gross - self.net - self.offcuts).max(0.0)
    }

    /// The share of the bars that ends up in pieces (0 when there are no bars).
    pub fn efficiency(&self) -> f64 {
        if self.gross > 0.0 { self.net / self.gross } else { 0.0 }
    }
}

fn units(what: &str, mm: f64) -> Result<i64, OptimizeError> {
    if !mm.is_finite() || !(0.0..=MAX_LENGTH).contains(&mm) {
        return Err(OptimizeError::Invalid(format!("{what} must be 0 to {MAX_LENGTH} mm, not {mm}")));
    }
    // In range, so the cast is exact enough and cannot overflow.
    Ok((mm * 100.0).round() as i64)
}

fn mm(units: i64) -> f64 {
    units as f64 / 100.0
}

struct Open {
    used: i64,
    cuts: Vec<Cut>,
}

/// A search for a plan of `bars` bars: each piece (`len` with its kerf, longest first) goes into a
/// bar with room, bars with the same room tried once; a branch stops when the room left in the
/// bars cannot take the pieces left.
struct Search<'a> {
    lens: &'a [i64],
    budget: u64,
    /// What is left of the pieces' lengths from piece `i` on.
    rest: Vec<i64>,
    capacity: i64,
    nodes: u64,
}

impl Search<'_> {
    /// The bar each piece goes into, in at most `bars` bars; `None` when there is no such plan or
    /// the budget ran out.
    fn plan(&mut self, bars: usize) -> Option<Vec<usize>> {
        let mut fill: Vec<i64> = Vec::with_capacity(bars);
        let mut into = vec![0usize; self.lens.len()];
        self.go(0, bars, &mut fill, &mut into).then_some(into)
    }

    fn go(&mut self, i: usize, bars: usize, fill: &mut Vec<i64>, into: &mut [usize]) -> bool {
        let Some(&len) = self.lens.get(i) else { return true };
        self.nodes += 1;
        if self.nodes > self.budget {
            return false;
        }
        let room: i64 = fill.iter().map(|f| self.capacity - f).sum::<i64>() + (bars - fill.len()) as i64 * self.capacity;
        if room < self.rest.get(i).copied().unwrap_or(0) {
            return false;
        }
        let mut tried: Vec<i64> = Vec::new();
        for b in 0..fill.len() {
            let Some(f) = fill.get(b).copied() else { continue };
            if f + len > self.capacity || tried.contains(&f) {
                continue;
            }
            tried.push(f);
            if let Some(slot) = fill.get_mut(b) {
                *slot += len;
            }
            if let Some(slot) = into.get_mut(i) {
                *slot = b;
            }
            if self.go(i + 1, bars, fill, into) {
                return true;
            }
            if let Some(slot) = fill.get_mut(b) {
                *slot -= len;
            }
            if self.nodes > self.budget {
                return false;
            }
        }
        if fill.len() < bars {
            fill.push(len);
            if let Some(slot) = into.get_mut(i) {
                *slot = fill.len() - 1;
            }
            if self.go(i + 1, bars, fill, into) {
                return true;
            }
            fill.pop();
        }
        false
    }
}

/// The fewest bars `lens` (each with its kerf) could fit in, by Martello and Toth's bound: for each
/// size `a` up to half a bar, the pieces longer than a bar less `a` need a bar each, as do those
/// longer than half a bar, and the pieces from `a` to half a bar fill what those leave and more.
fn lower_bound(lens: &[i64], capacity: i64) -> usize {
    let total: i64 = lens.iter().sum();
    let simple = usize::try_from((total + capacity - 1) / capacity).unwrap_or(0);
    let mut sizes: Vec<i64> = lens.iter().copied().filter(|&l| 2 * l <= capacity).collect();
    sizes.push(0);
    sizes.sort_unstable();
    sizes.dedup();
    let mut best = simple;
    for a in sizes {
        let (mut big, mut half, mut half_sum, mut small_sum) = (0usize, 0usize, 0i64, 0i64);
        for &l in lens {
            if l > capacity - a {
                big += 1;
            } else if 2 * l > capacity {
                half += 1;
                half_sum += l;
            } else if l >= a {
                small_sum += l;
            }
        }
        let left = half as i64 * capacity - half_sum;
        let more = usize::try_from(((small_sum - left).max(0) + capacity - 1) / capacity).unwrap_or(0);
        best = best.max(big + half + more);
    }
    best
}

/// Fewer bars than best-fit's `bars` for `items` ((length, piece) longest first), if the search
/// finds a plan: each bar's pieces in cutting order, longest first.
fn fewer_bars(items: &[(i64, usize)], bars: usize, usable: i64, kerf: i64, budget: u64) -> Option<Vec<Vec<(i64, usize)>>> {
    if items.len() > MAX_SEARCH_PIECES {
        return None;
    }
    // A bar takes its usable length plus one kerf of pieces each with its kerf: the last cut's
    // kerf may fall in the end trim.
    let capacity = usable + kerf;
    let lens: Vec<i64> = items.iter().map(|(len, _)| len + kerf).collect();
    let fewest = lower_bound(&lens, capacity);
    if bars <= fewest {
        return None;
    }
    let mut rest = vec![0i64; lens.len() + 1];
    for i in (0..lens.len()).rev() {
        let (Some(&len), Some(&next)) = (lens.get(i), rest.get(i + 1)) else { return None };
        if let Some(slot) = rest.get_mut(i) {
            *slot = next + len;
        }
    }
    let mut search = Search { lens: &lens, budget, rest, capacity, nodes: 0 };
    let mut best: Option<Vec<usize>> = None;
    let mut target = bars;
    while target > fewest.max(1) {
        match search.plan(target - 1) {
            Some(into) => {
                best = Some(into);
                target -= 1;
            }
            None => break,
        }
    }
    let into = best?;
    let mut out: Vec<Vec<(i64, usize)>> = vec![Vec::new(); target];
    for (&item, &b) in items.iter().zip(&into) {
        out.get_mut(b)?.push(item);
    }
    Some(out)
}

/// Cuts `pieces` from bars of `stock`.
pub fn optimize(pieces: &[Piece], stock: &Stock) -> Result<Plan, OptimizeError> {
    optimize_within(pieces, stock, SEARCH_BUDGET)
}

/// [`optimize`], the search for fewer bars trying at most `budget` placements (0: best-fit alone).
fn optimize_within(pieces: &[Piece], stock: &Stock, budget: u64) -> Result<Plan, OptimizeError> {
    let bar = units("bar length", stock.bar_length)?;
    let kerf = units("kerf", stock.kerf)?;
    let head = units("head trim", stock.head_trim)?;
    let end = units("end trim", stock.end_trim)?;
    let min_offcut = units("minimum offcut", stock.min_offcut)?;
    let usable = bar - head - end;
    if usable <= 0 {
        return Err(OptimizeError::Invalid("the trims take the whole bar".into()));
    }
    let total: u64 = pieces.iter().map(|p| u64::from(p.qty)).sum();
    if total > MAX_PIECES {
        return Err(OptimizeError::Invalid(format!("at most {MAX_PIECES} pieces per optimisation, not {total}")));
    }
    let mut order = Vec::with_capacity(pieces.len());
    for (i, p) in pieces.iter().enumerate() {
        let len = units("piece length", p.length)?;
        if len == 0 || p.qty == 0 {
            continue;
        }
        order.push((len, i));
    }
    // Longest first; equal lengths in input order, so the plan is reproducible.
    order.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));

    let mut bars: Vec<Open> = Vec::new();
    // (room left, bar index) of every bar that still has room.
    let mut room: BTreeSet<(i64, usize)> = BTreeSet::new();
    let mut unplaced = Vec::new();
    let mut net = 0i64;
    // Every piece placed, longest first, for the search for fewer bars.
    let mut items: Vec<(i64, usize)> = Vec::new();
    for (len, i) in order {
        let qty = pieces.get(i).map_or(0, |p| p.qty);
        if len > usable {
            unplaced.push((i, qty));
            continue;
        }
        if items.len() <= MAX_SEARCH_PIECES {
            items.extend(std::iter::repeat_n((len, i), qty as usize).take(MAX_SEARCH_PIECES + 1 - items.len()));
        }
        for _ in 0..qty {
            let fit = room.range((len, 0)..).next().copied();
            let b = match fit {
                Some(key) => {
                    room.remove(&key);
                    key.1
                }
                None => {
                    bars.push(Open { used: 0, cuts: Vec::new() });
                    bars.len() - 1
                }
            };
            let Some(open) = bars.get_mut(b) else { continue };
            open.cuts.push(Cut { at: mm(head + open.used), length: mm(len), piece: i });
            open.used += len + kerf;
            net += len;
            let left = usable - open.used;
            if left > 0 {
                room.insert((left, b));
            }
        }
    }

    if let Some(fewer) = fewer_bars(&items, bars.len(), usable, kerf, budget).filter(|_| budget > 0) {
        bars = fewer
            .into_iter()
            .map(|cuts| {
                let mut open = Open { used: 0, cuts: Vec::with_capacity(cuts.len()) };
                for (len, i) in cuts {
                    open.cuts.push(Cut { at: mm(head + open.used), length: mm(len), piece: i });
                    open.used += len + kerf;
                }
                open
            })
            .collect();
    }

    let mut offcuts = 0i64;
    let bars: Vec<Bar> = bars
        .into_iter()
        .map(|o| {
            let remnant = (usable - o.used).max(0);
            let offcut = remnant > 0 && remnant >= min_offcut;
            if offcut {
                offcuts += remnant;
            }
            let used = o.cuts.iter().map(|c| c.length).sum();
            Bar { cuts: o.cuts, used, remnant: mm(remnant), offcut }
        })
        .collect();
    let gross = mm(bar) * bars.len() as f64;
    Ok(Plan { stock: *stock, bars, unplaced, net: mm(net), gross, offcuts: mm(offcuts) })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod verify_tests;
