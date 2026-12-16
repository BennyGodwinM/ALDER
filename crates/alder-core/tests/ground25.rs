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

#[test]
fn reversed_braking_is_0_55_of_the_static_vertical_forward() {
    let g = compute(&c25(), Some(2.5)).unwrap();
    let k = case(&g, "reversed braking");
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    assert!((v / g.weight_n - 1.0).abs() < 1e-9); // 1 g static
    for l in k.legs.iter().filter(|l| l.drag_n != 0.0) {
        assert!((l.drag_n / l.vertical_n + 0.55).abs() < 1e-9); // forward
    }
}

#[test]
fn towing_uses_the_25_509_magnitudes() {
    let g = compute(&c25(), Some(2.5)).unwrap();
    let w_lb = g.weight_n / G0 * 2.204_622_621_848_776;
    let f_tow_n = if w_lb < 30_000.0 {
        0.3 * g.weight_n
    } else if w_lb <= 100_000.0 {
        (6.0 * w_lb + 450_000.0) / 70.0 * g.weight_n / w_lb
    } else {
        0.15 * g.weight_n
    };
    let m = case(
        &g,
        "towing at the main gear, 1 forward, parallel to drag axis",
    );
    let d: f64 = m.legs.iter().map(|l| l.drag_n).sum();
    // 0.75 F_TOW per main gear unit.
    let n_main = m.legs.iter().filter(|l| l.drag_n != 0.0).count() as f64;
    assert!((d + 0.75 * f_tow_n * n_main).abs() < 1e-6);
    let a = case(
        &g,
        "towing at the auxiliary gear, swiveled forward, aft (6)",
    );
    let aux = a.legs.iter().map(|l| l.drag_n).fold(0.0, f64::max);
    assert!((aux - f_tow_n).abs() < 1e-6);
}

#[test]
fn pivoting_is_in_horizontal_equilibrium_with_friction_0_8_on_sliding_wheels() {
    let g = compute(&c25(), Some(2.5)).unwrap();
    let k = g
        .cases
        .iter()
        .find(|c| c.label.starts_with("pivoting about"))
        .unwrap();
    let (sx, sy): (f64, f64) = k
        .legs
        .iter()
        .fold((0.0, 0.0), |a, l| (a.0 + l.drag_n, a.1 + l.side_n));
    assert!(sx.abs() < 1e-6 && sy.abs() < 1e-6);
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    assert!((v / g.weight_n - 1.0).abs() < 1e-9);
    // Every sliding wheel carries 0.8 of its vertical.
    for l in k.legs.iter().skip(1) {
        let h = (l.drag_n * l.drag_n + l.side_n * l.side_n).sqrt();
        assert!((h / l.vertical_n - 0.8).abs() < 1e-9);
    }
}

#[test]
fn deflated_tires_25_511_scale_multiple_wheel_units() {
    let s = include_str!("../../../examples/transport_far25.toml")
        .replace("stroke_m = 0.50\n", "stroke_m = 0.50\nwheels = 4\n");
    let c = Contract::from_toml_str(&s).unwrap();
    let g = compute(&c, Some(2.5)).unwrap();
    let base = case(&g, "level landing, nose wheel just clear");
    let one = case(&g, "level landing, nose wheel just clear, 1 tire deflated");
    let two = case(&g, "level landing, nose wheel just clear, 2 tires deflated");
    for (b, (o, t)) in base.legs.iter().zip(one.legs.iter().zip(&two.legs)) {
        assert!((o.vertical_n / b.vertical_n - 0.6).abs() < 1e-12);
        assert!((t.drag_n / b.drag_n - 0.5).abs() < 1e-12);
    }
    // Side-load condition keeps 100 % of the vertical load.
    let sb = case(&g, "side load");
    let so = case(&g, "side load, 1 tire deflated");
    assert!((so.legs[0].vertical_n / sb.legs[0].vertical_n - 1.0).abs() < 1e-12);
    assert!((so.legs[0].side_n / sb.legs[0].side_n - 0.6).abs() < 1e-12);
    // Single-wheel units (the nose gear) are untouched, and no cases appear without wheels.
    assert!(compute(&c25(), Some(2.5))
        .unwrap()
        .cases
        .iter()
        .all(|k| !k.clause.contains("25.511")));
}

fn four_wheel_mains() -> Contract {
    let s = include_str!("../../../examples/transport_far25.toml")
        .replace("stroke_m = 0.50\n", "stroke_m = 0.50\nwheels = 4\n");
    Contract::from_toml_str(&s).unwrap()
}

#[test]
fn braked_roll_with_deflated_tires_25_511_e() {
    // Hand calculation, W = 20 000 kg * G0. Main-wheels-only braked roll: 1.2 W split over two mains,
    // each 0.6 W, drag 0.8 of that. One or two deflated tires: vertical factor max(0.6*1.2, 1.0) = 1.0 (not below 1 g),
    // so each main carries 0.5 W; drag per inflated tire is unchanged, so the unit drag is
    // 0.48 W * 3/4 and 0.48 W * 2/4.
    let w = 20_000.0 * G0;
    let g = compute(&four_wheel_mains(), Some(2.5)).unwrap();
    let one = case(&g, "braked roll, main wheels only, 1 tire deflated");
    let two = case(&g, "braked roll, main wheels only, 2 tires deflated");
    assert!(one.clause.contains("25.511(e)"));
    for k in [one, two] {
        assert!((k.legs[0].vertical_n - 0.5 * w).abs() < 1e-6);
        assert!((k.legs[1].vertical_n - 0.5 * w).abs() < 1e-6);
    }
    assert!((one.legs[0].drag_n - 0.48 * w * 0.75).abs() < 1e-6);
    assert!((two.legs[0].drag_n - 0.48 * w * 0.5).abs() < 1e-6);
    // No wheels given, no 25.511(e) cases.
    assert!(compute(&c25(), Some(2.5))
        .unwrap()
        .cases
        .iter()
        .all(|k| !k.clause.contains("25.511(e)")));
}

#[test]
fn jacking_25_519_b_1_is_1_33_vertical_with_0_33_horizontal() {
    // Example CG: moments 142 200 kg m / 20 000 kg -> x = 7.11 m; nose at 1.0, mains at 8.8 m.
    // Static shares: nose (8.8 - 7.11)/7.8 = 0.216667 W, each main (7.11 - 1.0)/7.8/2 = 0.391667 W.
    let w = 20_000.0 * G0;
    let g = compute(&c25(), Some(2.5)).unwrap();
    let nose = 0.216_666_667 * w;
    let main = 0.391_666_667 * w;
    let v = case(&g, "jacking at nose, vertical only");
    assert!((v.legs[0].vertical_n - 1.33 * nose).abs() < 1.0 && v.legs[0].drag_n == 0.0);
    let aft = case(&g, "jacking at main left, with horizontal aft");
    assert!((aft.legs[0].vertical_n - 1.33 * main).abs() < 1.0);
    assert!((aft.legs[0].drag_n - 0.33 * main).abs() < 1.0);
    let fwd = case(&g, "jacking at main right, with horizontal forward");
    assert!((fwd.legs[0].drag_n + 0.33 * main).abs() < 1.0);
    let lat = case(&g, "jacking at main right, with horizontal lateral");
    assert!((lat.legs[0].side_n - 0.33 * main).abs() < 1.0);
    assert_eq!(v.clause, "25.519(b)(1)");
}
