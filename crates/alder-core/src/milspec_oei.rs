//! MIL-A-8861B(AS) 3.3.3.5 one-engine-out and 3.3.3.6 engine failure: vertical-tail loads (ESTIMATE).
//!
//! Clause text read from printed page 17 of the Navy text. 3.3.3.5: a symmetric pull-out to `max(2.25, 0.5 n_z)` with
//! each engine in turn inoperative and the others at normal-rated power. 3.3.3.6: the critical engine fails suddenly;
//! the directional control is (a) held neutral until maximum sideslip, or (b) moved by a 300 lb force in 0.2 s to restore
//! the heading, starting at any critical time from the failure to the maximum sideslip.
//!
//! Model (uses only the 25.351 `[rudder]` data and the propulsor positions and thrust):
//! * Yawing moment of the failed engine `N = T |y|` (its lost thrust at its lateral position; windmilling drag, slipstream
//!   and the inertia of the failed engine are left out). `T` is the larger of `thrust_n` (or `0.8 P / V` for a propulsor with
//!   `power_w` only) and `max_continuous_thrust_n`.
//! * Rating (3.3.3.6): the other engines give normal-rated power, and take-off power at speeds up to `V_SL` (landing
//!   configuration stall speed, MIL-A-8860B 6.3.3.12). `thrust_n` / `power_w` is taken as the take-off rating and used at
//!   every speed, which bounds both.
//! * Fin arm `l` = the vertical tail's quarter of the mean chord aft of the CG, `a_d` the rudder side-force slope, `a` the fin
//!   slope. The rudder moment per deflection is `q S_v a_d l`, so the equilibrium sideslip per unit yawing moment is
//!   `k / (q S_v a_d l)` with `k = sideslip_per_deflection` (3.3.3.5: rudder holds the heading, `F = N / l`).
//! * 3.3.3.6a rudder neutral: peak sideslip `f_os k N / (q S_v a_d l)`, fin force `q S_v a f_os beta` (it does not depend on
//!   speed). 3.3.3.6b: at that moment the 300 lb deflection (`deflection_va_deg`) is added in the restoring sense, force
//!   `q S_v (a beta_peak + a_d d)`: the worst start time is taken as the instant of maximum sideslip (ALDER does not step through
//!   the other start times).
//!
//! Not modelled: automatic feathering devices, reverse thrust, rolling moment from the lost thrust and from the wing flow, and
//! the inertia reaction.
//!
//! The sideslip method is checked against NASA CR-2144 derivatives and, coarsely, one DC-3 flight test
//! (NACA TN 3088); see `docs/src/validation/engine-out.md`.

use crate::contract::{Contract, Issue, PropulsorKind, Severity, SurfaceKind};

#[derive(Clone, Debug, PartialEq)]
pub struct OeiCase {
    pub condition: String,
    pub engine: String,
    pub clause: String,
    pub label: String,
    pub v_eas_ms: f64,
    pub n: f64,
    pub yaw_moment_nm: f64,
    pub fin_force_n: f64,
}

