use super::{BeadRule, Catalog, CatalogError, Measure, Qty, Role, Step, demo70};

#[test]
fn demo_catalog_loads_and_validates() {
    let cat = demo70().unwrap();
    let s = cat.series("D70").unwrap();
    assert_eq!(s.default_profile(Role::Frame).unwrap().face, 50.0);
    assert_eq!(s.default_profile(Role::Transom).unwrap().code, "D70-300");
    assert_eq!(s.sash_divider().unwrap().code, "D70-350");
    assert_eq!(s.bead_for(24.0, 0.0).unwrap().code, "D70-B24");
    assert_eq!(s.bead_for(28.8, 0.0).unwrap().code, "D70-B28");
    assert!(s.bead_for(40.0, 0.0).is_err());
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
    let mut bad_overlap = base.clone();
    bad_overlap.series[0].profiles[1].overlap = 70.0;
    assert!(bad_overlap.validate().is_err());
    // A flush sash sits inside its light: a negative overlap, within bounds.
    let mut flush = base;
    flush.series[0].profiles[1].overlap = -5.0;
    flush.validate().unwrap();
    flush.series[0].profiles[1].overlap = -500.0;
    assert!(flush.validate().is_err());
    for junk in ["", "id = 3", "[[series]]\ncode = 1", "id = \"x\"\n[[glass]]\ncode = \"g\"\nthickness = -1.0", "\u{0}"] {
        assert!(Catalog::from_toml(junk).is_err(), "{junk:?}");
    }
}

