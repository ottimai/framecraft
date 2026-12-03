//! An independent check of every plan the optimiser makes, over thousands of random jobs, and how
//! many bars it takes against the fewest possible, found by exhaustive search on small jobs.
//!
//! The check does not trust the plan's own sums: it recounts the pieces, measures each bar from
//! its cuts and works the remnant, the offcuts, the waste and the totals out again.

use super::{Plan, Stock, optimize};
use crate::Piece;

/// A small deterministic generator (64-bit LCG), so a failure names the seed that made it.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    /// A whole number from `lo` to `hi`, both included.
    fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.next() % (hi - lo + 1)
    }

    /// A length in hundredths of a millimetre, as the optimiser counts.
    fn mm(&mut self, lo: u64, hi: u64) -> f64 {
        self.range(lo * 100, hi * 100) as f64 / 100.0
    }
}

const EPS: f64 = 1e-6;

/// Everything a plan must hold for `pieces` cut from `stock`, or what it breaks.
fn check(pieces: &[Piece], stock: &Stock, plan: &Plan) -> Result<(), String> {
    let usable = stock.bar_length - stock.head_trim - stock.end_trim;
    let mut placed = vec![0u64; pieces.len()];
    let mut net = 0.0;
    let mut offcuts = 0.0;
    for (b, bar) in plan.bars.iter().enumerate() {
        if bar.cuts.is_empty() {
            return Err(format!("bar {b} has no cuts"));
        }
        // The first cut starts at the head trim, each next one a kerf after the last.
        let mut end = stock.head_trim - stock.kerf;
        for (k, c) in bar.cuts.iter().enumerate() {
            let p = pieces.get(c.piece).ok_or(format!("bar {b} cut {k}: no piece {}", c.piece))?;
            if (c.length - p.length).abs() > 0.005 {
                return Err(format!("bar {b} cut {k}: {} mm for a {} mm piece", c.length, p.length));
            }
            let expected = end + stock.kerf;
            if (c.at - expected).abs() > EPS {
                return Err(format!("bar {b} cut {k} at {} mm, not {expected}", c.at));
            }
            end = c.at + c.length;
            placed[c.piece] += 1;
            net += c.length;
        }
        // The last piece ends inside the usable length; its own cut may eat a remnant shorter than
        // the kerf.
        if end > stock.bar_length - stock.end_trim + EPS {
            return Err(format!("bar {b} ends at {end} mm, past {}", stock.bar_length - stock.end_trim));
        }
        let used: f64 = bar.cuts.iter().map(|c| c.length).sum();
        if (used - bar.used).abs() > EPS {
            return Err(format!("bar {b}: used {} but its cuts add up to {used}", bar.used));
        }
        let remnant = (usable - used - stock.kerf * bar.cuts.len() as f64).max(0.0);
        if (remnant - bar.remnant).abs() > 0.011 {
            return Err(format!("bar {b}: remnant {} mm, not {remnant}", bar.remnant));
        }
        let keep = bar.remnant > 0.0 && bar.remnant >= stock.min_offcut;
        if keep != bar.offcut {
            return Err(format!("bar {b}: a {} mm remnant marked offcut {}", bar.remnant, bar.offcut));
        }
        if keep {
            offcuts += bar.remnant;
        }
    }
    for (i, p) in pieces.iter().enumerate() {
        let unplaced: u64 = plan.unplaced.iter().filter(|(j, _)| *j == i).map(|(_, n)| u64::from(*n)).sum();
        let want = if p.length > 0.0 { u64::from(p.qty) } else { 0 };
        if placed[i] + unplaced != want {
            return Err(format!("piece {i} ({} mm × {}): {} placed, {unplaced} unplaced", p.length, p.qty, placed[i]));
        }
        if unplaced > 0 && p.length <= usable + EPS {
            return Err(format!("piece {i} ({} mm) fits a bar but was left out", p.length));
        }
    }
    let gross = stock.bar_length * plan.bars.len() as f64;
    for (what, got, want) in [("net", plan.net, net), ("gross", plan.gross, gross), ("offcuts", plan.offcuts, offcuts)] {
        if (got - want).abs() > 0.01 * (1.0 + plan.bars.len() as f64) {
            return Err(format!("{what} {got}, recounted {want}"));
        }
    }
    if (plan.waste() - (gross - net - offcuts).max(0.0)).abs() > 0.01 * (1.0 + plan.bars.len() as f64) {
        return Err(format!("waste {} does not close the balance", plan.waste()));
    }
    Ok(())
}

/// The fewest bars `lengths` can be cut from (each piece needs its length plus a kerf, a bar gives
/// its usable length plus one kerf), by exhaustive search with the usual prunings. Small inputs
/// only.
fn fewest_bars(lengths: &[i64], capacity: i64) -> usize {
    let mut items: Vec<i64> = lengths.to_vec();
    items.sort_unstable_by(|a, b| b.cmp(a));
    let total: i64 = items.iter().sum();
    let lower = usize::try_from((total + capacity - 1) / capacity).unwrap_or(0);
    let mut best = items.len();
    let mut bins: Vec<i64> = Vec::new();
    fn go(i: usize, items: &[i64], capacity: i64, bins: &mut Vec<i64>, best: &mut usize, lower: usize) {
        if bins.len() >= *best || *best == lower {
            return;
        }
        let Some(&len) = items.get(i) else {
            *best = bins.len();
            return;
        };
        let mut tried: Vec<i64> = Vec::new();
        for b in 0..bins.len() {
            // Bins with the same room are interchangeable.
            if bins[b] + len <= capacity && !tried.contains(&bins[b]) {
                tried.push(bins[b]);
                bins[b] += len;
                go(i + 1, items, capacity, bins, best, lower);
                bins[b] -= len;
            }
        }
        bins.push(len);
        go(i + 1, items, capacity, bins, best, lower);
        bins.pop();
    }
    go(0, &items, capacity, &mut bins, &mut best, lower);
    best
}

