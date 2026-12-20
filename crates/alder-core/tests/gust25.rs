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

fn flexible_example() -> Contract {
    Contract::from_toml_str(include_str!(
        "../../../examples/transport_far25_flexible.toml"
    ))
    .unwrap()
}

#[test]
fn flexible_example_validates_and_gives_dynamic_rows() {
    let c = flexible_example();
    assert!(validate(&c).iter().all(|i| i.severity != Severity::Error));
    let r = gust25::compute_quasi_steady(&c).unwrap();
    // 4 conditions x B, C, D, each with load factor, nacelle force (the example has wing-mounted engines), root shear and root bending.
    assert_eq!(r.dynamic.len(), 12);
    for d in &r.dynamic {
        assert_eq!(d.channels.len(), 4);
        for ch in &d.channels {
            assert!((30.0..=350.0).contains(&ch.flexible.h_ft));
            assert!(ch.flexible.peak() > 0.0 && ch.rigid.peak() > 0.0);
        }
        // The strip-model rigid reference is the closed-form heave response of the same airplane.
        let closed = r
            .rows
            .iter()
            .find(|w| w.condition == d.condition && w.label == d.label)
            .unwrap();
        let n = &d.channels[0];
        assert_eq!(n.flexible.name, "n_cg");
        let rel = (n.rigid.peak() - closed.response.dn).abs() / closed.response.dn;
        assert!(rel < 1e-3, "{} {} {rel}", d.condition, d.label);
        // The elastic modes add to the wing root loads.
        assert!(d.channels[2].flexible.peak() > d.channels[2].rigid.peak());
    }
    assert!(r
        .assumptions
        .iter()
        .any(|a| a.contains("modal strip model")));
}

#[test]
fn flexible_modes_without_wing_masses_warn_and_skip_root_loads() {
    let s = include_str!("../../../examples/transport_far25_flexible.toml").replace(
        "spanwise = { surface = \"wing\", eta_start = 0.0, eta_end = 0.95 }\n",
        "",
    );
    let c = Contract::from_toml_str(&s).unwrap();
    let r = gust25::compute(&c).unwrap();
    // load factor and the nacelle force; the root loads are skipped without wing masses
    assert!(r.dynamic.iter().all(|d| d.channels.len() == 2));
    assert!(r
        .issues
        .iter()
        .any(|i| i.path == "mass.items" && i.message.contains("spanwise")));
}

#[test]
fn bad_modes_are_rejected_with_a_path() {
    let s = include_str!("../../../examples/transport_far25_flexible.toml").replace(
        "phi = [0.0, 0.06, 0.25, 0.56, 1.0]",
        "phi = [0.0, 0.06, 0.25]",
    );
    let c = Contract::from_toml_str(&s).unwrap();
    let errs: Vec<_> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .collect();
    assert!(
        errs.iter().any(|i| i.path == "flexible[0].modes[0].eta"),
        "{errs:?}"
    );
}
