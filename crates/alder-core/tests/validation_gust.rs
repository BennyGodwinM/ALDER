//! Discrete gust and downwash lag against published reports. See `docs/src/validation/gust.md`.
//!
//! Sources (public, read from the page images):
//! * NACA TN 2964, K. G. Pratt, "A revised formula for the calculation of gust loads", 1953
//!   (NTRS 19930084025). Rigid airplane, heave only, unsteady lift, 1-cosine gust of gradient
//!   distance 12.5 chords. Printed p. 7 (lift functions), figure 1 (histories), figure 2 (Kg).
//!   The same curve is the basis of NACA Report 1206.
//! * NASA/CR-1999-209547, V. Klein, unsteady wing-tail aerodynamic model, 1999
//!   (NTRS 19990100653), printed p. 10, equation (29): the Cowley-Glauert lag in downwash
//!   `G(ik) = epsilon e^{-ikL/l}`.
use alder_core::gustdyn::{
    build, build_general, respond, respond_history, response, time_grid, DynInputs, ExtraWash,
    GenCoord, GenGroup, GenInputs, GenOutKind, GenOutput, GenStrip, PitchTail, Planform,
};

const G0: f64 = 9.80665;
const RHO: f64 = 1.225;
const V: f64 = 150.0;
const CHORD: f64 = 3.0;
const AREA: f64 = 60.0;

