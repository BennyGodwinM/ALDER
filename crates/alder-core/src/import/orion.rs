//! ORION importer (ORION was called StokesFOAM; exports from before the rename still import). Maps a `orion-to-alder` exchange (v0.1, `contracts/orion-to-alder/`) into
//! `aero.sectional` of an existing contract. The contract must already hold the surface the loads
//! belong to (the CFD export carries no geometry), so this importer adds to a contract rather than
//! creating one.
//!
//! Conversion: `cl_c_over_cref = n' / (q c_ref)` with `q = rho V^2 / 2` and `n'` the normal force
//! per metre of span from the export. `at_cl` is the whole-aircraft CL of the case. The
//! pitching-moment distribution is not mapped: the contract's `cm_c4` needs the local chord, which
//! only the contract's surface geometry has, so it stays empty and a note says so.

use super::{Draft, ImportError};
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

pub const EXCHANGE_VERSION: &str = "0.1";

/// Old name of the producer tool (ORION was called StokesFOAM). Still accepted in `producer.tool`.
pub const LEGACY_TOOL: &str = "StokesFOAM";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Export {
    pub schema_version: String,
    pub producer: Producer,
    pub case: Case,
    pub frame: Frame,
    pub reference: Reference,
    #[serde(default)]
    pub forces: Vec<Force>,
    #[serde(default)]
    pub coefficients: Option<Coefficients>,
    #[serde(default)]
    pub sectional_loads: Vec<Sectional>,
    pub provenance: Vec<Prov>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Producer {
    pub tool: String,
    pub tool_version: String,
    pub openfoam_flavour: String,
    pub openfoam_version: String,
    #[serde(default)]
    pub git_commit: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub name: String,
    pub solver: String,
    pub result_time: f64,
    #[serde(default)]
    pub converged: Option<bool>,
    #[serde(default)]
    pub alpha_deg: Option<f64>,
    #[serde(default)]
    pub mach: Option<f64>,
    #[serde(default)]
    pub cell_count: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub lift_dir: [f64; 3],
    pub drag_dir: [f64; 3],
    pub pitch_axis: [f64; 3],
    pub centre_of_rotation_m: [f64; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub area_m2: f64,
    pub length_m: f64,
    pub speed_ms: f64,
    pub density_kgm3: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Force {
    pub patch: String,
    pub force_pressure_n: [f64; 3],
    pub force_viscous_n: [f64; 3],
    pub moment_pressure_nm: [f64; 3],
    pub moment_viscous_nm: [f64; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Coefficients {
    pub cl: f64,
    pub cd: f64,
    pub cm_pitch: f64,
    #[serde(default)]
    pub cs: Option<f64>,
    #[serde(default)]
    pub cm_roll: Option<f64>,
    #[serde(default)]
    pub cm_yaw: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sectional {
    pub surface: String,
    pub eta: Vec<f64>,
    pub normal_force_per_span_n_m: Vec<f64>,
    pub moment_per_span_nm_m: Vec<f64>,
    pub axis_frac_chord: f64,
    pub integrated_normal_force_n: f64,
    pub integration_tolerance: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Prov {
    pub covers: String,
    pub basis: String,
    #[serde(default)]
    pub source_file: Option<String>,
    #[serde(default)]
    pub source_file_sha256: Option<String>,
}

impl Export {
    pub fn from_json_str(s: &str) -> Result<Export, ImportError> {
        serde_json::from_str(s)
            .map_err(|e| ImportError::Read(format!("not a valid ORION export: {e}")))
    }
    pub fn from_toml_str(s: &str) -> Result<Export, ImportError> {
        crate::input::check_toml(s).map_err(ImportError::Read)?;
        toml::from_str(s).map_err(|e| ImportError::Read(format!("not a valid ORION export: {e}")))
    }
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn bad(m: impl Into<String>) -> ImportError {
    ImportError::Invalid(m.into())
}

/// Add the export's sectional loads to `base` (a contract table). `base` is not modified on error.
pub fn import(ex: &Export, base: &Table) -> Result<Draft, ImportError> {
    if ex.schema_version.split('.').next() != EXCHANGE_VERSION.split('.').next() {
        return Err(bad(format!(
            "export schema_version {} is not readable by this ALDER (reads {EXCHANGE_VERSION}). Update ALDER or re-export.",
            ex.schema_version
        )));
    }
    // "StokesFOAM" is ORION's old name; exports written before the rename stay readable.
    if ex.producer.tool != "ORION" && ex.producer.tool != LEGACY_TOOL {
        return Err(bad(format!(
            "producer.tool is \"{}\", expected \"ORION\" (or \"{LEGACY_TOOL}\", its old name)",
            ex.producer.tool
        )));
    }
    let r = &ex.reference;
    for (n, v) in [
        ("area_m2", r.area_m2),
        ("length_m", r.length_m),
        ("speed_ms", r.speed_ms),
        ("density_kgm3", r.density_kgm3),
    ] {
        if !(v.is_finite() && v > 0.0) {
            return Err(bad(format!(
                "reference.{n} must be a positive number, got {v}"
            )));
        }
    }
    let mut dirs = [ex.frame.lift_dir, ex.frame.drag_dir, ex.frame.pitch_axis];
    for (n, d) in ["lift_dir", "drag_dir", "pitch_axis"]
        .iter()
        .zip(dirs.iter_mut())
    {
        let m = norm(*d);
        if !m.is_finite() || m < 1e-9 {
            return Err(bad(format!(
                "frame.{n} is a zero or non-finite vector. Fix the export."
            )));
        }
        *d = [d[0] / m, d[1] / m, d[2] / m];
    }
    let mut notes = Vec::new();
    if ex.case.converged == Some(false) {
        notes.push("ORION reports this case as NOT converged: the imported loads are marked `estimated` in provenance. Do not use them for a design load.".into());
    } else if ex.case.converged.is_none() {
        notes.push("The export does not say whether the case converged; check the ORION trust checks before relying on it.".into());
    }
    if ex.sectional_loads.is_empty() {
        return Err(bad("the export has no sectional_loads (ORION requirement ADV-27 is not built yet), so there is nothing to put in aero.sectional. Coefficients alone are not mapped: the contract holds lift-curve slope and drag polar, not single-point CL/CD."));
    }
    let aero = base
        .get("aero")
        .and_then(Value::as_table)
        .ok_or_else(|| bad("the contract has no [aero] table. Add aero.cl_max_clean and aero.cl_alpha_per_rad first (by hand or from AVIDES)."))?;
    let surfaces = base
        .get("surfaces")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let q = 0.5 * r.density_kgm3 * r.speed_ms * r.speed_ms;
    let total = ex.forces.iter().find(|f| f.patch == "__total__");
    let lift_total = total.map(|f| {
        let s = [0, 1, 2].map(|i| f.force_pressure_n[i] + f.force_viscous_n[i]);
        dot(s, dirs[0])
    });
    let at_cl = match (&ex.coefficients, lift_total) {
        (Some(c), _) => c.cl,
        (None, Some(l)) => l / (q * r.area_m2),
        _ => return Err(bad(
            "the export has neither coefficients nor a __total__ force, so the case CL is unknown",
        )),
    };
    if let (Some(c), Some(l)) = (&ex.coefficients, lift_total) {
        let cl_f = l / (q * r.area_m2);
        if (cl_f - c.cl).abs() > 0.02 * c.cl.abs().max(0.05) {
            notes.push(format!("CL from the coefficient file ({:.4}) and from the __total__ force ({cl_f:.4}) differ by more than 2 %: check the reference area and directions in the export.", c.cl));
        }
    }

    let mut out = base.clone();
    let mut list: Vec<Value> = Vec::new();
    for s in &ex.sectional_loads {
        let surf = surfaces
            .iter()
            .find(|x| x.get("name").and_then(Value::as_str) == Some(&s.surface))
            .ok_or_else(|| {
                let names: Vec<_> = surfaces.iter().filter_map(|x| x.get("name").and_then(Value::as_str)).collect();
                bad(format!("sectional_loads surface '{}' is not a surface in the contract (has: {}). Rename one to match.", s.surface, names.join(", ")))
            })?;
        let n = s.eta.len();
        if n < 2 || s.normal_force_per_span_n_m.len() != n || s.moment_per_span_nm_m.len() != n {
            return Err(bad(format!("sectional_loads '{}': eta, normal_force_per_span_n_m and moment_per_span_nm_m need the same length, at least 2", s.surface)));
        }
        if s.eta.windows(2).any(|w| w[1] <= w[0]) || s.eta.iter().any(|e| !(0.0..=1.0).contains(e))
        {
            return Err(bad(format!(
                "sectional_loads '{}': eta must be strictly increasing within 0..1",
                s.surface
            )));
        }
        if s.eta
            .iter()
            .chain(&s.normal_force_per_span_n_m)
            .chain(&s.moment_per_span_nm_m)
            .any(|v| !v.is_finite())
        {
            return Err(bad(format!(
                "sectional_loads '{}' has a non-finite value",
                s.surface
            )));
        }
        // Cross-check the stated integral against the distribution and the contract's span.
        let semi = surf
            .get("span_m")
            .and_then(Value::as_float)
            .map(|b| b / 2.0);
        match semi {
            Some(semi) => {
                let half: f64 = s.eta.windows(2).zip(s.normal_force_per_span_n_m.windows(2)).map(|(e, f)| (e[1] - e[0]) * semi * 0.5 * (f[0] + f[1])).sum();
                let both = 2.0 * half;
                let rel = (both - s.integrated_normal_force_n).abs() / s.integrated_normal_force_n.abs().max(1e-9);
                if rel > 0.02 {
                    notes.push(format!("'{}': integrating the distribution over the contract span gives {:.0} N (both sides) but the export states {:.0} N ({:.1} % apart). Check span, stations covering root to tip, and symmetry.", s.surface, both, s.integrated_normal_force_n, rel * 100.0));
                }
            }
            None => notes.push(format!("'{}' has no span_m in the contract yet, so the integral could not be cross-checked.", s.surface)),
        }
        if (s.axis_frac_chord - 0.25).abs() > 1e-9
            || s.moment_per_span_nm_m.iter().any(|m| *m != 0.0)
        {
            notes.push(format!("'{}': the moment distribution is not mapped (cm_c4 needs the local chord). Normal force only.", s.surface));
        }
        let mut d = Table::new();
        d.insert("surface".into(), Value::String(s.surface.clone()));
        d.insert(
            "source".into(),
            Value::String(format!(
                "ORION {} case '{}' t={}",
                ex.producer.tool_version, ex.case.name, ex.case.result_time
            )),
        );
        d.insert("at_cl".into(), Value::Float(at_cl));
        d.insert(
            "eta".into(),
            Value::Array(s.eta.iter().map(|v| Value::Float(*v)).collect()),
        );
        d.insert(
            "cl_c_over_cref".into(),
            Value::Array(
                s.normal_force_per_span_n_m
                    .iter()
                    .map(|f| Value::Float(f / (q * r.length_m)))
                    .collect(),
            ),
        );
        list.push(Value::Table(d));
    }
    let mut a = aero.clone();
    // Replace distributions for the same surface, keep the rest.
    let mut kept: Vec<Value> = a
        .get("sectional")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|old| !list.iter().any(|n| n.get("surface") == old.get("surface")))
        .collect();
    kept.extend(list);
    a.insert("sectional".into(), Value::Array(kept));
    out.insert("aero".into(), Value::Table(a));

    let basis = if ex.case.converged == Some(true) {
        "computed"
    } else {
        "estimated"
    };
    let mut e = Table::new();
    e.insert("covers".into(), Value::String("aero.sectional".into()));
    e.insert(
        "tool".into(),
        Value::String(format!(
            "ORION ({} {})",
            ex.producer.openfoam_flavour, ex.producer.openfoam_version
        )),
    );
    e.insert(
        "tool_version".into(),
        Value::String(ex.producer.tool_version.clone()),
    );
    if let Some(c) = &ex.producer.git_commit {
        e.insert("git_commit".into(), Value::String(c.clone()));
    }
    if let Some(h) = ex
        .provenance
        .iter()
        .find(|p| p.covers == "sectional_loads")
        .and_then(|p| p.source_file_sha256.clone())
    {
        e.insert("source_file_sha256".into(), Value::String(h));
    }
    e.insert("basis".into(), Value::String(basis.into()));
    match out.get_mut("provenance") {
        Some(Value::Array(a)) => a.push(Value::Table(e)),
        _ => {
            out.insert("provenance".into(), Value::Array(vec![Value::Table(e)]));
        }
    }
    Ok(Draft {
        gaps: super::find_gaps(&out),
        table: out,
        notes,
    })
}
