//! Continuous turbulence response against NACA Report 1272. See `docs/src/validation/gust.md`.
//!
//! Source: H. Press, M. T. Meadows and I. Hadlock, NACA Report 1272 (1956; NTRS 19930091002),
//! figure 7 (printed p. 14) with equations (21) and (22) (printed p. 13): rms gust response factor of
//! a rigid airplane free to move vertically only, with unsteady lift (Y. C. Fung), against the mass
//! parameter `K = 4 W / (g pi rho S c)` and `s = c / L`. The turbulence spectrum is
//! `L/pi (1 + 3 W^2 L^2) / (1 + W^2 L^2)^2` (Dryden), not the von Karman spectrum of 25.341(b), so
//! the test integrates ALDER's own frequency response against that spectrum.
//!
//! ALDER is 3 to 9 percent above the figure. `rigid_heave` below is the same airplane in closed form,
//! so that the lift functions can be swapped: with ALDER's it reproduces ALDER, and with the older,
//! simpler pair it reproduces the figure.
use alder_core::gustdyn::{build, response, DynInputs, PitchTail, Planform, STRIPS};
use alder_core::turbulence::a_bar;
use std::f64::consts::PI;

const G0: f64 = 9.80665;
const RHO: f64 = 1.225;
const V: f64 = 150.0;
const CHORD: f64 = 3.0;
const AREA: f64 = 60.0;

/// Rectangular rigid wing with the two-dimensional slope `2 pi`, so that `K = 4 m / (pi rho S c)`.
fn heave(k: f64) -> DynInputs {
    DynInputs {
        pitch: None,
        mass_kg: k * PI * RHO * AREA * CHORD / 4.0,
        planform: Planform {
            area_m2: AREA,
            span_m: AREA / CHORD,
            taper: 1.0,
        },
        a_per_rad: 2.0 * PI,
        rho_kgm3: RHO,
        v_tas_ms: V,
        wing_mass_per_strip_kg: None,
        modes: Vec::new(),
        unsteady: true,
        strip_x_m: None,
        downwash_lag: false,
        nacelle: None,
        torsion: None,
    }
}

/// ALDER's `sqrt(I / pi)` equivalent: `A_bar (1 + K)/K / (rho V S a / (2 W))`; the factor
/// `(1 + K)/K` is the apparent mass that equation (21) has and figure 7 leaves out (equation (22)).
fn factor(k: f64, s: f64) -> f64 {
    let inp = heave(k);
    let model = build(&inp);
    let l = CHORD / s;
    let (lo, hi, n) = (1e-7_f64, 100.0_f64, 3000);
    let mut sum = 0.0;
    let mut prev: Option<(f64, f64)> = None;
    for i in 0..=n {
        // reduced frequency in radians per semichord, log spaced; Omega = omega / V in rad/m
        let omega_m = lo * (hi / lo).powf(f64::from(i) / f64::from(n)) / (0.5 * CHORD);
        let (re, im) = response(&model, omega_m * V)[0];
        let x = omega_m * l;
        let phi = l / PI * (1.0 + 3.0 * x * x) / (1.0 + x * x).powi(2);
        let f = (re * re + im * im) * phi;
        if let Some((o0, f0)) = prev {
            sum += 0.5 * (f0 + f) * (omega_m - o0);
        }
        prev = Some((omega_m, f));
    }
    let per_g = RHO * V * AREA * inp.a_per_rad / (2.0 * inp.mass_kg * G0);
    sum.sqrt() / per_g * (1.0 + k) / k
}

type C = (f64, f64);

fn div(a: C, b: C) -> C {
    let d = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
}

/// `1 - sum a_i ik/(ik + b_i)`: the frequency response of a two-exponential indicial function.
fn indicial(k: f64, terms: [(f64, f64); 2]) -> C {
    terms.iter().fold((1.0, 0.0), |acc, &(a, b)| {
        let (re, im) = div((0.0, a * k), (b, k));
        (acc.0 - re, acc.1 - im)
    })
}

#[derive(Clone, Copy)]
enum Lift {
    /// ALDER: R. T. Jones' Kussner function for the gust and Wagner function for the airplane's motion.
    Jones,
    /// `|gust lift|^2 = 1/(1 + 2 pi k)` (Liepmann; NACA Report 1181 equation 49) and no wake lag on
    /// the airplane's own motion.
    Liepmann,
}

