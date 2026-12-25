//! MIL-A-8861B(AS) 3.2.2 accelerated pitch manoeuvre and recovery: a short-period estimate.
//!
//! **ESTIMATE.** The clause asks for the control movements of Figure 3 (read from the page image, printed p. 12) and the
//! load factor reached; ALDER has no flight-dynamics model of the airplane, so it uses the linear two-degree-of-freedom
//! short-period model (angle of attack and pitch rate, constant speed, small angles) driven by the designer's
//! derivatives (`[pitch_control]`, contract 0.21). The result is only as good as those derivatives and the linear model
//! (no thrust, nonlinear lift or flexibility effects; Mach only through `[compressibility]`).
//!
//! ```text
//! alpha' = q - (qbar S / (m V)) (CLa alpha + CLd d)
//! q'     = (qbar S c / Iyy) (Cma alpha + (c / 2V) (Cmq q + Cmad alpha') + Cmd d)
//! dn     = (qbar S / (m g)) (CLa alpha + CLd d)         n = 1 + dn
//! ```
//!
//! `Cmad` is `Cm_alphadot`, the pitching moment from the rate of change of angle of attack (downwash lag at the
//! tail). It is not in `[pitch_control]`; give it to [`compute_with`] (`alder pitch --cm-alpha-dot`), zero if absent.
//!
//! Horizontal tail load (when the wing and horizontal tail are in `[[surfaces]]`): moment equilibrium about the CG with
//! the wing-body lift at the wing aerodynamic centre gives the balancing load at the instantaneous `n` less
//! `Iyy q' / (x_tail - x_ac_wing)`. The fuselage moment and the elevator's own section moment are not included.
//!
//! Checked against NASA CR-2144 (Boeing 747) and NACA Report 759; see `docs/src/validation/pitch.md`.
//!
//! Start: steady flight, trimmed (all deviations zero). `qbar` is from the equivalent airspeed at sea-level density;
//! `c` is the wing area over span (a mean-chord estimate); `Iyy` from `[longitudinal]` or summed from the mass items.
//!
//! Control shapes (Figure 3, `t1` from Table I column 8). In every shape the load factor is reached and not passed:
//! the clause asks for a deflection and a hold time "just sufficient" (3.2.2b and c).
//! * (a) triangle, up over `t1`, down over `t1`, with the deflection that just reaches the load factor; when that exceeds the
//!   stops, the ramp style of the dashed line: stop deflection, held for the least time `t2` that reaches it.
//! * (b) up over `t1`, held `t3`, down over `t1`; the least `t3` for which a deflection within the stops reaches the
//!   load factor within `2 t1 + t3` (the least `t3` is the largest deflection, the fastest movement).
//! * (c) up over `t1`, held `t4`, down at the same rate through zero to minus half the peak, reaching the load
//!   factor at that moment (maximum-aft CG only in the clause; ALDER runs every loading condition and says so). When
//!   the airplane follows the control so fast that the load factor has fallen again by then, no `t4` and deflection
//!   do that without passing the load factor first: the case is then run with the deflection that reaches the load
//!   factor, the least `t4`, and marked [`Reached::PeakBeforeEnd`].
//!
//! Pilot force limits and the control system are not modelled: the deflection is the surface deflection.
//! 3.2.2.2 vertical translation is in `milspec_translate`. Not modelled: 3.2.2e augmented systems.

use crate::contract::{Contract, Issue, PitchControl, Severity, SurfaceKind};
use crate::flight_effects::{section_at, tail_ratio_at, wing_slope_ratio};

const G: f64 = 9.80665;
/// Time to apply the opposite control in 3.2.2d ("abrupt"; the clause gives no time, ALDER uses 0.2 s as 3.3.3).
const T_ABRUPT: f64 = 0.2;
/// Longest hold searched in shapes (a) to (c), s.
const HOLD_MAX: f64 = 20.0;
/// Fraction by which a load-factor increment may differ and still count as the same.
const SAME: f64 = 1e-3;

#[derive(Clone, Debug, PartialEq)]
pub struct PitchCase {
    pub condition: String,
    pub clause: String,
    pub shape: String,
    pub v_eas_ms: f64,
    pub n_target: f64,
    /// Peak surface deflection of the case, degrees (signed: negative = nose-down command).
    pub delta_deg: f64,
    /// Hold time (`t2`, `t3` or `t4`), s; zero for the triangle.
    pub hold_s: f64,
    pub reached: Reached,
    /// Largest load factor reached (n) and largest pitch acceleration magnitude (rad/s2), pitch rate (rad/s).
    pub n_peak: f64,
    pub pitch_accel_rad_s2: f64,
    pub pitch_rate_rad_s: f64,
    /// Pitch inertia moment `Iyy q'` as a tail-arm force (N), when the horizontal tail position gives an arm.
    pub tail_inertia_n: Option<f64>,
    /// Largest and smallest total horizontal tail load over the manoeuvre (N, positive up): balancing plus inertia.
    pub tail_total_n: Option<(f64, f64)>,
}

/// Whether the airplane flies a control movement as the clause describes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reached {
    /// The load factor is reached, as the clause asks.
    Yes,
    /// Shape (c): the load factor is reached and not passed, but before the control gets to minus half the peak.
    PeakBeforeEnd,
    /// Not reached with the control at the stops; the largest load factor is shown.
    Stops,
}

