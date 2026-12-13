use alder_core::contract::Contract;
use alder_core::ground::{compute, k_factor};

fn gear() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_gear_far23.toml")).unwrap()
}

fn case<'a>(
    g: &'a alder_core::ground::GroundLoads,
    label: &str,
) -> &'a alder_core::ground::GroundCase {
    g.cases.iter().find(|c| c.label == label).unwrap()
}

#[test]
fn level_landing_vertical_is_n_minus_lift_times_weight() {
    let g = compute(&gear(), Some(3.0)).unwrap();
    // n = 3.0, L = 2/3 W -> ground reaction factor 2.3333 W split on the two main legs.
    let c = case(&g, "level landing, nose wheel just clear");
    let total: f64 = c.legs.iter().map(|l| l.vertical_n).sum();
    assert!((total / g.weight_n - (3.0 - 2.0 / 3.0)).abs() < 1e-9);
    // Drag is K n W (K 0.288 at 4409 lb).
    let drag: f64 = c.legs.iter().map(|l| l.drag_n).sum();
    assert!((drag / g.weight_n - k_factor(2000.0 * 2.204_622_6) * 3.0).abs() < 1e-9);
}

#[test]
fn inertia_factor_has_a_floor_of_2_67_and_reaction_of_2() {
    let g = compute(&gear(), Some(1.0)).unwrap();
    assert_eq!(g.n_inertia, 2.67);
    let c = case(&g, "tail-down landing");
    let total: f64 = c.legs.iter().map(|l| l.vertical_n).sum();
    assert!((total / g.weight_n - 2.0).abs() < 1e-9);
}

#[test]
fn side_load_is_0_83_w_with_0_5_and_0_33_split() {
    let g = compute(&gear(), Some(3.0)).unwrap();
    let c = case(&g, "side load");
    let v: f64 = c.legs.iter().map(|l| l.vertical_n).sum();
    assert!((v / g.weight_n - 1.33).abs() < 1e-9);
    let mut s: Vec<f64> = c.legs.iter().map(|l| l.side_n.abs() / g.weight_n).collect();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!((s[0] - 0.33).abs() < 1e-9 && (s[1] - 0.5).abs() < 1e-9);
    // Net side force on the aircraft is 0.17 W, as the two components do not cancel.
    let net: f64 = c.legs.iter().map(|l| l.side_n).sum();
    assert!((net.abs() / g.weight_n - 0.17).abs() < 1e-9);
}

#[test]
fn braked_roll_drag_is_0_8_vertical_on_main_wheels() {
    let g = compute(&gear(), Some(3.0)).unwrap();
    let c = case(&g, "braked roll");
    for l in c.legs.iter().filter(|l| l.leg.starts_with("main")) {
        assert!((l.drag_n - 0.8 * l.vertical_n).abs() < 1e-9);
    }
    let total: f64 = c.legs.iter().map(|l| l.vertical_n).sum();
    assert!((total / g.weight_n - 1.33).abs() < 1e-9);
}

#[test]
fn nose_wheel_loads_use_2_25_times_static() {
    let g = compute(&gear(), Some(3.0)).unwrap();
    let a = &case(&g, "nose wheel aft load").legs[0];
    assert!((a.drag_n - 0.8 * a.vertical_n).abs() < 1e-9);
    let s = &case(&g, "nose wheel side load").legs[0];
    assert!((s.side_n - 0.7 * s.vertical_n).abs() < 1e-9);
    // Static nose load: W x (xm - xcg)/(xm - xf) with the CG at about 0.5585 m.
    let stat = a.vertical_n / 2.25 / g.weight_n;
    assert!(stat > 0.1 && stat < 0.2, "{stat}");
}

#[test]
fn missing_gear_is_refused_with_an_action() {
    let c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    let e = compute(&c, None).unwrap_err();
    assert!(e[0].path == "gear" && !e[0].action.is_empty());
}
