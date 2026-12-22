//! Adapters from the result of each `alder` load command to a report [`Analysis`]. An adapter only
//! reshapes what the engine returned: it computes nothing, keeps every row's clause citation in a
//! `Clause` column, and carries the engine's warnings, assumptions and limits.
//!
//! `civil` holds the Part 23 and Part 25 commands, `military` the MIL specification and JSSG-2006
//! ones.

mod civil;
mod military;
mod military2;

pub use civil::*;
pub use military::*;
pub use military2::*;

use crate::results::{Analysis, AnalysisGroup};
use alder_core::contract::Issue;

/// The engine's warnings and errors as report notes.
pub(crate) fn warnings(issues: &[Issue]) -> Vec<String> {
    issues
        .iter()
        .map(|i| format!("Warning: {}: {}. {}", i.path, i.message, i.action))
        .collect()
}

/// An analysis that was asked for but could not be computed.
pub fn not_computed(group: AnalysisGroup, title: &str, basis: &str, why: &str) -> Analysis {
    let mut a = Analysis::new(group, title, basis);
    a.not_computed = Some(why.to_string());
    a
}
