//! `SHAPES.DAT` records built by hand, with invented codes.

use framecraft_catalog::Role;

use super::*;

/// One record: `code`, `form` and `uses`, the bytes nothing reads filled with `fill` (the real
/// files leave whatever the program's memory held there).
fn record(code: &str, form: u16, uses: &[u16], fill: u8) -> Vec<u8> {
    let mut r = vec![fill; HEAD];
    r[..code.len()].copy_from_slice(code.as_bytes());
    r[code.len()] = 0;
    r[NAME..NAME + 2].copy_from_slice(&form.to_le_bytes());
    r[NAME + 2..NAME + 4].copy_from_slice(&(uses.len() as u16).to_le_bytes());
    for u in uses {
        r.extend_from_slice(&u.to_le_bytes());
    }
    r
}

fn set(uses: &[u32]) -> BTreeSet<u32> {
    uses.iter().copied().collect()
}

#[test]
fn records_of_one_two_and_three_uses_are_read() {
    let mut b = record("TS7001", 1, &[8050], 0xcd);
    b.extend(record("TS7002", 0, &[8090, 8170], 0x00));
    b.extend(record("TS7003", 2, &[8060, 8070, 8550], 0xff));
    b.extend(record("TS7004", 3, &[], 0x41));
    let t = shapes_dat(&b);
    assert_eq!(t.note, None);
    assert_eq!(t.records.len(), 4);
    assert_eq!(t.records[0], ShapeRecord { code: "TS7001".into(), form: 1, uses: set(&[8050]) });
    assert_eq!(t.records[1].uses, set(&[8090, 8170]));
    assert_eq!(t.records[2].uses, set(&[8060, 8070, 8550]));
    assert_eq!((t.records[3].form, t.records[3].uses.len()), (3, 0));
}

#[test]
fn the_use_codes_name_the_role_the_archive_import_gives() {
    let role = |uses: &[u16]| shapes_dat(&record("P", 0, uses, 0)).records[0].role();
    assert_eq!(role(&[8050]), Some(Role::Frame));
    assert_eq!(role(&[8090, 8170]), Some(Role::Sash));
    assert_eq!(role(&[8060, 8070, 8550]), Some(Role::Mullion));
    assert_eq!(role(&[8070]), Some(Role::Transom));
    assert_eq!(role(&[8120, 8110]), Some(Role::BottomRail));
    assert_eq!(role(&[8130]), Some(Role::Threshold));
    assert_eq!(role(&[8180]), Some(Role::Bead));
    // A frame that is also listed as a sash is a frame, as in the archive import.
    assert_eq!(role(&[8090, 8050]), Some(Role::Frame));
    // Uses FrameCraft has no role for.
    assert_eq!(role(&[8170]), None);
    assert_eq!(role(&[8240, 8470]), None);
    assert_eq!(role(&[]), None);
}

#[test]
fn a_code_is_found_in_any_case_and_the_first_record_counts() {
    let mut b = record("Ts7001", 1, &[8050], 0);
    b.extend(record("TS7001", 0, &[8090], 0));
    let t = shapes_dat(&b);
    assert_eq!(t.records.len(), 2);
    assert_eq!(t.get("ts7001").map(|r| r.uses.clone()), Some(set(&[8050])));
    assert_eq!(t.get("TS7009"), None);
}

#[test]
fn unused_fields_are_left_out() {
    let t = shapes_dat(&record("P", 0, &[0, 8050, 0], 0));
    assert_eq!(t.records[0].uses, set(&[8050]));
}

#[test]
fn a_file_cut_short_keeps_what_was_whole() {
    let mut b = record("TS7001", 1, &[8050], 0);
    let second = record("TS7002", 0, &[8090, 8170], 0);
    // Inside the second record's head, then inside its use codes.
    for cut in [10, HEAD - 1, HEAD + 1, HEAD + 3] {
        let mut c = b.clone();
        c.extend_from_slice(&second[..cut]);
        let t = shapes_dat(&c);
        assert_eq!(t.records.len(), 1, "cut at {cut}");
        let note = t.note.expect("a note");
        assert!(note.contains("read 1 records") && note.contains("from byte 67"), "{note}");
    }
    b.extend(second);
    assert_eq!(shapes_dat(&b).records.len(), 2);
}

#[test]
fn a_record_that_does_not_fit_stops_the_reading() {
    let good = record("TS7001", 1, &[8050], 0);
    // More use codes than a record may claim.
    let mut many = good.clone();
    let mut r = record("TS7002", 0, &[], 0);
    r[NAME + 2..NAME + 4].copy_from_slice(&(MAX_USES as u16 + 1).to_le_bytes());
    r.extend(vec![0u8; 2 * (MAX_USES + 1)]);
    many.extend(r);
    let t = shapes_dat(&many);
    assert_eq!(t.records.len(), 1);
    assert!(t.note.as_deref().is_some_and(|n| n.contains("too many use codes")), "{:?}", t.note);
    // No code, a code of control characters, a code that never ends.
    for (bad, why) in [(vec![0u8; HEAD], "no code"), (record("\u{1}\u{2}", 0, &[], 0), "no code"), (vec![b'A'; HEAD], "a code without its end")] {
        let mut b = good.clone();
        b.extend(bad);
        let t = shapes_dat(&b);
        assert_eq!(t.records.len(), 1);
        assert!(t.note.as_deref().is_some_and(|n| n.contains(why)), "{:?}", t.note);
    }
}

