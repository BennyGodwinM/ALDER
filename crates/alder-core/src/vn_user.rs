//! V-n diagram with user-defined limits (`cert_basis = "none"`).
//!
//! Military and special requirements (for example the MIL-A-8861 family) take their limit load
//! factors and speeds from the airplane specification, not from a formula. ALDER therefore accepts
//! them directly: positive and negative limit load factor, the load factor at VD on the negative
//! side, and optional gust velocities at VC and VD. Nothing in this module cites a regulation;
//! every point is labelled `user-defined` so reports cannot mistake it for a compliance result.
//!
//! The envelope shape is the common one: stall lines (CL max clean and negative) up to the limit
//! load factors, flat to VD, the negative side held to VC and then linear to the load factor at VD.
//! The gust lines use the rigid quasi-static formula `n = 1 + Kg Ude V a / (498 W/S)`.

use crate::atmosphere::{isa, RHO0};
use crate::contract::{Contract, Issue, SurfaceKind};
use crate::loading::conditions;
use crate::units::*;
use crate::vn::{err, gust_load_factor_us, lerp, warn, PointKind, VnDiagram, VnPoint, VnResult};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UserLimits {
    /// Positive limit load factor.
    pub n_pos: f64,
    /// Negative limit load factor (a negative number).
    pub n_neg: f64,
    /// Load factor at VD on the negative side (default 0).
    pub n_vd_neg: f64,
    /// Derived gust velocity at VC (ft/s), or `None` for no gust lines.
    pub ude_vc_fps: Option<f64>,
    /// Derived gust velocity at VD (ft/s).
    pub ude_vd_fps: Option<f64>,
    /// Derived gust velocity at `speeds.vg_eas_ms` (ft/s); needs that speed, else ignored.
    pub ude_vg_fps: Option<f64>,
}

pub const CLAUSE_SET: &str = "user-defined limits (no regulation applied)";

pub fn compute(c: &Contract, lim: &UserLimits) -> Result<VnResult, Vec<Issue>> {
    compute_with(c, lim, &|_| *lim)
}

/// Like [`compute`], but the limits for each loading condition come from `at_mass(mass_kg)`
/// (for example the constant n.W rule of MIL-A-8861B(AS) 3.1.1). `lim` is the basic set, used
/// for validation and the headline values.
pub fn compute_with(
    c: &Contract,
    lim: &UserLimits,
    at_mass: &dyn Fn(f64) -> UserLimits,
) -> Result<VnResult, Vec<Issue>> {
    compute_with_k(c, lim, at_mass, &|_| 1.0)
}

