//! `aero.span_loading = "weissinger"`: the span loading against NACA Report 921 and the wind-tunnel
//! pressure measurements of NACA TN 1476, and the wing loads that use it. Sources, page numbers and
//! reading uncertainties are in `docs/src/validation/wing_aero.md`.

use alder_core::contract::{
    Compressibility, Contract, FlapGeometry, FlapPhase, FlapSetting, HighLift,
    SectionalDistribution, SpanLoading,
};
use alder_core::span_load::{weissinger, Input};
use alder_core::units::G0;
use alder_core::wing::{self, WingCase, WingLoads};
use alder_core::{highlift, vn};
use std::f64::consts::PI;

fn close(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} differs from {b}");
}

fn input(aspect: f64, taper: f64, sweep_qc: f64) -> Input {
    Input {
        aspect_ratio: aspect,
        taper,
        sweep_qc_rad: sweep_qc.to_radians(),
        tip_twist_rad: 0.0,
        mach: 0.0,
        section_slope_ratio: 1.0,
    }
}

// ------------------------------------------------------------------------------ published data

/// NACA TN 1476 (NTRS 19930082478), table I: quarter-chord sweep, aspect ratio, taper; lift-curve
/// slope per degree and spanwise centre of pressure, each as (Weissinger, experiment). The report
/// takes the section lift-curve slope as 0.103 per degree.
type Wing1476 = (f64, f64, f64, (f64, f64), (f64, f64));
#[rustfmt::skip]
const TN1476: [Wing1476; 5] = [
    (-45.2, 2.99, 0.376, (0.0450, 0.0422), (0.399, 0.401)),
    (-29.6, 4.45, 0.405, (0.0585, 0.0580), (0.403, 0.420)),
    (0.9, 4.47, 0.542, (0.0640, 0.0660), (0.425, 0.433)),
    (31.0, 4.66, 0.442, (0.0631, 0.0668), (0.440, 0.444)),
    (46.4, 3.45, 0.418, (0.0470, 0.0538), (0.442, 0.450)),
];

#[test]
fn centre_of_pressure_matches_naca_tn_1476() {
    for (sweep, aspect, taper, (cla_w, _), (cp_w, cp_x)) in TN1476 {
        let load = weissinger(&Input {
            section_slope_ratio: 0.103 * 180.0 / PI / (2.0 * PI),
            ..input(aspect, taper, sweep)
        });
        // The report's own Weissinger solution (seven points across the span).
        assert!(
            (load.eta_cp() - cp_w).abs() < 0.0035,
            "{sweep}: {} and {cp_w}",
            load.eta_cp()
        );
        // The measurement: never more than 0.017 of the semi-span, 0.009 on the swept-back wings,
        // where the method is below it.
        let miss = load.eta_cp() - cp_x;
        assert!(miss.abs() < 0.017, "{sweep}: {miss}");
        if sweep > 0.0 {
            assert!((-0.009..0.0).contains(&miss), "{sweep}: {miss}");
        }
        // Lift-curve slope, where the report's own solution is printed to about 1 %.
        if sweep < 40.0 {
            close(load.cl_alpha_per_rad * PI / 180.0, cla_w, 0.02);
        }
    }
}

/// NACA TN 1476, figure 2 (PDF p. 88), the measured loading `c cl / (c_mean CL)` of the two
/// swept-back wings, digitised (about +/-0.015).
const ETA_1476: [f64; 6] = [0.35, 0.45, 0.55, 0.65, 0.75, 0.85];
const MEASURED_31: [f64; 6] = [1.19, 1.14, 1.07, 0.985, 0.88, 0.743];
const MEASURED_46: [f64; 6] = [1.164, 1.146, 1.107, 1.02, 0.92, 0.78];

#[test]
fn span_loading_matches_the_measured_loading_of_naca_tn_1476() {
    for (row, measured) in [(TN1476[3], MEASURED_31), (TN1476[4], MEASURED_46)] {
        let (sweep, aspect, taper, ..) = row;
        let load = weissinger(&Input {
            section_slope_ratio: 0.103 * 180.0 / PI / (2.0 * PI),
            ..input(aspect, taper, sweep)
        });
        for (eta, m) in ETA_1476.into_iter().zip(measured) {
            let got = load.additional(eta);
            assert!((got - m).abs() < 0.035, "{sweep}, eta {eta}: {got} and {m}");
        }
    }
}

