//! V-n diagram (manoeuvre and gust envelope) per 14 CFR Part 23, legacy detailed text.
//!
//! Source of every formula: 14 CFR 23.333, 23.335, 23.337 and 23.341 as in force through
//! Amdt 23-48 (eCFR / 14 CFR edition of 1 Jan 2017), checked against the printed pages, not OCR.
//! Amdt 23-64 replaced the detailed text with a means-of-compliance approach (ASTM F3116); the
//! envelope below is the same one those standards use, but a user of Amdt 23-64 must confirm the
//! accepted means of compliance. ALDER says so in every result.
//!
//! Assumptions that are not in the regulation, all reported with the result:
//! * CN max is taken equal to CL max (the normal force coefficient is CL cos(alpha) + CD sin(alpha),
//!   the difference is small below the stall).
//! * Between Vb, Vc and Vd the gust line is straight, as in the regulation figure.
//! * Gust load factors are evaluated from sea level to the highest altitude of the contract (see
//!   [`gust_altitudes`]); the largest increment governs.

use crate::atmosphere::{isa, RHO0};
use crate::contract::{Category, CertBasis, Contract, Issue, Severity, Speeds, SurfaceKind};
use crate::loading::{conditions, Condition};
use crate::units::*;

pub const CLAUSE_SET: &str = "14 CFR Part 23 through Amdt 23-48 (14 CFR edition of 1 Jan 2017)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointKind {
    Maneuver,
    Gust,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VnPoint {
    pub label: String,
    pub kind: PointKind,
    pub v_eas_ms: f64,
    pub n: f64,
    /// Regulation paragraphs this point comes from.
    pub clause: String,
    pub description: String,
    /// True if the point lies on the boundary of the combined envelope (not strictly inside it).
    pub governs: bool,
    /// Altitude (m) at which a gust point was evaluated; 0 for manoeuvre points.
    pub altitude_m: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VnDiagram {
    pub condition: String,
    pub mass_kg: f64,
    pub wing_loading_pa: f64,
    pub vs1_eas_ms: f64,
    pub vs_neg_eas_ms: f64,
    pub points: Vec<VnPoint>,
    /// Combined envelope boundary, speed (m/s EAS) and load factor, closed polygon.
    pub envelope: Vec<(f64, f64)>,
    pub maneuver_upper: Vec<(f64, f64)>,
    pub maneuver_lower: Vec<(f64, f64)>,
    pub gust_upper: Vec<(f64, f64)>,
    pub gust_lower: Vec<(f64, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VnResult {
    pub clause_set: String,
    pub category: Category,
    /// CFR part the clause numbers belong to ("23" or "25").
    pub part: &'static str,
    /// Positive limit manoeuvring load factor and its clause.
    pub n_pos: f64,
    pub n_neg: f64,
    /// Load factor at VD on the negative side (0 normal/commuter, -1 utility/aerobatic).
    pub n_at_vd_neg: f64,
    pub vc_min_eas_ms: f64,
    pub vd_min_eas_ms: f64,
    pub diagrams: Vec<VnDiagram>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

pub(crate) fn err(path: &str, message: impl Into<String>, action: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Error,
        path: path.to_string(),
        message: message.into(),
        action: action.into(),
    }
}
pub(crate) fn warn(path: &str, message: impl Into<String>, action: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.to_string(),
        message: message.into(),
        action: action.into(),
    }
}

/// Gust load factor, 14 CFR 23.341(c), evaluated with the regulation's own US-unit formula.
///
/// `ws_psf` wing loading (lbf/ft2), `rho_slugft3` air density, `c_ft` mean geometric chord,
/// `a_per_rad` lift-curve slope, `v_kt` equivalent airspeed, `ude_fps` derived gust velocity.
/// Returns `(n, Kg, mu_g)`; `n` is the load factor for an up-gust, `2 - n` for a down-gust.
pub fn gust_load_factor_us(
    ws_psf: f64,
    rho_slugft3: f64,
    c_ft: f64,
    a_per_rad: f64,
    v_kt: f64,
    ude_fps: f64,
) -> (f64, f64, f64) {
    gust_load_factor(498.0, ws_psf, rho_slugft3, c_ft, a_per_rad, v_kt, ude_fps)
}

/// The divisor of the gust formulas in US units. 14 CFR 23.341 prints 498. CS 23.341, 23.425 and
/// 23.443 print the SI form (`n = 1 ± kg ρ0 Ude V a / (2 W/S)`), which in these units is a divisor
/// of 498.54, so CS-23 gust increments are 0.11 % smaller.
pub fn gust_divisor(basis: CertBasis) -> f64 {
    if basis == CertBasis::Cs23 {
        2.0 * PA_PER_PSF / (1.225 * M_PER_FT * kt_to_ms(1.0))
    } else {
        498.0
    }
}

/// [`gust_load_factor_us`] with the divisor given (see [`gust_divisor`]).
#[allow(clippy::too_many_arguments)]
pub fn gust_load_factor(
    divisor: f64,
    ws_psf: f64,
    rho_slugft3: f64,
    c_ft: f64,
    a_per_rad: f64,
    v_kt: f64,
    ude_fps: f64,
) -> (f64, f64, f64) {
    let mu = 2.0 * ws_psf / (rho_slugft3 * c_ft * a_per_rad * G0_FTS2);
    let kg = 0.88 * mu / (5.3 + mu);
    let n = 1.0 + kg * ude_fps * v_kt * a_per_rad / (divisor * ws_psf);
    (n, kg, mu)
}

/// Derived gust velocity (ft/s) at altitude, 14 CFR 23.333(c)(1): `base` up to 20,000 ft, reducing
/// linearly to `at_50k` at 50,000 ft.
pub fn gust_velocity_fps(base: f64, at_50k: f64, alt_ft: f64) -> f64 {
    if alt_ft <= 20_000.0 {
        base
    } else {
        let f = ((alt_ft - 20_000.0) / 30_000.0).min(1.0);
        base + (at_50k - base) * f
    }
}

/// Altitudes (m) at which gust loads are evaluated, 23.321(b)(1) and 23.333(c)(1): sea level, every
/// 1,000 ft (which holds the 20,000 ft break of the gust velocity), the design cruise altitude and the
/// highest altitude given (`speeds.max_operating_altitude_m` when above the cruise altitude). The gust
/// increment grows with altitude while the gust velocity is constant, so sea level alone is not enough.
pub fn gust_altitudes(sp: &Speeds) -> Vec<f64> {
    let top = sp
        .max_operating_altitude_m
        .map_or(sp.design_altitude_m, |z| z.max(sp.design_altitude_m));
    let mut out = vec![0.0];
    let mut i = 1;
    while ft_to_m(1000.0 * f64::from(i)) < top {
        out.push(ft_to_m(1000.0 * f64::from(i)));
        i += 1;
    }
    for h in [sp.design_altitude_m, top] {
        if h > 0.0 {
            out.push(h);
        }
    }
    out
}

/// Positive limit manoeuvring load factor, 14 CFR 23.337(a).
pub fn n_limit_positive(cat: Category, mtow_kg: f64) -> Option<f64> {
    let w_lb = mtow_kg * G0 / 4.448_221_615_260_5;
    match cat {
        Category::GaNormal | Category::Commuter => {
            Some((2.1 + 24_000.0 / (w_lb + 10_000.0)).min(3.8))
        }
        Category::GaUtility => Some(4.4),
        Category::GaAerobatic => Some(6.0),
        _ => None,
    }
}

/// Minimum design cruising speed factor and dive-speed factor, 14 CFR 23.335(a)(1)-(2), (b)(2)-(3).
/// Returns `(vc_min_kt, vd_min_kt)` for the wing loading in psf.
pub fn min_design_speeds_kt(cat: Category, ws_psf: f64) -> (f64, f64) {
    let (k_c0, k_d0) = match cat {
        Category::GaAerobatic => (36.0, 1.55),
        Category::GaUtility => (33.0, 1.50),
        _ => (33.0, 1.40),
    };
    // Above 20 psf the factors may be reduced linearly to 28.6 (Vc) and 1.35 (Vd) at 100 psf.
    let f = ((ws_psf - 20.0) / 80.0).clamp(0.0, 1.0);
    let k_c = k_c0 + (28.6 - k_c0) * f;
    let k_d = k_d0 + (1.35 - k_d0) * f;
    let vc = k_c * ws_psf.sqrt();
    (vc, k_d * vc)
}

struct Gust {
    n_up: f64,
    n_down: f64,
    altitude_m: f64,
}

/// Evaluate a gust point at every altitude of [`gust_altitudes`] and keep the largest increment.
#[allow(clippy::too_many_arguments)]
fn gust_point(
    divisor: f64,
    w_kg: f64,
    s_m2: f64,
    cbar_m: f64,
    a: f64,
    v_ms: f64,
    base_fps: f64,
    at_50k_fps: f64,
    altitudes_m: &[f64],
) -> Gust {
    let ws_psf = w_kg * G0 / s_m2 / PA_PER_PSF;
    let mut best = Gust {
        n_up: 1.0,
        n_down: 1.0,
        altitude_m: 0.0,
    };
    for &h in altitudes_m {
        let rho = isa(h).density_kgm3 / KGM3_PER_SLUGFT3;
        let ude = gust_velocity_fps(base_fps, at_50k_fps, m_to_ft(h));
        let (n, _, _) = gust_load_factor(
            divisor,
            ws_psf,
            rho,
            m_to_ft(cbar_m),
            a,
            ms_to_kt(v_ms),
            ude,
        );
        if n - 1.0 > best.n_up - 1.0 {
            best = Gust {
                n_up: n,
                n_down: 2.0 - n,
                altitude_m: h,
            };
        }
    }
    best
}

/// JSON form of a result, for tools and reports.
pub fn to_json(r: &VnResult) -> String {
    use serde_json::{json, Value};
    let pts = |v: &[(f64, f64)]| -> Value { v.iter().map(|p| json!([p.0, p.1])).collect() };
    let diagrams: Vec<Value> = r
        .diagrams
        .iter()
        .map(|d| {
            json!({
                "condition": d.condition, "mass_kg": d.mass_kg, "wing_loading_pa": d.wing_loading_pa,
                "vs1_eas_ms": d.vs1_eas_ms, "vs_neg_eas_ms": d.vs_neg_eas_ms,
                "points": d.points.iter().map(|p| json!({
                    "label": p.label, "kind": if p.kind == PointKind::Gust {"gust"} else {"maneuver"},
                    "v_eas_ms": p.v_eas_ms, "n": p.n, "clause": p.clause,
                    "description": p.description, "governs": p.governs, "altitude_m": p.altitude_m,
                })).collect::<Vec<_>>(),
                "envelope": pts(&d.envelope),
            })
        })
        .collect();
    let v = json!({
        "clause_set": r.clause_set, "part": r.part, "n_pos": r.n_pos, "n_neg": r.n_neg, "n_at_vd_neg": r.n_at_vd_neg,
        "vc_min_eas_ms": r.vc_min_eas_ms, "vd_min_eas_ms": r.vd_min_eas_ms,
        "assumptions": r.assumptions,
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "diagrams": diagrams,
    });
    serde_json::to_string_pretty(&v).expect("json")
}

pub(crate) fn lerp(p: &[(f64, f64)], x: f64) -> f64 {
    if x <= p[0].0 {
        return p[0].1;
    }
    for w in p.windows(2) {
        if x <= w[1].0 {
            let t = (x - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1 + t * (w[1].1 - w[0].1);
        }
    }
    p[p.len() - 1].1
}

/// Compute the V-n diagrams, one per loading condition.
pub fn compute(c: &Contract) -> Result<VnResult, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c))
}

