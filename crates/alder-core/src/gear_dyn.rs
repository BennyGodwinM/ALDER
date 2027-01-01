//! Gear dynamic loads: wheel spin-up and spring-back, landing speeds, rough-ground roll, wheel-to-wheel
//! distribution and the response of overhung masses. Everything here is driven by designer data in
//! `gear.legs[].dynamics` and `gear.dynamics`; without it the load is reported as not computed.
//!
//! Read from the rendered printed pages (govinfo PDF, 1 Jan 2017 edition):
//! * 14 CFR 23.479(b)-(d) (printed p. 231) and Appendix D to Part 23 (printed pp. 351-352), "Wheel
//!   spin-up and spring-back loads": `F_Hmax = (1/r_e) sqrt(2 I_w (V_H - V_c) n F_Vmax / t_s)`,
//!   `V_H = 1.2 V_S0`, `n` the friction coefficient (0.8), `F_Vmax = n_j W_e` of 23.725; if the value
//!   exceeds 0.8 `F_Vmax`, 0.8 `F_Vmax` is used (the page prints "F_Vmax" for the value that exceeds,
//!   a misprint for `F_Hmax`); spring-back reverses the spin-up loads (D23.1(c)).
//! * 14 CFR 25.473(c), (e), 25.479(a) (printed pp. 438-439), 25.491 (p. 440), 25.511(b) (p. 443).
//!
//! What the regulation does **not** give, and ALDER therefore labels as its own choice:
//! * Part 25 names spin-up and springback (25.473(c)(2)) but prints no method: ALDER uses Appendix D of
//!   Part 23 with the Part 25 speeds.
//! * 25.491 gives no method: ALDER runs a linear quarter-car per leg (the model of
//!   [`crate::milspec_field`]) over your runway profile, or applies your test load factor.
//! * 25.511(b) lists the factors but no model: ALDER uses linear tire springs on a level rigid axle.
//! * 23.479(d) gives no method: ALDER uses one damped mode per overhung mass under a half-sine pulse.

use crate::contract::{
    CertBasis, Contract, Gear, GearLeg, Issue, LegDynamics, OverhungMass, Severity,
};
use crate::ground::{Computed, GroundCase, Layout, LegLoad};
use crate::loading::Condition;
use crate::milspec_field::{static_stroke_m, QuarterCar};
use crate::units::{kt_to_ms, G0};

/// Temperature above standard of the hot day of 25.479(a)(2): 41 degrees F.
pub const HOT_DAY_DELTA_K: f64 = 41.0 / 1.8;
/// Tire inflation pressure variation of 25.511(b)(3).
pub const INFLATION_VARIATION: f64 = 0.05;
/// Runway crown slope of 25.511(b)(4).
pub const CROWN_SLOPE: f64 = 0.015;
/// Friction coefficient of 23.479(b), and the most 25.473(e) asks for.
pub const SPIN_UP_FRICTION: f64 = 0.8;

/// Wheel spin-up of one wheel by Appendix D (SI units; the formula is dimensionally consistent).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpinUp {
    /// `F_Hmax`, the drag on the wheel (N).
    pub drag_n: f64,
    /// Vertical load at the instant the wheel is up to speed, on the linear load rise (N).
    pub vertical_n: f64,
    /// That instant after ground contact (s).
    pub time_s: f64,
    /// True when the friction limit `mu F_Vmax` set the drag.
    pub capped: bool,
}

/// Appendix D D23.1(a): inertia of the rolling assembly `i_w` (kg m2), rolling radius `r_e` (m), speed to
/// be gained `dv = V_H - V_c` (m/s), friction `mu` (at most 0.8), maximum vertical load `f_v` on the wheel
/// (N) and time to it `t_s` (s).
pub fn spin_up(i_w: f64, r_e: f64, dv: f64, mu: f64, f_v: f64, t_s: f64) -> SpinUp {
    let mu = mu.min(SPIN_UP_FRICTION);
    let raw = (2.0 * i_w * dv.max(0.0) * mu * f_v / t_s).sqrt() / r_e;
    let limit = mu * f_v;
    let (drag_n, capped) = if raw > limit {
        (limit, true)
    } else {
        (raw, false)
    };
    let vertical_n = drag_n / mu;
    SpinUp {
        drag_n,
        vertical_n,
        time_s: t_s * vertical_n / f_v,
        capped,
    }
}

/// Density ratio on the hot day of 25.479(a)(2) at pressure altitude `h_m`.
pub fn hot_day_density_ratio(h_m: f64) -> f64 {
    let a = crate::atmosphere::isa(h_m);
    let rho = a.density_kgm3 * a.temperature_k / (a.temperature_k + HOT_DAY_DELTA_K);
    // isa() clamps at sea level; below it the sea-level value is conservative.
    rho / crate::atmosphere::RHO0
}

