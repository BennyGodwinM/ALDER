//! `GET /api/margins`: the preliminary wing box margins of safety of the open project, the same
//! numbers as `alder box`. Query: the user limits of a `cert_basis = "none"` project, as the Load
//! cases screen stores them.

use alder_core::contract::{CertBasis, Severity};
use serde_json::{json, Value};
use std::path::Path;

fn issue_json(i: &alder_core::contract::Issue) -> Value {
    json!({
        "severity": if i.severity == Severity::Error { "error" } else { "warning" },
        "path": i.path, "message": i.message, "action": i.action,
    })
}

fn invalid(issues: &[alder_core::contract::Issue]) -> Value {
    json!({"state": "invalid", "issues": issues.iter().map(issue_json).collect::<Vec<_>>()})
}

pub fn margins(contract_path: Option<&Path>, query: &str) -> Result<Value, String> {
    let Some(path) = contract_path else {
        return Ok(json!({"state": "empty"}));
    };
    let mut c = super::spanwise_api::read_contract(path)?;
    let bad = alder_core::contract::validate(&c);
    if bad.iter().any(|i| i.severity == Severity::Error) {
        return Ok(invalid(&bad));
    }
    if c.wing_box.is_none() {
        return Ok(json!({"state": "no_box"}));
    }
    let mut issues = alder_plugin::runtime::apply_factors(&mut c, path);
    let vn = match c.aircraft.cert_basis {
        CertBasis::Plugin => alder_plugin::runtime::compute_vn(&c, path),
        CertBasis::None => match super::spanwise_api::parse_limits(query)? {
            Some(l) => alder_core::vn_user::compute(&c, &l),
            None => return Ok(json!({"state": "needs_limits"})),
        },
        _ => alder_core::vn::compute(&c),
    };
    let vn = match vn {
        Ok(v) => v,
        Err(i) => return Ok(invalid(&i)),
    };
    let w = match alder_core::wing::compute(&c, &vn) {
        Ok(w) => w,
        Err(i) => return Ok(invalid(&i)),
    };
    let r = match alder_core::wingbox::compute(&c, &w) {
        Ok(r) => r,
        Err(i) => return Ok(invalid(&i)),
    };
    issues.extend(vn.issues.iter().cloned());
    issues.extend(w.issues.iter().cloned());
    issues.extend(r.issues.iter().cloned());
    let mut v: Value = serde_json::from_str(&alder_core::wingbox::to_json(&r))
        .map_err(|e| format!("The margins could not be read ({e}). Report this as a bug."))?;
    v["state"] = json!("ok");
    v["cases"] = json!(w.cases.len());
    v["issues"] = json!(issues.iter().map(issue_json).collect::<Vec<_>>());
    Ok(v)
}