fn compute_rules(c: &Contract) -> Result<VnResult, Vec<Issue>> {
    let mut errs = Vec::new();
    match c.aircraft.cert_basis {
        CertBasis::Far23 | CertBasis::Cs23 => {}
        CertBasis::Far25 | CertBasis::Cs25 => return crate::vn25::compute(c),
        CertBasis::None => errs.push(err(
            "aircraft.cert_basis",
            "cert_basis \"none\" names no regulation, so there are no limits to compute from"
                .to_string(),
            "This analysis needs far23, cs23, far25 or cs25.",
        )),
        other => errs.push(err(
            "aircraft.cert_basis",
            format!("V-n for {other:?} is not implemented yet"),
            "Use far23, cs23, far25 or cs25. ASTM F3116 loads need a company plugin.",
        )),
    }
    let Some(n1) = n_limit_positive(c.aircraft.category, c.aircraft.mtow_kg) else {
        errs.push(err(
            "aircraft.category",
            format!(
                "category {:?} has no Part 23 load factor",
                c.aircraft.category
            ),
            "Use ga_normal, ga_utility, ga_aerobatic or commuter with far23.",
        ));
        return Err(errs);
    };
    let wings: Vec<_> = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .collect();
    if wings.is_empty() {
        errs.push(err(
            "surfaces",
            "no surface of kind \"wing\"",
            "Add the main wing to [[surfaces]]; wing loading and the mean chord come from it.",
        ));
    }
    let Some(aero) = &c.aero else {
        errs.push(err(
            "aero",
            "missing",
            "Add [aero] with cl_max_clean, cl_max_neg and cl_alpha_per_rad.",
        ));
        return Err(errs);
    };
    let Some(cl_max_neg) = aero.cl_max_neg else {
        errs.push(err(
            "aero.cl_max_neg",
            "missing; the negative stall boundary (point G) needs it",
            "Give the maximum negative lift coefficient with flaps retracted.",
        ));
        return Err(errs);
    };
    if !errs.is_empty() {
        return Err(errs);
    }
    let s_m2: f64 = wings.iter().map(|w| w.area_m2).sum();
    let b_m: f64 = wings[0].span_m;
    // Mean geometric chord (14 CFR 23.333(c)(2), 23.341): wing area over span.
    let cbar_m = s_m2 / b_m;

    let cat = c.aircraft.category;
    let n_neg = -match cat {
        Category::GaAerobatic => 0.5,
        _ => 0.4,
    } * n1;
    let n_e = match cat {
        Category::GaUtility | Category::GaAerobatic => -1.0,
        _ => 0.0,
    };
    let sp = &c.speeds;
    let mtow = c.aircraft.mtow_kg;
    let ws_design_psf = mtow * G0 / s_m2 / PA_PER_PSF;
    let (vc_min_kt, vd_min_kt) = min_design_speeds_kt(cat, ws_design_psf);
    let vc_min = kt_to_ms(vc_min_kt);
    let vd_min = kt_to_ms(vd_min_kt);

    let mut issues = Vec::new();
    if c.surfaces.iter().any(|s| s.kind == SurfaceKind::Canard) {
        issues.extend(crate::basis::cs23_warning(
            c,
            "surfaces",
            "AMC 23.341(b): the gust alleviation factor of 23.341 is not conservative enough for a canard or tandem wing; the V-n diagram applies it unchanged (`alder special` takes Kg = 1.2 for the two surfaces)",
            "Consider Kg = 1.2 or a rational gust analysis.",
        ));
    }
    if c.aircraft.cert_basis == CertBasis::Far23 {
        issues.push(warn(
            "aircraft.cert_amendment",
            format!(
                "formulas follow {CLAUSE_SET}; contract states '{}'",
                c.aircraft.cert_amendment.as_deref().unwrap_or("")
            ),
            "Amdt 23-64 and later reference consensus standards (ASTM F3116) instead of the detailed text; confirm your means of compliance.",
        ));
    }
    let (n1, n_neg) = crate::speeds::lower_factors(c, n1, n_neg, &mut issues);
    let n_e = f64::max(n_e, n_neg);
    // 23.335(a)(3): VC need not be more than 0.9 VH.
    let vc_min = match sp.vh_eas_ms {
        Some(vh) => vc_min.min(0.9 * vh),
        None => vc_min,
    };
    if let Some(a) = c.aero.as_ref() {
        let vs1 = crate::speeds::stall_speed_clean(mtow, s_m2, a.cl_max_clean);
        crate::speeds::check_va(c, vs1, n1, "23", &mut issues);
    }
    let margin_shown = crate::speeds::part23_margin_shown(c, &mut issues);
    if sp.vc_eas_ms + 1e-9 < vc_min {
        issues.push(err(
            "speeds.vc_eas_ms",
            format!(
                "VC {:.1} m/s is below the minimum {:.1} m/s (23.335(a)(1))",
                sp.vc_eas_ms, vc_min
            ),
            "Raise the design cruising speed or justify the wing loading.",
        ));
    }
    if !margin_shown && sp.vd_eas_ms + 1e-9 < 1.25 * sp.vc_eas_ms {
        issues.push(err(
            "speeds.vd_eas_ms",
            format!(
                "VD {:.1} m/s is below 1.25 VC = {:.1} m/s (23.335(b)(1))",
                sp.vd_eas_ms,
                1.25 * sp.vc_eas_ms
            ),
            "Raise VD or show the speed margin of 23.335(b)(4).",
        ));
    }
    if !margin_shown && sp.vd_eas_ms + 1e-9 < vd_min {
        issues.push(err(
            "speeds.vd_eas_ms",
            format!(
                "VD {:.1} m/s is below the minimum {:.1} m/s (23.335(b)(2))",
                sp.vd_eas_ms, vd_min
            ),
            "Raise VD or show the speed margin of 23.335(b)(4).",
        ));
    }
    if sp.vd_eas_ms <= sp.vc_eas_ms {
        return Err({
            errs.push(err("speeds", "VD must exceed VC", "Check the speeds."));
            errs
        });
    }

    let mut diagrams = Vec::new();
    let conds: Vec<Condition> = conditions(c);
    for cond in &conds {
        diagrams.push(diagram(
            c,
            cond,
            n1,
            n_neg,
            n_e,
            s_m2,
            cbar_m,
            cl_max_neg,
            &mut issues,
        ));
    }
    let assumptions = vec![
        "CN max is taken equal to CL max (CN = CL cos(alpha) + CD sin(alpha)).".to_string(),
        "The gust line between VB, VC and VD is straight (regulation figure, 23.333(c)(2)(ii)).".to_string(),
        "Gust load factors are evaluated from sea level to the highest contract altitude (every 1,000 ft); the largest increment governs (23.333(c)(1)).".to_string(),
        "The gust slope a is the whole-aircraft lift-curve slope (23.341(c)); tail gust is not a separate condition here.".to_string(),
    ];
    Ok(VnResult {
        clause_set: CLAUSE_SET.to_string(),
        category: cat,
        part: "23",
        n_pos: n1,
        n_neg,
        n_at_vd_neg: n_e,
        vc_min_eas_ms: vc_min,
        vd_min_eas_ms: vd_min,
        diagrams,
        assumptions,
        issues,
    })
}