pub struct OeiResult {
    pub cases: Vec<OeiCase>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

/// Thrust lost when this engine fails at `v` m/s: `thrust_n`, or `0.8 P / V` for a propulsor with
/// `power_w` only. `None` when neither is given.
pub(crate) fn lost_thrust_n(e: &crate::contract::Propulsor, v: f64) -> Option<f64> {
    e.thrust_n.or_else(|| e.power_w.map(|p| 0.8 * p / v))
}

pub fn compute(c: &Contract, limits: &dyn Fn(f64) -> (f64, f64)) -> Result<OeiResult, Vec<Issue>> {
    let err = |p: &str, m: &str, a: &str| {
        vec![Issue {
            severity: Severity::Error,
            path: p.into(),
            message: m.into(),
            action: a.into(),
        }]
    };
    let vt = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Vtail)
        .ok_or_else(|| {
            err(
                "surfaces",
                "no vertical tail",
                "Add the vertical tail to [[surfaces]].",
            )
        })?;
    let r = c.rudder.as_ref().ok_or_else(|| {
        err(
            "rudder",
            "engine-out loads need [rudder] data",
            "Add [rudder] (side-force slope, sideslip per deflection).",
        )
    })?;
    let va = c.speeds.va_eas_ms.ok_or_else(|| {
        err(
            "speeds.va_eas_ms",
            "engine-out loads need va_eas_ms",
            "Give VA in [speeds].",
        )
    })?;
    let engines: Vec<_> = c
        .propulsion
        .iter()
        .filter(|p| p.kind != PropulsorKind::Apu && p.position_m[1].abs() > 1e-6)
        .collect();
    if engines.is_empty() {
        return Err(err(
            "propulsion",
            "no propulsor off the centreline: no yawing moment from an engine failure",
            "Give the engines' lateral positions in [[propulsion]].",
        ));
    }
    let rho0 = crate::atmosphere::RHO0;
    let a_fin = r
        .cl_alpha_per_rad
        .unwrap_or_else(|| crate::tail::helmbold_slope(vt.span_m * vt.span_m / vt.area_m2));
    let z = r.yaw_damping_ratio.unwrap_or(0.0);
    let f_os = 1.0 + (-std::f64::consts::PI * z / (1.0 - z * z).sqrt()).exp();
    let ad = r.cl_delta_per_rad;
    let d300 = r
        .deflection_va_deg
        .unwrap_or(r.max_deflection_deg)
        .min(r.max_deflection_deg)
        .to_radians();
    let mut issues = Vec::new();
    let mut cases = Vec::new();
    // The clauses run from the one-engine-out minimum take-off speed. VMC, when given below VA, is taken for it:
    // a propeller's lost thrust (0.8 P / V) and so its yawing moment are largest at the lowest speed.
    let vmc = c.speeds.vmc_eas_ms.filter(|v| *v > 0.0 && *v < va);
    let speeds: Vec<(&str, f64)> = vmc
        .map(|v| ("VMC", v))
        .into_iter()
        .chain([("VA", va), ("VC", c.speeds.vc_eas_ms)])
        .collect();
    if vmc.is_none() && engines.iter().any(|e| e.thrust_n.is_none()) {
        issues.push(Issue {
            severity: Severity::Warning,
            path: "speeds.vmc_eas_ms".into(),
            message: "power-only engines: the lost thrust grows below VA, and no speed below VA is run (3.3.3.5 and 3.3.3.6 start at the one-engine-out minimum take-off speed)".into(),
            action: "Give speeds.vmc_eas_ms (the lowest one-engine-out speed), or thrust_n for each engine.".into(),
        });
    }
    // 3.3.3.6: take-off power or thrust applies at speeds up to V_SL, the zero-thrust stall speed in the
    // landing configuration (MIL-A-8860B 6.3.3.12).
    if let (Some(v), Some(vsl)) = (vmc, c.speeds.vs0_eas_ms) {
        if v <= vsl {
            issues.push(Issue {
                severity: Severity::Warning,
                path: "propulsion".into(),
                message: format!("3.3.3.6: VMC ({v:.1} m/s) is not above vs0 ({vsl:.1} m/s), where the other engines give take-off power or thrust; ALDER takes thrust_n or power_w as that rating"),
                action: "Check that thrust_n (or power_w) is the take-off rating of each engine.".into(),
            });
        }
    }
    for cond in crate::loading::conditions(c) {
        let (n_pos, _) = limits(cond.mass_kg);
        let n_oe = 2.25_f64.max(0.5 * n_pos);
        let l = vt.root_le_m[0] + 0.25 * (vt.area_m2 / vt.span_m) - cond.cg_m[0];
        if l <= 0.1 {
            issues.push(Issue {
                severity: Severity::Error,
                path: "surfaces".into(),
                message: format!("the vertical tail is not aft of the CG in '{}'", cond.name),
                action: "Check the vertical tail position and the mass CG; x points aft.".into(),
            });
            continue;
        }
        for e in &engines {
            for &(vname, v) in &speeds {
                // 3.3.3.6: the others give normal-rated (maximum continuous) thrust, and take-off thrust
                // up to V_SL. The contract has one take-off-or-only rating; take the larger of the two.
                let rated = match (lost_thrust_n(e, v), e.max_continuous_thrust_n) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                };
                let t = match rated {
                    Some(t) => t,
                    None => {
                        issues.push(Issue {
                            severity: Severity::Warning,
                            path: format!("propulsion.{}", e.name),
                            message: "no thrust_n, max_continuous_thrust_n or power_w: this engine is skipped".into(),
                            action: "Give thrust_n (or power_w for a propeller).".into(),
                        });
                        continue;
                    }
                };
                let n_yaw = t * e.position_m[1].abs();
                let q_sv = 0.5 * rho0 * v * v * vt.area_m2;
                let beta_ss = r.sideslip_per_deflection * n_yaw / (q_sv * ad * l);
                let beta_pk = f_os * beta_ss;
                let rows = [
                    (
                        "3.3.3.5",
                        format!("one engine out, {vname}, rudder holds heading, n = {n_oe:.2}"),
                        n_oe,
                        n_yaw / l,
                    ),
                    (
                        "3.3.3.6a",
                        format!("engine failure, {vname}, rudder neutral, max sideslip"),
                        1.0,
                        q_sv * a_fin * beta_pk,
                    ),
                    (
                        "3.3.3.6b",
                        format!("engine failure, {vname}, 300 lb restoring rudder at max sideslip"),
                        1.0,
                        q_sv * (a_fin * beta_pk + ad * d300),
                    ),
                ];
                for (cl, label, n, f) in rows {
                    cases.push(OeiCase {
                        condition: cond.name.clone(),
                        engine: e.name.clone(),
                        clause: format!("MIL-A-8861B(AS) {cl}"),
                        label,
                        v_eas_ms: v,
                        n,
                        yaw_moment_nm: n_yaw,
                        fin_force_n: f,
                    });
                }
            }
        }
    }
    let assumptions = vec![format!(
        "MIL-A-8861B(AS) 3.3.3.5 and 3.3.3.6 (ESTIMATE): the failed engine's lost thrust at its lateral position is the yawing moment (windmilling drag, slipstream, automatic feathering and reverse thrust not modelled); fin arm = quarter of the fin mean chord aft of the CG; sideslip per unit yawing moment from your `sideslip_per_deflection` and rudder slope; overswing factor {f_os:.2} ({}); fin slope {a_fin:.2} per rad; 300 lb deflection = `deflection_va_deg`; the 3.3.3.6b restoring input is taken at the instant of maximum sideslip only. Thrust is the larger of `thrust_n` (or 0.8 P / V for power-only propulsion) and `max_continuous_thrust_n`. 3.3.3.6 asks for normal-rated power from the other engines, and take-off power up to V_SL: ALDER takes `thrust_n` or `power_w` as the take-off rating and uses it at every speed, which is conservative above V_SL. The symmetric pull-out of 3.3.3.5 is n = max(2.25, 0.5 n_z); its wing loads lie inside the Table I envelope and are not repeated.",
        if r.yaw_damping_ratio.is_some() { "from the damping ratio" } else { "undamped, conservative" }
    )];
    Ok(OeiResult {
        cases,
        assumptions,
        issues,
    })
}
