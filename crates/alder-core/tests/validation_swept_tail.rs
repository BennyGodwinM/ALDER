//! Validation of the pitch manoeuvre and tail load on a swept-wing airplane against flight measurements at
//! Mach 0.59 to 1.0. Summary and limits: `docs/src/validation/swept_tail.md`.
//!
//! * Sadoff, *Flight measurements of the horizontal-tail loads on a swept-wing fighter airplane at transonic
//!   speeds*, NACA RM A53G10, 1953, NTRS 19930087620: Table I (geometry), figure 6 (centre of pressure), figure 16
//!   (elevator pulse at Mach 0.59, 35 000 ft) and figure 17 (peak tail load per g against control frequency).
//! * Triplett and Van Dyke, NACA RM A50J09a, 1950, NTRS 19930086390: figures 6 and 7 (`Cm_alpha`,
//!   `Cm_q + Cm_alphadot` from flight oscillations) and figure 8 (maker's lift slope).
//! * Anderson and Bray, NACA RM A51I12, 1951, NTRS 19930086840: figure 15 (elevator effectiveness and downwash
//!   from flight).
//!
//! All numbers were read from the page images. Everything taken from a graph is **digitised**: about 0.01 s,
//! 0.005 rad of elevator, 0.03 rad/s2, 0.03 g and 30 lb on figure 16; 20 lb per g on figure 17.

use alder_core::milspec_pitch::{tail_load_increment_n, Airframe, Sample, ShortPeriod, STEP_S};

const FT: f64 = 0.3048;
const LB: f64 = 4.448_221_615_260_5;
const PSF: f64 = LB / (FT * FT);
const SLUG_FT2: f64 = LB * FT;
const LB_MASS: f64 = 0.453_592_37;

/// Table I of RM A53G10: wing area (ft2), mean aerodynamic chord (ft), tail length from the CG (ft).
const S_FT2: f64 = 287.9;
const CHORD_FT: f64 = 8.08;
const TAIL_FT: f64 = 18.25;
/// Average weight as flown (RM A53G10, p. 5) and pitch inertia (RM A50J09a, Table I).
const WEIGHT_LB: f64 = 12_400.0;
const IYY_SLUG_FT2: f64 = 17_480.0;
/// CG, fraction of the mean aerodynamic chord (RM A53G10, p. 5).
const CG: f64 = 0.225;
/// Elevator effectiveness `dCm/ddelta` per radian, trailing edge down positive (RM A51I12 figure 15,
/// -0.0074 per degree at Mach 0.6). Peak loads per g hardly depend on it.
const CM_DELTA: f64 = -0.424;

/// Flight condition and derivatives at 35 000 ft.
struct Mach {
    mach: f64,
    q_psf: f64,
    v_fps: f64,
    cl_alpha: f64,
    cm_alpha: f64,
    /// `Cm_q + Cm_alphadot`.
    damping: f64,
    /// Downwash slope de/dalpha (RM A51I12 figure 15), used only to split `damping`.
    deda: f64,
    /// Wing-fuselage centre of pressure of additional load, fraction of the chord (RM A53G10 figure 6, flight).
    x_ac: f64,
    /// Short-period frequency printed under figure 17, rad/s.
    omega: f64,
}

#[rustfmt::skip]
const M059: Mach = Mach { mach: 0.59, q_psf: 121.4, v_fps: 574.0, cl_alpha: 4.30, cm_alpha: -0.37,
    damping: -11.5, deda: 0.33, x_ac: 0.202, omega: 2.34 };
#[rustfmt::skip]
const M085: Mach = Mach { mach: 0.85, q_psf: 252.0, v_fps: 827.0, cl_alpha: 5.35, cm_alpha: -0.53,
    damping: -10.4, deda: 0.28, x_ac: 0.19, omega: 4.18 };
#[rustfmt::skip]
const M100: Mach = Mach { mach: 1.00, q_psf: 349.0, v_fps: 973.0, cl_alpha: 4.50, cm_alpha: -1.03,
    damping: -6.3, deda: 0.33, x_ac: 0.33, omega: 7.14 };

