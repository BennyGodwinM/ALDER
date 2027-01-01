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

#[test]
fn single_contours_run_from_the_printed_two_feet_to_the_stroking_distance() {
    // 3.11.3.7.1: 30 m/s for 0.1 s is 3 m (9.8 ft), shorter than the first 20 ft wavelength of the sweep.
    let inp = FieldInput {
        airplane_type: Some(AirplaneType::Stol),
        max_speed_ms: Some(30.0),
        tire_k_npm: Some(2.0e6),
        strut_k_npm: Some(4.0e5),
        strut_c_nspm: Some(2.0e4),
        stroke_time_s: Some(0.1),
        skews_deg: vec![0.0],
    };
    let r = compute(&contract(), &inp).unwrap();
    let single: Vec<_> = r
        .responses
        .iter()
        .filter(|x| x.clause == "3.11.3.7.1")
        .collect();
    assert!(!single.is_empty());
    assert!(single
        .iter()
        .all(|x| x.wavelength_m >= 2.0 * 0.3048 - 1e-9 && x.wavelength_m <= 3.0 + 1e-9));
    // Below 2 ft of travel there is no contour to run.
    let none = compute(
        &contract(),
        &FieldInput {
            stroke_time_s: Some(0.01),
            ..inp
        },
    )
    .unwrap();
    assert!(none.responses.iter().all(|x| x.clause != "3.11.3.7.1"));
}

#[test]
fn slow_roll_over_continuous_undulations_starts_on_level_ground() {
    // At 0.1 m/s every contour of 3.9 from 2 ft is quasi-static. Phasing each leg by its position used to start the
    // run with a road step (nose leg of this airplane: several times the static load).
    let inp = FieldInput {
        airplane_type: Some(AirplaneType::Stol),
        max_speed_ms: Some(0.1),
        tire_k_npm: Some(2.0e6),
        strut_k_npm: Some(4.0e5),
        strut_c_nspm: Some(2.0e4),
        skews_deg: vec![0.0, 45.0],
        ..Default::default()
    };
    let r = compute(&contract(), &inp).unwrap();
    let rolling: Vec<_> = r
        .responses
        .iter()
        .filter(|x| x.clause.starts_with("3.9"))
        .collect();
    // Three legs, three field classes, two skew angles.
    assert_eq!(rolling.len(), 18);
    for x in rolling {
        assert!(x.ratio() < 1.1, "{} {} {}", x.leg, x.case, x.ratio());
    }
}

fn damped() -> FieldInput {
    FieldInput {
        airplane_type: Some(AirplaneType::Stol),
        max_speed_ms: Some(35.0),
        tire_k_npm: Some(2.5e5),
        strut_k_npm: Some(6.0e4),
        strut_c_nspm: Some(4.0e3),
        skews_deg: vec![0.0],
        ..Default::default()
    }
}

fn twin() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_gear_far23.toml")).unwrap()
}

#[test]
fn continuous_sweep_reaches_the_short_wavelengths() {
    // A light nose leg is worst far below the 20 ft where the sweep used to start (it gave 3.5 x static).
    let r = compute(&twin(), &damped()).unwrap();
    let x = r
        .responses
        .iter()
        .find(|x| {
            x.leg == "nose" && x.clause.starts_with("3.9") && x.case.contains("semi-prepared")
        })
        .unwrap();
    assert!(x.wavelength_m < 20.0 * 0.3048 && x.wavelength_m >= 2.0 * 0.3048 - 1e-9);
    assert!(x.ratio() > 5.0, "{}", x.ratio());
}

#[test]
fn exceeds_stroke_counts_the_static_compression() {
    let c = twin();
    let leg = |c: &Contract, name: &str| {
        c.gear
            .as_ref()
            .unwrap()
            .legs
            .iter()
            .find(|l| l.name == name)
            .unwrap()
            .clone()
    };
    let r = compute(&c, &damped()).unwrap();
    for x in &r.responses {
        let stroke = leg(&c, &x.leg).stroke_m;
        assert!(x.static_stroke_m > 0.0);
        assert_eq!(
            x.over_stroke,
            x.static_stroke_m + x.peak_stroke_m > stroke,
            "{x:?}"
        );
    }
    // A run that is inside the whole stroke from the static position, but not with the static compression added.
    assert!(r
        .responses
        .iter()
        .any(|x| x.over_stroke && x.peak_stroke_m < leg(&c, &x.leg).stroke_m));

    // static_deflection_m (strut plus tire) replaces the linear spring without preload.
    let mut given = c.clone();
    for l in &mut given.gear.as_mut().unwrap().legs {
        l.static_deflection_m = Some(0.1);
    }
    let g = compute(&given, &damped()).unwrap();
    for x in &g.responses {
        assert!((x.static_stroke_m - (0.1 - x.static_n / 2.5e5)).abs() < 1e-12);
    }
}
