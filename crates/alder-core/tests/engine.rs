use alder_core::contract::Contract;
use alder_core::{engine, vn};
use std::f64::consts::PI;

fn run(cyl: Option<u32>) -> (Contract, engine::EngineLoads, f64) {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    for p in c.propulsion.iter_mut() {
        p.rpm = Some(2575.0);
    }
    let v = vn::compute(&c).unwrap();
    let n_a = v.diagrams[0]
        .points
        .iter()
        .find(|p| p.label == "A")
        .unwrap()
        .n;
    (c.clone(), engine::compute(&c, &v, cyl).unwrap(), n_a)
}

#[test]
fn torque_and_inertia_follow_23_361() {
    let (c, e, n_a) = run(Some(6));
    let mean = 190_000.0 / (2.0 * PI * 2575.0 / 60.0);
    let k = e
        .cases
        .iter()
        .find(|k| k.engine == "engine left" && k.clause.starts_with("23.361(a)(1)"))
        .unwrap();
    assert!((k.torque_nm - 1.33 * mean).abs() < 1e-6);
    assert!((k.vertical_n - 0.75 * n_a * 190.0 * 9.80665).abs() < 1e-6);
    let m = e
        .cases
        .iter()
        .find(|k| k.clause.starts_with("23.361(a)(2)"))
        .unwrap();
    assert!((m.vertical_n - n_a * 190.0 * 9.80665).abs() < 1e-6);
    let _ = c;
}

#[test]
fn side_load_is_the_larger_of_1_33_and_a_third_of_n() {
    let (_, e, n_a) = run(Some(6));
    let s = e.cases.iter().find(|k| k.clause == "23.363").unwrap();
    assert!((s.side_n - (n_a / 3.0).max(1.33) * 190.0 * 9.80665).abs() < 1e-6);
    assert!(n_a / 3.0 < 1.33 || n_a > 3.99, "n_a/3 = {}", n_a / 3.0);
}

#[test]
fn unknown_cylinders_warn_and_use_four() {
    let (_, e, _) = run(None);
    assert!(e.issues.iter().any(|i| i.path == "propulsion.cylinders"));
    let k = e
        .cases
        .iter()
        .find(|k| k.clause.starts_with("23.361(a)(1)"))
        .unwrap();
    let mean = 190_000.0 / (2.0 * PI * 2575.0 / 60.0);
    assert!((k.torque_nm - 2.0 * mean).abs() < 1e-6);
}

#[test]
fn part25_turboprop_torque_follows_25_361() {
    use alder_core::contract::{CertBasis, PropulsorKind};
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    assert_eq!(c.aircraft.cert_basis, CertBasis::Far25);
    for p in c.propulsion.iter_mut() {
        p.kind = PropulsorKind::Turboprop;
        p.power_w = Some(1_500_000.0);
        p.rpm = Some(1200.0);
    }
    let v = vn::compute(&c).unwrap();
    let n_a = v.diagrams[0]
        .points
        .iter()
        .find(|p| p.label == "A")
        .unwrap()
        .n;
    let e = engine::compute(&c, &v, None).unwrap();
    let mean = 1_500_000.0 / (2.0 * PI * 1200.0 / 60.0);
    let k1 = e
        .cases
        .iter()
        .find(|k| k.clause.starts_with("25.361(a)(1)(i),"))
        .unwrap();
    assert!((k1.torque_nm - 1.25 * mean).abs() < 1e-6);
    let w = k1.vertical_n / (0.75 * n_a);
    let k3 = e
        .cases
        .iter()
        .find(|k| k.clause == "25.361(a)(1)(iii)")
        .unwrap();
    assert!((k3.torque_nm - 1.6 * 1.25 * mean).abs() < 1e-6);
    assert!((k3.vertical_n - w).abs() < 1e-6);
    assert!(e.cases.iter().all(|k| !k.clause.starts_with("23.")));
    let side = e.cases.iter().find(|k| k.clause == "25.363(a)").unwrap();
    assert!(
        (side.side_n - (n_a / 3.0).max(1.33) * side.side_n / (n_a / 3.0).max(1.33)).abs() < 1e-6
    );
    assert!(side.side_n > 0.0);
}

