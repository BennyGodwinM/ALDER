//! `GET /api/vn`: the V-n diagrams of the open project, computed by alder-core (or the pinned
//! plugin) exactly as `alder vn` does. Returns a `state` the screen renders: "empty" (no project),
//! "needs_limits" (cert basis `none`), or "ok". Failures come back as an error with the reasons.

use crate::api::limits;
use crate::service::Ctx;
use alder_core::contract::{CertBasis, Contract, Issue, Severity};
use alder_core::vn::{PointKind, VnDiagram, VnResult};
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

/// The V-n result of the open project. `query` carries the user limits for `cert_basis = none`.
pub fn vn(ctx: &Ctx, query: &str) -> Result<Value, String> {
    let Some(path) = &ctx.contract else {
        return Ok(json!({"state": "empty"}));
    };
    let shown = path.display();
    let bytes = std::fs::read(path).map_err(|e| {
        format!("Cannot read '{shown}': {e}. Check the path and permissions, then reload.")
    })?;
    let text =
        alder_core::input::text(&bytes).map_err(|e| format!("Cannot read '{shown}': {e}"))?;
    let parsed = if path.extension().is_some_and(|e| e == "json") {
        Contract::from_json_str(text)
    } else {
        Contract::from_toml_str(text)
    };
    let c = parsed.map_err(|e| format!("{e}. Fix the project file and reload."))?;
    let v = alder_core::contract::validate(&c);
    if v.iter().any(|i| i.severity == Severity::Error) {
        return Err(failure(&v));
    }
    let r = match c.aircraft.cert_basis {
        CertBasis::Plugin => alder_plugin::runtime::compute_vn(&c, path),
        CertBasis::None => match limits::parse_or_message(query)? {
            Some(l) => l.vn(&c),
            None => {
                return Ok(json!({
                    "state": "needs_limits",
                    "aircraft": {"name": c.aircraft.name},
                    "message": "This project has no certification basis, so no regulation supplies the limits. Choose them on the Load cases screen (your own values or MIL-A-8861B(AS) Table I) and the diagram appears here.",
                }))
            }
        },
        _ => alder_core::vn::compute(&c),
    }
    .map_err(|e| failure(&e))?;
    Ok(result_json(&c, &r))
}
