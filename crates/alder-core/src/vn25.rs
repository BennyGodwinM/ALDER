//! V-n diagram for 14 CFR Part 25 (transport category).
//!
//! The manoeuvre envelope is exact: 25.331 (symmetric manoeuvres), 25.333(b), 25.335 and 25.337
//! as printed in the 14 CFR edition of 1 Jan 2017 (pages checked against the govinfo PDF, not the
//! eCFR text, which drops the figures).
//!
//! The GUST part is NOT a compliance method. 25.341 requires a dynamic analysis (discrete 1-cos
//! gusts of tuned length, 25.341(a), and continuous turbulence, 25.341(b)) that needs the
//! flexible-aircraft model. What ALDER gives instead is a preliminary rigid quasi-static estimate
//! with the Part 23 form `n = 1 + Kg Uds V a / (498 W/S)`, using the Part 25 reference gust
//! velocity Uref (25.341(a)(5)) and the flight profile alleviation factor Fg = 1 (conservative:
//! the real Fg is below 1). It is useful to size a first envelope and to see which condition
//! drives, and every result says so. `alder gust` (module `gust25`) adds the 1-cosine discrete gust
//! of 25.341(a) with Fg from 25.341(a)(6) and a rigid heave response; it still omits flexibility.

use crate::atmosphere::{isa, RHO0};
use crate::contract::{Category, Contract, Issue, SurfaceKind};
use crate::loading::conditions;
use crate::units::*;
use crate::vn::{err, gust_load_factor_us, lerp, warn, PointKind, VnDiagram, VnPoint, VnResult};

pub const CLAUSE_SET: &str = "14 CFR Part 25 (14 CFR edition of 1 Jan 2017); gust is a preliminary rigid estimate, not 25.341 compliance";

/// Limit manoeuvring load factor, 14 CFR 25.337(b): `2.1 + 24000/(W + 10000)`, W = maximum take-off
/// weight in lb, not less than 2.5 and not more than 3.8.
pub fn n_limit_positive(mtow_kg: f64) -> f64 {
    let w_lb = mtow_kg * G0 / 4.448_221_615_260_5;
    (2.1 + 24_000.0 / (w_lb + 10_000.0)).clamp(2.5, 3.8)
}

/// Reference gust velocity Uref (ft/s EAS), 25.341(a)(5)(i): 56 ft/s at sea level, reducing
/// linearly to 44 ft/s at 15,000 ft and then linearly to 20.86 ft/s at 60,000 ft.
pub fn uref_fps(alt_ft: f64) -> f64 {
    let h = alt_ft.clamp(0.0, 60_000.0);
    if h <= 15_000.0 {
        56.0 + (44.0 - 56.0) * h / 15_000.0
    } else {
        44.0 + (20.86 - 44.0) * (h - 15_000.0) / 45_000.0
    }
}

/// Rigid quasi-static gust load factor (up-gust) at one speed, the largest over the altitudes.
fn gust(
    w_kg: f64,
    s_m2: f64,
    cbar_m: f64,
    a: f64,
    v_ms: f64,
    scale: f64,
    altitudes_m: &[f64],
) -> (f64, f64) {
    let ws_psf = w_kg * G0 / s_m2 / PA_PER_PSF;
    let mut best = (1.0, 0.0);
    for &h in altitudes_m {
        let rho = isa(h).density_kgm3 / KGM3_PER_SLUGFT3;
        let ude = uref_fps(m_to_ft(h)) * scale;
        let (n, _, _) = gust_load_factor_us(ws_psf, rho, m_to_ft(cbar_m), a, ms_to_kt(v_ms), ude);
        if n > best.0 {
            best = (n, h);
        }
    }
    best
}

pub fn compute(c: &Contract) -> Result<VnResult, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c))
}

