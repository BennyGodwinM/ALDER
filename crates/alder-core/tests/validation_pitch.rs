//! Validation of the short-period pitch model (`milspec_pitch`) against public published data.
//! Summary and limits: `docs/src/validation/pitch.md`.
//!
//! * NASA CR-2144 (Heffley and Jewell, 1972, NTRS 19730003312), Boeing 747: Table IX-2 (printed p. 217, power
//!   approach non-dimensional derivatives), Table IX-3 (p. 229, mass and flight conditions), Table IX-4 (p. 230,
//!   dimensional derivatives), Table IX-5 (p. 231, elevator transfer functions), Table IX-7 (p. 233, n/alpha and
//!   elevator per g).
//! * NACA Report 759 (Pearson, 1943, NTRS 19930091838): equations 6 to 16 (pp. 102-104), the fighter example
//!   (p. 110) and Figure 8 (p. 112), load factor and tail load time histories.
//!
//! All numbers were read from the page images.

use alder_core::contract::{Contract, PitchControl};
use alder_core::milspec_pitch::{
    compute_with, tail_load_increment_n, Airframe, Sample, ShortPeriod, STEP_S,
};

const FT: f64 = 0.3048;
const LB: f64 = 4.448_221_615_260_5;
const PSF: f64 = LB / (FT * FT);
const SLUG_FT2: f64 = LB * FT;
const LB_MASS: f64 = 0.453_592_37;

/// Boeing 747 flight condition in the report's units.
#[derive(Clone, Copy)]
struct B747 {
    name: &'static str,
    v_fps: f64,
    q_psf: f64,
    w_lb: f64,
    iy: f64,
    /// Z_w, M_w, M_wdot, M_q, Z_de, M_de of Table IX-4 (body axes).
    d: [f64; 6],
    /// Table IX-5 short period: damping ratio and frequency (rad/s); Table IX-7: n/alpha (g/rad), elevator deg/g.
    zeta: f64,
    wn: f64,
    n_alpha: f64,
    de_g: f64,
}

const S_FT2: f64 = 5500.0;
const C_FT: f64 = 27.31;

#[rustfmt::skip]
const CONDITIONS: [B747; 5] = [
    B747 { name: "2: SL M0.249 (power approach)", v_fps: 278.0, q_psf: 92.2, w_lb: 564_032.0, iy: 32.3e6,
        d: [-0.613, -0.00193, -0.000240, -0.437, -9.73, -0.574], zeta: 0.629, wn: 0.910, n_alpha: 5.00, de_g: 15.7 },
    B747 { name: "3: SL M0.45", v_fps: 502.0, q_psf: 300.0, w_lb: 636_636.0, iy: 33.1e6,
        d: [-0.736, -0.00262, -0.000221, -0.699, -21.8, -1.40], zeta: 0.575, wn: 1.37, n_alpha: 10.8, de_g: 6.80 },
    B747 { name: "5: 20000 ft M0.50", v_fps: 518.0, q_psf: 170.0, w_lb: 636_636.0, iy: 33.1e6,
        d: [-0.433, -0.00170, -0.000125, -0.421, -16.9, -1.09], zeta: 0.446, wn: 1.04, n_alpha: 6.50, de_g: 8.45 },
    B747 { name: "7: 20000 ft M0.80", v_fps: 830.0, q_psf: 436.0, w_lb: 636_636.0, iy: 33.1e6,
        d: [-0.624, -0.00153, -0.000212, -0.668, -32.7, -2.08], zeta: 0.567, wn: 1.30, n_alpha: 15.4, de_g: 2.98 },
    B747 { name: "9: 40000 ft M0.80", v_fps: 774.0, q_psf: 177.0, w_lb: 636_636.0, iy: 33.1e6,
        d: [-0.317, -0.00105, -0.000116, -0.339, -17.9, -1.16], zeta: 0.387, wn: 0.964, n_alpha: 7.22, de_g: 6.25 },
];

