//! ALDER plugin system (design: `docs/src/plugins/design.md`).
//!
//! This crate reads a plugin folder, checks it against the plugin schema and rules, and hashes
//! its content. Expressions are stored as text here; the expression language arrives in a later
//! step, so checks and tests are validated structurally, not yet evaluated.

pub mod load;
pub mod model;
pub mod scaffold;
pub mod validate;

pub use load::{load_dir, Plugin};
pub use validate::{validate, Issue, Severity};

/// Plugin API major version this build of ALDER understands.
pub const PLUGIN_API: &str = "1";
