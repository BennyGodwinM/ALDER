//! Unsymmetrical loads from the failure of the critical engine, 14 CFR 23.367 and 25.367, as a time
//! history of one degree of freedom in yaw. Read from the rendered printed pages of the 1 Jan 2017
//! edition: Part 23 pp. 222-223, Part 25 p. 434.
//!
//! Model (ESTIMATE):
//! * The failed engine's lost thrust and its windmilling drag, at its lateral position `y`, give the
//!   yawing moment `N(t) = |y| (T + D) min(1, t / t_d)`, with `t_d` the designer's thrust-decay time
//!   (25.367(a)(3): from test or other data).
//! * Sideslip `b` follows `b'' + 2 z w b' + w^2 b = w^2 (N / N_b - k d)`, with
//!   `N_b = q S_v a_d l / k` (from `[rudder]`: fin area `S_v`, rudder slope `a_d`, fin arm `l` to the
//!   fin quarter chord, sideslip per deflection `k`), `w^2 = N_b / Izz`, `z` the yaw damping ratio and
//!   `d` the pilot's rudder.
//! * Pilot corrective action (25.367(b), 23.367(b)): the rudder reaches the pilot-force deflection
//!   `rudder.deflection_va_deg` at the first maximum of the yawing velocity, not earlier than 2 s after
//!   the failure, and is held.
//! * Vertical-tail side force `F = q S_v (a b + a_d d)`; the largest value of the history is the load.
//!
//! Speeds: VMC (when given), VA, VC and, for the limit conditions, VD. Not modelled: roll, automatic
//! feathering other than through the drag given, sidewash, the rolling moment of the slipstream and
//! the airplane's flight-path response.

use crate::contract::{Contract, Issue, PropulsorKind, Severity, SurfaceKind};

/// Time step of the history, s.
const DT: f64 = 0.002;
/// Pilot action is not earlier than this (25.367(b)), s.
const T_PILOT_MIN: f64 = 2.0;

#[derive(Clone, Debug, PartialEq)]
pub struct FailureCase {
    pub condition: String,
    pub engine: String,
    /// "25.367(a)(1)" (limit) or "25.367(a)(2)" (ultimate), or the 23.367 equivalents.
    pub clause: String,
    /// True when the load is already ultimate (25.367(a)(2)).
    pub ultimate: bool,
    pub speed: &'static str,
    pub v_eas_ms: f64,
    /// Final yawing moment of the failed engine, N m.
    pub yaw_moment_nm: f64,
    /// Time of the pilot's action, s.
    pub pilot_time_s: f64,
    /// Largest sideslip of the history, degrees.
    pub max_sideslip_deg: f64,
    /// Largest yawing velocity of the history, rad/s.
    pub max_yaw_rate_rad_s: f64,
    /// Largest vertical-tail side force, N, and its time.
    pub fin_force_n: f64,
    pub time_s: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FailureResult {
    pub cases: Vec<FailureCase>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn issue(path: &str, message: impl Into<String>, action: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: message.into(),
        action: action.into(),
    }
}

fn push_once(issues: &mut Vec<Issue>, i: Issue) {
    if !issues.contains(&i) {
        issues.push(i);
    }
}

/// Warn once when the inertia summed from point masses is implausibly small for the span (radius of
/// gyration under 5 % of it): the accelerations and rates from it are then far too large.
pub(crate) fn small_inertia_warning(
    c: &Contract,
    cond: &crate::loading::Condition,
    field: &str,
    inertia_kgm2: f64,
    issues: &mut Vec<Issue>,
) {
    let Some(w) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing) else {
        return;
    };
    if (inertia_kgm2 / cond.mass_kg).sqrt() < 0.05 * w.span_m {
        push_once(
            issues,
            issue(
                &format!("directional.{field}"),
                "the inertia from the mass items is very small for this span (radius of gyration under 5 % of it): accelerations and rates computed from it are far too large",
                "Give [directional] ixx_kgm2 / izz_kgm2, or spread the mass items (positions, spanwise ranges).",
            ),
        );
    }
}