fn airframe_b747(k: &B747, cl_alpha: f64, cl_delta: f64, cm: [f64; 4]) -> Airframe {
    Airframe {
        area_m2: S_FT2 * FT * FT,
        chord_m: C_FT * FT,
        mass_kg: k.w_lb * LB_MASS,
        iyy_kgm2: k.iy * SLUG_FT2,
        cl_alpha,
        cl_delta,
        cm_alpha: cm[0],
        cm_q: cm[1],
        cm_alpha_dot: cm[2],
        cm_delta: cm[3],
    }
}

/// Dimensional derivatives of Table IX-4 made non-dimensional. `cl_alpha` from Z_w includes the drag term.
/// ALDER's positive deflection is nose up, the report's elevator is trailing edge down.
fn from_dimensional(k: &B747) -> Airframe {
    let m_slug = k.w_lb / 32.174;
    let qs = k.q_psf * S_FT2;
    let [zw, mw, mwd, mq, zde, mde] = k.d;
    let cma = mw * k.v_fps * k.iy / (qs * C_FT);
    let cmq = mq * 2.0 * k.v_fps * k.iy / (qs * C_FT * C_FT);
    let cmad = mwd * k.v_fps * 2.0 * k.v_fps * k.iy / (qs * C_FT * C_FT);
    let cmd = -mde * k.iy / (qs * C_FT);
    airframe_b747(
        k,
        -zw * m_slug * k.v_fps / qs,
        zde * m_slug / qs,
        [cma, cmq, cmad, cmd],
    )
}

fn model_b747(k: &B747, a: &Airframe) -> ShortPeriod {
    ShortPeriod::new(a, k.q_psf * PSF, k.v_fps * FT)
}

fn elevator_deg_per_g(m: &ShortPeriod) -> f64 {
    (1.0 / m.steady_per_delta().0).to_degrees()
}

fn pct(value: f64, reference: f64) -> f64 {
    100.0 * (value - reference) / reference
}

/// Frequency, damping, n/alpha and elevator per g against the published 3-degree-of-freedom values. The
/// tolerances are the agreement obtained: ALDER has two degrees of freedom (constant speed) and no lift from
/// pitch rate or alpha rate.
#[test]
fn b747_short_period_matches_cr2144() {
    for k in &CONDITIONS {
        let a = from_dimensional(k);
        let m = model_b747(k, &a);
        let (wn, zeta) = m.frequency_damping();
        let (dn, alpha) = m.steady_per_delta();
        let (na, deg) = (dn / alpha, elevator_deg_per_g(&m));
        // Steady n per alpha, elevator lift included. (q S CL_alpha / W alone is about 6 percent higher.)
        println!(
            "{}: wn {wn:.3} ({:+.1}%) zeta {zeta:.3} ({:+.1}%) n/alpha {na:.2} ({:+.1}%) deg/g {deg:.2} ({:+.1}%)",
            k.name,
            pct(wn, k.wn),
            pct(zeta, k.zeta),
            pct(na, k.n_alpha),
            pct(deg, k.de_g),
        );
        assert!(pct(wn, k.wn).abs() < 2.0, "{} wn {wn}", k.name);
        assert!(pct(zeta, k.zeta).abs() < 3.0, "{} zeta {zeta}", k.name);
        assert!(pct(na, k.n_alpha).abs() < 3.5, "{} n/alpha {na}", k.name);
        assert!(pct(deg, k.de_g).abs() < 7.0, "{} deg/g {deg}", k.name);
    }
}

/// Table IX-2 gives the power-approach derivatives directly (no conversion).
#[test]
fn b747_power_approach_nondimensional_inputs() {
    let k = &CONDITIONS[0];
    let with = airframe_b747(k, 5.70, -0.338, [-1.26, -20.8, -3.2, 1.34]);
    let without = Airframe {
        cm_alpha_dot: 0.0,
        ..with
    };
    let (m, m0) = (model_b747(k, &with), model_b747(k, &without));
    let ((wn, z), (_, z0)) = (m.frequency_damping(), m0.frequency_damping());
    let deg = elevator_deg_per_g(&m);
    println!("IX-2: wn {wn:.3} zeta {z:.3} (without Cm_alphadot {z0:.3}) deg/g {deg:.2}");
    assert!(pct(wn, k.wn).abs() < 2.0);
    assert!(pct(z, k.zeta).abs() < 3.0);
    // Leaving Cm_alphadot out under-estimates the damping.
    assert!(pct(z0, k.zeta) < -7.0);
    assert!(pct(deg, k.de_g).abs() < 6.0);
}