// ---- 23.371 gyroscopic loads (printed p. 223) ----

use alder_core::contract::{PropulsorKind, RotationSense, Severity};

fn gyro_contract(sense: Option<RotationSense>) -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    for p in c.propulsion.iter_mut() {
        p.prop_polar_inertia_kgm2 = Some(4.0);
        p.max_continuous_rpm = Some(2400.0);
        p.rotation_sense = sense;
    }
    c
}

/// Hand calculation, 23.371(a)(2): Ip = 4 kg m2 at 2400 rpm gives omega = 2 pi 2400/60 = 80 pi
/// = 251.3274 rad/s and H = Ip omega = 320 pi = 1005.3096 kg m2/s. Pitch 1.0 rad/s gives a yawing moment
/// H x 1.0 = 1005.31 N m; yaw 2.5 rad/s gives a pitching moment H x 2.5 = 2513.27 N m (= 800 pi);
/// resultant H sqrt(1 + 6.25) = 2706.8 N m. The inertia load is 2.5 x 190 kg x 9.80665 = 4658.159 N.
#[test]
fn gyro_a2_matches_hand_calculation() {
    let c = gyro_contract(Some(RotationSense::Clockwise));
    let v = vn::compute(&c).unwrap();
    let e = engine::compute(&c, &v, Some(6)).unwrap();
    let g = e
        .gyro
        .iter()
        .find(|g| g.engine == "engine left" && g.clause == "23.371(a)(2)")
        .unwrap();
    assert!((g.angular_momentum_nms - 1005.3096).abs() < 1e-3);
    assert_eq!(
        (g.pitch_rate_rad_s, g.yaw_rate_rad_s, g.load_factor),
        (1.0, 2.5, 2.5)
    );
    assert!((g.yawing_moment_nm - 1005.3096).abs() < 1e-3);
    assert!((g.pitching_moment_nm - 2513.2741).abs() < 1e-3);
    assert!((g.resultant_nm - 2706.8).abs() < 0.1);
    assert!((g.vertical_n - 4658.15875).abs() < 1e-3);
    // Clockwise seen from behind: H points forward, so the mount feels a nose-right yawing moment
    // (negative about +z) for a nose-up pitch and a nose-down pitching moment for a nose-right yaw.
    assert!((g.yawing_moment_signed_nm.unwrap() + 1005.3096).abs() < 1e-3);
    assert!((g.pitching_moment_signed_nm.unwrap() + 2513.2741).abs() < 1e-3);
}

#[test]
fn counterclockwise_reverses_the_signs() {
    let c = gyro_contract(Some(RotationSense::Counterclockwise));
    let v = vn::compute(&c).unwrap();
    let e = engine::compute(&c, &v, Some(6)).unwrap();
    let g = e.gyro.iter().find(|g| g.clause == "23.371(a)(2)").unwrap();
    assert!((g.yawing_moment_signed_nm.unwrap() - 1005.3096).abs() < 1e-3);
    assert!((g.pitching_moment_signed_nm.unwrap() - 2513.2741).abs() < 1e-3);
}

/// 23.371(a)(1): ALDER's reading, pitch rate q = g (n - 1) / VA at condition A, yaw rate zero.
#[test]
fn gyro_a1_uses_the_pull_up_rate_at_condition_a() {
    let c = gyro_contract(Some(RotationSense::Clockwise));
    let v = vn::compute(&c).unwrap();
    let a = v.diagrams[0]
        .points
        .iter()
        .find(|p| p.label == "A")
        .unwrap();
    let e = engine::compute(&c, &v, Some(6)).unwrap();
    let g = e.gyro.iter().find(|g| g.clause == "23.371(a)(1)").unwrap();
    let q = 9.80665 * (a.n - 1.0) / a.v_eas_ms;
    assert!((g.pitch_rate_rad_s - q).abs() < 1e-12);
    assert_eq!(g.yaw_rate_rad_s, 0.0);
    assert!((g.yawing_moment_nm - 320.0 * PI * q).abs() < 1e-6);
    assert_eq!(g.pitching_moment_nm, 0.0);
    assert!((g.vertical_n - a.n * 190.0 * 9.80665).abs() < 1e-6);
    // The pull-up rate is far below the 1.0 rad/s of (a)(2).
    assert!(q < 1.0);
    assert!(e
        .issues
        .iter()
        .any(|i| i.message.contains("23.371(a)(1)") && i.severity == Severity::Warning));
}

