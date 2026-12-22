//! Horizontal tail loads, 14 CFR Part 25 (1 Jan 2017 edition, printed page 437, PDF p. 54).
//!
//! * 25.331(b) (25.421 to 25.425 were removed by Amdt 25-86 and are absent from the printed 2017 text): balancing load in the
//!   symmetric manoeuvre and gust conditions, taken from the wing-load cases (moment balance about the CG, no pitching acceleration).
//! * 25.427(b): unsymmetrical loading: 100 % of the maximum loading from the symmetrical manoeuvre
//!   conditions of 25.331 and the vertical gust conditions of 25.341(a) on the surface on one side of the plane of
//!   symmetry and 80 % on the other. ALDER takes the largest upward and the largest downward tail load of each
//!   loading condition.
//!
//! * 25.331(c): pitch manoeuvre time histories from [`crate::pitch`] (needs `[pitch_control]`); the largest up
//!   and down tail loads of (c)(1) and (c)(2) of each loading condition join the cases, so 25.427(b) sees them.
//!
//! Not modelled: the dynamic gust of 25.341 (the gust points B, C and D come from the preliminary
//! rigid quasi-static estimate, flagged in the wing loads), 25.427(c) dihedral over 10 degrees, 25.427(a)
//! slipstream and interference effects. The vertical-tail lateral gust is the
//! Part 23 formula `L = Kgt Ude V a S / 498` with Ude = Uref (VC) and Uref/2 (VD) of 25.341(a)(5): a preliminary rigid
//! quasi-static estimate that is not the dynamic 25.341 analysis.
//!
//! 25.351 yaw manoeuvre (printed pages 431-432, PDF pp. 48-49), with the designer's `[rudder]` data:
//! at VA, VC and VD (VMC is not given, and the load grows with speed) the rudder deflection `d` is the control stop or the
//! deflection the limit pilot force allows (300 lb at VA, 200 lb at VC and VD). With `q = rho0 V^2 / 2`, `S` the fin area,
//! `a_d` the side-force slope per rudder deflection, `a` the fin lift-curve slope and `b_eq = k d` the static sideslip
//! (`k` = `sideslip_per_deflection`): (a) sudden displacement `F = q S a_d d`; (b) overswing `F = q S (a_d d - a f b_eq)`
//! with `f = 1 + exp(-pi z / sqrt(1 - z^2))`; (c) static equilibrium `F = q S (a_d d - a b_eq)`; (d) rudder returned to
//! neutral `F = -q S a b_eq`. Each is applied in both directions. The yaw velocity is zero in the tail loads, as the clause allows.

use crate::contract::{Contract, Issue, Severity, SurfaceKind};
use crate::tail::{TailCase, TailLoads};
use crate::vn::VnResult;
use crate::wing::WingLoads;

pub fn compute(c: &Contract, vn: &VnResult, wing: &WingLoads) -> Result<TailLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, vn, wing))
}