/// Response of `num(s) / den(s)` (ascending powers, num of lower order) to the input history, RK4.
fn transfer_response(num: [f64; 4], den: [f64; 5], u: &dyn Fn(f64) -> f64, n: usize) -> Vec<f64> {
    let h = STEP_S;
    let f = |x: [f64; 4], t: f64| {
        let last = (u(t) - den[0] * x[0] - den[1] * x[1] - den[2] * x[2] - den[3] * x[3]) / den[4];
        [x[1], x[2], x[3], last]
    };
    let add = |x: [f64; 4], k: [f64; 4], s: f64| {
        [
            x[0] + s * k[0],
            x[1] + s * k[1],
            x[2] + s * k[2],
            x[3] + s * k[3],
        ]
    };
    let mut x = [0.0; 4];
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let t = k as f64 * h;
        out.push(num[0] * x[0] + num[1] * x[1] + num[2] * x[2] + num[3] * x[3]);
        let k1 = f(x, t);
        let k2 = f(add(x, k1, 0.5 * h), t + 0.5 * h);
        let k3 = f(add(x, k2, 0.5 * h), t + 0.5 * h);
        let k4 = f(add(x, k3, h), t + h);
        for (i, v) in x.iter_mut().enumerate() {
            *v += h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
        }
    }
    out
}

fn quadratic(zeta: f64, wn: f64) -> [f64; 3] {
    [wn * wn, 2.0 * zeta * wn, 1.0]
}

/// Condition 3: elevator 1 deg trailing edge up in 0.4 s, held 1 s, back in 0.4 s. The published four-pole
/// transfer functions (Table IX-5: phugoid included) give pitch rate and angle of attack independently.
#[test]
fn b747_elevator_pulse_matches_published_transfer_functions() {
    let k = &CONDITIONS[1];
    let pulse = |t: f64| {
        let up = (t / 0.4).clamp(0.0, 1.0);
        let down = ((t - 1.4) / 0.4).clamp(0.0, 1.0);
        1.0_f64.to_radians() * (up - down)
    };
    let t_end = 6.0;
    let ours = model_b747(k, &from_dimensional(k)).response(&pulse, t_end);
    // Denominator (s^2 + 2 z1 w1 s + w1^2)(s^2 + 2 z2 w2 s + w2^2).
    let (p, sp) = (quadratic(0.0319, 0.0753), quadratic(0.575, 1.37));
    let mut den = [0.0; 5];
    for (i, a) in p.iter().enumerate() {
        for (j, b) in sp.iter().enumerate() {
            den[i + j] += a * b;
        }
    }
    // q = s theta; theta = -1.40 (s + 0.0136)(s + 0.711) / den.
    let a_th = -1.40;
    let q_num = [0.0, a_th * 0.0136 * 0.711, a_th * (0.0136 + 0.711), a_th];
    // w = -22.5 (s + 32.3)(s^2 + 2 0.0401 0.0728 s + 0.0728^2) / den, ft/s.
    let w2 = quadratic(0.0401, 0.0728);
    let a_w = -22.5;
    let w_num = [
        a_w * 32.3 * w2[0],
        a_w * (32.3 * w2[1] + w2[0]),
        a_w * (32.3 + w2[1]),
        a_w,
    ];
    // Published elevator is trailing edge down positive.
    let de = |t: f64| -pulse(t);
    let q_ref = transfer_response(q_num, den, &de, ours.len());
    let alpha_ref: Vec<f64> = transfer_response(w_num, den, &de, ours.len())
        .iter()
        .map(|w| w / k.v_fps)
        .collect();
    let peak = |v: &[f64]| v.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    let worst = |a: &dyn Fn(&Sample) -> f64, b: &[f64]| {
        ours.iter()
            .zip(b)
            .fold(0.0_f64, |m, (s, r)| m.max((a(s) - r).abs()))
            / peak(b)
    };
    let q_err = worst(&|s| s.q_rad_s, &q_ref);
    let a_err = worst(&|s| s.alpha_rad, &alpha_ref);
    let q_peak = ours.iter().fold(0.0_f64, |m, s| m.max(s.q_rad_s));
    println!(
        "pulse: peak q {:.4} vs {:.4} rad/s, worst q difference {:.1}% of peak, alpha {:.1}%",
        q_peak,
        peak(&q_ref),
        100.0 * q_err,
        100.0 * a_err
    );
    assert!(q_err < 0.06, "q {q_err}");
    assert!(a_err < 0.05, "alpha {a_err}");
}