/// Like [`compute_with`], with a factor `k(v_eas_ms)` on CNmax along the positive stall line
/// (the buffet factor of MIL-A-8861B(AS) Figure 2).
pub fn compute_with_k(
    c: &Contract,
    lim: &UserLimits,
    at_mass: &dyn Fn(f64) -> UserLimits,
    k: &dyn Fn(f64) -> f64,
) -> Result<VnResult, Vec<Issue>> {
    let mut errs = Vec::new();
    if lim.n_pos <= 1.0 {
        errs.push(err(
            "n_pos",
            "must exceed 1",
            "Give the positive limit load factor, e.g. --n-pos 6.5.",
        ));
    }
    if lim.n_neg >= 0.0 {
        errs.push(err(
            "n_neg",
            "must be negative",
            "Give the negative limit load factor, e.g. --n-neg -3.",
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
    let Some(cl_neg) = aero.cl_max_neg else {
        errs.push(err(
            "aero.cl_max_neg",
            "missing",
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
    let cbar = s_m2 / wings[0].span_m;
    let rho_sl = isa(0.0).density_kgm3 / KGM3_PER_SLUGFT3;
    let mut diagrams = Vec::new();
    for cond in conditions(c) {
        let w = cond.mass_kg;
        let lim = &at_mass(w);
        let (n1, n_neg, n_e) = (lim.n_pos, lim.n_neg, lim.n_vd_neg);
        let ws_pa = w * G0 / s_m2;
        let vs1 = (2.0 * ws_pa / (RHO0 * aero.cl_max_clean)).sqrt();
        let vs_neg = (2.0 * ws_pa / (RHO0 * cl_neg)).sqrt();
        let a = aero.cl_alpha_per_rad;
        let ws_psf = ws_pa / PA_PER_PSF;
        let gust = |v: f64, ude: f64| {
            gust_load_factor_us(ws_psf, rho_sl, m_to_ft(cbar), a, ms_to_kt(v), ude).0
        };
        let mut up = vec![(0.0, 1.0)];
        let vg = sp.vg_eas_ms.filter(|v| *v > 0.0 && *v <= sp.vd_eas_ms);
        let vg_gust = lim.ude_vg_fps.zip(vg);
        if let Some((u, v)) = vg_gust {
            up.push((v, gust(v, u)));
        }
        if let Some(u) = lim.ude_vc_fps {
            up.push((sp.vc_eas_ms, gust(sp.vc_eas_ms, u)));
        }
        if let Some(u) = lim.ude_vd_fps {
            up.push((sp.vd_eas_ms, gust(sp.vd_eas_ms, u)));
        }
        up.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let dn: Vec<(f64, f64)> = up.iter().map(|p| (p.0, 2.0 - p.1)).collect();
        let has_gust = up.len() > 1;
        let stall_pos = |v: f64| k(v) * RHO0 * v * v * aero.cl_max_clean / (2.0 * ws_pa);
        let stall_neg = |v: f64| -(RHO0 * v * v * cl_neg) / (2.0 * ws_pa);
        let lower_flat = |v: f64| {
            if v <= sp.vc_eas_ms {
                n_neg
            } else {
                n_neg + (n_e - n_neg) * (v - sp.vc_eas_ms) / (sp.vd_eas_ms - sp.vc_eas_ms)
            }
        };
        let man_upper = |v: f64| stall_pos(v).min(n1);
        let man_lower = |v: f64| stall_neg(v).max(lower_flat(v));
        let upper = |v: f64| stall_pos(v).min(if has_gust { n1.max(lerp(&up, v)) } else { n1 });
        let lower = |v: f64| {
            stall_neg(v).max(if has_gust {
                lower_flat(v).min(lerp(&dn, v))
            } else {
                lower_flat(v)
            })
        };
        let mut vs: Vec<f64> = (0..=240).map(|i| sp.vd_eas_ms * i as f64 / 240.0).collect();
        let v_a = crate::milspec::corner_speed(vs1, n1, k);
        vs.extend([v_a, vs_neg * n_neg.abs().sqrt(), sp.vc_eas_ms]);
        vs.retain(|v| *v <= sp.vd_eas_ms);
        vs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        vs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let mut envelope: Vec<(f64, f64)> = vs.iter().map(|&v| (v, upper(v))).collect();
        envelope.extend(vs.iter().rev().map(|&v| (v, lower(v))));
        envelope.push(envelope[0]);
        let curve = |f: &dyn Fn(f64) -> f64| vs.iter().map(|&v| (v, f(v))).collect::<Vec<_>>();
        let mut points = Vec::new();
        let mut add = |label: &str, kind, v: f64, n: f64, desc: &str| {
            let governs = n >= upper(v) - 1e-6 || n <= lower(v) + 1e-6;
            points.push(VnPoint {
                label: label.into(),
                kind,
                v_eas_ms: v,
                n,
                clause: "user-defined".into(),
                description: desc.into(),
                governs,
                altitude_m: 0.0,
            });
        };
        let m = PointKind::Maneuver;
        add(
            "A",
            m,
            v_a,
            n1,
            "Positive stall line meets the user positive limit load factor",
        );
        add("D", m, sp.vd_eas_ms, n1, "Positive limit load factor at VD");
        add(
            "G",
            m,
            vs_neg * n_neg.abs().sqrt(),
            n_neg,
            "Negative stall line meets the user negative limit load factor",
        );
        add(
            "F",
            m,
            sp.vc_eas_ms,
            n_neg,
            "Negative limit load factor held to VC",
        );
        add("E", m, sp.vd_eas_ms, n_e, "Negative-side load factor at VD");
        if let Some(u) = lim.ude_vc_fps {
            let n = gust(sp.vc_eas_ms, u);
            add(
                "C+",
                PointKind::Gust,
                sp.vc_eas_ms,
                n,
                "User-defined up-gust at VC",
            );
            add(
                "C-",
                PointKind::Gust,
                sp.vc_eas_ms,
                2.0 - n,
                "User-defined down-gust at VC",
            );
        }
        if let Some((u, v)) = vg_gust {
            let n = gust(v, u);
            add("VG+", PointKind::Gust, v, n, "User-defined up-gust at VG");
            add(
                "VG-",
                PointKind::Gust,
                v,
                2.0 - n,
                "User-defined down-gust at VG",
            );
        }
        if let Some(u) = lim.ude_vd_fps {
            let n = gust(sp.vd_eas_ms, u);
            add(
                "D+",
                PointKind::Gust,
                sp.vd_eas_ms,
                n,
                "User-defined up-gust at VD",
            );
            add(
                "D-",
                PointKind::Gust,
                sp.vd_eas_ms,
                2.0 - n,
                "User-defined down-gust at VD",
            );
        }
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
        part: "user",
        n_pos: lim.n_pos,
        n_neg: lim.n_neg,
        n_at_vd_neg: lim.n_vd_neg,
        vc_min_eas_ms: 0.0,
        vd_min_eas_ms: 0.0,
        diagrams,
        assumptions: vec![
            "Limit load factors, VC, VD and any gust velocities are user-defined; no regulation is applied or cited.".into(),
            "CN max is taken equal to CL max.".into(),
            "Gust lines (if given) use the rigid quasi-static formula with sea-level density.".into(),
        ],
        issues: vec![warn(
            "aircraft.cert_basis",
            "user-defined envelope: results are not a regulatory compliance result",
            "Check the limits against the governing specification (for military aircraft, the airplane specification and the MIL-A-8861 / JSSG-2006 requirements).",
        )],
    })
}
