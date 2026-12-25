//! Landing gear and water loads against published measurements (NACA). Summary and limits:
//! `docs/src/validation/ground_water.md`. Page numbers are the reports' printed pages, and every number was read
//! from the page images.
//!
//! * NACA Report 1154 (Milwitzky and Cook, "Analysis of Landing-Gear Behavior", 1953, NTRS 19930092181):
//!   impact-basin drop tests of an oleo-pneumatic gear with a 27-inch tire.
//! * NACA Report 1248 (Milwitzky, Lindquist and Potter, "An Experimental Study of Applied Ground Loads in
//!   Landing", 1955, NTRS 19930092250): spin-up drag loads with forward speed.
//! * NACA TN 1781 (Steiner, 1949, NTRS 19930082453): 32 smooth-water landings of a full-scale flying boat.
//! * NACA RM SL9G01 (Smiley and Haines, 1949, NTRS 20090026524): bottom pressures of a flying boat in calm
//!   water landings.

use alder_core::contract::Contract;
use alder_core::gear_drop::{curve_load, simulate, Drop, DropLeg};
use alder_core::gear_dyn::{spin_up, SPIN_UP_FRICTION};
use alder_core::water::{compute, operations_factor, step_load_factor, WaterLoads, C1};

const FT: f64 = 0.3048;
const LBF: f64 = 4.448_221_615_260_5;
const LB: f64 = 0.453_592_37;
const IN: f64 = 0.0254;
const PSI: f64 = LBF / (IN * IN);

// Table III (p. 42): pneumatic area, hydraulic area, net orifice area (ft2), air volume (ft3), initial
// air pressure (lb/ft2), upper and lower weights (lb).
const A_AIR: f64 = 0.05761;
const A_OIL: f64 = 0.04708;
const A_ORIFICE: f64 = 0.000_558_5;
const V0: f64 = 0.03545;
const P0: f64 = 6264.0;
const W1: f64 = 2411.0;
const W2: f64 = 131.0;
/// Discharge coefficient and polytropic exponent of the report's own calculations (p. 14).
const CD: f64 = 0.9;
const N_AIR: f64 = 1.12;
/// Hydraulic fluid, slug/ft3: assumed (specific gravity 0.85, AN-VV-O-366); the report prints no value.
const RHO_OIL: f64 = 1.65;
/// Overall tire diameter (ft), the nominal 27 in (p. 8, eq. (5)).
const TIRE_D: f64 = 27.0 / 12.0;

/// The gear as ALDER's inputs, straight from the report's constants. `bottoming` adds the second tire
/// regime of figure 3(b) (p. 10). Without tire hysteresis; `tire_loop` adds it.
fn gear(rho: f64, bottoming: bool) -> DropLeg {
    // Air spring, p_a0 A_a (v0 / (v0 - A_a s))^n, tabulated every 0.02 ft.
    let strut = (0..=29)
        .map(|i| {
            let s = 0.02 * f64::from(i);
            let f = P0 * A_AIR * (V0 / (V0 - A_AIR * s)).powf(N_AIR);
            [s * FT, f * LBF]
        })
        .collect();
    // Tire, m' (z/d)^r with m' = 78 600 lb, r = 1.34; after bottoming m' = 813 600 lb, r = 2.80.
    let tire = (0..=60)
        .map(|i| {
            let z = 0.01 * f64::from(i);
            let first = 78_600.0 * (z / TIRE_D).powf(1.34);
            let f = if bottoming {
                first.max(813_600.0 * (z / TIRE_D).powf(2.80))
            } else {
                first
            };
            [z * FT, f * LBF]
        })
        .collect();
    // Orifice, rho A_h^3 / (2 (C_d A_n)^2) sdot^2 (eq. (2), p. 6), in lb s2/ft2.
    let c2 = rho * A_OIL.powi(3) / (2.0 * (CD * A_ORIFICE).powi(2));
    DropLeg {
        name: "NACA 1154".into(),
        x_m: 0.0,
        unsprung_kg: W2 * LB,
        strut,
        tire,
        c1: 0.0,
        c2: c2 * LBF / (FT * FT),
        ..Default::default()
    }
}

