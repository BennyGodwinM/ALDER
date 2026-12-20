use alder_core::contract::Contract;
use alder_core::milspec_field::*;

fn contract() -> Contract {
    let text = include_str!("../../../examples/transport_far25.toml");
    Contract::from_toml_str(text).unwrap()
}

#[test]
fn figure_1_boundaries_match_the_printed_equations() {
    // H4 at 1000 ft is 10 in, H1 and H2 meet at 150 ft (35 in), H1 reaches 50 in at 1000 ft.
    assert!((height_bounds_in(FieldClass::Paved, 1000.0).1 - 10.0).abs() < 1e-9);
    let (_, a) = height_bounds_in(FieldClass::Unprepared, 150.0);
    assert!((a - 35.0).abs() < 0.01);
    let (_, b) = height_bounds_in(FieldClass::Unprepared, 1000.0);
    assert!((b - 50.0).abs() < 0.01);
    // Classes tile the region: each class' upper bound is the next one's lower bound.
    for l in [10.0, 100.0, 500.0] {
        assert_eq!(
            height_bounds_in(FieldClass::Paved, l).1,
            height_bounds_in(FieldClass::SemiPrepared, l).0
        );
        assert_eq!(
            height_bounds_in(FieldClass::SemiPrepared, l).1,
            height_bounds_in(FieldClass::Unprepared, l).0
        );
    }
}

#[test]
fn airplane_types_get_the_3_9_classes() {
    assert_eq!(AirplaneType::Lbt.classes(), vec![FieldClass::Paved]);
    assert_eq!(AirplaneType::Stol.classes().len(), 3);
    assert_eq!(AirplaneType::Ski.classes(), vec![FieldClass::SemiPrepared]);
}

#[test]
fn flat_road_gives_the_static_load() {
    let qc = QuarterCar {
        ms: 900.0,
        mu: 100.0,
        kt: 1.0e6,
        ks: 2.0e5,
        cs: 5.0e3,
    };
    let p = qc.simulate(&|_| 0.0, 2.0);
    assert!((p.tire_n - 1000.0 * 9.80665).abs() < 1.0);
    assert!(!p.liftoff);
}

#[test]
fn slow_long_contour_is_quasi_static() {
    let qc = QuarterCar {
        ms: 900.0,
        mu: 100.0,
        kt: 1.0e6,
        ks: 2.0e5,
        cs: 5.0e3,
    };
    let (h, l, v) = (0.1, 300.0, 0.5);
    let p = qc.simulate(
        &|t| 0.5 * h * (1.0 - (2.0 * std::f64::consts::PI * v * t / l).cos()),
        600.0,
    );
    assert!(p.tire_n < 1000.0 * 9.80665 * 1.02);
}

#[test]
fn ideal_step_loads_the_tire_by_stiffness_times_height_at_once() {
    // An instantaneous road step compresses the tire by h before the wheel moves: the first force increment is kt h.
    let qc = QuarterCar {
        ms: 900.0,
        mu: 100.0,
        kt: 1.0e6,
        ks: 2.0e5,
        cs: 0.0,
    };
    let h = 0.05;
    let p = qc.simulate(&|_| h, 2.0);
    let inc = p.tire_n - 1000.0 * 9.80665;
    assert!(
        (inc - qc.kt * h).abs() < 0.01 * qc.kt * h,
        "increment {inc}"
    );
}

#[test]
fn compute_lists_roughness_and_responds_with_user_inputs() {
    let c = contract();
    let none = compute(&c, &FieldInput::default()).unwrap();
    assert!(!none.roughness.is_empty() && none.responses.is_empty());
    let inp = FieldInput {
        airplane_type: Some(AirplaneType::Cb),
        max_speed_ms: Some(60.0),
        tire_k_npm: Some(2.0e6),
        strut_k_npm: Some(4.0e5),
        strut_c_nspm: Some(2.0e4),
        stroke_time_s: Some(0.3),
        skews_deg: vec![0.0, 45.0],
    };
    let r = compute(&c, &inp).unwrap();
    assert!(r.responses.iter().any(|x| x.clause == "3.11.3.7.2"));
    assert!(r.responses.iter().any(|x| x.clause == "3.11.3.7.3"));
    assert!(r.responses.iter().any(|x| x.clause == "3.11.3.7.1"));
    assert!(r
        .responses
        .iter()
        .all(|x| x.peak_tire_n >= x.static_n * 0.999));
    // Skew changes the left/right phase: at 0 deg both mains respond alike, at 45 deg they need not.
    let main = |leg: &str, sk: f64| {
        r.responses
            .iter()
            .find(|x| x.leg == leg && x.skew_deg == sk && x.clause.starts_with("3.9"))
            .map(|x| x.peak_tire_n)
    };
    assert_eq!(main("main left", 0.0), main("main right", 0.0));
}
