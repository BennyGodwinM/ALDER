//! Vertical-surface conditions of the civil yawing clauses that are not the gust formula or 25.351.
//!
//! * 23.441(a), (b), (c) yawing manoeuvres, and 23.443(b) commuter gusts at VB and VF (printed pp. 227-229).
//! * 23.445(b) and 25.445(b) outboard fins above and below the horizontal surface.
//! * 25.353 rudder control reversal (Amdt 25-147, 2022). It postdates the 2017 printed edition, so its text
//!   was read from the eCFR XML only, not from a printed page. Its loads are **ultimate**.
//!
//! All manoeuvres use the designer's `[rudder]` data and the linear side force of `tail25`:
//! `F = q S (a_d d - a b)` for rudder deflection `d` and sideslip `b`, fin lift slope `a`, with no yawing
//! velocity in the tail loads (as the clauses allow).

use crate::contract::{Category, Contract, Issue, Rudder, Severity, Surface, SurfaceKind};
use crate::loading::{conditions, Condition};
use crate::tail::{helmbold_slope, TailCase};
use crate::vn::{gust_velocity_fps, VnResult};
use std::f64::consts::PI;

/// 23.441(a)(3) yaw angle, degrees.
const YAW_23_441_DEG: f64 = 15.0;
/// 23.441(a)(2): overswing angle in lieu of a rational analysis, times the static angle of (a)(3).
const OVERSWING_IN_LIEU: f64 = 1.5;