/// The gear with the whole tire loop of figure 3 (p. 10), every constant as printed. The loading curve also
/// takes regime 2 of figure 3(a), which `gear` leaves out without bottoming. Rebound: regime 3 is the
/// exponent 9.70 from the turning point (the printed m' of figure 3(b) passes through it), then regimes 4
/// and 5, never above the loading curve.
fn tire_loop(bottoming: bool) -> DropLeg {
    let mut g = gear(RHO_OIL, bottoming);
    if !bottoming {
        for p in &mut g.tire {
            p[1] = p[1].min(34_000.0 * (p[0] / FT / TIRE_D).powf(0.89) * LBF);
        }
    }
    let (m4, m5) = if bottoming {
        (126_100.0, 65_200.0)
    } else {
        (157_100.0, 65_500.0)
    };
    let rebound = (0..=60)
        .map(|i| {
            let z = 0.01 * f64::from(i) * FT;
            let d = 0.01 * f64::from(i) / TIRE_D;
            let f = f64::max(m4 * d.powf(1.73), m5 * d.powf(1.34)) * LBF;
            [z, f.min(curve_load(&g.tire, z))]
        })
        .collect();
    g.rebound = Some((rebound, 9.7));
    g
}

/// The drop: the lift of the test equals the whole weight (p. 42).
fn drop_at(fps: f64, rho: f64, bottoming: bool) -> Drop {
    simulate((W1 + W2) * LB, 1.0, fps * FT, &[gear(rho, bottoming)])
}

struct Test {
    fps: f64,
    bottoming: bool,
    /// Peak ground reaction (lb) read two ways from the report, digitised: the measured tire loop of
    /// figure 2(a) (p. 9), and the measured upper-mass force plus W2 (1 + lower-mass load factor) from
    /// figures 4(a) or 5(a) (pp. 15, 16). Instrument accuracy 500 lb (p. 42).
    load_fig2_lb: f64,
    load_histories_lb: f64,
    /// Time of that peak in figures 4(a)/5(a) (s), digitised, within 0.01 s.
    time_s: f64,
    /// Largest tire deflection (ft), figures 4(b)/5(b), digitised within 0.01 ft: measured, and the
    /// report's own calculation.
    tire_ft: f64,
    report_tire_ft: f64,
}

const TESTS: [Test; 2] = [
    Test {
        fps: 8.86,
        bottoming: false,
        load_fig2_lb: 6690.0,
        load_histories_lb: 6830.0,
        time_s: 0.08,
        tire_ft: 0.365,
        report_tire_ft: 0.378,
    },
    Test {
        fps: 11.63,
        bottoming: true,
        load_fig2_lb: 12_800.0,
        load_histories_lb: 10_790.0,
        time_s: 0.07,
        tire_ft: 0.488,
        report_tire_ft: 0.486,
    },
];

/// Peak load, its time and the tire deflection from the report's gear constants, against the drop tests.
/// Load: within 8 % (500 lb instrument accuracy) of the span of the two readings; at 11.63 ft/s they
/// differ by 2000 lb because the bottomed tire is very stiff.
#[test]
fn drop_test_of_naca_1154() {
    for t in TESTS {
        let p = drop_at(t.fps, RHO_OIL, t.bottoming).peaks[0];
        let (load, tire) = (p.load_n / LBF, p.tire_deflection_m / FT);
        println!(
            "{} fps: load {load:.0} lb (fig. 2 {:+.1} %, histories {:+.1} %), t {:.3} s, tire {tire:.3} ft, \
             stroke {:.3} ft",
            t.fps,
            100.0 * (load / t.load_fig2_lb - 1.0),
            100.0 * (load / t.load_histories_lb - 1.0),
            p.time_s,
            p.stroke_m / FT
        );
        let (lo, hi) = (
            t.load_fig2_lb.min(t.load_histories_lb),
            t.load_fig2_lb.max(t.load_histories_lb),
        );
        assert!(load > 0.92 * lo && load < 1.08 * hi, "load {load}");
        assert!((p.time_s - t.time_s).abs() < 0.015, "time {}", p.time_s);
        assert!((tire - t.tire_ft).abs() < 0.03, "tire {tire}");
        // Same equations as the report's solution.
        assert!((tire - t.report_tire_ft).abs() < 0.006, "tire {tire}");
    }
}

/// Stroke and tire deflection (ft) after the peak, figures 4(b) and 5(b) (pp. 15, 16), digitised within
/// 0.01 ft: time (s), measured stroke (NaN: not read), measured tire deflection.
const LATER: [[[f64; 3]; 2]; 2] = [
    [[0.14, f64::NAN, 0.273], [0.158, 0.44, 0.225]],
    [[0.14, f64::NAN, 0.362], [0.15, 0.51, 0.330]],
];

