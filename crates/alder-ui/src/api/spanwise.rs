//! `GET /api/spanwise`: wing shear, bending moment and torque along the semi-span for every critical
//! case of the open project, computed by `alder_core::wing` (the same numbers as `alder loads`).

use alder_core::contract::{CertBasis, Contract, MassGroup, Severity, SurfaceKind};
use alder_core::wing::{Resultant, WingLoads};
use serde_json::{json, Value};
use std::path::Path;

pub(crate) fn read_contract(path: &Path) -> Result<Contract, String> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "Cannot read the project file: {e}. Check that it still exists, then reload this page."
        )
    })?;
    let parsed = if path.extension().is_some_and(|e| e == "json") {
        Contract::from_json_str(&text)
    } else {
        Contract::from_toml_str(&text)
    };
    parsed.map_err(|e| format!("{e}. Fix the project file and reload this page."))
}

fn issue_json(i: &alder_core::contract::Issue) -> Value {
    json!({
        "severity": if i.severity == Severity::Error { "error" } else { "warning" },
        "path": i.path, "message": i.message, "action": i.action,
    })
}

fn kn(x: f64) -> f64 {
    x / 1000.0
}

fn series(stations: &[Resultant], f: impl Fn(&Resultant) -> f64) -> Vec<f64> {
    stations.iter().map(|r| kn(f(r))).collect()
}

fn root_json(r: &Resultant) -> Value {
    json!({
        "shear_kn": kn(r.shear_n), "mx_knm": kn(r.mx_nm), "my_knm": kn(r.my_nm),
        "bending_knm": kn(r.bending_nm), "torsion_knm": kn(r.torsion_nm),
    })
}

/// Engines and gear legs off the centreline, as semi-span fractions, for the plot markers.
fn markers(c: &Contract) -> Vec<Value> {
    let Some(wing) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing) else {
        return Vec::new();
    };
    let half = wing.span_m / 2.0;
    if half <= 0.0 {
        return Vec::new();
    }
    let mut out: Vec<Value> = Vec::new();
    let mut push = |name: &str, kind: &str, y: f64| {
        let eta = y.abs() / half;
        if y.abs() > 1e-6 && eta <= 1.0 && !out.iter().any(|m| m["kind"] == kind && m["eta"] == eta)
        {
            out.push(json!({"name": name, "kind": kind, "eta": eta}));
        }
    };
    for i in c
        .mass
        .items
        .iter()
        .filter(|i| i.group == MassGroup::Propulsion)
    {
        push(&i.name, "engine", i.position_m[1]);
    }
    if let Some(g) = &c.gear {
        for l in &g.legs {
            push(&l.name, "gear", l.position_m[1]);
        }
    }
    out
}

fn payload(c: &Contract, project: &str, w: &WingLoads, vn_issues: &[Value]) -> Value {
    let span_m = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .map_or(0.0, |s| s.span_m);
    let sectional = c.aero.as_ref().is_some_and(|a| {
        a.sectional
            .iter()
            .any(|d| c.surfaces.iter().any(|s| s.name == d.surface))
    });
    // One entry per case and side; the left wing has its own where its loads differ.
    let cases: Vec<Value> = w
        .cases
        .iter()
        .flat_map(|k| {
            k.sides()
                .zip(k.side_components())
                .enumerate()
                .map(move |(i, ((label, stations), parts))| (k, i, label, stations, parts))
        })
        .map(|(k, i, label, stations, parts)| {
            json!({
                "label": label, "condition": k.condition, "point": k.point, "clause": k.clause,
                "v_eas_ms": k.v_eas_ms, "n": k.n, "mass_kg": k.mass_kg,
                "side": if i == 0 { "right" } else { "left" },
                "root": root_json(&stations[0]),
                "components": parts.iter().map(|m| {
                    let mut v = root_json(&m.root);
                    v["name"] = json!(m.name);
                    v
                }).collect::<Vec<_>>(),
                "shear_kn": series(stations, |r| r.shear_n),
                "bending_knm": series(stations, |r| r.bending_nm),
                "torsion_knm": series(stations, |r| r.torsion_nm),
            })
        })
        .collect();
    let mut issues: Vec<Value> = vn_issues.to_vec();
    issues.extend(w.issues.iter().map(issue_json));
    json!({
        "project": project, "surface": w.surface, "span_m": span_m,
        "ultimate_factor": w.ultimate_factor,
        "source": if sectional {
            "sectional"
        } else if w.weissinger {
            "weissinger"
        } else {
            "schrenk"
        },
        "eta": w.eta,
        "cases": cases,
        "extremes": w.extremes.iter().map(|e| json!({
            "quantity": e.quantity, "limit_value": e.value, "case": e.case})).collect::<Vec<_>>(),
        "envelope": {
            "shear_max_kn": series(&w.envelope_max, |r| r.shear_n),
            "shear_min_kn": series(&w.envelope_min, |r| r.shear_n),
            "bending_max_knm": series(&w.envelope_max, |r| r.bending_nm),
            "bending_min_knm": series(&w.envelope_min, |r| r.bending_nm),
            "torsion_max_knm": series(&w.envelope_max, |r| r.torsion_nm),
            "torsion_min_knm": series(&w.envelope_min, |r| r.torsion_nm),
        },
        "markers": markers(c),
        "assumptions": w.assumptions,
        "issues": issues,
    })
}

/// The data for the spanwise screen. `Err` is a message that names the problem and the next step.
pub fn spanwise(contract_path: Option<&Path>, query: &str) -> Result<Value, String> {
    let path = contract_path.ok_or(
        "No project is open. Start 'alder ui <contract.toml>' or open a project from the Welcome screen.",
    )?;
    let mut c = read_contract(path)?;
    let invalid: Vec<_> = alder_core::contract::validate(&c);
    if invalid.iter().any(|i| i.severity == Severity::Error) {
        let first = invalid
            .iter()
            .find(|i| i.severity == Severity::Error)
            .expect("an error");
        return Err(format!(
            "The project has errors, so loads cannot be computed: {}: {} {}",
            first.path, first.message, first.action
        ));
    }
    let mut issues: Vec<Value> = alder_plugin::runtime::apply_factors(&mut c, path)
        .iter()
        .map(issue_json)
        .collect();
    let vn = match c.aircraft.cert_basis {
        CertBasis::Plugin => alder_plugin::runtime::compute_vn(&c, path),
        CertBasis::None => match crate::api::limits::parse_or_message(query)? {
            Some(l) => l.vn(&c),
            None => {
                return Ok(json!({
                    "state": "needs_limits",
                    "message": "This project has no certification basis, so no regulation supplies the limits. Choose them on the Load cases screen (your own values or MIL-A-8861B(AS) Table I) and the spanwise loads appear here.",
                }))
            }
        },
        _ => alder_core::vn::compute(&c),
    }
    .map_err(|i| first_error(&i))?;
    issues.extend(vn.issues.iter().map(issue_json));
    let w = alder_core::wing::compute(&c, &vn).map_err(|i| first_error(&i))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(payload(&c, &name, &w, &issues))
}

fn first_error(i: &[alder_core::contract::Issue]) -> String {
    i.first().map_or("Wing loads failed.".to_string(), |i| {
        format!("{}: {} {}", i.path, i.message, i.action)
    })
}
