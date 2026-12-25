//! Special configurations of Part 23: canard and tandem wing airplanes (23.302, 23.341(b), 23.349(a)
//! and 23.423) and the flick (snap) manoeuvre of acrobatic airplanes (23.347(b)).
//!
//! Read from the printed pages of the 1 Jan 2017 edition of 14 CFR (govinfo PDF): 23.301(b) and
//! 23.302 (PDF p. 40, printed p. 216), 23.331 (p. 217), 23.341 (p. 220), 23.347 and 23.349 (p. 221),
//! 23.423 (p. 226). The regulation prints no loads for either configuration: the interference data and
//! the flick loads are the designer's ([`crate::contract::ForwardSurface`],
//! [`crate::contract::FlickManoeuvre`]), and without them the cases are reported as not computed.
//!
//! EASA: CS 23.301(b), 23.302, 23.331(b), 23.333(c), 23.341(b), 23.347(b), 23.349(a), 23.421 and
//! 23.423 (CS-23 Amendment 4, PDF pp. 30-40) state the same numbers and conditions. CS-23 takes the
//! SI gust formula ([`gust_divisor`]), and AMC 23.341(b) (p. 177) replaces the alleviation factor of
//! 23.341(c), which it calls not conservative for these configurations, by [`AMC_CANARD_KG`].
//!
//! Method for a canard or tandem pair (rigid airplane, both lifting surfaces):
//! * Balance: `L_f + L_a = n W` and the pitching moments about the CG, `M0` from each surface's
//!   section moment, equal `Iyy qdot` (zero for 23.421).
//! * Gust (23.341(b), rational): each surface takes `Kg Ude V a_i S_i / 498` with its interference
//!   factor (forward `1 + upwash`, aft `1 - downwash`), both at the same instant; the total is not
//!   taken below the 23.341(c) value with the contract lift slope. The forward surface meeting the gust
//!   before the aft one is covered by also reporting the pitch acceleration with its load alone.
//! * 23.423(a): the control increment at VA on the balanced 1 g loads, without the pitch response.
//!   23.423(b): the two equations above with the printed angular accelerations.

use crate::atmosphere::{isa, RHO0};
use crate::contract::{Category, CertBasis, Contract, Issue, Severity, Surface, SurfaceKind};
use crate::loading::{conditions, full_load_first, Condition};
use crate::units::*;
use crate::vn::{
    gust_altitudes, gust_divisor, gust_load_factor, gust_velocity_fps, PointKind, VnResult,
};

/// AMC 23.341(b): gust alleviation factor of canard and tandem wing configurations (CS-23).
pub const AMC_CANARD_KG: f64 = 1.2;

/// Loads on the two surfaces for one condition, N, up positive.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfacePair {
    pub condition: String,
    pub case: String,
    pub clause: String,
    pub v_eas_ms: f64,
    pub n: f64,
    pub forward_n: f64,
    pub aft_n: f64,
    /// Pitch angular acceleration, rad/s2, positive nose up.
    pub pitch_accel: f64,
}

/// One rational gust case (23.341(b)).
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceGust {
    pub pair: SurfacePair,
    /// Load factor of the rational sum and of 23.341(c); the larger magnitude is used.
    pub n_rational: f64,
    pub n_formula_c: f64,
    pub altitude_m: f64,
    /// Pitch acceleration with the forward surface's gust load alone (gust penetration), rad/s2.
    pub pitch_accel_forward_alone: f64,
}

