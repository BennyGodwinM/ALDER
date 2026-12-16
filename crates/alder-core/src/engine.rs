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
//! * 23.371(a): gyroscopic, inertial and aerodynamic loads at maximum continuous rpm, under either
//!   (1) the conditions of 23.351 and 23.423 or (2) all possible combinations of a yaw velocity of
//!   2.5 rad/s, a pitch velocity of 1.0 rad/s, a normal load factor of 2.5 and maximum continuous thrust
//!   (printed p. 223). The gyroscopic moment is the cross product of the angular velocity of the
//!   airframe and the propeller angular momentum (polar inertia times angular speed): a pitch rate
//!   gives a yawing moment and a yaw rate a pitching moment, each of size `Ip * omega * rate`.
//!   Needs the contract 0.7 fields `prop_polar_inertia_kgm2`, `max_continuous_rpm` (and `rotation_sense`
//!   for the sign).
//!
//! Not modelled: the propeller aerodynamic loads and maximum continuous thrust of 23.371, the
//! aerobatic combined-rate and commuter gust additions of 23.371(b), (c), turbine malfunction
//! torques (23.361(b)), engine failure (23.367), pressurised cabin and rear lift truss. Condition A is the governing point A of the full-load V-n diagram;
//! the contract carries only one power rating, so it is used for both torque conditions (conservative).

use crate::contract::{
    Category, CertBasis, Contract, Issue, Propulsor, PropulsorKind, RotationSense, Severity,
};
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

/// One gyroscopic condition of 23.371 for one engine, limit loads on the engine mount.
#[derive(Clone, Debug, PartialEq)]
pub struct GyroCase {
    pub engine: String,
    pub label: String,
    pub clause: String,
    /// Nose-up pitch velocity, rad/s (the magnitude is used; the largest load takes either sign).
    pub pitch_rate_rad_s: f64,
    /// Yaw velocity magnitude, rad/s.
    pub yaw_rate_rad_s: f64,
    /// Normal load factor applied to the engine mass.
    pub load_factor: f64,
    /// Vertical inertia load at the engine CG, N (n times the engine weight).
    pub vertical_n: f64,
    /// Propeller angular momentum `Ip * omega`, kg m2/s.
    pub angular_momentum_nms: f64,
    /// Magnitude of the pitching moment caused by the yaw velocity, N m.
    pub pitching_moment_nm: f64,
    /// Magnitude of the yawing moment caused by the pitch velocity, N m.
    pub yawing_moment_nm: f64,
    /// Square root of the sum of the squares of the two moments, N m.
    pub resultant_nm: f64,
    /// Signed moment on the mount about the body y axis (right; positive nose-up) for a nose-right yaw
    /// velocity; `None` without `rotation_sense`. A nose-left yaw velocity reverses it.
    pub pitching_moment_signed_nm: Option<f64>,
    /// Signed moment on the mount about the body z axis (up; positive nose-left) for a nose-up pitch
    /// velocity; `None` without `rotation_sense`. A nose-down pitch velocity reverses it.
    pub yawing_moment_signed_nm: Option<f64>,
}

/// Gyroscopic moments on the engine mount for a propeller of polar inertia `ip` (kg m2) turning at
/// `rpm`, with a pitch rate `q` (nose-up positive) and a yaw rate `r` (nose-right positive), both in
/// rad/s. Body axes x aft, y right, z up. Returns (moment about y, moment about z) in N m, the
/// moment the propeller exerts on the mount: `-(w x H)` with `H = s * Ip * Omega` along the x axis,
/// `s = -1` for clockwise seen from behind (the angular momentum vector points forward) and `+1`
/// for counterclockwise.
pub fn gyro_signed_moments(ip: f64, rpm: f64, sense: RotationSense, q: f64, r: f64) -> (f64, f64) {
    let hx = match sense {
        RotationSense::Clockwise => -1.0,
        RotationSense::Counterclockwise => 1.0,
    } * ip
        * (2.0 * PI * rpm / 60.0);
    // w = (0, q, -r); w x H = (0, w_z Hx, -w_y Hx); the mount feels the reaction.
    // `+ 0.0` turns a negative zero into zero.
    (r * hx + 0.0, q * hx + 0.0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineLoads {
    pub n_a: f64,
    pub cases: Vec<EngineCase>,
    pub gyro: Vec<GyroCase>,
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
            "turbine malfunction torque (23.361(b)) and engine failure (23.367) are not modelled",
            "These need engine data the contract does not carry yet.",
        )
    }];
    if !part25 {
        let extra = match c.aircraft.category {
            Category::GaAerobatic => {
                "; the aerobatic combined yaw and pitch velocity loads of 23.371(b) are not modelled"
            }
            Category::Commuter => "; the gust conditions of 23.371(c) are not modelled",
            _ => "",
        };
        issues.push(issue(
            Severity::Warning,
            "propulsion",
            format!("23.371 gyroscopic moments only: the propeller aerodynamic loads and the maximum continuous thrust of 23.371(a) are not modelled{extra}"),
            "Add the propeller normal force and thrust loads from the propeller manufacturer to the engine mount design.",
        ));
    }
    // Speed of condition A (sea level, so TAS = EAS) for the pull-up pitch rate of 23.371(a)(1).
    let v_a = vn
        .diagrams
        .first()
        .and_then(|d| d.points.iter().find(|p| p.label == "A"))
        .map(|p| p.v_eas_ms);
    let mut gyro = Vec::new();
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
        if !part25 && e.kind.drives_propeller() {
            gyro_cases(e, n_a, v_a, &mut gyro, &mut issues);
        }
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
        gyro,
        assumptions: vec![
            "Mean torque = power / angular speed from power_w and rpm; the contract has one power rating, used for takeoff and maximum continuous (conservative).".to_string(),
            "Engine inertia loads act at the engine CG with the engine mass from the contract.".to_string(),
            "Loads are limit loads.".to_string(),
            "Gyroscopic moment = polar inertia x angular speed at maximum continuous rpm x pitch or yaw rate; the moment on the mount is that of the propeller reacting the airframe rotation. Pitch rate nose-up positive, yaw rate nose-right positive, body axes x aft, y right, z up.".to_string(),
        ],
        issues,
    })
}

