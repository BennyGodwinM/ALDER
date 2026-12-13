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