#[allow(clippy::too_many_arguments)]
fn diagram(
    c: &Contract,
    cond: &Condition,
    n1: f64,
    n_neg: f64,
    n_e: f64,
    s_m2: f64,
    cbar_m: f64,
    cl_max_neg: f64,
    issues: &mut Vec<Issue>,
) -> VnDiagram {
    let sp = &c.speeds;
    let aero = c.aero.as_ref().expect("checked by caller");
    let cat = c.aircraft.category;
    let w = cond.mass_kg;
    let ws_pa = w * G0 / s_m2;
    // Stall speeds from CL max at this weight (EAS, sea-level density).
    let vs1 = (2.0 * ws_pa / (RHO0 * aero.cl_max_clean)).sqrt();
    let vs_neg = (2.0 * ws_pa / (RHO0 * cl_max_neg)).sqrt();
    if (vs1 - sp.vs1_eas_ms).abs() > 0.03 * sp.vs1_eas_ms
        && cond.mass_kg >= 0.99 * c.aircraft.mtow_kg
    {
        issues.push(warn(
            "speeds.vs1_eas_ms",
            format!(
                "declared Vs1 {:.1} m/s differs from {:.1} m/s computed from CL max at {:.0} kg",
                sp.vs1_eas_ms, vs1, w
            ),
            "ALDER uses the computed value. Make speeds.vs1_eas_ms and aero.cl_max_clean agree.",
        ));
    }
    let man_upper = |v: f64| (RHO0 * v * v * aero.cl_max_clean / (2.0 * ws_pa)).min(n1);
    let stall_neg = |v: f64| -(RHO0 * v * v * cl_max_neg) / (2.0 * ws_pa);
    // Negative manoeuvre limit without the stall line, then with it (23.333(b)).
    let man_lower_flat = |v: f64| {
        if v <= sp.vc_eas_ms {
            n_neg
        } else {
            n_neg + (n_e - n_neg) * (v - sp.vc_eas_ms) / (sp.vd_eas_ms - sp.vc_eas_ms)
        }
    };
    let man_lower = |v: f64| stall_neg(v).max(man_lower_flat(v));
    let alts = gust_altitudes(sp);
    let alt = alts.as_slice();
    let div = gust_divisor(c.aircraft.cert_basis);
    let g_c = gust_point(
        div,
        w,
        s_m2,
        cbar_m,
        aero.cl_alpha_per_rad,
        sp.vc_eas_ms,
        50.0,
        25.0,
        alt,
    );
    let g_d = gust_point(
        div,
        w,
        s_m2,
        cbar_m,
        aero.cl_alpha_per_rad,
        sp.vd_eas_ms,
        25.0,
        12.5,
        alt,
    );
    // Rough-air gust at VB, commuter only (23.333(c)(1)(iii), 23.335(d)).
    let mut vb = None;
    let mut g_b = None;
    if cat == Category::Commuter {
        let probe = gust_point(
            div,
            w,
            s_m2,
            cbar_m,
            aero.cl_alpha_per_rad,
            1.0,
            66.0,
            38.0,
            alt,
        );
        let slope = probe.n_up - 1.0; // per m/s EAS, linear in V
                                      // Intersection of the CN max line with the rough-air gust line: V^2/vs1^2 = 1 + slope V.
        let v_int = vs1 * vs1 * (slope + (slope * slope + 4.0 / (vs1 * vs1)).sqrt()) / 2.0;
        let ng_c = g_c.n_up;
        let v_alt = vs1 * ng_c.sqrt();
        let v_min = v_int.min(v_alt).min(sp.vc_eas_ms);
        let v = sp.vb_eas_ms.unwrap_or(v_min);
        if v + 1e-9 < v_min {
            issues.push(err(
                "speeds.vb_eas_ms",
                format!(
                    "VB {:.1} m/s is below the minimum {:.1} m/s (23.335(d))",
                    v, v_min
                ),
                "Raise VB.",
            ));
        }
        g_b = Some(gust_point(
            div,
            w,
            s_m2,
            cbar_m,
            aero.cl_alpha_per_rad,
            v,
            66.0,
            38.0,
            alt,
        ));
        vb = Some(v);
    }
    // Gust lines through (0, 1), optional B, C and D.
    let mut up = vec![(0.0, 1.0)];
    let mut dn = vec![(0.0, 1.0)];
    if let (Some(v), Some(g)) = (vb, &g_b) {
        up.push((v, g.n_up));
        dn.push((v, g.n_down));
    }
    up.push((sp.vc_eas_ms, g_c.n_up));
    dn.push((sp.vc_eas_ms, g_c.n_down));
    up.push((sp.vd_eas_ms, g_d.n_up));
    dn.push((sp.vd_eas_ms, g_d.n_down));

    // Combined envelope. The airplane cannot carry more than CN max allows, so the gust line is
    // also limited by the stall lines (the regulation figure joins the stall curve to the gust line).
    let stall_pos = |v: f64| RHO0 * v * v * aero.cl_max_clean / (2.0 * ws_pa);
    let upper = |v: f64| stall_pos(v).min(n1.max(lerp(&up, v)));
    let lower = |v: f64| stall_neg(v).max(man_lower_flat(v).min(lerp(&dn, v)));

    // Boundary sample: dense grid plus every breakpoint.
    let mut vs: Vec<f64> = (0..=240).map(|i| sp.vd_eas_ms * i as f64 / 240.0).collect();
    vs.extend([vs1 * n1.sqrt(), vs_neg * n_neg.abs().sqrt(), sp.vc_eas_ms]);
    if let Some(v) = vb {
        vs.push(v);
    }
    vs.retain(|v| *v <= sp.vd_eas_ms);
    vs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    vs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let mut envelope: Vec<(f64, f64)> = vs.iter().map(|&v| (v, upper(v))).collect();
    envelope.extend(vs.iter().rev().map(|&v| (v, lower(v))));
    envelope.push(envelope[0]);
    let curve = |f: &dyn Fn(f64) -> f64| vs.iter().map(|&v| (v, f(v))).collect::<Vec<_>>();

    // Critical points: every corner of both constituent envelopes.
    let tol = 1e-6;
    let mut points = Vec::new();
    let mut add = |label: &str, kind, v: f64, n: f64, clause: &str, desc: &str, alt_m: f64| {
        let top = upper(v);
        let bot = lower(v);
        let governs = n >= top - tol || n <= bot + tol;
        points.push(VnPoint {
            label: label.to_string(),
            kind,
            v_eas_ms: v,
            n,
            clause: clause.to_string(),
            description: desc.to_string(),
            governs,
            altitude_m: alt_m,
        });
    };
    let va = vs1 * n1.sqrt();
    add(
        "A",
        PointKind::Maneuver,
        va,
        n1,
        "23.333(b)(1), 23.337(a), 23.335(c)",
        "Positive stall line meets the limit manoeuvring load factor (VA = Vs1 sqrt(n))",
        0.0,
    );
    if let Some(v) = sp.va_eas_ms {
        if v > va + 0.5 {
            add(
                "A'",
                PointKind::Maneuver,
                v,
                n1,
                "23.333(b)(1), 23.335(c)",
                "Declared design manoeuvring speed VA at the positive limit load factor",
                0.0,
            );
        }
    }
    add(
        "D",
        PointKind::Maneuver,
        sp.vd_eas_ms,
        n1,
        "23.333(b)(1)",
        "Positive limit manoeuvring load factor at VD",
        0.0,
    );
    add(
        "G",
        PointKind::Maneuver,
        vs_neg * n_neg.abs().sqrt(),
        n_neg,
        "23.333(b)(2), 23.337(b)",
        "Negative stall line meets the negative limit load factor",
        0.0,
    );
    add(
        "F",
        PointKind::Maneuver,
        sp.vc_eas_ms,
        n_neg,
        "23.333(b)(2), 23.337(b)",
        "Negative limit manoeuvring load factor at VC",
        0.0,
    );
    add(
        "E",
        PointKind::Maneuver,
        sp.vd_eas_ms,
        n_e,
        "23.333(b)(3)",
        if n_e == 0.0 {
            "Load factor 0 at VD (normal and commuter categories)"
        } else {
            "Load factor -1.0 at VD (utility and aerobatic categories)"
        },
        0.0,
    );
    if let (Some(v), Some(g)) = (vb, &g_b) {
        add(
            "B+",
            PointKind::Gust,
            v,
            g.n_up,
            "23.333(c)(1)(iii), 23.341(c), 23.335(d)",
            "66 ft/s rough-air up-gust at VB",
            g.altitude_m,
        );
        add(
            "B-",
            PointKind::Gust,
            v,
            g.n_down,
            "23.333(c)(1)(iii), 23.341(c), 23.335(d)",
            "66 ft/s rough-air down-gust at VB",
            g.altitude_m,
        );
    }
    add(
        "C+",
        PointKind::Gust,
        sp.vc_eas_ms,
        g_c.n_up,
        "23.333(c)(1)(i), 23.341(c)",
        "50 ft/s up-gust at VC",
        g_c.altitude_m,
    );
    add(
        "C-",
        PointKind::Gust,
        sp.vc_eas_ms,
        g_c.n_down,
        "23.333(c)(1)(i), 23.341(c)",
        "50 ft/s down-gust at VC",
        g_c.altitude_m,
    );
    add(
        "D+",
        PointKind::Gust,
        sp.vd_eas_ms,
        g_d.n_up,
        "23.333(c)(1)(ii), 23.341(c)",
        "25 ft/s up-gust at VD",
        g_d.altitude_m,
    );
    add(
        "D-",
        PointKind::Gust,
        sp.vd_eas_ms,
        g_d.n_down,
        "23.333(c)(1)(ii), 23.341(c)",
        "25 ft/s down-gust at VD",
        g_d.altitude_m,
    );

    VnDiagram {
        condition: cond.name.clone(),
        mass_kg: w,
        wing_loading_pa: ws_pa,
        vs1_eas_ms: vs1,
        vs_neg_eas_ms: vs_neg,
        points,
        envelope,
        maneuver_upper: curve(&man_upper),
        maneuver_lower: curve(&man_lower),
        gust_upper: up,
        gust_lower: dn,
    }
}

