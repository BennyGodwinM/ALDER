//! Validation of the discrete-gust model against gust-tunnel tests of free-flying models. Summary and limits:
//! `docs/src/validation/gust_tunnel.md`.
//!
//! * Pierce, *Tests of a 45 degree sweptback-wing model in the Langley gust tunnel*, NACA TN 1528, 1948
//!   (NTRS 19930082210): table I (models), table II (measured and calculated load factor), figure 7 (the gust).
//! * NACA TN 1976, *Summary of information relating to gust loads on airplanes* (NTRS 19930083192): table XI
//!   (models), table XII (calculated) and figure 35 (measured), a tailed model at three CG positions.
//!
//! Table values were read from the page images. The measured points of TN 1976 figure 35 are **digitised**
//! (about +/-0.03 g).

use alder_core::gustdyn::{
    build, respond, respond_history, DynInputs, Model, PitchTail, Planform, STRIPS,
};

const FT: f64 = 0.3048;
const LB_MASS: f64 = 0.453_592_37;
const SLUG_FT2: f64 = 1.355_817_948;
const G: f64 = 9.80665;
const RHO: f64 = 1.225;

/// Indicial functions `1 - sum A exp(-b s)`, `s` in semichords.
struct Lift {
    wagner: &'static [(f64, f64)],
    kuessner: &'static [(f64, f64)],
}

/// R. T. Jones, two-dimensional flow: what ALDER uses.
const TWO_D: Lift = Lift {
    wagner: &[(0.165, 0.0455), (0.335, 0.3)],
    kuessner: &[(0.5, 0.13), (0.5, 1.0)],
};
/// R. T. Jones, elliptic wing of aspect ratio 6 (NACA Report 681), as tabulated in Bisplinghoff, Ashley and
/// Halfman, *Aeroelasticity*. ALDER does not offer these.
const ASPECT_6: Lift = Lift {
    wagner: &[(0.361, 0.381)],
    kuessner: &[(0.448, 0.29), (0.272, 0.725), (0.193, 3.0)],
};

/// A rigid model: weight (lb), wing area (ft2), span (ft), taper, mean aerodynamic chord (ft), lift slope per
/// radian, forward speed (mph) and gust velocity (ft/s).
#[derive(Clone, Copy)]
struct Craft {
    w: f64,
    s: f64,
    b: f64,
    taper: f64,
    chord: f64,
    a: f64,
    v_mph: f64,
    u: f64,
}

/// TN 1528 table I: the straight-wing model (measured lift slope) and the 45 degree swept one without
/// fuselage (the report's "cosine law" slope, which agreed best with its tests).
const STRAIGHT: Craft = Craft {
    w: 9.875,
    s: 6.0,
    b: 6.0,
    taper: 0.5,
    chord: 1.037,
    a: 4.41,
    v_mph: 60.0,
    u: 10.0,
};
const SWEPT: Craft = Craft {
    w: 9.25,
    s: 6.05,
    b: 4.25,
    taper: 0.5,
    chord: 1.4777,
    a: 3.12,
    v_mph: 60.0,
    u: 10.0,
};
/// Tangent of the quarter-chord sweep of the swept model (half-chord line at 45 degrees).
const SWEPT_TAN_QC: f64 = 1.111;

/// TN 1976 table XI: the conventional "stability" model (flight condition of the report's calculation).
const TAILED: Craft = Craft {
    w: 1.27,
    s: 1.373,
    b: 2.746,
    taper: 1.0,
    chord: 0.5,
    a: 4.30,
    v_mph: 40.0,
    u: 6.0,
};

impl Craft {
    fn v(&self) -> f64 {
        self.v_mph * 5280.0 / 3600.0 * FT
    }
    fn mass(&self) -> f64 {
        self.w * LB_MASS
    }
    /// Quasi-steady load factor increment.
    fn quasi_steady(&self) -> f64 {
        RHO * self.a * self.s * FT * FT * self.v() * self.u * FT / (2.0 * self.mass() * G)
    }
    fn inputs(&self, pitch: Option<PitchTail>, strip_x_m: Option<Vec<f64>>) -> DynInputs {
        DynInputs {
            torsion: None,
            nacelle: None,
            strip_x_m,
            downwash_lag: pitch.is_some(),
            pitch,
            mass_kg: self.mass(),
            planform: Planform {
                area_m2: self.s * FT * FT,
                span_m: self.b * FT,
                taper: self.taper,
            },
            a_per_rad: self.a,
            rho_kgm3: RHO,
            v_tas_ms: self.v(),
            wing_mass_per_strip_kg: None,
            modes: vec![],
            unsteady: true,
        }
    }
}