impl Mach {
    fn model(&self) -> ShortPeriod {
        let alpha_dot = self.damping * self.deda / (1.0 + self.deda);
        let a = Airframe {
            area_m2: S_FT2 * FT * FT,
            chord_m: CHORD_FT * FT,
            mass_kg: WEIGHT_LB * LB_MASS,
            iyy_kgm2: IYY_SLUG_FT2 * SLUG_FT2,
            cl_alpha: self.cl_alpha,
            // The tail lift that gives the elevator moment, over the tail length.
            cl_delta: -CM_DELTA * CHORD_FT / TAIL_FT,
            cm_alpha: self.cm_alpha,
            cm_q: self.damping - alpha_dot,
            cm_alpha_dot: alpha_dot,
            cm_delta: CM_DELTA,
        };
        ShortPeriod::new(&a, self.q_psf * PSF, self.v_fps * FT)
    }

    /// ALDER's tail load increment, lb, up positive, from a load-factor increment and pitching acceleration.
    fn tail_load(&self, dn: f64, qdot: f64) -> f64 {
        let aft = (CG - self.x_ac) * CHORD_FT;
        tail_load_increment_n(
            dn,
            qdot,
            WEIGHT_LB * LB,
            IYY_SLUG_FT2 * SLUG_FT2,
            aft * FT,
            (TAIL_FT + aft) * FT,
        ) / LB
    }
}

/// Figure 16, experimental: time (s), elevator (rad, trailing edge down positive).
#[rustfmt::skip]
const ELEVATOR: &[(f64, f64)] = &[(0.10, 0.0), (0.134, 0.030), (0.154, 0.063), (0.179, 0.131),
    (0.199, 0.177), (0.229, 0.207), (0.266, 0.218), (0.313, 0.209), (0.347, 0.197), (0.404, 0.171),
    (0.439, 0.143), (0.472, 0.114), (0.506, 0.080), (0.539, 0.046), (0.573, 0.014), (0.601, -0.006),
    (0.643, -0.009), (0.716, -0.003), (0.76, 0.0)];
/// Figure 16, measured pitching acceleration, rad/s2.
#[rustfmt::skip]
const QDOT: &[(f64, f64)] = &[(0.124, -0.08), (0.158, -0.25), (0.20, -0.50), (0.242, -0.77), (0.279, -0.935),
    (0.317, -1.0), (0.359, -1.0), (0.401, -0.92), (0.435, -0.67), (0.468, -0.35), (0.51, 0.0), (0.552, 0.34),
    (0.586, 0.505), (0.619, 0.57), (0.67, 0.61), (0.745, 0.585), (0.804, 0.56), (0.913, 0.505), (1.005, 0.45),
    (1.2, 0.295), (1.4, 0.13), (1.575, -0.02), (1.8, -0.165), (1.99, -0.30)];
/// Figure 16, measured load factor increment.
#[rustfmt::skip]
const DN: &[(f64, f64)] = &[(0.2, 0.0), (0.271, -0.04), (0.338, -0.15), (0.405, -0.33), (0.477, -0.50),
    (0.601, -0.80), (0.698, -1.01), (0.80, -1.155), (0.89, -1.205), (1.0, -1.155), (1.1, -1.05), (1.205, -0.895),
    (1.31, -0.735), (1.41, -0.545), (1.526, -0.335), (1.6, -0.19), (1.73, 0.0), (1.8, 0.105), (2.0, 0.35)];
/// Figure 16, measured aerodynamic tail load increment, lb, up positive.
#[rustfmt::skip]
const TAIL: &[(f64, f64)] = &[(0.113, 0.0), (0.155, 63.0), (0.188, 231.0), (0.213, 441.0), (0.233, 693.0),
    (0.25, 903.0), (0.264, 1092.0), (0.281, 1197.0), (0.30, 1222.0), (0.339, 1176.0), (0.398, 987.0),
    (0.432, 777.0), (0.469, 483.0), (0.507, 147.0), (0.532, 0.0), (0.566, -231.0), (0.599, -378.0),
    (0.65, -525.0), (0.70, -576.0), (0.801, -622.0), (0.902, -601.0), (1.003, -534.0), (1.205, -378.0),
    (1.40, -210.0), (1.61, -21.0), (1.80, 105.0), (1.99, 168.0)];

/// Linear in the table, zero before it and held after it.
fn interp(table: &[(f64, f64)], t: f64) -> f64 {
    if t <= table[0].0 {
        return 0.0;
    }
    let k = table
        .partition_point(|p| p.0 <= t)
        .min(table.len() - 1)
        .max(1);
    let ((t0, a), (t1, b)) = (table[k - 1], table[k]);
    a + (b - a) * ((t - t0) / (t1 - t0)).min(1.0)
}

