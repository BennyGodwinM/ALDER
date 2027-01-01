//! 23.371(b), (c) category cases, 25.363(a) yaw factor, 25.361(b) APU and designer angular conditions.
use alder_core::contract::{AngularCondition, Category, Contract, Propulsor, PropulsorKind};
use alder_core::{engine, loading, vn};

const G: f64 = 9.80665;

fn c23() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    for p in c.propulsion.iter_mut() {
        p.rpm = Some(2575.0);
        p.prop_polar_inertia_kgm2 = Some(4.0);
        p.max_continuous_rpm = Some(2400.0);
    }
    c
}

fn c25() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap()
}

fn run(c: &Contract) -> engine::EngineLoads {
    engine::compute(c, &vn::compute(c).unwrap(), Some(6)).unwrap()
}

/// 23.371(b): the (a)(2) rates (yaw 2.5, pitch 1.0 rad/s) at the limit load factor of the category.
#[test]
fn aerobatic_adds_the_combined_rate_row_at_the_limit_load_factor() {
    let mut c = c23();
    c.aircraft.category = Category::GaAerobatic;
    let v = vn::compute(&c).unwrap();
    let e = engine::compute(&c, &v, Some(6)).unwrap();
    let g = e.gyro.iter().find(|g| g.clause == "23.371(b)").unwrap();
    assert!(g.load_factor > 2.5);
    assert!((g.load_factor - v.n_pos).abs() < 1e-12);
    assert_eq!((g.pitch_rate_rad_s, g.yaw_rate_rad_s), (1.0, 2.5));
    // Hand value: H = 4 x 2 pi 2400/60 = 1005.3096; resultant H sqrt(1 + 6.25) = 2706.8 N m.
    assert!((g.resultant_nm - 2706.8).abs() < 0.1);
    assert!((g.vertical_n - v.n_pos * 190.0 * G).abs() < 1e-6);
    assert!(e.issues.iter().any(|i| i.message.contains("23.371(b)")));
    // The normal category has no such row.
    assert!(!run(&c23()).gyro.iter().any(|g| g.clause == "23.371(b)"));
}

/// 23.371(c): commuter category, vertical inertia at the largest positive gust load factor.
#[test]
fn commuter_adds_the_gust_load_factor_case() {
    let mut c = c23();
    c.aircraft.category = Category::Commuter;
    let v = vn::compute(&c).unwrap();
    let ng = v
        .diagrams
        .iter()
        .flat_map(|d| d.points.iter())
        .filter(|p| p.kind == vn::PointKind::Gust && p.n > 0.0)
        .map(|p| p.n)
        .fold(0.0_f64, f64::max);
    assert!(ng > 1.0);
    let e = engine::compute(&c, &v, Some(6)).unwrap();
    let k = e
        .cases
        .iter()
        .find(|k| k.clause == "23.371(c), 23.341" && k.engine == "engine left")
        .unwrap();
    assert!((k.vertical_n - ng * 190.0 * G).abs() < 1e-6);
    // The lateral gust of 23.443: fin side force / airplane weight, on the engine mass, with 1 g.
    let lat = e
        .cases
        .iter()
        .find(|k| k.clause == "23.371(c), 23.443" && k.engine == "engine left")
        .unwrap();
    assert!((lat.vertical_n - 190.0 * G).abs() < 1e-6);
    assert!(lat.side_n > 0.0 && lat.side_n < 3.0 * 190.0 * G);
    assert!(!run(&c23())
        .cases
        .iter()
        .any(|k| k.clause.starts_with("23.371(c)")));
}

/// 25.363(a): lateral factor of the yaw conditions. The 25.351(a) rudder-displaced case at VA gives
/// F = q S CL_delta delta with q = 0.5 rho0 VA^2; n_y = F / (m g) for the lightest condition.
#[test]
fn yaw_factor_governs_the_part25_side_load_when_larger() {
    let mut c = c25();
    let r = c.rudder.as_ref().unwrap().clone();
    let vt = c
        .surfaces
        .iter()
        .find(|s| s.kind == alder_core::contract::SurfaceKind::Vtail)
        .unwrap()
        .clone();
    let va = c.speeds.va_eas_ms.unwrap();
    let f = 0.5
        * 1.225
        * va
        * va
        * vt.area_m2
        * r.cl_delta_per_rad
        * r.deflection_va_deg.unwrap().to_radians();
    let m_min = loading::conditions(&c)
        .iter()
        .map(|k| k.mass_kg)
        .fold(f64::MAX, f64::min);
    let ny = f / (m_min * G);
    let e = run(&c);
    let k = e
        .cases
        .iter()
        .find(|k| k.clause == "25.363(a)" && k.engine == "engine left")
        .unwrap();
    let n_min = (e.n_a / 3.0).max(1.33);
    let expect = ny.max(n_min);
    assert!(
        (k.side_n - expect * 2500.0 * G).abs() / k.side_n < 0.01,
        "{} vs {}",
        k.side_n,
        expect * 2500.0 * G
    );
    // Without [rudder] the minimum applies, with a warning.
    c.rudder = None;
    let e = run(&c);
    let k = e.cases.iter().find(|k| k.clause == "25.363(a)").unwrap();
    assert!((k.side_n - n_min * 2500.0 * G).abs() < 1e-6);
    assert!(e.issues.iter().any(|i| i.message.contains("25.363(a)")));
}