/// Semi-span loads of the forward surface in an unsymmetrical condition (23.302(a), 23.349(a)).
#[derive(Clone, Debug, PartialEq)]
pub struct ForwardUnsymmetrical {
    pub condition: String,
    pub point: String,
    pub loaded_side_n: f64,
    pub other_side_n: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForwardAnalysis {
    pub surface: String,
    pub aft_surface: String,
    /// Spanwise station of the forward surface's mean chord, m (for root bending estimates).
    pub y_mean_m: f64,
    pub balance: Vec<SurfacePair>,
    pub gusts: Vec<SurfaceGust>,
    pub manoeuvres: Vec<SurfacePair>,
    pub unsymmetrical: Vec<ForwardUnsymmetrical>,
    /// Largest up and down load on the forward surface over all the cases, N.
    pub max_up_n: f64,
    pub max_down_n: f64,
}

/// One flick manoeuvre case (23.347(b)).
#[derive(Clone, Debug, PartialEq)]
pub struct FlickResult {
    pub name: String,
    pub v_eas_ms: f64,
    pub n: f64,
    pub wing_total_n: f64,
    pub htail_total_n: f64,
    /// Rolling moment of the asymmetry, N m, positive right wing up.
    pub rolling_moment_nm: f64,
    pub roll_accel: f64,
    /// Wing plus tail load minus `n W`: what the inertia of the masses reacts beyond `n`, N.
    pub unbalanced_force_n: f64,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpecialLoads {
    pub forward: Option<ForwardAnalysis>,
    pub flick: Vec<FlickResult>,
    pub assumptions: Vec<String>,
    pub not_computed: Vec<String>,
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

/// Mean aerodynamic chord quarter-point x, mean chord and mean-chord station of a surface.
fn geometry(s: &Surface) -> (f64, f64, f64) {
    let (x, mac) = crate::tail::x_ac_horizontal(s);
    let y = s.span_m / 6.0 * (1.0 + 2.0 * s.taper) / (1.0 + s.taper);
    (x, mac, y)
}

fn section_moment(s: &Surface, issues: &mut Vec<Issue>) -> f64 {
    s.cm_ac
        .or_else(|| s.airfoil.as_deref().and_then(crate::wing::naca4_cm_ac))
        .unwrap_or_else(|| {
            issues.push(issue(
                Severity::Warning,
                &format!("surfaces.{}.cm_ac", s.name),
                "no section moment; zero is used in the balance",
                "Give cm_ac or a NACA 4-digit airfoil.",
            ));
            0.0
        })
}

struct Pair<'a> {
    f: &'a Surface,
    a: &'a Surface,
    xf: f64,
    xa: f64,
    /// `cm_f S_f c_f + cm_a S_a c_a`, m3.
    m0: f64,
}

impl Pair<'_> {
    /// Loads `(forward, aft)` for load factor `n` and pitch acceleration `qdot` at speed `v`.
    fn solve(&self, cond: &Condition, n: f64, v: f64, qdot: f64, iyy: f64) -> (f64, f64) {
        let w = n * cond.mass_kg * G0;
        let m0 = 0.5 * RHO0 * v * v * self.m0;
        let lf = (w * (self.xa - cond.cg_m[0]) - m0 + iyy * qdot) / (self.xa - self.xf);
        (lf, w - lf)
    }
}

fn forward_analysis(
    c: &Contract,
    vn: &VnResult,
    assumptions: &mut Vec<String>,
    not_computed: &mut Vec<String>,
    issues: &mut Vec<Issue>,
) -> Result<ForwardAnalysis, Vec<Issue>> {
    let data = c.forward_surface.as_ref().expect("checked by caller");
    let fail = |path: &str, msg: &str, act: &str| vec![issue(Severity::Error, path, msg, act)];
    let f = c
        .surfaces
        .iter()
        .find(|s| s.name == data.surface)
        .ok_or_else(|| {
            fail(
                "forward_surface.surface",
                "no such surface",
                "Name a surface in [[surfaces]].",
            )
        })?;
    let a = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing && s.name != f.name)
        .ok_or_else(|| {
            fail(
                "surfaces",
                "no aft wing",
                "Add the aft wing to [[surfaces]].",
            )
        })?;
    let (xf, cf, yf) = geometry(f);
    let (mut xa, ca, _) = geometry(a);
    if xf >= xa {
        return Err(fail(
            "forward_surface.surface",
            "the forward surface is not ahead of the aft wing",
            "Check root_le_m of both surfaces.",
        ));
    }
    let tandem = f.kind == SurfaceKind::Wing;
    let mut m0 =
        section_moment(f, issues) * f.area_m2 * cf + section_moment(a, issues) * a.area_m2 * ca;
    // The fuselage moment is referred to the wing, which a tandem pair does not single out.
    if let Some((cm0, k)) = crate::wing::body_moment(c).filter(|_| !tandem) {
        m0 += cm0 * a.area_m2 * ca;
        xa -= k * ca;
    }
    let pair = Pair { f, a, xf, xa, m0 };
    let (s_ref, c_ref) = if tandem {
        let s = f.area_m2 + a.area_m2;
        (
            s,
            (f.area_m2 * f.area_m2 / f.span_m + a.area_m2 * a.area_m2 / a.span_m) / s,
        )
    } else {
        (a.area_m2, a.area_m2 / a.span_m)
    };
    let upwash = data.upwash_gradient_forward.unwrap_or(0.0);
    let af = data.lift_slope_per_rad * (1.0 + upwash) * pair.f.area_m2 / s_ref;
    let aa =
        data.aft_lift_slope_per_rad * (1.0 - data.downwash_gradient_aft) * pair.a.area_m2 / s_ref;
    let a_total = af + aa;
    let a_c = c
        .aero
        .as_ref()
        .map(|x| x.cl_alpha_per_rad)
        .ok_or_else(|| fail("aero", "missing", "Add [aero] with cl_alpha_per_rad."))?;
    let acro = c.aircraft.category == Category::GaAerobatic;
    let nm = vn.n_pos;
    let sp = &c.speeds;
    let alts = gust_altitudes(sp);
    let mut out = ForwardAnalysis {
        surface: f.name.clone(),
        aft_surface: a.name.clone(),
        y_mean_m: yf,
        balance: Vec::new(),
        gusts: Vec::new(),
        manoeuvres: Vec::new(),
        unsymmetrical: Vec::new(),
        max_up_n: 0.0,
        max_down_n: 0.0,
    };
    let row = |cond: &Condition,
               case: &str,
               clause: &str,
               v: f64,
               n: f64,
               loads: (f64, f64),
               qdot: f64| SurfacePair {
        condition: cond.name.clone(),
        case: case.to_string(),
        clause: clause.to_string(),
        v_eas_ms: v,
        n,
        forward_n: loads.0,
        aft_n: loads.1,
        pitch_accel: qdot,
    };
    for cond in conditions(c) {
        let Some(diag) = vn.diagrams.iter().find(|d| d.condition == cond.name) else {
            continue;
        };
        let (iyy_items, _) = crate::tail::inertias(c, &cond);
        let iyy = c
            .longitudinal
            .as_ref()
            .and_then(|l| l.iyy_kgm2)
            .unwrap_or(iyy_items);
        // 23.421 on every manoeuvre point of the envelope.
        for p in diag.points.iter().filter(|p| p.kind == PointKind::Maneuver) {
            let loads = pair.solve(&cond, p.n, p.v_eas_ms, 0.0, iyy);
            out.balance.push(row(
                &cond,
                &format!("balance at {}", p.label),
                "23.302, 23.421(a)",
                p.v_eas_ms,
                p.n,
                loads,
                0.0,
            ));
            if p.label == "A" || (acro && p.label == "F") {
                let other = if acro { 0.6 } else { 0.75 };
                out.unsymmetrical.push(ForwardUnsymmetrical {
                    condition: cond.name.clone(),
                    point: p.label.clone(),
                    loaded_side_n: 0.5 * loads.0,
                    other_side_n: other * 0.5 * loads.0,
                });
            }
        }
        // 23.341(b): rational gust loads on both surfaces.
        let w_n = cond.mass_kg * G0;
        let ws_psf = w_n / s_ref / PA_PER_PSF;
        let mut speeds = vec![
            ("VC", sp.vc_eas_ms, 50.0, 25.0),
            ("VD", sp.vd_eas_ms, 25.0, 12.5),
        ];
        if c.aircraft.category == Category::Commuter {
            match sp.vb_eas_ms {
                Some(vb) => speeds.push(("VB", vb, 66.0, 38.0)),
                None => not_computed.push(
                    "23.341(b) rough-air gust: give speeds.vb_eas_ms (commuter).".to_string(),
                ),
            }
        }
        for (name, v, ude0, ude50) in speeds {
            let (mut n_rat, mut n_c, mut alt) = (1.0, 1.0, 0.0);
            for &h in &alts {
                let rho = isa(h).density_kgm3 / KGM3_PER_SLUGFT3;
                let ude = gust_velocity_fps(ude0, ude50, m_to_ft(h));
                let g = |slope: f64| {
                    let cs23 = c.aircraft.cert_basis == CertBasis::Cs23;
                    let (n, kg, _) = gust_load_factor(
                        gust_divisor(c.aircraft.cert_basis),
                        ws_psf,
                        rho,
                        m_to_ft(c_ref),
                        slope,
                        ms_to_kt(v),
                        ude,
                    );
                    if cs23 {
                        1.0 + (n - 1.0) * AMC_CANARD_KG / kg
                    } else {
                        n
                    }
                };
                if g(a_total) > n_rat {
                    n_rat = g(a_total);
                    alt = h;
                }
                n_c = f64::max(n_c, g(a_c));
            }
            let inc = f64::max(n_rat, n_c) - 1.0;
            let (dlf, dla) = (inc * w_n * af / a_total, inc * w_n * aa / a_total);
            let base = pair.solve(&cond, 1.0, v, 0.0, iyy);
            for (sign, dir) in [(1.0, "up"), (-1.0, "down")] {
                let moment =
                    sign * (dlf * (cond.cg_m[0] - pair.xf) + dla * (cond.cg_m[0] - pair.xa));
                let qdot = moment / iyy;
                let p = row(
                    &cond,
                    &format!("{dir} gust at {name}"),
                    "23.341(a), (b), 23.333(c), 23.331(b)",
                    v,
                    1.0 + sign * inc,
                    (base.0 + sign * dlf, base.1 + sign * dla),
                    qdot,
                );
                out.gusts.push(SurfaceGust {
                    pair: p,
                    n_rational: 1.0 + sign * (n_rat - 1.0),
                    n_formula_c: 1.0 + sign * (n_c - 1.0),
                    altitude_m: alt,
                    pitch_accel_forward_alone: sign * dlf * (cond.cg_m[0] - pair.xf) / iyy,
                });
            }
        }
        // 23.423.
        let va = diag
            .points
            .iter()
            .find(|p| p.label == "A")
            .map(|p| p.v_eas_ms);
        let Some(va) = va else { continue };
        if let Some(pc) = &data.pitch_control {
            let ctrl = if pc.surface == pair.f.name {
                Some((pair.f, pair.xf, true))
            } else if pc.surface == pair.a.name {
                Some((pair.a, pair.xa, false))
            } else {
                None
            };
            if let Some((s, x, forward)) = ctrl {
                let base = pair.solve(&cond, 1.0, va, 0.0, iyy);
                let arm = cond.cg_m[0] - x;
                for (sense, deg, dir) in [
                    (1.0, pc.nose_up_deg, "nose-up"),
                    (-1.0, pc.nose_down_deg, "nose-down"),
                ] {
                    let inc = sense
                        * arm.signum()
                        * pc.cl_delta_per_rad
                        * deg.to_radians()
                        * 0.5
                        * RHO0
                        * va
                        * va
                        * s.area_m2;
                    let loads = if forward {
                        (base.0 + inc, base.1)
                    } else {
                        (base.0, base.1 + inc)
                    };
                    out.manoeuvres.push(row(
                        &cond,
                        &format!("sudden {dir} control at VA"),
                        "23.423(a)",
                        va,
                        1.0 + inc / w_n,
                        loads,
                        inc * arm / iyy,
                    ));
                }
            }
        }
        let checked: &[f64] = if va < sp.vd_eas_ms {
            &[va, sp.vd_eas_ms]
        } else {
            &[va]
        };
        for &v in checked {
            let qdot = 39.0 * nm * (nm - 1.5) / ms_to_kt(v);
            for (n, q, dir) in [(1.0, qdot, "nose-up"), (nm, -qdot, "nose-down")] {
                out.manoeuvres.push(row(
                    &cond,
                    &format!("checked manoeuvre, {dir} pitching"),
                    "23.423(b)",
                    v,
                    n,
                    pair.solve(&cond, n, v, q, iyy),
                    q,
                ));
            }
        }
    }
    let forward = out
        .balance
        .iter()
        .chain(out.gusts.iter().map(|g| &g.pair))
        .chain(&out.manoeuvres)
        .map(|p| p.forward_n);
    out.max_up_n = forward.clone().fold(0.0, f64::max);
    out.max_down_n = forward.fold(0.0, f64::min);
    assumptions.push(format!(
        "Canard/tandem: rigid airplane; lift acts at each mean-chord quarter point; reference area {s_ref:.2} m2 and chord {c_ref:.2} m for the gust mass ratio; rational lift slope {a_total:.3} against {a_c:.3} of 23.341(c). Data: {}.",
        data.data_source
    ));
    if c.aircraft.cert_basis == CertBasis::Cs23 {
        assumptions.push(format!(
            "AMC 23.341(b): Kg = {AMC_CANARD_KG} in place of the alleviation factor of 23.341(c), for both surfaces and for the 23.341(c) comparison."
        ));
    }
    assumptions.push("Pitch inertia from longitudinal.iyy_kgm2, else from the mass items (an under-estimate unless they carry their own inertia).".to_string());
    assumptions.push("23.423(a) is instantaneous, without the pitch response; the 23.423(b) rows solve lift and moment together, so both surfaces change.".to_string());
    assumptions.push(match crate::wing::body_moment(c).filter(|_| !tandem) {
        Some((cm0, k)) => format!("Fuselage pitching moment (aero.body_cm0 {cm0}, aero.body_dcm_dcl {k}) referred to the aft wing: its area, mean chord {:.2} m, aerodynamic centre and lift.", geometry(pair.a).1),
        None if crate::wing::body_moment(c).is_some() => "The fuselage pitching moment of aero.body_cm0 and body_dcm_dcl is NOT used in the tandem balance: a tandem pair has no single wing to refer it to.".into(),
        None => "The fuselage pitching moment is NOT included in the canard or tandem balance (aero.body_cm0 and aero.body_dcm_dcl include it for a canard).".into(),
    });
    if !data.flight_test_validated {
        issues.push(issue(
            Severity::Warning,
            "forward_surface.flight_test_validated",
            "23.301(b): canard and tandem load methods must be validated by flight test unless shown to be reliable or conservative",
            "Record the validation (or the showing) and set flight_test_validated.",
        ));
    }
    if data.pitch_control.is_none() {
        not_computed.push(
            "23.423(a) sudden pitch control: give forward_surface.pitch_control.".to_string(),
        );
    }
    not_computed.push("23.302(a) spanwise distribution and structure of the forward surface (only its total and semi-span loads are given; `alder loads` distributes the first wing and balances it with one other surface), and the Subpart D requirements.".to_string());
    not_computed.push("23.302(b) for elevators and trailing-edge devices on the forward surface: `alder controls`; flaps-extended balance and gust cases of the pair are not computed.".to_string());
    Ok(out)
}

