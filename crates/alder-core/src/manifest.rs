//! Run manifest: what makes a result traceable. One manifest per ALDER run, written as JSON next
//! to the results. Every result record names the clause (or formula source) it implements.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ToolVersion {
    pub name: String,
    pub version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ResultRecord {
    /// Stable id, e.g. "vn.maneuver.pos".
    pub id: String,
    /// Regulation paragraph with amendment, or a textbook equation with edition and page.
    pub source: String,
    /// True when any input to this result is estimated or digitised.
    pub uses_estimated_inputs: bool,
    /// Note on what was and was not verified.
    #[serde(default)]
    pub verification: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RunManifest {
    pub alder_version: String,
    pub schema_version: String,
    /// SHA-256 (hex) of the exact input bytes.
    pub inputs_sha256: String,
    pub tools: Vec<ToolVersion>,
    pub results: Vec<ResultRecord>,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    d.iter().map(|b| format!("{b:02x}")).collect()
}

impl RunManifest {
    /// Start a manifest for the given input bytes (the file as read, before parsing).
    pub fn new(input_bytes: &[u8], schema_version: &str) -> RunManifest {
        RunManifest {
            alder_version: crate::VERSION.to_string(),
            schema_version: schema_version.to_string(),
            inputs_sha256: sha256_hex(input_bytes),
            tools: Vec::new(),
            results: Vec::new(),
        }
    }
    pub fn to_json_string(&self) -> String {
        serde_json::to_string_pretty(self).expect("manifest serialises")
    }
}
