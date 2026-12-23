//! Vertical-tail loads of the 25.351 rudder model against flight measurements: NACA Report 885 (J. Boshar,
//! "Flight Investigation on a Fighter-Type Airplane of Factors which Affect the Loads and Load Distributions on
//! the Vertical Tail Surfaces during Rudder Kicks and Fishtails", 1947, NTRS 19930091954). Every number below was
//! read from the rendered page images. See `docs/src/validation/flight_loads.md`.
//!
//! These compare a linear fin model with pressure-measured loads on one fighter. They are not a compliance showing.

use alder_core::contract::{CertBasis, Contract};

const FT: f64 = 0.3048;
const LBF: f64 = 4.448_221_615_260_5;
const MPH: f64 = 0.447_04;

/// Total vertical-tail area, table I, ft2.
const S_V_FT2: f64 = 22.9;
/// Fin lift-curve slope per radian: digitised from the line of figure 31 (0.0259 per degree, with the printed
/// magnification 2 and sideslip ratio 1.5), about +/-2 %.
const A_V: f64 = 1.486;
/// Side-force slope per radian of rudder: digitised from the line of figure 25 (0.0191 per degree), about +/-2 %.
const A_D: f64 = 1.097;
/// Steady sideslip per rudder deflection, printed p. 21 ("approximately equal to 1.5").
const K: f64 = 1.5;
/// Damping ratio that gives the magnification 1.5 the report takes as the airplane's own at 300 mph (p. 15):
/// `1 + exp(-pi z / sqrt(1 - z^2)) = 1.5`. Derived, not measured.
const Z: f64 = 0.215;

/// Table III, every rudder kick made from wings level (initial sideslip 0) with a rudder deflection:
/// equivalent airspeed (mph), power on, rudder (deg), first peak load on the tail (lb), second peak (lb).
#[rustfmt::skip]
const KICKS: [(f64, bool, f64, f64, Option<f64>); 29] = [
    (100.0, true, 10.08, 112.0, None), (106.0, true, -10.08, -196.0, Some(229.0)),
    (101.0, true, -9.59, -123.0, Some(75.0)), (100.0, false, -8.62, -95.0, None),
    (100.0, false, 7.81, 95.0, None), (102.5, false, -11.50, -107.0, None),
    (101.0, false, 10.86, 117.0, None), (101.0, false, 25.53, 239.0, None),
    (101.0, false, -20.81, -153.0, None), (100.0, false, 26.02, 199.0, None),
    (101.0, false, -21.46, -189.0, None),
    (198.7, true, -5.30, -193.0, Some(613.0)), (198.2, true, 4.05, 138.0, Some(-426.0)),
    (203.0, true, -11.91, -435.0, Some(880.0)), (199.5, true, 6.44, 305.0, Some(-963.0)),
    (203.0, true, 6.44, 332.0, Some(-955.0)), (202.0, true, -7.73, -230.0, Some(790.0)),
    (200.0, false, -10.30, -445.0, Some(720.0)), (192.0, false, 12.08, 405.0, Some(-833.0)),
    (197.0, false, -9.98, -305.0, Some(540.0)), (203.0, false, 9.66, 308.0, Some(-807.0)),
    (296.5, true, -4.51, -400.0, Some(1458.0)), (298.5, true, -4.51, -450.0, Some(1400.0)),
    (297.0, true, 4.03, 370.0, Some(-1185.0)), (296.0, true, 3.86, 250.0, Some(-1067.0)),
    (294.5, false, -4.83, -485.0, Some(1539.0)), (295.5, false, -4.03, -265.0, Some(1150.0)),
    (299.5, false, 4.90, 300.0, Some(-1077.0)), (299.8, false, 4.51, 190.0, Some(-1111.0)),
];

/// Table II, power off, every steady sideslip with at least 1 degree of rudder:
/// equivalent airspeed (mph), rudder (deg), load on the tail (lb).
#[rustfmt::skip]
const STEADY: [(f64, f64, f64); 24] = [
    (100.0, -6.08, 109.0), (104.0, -9.78, 124.0), (105.0, -14.03, 125.0), (105.0, 5.67, -73.0),
    (105.0, 9.47, -124.0), (108.0, 12.22, -126.0), (158.5, -2.28, 74.0), (159.5, -6.73, 167.0),
    (161.0, -9.80, 217.0), (164.0, 4.09, -109.0), (161.0, 6.05, -184.0), (161.0, 10.80, -248.0),
    (218.0, -1.57, 118.0), (218.0, -3.22, 169.0), (218.5, -4.67, 192.0), (218.5, 2.33, -113.0),
    (218.0, 3.48, -154.0), (218.5, 5.03, -212.0), (219.5, -1.07, 86.0), (219.0, -2.67, 160.0),
    (218.5, -3.97, 193.0), (219.5, 1.18, -82.0), (219.5, 2.48, -128.0), (216.5, 3.73, -143.0),
];

