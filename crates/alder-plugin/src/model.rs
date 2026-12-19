//! Plugin manifest and data file types.

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub plugin: PluginInfo,
    #[serde(default)]
    pub provenance: Provenance,
    #[serde(default)]
    pub content: Content,
    /// Tier 3 sandboxed WebAssembly modules (`[[compute]]`).
    #[serde(default)]
    pub compute: Vec<ComputeDecl>,
}

/// A sandboxed WebAssembly function declared in the manifest. ABI: the module exports
/// `memory`, `alloc(len: i32) -> i32` and `compute(ptr: i32, len: i32) -> i64`; the result is
/// `(out_ptr << 32) | out_len`. It reads UTF-8 JSON `{"inputs": {name: number}}` and writes JSON
/// `{"outputs": {id: number}}`, all in SI base units. It imports nothing.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ComputeDecl {
    pub id: String,
    /// Path of the `.wasm` file, relative to the plugin folder.
    pub module: String,
    /// Path of the source the module was built from (kept so it can be audited).
    pub source: Option<String>,
    pub clause: String,
    pub cite: String,
    /// Names from the aircraft inputs or the plugin's parameters, passed to the module.
    pub inputs: Vec<String>,
    pub outputs: Vec<ComputeOutput>,
    /// Instruction budget per call (default 5 000 000, at most 100 000 000).
    pub fuel: Option<u64>,
    /// Linear memory cap in KiB (default 4096, at most 65536).
    pub memory_kib: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ComputeOutput {
    pub id: String,
    pub unit: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PluginInfo {
    /// Reverse-DNS id, e.g. `com.example.str-001`.
    pub id: String,
    pub name: String,
    /// Semver of the plugin content.
    pub version: String,
    /// Plugin API major version the plugin was written for.
    pub alder_plugin_api: String,
    /// Contract versions the plugin understands, e.g. `>=0.10`.
    pub requires_contract: String,
    pub license: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub source_documents: Vec<String>,
}

/// Relative paths of the data files, per kind.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Content {
    #[serde(default)]
    pub standards: Vec<String>,
    #[serde(default)]
    pub parameters: Vec<String>,
    #[serde(default)]
    pub factors: Vec<String>,
    #[serde(default)]
    pub envelopes: Vec<String>,
    #[serde(default)]
    pub loadcases: Vec<String>,
    #[serde(default)]
    pub checks: Vec<String>,
    #[serde(default)]
    pub tests: Vec<String>,
}

impl Content {
    /// Every listed file with its kind, in a fixed order.
    pub fn files(&self) -> Vec<(&'static str, &str)> {
        let mut v = Vec::new();
        for (k, l) in [
            ("standards", &self.standards),
            ("parameters", &self.parameters),
            ("factors", &self.factors),
            ("envelopes", &self.envelopes),
            ("loadcases", &self.loadcases),
            ("checks", &self.checks),
            ("tests", &self.tests),
        ] {
            v.extend(l.iter().map(|p| (k, p.as_str())));
        }
        v
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StandardFile {
    pub standard: Option<Standard>,
    #[serde(default)]
    pub clause: Vec<Clause>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Standard {
    pub id: String,
    pub title: String,
    pub issuer: String,
    pub revision: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Clause {
    pub id: String,
    pub title: String,
    pub cite: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ParameterFile {
    #[serde(default)]
    pub parameter: Vec<Parameter>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub id: String,
    pub unit: String,
    pub default: f64,
    pub range: [f64; 2],
    pub clause: String,
    pub cite: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FactorFile {
    #[serde(default)]
    pub factor: Vec<Factor>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Factor {
    pub id: String,
    pub value: f64,
    pub applies_to: String,
    pub clause: String,
    pub cite: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EnvelopeFile {
    #[serde(default)]
    pub envelope: Vec<Envelope>,
}

/// Limits are expression text (a number or a formula of parameters and aircraft inputs).
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub id: String,
    pub clause: String,
    pub cite: String,
    pub n_pos: String,
    pub n_neg: String,
    pub n_vd_neg: String,
    pub ude_vc_fps: Option<String>,
    pub ude_vd_fps: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LoadCaseFile {
    #[serde(default)]
    pub loadcase: Vec<LoadCase>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LoadCase {
    pub id: String,
    pub name: String,
    pub clause: String,
    pub cite: String,
    /// `envelope.<id>:<point>`.
    pub point: String,
    pub outputs: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CheckFile {
    #[serde(default)]
    pub check: Vec<Check>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub id: String,
    pub clause: String,
    pub cite: String,
    pub expr: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TestFile {
    #[serde(default)]
    pub test: Vec<Test>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Test {
    pub check: String,
    pub inputs: std::collections::BTreeMap<String, f64>,
    /// `pass` or `fail`.
    pub expect: String,
}