/// Peak load factor of ALDER's model in a flat-topped gust that rises linearly over `h` chords (0: sharp
/// edged). ALDER takes only 1-cosine gusts; equal short ones started one half length apart add up to a step
/// (rise 0.02 ft), and the mean of the step response over the rise gives the ramp, both by linearity.
fn ramp_peak(c: &Craft, m: &Model, h: f64) -> f64 {
    const RISE: usize = 8;
    let v = c.v();
    let h_ft = 0.01;
    let dt = h_ft * FT / v / RISE as f64;
    let (step, mut y) = respond_history(m, c.u * FT, v, h_ft, (dt, (0.8 / dt).ceil() * dt));
    assert!((step / dt - 1.0).abs() < 1e-6);
    let s = &mut y[0];
    for k in RISE..s.len() {
        s[k] += s[k - RISE];
    }
    let width = ((h * c.chord * FT / v) / step).round().max(1.0) as usize;
    let (mut sum, mut best) = (0.0, f64::MIN);
    for k in 0..s.len() {
        sum += s[k];
        if k >= width {
            sum -= s[k - width];
        }
        best = f64::max(best, sum / width as f64);
    }
    best
}

#[derive(Clone, Copy)]
enum Gust {
    /// Linear rise over this many chords, then constant; 0: sharp edged.
    Ramp(f64),
    /// 25.341 shape, this many chords to the peak.
    OneMinusCosine(f64),
}

/// Heave of the rigid airplane with chosen indicial functions, solved here independently of ALDER: peak load
/// factor increment. Apparent mass included, as ALDER does.
fn heave(c: &Craft, f: &Lift, gust: Gust) -> f64 {
    use std::f64::consts::PI;
    let (v, u0) = (c.v(), c.u * FT);
    let chord = c.chord * FT;
    let area = c.s * FT * FT;
    let k = 0.5 * RHO * v * area * c.a;
    let apparent = RHO * PI / 4.0 * chord * area;
    let m = c.mass() + apparent;
    let t_chord = chord / v;
    // Gust velocity and its rate at time t > 0.
    let u = |t: f64| match gust {
        Gust::Ramp(h) if h > 0.0 => u0 * (t / (h * t_chord)).min(1.0),
        Gust::Ramp(_) => u0,
        Gust::OneMinusCosine(h) if t < 2.0 * h * t_chord => {
            0.5 * u0 * (1.0 - (PI * t / (h * t_chord)).cos())
        }
        Gust::OneMinusCosine(_) => 0.0,
    };
    let du = |t: f64| match gust {
        Gust::Ramp(h) if h > 0.0 && t < h * t_chord => u0 / (h * t_chord),
        Gust::OneMinusCosine(h) if t < 2.0 * h * t_chord => {
            0.5 * u0 * PI / (h * t_chord) * (PI * t / (h * t_chord)).sin()
        }
        _ => 0.0,
    };
    // State: plunge velocity w, a lag state of w per Wagner term, a lag state of u per Kuessner term.
    let nw = f.wagner.len();
    let rate = |b: f64| b * 2.0 / t_chord;
    let deriv = |t: f64, x: &[f64]| -> (Vec<f64>, f64) {
        let mut lift = u(t) - x[0];
        for (j, a) in f.wagner.iter().enumerate() {
            lift += a.0 * x[1 + j];
        }
        for (j, a) in f.kuessner.iter().enumerate() {
            lift -= a.0 * x[1 + nw + j];
        }
        let acc = k * lift / m;
        let mut d = vec![acc];
        d.extend(
            f.wagner
                .iter()
                .enumerate()
                .map(|(j, a)| acc - rate(a.1) * x[1 + j]),
        );
        d.extend(
            f.kuessner
                .iter()
                .enumerate()
                .map(|(j, a)| du(t) - rate(a.1) * x[1 + nw + j]),
        );
        (d, acc)
    };
    let mut x = vec![0.0; 1 + nw + f.kuessner.len()];
    // A sharp edge is a step in u at t = 0: its lag states start at the step.
    for y in x.iter_mut().skip(1 + nw) {
        *y = u(0.0);
    }
    let h = t_chord / 400.0;
    let steps = (80.0 * 400.0) as usize;
    let mut best = f64::MIN;
    for i in 0..steps {
        let t = i as f64 * h;
        let add = |d: &[f64], s: f64| x.iter().zip(d).map(|(x, d)| x + s * d).collect::<Vec<_>>();
        let (k1, acc) = deriv(t, &x);
        let (k2, _) = deriv(t + 0.5 * h, &add(&k1, 0.5 * h));
        let (k3, _) = deriv(t + 0.5 * h, &add(&k2, 0.5 * h));
        let (k4, _) = deriv(t + h, &add(&k3, h));
        best = best.max(acc);
        for j in 0..x.len() {
            x[j] += h / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
        }
    }
    best / G
}