/// The transport example with the fin and rudder replaced by the test airplane's, VA set to the speed of the
/// measurement and the 300 lb and 200 lb deflections set to the measured rudder angle.
fn p40(v_mph: f64, delta_deg: f64, z: f64) -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    assert_eq!(c.aircraft.cert_basis, CertBasis::Far25);
    c.speeds.va_eas_ms = Some(v_mph * MPH);
    c.speeds.vmc_eas_ms = None;
    let vt = c.surfaces.iter_mut().find(|s| s.name == "vtail").unwrap();
    vt.area_m2 = S_V_FT2 * FT * FT;
    let r = c.rudder.as_mut().unwrap();
    r.max_deflection_deg = 30.0;
    r.deflection_va_deg = Some(delta_deg.abs());
    r.deflection_200lb_va_deg = Some(delta_deg.abs());
    r.deflection_vc_deg = Some(delta_deg.abs().min(12.0));
    r.cl_delta_per_rad = A_D;
    r.cl_alpha_per_rad = Some(A_V);
    r.sideslip_per_deflection = K;
    r.yaw_damping_ratio = Some(z);
    r.powered = Some(true);
    c
}

/// 25.351(a) to (d) at VA from `alder tail`, lb, for rudder to the positive side.
fn yaw(v_mph: f64, delta_deg: f64, z: f64) -> [f64; 4] {
    let c = p40(v_mph, delta_deg, z);
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let t = alder_core::tail::compute(&c, &vn, &w).unwrap();
    ["(a)", "(b)", "(c)", "(d)"].map(|tag| {
        let label = format!("yaw VA {tag}");
        t.cases
            .iter()
            .find(|k| k.label.contains(&label) && k.label.ends_with("right"))
            .unwrap()
            .total_n
            / LBF
    })
}

/// 25.353(a) and (b) at VA from `alder yaw`, lb (the same linear side force; ALDER reports them as ultimate).
fn reversal(v_mph: f64, delta_deg: f64, z: f64) -> [f64; 2] {
    let t = alder_core::yaw::rudder_reversal(&p40(v_mph, delta_deg, z)).unwrap();
    ["25.353(a)", "25.353(b)"].map(|clause| {
        t.cases
            .iter()
            .find(|k| k.clause == clause && k.speed == "VA")
            .unwrap()
            .ultimate_n
            / LBF
    })
}

#[test]
fn sudden_rudder_load_bounds_the_measured_deflection_load() {
    let mut at_300 = Vec::new();
    for (v, power, d, n1, _) in KICKS {
        let ratio = n1 * d.signum() / yaw(v, d, Z)[0];
        println!("(a) {v} mph power {power} d {d}: measured / ALDER = {ratio:.2}");
        if v > 150.0 {
            // The pilot takes time to apply the rudder, so the sudden-deflection load is the upper value.
            assert!(ratio < 1.15, "{v} mph, {d} deg: {ratio:.2}");
        } else if power {
            // Low speed with power: the slipstream raises the fin load above ALDER's (no ratio is given here).
            assert!(ratio > 0.95, "{v} mph, {d} deg: {ratio:.2}");
        }
        if v > 250.0 {
            at_300.push(ratio);
        }
    }
    let mean = at_300.iter().sum::<f64>() / at_300.len() as f64;
    assert!((0.70..0.90).contains(&mean), "mean at 300 mph {mean:.2}");
    let worst = yaw(106.0, 10.08, Z)[0];
    assert!((196.0 / worst - 1.55).abs() < 0.03, "{}", 196.0 / worst);
}