#[test]
fn a_series_without_defaults_validates_and_says_what_is_missing() {
    let mut cat = demo70().unwrap();
    cat.series[0].defaults = super::Defaults::default();
    cat.validate().unwrap();
    let err = cat.series[0].default_profile(Role::Frame).unwrap_err();
    assert_eq!(err, CatalogError::Invalid("series D70 has no default frame profile".into()));
    // Sections over the caps are refused.
    let mut detailed = demo70().unwrap();
    detailed.series[0].profiles[0].section = vec![vec![[0.0, 0.0], [1.0, 0.0]]; super::MAX_SECTION_PATHS + 1];
    assert!(detailed.validate().is_err());
    let mut far = demo70().unwrap();
    far.series[0].profiles[0].section = vec![vec![[0.0, 0.0], [5000.0, 0.0]]];
    assert!(far.validate().is_err());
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

#[test]
fn the_other_tables_check_their_references() {
    let base = demo70().unwrap();
    assert_eq!(base.panel("P24").unwrap().thickness, 24.0);
    assert_eq!(base.infill("P24").unwrap().ug, 0.9);
    assert_eq!(base.kit("K-TT").unwrap().items.len(), 6);
    assert_eq!(base.kit("K-TT").unwrap().groups().len(), 2);
    assert_eq!(base.estimate_config("C-INS").unwrap().expenses, ["E-TRN", "E-DSP"]);
    assert!(base.infill("NOPE").is_err());

    let broken: [fn(&mut Catalog); 9] = [
        |c| c.colours[0].treatment = "NOPE".into(),
        |c| c.kits[0].items[0].accessory = "NOPE".into(),
        |c| c.panels[0].code = "G24".into(),
        |c| c.kits[0].code = "A-HDL".into(),
        |c| c.estimate_configs[0].labour.push("NOPE".into()),
        |c| c.estimate_configs[1].expenses.push("NOPE".into()),
        |c| c.ce_certificates[0].series = "NOPE".into(),
        |c| c.labour[0].rate_h = f64::NAN,
        |c| c.estimate_configs[0].commission_pct = 95.0,
    ];
    for (i, f) in broken.iter().enumerate() {
        let mut c = base.clone();
        f(&mut c);
        assert!(c.validate().is_err(), "case {i}");
    }
    let mut c = base.clone();
    c.profile_thermal.push(super::ProfileThermal { code: "NOPE".into(), description: String::new(), uf: 1.0 });
    assert!(c.validate().is_err());
    let mut c = base.clone();
    c.glass_thermal.push(super::GlassThermal { code: "P24".into(), description: String::new(), ug: 0.7, psi: 0.0 });
    c.validate().unwrap();
    assert_eq!(c.infill("P24").unwrap().ug, 0.7);
}

#[test]
fn a_catalog_without_the_other_tables_still_loads() {
    let text = "id = \"x\"\nname = \"X\"\n";
    let c = Catalog::from_toml(text).unwrap();
    assert!(c.panels.is_empty() && c.ce_certificates.is_empty());
    assert_eq!(c.currency, "EUR");
    // Empty tables are not written.
    assert!(!c.to_toml().unwrap().contains("panels"));
}

#[test]
fn a_price_list_has_one_price_per_size_in_order() {
    let base = demo70().unwrap();
    let good = super::PriceList {
        code: "PL".into(),
        name: "List".into(),
        series: "D70".into(),
        source: String::new(),
        customer: "Customer".into(),
        discount_pct: 5.0,
        widths: vec![800.0, 1000.0],
        heights: vec![1200.0],
        prices: vec![vec![300.0, 350.0]],
    };
    let mut c = base.clone();
    c.price_lists.push(good.clone());
    c.validate().unwrap();
    let back = Catalog::from_toml(&c.to_toml().unwrap()).unwrap();
    assert_eq!(back.price_lists, vec![good.clone()]);
    assert_eq!(good.net(1000.0, 1200.0), Some(332.5));

    let broken: [fn(&mut super::PriceList); 7] = [
        |l| l.code = " ".into(),
        |l| l.discount_pct = 101.0,
        |l| l.widths = vec![1000.0, 800.0],
        |l| l.heights = vec![f64::NAN],
        |l| l.prices = vec![vec![300.0]],
        |l| l.prices[0][0] = -1.0,
        |l| l.widths = vec![500.0; 41],
    ];
    for (i, f) in broken.iter().enumerate() {
        let mut c = base.clone();
        let mut l = good.clone();
        f(&mut l);
        c.price_lists.push(l);
        assert!(c.validate().is_err(), "case {i}");
    }
    let mut c = base.clone();
    c.price_lists.push(good.clone());
    c.price_lists.push(good);
    assert!(c.validate().is_err(), "codes are unique");
}

#[test]
fn a_kit_item_can_hang_on_the_window_size() {
    use super::{Kit, KitDim, KitEvery, KitItem, KitRange, KitSizes};
    let at = KitSizes { width: 1200.0, height: 1400.0, sash: 560.0, ..KitSizes::default() };
    let tall = KitRange { of: KitDim::HEIGHT, min: 1200.1, max: 2400.0 };
    let low = KitRange { of: KitDim::HEIGHT, min: 0.0, max: 1200.0 };
    let narrow = KitRange { of: KitDim::SASH, min: 400.0, max: 560.0 };
    let item = |when: Vec<KitRange>, every: Option<KitEvery>| KitItem { when, every, ..KitItem::each("A-HDL", 2.0) };
    assert_eq!(item(vec![tall], None).amount(at), 2.0);
    assert_eq!(item(vec![low], None).amount(at), 0.0);
    // Every condition must hold; both ends are in the range.
    assert_eq!(item(vec![tall, narrow], None).amount(at), 2.0);
    assert_eq!(item(vec![tall, narrow], None).amount(KitSizes { sash: 560.1, ..at }), 0.0);
    // By distance: whole distances along three sides (4000 mm), kept between the quantity and
    // the most.
    let three = KitDim { width: 1.0, height: 2.0, ..KitDim::default() };
    let every = |mm: f64, max: f64| Some(KitEvery { of: three, mm, max });
    assert_eq!(item(vec![], every(500.0, 0.0)).amount(at), 8.0);
    assert_eq!(item(vec![], every(450.0, 0.0)).amount(at), 8.0);
    assert_eq!(item(vec![], every(500.0, 6.0)).amount(at), 6.0);
    assert_eq!(item(vec![], every(3000.0, 0.0)).amount(at), 2.0);
    assert_eq!(item(vec![], every(500.0, 1.0)).amount(at), 2.0);
    let less = KitDim { height: 1.0, mm: -2000.0, ..KitDim::default() };
    assert_eq!(item(vec![], Some(KitEvery { of: less, mm: 100.0, max: 0.0 })).amount(at), 2.0);
    // A length by distance: so many runs of it.
    let gasket = KitItem { every: every(1000.0, 0.0), ..KitItem::length("A-GSW", 1.0, 1.0, 0.0) };
    assert_eq!(gasket.amount(at), 4.0 * 1.2);
    // Junk sizes count nothing rather than something.
    assert_eq!(item(vec![tall], None).amount(KitSizes { height: f64::NAN, ..at }), 0.0);

    let mut c = demo70().unwrap();
    let sized = Kit {
        code: "K-SIZED".into(),
        description: String::new(),
        items: vec![item(vec![tall, narrow], None), item(vec![], every(500.0, 6.0)), KitItem::each("A-HDL", 1.0)],
    };
    c.kits.push(sized.clone());
    c.validate().unwrap();
    let back = Catalog::from_toml(&c.to_toml().unwrap()).unwrap();
    assert_eq!(back.kits.last(), Some(&sized));
    // A plain item is written as before.
    assert!(!c.to_toml().unwrap().contains("when = []"));

    let broken: [fn(&mut KitItem); 8] = [
        |i| i.when[0].max = f64::NAN,
        |i| i.when[0].min = 3000.0,
        |i| i.when[0].of.width = 101.0,
        |i| i.when[0].of.mm = 2e6,
        |i| i.when = vec![i.when[0]; 9],
        |i| i.every = Some(KitEvery { of: KitDim::WIDTH, mm: 0.5, max: 0.0 }),
        |i| i.every = Some(KitEvery { of: KitDim::WIDTH, mm: 500.0, max: -1.0 }),
        |i| i.every = Some(KitEvery { of: KitDim { sash: f64::INFINITY, ..KitDim::default() }, mm: 500.0, max: 0.0 }),
    ];
    for (n, f) in broken.iter().enumerate() {
        let mut bad = c.clone();
        let Some(i) = bad.kits.last_mut().and_then(|k| k.items.first_mut()) else { panic!("no item") };
        f(i);
        assert!(bad.validate().is_err(), "{n}");
    }
}

/// A job picks a group's alternatives by accessory: they replace the defaults, a size variant of
/// one keeps its condition, and a pick must fit how many the group takes.
#[test]
fn a_job_picks_the_alternatives_of_a_kit_choice_group() {
    use super::{Chosen, Kit, KitChoice, KitDim, KitGroup, KitItem, KitRange, KitSizes, Pick};
    let at = KitSizes { width: 1200.0, height: 1400.0, sash: 560.0, ..KitSizes::default() };
    let alt = |code: &str, group: &str, pick: Pick, default: bool| KitItem {
        choice: Some(KitChoice { group: group.into(), pick, default, option: String::new() }),
        ..KitItem::each(code, 1.0)
    };
    let tall = KitRange { of: KitDim::HEIGHT, min: 1500.0, max: 3000.0 };
    let kit = Kit {
        code: "K-PICK".into(),
        description: String::new(),
        items: vec![
            KitItem::each("A-TTG", 1.0),
            alt("H-SILVER", "Handle", Pick::One, true),
            alt("H-BRONZE", "Handle", Pick::One, false),
            KitItem { when: vec![tall], ..alt("H-BRONZE", "Handle", Pick::One, false) },
            alt("C-CLEAT", "Corner", Pick::Any, true),
            alt("C-WELD", "Corner", Pick::Any, false),
            alt("L-LOCK", "Lock", Pick::UpToOne, false),
        ],
    };
    assert_eq!(
        kit.groups(),
        [
            KitGroup { name: "Handle", pick: Pick::One, keys: vec!["H-SILVER", "H-BRONZE"], defaults: vec!["H-SILVER"] },
            KitGroup { name: "Corner", pick: Pick::Any, keys: vec!["C-CLEAT", "C-WELD"], defaults: vec!["C-CLEAT"] },
            KitGroup { name: "Lock", pick: Pick::UpToOne, keys: vec!["L-LOCK"], defaults: vec![] },
        ]
    );
    let v = |items: &[&str]| items.iter().map(|i| i.to_string()).collect::<Vec<_>>();
    for (group, items) in
        [("Handle", v(&["H-BRONZE"])), ("Corner", v(&["C-WELD", "C-CLEAT"])), ("Corner", v(&[])), ("Lock", v(&[])), ("Lock", v(&["L-LOCK"]))]
    {
        assert_eq!(kit.check_pick(group, &items), Ok(()), "{group} {items:?}");
    }
    for (group, items, says) in [
        ("Handle", v(&[]), "exactly one"),
        ("Handle", v(&["H-SILVER", "H-BRONZE"]), "exactly one"),
        ("Handle", v(&["C-CLEAT"]), "no alternative `C-CLEAT`"),
        ("Corner", v(&["C-WELD", "C-WELD"]), "named twice"),
        ("Lock", v(&["L-LOCK", "L-LOCK"]), "named twice"),
        ("Nope", v(&[]), "no choice group `Nope`"),
    ] {
        let e = kit.check_pick(group, &items).unwrap_err();
        assert!(e.contains(says), "{group} {items:?}: {e}");
    }
    assert_eq!(kit.amounts(at, &Chosen::new()), [1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let (bronze, none, lock) = (v(&["H-BRONZE"]), v(&[]), v(&["L-LOCK"]));
    let chosen: Chosen<'_> = [("Handle", bronze.as_slice()), ("Corner", none.as_slice()), ("Lock", lock.as_slice())].into_iter().collect();
    assert_eq!(kit.amounts(at, &chosen), [1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    assert_eq!(kit.amounts(KitSizes { height: 2000.0, ..at }, &chosen), [1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0]);
    // A group the job leaves alone keeps its defaults.
    let chosen: Chosen<'_> = [("Lock", lock.as_slice())].into_iter().collect();
    assert_eq!(kit.taken(at, &chosen), [true, true, false, false, true, false, true]);
}

#[test]
fn a_kit_counts_the_picked_items_of_a_choice_group() {
    use super::{Chosen, Kit, KitChoice, KitDim, KitItem, KitRange, KitSizes, Pick};
    let at = KitSizes { width: 1200.0, height: 1400.0, sash: 560.0, ..KitSizes::default() };
    let pick = |group: &str, pick: Pick, default: bool| Some(KitChoice { group: group.into(), pick, default, option: String::new() });
    let alt = |code: &str, choice: Option<KitChoice>| KitItem { choice, ..KitItem::each(code, 1.0) };
    let tall = KitRange { of: KitDim::HEIGHT, min: 1500.0, max: 3000.0 };
    let kit = Kit {
        code: "K-CHOICE".into(),
        description: String::new(),
        items: vec![
            KitItem::each("A-HDL", 2.0),
            // A handle in one of two finishes: the default counts, the other doesn't.
            alt("A-HDL", pick("Handle", Pick::One, false)),
            alt("A-HDL", pick("Handle", Pick::One, true)),
            // None picked of exactly one: the first that fits the window counts.
            KitItem { when: vec![tall], ..alt("A-HDL", pick("Cleat", Pick::One, false)) },
            alt("A-HDL", pick("Cleat", Pick::One, false)),
            alt("A-HDL", pick("Cleat", Pick::One, false)),
            // None picked of one or none, or of any: nothing counts.
            alt("A-HDL", pick("Lock", Pick::UpToOne, false)),
            alt("A-HDL", pick("Extra", Pick::Any, false)),
            // Several picked: all count (size variants keep their own conditions).
            alt("A-HDL", pick("Stay", Pick::Any, true)),
            KitItem { when: vec![tall], ..alt("A-HDL", pick("Stay", Pick::Any, true)) },
        ],
    };
    let defaults = Chosen::new();
    assert_eq!(kit.amounts(at, &defaults), [2.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    assert_eq!(kit.amounts(KitSizes { height: 2000.0, ..at }, &defaults), [2.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0]);

    let mut c = demo70().unwrap();
    c.kits.push(kit.clone());
    c.validate().unwrap();
    let text = c.to_toml().unwrap();
    assert_eq!(Catalog::from_toml(&text).unwrap().kits.last(), Some(&kit));
    // An item outside any group, and a group's item not picked, write no more than they need.
    assert!(!text.contains("default = false") && !text.contains("choice = {}"));

    let broken: [fn(&mut KitItem); 3] = [
        |i| i.choice = Some(KitChoice { group: " ".into(), pick: Pick::One, default: false, option: String::new() }),
        |i| i.choice = Some(KitChoice { group: "Handle".into(), pick: Pick::Any, default: false, option: String::new() }),
        |i| i.choice = Some(KitChoice { group: "x".repeat(70_000), pick: Pick::One, default: false, option: String::new() }),
    ];
    for (n, f) in broken.iter().enumerate() {
        let mut bad = c.clone();
        let Some(i) = bad.kits.last_mut().and_then(|k| k.items.first_mut()) else { panic!("no item") };
        f(i);
        assert!(bad.validate().is_err(), "{n}");
    }
}

/// A kit rule's group names its alternatives once each, kits or accessories of the catalog, never
/// the rule's own; a rule without one is written as before.
#[test]
fn kit_groups_are_validated() {
    use crate::{KitAlternatives, MAX_KIT_ALTERNATIVES};
    let c = demo70().unwrap();
    let rule = |c: &Catalog| c.series[0].kits.iter().find(|k| k.accessory == "K-TT").cloned().unwrap();
    assert_eq!(rule(&c).alternatives, Some(KitAlternatives { group: "Hinges".into(), kits: vec!["K-TTC".into()] }));
    assert!(rule(&c).allows("K-TT") && rule(&c).allows("K-TTC") && !rule(&c).allows("A-TTC"));
    let back = Catalog::from_toml(&c.to_toml().unwrap()).unwrap();
    assert_eq!(rule(&back), rule(&c));
    assert_eq!(c.to_toml().unwrap().matches("alternatives").count(), 1);

    let broken: [fn(&mut KitAlternatives); 7] = [
        |a| a.group = " ".into(),
        |a| a.group = "x".repeat(framecraft_geom::limits::MAX_TEXT + 1),
        |a| a.kits.clear(),
        |a| a.kits.push("K-NONE".into()),
        |a| a.kits.push("K-TTC".into()),
        |a| a.kits.push("K-TT".into()),
        |a| a.kits = (0..=MAX_KIT_ALTERNATIVES).map(|_| "A-HDL".into()).collect(),
    ];
    for (n, f) in broken.into_iter().enumerate() {
        let mut bad = c.clone();
        let r = bad.series[0].kits.iter_mut().find(|k| k.accessory == "K-TT").unwrap();
        f(r.alternatives.as_mut().unwrap());
        assert!(bad.validate().is_err(), "{n}");
    }
    // An accessory may be an alternative, as a rule may name one.
    let mut fine = c.clone();
    fine.series[0].kits.iter_mut().find(|k| k.accessory == "K-TT").unwrap().alternatives.as_mut().unwrap().kits.push("A-TTC".into());
    fine.validate().unwrap();
}

/// A series' optional kit groups take one or none, or any, of kits or accessories of the catalog,
/// each once, and are named once each; a series without them is written as before.
#[test]
fn optional_kit_groups_are_validated() {
    use crate::{MAX_KIT_ALTERNATIVES, MAX_OPTIONAL_GROUPS, OptionalKits, Pick};
    let c = demo70().unwrap();
    let shape = |c: &Catalog| c.series[0].optional_kits.iter().map(|g| (g.group.clone(), g.pick, g.kits.clone())).collect::<Vec<_>>();
    let kits = |k: &[&str]| k.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(shape(&c), [("Security".into(), Pick::UpToOne, kits(&["K-RC1", "K-RC2"])), ("Add-ons".into(), Pick::Any, kits(&["K-DRP", "A-VNT"]))]);
    let back = Catalog::from_toml(&c.to_toml().unwrap()).unwrap();
    assert_eq!(shape(&back), shape(&c));
    let mut bare = c.clone();
    bare.series[0].optional_kits.clear();
    assert!(!bare.to_toml().unwrap().contains("optional_kits"));
    bare.validate().unwrap();

    let broken: [fn(&mut Vec<OptionalKits>); 9] = [
        |g| g[0].group = " ".into(),
        |g| g[0].group = "x".repeat(framecraft_geom::limits::MAX_TEXT + 1),
        |g| g[0].pick = Pick::One,
        |g| g[0].kits.clear(),
        |g| g[0].kits.push("K-NONE".into()),
        |g| g[0].kits.push("K-RC1".into()),
        |g| g[0].kits = (0..=MAX_KIT_ALTERNATIVES).map(|_| "A-HDL".into()).collect(),
        |g| g[1].group = "Security".into(),
        |g| *g = (0..=MAX_OPTIONAL_GROUPS).map(|n| OptionalKits { group: format!("G{n}"), pick: Pick::Any, kits: vec!["A-VNT".into()] }).collect(),
    ];
    for (n, f) in broken.into_iter().enumerate() {
        let mut bad = c.clone();
        f(&mut bad.series[0].optional_kits);
        assert!(bad.validate().is_err(), "{n}");
    }
}

/// A hardware set names a kit per hand from the catalog's kits, for one kind of sash; its kits'
/// items hang on the sash's height and the handle's, and a named option picks all its items.
#[test]
fn hardware_sets_size_on_the_sash_and_the_handle_and_are_validated() {
    use super::{Chosen, HardwareSet, KitChoice, KitDim, KitItem, KitRange, KitSizes, Pick};
    use crate::{Applies, CatalogError};
    let c = demo70().unwrap();
    let set = c.hardware_set("HW-TT").unwrap();
    assert_eq!((set.applies, set.left.as_str(), set.right.as_str()), (Applies::TiltTurn, "K-HWL", "K-HWR"));
    assert!(matches!(c.hardware_set("HW-NONE"), Err(CatalogError::Missing { kind: "hardware set", .. })));
    let back = Catalog::from_toml(&c.to_toml().unwrap()).unwrap();
    assert_eq!(back.hardware, c.hardware);
    let mut bare = c.clone();
    bare.hardware.clear();
    assert!(!bare.to_toml().unwrap().contains("[[hardware]]"), "a catalog without sets is written as before");
    bare.validate().unwrap();

    // The demo's left-hand kit: so many stays by the sash's height, for a handle at one height.
    let kit = c.kit("K-HWL").unwrap();
    let on = |sash_height: f64, handle: f64| KitSizes { width: 1000.0, height: 1500.0, sash: 870.0, sash_height, handle };
    let stays =
        |at: KitSizes| kit.amounts(at, &Chosen::new()).iter().zip(&kit.items).filter(|(_, i)| i.accessory == "A-RCP").map(|(n, _)| *n).sum::<f64>();
    assert_eq!((stays(on(1000.0, 400.0)), stays(on(1000.0, 500.0)), stays(on(1270.0, 500.0)), stays(on(2500.0, 500.0))), (2.0, 0.0, 3.0, 0.0));
    assert_eq!(kit.handle_height(on(1000.0, 0.0)), Some(400.0), "the highest its fittings outside an option are made for");
    assert_eq!(kit.handle_height(on(1270.0, 0.0)), Some(500.0));
    assert_eq!(kit.handle_height(on(2500.0, 0.0)), None);
    // No handle height of its own: the handle side's highest of the option's items.
    let opt = |option: &str, handle: f64| KitItem {
        when: vec![KitRange { of: KitDim::HANDLE, min: handle, max: handle }],
        choice: Some(KitChoice { group: "Lock".into(), pick: Pick::UpToOne, default: option == "Standard", option: option.into() }),
        ..KitItem::each("A-HDL", 1.0)
    };
    let mut locks = kit.clone();
    locks.items = vec![KitItem::each("A-TTL", 1.0), opt("Standard", 600.0), opt("Standard", 0.0), opt("Secure", 700.0), KitItem::each("A-VNT", 1.0)];
    assert_eq!(locks.handle_height(on(1000.0, 0.0)), Some(700.0));
    // A named option is one alternative: its items are picked together.
    let groups = locks.groups();
    assert_eq!((groups[0].keys.clone(), groups[0].defaults.clone()), (vec!["Standard", "Secure"], vec!["Standard"]));
    assert_eq!(locks.items[1].key(), "Standard");
    assert_eq!(locks.items[0].key(), "A-TTL");
    let secure = ["Secure".to_string()];
    let chosen: Chosen = [("Lock", &secure[..])].into_iter().collect();
    assert_eq!(locks.taken(on(1000.0, 700.0), &chosen), [true, false, false, true, true]);
    assert_eq!(locks.taken(on(1000.0, 600.0), &Chosen::new()), [true, true, true, false, true]);
    assert!(locks.check_pick("Lock", &["A-HDL".to_string()]).is_err(), "an option is picked by its name");
    locks.check_pick("Lock", &secure).unwrap();

    let broken: [fn(&mut HardwareSet); 8] = [
        |h| h.code = " ".into(),
        |h| h.code = "x".repeat(framecraft_geom::limits::MAX_TEXT + 1),
        |h| h.description = "x".repeat(framecraft_geom::limits::MAX_TEXT + 1),
        |h| h.maker = "x".repeat(framecraft_geom::limits::MAX_TEXT + 1),
        |h| h.applies = Applies::Frame,
        |h| h.applies = Applies::Sash,
        |h| h.left = "K-NONE".into(),
        |h| h.right = String::new(),
    ];
    for (n, f) in broken.into_iter().enumerate() {
        let mut bad = c.clone();
        let Some(h) = bad.hardware.first_mut() else { panic!("no set") };
        f(h);
        assert!(bad.validate().is_err(), "{n}");
    }
    let mut twice = c.clone();
    twice.hardware.push(set.clone());
    assert!(twice.validate().is_err(), "a code once");
    let mut sized = c.clone();
    let Some(i) = sized.kits.iter_mut().find(|k| k.code == "K-HWL").and_then(|k| k.items.get_mut(1)) else { panic!("no item") };
    i.when[1].min = 900.0;
    assert!(sized.validate().is_err(), "a handle range in order");
}

/// A kit item may be a profile of some series cut to length, so many pieces each as long as a
/// size of the window, and an accessory by the metre may be cut to runs of a size less an offset.
/// Both are written only when set and validated.
#[test]
fn kit_profiles_are_cut_to_length_and_validated() {
    use super::{KitDim, KitItem, KitSizes};
    let rod = KitDim { height: 1.0, mm: -57.0, ..KitDim::default() };
    let run = KitDim { width: 2.0, height: 2.0, mm: -40.0, ..KitDim::default() };
    let at = KitSizes { width: 1000.0, height: 1400.0, ..KitSizes::default() };
    let piece = KitItem::pieces("D70-350", 2.0, rod);
    assert_eq!((piece.piece(at), piece.amount(at)), (Some(1343.0), 2.0), "two pieces, each H - 57");
    assert_eq!(piece.amount(KitSizes { height: 50.0, ..at }), 0.0, "a piece of no length is none");
    let gasket = KitItem { cut: Some(run), ..KitItem::each("A-GSW", 2.0) };
    assert!((gasket.amount(at) - 2.0 * 4.76).abs() < 1e-9, "two runs of 2L + 2H - 40: {}", gasket.amount(at));
    assert_eq!(KitItem::each("A-GSW", 2.0).piece(at), None);

    let mut c = demo70().unwrap();
    let plain = c.to_toml().unwrap();
    assert!(!plain.contains("profile = true") && !plain.contains("cut ="), "a catalog without cut items is written as before");
    let Some(k) = c.kits.iter_mut().find(|k| k.code == "K-TT") else { panic!("no K-TT") };
    k.items.extend([piece.clone(), gasket.clone()]);
    c.validate().unwrap();
    let back = Catalog::from_toml(&c.to_toml().unwrap()).unwrap();
    assert_eq!(back.kits, c.kits);

    type Break = (fn(&mut KitItem), &'static str);
    let broken: [Break; 7] = [
        (|i| i.cut = None, "a profile with no length"),
        (|i| i.accessory = "X-ROD".into(), "a profile no series has"),
        (|i| i.accessory = "A-GSW".into(), "an accessory is not a profile"),
        (|i| i.height = 1.0, "a length and factors"),
        (|i| i.cut = Some(KitDim { mm: 2e6, ..KitDim::default() }), "a length out of bounds"),
        (|i| i.cut = Some(KitDim { height: 1000.0, ..KitDim::default() }), "a factor out of bounds"),
        (|i| i.cut = Some(KitDim { mm: f64::NAN, ..KitDim::default() }), "a length not a number"),
    ];
    for (f, why) in broken {
        let mut bad = c.clone();
        let Some(i) = bad.kits.iter_mut().find(|k| k.code == "K-TT").and_then(|k| k.items.iter_mut().find(|i| i.profile)) else { panic!("no item") };
        f(i);
        assert!(bad.validate().is_err(), "{why}");
    }
    let mut cut = c.clone();
    let Some(i) = cut.kits.iter_mut().find(|k| k.code == "K-TT").and_then(|k| k.items.iter_mut().find(|i| !i.profile && i.cut.is_some())) else {
        panic!("no gasket")
    };
    i.width = 2.0;
    assert!(cut.validate().is_err(), "a gasket's run and factors");
    let mut gone = c.clone();
    let Some(s) = gone.series.first_mut() else { panic!("no series") };
    s.profiles.retain(|p| p.code != "D70-350");
    let err = gone.validate().map_err(|e| e.to_string());
    assert!(matches!(&err, Err(m) if m.contains("no series has profile D70-350")), "the series no longer has it: {err:?}");
}

/// A series says how two leaves of a profile meet, each way at most once, with profiles it has
/// and a gap and trim in bounds.
#[test]
fn meeting_rules_are_looked_up_and_validated() {
    use framecraft_geom::MeetingKind;
    let c = demo70().unwrap();
    let s = c.series("D70").unwrap();
    let sash = s.profile("D70-200").unwrap();
    let (rule, stile) = s.meeting(sash, MeetingKind::Rebated).unwrap();
    assert_eq!((rule.gap, stile.code.as_str()), (-30.0, "D70-210"));
    let (rule, cover) = s.meeting(sash, MeetingKind::Cover).unwrap();
    assert_eq!((rule.gap, rule.trim, cover.code.as_str()), (4.0, 30.0, "D70-600"));
    let frame = s.profile("D70-100").unwrap();
    let e = s.meeting(frame, MeetingKind::Cover).unwrap_err();
    assert_eq!(e.to_string(), "series D70 has no meeting cover for two leaves of D70-100");
    let text = c.to_toml().unwrap();
    assert!(text.contains("kind = \"rebated\"") && !text.contains("trim = 0.0"), "a rule without a trim is written without one");
    let mut bare = c.clone();
    bare.series[0].meetings.clear();
    assert!(!bare.to_toml().unwrap().contains("meetings"));
    bare.validate().unwrap();

    let broken: [fn(&mut Vec<super::MeetingRule>); 8] = [
        |m| m[0].sash = "NOPE".into(),
        |m| m[0].profile = "NOPE".into(),
        |m| m[0].gap = f64::NAN,
        |m| m[0].gap = 500.0,
        |m| m[1].trim = f64::INFINITY,
        |m| m[1].trim = -5000.0,
        |m| m[1].kind = MeetingKind::Rebated,
        |m| *m = vec![m[0].clone(); framecraft_geom::limits::MAX_CATALOG_ITEMS + 1],
    ];
    for (n, f) in broken.into_iter().enumerate() {
        let mut bad = c.clone();
        f(&mut bad.series[0].meetings);
        assert!(bad.validate().is_err(), "{n}");
    }
    assert!(Catalog::from_toml(&text.replace("gap = 4.0", "gap = 4.0\nwidth = 1.0")).is_err(), "unknown keys are refused");
}

#[test]
fn the_bead_follows_the_holders_rebate_and_the_holder_its_bead() {
    let mut c = demo70().unwrap();
    let rule = |profile: &str, rebate: f64| BeadRule {
        min: 20.0,
        max: 30.0,
        profile: profile.into(),
        rebate,
        family: String::new(),
        bottom: String::new(),
        items: Vec::new(),
    };
    // B24 for a 20 mm rebate, B28 for any, B24 again for a 30 mm one; no rule for 25 mm.
    c.series[0].beads = vec![rule("D70-B24", 20.0), rule("D70-B28", 0.0), rule("D70-B24", 30.0)];
    let s = c.series("D70").unwrap();
    let bead = |thickness: f64, rebate: f64| s.bead_for(thickness, rebate).map(|b| b.code.as_str()).ok();
    assert_eq!(bead(24.0, 20.0), Some("D70-B24"));
    assert_eq!(bead(24.0, 30.04), Some("D70-B24"), "a rebate to the tenth matches");
    assert_eq!(bead(24.0, 25.0), Some("D70-B28"), "a rebate with no rule of its own takes the one for any");
    assert_eq!(bead(24.0, 0.0), Some("D70-B28"), "a holder with no rebate takes the one for any");
    assert_eq!(bead(40.0, 20.0), None);
    c.series[0].beads = vec![rule("D70-B28", 20.0), rule("D70-B24", 30.0)];
    let s = c.series("D70").unwrap();
    assert_eq!(s.bead_for(24.0, 25.0).unwrap().code, "D70-B28", "with no rule for any, the first holding the glass");
    c.validate().unwrap();
    let text = c.to_toml().unwrap();
    assert!(text.contains("rebate = 20.0"));
    assert_eq!(Catalog::from_toml(&text).unwrap(), c);

    let broken: [fn(&mut super::Series); 4] =
        [|s| s.beads[0].rebate = -1.0, |s| s.beads[0].rebate = f64::NAN, |s| s.profiles[0].rebate = 5000.0, |s| s.profiles[0].rebate = f64::INFINITY];
    for (n, f) in broken.into_iter().enumerate() {
        let mut bad = c.clone();
        f(&mut bad.series[0]);
        assert!(bad.validate().is_err(), "{n}");
    }
    let unknown = text.replacen("rebate = 20.0", "rebate = 20.0\nseat = 1.0", 1);
    assert!(Catalog::from_toml(&unknown).is_err(), "unknown keys are refused");
}

#[test]
fn a_bead_seats_a_glass_by_its_code_else_by_its_thickness() {
    use crate::{BeadPlace, GlassSeat};
    let mut s = demo70().unwrap();
    let series = &mut s.series[0];
    let bead = series.profiles.iter_mut().find(|p| p.code == "D70-B24").unwrap();
    let seat = |glass: &str, thickness: f64, seat: f64| GlassSeat { glass: glass.into(), thickness, seat };
    bead.glass_seats =
        vec![seat("24MM", 24.0, -11.0), seat("6_12_6", 24.0, -14.0), seat("4_16_4", 24.0, -13.0), seat("28MM", 28.0, -12.0), seat("X", 0.0, -9.0)];
    let bead = bead.clone();
    assert_eq!(bead.seat_for("24mm", 30.0), Some(-11.0), "its own code first, whatever its thickness");
    assert_eq!(bead.seat_for("x", 24.0), Some(-9.0));
    assert_eq!(bead.seat_for("G24", 24.0), Some(-14.0), "coded by its panes before by its thickness, then the first");
    assert_eq!(bead.seat_for("G24", 24.76), Some(-14.0), "within a millimetre");
    assert_eq!(bead.seat_for("G27", 27.4), Some(-12.0), "the nearest");
    assert_eq!(bead.seat_for("G40", 40.0), None);
    // A holder with the bead 17 in front of its start line: the glass 3 short of it; without a
    // place for the bead, or a place out of range, its own bite.
    let mut holder = series.profiles.iter().find(|p| p.code == "D70-100").unwrap().clone();
    holder.glass_bite = -7.0;
    let glass = s.glass[0].clone();
    assert_eq!(holder.bite_with(Some(&bead), &glass), -7.0);
    holder.bead_places = vec![BeadPlace { bead: "d70-b24".into(), at: 17.0 }];
    let g24 = crate::Glass { thickness: 24.0, code: "G".into(), ..glass.clone() };
    assert_eq!(holder.bite_with(Some(&bead), &g24), -3.0);
    assert_eq!(holder.bite_with(None, &g24), -7.0);
    holder.bead_places[0].at = 60.0;
    assert_eq!(holder.bite_with(Some(&bead), &g24), -7.0);
    s.series[0].profiles.iter_mut().find(|p| p.code == "D70-100").unwrap().bead_places = vec![BeadPlace { bead: "".into(), at: 1.0 }];
    assert!(s.validate().is_err(), "a bead place names its bead");
}

#[test]
fn a_profile_holding_its_glass_places_it_as_its_own_nodes_do_when_no_bead_does() {
    use crate::{BeadPlace, GlassSeat};
    let s = demo70().unwrap();
    let mut holder = s.series[0].profiles.iter().find(|p| p.code == "D70-200").unwrap().clone();
    let bead = s.series[0].profiles.iter().find(|p| p.code == "D70-B24").unwrap().clone();
    holder.glass_bite = -5.0;
    holder.glass_seats =
        vec![GlassSeat { glass: "28MM".into(), thickness: 28.0, seat: 4.0 }, GlassSeat { glass: "S".into(), thickness: 20.0, seat: -16.75 }];
    let glass = |code: &str, thickness: f64| crate::Glass { code: code.into(), thickness, ..s.glass[0].clone() };
    // No bead, or a bead it has no place for: its own place for the glass.
    assert_eq!(holder.bite_with(None, &glass("28MM", 28.0)), -4.0);
    assert_eq!(holder.bite_with(Some(&bead), &glass("G", 28.0)), -4.0);
    // Its start line at its sightline: the glass runs into it.
    assert_eq!(holder.bite_with(None, &glass("S", 20.0)), 16.75);
    // A glass it has no place for: its bite.
    assert_eq!(holder.bite_with(None, &glass("G", 40.0)), -5.0);
    // A bead it places, with a seat for the glass, wins.
    holder.bead_places = vec![BeadPlace { bead: bead.code.clone(), at: 17.0 }];
    let mut bead = bead;
    bead.glass_seats = vec![GlassSeat { glass: "28MM".into(), thickness: 28.0, seat: -15.0 }];
    assert_eq!(holder.bite_with(Some(&bead), &glass("28MM", 28.0)), -2.0);
}

#[test]
fn a_bead_rules_items_are_known_plain_accessories() {
    use super::{KitItem, KitRange};
    let mut c = demo70().unwrap();
    let rule = |items: Vec<KitItem>| BeadRule {
        min: 20.0,
        max: 30.0,
        profile: "D70-B24".into(),
        rebate: 0.0,
        family: String::new(),
        bottom: String::new(),
        items,
    };
    // A gasket round the glass and four corner pieces.
    c.series[0].beads = vec![rule(vec![KitItem::length("A-HDL", 1.0, 2.0, 2.0), KitItem::each("A-HDL", 4.0)])];
    c.validate().unwrap();
    let sized = KitItem { when: vec![KitRange { of: super::KitDim::WIDTH, min: 0.0, max: 900.0 }], ..KitItem::each("A-HDL", 1.0) };
    for bad in [vec![KitItem::each("NOPE", 1.0)], vec![sized], vec![KitItem::length("A-HDL", 1.0, -2.0, 0.0)], vec![KitItem::each("A-HDL", f64::NAN)]]
    {
        c.series[0].beads = vec![rule(bad.clone())];
        assert!(c.validate().is_err(), "{bad:?}");
    }
}

#[test]
fn a_bead_family_picks_its_own_beads_and_may_put_another_at_the_bottom() {
    use framecraft_geom::Side;
    let mut c = demo70().unwrap();
    let rule = |profile: &str, family: &str, bottom: &str| BeadRule {
        min: 20.0,
        max: 30.0,
        profile: profile.into(),
        rebate: 0.0,
        family: family.into(),
        bottom: bottom.into(),
        items: Vec::new(),
    };
    // A square bead all round; three rounded beads over a clipped one at the bottom.
    c.series[0].beads = vec![rule("D70-B24", "Square", ""), rule("D70-B28", "Rounded 3+1", "D70-B24"), rule("D70-B24", "Square", "")];
    c.validate().unwrap();
    let s = c.series("D70").unwrap();
    assert_eq!(s.bead_families(), ["Square", "Rounded 3+1"], "each once, in the rules' order");
    let on = |family: &str, side: Side| s.bead_rule(24.0, 0.0, family).map(|r| r.bead_on(side).to_string());
    assert_eq!(on("", Side::Top).as_deref(), Some("D70-B24"), "no family: the first rule");
    assert_eq!(on("rounded 3+1", Side::Top).as_deref(), Some("D70-B28"), "a family by name, in any case");
    assert_eq!(on("Rounded 3+1", Side::Bottom).as_deref(), Some("D70-B24"), "its bottom bead at the bottom");
    assert_eq!(on("Square", Side::Bottom).as_deref(), Some("D70-B24"));
    assert_eq!(on("Unknown", Side::Top).as_deref(), Some("D70-B24"), "a family with no rule for the glass: any family's");
    assert!(s.bead_rule(40.0, 0.0, "Square").is_none());
    let text = c.to_toml().unwrap();
    assert!(text.contains("family = \"Rounded 3+1\"") && text.contains("bottom = \"D70-B24\""));
    assert_eq!(Catalog::from_toml(&text).unwrap(), c);
    // The bottom bead is a bead of the series.
    let mut bad = c.clone();
    bad.series[0].beads[1].bottom = "D70-100".into();
    assert!(bad.validate().is_err());
    bad.series[0].beads[1].bottom = "NOPE".into();
    assert!(bad.validate().is_err());
}