fn flick(c: &Contract, assumptions: &mut Vec<String>) -> Vec<FlickResult> {
    if c.flick_manoeuvres.is_empty() {
        return Vec::new();
    }
    let conds = full_load_first(c);
    let Some(full) = conds.first() else {
        return Vec::new();
    };
    let y_of = |kind: SurfaceKind| {
        c.surfaces
            .iter()
            .find(|s| s.kind == kind)
            .map_or(0.0, |s| geometry(s).2)
    };
    let (yw, yh) = (y_of(SurfaceKind::Wing), y_of(SurfaceKind::Htail));
    let ixx = crate::ground::inertia(c, full)[0];
    assumptions.push(format!(
        "Flick manoeuvre loads are the designer's; each semi-span load acts at its mean-chord station (wing {yw:.2} m, tail {yh:.2} m, an estimate) on the full-load condition, Ixx = {ixx:.0} kg m2. They are additional to the 23.349(a) cases of `alder loads`."
    ));
    c.flick_manoeuvres
        .iter()
        .map(|m| {
            let wing = m.wing_left_n + m.wing_right_n;
            let tail = m.htail_left_n + m.htail_right_n;
            let mx =
                (m.wing_right_n - m.wing_left_n) * yw + (m.htail_right_n - m.htail_left_n) * yh;
            FlickResult {
                name: m.name.clone(),
                v_eas_ms: m.v_eas_ms,
                n: m.n,
                wing_total_n: wing,
                htail_total_n: tail,
                rolling_moment_nm: mx,
                roll_accel: if ixx > 0.0 { mx / ixx } else { 0.0 },
                unbalanced_force_n: wing + tail - m.n * full.mass_kg * G0,
                source: m.source.clone(),
            }
        })
        .collect()
}