#[test]
fn the_most_use_codes_a_record_may_claim_are_read() {
    let uses: Vec<u16> = (0..MAX_USES as u16).map(|i| 8000 + i).collect();
    let t = shapes_dat(&record("P", 0, &uses, 0));
    assert_eq!(t.note, None);
    assert_eq!(t.records[0].uses.len(), MAX_USES);
}

#[test]
fn a_code_beyond_ascii_is_read_as_latin_1() {
    let mut r = vec![0u8; HEAD];
    r[..3].copy_from_slice(&[b'P', 0xc0, b'1']);
    let t = shapes_dat(&r);
    assert_eq!(t.records[0].code, "PÀ1");
}

#[test]
fn nothing_and_junk_give_no_records_and_never_panic() {
    assert_eq!(shapes_dat(&[]), ShapeTable::default());
    // Every prefix of a table, and bytes of every value, laid out to hit each branch.
    let mut b = record("TS7001", 1, &[8050], 0xcd);
    b.extend(record("TS7002", 0, &[8090, 8170], 0xcd));
    for n in 0..b.len() {
        let _ = shapes_dat(&b[..n]);
    }
    for seed in 0u32..400 {
        let mut x = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
        let junk: Vec<u8> = (0..(seed as usize % 300))
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x & 0xff) as u8
            })
            .collect();
        let t = shapes_dat(&junk);
        assert!(t.records.len() <= junk.len() / HEAD);
    }
    // A text file, a DXF's first lines.
    let t = shapes_dat(b"  0\r\nSECTION\r\n  2\r\nENTITIES\r\n  0\r\nLINE\r\n  8\r\n0\r\n 10\r\n100.0\r\n 20\r\n50.0\r\n 11\r\n170.0\r\n");
    assert!(t.records.is_empty() && t.note.is_some());
}

/// Ground truth, run by hand on a folder of supplier archives (they are not in the repository):
/// `FRAMECRAFT_SHAPES_GT=<folder> cargo test -p framecraft-format shapes_of_real_archives -- --nocapture`.
/// Every `SHAPES.DAT` of every archive is read and set against the archive's own use tables.
#[test]
fn shapes_of_real_archives_agree_with_their_use_tables() {
    use std::collections::BTreeMap;
    use std::io::Read;

    let Ok(dir) = std::env::var("FRAMECRAFT_SHAPES_GT") else { return };
    let mut archives: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("fpz")))
        .collect();
    archives.sort();
    let mut n: BTreeMap<&str, usize> = BTreeMap::new();
    let mut add = |k: &'static str, by: usize| *n.entry(k).or_default() += by;
    let mut notes = Vec::new();
    for path in &archives {
        let Ok(mut z) = zip::ZipArchive::new(std::fs::File::open(path).unwrap()) else { continue };
        add("archives", 1);
        let mut table: BTreeMap<(String, String), BTreeSet<u32>> = BTreeMap::new();
        let mut shapes = Vec::new();
        for i in 0..z.len() {
            let Ok(mut m) = z.by_index(i) else { continue };
            let name = m.name().replace('\\', "/").to_ascii_uppercase();
            let (pru, pri) = (name.ends_with(".PRU"), name.ends_with(".PRI"));
            if !(pru || pri || name.ends_with("/SHAPES.DAT")) {
                continue;
            }
            let mut b = Vec::new();
            if m.read_to_end(&mut b).is_err() {
                continue;
            }
            if !(pru || pri) {
                let series = name.rsplit('/').nth(1).unwrap_or_default().to_string();
                shapes.push((series, name, b));
                continue;
            }
            let text: String = b.iter().map(|&c| char::from(c)).collect();
            for line in text.lines() {
                let f: Vec<&str> = line.split(';').map(str::trim).collect();
                if f.len() < 3 {
                    continue;
                }
                let codes = if pru { f.get(2..3) } else { f.get(4..f.len().min(14)) }.unwrap_or_default();
                let set = table.entry((f[0].to_ascii_uppercase(), f[1].to_ascii_uppercase())).or_default();
                set.extend(codes.iter().filter_map(|c| c.parse::<u32>().ok()).filter(|&c| c != 0));
            }
        }
        for (series, name, b) in shapes {
            let t = shapes_dat(&b);
            add("files", 1);
            add("records", t.records.len());
            if let Some(note) = &t.note {
                add("files not read to the end", 1);
                notes.push(format!("{}: {name}: {note}", path.file_name().unwrap().to_string_lossy()));
            }
            let mut seen = BTreeSet::new();
            for r in &t.records {
                let code = r.code.to_ascii_uppercase();
                if !seen.insert(code.clone()) {
                    add("codes listed again", 1);
                    continue;
                }
                let Some(listed) = table.get(&(series.clone(), code)) else {
                    add("profiles the use tables do not list", 1);
                    continue;
                };
                add("profiles both list", 1);
                add(if &r.uses == listed { "  same codes" } else { "  other codes" }, 1);
                if &r.uses != listed {
                    add(if r.uses.is_subset(listed) { "    the table has more" } else { "    the file has codes the table lacks" }, 1);
                }
                add(if r.role() == crate::fpz::role_of_uses(listed) { "  same role" } else { "  other role" }, 1);
            }
        }
    }
    for (k, v) in &n {
        println!("{k:44} {v}");
    }
    for note in notes.iter().take(10) {
        println!("{note}");
    }
    let get = |k: &str| n.get(k).copied().unwrap_or(0);
    assert!(get("files") > 0, "no SHAPES.DAT in {dir}");
    assert_eq!(get("files not read to the end"), 0);
    // The file and the tables are written at different times; nearly all agree.
    assert!(get("  same role") * 1000 >= get("profiles both list") * 995);
}