// NACA Report 759, fighter example (p. 110).
const W759: f64 = 12_000.0;
const S759: f64 = 300.0;
const ST759: f64 = 60.0;
const C759: f64 = S759 / 41.0;
const XT: f64 = 21.0;
const KY: f64 = 6.4;
const A_WING: f64 = 4.87;
const A_TAIL: f64 = 3.15;
const DEDA: f64 = 0.54;
const K_DAMP: f64 = 1.1;
const RHO759: f64 = 0.001306;
/// 400 mph indicated at 19,100 ft: true speed with the report's factor 1.349, ft/s.
const V759: f64 = 400.0 * 88.0 / 60.0 * 1.349;
const Q759: f64 = 0.5 * RHO759 * V759 * V759;

#[derive(Clone, Copy)]
struct Cg {
    name: &'static str,
    /// Tail-off dCm/dalpha about the CG.
    cm_wb: f64,
    k2: f64,
    /// Elevator breakpoints (s, deg, trailing edge down positive) digitised from Figure 8.
    elevator: [(f64, f64); 5],
    /// Digitised from Figure 8: time (s), load-factor increment, tail load increment (lb).
    figure: [(f64, f64, f64); 8],
}

const CASES: [Cg; 2] = [
    Cg {
        name: "cg 30 percent",
        cm_wb: 0.703,
        k2: 20.0,
        elevator: [
            (0.0, 0.0),
            (0.24, -1.90),
            (2.17, -1.90),
            (2.52, 0.95),
            (9.0, 0.95),
        ],
        figure: [
            (0.4, 2.25, 1470.0),
            (0.8, 6.25, 4410.0),
            (1.2, 7.87, 5440.0),
            (2.0, 8.29, 5600.0),
            (2.4, 7.52, 5850.0),
            (2.8, 1.38, 1440.0),
            (3.2, -2.42, -1760.0),
            (4.0, -4.07, -2810.0),
        ],
    },
    Cg {
        name: "cg 25 percent",
        cm_wb: 0.475,
        k2: 40.0,
        elevator: [
            (0.0, 0.0),
            (0.24, -3.81),
            (2.17, -3.81),
            (2.52, 1.91),
            (9.0, 1.91),
        ],
        figure: [
            (0.4, 4.19, 2150.0),
            (0.8, 8.67, 4710.0),
            (1.2, 8.56, 4220.0),
            (2.0, 8.29, 4040.0),
            (2.4, 7.11, 4780.0),
            (2.8, -2.18, -2550.0),
            (3.2, -4.75, -2470.0),
            (4.0, -4.07, -1940.0),
        ],
    },
];

fn interp(table: &[(f64, f64)], t: f64) -> f64 {
    let k = table
        .partition_point(|p| p.0 <= t)
        .clamp(1, table.len() - 1);
    let ((t0, a), (t1, b)) = (table[k - 1], table[k]);
    a + (b - a) * ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
}