/// Canard/tandem and flick loads of a Part 23 or CS-23 contract. `vn` is needed only with
/// `forward_surface`.
pub fn compute(c: &Contract, vn: Option<&VnResult>) -> Result<SpecialLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, vn))
}

fn compute_rules(c: &Contract, vn: Option<&VnResult>) -> Result<SpecialLoads, Vec<Issue>> {
    if !c.aircraft.cert_basis.is_part23() {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "the canard, tandem wing and flick manoeuvre paragraphs are in the normal-category rules (far23, cs23) only; the transport rules (far25, cs25) have none",
            "Use cert_basis = \"far23\" or \"cs23\".",
        )]);
    }
    let mut issues = Vec::new();
    let mut assumptions = Vec::new();
    let mut not_computed = Vec::new();
    let pair_like = c.surfaces.iter().any(|s| s.kind == SurfaceKind::Canard)
        || c.surfaces
            .iter()
            .filter(|s| s.kind == SurfaceKind::Wing)
            .count()
            > 1;
    let forward = match (&c.forward_surface, vn) {
        (Some(_), Some(vn)) => Some(forward_analysis(
            c,
            vn,
            &mut assumptions,
            &mut not_computed,
            &mut issues,
        )?),
        (Some(_), None) => {
            return Err(vec![issue(
                Severity::Error,
                "speeds",
                "the canard/tandem cases need the V-n diagram",
                "Run `alder vn` and fix its errors.",
            )])
        }
        (None, _) => {
            if pair_like {
                not_computed.push("23.302, 23.341(b), 23.423 (canard or tandem wing): give [forward_surface] (lift slopes, downwash, pitch control, data source).".to_string());
            }
            None
        }
    };
    let acro = c.aircraft.category == Category::GaAerobatic;
    let flick = flick(c, &mut assumptions);
    if flick.is_empty() && acro {
        not_computed.push("23.347(b) flick (snap) manoeuvre: give [[flick_manoeuvres]] if the airplane is certified for flick manoeuvres.".to_string());
        if c.aircraft.cert_basis == CertBasis::Cs23 {
            not_computed.push("AMC 23.347(b): its distribution for want of better data (CL max on one wing and none on the other at VA, the tailplane balancing load times 1.5 and 0.5) is not computed; enter it in [[flick_manoeuvres]].".to_string());
        }
    }
    if !flick.is_empty() && !acro {
        issues.push(issue(
            Severity::Warning,
            "flick_manoeuvres",
            "23.347(b) is for acrobatic category airplanes",
            "Check aircraft.category.",
        ));
    }
    Ok(SpecialLoads {
        forward,
        flick,
        assumptions,
        not_computed,
        issues,
    })
}