/// The 23.371(a) gyroscopic conditions for one propeller-driving engine. Without the polar inertia
/// or the maximum continuous rpm nothing is computed and a warning says why.
fn gyro_cases(
    e: &Propulsor,
    n_a: f64,
    v_a: Option<f64>,
    out: &mut Vec<GyroCase>,
    issues: &mut Vec<Issue>,
) {
    let (Some(ip), Some(rpm)) = (e.prop_polar_inertia_kgm2, e.max_continuous_rpm) else {
        issues.push(issue(
            Severity::Warning,
            "propulsion",
            format!(
                "no 23.371 gyroscopic case for '{}': needs prop_polar_inertia_kgm2 and max_continuous_rpm",
                e.name
            ),
            "Add both to the propulsor (contract 0.7).",
        ));
        return;
    };
    let w = e.mass_kg * G0;
    let h = ip * 2.0 * PI * rpm / 60.0;
    // (label, clause, pitch rate, yaw rate, load factor)
    let mut conds: Vec<(&str, &str, f64, f64, f64)> = vec![(
        "yaw 2.5 rad/s, pitch 1.0 rad/s, n = 2.5",
        "23.371(a)(2)",
        1.0,
        2.5,
        2.5,
    )];
    if let Some(v) = v_a.filter(|v| *v > 0.0) {
        // 23.371(a)(1) points to 23.351 and 23.423. 23.423 gives pitch accelerations, not rates, and
        // 23.441(a) lets the yaw velocity be zero, so the rate is ALDER's reading: the steady pull-up
        // rate at condition A, q = g (n - 1) / V (flagged).
        conds.insert(
            0,
            (
                "pull-up at condition A, rate g(n-1)/VA (estimate)",
                "23.371(a)(1)",
                G0 * (n_a - 1.0) / v,
                0.0,
                n_a,
            ),
        );
        let msg = "23.371(a)(1): 23.351 and 23.423 do not state angular velocities; the pitch velocity is the steady pull-up rate g (n - 1) / VA at condition A (sea level) and the yaw velocity is taken as zero (23.441(a))";
        if !issues.iter().any(|i| i.message == msg) {
            issues.push(issue(
                Severity::Warning,
                "propulsion",
                msg,
                "Use the 23.371(a)(2) rows unless the certification basis agrees a rate; they are larger.",
            ));
        }
    }
    for (label, clause, q, r, n) in conds {
        let signed = e
            .rotation_sense
            .map(|s| gyro_signed_moments(ip, rpm, s, q, r));
        out.push(GyroCase {
            engine: e.name.clone(),
            label: label.into(),
            clause: clause.into(),
            pitch_rate_rad_s: q,
            yaw_rate_rad_s: r,
            load_factor: n,
            vertical_n: n * w,
            angular_momentum_nms: h,
            pitching_moment_nm: h * r,
            yawing_moment_nm: h * q,
            resultant_nm: h * (q * q + r * r).sqrt(),
            pitching_moment_signed_nm: signed.map(|m| m.0),
            yawing_moment_signed_nm: signed.map(|m| m.1),
        });
    }
}

pub fn to_json(e: &EngineLoads) -> String {
    use serde_json::json;
    let v = json!({
        "n_a": e.n_a, "assumptions": e.assumptions,
        "gyro": e.gyro.iter().map(|g| json!({
            "engine": g.engine, "label": g.label, "clause": g.clause,
            "pitch_rate_rad_s": g.pitch_rate_rad_s, "yaw_rate_rad_s": g.yaw_rate_rad_s,
            "load_factor": g.load_factor, "vertical_n": g.vertical_n,
            "angular_momentum_nms": g.angular_momentum_nms,
            "pitching_moment_nm": g.pitching_moment_nm, "yawing_moment_nm": g.yawing_moment_nm,
            "resultant_nm": g.resultant_nm,
            "pitching_moment_signed_nm": g.pitching_moment_signed_nm,
            "yawing_moment_signed_nm": g.yawing_moment_signed_nm})).collect::<Vec<_>>(),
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
