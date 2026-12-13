use alder_core::contract::{Category, Contract};
use alder_core::{rolling, vn, wing};

fn run(cat: Category) -> rolling::RollingLoads {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    c.aircraft.category = cat;
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    rolling::compute(&c, &w).unwrap()
}

#[test]
fn other_side_carries_75_percent_of_the_airload_and_all_the_inertia() {
    let r = run(Category::GaNormal);
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    c.aircraft.category = Category::GaNormal;
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    for k in &r.cases {
        let src = w.cases.iter().find(|x| x.label == k.label).unwrap();
        let aero: f64 = src
            .components
            .iter()
            .filter(|c| {
                c.name.starts_with("wing aerodynamic") || c.name.starts_with("wing section")
            })
            .map(|c| c.root.mx_nm)
            .sum();
        assert!((k.other_side.mx_nm - (src.root.mx_nm - 0.25 * aero)).abs() < 1e-6);
        assert!((k.net_rolling_moment_nm - 0.25 * aero).abs() < 1e-6);
        assert!(k.net_rolling_moment_nm > 0.0);
        assert!(k.clause.contains("23.349(a)(2)"));
    }
}

#[test]
fn aerobatic_uses_60_percent_in_a_and_f() {
    let r = run(Category::GaAerobatic);
    assert!(r.cases.iter().all(|k| k.other_side_fraction == 0.60));
    assert!(r.cases.iter().any(|k| k.label.ends_with("/ F")));
    assert!(r.cases.iter().any(|k| k.label.ends_with("/ A")));
}