fn pct(value: f64, reference: f64) -> f64 {
    100.0 * (value - reference) / reference
}

/// TN 1528 table II: the measured peak load factor "reduced to zero pitch" (the report's approximate
/// correction), sharp-edged gust and 9 chords of gradient distance (the latter built up from the former).
#[test]
fn tn_1528_load_factor_of_straight_and_swept_models() {
    // strips of the swept wing for the penetration delay, as `alder gust` does
    let strip_x: Vec<f64> = (0..STRIPS)
        .map(|k| (k as f64 + 0.5) / STRIPS as f64 * 0.5 * SWEPT.b * FT * SWEPT_TAN_QC)
        .collect();
    let straight = build(&STRAIGHT.inputs(None, None));
    let swept = build(&SWEPT.inputs(None, Some(strip_x)));
    // (model, ALDER, craft, h, measured, ALDER's difference percent, aspect-6 difference percent)
    let cases = [
        ("straight", &straight, &STRAIGHT, 0.0, 2.03, -11.8, 0.7),
        ("straight", &straight, &STRAIGHT, 9.0, 1.67, -3.3, 1.2),
        ("swept", &swept, &SWEPT, 0.0, 1.34, -1.4, f64::NAN),
        ("swept", &swept, &SWEPT, 9.0, 1.03, 14.2, f64::NAN),
    ];
    let at_once = build(&SWEPT.inputs(None, None));
    for h in [0.0, 9.0] {
        let (with, without) = (ramp_peak(&SWEPT, &swept, h), ramp_peak(&SWEPT, &at_once, h));
        println!("swept H {h}: with penetration delay {with:.3}, without {without:.3}");
    }
    for (name, model, c, h, measured, ours_pct, six_pct) in cases {
        let ours = ramp_peak(c, model, h);
        let two = heave(c, &TWO_D, Gust::Ramp(h));
        let six = heave(c, &ASPECT_6, Gust::Ramp(h));
        println!(
            "{name} H {h}: measured {measured} ALDER {ours:.2} ({:+.1}%), 2-D functions {two:.2}, aspect 6 {six:.2} ({:+.1}%), quasi-steady {:.2}",
            pct(ours, measured),
            pct(six, measured),
            c.quasi_steady(),
        );
        assert!(
            (pct(ours, measured) - ours_pct).abs() < 1.5,
            "{name} {h}: {ours}"
        );
        if six_pct.is_finite() {
            // the straight model: ALDER is the two-dimensional solution, aspect 6 matches the test
            assert!(pct(ours, two).abs() < 1.0, "{name} {h}: {ours} {two}");
            assert!(
                (pct(six, measured) - six_pct).abs() < 1.5,
                "{name} {h}: {six}"
            );
        }
    }
}

