//! Engine mount loads, 14 CFR Part 23 (legacy detailed text, Amdt 23-48).
//!
//! Read from the printed pages of the 1 Jan 2017 edition (govinfo PDF, pp. 222-223):
//! * 23.361(a)(1): takeoff torque with 75 % of the limit loads of flight condition A (23.333(d)).
//! * 23.361(a)(2): maximum continuous torque with 100 % of the condition A limit loads.
//! * 23.361(a)(3): turbopropeller installations, takeoff torque times a propeller-control factor
//!   (1.6 in the absence of a rational analysis) with 1 g level flight loads.
//! * 23.361(c): the limit torque is the mean torque times 1.25 (turbopropeller), 1.33 (five or more
//!   cylinders) or 2, 3, 4 (four, three, two cylinders).
//! * 23.363: side load factor of at least 1.33, or one third of the condition A load factor, whichever is larger,
//!   independent of other flight conditions.
//!
//! Not modelled: gyroscopic loads (23.371 needs the propeller polar inertia, which the contract
//! does not carry), turbine malfunction torques (23.361(b)), engine failure (23.367), pressurised
//! cabin and rear lift truss. Condition A is the governing point A of the full-load V-n diagram;
//! the contract carries only one power rating, so it is used for both torque conditions (conservative).

use crate::contract::{CertBasis, Contract, Issue, PropulsorKind, Severity};
use crate::units::G0;
use crate::vn::VnResult;
use std::f64::consts::PI;