fn issue(sev: Severity, path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: sev,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

fn fin_slope(vt: &Surface, r: &Rudder) -> f64 {
    r.cl_alpha_per_rad
        .unwrap_or_else(|| helmbold_slope(vt.span_m * vt.span_m / vt.area_m2))
}

/// `exp(-pi z / sqrt(1 - z^2))`, the overshoot of a second-order step response with damping ratio `z`.
fn overshoot(z: f64) -> f64 {
    (-PI * z / (1.0 - z * z).sqrt()).exp()
}

/// Two vertical-tail cases, the given force and its mirror image.
#[allow(clippy::too_many_arguments)]
fn push_both(
    cases: &mut Vec<TailCase>,
    surface: &str,
    cond: &str,
    what: &str,
    clause: &str,
    v: f64,
    force: f64,
) {
    for (sgn, side) in [(1.0, "right"), (-1.0, "left")] {
        cases.push(TailCase {
            label: format!("{cond} / {what}, {side}"),
            surface: surface.into(),
            condition: cond.into(),
            clause: clause.into(),
            v_eas_ms: v,
            n: 1.0,
            balancing_n: 0.0,
            increment_n: sgn * force,
            total_n: sgn * force,
            side_loaded_n: 0.0,
            side_opposite_n: 0.0,
        });
    }
}

/// 23.441 yawing manoeuvres for every loading condition.
pub(crate) fn manoeuvres_23_441(
    c: &Contract,
    vt: &Surface,
    cases: &mut Vec<TailCase>,
    issues: &mut Vec<Issue>,
    assumptions: &mut Vec<String>,
) {
    let Some(r) = c.rudder.as_ref() else {
        issues.push(issue(
            Severity::Warning,
            "rudder",
            "23.441 yawing manoeuvres not computed: no [rudder] data",
            "Add [rudder] (stop deflection, side-force slope, sideslip per deflection).",
        ));
        return;
    };
    let Some(va) = c.speeds.va_eas_ms else {
        issues.push(issue(
            Severity::Warning,
            "speeds.va_eas_ms",
            "23.441 yawing manoeuvres not computed: no va_eas_ms",
            "Give VA in [speeds].",
        ));
        return;
    };
    let commuter = c.aircraft.category == Category::Commuter;
    let a = fin_slope(vt, r) * crate::tail::sidewash(c);
    let ad = r.cl_delta_per_rad;
    let k = r.sideslip_per_deflection;
    let stop = r.max_deflection_deg;
    let d_va = r.deflection_va_deg.unwrap_or(stop).min(stop).to_radians();
    let d_vc = r.deflection_vc_deg.unwrap_or(stop).min(stop).to_radians();
    let psi = r
        .max_attainable_yaw_deg
        .unwrap_or(YAW_23_441_DEG)
        .min(YAW_23_441_DEG);
    // (a)(2): the designer's damping ratio stands for the rational analysis; otherwise 1.5 x 15 deg.
    let (b_os, os_basis) = match r.yaw_damping_ratio {
        Some(z) => (
            k * d_va * (1.0 + overshoot(z)),
            format!("overswing from your damping ratio {z}"),
        ),
        None => (
            (OVERSWING_IN_LIEU * YAW_23_441_DEG).to_radians(),
            "overswing 1.5 x 15 deg in lieu of a rational analysis (the angle of (a)(3), as printed)"
                .to_string(),
        ),
    };
    let rho0 = crate::atmosphere::isa(0.0).density_kgm3;
    let q_s = |v: f64| 0.5 * rho0 * v * v * vt.area_m2 * crate::tail::slipstream(c);
    for cond in conditions(c) {
        let mut add = |what: &str, clause: &str, v: f64, f: f64| {
            push_both(cases, &vt.name, &cond.name, what, clause, v, f)
        };
        add("sudden rudder VA", "23.441(a)(1)", va, q_s(va) * ad * d_va);
        add(
            "overswing sideslip VA",
            "23.441(a)(2)",
            va,
            q_s(va) * (ad * d_va - a * b_os),
        );
        add(
            &format!("yaw {psi:.1} deg, rudder neutral, VA"),
            if psi < YAW_23_441_DEG {
                "23.441(a)(3), (c)"
            } else {
                "23.441(a)(3)"
            },
            va,
            -q_s(va) * a * psi.to_radians(),
        );
        if r.return_at_overswing {
            add(
                "rudder neutral at the overswing VA (not required by the rule)",
                "23.441, not required",
                va,
                -q_s(va) * a * b_os,
            );
        }
        if commuter {
            for (vname, v, d) in [
                ("VA", va, d_va),
                ("VC", c.speeds.vc_eas_ms, d_vc),
                ("VD", c.speeds.vd_eas_ms, d_vc),
            ] {
                add(
                    &format!("steady sideslip {vname}"),
                    "23.441(b)(1)",
                    v,
                    q_s(v) * (ad - a * k) * d,
                );
                add(
                    &format!("rudder to neutral from sideslip {vname}"),
                    "23.441(b)(2)",
                    v,
                    -q_s(v) * a * k * d,
                );
            }
        }
    }
    assumptions.push(format!(
        "23.441: rudder deflection is the stop or your limit-force value (deflection_va_deg: 200 lb at VA; deflection_vc_deg: 133 lb at VC and VD, commuter); {os_basis}; steady sideslip {k} rad per rad of rudder; fin slope {a:.2} per rad; no yawing velocity; pilot strength in (a)(3) does not reduce the yaw angle."
    ));
    assumptions.extend(crate::tail::sidewash_note(c));
    assumptions.extend(crate::tail::slipstream_note(c));
}

/// 23.443(b): commuter fin gusts at VB (66 ft/s) and VF (25 ft/s); VC and VD are already in the 23.443(a) cases.
#[allow(clippy::too_many_arguments)]
pub(crate) fn commuter_gusts(
    c: &Contract,
    vt: &Surface,
    vn: &VnResult,
    conds: &[Condition],
    gust: f64,
    cases: &mut Vec<TailCase>,
    issues: &mut Vec<Issue>,
) {
    if c.aircraft.category != Category::Commuter {
        return;
    }
    let vb = c.speeds.vb_eas_ms.or_else(|| {
        vn.diagrams
            .iter()
            .flat_map(|d| d.points.iter())
            .find(|p| p.label.starts_with('B'))
            .map(|p| p.v_eas_ms)
    });
    for (name, v, ude, ude_50k) in [
        ("VB", vb, 66.0, 38.0),
        ("VF", c.speeds.vf_eas_ms, 25.0, 25.0),
    ] {
        let Some(v) = v else {
            issues.push(issue(
                Severity::Warning,
                "speeds",
                format!("23.443(b) commuter fin gust at {name} not computed: no {name}"),
                format!("Give {}_eas_ms in [speeds].", name.to_lowercase()),
            ));
            continue;
        };
        // The formula of 23.443(c) is the same at any speed; only the first of the two slots is kept.
        let mut tmp = Vec::new();
        crate::tail::vertical_gust_cases(
            c,
            vt,
            conds,
            v,
            v,
            &|ft| {
                let u = gust * gust_velocity_fps(ude, ude_50k, ft);
                (u, u)
            },
            "23.443(b), (c)",
            &mut tmp,
            &mut Vec::new(),
        );
        cases.extend(
            tmp.into_iter()
                .filter(|k| k.label.ends_with("VC"))
                .map(|mut k| {
                    k.label = k.label.replace("gust VC", &format!("gust {name}"));
                    k
                }),
        );
    }
}

/// 23.445(b) and 25.445(b): the vertical-surface loading per unit area (here the largest lateral load of the
/// vertical-tail cases of the condition over the fin area) on outboard fins above and below the horizontal
/// surface, 100 % on one side of it and 80 % on the other.
pub(crate) fn outboard_fins(
    c: &Contract,
    clause: &str,
    cases: &mut Vec<TailCase>,
    issues: &mut Vec<Issue>,
    assumptions: &mut Vec<String>,
) {
    let Some(ht) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail) else {
        return;
    };
    let (a_up, a_dn) = (
        ht.fin_above_m2.unwrap_or(0.0),
        ht.fin_below_m2.unwrap_or(0.0),
    );
    if a_up + a_dn <= 0.0 {
        return;
    }
    let Some(vt) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail) else {
        issues.push(issue(
            Severity::Warning,
            "surfaces",
            format!("outboard fins given on the horizontal tail but there is no vertical tail to take the loading from; {clause} skipped"),
            "Add the vertical tail ([[surfaces]] kind = \"vtail\").",
        ));
        return;
    };
    let lateral: Vec<TailCase> = cases
        .iter()
        .filter(|k| k.surface == vt.name)
        .cloned()
        .collect();
    for cond in conditions(c) {
        let Some(k) = lateral
            .iter()
            .filter(|k| k.condition == cond.name)
            .max_by(|a, b| a.total_n.abs().total_cmp(&b.total_n.abs()))
        else {
            continue;
        };
        let p = k.total_n.abs() / vt.area_m2;
        for (tag, full, part) in [
            ("above 100 %, below 80 %", a_up, a_dn),
            ("below 100 %, above 80 %", a_dn, a_up),
        ] {
            let total = p * (full + 0.8 * part);
            cases.push(TailCase {
                label: format!("{} / outboard fins {tag}", cond.name),
                surface: ht.name.clone(),
                condition: cond.name.clone(),
                clause: clause.into(),
                v_eas_ms: k.v_eas_ms,
                n: 1.0,
                balancing_n: 0.0,
                increment_n: total,
                total_n: total,
                side_loaded_n: 0.0,
                side_opposite_n: 0.0,
            });
        }
    }
    let part = &clause[..2];
    assumptions.push(format!("{clause}: the loading per unit area of the vertical surface is taken from the largest lateral load of the vertical-tail cases in each condition (ALDER's reading of the 'critical vertical surface loading'); the total lateral force on the outboard fins is given, 100 % on one side of the horizontal surface and 80 % on the other. {part}.445(a), the induced loads and aerodynamic interference, is not modelled."));
}

