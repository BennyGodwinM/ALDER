//! Civil pitch manoeuvres as time histories: 14 CFR 23.423(a) (sudden pitch control at VA), 25.331(c)(1)
//! (unchecked nose-up manoeuvre at VA) and 25.331(c)(2) (checked manoeuvres VA to VD). Read from the rendered
//! printed pages of the 1 Jan 2017 edition: Part 23 p. 226; Part 25 pp. 423-425.
//!
//! The airplane response is the linear short-period model of [`crate::milspec_pitch`], started from 1 g trim at
//! constant speed, driven by the designer's `[pitch_control]` derivatives. The horizontal tail load at each
//! instant is the rigid-airplane moment balance:
//!
//! ```text
//! L_t(t) = L_bal(n(t), V) - Iyy q'(t) / (x_t - x_ac,wing)
//! ```
//!
//! where `L_bal` is the balancing load of the wing-load method (23.421, no pitching acceleration) at the
//! instantaneous load factor, up positive, `q'` nose-up positive.
//!
//! Control inputs:
//! * 23.423(a) and 25.331(c)(1): step (or ramp at `max_rate_deg_s`) to the stop or pilot limit, then held.
//! * 25.331(c)(2)(i): `d1 sin(w t)` up to `3 pi / (2 w)`, the reverse direction truncated at its own limit.
//! * 25.331(c)(2)(iii): `d1 sin(w t)` to `t1 = pi/(2w)`, held `dt`, then `d1 sin(w (t - dt))` to
//!   `t2 + pi/w`; `dt` is the least hold that reaches the limit load factor, not more than 5 s.
//!
//! `w` is the undamped short-period frequency of the model, but not less than `pi V / (2 VA)`.
//!
//! * 25.331(c)(2)(iv): `[pitch_control.system_input]` (a stick pusher or similar) moves the control nose-down
//!   from the instant the load factor reaches its activation value; (i)-(iii) are then solved again with it.
//! * 25.331(a)(2) out-of-trim (25.255(a), read from printed p. 421): `[pitch_control.mistrim]` gives the
//!   degree of out-of-trim `eps` in both directions. The airplane is in 1 g flight with the control holding
//!   the mistrim at `-/+ eps k`, so the travel left to the stops and to the pilot limit moves by the same
//!   amount (`k` = control degrees per degree of trim).
//!
//! Not modelled: control-system dynamics, the chordwise load distribution of the tail (25.331(a)(2)),
//! thrust and flexibility effects, nonlinear lift.

use crate::contract::{
    CertBasis, Contract, Issue, Mistrim, PitchControl, PitchSystemInput, Severity, SurfaceKind,
};
use crate::flight_effects::{load_altitudes_m, section_at, tail_ratio_at, wing_slope_ratio};
use crate::milspec_pitch::{Airframe, Sample, ShortPeriod, STEP_S, TOO_FAST, TOO_FAST_ACTION};
use crate::vn::VnResult;
use crate::wing::{balancing_tail_load, WingLoads};
use std::f64::consts::PI;