/// Loads of the two wheels of one axle carrying `pair_n`, 25.511(b)(2)-(4): the larger tire (2/3 of the
/// worst diameter differential) at +5 % pressure on the high side of a 1.5 % crown, the other at -5 %.
/// `k` is the stiffness of one tire at nominal pressure, taken proportional to pressure, and `tilt_rad`
/// the axle angle to the ground from attitude and structural deflection ((b)(5)-(6)). Returns
/// `(heavier, lighter)`.
pub fn wheel_pair_loads(
    pair_n: f64,
    k: f64,
    worst_diameter_differential_m: f64,
    spacing_m: f64,
    tilt_rad: [f64; 2],
) -> (f64, f64) {
    // Height the heavier tire is compressed more than the other: half the diameter differential (radius)
    // plus the crown rise and the axle tilts across the wheels, all taken the same way.
    let tilt: f64 = tilt_rad.iter().map(|a| a.abs().tan()).sum();
    let e = (2.0 / 3.0) * worst_diameter_differential_m / 2.0 + (CROWN_SLOPE + tilt) * spacing_m;
    let (k1, k2) = (
        k * (1.0 + INFLATION_VARIATION),
        k * (1.0 - INFLATION_VARIATION),
    );
    let delta = (pair_n - (k1 - k2) * e / 2.0) / (k1 + k2);
    if delta <= e / 2.0 {
        return (pair_n, 0.0);
    }
    let heavy = k1 * (delta + e / 2.0);
    (heavy, pair_n - heavy)
}

/// Peak absolute acceleration over peak base acceleration of a mode of frequency `f_hz` and damping `zeta`
/// under a half-sine base acceleration that peaks at `t_s` (duration `2 t_s`).
pub fn half_sine_amplification(f_hz: f64, zeta: f64, t_s: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * f_hz;
    let tau = 2.0 * t_s;
    let dt = (1.0 / (200.0 * f_hz)).min(tau / 400.0);
    let base = |t: f64| {
        if t <= tau {
            (std::f64::consts::PI * t / tau).sin()
        } else {
            0.0
        }
    };
    // Relative motion x'' + 2 zeta w x' + w^2 x = -a(t); absolute acceleration = -(2 zeta w x' + w^2 x).
    let deriv = |x: f64, v: f64, t: f64| (v, -base(t) - 2.0 * zeta * w * v - w * w * x);
    let (mut x, mut v, mut t, mut peak) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    let end = tau + 3.0 / f_hz;
    while t < end {
        let k1 = deriv(x, v, t);
        let k2 = deriv(x + k1.0 * dt / 2.0, v + k1.1 * dt / 2.0, t + dt / 2.0);
        let k3 = deriv(x + k2.0 * dt / 2.0, v + k2.1 * dt / 2.0, t + dt / 2.0);
        let k4 = deriv(x + k3.0 * dt, v + k3.1 * dt, t + dt);
        x += dt / 6.0 * (k1.0 + 2.0 * k2.0 + 2.0 * k3.0 + k4.0);
        v += dt / 6.0 * (k1.1 + 2.0 * k2.1 + 2.0 * k3.1 + k4.1);
        t += dt;
        peak = peak.max((2.0 * zeta * w * v + w * w * x).abs());
    }
    peak
}

/// Landing contact speeds, true airspeed (m/s).
#[derive(Clone, Debug, PartialEq)]
pub struct LandingSpeeds {
    /// `V_S0` as given (EAS).
    pub vs0_eas_ms: f64,
    /// 25.479(a)(1): `V_S0` (TAS) standard sea level. Equal to `vs0_eas_ms`.
    pub vl1_ms: f64,
    /// 25.479(a)(2): `V_S0` (TAS) on the hot day at the highest density altitude. Part 25 only.
    pub vl2_ms: Option<f64>,
    pub vl2_altitude_m: Option<f64>,
    /// Downwind component added to the contact speed, 25.479(a)(3).
    pub tailwind_added_ms: f64,
    /// Contact speed of the level landing: 1.25 VL2 (25.479(a)) or 1.2 VS0 (Appendix D).
    pub level_ms: f64,
    /// Contact speed of the tail-down landing, Part 25 only (25.481(a)): VL2.
    pub tail_down_ms: Option<f64>,
}

/// Contact speeds for the basis. `altitudes_m` empty means sea level only.
pub fn landing_speeds(
    basis: CertBasis,
    vs0_eas_ms: f64,
    altitudes_m: &[f64],
    tailwind_ms: Option<f64>,
) -> LandingSpeeds {
    if !basis.is_part25() {
        return LandingSpeeds {
            vs0_eas_ms,
            vl1_ms: vs0_eas_ms,
            vl2_ms: None,
            vl2_altitude_m: None,
            tailwind_added_ms: 0.0,
            level_ms: 1.2 * vs0_eas_ms,
            tail_down_ms: None,
        };
    }
    let alts = if altitudes_m.is_empty() {
        &[0.0][..]
    } else {
        altitudes_m
    };
    let (vl2, at) = alts
        .iter()
        .map(|&h| (vs0_eas_ms / hot_day_density_ratio(h).sqrt(), h))
        .fold((0.0, 0.0), |a, b| if b.0 > a.0 { b } else { a });
    // 25.479(a)(3) asks for the effects when downwind landings above 10 knots are approved; it prints no
    // method. ALDER adds the whole downwind component to the contact speed (conservative).
    let tail = tailwind_ms.filter(|&t| t > kt_to_ms(10.0)).unwrap_or(0.0);
    LandingSpeeds {
        vs0_eas_ms,
        vl1_ms: vs0_eas_ms,
        vl2_ms: Some(vl2),
        vl2_altitude_m: Some(at),
        tailwind_added_ms: tail,
        level_ms: 1.25 * vl2 + tail,
        tail_down_ms: Some(vl2 + tail),
    }
}

