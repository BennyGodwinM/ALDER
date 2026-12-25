//! Downwash lag against the unsteady wing and tail calculation of R. T. Jones and L. F. Fehlner,
//! "Transient effects of the wing wake on the horizontal tail", NACA TN 771, August 1940
//! (<https://ntrs.nasa.gov/citations/19930081625>). It is a calculation, not a measurement.
//!
//! See `docs/src/validation/downwash.md`.

use alder_core::gustdyn::{
    build_general, response, ExtraWash, GenCoord, GenGroup, GenInputs, GenOutKind, GenOutput,
    GenStrip, WAGNER,
};

// The example of TN 771 (p. 5, figure 1), lengths in wing half chords: wing aspect ratio 6, tail aspect
// ratio 3, tail chord 1, wing trailing edge to tail leading edge 5.54. The half chord is 1 m here.
const HALF_CHORD: f64 = 1.0;
const TAIL_CHORD: f64 = 1.0;
/// Wing quarter chord to tail quarter chord (ALDER's tail length): 1.5 + 5.54 + 0.25.
const ARM: f64 = 7.29;
const V: f64 = 100.0;

/// Tail lift per downwash at the wing, in ALDER: `(re, im)` at reduced frequency `n = omega c / (2 V)`.
/// One coordinate is shaken by a gust on a quasi-steady surface; an unsteady surface that does not move
/// takes only the downwash made by that coordinate's velocity, delayed by `ARM / V`, as the tail of
/// `alder gust` with `[longitudinal]` does.
fn alder_lift_per_wash(n: f64) -> (f64, f64) {
    let omega = n * V / HALF_CHORD;
    let strip = |shape: f64, chord: f64| GenStrip {
        width_m: 1.0,
        chord_m: chord,
        shape: vec![shape],
        wash_shape: None,
        angle: vec![0.0],
        mass_kg: 0.0,
        torsion: None,
    };
    let model = build_general(&GenInputs {
        rho_kgm3: 1.225,
        v_tas_ms: V,
        coords: vec![GenCoord {
            mass: 1000.0,
            freq_hz: 1.0,
            zeta: 0.5,
        }],
        groups: vec![
            GenGroup {
                a_per_rad: 5.0,
                gust_gain: 1.0,
                delay_s: 0.0,
                unsteady: false,
                strips: vec![strip(1.0, 2.0)],
                extra_wash: None,
            },
            GenGroup {
                a_per_rad: 4.0,
                gust_gain: 0.0,
                delay_s: 0.0,
                unsteady: true,
                strips: vec![strip(0.0, TAIL_CHORD)],
                extra_wash: Some(ExtraWash {
                    gain: 1.0,
                    delay_s: ARM / V,
                    src_q: vec![0.0],
                    src_qd: vec![1.0],
                }),
            },
        ],
        outputs: vec![
            GenOutput {
                name: "acceleration",
                unit: "m/s2",
                kind: GenOutKind::CoordAcc {
                    coord: 0,
                    scale: 1.0,
                },
            },
            GenOutput {
                name: "tail",
                unit: "N",
                kind: GenOutKind::Strips {
                    group: 1,
                    lift_w: vec![1.0],
                    mass_w: vec![0.0],
                },
            },
        ],
    });
    let h = response(&model, omega);
    // velocity = acceleration / (i omega)
    let (vr, vi) = (h[0].1 / omega, -h[0].0 / omega);
    let d = vr * vr + vi * vi;
    let (fr, fi) = h[1];
    ((fr * vr + fi * vi) / d, (fi * vr - fr * vi) / d)
}

/// Amplitude over its value at low frequency, and the effective delay in half chords (phase lag / n).
fn amplitude_and_delay(h: (f64, f64), steady: (f64, f64), n: f64) -> (f64, f64) {
    let d = steady.0 * steady.0 + steady.1 * steady.1;
    let re = (h.0 * steady.0 + h.1 * steady.1) / d;
    let im = (h.1 * steady.0 - h.0 * steady.1) / d;
    (re.hypot(im), -im.atan2(re) / n)
}

/// TN 771 equation (12): tail lift from the wing's wake per radian of wing angle of attack,
/// `0.30 - 2.20 exp(-7.14 i n)`, for n below 0.35. It includes the growth of the wing's circulation and of
/// the tail's lift.
fn tn771(n: f64) -> (f64, f64) {
    (0.30 - 2.20 * (7.14 * n).cos(), 2.20 * (7.14 * n).sin())
}

/// What ALDER should be doing: the delay `ARM / V` and then the two-dimensional Wagner lag on the tail.
fn delay_and_wagner(n: f64) -> (f64, f64) {
    // s = i n in wing half chords; the tail's Wagner function runs in tail semichords
    let k = n * 0.5 * TAIL_CHORD / HALF_CHORD;
    let (mut re, mut im) = (1.0, 0.0);
    for (a, b) in WAGNER {
        re -= a * k * k / (k * k + b * b);
        im -= a * k * b / (k * k + b * b);
    }
    // the second order Pade delay of the model: amplitude one, phase -2 atan((x / 2) / (1 - x^2 / 12))
    let x = n * ARM;
    let (s, c) = (-2.0 * (0.5 * x).atan2(1.0 - x * x / 12.0)).sin_cos();
    (re * c - im * s, re * s + im * c)
}

#[test]
fn downwash_lag_against_tn_771() {
    let low = 1e-4;
    let steady = alder_lift_per_wash(low);
    // n, ALDER (amplitude, delay), TN 771 (amplitude, delay)
    let table = [
        (0.02, (0.99, 9.6), (1.00, 8.3)),
        (0.05, (0.96, 9.3), (1.01, 8.2)),
        (0.10, (0.91, 8.8), (1.04, 8.1)),
        (0.20, (0.85, 8.2), (1.15, 7.8)),
        (0.35, (0.78, 7.7), (1.29, 7.4)),
    ];
    for (n, (aa, ad), (ra, rd)) in table {
        let (amp, delay) = amplitude_and_delay(alder_lift_per_wash(n), steady, n);
        let (amp_r, delay_r) = amplitude_and_delay(tn771(n), tn771(0.0), n);
        println!("|{n}|{amp_r:.2}|{amp:.2}|{delay_r:.2}|{delay:.2}|{ARM}|");
        assert!((amp - aa).abs() < 0.006, "{n}: {amp}");
        assert!((delay - ad).abs() < 0.06, "{n}: {delay}");
        assert!((amp_r - ra).abs() < 0.006, "{n}: {amp_r}");
        assert!((delay_r - rd).abs() < 0.06, "{n}: {delay_r}");
        // The model is the Pade delay followed by the tail's Wagner lag, and nothing else.
        let (amp_c, delay_c) = amplitude_and_delay(delay_and_wagner(n), delay_and_wagner(low), n);
        assert!((amp / amp_c - 1.0).abs() < 1e-6, "{n}: {amp} {amp_c}");
        assert!(
            (delay / delay_c - 1.0).abs() < 3e-3,
            "{n}: {delay} {delay_c}"
        );
    }
}
