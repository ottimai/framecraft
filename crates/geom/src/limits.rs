//! Caps on every number FrameCraft accepts from a file, a catalog or a command. They are far
//! beyond any real window and keep allocations, loops and drawings bounded.

/// The longest length (style size, bar length, cut) in millimetres: 50 m.
pub const MAX_LENGTH_MM: f64 = 50_000.0;
/// The smallest outer width or height of a style, in millimetres.
pub const MIN_STYLE_MM: f64 = 100.0;
/// The most pieces of one position, or one line of a list.
pub const MAX_QTY: u32 = 100_000;
/// How deep splits may nest inside one style.
pub const MAX_SPLIT_DEPTH: usize = 12;
/// The most parts one split may have.
pub const MAX_SPLIT_PARTS: usize = 32;
/// The most positions in one job.
pub const MAX_POSITIONS: usize = 10_000;
/// The most items of one kind (profiles, accessories, glass, colours) in one catalog.
pub const MAX_CATALOG_ITEMS: usize = 100_000;
/// The largest price or rate in the catalog's currency.
pub const MAX_PRICE: f64 = 1.0e9;
/// The longest text field (names, descriptions, notes), in bytes.
pub const MAX_TEXT: usize = 64 * 1024;
/// The largest file FrameCraft reads (jobs, catalogs, archives), in bytes: 512 MiB.
pub const MAX_FILE_BYTES: u64 = 512 * 1024 * 1024;
