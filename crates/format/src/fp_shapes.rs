//! `SHAPES.DAT`: the table the incumbent keeps beside a series' profile drawings, one record a
//! profile with its shape and its use codes.
//!
//! A supplier's archive carries the same in its use tables (`.PRU`, `.PRI`), which is where the
//! archive import takes them (see [`crate::fpz`]). A drawing folder on its own, copied from a
//! workstation or a USB stick, has only this file to say which drawing is a frame, a sash, a
//! mullion and so on: [`crate::profiles_from_dxf`] otherwise guesses that from the description.
//!
//! **Layout.** No specification of the file is public; this one was found by reading the files.
//! A record is:
//!
//! | Bytes | What |
//! |---|---|
//! | 0–40 | The profile's code, ended by a zero byte. What follows the zero is whatever the program's buffer held |
//! | 41–42 | The shape, little-endian: 0 none, 1 Z, 2 T, 3 L |
//! | 43–44 | How many use codes follow, little-endian |
//! | 45–64 | Not read (they differ between two writings of the same record) |
//! | 65– | The use codes, two bytes each, little-endian |
//!
//! **Checked against.** The 2,655 tables of 89 supplier archives (many of them later issues of
//! the same supplier's) all read to their last byte, 257,536 records. Of the 198,028 profiles
//! that both a table and its archive's use tables list, 196,508 have the same codes in both and
//! 197,217 the same role (the test `shapes_of_real_archives_agree_with_their_use_tables` counts
//! them on a folder of archives). The two are written at different times, so some differ.
//!
//! **The codes.** The incumbent's database names them (its `tipi_utilizzi` and `tipi_forma`
//! tables): 8050 frame, 8060 mullion, 8070 transom, 8080 rebate change, 8090 hinged sash, 8100
//! sliding sash, 8110 band, 8120 bottom rail, 8130 threshold, 8150 and 8160 vertical and
//! horizontal add-on, 8170 multi-purpose profile, 8180 glazing bead, 8190 compensator, 8210
//! sliding sashes' interlock, 8240 and 8250 pivot add-on (on the sash, on the frame), 8260 under
//! the bottom rail, 8270 panel bead, 8280 track, 8290 shutter box, 8300 slat, 8360 spacer, 8370
//! pressure plate, 8380 cover, 8390 door, 8400 window, 8410 open joint, 8520 component, 8540 and
//! 8550 reveal (door, frame). FrameCraft has a role for some of them ([`crate::role_of_uses`]).
//!
//! Nothing here is trusted: reading stops at the first record that does not fit, and says so.

use std::collections::BTreeSet;

use framecraft_catalog::Role;

/// The file's name; folders hold it in capitals, and it is looked for in any case.
pub const SHAPES_FILE: &str = "SHAPES.DAT";
/// The largest table read. The largest of 2,655 seen is 82 kB (about 1,200 profiles).
pub const MAX_SHAPES_BYTES: u64 = 8 * 1024 * 1024;
/// The most records read from one table.
pub const MAX_SHAPE_RECORDS: usize = 100_000;

/// A record's fixed part.
const HEAD: usize = 65;
/// The code's field, its closing zero included.
const NAME: usize = 41;
/// The most use codes a record may claim: the incumbent's database keeps ten a profile, and a
/// record with eleven was seen.
const MAX_USES: usize = 64;

/// One profile's record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeRecord {
    pub code: String,
    /// The shape number (the incumbent's `Forma`).
    pub form: u16,
    /// The use codes, zeros (unused fields) left out.
    pub uses: BTreeSet<u32>,
}

impl ShapeRecord {
    /// The role the use codes name, or `None` when none of them is a role of FrameCraft's (a
    /// band, a meeting stile's cover, a pivot sash and so on).
    pub fn role(&self) -> Option<Role> {
        crate::fpz::role_of_uses(&self.uses)
    }
}

/// What a `SHAPES.DAT` holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShapeTable {
    /// The records, in the file's order. A code may come twice: the first counts (in the one
    /// archive where two differ, the first is the one its use table agrees with).
    pub records: Vec<ShapeRecord>,
    /// Why reading stopped before the end, when it did.
    pub note: Option<String>,
}

impl ShapeTable {
    /// The (first) record of profile `code`, whatever its case.
    pub fn get(&self, code: &str) -> Option<&ShapeRecord> {
        self.records.iter().find(|r| r.code.eq_ignore_ascii_case(code))
    }
}

/// Reads a `SHAPES.DAT`. Never fails: a file that is not one gives no records and a note.
pub fn shapes_dat(bytes: &[u8]) -> ShapeTable {
    let mut table = ShapeTable::default();
    let mut at = 0usize;
    let stop = |table: &mut ShapeTable, at: usize, why: &str| {
        table.note = Some(format!("read {} records; from byte {at} on it is not a profile record ({why})", table.records.len()));
    };
    while at < bytes.len() {
        let Some(head) = bytes.get(at..at + HEAD) else {
            stop(&mut table, at, "the file ends inside one");
            break;
        };
        if table.records.len() >= MAX_SHAPE_RECORDS {
            stop(&mut table, at, "too many records");
            break;
        }
        let name = head.get(..NAME).unwrap_or_default();
        let Some(end) = name.iter().position(|&b| b == 0) else {
            stop(&mut table, at, "a code without its end");
            break;
        };
        let name = name.get(..end).unwrap_or_default();
        if name.is_empty() || name.iter().any(|&b| b < 0x20 || b == 0x7f) {
            stop(&mut table, at, "no code");
            break;
        }
        let word = |i: usize| head.get(i..i + 2).and_then(|b| <[u8; 2]>::try_from(b).ok()).map_or(0, u16::from_le_bytes);
        let (form, count) = (word(NAME), usize::from(word(NAME + 2)));
        if count > MAX_USES {
            stop(&mut table, at, "too many use codes");
            break;
        }
        let Some(codes) = bytes.get(at + HEAD..at + HEAD + 2 * count) else {
            stop(&mut table, at, "the file ends inside one");
            break;
        };
        let uses = codes.as_chunks::<2>().0.iter().map(|b| u32::from(u16::from_le_bytes(*b))).filter(|&u| u != 0).collect();
        // Codes are plain ASCII in practice; a byte beyond it is read as Latin-1, as the tables are.
        let code = match std::str::from_utf8(name) {
            Ok(s) => s.to_string(),
            Err(_) => name.iter().map(|&b| char::from(b)).collect(),
        };
        table.records.push(ShapeRecord { code: code.trim().to_string(), form, uses });
        at += HEAD + 2 * count;
    }
    table
}

#[cfg(test)]
#[path = "fp_shapes_tests.rs"]
mod tests;