/// The report's data as ALDER derivatives (its equations 4 to 8). The downwash-lag part of the tail damping
/// is Cm_alphadot, the rest Cm_q.
fn airframe_759(cm_wb: f64) -> Airframe {
    let tail = A_TAIL * ST759 / S759;
    let arm = XT / C759;
    let damping = -2.0 * tail * arm * arm;
    Airframe {
        area_m2: S759 * FT * FT,
        chord_m: C759 * FT,
        mass_kg: W759 * LB_MASS,
        iyy_kgm2: W759 / 32.174 * KY * KY * SLUG_FT2,
        cl_alpha: A_WING,
        // Elevator 1.89 per radian on the tail area; nose up is trailing edge up.
        cl_delta: -1.89 * ST759 / S759,
        cm_alpha: cm_wb - tail * arm * (1.0 - DEDA),
        cm_q: damping * K_DAMP,
        cm_alpha_dot: damping * DEDA,
        // Tail lift and the elevator camber moment -0.57 (tail span 16 ft).
        cm_delta: 1.89 * ST759 / S759 * arm + 0.57 * (ST759 / S759) * (ST759 / 16.0) / C759,
    }
}

fn model_759(cm_wb: f64) -> ShortPeriod {
    ShortPeriod::new(&airframe_759(cm_wb), Q759 * PSF, V759 * FT)
}

/// The report's non-dimensional coefficients K1' = 8.0 and K2' = 20 and 40 (p. 110), in units of m/(rho S V).
#[test]
fn naca759_coefficients_k1_k2() {
    let tau = W759 / 32.174 / (RHO759 * S759 * V759);
    assert!((tau - 1.202).abs() < 0.005, "{tau}");
    for case in &CASES {
        let (wn, z) = model_759(case.cm_wb).frequency_damping();
        let (k1, k2) = (2.0 * z * wn * tau, (wn * tau) * (wn * tau));
        println!("{}: K1' {k1:.2} K2' {k2:.2} zeta {z:.3}", case.name);
        assert!((k1 - 8.0).abs() < 0.05, "{k1}");
        assert!(pct(k2, case.k2).abs() < 2.0, "{k2}");
    }
}

struct History {
    r: Vec<Sample>,
    /// ALDER tail load increment, N.
    tail: Vec<f64>,
}

fn history(case: &Cg) -> History {
    let a = airframe_759(case.cm_wb);
    let m = model_759(case.cm_wb);
    let d = |t: f64| -interp(&case.elevator, t).to_radians();
    let r = m.response(&d, 4.4);
    // The report's lift slope is for the whole airplane; without the tail it is a - a_t St/S (1 - de/da).
    let a_wb = A_WING - A_TAIL * ST759 / S759 * (1.0 - DEDA);
    let cg_aft_ac = C759 * case.cm_wb / a_wb * FT;
    let tail = r
        .iter()
        .map(|s| {
            tail_load_increment_n(
                s.dn,
                s.qdot_rad_s2,
                W759 * LB,
                a.iyy_kgm2,
                cg_aft_ac,
                // `tail_load_increment_n` wants the arm between the aerodynamic centres; XT is from the CG.
                XT * FT + cg_aft_ac,
            )
        })
        .collect();
    History { r, tail }
}

/// Load factor against Figure 8. The figure's load factor is the lift from angle of attack only (equation 12).
/// Tolerance 0.3 g: reading of the curves and of the elevator trace is about 0.15 g and 0.03 s.
#[test]
fn naca759_load_factor_history() {
    for case in &CASES {
        let h = history(case);
        for &(t, dn_fig, _) in &case.figure {
            let s = h.r[(t / STEP_S).round() as usize];
            let dn = Q759 * S759 * A_WING * s.alpha_rad / W759;
            println!("{} t {t}: dn {dn:.2} figure {dn_fig}", case.name);
            assert!((dn - dn_fig).abs() < 0.3, "{} t {t}: {dn}", case.name);
        }
    }
}

/// Extremes of the tail load increment read from Figure 8 (lb): largest up, largest down.
const FIGURE_PEAKS: [(f64, f64); 2] = [(5850.0, -2810.0), (4780.0, -2750.0)];

