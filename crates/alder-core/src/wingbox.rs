//! Preliminary wing box section stresses and margins of safety from the critical-case spanwise loads.
//!
//! **Preliminary sizing, not substantiation.** ALDER is a loads tool: this module turns the
//! spanwise shear, bending moment and torque of `alder loads` into simple section stresses and
//! margins of safety for a user-defined two-spar box, with the user's material allowables. It does
//! not replace a finite element model, test evidence or a stress report.
//!
//! Idealisation (textbook thin-walled beam theory, T. H. G. Megson, *Aircraft Structures for
//! Engineering Students*; M. C. Y. Niu, *Airframe Stress Analysis and Sizing*; D. J. Peery,
//! *Aircraft Structures*; Bruhn, *Analysis and Design of Flight Vehicles Structures*):
//!
//! * **Bending.** Two lumped caps (areas `A_u`, `A_l`, depth `h` between centroids) carry the
//!   bending moment `M`. The neutral axis is the area centroid, `I = A_u A_l h^2 / (A_u + A_l)` and
//!   the cap stresses are `sigma_u = M / (A_u h)`, `sigma_l = M / (A_l h)`: the upper cap is in
//!   compression under positive (tip-up) bending. The skins carry the cap stress at their level.
//! * **Shear.** The shear force `V` is shared by the front and rear webs in proportion to their
//!   thickness (equal depth): `tau = V_i / (h t_i)`.
//! * **Torsion.** The closed cell carries the torque `T` by the Bredt-Batho formula,
//!   `q = T / (2 A_cell)`, `A_cell = b h`, uniform in skins and webs. The torque is taken about the
//!   elastic axis of the contract and that axis is assumed to be the shear centre of the box.
//!   The torsional flow and the shear flow are added in magnitude on both webs (conservative: the
//!   real flows add on one web and subtract on the other).
//! * **Strength.** Tension against the ultimate tensile strength at ultimate load; compression
//!   against the compressive yield strength at ultimate load (a crippling stand-in); shear against
//!   the ultimate shear strength; and yield against the yield strengths at limit load. Ultimate
//!   loads are limit loads times the ultimate factor.
//! * **Buckling.** Simply supported flat plates (Timoshenko & Gere, *Theory of Elastic Stability*):
//!   compression `sigma_E = k pi^2 E / (12 (1 - nu^2)) (t/b)^2` with `k = min_m (m b/a + a/(m b))^2`,
//!   shear `tau_E = ks pi^2 E / (12 (1 - nu^2)) (t/b)^2` with `ks = 5.34 + 4 (b/a)^2` (`a >= b`) or
//!   `4 + 5.34 (b/a)^2` (`a < b`), where `b` is the shorter side. Above half the yield strength
//!   the elastic value is reduced by the Johnson-Euler parabola `F (1 - F / (4 sigma_E))`. Skins
//!   under compression and shear also get the interaction `R_c + R_s^2 = 1` (Peery; Bruhn).
//!   No post-buckling or tension-field strength is credited.
//! * **Stiffener crippling.** Where a section gives `upper_stiffener` or `lower_stiffener`, the stringer
//!   is checked against Gerard's generalised crippling formulas (NACA TN 3784, equations (61), (75) and
//!   (A6), tables 13 to 15, read from the printed pages): `F_cc / F_cy = beta [ (g t^2 / A)
//!   (E / F_cy)^p ]^m` with `p = 1/2`, `m = 0.85`, `g = 2` flanges, `beta = 0.57` (extruded) or `0.59`
//!   (formed) for a one-corner angle; `p = 1/3`, `m = 0.75`, `g = 1`, `beta = 3.6` (extruded) or `3.3`
//!   (formed) for two corners; and `p = 1/2`, `m = 0.85`, `g = c` corners, `beta = 1.2` (extruded) or `1.1`
//!   (formed) for three or more.
//!   The result is capped at 0.75 `F_cy` (the printed cutoff beyond which the crippling stress is the
//!   buckling stress of the section, which ALDER does not compute). For a clad stringer
//!   (`cladding_fraction`) `E` is multiplied by the cladding factor of equation (66), printed p. 35. Needham's own paper (J. Aeronautical Sciences, 1954) was not available, so his
//!   method is used only as it is reported in TN 3784.
//! * **Column buckling.** Where the stiffener also gives `radius_of_gyration_m`, the stringer between
//!   ribs is checked as a column (Euler with Johnson's 2.0 parabola, NASA TM X-73306, section C1.3.2,
//!   read from the page image), cut off at the lower of the crippling and compressive yield stresses.
//! * **Joints.** See [`crate::boxjoint`].
//! * **Margin of safety** `MS = allowable / applied - 1`; negative means the check fails.
//! * **Printed sources of the beam theory.** `M / (A h)` and `V / h` are equations (4) and (5) of NACA
//!   TN 2661; `T / (2 A_cell)` is NASA TM X-73306, section B8.3.0 (both read from the page images).
//!   Comparisons with published examples and tests: `docs/src/validation/structures.md`.
//!
//! Not modelled: torsional instability of stringers, shear lag, secondary bending and prying at
//! joints, fastener tension, cut-outs, fatigue and damage tolerance, thermal and fuel-pressure loads, skin and web
//! plasticity beyond the Johnson-Euler cutoff, and a spanwise-varying section between stations.

