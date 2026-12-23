//! Wing span loading, atmosphere, airspeeds and compressibility against published data.
//! The sources, page numbers and reading uncertainties are in `docs/src/validation/wing_aero.md`.

use alder_core::atmosphere::isa;
use alder_core::contract::{Compressibility, Contract, SectionalDistribution};
use alder_core::flight_effects::mach_of;
use alder_core::wing::{self, WingCase, WingLoads};
use alder_core::{engine_failure, vn, yaw};
use std::f64::consts::PI;

const FT: f64 = 0.3048;

fn close(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} differs from {b}");
}

// ------------------------------------------------------------------------------ atmosphere, airspeed

/// U.S. Standard Atmosphere, 1976 (NTRS 19770009539), Table I, geopotential altitude, metric units,
/// printed pp. 52, 56, 58, 60 and 62: H (m), T (K), P (mb), density (kg/m3).
const USSA76: [(f64, f64, f64, f64); 11] = [
    (0.0, 288.150, 1013.25, 1.2250),
    (1_000.0, 281.650, 898.74, 1.1116),
    (2_000.0, 275.150, 794.95, 1.0065),
    (7_000.0, 242.650, 410.60, 0.58950),
    (8_000.0, 236.150, 355.99, 0.52517),
    (10_000.0, 223.150, 264.36, 0.41271),
    (11_000.0, 216.650, 226.32, 0.36392),
    (15_000.0, 216.650, 120.44, 0.19367),
    (20_000.0, 216.650, 54.748, 0.088035),
    (30_000.0, 226.650, 11.718, 0.018012),
    (32_000.0, 228.650, 8.6801, 0.013225),
];

#[test]
fn isa_matches_the_1976_standard_atmosphere_tables() {
    for (h, t, p_mb, rho) in USSA76 {
        let a = isa(h);
        close(a.temperature_k, t, 1e-6);
        // The table prints five figures.
        close(a.pressure_pa, p_mb * 100.0, 6e-5);
        close(a.density_kgm3, rho, 6e-5);
    }
}

#[test]
fn mach_of_an_equivalent_airspeed_matches_naca_report_837() {
    // NACA Report 837, equation (14), printed p. 5: Ve (mph) = 760.9 M sqrt(p/p0).
    for (h, ratio) in [(0.0, 1.0), (7_000.0, 0.40523), (11_000.0, 0.22336)] {
        for m in [0.3, 0.6, 0.85] {
            let v_ms = 760.9 * m * f64::sqrt(ratio) * 0.447_04;
            close(mach_of(v_ms, h), m, 1e-3);
        }
    }
}

// ------------------------------------------------------------------------------ span loading

/// A wing alone with the given planform and no inertia relief, so that the root loads are the
/// airload's.
fn planform(span_m: f64, area_m2: f64, taper: f64, sweep_le_deg: f64) -> Contract {
    let mut c = Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml"))
        .expect("example");
    c.surfaces.retain(|s| s.name == "wing");
    let s = &mut c.surfaces[0];
    (s.span_m, s.area_m2, s.taper) = (span_m, area_m2, taper);
    s.sweep_le_deg = sweep_le_deg;
    s.cm_ac = Some(0.0);
    c.mass.items.retain(|i| i.name == "payload");
    c.mass.items[0].variable = false;
    c.mass.items[0].mass_kg = 2000.0;
    c.mass.items[0].position_m = [0.5, 0.0, 0.0];
    c.mass.conditions.clear();
    c
}

fn loads(c: &Contract) -> WingLoads {
    wing::compute(c, &vn::compute(c).unwrap()).unwrap()
}

fn point_a(w: &WingLoads) -> &WingCase {
    w.cases.iter().find(|k| k.point == "A").expect("point A")
}

/// (shear, Mx) at spanwise position `y` of case A, linear between the stations.
fn at(w: &WingLoads, y: f64) -> (f64, f64) {
    let k = point_a(w);
    let i = w.y_m.partition_point(|&v| v < y).clamp(1, w.y_m.len() - 1);
    let t = (y - w.y_m[i - 1]) / (w.y_m[i] - w.y_m[i - 1]);
    let (a, b) = (&k.stations[i - 1], &k.stations[i]);
    (
        a.shear_n + t * (b.shear_n - a.shear_n),
        a.mx_nm + t * (b.mx_nm - a.mx_nm),
    )
}

/// ALDER's spanwise centre of pressure of the semi-span airload, fraction of the semi-span.
fn eta_cp(w: &WingLoads) -> f64 {
    let k = point_a(w);
    k.root.mx_nm / k.root.shear_n / w.y_m[w.y_m.len() - 1]
}