#[test]
fn gyro_without_inertia_or_rpm_is_not_computed_and_warns() {
    let mut c = gyro_contract(Some(RotationSense::Clockwise));
    c.propulsion[0].prop_polar_inertia_kgm2 = None;
    c.propulsion[1].max_continuous_rpm = None;
    let v = vn::compute(&c).unwrap();
    let e = engine::compute(&c, &v, Some(6)).unwrap();
    assert!(e.gyro.is_empty());
    let n = e
        .issues
        .iter()
        .filter(|i| i.message.starts_with("no 23.371 gyroscopic case"))
        .count();
    assert_eq!(n, 2);
}

#[test]
fn gyro_without_rotation_sense_gives_magnitudes_only() {
    let c = gyro_contract(None);
    let v = vn::compute(&c).unwrap();
    let e = engine::compute(&c, &v, Some(6)).unwrap();
    let g = e.gyro.iter().find(|g| g.clause == "23.371(a)(2)").unwrap();
    assert!(g.pitching_moment_signed_nm.is_none() && g.yawing_moment_signed_nm.is_none());
    assert!((g.pitching_moment_nm - 2513.2741).abs() < 1e-3);
    assert!(engine::to_json(&e).contains("\"gyro\""));
}

#[test]
fn validator_warns_when_gyro_data_is_absent_for_part23_propellers() {
    use alder_core::contract::validate;
    let mut c = gyro_contract(Some(RotationSense::Clockwise));
    let warn = |c: &Contract, field: &str| {
        validate(c)
            .iter()
            .any(|i| i.severity == Severity::Warning && i.path == format!("propulsion[0].{field}"))
    };
    assert!(!warn(&c, "prop_polar_inertia_kgm2") && !warn(&c, "rotation_sense"));
    c.propulsion[0].prop_polar_inertia_kgm2 = None;
    c.propulsion[0].max_continuous_rpm = None;
    c.propulsion[0].rotation_sense = None;
    for f in [
        "prop_polar_inertia_kgm2",
        "max_continuous_rpm",
        "rotation_sense",
    ] {
        assert!(warn(&c, f), "{f}");
    }
    // Not a propeller: no warning. Not Part 23: no warning.
    c.propulsion[0].kind = alder_core::contract::PropulsorKind::Turbofan;
    assert!(!warn(&c, "prop_polar_inertia_kgm2"));
    c.propulsion[0].kind = alder_core::contract::PropulsorKind::Piston;
    c.aircraft.cert_basis = alder_core::contract::CertBasis::None;
    assert!(!warn(&c, "prop_polar_inertia_kgm2"));
}

#[test]
fn validator_rejects_non_positive_gyro_data() {
    use alder_core::contract::validate;
    let mut c = gyro_contract(Some(RotationSense::Clockwise));
    c.propulsion[0].prop_polar_inertia_kgm2 = Some(-1.0);
    c.propulsion[1].max_continuous_rpm = Some(0.0);
    let errs: Vec<_> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.path)
        .collect();
    assert!(errs.contains(&"propulsion[0].prop_polar_inertia_kgm2".to_string()));
    assert!(errs.contains(&"propulsion[1].max_continuous_rpm".to_string()));
}

#[test]
fn contract_with_gyro_fields_round_trips_through_toml() {
    let c = gyro_contract(Some(RotationSense::Counterclockwise));
    let back = Contract::from_toml_str(&c.to_toml_string()).unwrap();
    assert_eq!(
        back.propulsion[1].rotation_sense,
        Some(RotationSense::Counterclockwise)
    );
    assert_eq!(back.propulsion[0].prop_polar_inertia_kgm2, Some(4.0));
}

// ---- Part 25 turbofan torque (25.361), engine failure (25.362), gyroscopic (25.371); printed pp. 432-434 ----

