//! The bundled synthetic catalog (`data/catalogs/demo70.toml`).

use crate::{Catalog, CatalogError};

/// The TOML of the bundled Demo 70 catalog.
pub const DEMO70_TOML: &str = include_str!("../../../data/catalogs/demo70.toml");

/// The bundled Demo 70 catalog: one invented aluminium casement series, so FrameCraft works
/// without supplier data.
pub fn demo70() -> Result<Catalog, CatalogError> {
    Catalog::from_toml(DEMO70_TOML)
}