/// Spin-up and spring-back of one leg in one landing case; loads are of the whole leg.
#[derive(Clone, Debug, PartialEq)]
pub struct SpinUpRow {
    pub case: String,
    pub condition: String,
    pub leg: String,
    pub wheels: u32,
    pub vertical_max_n: f64,
    pub contact_speed_ms: f64,
    pub time_s: f64,
    pub vertical_spin_up_n: f64,
    /// Appendix D value (N, aft).
    pub drag_appendix_d_n: f64,
    /// Value used: not below the drag of the Appendix C case in Part 23 (23.479(c)).
    pub drag_design_n: f64,
    pub capped: bool,
}

/// Peak rough-ground load of one leg (quarter-car).
#[derive(Clone, Debug, PartialEq)]
pub struct RollPeak {
    pub condition: String,
    pub leg: String,
    pub speed_ms: f64,
    pub static_n: f64,
    pub peak_n: f64,
    /// Strut compression already used in the static position, from full extension.
    pub static_stroke_m: f64,
    /// Largest strut compression beyond the static position over all speeds; it need not come from the
    /// speed of the peak tire force. With several loading conditions, `static_stroke_m` and
    /// `peak_stroke_m` are those of the condition with the largest sum.
    pub peak_stroke_m: f64,
    /// `static_stroke_m + peak_stroke_m` is more than the leg's stroke.
    pub over_stroke: bool,
    pub liftoff: bool,
}

/// Wheel loads of one multiple-wheel unit in one case, tires inflated (25.511(b)).
#[derive(Clone, Debug, PartialEq)]
pub struct WheelLoad {
    pub case: String,
    pub leg: String,
    pub unit_vertical_n: f64,
    pub heavy_wheel_n: f64,
    pub light_wheel_n: f64,
    /// Drag and side load of the heavier wheel, shared as the vertical (N).
    pub heavy_drag_n: f64,
    pub heavy_side_n: f64,
}

/// Wheel loads of one multiple-wheel unit with deflated tires, 25.511(c).
#[derive(Clone, Debug, PartialEq)]
pub struct DeflatedWheelLoad {
    pub case: String,
    pub leg: String,
    pub deflated: u32,
    pub unit_vertical_n: f64,
    pub inflated_wheel_n: f64,
    pub deflated_wheel_n: f64,
}