/// The pilot returned the rudder towards neutral near the largest sideslip (conclusion 2 on the second load
/// peak). 25.351(d) returns it from the static sideslip only, so the measured loads exceed it.
#[test]
fn dynamic_loads_against_the_yaw_and_reversal_cases() {
    let mut largest_over_25351 = 0.0_f64;
    for (v, _, d, _, n2) in KICKS {
        let (Some(n2), true) = (n2, v > 150.0) else {
            continue;
        };
        let measured = n2 * d.signum();
        assert!(measured < 0.0, "the second peak opposes the rudder");
        let [_, b0, _, _] = yaw(v, d, 0.0);
        let [_, b, c, dd] = yaw(v, d, Z);
        let [ra, rb] = reversal(v, d, Z);
        // Rudder back to neutral at the overswing sideslip: (a) and (b) superposed (not a regulatory case).
        let neutral = ra + rb;
        // `rudder.return_at_overswing` gives the same load: (b) less the rudder term (a).
        let a = yaw(v, d, Z)[0];
        assert!(
            (neutral / (b - a) - 1.0).abs() < 0.02,
            "{neutral:.0} against {:.0}",
            b - a
        );
        let ratios = [
            measured / b0,
            measured / b,
            measured / dd,
            measured / neutral,
            measured / rb,
        ];
        println!(
            "{v} mph d {d}: N2 {n2}, b0 {b0:.0}, b {b:.0}, c {c:.0}, d {dd:.0}, neutral {neutral:.0}, \
             353b {rb:.0}; measured / (b0 b d neutral 353b) = {ratios:.2?}"
        );
        // Undamped overswing with the rudder held covers the measurements within 11 %.
        assert!(ratios[0] < 1.11, "{v} mph, {d} deg: {ratios:.2?}");
        assert!(ratios[3] < 1.11, "{v} mph, {d} deg: {ratios:.2?}");
        assert!(ratios[4] < 0.85, "{v} mph, {d} deg: {ratios:.2?}");
        let largest = [b, c, dd].iter().fold(0.0_f64, |m, f| m.max(f.abs()));
        largest_over_25351 = largest_over_25351.max(measured.abs() / largest);
    }
    // With the airplane's damping, 25.351 alone falls short of the worst kick by about 60 %.
    assert!(
        (1.5..1.7).contains(&largest_over_25351),
        "{largest_over_25351:.2}"
    );
}

/// 23.441(a)(3): 15 degrees of yaw with the rudder neutral covers every 300 mph kick.
#[test]
fn part_23_fifteen_degrees_of_yaw_covers_the_300_mph_kicks() {
    let mut c = p40(294.5, 4.83, Z);
    c.aircraft.cert_basis = CertBasis::Far23;
    let q = 0.5 * 1.225 * (294.5 * MPH) * (294.5 * MPH);
    let vt = c.surfaces.iter().find(|s| s.name == "vtail").unwrap();
    let hand = q * vt.area_m2 * A_V * 15.0_f64.to_radians() / LBF;
    let mut light =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    light.rudder = c.rudder.clone();
    light.speeds.va_eas_ms = c.speeds.va_eas_ms;
    light.speeds.vc_eas_ms = 320.0 * MPH;
    light.speeds.vd_eas_ms = 400.0 * MPH;
    let fin = light
        .surfaces
        .iter_mut()
        .find(|s| s.kind == alder_core::contract::SurfaceKind::Vtail)
        .unwrap();
    fin.area_m2 = S_V_FT2 * FT * FT;
    let vn = alder_core::vn::compute(&light).unwrap();
    let w = alder_core::wing::compute(&light, &vn).unwrap();
    let t = alder_core::tail::compute(&light, &vn, &w).unwrap();
    let f = t
        .cases
        .iter()
        .find(|k| k.clause == "23.441(a)(3)" && k.label.ends_with("right"))
        .unwrap()
        .total_n
        .abs()
        / LBF;
    assert!((f / hand - 1.0).abs() < 0.005, "{f:.0} against {hand:.0}");
    assert!(f > 1539.0, "{f:.0}");
}

/// Table II against 25.351(c), static equilibrium, with the report's one sideslip ratio of 1.5.
#[test]
fn static_sideslip_load_against_table_2() {
    let (mut sum_alder, mut sum_measured) = (0.0, 0.0);
    let (mut lo, mut hi) = (f64::MAX, 0.0_f64);
    for (v, d, n) in STEADY {
        let c = yaw(v, d, Z)[2] * d.signum();
        let ratio = c / n;
        lo = lo.min(ratio);
        hi = hi.max(ratio);
        sum_alder += c.abs();
        sum_measured += n.abs();
    }
    println!(
        "(c): sum ALDER / sum measured {:.2}, runs {lo:.2} to {hi:.2}",
        sum_alder / sum_measured
    );
    assert!((sum_alder / sum_measured - 1.13).abs() < 0.03);
    assert!(lo > 0.6 && hi < 1.5, "{lo:.2} {hi:.2}");
}

/// ALDER's Helmbold estimate of the fin slope (used when `rudder.cl_alpha_per_rad` is absent, and by the fin
/// gust of 23.443(c)) from the height above the fuselage and the total area of table I.
#[test]
fn helmbold_fin_slope_is_high_for_this_fin() {
    let ar = 5.67 * 5.67 / S_V_FT2;
    let estimate = alder_core::tail::helmbold_slope(ar);
    println!(
        "aspect ratio {ar:.2}: Helmbold {estimate:.3} against {A_V} measured, ratio {:.2}",
        estimate / A_V
    );
    assert!((estimate / A_V - 1.34).abs() < 0.03, "{}", estimate / A_V);
}