crate::cite_fields! {
    SurfacePair { case, clause }
    SurfaceGust { pair }
    ForwardAnalysis { balance, gusts, manoeuvres }
    SpecialLoads { forward, assumptions, not_computed, issues }
}
crate::cs_result!(SpecialLoads);

pub fn to_json(r: &SpecialLoads) -> String {
    use serde_json::json;
    let pair = |p: &SurfacePair| {
        json!({
            "condition": p.condition, "case": p.case, "clause": p.clause, "v_eas_ms": p.v_eas_ms,
            "n": p.n, "forward_n": p.forward_n, "aft_n": p.aft_n, "pitch_accel_rad_s2": p.pitch_accel})
    };
    let v = json!({
        "forward": r.forward.as_ref().map(|f| json!({
            "surface": f.surface, "aft_surface": f.aft_surface, "y_mean_m": f.y_mean_m,
            "max_up_n": f.max_up_n, "max_down_n": f.max_down_n,
            "balance": f.balance.iter().map(pair).collect::<Vec<_>>(),
            "gusts": f.gusts.iter().map(|g| json!({
                "loads": pair(&g.pair), "n_rational": g.n_rational, "n_formula_c": g.n_formula_c,
                "altitude_m": g.altitude_m,
                "pitch_accel_forward_alone_rad_s2": g.pitch_accel_forward_alone})).collect::<Vec<_>>(),
            "manoeuvres": f.manoeuvres.iter().map(pair).collect::<Vec<_>>(),
            "unsymmetrical": f.unsymmetrical.iter().map(|u| json!({
                "condition": u.condition, "point": u.point, "loaded_side_n": u.loaded_side_n,
                "other_side_n": u.other_side_n})).collect::<Vec<_>>()})),
        "flick": r.flick.iter().map(|k| json!({
            "name": k.name, "v_eas_ms": k.v_eas_ms, "n": k.n, "wing_total_n": k.wing_total_n,
            "htail_total_n": k.htail_total_n, "rolling_moment_nm": k.rolling_moment_nm,
            "roll_accel_rad_s2": k.roll_accel, "unbalanced_force_n": k.unbalanced_force_n,
            "source": k.source})).collect::<Vec<_>>(),
        "assumptions": r.assumptions,
        "not_computed": r.not_computed,
    });
    serde_json::to_string_pretty(&v).unwrap_or_default()
}