fn extremes(v: impl Iterator<Item = f64>) -> (f64, f64) {
    v.fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
}

fn pct(value: f64, reference: f64) -> f64 {
    100.0 * (value - reference) / reference
}

/// The digitised derivatives give the short-period frequencies the report prints under figure 17 (they are
/// damped frequencies). A check of the inputs, not of ALDER alone.
#[test]
fn derivatives_give_the_printed_short_period_frequency() {
    for m in [&M059, &M085, &M100] {
        let (wn, zeta) = m.model().frequency_damping();
        let wd = wn * (1.0 - zeta * zeta).sqrt();
        println!(
            "M {}: {wd:.2} / {} rad/s, b {:.2}",
            m.mach,
            m.omega,
            2.0 * zeta * wn
        );
        assert!(pct(wd, m.omega).abs() < 8.0, "M {}: {wd}", m.mach);
    }
}

/// The tail load equation alone: measured load factor and pitching acceleration in, against the measured tail
/// load. No airplane dynamics enter. The two are read at the same instant from separate records.
#[test]
fn tail_load_equation_with_the_measured_motion() {
    let load = |t: f64| M059.tail_load(interp(DN, t), interp(QDOT, t));
    let (lo, hi) = extremes((0..2000).map(|k| load(k as f64 * 1e-3)));
    let (mlo, mhi) = extremes(TAIL.iter().map(|p| p.1));
    let rms =
        (TAIL.iter().map(|p| (load(p.0) - p.1).powi(2)).sum::<f64>() / TAIL.len() as f64).sqrt();
    println!(
        "up {hi:.0} / {mhi} ({:+.1}%), down {lo:.0} / {mlo} ({:+.1}%), rms {rms:.0} lb",
        pct(hi, mhi),
        pct(lo, mlo)
    );
    assert!((pct(hi, mhi) + 23.6).abs() < 2.0, "up {hi}");
    assert!((pct(lo, mlo) - 12.1).abs() < 2.0, "down {lo}");
}

/// The measured elevator through ALDER's short-period model and tail load equation.
#[test]
fn elevator_pulse_at_mach_059() {
    let r = M059.model().response(&|t| interp(ELEVATOR, t), 2.0);
    let at = |t: f64| r[(t / STEP_S).round() as usize];
    let tail = |x: &Sample| M059.tail_load(x.dn, x.qdot_rad_s2);
    let (qlo, qhi) = extremes(r.iter().map(|x| x.qdot_rad_s2));
    let (nlo, _) = extremes(r.iter().map(|x| x.dn));
    let (llo, lhi) = extremes(r.iter().map(tail));
    let rms = |points: &[(f64, f64)], model: &dyn Fn(&Sample) -> f64| {
        (points
            .iter()
            .map(|p| (model(&at(p.0)) - p.1).powi(2))
            .sum::<f64>()
            / points.len() as f64)
            .sqrt()
    };
    // (quantity, ALDER, measured, difference obtained in percent)
    let rows = [
        ("qdot nose down", qlo, -1.0, 29.0),
        ("qdot nose up", qhi, 0.61, 37.0),
        ("dn", nlo, -1.205, 1.0),
        ("tail up", lhi, 1222.0, 0.7),
        ("tail down", llo, -622.0, 49.0),
    ];
    println!(
        "rms: dn {:.2} g, qdot {:.2} rad/s2, tail {:.0} lb",
        rms(DN, &|x| x.dn),
        rms(QDOT, &|x| x.qdot_rad_s2),
        rms(TAIL, &tail)
    );
    for (name, ours, measured, difference) in rows {
        println!(
            "{name}: {ours:.3} / {measured} ({:+.1}%)",
            pct(ours, measured)
        );
        assert!(
            (pct(ours, measured) - difference).abs() < 2.0,
            "{name}: {ours}"
        );
    }
}