/// What the two-dimensional functions cost at the gradient distance that gives the largest load, as the
/// 25.341 search finds it: aspect-ratio-6 functions against ALDER's, 1-cosine gusts of 2.5 to 30 chords.
#[test]
fn largest_tuned_gust_load_with_aspect_ratio_6_functions() {
    // (mass ratio 2 W / (rho c a g S), aspect 6 above ALDER, percent)
    for (mu, above) in [(10.0, 13.2), (20.0, 10.9), (50.0, 7.4)] {
        let mut c = STRAIGHT;
        c.w = mu * RHO * c.chord * FT * c.a * c.s * FT * FT / 2.0 / LB_MASS;
        let peak = |f: &Lift| {
            (5..=60)
                .map(|k| heave(&c, f, Gust::OneMinusCosine(0.5 * k as f64)))
                .fold(f64::MIN, f64::max)
        };
        let (two, six) = (peak(&TWO_D), peak(&ASPECT_6));
        // ALDER itself at 8 chords is the two-dimensional solution
        let m = build(&c.inputs(None, None));
        let h_ft = 8.0 * c.chord;
        let ours = respond(&m, c.u * FT, c.v(), h_ft).max[0];
        let independent = heave(&c, &TWO_D, Gust::OneMinusCosine(8.0));
        println!(
            "mu {mu}: ALDER at 8 chords {ours:.3} / {independent:.3} g; largest: 2-D {two:.3}, aspect 6 {six:.3} ({:+.1}%)",
            pct(six, two)
        );
        assert!(pct(ours, independent).abs() < 0.5, "mu {mu}");
        assert!(
            (pct(six, two) - above).abs() < 1.0,
            "mu {mu}: {}",
            pct(six, two)
        );
    }
}

/// The tailed model of TN 1976 at a CG (fraction of chord) with its smallest tail (0.199 ft2, tail length
/// 0.91 ft, stabiliser chord 0.318 ft). The report does not print the tail lift slope or the downwash; 3.5 per
/// radian and 0.5 are assumed (they fit its neutral points).
// the stabiliser chord of the report, 0.318 ft, is not 1/pi
#[allow(clippy::approx_constant)]
fn tailed(cg: f64, tail_a: f64, downwash: f64) -> Model {
    let aft = (0.25 - cg) * TAILED.chord;
    let (area, chord, length): (f64, f64, f64) = (0.199, 0.318, 0.91);
    build(&TAILED.inputs(
        Some(PitchTail {
            iyy_kgm2: 0.0103 * SLUG_FT2,
            wing_arm_m: vec![aft * FT; STRIPS],
            wing_ac_arm_m: aft * FT,
            tail: Planform {
                area_m2: area * FT * FT,
                span_m: area / chord * FT,
                taper: 1.0,
            },
            tail_root_le_arm_m: (length + aft - 0.25 * chord) * FT,
            tail_sweep_le_rad: 0.0,
            tail_a_per_rad: tail_a,
            downwash_gradient: downwash,
            body: None,
        }),
        None,
    ))
}

/// How the CG position (the static margin, which a fuselage pitching moment also changes) moves the peak load
/// factor: ALDER against the gust-tunnel measurement.
#[test]
fn static_margin_effect_of_tn_1976() {
    // (gradient distance in chords, measured at 17.5, 25 and 30 percent, digitised from figure 35)
    let measured = [
        (0.0, [1.64, 1.71, 1.68]),
        (8.0, [1.37, 1.39, 1.59]),
        (16.0, [1.13, 1.105, 1.505]),
    ];
    // ALDER's change from 17.5 to 30 percent, obtained, percent
    let obtained = [4.8, 11.9, 36.4];
    for ((h, test), change) in measured.into_iter().zip(obtained) {
        let ours = [0.175, 0.25, 0.30].map(|cg| ramp_peak(&TAILED, &tailed(cg, 3.5, 0.5), h));
        println!(
            "H {h}: measured {test:?} ({:+.0}%), ALDER [{:.2}, {:.2}, {:.2}] ({:+.0}%), level {:+.0}% to {:+.0}%",
            pct(test[2], test[0]),
            ours[0],
            ours[1],
            ours[2],
            pct(ours[2], ours[0]),
            pct(ours[0], test[0]),
            pct(ours[2], test[2]),
        );
        assert!(
            (pct(ours[2], ours[0]) - change).abs() < 1.5,
            "H {h}: {ours:?}"
        );
        // the assumed tail data hardly matter
        for (a, e) in [(3.0, 0.45), (4.3, 0.55)] {
            for (i, cg) in [0.175, 0.25, 0.30].into_iter().enumerate() {
                let other = ramp_peak(&TAILED, &tailed(cg, a, e), h);
                assert!(
                    (other - ours[i]).abs() < 0.02,
                    "{a} {e}: {other} {}",
                    ours[i]
                );
            }
        }
    }
}