fn compute_rules(c: &Contract, vn: &VnResult, wing: &WingLoads) -> Result<TailLoads, Vec<Issue>> {
    let Some(ht) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail) else {
        return Err(vec![Issue {
            severity: Severity::Error,
            path: "surfaces".into(),
            message: "no horizontal tail".into(),
            action: "Add the horizontal tail to [[surfaces]].".into(),
        }]);
    };
    let mut cases = Vec::new();
    for wc in &wing.cases {
        cases.push(TailCase {
            label: format!("{} balancing", wc.label),
            surface: ht.name.clone(),
            condition: wc.condition.clone(),
            clause: "25.331(b)".into(),
            v_eas_ms: wc.v_eas_ms,
            n: wc.n,
            balancing_n: wc.tail_load_n,
            increment_n: 0.0,
            total_n: wc.tail_load_n,
            side_loaded_n: 0.0,
            side_opposite_n: 0.0,
        });
    }
    let mut pitch_issues = Vec::new();
    let mut pitch_notes = Vec::new();
    if let Some(p) = crate::pitch::for_tail(c, vn, wing, &mut pitch_issues, &mut pitch_notes) {
        for (m, s, tag) in crate::pitch::governing(&p) {
            cases.push(TailCase {
                label: format!("{} / {}", m.condition, crate::pitch::case_label(m, &s, tag)),
                surface: ht.name.clone(),
                condition: m.condition.clone(),
                clause: m.clause.clone(),
                v_eas_ms: m.v_eas_ms,
                n: s.n,
                balancing_n: s.balancing_n,
                increment_n: s.inertial_n,
                total_n: s.tail_load_n,
                side_loaded_n: 0.0,
                side_opposite_n: 0.0,
            });
        }
    }
    let mut conds: Vec<&str> = Vec::new();
    for k in &cases {
        if !conds.contains(&k.condition.as_str()) {
            conds.push(&k.condition);
        }
    }
    let mut unsym = Vec::new();
    for cond in conds {
        let in_cond: Vec<&TailCase> = cases.iter().filter(|k| k.condition == cond).collect();
        let up = in_cond
            .iter()
            .max_by(|a, b| a.total_n.partial_cmp(&b.total_n).unwrap());
        let down = in_cond
            .iter()
            .min_by(|a, b| a.total_n.partial_cmp(&b.total_n).unwrap());
        for (tag, k) in [("up", up), ("down", down)] {
            if let Some(k) = k {
                if k.total_n == 0.0 {
                    continue;
                }
                let mut u = (*k).clone();
                u.label = format!("{cond} / unsymmetrical, largest {tag} load");
                u.clause = "25.427(b)".into();
                u.side_loaded_n = 0.5 * k.total_n;
                u.side_opposite_n = 0.8 * 0.5 * k.total_n;
                unsym.push(u);
            }
        }
    }
    cases.extend(unsym);
    let mut issues = vec![Issue {
        severity: Severity::Warning,
        path: "tail".into(),
        message: "the dynamic gust of 25.341 and 25.427(a) and (c) are not modelled".into(),
        action:
            "Treat the gust-case tail loads as preliminary; use a dynamic analysis for compliance."
                .into(),
    }];
    if let Some(vt) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail) {
        let conds = crate::loading::conditions(c);
        crate::tail::vertical_gust_cases(
            c,
            vt,
            &conds,
            c.speeds.vc_eas_ms,
            c.speeds.vd_eas_ms,
            &|ft| {
                let u = crate::vn25::uref_fps(ft);
                (u, 0.5 * u)
            },
            "23.443(c) formula with the 25.341(a)(5) reference gust velocity (preliminary, rigid quasi-static)",
            &mut cases,
            &mut issues,
        );
    }
    issues.extend(pitch_issues);
    let mut extra: Vec<String> = pitch_notes;
    if let Some(vt) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail) {
        match &c.rudder {
            Some(r) => yaw_manoeuvre(c, vt, r, &mut cases, &mut issues, &mut extra),
            None => issues.push(Issue {
                severity: Severity::Warning,
                path: "rudder".into(),
                message: "25.351 yaw manoeuvre not computed: no [rudder] data".into(),
                action: "Add [rudder] (stop deflection, side-force slope, sideslip per deflection) to compute it.".into(),
            }),
        }
    }
    // 25.445(b): outboard fins above and below the horizontal surface. The critical vertical-surface loading per unit
    // area (here: the largest lateral load of the vertical-tail cases of the condition divided by the fin area) acts
    // 100 % on the fins on one side of the horizontal surface and 80 % on the fins on the other.
    if let Some(ht) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail) {
        let (a_up, a_dn) = (
            ht.fin_above_m2.unwrap_or(0.0),
            ht.fin_below_m2.unwrap_or(0.0),
        );
        if let (true, Some(vt)) = (
            a_up + a_dn > 0.0,
            c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail),
        ) {
            let lateral: Vec<TailCase> = cases
                .iter()
                .filter(|k| k.surface == vt.name)
                .cloned()
                .collect();
            for cond in crate::loading::conditions(c) {
                let Some(k) = lateral
                    .iter()
                    .filter(|k| k.condition == cond.name)
                    .max_by(|a, b| a.total_n.abs().partial_cmp(&b.total_n.abs()).unwrap())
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
                        clause: "25.445(b)".into(),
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
            extra.push("25.445(b): the loading per unit area of the vertical surface is taken from the largest lateral load of the vertical-tail cases in each condition (ALDER's reading of the 'critical vertical surface loading'); the total lateral force on the outboard fins is given, 100 % on one side of the horizontal surface and 80 % on the other. 25.445(a), the aerodynamic interference, is not modelled.".into());
        } else if a_up + a_dn > 0.0 {
            issues.push(Issue {
                severity: Severity::Warning,
                path: "surfaces".into(),
                message: "outboard fins given on the horizontal tail but there is no vertical tail to take the loading from; 25.445(b) skipped".into(),
                action: "Add the vertical tail ([[surfaces]] kind = \"vtail\").".into(),
            });
        }
    }
    let mut assumptions = vec![
            "Loads are limit loads, positive up; the unsymmetrical cases give the load on the more heavily loaded side as the full tail load and 80 % on the other (25.427(b): 100 % of the maximum loading on one side).".into(),
            "The balancing loads come from the wing-load cases (no pitching acceleration).".into(),
    ];
    assumptions.extend(extra);
    Ok(TailLoads {
        cases,
        assumptions,
        issues,
    })
}