/// Largest tail load of the first lobe and of the following lobe of opposite sign, each per g of the largest
/// load-factor increment, signed as figure 17 plots them (positive when the load of the first lobe is, or when
/// the second has the sense of the load factor).
fn peaks_per_g(m: &Mach, elevator: &dyn Fn(f64) -> f64, w1: f64) -> (f64, f64) {
    let end = (3.0 * std::f64::consts::PI / w1).max(3.0);
    let r = m.model().response(elevator, end);
    let l: Vec<f64> = r.iter().map(|x| m.tail_load(x.dn, x.qdot_rad_s2)).collect();
    let dn = r
        .iter()
        .fold(0.0_f64, |a, x| if x.dn.abs() > a.abs() { x.dn } else { a });
    let change = |from: usize, sign: f64| {
        (from..l.len())
            .find(|&k| l[k] * sign < 0.0)
            .unwrap_or(l.len())
    };
    let start = l.iter().position(|x| x.abs() > 1.0).expect("a load");
    let sign = l[start].signum();
    let first_end = change(start, sign);
    let second_end = change(first_end, -sign);
    let big = |s: &[f64]| {
        s.iter()
            .fold(0.0_f64, |a, &x| if x.abs() > a.abs() { x } else { a })
    };
    let first = big(&l[..first_end]);
    let second = big(&l[first_end..second_end]);
    (first.abs() / dn.abs(), second / dn)
}

/// Figure 16's measured pulse, stretched so that its first half-cycle lasts `pi / w1`.
fn measured_shape(w1: f64) -> impl Fn(f64) -> f64 {
    // It runs from 0.10 s to 0.59 s.
    let w0 = std::f64::consts::PI / 0.49;
    move |t| interp(ELEVATOR, 0.10 + t * w1 / w0)
}

struct Point {
    w1: f64,
    /// Measured (flight), lb per g.
    flight: f64,
    /// The report's computed curve at the same frequency, read off the line.
    report: f64,
    /// Difference of ALDER from the flight point obtained, percent.
    difference: f64,
}

const fn p(w1: f64, flight: f64, report: f64, difference: f64) -> Point {
    Point {
        w1,
        flight,
        report,
        difference,
    }
}

/// Figure 17: peak aerodynamic tail load per g against elevator control frequency.
#[test]
fn peak_tail_load_per_g_against_control_frequency() {
    #[rustfmt::skip]
    let first: [(&Mach, &[Point]); 3] = [
        (&M059, &[p(7.2, 800.0, 1130.0, 43.0), p(7.4, 1035.0, 1165.0, 14.0)]),
        (&M085, &[p(7.5, 715.0, 790.0, 3.0), p(9.3, 1055.0, 1015.0, -12.0), p(10.1, 1060.0, 1130.0, -5.0)]),
        (&M100, &[p(3.7, 535.0, 595.0, 23.0), p(5.4, 690.0, 740.0, 15.0)]),
    ];
    #[rustfmt::skip]
    let second: [(&Mach, &[Point]); 3] = [
        (&M059, &[p(7.2, 505.0, 745.0, 51.0), p(7.4, 520.0, 745.0, 47.0)]),
        (&M085, &[p(3.7, 315.0, 485.0, 98.0), p(4.3, 415.0, 540.0, 67.0), p(5.7, 500.0, 645.0, 59.0),
            p(5.8, 420.0, 645.0, 91.0), p(7.5, 570.0, 710.0, 47.0), p(9.3, 625.0, 700.0, 37.0),
            p(10.1, 500.0, 660.0, 71.0)]),
        (&M100, &[p(3.7, 225.0, -45.0, -43.0), p(5.4, 270.0, 170.0, 79.0)]),
    ];
    for (peak, table) in [("first", first), ("second", second)] {
        for (m, points) in table {
            for x in points {
                let shape = measured_shape(x.w1);
                let (a, b) = peaks_per_g(m, &shape, x.w1);
                let ours = if peak == "first" { a } else { b };
                let half = |t: f64| {
                    if x.w1 * t < std::f64::consts::PI {
                        (x.w1 * t).sin()
                    } else {
                        0.0
                    }
                };
                let (c, d) = peaks_per_g(m, &half, x.w1);
                println!(
                    "M {} w1 {} {peak}: flight {} report {} ALDER {ours:.0} ({:+.0}%) half sine {:.0} ({:+.0}%)",
                    m.mach,
                    x.w1,
                    x.flight,
                    x.report,
                    pct(ours, x.flight),
                    if peak == "first" { c } else { d },
                    pct(if peak == "first" { c } else { d }, x.flight),
                );
                assert!(
                    (pct(ours, x.flight) - x.difference).abs() < 2.0,
                    "M {} w1 {} {peak}: {ours}",
                    m.mach,
                    x.w1
                );
            }
        }
    }
}
