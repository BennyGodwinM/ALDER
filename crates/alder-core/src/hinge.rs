//! Flight-condition control surface loads, control system loads, tabs and secondary controls,
//! 14 CFR 23.391-23.415, 23.455, 23.459 and 25.391-25.415, 25.459.
//!
//! Read from rendered images of the printed pages of the 1 Jan 2017 edition: Part 23 pp. 223-225
//! (23.391-23.415) and pp. 229-230 (23.455, 23.459), Part 25 pp. 434-437 (25.391-25.415).
//!
//! The regulations print no hinge-moment coefficients. Every derivative, angle of attack, gearing
//! and device limit used here is the designer's (`[control_surfaces.hinge]`,
//! `[[control_surfaces.conditions]]`, `[[control_systems]]`); ALDER adds the aileron deflections of
//! 23.455(a) / 25.349(a) from `[aileron]` and the printed factors and pilot forces. Anything whose
//! data are missing is listed in [`FlightLoads::not_computed`].
//!
//! Sign convention: deflection and hinge moment positive trailing edge down (to one side for a
//! rudder); angle of attack positive when it loads the surface the same way as positive deflection.

use crate::atmosphere::RHO0;
use crate::contract::{
    CertBasis, Contract, ControlKind, ControlSurface, ControlSystem, Issue, PilotControl,
    SecondaryDevice, Severity, SpecialDeviceLoad, SurfaceKind, TabFunction,
};
use crate::controls::{AppendixA, GroundGustCase, PilotForce};
use crate::units::*;

const N_PER_LBF: f64 = 4.448_221_615_260_5;
const M_PER_IN: f64 = 0.0254;

/// Surface load reduced to what the pilot (or automatic or power device) can produce
/// (23.397(a), 25.397(b)), with the trim tab assisting where given (23.407, 25.407).
#[derive(Clone, Debug, PartialEq)]
pub struct LimitedLoad {
    pub delta_deg: f64,
    /// Trim tab deflection taken as assisting the pilot (0 when no tab data).
    pub tab_deg: f64,
    /// Hinge moment of one piece that the control system has to hold, N m.
    pub hinge_moment_nm: f64,
    pub normal_force_n: Option<f64>,
}

/// One surface in one flight condition.
#[derive(Clone, Debug, PartialEq)]
pub struct HingeCase {
    pub surface: String,
    pub kind: ControlKind,
    pub clause: String,
    /// Cases of one control kind with the same text act together.
    pub condition: String,
    pub v_eas_ms: f64,
    pub q_pa: f64,
    pub alpha_deg: f64,
    pub delta_deg: f64,
    /// Pieces in this state at the same time.
    pub pieces: u32,
    /// Hinge moment of one piece, N m.
    pub hinge_moment_nm: f64,
    /// Normal force of one piece, N; `None` without normal-force derivatives.
    pub normal_force_n: Option<f64>,
    pub limited: Option<LimitedLoad>,
    pub limit_note: Option<String>,
}