/// The report's tire loop: the peak (load, time, deflection) cannot see the rebound, the later history
/// does. It helps the tire deflection at 11.63 ft/s, not at 8.86 ft/s, and hardly moves the stroke.
#[test]
fn tire_hysteresis_of_naca_1154() {
    for (t, later) in TESTS.iter().zip(LATER) {
        let without = drop_at(t.fps, RHO_OIL, t.bottoming);
        let mut loading_only = tire_loop(t.bottoming);
        loading_only.rebound = None;
        let run = |leg| simulate((W1 + W2) * LB, 1.0, t.fps * FT, &[leg]);
        let (same_loading, with) = (run(loading_only), run(tire_loop(t.bottoming)));
        // The time steps differ (the rebound is steeper), so not bit for bit.
        assert!((with.peaks[0].load_n / same_loading.peaks[0].load_n - 1.0).abs() < 1e-5);
        assert!((with.peaks[0].time_s - same_loading.peaks[0].time_s).abs() < 1e-3);
        let p = with.peaks[0];
        println!(
            "{} fps with loop: load {:.0} lb (fig. 2 {:+.1} %, histories {:+.1} %), t {:.3} s, tire {:.3} ft",
            t.fps,
            p.load_n / LBF,
            100.0 * (p.load_n / LBF / t.load_fig2_lb - 1.0),
            100.0 * (p.load_n / LBF / t.load_histories_lb - 1.0),
            p.time_s,
            p.tire_deflection_m / FT
        );
        let at = |d: &Drop, time: f64| {
            let i = d.history.iter().position(|h| h[0] >= time).unwrap();
            [d.motion[i][0][0] / FT, d.motion[i][0][1] / FT]
        };
        for [time, stroke, tire] in later {
            let (a, b, c) = (at(&without, time), at(&same_loading, time), at(&with, time));
            println!(
                "  t {time}: stroke measured {stroke}, none {:.3}, loading {:.3}, loop {:.3}; tire \
                 measured {tire}, none {:.3}, loading {:.3}, loop {:.3}",
                a[0], b[0], c[0], a[1], b[1], c[1]
            );
            // The stroke stays high: hysteresis is not what the model misses.
            if !stroke.is_nan() {
                assert!(c[0] - stroke > 0.03 && c[0] < b[0], "stroke {}", c[0]);
            }
            assert!((c[1] - tire).abs() < 0.02, "tire {} at {time}", c[1]);
            if t.bottoming {
                assert!((c[1] - tire).abs() < 0.3 * (b[1] - tire).abs() + 0.001);
            }
        }
    }
}

/// The assumed fluid density does not carry the agreement: 1.6 to 1.7 slug/ft3 moves the peak under 2 %.
#[test]
fn drop_load_is_insensitive_to_the_assumed_oil_density() {
    for t in TESTS {
        let base = drop_at(t.fps, RHO_OIL, t.bottoming).peaks[0].load_n;
        for rho in [1.6, 1.7] {
            let p = drop_at(t.fps, rho, t.bottoming).peaks[0].load_n;
            println!("rho {rho}: {:+.2} %", 100.0 * (p / base - 1.0));
            assert!((p / base - 1.0).abs() < 0.02);
        }
    }
}

/// NACA Report 1248, figures 11(e) and 11(f) (p. 11), digitised within 0.02: the largest measured
/// drag over the largest vertical load was 0.70; the friction coefficient at the instant of largest drag
/// ran from 0.73 to 0.84. Appendix D (ALDER's `spin_up`) takes 0.8 and caps the drag at 0.8 F_Vmax.
#[test]
fn spin_up_friction_and_cap_against_naca_1248() {
    const MEASURED_DRAG_OVER_PEAK_VERTICAL: f64 = 0.70;
    const MEASURED_FRICTION: [f64; 2] = [0.73, 0.84];
    const { assert!(SPIN_UP_FRICTION > MEASURED_FRICTION[0] && SPIN_UP_FRICTION < MEASURED_FRICTION[1]) };
    // A speed large enough to reach the cap: the cap bounds every measured drag.
    let s = spin_up(1.0, 0.3, 1.0e4, SPIN_UP_FRICTION, 1000.0, 0.2);
    assert!(s.capped);
    assert!(s.drag_n / 1000.0 >= MEASURED_DRAG_OVER_PEAK_VERTICAL);
}