impl Reached {
    pub fn label(self) -> &'static str {
        match self {
            Reached::Yes => "yes",
            Reached::PeakBeforeEnd => "yes, before -d/2",
            Reached::Stops => "NO (stops)",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PitchResult {
    pub cases: Vec<PitchCase>,
    /// 3.2.2d recovery after each 3.2.2a case.
    pub recoveries: Vec<RecoveryCase>,
    /// 3.2.2.1 speed of point A per loading condition (needs `[aero]`).
    pub entry_speeds: Vec<EntrySpeed>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

/// 3.2.2d: abrupt opposite control from the moment of the largest load factor of the 3.2.2a case.
#[derive(Clone, Debug, PartialEq)]
pub struct RecoveryCase {
    pub condition: String,
    pub clause: String,
    pub v_eas_ms: f64,
    pub n_target: f64,
    /// Opposite stop deflection applied (degrees, signed as the command).
    pub recovery_delta_deg: f64,
    /// Time of the reversal after the start of the manoeuvre (s).
    pub reversal_s: f64,
    /// Load factor at the far end of the recovery (the opposite extreme) and peak pitch acceleration after the reversal.
    pub n_recovery: f64,
    pub pitch_accel_rad_s2: f64,
    pub tail_inertia_n: Option<f64>,
    /// As [`PitchCase::tail_total_n`], after the reversal (no stall cap on the load factor).
    pub tail_total_n: Option<(f64, f64)>,
}

/// 3.2.2.1 speed `V_e` at which point A (the design limit load factor) is attained, by the two clause options.
#[derive(Clone, Debug, PartialEq)]
pub struct EntrySpeed {
    pub condition: String,
    pub n_limit: f64,
    /// (a) `sqrt(2 n W / (rho0 S K CN_max))`, K of Figure 2, CN_max taken as `aero.cl_max_clean` (m/s EAS).
    pub v_a_ms: f64,
    /// (b) least speed at which the stop deflection applied in 0.5 s reaches `n` in the model, within the same stall cap.
    pub v_b_ms: f64,
    /// The contract's VA, for comparison.
    pub contract_va_ms: f64,
}

/// Airplane data of the short-period model (SI, per radian; derivative signs as in `[pitch_control]`).
#[derive(Clone, Copy, Debug)]
pub struct Airframe {
    pub area_m2: f64,
    pub chord_m: f64,
    pub mass_kg: f64,
    pub iyy_kgm2: f64,
    pub cl_alpha: f64,
    /// Lift per radian of deflection; negative for an aft tail (positive deflection is nose up).
    pub cl_delta: f64,
    pub cm_alpha: f64,
    pub cm_q: f64,
    /// `Cm_alphadot` per radian of `alpha' c / (2 V)`; negative for an aft tail.
    pub cm_alpha_dot: f64,
    pub cm_delta: f64,
}

/// One instant of a short-period response: increments from the trimmed start.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub dn: f64,
    pub alpha_rad: f64,
    pub q_rad_s: f64,
    pub qdot_rad_s2: f64,
}

/// Time step of [`ShortPeriod::response`], s.
pub const STEP_S: f64 = 0.001;

/// The linear short-period model at one dynamic pressure and true airspeed.
#[derive(Clone, Copy, Debug)]
pub struct ShortPeriod {
    qs_mv: f64,
    qsc_i: f64,
    qs_mg: f64,
    cla: f64,
    cld: f64,
    cma: f64,
    cmq_c2v: f64,
    cmad_c2v: f64,
    cmd: f64,
}

impl ShortPeriod {
    pub fn new(a: &Airframe, qbar_pa: f64, v_true_ms: f64) -> Self {
        let c2v = a.chord_m / (2.0 * v_true_ms);
        ShortPeriod {
            qs_mv: qbar_pa * a.area_m2 / (a.mass_kg * v_true_ms),
            qsc_i: qbar_pa * a.area_m2 * a.chord_m / a.iyy_kgm2,
            qs_mg: qbar_pa * a.area_m2 / (a.mass_kg * G),
            cla: a.cl_alpha,
            cld: a.cl_delta,
            cma: a.cm_alpha,
            cmq_c2v: a.cm_q * c2v,
            cmad_c2v: a.cm_alpha_dot * c2v,
            cmd: a.cm_delta,
        }
    }

    /// Whether [`STEP_S`] resolves the response. Faster than this (no airplane is) the integration
    /// diverges into meaningless numbers: a mass, inertia or derivative is in the wrong unit.
    pub(crate) fn resolvable(&self) -> bool {
        let (a11, a21) = self.deriv(1.0, 0.0, 0.0);
        let (a12, a22) = self.deriv(0.0, 1.0, 0.0);
        let det = a11 * a22 - a12 * a21;
        (a11 + a22).abs() + det.abs().sqrt() <= 0.5 / STEP_S
    }

    fn deriv(&self, a: f64, q: f64, d: f64) -> (f64, f64) {
        let l = self.cla * a + self.cld * d;
        let adot = q - self.qs_mv * l;
        (
            adot,
            self.qsc_i * (self.cma * a + self.cmq_c2v * q + self.cmad_c2v * adot + self.cmd * d),
        )
    }

    /// Undamped natural frequency (rad/s) and damping ratio of the controls-fixed short period. The ratio is
    /// above 1 when the mode has split into two real roots; both are NaN for a statically unstable airplane.
    pub fn frequency_damping(&self) -> (f64, f64) {
        let (a11, a21) = self.deriv(1.0, 0.0, 0.0);
        let (a12, a22) = self.deriv(0.0, 1.0, 0.0);
        let det = a11 * a22 - a12 * a21;
        let wn = det.sqrt();
        (wn, -(a11 + a22) / (2.0 * wn))
    }

    /// Steady load-factor increment and angle of attack (rad) per radian of held deflection.
    pub fn steady_per_delta(&self) -> (f64, f64) {
        let (a11, a21) = self.deriv(1.0, 0.0, 0.0);
        let (a12, a22) = self.deriv(0.0, 1.0, 0.0);
        let (b1, b2) = self.deriv(0.0, 0.0, 1.0);
        let alpha = (-b1 * a22 + b2 * a12) / (a11 * a22 - a12 * a21);
        (self.qs_mg * (self.cla * alpha + self.cld), alpha)
    }

    /// Response from trim to a deflection history `d(t)` (rad), sampled every [`STEP_S`] up to `t_end`.
    pub fn response(&self, d: &dyn Fn(f64) -> f64, t_end: f64) -> Vec<Sample> {
        let h = STEP_S;
        let steps = (t_end / h).ceil() as usize;
        let (mut a, mut q) = (0.0, 0.0);
        let mut out = Vec::with_capacity(steps + 1);
        for k in 0..=steps {
            let t = k as f64 * h;
            let (da, dq) = self.deriv(a, q, d(t));
            out.push(Sample {
                dn: self.qs_mg * (self.cla * a + self.cld * d(t)),
                alpha_rad: a,
                q_rad_s: q,
                qdot_rad_s2: dq,
            });
            let (a1, q1) = (a, q);
            let (k1a, k1q) = (da, dq);
            let (k2a, k2q) = self.deriv(a1 + 0.5 * h * k1a, q1 + 0.5 * h * k1q, d(t + 0.5 * h));
            let (k3a, k3q) = self.deriv(a1 + 0.5 * h * k2a, q1 + 0.5 * h * k2q, d(t + 0.5 * h));
            let (k4a, k4q) = self.deriv(a1 + h * k3a, q1 + h * k3q, d(t + h));
            a += h / 6.0 * (k1a + 2.0 * k2a + 2.0 * k3a + k4a);
            q += h / 6.0 * (k1q + 2.0 * k2q + 2.0 * k3q + k4q);
        }
        out
    }
}

pub(crate) const TOO_FAST: &str =
    "the short-period response is too fast to integrate, so no pitch manoeuvre is computed";
pub(crate) const TOO_FAST_ACTION: &str =
    "Check iyy_kgm2 (kg m2), the mass item positions and the pitch derivatives (per radian).";

/// Horizontal tail load increment (N, up) of a manoeuvre: moment equilibrium about the CG with the wing-body lift
/// increment at its aerodynamic centre. `cg_aft_ac_m` is the CG behind that centre, `tail_arm_ac_m` the tail
/// behind it, `dn` the load-factor increment including the tail's own lift.
pub fn tail_load_increment_n(
    dn: f64,
    qdot_rad_s2: f64,
    weight_n: f64,
    iyy_kgm2: f64,
    cg_aft_ac_m: f64,
    tail_arm_ac_m: f64,
) -> f64 {
    (dn * weight_n * cg_aft_ac_m - iyy_kgm2 * qdot_rad_s2) / tail_arm_ac_m
}

fn trapezoid(t: f64, t1: f64, hold: f64, peak: f64, tail_to: f64) -> f64 {
    // up over t1 to `peak`, hold, then down over t1 (to 0) and on at the same rate to `tail_to * peak` (<= 0).
    if t < t1 {
        peak * t / t1
    } else if t < t1 + hold {
        peak
    } else {
        let v = peak * (1.0 - (t - t1 - hold) / t1);
        v.max(tail_to * peak)
    }
}

/// Peak of the dn history (signed by `sign`) and the other peaks over the samples up to `upto` seconds.
fn peaks(r: &[Sample], upto: f64, sign: f64) -> (f64, f64, f64) {
    let m = (((upto / 0.001) as usize).min(r.len())).min(r.len());
    let m = m.max(1).min(r.len());
    let (mut n, mut q, mut qd) = (0.0_f64, 0.0_f64, 0.0_f64);
    for s in &r[..m] {
        n = n.max(sign * s.dn);
        q = q.max(s.q_rad_s.abs());
        qd = qd.max(s.qdot_rad_s2.abs());
    }
    (n, q, qd)
}

fn issue(path: &str, message: String, action: &str, sev: Severity) -> Issue {
    Issue {
        severity: sev,
        path: path.into(),
        message,
        action: action.into(),
    }
}

/// Least hold in `0..=HOLD_MAX` for which `ok` holds; `ok` goes from false to true once.
fn least_hold(ok: impl Fn(f64) -> bool) -> Option<f64> {
    if ok(0.0) {
        return Some(0.0);
    }
    if !ok(HOLD_MAX) {
        return None;
    }
    let (mut lo, mut hi) = (0.0, HOLD_MAX);
    for _ in 0..30 {
        let mid = 0.5 * (lo + hi);
        if ok(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some(hi)
}

/// Hold (s), deflection (rad) and outcome of one control movement.
#[derive(Clone, Copy, Debug)]
struct Movement {
    hold_s: f64,
    delta_rad: f64,
    reached: Reached,
}

/// 3.2.2b: up over `t1`, held `t3`, down over `t1`. The least `t3` for which a deflection within the stop gives the
/// load-factor increment `target` by the end of the movement and never more.
fn shape_b(m: &ShortPeriod, t1: f64, target: f64, stop: f64) -> Movement {
    // largest dn per radian: at any time, and by the end of the movement
    let unit = |t3: f64| {
        let te = 2.0 * t1 + t3;
        let r = m.response(&|t| trapezoid(t, t1, t3, 1.0, 0.0), te + 8.0);
        (peaks(&r, f64::MAX, 1.0).0, peaks(&r, te, 1.0).0)
    };
    let fits = |t3: f64| {
        let (all, in_time) = unit(t3);
        all * stop >= target && in_time >= all * (1.0 - SAME)
    };
    match least_hold(fits) {
        Some(t3) => Movement {
            hold_s: t3,
            delta_rad: (target / unit(t3).0).min(stop),
            reached: Reached::Yes,
        },
        None => Movement {
            hold_s: HOLD_MAX,
            delta_rad: stop,
            reached: Reached::Stops,
        },
    }
}

/// 3.2.2c: up over `t1`, held `t4`, down at the same rate to minus half the peak, the increment `target` reached at
/// that last moment. See the module documentation for the airplane that cannot do this.
fn shape_c(m: &ShortPeriod, t1: f64, target: f64, stop: f64) -> Movement {
    // largest dn per radian during the movement, and dn at its end
    let unit = |t4: f64| {
        let te = 2.5 * t1 + t4;
        let r = m.response(&|t| trapezoid(t, t1, t4, 1.0, -0.5), te + 0.01);
        (peaks(&r, te, 1.0).0, r[(te / STEP_S).round() as usize].dn)
    };
    let Some(first) = least_hold(|t4| unit(t4).0 * stop >= target) else {
        return Movement {
            hold_s: HOLD_MAX,
            delta_rad: stop,
            reached: Reached::Stops,
        };
    };
    let mut t4 = first;
    while t4 <= (first + 8.0).min(HOLD_MAX) {
        let (peak, end) = unit(t4);
        if end >= peak * (1.0 - SAME) && end * stop >= target * (1.0 - SAME) {
            return Movement {
                hold_s: t4,
                delta_rad: (target / end).min(stop),
                reached: Reached::Yes,
            };
        }
        t4 += 0.05;
    }
    Movement {
        hold_s: first,
        delta_rad: (target / unit(first).0).min(stop),
        reached: Reached::PeakBeforeEnd,
    }
}

/// [`compute_with`] without `Cm_alphadot`.
pub fn compute(
    c: &Contract,
    t1_s: f64,
    limits: &dyn Fn(f64) -> (f64, f64),
    n_vl_neg: f64,
    include_c: bool,
) -> Result<PitchResult, Vec<Issue>> {
    compute_with(c, t1_s, limits, n_vl_neg, include_c, None)
}

/// Accelerated pitch cases on the Figure 2 envelope, for every loading condition: at VA with `n_pos` (point A), at
/// VD (the limit speed VL) with `n_pos` (B) and `n_vl_neg` (C, Table I column 4), and at VC (VH) with `n_pos`
/// (on line AB) and `n_neg` (D). `limits(mass)` gives `(n_pos, n_neg)` per condition.
pub fn compute_with(
    c: &Contract,
    t1_s: f64,
    limits: &dyn Fn(f64) -> (f64, f64),
    n_vl_neg: f64,
    include_c: bool,
    cm_alpha_dot: Option<f64>,
) -> Result<PitchResult, Vec<Issue>> {
    let err = |p: &str, m: &str, a: &str| vec![issue(p, m.into(), a, Severity::Error)];
    let Some(pc): Option<&PitchControl> = c.pitch_control.as_ref() else {
        return Err(err(
            "pitch_control",
            "MIL-A-8861B 3.2.2 needs [pitch_control] data",
            "Add [pitch_control] (stop deflection, Cm_delta, Cm_alpha, Cm_q) from your stability and control data.",
        ));
    };
    let Some(wing) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing) else {
        return Err(err("surfaces", "no wing", "Add the wing to [[surfaces]]."));
    };
    let Some(va) = c.speeds.va_eas_ms else {
        return Err(err(
            "speeds.va_eas_ms",
            "MIL-A-8861B 3.2.2 needs va_eas_ms",
            "Give VA in [speeds].",
        ));
    };
    let mut issues = Vec::new();
    let cla = pc.cl_alpha_per_rad.unwrap_or_else(|| {
        issues.push(issue(
            "pitch_control.cl_alpha_per_rad",
            "not given: the Helmbold estimate of the wing is used".into(),
            "Give the airplane lift-curve slope.",
            Severity::Warning,
        ));
        crate::tail::helmbold_slope(wing.span_m * wing.span_m / wing.area_m2)
    });
    let cld = pc.cl_delta_per_rad.unwrap_or(0.0);
    let cmad = cm_alpha_dot.unwrap_or_else(|| {
        issues.push(issue(
            "pitch_control.cm_q_per_rad",
            "Cm_alphadot not given: taken as zero, so the pitch damping is too low".into(),
            "Give --cm-alpha-dot (per radian of alpha' c/2V, negative for an aft tail).",
            Severity::Warning,
        ));
        0.0
    });
    let cbar = wing.area_m2 / wing.span_m;
    let stop = pc.max_deflection_deg.to_radians();
    let ht = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail);
    // Aerodynamic centres of wing and horizontal tail, for the tail load.
    let x_ac = ht.and_then(|_| crate::wing::wing_tail_ac_x(c));
    if cld > 0.0 && pc.cm_delta_per_rad > 0.0 && x_ac.is_some_and(|(w, t)| t > w) {
        issues.push(issue(
            "pitch_control.cl_delta_per_rad",
            "positive with an aft tail: a nose-up deflection moves the tail trailing edge up and loses lift".into(),
            "Give it with the sign of the nose-up deflection (negative for an elevator or stabilator).",
            Severity::Warning,
        ));
    }
    let cm_ac = wing
        .cm_ac
        .or_else(|| wing.airfoil.as_deref().and_then(crate::wing::naca4_cm_ac))
        .unwrap_or(0.0);
    if x_ac.is_some() && wing.cm_ac.is_none() {
        issues.push(issue(
            "surfaces.wing.cm_ac",
            format!("not given: {cm_ac:.3} is used in the balancing tail load"),
            "Give cm_ac from wind-tunnel or section data.",
            Severity::Warning,
        ));
    }
    let mac = crate::tail::x_ac_horizontal(wing).1;
    // [pitch_control] holds low-speed derivatives: the wing-borne ones follow the whole-airplane slope with
    // Mach number, the tail and elevator ones the tail slope. Sea level, as every case here.
    let frame = |v: f64, mass_kg: f64, iyy: f64| {
        let (rw, rt) = (wing_slope_ratio(c, v, 0.0), tail_ratio_at(c, v, 0.0));
        let shift_m = section_at(c, v, 0.0, cm_ac).ac_shift * mac;
        Airframe {
            area_m2: wing.area_m2,
            chord_m: cbar,
            mass_kg,
            iyy_kgm2: iyy,
            cl_alpha: rw * cla,
            cl_delta: rt * cld,
            cm_alpha: rw * (pc.cm_alpha_per_rad - cla * shift_m / cbar),
            cm_q: rt * pc.cm_q_per_rad,
            cm_alpha_dot: rt * cmad,
            cm_delta: rt * pc.cm_delta_per_rad,
        }
    };
    let mut cases = Vec::new();
    let mut recoveries = Vec::new();
    let mut entry_speeds = Vec::new();
    let mut warned_iyy = false;
    for cond in crate::loading::conditions(c) {
        let iyy = match c.longitudinal.as_ref().and_then(|l| l.iyy_kgm2) {
            Some(x) => x,
            None => {
                if !warned_iyy {
                    warned_iyy = true;
                    issues.push(issue(
                        "longitudinal.iyy_kgm2",
                        "not given: the pitch inertia is summed from the mass items, which under-estimates it unless the items carry their own inertia".into(),
                        "Give longitudinal.iyy_kgm2 from the mass properties model.",
                        Severity::Warning,
                    ));
                }
                crate::tail::inertias(c, &cond).0
            }
        };
        let (n_pos, n_neg) = limits(cond.mass_kg);
        if let Some(aero) = c.aero.as_ref() {
            let s = wing.area_m2;
            let w = cond.mass_kg * G;
            let cn = aero.cl_max_clean;
            // CL max falls with Mach number when [compressibility] gives it.
            let cn_at = |v: f64| section_at(c, v, 0.0, cm_ac).cl_max.unwrap_or(cn);
            let rho = crate::atmosphere::RHO0;
            let vs1 = (2.0 * w / (rho * s * cn)).sqrt();
            let v_a = crate::milspec::corner_speed(vs1, n_pos, &crate::milspec::figure2_k);
            // (b): least speed at which the stop deflection, applied in 0.5 s and held, reaches n_pos (capped by CN_max).
            let reach = |v: f64| {
                let qbar = 0.5 * rho * v * v;
                let mdl = ShortPeriod::new(&frame(v, cond.mass_kg, iyy), qbar, v);
                let r = mdl.response(&|t| (t / 0.5).min(1.0) * stop, 8.0);
                let lin = 1.0 + peaks(&r, f64::MAX, 1.0).0;
                lin.min(qbar * s * crate::milspec::figure2_k(v) * cn_at(v) / w)
            };
            let (mut lo, mut hi) = (10.0, 2.0 * v_a.max(va));
            let v_b = if reach(hi) < n_pos {
                f64::NAN
            } else {
                for _ in 0..30 {
                    let mid = 0.5 * (lo + hi);
                    if reach(mid) >= n_pos {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                hi
            };
            entry_speeds.push(EntrySpeed {
                condition: cond.name.clone(),
                n_limit: n_pos,
                v_a_ms: v_a,
                v_b_ms: v_b,
                contract_va_ms: va,
            });
        }
        let tail_arm = ht.map(|h| h.root_le_m[0] + 0.25 * (h.area_m2 / h.span_m) - cond.cg_m[0]);
        // Figure 2: A, B and C at VL (VD), D at VH (VC); VC with n_pos lies on the line A to B.
        let list = [
            (va, n_pos),
            (c.speeds.vc_eas_ms, n_pos),
            (c.speeds.vd_eas_ms, n_pos),
            (c.speeds.vc_eas_ms, n_neg),
            (c.speeds.vd_eas_ms, n_vl_neg),
        ];
        for (v, n_t) in list {
            let qbar = 0.5 * crate::atmosphere::RHO0 * v * v;
            let m = ShortPeriod::new(&frame(v, cond.mass_kg, iyy), qbar, v);
            if !m.resolvable() {
                return Err(err("longitudinal.iyy_kgm2", TOO_FAST, TOO_FAST_ACTION));
            }
            let sign = (n_t - 1.0).signum();
            // Total tail load over the samples: the histories are computed for a nose-up command and mirrored by `sign`.
            let tail_total = |r: &[Sample]| -> Option<(f64, f64)> {
                let (x_w, x_t) = x_ac?;
                let sec = section_at(c, v, 0.0, cm_ac);
                let shift = sec.ac_shift * mac;
                let (arm0, x_w) = (x_t - x_w, x_w + shift);
                let arm = x_t - x_w;
                if arm <= 0.1 {
                    return None;
                }
                let trim = crate::wing::balancing_tail_load(
                    c,
                    sec.cm_ac,
                    cond.cg_m[0] - shift,
                    cond.mass_kg,
                    1.0,
                    v,
                )? * arm0
                    / arm;
                let (mut up, mut down) = (f64::MIN, f64::MAX);
                for s in r {
                    let l = trim
                        + tail_load_increment_n(
                            sign * s.dn,
                            sign * s.qdot_rad_s2,
                            cond.mass_kg * G,
                            iyy,
                            cond.cg_m[0] - x_w,
                            arm,
                        );
                    up = up.max(l);
                    down = down.min(l);
                }
                Some((up, down))
            };
            let target = (n_t - 1.0).abs();
            let t_tail = 8.0;
            let mut push =
                |shape: &str, cl: &str, delta: f64, hold: f64, reached: Reached, r: &[Sample]| {
                    let (n, q, qd) = peaks(r, f64::MAX, 1.0);
                    cases.push(PitchCase {
                        condition: cond.name.clone(),
                        clause: format!("MIL-A-8861B(AS) {cl}"),
                        shape: shape.into(),
                        v_eas_ms: v,
                        n_target: n_t,
                        delta_deg: (sign * delta).to_degrees(),
                        hold_s: hold,
                        reached,
                        n_peak: 1.0 + sign * n,
                        pitch_accel_rad_s2: qd,
                        pitch_rate_rad_s: q,
                        tail_inertia_n: tail_arm.filter(|a| *a > 0.1).map(|a| iyy * qd / a),
                        tail_total_n: tail_total(r),
                    });
                };
            // (a) triangle with the deflection that just reaches the load factor.
            let unit = m.response(&|t| trapezoid(t, t1_s, 0.0, 1.0, 0.0), 2.0 * t1_s + t_tail);
            let (n_unit, _, _) = peaks(&unit, f64::MAX, 1.0);
            let d_tri = target / n_unit.max(1e-12);
            let a_shape = if d_tri <= stop {
                let r = m.response(
                    &|t| trapezoid(t, t1_s, 0.0, d_tri, 0.0),
                    2.0 * t1_s + t_tail,
                );
                push("(a) triangle", "3.2.2a", d_tri, 0.0, Reached::Yes, &r);
                (d_tri, 0.0)
            } else {
                // Ramp style: stop deflection held for the least time that reaches the load factor.
                let run_hold = |t2: f64| {
                    m.response(
                        &|t| trapezoid(t, t1_s, t2, stop, 0.0),
                        2.0 * t1_s + t2 + t_tail,
                    )
                };
                let found = least_hold(|t2| peaks(&run_hold(t2), f64::MAX, 1.0).0 >= target);
                let t2 = found.unwrap_or(HOLD_MAX);
                let reached = if found.is_some() {
                    Reached::Yes
                } else {
                    Reached::Stops
                };
                push(
                    "(a) ramp, stops",
                    "3.2.2a",
                    stop,
                    t2,
                    reached,
                    &run_hold(t2),
                );
                (stop, t2)
            };
            // 3.2.2d: from the largest load factor of the 3.2.2a case, abrupt full opposite deflection.
            {
                let (pk, hold) = a_shape;
                let t_end = 2.0 * t1_s + hold + t_tail;
                let base = m.response(&|t| trapezoid(t, t1_s, hold, pk, 0.0), t_end);
                let k_pk = base
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.dn.partial_cmp(&b.1.dn).unwrap())
                    .map(|x| x.0)
                    .unwrap_or(0);
                let t_pk = k_pk as f64 * 0.001;
                let d_pk = trapezoid(t_pk, t1_s, hold, pk, 0.0);
                let rec = |t: f64| {
                    if t <= t_pk {
                        trapezoid(t, t1_s, hold, pk, 0.0)
                    } else {
                        let f = ((t - t_pk) / T_ABRUPT).min(1.0);
                        d_pk + f * (-stop - d_pk)
                    }
                };
                let r = m.response(&rec, t_pk + 6.0);
                let after = &r[k_pk..];
                let dn_min = after.iter().map(|x| x.dn).fold(f64::MAX, f64::min);
                let qd = after
                    .iter()
                    .map(|x| x.qdot_rad_s2.abs())
                    .fold(0.0, f64::max);
                recoveries.push(RecoveryCase {
                    condition: cond.name.clone(),
                    clause: "MIL-A-8861B(AS) 3.2.2d".into(),
                    v_eas_ms: v,
                    n_target: n_t,
                    recovery_delta_deg: (-sign * stop).to_degrees(),
                    reversal_s: t_pk,
                    n_recovery: {
                        let n_lin = 1.0 + sign * dn_min;
                        match c.aero.as_ref() {
                            // The linear model has no stall: cap at the normal-force limit (3.2.2.1 K and CN_max).
                            Some(a) => {
                                let cap = |cn: f64| {
                                    0.5 * crate::atmosphere::RHO0
                                        * v
                                        * v
                                        * wing.area_m2
                                        * crate::milspec::figure2_k(v)
                                        * cn
                                        / (cond.mass_kg * G)
                                };
                                let sec = section_at(c, v, 0.0, cm_ac);
                                let max = sec.cl_max.unwrap_or(a.cl_max_clean);
                                n_lin.clamp(
                                    -cap(sec.cl_max_neg.map(f64::abs).unwrap_or(max)),
                                    cap(max),
                                )
                            }
                            None => n_lin,
                        }
                    },
                    pitch_accel_rad_s2: qd,
                    tail_inertia_n: tail_arm.filter(|a| *a > 0.1).map(|a| iyy * qd / a),
                    tail_total_n: tail_total(after),
                });
            }
            let b = shape_b(&m, t1_s, target, stop);
            let r = m.response(
                &|t| trapezoid(t, t1_s, b.hold_s, b.delta_rad, 0.0),
                2.0 * t1_s + b.hold_s + t_tail,
            );
            push(
                "(b) ramp, hold t3",
                "3.2.2b",
                b.delta_rad,
                b.hold_s,
                b.reached,
                &r,
            );
            if include_c {
                let c = shape_c(&m, t1_s, target, stop);
                // the movement ends at minus half the peak
                let r = m.response(
                    &|t| trapezoid(t, t1_s, c.hold_s, c.delta_rad, -0.5),
                    2.5 * t1_s + c.hold_s,
                );
                push(
                    "(c) ramp through -d/2",
                    "3.2.2c",
                    c.delta_rad,
                    c.hold_s,
                    c.reached,
                    &r,
                );
            }
        }
    }
    let mut assumptions = vec![format!(
        "MIL-A-8861B(AS) 3.2.2 (ESTIMATE): linear two-degree-of-freedom short-period model at constant speed, started from trim, driven by your [pitch_control] derivatives (Cm_alpha {:.3}, Cm_q {:.3}, Cm_alphadot {cmad:.3}, Cm_delta {:.3} per rad; CL_alpha {cla:.2} per rad, CL_delta {cld:.2}); sea-level density with the equivalent speed; mean chord {cbar:.2} m (area over span); control shapes of Figure 3 with t1 = {t1_s} s (Table I), each with no more deflection than reaches the load factor (the least hold t2, t3 or t4); 'yes, before -d/2' marks a shape (c) whose load factor peaks before the control reaches -d/2, so the clause's coincidence cannot be met without passing the load factor: it is run with the deflection that reaches it; the deflection is the surface deflection (no pilot force or control system); the clause's maximum-aft-CG limit for shape (c) is not applied (every condition is run); positive and negative stops are equal; the limit pull-up and push-over corners are those the preset draws (VA and VC at n+, VC at n-). 'Tail inertia' is Iyy q' over the tail arm from the CG, the inertia part only. 'Tail up/down' are the largest and smallest total horizontal tail load in the manoeuvre (positive up): moment equilibrium about the CG with the wing-body lift at the wing aerodynamic centre and the wing cm_ac {cm_ac:.3} (fuselage: see the next assumption), no elevator section moment, no spanwise split. Sea level only: at altitude the same equivalent speed gives less aerodynamic pitch damping. 3.2.2d: the opposite stop is applied in 0.2 s (the clause says abrupt, no time) from the largest load factor of the 3.2.2a case; the far-end load factor (capped at K CN_max when `[aero]` is given, the linear model has no stall) and the peak pitch acceleration are shown. 3.2.2.1: V_e by (a) uses K(M) of Figure 2 (1.25 to M 0.6, sea level) and CN_max = aero.cl_max_clean; by (b) the stop applied in 0.5 s with the same stall cap. 3.2.2.2 (DLC or thrust vectoring) is in `alder mil-translate`, not here. Not modelled: 3.2.2e augmented systems.",
        pc.cm_alpha_per_rad, pc.cm_q_per_rad, pc.cm_delta_per_rad
    )];
    assumptions.push(crate::wing::body_moment_note(c));
    if crate::wing::body_moment(c).is_some() {
        assumptions.push("The fuselage moment enters the total tail load (and the tail arm is from the wing-body aerodynamic centre). The motion comes from your [pitch_control] derivatives, which must be for the whole airplane: aero.body_dcm_dcl is not added to Cm_alpha.".into());
    }
    assumptions.push(if c.compressibility.is_some() {
        "Mach correction (ALDER's, not in the specification): the derivatives above are taken as low-speed values; at the Mach number of each speed at sea level (no higher than MC, MD above VC) CL_alpha and Cm_alpha are multiplied by cl_alpha_per_rad(M) / aero.cl_alpha_per_rad, CL_delta, Cm_delta, Cm_q and Cm_alphadot by tail_cl_alpha_ratio (1 when not given), and compressibility.cm_ac, ac_frac and CL max are used in the tail load and stall caps.".to_string()
    } else {
        "No Mach correction: give [compressibility] if the airplane flies fast enough for it to matter.".to_string()
    });
    Ok(PitchResult {
        cases,
        recoveries,
        entry_speeds,
        assumptions,
        issues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> ShortPeriod {
        let a = Airframe {
            area_m2: 20.0,
            chord_m: 2.0,
            mass_kg: 8000.0,
            iyy_kgm2: 40000.0,
            cl_alpha: 5.0,
            cl_delta: 0.0,
            cm_alpha: -1.0,
            cm_q: -8.0,
            cm_alpha_dot: -3.0,
            cm_delta: 1.2,
        };
        ShortPeriod::new(&a, 0.5 * 1.225 * 100.0 * 100.0, 100.0)
    }

    #[test]
    fn long_hold_reaches_the_steady_state_load_factor() {
        // Constant deflection: dn = qS/(m g) CLa alpha_ss.
        let m = model();
        let d = 0.02;
        let r = m.response(&|_| d, 12.0);
        // Steady pull-up: q = qs_mv L, so the damping moment enters the balance.
        assert!((m.steady_per_delta().0 * d - r.last().unwrap().dn).abs() < 2e-4);
        let a_ss = -m.cmd * d / (m.cma + m.cmq_c2v * m.qs_mv * m.cla);
        let ss = m.qs_mg * m.cla * a_ss;
        let last = r.last().unwrap().dn;
        assert!((last - ss).abs() / ss < 2e-3, "{last} vs {ss}");
    }

    #[test]
    fn response_is_linear_in_the_deflection() {
        let m = model();
        let a = m.response(&|t| trapezoid(t, 0.4, 0.0, 0.01, 0.0), 4.0);
        let b = m.response(&|t| trapezoid(t, 0.4, 0.0, 0.03, 0.0), 4.0);
        let pa = peaks(&a, f64::MAX, 1.0).0;
        let pb = peaks(&b, f64::MAX, 1.0).0;
        assert!((pb / pa - 3.0).abs() < 1e-9);
    }

    /// Largest load-factor increment of a movement up to its own end (and after it for shape (b)), and at its end.
    fn flown(m: &ShortPeriod, t1: f64, mv: Movement, tail_to: f64) -> (f64, f64) {
        let te = 2.0 * t1 + mv.hold_s - tail_to * t1;
        let after = if tail_to < 0.0 { 0.0 } else { 8.0 };
        let r = m.response(
            &|t| trapezoid(t, t1, mv.hold_s, mv.delta_rad, tail_to),
            te + after,
        );
        (
            peaks(&r, f64::MAX, 1.0).0,
            r[(te / STEP_S).round() as usize].dn,
        )
    }

    #[test]
    fn shapes_b_and_c_reach_the_load_factor_and_do_not_pass_it() {
        // 3.2.2b and c: the deflection is "just sufficient", not the stop. With the stop (30 deg) and no
        // hold this airplane would reach several times the target.
        let (m, t1, stop) = (model(), 0.2, 30.0_f64.to_radians());
        for target in [0.5, 2.0, 4.0] {
            for (mv, tail_to) in [
                (shape_b(&m, t1, target, stop), 0.0),
                (shape_c(&m, t1, target, stop), -0.5),
            ] {
                let (peak, _) = flown(&m, t1, mv, tail_to);
                assert_ne!(mv.reached, Reached::Stops);
                assert!(mv.delta_rad < stop, "{}", mv.delta_rad);
                assert!((peak / target - 1.0).abs() < 2e-3, "{peak} vs {target}");
            }
        }
    }

    #[test]
    fn shape_c_reaches_the_load_factor_at_minus_half_only_on_a_slow_airplane() {
        let (t1, stop) = (0.2, 30.0_f64.to_radians());
        // with t1 = 1 s the test airplane has followed the control long before it gets to -d/2
        assert_eq!(
            shape_c(&model(), 1.0, 1.0, stop).reached,
            Reached::PeakBeforeEnd
        );
        // the same with 100 times the pitch inertia, slow and heavy: n is still rising at -d/2
        let a = Airframe {
            area_m2: 20.0,
            chord_m: 2.0,
            mass_kg: 80_000.0,
            iyy_kgm2: 4_000_000.0,
            cl_alpha: 5.0,
            cl_delta: 0.0,
            cm_alpha: -1.0,
            cm_q: -8.0,
            cm_alpha_dot: -3.0,
            cm_delta: 1.2,
        };
        let m = ShortPeriod::new(&a, 0.5 * 1.225 * 100.0 * 100.0, 100.0);
        let target = 0.02;
        let mv = shape_c(&m, t1, target, stop);
        assert_eq!(mv.reached, Reached::Yes);
        let (peak, end) = flown(&m, t1, mv, -0.5);
        assert!((end / target - 1.0).abs() < 2e-3, "{end}");
        assert!((peak / target - 1.0).abs() < 2e-3, "{peak}");
    }

    #[test]
    fn a_load_factor_beyond_the_stops_is_marked() {
        let (m, stop) = (model(), 1.0_f64.to_radians());
        for mv in [shape_b(&m, 0.2, 5.0, stop), shape_c(&m, 0.2, 5.0, stop)] {
            assert_eq!(mv.reached, Reached::Stops);
            assert_eq!((mv.hold_s, mv.delta_rad), (HOLD_MAX, stop));
        }
    }

    #[test]
    fn no_case_of_the_transport_example_passes_its_target() {
        let mut c = Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml"))
            .unwrap();
        c.pitch_control = Some(
            toml::from_str(
                "max_deflection_deg = 20.0\ncm_delta_per_rad = 1.3\ncm_alpha_per_rad = -1.2\n\
                 cm_q_per_rad = -15.0\ncl_alpha_per_rad = 5.2\ncl_delta_per_rad = -0.3\n",
            )
            .unwrap(),
        );
        let r = compute_with(&c, 0.4, &|_| (3.5, -1.0), 0.0, true, Some(-5.0)).unwrap();
        assert!(!r.cases.is_empty());
        for k in &r.cases {
            let over = (k.n_peak - 1.0).abs() / (k.n_target - 1.0).abs();
            assert!(over < 1.0 + 2e-3, "{k:?}");
            if k.reached != Reached::Stops {
                assert!(over > 1.0 - 2e-3, "{k:?}");
            }
        }
    }
}
