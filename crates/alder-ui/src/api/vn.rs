//! `GET /api/vn`: the V-n diagrams of the open project, computed by alder-core (or the pinned
//! plugin) exactly as `alder vn` does. Returns a `state` the screen renders: "empty" (no project),
//! "needs_limits" (cert basis `none`), or "ok". Failures come back as an error with the reasons.

use crate::service::Ctx;
use alder_core::contract::{CertBasis, Contract, Issue, Severity};
use alder_core::vn::{PointKind, VnDiagram, VnResult};
use alder_core::vn_user::UserLimits;
use serde_json::{json, Value};

fn issues_json(v: &[Issue]) -> Value {
    v.iter()
        .map(|i| {
            json!({
                "severity": if i.severity == Severity::Error { "error" } else { "warning" },
                "path": i.path, "message": i.message, "action": i.action,
            })
        })
        .collect()
}

fn failure(issues: &[Issue]) -> String {
    let errs: Vec<String> = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {}. {}", i.path, i.message, i.action))
        .collect();
    if errs.is_empty() {
        "The V-n diagram could not be computed.".into()
    } else {
        errs.join(" ")
    }
}

fn pts(v: &[(f64, f64)]) -> Value {
    v.iter().map(|p| json!([p.0, p.1])).collect()
}

fn diagram(d: &VnDiagram) -> Value {
    json!({
        "condition": d.condition, "mass_kg": d.mass_kg, "wing_loading_pa": d.wing_loading_pa,
        "vs1_eas_ms": d.vs1_eas_ms, "vs_neg_eas_ms": d.vs_neg_eas_ms,
        "envelope": pts(&d.envelope), "maneuver_upper": pts(&d.maneuver_upper),
        "maneuver_lower": pts(&d.maneuver_lower), "gust_upper": pts(&d.gust_upper),
        "gust_lower": pts(&d.gust_lower),
        "points": d.points.iter().map(|p| json!({
            "label": p.label, "kind": if p.kind == PointKind::Gust { "gust" } else { "maneuver" },
            "v_eas_ms": p.v_eas_ms, "n": p.n, "clause": p.clause, "description": p.description,
            "governs": p.governs, "altitude_m": p.altitude_m,
        })).collect::<Vec<_>>(),
    })
}

fn result_json(c: &Contract, r: &VnResult) -> Value {
    let name = |v: Value| v.as_str().unwrap_or_default().to_string();
    json!({
        "state": "ok",
        "aircraft": {
            "name": c.aircraft.name,
            "category": name(serde_json::to_value(c.aircraft.category).unwrap_or_default()),
            "cert_basis": name(serde_json::to_value(c.aircraft.cert_basis).unwrap_or_default()),
        },
        "clause_set": r.clause_set, "part": r.part,
        "n_pos": r.n_pos, "n_neg": r.n_neg, "n_at_vd_neg": r.n_at_vd_neg,
        "vc_min_eas_ms": r.vc_min_eas_ms, "vd_min_eas_ms": r.vd_min_eas_ms,
        "diagrams": r.diagrams.iter().map(diagram).collect::<Vec<_>>(),
        "assumptions": r.assumptions, "issues": issues_json(&r.issues),
    })
}

/// User limits from the query string (`n_pos`, `n_neg`, `n_vd_neg`, `ude_vc`, `ude_vd`), as the
/// load cases screen stores them. `Ok(None)`: none given. `Err`: the problem and the fix.
fn parse_limits(query: &str) -> Result<Option<UserLimits>, String> {
    let m: std::collections::BTreeMap<&str, &str> = query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .collect();
    if !m.contains_key("n_pos") && !m.contains_key("n_neg") {
        return Ok(None);
    }
    let num = |k: &str, required: bool| -> Result<Option<f64>, String> {
        match m.get(k).map(|v| v.trim()).filter(|v| !v.is_empty()) {
            None if required => Err(format!("Limit '{k}' is missing. Enter it on the Load cases screen.")),
            None => Ok(None),
            Some(v) => match v.parse::<f64>() {
                Ok(x) if x.is_finite() => Ok(Some(x)),
                _ => Err(format!("Limit '{k}' is not a number. Enter a number on the Load cases screen, for example 3.8.")),
            },
        }
    };
    Ok(Some(UserLimits {
        n_pos: num("n_pos", true)?.unwrap_or(0.0),
        n_neg: num("n_neg", true)?.unwrap_or(0.0),
        n_vd_neg: num("n_vd_neg", false)?.unwrap_or(0.0),
        ude_vc_fps: num("ude_vc", false)?,
        ude_vd_fps: num("ude_vd", false)?,
        ude_vg_fps: None,
    }))
}

/// The V-n result of the open project. `query` carries the user limits for `cert_basis = none`.
pub fn vn(ctx: &Ctx, query: &str) -> Result<Value, String> {
    let Some(path) = &ctx.contract else {
        return Ok(json!({"state": "empty"}));
    };
    let shown = path.display();
    let bytes = std::fs::read(path).map_err(|e| {
        format!("Cannot read '{shown}': {e}. Check the path and permissions, then reload.")
    })?;
    let text = String::from_utf8_lossy(&bytes);
    let parsed = if path.extension().is_some_and(|e| e == "json") {
        Contract::from_json_str(&text)
    } else {
        Contract::from_toml_str(&text)
    };
    let c = parsed.map_err(|e| format!("{e}. Fix the project file and reload."))?;
    let v = alder_core::contract::validate(&c);
    if v.iter().any(|i| i.severity == Severity::Error) {
        return Err(failure(&v));
    }
    let r = match c.aircraft.cert_basis {
        CertBasis::Plugin => alder_plugin::runtime::compute_vn(&c, path),
        CertBasis::None => match parse_limits(query)? {
            Some(l) => alder_core::vn_user::compute(&c, &l),
            None => {
                return Ok(json!({
                    "state": "needs_limits",
                    "aircraft": {"name": c.aircraft.name},
                    "message": "This project has no certification basis, so no regulation supplies the limits. Enter your limit load factors on the Load cases screen and the diagram appears here.",
                }))
            }
        },
        _ => alder_core::vn::compute(&c),
    }
    .map_err(|e| failure(&e))?;
    Ok(result_json(&c, &r))
}
