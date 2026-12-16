use alder_core::contract::{validate, Contract, Severity};
use alder_core::gust25;

fn example() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap()
}

#[test]
fn example_uses_fg_from_25_341_a_6_and_beats_nothing_above_the_preliminary_estimate() {
    let r = gust25::compute(&example()).unwrap();
    // Zmo = 12500 m = 41010.5 ft; R1 = 17000/20000, R2 = 15000/20000: Fg = 0.8024 (hand value 0.80247 at 41000 ft).
    assert!((r.fg_sea_level - 0.8024).abs() < 5e-4, "{}", r.fg_sea_level);
    assert_eq!(r.rows.len(), 4 * 3);
    for w in &r.rows {
        let h = w.response.h_ft;
        assert!((30.0..=350.0).contains(&h));
        assert!(w.response.dn <= w.response.dn_quasi_static + 1e-12);
        // Uds = Uref Fg (H/350)^(1/6) at the evaluated altitude.
        let uds = w.uref_fps * w.fg * (h / 350.0).powf(1.0 / 6.0);
        assert!((uds - w.response.uds_fps).abs() < 1e-9);
        // Fg < 1 and the heave alleviation both lower the load against the Fg = 1 quasi-static estimate.
        assert!(
            w.n_up < w.n_up_preliminary,
            "{} {}",
            w.n_up,
            w.n_up_preliminary
        );
    }
    assert!(r
        .issues
        .iter()
        .any(|i| i.path == "gust" && i.message.contains("flexibility")));
}

#[test]
fn missing_weights_give_fg_one_and_a_warning() {
    let s = include_str!("../../../examples/transport_far25.toml")
        .replace("max_landing_mass_kg = 17000.0\n", "")
        .replace("max_zero_fuel_mass_kg = 15000.0\n", "");
    let c = Contract::from_toml_str(&s).unwrap();
    let r = gust25::compute(&c).unwrap();
    assert_eq!(r.fg_sea_level, 1.0);
    assert!(r
        .issues
        .iter()
        .any(|i| i.path.contains("max_landing_mass_kg")
            && i.path.contains("max_zero_fuel_mass_kg")
            && i.severity == Severity::Warning));
    let with = gust25::compute(&example()).unwrap();
    assert!(r.rows[1].response.dn > with.rows[1].response.dn);
}

#[test]
fn landing_condition_name_supplies_the_maximum_landing_weight() {
    let s = include_str!("../../../examples/transport_far25.toml")
        .replace("max_landing_mass_kg = 17000.0\n", "")
        + "\n[[mass.conditions]]\nname = \"maximum landing\"\nmass_kg = 17000.0\ncg_m = [8.0, 0.0, 0.0]\n";
    let r = gust25::compute(&Contract::from_toml_str(&s).unwrap()).unwrap();
    assert!((r.fg_sea_level - 0.8024).abs() < 5e-4);
}

#[test]
fn validation_rejects_weights_above_mtow() {
    let s = include_str!("../../../examples/transport_far25.toml").replace(
        "max_landing_mass_kg = 17000.0",
        "max_landing_mass_kg = 21000.0",
    );
    let issues = validate(&Contract::from_toml_str(&s).unwrap());
    assert!(issues
        .iter()
        .any(|i| i.severity == Severity::Error && i.path == "aircraft.max_landing_mass_kg"));
    assert!(!validate(&example())
        .iter()
        .any(|i| i.severity == Severity::Error));
}
