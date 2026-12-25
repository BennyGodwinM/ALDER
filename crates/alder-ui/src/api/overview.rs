//! Data for the project overview screen (`GET /api/overview`). Everything comes from the open
//! contract file through alder-core: the validator, the loading conditions and the V-n result.
//! Nothing here is a placeholder; when no contract is open the answer says so.

use alder_core::contract::{validate, CertBasis, Contract, Severity};
use alder_core::{loading, vn};
use serde_json::{json, Value};
use std::path::Path;

fn read(path: &Path) -> Result<Contract, String> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "Cannot read '{}': {e}. Check the path and permissions.",
            path.display()
        )
    })?;
    let parsed = if path.extension().is_some_and(|e| e == "json") {
        Contract::from_json_str(&text)
    } else {
        Contract::from_toml_str(&text)
    };
    parsed.map_err(|e| format!("{e}. Fix the file, then reload this page."))
}

fn issue_json(i: &alder_core::contract::Issue) -> Value {
    json!({
        "severity": if i.severity == Severity::Error { "error" } else { "warning" },
        "path": i.path, "message": i.message, "action": i.action,
    })
}

/// Report files written next to the contract by `alder report` (html, pdf or results json).
fn report_files(contract: &Path) -> Vec<String> {
    let dir = contract.parent().unwrap_or(Path::new("."));
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<String> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| {
            n.starts_with("alder_report")
                && (n.ends_with(".html") || n.ends_with(".pdf") || n.ends_with(".json"))
        })
        .collect();
    v.sort();
    v
}

/// Last commits that touched the contract file (empty when it is not in a git repository).
fn git_activity(path: &Path) -> Vec<Value> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let Some(name) = path.file_name() else {
        return Vec::new();
    };
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["log", "-5", "--format=%ct%x09%s", "--"])
        .arg(name)
        .output();
    let Ok(o) = out else { return Vec::new() };
    if !o.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter_map(|(t, m)| Some(json!({"unix": t.parse::<u64>().ok()?, "message": m})))
        .collect()
}

fn modified(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

/// The overview of the open project, or `{"state":"none"}` / `{"state":"error",...}`.
pub fn overview(ctx: &crate::service::Ctx) -> Value {
    let contract = ctx.contract.as_ref();
    let Some(path) = contract else {
        return json!({"state": "none"});
    };
    let file = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let c = match read(path) {
        Ok(c) => c,
        Err(message) => return json!({"state": "error", "file": file, "message": message}),
    };
    let issues = validate(&c);
    let errors = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .count();
    let warnings = issues.len() - errors;

    let conditions = loading::conditions(&c);
    let derived: Vec<Value> = conditions
        .iter()
        .map(|k| json!({"name": k.name, "mass_kg": k.mass_kg}))
        .collect();

    let vn_json = if errors > 0 {
        json!({"state": "blocked", "message": format!("{errors} contract error{} must be fixed first.", if errors == 1 { "" } else { "s" })})
    } else {
        // a plugin contract takes its envelope from the plugin, as the other screens do
        let r = if c.aircraft.cert_basis == CertBasis::Plugin {
            alder_plugin::runtime::compute_vn(&c, path)
        } else {
            vn::compute(&c)
        };
        match r {
            Ok(r) => {
                let n_issues = r
                    .issues
                    .iter()
                    .filter(|i| i.severity == Severity::Error)
                    .count();
                json!({
                    "state": "computed", "clause_set": r.clause_set, "part": r.part,
                    "diagrams": r.diagrams.len(), "n_pos": r.n_pos, "n_neg": r.n_neg,
                    "vc_min_eas_ms": r.vc_min_eas_ms, "vd_min_eas_ms": r.vd_min_eas_ms,
                    "errors": n_issues,
                })
            }
            Err(e) => json!({
                "state": "not_computed",
                "message": e.first().map(|i| format!("{}: {} {}", i.path, i.message, i.action)).unwrap_or_default(),
            }),
        }
    };

    let mut sources: Vec<Value> = vec![json!({"name": "Native contract", "detail": "in use"})];
    for tool in ["AVIDES", "ORION"] {
        let covers: Vec<&str> = c
            .provenance
            .iter()
            .filter(|p| p.tool.to_ascii_uppercase().contains(tool))
            .map(|p| p.covers.as_str())
            .collect();
        sources.push(json!({"name": format!("{tool} import"), "detail": if covers.is_empty() { "none".to_string() } else { covers.join(", ") }}));
    }

    let loads = match super::cases_api::cases(ctx, "") {
        Ok(v) if v["state"] == "ok" => {
            // a left-wing row is the other side of a case, not another case
            let computed = v["cases"].as_array().map_or(0, |a| {
                a.iter()
                    .filter(|r| {
                        !r["label"]
                            .as_str()
                            .is_some_and(|l| l.ends_with(" (left wing)"))
                    })
                    .count()
            });
            let staged = v["staged"].as_array().map_or(0, |a| a.len());
            json!({"state": "ok", "computed": computed, "staged": staged})
        }
        Ok(v) => json!({"state": v["state"]}),
        Err(e) => json!({"state": "error", "message": e}),
    };
    let reports = report_files(path);
    json!({
        "state": "ok",
        "file": file,
        "aircraft": c.aircraft.name,
        "schema_version": c.schema_version,
        "supported_schema": alder_core::contract::SCHEMA_VERSION,
        "cert_basis": format!("{:?}", c.aircraft.cert_basis),
        "category": format!("{:?}", c.aircraft.category),
        "mtow_kg": c.aircraft.mtow_kg,
        "errors": errors, "warnings": warnings,
        "issues": issues.iter().map(issue_json).collect::<Vec<_>>(),
        "conditions": derived,
        "has_gear": c.gear.is_some(),
        "surfaces": c.surfaces.len(),
        "vn": vn_json,
        "loads": loads,
        "activity": git_activity(path),
        "report": {"files": reports},
        "sources": sources,
        "modified_unix": modified(path),
    })
}
