//! The fuselage pitching moment of `aero.body_cm0` and `aero.body_dcm_dcl` (contract 0.45) in the pitch balance.
//! The data are synthetic; the comparison with flight measurements is in `validation_tail_loads.rs`.

use alder_core::contract::{validate, Contract, Longitudinal, PitchControl, Severity, SurfaceKind};
use alder_core::wing::{balancing_tail_load, body_moment_note, WingLoads};
use alder_core::{fuselage, loading, tail, vn, wing};

const RHO0: f64 = 1.225;
const G0: f64 = 9.806_65;
const CM0: f64 = -0.04;
const K: f64 = 0.10;

/// Wing MAC, its quarter point and the tail's, by hand (see `flight_effects.rs`).
const MAC_M: f64 = 1.469_136;
const X_WING_M: f64 = 0.460_405;
const X_TAIL_M: f64 = 5.909_886;

fn base() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap()
}

/// The light twin with a `[fuselage]`, for the free-body loads.
fn with_fuselage() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_gear_far23.toml")).unwrap()
}

fn with_body(cm0: f64, k: f64) -> Contract {
    add_body(base(), cm0, k)
}

fn add_body(mut c: Contract, cm0: f64, k: f64) -> Contract {
    let a = c.aero.as_mut().unwrap();
    a.body_cm0 = Some(cm0);
    a.body_dcm_dcl = Some(k);
    c
}

fn run(c: &Contract) -> WingLoads {
    wing::compute(c, &vn::compute(c).unwrap()).unwrap()
}

fn area(c: &Contract) -> f64 {
    c.surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .unwrap()
        .area_m2
}

#[test]
fn a_zero_fuselage_moment_changes_no_load() {
    let (a, b) = (run(&base()), run(&with_body(0.0, 0.0)));
    for (x, y) in a.cases.iter().zip(&b.cases) {
        assert_eq!(x, y);
    }
}

/// Moment equilibrium about the CG, written out: the wing lift at the wing aerodynamic centre, the fuselage
/// moment `q S c (cm0 + k CL)` with the lift coefficient of the wing-body lift, and the tail lift at its own.
#[test]
fn every_wing_case_is_in_moment_equilibrium_with_the_fuselage_moment() {
    let c = with_body(CM0, K);
    let w = run(&c);
    let s = area(&c);
    let cm_ac = w.cm_ac;
    let conds = loading::conditions(&c);
    for k in &w.cases {
        let cg = conds.iter().find(|x| x.name == k.condition).unwrap().cg_m[0];
        let q = 0.5 * RHO0 * k.v_eas_ms * k.v_eas_ms;
        let body = q * s * MAC_M * CM0 + K * MAC_M * k.wing_lift_n;
        assert!(
            (k.body_moment_nm - body).abs() < 0.5,
            "{} {}",
            k.body_moment_nm,
            body
        );
        let moment = cm_ac * q * s * MAC_M + body + k.wing_lift_n * (cg - X_WING_M)
            - k.tail_load_n * (X_TAIL_M - cg);
        assert!(moment.abs() < 1.0, "{}: {moment}", k.label);
        assert!((k.wing_lift_n + k.tail_load_n - k.n * k.mass_kg * G0).abs() < 1e-6);
        // The commands' other balance is the same.
        let b = balancing_tail_load(&c, cm_ac, cg, k.mass_kg, k.n, k.v_eas_ms).unwrap();
        assert!((b - k.tail_load_n).abs() < 1e-6, "{}", k.label);
    }
}

/// A fuselage that moves the aerodynamic centre forward adds `n W dx / (l + dx)` to the up tail load.
#[test]
fn a_forward_aerodynamic_centre_raises_the_up_tail_load() {
    let (c, cg, m, v) = (with_body(0.0, K), 1.0, 1500.0, 60.0);
    let load = |c: &Contract, n: f64| balancing_tail_load(c, 0.0, cg, m, n, v).unwrap();
    let (dx, l) = (K * MAC_M, X_TAIL_M - X_WING_M);
    let n = 3.8;
    let want = n * m * G0 * (cg - (X_WING_M - dx)) / (l + dx);
    assert!((load(&c, n) - want).abs() < 0.01);
    assert!(load(&c, n) > load(&base(), n));
}

#[test]
fn the_fuselage_free_body_closes_with_the_moment_as_its_own_load() {
    let c = add_body(with_fuselage(), CM0, K);
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let t = tail::compute(&c, &v, &w).unwrap();
    let f = fuselage::compute(&c, &w, Some(&t)).unwrap();
    assert!(!f
        .issues
        .iter()
        .any(|i| i.message.contains("does not close")));
    assert!(f.cases.iter().any(|k| k
        .loads
        .iter()
        .any(|l| l.name == "fuselage aerodynamic pitching moment" && l.couple_nm != 0.0)));
}

/// `cm_ac_flaps` is a wing-body value: `body_cm0` is not added to it, the change with lift still is.
#[test]
fn flap_cases_take_only_the_change_with_lift() {
    let flaps = |cm0: f64| {
        let mut c = with_body(cm0, K);
        c.speeds.vf_eas_ms = Some(55.0);
        c.aero.as_mut().unwrap().cm_ac_flaps = Some(-0.25);
        let v = vn::compute(&c).unwrap();
        let w = wing::compute(&c, &v).unwrap();
        let t = tail::compute(&c, &v, &w).unwrap();
        t.cases
            .iter()
            .find(|k| k.label.ends_with("flaps balancing VF n=2"))
            .unwrap()
            .total_n
    };
    assert!((flaps(CM0) - flaps(0.0)).abs() < 1e-9);
    let c = with_body(0.0, K);
    let cond = &loading::conditions(&c)[0];
    let want = balancing_tail_load(&c, -0.25, cond.cg_m[0], cond.mass_kg, 2.0, 55.0).unwrap();
    assert!((flaps(CM0) - want).abs() < 1e-9);
}

