use super::{Catalog, CatalogError, Measure, Qty, Role, Step, demo70};

#[test]
fn demo_catalog_loads_and_validates() {
    let cat = demo70().unwrap();
    let s = cat.series("D70").unwrap();
    assert_eq!(s.default_profile(Role::Frame).unwrap().face, 50.0);
    assert_eq!(s.default_profile(Role::Transom).unwrap().code, "D70-300");
    assert_eq!(s.sash_divider().unwrap().code, "D70-350");
    assert_eq!(s.bead_for(24.0).unwrap().code, "D70-B24");
    assert_eq!(s.bead_for(28.8).unwrap().code, "D70-B28");
    assert!(s.bead_for(40.0).is_err());
    assert_eq!(cat.glass("G24").unwrap().thickness, 24.0);
    assert!(cat.colour("NOPE").is_err());
}

#[test]
fn toml_round_trips() {
    let cat = demo70().unwrap();
    let text = cat.to_toml().unwrap();
    assert_eq!(Catalog::from_toml(&text).unwrap(), cat);
}

#[test]
fn hostile_catalogs_are_rejected_not_panicking() {
    let base = demo70().unwrap();
    let mut nan = base.clone();
    nan.series[0].profiles[0].face = f64::NAN;
    assert!(nan.validate().is_err());
    let mut dup = base.clone();
    let first = dup.glass[0].clone();
    dup.glass.push(first);
    assert!(matches!(dup.validate(), Err(CatalogError::Invalid(_))));
    let mut missing = base.clone();
    missing.series[0].defaults.frame = "X".into();
    assert!(matches!(missing.validate(), Err(CatalogError::Missing { .. })));
    let mut wrong_role = base.clone();
    wrong_role.series[0].defaults.frame = "D70-200".into();
    assert!(wrong_role.validate().is_err());
    let mut bad_overlap = base;
    bad_overlap.series[0].profiles[1].overlap = 70.0;
    assert!(bad_overlap.validate().is_err());
    for junk in ["", "id = 3", "[[series]]\ncode = 1", "id = \"x\"\n[[glass]]\ncode = \"g\"\nthickness = -1.0", "\u{0}"] {
        assert!(Catalog::from_toml(junk).is_err(), "{junk:?}");
    }
}

#[test]
fn quantity_rules() {
    let m = |of: Measure| match of {
        Measure::Width => 526.0,
        Measure::Height => 1316.0,
        Measure::Perimeter => 3684.0,
        Measure::GlassPerimeter => 3316.0,
    };
    assert_eq!(Qty::Each { n: 4.0 }.eval(m), 4.0);
    assert!((Qty::Metres { of: Measure::GlassPerimeter, factor: 2.0 }.eval(m) - 6.632).abs() < 1e-12);
    let hinges = Qty::Steps { of: Measure::Height, steps: vec![Step { upto: 1200.0, n: 2.0 }, Step { upto: 2400.0, n: 3.0 }] };
    assert_eq!(hinges.eval(m), 3.0);
    assert_eq!(hinges.eval(|_| 900.0), 2.0);
    assert_eq!(hinges.eval(|_| 9000.0), 3.0);
    assert_eq!(Qty::Steps { of: Measure::Width, steps: vec![] }.eval(m), 0.0);
    assert_eq!(Qty::Metres { of: Measure::Width, factor: 1.0 }.eval(|_| f64::NAN), 0.0);
}
