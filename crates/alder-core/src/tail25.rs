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
//! 25.427(a), (c), (d) and 25.445(a) are in [`crate::empennage`]. 25.331(b) condition I (flaps down at
//! VF) gives balancing loads with `aero.cm_ac_flaps`.
//!
//! Not modelled: the dynamic gust of 25.341 (the gust points B, C and D come from the preliminary
//! rigid quasi-static estimate, flagged in the wing loads). The vertical-tail lateral gust is the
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
    compute_reduced(c, vn, wing, 1.0)
}

/// [`compute`] with every gust velocity multiplied by `gust` (25.343(b)(1)(ii)).
pub(crate) fn compute_reduced(
    c: &Contract,
    vn: &VnResult,
    wing: &WingLoads,
    gust: f64,
) -> Result<TailLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, vn, wing, gust))
}

fn compute_rules(
    c: &Contract,
    vn: &VnResult,
    wing: &WingLoads,
    gust: f64,
) -> Result<TailLoads, Vec<Issue>> {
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
    // 25.331(b), condition I: flaps fully extended at VF, load factors 1 and 2.0.
    let cm_flaps = c.aero.as_ref().and_then(|a| a.cm_ac_flaps);
    if let (Some(vf), Some(cm_f)) = (c.speeds.vf_eas_ms, cm_flaps) {
        for cond in crate::loading::conditions(c) {
            for n in [1.0, 2.0] {
                let Some(l) =
                    crate::wing::wing_body_tail_load(c, cm_f, cond.cg_m[0], cond.mass_kg, n, vf)
                else {
                    continue;
                };
                cases.push(TailCase {
                    label: format!("{} / flaps balancing VF n={n:.0}", cond.name),
                    surface: ht.name.clone(),
                    condition: cond.name.clone(),
                    clause: "25.331(b) condition I, 25.345(a)".into(),
                    v_eas_ms: vf,
                    n,
                    balancing_n: l,
                    increment_n: 0.0,
                    total_n: l,
                    side_loaded_n: 0.0,
                    side_opposite_n: 0.0,
                });
            }
        }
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
        message: "the dynamic gust of 25.341 is not modelled".into(),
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
                let u = gust * crate::vn25::uref_fps(ft);
                (u, 0.5 * u)
            },
            "23.443(c) formula with the 25.341(a)(5) reference gust velocity (preliminary, rigid quasi-static)",
            &mut cases,
            &mut issues,
        );
    }
    if c.speeds.vf_eas_ms.is_none() || cm_flaps.is_none() {
        issues.push(Issue {
            severity: Severity::Warning,
            path: "aero.cm_ac_flaps".into(),
            message: "25.331(b) condition I (flaps down at VF) tail load not computed: speeds.vf_eas_ms and aero.cm_ac_flaps are needed".into(),
            action: "Give VF and the pitching-moment coefficient with flaps fully extended.".into(),
        });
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
    crate::yaw::outboard_fins(c, "25.445(b)", &mut cases, &mut issues, &mut extra);
    if let Some(r) = &c.rudder {
        if r.powered != Some(false) || c.aircraft.cert_basis == crate::contract::CertBasis::Cs25 {
            issues.push(Issue {
                severity: Severity::Warning,
                path: "rudder.powered".into(),
                message: "25.353 rudder reversal loads are ultimate and are not in these limit cases".into(),
                action: if c.aircraft.cert_basis.is_easa() {
                    "Run `alder yaw <contract>` (needs the damping ratio).".into()
                } else {
                    "Run `alder yaw <contract>` (needs the damping ratio; on 14 CFR also rudder.powered = true).".into()
                },
            });
        }
    }
    let mut assumptions = vec![
            "Loads are limit loads, positive up; the unsymmetrical cases give the load on the more heavily loaded side as the full tail load and 80 % on the other (25.427(b): 100 % of the maximum loading on one side).".into(),
            "The balancing loads come from the wing-load cases (no pitching acceleration).".into(),
            crate::wing::body_moment_note(c),
    ];
    assumptions.extend(extra);
    Ok(TailLoads {
        cases,
        empennage: Vec::new(),
        pitch_rates: Vec::new(),
        assumptions,
        issues,
    })
}