/// NACA Report 921, figure 5 (printed p. 45), digitised: aspect ratio, taper, quarter-chord sweep,
/// Mach, spanwise centre of pressure. The chart is the report's seven-point solution, which lies
/// slightly above the converged one.
#[rustfmt::skip]
const R921: [(f64, f64, f64, f64, f64); 5] = [
    (6.0, 0.5, 35.0, 0.0, 0.4533),
    (6.0, 0.5, 35.0, 0.8, 0.4525),
    (7.5, 0.5, 25.0, 0.0, 0.4537),
    (7.5, 0.5, 25.0, 0.8, 0.4490),
    (4.5, 0.25, 35.0, 0.0, 0.4323),
];

#[test]
fn centre_of_pressure_is_within_3_percent_of_naca_report_921() {
    let expected = [-1.8, -1.3, -2.7, -1.4, -0.9];
    for ((aspect, taper, sweep, mach, reference), want) in R921.into_iter().zip(expected) {
        let load = weissinger(&Input {
            mach,
            ..input(aspect, taper, sweep)
        });
        let got = (load.eta_cp() / reference - 1.0) * 100.0;
        assert!(
            (got - want).abs() < 0.2,
            "A {aspect}, M {mach}: {got:.2} % instead of {want} %"
        );
    }
}

/// NACA Report 921, figure 7 (printed p. 47): basic loading `c cl / c_mean` per degree of twist of an
/// unswept wing of aspect ratio 6 and taper 0.5, digitised (about +/-0.0003): eta, the report's
/// Weissinger curve, Falkner's lifting-surface curve.
#[rustfmt::skip]
const FIG7: [(f64, f64, f64); 6] = [
    (0.0, 0.0207, 0.0168),
    (0.2, 0.0149, 0.0128),
    (0.4, 0.0022, 0.0032),
    (0.6, -0.0090, -0.0074),
    (0.8, -0.0138, -0.0130),
    (0.9, -0.0131, -0.0112),
];

#[test]
fn twist_loading_lies_by_the_two_lifting_surface_curves_of_naca_report_921() {
    // Washout of one degree.
    let load = weissinger(&Input {
        tip_twist_rad: -PI / 180.0,
        ..input(6.0, 0.5, 0.0)
    });
    for (eta, w, f) in FIG7 {
        let got = load.basic(eta);
        assert!(
            got >= w.min(f) - 0.0019 && got <= w.max(f) + 0.0019,
            "eta {eta}: {got}, curves {w} and {f}"
        );
    }
}

// ------------------------------------------------------------------------------ wing loads

fn example(text: &str) -> Contract {
    Contract::from_toml_str(text).expect("example")
}

fn light_twin() -> Contract {
    example(include_str!("../../../examples/light_twin_far23.toml"))
}

fn transport() -> Contract {
    example(include_str!("../../../examples/transport_far25.toml"))
}

fn with_method(mut c: Contract, m: SpanLoading) -> Contract {
    c.aero.as_mut().unwrap().span_loading = Some(m);
    c
}

fn swept(mut c: Contract, twist: f64) -> Contract {
    let s = c.surfaces.iter_mut().find(|s| s.name == "wing").unwrap();
    s.sweep_le_deg = 32.0;
    s.tip_twist_deg = (twist != 0.0).then_some(twist);
    c
}

fn loads(c: &Contract) -> WingLoads {
    wing::compute(c, &vn::compute(c).unwrap()).unwrap()
}

fn airload(k: &WingCase) -> &alder_core::wing::Resultant {
    &k.components
        .iter()
        .find(|x| x.name == "wing aerodynamic lift")
        .expect("lift component")
        .root
}

#[test]
fn the_default_is_schrenk() {
    let c = swept(transport(), 0.0);
    let (a, b) = (
        loads(&c),
        loads(&with_method(c.clone(), SpanLoading::Schrenk)),
    );
    assert_eq!(a, b);
    assert!(!a.weissinger);
}