/// Second-order sideslip response to the failed engine and the pilot's rudder.
pub(crate) struct Yaw {
    /// Natural frequency, rad/s.
    pub omega: f64,
    pub zeta: f64,
}

/// Peak yaw rate (rad/s) after the sudden rudder input of 23.441(a)(1) / 25.351(a) at speed `name`
/// (`VA`, `VC`, `VD`): `w k d exp(-z p / sqrt(1 - z^2))`, `p = acos z`, of the second-order sideslip
/// response with no yawing forces other than the fin's. `None` without the data.
pub(crate) fn rudder_yaw_rate(
    c: &Contract,
    cond: &crate::loading::Condition,
    name: &str,
    v: f64,
) -> Option<f64> {
    let vt = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail)?;
    let r = c.rudder.as_ref()?;
    let l = crate::tail::x_ac_vertical(vt).0 - cond.cg_m[0];
    let izz = c
        .directional
        .as_ref()
        .and_then(|d| d.izz_kgm2)
        .unwrap_or_else(|| crate::tail::inertias(c, cond).1);
    if l <= 0.1 || izz <= 0.0 {
        return None;
    }
    let d = if name == "VA" {
        r.deflection_va_deg
    } else {
        r.deflection_vc_deg
    }
    .unwrap_or(r.max_deflection_deg)
    .min(r.max_deflection_deg)
    .to_radians();
    let q_sv = 0.5 * crate::atmosphere::RHO0 * v * v * vt.area_m2;
    let w = (q_sv * r.cl_delta_per_rad * l / (r.sideslip_per_deflection * izz)).sqrt();
    let z = r.yaw_damping_ratio.unwrap_or(0.0);
    let overshoot = (-z * z.acos() / (1.0 - z * z).sqrt()).exp();
    Some(w * r.sideslip_per_deflection * d * overshoot)
}

/// History of one failure: `(pilot time, max sideslip rad, max yaw rate, max |F|, time of max F)`.
/// `beta_ss` is the steady sideslip of the full yawing moment with neutral rudder, `beta_d` that of
/// the pilot's rudder alone, `force` the fin side force of a sideslip and a rudder deflection.
fn history(
    y: &Yaw,
    t_decay: f64,
    beta_ss: f64,
    beta_d: f64,
    d_rad: f64,
    force: &dyn Fn(f64, f64) -> f64,
) -> (f64, f64, f64, f64, f64) {
    let (w, z) = (y.omega, y.zeta);
    let ramp = |t: f64| {
        if t_decay > 0.0 {
            (t / t_decay).min(1.0)
        } else {
            1.0
        }
    };
    let step = |t: f64, b: f64, r: f64, rudder: f64| -> (f64, f64) {
        let f = |t: f64, b: f64, r: f64| {
            (
                r,
                w * w * (beta_ss * ramp(t) - rudder * beta_d - b) - 2.0 * z * w * r,
            )
        };
        let k1 = f(t, b, r);
        let k2 = f(t + 0.5 * DT, b + 0.5 * DT * k1.0, r + 0.5 * DT * k1.1);
        let k3 = f(t + 0.5 * DT, b + 0.5 * DT * k2.0, r + 0.5 * DT * k2.1);
        let k4 = f(t + DT, b + DT * k3.0, r + DT * k3.1);
        (
            b + DT / 6.0 * (k1.0 + 2.0 * k2.0 + 2.0 * k3.0 + k4.0),
            r + DT / 6.0 * (k1.1 + 2.0 * k2.1 + 2.0 * k3.1 + k4.1),
        )
    };
    // First maximum of the yawing velocity without pilot action.
    let period = 2.0 * std::f64::consts::PI / w;
    let (mut t, mut b, mut r, mut t_rmax) = (0.0, 0.0, 0.0, 0.0);
    while t < t_decay + period {
        let (nb, nr) = step(t, b, r, 0.0);
        if nr < r {
            break;
        }
        (b, r, t) = (nb, nr, t + DT);
        t_rmax = t;
    }
    let t_pilot = t_rmax.max(T_PILOT_MIN);
    let end = t_pilot + t_decay + 2.0 * period;
    let (mut t, mut b, mut r) = (0.0, 0.0, 0.0);
    let (mut bmax, mut rmax, mut fmax, mut tf) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    while t < end {
        let rudder = if t >= t_pilot { 1.0 } else { 0.0 };
        (b, r) = step(t, b, r, rudder);
        t += DT;
        bmax = bmax.max(b.abs());
        rmax = rmax.max(r.abs());
        let f = force(b, rudder * d_rad);
        if f.abs() > fmax {
            (fmax, tf) = (f.abs(), t);
        }
    }
    (t_pilot, bmax, rmax, fmax, tf)
}

