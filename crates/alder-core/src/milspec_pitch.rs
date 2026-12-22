//! MIL-A-8861B(AS) 3.2.2 accelerated pitch manoeuvre and recovery: a short-period estimate.
//!
//! **ESTIMATE.** The clause asks for the control movements of Figure 3 (read from the page image, printed p. 12) and the
//! load factor reached; ALDER has no flight-dynamics model of the airplane, so it uses the linear two-degree-of-freedom
//! short-period model (angle of attack and pitch rate, constant speed, small angles) driven by the designer's
//! derivatives (`[pitch_control]`, contract 0.21). The result is only as good as those derivatives and the linear model
//! (no Mach, thrust, nonlinear lift or flexibility effects).
//!
//! ```text
//! alpha' = q - (qbar S / (m V)) (CLa alpha + CLd d)
//! q'     = (qbar S c / Iyy) (Cma alpha + Cmq (c / 2V) q + Cmd d)
//! dn     = (qbar S / (m g)) (CLa alpha + CLd d)         n = 1 + dn
//! ```
//!
//! Start: steady flight, trimmed (all deviations zero). `qbar` is from the equivalent airspeed at sea-level density;
//! `c` is the wing area over span (a mean-chord estimate); `Iyy` from `[longitudinal]` or summed from the mass items.
//!
//! Control shapes (Figure 3, `t1` from Table I column 8):
//! * (a) triangle, up over `t1`, down over `t1`, with the deflection that just reaches the load factor; when that exceeds the
//!   stops, the ramp style of the dashed line: stop deflection, held for the least time `t2` that reaches it.
//! * (b) up over `t1`, held `t3`, down over `t1`; the stop deflection and the least `t3` that reaches the load factor
//!   within `2 t1 + t3` (3.2.2b leaves the deflection open; ALDER uses the stop).
//! * (c) up over `t1`, held `t4`, down at the same rate through zero to minus half the peak, reaching the load
//!   factor at that moment (maximum-aft CG only in the clause; ALDER runs every loading condition and says so).
//!
//! Pilot force limits and the control system are not modelled: the deflection is the surface deflection.
//! Not modelled: 3.2.2.1 low-speed pitch, 3.2.2.2 vertical translation, 3.2.2d abrupt recovery, 3.2.2e augmented
//! systems.

use crate::contract::{Contract, Issue, PitchControl, Severity, SurfaceKind};

const G: f64 = 9.80665;
/// 3.2.2.1 K for M < 0.6.
const K_BUFFET: f64 = 1.25;
/// Time to apply the opposite control in 3.2.2d ("abrupt"; the clause gives no time, ALDER uses 0.2 s as 3.3.3).
const T_ABRUPT: f64 = 0.2;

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
    pub attainable: bool,
    /// Largest load factor reached (n) and largest pitch acceleration magnitude (rad/s2), pitch rate (rad/s).
    pub n_peak: f64,
    pub pitch_accel_rad_s2: f64,
    pub pitch_rate_rad_s: f64,
    /// Pitch inertia moment `Iyy q'` as a tail-arm force (N), when the horizontal tail position gives an arm.
    pub tail_inertia_n: Option<f64>,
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
}

/// 3.2.2.1 speed `V_e` at which point A (the design limit load factor) is attained, by the two clause options.
#[derive(Clone, Debug, PartialEq)]
pub struct EntrySpeed {
    pub condition: String,
    pub n_limit: f64,
    /// (a) `sqrt(2 n W / (rho0 S K CN_max))`, K = 1.25, CN_max taken as `aero.cl_max_clean` (m/s EAS).
    pub v_a_ms: f64,
    /// (b) least speed at which the stop deflection applied in 0.5 s reaches `n` in the model, within the same stall cap.
    pub v_b_ms: f64,
    /// The contract's VA, for comparison.
    pub contract_va_ms: f64,
}

/// The short-period model (shared with the civil manoeuvres of `pitch`).
pub(crate) struct Model {
    pub(crate) qs_mv: f64,
    pub(crate) qsc_i: f64,
    pub(crate) qs_mg: f64,
    pub(crate) cla: f64,
    pub(crate) cld: f64,
    pub(crate) cma: f64,
    pub(crate) cmq_c2v: f64,
    pub(crate) cmd: f64,
}

/// One 1 ms sample: load factor increment, pitch rate (rad/s) and pitch acceleration (rad/s2).
#[derive(Clone, Copy)]
pub(crate) struct Resp {
    pub(crate) n: f64,
    pub(crate) q: f64,
    pub(crate) qdot: f64,
}

