//! Run manifest: what makes a result traceable. One manifest per ALDER run, written as JSON next
//! to the results. Every result record names the clause (or formula source) it implements.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ToolVersion {
    pub name: String,
    pub version: String,
}

/// A file or argument the run read besides the contract.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ExtraInput {
    pub name: String,
    pub sha256: String,
}

/// A plugin whose requirements a run used. Plugin content is declared by its author and is not
/// verified by ALDER.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PluginRecord {
    pub id: String,
    pub version: String,
    /// Content hash (hex SHA-256) of the plugin as loaded.
    pub sha256: String,
    /// Standard(s) the plugin declares, e.g. `EX-STR-001 rev A`.
    pub standard: String,
    pub source_documents: Vec<String>,
    pub license: String,
    /// `unsigned` until plugin signing exists.
    pub trust: String,
    /// Factors the plugin declares, with what the run did with each.
    #[serde(default)]
    pub factors: Vec<PluginFactorRecord>,
    /// Checks the plugin declares, with their result in this run.
    #[serde(default)]
    pub checks: Vec<PluginCheckRecord>,
    /// WebAssembly compute modules the run executed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub compute: Vec<PluginComputeRecord>,
}

/// One run of a plugin's WebAssembly compute module. The plugin hash covers the module bytes.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PluginComputeRecord {
    pub id: String,
    /// Path of the module inside the plugin folder.
    pub module: String,
    pub clause: String,
    pub cite: String,
    /// (name, value in SI base units, unit)
    pub inputs: Vec<(String, f64, String)>,
    /// (output id, value in the declared unit, unit)
    pub outputs: Vec<(String, f64, String)>,
}

/// A factor a plugin declares. Declared by the plugin author, not verified by ALDER.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PluginFactorRecord {
    pub id: String,
    pub value: f64,
    pub applies_to: String,
    pub clause: String,
    pub cite: String,
    /// What the run did with it: `applied: ...` or `recorded: ...`.
    pub status: String,
}

crate::cite_fields! {
    ResultRecord { source, verification }
}

/// A plugin check and its result in this run.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PluginCheckRecord {
    pub id: String,
    pub clause: String,
    /// `pass`, `fail` or `not evaluated`.
    pub result: String,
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
    /// Other input files of the run (analyses file, envelope tables, program records).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_inputs: Vec<ExtraInput>,
    pub tools: Vec<ToolVersion>,
    #[serde(default)]
    pub plugins: Vec<PluginRecord>,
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
            extra_inputs: Vec::new(),
            tools: Vec::new(),
            plugins: Vec::new(),
            results: Vec::new(),
        }
    }
    pub fn to_json_string(&self) -> String {
        serde_json::to_string_pretty(self).expect("manifest serialises")
    }
}