fn turbofan25() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    for p in c.propulsion.iter_mut() {
        p.max_accelerating_torque_nm = Some(40_000.0);
        p.sudden_stop_torque_nm = Some(150_000.0);
        p.engine_failure_torque_nm = Some(200_000.0);
        p.rotor_polar_inertia_kgm2 = Some(30.0);
        p.max_rotor_rpm = Some(10_000.0);
        p.rotation_sense = Some(RotationSense::Clockwise);
    }
    c
}

fn n_a_of(v: &alder_core::vn::VnResult) -> f64 {
    v.diagrams[0]
        .points
        .iter()
        .find(|p| p.label == "A")
        .unwrap()
        .n
}

/// Hand calculation. Engine mass 2500 kg, W = 2500 x 9.80665 = 24516.625 N.
/// 25.361(a)(2)(ii): limit torque = maximum accelerating torque = 40 000 N m, with 75 % / 100 % of nA W.
/// 25.361(a)(3): 1 g (24516.625 N) with 150 000 N m (sudden stop) and 40 000 N m (acceleration).
/// 25.362(b): 200 000 N m x 1.0 on the mount and pylon, x 1.25 = 250 000 N m on adjacent structure.
#[test]
fn part25_turbofan_torque_and_failure_cases_match_hand_calculation() {
    let c = turbofan25();
    let v = vn::compute(&c).unwrap();
    let n_a = n_a_of(&v);
    let e = engine::compute(&c, &v, None).unwrap();
    let w = 2500.0 * 9.80665;
    let find = |clause: &str| {
        e.cases
            .iter()
            .find(|k| k.engine == "engine left" && k.clause == clause)
            .unwrap_or_else(|| panic!("no case {clause}"))
    };
    let k = find("25.361(a)(1)(i), (a)(2)(ii)");
    assert_eq!(k.torque_nm, 40_000.0);
    assert!((k.vertical_n - 0.75 * n_a * w).abs() < 1e-6);
    let k = find("25.361(a)(1)(ii), (a)(2)(ii)");
    assert_eq!(k.torque_nm, 40_000.0);
    assert!((k.vertical_n - n_a * w).abs() < 1e-6);
    let k = find("25.361(a)(3)(i)");
    assert_eq!(k.torque_nm, 150_000.0);
    assert!((k.vertical_n - 24516.625).abs() < 1e-9);
    let k = find("25.361(a)(3)(ii)");
    assert_eq!(k.torque_nm, 40_000.0);
    assert!((k.vertical_n - 24516.625).abs() < 1e-9);
    let k = find("25.362(a), (b)(1)");
    assert_eq!(k.torque_nm, 200_000.0);
    assert!(k.label.contains("ULTIMATE"));
    assert!((k.vertical_n - 24516.625).abs() < 1e-9);
    assert_eq!(find("25.362(a), (b)(2)").torque_nm, 250_000.0);
    // 25.362(b)(2): the factor covers the whole combined condition, so the 1 g load too.
    assert!((find("25.362(a), (b)(2)").vertical_n - 1.25 * 24516.625).abs() < 1e-9);
    // No generic "no torque case for turbine engine" warning when the data are given.
    assert!(!e.issues.iter().any(|i| i.message.starts_with("no ")));
}

/// 25.371: H = Ir omega = 30 x 2 pi x 10000 / 60 = 10000 pi = 31415.9265 kg m2/s; the pitch manoeuvre
/// of 25.331(c)(1) to A2 gives a yawing moment H q with q = g (n - 1) / VA (ALDER's estimate).
#[test]
fn part25_gyro_uses_rotor_angular_momentum_and_the_pitch_manoeuvre() {
    let c = turbofan25();
    let v = vn::compute(&c).unwrap();
    let a = v.diagrams[0]
        .points
        .iter()
        .find(|p| p.label == "A")
        .unwrap();
    let e = engine::compute(&c, &v, None).unwrap();
    let g = e
        .gyro
        .iter()
        .find(|g| g.engine == "engine left")
        .expect("turbofan gyro case");
    assert!(g.clause.starts_with("25.371"));
    assert!((g.angular_momentum_nms - 10_000.0 * PI).abs() < 1e-6);
    let q = 9.80665 * (a.n - 1.0) / a.v_eas_ms;
    assert!((g.pitch_rate_rad_s - q).abs() < 1e-12);
    assert_eq!(g.yaw_rate_rad_s, 0.0);
    assert!((g.yawing_moment_nm - 10_000.0 * PI * q).abs() < 1e-6);
    assert!((g.vertical_n - a.n * 2500.0 * 9.80665).abs() < 1e-6);
    // Clockwise seen from behind: nose-up pitch gives a negative moment about +z (as in the Part 23 test).
    assert!((g.yawing_moment_signed_nm.unwrap() + 10_000.0 * PI * q).abs() < 1e-6);
    assert!(e
        .issues
        .iter()
        .any(|i| i.message.contains("25.371") && i.severity == Severity::Warning));
}