impl Model {
    fn deriv(&self, a: f64, q: f64, d: f64) -> (f64, f64) {
        let l = self.cla * a + self.cld * d;
        (
            q - self.qs_mv * l,
            self.qsc_i * (self.cma * a + self.cmq_c2v * q + self.cmd * d),
        )
    }
    /// Response to a deflection history `d(t)`; returns the samples (dn, q, q') every step up to `t_end`.
    pub(crate) fn run(&self, d: &dyn Fn(f64) -> f64, t_end: f64) -> Vec<Resp> {
        let h = 0.001;
        let steps = (t_end / h).ceil() as usize;
        let (mut a, mut q) = (0.0, 0.0);
        let mut out = Vec::with_capacity(steps + 1);
        for k in 0..=steps {
            let t = k as f64 * h;
            let (da, dq) = self.deriv(a, q, d(t));
            out.push(Resp {
                n: self.qs_mg * (self.cla * a + self.cld * d(t)),
                q,
                qdot: dq,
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
fn peaks(r: &[Resp], upto: f64, sign: f64) -> (f64, f64, f64) {
    let m = (((upto / 0.001) as usize).min(r.len())).min(r.len());
    let m = m.max(1).min(r.len());
    let (mut n, mut q, mut qd) = (0.0_f64, 0.0_f64, 0.0_f64);
    for s in &r[..m] {
        n = n.max(sign * s.n);
        q = q.max(s.q.abs());
        qd = qd.max(s.qdot.abs());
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

/// Accelerated pitch cases at VA with `n_pos`, at VC with `n_pos` and with `n_neg` (the corners of the Figure 2
/// envelope that the preset draws), for every loading condition. `limits(mass)` gives `(n_pos, n_neg)` per condition.
pub fn compute(
    c: &Contract,
    t1_s: f64,
    limits: &dyn Fn(f64) -> (f64, f64),
    include_c: bool,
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
    let cbar = wing.area_m2 / wing.span_m;
    let stop = pc.max_deflection_deg.to_radians();
    let ht = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail);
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
            let rho = crate::atmosphere::RHO0;
            let v_a = (2.0 * n_pos * w / (rho * s * K_BUFFET * cn)).sqrt();
            // (b): least speed at which the stop deflection, applied in 0.5 s and held, reaches n_pos (capped by CN_max).
            let reach = |v: f64| {
                let qbar = 0.5 * rho * v * v;
                let mdl = Model {
                    qs_mv: qbar * s / (cond.mass_kg * v),
                    qsc_i: qbar * s * cbar / iyy,
                    qs_mg: qbar * s / (cond.mass_kg * G),
                    cla,
                    cld,
                    cma: pc.cm_alpha_per_rad,
                    cmq_c2v: pc.cm_q_per_rad * cbar / (2.0 * v),
                    cmd: pc.cm_delta_per_rad,
                };
                let r = mdl.run(&|t| (t / 0.5).min(1.0) * stop, 8.0);
                let lin = 1.0 + peaks(&r, f64::MAX, 1.0).0;
                lin.min(qbar * s * K_BUFFET * cn / w)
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
        let list = [
            ("VA", va, n_pos, "3.2.2 (Figure 2 point A)"),
            ("VC", c.speeds.vc_eas_ms, n_pos, "3.2.2 (Figure 2 point B)"),
            ("VC", c.speeds.vc_eas_ms, n_neg, "3.2.2 (Figure 2 point E)"),
        ];
        for (vname, v, n_t, clause) in list {
            let qbar = 0.5 * crate::atmosphere::RHO0 * v * v;
            let s = wing.area_m2;
            let m = Model {
                qs_mv: qbar * s / (cond.mass_kg * v),
                qsc_i: qbar * s * cbar / iyy,
                qs_mg: qbar * s / (cond.mass_kg * G),
                cla,
                cld,
                cma: pc.cm_alpha_per_rad,
                cmq_c2v: pc.cm_q_per_rad * cbar / (2.0 * v),
                cmd: pc.cm_delta_per_rad,
            };
            let sign = (n_t - 1.0).signum();
            let target = (n_t - 1.0).abs();
            let t_tail = 8.0;
            let a_shape: Option<(f64, f64)>;
            let mut push = |shape: &str,
                            cl: &str,
                            delta: f64,
                            hold: f64,
                            attainable: bool,
                            r: &[Resp],
                            upto: f64| {
                let (n, q, qd) = peaks(r, upto, 1.0);
                cases.push(PitchCase {
                    condition: cond.name.clone(),
                    clause: format!("MIL-A-8861B(AS) {cl}"),
                    shape: shape.into(),
                    v_eas_ms: v,
                    n_target: n_t,
                    delta_deg: (sign * delta).to_degrees(),
                    hold_s: hold,
                    attainable,
                    n_peak: 1.0 + sign * n,
                    pitch_accel_rad_s2: qd,
                    pitch_rate_rad_s: q,
                    tail_inertia_n: tail_arm.filter(|a| *a > 0.1).map(|a| iyy * qd / a),
                });
            };
            let _ = clause;
            let _ = vname;
            // (a) triangle with the deflection that just reaches the load factor.
            let unit = m.run(&|t| trapezoid(t, t1_s, 0.0, 1.0, 0.0), 2.0 * t1_s + t_tail);
            let (n_unit, _, _) = peaks(&unit, f64::MAX, 1.0);
            let d_tri = target / n_unit.max(1e-12);
            if d_tri <= stop {
                let r = m.run(
                    &|t| trapezoid(t, t1_s, 0.0, d_tri, 0.0),
                    2.0 * t1_s + t_tail,
                );
                push("(a) triangle", "3.2.2a", d_tri, 0.0, true, &r, f64::MAX);
                a_shape = Some((d_tri, 0.0));
            } else {
                // Ramp style: stop deflection held for the least time that reaches the load factor.
                let mut lo = 0.0;
                let mut hi = 20.0;
                let run_hold = |t2: f64| {
                    m.run(
                        &|t| trapezoid(t, t1_s, t2, stop, 0.0),
                        2.0 * t1_s + t2 + t_tail,
                    )
                };
                let reach = |t2: f64| peaks(&run_hold(t2), f64::MAX, 1.0).0;
                if reach(hi) < target {
                    let r = run_hold(hi);
                    push("(a) ramp, stops", "3.2.2a", stop, hi, false, &r, f64::MAX);
                    a_shape = Some((stop, hi));
                } else {
                    for _ in 0..30 {
                        let mid = 0.5 * (lo + hi);
                        if reach(mid) >= target {
                            hi = mid;
                        } else {
                            lo = mid;
                        }
                    }
                    let r = run_hold(hi);
                    push("(a) ramp, stops", "3.2.2a", stop, hi, true, &r, f64::MAX);
                    a_shape = Some((stop, hi));
                }
            }
            // 3.2.2d: from the largest load factor of the 3.2.2a case, abrupt full opposite deflection.
            if let Some((pk, hold)) = a_shape {
                let t_end = 2.0 * t1_s + hold + t_tail;
                let base = m.run(&|t| trapezoid(t, t1_s, hold, pk, 0.0), t_end);
                let k_pk = base
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.n.partial_cmp(&b.1.n).unwrap())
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
                let r = m.run(&rec, t_pk + 6.0);
                let after = &r[k_pk..];
                let dn_min = after.iter().map(|x| x.n).fold(f64::MAX, f64::min);
                let qd = after.iter().map(|x| x.qdot.abs()).fold(0.0, f64::max);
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
                                        * K_BUFFET
                                        * cn
                                        / (cond.mass_kg * G)
                                };
                                n_lin.clamp(
                                    -cap(a.cl_max_neg.map(f64::abs).unwrap_or(a.cl_max_clean)),
                                    cap(a.cl_max_clean),
                                )
                            }
                            None => n_lin,
                        }
                    },
                    pitch_accel_rad_s2: qd,
                    tail_inertia_n: tail_arm.filter(|a| *a > 0.1).map(|a| iyy * qd / a),
                });
            }
            // (b) stop deflection, least hold t3 so that the load factor is reached by the end of 2 t1 + t3.
            let n_at_end = |t3: f64| {
                let te = 2.0 * t1_s + t3;
                let r = m.run(&|t| trapezoid(t, t1_s, t3, stop, 0.0), te + 0.01);
                (peaks(&r, te, 1.0).0, r)
            };
            let (mut lo, mut hi) = (0.0, 20.0);
            if n_at_end(hi).0 < target {
                let r = n_at_end(hi).1;
                push("(b) ramp, hold t3", "3.2.2b", stop, hi, false, &r, f64::MAX);
            } else {
                for _ in 0..30 {
                    let mid = 0.5 * (lo + hi);
                    if n_at_end(mid).0 >= target {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                let (_, r) = n_at_end(hi);
                push("(b) ramp, hold t3", "3.2.2b", stop, hi, true, &r, f64::MAX);
            }
            // (c) stop deflection, up t1, hold t4, down through zero to -1/2 peak; load factor reached at that moment.
            if include_c {
                let n_c = |t4: f64| {
                    let te = t1_s + t4 + 1.5 * t1_s;
                    let r = m.run(&|t| trapezoid(t, t1_s, t4, stop, -0.5), te + 0.01);
                    (r[(te / 0.001) as usize].n, r)
                };
                // The load factor at the end moment rises, peaks and falls with t4: take the first crossing of the target.
                let mut prev = 0.0;
                let mut found = None;
                let mut t4 = 0.0;
                while t4 <= 8.0 {
                    if n_c(t4).0 >= target {
                        found = Some((prev, t4));
                        break;
                    }
                    prev = t4;
                    t4 += 0.05;
                }
                if let Some((mut lo, mut hi)) = found {
                    for _ in 0..30 {
                        let mid = 0.5 * (lo + hi);
                        if n_c(mid).0 >= target {
                            hi = mid;
                        } else {
                            lo = mid;
                        }
                    }
                    let (_, r) = n_c(hi);
                    push(
                        "(c) ramp through -d/2",
                        "3.2.2c",
                        stop,
                        hi,
                        true,
                        &r,
                        f64::MAX,
                    );
                } else {
                    let (_, r) = n_c(2.0);
                    push(
                        "(c) ramp through -d/2",
                        "3.2.2c",
                        stop,
                        2.0,
                        false,
                        &r,
                        f64::MAX,
                    );
                }
            }
        }
    }
    let assumptions = vec![format!(
        "MIL-A-8861B(AS) 3.2.2 (ESTIMATE): linear two-degree-of-freedom short-period model at constant speed, started from trim, driven by your [pitch_control] derivatives (Cm_alpha {:.3}, Cm_q {:.3}, Cm_delta {:.3} per rad; CL_alpha {cla:.2} per rad, CL_delta {cld:.2}); sea-level density with the equivalent speed; mean chord {cbar:.2} m (area over span); control shapes of Figure 3 with t1 = {t1_s} s (Table I); the deflection is the surface deflection (no pilot force or control system); the clause's maximum-aft-CG limit for shape (c) is not applied (every condition is run); positive and negative stops are equal; the limit pull-up and push-over corners are those the preset draws (VA and VC at n+, VC at n-). Tail force shown is Iyy q' over the tail arm: the inertia part only, to be added to the balancing load. 3.2.2d: the opposite stop is applied in 0.2 s (the clause says abrupt, no time) from the largest load factor of the 3.2.2a case; the far-end load factor (capped at K CN_max when `[aero]` is given, the linear model has no stall) and the peak pitch acceleration are shown. 3.2.2.1: V_e by (a) uses K = 1.25 (M < 0.6) and CN_max = aero.cl_max_clean; by (b) the stop applied in 0.5 s with the same stall cap. 3.2.2.2 (DLC or thrust vectoring) is not computed. Not modelled: 3.2.2e augmented systems.",
        pc.cm_alpha_per_rad, pc.cm_q_per_rad, pc.cm_delta_per_rad
    )];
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

    fn model() -> Model {
        let (qs, m, v) = (0.5 * 1.225 * 100.0 * 100.0 * 20.0, 8000.0, 100.0);
        Model {
            qs_mv: qs / (m * v),
            qsc_i: qs * 2.0 / 40000.0,
            qs_mg: qs / (m * G),
            cla: 5.0,
            cld: 0.0,
            cma: -1.0,
            cmq_c2v: -8.0 * 2.0 / 200.0,
            cmd: 1.2,
        }
    }

    #[test]
    fn long_hold_reaches_the_steady_state_load_factor() {
        // Constant deflection: dn = qS/(m g) CLa alpha_ss.
        let m = model();
        let d = 0.02;
        let r = m.run(&|_| d, 12.0);
        // Steady pull-up: q = qs_mv L, so the damping moment enters the balance.
        let a_ss = -m.cmd * d / (m.cma + m.cmq_c2v * m.qs_mv * m.cla);
        let ss = m.qs_mg * m.cla * a_ss;
        let last = r.last().unwrap().n;
        assert!((last - ss).abs() / ss < 2e-3, "{last} vs {ss}");
    }

    #[test]
    fn response_is_linear_in_the_deflection() {
        let m = model();
        let a = m.run(&|t| trapezoid(t, 0.4, 0.0, 0.01, 0.0), 4.0);
        let b = m.run(&|t| trapezoid(t, 0.4, 0.0, 0.03, 0.0), 4.0);
        let pa = peaks(&a, f64::MAX, 1.0).0;
        let pb = peaks(&b, f64::MAX, 1.0).0;
        assert!((pb / pa - 3.0).abs() < 1e-9);
    }
}