/// Spanwise stations of NACA Report 572, Table II.
const ETA_572: [f64; 8] = [0.0, 0.2, 0.4, 0.6, 0.8, 0.9, 0.95, 0.975];

/// Additional span load `La = c cl / (c_mean CL)` of NACA Report 572, Table II (printed pp. 18-19;
/// lifting line, straight tapered wings with rounded tips): aspect ratio, taper, values.
#[rustfmt::skip]
const LA_572: [(f64, f64, [f64; 8]); 6] = [
    (6.0, 0.5, [1.300, 1.236, 1.138, 0.993, 0.775, 0.595, 0.451, 0.332]),
    (6.0, 1.0, [1.186, 1.168, 1.133, 1.053, 0.845, 0.659, 0.496, 0.361]),
    (8.0, 0.2, [1.456, 1.338, 1.168, 0.938, 0.663, 0.481, 0.346, 0.228]),
    (10.0, 0.4, [1.355, 1.265, 1.132, 0.961, 0.748, 0.590, 0.460, 0.343]),
    (10.0, 1.0, [1.135, 1.129, 1.110, 1.053, 0.886, 0.723, 0.575, 0.438]),
    (20.0, 1.0, [1.070, 1.069, 1.065, 1.046, 0.962, 0.846, 0.730, 0.615]),
];

/// The tabulated load at `eta`, linear in `acos(eta)` (zero at the tip).
fn la_at(v: &[f64; 8], eta: f64) -> f64 {
    let th = eta.clamp(0.0, 1.0).acos();
    let mut upper = (ETA_572[0].acos(), v[0]);
    for i in 1..=8 {
        let lower = if i == 8 {
            (0.0, 0.0)
        } else {
            (ETA_572[i].acos(), v[i])
        };
        if th >= lower.0 {
            return lower.1 + (th - lower.0) / (upper.0 - lower.0) * (upper.1 - lower.1);
        }
        upper = lower;
    }
    0.0
}

/// (shear, bending moment) of the tabulated load outboard of `eta0`, per unit semi-span load.
fn reference(v: &[f64; 8], eta0: f64) -> (f64, f64) {
    let n = 4000;
    let d = (1.0 - eta0) / n as f64;
    let (mut s, mut m) = (0.0, 0.0);
    for i in 0..n {
        let e = eta0 + (i as f64 + 0.5) * d;
        s += la_at(v, e) * d;
        m += la_at(v, e) * (e - eta0) * d;
    }
    (s, m)
}

#[test]
fn schrenk_against_naca_report_572_lifting_line() {
    // (ALDER / reference - 1) in percent: root bending, then shear and bending at eta = 0.8.
    let expected = [
        (1.8, 12.5, 22.3),
        (4.3, 24.6, 40.2),
        (1.4, 9.3, 16.3),
        (1.3, 6.7, 13.1),
        (1.8, 13.3, 24.2),
        (-2.2, -3.7, 1.2),
    ];
    for ((aspect, taper, v), (root, shear, outboard)) in LA_572.iter().zip(expected) {
        let span: f64 = 12.0;
        let w = loads(&planform(span, span * span / aspect, *taper, 0.0));
        let s = span / 2.0;
        let k = point_a(&w);
        // Same semi-span load in both: compare shear and moment as fractions of it.
        let semi = k.root.shear_n;
        let (s0, m0) = reference(v, 0.0);
        // The tables integrate to the whole load within the interpolation.
        close(s0, 1.0, 0.012);
        let pct = |a: f64, b: f64| (a / b - 1.0) * 100.0;
        let got_root = pct(eta_cp(&w), m0 / s0);
        let (vs, ms) = at(&w, 0.8 * s);
        let (rs, rm) = reference(v, 0.8);
        let got_shear = pct(vs / semi, rs / s0);
        let got_out = pct(ms / (semi * s), rm / s0);
        for (got, want, tol) in [
            (got_root, root, 0.5),
            (got_shear, shear, 0.8),
            (got_out, outboard, 1.0),
        ] {
            assert!(
                (got - want).abs() < tol,
                "A {aspect}, taper {taper}: {got:.2} % instead of {want} %"
            );
        }
    }
}

