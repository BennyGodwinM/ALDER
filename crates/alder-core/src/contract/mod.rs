//! Data contract v0: ALDER's own native input model. A user can write it by hand or generate it
//! with `alder new`; AVIDES and StokesFOAM importers are optional adapters that produce the same
//! file. ALDER never requires either tool.
//!
//! Conventions (fixed, never inferred): SI units (m, kg, N, s, rad only where a field name says
//! so; angles are degrees and named `_deg`). Body axes: x aft, y right, z up, origin at the
//! `origin` named in `[frame]`. Every number that a tool estimated rather than computed or
//! measured carries `basis = "estimated"` in the matching `[provenance]` entry.

mod plausibility;
mod types;
mod validate;

pub use types::*;
pub use validate::{factor_of_safety, validate, Issue, Severity};

/// Current schema version. Increment the minor for additive changes, the major for breaking ones.
pub const SCHEMA_VERSION: &str = "0.48";

/// Errors reading a contract file.
#[derive(Debug)]
pub enum ReadError {
    Toml(String),
    Json(String),
    /// The file parses as TOML or JSON, but a field is missing, unknown or of the wrong kind.
    Fields(String),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::Toml(e) => write!(f, "contract file is not valid TOML: {e}"),
            ReadError::Json(e) => write!(f, "contract file is not valid JSON: {e}"),
            ReadError::Fields(e) => {
                write!(f, "contract file has a missing or wrong field: {e}")
            }
        }
    }
}

impl std::error::Error for ReadError {}

/// Commented starter file written by `alder new`.
pub const TEMPLATE: &str = include_str!("template.toml");

impl Contract {
    /// JSON Schema (draft 2020-12) of the contract, generated from the Rust types so they cannot
    /// drift, with the schema version attached as `x-schema-version`. No trailing newline.
    /// `alder schema` prints it; the copy in `contracts/alder-contract/schema.json` (that output plus
    /// one newline) is checked against it by a test and against interface-contracts in CI.
    pub fn json_schema_string() -> String {
        let mut v = serde_json::to_value(schemars::schema_for!(Contract)).expect("schema is JSON");
        v["x-schema-version"] = SCHEMA_VERSION.into();
        serde_json::to_string_pretty(&v).expect("schema serialises")
    }
    pub fn from_toml_str(s: &str) -> Result<Contract, ReadError> {
        toml::from_str(s).map_err(|e| {
            if toml::from_str::<toml::Table>(s).is_ok() {
                ReadError::Fields(e.to_string())
            } else {
                ReadError::Toml(e.to_string())
            }
        })
    }
    pub fn from_json_str(s: &str) -> Result<Contract, ReadError> {
        serde_json::from_str(s).map_err(|e| {
            if serde_json::from_str::<serde_json::Value>(s).is_ok() {
                ReadError::Fields(e.to_string())
            } else {
                ReadError::Json(e.to_string())
            }
        })
    }
    pub fn to_toml_string(&self) -> String {
        toml::to_string_pretty(self).expect("contract serialises to TOML")
    }
    pub fn to_json_string(&self) -> String {
        serde_json::to_string_pretty(self).expect("contract serialises to JSON")
    }
}

#[cfg(test)]
mod tests {
    use super::{Contract, TEMPLATE};

    #[test]
    fn a_missing_field_is_not_called_a_syntax_error() {
        let missing: String = TEMPLATE
            .lines()
            .filter(|l| !l.starts_with("mtow_kg"))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_ne!(missing, TEMPLATE);
        let e = Contract::from_toml_str(&missing).unwrap_err().to_string();
        assert!(
            e.starts_with("contract file has a missing or wrong field: "),
            "{e}"
        );
        assert!(e.contains("mtow_kg") && !e.contains("not valid"), "{e}");
        let e = Contract::from_toml_str("a = ").unwrap_err().to_string();
        assert!(e.starts_with("contract file is not valid TOML: "), "{e}");
        let e = Contract::from_json_str("{}").unwrap_err().to_string();
        assert!(
            e.starts_with("contract file has a missing or wrong field: "),
            "{e}"
        );
        let e = Contract::from_json_str("{").unwrap_err().to_string();
        assert!(e.starts_with("contract file is not valid JSON: "), "{e}");
    }
}