fn yaw_manoeuvre(
    c: &Contract,
    vt: &crate::contract::Surface,
    r: &crate::contract::Rudder,
    cases: &mut Vec<TailCase>,
    issues: &mut Vec<Issue>,
    assumptions: &mut Vec<String>,
) {
    use crate::tail::helmbold_slope;
    let rho0 = crate::atmosphere::isa(0.0).density_kgm3;
    let a_fin = r
        .cl_alpha_per_rad
        .unwrap_or_else(|| helmbold_slope(vt.span_m * vt.span_m / vt.area_m2));
    let z = r.yaw_damping_ratio.unwrap_or(0.0);
    let f_os = 1.0 + (-std::f64::consts::PI * z / (1.0 - z * z).sqrt()).exp();
    let stop = r.max_deflection_deg;
    let Some(va) = c.speeds.va_eas_ms else {
        issues.push(Issue {
            severity: Severity::Warning,
            path: "speeds.va_eas_ms".into(),
            message: "25.351 at VA skipped: no va_eas_ms".into(),
            action: "Give VA to include the manoeuvring-speed yaw case.".into(),
        });
        return;
    };
    let speeds = [
        ("VA", va, r.deflection_va_deg.unwrap_or(stop).min(stop)),
        (
            "VC",
            c.speeds.vc_eas_ms,
            r.deflection_vc_deg.unwrap_or(stop).min(stop),
        ),
        (
            "VD",
            c.speeds.vd_eas_ms,
            r.deflection_vc_deg.unwrap_or(stop).min(stop),
        ),
    ];
    for cond in crate::loading::conditions(c) {
        for (vname, v, d_deg) in speeds {
            let q_s = 0.5 * rho0 * v * v * vt.area_m2;
            let d = d_deg.to_radians();
            let b_eq = r.sideslip_per_deflection * d;
            let sub = [
                ("a", "rudder displaced", q_s * r.cl_delta_per_rad * d),
                (
                    "b",
                    "overswing sideslip",
                    q_s * (r.cl_delta_per_rad * d - a_fin * f_os * b_eq),
                ),
                (
                    "c",
                    "static equilibrium sideslip",
                    q_s * (r.cl_delta_per_rad * d - a_fin * b_eq),
                ),
                ("d", "rudder returned to neutral", -q_s * a_fin * b_eq),
            ];
            for (tag, name, f) in sub {
                for (sgn, side) in [(1.0, "right"), (-1.0, "left")] {
                    cases.push(TailCase {
                        label: format!("{} / yaw {vname} ({tag}) {name}, {side}", cond.name),
                        surface: vt.name.clone(),
                        condition: cond.name.clone(),
                        clause: format!("25.351({tag})"),
                        v_eas_ms: v,
                        n: 1.0,
                        balancing_n: 0.0,
                        increment_n: sgn * f,
                        total_n: sgn * f,
                        side_loaded_n: 0.0,
                        side_opposite_n: 0.0,
                    });
                }
            }
        }
    }
    assumptions.push(format!("25.351 yaw: rudder deflection is the stop or the designer's pilot-force-limited value; sideslip at equilibrium is {} rad per rad of rudder (designer's value); overswing factor {f_os:.2} ({}); fin slope {a_fin:.2} per rad ({}); no yaw velocity in the tail loads (as 25.351 allows); the airplane inertia reaction is applied by `alder fuselage`.", r.sideslip_per_deflection, if r.yaw_damping_ratio.is_some() { "from the given damping ratio" } else { "undamped, conservative" }, if r.cl_alpha_per_rad.is_some() { "given" } else { "Helmbold estimate" }));
}