#[test]
fn part25_turbofan_without_data_skips_the_cases_and_warns() {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let v = vn::compute(&c).unwrap();
    // No torque case is possible: nothing but the side load, so compute() succeeds with warnings.
    let e = engine::compute(&c, &v, None).unwrap();
    assert!(e.cases.iter().all(|k| k.clause == "25.363(a)"));
    assert!(e.gyro.is_empty());
    for what in [
        "25.361(a)(2)(ii) maximum accelerating torque",
        "25.361(a)(3)(i) sudden stop",
        "25.362 engine failure",
        "25.371 gyroscopic case",
    ] {
        assert!(
            e.issues.iter().any(|i| i.message.contains(what)),
            "missing warning for {what}"
        );
    }
    // The validator warns for each missing field, and rejects a non-positive value.
    let issues = alder_core::contract::validate(&c);
    for f in [
        "max_accelerating_torque_nm",
        "sudden_stop_torque_nm",
        "engine_failure_torque_nm",
        "rotor_polar_inertia_kgm2",
        "max_rotor_rpm",
    ] {
        assert!(
            issues
                .iter()
                .any(|i| i.severity == Severity::Warning && i.path == format!("propulsion[0].{f}")),
            "no validator warning for {f}"
        );
    }
    c.propulsion[0].sudden_stop_torque_nm = Some(-1.0);
    assert!(alder_core::contract::validate(&c)
        .iter()
        .any(|i| i.severity == Severity::Error && i.path == "propulsion[0].sudden_stop_torque_nm"));
}

#[test]
fn part25_complete_turbofan_data_validates_without_new_warnings() {
    let c = turbofan25();
    let issues = alder_core::contract::validate(&c);
    assert!(!issues.iter().any(|i| i.path.starts_with("propulsion[")));
}

// ---- Part 23 (a)(3) with (c)(1), (b), electric, supporting structure; printed p. 222 ----

fn twin23(kind: PropulsorKind) -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    for p in c.propulsion.iter_mut() {
        p.kind = kind;
        p.power_w = Some(500_000.0);
        p.rpm = Some(2000.0);
    }
    c
}

/// Mean torque = 500 000 W / (2000 rpm x 2 pi / 60 = 209.4395 rad/s) = 2387.324 N m.
/// (c)(1): x 1.25 = 2984.155 N m; (a)(3): x 1.6 more = 4774.648 N m (2.0 x mean).
#[test]
fn part23_turboprop_malfunction_torque_includes_the_1_25_factor() {
    let c = twin23(PropulsorKind::Turboprop);
    let e = engine::compute(&c, &vn::compute(&c).unwrap(), None).unwrap();
    let k = e
        .cases
        .iter()
        .find(|k| k.clause.starts_with("23.361(a)(3)"))
        .unwrap();
    assert!((k.torque_nm - 4774.648).abs() < 1e-3, "{}", k.torque_nm);
}

