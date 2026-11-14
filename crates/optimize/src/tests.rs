use super::{MAX_PIECES, Piece, Stock, optimize};

fn stock() -> Stock {
    Stock { bar_length: 6500.0, kerf: 4.0, head_trim: 10.0, end_trim: 10.0, min_offcut: 500.0 }
}

fn piece(length: f64, qty: u32) -> Piece {
    Piece { length, qty, label: format!("{length}") }
}

#[test]
fn hand_checked_plan() {
    // Usable 6480 per bar. 1400 ×2 and 1200 ×2 (a frame) + 1300 (a mullion) add up to 6500, more than
    // one bar gives, so the last 1200 goes to a second bar.
    let plan = optimize(&[piece(1200.0, 2), piece(1400.0, 2), piece(1300.0, 1)], &stock()).unwrap();
    assert_eq!(plan.bars.len(), 2);
    let first: Vec<f64> = plan.bars[0].cuts.iter().map(|c| c.length).collect();
    assert_eq!(first, [1400.0, 1400.0, 1300.0, 1200.0]);
    // Cut positions: head trim, then each piece plus kerf.
    let at: Vec<f64> = plan.bars[0].cuts.iter().map(|c| c.at).collect();
    assert_eq!(at, [10.0, 1414.0, 2818.0, 4122.0]);
    assert_eq!(plan.bars[0].used, 5300.0);
    // 6480 − (5300 + 4 × 4) = 1164: kept.
    assert_eq!(plan.bars[0].remnant, 1164.0);
    assert!(plan.bars[0].offcut);
    assert_eq!(plan.bars[1].cuts.len(), 1);
    assert_eq!(plan.bars[1].remnant, 6480.0 - 1204.0);
    assert_eq!(plan.net, 6500.0);
    assert_eq!(plan.gross, 13000.0);
    assert_eq!(plan.offcuts, 1164.0 + 5276.0);
    assert!((plan.waste() - (13000.0 - 6500.0 - 6440.0)).abs() < 1e-9);
    assert!((plan.efficiency() - 0.5).abs() < 1e-12);
}

#[test]
fn best_fit_fills_the_tightest_bar() {
    // After 4000 and 3000 open two bars (2476 and 3476 left), 2400 goes to the first (tighter) bar.
    let plan = optimize(&[piece(4000.0, 1), piece(3000.0, 1), piece(2400.0, 1)], &stock()).unwrap();
    assert_eq!(plan.bars.len(), 2);
    assert_eq!(plan.bars[0].cuts.iter().map(|c| c.length).collect::<Vec<_>>(), [4000.0, 2400.0]);
    // 6480 − 6408 = 72: too short to keep.
    assert_eq!(plan.bars[0].remnant, 72.0);
    assert!(!plan.bars[0].offcut);
}

#[test]
fn a_piece_that_exactly_fills_the_bar_fits() {
    let plan = optimize(&[piece(6480.0, 3)], &stock()).unwrap();
    assert_eq!(plan.bars.len(), 3);
    assert!(plan.bars.iter().all(|b| b.remnant == 0.0 && !b.offcut));
    assert!(plan.unplaced.is_empty());
}

#[test]
fn too_long_and_empty_pieces() {
    let plan = optimize(&[piece(6481.0, 2), piece(0.0, 5), piece(800.0, 0), piece(800.0, 1)], &stock()).unwrap();
    assert_eq!(plan.unplaced, [(0, 2)]);
    assert_eq!(plan.bars.len(), 1);
    assert_eq!(plan.bars[0].cuts[0].piece, 3);
    let none = optimize(&[], &stock()).unwrap();
    assert!(none.bars.is_empty());
    assert_eq!(none.efficiency(), 0.0);
}

#[test]
fn hostile_input_is_refused() {
    for bad in [f64::NAN, -1.0, f64::INFINITY, 1e9] {
        assert!(optimize(&[piece(bad, 1)], &stock()).is_err(), "{bad}");
        assert!(optimize(&[], &Stock { kerf: bad, ..stock() }).is_err(), "{bad}");
    }
    assert!(optimize(&[], &Stock { head_trim: 3250.0, end_trim: 3250.0, ..stock() }).is_err());
    let many = u32::try_from(MAX_PIECES / 2 + 1).unwrap();
    assert!(optimize(&[piece(100.0, many), piece(100.0, many)], &stock()).is_err());
}

#[test]
fn many_pieces_stay_fast_and_reproducible() {
    let pieces: Vec<Piece> = (0..2000).map(|i| piece(300.0 + f64::from(i % 97) * 31.0, 25)).collect();
    let a = optimize(&pieces, &stock()).unwrap();
    let b = optimize(&pieces, &stock()).unwrap();
    assert_eq!(a, b);
    let placed: usize = a.bars.iter().map(|b| b.cuts.len()).sum();
    assert_eq!(placed, 50_000);
    // Every bar holds what it was given.
    for bar in &a.bars {
        let used: f64 = bar.cuts.iter().map(|c| c.length + 4.0).sum();
        assert!(used - 4.0 <= 6480.0 + 1e-9);
    }
    assert!(a.efficiency() > 0.9, "{}", a.efficiency());
}