/// Aileron deflection of 23.455(a)(2) / 25.349(a).
#[derive(Clone, Debug, PartialEq)]
pub struct AileronDeflection {
    pub speed: &'static str,
    pub clause: String,
    pub v_eas_ms: f64,
    pub delta_deg: f64,
    pub roll_rate_rad_s: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DualLoad {
    /// Force of each pilot when they oppose each other, N (23.399(a), 25.399(a)).
    pub opposed_each_n: f64,
    /// Force of each pilot applied in the same direction, N (23.399(b), 25.399(b)).
    pub same_direction_each_n: f64,
    pub same_direction_moment_nm: f64,
}

/// Ground gust loads of a Part 25 control system, 25.415(e)-(g).
#[derive(Clone, Debug, PartialEq)]
pub struct GroundSystem {
    /// 1.25 x the largest ground gust hinge moment of the pieces together, N m.
    pub static_nm: f64,
    pub dynamic_factor: f64,
    pub stop_impact_factor: Option<f64>,
    /// Surfaces to locks or stops (25.415(f), (g)(1)), N m.
    pub surface_side_nm: f64,
    /// Stops to flight deck controls (25.415(g)(2)), N m; `None` without the gearing.
    pub cockpit_side_nm: Option<f64>,
    pub gust_lock: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SystemLoad {
    pub name: String,
    pub kind: ControlKind,
    pub clause: String,
    /// Factor on computed hinge moments (1.25, or the Part 23 designer's value).
    pub factor: f64,
    /// Largest computed hinge moment of the pieces together, N m, and its condition.
    pub computed_nm: Option<f64>,
    pub condition: Option<String>,
    /// Most the pilot, autopilot or power devices can produce, N m (need not be exceeded).
    pub cap_nm: Option<f64>,
    /// Moment from the minimum pilot forces, N m (not less than).
    pub floor_nm: Option<f64>,
    /// Control system limit load as a surface hinge moment, N m.
    pub design_nm: Option<f64>,
    pub governed_by: &'static str,
    /// Pilot force that goes with `design_nm` (at most the table maximum), N.
    pub pilot_force_n: Option<f64>,
    /// Surface horn force from the larger of `design_nm` and the dual same-direction moment, N.
    pub horn_force_n: Option<f64>,
    pub dual: Option<DualLoad>,
    pub ground: Option<GroundSystem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TabLoad {
    pub tab: String,
    pub function: TabFunction,
    pub clause: String,
    pub condition: String,
    pub v_eas_ms: f64,
    pub tab_deg: f64,
    /// Magnitudes for one piece.
    pub normal_force_n: f64,
    pub hinge_moment_nm: Option<f64>,
    pub pieces: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SecondaryLoad {
    pub name: String,
    pub device: SecondaryDevice,
    pub clause: String,
    pub force_n: Option<f64>,
    pub torque_nm: Option<f64>,
    pub basis: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct FlightLoads {
    pub aileron_deflections: Vec<AileronDeflection>,
    pub cases: Vec<HingeCase>,
    pub systems: Vec<SystemLoad>,
    pub tabs: Vec<TabLoad>,
    pub secondary: Vec<SecondaryLoad>,
    pub special: Vec<SpecialDeviceLoad>,
    pub assumptions: Vec<String>,
    pub not_computed: Vec<String>,
    pub issues: Vec<Issue>,
}

fn warning(path: impl Into<String>, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

fn q_of(v: f64) -> f64 {
    0.5 * RHO0 * v * v
}

/// Hinge moment and normal force of one piece at angles in radians.
fn surface_load(cs: &ControlSurface, q: f64, alpha: f64, delta: f64) -> Option<(f64, Option<f64>)> {
    let h = cs.hinge.as_ref()?;
    let hm = (h.ch0 + h.ch_alpha_per_rad * alpha + h.ch_delta_per_rad * delta)
        * q
        * cs.area_m2
        * cs.mean_chord_m;
    let n = match (h.cn_alpha_per_rad, h.cn_delta_per_rad) {
        (Some(a), Some(d)) => Some((h.cn0 + a * alpha + d * delta) * q * cs.area_m2),
        _ => None,
    };
    Some((hm, n))
}

/// Pilot force row of the table for a control system.
fn row(s: &ControlSystem) -> &'static str {
    match (s.kind, s.pilot_control) {
        (ControlKind::Aileron, PilotControl::Stick) => "aileron stick",
        (ControlKind::Aileron, PilotControl::Wheel) => "aileron wheel (x D)",
        (ControlKind::Elevator, PilotControl::Stick) => "elevator stick",
        (ControlKind::Elevator, PilotControl::Wheel) => "elevator wheel, symmetrical",
        _ => "rudder pedals",
    }
}

pub(crate) struct Effort {
    /// Table maximum and minimum pilot force, N.
    f_max: f64,
    f_min: f64,
    /// Surface moment per newton of pilot force including boost.
    gear: Option<f64>,
    /// Limit on the surface load (397), N m.
    pub(crate) airload_limit: Option<f64>,
    /// Limit on the system load (395), N m.
    system_cap: Option<f64>,
}

pub(crate) fn effort(s: &ControlSystem, part25: bool, pilot: &[PilotForce]) -> Effort {
    let p = pilot.iter().find(|p| p.control == row(s));
    let f_max = p.and_then(|p| p.max_n).unwrap_or(0.0);
    let f_min = p.and_then(|p| p.min_n).unwrap_or(0.0);
    let gear = s.gearing_m.map(|g| g * s.boost_ratio.unwrap_or(1.0));
    let two_thirds = part25 && s.reliable_hinge_data && s.kind != ControlKind::Rudder;
    let larger = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    };
    // Without a gearing the pilot's share is unknown, so only the power devices can bound the load.
    let (airload_limit, system_cap) = match gear {
        Some(g) => {
            let devices = larger(s.autopilot_hinge_moment_nm, s.power_hinge_moment_nm);
            let air = f_max * g * if two_thirds { 2.0 / 3.0 } else { 1.0 };
            (larger(Some(air), devices), larger(Some(f_max * g), devices))
        }
        None => (s.power_hinge_moment_nm, s.power_hinge_moment_nm),
    };
    Effort {
        f_max,
        f_min,
        gear,
        airload_limit,
        system_cap,
    }
}

/// Reduce the cases of one condition to the effort limit `limit` (N m over all pieces).
fn limit_group(c: &Contract, cases: &mut [HingeCase], idx: &[usize], limit: f64) {
    let surface = |name: &str| c.control_surfaces.iter().find(|s| s.name == name);
    let tab_moment = |k: &HingeCase| {
        surface(&k.surface)
            .and_then(|s| {
                let t = s.hinge.as_ref()?.trim_tab.as_ref()?;
                Some(
                    (t.ch_delta_per_rad * t.max_deflection_deg.to_radians()).abs()
                        * k.q_pa
                        * s.area_m2
                        * s.mean_chord_m,
                )
            })
            .unwrap_or(0.0)
    };
    let total: f64 = idx
        .iter()
        .map(|&i| cases[i].hinge_moment_nm.abs() * cases[i].pieces as f64)
        .sum();
    if total <= limit * (1.0 + 1e-12) {
        return;
    }
    let assist: f64 = idx
        .iter()
        .map(|&i| tab_moment(&cases[i]) * cases[i].pieces as f64)
        .sum();
    let r = ((limit + assist) / total).min(1.0);
    for &i in idx {
        let k = &cases[i];
        let Some(s) = surface(&k.surface) else {
            continue;
        };
        let Some(h) = s.hinge.as_ref() else { continue };
        let sign = k.hinge_moment_nm.signum();
        let target = r * k.hinge_moment_nm.abs();
        let (alpha, delta) = (k.alpha_deg.to_radians(), k.delta_deg.to_radians());
        let new_delta = if r >= 1.0 {
            delta
        } else {
            let qsc = k.q_pa * s.area_m2 * s.mean_chord_m;
            let d = (sign * target / qsc - h.ch0 - h.ch_alpha_per_rad * alpha) / h.ch_delta_per_rad;
            if !(d.is_finite() && d * delta >= -1e-12 && d.abs() <= delta.abs() + 1e-12) {
                cases[i].limit_note = Some(
                    "the pilot limit cannot be met by reducing the deflection; the unlimited load is kept"
                        .to_string(),
                );
                continue;
            }
            d
        };
        // The tab is set to the side whose moment opposes the surface hinge moment.
        let (tab, tab_hm, tab_cn) = match &h.trim_tab {
            Some(t) if t.ch_delta_per_rad != 0.0 => {
                let tab = -sign * t.ch_delta_per_rad.signum() * t.max_deflection_deg.to_radians();
                (
                    tab,
                    tab_moment(k),
                    t.cn_delta_per_rad.map(|x| x * tab * k.q_pa * s.area_m2),
                )
            }
            _ => (0.0, 0.0, None),
        };
        let n = surface_load(s, k.q_pa, alpha, new_delta)
            .and_then(|x| x.1)
            .map(|n| n + tab_cn.unwrap_or(0.0));
        cases[i].limited = Some(LimitedLoad {
            delta_deg: new_delta.to_degrees(),
            tab_deg: tab.to_degrees(),
            hinge_moment_nm: sign * (target - tab_hm).max(0.0),
            normal_force_n: n,
        });
    }
}

fn deflections(c: &Contract, part25: bool, n1: f64) -> Vec<AileronDeflection> {
    let Some(a) = &c.aileron else {
        return Vec::new();
    };
    let span: f64 = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .map_or(0.0, |s| s.span_m);
    let s = &c.speeds;
    let va = s.va_eas_ms.unwrap_or(s.vs1_eas_ms * n1.sqrt());
    let da = a.max_deflection_va_deg.unwrap_or(a.max_deflection_deg);
    let dc = if s.vc_eas_ms > va {
        da * va / s.vc_eas_ms
    } else {
        da
    };
    let dd = da * va / (3.0 * s.vd_eas_ms);
    [
        ("VA", va, da, "(i)", "(2)"),
        ("VC", s.vc_eas_ms, dc, "(ii)", "(3)"),
        ("VD", s.vd_eas_ms, dd, "(iii)", "(4)"),
    ]
    .into_iter()
    .map(|(name, v, d, i23, i25)| AileronDeflection {
        speed: name,
        clause: if part25 {
            format!("25.349(a){i25}")
        } else {
            format!("23.455(a)(2){i23}")
        },
        v_eas_ms: v,
        delta_deg: d,
        roll_rate_rad_s: if span > 0.0 {
            2.0 * v / span * a.cl_delta_per_rad * d.to_radians() / a.cl_p.abs()
        } else {
            0.0
        },
    })
    .collect()
}

#[allow(clippy::too_many_arguments)]
fn make_case(
    cs: &ControlSurface,
    clause: &str,
    condition: String,
    v: f64,
    alpha: f64,
    delta: f64,
    pieces: u32,
) -> Option<HingeCase> {
    let q = q_of(v);
    let (hm, n) = surface_load(cs, q, alpha, delta)?;
    Some(HingeCase {
        surface: cs.name.clone(),
        kind: cs.kind,
        clause: clause.to_string(),
        condition,
        v_eas_ms: v,
        q_pa: q,
        alpha_deg: alpha.to_degrees(),
        delta_deg: delta.to_degrees(),
        pieces,
        hinge_moment_nm: hm,
        normal_force_n: n,
        limited: None,
        limit_note: None,
    })
}

/// Flight-condition cases: the designer's conditions, and for ailerons the neutral symmetric points
/// of the V-n diagram and the rolling deflections.
fn flight_cases(c: &Contract, part25: bool, out: &mut FlightLoads) {
    let flight = if part25 { "25.391" } else { "23.391" };
    for cs in &c.control_surfaces {
        for cd in &cs.conditions {
            out.cases.extend(make_case(
                cs,
                flight,
                cd.name.clone(),
                cd.v_eas_ms,
                cd.alpha_deg.to_radians(),
                cd.delta_deg.to_radians(),
                cs.count,
            ));
        }
    }
    let ailerons: Vec<&ControlSurface> = c
        .control_surfaces
        .iter()
        .filter(|s| s.kind == ControlKind::Aileron)
        .collect();
    if ailerons.is_empty() {
        return;
    }
    let vn = match crate::vn::compute(c) {
        Ok(v) => v,
        Err(_) => {
            out.not_computed.push(
                "Aileron deflections and neutral-aileron loads (23.455, 25.349(a)): the V-n diagram cannot be computed (run `alder vn`)".to_string(),
            );
            return;
        }
    };
    out.aileron_deflections = deflections(c, part25, vn.n_pos);
    if c.aileron.is_none() {
        out.not_computed.push(format!(
            "Aileron deflections in unsymmetrical flight ({}): no [aileron] data",
            if part25 { "25.349(a)" } else { "23.455(a)(2)" }
        ));
    }
    if ailerons.iter().all(|s| s.hinge.is_none()) {
        return;
    }
    let s_wing: f64 = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .map(|s| s.area_m2)
        .sum();
    let Some(aero) = c.aero.as_ref().filter(|_| s_wing > 0.0) else {
        out.not_computed.push(
            "Aileron hinge moments in symmetric and rolling flight: the angle of attack needs [aero] cl_alpha_per_rad and a wing".to_string(),
        );
        return;
    };
    let alpha_of =
        |n: f64, mass: f64, v: f64| n * mass * G0 / (q_of(v) * s_wing * aero.cl_alpha_per_rad);
    let neutral = if part25 {
        "25.391, 25.331"
    } else {
        "23.455(a)(1)"
    };
    for cs in &ailerons {
        let points = vn
            .diagrams
            .iter()
            .flat_map(|d| d.points.iter().map(move |p| (d, p)))
            .filter(|(_, p)| p.v_eas_ms > 0.0)
            .filter_map(|(d, p)| {
                make_case(
                    cs,
                    neutral,
                    String::new(),
                    p.v_eas_ms,
                    alpha_of(p.n, d.mass_kg, p.v_eas_ms),
                    0.0,
                    cs.count,
                )
                .map(|k| (k, format!("V-n point {} n = {:.2}", p.label, p.n)))
            })
            .collect::<Vec<_>>();
        let by_h = |a: &&(HingeCase, String), b: &&(HingeCase, String)| {
            a.0.hinge_moment_nm.total_cmp(&b.0.hinge_moment_nm)
        };
        for (label, best) in [
            ("largest", points.iter().max_by(by_h)),
            ("smallest", points.iter().min_by(by_h)),
        ] {
            if let Some((k, at)) = best {
                let mut k = k.clone();
                k.condition =
                    format!("ailerons neutral, symmetric flight, {label} hinge moment ({at})");
                out.cases.push(k);
            }
        }
        let down_up = (cs.count / 2).max(1);
        for d in &out.aileron_deflections {
            for (nn, n) in [("0", 0.0), ("2/3 n1", 2.0 / 3.0 * vn.n_pos)] {
                let alpha = alpha_of(n, c.aircraft.mtow_kg, d.v_eas_ms);
                for sign in [1.0, -1.0] {
                    let delta = sign * d.delta_deg.to_radians();
                    let side = if sign > 0.0 { "down" } else { "up" };
                    let condition = format!("roll at {}, n = {nn}", d.speed);
                    if let Some(mut k) =
                        make_case(cs, &d.clause, condition, d.v_eas_ms, alpha, delta, down_up)
                    {
                        k.clause = format!("{} ({side} aileron)", d.clause);
                        out.cases.push(k);
                    }
                }
            }
        }
    }
    out.assumptions.push(format!(
        "Aileron angle of attack = n W / (q S CL_alpha) (airplane angle from zero lift; no wing twist, section zero-lift angle or roll-damping angle, which you can cover with your own conditions). Neutral ailerons: every V-n point, {neutral}. Rolling: the deflections of 23.455(a)(2) / 25.349(a) at n = 0 and 2/3 n1 = {:.2}; VC keeps the VA roll rate and VD one third of it; no allowance for control system stretch."
        , 2.0 / 3.0 * vn.n_pos
    ));
}

/// Indices of the cases of each (kind, condition).
fn groups(cases: &[HingeCase]) -> Vec<(ControlKind, String, Vec<usize>)> {
    let mut g: Vec<(ControlKind, String, Vec<usize>)> = Vec::new();
    for (i, k) in cases.iter().enumerate() {
        match g.iter_mut().find(|x| x.0 == k.kind && x.1 == k.condition) {
            Some(x) => x.2.push(i),
            None => g.push((k.kind, k.condition.clone(), vec![i])),
        }
    }
    g
}

/// Largest Appendix A hinge moment of the surfaces of one kind together (symmetrical loadings).
fn appendix_a_moment(c: &Contract, a: &AppendixA, kind: ControlKind) -> Option<f64> {
    let mut total = 0.0;
    let mut any = false;
    for cs in c.control_surfaces.iter().filter(|s| s.kind == kind) {
        let h = a
            .cases
            .iter()
            .filter(|k| k.surface == cs.name && !k.unsymmetrical)
            .filter_map(|k| k.hinge_moment_nm)
            .map(f64::abs)
            .fold(None, |m: Option<f64>, x| Some(m.map_or(x, |m| m.max(x))));
        if let Some(h) = h {
            total += h * cs.count as f64;
            any = true;
        }
    }
    any.then_some(total)
}

fn system_load(
    c: &Contract,
    part25: bool,
    s: &ControlSystem,
    e: &Effort,
    cases: &[HingeCase],
    appendix_a: Option<&AppendixA>,
    gust: &[GroundGustCase],
) -> SystemLoad {
    let factor = if part25 {
        1.25
    } else {
        s.hinge_moment_factor.unwrap_or(1.25)
    };
    let mut computed: Option<(f64, String)> = None;
    for (kind, name, idx) in groups(cases) {
        if kind != s.kind {
            continue;
        }
        let h: f64 = idx
            .iter()
            .map(|&i| cases[i].hinge_moment_nm.abs() * cases[i].pieces as f64)
            .sum();
        if computed.as_ref().is_none_or(|(m, _)| h > *m) {
            computed = Some((h, name));
        }
    }
    if let Some(h) = appendix_a.and_then(|a| appendix_a_moment(c, a, s.kind)) {
        if computed.as_ref().is_none_or(|(m, _)| h > *m) {
            computed = Some((h, "Appendix A loading (A23.11, A23.13(a))".to_string()));
        }
    }
    let floor = e.gear.map(|g| e.f_min * g);
    let mut governed_by = "not computed";
    let mut design = None;
    if let Some((h, _)) = &computed {
        design = Some(factor * h);
        governed_by = "factored hinge moment";
        if let Some(cap) = e.system_cap {
            if factor * h > cap {
                design = Some(cap);
                governed_by = "most the pilot or devices can produce";
            }
        }
    }
    if let Some(f) = floor {
        if design.is_none_or(|d| d < f) {
            design = Some(f);
            governed_by = "minimum pilot force";
        }
    }
    let pilot_force = match (design, e.gear) {
        (Some(d), Some(g)) => Some((d / g).min(e.f_max)),
        _ => None,
    };
    let dual = match (s.dual, pilot_force, e.gear) {
        (true, Some(f), Some(g)) => Some(DualLoad {
            opposed_each_n: (0.75 * f).max(e.f_min),
            same_direction_each_n: 0.75 * f,
            same_direction_moment_nm: 2.0 * 0.75 * f * g,
        }),
        _ => None,
    };
    let horn_force = match (s.horn_arm_m, design) {
        (Some(arm), Some(d)) => {
            Some(d.max(dual.as_ref().map_or(0.0, |x| x.same_direction_moment_nm)) / arm)
        }
        _ => None,
    };
    let ground = if part25 {
        ground_system(s, e, gust)
    } else {
        None
    };
    SystemLoad {
        name: s.name.clone(),
        kind: s.kind,
        clause: if part25 {
            "25.395, 25.397, 25.399"
        } else {
            "23.395, 23.397, 23.399"
        }
        .to_string(),
        factor,
        computed_nm: computed.as_ref().map(|x| x.0),
        condition: computed.map(|x| x.1),
        cap_nm: e.system_cap,
        floor_nm: floor,
        design_nm: design,
        governed_by,
        pilot_force_n: pilot_force,
        horn_force_n: horn_force,
        dual,
        ground,
    }
}

fn ground_system(s: &ControlSystem, e: &Effort, gust: &[GroundGustCase]) -> Option<GroundSystem> {
    let mut positions: Vec<(&str, f64)> = Vec::new();
    for g in gust.iter().filter(|g| g.kind == s.kind) {
        let h = g.hinge_moment_nm.abs() * g.pieces as f64;
        match positions.iter_mut().find(|p| p.0 == g.position) {
            Some(p) => p.1 += h,
            None => positions.push((&g.position, h)),
        }
    }
    let h = positions.iter().map(|p| p.1).fold(0.0, f64::max);
    if h <= 0.0 {
        return None;
    }
    let dynamic = s.gust_dynamic_factor.unwrap_or(1.6);
    let surface_side = 1.25 * h * dynamic * s.stop_impact_factor.unwrap_or(1.0);
    // 25.415(g)(2): each pilot alone at the maximum, or 0.75 of it each when both push together.
    let pilots = if s.dual { 1.5 } else { 1.0 };
    Some(GroundSystem {
        static_nm: 1.25 * h,
        dynamic_factor: dynamic,
        stop_impact_factor: s.stop_impact_factor,
        surface_side_nm: surface_side,
        cockpit_side_nm: e.gear.map(|g| surface_side.min(pilots * e.f_max * g)),
        gust_lock: s.gust_lock,
    })
}

fn tab_loads(c: &Contract, part25: bool, out: &mut FlightLoads) {
    let clause = if part25 { "25.409" } else { "23.409" };
    let mut computed = false;
    for cs in c
        .control_surfaces
        .iter()
        .filter(|s| s.kind == ControlKind::Tab)
    {
        let Some(t) = &cs.tab else {
            out.issues.push(warning(
                format!("control_surfaces.{}.tab", cs.name),
                format!("no tab data: the {clause} loads of this tab are not computed"),
                "Add [control_surfaces.tab] with function and cn_delta_per_rad.",
            ));
            continue;
        };
        let q_s = |v: f64| q_of(v) * cs.area_m2;
        let load = |v: f64, deg: f64| {
            let d = deg.to_radians().abs();
            (
                (t.cn0.abs() + t.cn_delta_per_rad.abs() * d) * q_s(v),
                t.ch_delta_per_rad
                    .map(|h| h.abs() * d * q_s(v) * cs.mean_chord_m),
            )
        };
        let best: Option<(String, f64, f64)> = match t.function {
            TabFunction::Trim => t.max_deflection_deg.map(|d| {
                let v = t.v_eas_ms.unwrap_or(c.speeds.vd_eas_ms);
                let at = if t.v_eas_ms.is_some() {
                    "your speed"
                } else {
                    "VD"
                };
                (format!("largest trim setting at {at}"), v, d)
            }),
            TabFunction::Balance | TabFunction::Servo => {
                let primary = c
                    .control_surfaces
                    .iter()
                    .find(|s| Some(&s.name) == t.primary.as_ref());
                let ratio = t.deflection_ratio.unwrap_or(0.0);
                let offset = t.trim_offset_deg.unwrap_or(0.0);
                primary.and_then(|p| {
                    let mut states: Vec<(String, f64, f64)> = out
                        .cases
                        .iter()
                        .filter(|k| k.surface == p.name)
                        .map(|k| {
                            // A servo tab follows what the pilot can actually move.
                            let d = match (&k.limited, t.function) {
                                (Some(l), TabFunction::Servo) => l.delta_deg,
                                _ => k.delta_deg,
                            };
                            (k.condition.clone(), k.v_eas_ms, d)
                        })
                        .collect();
                    if states.is_empty() {
                        states.extend(
                            p.conditions
                                .iter()
                                .map(|k| (k.name.clone(), k.v_eas_ms, k.delta_deg)),
                        );
                        if p.kind == ControlKind::Aileron {
                            states.extend(out.aileron_deflections.iter().map(|d| {
                                (format!("roll at {}", d.speed), d.v_eas_ms, d.delta_deg)
                            }));
                        }
                    }
                    states
                        .into_iter()
                        .map(|(name, v, d)| (name, v, (ratio * d).abs() + offset))
                        .max_by(|a, b| load(a.1, a.2).0.total_cmp(&load(b.1, b.2).0))
                })
            }
        };
        let Some((condition, v, deg)) = best else {
            out.issues.push(warning(
                format!("control_surfaces.{}.tab", cs.name),
                "no condition of the primary surface: the tab load is not computed",
                "Give [[control_surfaces.conditions]] on the primary surface.",
            ));
            continue;
        };
        let (n, h) = load(v, deg);
        computed = true;
        out.tabs.push(TabLoad {
            tab: cs.name.clone(),
            function: t.function,
            clause: clause.to_string(),
            condition,
            v_eas_ms: v,
            tab_deg: deg,
            normal_force_n: n,
            hinge_moment_nm: h,
            pieces: cs.count,
        });
    }
    if computed {
        out.assumptions.push(format!(
            "{clause}: tab load N = (|Cn0| + |Cn_delta| delta) q S with your coefficients. Trim tabs take the largest setting at VD unless you give the speed; the setting is not reduced to what the pilot can oppose. Balance and servo tabs follow the primary surface's deflection times your gear ratio, plus any trim offset. Angle-of-attack effects on the tab belong in Cn0."
        ));
    } else {
        out.not_computed.push(format!(
            "{clause} tab loads: no [[control_surfaces]] entry of kind \"tab\" with computable [control_surfaces.tab] data (Appendix A tab loadings, where listed, are separate)"
        ));
    }
}

fn secondary_loads(c: &Contract, part25: bool, out: &mut FlightLoads) {
    let clause = if part25 { "25.405" } else { "23.405" };
    // CS 25.405 prints rounded metric values of its own.
    let cs25 = c.aircraft.cert_basis == CertBasis::Cs25;
    for s in &c.secondary_controls {
        let (mut force, mut torque, mut basis) = (None, None, "your value");
        match s.device {
            SecondaryDevice::Twist => {
                torque = s.torque_nm;
                if torque.is_none() && cs25 {
                    torque = Some(15.0);
                    basis = "15 Nm of the 25.405 table";
                } else if torque.is_none() && part25 {
                    torque = Some(133.0 * M_PER_IN * N_PER_LBF);
                    basis = "133 in-lb of the 25.405 table";
                }
            }
            SecondaryDevice::Lever => {
                force = s.force_n;
                if force.is_none() && cs25 {
                    force = s
                        .radius_m
                        .map(|r| ((25.4 + r * 1000.0) / 76.2 * 222.0).clamp(222.0, 667.0));
                    basis = "((25.4 + R)/76.2) x 222 N, 222 to 667 N, R in mm (25.405 table)";
                } else if force.is_none() && part25 {
                    force = s.radius_m.map(|r| {
                        ((1.0 + r / M_PER_IN) / 3.0 * 50.0).clamp(50.0, 150.0) * N_PER_LBF
                    });
                    basis = "((1 + R)/3) x 50 lb, 50 to 150 lb, R in inches (25.405 table)";
                }
            }
            SecondaryDevice::PushPull => force = s.force_n,
        }
        if force.is_none() && torque.is_none() {
            out.issues.push(warning(
                format!("secondary_controls.{}", s.name),
                format!("the {clause} load is not computed: no value to design to"),
                if part25 {
                    "Give radius_m for a crank, wheel or lever, or force_n for a push-pull."
                } else {
                    "23.405 prints no values: give force_n (or torque_nm for a twist control)."
                },
            ));
            continue;
        }
        out.secondary.push(SecondaryLoad {
            name: s.name.clone(),
            device: s.device,
            clause: clause.to_string(),
            force_n: force,
            torque_nm: torque,
            basis: basis.to_string(),
        });
    }
    if c.secondary_controls.is_empty() {
        out.not_computed.push(format!(
            "{clause} secondary controls (flap, tab, spoiler, brake): no [[secondary_controls]] given"
        ));
    }
}

/// Flight-condition loads, control systems, tabs and secondary controls of a Part 23 or 25 contract.
/// `pilot` is the pilot force table already scaled for the weight.
pub fn compute(
    c: &Contract,
    part25: bool,
    pilot: &[PilotForce],
    gust: &[GroundGustCase],
    appendix_a: Option<&AppendixA>,
) -> FlightLoads {
    let mut out = FlightLoads::default();
    let part = if part25 { "25" } else { "23" };
    flight_cases(c, part25, &mut out);

    // Pilot-effort limit on the surface load.
    let systems: Vec<(&ControlSystem, Effort)> = c
        .control_systems
        .iter()
        .map(|s| (s, effort(s, part25, pilot)))
        .collect();
    for (kind, _, idx) in groups(&out.cases) {
        if let Some(limit) = systems
            .iter()
            .find(|(s, _)| s.kind == kind)
            .and_then(|(_, e)| e.airload_limit)
        {
            limit_group(c, &mut out.cases, &idx, limit);
        }
    }
    for (s, e) in &systems {
        let load = system_load(c, part25, s, e, &out.cases, appendix_a, gust);
        if load.computed_nm.is_none() {
            out.not_computed.push(format!(
                "{part}.395 hinge moments of system '{}': no flight condition gives one (add [control_surfaces.hinge] and conditions)",
                s.name
            ));
        }
        if e.gear.is_none() {
            out.not_computed.push(format!(
                "{part}.397, {part}.399 pilot forces for system '{}': no gearing_m, so no minimum-force floor, pilot cap or dual-control case",
                s.name
            ));
        }
        out.systems.push(load);
    }
    tab_loads(c, part25, &mut out);
    secondary_loads(c, part25, &mut out);
    out.special = c.special_devices.clone();
    if out.special.is_empty() {
        out.not_computed.push(format!(
            "{part}.459 special devices (slots, spoilers): loads come from test data; none given in [[special_devices]]"
        ));
    }

    let primaries = c.control_surfaces.iter().filter(|s| {
        matches!(
            s.kind,
            ControlKind::Aileron | ControlKind::Elevator | ControlKind::Rudder
        )
    });
    let no_cases: Vec<&str> = primaries
        .clone()
        .filter(|s| !out.cases.iter().any(|k| k.surface == s.name))
        .map(|s| s.name.as_str())
        .collect();
    if !no_cases.is_empty() || c.control_surfaces.is_empty() {
        out.not_computed.push(format!(
            "{part}.391 flight-condition loads and hinge moments{}: they need [control_surfaces.hinge] derivatives and, except for ailerons with [aileron], [[control_surfaces.conditions]]",
            if no_cases.is_empty() {
                String::new()
            } else {
                format!(" of {}", no_cases.join(", "))
            }
        ));
    }
    let mut no_system: Vec<String> = Vec::new();
    for s in primaries.clone() {
        let kind = format!("{:?}", s.kind).to_lowercase();
        if !c.control_systems.iter().any(|x| x.kind == s.kind) && !no_system.contains(&kind) {
            no_system.push(kind);
        }
    }
    if !no_system.is_empty() || c.control_surfaces.is_empty() {
        out.not_computed.push(format!(
            "{part}.395, {part}.397, {part}.399{} system loads, pilot-effort limit and dual controls{}: no [[control_systems]]",
            if part25 { " and 25.415(e)-(g)" } else { "" },
            if no_system.is_empty() {
                String::new()
            } else {
                format!(" for {}", no_system.join(", "))
            }
        ));
    }
    let no_tab_effect: Vec<&str> = primaries
        .filter(|s| {
            out.cases
                .iter()
                .any(|k| k.surface == s.name && k.limited.is_some())
                && s.hinge.as_ref().is_some_and(|h| h.trim_tab.is_none())
        })
        .map(|s| s.name.as_str())
        .collect();
    if !no_tab_effect.is_empty() {
        out.not_computed.push(format!(
            "{part}.407 trim tab effects on the pilot-limited loads of {}: no [control_surfaces.hinge.trim_tab]",
            no_tab_effect.join(", ")
        ));
    }
    if !out.cases.is_empty() {
        out.assumptions.push(format!(
            "{part}.391: H = (Ch0 + Ch_alpha alpha + Ch_delta delta) q S c and N = (Cn0 + Cn_alpha alpha + Cn_delta delta) q S with S and c aft of the hinge line, q from the equivalent airspeed. Coefficients, angles and conditions are yours; ALDER does not generate elevator or rudder conditions from the manoeuvre, gust or yaw analyses."
        ));
    }
    if out.cases.iter().any(|k| k.limited.is_some()) {
        out.assumptions.push(format!(
            "{}: surface loads need not exceed what the maximum pilot force (or a stronger autopilot or power actuator) produces. The deflection is reduced until the hinge moments of the pieces together equal that; where a trim tab is given it is set to assist the pilot ({part}.407){}.",
            if part25 { "25.397(b)" } else { "23.397(a)" },
            if part25 {
                "; two-thirds of the maximum aileron and elevator force only where the system says reliable_hinge_data"
            } else {
                ""
            }
        ));
    }
    if !out.systems.is_empty() {
        out.assumptions.push(format!(
            "{part}.395: system load = factor x the largest computed hinge moment of the pieces together (magnitudes added, including the two ailerons), not above what the pilot or devices can produce and not below the minimum pilot forces. {part}.397 footnotes and {part}.399: dual pilots each 0.75 of the pilot force of that load (opposed: not below the minimum force). The split between pilot and autopilot acting in opposition is not modelled."
        ));
    }
    if part25 && out.systems.iter().any(|s| s.ground.is_some()) {
        out.assumptions.push(
            "25.415(e)-(g): surfaces to locks or stops take 1.25 x the largest ground gust hinge moment x the dynamic factor (1.6 unless gust_dynamic_factor) x stop_impact_factor if given; stops to flight deck controls need not exceed one pilot at the maximum force, or 0.75 of it each for dual controls. Stop impact beyond your factor is not computed.".to_string(),
        );
    }
    out
}

crate::cite_fields! {
    HingeCase { clause, condition, limit_note }
    AileronDeflection { clause }
    SystemLoad { clause, condition }
    TabLoad { clause, condition }
    SecondaryLoad { clause, basis }
    FlightLoads { aileron_deflections, cases, systems, tabs, secondary, assumptions, not_computed, issues }
}
