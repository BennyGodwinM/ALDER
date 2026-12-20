use alder_core::contract::Severity;
use alder_core::jssg::{compute, parse};

fn example() -> alder_core::jssg::Spec {
    parse(include_str!(
        "../../../examples/jssg/program_SYNTHETIC.toml"
    ))
    .unwrap()
}

#[test]
fn increments_add_to_the_operating_weight() {
    let r = compute(&example());
    let e = r.entries.iter().find(|e| e.clause == "3.2.5.10").unwrap();
    assert_eq!(e.value, "3800 kg");
    assert_eq!(e.source, "computed");
}

#[test]
fn nw_products_are_compared_and_a_mismatch_warns() {
    // 7.0*4500 = 31500, 5.9*5400 = 31860: within 5 %.
    assert!(compute(&example())
        .issues
        .iter()
        .all(|i| i.severity != Severity::Warning));
    let mut s = example();
    s.load_factors.max_weight.as_mut().unwrap().max = 4.0;
    let r = compute(&s);
    assert!(r
        .issues
        .iter()
        .any(|i| i.severity == Severity::Warning && i.path.contains("3.2.9.2")));
}

#[test]
fn landing_points_cover_axes_and_ellipsoid_corners_with_two_sink_speeds() {
    let r = compute(&example());
    assert_eq!(r.landing_points.len(), (6 + 8) * 2);
    let c = r
        .landing_points
        .iter()
        .find(|p| p.label.contains("corner: roll + yaw - pitch +") && p.sink_kind == "mean")
        .unwrap();
    let k = 1.0 / 3f64.sqrt();
    assert!((c.roll_deg - 6.0 * k).abs() < 1e-12);
    assert!((c.yaw_deg + 10.0 * k).abs() < 1e-12);
    assert!((c.pitch_deg - (8.0 + 4.0 * k)).abs() < 1e-12);
    let d = r
        .landing_points
        .iter()
        .find(|p| p.sink_kind.starts_with("design"))
        .unwrap();
    assert!((d.sink_mps - 3.3).abs() < 1e-12);
}

#[test]
fn crosswind_yaw_guidance_warns_when_the_yaw_extreme_is_too_small() {
    let r = compute(&example());
    let e = r.entries.iter().find(|e| e.clause == "A.3.2.10.3").unwrap();
    assert!(e.value.starts_with("9.59"), "{}", e.value); // asin(10/60) = 9.594 deg
    assert!(r.issues.iter().all(|i| i.severity != Severity::Warning));
    let mut s = example();
    s.landing.yaw_plus_deg = Some(8.0);
    let r = compute(&s);
    assert!(r
        .issues
        .iter()
        .any(|i| i.severity == Severity::Warning && i.path.contains("3.2.10.3b")));
}

#[test]
fn blanks_left_empty_are_listed_not_invented() {
    let r = compute(&parse("[weights]\noperating_kg = 1000.0\n").unwrap());
    assert!(r.unfilled.iter().any(|u| u.starts_with("3.2.9.1")));
    assert!(r.landing_points.is_empty());
}

#[test]
fn bad_inputs_are_errors_with_an_action() {
    let mut s = example();
    s.load_factors.basic.as_mut().unwrap().min = 9.0;
    s.landing.roll_plus_deg = Some(-1.0);
    let r = compute(&s);
    assert!(
        r.issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .count()
            >= 2
    );
    assert!(parse("[weights]\nbogus = 1\n").is_err());
}