/// NACA TN 1781, table VI (p. 25): peak hydrodynamic load factor of the 32 landings (g).
const MEASURED_N: [f64; 32] = [
    0.16, 0.215, 1.46, 0.184, 0.13, 0.15, 0.25, 0.40, 0.27, 0.34, 1.03, 0.93, 0.93, 1.21, 1.16,
    0.93, 0.98, 1.80, 1.12, 1.94, 0.96, 1.85, 1.61, 0.91, 0.92, 0.68, 1.17, 1.05, 0.94, 0.84, 1.08,
    0.90,
];

/// The 23.527 / 25.527 step landing load factor of that flying boat (table I, p. 20: 20,000 lb in the
/// tests, stalling speed 56 kt flaps down; 20 degrees dead rise of the main plating, p. 1) bounds every
/// measured smooth-water landing.
#[test]
fn step_load_factor_bounds_the_landings_of_naca_tn_1781() {
    let (vs0_kt, deadrise, w_lb) = (56.0, 20.0, 20_000.0);
    let c1 = operations_factor(vs0_kt, deadrise, w_lb);
    assert_eq!(c1, C1);
    let n = step_load_factor(c1, vs0_kt, deadrise, w_lb);
    let max = MEASURED_N.iter().copied().fold(0.0, f64::max);
    println!("n_w {n:.3}, largest measured {max}, ratio {:.2}", n / max);
    // 0.012 * 56^2 / (tan(20)^(2/3) * 20000^(1/3)) = 2.720.
    assert!((n - 2.720).abs() < 0.005);
    // The readings are accelerations (p. 3); the wing carried 0.7 to 1.0 of the weight at contact (table V,
    // p. 24), so the water reaction was at most 0.3 more.
    assert!(MEASURED_N.iter().all(|&m| m + 0.3 < n));
}

// ---- NACA RM SL9G01: bottom pressures of a flying boat ------------------------------------------

// Table I (p. 11): flying weight in the tests (lb, approximate), stalling speed flaps down (mph). Figure 2:
// forebody step 255 in aft of the bow, second step at 447 in.
const SL9_W_LB: f64 = 20_000.0;
const SL9_VS_MPH: f64 = 65.0;
const SL9_STEP_IN: f64 = 255.0;
const SL9_STERN_IN: f64 = 447.0;

/// Keel dead rise (deg) against distance from the bow (in), DIGITISED from figure 3 (about +/-1.5 deg ahead
/// of 110 in; 20 deg as given from there aft). Half beam at the chine (in) from the table of figure 2.
const SL9_HULL: [(f64, f64, f64); 11] = [
    (0.0, 68.0, 1.0),
    (50.0, 42.0, 34.0),
    (92.2, 24.0, 42.5),
    (105.2, 21.0, 43.5),
    (132.6, 20.0, 44.9),
    (162.5, 20.0, 45.0),
    (173.5, 20.0, 45.0),
    (196.4, 20.0, 45.0),
    (223.9, 20.0, 44.8),
    (236.2, 20.0, 44.5),
    (SL9_STERN_IN, 20.0, 1.0),
];

/// Forebody gauges: number, distance ahead of the step and from the keel centre line (in, Table III,
/// p. 13), and the largest pressure of the 50 landings (lb/in2, Table VII, p. 17) with its run.
const SL9_GAUGES: [(u32, f64, f64, f64, u32); 13] = [
    (3, 162.8, 2.2, 9.0, 1),
    (4, 149.8, 2.2, 13.0, 1),
    (5, 122.4, 2.2, 14.0, 5),
    (6, 92.5, 2.4, 19.0, 50),
    (7, 92.5, 17.0, 20.0, 50),
    (8, 92.5, 32.0, 5.0, 1),
    (9, 92.5, 43.5, 2.0, 1),
    (10, 81.5, 2.2, 22.0, 29),
    (11, 58.6, 2.2, 29.0, 21),
    (14, 31.1, 12.0, 47.0, 50),
    (15, 31.1, 17.0, 37.0, 20),
    (17, 31.1, 43.2, 32.0, 23),
    (18, 18.8, 2.2, 41.0, 50),
];

