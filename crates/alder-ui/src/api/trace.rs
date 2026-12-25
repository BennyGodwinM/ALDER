//! Data for the Traceability screen: the run manifest ALDER would write for the open project
//! (inputs hash, provenance, one record per result with its clause and verification note), with
//! the computed value beside each record. Everything is computed from the contract by alder-core
//! and alder-report; nothing here is stored or invented.

use alder_core::contract::{Basis, CertBasis, Contract};
use alder_core::manifest::{sha256_hex, RunManifest};
use serde_json::{json, Value};
use std::collections::HashMap;

fn basis(b: &Basis) -> &'static str {
    match b {
        Basis::Computed => "computed",
        Basis::Measured => "measured",
        Basis::Estimated => "estimated",
        Basis::Digitised => "digitised",
    }
}

fn issues(v: &[alder_core::contract::Issue]) -> Vec<String> {
    v.iter()
        .map(|i| format!("{} {}", i.message, i.action))
        .collect()
}

/// Split a source string such as "23.337(a) [FAR 23]; Schrenk (NACA TM 948, 1940)" into clauses.
fn clauses(source: &str) -> Vec<String> {
    source
        .split(';')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn trace(ctx: &crate::service::Ctx) -> Value {
    let Some(path) = ctx.contract.as_deref() else {
        return json!({"state": "empty", "message": "No project is open. Start the interface with 'alder ui <contract.toml>'."});
    };
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            return json!({"state": "error", "message": format!("Cannot read the project file: {e}. Check that it still exists, then reload.")})
        }
    };
    let text = match alder_core::input::text(&bytes) {
        Ok(t) => t.to_string(),
        Err(e) => {
            return json!({"state": "error", "message": format!("Cannot read the project file: {e}")})
        }
    };
    let parsed = if path.extension().is_some_and(|e| e == "json") {
        Contract::from_json_str(&text)
    } else {
        Contract::from_toml_str(&text)
    };
    let mut contract = match parsed {
        Ok(c) => c,
        Err(e) => {
            return json!({"state": "error", "message": format!("The project file is not a valid contract: {e}. Run 'alder validate' for details.")})
        }
    };
    let mut manifest = RunManifest::new(&bytes, alder_core::contract::SCHEMA_VERSION);
    let mut notes: Vec<String> = issues(&alder_plugin::runtime::apply_factors(&mut contract, path));
    let est = contract
        .provenance
        .iter()
        .any(|p| matches!(p.basis, Basis::Estimated | Basis::Digitised));
    let vn = if contract.aircraft.cert_basis == CertBasis::Plugin {
        alder_plugin::runtime::compute_vn_with_use(&contract, path).map(|(r, used)| {
            manifest.plugins.push(used.record());
            r
        })
    } else {
        alder_core::vn::compute(&contract)
    };
    let mut values: HashMap<String, (String, String)> = HashMap::new();
    let mut groups: HashMap<String, &str> = HashMap::new();
    match vn {
        Err(i) => notes.push(format!("V-n not computed: {}", issues(&i).join(" "))),
        Ok(r) => {
            for d in &r.diagrams {
                for p in d.points.iter().filter(|p| p.governs) {
                    let id = format!("vn.{}.{}", d.condition.replace(' ', "-"), p.label);
                    values.insert(
                        id.clone(),
                        (
                            format!("n = {:.2} at {:.1} m/s EAS", p.n, p.v_eas_ms),
                            "V-n".into(),
                        ),
                    );
                    groups.insert(id, "V-n");
                }
            }
            manifest
                .results
                .extend(alder_report::vn_manifest_records(&r, est));
            match alder_core::wing::compute(&contract, &r) {
                Err(i) => notes.push(format!("Wing loads not computed: {}", issues(&i).join(" "))),
                Ok(w) => {
                    for c in &w.cases {
                        let id = format!("vn.{}.{}.root", c.condition.replace(' ', "-"), c.point);
                        let text = |r: &alder_core::wing::Resultant| {
                            format!(
                                "shear {:.0} N, bending {:.0} N·m, torsion {:.0} N·m",
                                r.shear_n, r.bending_nm, r.torsion_nm
                            )
                        };
                        let mut value = text(&c.root);
                        if c.stations_left != c.stations {
                            value = format!("right wing {value}; left wing {}", text(&c.root_left));
                        }
                        values.insert(id.clone(), (value, "Wing root".into()));
                        groups.insert(id, "Wing root");
                    }
                    manifest
                        .results
                        .extend(alder_report::wing_manifest_records(&w, est));
                }
            }
        }
    }
    let results: Vec<Value> = manifest
        .results
        .iter()
        .map(|r| {
            let (value, _) = values.get(&r.id).cloned().unwrap_or_default();
            let group = groups.get(&r.id).copied().unwrap_or("Other");
            let hash = sha256_hex(
                format!(
                    "{}|{}|{}|{}|{}",
                    r.id, r.source, r.uses_estimated_inputs, r.verification, value
                )
                .as_bytes(),
            );
            json!({
                "id": r.id, "group": group, "value": value, "source": r.source,
                "clauses": clauses(&r.source), "estimated": r.uses_estimated_inputs,
                "verification": r.verification, "record_sha256": hash,
            })
        })
        .collect();
    let inputs: Vec<Value> = contract
        .provenance
        .iter()
        .map(|p| {
            json!({"covers": p.covers, "tool": p.tool, "tool_version": p.tool_version,
                   "git_commit": p.git_commit, "sha256": p.source_file_sha256, "basis": basis(&p.basis)})
        })
        .collect();
    let overrides = overrides(ctx);
    let outputs = outputs();
    json!({
        "overrides": overrides,
        "outputs": outputs,
        "state": if results.is_empty() { "no_results" } else { "ok" },
        "project": path.file_name().map(|n| n.to_string_lossy().into_owned()),
        "aircraft": contract.aircraft.name,
        "alder_version": manifest.alder_version,
        "schema_version": manifest.schema_version,
        "contract_sha256": manifest.inputs_sha256,
        "inputs": inputs,
        "results": results,
        "plugins": serde_json::to_value(&manifest.plugins).unwrap_or(Value::Null),
        "notes": notes,
        "manifest": serde_json::to_value(&manifest).unwrap_or(Value::Null),
    })
}

/// Plugin parameter overrides set in the contract, beside the plugin's default and allowed range.
fn overrides(ctx: &crate::service::Ctx) -> Vec<Value> {
    let sum = crate::service::summary(ctx);
    let mut v = Vec::new();
    for p in sum.plugins.iter().filter(|p| p.used.state == "pinned") {
        for q in &p.parameters {
            if let Some(val) = q.value {
                v.push(json!({
                    "plugin": p.id, "version": p.version, "param": q.id, "unit": q.unit,
                    "value": val, "default": q.default, "min": q.min, "max": q.max, "clause": q.clause,
                    "in_range": val >= q.min && val <= q.max,
                }));
            }
        }
    }
    v
}

/// Files written by the last export of the Report & FEA screen, hashed as they are on disk now.
fn outputs() -> Vec<Value> {
    crate::api::report::last_files()
        .iter()
        .map(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned());
            match std::fs::read(p) {
                Ok(b) => json!({"file": name, "sha256": sha256_hex(&b), "bytes": b.len(), "status": "on_disk"}),
                Err(_) => json!({"file": name, "sha256": null, "bytes": null, "status": "missing"}),
            }
        })
        .collect()
}