pub(crate) fn yaw_manoeuvre(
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
        .unwrap_or_else(|| helmbold_slope(vt.span_m * vt.span_m / vt.area_m2))
        * crate::tail::sidewash(c);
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
    let speeds = yaw_speeds(c, r, va, &speeds, assumptions);
    for cond in crate::loading::conditions(c) {
        for &(vname, v, d_deg) in &speeds {
            let q_s = 0.5 * rho0 * v * v * vt.area_m2 * crate::tail::slipstream(c);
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
            let extra = r.return_at_overswing.then_some((
                "extra",
                "rudder neutral at the overswing sideslip (not required by the rule)",
                -q_s * a_fin * f_os * b_eq,
            ));
            for (tag, name, f) in sub.into_iter().chain(extra) {
                for (sgn, side) in [(1.0, "right"), (-1.0, "left")] {
                    cases.push(TailCase {
                        label: format!("{} / yaw {vname} ({tag}) {name}, {side}", cond.name),
                        surface: vt.name.clone(),
                        condition: cond.name.clone(),
                        clause: if tag == "extra" {
                            "25.351, not required".into()
                        } else {
                            format!("25.351({tag})")
                        },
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
    assumptions.extend(crate::tail::sidewash_note(c));
    assumptions.extend(crate::tail::slipstream_note(c));
}

/// 25.351: speeds from VMC to VD. Adds VMC (300 lb) and, where the control stop limits at VA but the
/// pilot force does at VC, the speed at which the force limit (linear from 300 to 200 lb between VA
/// and VC) takes over from the stop, the worst load in that range.
fn yaw_speeds(
    c: &Contract,
    r: &crate::contract::Rudder,
    va: f64,
    base: &[(&'static str, f64, f64)],
    assumptions: &mut Vec<String>,
) -> Vec<(&'static str, f64, f64)> {
    let mut out = base.to_vec();
    let stop = r.max_deflection_deg;
    let (d_va, d_vc) = (base[0].2, base[1].2);
    if let Some(v) = c.speeds.vmc_eas_ms.filter(|v| *v < va) {
        // A force-limited deflection grows as the dynamic pressure falls (hinge moment ~ q d).
        let d = if d_va < stop {
            (d_va * (va / v).powi(2)).min(stop)
        } else {
            stop
        };
        out.insert(0, ("VMC", v, d));
        assumptions.push(format!("25.351 at VMC: rudder {d:.1} degrees (the VA deflection scaled by (VA/VMC)^2 for the same 300 lb, not above the stop)."));
    }
    let vc = c.speeds.vc_eas_ms;
    if d_va >= stop && d_vc < stop && vc > va {
        // Hinge force per (q d): 200 lb gives d_vc at VC.
        let k = 200.0 / (vc * vc * d_vc);
        let g = |v: f64| 300.0 - 100.0 * (v - va) / (vc - va) - k * v * v * stop;
        if g(va) > 0.0 {
            let (mut lo, mut hi) = (va, vc);
            for _ in 0..60 {
                let m = 0.5 * (lo + hi);
                if g(m) > 0.0 {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            out.push(("V(stop)", lo, stop));
            assumptions.push(format!("25.351(a)(2): the pilot force limit, linear from 300 lb at VA to 200 lb at VC, takes over from the stop at {lo:.1} m/s EAS, where the deflection is still the stop (the worst load between VA and VC)."));
        }
    }
    out
}

/// The body side force of one 25.351 yaw condition (needs `rudder.fuselage_cy_beta_per_rad`).
#[derive(Clone, Debug, PartialEq)]
pub struct BodySideForce {
    pub speed: &'static str,
    pub v_eas_ms: f64,
    /// "25.351(b)", "(c)" or "(d)": the conditions with sideslip.
    pub clause: String,
    pub sideslip_deg: f64,
    /// Side force on the body, N, toward the side the fin's sideslip force acts.
    pub force_n: f64,
}

crate::cite_fields! {
    BodySideForce { clause }
}

/// 25.351 fuselage side force at the overswing and static sideslips, per speed. Empty without the
/// coefficient, [rudder] data, a wing or VA.
pub fn body_side_forces(c: &Contract) -> Vec<BodySideForce> {
    let (Some(r), Some(va), Some(wing)) = (
        c.rudder.as_ref(),
        c.speeds.va_eas_ms,
        c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing),
    ) else {
        return Vec::new();
    };
    let Some(cy) = r.fuselage_cy_beta_per_rad else {
        return Vec::new();
    };
    let stop = r.max_deflection_deg;
    let d_vc = r.deflection_vc_deg.unwrap_or(stop).min(stop);
    let base = [
        ("VA", va, r.deflection_va_deg.unwrap_or(stop).min(stop)),
        ("VC", c.speeds.vc_eas_ms, d_vc),
        ("VD", c.speeds.vd_eas_ms, d_vc),
    ];
    let z = r.yaw_damping_ratio.unwrap_or(0.0);
    let f_os = 1.0 + (-std::f64::consts::PI * z / (1.0 - z * z).sqrt()).exp();
    let mut out = Vec::new();
    for (speed, v, d_deg) in yaw_speeds(c, r, va, &base, &mut Vec::new()) {
        let q = 0.5 * crate::atmosphere::RHO0 * v * v;
        let b_eq = r.sideslip_per_deflection * d_deg.to_radians();
        for (tag, b) in [("b", f_os * b_eq), ("c", b_eq), ("d", b_eq)] {
            out.push(BodySideForce {
                speed,
                v_eas_ms: v,
                clause: format!("25.351({tag})"),
                sideslip_deg: b.to_degrees(),
                force_n: q * wing.area_m2 * cy * b,
            });
        }
    }
    if c.aircraft.cert_basis.is_easa() {
        crate::basis::Cite::cite(&mut out);
    }
    out
}

/// Cases, assumptions and issues of [`yaw_mil`].
pub type YawMil = (Vec<TailCase>, Vec<String>, Vec<Issue>);

/// MIL-A-8861B(AS) 3.3.3 sideslip and yaw cases on the vertical tail (printed pages 16-17 of the Navy text, read from
/// the page images). Reuses the 25.351 model of [`yaw_manoeuvre`]: `[rudder]` data, overswing factor from the damping
/// ratio, zero bank and `n = 1` (3.3.3). ESTIMATE, not a time history: the 0.2 s control application is taken as
/// sudden (conservative). Speeds (VH = the contract's VC, VL = VD): 3.3.3.1 steady sideslip (300 lb) at VA and at VL;
/// 3.3.3.2 low-speed rudder kick (300 lb) at the largest of VA, 0.6 VH and VLF (`vf_eas_ms`); 3.3.3.3 high-speed
/// rudder kick (180 lb) at VH and, for classes VF, VA and VT (`fighter_or_trainer`), at VL; 3.3.3.4 reversed rudder
/// (180 lb, VH, those classes only). Both rudder kicks include the recovery of the clause: the rudder back to neutral at
/// the steady sideslip. The 180 lb deflection is `deflection_vc_deg` (a 200 lb value, so slightly high)
/// or the stop. The 300 lb deflection is `deflection_va_deg`; at VL it is no more than 1.5 times `deflection_vc_deg`
/// (hinge moment taken as proportional to deflection). Engine-out (3.3.3.5, 3.3.3.6) is not modelled.
pub fn yaw_mil(c: &Contract, fighter_or_trainer: bool) -> Result<YawMil, Vec<Issue>> {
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
    let vc = c.speeds.vc_eas_ms;
    let vd = c.speeds.vd_eas_ms;
    // 3.3.3.2: take-off and landing configurations up to VLF, basic configuration up to 0.6 VH.
    let v_low = va.max(0.6 * vc).max(c.speeds.vf_eas_ms.unwrap_or(0.0));
    // 300 lb is 1.5 times the 200 lb of `deflection_vc_deg`, which bounds the deflection at VL.
    let d300_vl = r
        .deflection_vc_deg
        .map_or(d300, |d| d300.min(1.5 * d.to_radians()));
    for (name, v, d) in [
        ("steady sideslip, 300 lb", va, d300),
        ("steady sideslip, 300 lb, VL", vd, d300_vl),
    ] {
        list.push(("3.3.3.1", name, v, ad * d - a_fin * k * d));
    }
    let b = k * d300;
    list.push((
        "3.3.3.2",
        "low-speed rudder kick, 300 lb, initial",
        v_low,
        ad * d300,
    ));
    list.push((
        "3.3.3.2",
        "low-speed rudder kick, 300 lb, overswing",
        v_low,
        ad * d300 - a_fin * f_os * b,
    ));
    // Recovery: rudder returned to neutral at the steady sideslip b.
    list.push((
        "3.3.3.2",
        "low-speed rudder kick, 300 lb, recovery",
        v_low,
        -a_fin * b,
    ));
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
    list.push((
        "3.3.3.3",
        "high-speed rudder kick, 180 lb, recovery",
        vc,
        -a_fin * b,
    ));
    if fighter_or_trainer {
        list.push((
            "3.3.3.3",
            "high-speed rudder kick, 180 lb, VL, initial",
            vd,
            ad * d180,
        ));
        list.push((
            "3.3.3.3",
            "high-speed rudder kick, 180 lb, VL, overswing",
            vd,
            ad * d180 - a_fin * f_os * b,
        ));
        list.push((
            "3.3.3.3",
            "high-speed rudder kick, 180 lb, VL, recovery",
            vd,
            -a_fin * b,
        ));
    }
    if fighter_or_trainer {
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
            let f = 0.5 * rho0 * v * v * vt.area_m2 * f_per_qs * crate::tail::slipstream(c);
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
        "MIL-A-8861B(AS) 3.3.3 (ESTIMATE): vertical-tail side force from the 25.351 rudder model; n = 1, zero bank; control applied suddenly (spec: 0.2 s); VH = VC, VL = VD; 300 lb deflection `deflection_va_deg` (steady sideslip at VL: at most 1.5 x `deflection_vc_deg`); 180 lb deflection taken as `deflection_vc_deg` (a 200 lb value) at VC and VL; low-speed kick at the largest of VA, 0.6 VC and VF, with clean fin and rudder data; overswing factor {f_os:.2} ({}); fin slope {a_fin:.2} per rad. Without `deflection_vc_deg` the faster cases use the deflection of the slower speed or the stop (an upper bound). Engine failure (3.3.3.5, 3.3.3.6) and the inertia reaction are not modelled.",
        if r.yaw_damping_ratio.is_some() { "from the damping ratio" } else { "undamped, conservative" }
    )];
    Ok((cases, assumptions, Vec::new()))
}

/// Largest lateral load factor of the 25.351 yaw conditions, for the side load of 25.363(a): at the CG
/// the vertical-tail force over the weight, and at each engine station `x` that plus the yaw
/// acceleration `F l / Izz` times its distance from the CG (25.363(a): "including yaw acceleration"),
/// when `[directional] izz_kgm2` is given.
/// The fuselage side force is not included (it opposes the rudder force). `None` without [rudder]
/// data, a vertical tail or VA.
pub fn yaw_lateral_factor(c: &Contract, engine_x_m: &[f64]) -> Option<f64> {
    let vt = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail)?;
    let r = c.rudder.as_ref()?;
    let mut cases = Vec::new();
    yaw_manoeuvre(c, vt, r, &mut cases, &mut Vec::new(), &mut Vec::new());
    let conds = crate::loading::conditions(c);
    let x_fin = crate::tail::x_ac_vertical(vt).0;
    cases
        .iter()
        .filter_map(|k| {
            let cond = conds.iter().find(|x| x.name == k.condition)?;
            let g = crate::units::G0;
            let f = k.total_n;
            let a_cg = f / cond.mass_kg;
            // Point masses badly under-estimate the yaw inertia, so only a given Izz is used.
            let izz = c.directional.as_ref().and_then(|d| d.izz_kgm2);
            let r_dot = izz
                .filter(|i| *i > 0.0)
                .map_or(0.0, |i| f * (x_fin - cond.cg_m[0]) / i);
            Some(engine_x_m.iter().fold((a_cg / g).abs(), |m, x| {
                m.max(((a_cg + r_dot * (x - cond.cg_m[0])) / g).abs())
            }))
        })
        .fold(None, |m: Option<f64>, n| Some(m.map_or(n, |m| m.max(n))))
}