#[test]
fn a_supplied_sectional_distribution_reproduces_the_lifting_line_loading() {
    // NACA Report 572, Table II, A = 6, taper 0.5 (the report's illustrative example, Table IV),
    // given to ALDER as aero.sectional.
    let (aspect, taper, v) = LA_572[0];
    let span: f64 = 40.0 * FT;
    let area = span * span / aspect;
    let mut c = planform(span, area, taper, 0.0);
    let mut eta: Vec<f64> = ETA_572.to_vec();
    eta.push(1.0);
    let mut cl: Vec<f64> = v.to_vec();
    cl.push(0.0);
    c.aero
        .as_mut()
        .unwrap()
        .sectional
        .push(SectionalDistribution {
            surface: "wing".into(),
            source: "NACA Report 572, Table II".into(),
            at_cl: 1.0,
            eta,
            cl_c_over_cref: cl,
            cm_c4: vec![],
        });
    let w = loads(&c);
    let (s0, m0) = reference(&v, 0.0);
    // ALDER interpolates linearly in eta between the given stations, the reference in acos(eta).
    close(eta_cp(&w), m0 / s0, 0.006);
}

/// Spanwise centre of pressure of swept wings, NACA Report 921 (DeYoung and Harper), figure 5,
/// printed p. 45, digitised (about +/-0.002): aspect ratio, taper, quarter-chord sweep, Mach,
/// eta_cp, with the section lift slope taken as 2 pi/beta.
const SWEPT_921: [(f64, f64, f64, f64, f64); 5] = [
    (6.0, 0.5, 35.0, 0.0, 0.4533),
    (6.0, 0.5, 35.0, 0.8, 0.4525),
    (7.5, 0.5, 25.0, 0.0, 0.4537),
    (7.5, 0.5, 25.0, 0.8, 0.4490),
    (4.5, 0.25, 35.0, 0.0, 0.4323),
];

#[test]
fn schrenk_is_low_at_the_root_of_a_swept_wing_and_says_so() {
    let expected = [-4.2, -4.0, -4.3, -3.3, -4.6];
    for ((aspect, taper, sweep_qc, mach, reference), want) in SWEPT_921.into_iter().zip(expected) {
        let span: f64 = 12.0;
        let sweep_le = (f64::to_radians(sweep_qc).tan() + (1.0 - taper) / (aspect * (1.0 + taper)))
            .atan()
            .to_degrees();
        let w = loads(&planform(span, span * span / aspect, taper, sweep_le));
        let got = (eta_cp(&w) / reference - 1.0) * 100.0;
        assert!(
            (got - want).abs() < 0.5,
            "A {aspect}, M {mach}: {got:.2} % instead of {want} %"
        );
        assert!(w.issues.iter().any(|i| i.message.contains("ignores sweep")));
    }
    // No warning for an unswept wing, or with the designer's own distribution.
    let w = loads(&planform(12.0, 18.0, 0.5, 4.0));
    assert!(!w.issues.iter().any(|i| i.message.contains("ignores sweep")));
}

#[test]
fn wing_panel_centre_of_pressure_against_flight_pressure_measurements() {
    // NACA Report 859 (NTRS 19930091931): pursuit airplane, pressure distribution measured in
    // flight on the right wing. Printed p. 1: span 34.0 ft, area 213.22 ft2, chord 8.22 ft at
    // 22 in. from the centre line and 4.17 ft at 204 in., leading-edge sweep 4.58 degrees.
    let root_station = 22.0 / 12.0;
    let tip_station = 17.0;
    let centre_chord = 8.22 + (8.22 - 4.17) * root_station / (tip_station - root_station);
    let c = planform(34.0 * FT, 213.22 * FT * FT, 4.17 / centre_chord, 4.58);
    let w = loads(&c);
    let (v, m) = at(&w, root_station * FT);
    let alder_ft = m / v / FT;
    // Figure 19 (printed p. 19), distance from the root chord to the centre of pressure, power off,
    // digitised (about +/-0.07 ft): CL = 0.5 at M 0.3 to 0.7, CL = 1.0 at M 0.3 to 0.6.
    let measured = [6.09, 6.42, 6.45, 6.45, 6.33, 6.43, 6.39, 6.46, 6.59];
    let mean = measured.iter().sum::<f64>() / measured.len() as f64;
    close(alder_ft, 6.57, 0.003);
    close(alder_ft, mean, 0.035);
    assert!(measured.iter().all(|x| (alder_ft / x - 1.0).abs() < 0.085));
}

// ------------------------------------------------------------------------------ design speeds