const G: f64 = 9.80665;
/// History output interval in steps (0.02 s).
const EVERY: usize = 20;
/// Longest simulated time of a held input, s.
const T_HELD: f64 = 10.0;
/// 25.331(c)(2)(iii): the hold need not exceed five seconds.
const HOLD_MAX_S: f64 = 5.0;
/// 25.255(a)(1): the duration of the trim movement, s.
const TRIM_TIME_S: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchSample {
    pub t_s: f64,
    /// Control (surface) deflection, degrees, positive nose-up.
    pub control_deg: f64,
    pub n: f64,
    pub pitch_rate_rad_s: f64,
    pub pitch_accel_rad_s2: f64,
    /// Balancing load at `n` and the entry speed, N, up.
    pub balancing_n: f64,
    /// `-Iyy q' / arm`, N, up.
    pub inertial_n: f64,
    pub tail_load_n: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Manoeuvre {
    pub condition: String,
    /// "23.423(a)", "25.331(c)(1)", "25.331(c)(2)" or "25.331(c)(2)(iv)".
    pub clause: String,
    pub nose_up: bool,
    pub speed: &'static str,
    pub v_eas_ms: f64,
    pub altitude_m: f64,
    /// Input frequency of the checked manoeuvre, rad/s.
    pub omega_rad_s: Option<f64>,
    /// Hold `dt` of 25.331(c)(2)(iii), s; zero for the plain sine.
    pub hold_s: f64,
    /// Largest control deflection of the input after scaling, degrees from the initial position, signed.
    pub control_deg: f64,
    /// Out-of-trim state at the start as equivalent control deflection, degrees, positive for a nose-up
    /// mistrim (25.255(a)); the control angle from its in-trim position is `control_deg - trim_offset_deg`.
    pub trim_offset_deg: f64,
    /// The system input included in this manoeuvre, 25.331(c)(2)(iv).
    pub system: Option<String>,
    /// Amplitude scale of 25.331(c)(2)(ii), 1 or less.
    pub scale: f64,
    /// The target load factor was reached (25.331(c)(2) only; otherwise true when the history was cut at it).
    pub reached: bool,
    /// Largest (nose-up) or smallest (nose-down) load factor within the history.
    pub n_extreme: f64,
    pub pitch_accel_max_rad_s2: f64,
    pub pitch_rate_max_rad_s: f64,
    /// End of the history used for the loads, s.
    pub end_s: f64,
    /// Largest up and largest down tail load in the history.
    pub max_up: PitchSample,
    pub max_down: PitchSample,
    /// Every 0.02 s, plus the end.
    pub history: Vec<PitchSample>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PitchLoads {
    pub manoeuvres: Vec<Manoeuvre>,
    pub assumptions: Vec<String>,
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

/// The 25.331(c)(2)(i)/(iii) control shape for unit initial-direction amplitude; `rev` is the reverse-direction
/// limit as a fraction of the initial one. `dt = 0` gives the plain sine of (i).
fn checked_shape(t: f64, w: f64, dt: f64, rev: f64) -> f64 {
    let t1 = PI / (2.0 * w);
    let v = if t < t1 {
        (w * t).sin()
    } else if t < t1 + dt {
        1.0
    } else {
        (w * (t - dt)).sin()
    };
    v.max(-rev)
}

/// Degree of out-of-trim of 25.255(a) as equivalent control deflection, degrees: (nose-up, nose-down).
pub fn mistrim_control_deg(m: &Mistrim) -> (f64, f64) {
    let movement = m
        .trim_rate_deg_s
        .map(|r| TRIM_TIME_S * r)
        .or(m.equivalent_trim_deg)
        .unwrap_or(0.0);
    let one = |travel: Option<f64>| {
        // (1) is limited by the trim stops; (2) is what the autopilot sustains.
        let moved = travel.map_or(movement, |t| movement.min(t));
        moved.max(m.autopilot_mistrim_deg.unwrap_or(0.0)) * m.control_per_trim_deg
    };
    (one(m.travel_nose_up_deg), one(m.travel_nose_down_deg))
}

/// The system input of 25.331(c)(2)(iv) at one dynamic pressure and mass.
#[derive(Clone, Copy)]
struct System {
    n_on: f64,
    /// Nose-down deflection, rad.
    deflection: f64,
    rate: Option<f64>,
    duration: Option<f64>,
}

impl System {
    fn new(s: &PitchSystemInput, qbar_s: f64, mass_kg: f64) -> Self {
        System {
            n_on: s
                .activation_n
                .unwrap_or_else(|| s.activation_cl.unwrap_or(0.0) * qbar_s / (mass_kg * G)),
            deflection: s.deflection_deg.to_radians(),
            rate: s.rate_deg_s.map(f64::to_radians),
            duration: s.duration_s,
        }
    }

    /// Nose-down deflection (positive) at `tau` seconds after activation.
    fn at(&self, tau: f64) -> f64 {
        if tau < 0.0 {
            return 0.0;
        }
        let d = self.deflection;
        let rise = self.rate.map_or(0.0, |r| d / r);
        if tau < rise {
            return self.rate.map_or(d, |r| r * tau);
        }
        match self.duration {
            Some(hold) if tau > rise + hold => self
                .rate
                .map_or(0.0, |r| (d - r * (tau - rise - hold)).max(0.0)),
            _ => d,
        }
    }
}

/// The control history with the system's share: the system acts from the first instant the response to the
/// pilot alone reaches its load factor (the two histories are the same until then), and the sum stays within
/// the surface travel `(up, down)`, rad. Returns the activation time.
fn with_system<'a>(
    model: &ShortPeriod,
    system: System,
    pilot: &'a dyn Fn(f64) -> f64,
    travel: (f64, f64),
    t_end: f64,
) -> (Option<f64>, impl Fn(f64) -> f64 + 'a) {
    let t_on = model
        .response(pilot, t_end)
        .iter()
        .position(|x| 1.0 + x.dn >= system.n_on)
        .map(|k| k as f64 * STEP_S);
    let d = move |t: f64| match t_on {
        Some(on) => (pilot(t) - system.at(t - on)).clamp(-travel.1, travel.0),
        None => pilot(t),
    };
    (t_on, d)
}

struct Case<'a> {
    model: ShortPeriod,
    cond: &'a str,
    mass_kg: f64,
    cg_x: f64,
    iyy: f64,
    cm_ac: f64,
    /// Tail arm from the wing aerodynamic centre at the Mach number of the case, m.
    arm: f64,
    /// Aft movement of the wing aerodynamic centre with Mach number, m.
    ac_shift_m: f64,
    v: f64,
    trim_offset_deg: f64,
}

impl Case<'_> {
    fn sample(&self, c: &Contract, k: usize, r: &Sample, d_rad: f64) -> PitchSample {
        let n = 1.0 + r.dn;
        // An aft-moved aerodynamic centre is a further forward CG and a shorter tail arm.
        let bal = balancing_tail_load(
            c,
            self.cm_ac,
            self.cg_x - self.ac_shift_m,
            self.mass_kg,
            n,
            self.v,
        )
        .expect("wing and tail checked")
            * (self.arm + self.ac_shift_m)
            / self.arm;
        let inertial = -self.iyy * r.qdot_rad_s2 / self.arm;
        PitchSample {
            t_s: k as f64 * STEP_S,
            control_deg: d_rad.to_degrees(),
            n,
            pitch_rate_rad_s: r.q_rad_s,
            pitch_accel_rad_s2: r.qdot_rad_s2,
            balancing_n: bal,
            inertial_n: inertial,
            tail_load_n: bal + inertial,
        }
    }

    /// Run the input `d` to `t_end`, cut at the first sample for which `stop(n)` holds, and reduce.
    #[allow(clippy::too_many_arguments)]
    fn reduce(
        &self,
        c: &Contract,
        meta: (&str, bool, &'static str, f64),
        d: &dyn Fn(f64) -> f64,
        t_end: f64,
        stop: &dyn Fn(f64) -> bool,
    ) -> (Manoeuvre, bool) {
        let (clause, nose_up, speed, altitude_m) = meta;
        let r = self.model.response(d, t_end);
        let last = r.iter().position(|x| stop(1.0 + x.dn));
        let cut = last.is_some();
        let last = last.unwrap_or(r.len() - 1);
        let samples: Vec<PitchSample> = r[..=last]
            .iter()
            .enumerate()
            .map(|(k, x)| self.sample(c, k, x, d(k as f64 * STEP_S)))
            .collect();
        let by = |a: &&PitchSample, b: &&PitchSample| a.tail_load_n.total_cmp(&b.tail_load_n);
        let max_up = *samples.iter().max_by(by).expect("non-empty");
        let max_down = *samples.iter().min_by(by).expect("non-empty");
        let sign = if nose_up { 1.0 } else { -1.0 };
        let n_extreme = samples
            .iter()
            .map(|x| x.n)
            .max_by(|a, b| (sign * a).total_cmp(&(sign * b)))
            .expect("non-empty");
        let largest = |f: &dyn Fn(&PitchSample) -> f64| {
            samples.iter().map(|x| f(x).abs()).fold(0.0, f64::max)
        };
        let m = Manoeuvre {
            condition: self.cond.into(),
            clause: clause.into(),
            nose_up,
            speed,
            v_eas_ms: self.v,
            altitude_m,
            omega_rad_s: None,
            hold_s: 0.0,
            control_deg: samples
                .iter()
                .map(|x| x.control_deg)
                .max_by(|a, b| (sign * a).total_cmp(&(sign * b)))
                .expect("non-empty"),
            trim_offset_deg: self.trim_offset_deg,
            system: None,
            scale: 1.0,
            reached: cut,
            n_extreme,
            pitch_accel_max_rad_s2: largest(&|x| x.pitch_accel_rad_s2),
            pitch_rate_max_rad_s: largest(&|x| x.pitch_rate_rad_s),
            end_s: last as f64 * STEP_S,
            max_up,
            max_down,
            history: samples
                .iter()
                .enumerate()
                .filter(|(k, _)| k % EVERY == 0 || *k == last)
                .map(|(_, s)| *s)
                .collect(),
        };
        (m, cut)
    }
}

/// Speed VA from the contract, else the V-n point A (flagged).
fn va_eas(c: &Contract, vn: &VnResult, issues: &mut Vec<Issue>) -> Option<f64> {
    c.speeds.va_eas_ms.or_else(|| {
        let v = vn
            .diagrams
            .first()
            .and_then(|d| d.points.iter().find(|p| p.label == "A"))
            .map(|p| p.v_eas_ms)?;
        issues.push(issue(
            Severity::Warning,
            "speeds.va_eas_ms",
            "not given: the pitch manoeuvres use the V-n point A speed",
            "Give VA in [speeds].",
        ));
        Some(v)
    })
}

/// The civil pitch manoeuvres for every loading condition: 23.423(a) for `far23`, 25.331(c)(1) and (c)(2)
/// for `far25`, at sea level and the design altitude.
pub fn compute(c: &Contract, vn: &VnResult, wing: &WingLoads) -> Result<PitchLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, vn, wing))
}