/// With both given, the balance takes `aero.body_*` and not the `[longitudinal]` normal force a second time.
#[test]
fn the_longitudinal_normal_force_is_not_counted_twice() {
    let thrust = |c: &mut Contract| {
        for p in &mut c.propulsion {
            p.max_continuous_thrust_n = Some(3000.0);
        }
    };
    let mut a = with_body(CM0, K);
    thrust(&mut a);
    let mut b = a.clone();
    b.longitudinal = Some(Longitudinal {
        fuselage_normal_force_slope_per_rad: Some(0.5),
        fuselage_ac_x_m: Some(-1.0),
        ..Longitudinal::default()
    });
    for (x, y) in run(&a).cases.iter().zip(&run(&b).cases) {
        assert_eq!(x.tail_load_n, y.tail_load_n);
    }
    assert!(validate(&b)
        .iter()
        .any(|i| i.severity == Severity::Warning && i.path == "aero.body_dcm_dcl"));
}

#[test]
fn both_values_are_needed_and_checked() {
    let error = |c: &Contract, path: &str| {
        validate(c)
            .iter()
            .any(|i| i.severity == Severity::Error && i.path == path)
    };
    let mut c = base();
    c.aero.as_mut().unwrap().body_cm0 = Some(CM0);
    assert!(error(&c, "aero.body_dcm_dcl"));
    let mut c = base();
    c.aero.as_mut().unwrap().body_dcm_dcl = Some(K);
    assert!(error(&c, "aero.body_cm0"));
    assert!(error(&with_body(f64::NAN, K), "aero.body_cm0"));
    assert!(error(&with_body(CM0, 1.5), "aero.body_dcm_dcl"));
    assert!(validate(&with_body(CM0, -0.05))
        .iter()
        .any(|i| i.severity == Severity::Warning && i.path == "aero.body_dcm_dcl"));
    assert!(validate(&with_body(CM0, K))
        .iter()
        .all(|i| !i.path.starts_with("aero.body")));
}

#[test]
fn the_output_says_whether_the_fuselage_moment_is_in() {
    let c = with_fuselage();
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let t = tail::compute(&c, &v, &w).unwrap();
    let f = fuselage::compute(&c, &w, Some(&t)).unwrap();
    for a in [&w.assumptions, &t.assumptions, &f.assumptions] {
        assert!(a.iter().any(|s| s.contains("is NOT included")), "{a:?}");
    }
    assert!(!wing::to_json(&w).contains("body_moment_nm"));
    let with = with_body(CM0, K);
    assert!(body_moment_note(&with).starts_with("Fuselage pitching moment in the pitch balance"));
    assert!(wing::to_json(&run(&with)).contains("body_moment_nm"));
}

/// `alder pitch` and `alder mil-pitch-derived`: the balancing part of the manoeuvre tail load carries the
/// fuselage moment, and the inertia part acts over the arm from the wing-body aerodynamic centre.
#[test]
fn pitch_manoeuvres_balance_with_the_fuselage_moment() {
    let run = |cm0: f64, k: f64| {
        let mut c = add_body(base(), cm0, k);
        c.pitch_control = Some(PitchControl {
            max_deflection_deg: 25.0,
            max_deflection_nose_down_deg: Some(15.0),
            deflection_va_deg: None,
            deflection_vc_deg: None,
            deflection_vd_deg: None,
            max_rate_deg_s: None,
            cm_delta_per_rad: 1.5,
            cm_alpha_per_rad: -1.2,
            cm_q_per_rad: -20.0,
            cl_alpha_per_rad: Some(5.5),
            cl_delta_per_rad: Some(-0.3),
            mistrim: None,
            system_input: None,
        });
        c.longitudinal = Some(Longitudinal {
            iyy_kgm2: Some(4000.0),
            ..Default::default()
        });
        let v = vn::compute(&c).unwrap();
        let w = wing::compute(&c, &v).unwrap();
        (alder_core::pitch::compute(&c, &v, &w).unwrap(), c, w)
    };
    let (p, c, w) = run(CM0, K);
    let conds = loading::conditions(&c);
    let m = &p.manoeuvres[0];
    let cg = conds.iter().find(|x| x.name == m.condition).unwrap().cg_m[0];
    let mass = conds
        .iter()
        .find(|x| x.name == m.condition)
        .unwrap()
        .mass_kg;
    for s in [&m.max_up, &m.max_down] {
        let want = balancing_tail_load(&c, w.cm_ac, cg, mass, s.n, m.v_eas_ms).unwrap();
        assert!(
            (s.balancing_n - want).abs() < 1e-6,
            "{} {want}",
            s.balancing_n
        );
    }
    let zero = run(0.0, 0.0).0;
    let z = &zero.manoeuvres[0];
    // Longer arm, same pitch acceleration and inertia: a smaller inertia load.
    let ratio = |x: &alder_core::pitch::PitchSample| x.inertial_n / x.pitch_accel_rad_s2;
    assert!(ratio(&m.max_up).abs() < ratio(&z.max_up).abs());
}