/// One 25.353 condition. `ultimate_n` is already an ultimate load.
#[derive(Clone, Debug, PartialEq)]
pub struct ReversalCase {
    pub condition: String,
    /// "25.353(a)" to "25.353(e)".
    pub clause: String,
    pub speed: &'static str,
    pub v_eas_ms: f64,
    /// Rudder deflection just after the input, degrees, positive for the first input direction.
    pub rudder_deg: f64,
    /// Sideslip at that instant, degrees.
    pub sideslip_deg: f64,
    /// Vertical-tail side force, N, ULTIMATE (positive for a first input to the right).
    pub ultimate_n: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reversal {
    pub cases: Vec<ReversalCase>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

/// 25.353(a)-(e): rudder reversals with a 200 lb pilot force, at VMC (if given), VA and VC.
/// Only a first input to the right is listed; the left one is its mirror image.
pub fn rudder_reversal(c: &Contract) -> Result<Reversal, Vec<Issue>> {
    crate::basis::finish(c, rudder_reversal_rules(c))
}

fn rudder_reversal_rules(c: &Contract) -> Result<Reversal, Vec<Issue>> {
    let err = |p: &str, m: &str, a: &str| vec![issue(Severity::Error, p, m, a)];
    if !c.aircraft.cert_basis.is_part25() {
        return Err(err(
            "aircraft.cert_basis",
            "25.353 applies to far25 and cs25 only (23.441 is in `alder tail`)",
            "Use cert_basis = \"far25\" or \"cs25\".",
        ));
    }
    let Some(vt) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail) else {
        return Err(err(
            "surfaces",
            "25.353 not computed: no vertical tail",
            "Add the vertical tail to [[surfaces]].",
        ));
    };
    let Some(r) = c.rudder.as_ref() else {
        return Err(err(
            "rudder",
            "25.353 not computed: no [rudder] data",
            if c.aircraft.cert_basis.is_easa() {
                "Add [rudder] with the damping ratio and the deflections."
            } else {
                "Add [rudder] with the damping ratio and the deflections (14 CFR: also powered = true)."
            },
        ));
    };
    // 14 CFR 25.353 is for powered rudders only; CS 25.353 has no such limit.
    let cs25 = c.aircraft.cert_basis == crate::contract::CertBasis::Cs25;
    match r.powered {
        _ if cs25 => {}
        Some(true) => {}
        Some(false) => {
            return Err(err(
                "rudder.powered",
                "25.353 applies to powered rudder surfaces only; yours is not powered",
                "Nothing to do.",
            ))
        }
        None => {
            return Err(err(
                "rudder.powered",
                "25.353 not computed: it is not stated whether the rudder is powered",
                "Set rudder.powered = true or false.",
            ))
        }
    }
    let Some(z) = r.yaw_damping_ratio else {
        return Err(err(
            "rudder.yaw_damping_ratio",
            "25.353 not computed: the overswing sideslips of the reversals need the Dutch-roll damping ratio",
            "Give rudder.yaw_damping_ratio (without damping the sideslip grows with every reversal).",
        ));
    };
    let Some(va) = c.speeds.va_eas_ms else {
        return Err(err(
            "speeds.va_eas_ms",
            "25.353 not computed: no va_eas_ms",
            "Give VA in [speeds].",
        ));
    };
    let mut issues = Vec::new();
    let stop = r.max_deflection_deg;
    let d_low = r.deflection_200lb_va_deg.unwrap_or(stop).min(stop);
    let d_vc = r.deflection_vc_deg.unwrap_or(stop).min(stop);
    let mut speeds = vec![("VA", va, d_low), ("VC", c.speeds.vc_eas_ms, d_vc)];
    match c.speeds.vmc_eas_ms {
        Some(v) => speeds.insert(0, ("VMC", v, d_low)),
        None => issues.push(issue(
            Severity::Warning,
            "speeds.vmc_eas_ms",
            "not given: VMC is not evaluated (the loads grow with speed)",
            "Give VMC in [speeds] to list it.",
        )),
    }
    let a = fin_slope(vt, r) * crate::tail::sidewash(c);
    let ad = r.cl_delta_per_rad;
    let k = r.sideslip_per_deflection;
    let e = overshoot(z);
    let rho0 = crate::atmosphere::isa(0.0).density_kgm3;
    let mut cases = Vec::new();
    for cond in conditions(c) {
        for &(speed, v, d_deg) in &speeds {
            let d = d_deg.to_radians();
            let q_s = 0.5 * rho0 * v * v * vt.area_m2 * crate::tail::slipstream(c);
            // 25.321(b): the fin and rudder slopes at the Mach number of this speed.
            let mach = crate::flight_effects::tail_slope_ratio(c, v).unwrap_or(1.0);
            // Peak sideslip reached from rest at `from` after the rudder goes to `dir * d`.
            let swing = |from: f64, dir: f64| {
                let eq = dir * k * d;
                eq + e * (eq - from)
            };
            let b1 = swing(0.0, 1.0);
            let b2 = swing(b1, -1.0);
            let b3 = swing(b2, 1.0);
            let b4 = swing(b3, -1.0);
            for (clause, dir, beta) in [
                ("25.353(a)", 1.0, 0.0),
                ("25.353(b)", -1.0, b1),
                ("25.353(c)", 1.0, b2),
                ("25.353(d)", -1.0, b3),
                ("25.353(e)", 0.0, b4),
            ] {
                cases.push(ReversalCase {
                    condition: cond.name.clone(),
                    clause: clause.into(),
                    speed,
                    v_eas_ms: v,
                    rudder_deg: dir * d_deg,
                    sideslip_deg: beta.to_degrees(),
                    ultimate_n: mach * q_s * (ad * dir * d - a * beta),
                });
            }
        }
    }
    let source = if cs25 {
        "CS-25 Amendment 28, read from the printed page; it applies whether or not the rudder is powered"
    } else {
        "Amdt 25-147, read from the eCFR text, not a printed page"
    };
    let mut assumptions = vec![format!(
        "25.353 ({source}): ULTIMATE loads, do not multiply by 1.5. Rudder deflection at 200 lb is deflection_200lb_va_deg at VMC and VA and deflection_vc_deg at VC (stop when absent); overswing sideslips of a second-order response with damping ratio {z} (overshoot {e:.3}), each reversal starting from the previous peak; steady sideslip {k} rad per rad; fin slope {a:.2} per rad; no yawing velocity; only the first input to the right is listed. Flaps and slats in en-route configurations are not modelled; the airplane inertia reaction to the fin load is yours."
    )];
    assumptions.extend(crate::tail::sidewash_note(c));
    assumptions.extend(crate::flight_effects::fin_note(c));
    assumptions.extend(crate::tail::slipstream_note(c));
    Ok(Reversal {
        cases,
        assumptions,
        issues,
    })
}

pub fn to_json(t: &Reversal) -> String {
    use serde_json::json;
    let v = json!({
        "load_level": "ultimate",
        "assumptions": t.assumptions,
        "issues": t.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "cases": t.cases.iter().map(|k| json!({
            "condition": k.condition, "clause": k.clause, "speed": k.speed, "v_eas_ms": k.v_eas_ms,
            "rudder_deg": k.rudder_deg, "sideslip_deg": k.sideslip_deg, "ultimate_n": k.ultimate_n,
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    ReversalCase { clause }
    Reversal { cases, assumptions, issues }
}
crate::cs_result!(Reversal);