fn compute_rules(c: &Contract, vn: &VnResult, wing: &WingLoads) -> Result<PitchLoads, Vec<Issue>> {
    let err = |p: &str, m: &str, a: &str| vec![issue(Severity::Error, p, m, a)];
    let far25 = match c.aircraft.cert_basis {
        CertBasis::Far23 | CertBasis::Cs23 => false,
        CertBasis::Far25 | CertBasis::Cs25 => true,
        _ => {
            return Err(err(
                "aircraft.cert_basis",
                "23.423(a) and 25.331(c) are implemented for far23 and far25 only",
                "Use cert_basis = \"far23\", \"cs23\", \"far25\" or \"cs25\" (or `alder pitch --mil-class`).",
            ))
        }
    };
    let what = if far25 { "25.331(c)" } else { "23.423(a)" };
    let Some(pc): Option<&PitchControl> = c.pitch_control.as_ref() else {
        return Err(err(
            "pitch_control",
            &format!("{what} not computed: no [pitch_control] data"),
            "Add [pitch_control] (stop deflection, Cm_delta, Cm_alpha, Cm_q) from your stability and control data.",
        ));
    };
    let wing_s = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing);
    let has_tail = c.surfaces.iter().any(|s| s.kind == SurfaceKind::Htail);
    let (Some(wing_s), true) = (wing_s, has_tail) else {
        return Err(err(
            "surfaces",
            &format!("{what} not computed: a wing and a horizontal tail are needed (canard airplanes are not handled)"),
            "Add the wing and the horizontal tail to [[surfaces]].",
        ));
    };
    let Some(arm) = crate::wing::balancing_arm_m(c).filter(|a| *a > 0.1) else {
        return Err(err(
            "surfaces.htail",
            &format!("{what} not computed: the tail is not aft of the wing"),
            "Check the tail position.",
        ));
    };
    let mut issues = Vec::new();
    let Some(va) = va_eas(c, vn, &mut issues) else {
        return Err(err(
            "speeds.va_eas_ms",
            &format!("{what} not computed: no VA"),
            "Give VA in [speeds].",
        ));
    };
    let s = wing_s.area_m2;
    let cbar = s / wing_s.span_m;
    let mac = crate::tail::x_ac_horizontal(wing_s).1;
    let cla = pc.cl_alpha_per_rad.unwrap_or_else(|| {
        issues.push(issue(
            Severity::Warning,
            "pitch_control.cl_alpha_per_rad",
            "not given: the Helmbold estimate of the wing is used",
            "Give the airplane lift-curve slope.",
        ));
        crate::tail::helmbold_slope(wing_s.span_m * wing_s.span_m / s)
    });
    let cld = pc.cl_delta_per_rad.unwrap_or(0.0);
    let stop_up = pc.max_deflection_deg;
    let stop_dn = pc
        .max_deflection_nose_down_deg
        .unwrap_or(pc.max_deflection_deg);
    let rate = pc.max_rate_deg_s.map(f64::to_radians);
    // 25.331(a)(2): in trim, and out of trim by 25.255(a) both ways.
    let mut trims = vec![0.0];
    if let Some(m) = pc.mistrim.as_ref() {
        if far25 {
            let (up, dn) = mistrim_control_deg(m);
            trims.extend([up, -dn].into_iter().filter(|x| x.abs() > 1e-9));
        } else {
            issues.push(issue(
                Severity::Warning,
                "pitch_control.mistrim",
                "not used: the out-of-trim conditions belong to 25.331(a)(2)",
                "Remove it for a Part 23 airplane.",
            ));
        }
    }
    let system = pc.system_input.as_ref().filter(|_| far25);
    if pc.system_input.is_some() && !far25 {
        issues.push(issue(
            Severity::Warning,
            "pitch_control.system_input",
            "not used: the system inputs belong to 25.331(c)(2)(iv)",
            "Remove it for a Part 23 airplane.",
        ));
    }
    let mut system_acted = false;
    let mut alts = vec![0.0];
    if c.speeds.design_altitude_m > 0.0 {
        alts.push(c.speeds.design_altitude_m);
    }
    let alts = load_altitudes_m(c, alts);
    let speeds: Vec<(&'static str, f64, Option<f64>)> = if far25 {
        vec![
            ("VA", va, pc.deflection_va_deg),
            ("VC", c.speeds.vc_eas_ms, pc.deflection_vc_deg),
            ("VD", c.speeds.vd_eas_ms, pc.deflection_vd_deg),
        ]
    } else {
        vec![("VA", va, pc.deflection_va_deg)]
    };
    let n_pos = vn.n_pos;
    let rho0 = crate::atmosphere::RHO0;
    let mut out = Vec::new();
    let mut warned_iyy = false;
    for cond in crate::loading::conditions(c) {
        let iyy = c
            .longitudinal
            .as_ref()
            .and_then(|l| l.iyy_kgm2)
            .unwrap_or_else(|| {
                if !warned_iyy {
                    warned_iyy = true;
                    issues.push(issue(
                        Severity::Warning,
                        "longitudinal.iyy_kgm2",
                        "not given: the pitch inertia is summed from the mass items, which under-estimates it unless the items carry their own inertia",
                        "Give longitudinal.iyy_kgm2 from the mass properties model.",
                    ));
                }
                crate::tail::inertias(c, &cond).0
            });
        for &(vname, v, pilot) in &speeds {
            for &alt in &alts {
                let qbar = 0.5 * rho0 * v * v;
                let v_tas = v * (rho0 / crate::atmosphere::isa(alt).density_kgm3).sqrt();
                // [pitch_control] holds low-speed derivatives: the wing-borne ones follow the whole-airplane
                // slope with Mach number, the tail and elevator ones the tail slope.
                let (rw, rt) = (wing_slope_ratio(c, v, alt), tail_ratio_at(c, v, alt));
                let sec = section_at(c, v, alt, wing.cm_ac);
                let ac_shift_m = sec.ac_shift * mac;
                let cm_alpha = rw * (pc.cm_alpha_per_rad - cla * ac_shift_m / cbar);
                for &offset in &trims {
                    let model = ShortPeriod::new(
                        &Airframe {
                            area_m2: s,
                            chord_m: cbar,
                            mass_kg: cond.mass_kg,
                            iyy_kgm2: iyy,
                            cl_alpha: rw * cla,
                            cl_delta: rt * cld,
                            cm_alpha,
                            cm_q: rt * pc.cm_q_per_rad,
                            cm_alpha_dot: 0.0,
                            cm_delta: rt * pc.cm_delta_per_rad,
                        },
                        qbar,
                        v_tas,
                    );
                    if !model.resolvable() {
                        return Err(err("longitudinal.iyy_kgm2", TOO_FAST, TOO_FAST_ACTION));
                    }
                    let case = Case {
                        model,
                        cond: &cond.name,
                        mass_kg: cond.mass_kg,
                        cg_x: cond.cg_m[0],
                        iyy,
                        cm_ac: sec.cm_ac,
                        arm: arm - ac_shift_m,
                        ac_shift_m,
                        v,
                        trim_offset_deg: offset,
                    };
                    // Travel from the initial control position, which holds the mistrim at -offset.
                    let from_start =
                        |up: f64, dn: f64| ((up + offset).max(0.0), (dn - offset).max(0.0));
                    let (lim_up, lim_dn) = from_start(
                        pilot.unwrap_or(stop_up).min(stop_up),
                        pilot.unwrap_or(stop_dn).min(stop_dn),
                    );
                    let (lim_up, lim_dn) = (lim_up.to_radians(), lim_dn.to_radians());
                    let travel = from_start(stop_up, stop_dn);
                    let travel = (travel.0.to_radians(), travel.1.to_radians());
                    if lim_up <= 0.0 || lim_dn <= 0.0 {
                        issues.push(issue(
                            Severity::Error,
                            "pitch_control.mistrim",
                            format!("the out-of-trim of {offset:.1} degrees leaves no control travel in one direction at {vname}: no manoeuvre computed from that state"),
                            "Check control_per_trim_deg, the trim data and the control travel.",
                        ));
                        continue;
                    }
                    let held = |d1: f64| {
                        move |t: f64| match rate {
                            Some(r) => d1.signum() * (r * t).min(d1.abs()),
                            None => d1,
                        }
                    };
                    if !far25 {
                        // 23.423(a). The linear model has no stall, so the history ends where the load
                        // factor passes the stall value of [aero].
                        let w = cond.mass_kg * G;
                        let cap = |cl: f64| qbar * s * cl / w;
                        let (n_hi, n_lo) = sec.cl_max.map_or((n_pos, vn.n_neg), |max| {
                            let neg = sec.cl_max_neg.map(f64::abs).unwrap_or(max);
                            (cap(max), -cap(neg))
                        });
                        for (nose_up, d1) in [(true, lim_up), (false, -lim_dn)] {
                            let (m, _) = case.reduce(
                                c,
                                ("23.423(a)", nose_up, vname, alt),
                                &held(d1),
                                T_HELD,
                                &|n| if nose_up { n >= n_hi } else { n <= n_lo },
                            );
                            out.push(m);
                        }
                        continue;
                    }
                    if vname == "VA" {
                        // (c)(1): loads after n exceeds the positive limit need not be considered.
                        let (m, _) = case.reduce(
                            c,
                            ("25.331(c)(1)", true, vname, alt),
                            &held(lim_up),
                            T_HELD,
                            &|n| n > n_pos,
                        );
                        out.push(m);
                    }
                    // (c)(2), with the pilot alone and then with the system of (iv).
                    let m = &case.model;
                    // NaN for a statically unstable airplane, so the floor then applies.
                    let w = m.frequency_damping().0.max(PI * v / (2.0 * va));
                    let mut systems = vec![None];
                    systems.extend(system.map(|x| Some(System::new(x, qbar * s, cond.mass_kg))));
                    for nose_up in [true, false] {
                        let (d1, d_rev, sign) = if nose_up {
                            (lim_up, lim_dn, 1.0)
                        } else {
                            (lim_dn, lim_up, -1.0)
                        };
                        let rev = d_rev / d1;
                        // Load factor change needed: to n+ going up, to 0 g going down.
                        let target = if nose_up { n_pos - 1.0 } else { 1.0 };
                        let t_max = |dt: f64| 3.0 * PI / (2.0 * w) + dt;
                        for &sys in &systems {
                            let peak = |scale: f64, dt: f64| {
                                let pilot =
                                    |t: f64| sign * scale * d1 * checked_shape(t, w, dt, rev);
                                let largest = |d: &dyn Fn(f64) -> f64| {
                                    m.response(d, t_max(dt))
                                        .iter()
                                        .map(|x| sign * x.dn)
                                        .fold(0.0, f64::max)
                                };
                                match sys {
                                    Some(sys) => {
                                        largest(&with_system(m, sys, &pilot, travel, t_max(dt)).1)
                                    }
                                    None => largest(&pilot),
                                }
                            };
                            let bisect = |f: &dyn Fn(f64) -> f64, top: f64| {
                                let (mut lo, mut hi) = (0.0, top);
                                for _ in 0..30 {
                                    let mid = 0.5 * (lo + hi);
                                    if f(mid) >= target {
                                        hi = mid;
                                    } else {
                                        lo = mid;
                                    }
                                }
                                hi
                            };
                            let p0 = peak(1.0, 0.0);
                            let (dt, scale, reached) = if p0 >= target {
                                // Linear in the amplitude without the system.
                                let scale = match sys {
                                    Some(_) => bisect(&|k| peak(k, 0.0), 1.0),
                                    None => target / p0,
                                };
                                (0.0, scale, true)
                            } else if peak(1.0, HOLD_MAX_S) < target {
                                (HOLD_MAX_S, 1.0, false)
                            } else {
                                (bisect(&|dt| peak(1.0, dt), HOLD_MAX_S), 1.0, true)
                            };
                            let pilot = |t: f64| sign * scale * d1 * checked_shape(t, w, dt, rev);
                            // (v): loads after n goes below 0 g (nose-up) or above n+ (nose-down).
                            let stop = |n: f64| {
                                if nose_up {
                                    n < 0.0
                                } else {
                                    n > n_pos
                                }
                            };
                            let mut man = match sys {
                                Some(sys) => {
                                    let (t_on, d) = with_system(m, sys, &pilot, travel, t_max(dt));
                                    if t_on.is_none() {
                                        continue;
                                    }
                                    system_acted = true;
                                    let meta = ("25.331(c)(2)(iv)", nose_up, vname, alt);
                                    let mut man = case.reduce(c, meta, &d, t_max(dt), &stop).0;
                                    man.system = system.map(|x| x.name.clone());
                                    man
                                }
                                None => {
                                    let meta = ("25.331(c)(2)", nose_up, vname, alt);
                                    case.reduce(c, meta, &pilot, t_max(dt), &stop).0
                                }
                            };
                            man.omega_rad_s = Some(w);
                            man.hold_s = dt;
                            man.scale = scale;
                            man.reached = reached;
                            out.push(man);
                        }
                    }
                }
            }
        }
    }
    if let Some(x) = system {
        if !system_acted {
            issues.push(issue(
                Severity::Warning,
                "pitch_control.system_input",
                format!("'{}' never reaches its activation condition in the checked manoeuvres: they are unaffected", x.name),
                "Check activation_n or activation_cl.",
            ));
        }
    }
    let mut assumptions = vec![format!(
        "{what}: linear two-degree-of-freedom short-period model at constant speed from 1 g trim, driven by your [pitch_control] derivatives (Cm_alpha {:.3}, Cm_q {:.3}, Cm_delta {:.3} per rad; CL_alpha {cla:.2} per rad, CL_delta {cld:.2}), used for every loading condition; surface deflection proportional to the flight deck control; Cm_alphadot is taken as zero (less pitch damping than the airplane has). Tail load = balancing load at the instantaneous n and entry speed minus Iyy q' over the {arm:.2} m between the wing and tail aerodynamic centres. Sea level and {:.0} m; no thrust or flexibility effects.",
        pc.cm_alpha_per_rad,
        pc.cm_q_per_rad,
        pc.cm_delta_per_rad,
        c.speeds.design_altitude_m
    )];
    assumptions.push(crate::wing::body_moment_note(c));
    if crate::wing::body_moment(c).is_some() {
        assumptions.push("The fuselage moment enters the balancing load (and the tail arm is from the wing-body aerodynamic centre). The motion comes from your [pitch_control] derivatives, which must be for the whole airplane: aero.body_dcm_dcl is not added to Cm_alpha.".into());
    }
    assumptions.push(if c.compressibility.is_some() {
        "Mach correction: the derivatives above are taken as low-speed values. At the Mach number of each speed and altitude (no higher than MC, MD above VC) CL_alpha and Cm_alpha are multiplied by cl_alpha_per_rad(M) / aero.cl_alpha_per_rad, CL_delta, Cm_delta and Cm_q by tail_cl_alpha_ratio (1 when not given), and compressibility.cm_ac, ac_frac (which also moves Cm_alpha) and CL max are used in the balancing load and stall value. This scaling is ALDER's, not a method of the regulation. The altitudes include the design and highest altitudes and those where VC reaches MC and VD reaches MD.".to_string()
    } else {
        "No Mach correction: give [compressibility] if the airplane flies fast enough for it to matter.".to_string()
    });
    assumptions.push(if far25 {
        format!("25.331(c)(1): control moved {} to the stop or pilot limit and held; loads are kept until n first exceeds {n_pos:.2} (or {T_HELD:.0} s). 25.331(c)(2): the history runs to the end of the prescribed input, cut at 0 g (nose-up) or n {n_pos:.2} (nose-down); the reverse deflection is truncated at its own stop or pilot limit.",
            if rate.is_some() { "at max_rate_deg_s" } else { "instantaneously (conservative)" })
    } else {
        format!("23.423(a): control moved {} to the stop or pilot limit and held. The history ends when n reaches the stall value q S CLmax / W of [aero] (the linear model has no stall) or after {T_HELD:.0} s; the regulation states no cut-off.",
            if rate.is_some() { "at max_rate_deg_s" } else { "instantaneously (conservative)" })
    });
    if far25 {
        assumptions.push(match pc.mistrim.as_ref() {
            Some(m) => {
                let (up, dn) = mistrim_control_deg(m);
                format!("25.331(a)(2), 25.255(a): every manoeuvre is also started out of trim, {up:.2} degrees (nose-up mistrim) and {dn:.2} degrees (nose-down) of equivalent control, from your trim rate or manual-trim equivalent over 3 s (limited by the trim travel) or your autopilot mistrim, whichever is greater. The control holds the mistrim at 1 g, so the travel left to the stops and the pilot limit moves by the same amount; control deflections are from that initial position. The same out-of-trim is applied at every speed; the tail's chordwise load distribution is not computed.")
            }
            None => "25.331(a)(2): manoeuvres start in trim; the out-of-trim conditions of 25.255 are not computed (give [pitch_control.mistrim]).".into(),
        });
        assumptions.push(match system {
            Some(x) => format!("25.331(c)(2)(iv): '{}' adds {} degrees nose-down{}{} from the instant the load factor reaches {}, within the surface stops; (c)(2)(i)-(iii) are solved again with it and both histories are kept (the pilot-only one is the envelope if the system is inoperative). Not applied to (c)(1); re-activation is not modelled.",
                x.name,
                x.deflection_deg,
                x.rate_deg_s.map_or(String::new(), |r| format!(" at {r} deg/s")),
                x.duration_s.map_or(String::new(), |t| format!(" for {t} s")),
                match (x.activation_n, x.activation_cl) {
                    (Some(n), _) => format!("n = {n}"),
                    (None, cl) => format!("CL = {}", cl.unwrap_or(0.0)),
                }),
            None => "25.331(c)(2)(iv): no system input given ([pitch_control.system_input], for example a stick pusher); if the airplane has one, its effect is not computed.".into(),
        });
    }
    Ok(PitchLoads {
        manoeuvres: out,
        assumptions,
        issues,
    })
}

