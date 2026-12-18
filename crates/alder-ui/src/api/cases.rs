//! Load cases screen data: the governing V-n points turned into wing root load cases, with the
//! clause each comes from and the root quantities each case governs. Computed with alder-core
//! (the same code as `alder loads`); nothing is mocked.

use crate::service::Ctx;
use alder_core::contract::{CertBasis, Contract, Severity};
use alder_core::vn_user::UserLimits;
use serde_json::{json, Value};

fn issues_json(i: &[alder_core::contract::Issue]) -> Vec<Value> {
    i.iter()
        .map(|x| {
            json!({
                "severity": if x.severity == Severity::Error { "error" } else { "warning" },
                "path": x.path, "message": x.message, "action": x.action,
            })
        })
        .collect()
}

/// Staged cases: computed by other `alder` commands, not by the wing root run.
fn staged(basis: CertBasis) -> Vec<Value> {
    let mut v = vec![
        (
            "Landing and ground loads",
            "alder ground",
            "Gear and airframe",
        ),
        ("Horizontal tail loads", "alder tail", "Tail surfaces"),
        ("Engine mount loads", "alder engine", "Engine mounts"),
        (
            "Control surface loads",
            "alder controls",
            "Control surfaces",
        ),
        ("Fuselage loads", "alder fuselage", "Fuselage"),
    ];
    if basis == CertBasis::Far25 {
        v.push(("Dynamic gust (25.341)", "alder gust", "Wing and fuselage"));
    }
    v.into_iter()
        .map(|(n, c, g)| json!({"name": n, "command": c, "governs": g}))
        .collect()
}

/// User limits from the query string (`n_pos`, `n_neg`, `n_vd_neg`, `ude_vc`, `ude_vd`).
/// `Ok(None)`: none given. `Err`: a map of field name to the problem and the fix.
fn parse_limits(query: &str) -> Result<Option<UserLimits>, Value> {
    let mut m = std::collections::BTreeMap::new();
    for kv in query.split('&').filter(|x| !x.is_empty()) {
        if let Some((k, v)) = kv.split_once('=') {
            m.insert(k.to_string(), v.to_string());
        }
    }
    if !m.contains_key("n_pos") && !m.contains_key("n_neg") {
        return Ok(None);
    }
    let mut errs = serde_json::Map::new();
    let mut num = |k: &str, required: bool| -> Option<f64> {
        match m.get(k).map(|v| v.trim()).filter(|v| !v.is_empty()) {
            None if required => {
                errs.insert(k.into(), json!("Enter a number."));
                None
            }
            None => None,
            Some(v) => match v.parse::<f64>() {
                Ok(x) if x.is_finite() => Some(x),
                _ => {
                    errs.insert(k.into(), json!("Enter a number, for example 3.8."));
                    None
                }
            },
        }
    };
    let n_pos = num("n_pos", true);
    let n_neg = num("n_neg", true);
    let n_vd_neg = num("n_vd_neg", false);
    let ude_vc = num("ude_vc", false);
    let ude_vd = num("ude_vd", false);
    if let Some(p) = n_pos {
        if p <= 1.0 {
            errs.insert("n_pos".into(), json!("Must exceed 1, for example 3.8."));
        }
    }
    if let Some(n) = n_neg {
        if n >= 0.0 {
            errs.insert("n_neg".into(), json!("Must be negative, for example -1.5."));
        }
    }
    if !errs.is_empty() {
        return Err(Value::Object(errs));
    }
    Ok(Some(UserLimits {
        n_pos: n_pos.unwrap_or(0.0),
        n_neg: n_neg.unwrap_or(0.0),
        n_vd_neg: n_vd_neg.unwrap_or(0.0),
        ude_vc_fps: ude_vc,
        ude_vd_fps: ude_vd,
    }))
}

/// `Ok` carries the JSON for the screen. `Err` is a message that names the fix.
pub fn cases(ctx: &Ctx, query: &str) -> Result<Value, String> {
    let Some(path) = &ctx.contract else {
        return Ok(json!({"state": "empty"}));
    };
    let text = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "Cannot read '{}': {e}. Check the file and restart 'alder ui'.",
            path.display()
        )
    })?;
    let parsed = if path.extension().is_some_and(|e| e == "json") {
        Contract::from_json_str(&text)
    } else {
        Contract::from_toml_str(&text)
    };
    let mut c = parsed.map_err(|e| format!("{e}. Fix the file and reload."))?;
    let bad = alder_core::contract::validate(&c);
    if bad.iter().any(|i| i.severity == Severity::Error) {
        return Ok(json!({"state": "invalid", "issues": issues_json(&bad)}));
    }
    let mut issues = alder_plugin::runtime::apply_factors(&mut c, path);
    let basis = c.aircraft.cert_basis;
    let vn = match basis {
        CertBasis::Plugin => alder_plugin::runtime::compute_vn(&c, path),
        CertBasis::None => match parse_limits(query) {
            Ok(Some(l)) => alder_core::vn_user::compute(&c, &l),
            Ok(None) => return Ok(json!({"state": "needs_limits"})),
            Err(fields) => return Ok(json!({"state": "needs_limits", "field_errors": fields})),
        },
        _ => alder_core::vn::compute(&c),
    };
    let vn = match vn {
        Ok(v) => v,
        Err(i) => return Ok(json!({"state": "invalid", "issues": issues_json(&i)})),
    };
    let w = match alder_core::wing::compute(&c, &vn) {
        Ok(w) => w,
        Err(i) => return Ok(json!({"state": "invalid", "issues": issues_json(&i)})),
    };
    issues.extend(vn.issues.clone());
    issues.extend(w.issues.clone());
    let rows: Vec<Value> = w
        .cases
        .iter()
        .map(|k| {
            let governs: Vec<&str> = w
                .extremes
                .iter()
                .filter(|e| e.case == k.label)
                .map(|e| e.quantity.as_str())
                .collect();
            json!({
                "label": k.label, "condition": k.condition, "point": k.point,
                "clause": k.clause, "n": k.n, "v_eas_ms": k.v_eas_ms, "mass_kg": k.mass_kg,
                "governs": governs,
                "root": {"shear_n": k.root.shear_n, "bending_nm": k.root.bending_nm,
                         "torsion_nm": k.root.torsion_nm},
            })
        })
        .collect();
    let critical: Vec<Value> = w
        .extremes
        .iter()
        .map(|e| json!({"quantity": e.quantity, "value": e.value, "case": e.case}))
        .collect();
    Ok(json!({
        "state": if rows.is_empty() { "empty" } else { "ok" },
        "category": format!("{:?}", vn.category), "clause_set": vn.clause_set,
        "cert_basis": format!("{basis:?}"), "part": vn.part,
        "surface": w.surface, "ultimate_factor": w.ultimate_factor,
        "cases": rows, "critical": critical, "staged": staged(basis),
        "assumptions": w.assumptions, "issues": issues_json(&issues),
    }))
}
