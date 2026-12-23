//! Factor of safety, design speed checks, lower load factors, fuel states and envelope points.
use alder_core::contract::{
    factor_of_safety, validate, CertBasis, Contract, LowerLoadFactors, Severity,
};
use alder_core::{loading, vn, wing};

fn base() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap()
}

fn has(issues: &[alder_core::contract::Issue], sev: Severity, text: &str) -> bool {
    issues
        .iter()
        .any(|i| i.severity == sev && i.message.contains(text))
}

#[test]
fn factor_of_safety_is_at_least_1_5_for_civil_bases() {
    let mut c = base();
    assert_eq!(factor_of_safety(&c), 1.5);
    let mut st: alder_core::contract::Structure = toml::from_str("ultimate_factor = 1.25").unwrap();
    c.structure = Some(st.clone());
    assert!(has(
        &validate(&c),
        Severity::Error,
        "factor of safety of 1.5"
    ));
    assert_eq!(factor_of_safety(&c), 1.5);
    c.aircraft.cert_basis = CertBasis::None;
    assert_eq!(factor_of_safety(&c), 1.25);
    assert!(has(&validate(&c), Severity::Warning, "usual factor"));
    st.ultimate_factor = 2.0;
    c.structure = Some(st);
    assert_eq!(factor_of_safety(&c), 2.0);
}

#[test]
fn design_speeds_are_checked() {
    let mut c = base();
    // 23.335(c): VA below VS sqrt(n). VS = 35.4 m/s, n = 3.77: 68.7 m/s.
    c.speeds.va_eas_ms = Some(60.0);
    let r = vn::compute(&c).unwrap();
    assert!(
        has(&r.issues, Severity::Error, "23.335(c)"),
        "{:?}",
        r.issues
    );
    // 23.335(b)(4): VD below 1.25 VC is accepted with the upset and Mach margin shown.
    c.speeds.va_eas_ms = None;
    c.speeds.vd_eas_ms = 1.2 * c.speeds.vc_eas_ms;
    assert!(has(
        &vn::compute(&c).unwrap().issues,
        Severity::Error,
        "23.335(b)(1)"
    ));
    c.speeds.mc = Some(0.35);
    c.speeds.md = Some(0.41);
    c.speeds.upset_speed_increase_ms = Some(0.1 * c.speeds.vc_eas_ms);
    let r = vn::compute(&c).unwrap();
    assert!(!has(&r.issues, Severity::Error, "23.335(b)(1)"));
    assert!(has(
        &r.issues,
        Severity::Warning,
        "23.335(b)(4) margin shown"
    ));
}

#[test]
fn part_25_dive_margins() {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    c.speeds.vd_eas_ms = 1.1 * c.speeds.vc_eas_ms;
    assert!(has(
        &vn::compute(&c).unwrap().issues,
        Severity::Warning,
        "25.335(b)(1)-(2) is not shown"
    ));
    c.speeds.upset_speed_increase_ms = Some(0.2 * c.speeds.vc_eas_ms);
    assert!(has(
        &vn::compute(&c).unwrap().issues,
        Severity::Error,
        "less than the upset increase"
    ));
    c.speeds.mc = Some(0.80);
    c.speeds.md = Some(0.84);
    assert!(has(
        &vn::compute(&c).unwrap().issues,
        Severity::Error,
        "25.335(b)(2)"
    ));
}

#[test]
fn lower_load_factors_need_a_justification() {
    let mut c = base();
    let n1 = vn::compute(&c).unwrap().n_pos;
    c.lower_load_factors = Some(LowerLoadFactors {
        n_pos: 2.5,
        n_neg: Some(-1.0),
        justification: "load factor limiter".into(),
    });
    let r = vn::compute(&c).unwrap();
    assert!(n1 > 2.5 && r.n_pos == 2.5 && r.n_neg == -1.0);
    assert!(has(&r.issues, Severity::Warning, "load factor limiter"));
    // Point G sits on the negative stall line: V = sqrt(2 |n| W / (rho0 S CLmax_neg)).
    c.lower_load_factors.as_mut().unwrap().n_neg = Some(-0.8);
    let r = vn::compute(&c).unwrap();
    for d in &r.diagrams {
        let g = d.points.iter().find(|p| p.label == "G").unwrap();
        let cl = c.aero.as_ref().unwrap().cl_max_neg.unwrap();
        let v = (2.0 * 0.8 * d.wing_loading_pa / (1.225 * cl)).sqrt();
        assert!(
            (g.v_eas_ms / v - 1.0).abs() < 1e-4,
            "{} against {v}",
            g.v_eas_ms
        );
        assert!(g.n == -0.8 && g.governs);
    }
    c.lower_load_factors.as_mut().unwrap().justification = " ".into();
    assert!(validate(&c)
        .iter()
        .any(|i| i.path == "lower_load_factors.justification"));
}

#[test]
fn fuel_states_and_maximum_zero_fuel_mass() {
    let mut c = base();
    let plain = loading::conditions(&c).len();
    assert!(validate(&c).iter().any(|i| i.path == "mass.fuel_steps"));
    c.mass.fuel_steps = 3;
    let k = loading::conditions(&c);
    assert_eq!(k.len(), plain + 3);
    assert!(k.iter().any(|k| k.name == "fuel 50 %"));
    assert!(!validate(&c).iter().any(|i| i.path == "mass.fuel_steps"));
    // A maximum zero fuel mass below the full payload reduces the payload of the dry condition.
    let dry = k.iter().find(|k| k.name == "no fuel").unwrap().mass_kg;
    c.aircraft.max_zero_fuel_mass_kg = Some(dry - 50.0);
    let k = loading::conditions(&c);
    assert_eq!(k.len(), plain + 3);
    let z = k.iter().find(|k| k.name == "no fuel").unwrap();
    assert!((z.mass_kg - (dry - 50.0)).abs() < 1e-6);
}

#[test]
fn wing_loads_cover_every_point_and_vc_at_the_limit_factor() {
    let c = base();
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let d = &v.diagrams[0];
    let full: Vec<_> = w
        .cases
        .iter()
        .filter(|k| k.condition == d.condition)
        .collect();
    assert_eq!(full.len(), d.points.len() + 1);
    let vc = full.iter().find(|k| k.point == "C-man").unwrap();
    assert_eq!(vc.n, v.n_pos);
    assert_eq!(vc.v_eas_ms, c.speeds.vc_eas_ms);
}