fn random_job(rng: &mut Lcg) -> (Vec<Piece>, Stock) {
    let stock = Stock {
        bar_length: [6000.0, 6500.0, 7000.0, 3000.0][rng.range(0, 3) as usize],
        kerf: rng.mm(0, 6),
        head_trim: rng.mm(0, 30),
        end_trim: rng.mm(0, 30),
        min_offcut: rng.mm(0, 800),
    };
    let kinds = rng.range(1, 12) as usize;
    let pieces = (0..kinds)
        .map(|k| {
            // Mostly window pieces; sometimes one longer than the bar, or of no length.
            let length = match rng.range(0, 20) {
                0 => stock.bar_length + rng.mm(1, 500),
                1 => 0.0,
                _ => rng.mm(150, (stock.bar_length * 0.9) as u64),
            };
            Piece { length, qty: rng.range(0, 8) as u32, label: format!("k{k}") }
        })
        .collect();
    (pieces, stock)
}

#[test]
fn every_plan_holds_its_pieces_and_its_sums() {
    let mut rng = Lcg(0x5eed);
    for seed in 0..3000 {
        let (pieces, stock) = random_job(&mut rng);
        let plan = optimize(&pieces, &stock).unwrap_or_else(|e| panic!("job {seed}: {e}"));
        if let Err(e) = check(&pieces, &stock, &plan) {
            panic!("job {seed}: {e}\n{pieces:?}\n{stock:?}");
        }
    }
}

#[test]
fn the_exact_fit_of_the_kerf_and_trims_is_used_to_the_hundredth() {
    // Two pieces of 3240 and one kerf of 4 fill a 6500 bar with 10 + 10 trims less 4: the second
    // piece ends exactly at the end trim (its cut takes the 4 mm in the trim).
    let stock = Stock { bar_length: 6500.0, kerf: 4.0, head_trim: 10.0, end_trim: 10.0, min_offcut: 500.0 };
    let pieces = [Piece { length: 3238.0, qty: 2, label: String::new() }];
    let plan = optimize(&pieces, &stock).unwrap();
    assert_eq!(plan.bars.len(), 1);
    check(&pieces, &stock, &plan).unwrap();
    // A hundredth more and they need two bars.
    let pieces = [Piece { length: 3238.01, qty: 2, label: String::new() }];
    let plan = optimize(&pieces, &stock).unwrap();
    assert_eq!(plan.bars.len(), 2);
    check(&pieces, &stock, &plan).unwrap();
}

/// The plan against the fewest bars possible, on small jobs of window pieces: best-fit
/// decreasing alone takes one bar too many in 26 of these 1,500 jobs; with the search, none.
#[test]
fn small_jobs_take_the_fewest_bars_possible() {
    let mut rng = Lcg(42);
    let (mut jobs, mut bfd_over) = (0, 0);
    for seed in 0..1500 {
        let stock = Stock { bar_length: 6500.0, kerf: 4.0, head_trim: 10.0, end_trim: 10.0, min_offcut: 500.0 };
        let n = rng.range(2, 11) as usize;
        let pieces: Vec<Piece> = (0..n).map(|k| Piece { length: rng.mm(300, 3300), qty: 1, label: format!("{k}") }).collect();
        let plan = optimize(&pieces, &stock).unwrap();
        let cents = |mm: f64| (mm * 100.0).round() as i64;
        let kerf = cents(stock.kerf);
        let capacity = cents(stock.bar_length - stock.head_trim - stock.end_trim) + kerf;
        let lengths: Vec<i64> = pieces.iter().map(|p| cents(p.length) + kerf).collect();
        let fewest = fewest_bars(&lengths, capacity);
        let got = plan.bars.len();
        assert!(got >= fewest, "job {seed}: {got} bars, fewer than the {fewest} possible");
        assert_eq!(got, fewest, "job {seed}: {got} bars where {fewest} do: {pieces:?}");
        jobs += 1;
        let alone = super::optimize_within(&pieces, &stock, 0).unwrap().bars.len();
        if alone > fewest {
            bfd_over += 1;
        }
    }
    assert_eq!(jobs, 1500);
    assert_eq!(bfd_over, 26, "best-fit alone takes a bar too many in 26 of the 1,500");
}

/// The search never makes a plan worse than best-fit's, and over many mixed jobs saves bars.
#[test]
fn the_search_only_ever_saves_bars() {
    let mut rng = Lcg(7);
    let (mut alone, mut searched) = (0usize, 0usize);
    for seed in 0..1500 {
        let (pieces, stock) = random_job(&mut rng);
        let a = super::optimize_within(&pieces, &stock, 0).unwrap();
        let b = optimize(&pieces, &stock).unwrap();
        assert!(b.bars.len() <= a.bars.len(), "job {seed}: {} bars, best-fit alone {}", b.bars.len(), a.bars.len());
        check(&pieces, &stock, &b).unwrap_or_else(|e| panic!("job {seed}: {e}"));
        alone += a.bars.len();
        searched += b.bars.len();
    }
    assert!(searched < alone, "{searched} bars, best-fit alone {alone}");
}