fn compute_rules(c: &Contract) -> Result<VnResult, Vec<Issue>> {
    let mut errs = Vec::new();
    if c.aircraft.category != Category::Transport {
        errs.push(err(
            "aircraft.category",
            format!(
                "category {:?} is not covered by Part 25 here",
                c.aircraft.category
            ),
            "Use category = \"transport\" with far25.",
        ));
    }
    let wings: Vec<_> = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .collect();
    if wings.is_empty() {
        errs.push(err(
            "surfaces",
            "no surface of kind \"wing\"",
            "Add the main wing to [[surfaces]].",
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
            "missing; the negative stall boundary needs it",
            "Give the maximum negative lift coefficient.",
        ));
        return Err(errs);
    };
    let sp = &c.speeds;
    if sp.vd_eas_ms <= sp.vc_eas_ms {
        errs.push(err("speeds", "VD must exceed VC", "Check the speeds."));
    }
    if !errs.is_empty() {
        return Err(errs);
    }
    let s_m2: f64 = wings.iter().map(|w| w.area_m2).sum();
    let cbar_m = s_m2 / wings[0].span_m;
    let n1 = n_limit_positive(c.aircraft.mtow_kg);
    let n_e = 0.0;
    let mut issues = vec![
        warn(
            "gust",
            "the gust points are a preliminary rigid quasi-static estimate, not a 25.341 means of compliance",
            "Run the discrete-gust and continuous-turbulence analysis of 25.341 on the flexible model before certification. `alder gust` gives the 1-cosine gust with Fg on a rigid airplane (still not a compliance method).",
        ),
    ];
    issues.extend(crate::basis::cs25_warning(
        c,
        "speeds.vd_eas_ms",
        "with a high speed protection function, CS 25.335(b)(1)(ii) sets VD from the greater of two protected upsets; neither is computed",
        "Take VD from the flight mechanics analysis.",
    ));
    let (n1, n_neg) = crate::speeds::lower_factors(c, n1, -1.0, &mut issues);
    crate::speeds::part25_dive_margin(c, &mut issues);
    let vs1_design = crate::speeds::stall_speed_clean(c.aircraft.mtow_kg, s_m2, aero.cl_max_clean);
    crate::speeds::check_va(c, vs1_design, n1, "25", &mut issues);
    let alts = crate::vn::gust_altitudes(sp);
    let mut diagrams = Vec::new();
    let mut vc_checked = false;
    for cond in conditions(c) {
        let w = cond.mass_kg;
        let ws_pa = w * G0 / s_m2;
        let vs1 = (2.0 * ws_pa / (RHO0 * aero.cl_max_clean)).sqrt();
        let vs_neg = (2.0 * ws_pa / (RHO0 * cl_max_neg)).sqrt();
        // VB, 25.335(d): VS1 sqrt(1 + Kg Uref VC a / (498 W/S)), not above VC.
        let (n_c, _) = gust(
            w,
            s_m2,
            cbar_m,
            aero.cl_alpha_per_rad,
            sp.vc_eas_ms,
            1.0,
            &alts,
        );
        let vb_min = (vs1 * n_c.sqrt()).min(sp.vc_eas_ms);
        let vb = sp.vb_eas_ms.unwrap_or(vb_min);
        if vb + 1e-9 < vb_min {
            issues.push(err(
                "speeds.vb_eas_ms",
                format!(
                    "VB {vb:.1} m/s is below the minimum {vb_min:.1} m/s (25.335(d)) at {}",
                    cond.name
                ),
                "Raise VB.",
            ));
        }
        if !vc_checked {
            vc_checked = true;
            // 25.335(a)(2): VC not less than VB + 1.32 Uref (knots and ft/s as printed), at every
            // altitude: VB and Uref change with height and VC is one EAS, so the largest sum governs.
            let (mut need, mut at_m) = (0.0, 0.0);
            for &h in &alts {
                let (n_h, _) = gust(
                    w,
                    s_m2,
                    cbar_m,
                    aero.cl_alpha_per_rad,
                    sp.vc_eas_ms,
                    1.0,
                    &[h],
                );
                let vb_h = sp.vb_eas_ms.unwrap_or((vs1 * n_h.sqrt()).min(sp.vc_eas_ms));
                let sum = ms_to_kt(vb_h) + 1.32 * uref_fps(m_to_ft(h));
                if sum > need {
                    (need, at_m) = (sum, h);
                }
            }
            // 25.335(a)(2): VC need not exceed VH.
            if let Some(vh) = sp.vh_eas_ms {
                need = need.min(ms_to_kt(vh));
            }
            if ms_to_kt(sp.vc_eas_ms) + 1e-9 < need {
                issues.push(err(
                    "speeds.vc_eas_ms",
                    format!(
                        "VC {:.1} kt is below VB + 1.32 Uref = {need:.1} kt (25.335(a)(2), at {:.0} ft) at {}",
                        ms_to_kt(sp.vc_eas_ms),
                        m_to_ft(at_m),
                        cond.name
                    ),
                    "Raise VC or lower VB.",
                ));
            }
        }
        let a = aero.cl_alpha_per_rad;
        let (nb, hb) = gust(w, s_m2, cbar_m, a, vb, 1.0, &alts);
        let (nc, hc) = gust(w, s_m2, cbar_m, a, sp.vc_eas_ms, 1.0, &alts);
        let (nd, hd) = gust(w, s_m2, cbar_m, a, sp.vd_eas_ms, 0.5, &alts);
        let up = vec![(0.0, 1.0), (vb, nb), (sp.vc_eas_ms, nc), (sp.vd_eas_ms, nd)];
        let dn: Vec<(f64, f64)> = up.iter().map(|p| (p.0, 2.0 - p.1)).collect();
        let stall_pos = |v: f64| RHO0 * v * v * aero.cl_max_clean / (2.0 * ws_pa);
        let stall_neg = |v: f64| -(RHO0 * v * v * cl_max_neg) / (2.0 * ws_pa);
        let lower_flat = |v: f64| {
            if v <= sp.vc_eas_ms {
                n_neg
            } else {
                n_neg + (n_e - n_neg) * (v - sp.vc_eas_ms) / (sp.vd_eas_ms - sp.vc_eas_ms)
            }
        };
        let man_upper = |v: f64| stall_pos(v).min(n1);
        let man_lower = |v: f64| stall_neg(v).max(lower_flat(v));
        let upper = |v: f64| stall_pos(v).min(n1.max(lerp(&up, v)));
        let lower = |v: f64| stall_neg(v).max(lower_flat(v).min(lerp(&dn, v)));
        let mut vs: Vec<f64> = (0..=240).map(|i| sp.vd_eas_ms * i as f64 / 240.0).collect();
        // The stall-line corner of the negative limit load factor (the n = -1 stall speed unless lowered).
        let vg = vs_neg * n_neg.abs().sqrt();
        vs.extend([vs1 * n1.sqrt(), vg, vb, sp.vc_eas_ms]);
        vs.retain(|v| *v <= sp.vd_eas_ms);
        vs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        vs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let mut envelope: Vec<(f64, f64)> = vs.iter().map(|&v| (v, upper(v))).collect();
        envelope.extend(vs.iter().rev().map(|&v| (v, lower(v))));
        envelope.push(envelope[0]);
        let curve = |f: &dyn Fn(f64) -> f64| vs.iter().map(|&v| (v, f(v))).collect::<Vec<_>>();
        let mut points = Vec::new();
        let mut add = |label: &str, kind, v: f64, n: f64, clause: &str, desc: &str, alt_m: f64| {
            let governs = n >= upper(v) - 1e-6 || n <= lower(v) + 1e-6;
            points.push(VnPoint {
                label: label.into(),
                kind,
                v_eas_ms: v,
                n,
                clause: clause.into(),
                description: desc.into(),
                governs,
                altitude_m: alt_m,
            });
        };
        let m = PointKind::Maneuver;
        let g = PointKind::Gust;
        add(
            "A",
            m,
            vs1 * n1.sqrt(),
            n1,
            "25.333(b), 25.335(c), 25.337(b)",
            "Positive stall line meets the limit manoeuvring load factor (VA >= VS1 sqrt(n))",
            0.0,
        );
        add(
            "D",
            m,
            sp.vd_eas_ms,
            n1,
            "25.333(b)",
            "Positive limit manoeuvring load factor at VD",
            0.0,
        );
        add(
            "G",
            m,
            vg,
            n_neg,
            "25.333(b), 25.337(b)",
            "Negative stall line meets the negative limit load factor",
            0.0,
        );
        add(
            "F",
            m,
            sp.vc_eas_ms,
            n_neg,
            "25.333(b), 25.337(b)",
            "Load factor -1.0 held to VC",
            0.0,
        );
        add(
            "E",
            m,
            sp.vd_eas_ms,
            n_e,
            "25.333(b)",
            "Load factor 0 at VD (linear from -1.0 at VC)",
            0.0,
        );
        let cl = "25.341(a) (preliminary rigid estimate)";
        add("B+", g, vb, nb, cl, "Up-gust Uref at VB, Fg = 1", hb);
        add(
            "B-",
            g,
            vb,
            2.0 - nb,
            cl,
            "Down-gust Uref at VB, Fg = 1",
            hb,
        );
        add(
            "C+",
            g,
            sp.vc_eas_ms,
            nc,
            cl,
            "Up-gust Uref at VC, Fg = 1",
            hc,
        );
        add(
            "C-",
            g,
            sp.vc_eas_ms,
            2.0 - nc,
            cl,
            "Down-gust Uref at VC, Fg = 1",
            hc,
        );
        add(
            "D+",
            g,
            sp.vd_eas_ms,
            nd,
            cl,
            "Up-gust Uref/2 at VD, Fg = 1",
            hd,
        );
        add(
            "D-",
            g,
            sp.vd_eas_ms,
            2.0 - nd,
            cl,
            "Down-gust Uref/2 at VD, Fg = 1",
            hd,
        );
        diagrams.push(VnDiagram {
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
        });
    }
    Ok(VnResult {
        clause_set: CLAUSE_SET.to_string(),
        category: c.aircraft.category,
        part: "25",
        n_pos: n1,
        n_neg,
        n_at_vd_neg: n_e,
        vc_min_eas_ms: 0.0,
        vd_min_eas_ms: 0.0,
        diagrams,
        assumptions: vec![
            "Manoeuvre envelope: 25.333(b), 25.335(c), 25.337; n from MTOW (not the condition mass).".into(),
            "Gust: rigid quasi-static n = 1 + Kg Uref V a/(498 W/S) with Kg from the Part 23 mass ratio and Fg = 1. Not 25.341 (dynamic discrete gust and continuous turbulence are not modelled).".into(),
            "Uref 56 ft/s at sea level to 44 ft/s at 15,000 ft to 20.86 ft/s at 60,000 ft (25.341(a)(5)); half at VD. Gust load factors are evaluated from sea level to the highest contract altitude (every 1,000 ft); the largest increment governs.".into(),
            "CN max is taken equal to CL max.".into(),
        ],
        issues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_load_factor_25_337() {
        // 2.1 + 24000/(10000 + W): small aircraft are floored at 2.5, W = 100,000 lb gives 2.3818 -> 2.5.
        assert_eq!(n_limit_positive(45_359.237), 2.5);
        // W = 5000 lb -> 3.7; light aircraft cap at 3.8.
        assert!((n_limit_positive(5000.0 * 0.453_592_37) - 3.7).abs() < 1e-9);
        assert_eq!(n_limit_positive(500.0), 3.8);
    }

    #[test]
    fn uref_profile() {
        assert_eq!(uref_fps(0.0), 56.0);
        assert!((uref_fps(15_000.0) - 44.0).abs() < 1e-12);
        assert!((uref_fps(60_000.0) - 20.86).abs() < 1e-12);
        assert!((uref_fps(7_500.0) - 50.0).abs() < 1e-12);
    }
}