/// Rectangular rigid wing, heave only, mass chosen for the mass ratio `mu = 2 m / (a rho c S)`
/// (TN 2964 equation (4)). `a` is not fixed by TN 2964 (its lift functions are normalised); it enters
/// ALDER only through the apparent mass `pi/(2 mu a)` of the airplane mass. 5.0 per rad is assumed.
fn heave(mu: f64, a: f64) -> DynInputs {
    DynInputs {
        pitch: None,
        mass_kg: mu * a * RHO * CHORD * AREA / 2.0,
        planform: Planform {
            area_m2: AREA,
            span_m: AREA / CHORD,
            taper: 1.0,
        },
        a_per_rad: a,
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

/// Peak `dn / dn_s` (`dn_s = a rho S V U / (2 W)`, TN 2964 equation (3)) and the penetration distance
/// in chords at which it occurs.
fn kg_alder(mu: f64, a: f64) -> (f64, f64) {
    let inp = heave(mu, a);
    let model = build(&inp);
    // ALDER takes the gradient distance in feet.
    let h_ft = 12.5 * CHORD / 0.3048;
    let dns = a * RHO * AREA * V / (2.0 * inp.mass_kg * G0);
    let peak = respond(&model, 1.0, V, h_ft).max[0];
    let (dt, y) = respond_history(&model, 1.0, V, h_ft, time_grid(&model, V, h_ft));
    let k = (0..y[0].len())
        .max_by(|&i, &j| y[0][i].total_cmp(&y[0][j]))
        .unwrap();
    (peak / dns, (k + 1) as f64 * dt * V / CHORD)
}

/// TN 2964 figure 2, `Kg` against mass ratio: DIGITISED from the page image (reading uncertainty
/// about +/-0.007; figure 1 of the same note gives 0.317, 0.705 and 0.838 at 3, 20 and 100).
const TN2964_FIG2: [(f64, f64); 7] = [
    (3.0, 0.315),
    (5.0, 0.426),
    (10.0, 0.584),
    (20.0, 0.699),
    (30.0, 0.753),
    (50.0, 0.805),
    (100.0, 0.840),
];

#[test]
fn alleviation_factor_matches_tn_2964_figure_2() {
    for (mu, reference) in TN2964_FIG2 {
        let (kg, _) = kg_alder(mu, 5.0);
        let d = kg / reference - 1.0;
        println!(
            "mu {mu}: TN 2964 {reference:.3}, ALDER a=5 {kg:.4} ({:+.1} %), a=2pi {:.4}",
            100.0 * d,
            kg_alder(mu, 2.0 * std::f64::consts::PI).0
        );
        // Observed -3.2 % to +1.8 %. The expected differences: ALDER includes the apparent mass
        // (TN 2964 does not; it lowers light airplanes) and uses a two-term Kuessner function
        // (TN 2964 a three-term one). The 3.5 % limit is that plus the reading uncertainty.
        assert!(d.abs() < 0.035, "mu {mu}: {kg} vs {reference}");
        // The sign of the difference is what those two differences predict.
        assert!(if mu <= 10.0 { d < 0.0 } else { d > 0.0 }, "mu {mu}: {d}");
    }
}

#[test]
fn peak_penetration_distance_matches_tn_2964_figure_1() {
    // Figure 1 circles, DIGITISED (about +/-0.25 chord): peaks at 10, 13 and 13.5 chords.
    for (mu, reference) in [(3.0, 10.0), (20.0, 13.0), (100.0, 13.5)] {
        let (_, s) = kg_alder(mu, 5.0);
        println!("mu {mu}: figure 1 peak at {reference} chords, ALDER {s:.2}");
        assert!((s - reference).abs() < 0.6, "mu {mu}: {s} vs {reference}");
    }
}

// ---- downwash lag ----------------------------------------------------------------------------

/// Frequency response of ALDER's delayed downwash, `u_d / u`, at `x = omega tau`. A wing strip moves
/// the single coordinate; a second surface that cannot move and feels no gust sees only the downwash
/// `u_d` made from the coordinate's velocity `u`, so its force gives `u_d`.
fn downwash_transfer(x: f64, tau: f64) -> (f64, f64) {
    let (a_t, chord, width, gain) = (4.0, 2.0, 10.0, 0.4);
    let strip = |shape: f64| GenStrip {
        width_m: width,
        chord_m: chord,
        shape: vec![shape],
        wash_shape: None,
        angle: Vec::new(),
        mass_kg: 0.0,
        torsion: None,
    };
    let group = |shape: f64, gust_gain: f64, extra_wash: Option<ExtraWash>| GenGroup {
        a_per_rad: a_t,
        gust_gain,
        delay_s: 0.0,
        unsteady: false,
        strips: vec![strip(shape)],
        extra_wash,
    };
    let model = build_general(&GenInputs {
        rho_kgm3: RHO,
        v_tas_ms: V,
        coords: vec![GenCoord {
            mass: 1000.0,
            freq_hz: 0.0,
            zeta: 0.0,
        }],
        groups: vec![
            group(1.0, 1.0, None),
            group(
                0.0,
                0.0,
                Some(ExtraWash {
                    gain,
                    delay_s: tau,
                    src_q: vec![0.0],
                    src_qd: vec![1.0],
                }),
            ),
        ],
        outputs: vec![
            GenOutput {
                name: "acc",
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
    let w = x / tau;
    let h = response(&model, w);
    let (ar, ai) = h[0];
    // u = acc / (i omega); tail force = -kappa c width gain u_d.
    let (ur, ui) = (ai / w, -ar / w);
    let f = -0.5 * RHO * V * a_t * chord * width * gain;
    let (dr, di) = (h[1].0 / f, h[1].1 / f);
    let m2 = ur * ur + ui * ui;
    ((dr * ur + di * ui) / m2, (di * ur - dr * ui) / m2)
}

#[test]
fn downwash_delay_matches_the_cowley_glauert_lag() {
    // CR-1999-209547 equation (29): amplitude 1 (times epsilon), phase -omega L/V. ALDER uses a
    // second order Pade approximation: unit amplitude exactly, phase -2 atan((x/2)/(1 - x^2/12)).
    let tau = 0.1;
    for (x, phase_tol) in [(0.05, 1e-6), (0.5, 1e-4), (1.0, 2e-3), (2.0, 0.02)] {
        let (re, im) = downwash_transfer(x, tau);
        let amp = re.hypot(im);
        let phase = im.atan2(re);
        println!(
            "omega l/V {x}: amplitude {amp:.6}, phase {phase:.5} (exact {})",
            -x
        );
        assert!((amp - 1.0).abs() < 1e-6, "{amp}");
        assert!((phase / -x - 1.0).abs() < phase_tol, "{x}: {phase}");
    }
    // Beyond about 2 the approximation departs: 6 % short at 3.
    let (re, im) = downwash_transfer(3.0, tau);
    assert!((im.atan2(re) / -3.0 - 0.937).abs() < 0.005);
}

#[test]
fn the_pitch_model_delays_by_the_wing_to_tail_distance_over_speed() {
    // CR-1999-209547 printed p. 6 and equation (7): the delay is l/V with l the distance from the
    // wing aerodynamic centre to the tail aerodynamic centre (not from the CG).
    let mut inp = heave(20.0, 5.0);
    inp.downwash_lag = true;
    let tail_chord = 2.0;
    // Unswept tail of constant chord: its aerodynamic centre is a quarter chord aft of the root LE.
    inp.pitch = Some(PitchTail {
        iyy_kgm2: 1.0e6,
        wing_arm_m: vec![0.75; alder_core::gustdyn::STRIPS],
        wing_ac_arm_m: 0.75,
        tail: Planform {
            area_m2: 16.0,
            span_m: 8.0,
            taper: 1.0,
        },
        tail_root_le_arm_m: 15.0,
        tail_sweep_le_rad: 0.0,
        tail_a_per_rad: 4.0,
        downwash_gradient: 0.4,
        body: None,
    });
    let l = 15.0 + 0.25 * tail_chord - 0.75;
    let model = build(&inp);
    assert!(
        (model.downwash_delay_s - l / V).abs() < 1e-12,
        "{}",
        model.downwash_delay_s
    );
}