/// `sqrt(I(K, s) / pi)` of equation (21): the integral over the reduced frequency `k` (semichords) of
/// the normalised Dryden spectrum times `|gust lift|^2 / |1 - 2 i C / (k (1 + K))|^2`, where `C` is
/// the lift response to the airplane's own motion.
fn rigid_heave(k_mass: f64, s: f64, lift: Lift) -> f64 {
    let (lo, hi, n) = (1e-7_f64, 300.0_f64, 6000);
    let mut sum = 0.0;
    let mut prev: Option<(f64, f64)> = None;
    for i in 0..=n {
        let k = lo * (hi / lo).powf(f64::from(i) / f64::from(n));
        let (gust_sq, c) = match lift {
            Lift::Jones => {
                let (re, im) = indicial(k, [(0.5, 0.13), (0.5, 1.0)]);
                (
                    re * re + im * im,
                    indicial(k, [(0.165, 0.0455), (0.335, 0.3)]),
                )
            }
            Lift::Liepmann => (1.0 / (1.0 + 2.0 * PI * k), (1.0, 0.0)),
        };
        let g = 2.0 / (k * (1.0 + k_mass));
        // 1 - i g C
        let (re, im) = (1.0 + g * c.1, -g * c.0);
        let x = 2.0 * k / s;
        let phi = 2.0 / (PI * s) * (1.0 + 3.0 * x * x) / (1.0 + x * x).powi(2);
        let f = gust_sq / (re * re + im * im) * phi;
        if let Some((k0, f0)) = prev {
            sum += 0.5 * (f0 + f) * (k - k0);
        }
        prev = Some((k, f));
    }
    sum.sqrt()
}

const KAPPA: [f64; 4] = [225.0, 425.0, 625.0, 975.0];
/// Figure 7: DIGITISED from the page image, about +/-0.006. One row per `s = c/L`.
const FIG7: [(f64, [f64; 4]); 4] = [
    (0.002, [0.365, 0.4725, 0.546, 0.641]),
    (0.004, [0.464, 0.603, 0.675, 0.752]),
    (0.006, [0.539, 0.675, 0.738, 0.805]),
    (0.01, [0.637, 0.750, 0.799, 0.845]),
];

#[test]
fn rms_response_factor_is_3_to_9_percent_above_report_1272_figure_7() {
    for (s, row) in FIG7 {
        for (k, reference) in KAPPA.into_iter().zip(row) {
            let got = factor(k, s);
            let d = got / reference - 1.0;
            println!(
                "s {s} K {k}: figure 7 {reference:.3}, ALDER {got:.4} ({:+.1} %)",
                100.0 * d
            );
            // Observed +3.0 % to +8.9 %; the largest at the steep left end of the curves. Explained
            // by the lift functions: see the two tests below.
            assert!(d > 0.02 && d < 0.095, "s {s} K {k}: {got} vs {reference}");
        }
    }
}

/// ALDER's state-space model against the closed form with the same lift functions.
#[test]
fn state_space_model_matches_the_closed_form() {
    for (s, _) in FIG7 {
        for k in KAPPA {
            let d = factor(k, s) / rigid_heave(k, s, Lift::Jones) - 1.0;
            assert!(d.abs() < 0.002, "s {s} K {k}: {d}");
        }
    }
}

/// The report does not say which lift functions Fung used. These two simpler ones reproduce the
/// figure within its reading accuracy, which accounts for ALDER's higher values.
#[test]
fn older_lift_functions_reproduce_report_1272_figure_7() {
    let mut mean = 0.0;
    for (s, row) in FIG7 {
        for (k, reference) in KAPPA.into_iter().zip(row) {
            let got = rigid_heave(k, s, Lift::Liepmann);
            let d = got / reference - 1.0;
            println!(
                "s {s} K {k}: figure 7 {reference:.3}, older functions {got:.4} ({:+.1} %)",
                100.0 * d
            );
            assert!(d.abs() < 0.025, "s {s} K {k}: {got} vs {reference}");
            mean += d / 16.0;
        }
    }
    assert!(mean.abs() < 0.006, "{mean}");
}

#[test]
fn continuous_turbulence_includes_the_downwash_lag() {
    // Not a validation: it pins down that the delayed downwash of the indicial model is also in the
    // frequency response that `alder turbulence` integrates.
    let mut inp = heave(100.0);
    inp.pitch = Some(PitchTail {
        iyy_kgm2: inp.mass_kg * 25.0,
        wing_arm_m: vec![0.0; STRIPS],
        wing_ac_arm_m: 0.0,
        tail: Planform {
            area_m2: 15.0,
            span_m: 8.0,
            taper: 1.0,
        },
        tail_root_le_arm_m: 14.0,
        tail_sweep_le_rad: 0.0,
        tail_a_per_rad: 4.0,
        downwash_gradient: 0.4,
        body: None,
    });
    let without = a_bar(&build(&inp), V);
    inp.downwash_lag = true;
    let model = build(&inp);
    let with = a_bar(&model, V);
    let i = model
        .outputs
        .iter()
        .position(|o| o.name == "tail_load")
        .unwrap();
    assert!(
        (with[i] / without[i] - 1.0).abs() > 0.005,
        "{} {}",
        with[i],
        without[i]
    );
}
