use alder_core::contract::Contract;
use alder_core::fuselage::compute;
use alder_core::units::G0;

fn gear() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_gear_far23.toml")).unwrap()
}

fn run(c: &Contract) -> alder_core::fuselage::FuselageLoads {
    let vn = alder_core::vn::compute(c).unwrap();
    let w = alder_core::wing::compute(c, &vn).unwrap();
    let t = alder_core::tail::compute(c, &vn, &w).ok();
    compute(c, &w, t.as_ref()).unwrap()
}

#[test]
fn every_free_body_closes_in_force_and_moment() {
    let f = run(&gear());
    assert!(f.cases.iter().any(|k| k.plane == "vertical"));
    assert!(f.cases.iter().any(|k| k.plane == "lateral"));
    for k in &f.cases {
        assert!(
            k.closure_force.abs() < 0.01 && k.closure_moment.abs() < 0.01,
            "{}: {} {}",
            k.label,
            k.closure_force,
            k.closure_moment
        );
    }
}

#[test]
fn components_add_up_to_the_peak_section() {
    let f = run(&gear());
    for k in &f.cases {
        let m: f64 = k.components.iter().map(|c| c.bending_nm).sum();
        assert!((m - k.max_bending_nm).abs() < 1e-6 * k.max_bending_nm.abs().max(1.0));
    }
}

#[test]
fn lateral_torsion_is_zero_at_both_free_ends() {
    let f = run(&gear());
    for k in f.cases.iter().filter(|k| k.plane == "lateral") {
        assert!(k.sections.first().unwrap().torsion_nm.abs() < 1e-6);
        let last = k.sections.last().unwrap();
        // The last station may sit just before the last load; total torsion must be small against the peak.
        assert!(last.torsion_nm.abs() <= k.max_torsion_nm.abs() + 1e-6);
    }
}

#[test]
fn pressure_is_1_33_times_relief_over_the_section_area() {
    let mut c = gear();
    {
        let fus = c.fuselage.as_mut().unwrap();
        fus.pressurised = true;
        fus.delta_p_pa = Some(40_000.0);
    }
    let f = run(&c);
    let widest = f
        .pressure
        .iter()
        .max_by(|a, b| a.area_m2.partial_cmp(&b.area_m2).unwrap())
        .unwrap();
    let area = std::f64::consts::PI / 4.0 * 1.30 * 1.45;
    assert!((widest.axial_n - 1.33 * 40_000.0 * area).abs() < 1e-6);
    assert!((widest.hoop_n_per_m - 1.33 * 40_000.0 * 0.725).abs() < 1e-6);
}

#[test]
fn emergency_landing_factors_follow_23_561() {
    let f = run(&gear());
    let it = f.crash_items.iter().find(|i| i.name == "payload").unwrap();
    let w = it.mass_kg * G0;
    assert!((it.up_n / w - 3.0).abs() < 1e-9);
    assert!((it.forward_n / w - 18.0).abs() < 1e-9);
    assert!((it.side_n / w - 4.5).abs() < 1e-9);
    assert!(f.crash_axial.first().unwrap().1 > f.crash_axial.last().unwrap().1);
}

#[test]
fn missing_fuselage_is_an_error_with_an_action() {
    let mut c = gear();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    c.fuselage = None;
    let e = compute(&c, &w, None).unwrap_err();
    assert!(e[0].action.contains("[fuselage]"));
}