/// Dynamic response of one overhung mass.
#[derive(Clone, Debug, PartialEq)]
pub struct OverhungResponse {
    pub name: String,
    pub clause: String,
    /// Vertical ground reaction over weight of the governing level landing.
    pub ground_factor: f64,
    pub amplification: f64,
    /// Total vertical load factor on the mass: 1 g plus the amplified ground factor.
    pub load_factor: f64,
    /// Inertia load on the attachment, down (N).
    pub vertical_n: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DynamicsResults {
    pub speeds: Option<LandingSpeeds>,
    pub spin_up: Vec<SpinUpRow>,
    /// Governing quarter-car result of each leg.
    pub roll: Vec<RollPeak>,
    pub wheel_loads: Vec<WheelLoad>,
    pub overhung: Vec<OverhungResponse>,
    pub deflated_wheel_loads: Vec<DeflatedWheelLoad>,
    /// Dynamic landing with the gear curves and the structural mode responses.
    pub drop: crate::gear_drop::DropResults,
}

fn warn(path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

struct WheelData {
    i_w: f64,
    r_e: f64,
    t_s: f64,
    v_c: f64,
}

fn wheel_data(leg: &GearLeg) -> Option<WheelData> {
    let d = leg.dynamics.as_ref()?;
    Some(WheelData {
        i_w: d.wheel_inertia_kgm2?,
        r_e: d.rolling_radius_m.or(leg.axle_height_m)?,
        t_s: d.time_to_peak_load_s?,
        v_c: d.prerotation_speed_ms.unwrap_or(0.0),
    })
}

/// True for the landing cases that get spin-up and spring-back: the level landings (and in Part 23 the
/// one-wheel landing, whose reactions are those of 23.479), plus the Part 25 tail-down landing.
fn spins(basis: CertBasis, k: &GroundCase) -> bool {
    if basis.is_part25() {
        !k.clause.contains("25.511")
            && !k.label.contains("45 deg")
            && ["25.479(b)", "25.479(c)", "25.481"]
                .iter()
                .any(|c| k.clause.contains(c))
    } else {
        !k.clause.contains("23.511") && (k.clause.starts_with("23.479(a)") || k.clause == "23.483")
    }
}

/// Add the spin-up and spring-back cases of the landing cases already in `all`.
pub(crate) fn add_spin_up(
    c: &Contract,
    gear: &Gear,
    all: &mut Vec<Computed>,
    out: &mut DynamicsResults,
    assumptions: &mut Vec<String>,
    issues: &mut Vec<Issue>,
) {
    let basis = c.aircraft.cert_basis;
    let far25 = basis.is_part25();
    let section = if far25 { "25.473(c)(2)" } else { "23.479(b)" };
    let Some(vs0) = c.speeds.vs0_eas_ms else {
        issues.push(warn(
            "speeds.vs0_eas_ms",
            format!("{section} spin-up and spring-back not computed: no VS0"),
            "Give speeds.vs0_eas_ms.",
        ));
        return;
    };
    let missing: Vec<&str> = gear
        .legs
        .iter()
        .filter(|l| wheel_data(l).is_none())
        .map(|l| l.name.as_str())
        .collect();
    if missing.len() == gear.legs.len() {
        issues.push(warn(
            "gear.legs.dynamics",
            format!("{section} spin-up and spring-back not computed: no wheel data on any leg"),
            "Give each leg's dynamics.wheel_inertia_kgm2, time_to_peak_load_s and rolling_radius_m (or axle_height_m).",
        ));
        return;
    }
    let gd = gear.dynamics.clone().unwrap_or_default();
    let mu = if far25 {
        gd.friction_coefficient
            .unwrap_or(SPIN_UP_FRICTION)
            .min(SPIN_UP_FRICTION)
    } else {
        if gd
            .friction_coefficient
            .is_some_and(|m| m != SPIN_UP_FRICTION)
        {
            issues.push(warn(
                "gear.dynamics.friction_coefficient",
                "ignored: 23.479(b) fixes the friction coefficient at 0.8",
                "Remove it for a Part 23 airplane.",
            ));
        }
        SPIN_UP_FRICTION
    };
    let speeds = landing_speeds(basis, vs0, &gd.landing_altitudes_m, gd.tailwind_ms);
    if far25 && gd.landing_altitudes_m.is_empty() {
        issues.push(warn(
            "gear.dynamics.landing_altitudes_m",
            "VL2 of 25.479(a)(2) is at sea level only",
            "Give the pressure altitudes of the airports to be approved.",
        ));
    }
    // Weight at which VS0 is quoted; a heavier landing case (25.473(a)(3)) is faster.
    let w_ref = c
        .aircraft
        .max_landing_mass_kg
        .map_or(f64::INFINITY, |m| m * G0);
    let mut added = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    for k in all.iter() {
        if !spins(basis, &k.case) {
            continue;
        }
        let tail_down = k.case.label.contains("tail-down");
        let scale = if far25 {
            (k.weight_n / w_ref).max(1.0).sqrt()
        } else {
            1.0
        };
        let v_h = match speeds.tail_down_ms {
            Some(v) if tail_down => {
                (v - speeds.tailwind_added_ms) * scale + speeds.tailwind_added_ms
            }
            _ => (speeds.level_ms - speeds.tailwind_added_ms) * scale + speeds.tailwind_added_ms,
        };
        let mut up = Vec::new();
        let mut back = Vec::new();
        let mut timed = Vec::new();
        let mut has_timed = false;
        let mut rows = Vec::new();
        let mut complete = true;
        for l in &k.case.legs {
            let Some(leg) = gear.legs.iter().find(|g| g.name == l.leg) else {
                complete = false;
                continue;
            };
            let Some(d) = wheel_data(leg) else {
                complete = false;
                if !skipped.contains(&leg.name) {
                    skipped.push(leg.name.clone());
                }
                continue;
            };
            if l.vertical_n <= 0.0 {
                up.push(l.clone());
                back.push(l.clone());
                timed.push(l.clone());
                continue;
            }
            let n = f64::from(leg.wheels.unwrap_or(1).max(1));
            let f_wheel = l.vertical_n / n;
            let s = spin_up(d.i_w, d.r_e, v_h - d.v_c, mu, f_wheel, d.t_s);
            let formula = n * s.drag_n;
            // 23.479(c): the drag used is not less than that of Appendix C (the base case).
            let design = if far25 {
                formula
            } else {
                formula.max(l.drag_n)
            };
            let vertical = n * s.vertical_n;
            let load = |v: f64, drag: f64| LegLoad {
                leg: l.leg.clone(),
                vertical_n: v,
                drag_n: drag,
                side_n: 0.0,
            };
            up.push(load(vertical, design));
            back.push(load(vertical, -design));
            match leg.dynamics.as_ref().and_then(|d| d.fore_aft_frequency_hz) {
                Some(f) => {
                    has_timed = true;
                    let t = s.time_s + 0.5 / f;
                    timed.push(load(l.vertical_n * (t / d.t_s).min(1.0), -design));
                }
                None => timed.push(load(vertical, -design)),
            }
            rows.push(SpinUpRow {
                case: k.case.label.clone(),
                condition: k.condition.clone(),
                leg: l.leg.clone(),
                wheels: leg.wheels.unwrap_or(1).max(1),
                vertical_max_n: l.vertical_n,
                contact_speed_ms: v_h,
                time_s: s.time_s,
                vertical_spin_up_n: vertical,
                drag_appendix_d_n: formula,
                drag_design_n: design,
                capped: s.capped,
            });
        }
        if !complete {
            continue;
        }
        let clause = if far25 {
            format!("25.473(c)(2), 23 App. D, from {}", k.case.clause)
        } else if k.case.clause == "23.483" {
            "23.483, 23.479(b), App. D".to_string()
        } else {
            "23.479(b), App. D".to_string()
        };
        let mut push = |suffix: &str, legs: Vec<LegLoad>| {
            let mut n = k.clone();
            n.case = GroundCase {
                label: format!("{}, {suffix}", k.case.label),
                clause: clause.clone(),
                legs,
            };
            added.push(n);
        };
        push("spin-up", up);
        push("spring-back", back);
        if has_timed {
            push("spring-back at gear half period", timed);
        }
        out.spin_up.extend(rows);
    }
    if !skipped.is_empty() {
        issues.push(warn(
            "gear.legs.dynamics",
            format!(
                "{section} spin-up and spring-back not computed for the cases that load leg(s) {}: wheel data missing",
                skipped.join(", ")
            ),
            "Give wheel_inertia_kgm2, time_to_peak_load_s and rolling_radius_m (or axle_height_m) on every leg.",
        ));
    }
    all.extend(added);
    let speed_text = match (speeds.vl2_ms, speeds.tail_down_ms) {
        (Some(vl2), Some(td)) => format!(
            "25.479(a): VL1 = {:.2} m/s, VL2 = {:.2} m/s (ISA + 41 F at {:.0} m); contact speed {:.2} m/s level (1.25 VL2) and {:.2} m/s tail-down (VL2), downwind added {:.2} m/s (ALDER adds all of it above 10 kt; the rule prints no method). VS0 is taken as quoted at the design landing mass or above, and scaled by the square root of weight for heavier landing cases",
            speeds.vl1_ms,
            vl2,
            speeds.vl2_altitude_m.unwrap_or(0.0),
            speeds.level_ms,
            td,
            speeds.tailwind_added_ms
        ),
        _ => format!(
            "Appendix D: contact speed V_H = 1.2 V_S0 = {:.2} m/s",
            speeds.level_ms
        ),
    };
    assumptions.push(speed_text);
    assumptions.push(format!(
        "Spin-up and spring-back use Appendix D of Part 23{}: friction {mu}, linear load rise to the peak at time_to_peak_load_s, F_Vmax = the vertical reaction of the landing case shared equally by the wheels of the leg (the unequal shares of 25.511(b) are not applied to it). The drag acts with the vertical load at the instant of spin-up; spring-back is the same pair with the drag reversed (D23.1(c)). Appendix D says to allow for load-time histories that are not linear; ALDER makes no such allowance. The dual-wheel and deflated-tire variants are not run with spin-up.{}",
        if far25 { " (25.473(c)(2) prints no method, so this is ALDER's choice)" } else { "" },
        if far25 { "" } else { " The drag is not below the Appendix C drag of the same case (23.479(c)), which also covers the 25 % minimum of 23.479(b)." },
    ));
    if gear.legs.iter().any(|l| {
        l.dynamics
            .as_ref()
            .is_some_and(|d| d.fore_aft_frequency_hz.is_some())
    }) {
        assumptions.push("'Spring-back at gear half period' is ALDER's extra case, not in Appendix D: the forward load with the vertical load half a fore-and-aft period after spin-up (from fore_aft_frequency_hz).".into());
    }
    out.speeds = Some(speeds);
}

/// Keep the spin-up rows of the cases the envelope over loading conditions lists.
pub(crate) fn prune_spin_up(cases: &[GroundCase], out: &mut DynamicsResults) {
    out.spin_up.retain(|r| {
        ["spin-up", "spring-back", "spring-back at gear half period"]
            .iter()
            .any(|s| {
                let label = if r.condition == "full load" {
                    format!("{}, {s}", r.case)
                } else {
                    format!("{}, {s}, condition {}", r.case, r.condition)
                };
                cases.iter().any(|c| c.label == label)
            })
    });
}

fn interpolate(profile: &[[f64; 2]], x: f64) -> f64 {
    let i = profile.partition_point(|p| p[0] <= x);
    if i == 0 {
        return profile[0][1];
    }
    if i == profile.len() {
        return profile[i - 1][1];
    }
    let (a, b) = (profile[i - 1], profile[i]);
    a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])
}

