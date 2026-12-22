//! Fuselage shell margins: a circular section against closed forms, and the example.
use alder_core::contract::{validate, Contract, Severity};
use alder_core::fusebox::{size_at, Ring};
use alder_core::{fusebox, fuselage, tail, vn, wing, wingbox};
use std::f64::consts::PI;

const EXAMPLE: &str = include_str!("../../../examples/light_twin_wing_box.toml");

#[test]
fn circular_ring_matches_thin_tube_formulas() {
    // R = 0.6 m, t = 1 mm, 20 stringers of 100 mm2: te = 1 mm + 2000 mm2 / (2 pi 0.6 m).
    let r = Ring::new(1.2, 1.2, 1e-3, 20, 1e-4);
    let te = 1e-3 + 20.0 * 1e-4 / (2.0 * PI * 0.6);
    assert!((r.perimeter - 2.0 * PI * 0.6).abs() < 1e-9);
    assert!((r.te - te).abs() < 1e-12);
    let i = PI * 0.6f64.powi(3) * te;
    assert!((r.iy / i - 1.0).abs() < 1e-4 && (r.iz / i - 1.0).abs() < 1e-4);
    // Largest shear flow V Q / I = V / (pi R).
    assert!((r.qy / r.iy * PI * 0.6 - 1.0).abs() < 1e-4);
    assert!((r.qz / r.iz * PI * 0.6 - 1.0).abs() < 1e-4);
    // A flatter section is weaker in vertical bending than in lateral.
    let flat = Ring::new(1.4, 1.0, 1e-3, 20, 1e-4);
    assert!(flat.iy / 0.5 < flat.iz / 0.7);
}

#[test]
fn example_stations_and_cabin_pressure() {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    let errors: Vec<_> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let t = tail::compute(&c, &v, &w).unwrap();
    let run = |c: &Contract| {
        let f = fuselage::compute(c, &w, Some(&t)).unwrap();
        fusebox::compute(c, c.fuselage_box.as_ref().unwrap(), &f).unwrap()
    };
    let r = run(&c);
    assert_eq!(r.sections.len(), 4);
    assert!(
        r.critical_check().unwrap().1.margin >= 0.0,
        "{:?}",
        r.critical_check()
    );
    assert!(!r
        .sections
        .iter()
        .flat_map(|s| &s.checks)
        .any(|k| k.check == "hoop tension"));
    // Between stations the size is interpolated.
    let st = &c.fuselage_box.as_ref().unwrap().stations[1];
    let (width, height) = size_at(&c, st).unwrap();
    assert!((width - 1.26).abs() < 1e-9 && (height - 1.36).abs() < 1e-9);

    // Cabin pressure: hoop stress p R / t at 1.33 p and the ultimate factor.
    let f = c.fuselage.as_mut().unwrap();
    (f.pressurised, f.delta_p_pa) = (true, Some(30e3));
    let p = run(&c);
    let hoop = p.sections[1]
        .checks
        .iter()
        .find(|k| k.check == "hoop tension")
        .unwrap();
    let want = 1.33 * 30e3 * 0.68 / 1.2e-3 * 1.5;
    assert!((hoop.applied_pa - want).abs() < 1.0, "{}", hoop.applied_pa);
    assert!(hoop.case.starts_with("pressure alone"));

    let wb = wingbox::compute(&c, &w).unwrap();
    let j: serde_json::Value =
        serde_json::from_str(&wingbox::to_json_all(Some(&wb), &[], Some(&p))).unwrap();
    assert_eq!(j["fuselage_box"]["sections"][1]["x_m"], 1.5);
    assert!(j["fuselage_box"]["sections"][1].get("eta").is_none());
}

#[test]
fn fuselage_box_contract_errors() {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    c.fuselage = None;
    let b = c.fuselage_box.as_mut().unwrap();
    b.stations[1].stringers = 2;
    b.stations[2].x_m = 0.0;
    b.skin_material = "none".into();
    let out = validate(&c);
    for want in [
        "fuselage_box",
        "fuselage_box.skin_material",
        "fuselage_box.stations[1].stringers",
        "fuselage_box.stations[2].x_m",
    ] {
        assert!(out.iter().any(|i| i.path == want), "{want}: {out:?}");
    }
}

#[test]
fn only_company_wide_special_factors_reach_the_fuselage() {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let t = tail::compute(&c, &v, &w).unwrap();
    let f = fuselage::compute(&c, &w, Some(&t)).unwrap();
    let run = |c: &Contract| fusebox::compute(c, c.fuselage_box.as_ref().unwrap(), &f).unwrap();
    let base = run(&c);
    let factor = |applies_to: &str| alder_core::contract::SpecialFactor {
        id: "company".into(),
        applies_to: applies_to.into(),
        value: 1.25,
        source: "test".into(),
    };
    c.special_factors = vec![factor("fittings")];
    assert_eq!(run(&c).sections, base.sections);
    c.special_factors = vec![factor("all")];
    let raised = run(&c);
    for (b, r) in base.sections.iter().zip(&raised.sections) {
        for (x, y) in b.checks.iter().zip(&r.checks) {
            assert!((y.applied_pa - 1.25 * x.applied_pa).abs() < 1e-3);
            assert!(
                !x.margin.is_finite() || ((x.margin + 1.0) / (y.margin + 1.0) - 1.25).abs() < 1e-9
            );
        }
    }
    assert!(raised
        .assumptions
        .iter()
        .any(|a| a.contains("company 1.25")));
}
