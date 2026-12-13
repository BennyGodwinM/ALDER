use alder_core::contract::Contract;
use alder_core::ground::{compute, GroundCase, GroundLoads};
use alder_core::units::G0;

fn c25() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap()
}

fn case<'a>(g: &'a GroundLoads, label: &str) -> &'a GroundCase {
    g.cases.iter().find(|c| c.label == label).unwrap()
}

#[test]
fn level_landing_ground_reaction_is_n_minus_lift_and_drag_is_a_quarter() {
    let g = compute(&c25(), Some(2.5)).unwrap();
    let k = case(&g, "level landing, nose wheel just clear");
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    let d: f64 = k.legs.iter().map(|l| l.drag_n).sum();
    assert!((v / g.weight_n - 1.5).abs() < 1e-9); // lift = W
    assert!((d / v - 0.25).abs() < 1e-9); // 25.479(d)(1)
}

#[test]
fn drift_landing_is_75_40_25_percent() {
    let g = compute(&c25(), Some(2.5)).unwrap();
    let lvl: f64 = case(&g, "level landing, nose wheel just clear")
        .legs
        .iter()
        .map(|l| l.vertical_n)
        .sum();
    let k = case(&g, "lateral drift landing");
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    let d: f64 = k.legs.iter().map(|l| l.drag_n).sum();
    let s: f64 = k.legs.iter().map(|l| l.side_n).sum();
    assert!((v / lvl - 0.75).abs() < 1e-9);
    assert!((d / v - 0.40).abs() < 1e-9 && (s / v - 0.25).abs() < 1e-9);
}

#[test]
fn braked_roll_uses_1_2_and_a_drag_of_0_8() {
    let g = compute(&c25(), Some(2.5)).unwrap();
    let k = case(&g, "braked roll, main wheels only");
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    let d: f64 = k.legs.iter().map(|l| l.drag_n).sum();
    assert!((v / g.weight_n - 1.2).abs() < 1e-9);
    assert!((d / v - 0.8).abs() < 1e-9);
}

#[test]
fn nose_braking_exceeds_the_static_nose_load() {
    let g = compute(&c25(), Some(2.5)).unwrap();
    let vn = case(&g, "nose gear dynamic braking").legs[0].vertical_n;
    let turning_static = case(&g, "nose wheel yaw").legs[0].vertical_n;
    assert!(vn > turning_static && vn < g.weight_n);
    let _ = G0;
}

#[test]
fn energy_estimate_is_flagged() {
    let g = compute(&c25(), None).unwrap();
    assert_eq!(g.n_inertia_basis, "estimated");
    assert!(g.issues.iter().any(|i| i.path == "gear.legs.stroke_m"));
}

#[test]
fn rebound_is_20_g_on_each_unsprung_mass() {
    let c = c25();
    let g = compute(&c, Some(2.5)).unwrap();
    let k = case(&g, "rebound");
    for l in &k.legs {
        let m = c
            .gear
            .as_ref()
            .unwrap()
            .legs
            .iter()
            .find(|x| x.name == l.leg)
            .unwrap()
            .unsprung_mass_kg
            .unwrap();
        assert!((l.vertical_n + 20.0 * m * G0).abs() < 1e-9);
    }
    // Without unsprung masses the case is skipped with a warning.
    let mut c2 = c25();
    for l in &mut c2.gear.as_mut().unwrap().legs {
        l.unsprung_mass_kg = None;
    }
    let g2 = compute(&c2, Some(2.5)).unwrap();
    assert!(g2.cases.iter().all(|k| k.label != "rebound"));
    assert!(g2.issues.iter().any(|i| i.message.contains("25.487")));
}