/// 25.491 cases of one loading condition: the quarter-car peaks over the profile, and the test load factor.
pub(crate) fn roll_cases(
    gear: &Gear,
    lay: &Layout,
    cond: &Condition,
    out: &mut DynamicsResults,
    issues: &mut Vec<Issue>,
) -> Vec<GroundCase> {
    let Some(gd) = &gear.dynamics else {
        return Vec::new();
    };
    let Some((vr, vf)) = lay.shares(cond.cg_m[0]) else {
        return Vec::new();
    };
    let w = cond.mass_kg * G0;
    let nm = lay.mains.len() as f64;
    let shares: Vec<(&GearLeg, f64)> = lay
        .mains
        .iter()
        .map(|&l| (l, w * vr / nm))
        .chain(std::iter::once((lay.aux, w * vf)))
        .collect();
    let mut cases = Vec::new();
    if let Some(n) = gd.taxi_load_factor {
        cases.push(GroundCase {
            label: "taxi, take-off and landing roll, test load factor".into(),
            clause: "25.491".into(),
            legs: shares
                .iter()
                .map(|(l, s)| LegLoad {
                    leg: l.name.clone(),
                    vertical_n: n * s,
                    drag_n: 0.0,
                    side_n: 0.0,
                })
                .collect(),
        });
    }
    let profile = &gd.runway_profile_m;
    if profile.len() < 2 {
        return cases;
    }
    if gd.roll_speeds_ms.is_empty() {
        issues.push(warn(
            "gear.dynamics.roll_speeds_ms",
            "25.491 profile roll not computed: no ground speeds",
            "Give the range of ground speeds as roll_speeds_ms.",
        ));
        return cases;
    }
    let (x0, x1, z0) = (profile[0][0], profile[profile.len() - 1][0], profile[0][1]);
    let mut legs = Vec::new();
    for (l, static_n) in &shares {
        let data = l.dynamics.as_ref().and_then(|d| {
            Some((
                d.tire_stiffness_npm?,
                d.strut_stiffness_npm?,
                d.strut_damping_nspm,
            ))
        });
        let Some((kt, ks, cs)) = data else {
            issues.push(warn(
                "gear.legs.dynamics",
                format!(
                    "25.491 profile roll not computed: leg '{}' has no tire and strut stiffness",
                    l.name
                ),
                "Give tire_stiffness_npm, strut_stiffness_npm and, if known, strut_damping_nspm on every leg.",
            ));
            return cases;
        };
        if cs.is_none() {
            issues.push(warn(
                "gear.legs.dynamics.strut_damping_nspm",
                format!("25.491: the strut of leg '{}' is undamped", l.name),
                "Give strut_damping_nspm; without damping the response near resonance is overstated.",
            ));
        }
        let mu = l.unsprung_mass_kg.unwrap_or_else(|| {
            issues.push(warn(
                "gear.legs.unsprung_mass_kg",
                format!(
                    "25.491: no unsprung mass on leg '{}', 3 % of its static load mass is used",
                    l.name
                ),
                "Give the leg's unsprung mass.",
            ));
            0.03 * static_n / G0
        });
        let qc = QuarterCar {
            ms: (static_n / G0 - mu).max(0.1 * mu),
            mu,
            kt,
            ks,
            cs: cs.unwrap_or(0.0),
        };
        let (static_stroke, from_leg) = static_stroke_m(l, *static_n, qc.ms, kt, ks);
        if l.static_deflection_m.is_some() && !from_leg {
            issues.push(warn(
                "gear.legs.static_deflection_m",
                format!(
                    "25.491: static_deflection_m of leg '{}' is not above the tire's static deflection (static load over tire_stiffness_npm), so the static strut compression is taken from strut_stiffness_npm",
                    l.name
                ),
                "Check static_deflection_m (shock absorber plus tire) and tire_stiffness_npm.",
            ));
        }
        let mut worst: Option<RollPeak> = None;
        let mut beyond_static = 0.0_f64;
        for &v in &gd.roll_speeds_ms {
            let road = |t: f64| interpolate(profile, x0 + v * t) - z0;
            let p = qc.simulate(&road, (x1 - x0) / v + 2.0);
            beyond_static = beyond_static.max(p.stroke_m);
            if worst.as_ref().is_none_or(|w| p.tire_n > w.peak_n) {
                worst = Some(RollPeak {
                    condition: cond.name.clone(),
                    leg: l.name.clone(),
                    speed_ms: v,
                    static_n: *static_n,
                    peak_n: p.tire_n,
                    static_stroke_m: static_stroke,
                    peak_stroke_m: 0.0,
                    over_stroke: false,
                    liftoff: p.liftoff,
                });
            }
        }
        let mut worst = worst.expect("at least one speed");
        worst.peak_stroke_m = beyond_static;
        worst.over_stroke = static_stroke + beyond_static > l.stroke_m;
        if worst.over_stroke {
            issues.push(warn(
                "gear.legs.stroke_m",
                format!(
                    "25.491: leg '{}' strokes {:.3} m ({static_stroke:.3} m in the static position and {beyond_static:.3} m beyond it), past its {:.3} m, so the linear model is not valid there",
                    l.name,
                    static_stroke + beyond_static,
                    l.stroke_m
                ),
                "Use measured loads (taxi_load_factor) or a bottoming analysis, and check static_deflection_m or strut_stiffness_npm.",
            ));
        }
        legs.push(LegLoad {
            leg: l.name.clone(),
            vertical_n: worst.peak_n,
            drag_n: 0.0,
            side_n: 0.0,
        });
        match out.roll.iter_mut().find(|r| r.leg == worst.leg) {
            Some(r) => {
                // The row of the peak load keeps the deepest stroke of any condition.
                let total = |x: &RollPeak| x.static_stroke_m + x.peak_stroke_m;
                let deepest = if total(&worst) > total(r) {
                    &worst
                } else {
                    &*r
                };
                let stroke = (
                    deepest.static_stroke_m,
                    deepest.peak_stroke_m,
                    deepest.over_stroke,
                );
                if worst.peak_n > r.peak_n {
                    *r = worst;
                }
                (r.static_stroke_m, r.peak_stroke_m, r.over_stroke) = stroke;
            }
            None => out.roll.push(worst),
        }
    }
    cases.push(GroundCase {
        label: "rough-ground roll over the profile".into(),
        clause: "25.491".into(),
        legs,
    });
    cases
}