/// Tail load two ways. (1) The report's aerodynamic equations 13 and 14 along ALDER's motion: within 200 lb of
/// ALDER's equilibrium result. (2) Figure 8 as printed: peak up load 3 to 6 percent low, peak down load 13
/// percent low, plateau 13 to 18 percent low, and 1.1 klb apart at one point of the steep reversal (25 percent,
/// 2.8 s). The report's own moment equation (6) gives about 5100 and 3600 lb on the plateau, not the 5600 and
/// 4040 lb plotted: the figure is high (see the tests below).
#[test]
fn naca759_tail_load_history() {
    for (i, case) in CASES.iter().enumerate() {
        let h = history(case);
        for &(t, _, fig) in &case.figure {
            let k = (t / STEP_S).round() as usize;
            let s = h.r[k];
            let alpha_dot = (h.r[k + 1].alpha_rad - h.r[k - 1].alpha_rad) / (2.0 * STEP_S);
            let lag = A_WING * RHO759 * S759 * XT / (2.0 * W759 / 32.174);
            let alpha_t = s.alpha_rad * (1.0 - DEDA + lag)
                + alpha_dot * XT / V759 * (DEDA + 1.0)
                + 1.89 / A_TAIL * interp(&case.elevator, t).to_radians();
            let eq13 = A_TAIL * alpha_t * Q759 * ST759;
            let ours = h.tail[k] / LB;
            println!(
                "{} t {t}: tail {ours:.0} lb, eq 13 {eq13:.0}, figure {fig}",
                case.name
            );
            assert!((ours - eq13).abs() < 200.0, "{} t {t}", case.name);
            let steep = i == 1 && t == 2.8;
            let limit = if steep { 1250.0 } else { 900.0 };
            assert!((ours - fig).abs() < limit, "{} t {t}", case.name);
        }
        let up = h.tail.iter().fold(f64::MIN, |m, &x| m.max(x)) / LB;
        let down = h.tail.iter().fold(f64::MAX, |m, &x| m.min(x)) / LB;
        let (fig_up, fig_down) = FIGURE_PEAKS[i];
        println!(
            "{}: peaks {up:.0} ({:+.1}%) and {down:.0} ({:+.1}%)",
            case.name,
            pct(up, fig_up),
            pct(down, fig_down)
        );
        assert!(pct(up, fig_up).abs() < 7.0);
        assert!(pct(down, fig_down).abs() < 14.0);
        let plateau = h.tail[2000] / LB / case.figure[3].2;
        assert!((0.81..0.88).contains(&plateau), "{plateau}");
    }
}

/// What the inertia force alone misses, and what leaving out Cm_alphadot does (25 percent case).
#[test]
fn naca759_inertia_only_and_no_alpha_dot() {
    let case = &CASES[1];
    let h = history(case);
    let a = airframe_759(case.cm_wb);
    let total = h.tail.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    let inertia = h.r.iter().fold(0.0_f64, |m, s| {
        m.max((a.iyy_kgm2 * s.qdot_rad_s2 / (XT * FT)).abs())
    });
    println!(
        "peak tail increment {:.0} lb, inertia part {:.0} lb",
        total / LB,
        inertia / LB
    );
    assert!(inertia < 0.6 * total);
    let d = |t: f64| -interp(&case.elevator, t).to_radians();
    let no_adot = ShortPeriod::new(
        &Airframe {
            cm_alpha_dot: 0.0,
            ..a
        },
        Q759 * PSF,
        V759 * FT,
    );
    let peak = |r: &[Sample]| {
        r.iter().take(2200).fold(0.0_f64, |m, s| m.max(s.alpha_rad)) * Q759 * S759 * A_WING / W759
    };
    let (with, without) = (peak(&h.r), peak(&no_adot.response(&d, 2.2)));
    println!("peak dn {with:.2}, without Cm_alphadot {without:.2}, figure 8.88");
    assert!((with - 8.88).abs() < 0.2);
    assert!(without - 8.88 > 0.5);
}

