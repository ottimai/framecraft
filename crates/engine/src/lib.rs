//! The FrameCraft engine.
//!
//! Every user-visible action is a command with a stable id (`position.add`, `style.addMullion`,
//! `calc.calculate`, `export.pdf`…) taking JSON params. The egui UI, the CLI and the control
//! channel all go through [`Session::execute`], so everything is scriptable and every edit is one
//! undo step. A session holds the open jobs, each with the catalog its codes refer to, and the
//! loaded catalogs; [`catalog`] mirrors the incumbent's menus for the parity count.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
// Tests make and inspect files directly; shipped code goes through `file_access` (clippy.toml).
#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod automation {
    pub mod batch;
    pub mod file_access;
    pub mod params;
}
pub mod catalog;
pub mod cmd;
mod error;
pub mod guard;
pub mod library;
mod session;

pub use automation::{batch, file_access, params};
pub use cmd::{CommandSpec, ParamDoc, all_commands, find_command, needs_params, param_docs, param_names, refuse_unknown_params};
pub(crate) use error::refused;
pub use error::{EngineError, Result, bad};
pub use session::{Doc, DocState, History, HistoryEntry, MAX_CATALOGS, MAX_DOCS, Selection, Session, UNDO_LIMIT, UiRequest, demo_catalog};

#[cfg(test)]
mod database_tests;
#[cfg(test)]
mod dxf_profiles_tests;
#[cfg(test)]
mod library_tests;
#[cfg(test)]
mod offer_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod view3d_tests;