/// What `roll_cases` computed and what it did not, once for the airplane.
pub(crate) fn roll_notes(gear: &Gear, assumptions: &mut Vec<String>, issues: &mut Vec<Issue>) {
    let gd = gear.dynamics.clone().unwrap_or_default();
    if gd.taxi_load_factor.is_none() && gd.runway_profile_m.len() < 2 {
        issues.push(warn(
            "gear.dynamics",
            "25.491 taxi, take-off and landing roll not computed: no runway profile and no test load factor",
            "Give gear.dynamics.taxi_load_factor from test, or runway_profile_m with roll_speeds_ms and each leg's stiffness.",
        ));
        return;
    }
    assumptions.push("25.491 prescribes no method. ALDER's choices: the test load factor is shared as the static reactions; the profile is run with one linear quarter-car per leg (static share, unsprung mass, your stiffness and damping; no pitch or heave coupling, no bottoming stops, no wing lift, no drag), and the peaks of all legs are applied together although they need not be simultaneous. A stroke is past stroke_m when the static strut compression from full extension (static_deflection_m less static load over tire_stiffness_npm; without it the sprung weight over strut_stiffness_npm, a linear spring without preload) plus the largest compression beyond the static position over all speeds is more than stroke_m. static_deflection_m is one value per leg, used for every loading condition: give it for the heaviest. The case is of vertical loads at the ground; combine braking or turning as their own clauses require.".into());
}