/// The contract path: total tail load of `compute_with` is bounded by the balancing load at the reached load
/// factors and the inertia force.
#[test]
fn contract_cases_report_total_tail_load() {
    let text = include_str!("../../../examples/transport_far25.toml");
    let mut c = Contract::from_toml_str(text).unwrap();
    for s in &mut c.surfaces {
        s.taper = 1.0;
        s.sweep_le_deg = 0.0;
    }
    c.surfaces[0].cm_ac = Some(-0.05);
    c.pitch_control = Some(PitchControl {
        max_deflection_deg: 25.0,
        cm_delta_per_rad: 1.2,
        cm_alpha_per_rad: -1.0,
        cm_q_per_rad: -15.0,
        cl_alpha_per_rad: Some(5.2),
        cl_delta_per_rad: Some(-0.35),
        mistrim: None,
        system_input: None,
        max_deflection_nose_down_deg: None,
        deflection_va_deg: None,
        deflection_vc_deg: None,
        deflection_vd_deg: None,
        max_rate_deg_s: None,
    });
    let r = compute_with(&c, 0.3, &|_| (2.5, -1.0), 0.0, true, Some(-5.0)).unwrap();
    let chord = |k: usize| c.surfaces[k].area_m2 / c.surfaces[k].span_m;
    let ht = c.surfaces.iter().position(|s| s.name == "htail").unwrap();
    let x_w = c.surfaces[0].root_le_m[0] + 0.25 * chord(0);
    let arm = c.surfaces[ht].root_le_m[0] + 0.25 * chord(ht) - x_w;
    let mut checked = 0;
    for cond in alder_core::loading::conditions(&c) {
        for k in r.cases.iter().filter(|k| k.condition == cond.name) {
            let (up, down) = k.tail_total_n.expect("tail load");
            let bal = |n: f64| {
                alder_core::wing::balancing_tail_load(
                    &c,
                    -0.05,
                    cond.cg_m[0],
                    cond.mass_kg,
                    n,
                    k.v_eas_ms,
                )
                .unwrap()
            };
            let iyy = alder_core::tail::inertias(&c, &cond).0;
            let inertia = iyy * k.pitch_accel_rad_s2 / arm;
            // Every manoeuvre starts from trim, so trim lies inside the range.
            assert!(up >= bal(1.0) - 1.0 && down <= bal(1.0) + 1.0);
            // Load factors stay between an overshoot below 1 g and the peak.
            let n_far = 2.0 - k.n_peak;
            let (a, b) = (bal(k.n_peak), bal(n_far));
            assert!(up <= a.max(b) + inertia + 1.0, "{k:?}");
            assert!(down >= a.min(b) - inertia - 1.0, "{k:?}");
            checked += 1;
        }
    }
    assert!(checked > 0);
    assert!(r.recoveries.iter().all(|k| k.tail_total_n.is_some()));
}

/// Tail load that balances the pitching moment in a steady pull-up at load factor increment `dn`:
/// equation (6) with no accelerations, `tail lift * arm = wing-body moment + elevator camber moment`, lb.
fn balancing_759(case: &Cg, dn: f64) -> f64 {
    let alpha = dn * W759 / (A_WING * Q759 * S759);
    let de = case.elevator[1].1.to_radians(); // trailing edge up is negative
    let wing_body = case.cm_wb * alpha * Q759 * S759 * C759;
    let camber = -0.57 * de * Q759 * ST759 * (ST759 / 16.0);
    (wing_body + camber) / XT
}

/// Figure 8 does not satisfy the report's own moment equation: on the plateau it plots 10 to 14 percent
/// more tail load than balances the airplane at the load factor it plots. ALDER does balance it: at its own load
/// factor it is within 1 percent of equation (6) once the elevator's camber moment, which it leaves out of the
/// tail load, is added.
#[test]
fn naca759_plateau_balances_the_moment_but_figure_8_does_not() {
    for (case, (low, high)) in CASES.iter().zip([(1.08, 1.13), (1.11, 1.17)]) {
        let (_, dn, figure) = case.figure[3];
        let balance = balancing_759(case, dn);
        let h = history(case);
        let de = case.elevator[1].1.to_radians();
        let camber = -0.57 * de * Q759 * ST759 * (ST759 / 16.0) / XT;
        let ours = h.tail[2000] / LB;
        // The report's load factor is the lift from angle of attack only.
        let dn_ours = Q759 * S759 * A_WING * h.r[2000].alpha_rad / W759;
        let at_ours = balancing_759(case, dn_ours);
        println!(
            "{}: balance {balance:.0} lb, figure 8 {figure:.0}; at {dn_ours:.2} g ALDER {ours:.0} + camber {camber:.0}, equation 6 {at_ours:.0}",
            case.name
        );
        assert!(
            pct(ours + camber, at_ours).abs() < 1.0,
            "{ours} vs {at_ours}"
        );
        assert!(
            (low..high).contains(&(figure / balance)),
            "{figure} vs {balance}"
        );
    }
}

