use alder_core::contract::Contract;

fn c25() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap()
}

fn load(c: &Contract, label_part: &str) -> f64 {
    let vn = alder_core::vn::compute(c).unwrap();
    let w = alder_core::wing::compute(c, &vn).unwrap();
    let t = alder_core::tail::compute(c, &vn, &w).unwrap();
    t.cases
        .iter()
        .find(|k| k.label.contains(label_part) && k.label.ends_with("right"))
        .unwrap_or_else(|| panic!("no case {label_part}"))
        .total_n
}

#[test]
fn yaw_cases_follow_25_351_with_hand_calculation() {
    let c = c25();
    let r = c.rudder.clone().unwrap();
    let vt = c.surfaces.iter().find(|s| s.name == "vtail").unwrap();
    let rho = alder_core::atmosphere::isa(0.0).density_kgm3;
    let v = c.speeds.va_eas_ms.unwrap();
    let q_s = 0.5 * rho * v * v * vt.area_m2;
    let d = r.deflection_va_deg.unwrap().to_radians();
    let a = alder_core::tail::helmbold_slope(vt.span_m * vt.span_m / vt.area_m2);
    let b_eq = r.sideslip_per_deflection * d;
    let z: f64 = r.yaw_damping_ratio.unwrap();
    let f_os = 1.0 + (-std::f64::consts::PI * z / (1.0 - z * z).sqrt()).exp();
    let fa = load(&c, "yaw VA (a)");
    assert!((fa - q_s * r.cl_delta_per_rad * d).abs() < 1e-6 * fa);
    let fb = load(&c, "yaw VA (b)");
    assert!((fb - q_s * (r.cl_delta_per_rad * d - a * f_os * b_eq)).abs() < 1e-6 * fa);
    let fc = load(&c, "yaw VA (c)");
    assert!((fc - q_s * (r.cl_delta_per_rad * d - a * b_eq)).abs() < 1e-6 * fa);
    let fd = load(&c, "yaw VA (d)");
    assert!((fd + q_s * a * b_eq).abs() < 1e-6 * fa);
}

#[test]
fn without_rudder_data_the_yaw_manoeuvre_is_reported_as_not_computed() {
    let mut c = c25();
    c.rudder = None;
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let t = alder_core::tail::compute(&c, &vn, &w).unwrap();
    assert!(t.cases.iter().all(|k| !k.clause.starts_with("25.351")));
    assert!(t.issues.iter().any(|i| i.message.contains("25.351")));
}

#[test]
fn pilot_force_deflection_above_the_stop_is_rejected() {
    let mut c = c25();
    c.rudder.as_mut().unwrap().deflection_vc_deg = Some(45.0);
    let issues = alder_core::contract::validate(&c);
    assert!(issues.iter().any(|i| i.path == "rudder.deflection_vc_deg"));
}
