use alder_core::contract::Contract;

fn with_fins(above: f64, below: f64) -> Contract {
    let s = include_str!("../../../examples/transport_far25.toml").replace(
        "area_m2 = 11.0\nspan_m = 8.5",
        &format!("area_m2 = 11.0\nfin_above_m2 = {above}\nfin_below_m2 = {below}\nspan_m = 8.5"),
    );
    Contract::from_toml_str(&s).unwrap()
}

fn tail(c: &Contract) -> alder_core::tail::TailLoads {
    let vn = alder_core::vn::compute(c).unwrap();
    let w = alder_core::wing::compute(c, &vn).unwrap();
    alder_core::tail::compute(c, &vn, &w).unwrap()
}

#[test]
fn outboard_fins_get_100_and_80_percent_of_the_vertical_loading_per_area() {
    let c = with_fins(1.0, 0.5);
    let t = tail(&c);
    let vt_area = c
        .surfaces
        .iter()
        .find(|s| s.name == "vtail")
        .unwrap()
        .area_m2;
    let cond = &t
        .cases
        .iter()
        .find(|k| k.clause == "25.445(b)")
        .unwrap()
        .condition;
    let lat_max = t
        .cases
        .iter()
        .filter(|k| k.surface == "vtail" && &k.condition == cond)
        .map(|k| k.total_n.abs())
        .fold(0.0, f64::max);
    let p = lat_max / vt_area;
    let up = t
        .cases
        .iter()
        .find(|k| k.label.ends_with("above 100 %, below 80 %") && &k.condition == cond)
        .unwrap();
    let dn = t
        .cases
        .iter()
        .find(|k| k.label.ends_with("below 100 %, above 80 %") && &k.condition == cond)
        .unwrap();
    assert!((up.total_n - p * (1.0 + 0.8 * 0.5)).abs() < 1e-6 * up.total_n.abs());
    assert!((dn.total_n - p * (0.5 + 0.8 * 1.0)).abs() < 1e-6 * dn.total_n.abs());
}

#[test]
fn no_fins_no_cases() {
    let t = tail(
        &Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap(),
    );
    assert!(!t.cases.iter().any(|k| k.clause == "25.445(b)"));
}