/// 25.361(b): APU mounts carry 1 g with the sudden-deceleration and maximum-acceleration torques.
#[test]
fn apu_gets_the_25_361_b_cases() {
    let mut c = c25();
    c.propulsion.push(Propulsor {
        mount_modes: Vec::new(),
        engine_failure: None,
        name: "APU".into(),
        inertia_kgm2: None,
        kind: PropulsorKind::Apu,
        position_m: [20.0, 0.0, 0.5],
        mass_kg: 150.0,
        power_w: None,
        thrust_n: None,
        max_continuous_thrust_n: None,
        prop_diameter_m: None,
        rpm: None,
        flap_area_in_slipstream_m2: None,
        prop_polar_inertia_kgm2: None,
        propeller_blades: None,
        max_continuous_rpm: None,
        rotation_sense: None,
        max_accelerating_torque_nm: Some(900.0),
        sudden_stop_torque_nm: Some(2400.0),
        engine_failure_torque_nm: None,
        rotor_polar_inertia_kgm2: None,
        max_rotor_rpm: None,
        limit_torque_factor: None,
        prop_normal_force_n: None,
        failure_loads: vec![],
    });
    let e = run(&c);
    let b1 = e
        .cases
        .iter()
        .find(|k| k.engine == "APU" && k.clause == "25.361(b)(1)")
        .unwrap();
    let b2 = e
        .cases
        .iter()
        .find(|k| k.engine == "APU" && k.clause == "25.361(b)(2)")
        .unwrap();
    assert_eq!((b1.torque_nm, b2.torque_nm), (2400.0, 900.0));
    assert!((b1.vertical_n - 150.0 * G).abs() < 1e-9);
    assert!((b2.vertical_n - 150.0 * G).abs() < 1e-9);
    // The APU also has a side load case and no engine-only cases.
    assert!(e
        .cases
        .iter()
        .any(|k| k.engine == "APU" && k.clause == "25.363(a)"));
    assert!(!e
        .cases
        .iter()
        .any(|k| k.engine == "APU" && k.clause.starts_with("25.362")));
    assert!(!e
        .cases
        .iter()
        .any(|k| k.engine == "APU" && k.clause.starts_with("25.361(a)")));
}

/// Designer angular conditions: moment = H x rate for each rotating engine.
#[test]
fn designer_angular_conditions_give_gyroscopic_rows() {
    let mut c = c23();
    c.angular_conditions.push(AngularCondition {
        name: "rudder kick at VA".into(),
        clause: "23.441".into(),
        pitch_rate_rad_s: 0.0,
        yaw_rate_rad_s: 0.4,
        load_factor: 1.5,
    });
    let e = run(&c);
    let g = e
        .gyro
        .iter()
        .find(|g| g.label == "rudder kick at VA" && g.engine == "engine left")
        .unwrap();
    assert!(g.clause.starts_with("23.441"));
    // H = 4 x 2 pi 2400/60 = 1005.3096; pitching moment from the yaw rate = 1005.3096 x 0.4 = 402.12 N m.
    assert!((g.pitching_moment_nm - 402.1239).abs() < 1e-3);
    assert_eq!(g.yawing_moment_nm, 0.0);
    assert!((g.vertical_n - 1.5 * 190.0 * G).abs() < 1e-6);
}

#[test]
fn implausible_designer_rate_is_rejected() {
    let mut c = c23();
    c.angular_conditions.push(AngularCondition {
        name: "bad".into(),
        clause: "25.351".into(),
        pitch_rate_rad_s: 45.0,
        yaw_rate_rad_s: 0.0,
        load_factor: 1.0,
    });
    let issues = alder_core::contract::validate(&c);
    assert!(issues
        .iter()
        .any(|i| i.path == "angular_conditions[0].pitch_rate_rad_s"));
}