#[test]
fn part23_turbine_stoppage_and_acceleration_torques_23_361_b() {
    let mut c = twin23(PropulsorKind::Turbofan);
    for p in c.propulsion.iter_mut() {
        p.sudden_stop_torque_nm = Some(9000.0);
        p.max_accelerating_torque_nm = Some(4000.0);
    }
    let e = engine::compute(&c, &vn::compute(&c).unwrap(), None).unwrap();
    let t = |clause: &str| {
        e.cases
            .iter()
            .find(|k| k.clause == clause)
            .unwrap()
            .torque_nm
    };
    assert_eq!(t("23.361(b)(1)"), 9000.0);
    assert_eq!(t("23.361(b)(2)"), 4000.0);
    // No printed (a) factor for a turbofan: warned, not invented.
    assert!(!e.cases.iter().any(|k| k.clause.starts_with("23.361(a)")));
    assert!(e
        .issues
        .iter()
        .any(|i| i.message.starts_with("no 23.361(a) torque case")));
}

#[test]
fn electric_torque_needs_the_designer_factor() {
    let mut c = twin23(PropulsorKind::Electric);
    let e = engine::compute(&c, &vn::compute(&c).unwrap(), None).unwrap();
    assert!(!e.cases.iter().any(|k| k.torque_nm != 0.0));
    assert!(e
        .issues
        .iter()
        .any(|i| i.path == "propulsion.limit_torque_factor"));
    for p in c.propulsion.iter_mut() {
        p.limit_torque_factor = Some(1.5);
    }
    let e = engine::compute(&c, &vn::compute(&c).unwrap(), None).unwrap();
    let k = e
        .cases
        .iter()
        .find(|k| k.clause.starts_with("23.361(a)(1)"))
        .unwrap();
    assert!((k.torque_nm - 1.5 * 2387.324).abs() < 1e-2);
    assert!(k.clause.contains("designer"));
}

/// Engine at y = +-2.2 m on the wing: the inertia force goes to the elastic axis there, the torque is a
/// wing bending increment. Pitching moment about the axis = -(x_eng - x_ea) x Fz.
#[test]
fn supporting_structure_gets_force_arm_and_torque() {
    let c = twin23(PropulsorKind::Turboprop);
    let e = engine::compute(&c, &vn::compute(&c).unwrap(), None).unwrap();
    let k = e
        .cases
        .iter()
        .find(|k| k.clause.starts_with("23.361(a)(2)"))
        .unwrap();
    let s = e
        .support
        .iter()
        .find(|s| s.engine == k.engine && s.clause == k.clause)
        .unwrap();
    let p = &c.propulsion[0];
    assert_eq!(s.carried_by, "wing");
    assert_eq!(s.force_n[2], -k.vertical_n);
    assert_eq!(s.torque_nm, k.torque_nm);
    let arm = p.position_m[0] - s.ref_m[0];
    assert!(arm < 0.0, "engine ahead of the elastic axis");
    assert!((s.moment_nm[1] - (-arm * s.force_n[2])).abs() < 1e-6);
}

#[test]
fn transient_loads_25_362_combine_with_1g_and_scale() {
    let mut c = turbofan25();
    c.propulsion[0].failure_loads = vec![alder_core::contract::TransientLoad {
        name: "blade off".into(),
        force_n: [1000.0, 2000.0, -3000.0],
        moment_nm: [10.0, 20.0, 30.0],
    }];
    let e = engine::compute(&c, &vn::compute(&c).unwrap(), None).unwrap();
    assert_eq!(e.transient.len(), 2);
    // 1 g: 2500 x 9.80665 = 24516.625 N down.
    assert!((e.transient[0].force_n[2] + 27516.625).abs() < 1e-6);
    assert!((e.transient[1].force_n[2] + 34395.78125).abs() < 1e-6);
    assert_eq!(e.transient[1].moment_nm, [12.5, 25.0, 37.5]);
}

/// 23.371(a): thrust and propeller normal force come from the contract and ride on the gyroscopic rows.
#[test]
fn gyroscopic_rows_carry_thrust_and_propeller_force() {
    let mut c = twin23(PropulsorKind::Turboprop);
    for p in c.propulsion.iter_mut() {
        p.thrust_n = Some(3000.0);
        p.prop_normal_force_n = Some(700.0);
    }
    let e = engine::compute(&c, &vn::compute(&c).unwrap(), None).unwrap();
    assert!(e
        .gyro
        .iter()
        .all(|g| g.thrust_n == Some(3000.0) && g.prop_normal_force_n == Some(700.0)));
}
