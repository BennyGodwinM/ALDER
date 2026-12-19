//! ALDER plugin system (design: `docs/src/plugins/design.md`).
//!
//! This crate reads a plugin folder, checks it against the plugin schema and rules, and hashes
//! its content. Expressions (`expr`) are parsed, unit-checked and evaluated, so golden tests run.

pub mod approve;
pub mod compute;
pub mod expr;
pub mod load;
pub mod model;
pub mod package;
pub mod runtime;
pub mod scaffold;
pub mod sign;
pub mod units;
pub mod validate;

pub use load::{load_dir, Plugin};
pub use validate::{validate, Issue, Severity};

/// Plugin API major version this build of ALDER understands.
pub const PLUGIN_API: &str = "1";