use crate::boxjoint::{check_joint, JointLoad, FITTING_FACTOR};
use crate::contract::{Contract, Issue, Material, Severity, SpecialFactor, SurfaceKind};
use crate::wing::{Resultant, WingLoads};
use std::f64::consts::PI;

#[derive(Clone, Debug, PartialEq)]
pub struct BoxCheck {
    /// Element of the box, e.g. "upper cap".
    pub element: String,
    /// What is checked, e.g. "ultimate strength".
    pub check: String,
    /// Load direction or mode of the governing case: "tension", "compression" or "shear".
    pub mode: String,
    /// Governing applied stress (Pa), ultimate for ultimate checks and limit for yield checks.
    pub applied_pa: f64,
    /// Allowable stress (Pa) the applied stress is compared with.
    pub allowable_pa: f64,
    /// Margin of safety; infinite when nothing loads the element.
    pub margin: f64,
    /// Load case that governs.
    pub case: String,
    /// Textbook method behind the check.
    pub method: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SectionMargins {
    pub eta: f64,
    pub y_m: f64,
    /// One entry per element and check, at the governing case.
    pub checks: Vec<BoxCheck>,
    /// Smallest margin of the section and the index of its check.
    pub min_margin: f64,
    pub critical: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoxResult {
    pub surface: String,
    pub ultimate_factor: f64,
    pub sections: Vec<SectionMargins>,
    /// Section index and check index of the smallest margin of the whole box.
    pub critical: Option<(usize, usize)>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

impl BoxResult {
    pub fn critical_check(&self) -> Option<(&SectionMargins, &BoxCheck)> {
        self.critical
            .map(|(s, c)| (&self.sections[s], &self.sections[s].checks[c]))
    }
}

pub(crate) fn issue(
    sev: Severity,
    path: &str,
    msg: impl Into<String>,
    act: impl Into<String>,
) -> Issue {
    Issue {
        severity: sev,
        path: path.to_string(),
        message: msg.into(),
        action: act.into(),
    }
}

/// Allowables of one material, with the defaults named when the contract gave none.
#[derive(Clone, Debug, PartialEq)]
pub struct Allowables {
    pub name: String,
    pub e: f64,
    pub nu: f64,
    pub ftu: f64,
    pub fty: f64,
    pub fcy: f64,
    pub fsu: f64,
    pub fsy: f64,
}

pub fn allowables(m: &Material, notes: &mut Vec<String>) -> Allowables {
    let fcy = m.compressive_yield_pa.unwrap_or_else(|| {
        notes.push(format!(
            "'{}': compressive yield taken equal to the tensile yield (estimated); give structure.materials.compressive_yield_pa.",
            m.name
        ));
        m.yield_pa
    });
    let fsu = m.shear_ultimate_pa.unwrap_or_else(|| {
        notes.push(format!(
            "'{}': ultimate shear strength taken as 0.6 x the ultimate tensile strength (estimated); give structure.materials.shear_ultimate_pa.",
            m.name
        ));
        0.6 * m.ultimate_pa
    });
    let fsy = m.shear_yield_pa.unwrap_or_else(|| {
        notes.push(format!(
            "'{}': shear yield taken as yield / sqrt(3), von Mises (estimated); give structure.materials.shear_yield_pa.",
            m.name
        ));
        m.yield_pa / 3.0_f64.sqrt()
    });
    Allowables {
        name: m.name.clone(),
        e: m.youngs_modulus_pa,
        nu: m.poisson,
        ftu: m.ultimate_pa,
        fty: m.yield_pa,
        fcy,
        fsu,
        fsy,
    }
}

/// Buckling coefficient of a simply supported plate under uniform compression, panel length `a`
/// along the load and width `b` (Timoshenko & Gere): `k = min over m of (m b/a + a/(m b))^2`.
pub fn k_compression(a: f64, b: f64) -> f64 {
    // The expression is convex in m with its minimum (4) at m = a/b, so the two integers around it suffice.
    let m0 = (a / b).floor().max(1.0);
    [m0, m0 + 1.0]
        .iter()
        .map(|m| (m * b / a + a / (m * b)).powi(2))
        .fold(f64::MAX, f64::min)
}

/// Buckling coefficient of a simply supported plate in shear, sides `a` and `b` (either order).
pub fn k_shear(a: f64, b: f64) -> f64 {
    let (long, short) = if a >= b { (a, b) } else { (b, a) };
    5.34 + 4.0 * (short / long).powi(2)
}

/// Elastic plate buckling stress `k pi^2 E / (12 (1 - nu^2)) (t / b)^2`.
pub fn plate_elastic(k: f64, e: f64, nu: f64, t: f64, b: f64) -> f64 {
    k * PI * PI * e / (12.0 * (1.0 - nu * nu)) * (t / b).powi(2)
}

/// Parameters of Gerard's crippling formula for a stringer shape (NACA TN 3784).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CripplingParams {
    pub beta: f64,
    pub m: f64,
    /// Exponent of `E / F_cy` inside the bracket (1/2 or 1/3).
    pub p: f64,
    /// Flange or corner count `g` in `g t^2 / A`.
    pub g: f64,
    /// Largest `F_cc / F_cy` the formula is valid to; beyond it the crippling stress is the
    /// section buckling stress, which is not computed (the allowable is held at this value).
    pub cutoff: f64,
}

/// Gerard's coefficients by corner count and form (conservative picks from the printed tables).
pub fn crippling_params(st: &crate::contract::Stiffener) -> CripplingParams {
    use crate::contract::StiffenerForm::*;
    match st.corners {
        // Table 13: m = 0.85 for formed and extruded angles; beta_f 0.59 (formed, lowest listed) and
        // 0.57 (extruded, R/t = 1/2); two flanges.
        1 => CripplingParams {
            beta: if st.form == Extruded { 0.57 } else { 0.59 },
            m: 0.85,
            p: 0.5,
            g: 2.0,
            cutoff: 0.75,
        },
        // Equation (61) and table 14: m = 0.75, E/F_cy exponent 1/3; beta 3.6 extruded, 3.3 formed
        // (lowest listed).
        2 => CripplingParams {
            beta: if st.form == Extruded { 3.6 } else { 3.3 },
            m: 0.75,
            p: 1.0 / 3.0,
            g: 1.0,
            cutoff: 0.75,
        },
        // Equation (75): m = 0.85, g = number of corners; table 15: beta_c 1.2 extruded, 1.1 formed
        // (no increase of the corner yield; 1.3 is only for formed corners raised by over 25 %).
        c => CripplingParams {
            beta: if st.form == Extruded { 1.2 } else { 1.1 },
            m: 0.85,
            p: 0.5,
            g: c as f64,
            cutoff: 0.75,
        },
    }
}

/// Cladding reduction factor `eta = (1 + 3 (s_cl / s_cr) f) / (1 + 3 f)` of NACA TN 3784 equation
/// (66), which multiplies `E` in the crippling formulas; 1 without `cladding_fraction`.
pub fn cladding_factor(st: &crate::contract::Stiffener) -> f64 {
    let f = st.cladding_fraction.unwrap_or(0.0);
    (1.0 + 3.0 * st.cladding_stress_ratio.unwrap_or(0.0) * f) / (1.0 + 3.0 * f)
}

/// Gerard crippling stress `F_cc` of a stringer in the cap material (`E`, `F_cy`), and whether the
/// printed cutoff limited it.
pub fn crippling_stress(st: &crate::contract::Stiffener, e: f64, fcy: f64) -> (f64, bool) {
    let q = crippling_params(st);
    let e = e * cladding_factor(st);
    let x = q.g * st.thickness_m * st.thickness_m / st.area_m2 * (e / fcy).powf(q.p);
    let f = q.beta * x.powf(q.m);
    if f > q.cutoff {
        (q.cutoff * fcy, true)
    } else {
        (f * fcy, false)
    }
}

/// Critical stress of a torsionally stable column of length `length`, radius of gyration `rho` and
/// end fixity `c`: Euler `c pi^2 E / (length/rho)^2`, and below half of `cutoff` (the lower of the
/// crippling and compressive yield stresses) Johnson's 2.0 parabola (NASA TM X-73306, Fig. C1.3.2-3).
pub fn column_stress(e: f64, cutoff: f64, length: f64, rho: f64, c: f64) -> f64 {
    let euler = c * PI * PI * e / (length / rho).powi(2);
    johnson_euler(euler, cutoff)
}

/// Johnson-Euler plasticity cutoff: the elastic stress up to half of `f`, then `f (1 - f / (4 s))`.
pub fn johnson_euler(sigma_e: f64, f: f64) -> f64 {
    if sigma_e <= 0.5 * f {
        sigma_e
    } else {
        f * (1.0 - f / (4.0 * sigma_e))
    }
}

pub(crate) fn margin(allow: f64, applied: f64) -> f64 {
    if applied.abs() < 1e-9 {
        f64::INFINITY
    } else {
        allow / applied.abs() - 1.0
    }
}

/// Stress and margin result of one load state at one section: returns checks keyed by
/// (element, check). `factor` scales the limit load to the load the check applies to.
pub fn check_section(
    s: &crate::contract::WingBoxSection,
    cap: &Allowables,
    skin: &Allowables,
    web: &Allowables,
    limit: &Resultant,
    ult: f64,
) -> Vec<BoxCheck> {
    let (m_lim, v_lim, t_lim) = (limit.bending_nm, limit.shear_n, limit.torsion_nm);
    let out = std::cell::RefCell::new(Vec::new());
    let h = s.depth_m;
    let a = s.rib_pitch_m.unwrap_or(s.width_m);
    let bp = s.panel_width_m.unwrap_or(s.width_m);
    let cell = s.width_m * s.depth_m;

    // Bending stress (positive tension) at limit load in the caps and the skins.
    let sig_u_lim = -m_lim / (s.upper_cap_area_m2 * h);
    let sig_l_lim = m_lim / (s.lower_cap_area_m2 * h);

    let push = |element: &str, check: &str, mode: &str, applied: f64, allow: f64, method: &str| {
        out.borrow_mut().push(BoxCheck {
            element: element.to_string(),
            check: check.to_string(),
            mode: mode.to_string(),
            applied_pa: applied.abs(),
            allowable_pa: allow,
            margin: margin(allow, applied),
            case: String::new(),
            method: method.to_string(),
        })
    };

    // Caps.
    for (name, sig) in [("upper cap", sig_u_lim), ("lower cap", sig_l_lim)] {
        let (mode, f_ult, f_yld) = if sig >= 0.0 {
            ("tension", cap.ftu, cap.fty)
        } else {
            ("compression", cap.fcy, cap.fcy)
        };
        push(
            name,
            "ultimate strength",
            mode,
            sig * ult,
            f_ult,
            "sigma = M / (A h); allowable Ftu (tension) or Fcy (compression)",
        );
        push(
            name,
            "yield at limit",
            mode,
            sig,
            f_yld,
            "sigma = M / (A h) at limit load against the yield strength",
        );
    }

    // Stiffener crippling in the compressed skin, at ultimate load.
    for (name, st, sig) in [
        ("upper stiffener", &s.upper_stiffener, sig_u_lim),
        ("lower stiffener", &s.lower_stiffener, sig_l_lim),
    ] {
        if let (Some(st), true) = (st, sig < 0.0) {
            let (f_cc, _capped) = crippling_stress(st, cap.e, cap.fcy);
            push(
                name,
                "crippling",
                "compression",
                sig * ult,
                f_cc,
                "Gerard crippling F_cc/F_cy = beta [(g t^2/A)(E/F_cy)^p]^m (NACA TN 3784), capped at 0.75 F_cy",
            );
            // Column between ribs, cut off by the crippling stress.
            if let (Some(rho), Some(pitch)) = (st.radius_of_gyration_m, s.rib_pitch_m) {
                let f_col = column_stress(
                    cap.e,
                    f_cc.min(cap.fcy),
                    pitch,
                    rho,
                    s.end_fixity.unwrap_or(1.0),
                );
                push(
                    name,
                    "column buckling",
                    "compression",
                    sig * ult,
                    f_col,
                    "Euler column c pi^2 E / (L/rho)^2 with Johnson's 2.0 parabola from the crippling stress (NASA TM X-73306, Fig. C1.3.2-3)",
                );
            }
        }
    }

    // Torsion shear flow, uniform around the cell (Bredt-Batho).
    let q_t = t_lim.abs() / (2.0 * cell);

    // Skins: bending compression buckling, shear from torsion, interaction.
    for (name, sig, t) in [
        ("upper skin", sig_u_lim, s.upper_skin_thickness_m),
        ("lower skin", sig_l_lim, s.lower_skin_thickness_m),
    ] {
        let tau = q_t * ult / t;
        let k_c = k_compression(a, bp);
        let s_cr = johnson_euler(plate_elastic(k_c, skin.e, skin.nu, t, bp), skin.fcy);
        let k_s = k_shear(a, bp);
        let t_cr = johnson_euler(plate_elastic(k_s, skin.e, skin.nu, t, bp.min(a)), skin.fsy);
        push(
            name,
            "shear strength",
            "shear",
            tau,
            skin.fsu,
            "tau = T / (2 A_cell t) (Bredt-Batho); allowable Fsu",
        );
        push(
            name,
            "shear buckling",
            "shear",
            tau,
            t_cr,
            "simply supported plate, ks = 5.34 + 4 (b/a)^2, Johnson-Euler cutoff",
        );
        if sig < 0.0 {
            let sc = -sig * ult;
            push(
                name,
                "compression buckling",
                "compression",
                sc,
                s_cr,
                "simply supported plate, k = min_m (m b/a + a/(m b))^2, Johnson-Euler cutoff",
            );
            // Compression and shear interaction R_c + R_s^2 = 1.
            let (rc, rs) = (sc / s_cr, tau / t_cr);
            let f = if rc + rs < 1e-12 {
                f64::INFINITY
            } else {
                2.0 / (rc + (rc * rc + 4.0 * rs * rs).sqrt())
            };
            out.borrow_mut().push(BoxCheck {
                element: name.to_string(),
                check: "compression + shear interaction".to_string(),
                mode: "compression".to_string(),
                applied_pa: sc,
                allowable_pa: s_cr,
                margin: f - 1.0,
                case: String::new(),
                method:
                    "R_c + R_s^2 = 1 (Peery; Bruhn), MS = 2 / (R_c + sqrt(R_c^2 + 4 R_s^2)) - 1"
                        .into(),
            });
        }
    }

    // Webs: shear shared by thickness plus the torsional flow.
    let (tf, tr) = (s.front_web_thickness_m, s.rear_web_thickness_m);
    for (name, t) in [("front web", tf), ("rear web", tr)] {
        let v_i = v_lim.abs() * t / (tf + tr);
        let tau_lim = v_i / (h * t) + q_t / t;
        let tau = tau_lim * ult;
        let k_s = k_shear(a, h);
        let t_cr = johnson_euler(plate_elastic(k_s, web.e, web.nu, t, h.min(a)), web.fsy);
        push(
            name,
            "shear strength",
            "shear",
            tau,
            web.fsu,
            "tau = V_i / (h t) + T / (2 A_cell t); allowable Fsu",
        );
        push(
            name,
            "yield at limit",
            "shear",
            tau_lim,
            web.fsy,
            "tau at limit load against the shear yield strength",
        );
        push(
            name,
            "shear buckling",
            "shear",
            tau,
            t_cr,
            "simply supported plate, ks = 5.34 + 4 (b/a)^2, Johnson-Euler cutoff; no tension field",
        );
    }
    // Fastened joints.
    for j in &s.joints {
        use crate::contract::JointElement::*;
        let (sigma, q, t, area, sheet) = match j.element {
            UpperSkin => (sig_u_lim, q_t, s.upper_skin_thickness_m, 0.0, skin),
            LowerSkin => (sig_l_lim, q_t, s.lower_skin_thickness_m, 0.0, skin),
            FrontWeb | RearWeb => {
                let t = if j.element == FrontWeb { tf } else { tr };
                let q_v = v_lim.abs() * t / (tf + tr) / h;
                (0.0, q_v + q_t, t, 0.0, web)
            }
            UpperCap => (sig_u_lim, 0.0, 0.0, s.upper_cap_area_m2, cap),
            LowerCap => (sig_l_lim, 0.0, 0.0, s.lower_cap_area_m2, cap),
        };
        let load = JointLoad {
            sigma_pa: sigma,
            shear_flow_n_per_m: q,
            element_thickness_m: t,
            cap_area_m2: area,
        };
        out.borrow_mut().extend(check_joint(j, &load, sheet, ult));
    }
    out.into_inner()
}

fn interp(w: &WingLoads, st: &[Resultant], eta: f64) -> Resultant {
    let n = w.eta.len();
    let mut k = 0;
    while k + 2 < n && w.eta[k + 1] < eta {
        k += 1;
    }
    let (e0, e1) = (w.eta[k], w.eta[k + 1]);
    let f = if e1 > e0 {
        ((eta - e0) / (e1 - e0)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let l = |a: f64, b: f64| a + f * (b - a);
    let (a, b) = (&st[k], &st[k + 1]);
    Resultant {
        shear_n: l(a.shear_n, b.shear_n),
        mx_nm: l(a.mx_nm, b.mx_nm),
        my_nm: l(a.my_nm, b.my_nm),
        bending_nm: l(a.bending_nm, b.bending_nm),
        torsion_nm: l(a.torsion_nm, b.torsion_nm),
    }
}

pub fn compute(c: &Contract, w: &WingLoads) -> Result<BoxResult, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, w))
}

fn compute_rules(c: &Contract, w: &WingLoads) -> Result<BoxResult, Vec<Issue>> {
    let Some(b) = &c.wing_box else {
        return Err(vec![issue(
            Severity::Error,
            "wing_box",
            "the contract has no [wing_box] section",
            "Add [wing_box] with the cap, skin and web materials and at least one [[wing_box.sections]] entry (see docs/src/box.md).",
        )]);
    };
    if let Some(n) = &b.surface {
        if n != &w.surface {
            return Err(vec![issue(
                Severity::Error,
                "wing_box.surface",
                format!("the box is on '{n}' but the loads are for '{}'", w.surface),
                "Run alder box on a contract whose wing loads are for the box surface.",
            )]);
        }
    }
    let surf_ok = c
        .surfaces
        .iter()
        .any(|s| s.name == w.surface && s.kind == SurfaceKind::Wing);
    if !surf_ok {
        return Err(vec![issue(
            Severity::Error,
            "wing_box",
            "no wing surface for the box",
            "Add the wing to [[surfaces]].",
        )]);
    }
    evaluate(
        c,
        BoxInput {
            surface: &w.surface,
            path: "wing_box",
            materials: [&b.cap_material, &b.skin_material, &b.web_material],
            sections: &b.sections,
            span_m: w.y_m.last().copied().unwrap_or(0.0),
            ultimate_factor: w.ultimate_factor,
            assumptions: Vec::new(),
        },
        |eta| {
            w.cases
                .iter()
                .flat_map(|case| case.sides())
                .map(|(label, stations)| (label, interp(w, stations, eta)))
                .collect()
        },
    )
}

/// Raise one check to the highest special factor that applies to it (14 CFR 23.619 and 25.619:
/// only the highest applies, they are not multiplied). `joint` is the fitting factor the check
/// already carries if it is a joint check. A `bearings` factor applies to the bearing checks of
/// joints, `fittings`, `joints` and `attachments` to every joint check, `all` to every check.
pub(crate) fn apply_special(ck: &mut BoxCheck, joint: Option<f64>, factors: &[SpecialFactor]) {
    let bearing = joint.is_some() && ck.check.starts_with("bearing");
    let highest = factors
        .iter()
        .filter(|f| match f.applies_to.as_str() {
            "all" => true,
            "fittings" | "joints" | "attachments" => joint.is_some(),
            "bearings" => bearing,
            _ => false,
        })
        .max_by(|a, b| a.value.total_cmp(&b.value));
    let base = joint.unwrap_or(1.0);
    let Some(f) = highest.filter(|f| f.value > base) else {
        return;
    };
    // Every check is proportional to the load, so the margin scales exactly.
    let m = f.value / base;
    ck.applied_pa *= m;
    ck.margin = (ck.margin + 1.0) / m - 1.0;
    ck.method = format!(
        "{}; special factor {} ({}){}",
        ck.method,
        f.value,
        f.source,
        if joint.is_some() {
            " in place of the fitting factor"
        } else {
            ""
        }
    );
}

/// The assumption line naming the plugin's special factors, if it declares any.
pub(crate) fn special_note(c: &Contract) -> Option<String> {
    if c.special_factors.is_empty() {
        return None;
    }
    let list: Vec<String> = c
        .special_factors
        .iter()
        .map(|f| format!("{} {} on {} ({})", f.id, f.value, f.applies_to, f.source))
        .collect();
    Some(format!(
        "Plugin special factors: {}. Each check takes the highest that applies to it, not the product (14 CFR 23.619, 25.619); joint checks keep their own fitting factor when it is higher. Declared by the plugin author, not verified by ALDER.",
        list.join("; ")
    ))
}

/// One box to evaluate, on the wing or a tail.
pub(crate) struct BoxInput<'a> {
    pub surface: &'a str,
    /// Contract path used in messages.
    pub path: &'a str,
    /// Cap, skin and web material names.
    pub materials: [&'a String; 3],
    pub sections: &'a [crate::contract::WingBoxSection],
    /// Root-to-tip length the section `eta` refers to.
    pub span_m: f64,
    pub ultimate_factor: f64,
    /// Assumptions particular to this box, listed before the common ones.
    pub assumptions: Vec<String>,
}

/// Margins of every section of a box, each over the limit loads `loads_at(eta)` returns as
/// (case name, resultant).
pub(crate) fn evaluate(
    c: &Contract,
    b: BoxInput,
    loads_at: impl Fn(f64) -> Vec<(String, Resultant)>,
) -> Result<BoxResult, Vec<Issue>> {
    let mats: &[Material] = c
        .structure
        .as_ref()
        .map(|s| &s.materials[..])
        .unwrap_or(&[]);
    let find = |n: &str| mats.iter().find(|m| m.name == n);
    let [cap_name, skin_name, web_name] = b.materials;
    let (Some(cm), Some(sm), Some(wm)) = (find(cap_name), find(skin_name), find(web_name)) else {
        return Err(vec![issue(
            Severity::Error,
            b.path,
            "a box material is not in [structure].materials",
            "Add the materials with sourced allowables, or fix the names.",
        )]);
    };
    let mut notes = Vec::new();
    let cap = allowables(cm, &mut notes);
    let (skin, web) = (allowables(sm, &mut notes), allowables(wm, &mut notes));
    let mut sections = Vec::new();
    for sec in b.sections {
        let best = reduce(loads_at(sec.eta).into_iter().flat_map(|(label, lim)| {
            let mut v = check_section(sec, &cap, &skin, &web, &lim, b.ultimate_factor);
            for ck in v.iter_mut() {
                ck.case = label.clone();
                let joint = sec
                    .joints
                    .iter()
                    .find(|j| ck.element == format!("joint {}", j.name))
                    .map(|j| j.fitting_factor.unwrap_or(FITTING_FACTOR));
                apply_special(ck, joint, &c.special_factors);
            }
            v
        }));
        sections.push(SectionMargins::new(sec.eta, sec.eta * b.span_m, best));
    }
    let mut assumptions = b.assumptions;
    assumptions.extend([
        "PRELIMINARY SIZING, not a stress analysis: idealised two-spar box with lumped caps, shear in the webs and Bredt-Batho torsion in the closed cell.".to_string(),
        "Caps carry all bending (put stringers and effective skin into the cap areas); the skin carries the cap stress at its level.".to_string(),
        "The torque is about the elastic axis, taken as the shear centre of the box; the shear and torsion flows are added in magnitude on both webs (conservative).".to_string(),
        "Margins use ultimate loads (limit x ultimate factor) for strength and buckling, limit loads for yield; MS = allowable / applied - 1.".to_string(),
        "Compression strength uses the compressive yield strength as a crippling stand-in; plate buckling is simply supported with a Johnson-Euler plasticity cutoff and no post-buckling credit.".to_string(),
        "Loads are quasi-static critical cases; each section is evaluated at its own span station only.".to_string(),
        "Stringer crippling uses Gerard's empirical formulas (NACA TN 3784) where a stiffener is given, capped at 0.75 Fcy, with the cladding factor of its equation (66) only where cladding_fraction is given. A stringer column check is made where a radius of gyration is given, and joint checks where joints are listed. Not modelled: torsional instability of stringers, shear lag, fastener tension, prying and secondary bending at joints, cut-outs, fatigue and damage tolerance, thermal and fuel pressure loads.".to_string(),
    ]);
    assumptions.extend(special_note(c));
    Ok(finish(
        b.surface,
        b.path,
        b.ultimate_factor,
        sections,
        assumptions,
        notes,
    ))
}

impl SectionMargins {
    /// A section from its enveloped checks, ordered by element and check.
    pub(crate) fn new(eta: f64, y_m: f64, mut checks: Vec<BoxCheck>) -> Self {
        for ck in checks.iter_mut() {
            if ck.margin.is_infinite() {
                ck.case = "not loaded".to_string();
            }
        }
        checks.sort_by_key(order);
        let (mut min_margin, mut critical) = (f64::INFINITY, None);
        for (i, ck) in checks.iter().enumerate() {
            if ck.margin < min_margin {
                min_margin = ck.margin;
                critical = Some(i);
            }
        }
        SectionMargins {
            eta,
            y_m,
            checks,
            min_margin,
            critical,
        }
    }
}

fn order(k: &BoxCheck) -> (usize, usize) {
    let e = [
        "upper cap",
        "lower cap",
        "upper stiffener",
        "lower stiffener",
        "stringer",
        "skin",
        "upper skin",
        "lower skin",
        "front web",
        "rear web",
    ]
    .iter()
    .position(|x| *x == k.element)
    .unwrap_or(10);
    let c = [
        "ultimate strength",
        "yield at limit",
        "tension ultimate",
        "tension yield at limit",
        "hoop tension",
        "compression ultimate",
        "crippling",
        "column buckling",
        "shear strength",
        "shear buckling",
        "compression buckling",
        "compression + shear interaction",
    ]
    .iter()
    .position(|x| *x == k.check)
    .unwrap_or(12);
    (e, c)
}

/// The governing (lowest margin) check of each element and check over all the load states.
pub(crate) fn reduce(checks: impl Iterator<Item = BoxCheck>) -> Vec<BoxCheck> {
    let mut best: Vec<BoxCheck> = Vec::new();
    for ck in checks {
        match best
            .iter_mut()
            .find(|x| x.element == ck.element && x.check == ck.check)
        {
            Some(x) => {
                if ck.margin < x.margin {
                    *x = ck;
                }
            }
            None => best.push(ck),
        }
    }
    best
}

/// The box result: critical check, warnings for estimated allowables and negative margins.
pub(crate) fn finish(
    surface: &str,
    path: &str,
    ultimate_factor: f64,
    sections: Vec<SectionMargins>,
    assumptions: Vec<String>,
    mut notes: Vec<String>,
) -> BoxResult {
    let mut seen = std::collections::HashSet::new();
    notes.retain(|n| seen.insert(n.clone()));
    let mut issues: Vec<Issue> = notes
        .into_iter()
        .map(|n| {
            issue(
                Severity::Warning,
                "structure.materials",
                n,
                "Check the allowable against its source.",
            )
        })
        .collect();
    let mut critical = None;
    let mut lo = f64::INFINITY;
    for (si, s) in sections.iter().enumerate() {
        if let Some(ci) = s.critical {
            if s.checks[ci].margin < lo {
                lo = s.checks[ci].margin;
                critical = Some((si, ci));
            }
        }
        for ck in s.checks.iter().filter(|k| k.margin < 0.0) {
            issues.push(issue(
                Severity::Warning,
                &format!("{path}.sections[eta={:.3}]", s.eta),
                format!(
                    "negative margin {:.2} on the {} {} ({})",
                    ck.margin, ck.element, ck.check, ck.case
                ),
                "Increase the section size or revisit the allowable; this is a preliminary check.",
            ));
        }
    }
    BoxResult {
        surface: surface.to_string(),
        ultimate_factor,
        sections,
        critical,
        assumptions,
        issues,
    }
}

/// JSON form of a result.
pub fn to_json(r: &BoxResult) -> String {
    serde_json::to_string_pretty(&to_value(r)).expect("json")
}

/// JSON form of the wing box (if any) with the tail boxes under `tail_boxes` and the fuselage under
/// `fuselage_box`, each only present when computed. Fuselage sections give `x_m` instead of `y_m`
/// and `eta`.
pub fn to_json_all(
    wing: Option<&BoxResult>,
    tails: &[BoxResult],
    fuselage: Option<&BoxResult>,
) -> String {
    let mut v = match wing {
        Some(r) => to_value(r),
        None => serde_json::json!({
            "status": "preliminary sizing, not a stress substantiation",
            "surface": null, "critical": null, "assumptions": [], "issues": [], "sections": [],
        }),
    };
    if !tails.is_empty() {
        v["tail_boxes"] = tails.iter().map(to_value).collect();
    }
    if let Some(f) = fuselage {
        let mut j = to_value(f);
        if let Some(secs) = j["sections"].as_array_mut() {
            for s in secs.iter_mut().filter_map(|s| s.as_object_mut()) {
                let x = s.remove("y_m");
                s.remove("eta");
                s.insert("x_m".into(), x.unwrap_or_default());
            }
        }
        if let Some(k) = j["critical"].as_object_mut() {
            k.remove("eta");
            k.insert("x_m".into(), f.critical_check().map(|(s, _)| s.y_m).into());
        }
        v["fuselage_box"] = j;
    }
    serde_json::to_string_pretty(&v).expect("json")
}

fn to_value(r: &BoxResult) -> serde_json::Value {
    use serde_json::{json, Value};
    let num = |x: f64| -> Value {
        if x.is_finite() {
            json!(x)
        } else {
            Value::Null
        }
    };
    let secs: Vec<Value> = r
        .sections
        .iter()
        .map(|s| {
            json!({
                "eta": s.eta, "y_m": s.y_m, "min_margin": num(s.min_margin),
                "checks": s.checks.iter().map(|k| json!({
                    "element": k.element, "check": k.check, "mode": k.mode,
                    "applied_pa": k.applied_pa, "allowable_pa": k.allowable_pa,
                    "margin": num(k.margin), "case": k.case, "method": k.method,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let v = json!({
        "status": "preliminary sizing, not a stress substantiation",
        "surface": r.surface, "ultimate_factor": r.ultimate_factor,
        "critical": r.critical_check().map(|(s, k)| json!({
            "eta": s.eta, "element": k.element, "check": k.check, "margin": num(k.margin), "case": k.case})),
        "assumptions": r.assumptions,
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "sections": secs,
    });
    v
}

crate::cite_fields! {
    BoxCheck { case, method }
    SectionMargins { checks }
    BoxResult { sections, assumptions, issues }
}
crate::cs_result!(BoxResult);