/// The engine-failure conditions of 23.367 (turbopropeller airplanes) and 25.367.
pub fn compute(c: &Contract) -> Result<FailureResult, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c))
}

fn compute_rules(c: &Contract) -> Result<FailureResult, Vec<Issue>> {
    let err = |p: &str, m: &str, a: &str| {
        vec![Issue {
            severity: Severity::Error,
            path: p.into(),
            message: m.into(),
            action: a.into(),
        }]
    };
    let part25 = c.aircraft.cert_basis.is_part25();
    if !part25 && !c.aircraft.cert_basis.is_part23() {
        return Err(err(
            "aircraft.cert_basis",
            "23.367 and 25.367 need a Part 23 or Part 25 basis",
            "Use cert_basis = \"far23\", \"cs23\", \"far25\" or \"cs25\".",
        ));
    }
    let sec = if part25 { "25.367" } else { "23.367" };
    let engines: Vec<_> = c
        .propulsion
        .iter()
        .filter(|p| p.kind != PropulsorKind::Apu && p.position_m[1].abs() > 1e-6)
        .filter(|p| part25 || p.kind == PropulsorKind::Turboprop)
        .collect();
    if engines.is_empty() {
        return Err(err(
            "propulsion",
            &format!(
                "{sec} not computed: no {} off the centreline",
                if part25 {
                    "engine"
                } else {
                    "turbopropeller (23.367 applies to turbopropeller airplanes)"
                }
            ),
            "Give the engines' kind and lateral positions in [[propulsion]].",
        ));
    }
    let Some(vt) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail) else {
        return Err(err(
            "surfaces",
            &format!("{sec} not computed: no vertical tail"),
            "Add the vertical tail to [[surfaces]].",
        ));
    };
    let Some(r) = c.rudder.as_ref() else {
        return Err(err(
            "rudder",
            &format!("{sec} not computed: no [rudder] data"),
            "Add [rudder] (side-force slope, sideslip per deflection, pilot-force deflection).",
        ));
    };
    let Some(va) = c.speeds.va_eas_ms else {
        return Err(err(
            "speeds.va_eas_ms",
            &format!("{sec} not computed: no va_eas_ms"),
            "Give VA in [speeds].",
        ));
    };
    if engines.iter().all(|e| e.engine_failure.is_none()) {
        return Err(err(
            "propulsion.engine_failure",
            &format!("{sec} not computed: no thrust-decay and windmilling-drag data"),
            "Add [propulsion.engine_failure] (thrust_decay_s, windmill_drag_n) from engine-propeller test data.",
        ));
    }
    let mut issues = Vec::new();
    issues.extend(crate::basis::cs_not_compared(
        c,
        "propulsion",
        "The engine-failure conditions",
    ));
    if c.speeds.vmc_eas_ms.is_none() {
        issues.push(issue(
            "speeds.vmc_eas_ms",
            format!("not given: {sec} is not evaluated at VMC"),
            "Give VMC in [speeds] to include it.",
        ));
    }
    let a_fin = r
        .cl_alpha_per_rad
        .unwrap_or_else(|| crate::tail::helmbold_slope(vt.span_m * vt.span_m / vt.area_m2))
        * crate::tail::sidewash(c);
    let ad = r.cl_delta_per_rad;
    let k = r.sideslip_per_deflection;
    let zeta = r.yaw_damping_ratio.unwrap_or(0.0);
    let d_pilot = r
        .deflection_va_deg
        .unwrap_or(r.max_deflection_deg)
        .min(r.max_deflection_deg)
        .to_radians();
    let rho0 = crate::atmosphere::RHO0;
    let x_fin = crate::tail::x_ac_vertical(vt).0;
    let mut cases = Vec::new();
    for cond in crate::loading::conditions(c) {
        let l = x_fin - cond.cg_m[0];
        if l <= 0.1 {
            issues.push(issue(
                "surfaces",
                format!("the vertical tail is not aft of the CG in '{}'", cond.name),
                "Check the vertical tail position and the mass CG; x points aft.",
            ));
            continue;
        }
        let izz = c
            .directional
            .as_ref()
            .and_then(|d| d.izz_kgm2)
            .unwrap_or_else(|| crate::tail::inertias(c, &cond).1);
        if izz <= 0.0 {
            issues.push(issue(
                "mass.items",
                format!("no yaw inertia in '{}'", cond.name),
                "Give [directional] izz_kgm2 or spread the mass items.",
            ));
            continue;
        }
        small_inertia_warning(c, &cond, "izz_kgm2", izz, &mut issues);
        for e in &engines {
            let Some(f) = e.engine_failure else {
                push_once(
                    &mut issues,
                    issue(
                        &format!("propulsion.{}", e.name),
                        format!("{sec} not computed for this engine: no engine_failure data"),
                        "Add [propulsion.engine_failure].",
                    ),
                );
                continue;
            };
            if crate::milspec_oei::lost_thrust_n(e, va).is_none() {
                push_once(
                    &mut issues,
                    issue(
                        &format!("propulsion.{}", e.name),
                        format!("{sec} not computed for this engine: no thrust_n or power_w"),
                        "Give thrust_n (or power_w for a propeller).",
                    ),
                );
                continue;
            }
            let mut kinds = vec![(
                "(a)(1)",
                false,
                f.thrust_decay_s,
                f.windmill_drag_n,
                vec![
                    ("VA", va),
                    ("VC", c.speeds.vc_eas_ms),
                    ("VD", c.speeds.vd_eas_ms),
                ],
            )];
            match f.disconnect_drag_n {
                Some(d) => kinds.push((
                    "(a)(2)",
                    true,
                    f.disconnect_decay_s.unwrap_or(0.0),
                    d,
                    vec![("VA", va), ("VC", c.speeds.vc_eas_ms)],
                )),
                None => push_once(&mut issues, issue(
                    &format!("propulsion.{}", e.name),
                    format!("{sec}(a)(2) (compressor disconnection or blade loss, ultimate) not computed: no disconnect_drag_n"),
                    "Give disconnect_drag_n from the engine data.",
                )),
            }
            for (tag, ultimate, t_d, drag, mut speeds) in kinds {
                if let Some(v) = c.speeds.vmc_eas_ms {
                    speeds.insert(0, ("VMC", v));
                }
                for (name, v) in speeds {
                    let Some(thrust) = crate::milspec_oei::lost_thrust_n(e, v) else {
                        break;
                    };
                    let n_yaw = (thrust + drag) * e.position_m[1].abs();
                    // 23.321(c), 25.321(b): the fin and rudder slopes at this speed's Mach number.
                    let mach = crate::flight_effects::tail_slope_ratio(c, v).unwrap_or(1.0);
                    let q_sv = 0.5 * rho0 * v * v * vt.area_m2 * mach;
                    let n_beta = q_sv * ad * l / k;
                    let yaw = Yaw {
                        omega: (n_beta / izz).sqrt(),
                        zeta,
                    };
                    let (tp, bmax, rmax, fmax, tf) =
                        history(&yaw, t_d, n_yaw / n_beta, k * d_pilot, d_pilot, &|b, d| {
                            q_sv * (a_fin * b + ad * d)
                        });
                    cases.push(FailureCase {
                        condition: cond.name.clone(),
                        engine: e.name.clone(),
                        clause: format!("{sec}{tag}"),
                        ultimate,
                        speed: name,
                        v_eas_ms: v,
                        yaw_moment_nm: n_yaw,
                        pilot_time_s: tp,
                        max_sideslip_deg: bmax.to_degrees(),
                        max_yaw_rate_rad_s: rmax,
                        fin_force_n: fmax,
                        time_s: tf,
                    });
                }
            }
        }
    }
    if cases.iter().any(|k| k.max_sideslip_deg > 25.0) {
        issues.push(issue(
            "rudder",
            "sideslips above 25 degrees come out of the linear model, beyond its range",
            "Treat those cases (low speeds) with nonlinear data or your own simulation.",
        ));
    }
    if cases.is_empty() {
        let mut out = issues;
        out.push(Issue {
            severity: Severity::Error,
            path: "propulsion".into(),
            message: format!("{sec} not computed: no engine has both failure data and thrust"),
            action: "Give engine_failure and thrust_n (or power_w) for the engines.".into(),
        });
        return Err(out);
    }
    let mut assumptions = vec![format!(
        "{sec} (ESTIMATE): one degree of freedom in yaw; lost thrust plus the drag you give, ramped over your decay time; yaw inertia {}; yaw damping ratio {zeta} ({}); fin slope {a_fin:.2} per rad; sideslip per rudder deflection {k} rad/rad; pilot rudder {:.1} degrees (deflection_va_deg, else the stop) held from the first maximum of the yawing velocity, not before {T_PILOT_MIN:.0} s, at every speed. A turbopropeller's drag must include a single malfunction of the drag limiting system. Disconnection loads are ultimate; the others are limit. Roll and the airplane's flight path are not modelled.",
        if c.directional.as_ref().and_then(|d| d.izz_kgm2).is_some() { "from [directional] izz_kgm2" } else { "summed from the mass items" },
        if r.yaw_damping_ratio.is_some() { "given" } else { "absent: undamped, conservative" },
        d_pilot.to_degrees()
    )];
    assumptions.extend(crate::tail::sidewash_note(c));
    assumptions.extend(crate::flight_effects::fin_note(c));
    Ok(FailureResult {
        cases,
        assumptions,
        issues,
    })
}

crate::cite_fields! {
    FailureCase { clause }
    FailureResult { cases, assumptions, issues }
}
crate::cs_result!(FailureResult);

pub fn to_json(r: &FailureResult) -> serde_json::Value {
    use serde_json::json;
    json!({
        "assumptions": r.assumptions,
        "issues": r.issues.iter().map(|i| json!({"path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "cases": r.cases.iter().map(|k| json!({
            "condition": k.condition, "engine": k.engine, "clause": k.clause,
            "load_level": if k.ultimate { "ultimate" } else { "limit" },
            "speed": k.speed, "v_eas_ms": k.v_eas_ms, "yaw_moment_nm": k.yaw_moment_nm,
            "pilot_time_s": k.pilot_time_s, "max_sideslip_deg": k.max_sideslip_deg,
            "max_yaw_rate_rad_s": k.max_yaw_rate_rad_s, "fin_force_n": k.fin_force_n, "time_s": k.time_s,
        })).collect::<Vec<_>>(),
    })
}