#[test]
fn weissinger_moves_the_load_of_a_swept_wing_outboard_and_drops_the_warning() {
    let c = swept(transport(), 0.0);
    let (s, w) = (
        loads(&c),
        loads(&with_method(c.clone(), SpanLoading::Weissinger)),
    );
    assert!(w.weissinger);
    assert!(s.issues.iter().any(|i| i.message.contains("ignores sweep")));
    assert!(!w.issues.iter().any(|i| i.message.contains("ignores sweep")));
    assert!(w
        .assumptions
        .iter()
        .any(|a| a.contains("Weissinger's L-method")));
    assert_eq!(s.cases.len(), w.cases.len());
    let wing_s = c.surfaces.iter().find(|x| x.name == "wing").unwrap();
    let aspect = wing_s.span_m.powi(2) / wing_s.area_m2;
    let sweep = (wing_s.sweep_le_deg.to_radians().tan()
        - (1.0 - wing_s.taper) / (aspect * (1.0 + wing_s.taper)))
        .atan()
        .to_degrees();
    let cp = weissinger(&input(aspect, wing_s.taper, sweep)).eta_cp();
    for (a, b) in s.cases.iter().zip(&w.cases) {
        // The same total; the aerodynamic centre moves with the centre of pressure, and the split
        // between wing and tail with it.
        close(
            b.wing_lift_n + b.tail_load_n,
            a.wing_lift_n + a.tail_load_n,
            1e-9,
        );
        let (la, lb) = (airload(a), airload(b));
        // A zero-g point has no airload to place.
        if a.wing_lift_n.abs() < 1.0 {
            continue;
        }
        close(lb.shear_n / b.wing_lift_n, la.shear_n / a.wing_lift_n, 1e-9);
        assert!(lb.mx_nm / lb.shear_n > la.mx_nm / la.shear_n);
        close(lb.mx_nm / lb.shear_n / (0.5 * wing_s.span_m), cp, 2e-3);
    }
}

#[test]
fn compressibility_stretches_the_wing_at_the_case_mach_number() {
    let mut c = with_method(swept(transport(), 0.0), SpanLoading::Weissinger);
    c.compressibility = Some(Compressibility {
        mach: vec![0.0, 0.9],
        cl_alpha_per_rad: vec![5.0, 5.0],
        cl_max_clean: vec![1.5, 1.5],
        cl_max_neg: vec![],
        cm_ac: vec![],
        ac_frac: vec![],
        tail_cl_alpha_ratio: vec![],
    });
    let w = loads(&c);
    let wing_s = c.surfaces.iter().find(|x| x.name == "wing").unwrap();
    let aspect = wing_s.span_m.powi(2) / wing_s.area_m2;
    let sweep = (wing_s.sweep_le_deg.to_radians().tan()
        - (1.0 - wing_s.taper) / (aspect * (1.0 + wing_s.taper)))
        .atan()
        .to_degrees();
    for k in w.cases.iter().filter(|k| k.wing_lift_n.abs() > 1.0) {
        let l = airload(k);
        let cp = weissinger(&Input {
            mach: k.mach.unwrap(),
            ..input(aspect, wing_s.taper, sweep)
        })
        .eta_cp();
        close(l.mx_nm / l.shear_n / (0.5 * wing_s.span_m), cp, 2e-3);
    }
    assert!(w
        .assumptions
        .iter()
        .any(|a| a.contains("(Weissinger) takes the Prandtl-Glauert stretch")));
}

#[test]
fn washout_adds_a_couple_that_the_tail_balances_and_relieves_the_root() {
    let flat = with_method(swept(transport(), 0.0), SpanLoading::Weissinger);
    let twisted = with_method(swept(transport(), -4.0), SpanLoading::Weissinger);
    let (a, b) = (loads(&flat), loads(&twisted));
    let v = vn::compute(&twisted).unwrap();
    for (x, y) in a.cases.iter().zip(&b.cases) {
        assert_eq!(x.label, y.label);
        let basic = &y
            .components
            .iter()
            .find(|k| k.name == "wing twist lift (zero net)")
            .expect("twist component")
            .root;
        // No net lift; inboard up and outboard down, so the root bending falls; on a swept-back wing
        // that lift is forward of the lift it takes away: nose-up.
        assert!(basic.shear_n.abs() < 1e-6 * y.wing_lift_n.abs().max(1.0));
        assert!(basic.mx_nm < 0.0 && basic.my_nm > 0.0);
        close(
            y.wing_lift_n + y.tail_load_n,
            x.wing_lift_n + x.tail_load_n,
            1e-9,
        );
        assert!((y.tail_load_n - x.tail_load_n).abs() > 100.0);
        // The same tail load as the balance that the tail, pitch and flight-load commands use.
        let cond = alder_core::loading::conditions(&twisted)
            .into_iter()
            .find(|c| c.name == y.condition)
            .unwrap();
        let bal = wing::balancing_tail_load(
            &twisted,
            b.cm_ac,
            cond.cg_m[0],
            cond.mass_kg,
            y.n,
            y.v_eas_ms,
        )
        .unwrap();
        close(bal, y.tail_load_n, 1e-9);
        close(y.wing_lift_n + y.tail_load_n, y.n * y.mass_kg * G0, 1e-9);
    }
    assert!(!v.diagrams.is_empty());
}