crate::cite_fields! {
    VnPoint { clause, description }
    VnDiagram { points }
    VnResult { clause_set, diagrams, assumptions, issues }
}
crate::cs_result!(VnResult);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gust_formula_hand_calculation() {
        // W/S 20 psf, sea level, mean chord 5 ft, a = 5/rad, 150 kt EAS, Ude 50 ft/s.
        // mu = 2*20 / (0.002377*5*5*32.174) = 20.918; Kg = 0.88*mu/(5.3+mu) = 0.70213;
        // n = 1 + Kg*50*150*5/(498*20) = 3.6434.
        let (n, kg, mu) = gust_load_factor_us(20.0, 0.002377, 5.0, 5.0, 150.0, 50.0);
        assert!((mu - 20.918).abs() < 1e-2, "{mu}");
        assert!((kg - 0.70213).abs() < 1e-4, "{kg}");
        assert!((n - 3.6434).abs() < 1e-3, "{n}");
    }

    #[test]
    fn limit_load_factor_23_337() {
        // 2.1 + 24000/(W+10000): W = 4409.2 lb -> 3.7656; light aircraft are capped at 3.8.
        let n = n_limit_positive(Category::GaNormal, 2000.0).unwrap();
        assert!((n - 3.7656).abs() < 1e-3, "{n}");
        assert_eq!(n_limit_positive(Category::GaNormal, 1000.0).unwrap(), 3.8);
        // 12,500 lb: 2.1 + 24000/22500 = 3.1667.
        let n = n_limit_positive(Category::GaNormal, 12_500.0 * 0.453_592_37).unwrap();
        assert!((n - 3.1667).abs() < 1e-3, "{n}");
        assert_eq!(n_limit_positive(Category::GaUtility, 1000.0), Some(4.4));
        assert_eq!(n_limit_positive(Category::GaAerobatic, 1000.0), Some(6.0));
        assert_eq!(n_limit_positive(Category::Transport, 1000.0), None);
    }

    #[test]
    fn min_speeds_23_335() {
        // W/S <= 20: Vc >= 33 sqrt(W/S) kt, Vd >= 1.40 Vc.
        let (vc, vd) = min_design_speeds_kt(Category::GaNormal, 16.0);
        assert!((vc - 132.0).abs() < 1e-9);
        assert!((vd - 184.8).abs() < 1e-9);
        // W/S = 100: factors reach 28.6 and 1.35.
        let (vc, vd) = min_design_speeds_kt(Category::GaNormal, 100.0);
        assert!((vc - 286.0).abs() < 1e-9);
        assert!((vd - 286.0 * 1.35).abs() < 1e-9);
    }

    #[test]
    fn gust_velocity_reduction() {
        assert_eq!(gust_velocity_fps(50.0, 25.0, 10_000.0), 50.0);
        assert_eq!(gust_velocity_fps(50.0, 25.0, 50_000.0), 25.0);
        assert!((gust_velocity_fps(50.0, 25.0, 35_000.0) - 37.5).abs() < 1e-12);
    }
}
