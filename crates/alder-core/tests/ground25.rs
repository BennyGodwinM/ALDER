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
    // lift = W, at the design landing weight (aircraft.max_landing_mass_kg = 17 000 kg).
    assert!((v / (17_000.0 * G0) - 1.5).abs() < 1e-9);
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
    // The drift may be to either side: each main gear is listed with the side load both ways.
    let m = case(&g, "lateral drift landing, opposite direction");
    for (a, b) in k.legs.iter().zip(&m.legs) {
        assert_eq!(
            (a.vertical_n, a.drag_n, a.side_n),
            (b.vertical_n, b.drag_n, -b.side_n)
        );
    }
}

#[test]
fn braked_roll_uses_1_2_and_a_drag_of_0_8() {
    let g = compute(&c25(), Some(2.5)).unwrap();
    let k = case(&g, "braked roll, main wheels only");
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    let d: f64 = k.legs.iter().map(|l| l.drag_n).sum();
    assert!((v / (17_000.0 * G0) - 1.2).abs() < 1e-9);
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
    // 0.75 F_TOW per main gear unit, applied at the towing fittings.
    let fittings: Vec<f64> = m
        .legs
        .iter()
        .filter(|l| l.leg.starts_with("towing fitting"))
        .map(|l| l.drag_n)
        .collect();
    assert_eq!(fittings.len(), 2);
    assert!(fittings.iter().all(|d| (d + 0.75 * f_tow_n).abs() < 1e-6));
    // 25.509(c)(2)(i): an aft reaction at each loaded axle, not above the vertical there (0.3917 W).
    let v_main = 0.391_666_667 * g.weight_n;
    for l in m.legs.iter().filter(|l| l.leg.ends_with("axle reaction")) {
        assert!((l.drag_n - (0.75 * f_tow_n).min(v_main)).abs() < 1.0);
    }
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
    // Hand calculation, W = design landing weight 17 000 kg * G0. Main-wheels-only braked roll: 1.2 W split over two mains,
    // each 0.6 W, drag 0.8 of that. One or two deflated tires: vertical factor max(0.6*1.2, 1.0) = 1.0 (not below 1 g),
    // so each main carries 0.5 W; drag per inflated tire is unchanged, so the unit drag is
    // 0.48 W * 3/4 and 0.48 W * 2/4.
    let w = 17_000.0 * G0;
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

// Hand values for transport_far25: full load 20 000 kg with CG x = 7.11 m and z = -520/20 000 = -0.026 m,
// nose at x = 1.0, mains at x = 8.8, y = +-2.6, ground z = -2.6.
const W: f64 = 20_000.0 * G0;
const E: f64 = -0.026 + 2.6;

#[test]
fn braked_roll_all_wheels_includes_the_braking_pitching_moment_25_493_b_1() {
    // V_M (A + B + mu E) = n W A, with A = 6.11, B = 1.69, mu = 0.8 and n W = 1.2 x 17 000 kg.
    let g = compute(&c25(), Some(2.5)).unwrap();
    let k = case(&g, "braked roll, all wheels");
    let nw = 1.2 * 17_000.0 * G0;
    let vm = nw * 6.11 / (7.8 + 0.8 * E);
    assert!((k.legs[0].vertical_n - vm / 2.0).abs() < 1e-6);
    assert!((k.legs[0].drag_n - 0.4 * vm).abs() < 1e-6);
    assert!((k.legs[2].vertical_n - (nw - vm)).abs() < 1e-6 && k.legs[2].drag_n == 0.0);
    // No pitching acceleration: the moment of the ground loads about the CG vanishes.
    let i = g.cases.iter().position(|c| c.label == k.label).unwrap();
    assert!(g.balance[i].moment_nm[1].abs() < 1e-3);
}

#[test]
fn turning_moves_load_to_the_outer_main_wheel_25_495() {
    let g = compute(&c25(), Some(2.5)).unwrap();
    let k = case(&g, "turning, side reactions +y");
    let mains = W * 6.11 / 7.8;
    let shift = 0.5 * W * E / 5.2;
    // Ground side loads toward +y, the airplane inertia outward toward -y: the left (-y) wheel is outer.
    assert!((k.legs[0].vertical_n - (mains / 2.0 + shift)).abs() < 1e-6);
    assert!((k.legs[1].vertical_n - (mains / 2.0 - shift)).abs() < 1e-6);
    let side: f64 = k.legs.iter().map(|l| l.side_n).sum();
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    assert!((side - 0.5 * W).abs() < 1e-6 && (v - W).abs() < 1e-6);
    for l in &k.legs {
        assert!((l.side_n - 0.5 * l.vertical_n).abs() < 1e-9);
    }
    // Roll is balanced: the side loads at E below the CG and the vertical difference cancel.
    let i = g.cases.iter().position(|c| c.label == k.label).unwrap();
    assert!(g.balance[i].moment_nm[0].abs() < 1e-3);
    let m = case(&g, "turning, side reactions -y");
    assert!((m.legs[1].vertical_n - k.legs[0].vertical_n).abs() < 1e-9);
}

#[test]
fn six_fps_case_at_take_off_weight_25_473_a_3() {
    // v = 6 ft/s = 1.8288 m/s, main stroke 0.5 m: n = v^2/(2 g 0.7 0.5) + 1.
    let n6 = 1.828_8_f64.powi(2) / (2.0 * G0 * 0.7 * 0.5) + 1.0;
    let g = compute(&c25(), Some(2.5)).unwrap();
    let k = case(
        &g,
        "level landing, nose wheel just clear, 6 fps at take-off weight",
    );
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    assert!((v - (n6 - 1.0) * W).abs() < 1e-6);
    // Without a landing mass the design landing weight is the condition mass and the case is covered.
    let mut c = c25();
    c.aircraft.max_landing_mass_kg = None;
    let g = compute(&c, Some(2.5)).unwrap();
    assert!(g.cases.iter().all(|k| !k.label.contains("6 fps")));
    assert!(g.assumptions.iter().any(|a| a.contains("6 fps")));
}

#[test]
fn every_loading_condition_is_run_25_471_b() {
    // Without the payload (2 000 kg at x = 8.0) the CG moves forward to (142 200 - 16 000)/18 000 =
    // 7.011 m, which puts more of the braked-roll load on the nose wheel than the full load does.
    let g = compute(&c25(), Some(2.5)).unwrap();
    let full = case(&g, "braked roll, all wheels").legs[2].vertical_n;
    let fwd = case(&g, "braked roll, all wheels, condition no payload").legs[2].vertical_n;
    assert!(fwd > full);
}

#[test]
fn landing_loads_act_at_the_axle_when_given_25_479_d_3() {
    let base = compute(&c25(), Some(2.5)).unwrap();
    assert!(base
        .issues
        .iter()
        .any(|i| i.message.contains("axle_height_m")));
    let mut c = c25();
    for l in &mut c.gear.as_mut().unwrap().legs {
        l.axle_height_m = Some(0.5);
    }
    let g = compute(&c, Some(2.5)).unwrap();
    let i = g
        .cases
        .iter()
        .position(|k| k.label == "level landing, nose wheel just clear")
        .unwrap();
    assert!((g.balance[i].points_m[0][2] - (-2.1)).abs() < 1e-12);
    // Pitching moment about the CG (+ nose up): V acts (8.8 - 7.11) m aft, the drag E - 0.5 m below.
    let v: f64 = g.cases[i].legs.iter().map(|l| l.vertical_n).sum();
    let my = -1.69 * v - (E - 0.5) * 0.25 * v;
    assert!((g.balance[i].moment_nm[1] - my).abs() < 1e-3);
    // Braking stays at the ground contact point (25.493).
    let j = g
        .cases
        .iter()
        .position(|k| k.label == "braked roll, main wheels only")
        .unwrap();
    assert!((g.balance[j].points_m[0][2] - (-2.6)).abs() < 1e-12);
}

fn tail_wheel() -> Contract {
    let mut c = c25();
    let g = c.gear.as_mut().unwrap();
    g.kind = alder_core::contract::GearType::Taildragger;
    g.legs[0].name = "tail".into();
    g.legs[0].position_m = [16.0, 0.0, -2.0];
    g.legs[1].position_m[0] = 6.0;
    g.legs[2].position_m[0] = 6.0;
    c
}

#[test]
fn tail_wheel_reaction_at_45_degrees_25_481_b() {
    let g = compute(&tail_wheel(), Some(2.5)).unwrap();
    let v = case(&g, "tail-down landing");
    let a = case(
        &g,
        "tail-down landing, tail wheel reaction 45 deg up and aft",
    );
    assert!(v.legs[2].drag_n == 0.0);
    assert!((a.legs[2].drag_n - a.legs[2].vertical_n).abs() < 1e-9);
    assert!((a.legs[2].vertical_n - v.legs[2].vertical_n).abs() < 1e-9);
    assert!(case(&g, "braked roll, main wheels only").clause == "25.493(a)");
    assert!(g.cases.iter().any(|k| k.clause == "25.495"));
}

#[test]
fn gear_kinds_25_477() {
    use alder_core::contract::GearType;
    let kind = |k: GearType| {
        let mut c = c25();
        c.gear.as_mut().unwrap().kind = k;
        compute(&c, Some(2.5))
    };
    // Retractable: the arrangement follows from the leg positions, here a nose wheel.
    let r = kind(GearType::Retractable).unwrap();
    assert!(r.cases.iter().any(|k| k.label == "nose wheel yaw"));
    assert!(r.issues.iter().any(|i| i.path == "gear.kind"));
    for k in [GearType::Bicycle, GearType::Skid, GearType::None] {
        let e = kind(k).unwrap_err();
        assert!(e[0].path == "gear.kind" && e[0].message.contains("not computed"));
    }
}
