//! FrameCraft bar optimisation: which pieces to cut from which stock bar.
//!
//! One-dimensional cutting stock, solved by best-fit decreasing: pieces are taken longest first,
//! and each goes into the open bar it leaves the least room in, or a new bar when none has room.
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

/// Cuts `pieces` from bars of `stock`.
pub fn optimize(pieces: &[Piece], stock: &Stock) -> Result<Plan, OptimizeError> {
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
    for (len, i) in order {
        let qty = pieces.get(i).map_or(0, |p| p.qty);
        if len > usable {
            unplaced.push((i, qty));
            continue;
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