#[derive(Clone, Debug, PartialEq)]
pub struct EngineCase {
    pub engine: String,
    pub label: String,
    pub clause: String,
    /// Limit torque about the propeller axis, N m (0 for the side load case).
    pub torque_nm: f64,
    /// Vertical inertia load at the engine CG, N (up positive).
    pub vertical_n: f64,
    /// Lateral inertia load at the engine CG, N.
    pub side_n: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineLoads {
    pub n_a: f64,
    pub cases: Vec<EngineCase>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn issue(sev: Severity, path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: sev,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

/// Torque multiplier of 23.361(c) for a piston engine with `cylinders` cylinders.
pub fn piston_factor(cylinders: u32) -> f64 {
    match cylinders {
        0..=2 => 4.0,
        3 => 3.0,
        4 => 2.0,
        _ => 1.33,
    }
}

pub fn compute(
    c: &Contract,
    vn: &VnResult,
    cylinders: Option<u32>,
) -> Result<EngineLoads, Vec<Issue>> {
    let part25 = c.aircraft.cert_basis == CertBasis::Far25;
    if !part25 && c.aircraft.cert_basis != CertBasis::Far23 {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "engine mount loads are implemented for far23 and far25 only",
            "Use cert_basis = \"far23\" or \"far25\".",
        )]);
    }
    let n_a = vn
        .diagrams
        .first()
        .and_then(|d| d.points.iter().find(|p| p.label == "A"))
        .map(|p| p.n)
        .unwrap_or(vn.n_pos);
    let mut issues = vec![if part25 {
        issue(
            Severity::Warning,
            "propulsion",
            "25.361(a)(3) malfunction/acceleration torques, 25.362 engine failure loads, the yaw-condition lateral factor of 25.363(a) (only its 1.33 / nA/3 minimum is applied) and 25.371 gyroscopic loads are not modelled",
            "These need engine and propeller data the contract does not carry yet (25.362 was not read for this module).",
        )
    } else {
        issue(
            Severity::Warning,
            "propulsion",
            "gyroscopic loads (23.371), turbine malfunction torque (23.361(b)) and engine failure (23.367) are not modelled",
            "These need the propeller polar inertia and engine data the contract does not carry yet.",
        )
    }];
    let mut cases = Vec::new();
    for e in &c.propulsion {
        let m = e.mass_kg;
        let w = m * G0;
        // 23.363 / 25.363: side load factor of at least 1.33 or one third of the condition A load factor.
        // Part 25 also asks for the largest lateral factor of the yaw conditions of 25.351 (not included).
        cases.push(EngineCase {
            engine: e.name.clone(),
            label: if part25 {
                "side load (lower bound)".into()
            } else {
                "side load".into()
            },
            clause: if part25 { "25.363(a)" } else { "23.363" }.into(),
            torque_nm: 0.0,
            vertical_n: 0.0,
            side_n: (n_a / 3.0).max(1.33) * w,
        });
        let torque_factor = match e.kind {
            PropulsorKind::Turboprop => Some(1.25),
            PropulsorKind::Piston if part25 => {
                issues.push(issue(
                    Severity::Warning,
                    "propulsion",
                    format!("no torque case for piston engine '{}': 25.361 gives no piston torque factor", e.name),
                    "Use far23 for piston installations, or supply the limit torque from the engine manufacturer.",
                ));
                None
            }
            PropulsorKind::Turbofan | PropulsorKind::Turbojet if part25 => {
                issues.push(issue(
                    Severity::Warning,
                    "propulsion",
                    format!("no torque case for turbine engine '{}': 25.361(a)(2)(ii) takes the maximum accelerating torque, which the contract does not carry", e.name),
                    "Add the engine's maximum accelerating torque (not in the contract yet).",
                ));
                None
            }
            PropulsorKind::Piston => {
                let cyl = cylinders.unwrap_or_else(|| {
                    issues.push(issue(
                        Severity::Warning,
                        "propulsion.cylinders",
                        format!(
                            "cylinder count of '{}' not given; 4 cylinders (factor 2) assumed",
                            e.name
                        ),
                        "Pass --cylinders <n> (23.361(c)(2), (3)).",
                    ));
                    4
                });
                Some(piston_factor(cyl))
            }
            _ => None,
        };
        let (Some(f), Some(p), Some(rpm)) = (torque_factor, e.power_w, e.rpm) else {
            issues.push(issue(
                Severity::Warning,
                "propulsion",
                format!(
                    "no torque case for '{}': needs a piston or turboprop kind with power_w and rpm",
                    e.name
                ),
                "Add power_w and rpm to the propulsor.",
            ));
            continue;
        };
        let mean = p / (2.0 * PI * rpm / 60.0);
        let limit = mean * f;
        cases.push(EngineCase {
            engine: e.name.clone(),
            label: "takeoff torque with 75% of condition A".into(),
            clause: if part25 {
                "25.361(a)(1)(i), (a)(2)(i)"
            } else {
                "23.361(a)(1), (c)"
            }
            .into(),
            torque_nm: limit,
            vertical_n: 0.75 * n_a * w,
            side_n: 0.0,
        });
        cases.push(EngineCase {
            engine: e.name.clone(),
            label: "maximum continuous torque with condition A".into(),
            clause: if part25 {
                "25.361(a)(1)(ii), (a)(2)(i)"
            } else {
                "23.361(a)(2), (c)"
            }
            .into(),
            torque_nm: limit,
            vertical_n: n_a * w,
            side_n: 0.0,
        });
        if e.kind == PropulsorKind::Turboprop {
            cases.push(EngineCase {
                engine: e.name.clone(),
                label: "takeoff torque with propeller control factor, 1 g".into(),
                clause: if part25 {
                    "25.361(a)(1)(iii)"
                } else {
                    "23.361(a)(3)"
                }
                .into(),
                torque_nm: if part25 { limit * 1.6 } else { mean * 1.6 },
                vertical_n: w,
                side_n: 0.0,
            });
        }
    }
    if cases.is_empty() {
        let mut errs = issues;
        errs.push(if c.propulsion.is_empty() {
            issue(
                Severity::Error,
                "propulsion",
                "no engines",
                "Add [[propulsion]] entries.",
            )
        } else {
            issue(
                Severity::Error,
                "propulsion",
                "no engine mount case could be computed for the engines given",
                "See the warnings above for what each engine needs.",
            )
        });
        return Err(errs);
    }
    Ok(EngineLoads {
        n_a,
        cases,
        assumptions: vec![
            "Mean torque = power / angular speed from power_w and rpm; the contract has one power rating, used for takeoff and maximum continuous (conservative).".to_string(),
            "Engine inertia loads act at the engine CG with the engine mass from the contract.".to_string(),
            "Loads are limit loads.".to_string(),
        ],
        issues,
    })
}

pub fn to_json(e: &EngineLoads) -> String {
    use serde_json::json;
    let v = json!({
        "n_a": e.n_a, "assumptions": e.assumptions,
        "issues": e.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "cases": e.cases.iter().map(|k| json!({
            "engine": k.engine, "label": k.label, "clause": k.clause,
            "torque_nm": k.torque_nm, "vertical_n": k.vertical_n, "side_n": k.side_n})).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piston_torque_factors_23_361_c() {
        assert_eq!(piston_factor(6), 1.33);
        assert_eq!(piston_factor(5), 1.33);
        assert_eq!(piston_factor(4), 2.0);
        assert_eq!(piston_factor(3), 3.0);
        assert_eq!(piston_factor(2), 4.0);
    }
}