/// 25.511(b): wheel loads of the multiple-wheel units in every case with all tires inflated.
pub(crate) fn wheel_loads(
    gear: &Gear,
    cases: &[GroundCase],
    out: &mut DynamicsResults,
    assumptions: &mut Vec<String>,
    issues: &mut Vec<Issue>,
) {
    let mut any = false;
    for leg in &gear.legs {
        let wheels = leg.wheels.unwrap_or(1);
        if wheels < 2 {
            continue;
        }
        let d = leg.dynamics.clone().unwrap_or_default();
        let LegDynamics {
            tire_stiffness_npm: Some(k_total),
            tire_diameter_differential_m: Some(diff),
            wheel_spacing_m: Some(spacing),
            truck_pair_fraction,
            attitude_axle_tilt_deg,
            structural_axle_tilt_deg,
            ..
        } = d
        else {
            issues.push(warn(
                "gear.legs.dynamics",
                format!("25.511(b) wheel loads not computed for leg '{}'", leg.name),
                "Give tire_stiffness_npm, tire_diameter_differential_m and wheel_spacing_m.",
            ));
            continue;
        };
        if wheels % 2 != 0 {
            issues.push(warn(
                "gear.legs.wheels",
                format!(
                    "25.511(b) wheel loads not computed for leg '{}': {wheels} wheels are not axle pairs",
                    leg.name
                ),
                "Distribute these loads from a rational analysis.",
            ));
            continue;
        }
        let equal = 2.0 / f64::from(wheels);
        let fraction = if wheels == 2 {
            1.0
        } else {
            truck_pair_fraction.map_or_else(
                || {
                    issues.push(warn(
                        "gear.legs.dynamics.truck_pair_fraction",
                        format!(
                            "25.511(b)(1): the truck seesaw of leg '{}' is not included; the axle pairs share equally",
                            leg.name
                        ),
                        "Give the largest share of the unit load on one axle pair.",
                    ));
                    equal
                },
                |f| f.max(equal),
            )
        };
        let tilt = [attitude_axle_tilt_deg, structural_axle_tilt_deg]
            .map(|a| a.unwrap_or(0.0).to_radians());
        for (angle, clause, field) in [
            (
                attitude_axle_tilt_deg,
                "25.511(b)(5) airplane attitude",
                "attitude_axle_tilt_deg",
            ),
            (
                structural_axle_tilt_deg,
                "25.511(b)(6) structural deflection",
                "structural_axle_tilt_deg",
            ),
        ] {
            if angle.is_none() {
                issues.push(warn(
                    "gear.legs.dynamics",
                    format!("{clause} is not in the wheel loads of leg '{}'", leg.name),
                    format!("Give {field}, 0 if the axle stays parallel to the ground."),
                ));
            }
        }
        let k = k_total / f64::from(wheels);
        for case in cases {
            if case.label.contains("deflated") {
                continue;
            }
            for l in case.legs.iter().filter(|l| l.leg == leg.name) {
                if l.vertical_n <= 0.0 {
                    continue;
                }
                let (heavy, light) =
                    wheel_pair_loads(fraction * l.vertical_n, k, diff, spacing, tilt);
                let share = heavy / l.vertical_n;
                any = true;
                out.wheel_loads.push(WheelLoad {
                    case: case.label.clone(),
                    leg: leg.name.clone(),
                    unit_vertical_n: l.vertical_n,
                    heavy_wheel_n: heavy,
                    light_wheel_n: light,
                    heavy_drag_n: l.drag_n * share,
                    heavy_side_n: l.side_n * share,
                });
            }
        }
    }
    if any {
        assumptions.push("25.511(b) lists the factors and prints no model. ALDER's: linear tires on a level rigid axle; radius difference of half the 2/3 diameter differential and the 1.5 % crown rise across the wheel spacing add; one tire at +5 % and the other at -5 % pressure with stiffness proportional to pressure; drag and side load follow the vertical share. Airplane attitude and structural deflection ((b)(5), (b)(6)) enter as your axle tilt angles, added to the crown.".into());
    }
}