/// Equation 13 (with 14) along a motion, lb; `factor` multiplies the two angle-of-attack terms.
fn eq13(h: &History, elevator: &[(f64, f64)], t: f64, factor: f64) -> f64 {
    let k = (t / STEP_S).round() as usize;
    let alpha_dot = (h.r[k + 1].alpha_rad - h.r[k - 1].alpha_rad) / (2.0 * STEP_S);
    let lag = A_WING * RHO759 * S759 * XT / (2.0 * W759 / 32.174);
    let from_alpha = h.r[k].alpha_rad * (1.0 - DEDA + lag) + alpha_dot * XT / V759 * (DEDA + 1.0);
    let from_elevator = 1.89 / A_TAIL * interp(elevator, t).to_radians();
    A_TAIL * (factor * from_alpha + from_elevator) * Q759 * ST759
}

/// What the plotted tail loads look like: the report's damping factor K = 1.1 applied to both
/// angle-of-attack terms of equation 13 (its equation 6 applies it to the pitch-rate term only, and
/// equation 13 as printed leaves it out). This is an inference, not something the report says.
#[test]
fn naca759_figure_8_follows_equation_13_with_10_percent_on_angle_of_attack() {
    let (mut as_printed, mut scaled, mut n) = (0.0, 0.0, 0.0);
    for (i, case) in CASES.iter().enumerate() {
        let h = history(case);
        for &(t, _, fig) in &case.figure {
            // The steepest point of the reversal, where 0.05 s moves the curve by over 1000 lb.
            if i == 1 && t == 2.8 {
                continue;
            }
            as_printed += (eq13(&h, &case.elevator, t, 1.0) - fig).powi(2);
            scaled += (eq13(&h, &case.elevator, t, K_DAMP) - fig).powi(2);
            n += 1.0;
        }
    }
    let (as_printed, scaled) = ((as_printed / n).sqrt(), (scaled / n).sqrt());
    println!("rms against figure 8: as printed {as_printed:.0} lb, with 1.1 {scaled:.0} lb");
    assert!(as_printed > 350.0);
    assert!(scaled < 200.0);
}

/// A second motion, Figures 9 to 11 (p. 113): a rapid reversal at 30 percent. The load factor peak of
/// 8.75 given in the text (p. 112) is reproduced, and the plotted tail load peak is again about
/// 10 percent above equation 13.
#[test]
fn naca759_figure_10_rapid_reversal() {
    let case = Cg {
        elevator: [
            (0.0, 0.0),
            (0.262, -3.8),
            (0.425, -3.8),
            (0.768, 1.9),
            (1.2, 1.9),
        ],
        ..CASES[0]
    };
    // Figure 10 returns the elevator to neutral from 1.2 to 1.4 s; only the first 1.1 s are used.
    let h = history(&case);
    let dn_peak =
        h.r.iter()
            .take(1100)
            .fold(0.0_f64, |m, s| m.max(s.alpha_rad))
            * Q759
            * S759
            * A_WING
            / W759;
    let printed = (1..1100)
        .map(|k| eq13(&h, &case.elevator, k as f64 * STEP_S, 1.0))
        .fold(0.0_f64, f64::max);
    let ours = h.tail.iter().take(1100).fold(0.0_f64, |m, &x| m.max(x)) / LB;
    let figure = 8000.0; // Figure 11, "neglecting transient effect of wing wake", DIGITISED
    println!("dn {dn_peak:.2} (text 8.75); tail peak: eq 13 {printed:.0}, ALDER {ours:.0}, figure {figure}");
    assert!((dn_peak - 8.75).abs() < 0.3, "{dn_peak}");
    assert!((1.05..1.14).contains(&(figure / printed)), "{printed}");
    assert!(pct(ours, figure).abs() < 11.0, "{ours}");
    assert!(pct(ours, printed).abs() < 2.0, "{ours} vs {printed}");
}
