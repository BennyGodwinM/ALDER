//! Data contract v0: ALDER's own native input model. A user can write it by hand or generate it
//! with `alder new`; AVIDES and StokesFOAM importers are optional adapters that produce the same
//! file. ALDER never requires either tool.
//!
//! Conventions (fixed, never inferred): SI units (m, kg, N, s, rad only where a field name says
//! so; angles are degrees and named `_deg`). Body axes: x aft, y right, z up, origin at the
//! `origin` named in `[frame]`. Every number that a tool estimated rather than computed or
//! measured carries `basis = "estimated"` in the matching `[provenance]` entry.

mod types;
mod validate;

pub use types::*;
pub use validate::{validate, Issue, Severity};

/// Current schema version. Increment the minor for additive changes, the major for breaking ones.
pub const SCHEMA_VERSION: &str = "0.1";

/// Errors reading a contract file.
#[derive(Debug)]
pub enum ReadError {
    Toml(String),
    Json(String),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::Toml(e) => write!(f, "contract file is not valid TOML: {e}"),
            ReadError::Json(e) => write!(f, "contract file is not valid JSON: {e}"),
        }
    }
}

impl std::error::Error for ReadError {}

impl Contract {
    pub fn from_toml_str(s: &str) -> Result<Contract, ReadError> {
        toml::from_str(s).map_err(|e| ReadError::Toml(e.to_string()))
    }
    pub fn from_json_str(s: &str) -> Result<Contract, ReadError> {
        serde_json::from_str(s).map_err(|e| ReadError::Json(e.to_string()))
    }
    pub fn to_toml_string(&self) -> String {
        toml::to_string_pretty(self).expect("contract serialises to TOML")
    }
    pub fn to_json_string(&self) -> String {
        serde_json::to_string_pretty(self).expect("contract serialises to JSON")
    }
}

/// JSON Schema of the contract, generated from the types above. Carries the schema version as
/// `x-schema-version`. The copy in `contracts/alder-contract/schema.json` is checked against this
/// by a test, and against the interface-contracts repository in CI.
pub fn schema_json() -> String {
    let mut v = serde_json::to_value(schemars::schema_for!(Contract)).expect("schema is JSON");
    v["x-schema-version"] = SCHEMA_VERSION.into();
    serde_json::to_string_pretty(&v).expect("schema serialises") + "\n"
}