/// Cases, assumptions and issues of [`yaw_mil`].
pub type YawMil = (Vec<TailCase>, Vec<String>, Vec<Issue>);

/// MIL-A-8861B(AS) 3.3.3 sideslip and yaw cases on the vertical tail (printed pages 16-17 of the Navy text, read from
/// the page images). Reuses the 25.351 model of [`yaw_manoeuvre`]: `[rudder]` data, overswing factor from the damping
/// ratio, zero bank and `n = 1` (3.3.3). ESTIMATE, not a time history: the 0.2 s control application is taken as
/// sudden (conservative). Cases: 3.3.3.1 steady sideslip (300 lb, VA); 3.3.3.2 low-speed rudder kick (300 lb, VA, stand-in
/// for the take-off and landing speeds, which the contract does not hold); 3.3.3.3 high-speed rudder kick (180 lb, VC);
/// 3.3.3.4 reversed rudder (180 lb, VC, only when `reversed` = classes VF, VA, VT). The 180 lb deflection is
/// `deflection_vc_deg` (a 200 lb value, so slightly high) or the stop. Engine-out (3.3.3.5, 3.3.3.6) is not modelled.
pub fn yaw_mil(c: &Contract, reversed: bool) -> Result<YawMil, Vec<Issue>> {
    use crate::tail::helmbold_slope;
    let err = |path: &str, m: &str, a: &str| {
        vec![Issue {
            severity: Severity::Error,
            path: path.into(),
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
            "MIL-A-8861B 3.3.3 needs [rudder] data",
            "Add [rudder] (stop deflection, side-force slope, sideslip per deflection).",
        )
    })?;
    let va = c.speeds.va_eas_ms.ok_or_else(|| {
        err(
            "speeds.va_eas_ms",
            "MIL-A-8861B 3.3.3 needs va_eas_ms",
            "Give VA in [speeds].",
        )
    })?;
    let rho0 = crate::atmosphere::isa(0.0).density_kgm3;
    let a_fin = r
        .cl_alpha_per_rad
        .unwrap_or_else(|| helmbold_slope(vt.span_m * vt.span_m / vt.area_m2));
    let z = r.yaw_damping_ratio.unwrap_or(0.0);
    let f_os = 1.0 + (-std::f64::consts::PI * z / (1.0 - z * z).sqrt()).exp();
    let stop = r.max_deflection_deg;
    let d300 = r.deflection_va_deg.unwrap_or(stop).min(stop).to_radians();
    let d180 = r.deflection_vc_deg.unwrap_or(stop).min(stop).to_radians();
    let ad = r.cl_delta_per_rad;
    let k = r.sideslip_per_deflection;
    // (clause, name, speed, force per q S) before the sign of the direction.
    type Row<'a> = (&'a str, &'a str, f64, f64);
    let mut list: Vec<Row> = Vec::new();
    let b = k * d300;
    list.push((
        "3.3.3.1",
        "steady sideslip, 300 lb",
        va,
        ad * d300 - a_fin * b,
    ));
    list.push((
        "3.3.3.2",
        "low-speed rudder kick, 300 lb, initial",
        va,
        ad * d300,
    ));
    list.push((
        "3.3.3.2",
        "low-speed rudder kick, 300 lb, overswing",
        va,
        ad * d300 - a_fin * f_os * b,
    ));
    let vc = c.speeds.vc_eas_ms;
    let b = k * d180;
    list.push((
        "3.3.3.3",
        "high-speed rudder kick, 180 lb, initial",
        vc,
        ad * d180,
    ));
    list.push((
        "3.3.3.3",
        "high-speed rudder kick, 180 lb, overswing",
        vc,
        ad * d180 - a_fin * f_os * b,
    ));
    if reversed {
        // From steady sideslip b = k d the rudder goes to -d: the force at the instant of reversal, then at the
        // opposite overswing (step of 2 k d in sideslip).
        list.push((
            "3.3.3.4",
            "reversed rudder, 180 lb, at reversal",
            vc,
            -(ad * d180 + a_fin * b),
        ));
        list.push((
            "3.3.3.4",
            "reversed rudder, 180 lb, overswing",
            vc,
            -ad * d180 + a_fin * b * (2.0 * f_os - 1.0),
        ));
    }
    let mut cases = Vec::new();
    for cond in crate::loading::conditions(c) {
        for (clause, name, v, f_per_qs) in &list {
            let f = 0.5 * rho0 * v * v * vt.area_m2 * f_per_qs;
            for (sgn, side) in [(1.0, "right"), (-1.0, "left")] {
                cases.push(TailCase {
                    label: format!("{} / {name}, {side}", cond.name),
                    surface: vt.name.clone(),
                    condition: cond.name.clone(),
                    clause: format!("MIL-A-8861B {clause}"),
                    v_eas_ms: *v,
                    n: 1.0,
                    balancing_n: 0.0,
                    increment_n: sgn * f,
                    total_n: sgn * f,
                    side_loaded_n: 0.0,
                    side_opposite_n: 0.0,
                });
            }
        }
    }
    let assumptions = vec![format!(
        "MIL-A-8861B(AS) 3.3.3 (ESTIMATE): vertical-tail side force from the 25.351 rudder model; n = 1, zero bank; control applied suddenly (spec: 0.2 s); 300 lb deflection `deflection_va_deg` at VA; 180 lb deflection taken as `deflection_vc_deg` (a 200 lb value) at VC; overswing factor {f_os:.2} ({}); fin slope {a_fin:.2} per rad. Take-off and landing speeds, engine failure (3.3.3.5, 3.3.3.6) and the inertia reaction are not modelled.",
        if r.yaw_damping_ratio.is_some() { "from the damping ratio" } else { "undamped, conservative" }
    )];
    Ok((cases, assumptions, Vec::new()))
}

/// Largest lateral load factor of the 25.351 yaw conditions, for the side load of 25.363(a): the
/// vertical-tail force of each yaw case divided by the weight of its loading condition. ALDER's reading:
/// the net lateral force is the fin force (fuselage side force and yaw-acceleration terms at the engine
/// station are not included). `None` without [rudder] data, a vertical tail or VA.
pub fn yaw_lateral_factor(c: &Contract) -> Option<f64> {
    let vt = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail)?;
    let r = c.rudder.as_ref()?;
    let mut cases = Vec::new();
    yaw_manoeuvre(c, vt, r, &mut cases, &mut Vec::new(), &mut Vec::new());
    let conds = crate::loading::conditions(c);
    cases
        .iter()
        .filter_map(|k| {
            let m = conds.iter().find(|x| x.name == k.condition)?.mass_kg;
            Some(k.total_n.abs() / (m * crate::units::G0))
        })
        .fold(None, |m: Option<f64>, n| Some(m.map_or(n, |m| m.max(n))))
}
