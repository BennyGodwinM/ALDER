//! `GET /api/margins`: the preliminary wing, tail and fuselage box margins of safety of the open
//! project, the same numbers as `alder box`. The wing box is at the top level of the answer (empty
//! `sections` without one), the others under `tail_boxes` and `fuselage_box`. Query: the user limits of a `cert_basis = "none"` project, as the Load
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
    if c.wing_box.is_none() && c.tail_boxes.is_empty() && c.fuselage_box.is_none() {
        return Ok(json!({"state": "no_box"}));
    }
    let mut issues = alder_plugin::runtime::apply_factors(&mut c, path);
    let mut limits = None;
    let vn = match c.aircraft.cert_basis {
        CertBasis::Plugin => alder_plugin::runtime::compute_vn(&c, path),
        CertBasis::None => match crate::api::limits::parse_or_message(query)? {
            Some(l) => {
                limits = Some(l.used(&c).statement);
                l.vn(&c)
            }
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
    let wing = if c.wing_box.is_some() {
        match alder_core::wingbox::compute(&c, &w) {
            Ok(r) => Some(r),
            Err(i) => return Ok(invalid(&i)),
        }
    } else {
        None
    };
    let mut tails = Vec::new();
    let mut fuselage = None;
    if !c.tail_boxes.is_empty() || c.fuselage_box.is_some() {
        // The fuselage can be loaded without tail cases (no lateral cases then).
        let tail = match alder_core::tail::compute(&c, &vn, &w) {
            Ok(t) => Some(t),
            Err(i) if c.tail_boxes.is_empty() => {
                issues.extend(i);
                None
            }
            Err(i) => return Ok(invalid(&i)),
        };
        if let Some(t) = &tail {
            tails = match alder_core::tailbox::compute_all(&c, t, w.ultimate_factor) {
                Ok(r) => r,
                Err(i) => return Ok(invalid(&i)),
            };
        }
        if let Some(b) = &c.fuselage_box {
            fuselage = match alder_core::fuselage::compute(&c, &w, tail.as_ref())
                .and_then(|f| alder_core::fusebox::compute(&c, b, &f))
            {
                Ok(r) => Some(r),
                Err(i) => return Ok(invalid(&i)),
            };
        }
    }
    issues.extend(vn.issues.iter().cloned());
    issues.extend(w.issues.iter().cloned());
    for r in wing.iter().chain(&tails).chain(&fuselage) {
        issues.extend(r.issues.iter().cloned());
    }
    let mut v: Value = serde_json::from_str(&alder_core::wingbox::to_json_all(
        wing.as_ref(),
        &tails,
        fuselage.as_ref(),
    ))
    .map_err(|e| format!("The margins could not be read ({e}). Report this as a bug."))?;
    v["ultimate_factor"] = json!(w.ultimate_factor);
    v["state"] = json!("ok");
    if let Some(l) = limits {
        v["limits"] = json!(l);
    }
    v["cases"] = json!(w.cases.len());
    v["issues"] = json!(issues.iter().map(issue_json).collect::<Vec<_>>());
    Ok(v)
}