/// 25.511(c)(1)-(2): the wheels of each multiple-wheel unit in the cases with deflated tires. The reactions
/// go to the inflated tires, except that a unit with more than one shock strut may give each deflated tire
/// your share of the unit load.
pub(crate) fn deflated_wheel_loads(
    gear: &Gear,
    cases: &[GroundCase],
    out: &mut DynamicsResults,
    assumptions: &mut Vec<String>,
) {
    for leg in &gear.legs {
        let wheels = leg.wheels.unwrap_or(1);
        if wheels < 2 {
            continue;
        }
        let share = leg.multi_strut_deflated_share;
        for case in cases {
            let deflated = if case.label.contains("2 tires deflated") {
                2
            } else if case.label.contains("1 tire deflated") {
                1
            } else {
                continue;
            };
            if deflated == 2 && wheels < 4 {
                continue;
            }
            for l in case.legs.iter().filter(|l| l.leg == leg.name) {
                if l.vertical_n <= 0.0 {
                    continue;
                }
                let flat = share.unwrap_or(0.0) * l.vertical_n;
                let inflated =
                    (l.vertical_n - f64::from(deflated) * flat) / f64::from(wheels - deflated);
                out.deflated_wheel_loads.push(DeflatedWheelLoad {
                    case: case.label.clone(),
                    leg: leg.name.clone(),
                    deflated,
                    unit_vertical_n: l.vertical_n,
                    inflated_wheel_n: inflated,
                    deflated_wheel_n: flat,
                });
            }
        }
    }
    if !out.deflated_wheel_loads.is_empty() {
        assumptions.push("25.511(c)(2): the ground reactions of a unit with deflated tires are shared equally by its inflated tires, unless the leg gives multi_strut_deflated_share (your rational distribution for a unit with more than one shock strut), which each deflated tire then carries.".into());
    }
}

/// 23.479(d) (and 25.473(c)(4)): response of the overhung masses in the level landing.
pub(crate) fn overhung(
    c: &Contract,
    gear: &Gear,
    lay: &Layout,
    all: &[Computed],
    out: &mut DynamicsResults,
    assumptions: &mut Vec<String>,
    issues: &mut Vec<Issue>,
) {
    let far25 = c.aircraft.cert_basis.is_part25();
    let clause = if far25 { "25.473(c)(4)" } else { "23.479(d)" };
    let masses: &[OverhungMass] = gear
        .dynamics
        .as_ref()
        .map_or(&[], |d| d.overhung_masses.as_slice());
    if masses.is_empty() {
        issues.push(warn(
            "gear.dynamics.overhung_masses",
            format!("{clause} response of tip tanks and overhung masses not computed: none given"),
            "List any tip tank or wing-mounted engine with its mass and vertical mode, or ignore this if there is none.",
        ));
        return;
    }
    let times: Vec<f64> = lay
        .mains
        .iter()
        .filter_map(|l| l.dynamics.as_ref().and_then(|d| d.time_to_peak_load_s))
        .collect();
    if times.is_empty() {
        issues.push(warn(
            "gear.legs.dynamics.time_to_peak_load_s",
            format!("{clause} response not computed: no main-gear time to peak load"),
            "Give time_to_peak_load_s on the main legs.",
        ));
        return;
    }
    let level: &[&str] = if far25 {
        &["25.479(b)", "25.479(c)(1)"]
    } else {
        &["23.479(a)(1)", "23.479(a)(2)(ii)"]
    };
    let factor = all
        .iter()
        .filter(|k| {
            !k.case.clause.contains("25.511")
                && !k.case.clause.contains("App. D")
                && level.iter().any(|c| k.case.clause.contains(c))
        })
        .map(|k| k.case.legs.iter().map(|l| l.vertical_n).sum::<f64>() / k.weight_n)
        .fold(0.0, f64::max);
    for m in masses {
        let amp = times
            .iter()
            .map(|&t| half_sine_amplification(m.vertical_frequency_hz, m.damping_ratio, t))
            .fold(0.0, f64::max);
        let load_factor = 1.0 + amp * factor;
        out.overhung.push(OverhungResponse {
            name: m.name.clone(),
            clause: clause.into(),
            ground_factor: factor,
            amplification: amp,
            load_factor,
            vertical_n: m.mass_kg * G0 * load_factor,
        });
    }
    assumptions.push(format!(
        "{clause} prints no method. ALDER's: airplane lift equal to the weight (23.479(d) allows it), so the rigid airplane accelerates with the vertical ground reaction of the level landing; a half-sine pulse peaking at the main gear's time_to_peak_load_s; one damped mode per mass, no coupling back into the airframe, no pitch or roll motion, no fore-and-aft response to the drag loads."
    ));
}
