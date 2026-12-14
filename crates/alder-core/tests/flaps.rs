use alder_core::contract::Contract;
use alder_core::flaps::compute;

fn with_flaps() -> Contract {
    let s = include_str!("../../../examples/light_twin_far23.toml")
        .replace("va_eas_ms = 69.0", "va_eas_ms = 69.0\nvf_eas_ms = 60.0")
        .replace("cl_max_neg = 1.0", "cl_max_neg = 1.0\ncl_max_landing = 2.2");
    Contract::from_toml_str(&s).unwrap()
}

#[test]
fn flap_points_follow_23_345() {
    let r = compute(&with_flaps()).unwrap();
    let d = &r.diagrams[0];
    // VSF = sqrt(2 (W/S) / (rho0 CLmax_landing)), W/S = 2000 g / 17.
    let vsf = (2.0 * 2000.0 * 9.80665 / 17.0 / (1.225 * 2.2_f64)).sqrt();
    assert!((d.vsf_eas_ms - vsf).abs() < 1e-9);
    let fa = d.points.iter().find(|p| p.label == "FA").unwrap();
    assert!((fa.v_eas_ms - vsf * 2.0_f64.sqrt()).abs() < 1e-9 && fa.n == 2.0);
    // Gust is symmetric about 1 g.
    let up = d.points.iter().find(|p| p.label == "FG+").unwrap().n;
    let dn = d.points.iter().find(|p| p.label == "FG-").unwrap().n;
    assert!((up + dn - 2.0).abs() < 1e-12 && up > 1.0);
    // VF minimum is the larger of 1.4 VS and 1.8 VSF.
    let vs = d.vs_eas_ms;
    assert!(r.vf_min_eas_ms >= (1.4 * vs).max(1.8 * vsf) - 1e-9);
}

#[test]
fn vf_below_minimum_is_an_error() {
    let mut c = with_flaps();
    c.speeds.vf_eas_ms = Some(40.0);
    let r = compute(&c).unwrap();
    assert!(r.issues.iter().any(
        |i| i.path == "speeds.vf_eas_ms" && i.severity == alder_core::contract::Severity::Error
    ));
}

#[test]
fn missing_inputs_are_refused_with_an_action() {
    let c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    let e = compute(&c).unwrap_err();
    assert!(e
        .iter()
        .any(|i| i.path == "speeds.vf_eas_ms" && !i.action.is_empty()));
}

#[test]
fn part_25_flaps_give_2g_gust_points_and_the_1_5g_case() {
    let c = alder_core::contract::Contract::from_toml_str(include_str!(
        "../../../examples/transport_far25.toml"
    ))
    .unwrap();
    let r = alder_core::flaps::compute(&c).unwrap();
    let d = &r.diagrams[0];
    let ff = d.points.iter().find(|p| p.label == "FF").unwrap();
    assert!((ff.n - 2.0).abs() < 1e-12 && ff.clause.starts_with("25.345"));
    let f15 = d.points.iter().find(|p| p.label == "F1.5").unwrap();
    assert!((f15.n - 1.5).abs() < 1e-12 && (f15.v_eas_ms - ff.v_eas_ms).abs() < 1e-12);
    let gp = d.points.iter().find(|p| p.label == "FG+").unwrap();
    let gm = d.points.iter().find(|p| p.label == "FG-").unwrap();
    assert!((gp.n + gm.n - 2.0).abs() < 1e-9);
}

#[test]
fn part25_vf_minimum_25_335e() {
    use alder_core::contract::Severity;
    let s = include_str!("../../../examples/transport_far25.toml")
        .replace("cl_max_neg = 0.9", "cl_max_neg = 0.9\ncl_max_takeoff = 1.9");
    let mut c = Contract::from_toml_str(&s).unwrap();
    c.speeds.vf_eas_ms = Some(40.0);
    let r = compute(&c).unwrap();
    assert!(r.issues.iter().any(|i| i.path == "speeds.vf_eas_ms"
        && i.severity == Severity::Error
        && i.message.contains("25.335(e)(3)(i)")));
    assert!(r.issues.iter().any(|i| i.path == "speeds.vf_eas_ms"
        && i.severity == Severity::Warning
        && i.message.contains("25.335(e)(3)(ii)")));
    c.speeds.vf_eas_ms = Some(300.0);
    let r = compute(&c).unwrap();
    assert!(!r.issues.iter().any(|i| i.path == "speeds.vf_eas_ms"));
}

#[test]
fn slipstream_23_345d_follows_momentum_theory() {
    let s = include_str!("../../../examples/light_twin_far23.toml")
        .replace(
            "power_w = 190000.0",
            "power_w = 190000.0\nprop_diameter_m = 1.9",
        )
        .replace("va_eas_ms = 69.0", "va_eas_ms = 69.0\nvf_eas_ms = 60.0")
        .replace("cl_max_neg = 1.0", "cl_max_neg = 1.0\ncl_max_landing = 2.2");
    let r = compute(&Contract::from_toml_str(&s).unwrap()).unwrap();
    assert_eq!(r.slipstream.len(), 4); // two engines x two cases
    let p = r
        .slipstream
        .iter()
        .find(|p| p.clause == "23.345(d)(2)")
        .unwrap();
    let rho = alder_core::atmosphere::RHO0;
    let area = std::f64::consts::PI * 1.9 * 1.9 / 4.0;
    let t = 0.8 * 190_000.0 / 60.0;
    let vs = (60.0_f64 * 60.0 + 2.0 * t / (rho * area)).sqrt();
    assert!((p.thrust_n - t).abs() < 1e-6, "T {} {}", p.thrust_n, t);
    assert!((p.v_slip_ms - vs).abs() < 1e-6, "V {} {}", p.v_slip_ms, vs);
    let g = r
        .slipstream
        .iter()
        .find(|p| p.clause == "23.345(d)(1)")
        .unwrap();
    assert!(
        (g.v_flight_ms - (60.0 + 25.0 * 0.3048)).abs() < 1e-9
            && (g.power_w - 0.75 * 190_000.0).abs() < 1e-6
    );
    // Without propeller diameters there is a warning and no points.
    let r0 = compute(&with_flaps()).unwrap();
    assert!(r0.slipstream.is_empty() && r0.issues.iter().any(|i| i.path == "propulsion"));
}

#[test]
fn local_flap_force_needs_area_and_cn() {
    let s = include_str!("../../../examples/light_twin_far23.toml")
        .replace(
            "power_w = 190000.0",
            "power_w = 190000.0\nprop_diameter_m = 1.9\nflap_area_in_slipstream_m2 = 0.9",
        )
        .replace("va_eas_ms = 69.0", "va_eas_ms = 69.0\nvf_eas_ms = 60.0")
        .replace(
            "cl_max_neg = 1.0",
            "cl_max_neg = 1.0\ncl_max_landing = 2.2\ncn_flap = 1.1",
        );
    let r = compute(&Contract::from_toml_str(&s).unwrap()).unwrap();
    let p = &r.slipstream[0];
    assert!((p.flap_force_n.unwrap() - p.q_slip_pa * 0.9 * 1.1).abs() < 1e-6);
}