#[test]
fn schrenk_says_that_it_ignores_the_twist() {
    let flat = loads(&swept(transport(), 0.0));
    let twisted = loads(&swept(transport(), -4.0));
    assert_eq!(flat.cases, twisted.cases);
    assert!(twisted
        .issues
        .iter()
        .any(|i| i.path.ends_with("tip_twist_deg")));
    assert!(!flat
        .issues
        .iter()
        .any(|i| i.path.ends_with("tip_twist_deg")));
}

#[test]
fn sectional_data_take_the_place_of_either_method() {
    let mut c = swept(transport(), -4.0);
    c.aero
        .as_mut()
        .unwrap()
        .sectional
        .push(SectionalDistribution {
            surface: "wing".into(),
            source: "panel run 1".into(),
            at_cl: 1.0,
            eta: vec![0.0, 1.0],
            cl_c_over_cref: vec![1.0, 0.2],
            cm_c4: vec![],
        });
    let (a, b) = (
        loads(&c),
        loads(&with_method(c.clone(), SpanLoading::Weissinger)),
    );
    assert_eq!(a.cases, b.cases);
    assert!(!b.weissinger);
    assert!(b
        .issues
        .iter()
        .any(|i| i.message.contains("instead of Weissinger")));
}

fn with_flaps(mut c: Contract) -> Contract {
    c.high_lift = Some(HighLift {
        flap_settings: vec![FlapSetting {
            name: "landing".into(),
            phase: FlapPhase::Landing,
            v_design_eas_ms: 60.0,
            v_operating_eas_ms: Some(55.0),
            automatic: false,
            cl_max: 2.2,
            delta_cl: 0.7,
            cm_ac: -0.2,
            cl_alpha_per_rad: None,
            cn_flap: Some(1.2),
            cp_chord_frac: Some(0.4),
        }],
        flap: Some(FlapGeometry {
            eta_start: 0.1,
            eta_end: 0.6,
            area_m2: 1.0,
            chord_m: 0.3,
            hinge_chord_frac: Some(0.1),
            actuator_arm_m: Some(0.06),
            support_eta: Some([0.15, 0.55]),
        }),
        speed_devices: Vec::new(),
    });
    c
}

#[test]
fn flap_cases_use_the_method_and_the_twist() {
    let run = |c: &Contract| highlift::compute(c).unwrap().cases;
    let schrenk = with_flaps(swept(light_twin(), 0.0));
    let flat = with_method(schrenk.clone(), SpanLoading::Weissinger);
    let twisted = with_method(
        with_flaps(swept(light_twin(), -4.0)),
        SpanLoading::Weissinger,
    );
    let (s, a, b) = (run(&schrenk), run(&flat), run(&twisted));
    for ((s, a), b) in s.iter().zip(&a).zip(&b) {
        // The method moves the lift along the span, and so the aerodynamic centre of a swept wing;
        // the twist also changes the balance.
        close(
            a.wing_lift_n + a.tail_load_n,
            s.wing_lift_n + s.tail_load_n,
            1e-9,
        );
        assert!(a.root_bending_nm != s.root_bending_nm);
        close(
            b.wing_lift_n + b.tail_load_n,
            a.wing_lift_n + a.tail_load_n,
            1e-9,
        );
        assert!((b.tail_load_n - a.tail_load_n).abs() > 10.0);
        assert!(b.root_bending_nm < a.root_bending_nm);
    }
}