/// The governing tail loads of the manoeuvres: for each loading condition and clause, the largest up and the
/// largest down load, with the manoeuvre it comes from.
pub fn governing(p: &PitchLoads) -> Vec<(&Manoeuvre, PitchSample, &'static str)> {
    let mut out: Vec<(&Manoeuvre, PitchSample, &'static str)> = Vec::new();
    for m in &p.manoeuvres {
        for (s, tag, sign) in [(m.max_up, "up", 1.0), (m.max_down, "down", -1.0)] {
            match out
                .iter_mut()
                .find(|(o, _, t)| o.condition == m.condition && o.clause == m.clause && *t == tag)
            {
                Some(o) => {
                    if sign * s.tail_load_n > sign * o.1.tail_load_n {
                        *o = (m, s, tag);
                    }
                }
                None => out.push((m, s, tag)),
            }
        }
    }
    out
}

/// Short label of a tail case taken from a manoeuvre, without the loading condition.
pub(crate) fn case_label(m: &Manoeuvre, s: &PitchSample, tag: &str) -> String {
    let trim = if m.trim_offset_deg == 0.0 {
        String::new()
    } else {
        format!(
            " mistrim {} {:.1} deg",
            if m.trim_offset_deg > 0.0 {
                "nose-up"
            } else {
                "nose-down"
            },
            m.trim_offset_deg.abs()
        )
    };
    format!(
        "{} {} {} h={:.0} m{trim} t={:.2} s, largest {tag}",
        m.clause,
        if m.nose_up { "nose-up" } else { "nose-down" },
        m.speed,
        m.altitude_m,
        s.t_s
    )
}

/// The manoeuvres for `alder tail`: the result, or its problems as warnings so the other tail cases are still
/// given.
pub(crate) fn for_tail(
    c: &Contract,
    vn: &VnResult,
    wing: &WingLoads,
    issues: &mut Vec<Issue>,
    assumptions: &mut Vec<String>,
) -> Option<PitchLoads> {
    match compute(c, vn, wing) {
        Ok(p) => {
            issues.extend(p.issues.iter().cloned());
            assumptions.extend(p.assumptions.iter().cloned());
            Some(p)
        }
        Err(e) => {
            issues.extend(e.into_iter().map(|mut i| {
                i.severity = Severity::Warning;
                i
            }));
            None
        }
    }
}

/// Pitch rate of one manoeuvre point of the V-n diagram (25.337(a), 25.331(a)(2)), sea level.
#[derive(Clone, Debug, PartialEq)]
pub struct PitchRate {
    pub condition: String,
    pub point: String,
    /// "pull-up" or "steady turn".
    pub manoeuvre: &'static str,
    pub v_eas_ms: f64,
    pub n: f64,
    pub pitch_rate_rad_s: f64,
    /// Yaw rate of the steady turn (zero in the pull-up), rad/s.
    pub yaw_rate_rad_s: f64,
    /// Angle-of-attack increment at the horizontal tail from the pitch rate, `q l / V`, degrees.
    pub tail_alpha_deg: f64,
    /// Elevator increment from 1 g trim, degrees nose-up positive; needs `[pitch_control]`.
    pub elevator_deg: Option<f64>,
    /// The same increment when out of trim by 25.255(a), from the in-trim position: with the nose-up
    /// mistrim and with the nose-down mistrim (25.331(a)(2), Part 25, needs `[pitch_control.mistrim]`).
    pub elevator_mistrim_deg: Option<(f64, f64)>,
}

/// Pitch rates appropriate to the pull-up (`q = g (n - 1) / V`) and level steady turn
/// (`q = g (n - 1/n) / V`, `r = g sqrt(1 - 1/n^2) / V`) at the manoeuvre points of the V-n diagrams.
pub fn rates(c: &Contract, vn: &VnResult) -> Vec<PitchRate> {
    use crate::contract::SurfaceKind;
    let surface = |k: SurfaceKind| c.surfaces.iter().find(|s| s.kind == k);
    let (Some(wing), Some(ht)) = (surface(SurfaceKind::Wing), surface(SurfaceKind::Htail)) else {
        return Vec::new();
    };
    let x_t = crate::tail::x_ac_horizontal(ht).0;
    let conds = crate::loading::conditions(c);
    let cbar = crate::tail::x_ac_horizontal(wing).1;
    let cl_a_est = crate::tail::helmbold_slope(wing.span_m * wing.span_m / wing.area_m2);
    let mut out = Vec::new();
    for d in &vn.diagrams {
        let Some(cond) = conds.iter().find(|k| k.name == d.condition) else {
            continue;
        };
        let l = x_t - cond.cg_m[0];
        for p in d
            .points
            .iter()
            .filter(|p| ["A", "D", "F", "G", "E"].contains(&p.label.as_str()))
        {
            let (n, v) = (p.n, p.v_eas_ms);
            if v <= 0.0 {
                continue;
            }
            let pull = G * (n - 1.0) / v;
            let mut kinds = vec![("pull-up", pull, 0.0)];
            if n > 1.0 {
                kinds.push((
                    "steady turn",
                    G * (n - 1.0 / n) / v,
                    G * (1.0 - 1.0 / (n * n)).sqrt() / v,
                ));
            }
            for (manoeuvre, q, r) in kinds {
                let elevator_deg = c.pitch_control.as_ref().and_then(|pc| {
                    // dCL = CLa da + CLd dd, 0 = Cma da + Cmd dd + Cmq q c / 2V.
                    let dcl = (n - 1.0) * cond.mass_kg * G
                        / (0.5 * crate::atmosphere::RHO0 * v * v * wing.area_m2);
                    // Low-speed derivatives, at the Mach number of the sea-level point.
                    let (rw, rt) = (wing_slope_ratio(c, v, 0.0), tail_ratio_at(c, v, 0.0));
                    let shift = section_at(c, v, 0.0, 0.0).ac_shift;
                    let cl_a0 = pc.cl_alpha_per_rad.unwrap_or(cl_a_est);
                    let cl_a = rw * cl_a0;
                    let cm_a = rw * (pc.cm_alpha_per_rad - cl_a0 * shift);
                    let cl_d = rt * pc.cl_delta_per_rad.unwrap_or(0.0);
                    let cm_d = rt * pc.cm_delta_per_rad;
                    let m_q = rt * pc.cm_q_per_rad * q * cbar / (2.0 * v);
                    let det = cl_a * cm_d - cl_d * cm_a;
                    (det.abs() > 1e-12).then(|| ((-cl_a * m_q - cm_a * dcl) / det).to_degrees())
                });
                let elevator_mistrim_deg = c
                    .pitch_control
                    .as_ref()
                    .and_then(|pc| pc.mistrim.as_ref())
                    .filter(|_| c.aircraft.cert_basis.is_part25())
                    .zip(elevator_deg)
                    .map(|(m, e)| {
                        let (up, dn) = mistrim_control_deg(m);
                        (e - up, e + dn)
                    });
                out.push(PitchRate {
                    condition: cond.name.clone(),
                    point: p.label.clone(),
                    manoeuvre,
                    v_eas_ms: v,
                    n,
                    pitch_rate_rad_s: q,
                    yaw_rate_rad_s: r,
                    tail_alpha_deg: (q * l / v).to_degrees(),
                    elevator_deg,
                    elevator_mistrim_deg,
                });
            }
        }
    }
    out
}

pub fn to_json(p: &PitchLoads) -> String {
    use serde_json::json;
    let sample = |s: &PitchSample| {
        json!({
            "t_s": s.t_s, "control_deg": s.control_deg, "n": s.n,
            "pitch_rate_rad_s": s.pitch_rate_rad_s, "pitch_accel_rad_s2": s.pitch_accel_rad_s2,
            "balancing_n": s.balancing_n, "inertial_n": s.inertial_n, "tail_load_n": s.tail_load_n,
        })
    };
    let v = json!({
        "assumptions": p.assumptions,
        "issues": p.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "manoeuvres": p.manoeuvres.iter().map(|m| json!({
            "condition": m.condition, "clause": m.clause, "nose_up": m.nose_up, "speed": m.speed,
            "v_eas_ms": m.v_eas_ms, "altitude_m": m.altitude_m, "omega_rad_s": m.omega_rad_s,
            "hold_s": m.hold_s, "control_deg": m.control_deg, "scale": m.scale, "reached": m.reached,
            "trim_offset_deg": m.trim_offset_deg, "system": m.system,
            "n_extreme": m.n_extreme, "pitch_accel_max_rad_s2": m.pitch_accel_max_rad_s2,
            "pitch_rate_max_rad_s": m.pitch_rate_max_rad_s, "end_s": m.end_s,
            "max_up": sample(&m.max_up), "max_down": sample(&m.max_down),
            "history": m.history.iter().map(sample).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    Manoeuvre { clause }
    PitchLoads { manoeuvres, assumptions, issues }
}
crate::cs_result!(PitchLoads);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_shape_follows_25_331_c2() {
        let w = 2.0;
        let t1 = PI / 4.0;
        // (i): sine to 3 pi / (2 w), ending at -1.
        assert!((checked_shape(t1, w, 0.0, 1.0) - 1.0).abs() < 1e-12);
        assert!((checked_shape(3.0 * t1, w, 0.0, 1.0) + 1.0).abs() < 1e-12);
        // Reverse direction truncated at the available displacement.
        assert_eq!(checked_shape(3.0 * t1, w, 0.0, 0.6), -0.6);
        // (iii): held at 1 from t1 to t1 + dt, then the same sine delayed by dt; tmax = t2 + pi / w.
        assert_eq!(checked_shape(t1 + 0.5, w, 1.0, 1.0), 1.0);
        let t_max = t1 + 1.0 + PI / w;
        assert!((checked_shape(t_max, w, 1.0, 1.0) + 1.0).abs() < 1e-12);
    }
}