#[test]
fn vb_is_the_formula_of_25_335_d_1() {
    // 14 CFR (2017) 25.335(d)(1), printed p. 427, with Uref = 56 ft/s at sea level (25.341(a)(5)).
    let mut c = Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml"))
        .expect("example");
    c.speeds.design_altitude_m = 0.0;
    c.speeds.max_operating_altitude_m = None;
    c.speeds.vb_eas_ms = None;
    let v = vn::compute(&c).unwrap();
    let wing = c.surfaces.iter().find(|s| s.name == "wing").unwrap();
    let a = c.aero.as_ref().unwrap().cl_alpha_per_rad;
    let (kt, lbf) = (1852.0 / 3600.0, 4.448_221_615_260_5);
    for d in &v.diagrams {
        let w = d.mass_kg * 9.80665 / lbf / (wing.area_m2 / (FT * FT));
        let chord_ft = wing.area_m2 / wing.span_m / FT;
        let mu = 2.0 * w / (0.002377 * chord_ft * a * 32.174);
        let kg = 0.88 * mu / (5.3 + mu);
        let vc_kt = c.speeds.vc_eas_ms / kt;
        let vb = d.vs1_eas_ms * (1.0 + kg * 56.0 * vc_kt * a / (498.0 * w)).sqrt();
        let b = d.points.iter().find(|p| p.label == "B+").unwrap();
        close(b.v_eas_ms, vb.min(c.speeds.vc_eas_ms), 1e-3);
    }
}

// ------------------------------------------------------------------------------ compressibility

/// Fin lift-slope ratio a(M)/a(0) of an aspect-ratio-3 surface at M 0.8 from NACA Report 921,
/// figure 4(b) (taper 0.25, no sweep), digitised: CL_alpha 0.0555 per degree at M 0 and 0.0662 at
/// M 0.8.
const FIN_RATIO_M08: f64 = 0.0662 / 0.0555;

fn transport_oei() -> Contract {
    let mut c = Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml"))
        .expect("example");
    c.directional = Some(alder_core::contract::Directional {
        izz_kgm2: Some(900_000.0),
        ..Default::default()
    });
    c.speeds.vmc_eas_ms = Some(62.0);
    c.rudder.as_mut().unwrap().powered = Some(true);
    for p in &mut c.propulsion {
        p.thrust_n = Some(90_000.0);
        p.engine_failure = Some(alder_core::contract::EngineFailure {
            thrust_decay_s: 1.0,
            windmill_drag_n: 8_000.0,
            disconnect_decay_s: None,
            disconnect_drag_n: Some(20_000.0),
        });
    }
    c
}

fn with_ratio(mut c: Contract, r: f64) -> Contract {
    c.compressibility = Some(Compressibility {
        mach: vec![0.0, 0.9],
        cl_alpha_per_rad: vec![5.0, 5.0],
        cl_max_clean: vec![1.5, 1.5],
        cl_max_neg: vec![],
        cm_ac: vec![],
        ac_frac: vec![],
        tail_cl_alpha_ratio: vec![r, r],
    });
    c
}

#[test]
fn the_published_lift_slope_rise_agrees_with_the_helmbold_form() {
    let a = |beta: f64| 2.0 * PI * 3.0 / (2.0 + (4.0 + (3.0 * beta).powi(2)).sqrt());
    close(FIN_RATIO_M08, a(0.6) / a(1.0), 0.01);
}

#[test]
fn rudder_reversal_and_engine_failure_fin_loads_take_the_mach_slope_ratio() {
    let base = transport_oei();
    let r = FIN_RATIO_M08;
    let mach = with_ratio(base.clone(), r);
    // 25.353: every fin force is proportional to the slopes.
    let (a, b) = (
        yaw::rudder_reversal(&base).unwrap(),
        yaw::rudder_reversal(&mach).unwrap(),
    );
    assert_eq!(a.cases.len(), b.cases.len());
    for (x, y) in a.cases.iter().zip(&b.cases) {
        close(y.ultimate_n, r * x.ultimate_n, 1e-12);
    }
    assert!(b.assumptions.iter().any(|s| s.contains("25.321(b)")));
    // 25.367: the same as raising the fin and rudder slopes by the ratio.
    let mut scaled = base.clone();
    let vt = scaled.surfaces.iter().find(|s| s.name == "vtail").unwrap();
    let slope = alder_core::tail::helmbold_slope(vt.span_m * vt.span_m / vt.area_m2);
    let rudder = scaled.rudder.as_mut().unwrap();
    rudder.cl_alpha_per_rad = Some(r * rudder.cl_alpha_per_rad.unwrap_or(slope));
    rudder.cl_delta_per_rad *= r;
    let (m, s) = (
        engine_failure::compute(&mach).unwrap(),
        engine_failure::compute(&scaled).unwrap(),
    );
    let plain = engine_failure::compute(&base).unwrap();
    for ((x, y), z) in m.cases.iter().zip(&s.cases).zip(&plain.cases) {
        close(x.fin_force_n, y.fin_force_n, 1e-9);
        assert!((x.fin_force_n - z.fin_force_n).abs() > 1e-3 * z.fin_force_n.abs());
    }
}