fn sl9g01_boat() -> WaterLoads {
    let mut c = Contract::from_toml_str(include_str!("../../../examples/amphibian_far23.toml"))
        .expect("example");
    let kg = SL9_W_LB * LB;
    let vs = SL9_VS_MPH * 0.447_04;
    c.aircraft.mtow_kg = kg;
    c.aircraft.max_landing_mass_kg = Some(kg);
    c.speeds.vs0_eas_ms = Some(vs);
    c.speeds.vs1_eas_ms = vs;
    let w = c.water.as_mut().expect("water");
    w.design_landing_mass_kg = Some(kg);
    w.takeoff_mass_kg = Some(kg);
    w.vs1_takeoff_eas_ms = Some(vs);
    w.aux_float = None;
    w.hull.bow_x_m = 0.0;
    w.hull.step_x_m = SL9_STEP_IN * IN;
    w.hull.stern_x_m = SL9_STERN_IN * IN;
    let proto = w.hull.stations[0].clone();
    w.hull.stations = SL9_HULL
        .iter()
        .map(|&(x, beta, half)| {
            let mut s = proto.clone();
            s.x_m = x * IN;
            s.deadrise_deg = beta;
            s.keel_deadrise_deg = None;
            s.keel_z_m = Some(-1.0);
            s.chine_half_beam_m = Some(half * IN);
            s.chine_z_m = Some(-1.0 + half * IN * beta.to_radians().tan());
            s
        })
        .collect();
    compute(&c).expect("water loads")
}

/// ALDER's 23.533 local and distributed pressures (lb/in2) at a distance from the bow (in) and from the
/// keel: local pressure linear from the keel to 0.75 of it at the chine (unflared bottom, 23.533(b)(1)).
fn sl9g01_design(r: &WaterLoads, x_in: f64, y_in: f64) -> (f64, f64) {
    let at = |x: f64| {
        r.pressures
            .iter()
            .find(|p| p.body == "forebody" && (p.x_m - x * IN).abs() < 1e-6)
    };
    // every gauge and section is within 0.6 in of a hull station of SL9_HULL
    let h = SL9_HULL
        .iter()
        .find(|h| (h.0 - x_in).abs() < 0.6)
        .expect("station");
    let (p, half) = (at(h.0).expect("station"), h.2);
    let local = p.keel_pa + (p.chine_pa - p.keel_pa) * (y_in / half).min(1.0);
    (local / PSI, p.distributed_pa / PSI)
}

/// Gauge 14 (31 in ahead of the step, 12 in from the keel) in all 50 landings, lb/in2, Table VII.
const SL9_GAUGE_14: [f64; 50] = [
    13., 13., 22., 16., 22., 32., 14., 9., 24., 22., 29., 17., 20., 26., 22., 18., 29., 2., 17.,
    28., 26., 16., 33., 32., 32., 17., 20., 16., 31., 25., 41., 28., 24., 0., 18., 18., 32., 25.,
    30., 18., 18., 17., 20., 24., 27., 25., 18., 20., 19., 47.,
];

#[test]
fn bottom_pressures_against_sl9g01() {
    let r = sl9g01_boat();
    let mut worst = (0.0_f64, 0);
    for (gauge, ahead, y, measured, run) in SL9_GAUGES {
        let x = SL9_STEP_IN - ahead;
        let (local, _) = sl9g01_design(&r, x, y);
        let ratio = measured / local;
        println!("|{gauge}|{ahead}|{y}|{measured:.0} ({run})|{local:.1}|{ratio:.2}|");
        if ratio > worst.0 {
            worst = (ratio, gauge);
        }
    }
    // The measured point peaks exceed the rule's local design (limit) pressure near the step, by up to
    // 2.9 times. ALDER prints the rule's equation; this is a finding about what that pressure means, not a
    // tolerance to meet.
    let (limit_14, _) = sl9g01_design(&r, 223.9, 12.0);
    let above = SL9_GAUGE_14.iter().filter(|&&p| p > limit_14).count();
    println!("gauge 14 above the limit pressure in {above} of 50 landings");
    assert_eq!(above, 41);
    assert_eq!(worst.1, 14);
    assert!((2.7..3.1).contains(&worst.0), "{worst:?}");
    // the step station by hand: 0.00213 x K2 x 56.48^2 / tan 20
    let (keel, distributed) = sl9g01_design(&r, 236.2, 0.0);
    assert!((keel - 18.0).abs() < 0.2, "{keel}");
    // Averaged over the whole beam the report measured "less than 9 lb/in2" at both sections.
    let (_, at_a) = sl9g01_design(&r, 223.9, 0.0);
    let (_, at_b) = sl9g01_design(&r, 162.5, 0.0);
    println!("distributed A-A {at_a:.2} B-B {at_b:.2} (keel at step station {distributed:.2})");
    assert!(
        (7.3..8.1).contains(&at_a) && (6.3..7.1).contains(&at_b),
        "{at_a} {at_b}"
    );
}
