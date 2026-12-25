use alder_core::contract::Contract;
use alder_core::milspec_gear::{compute, GearInput, MilGear};
use alder_core::units::G0;

fn run(inp: &GearInput) -> (MilGear, f64) {
    let text = include_str!("../../../examples/transport_far25.toml")
        .replace("stroke_m = 0.50\n", "stroke_m = 0.50\nwheels = 2\n");
    let c = Contract::from_toml_str(&text).unwrap();
    let w = alder_core::loading::conditions(&c)[0].mass_kg * G0;
    (compute(&c, inp).unwrap(), w)
}

#[test]
fn catapult_loads_follow_the_printed_formulas() {
    let inp = GearInput {
        thrust_n: Some(100_000.0),
        holdback_deg: Some(20.0),
        ..Default::default()
    };
    let (g, w) = run(&inp);
    let lb = 4.448_221_615_260_5;
    let base = (100_000.0 / lb + 5500.0 + 0.2 * w / lb) / 20f64.to_radians().cos();
    let r = g.catapult[0].1 / lb;
    let h = g.catapult[1].1 / lb;
    assert!((r - 1.35 * base).abs() < 1e-6);
    assert!((h - (1.65 * base + 0.06 * r)).abs() < 1e-6);
}

#[test]
fn drift_landing_uses_half_vertical_and_the_printed_side_ratios() {
    let (g, w) = run(&GearInput {
        n_ground: Some(2.0),
        ..Default::default()
    });
    let mains = g
        .cases
        .iter()
        .find(|c| c.clause == "3.11.3.5" && c.label.contains("mains"))
        .unwrap();
    let mut ratios: Vec<f64> = mains
        .legs
        .iter()
        .map(|l| l.side_n.abs() / l.vertical_n)
        .collect();
    ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!((ratios[0] - 0.6).abs() < 1e-9 && (ratios[1] - 0.8).abs() < 1e-9);
    // Both side loads push the airplane the same way: inward on one main, outward on the other.
    assert!(mains.legs[0].side_n * mains.legs[1].side_n > 0.0);
    assert!(mains.legs[0].side_n.abs() > mains.legs[1].side_n.abs());
    // 3.11.3.5: each main sees both the 0.8 inward and the 0.6 outward load.
    for leg in ["main left", "main right"] {
        let inward = |l: &alder_core::ground::LegLoad| {
            let y = if leg == "main left" { 1.0 } else { -1.0 };
            y * l.side_n / l.vertical_n
        };
        let mut seen: Vec<f64> = g
            .cases
            .iter()
            .filter(|c| c.clause == "3.11.3.5" && c.label.contains("mains"))
            .map(|c| inward(c.legs.iter().find(|l| l.leg == leg).unwrap()))
            .collect();
        seen.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(seen.len(), 2);
        assert!((seen[0] + 0.6).abs() < 1e-9 && (seen[1] - 0.8).abs() < 1e-9);
    }
    let aux = g
        .cases
        .iter()
        .find(|c| c.label.contains("auxiliary gear, side right"))
        .unwrap();
    assert!((aux.legs[0].side_n / aux.legs[0].vertical_n - 0.4).abs() < 1e-9);
    assert!(aux.legs[0].vertical_n < 2.0 * w);
}

#[test]
fn arrested_run_with_brakes_sums_to_two_w_and_caps_the_drag_at_w() {
    let (g, w) = run(&GearInput::default());
    let k = g.cases.iter().find(|c| c.clause == "3.11.3.9.2").unwrap();
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    let d: f64 = k.legs.iter().map(|l| l.drag_n).sum();
    assert!((v - 2.0 * w).abs() < 1e-6);
    assert!(d <= w + 1e-6);
}

#[test]
fn dual_wheel_and_flat_tire_loads_use_the_printed_fractions() {
    let (g, w) = run(&GearInput {
        n_ground: Some(2.0),
        carrier: true,
        ..Default::default()
    });
    let flat = g
        .wheels
        .iter()
        .find(|x| x.case == "flat tire landing" && x.leg == "main left")
        .unwrap();
    let unequal = g
        .wheels
        .iter()
        .find(|x| x.case == "symmetrical landing, unequal inflation" && x.leg == "main left")
        .unwrap();
    assert!((flat.wheel_vertical_n / unequal.wheel_vertical_n - 0.45 / 0.6).abs() < 1e-9);
    assert!(unequal.wheel_vertical_n < 2.0 * w);
    assert!(g.wheels.iter().any(|x| x.case == "flat tire taxiing"));
}

#[test]
fn side_load_arrest_only_when_the_hook_force_exceeds_two_w() {
    let (g, w) = run(&GearInput {
        hook_force_n: Some(2.5 * G0 * 20000.0),
        ..Default::default()
    });
    let k = g
        .handling
        .iter()
        .find(|h| h.clause == "3.11.3.9.1")
        .unwrap();
    assert!((k.lateral_n.abs() - w).abs() < 1e-6);
    let (g2, _) = run(&GearInput {
        hook_force_n: Some(1.0 * w),
        ..Default::default()
    });
    assert!(g2.handling.iter().all(|h| h.clause != "3.11.3.9.1"));
}

#[test]
fn tipback_matches_a_hand_moment_balance() {
    let c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let cond = &alder_core::loading::conditions(&c)[0];
    let (xc, zc) = (cond.cg_m[0], cond.cg_m[2]);
    let w = cond.mass_kg * G0;
    let (xb, zb) = (14.0, -1.8);
    let g = compute(
        &c,
        &GearInput {
            bumper_pos_m: Some([xb, zb]),
            bumper_skid: true,
            ..Default::default()
        },
    )
    .unwrap();
    let th = 5.0_f64.to_radians();
    let rot = |x: f64, z: f64| (x * th.cos() + z * th.sin(), -x * th.sin() + z * th.cos());
    let (xc5, zc5) = rot(xc, zc);
    let (xm, zm) = rot(8.8, -2.6);
    let (xb5, zb5) = rot(xb, zb);
    let am = (xm - xc5) + 0.95 * (zm - zc5);
    let ab = (xb5 - xc5) + 0.4 * (zb5 - zc5);
    let nb = w * am / (am - ab);
    let h = g.handling.iter().find(|h| h.label.contains("nose up"));
    if nb >= 0.0 && nb <= w {
        let h = h.expect("tipback case listed");
        assert!((h.vertical_n - nb).abs() < 1e-6 * w);
        assert!((h.lateral_n - 0.2 * nb).abs() < 1e-6 * w);
        assert!((h.forward_n - 0.4 * nb).abs() < 1e-6 * w);
    } else {
        assert!(h.is_none());
    }
}

#[test]
fn taxi_in_engagement_shifts_load_by_hook_moment() {
    let c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let cond = &alder_core::loading::conditions(&c)[0];
    let w = cond.mass_kg * G0;
    let h = 0.25 * w;
    let zh = cond.cg_m[2] - 1.0;
    let g = compute(
        &c,
        &GearInput {
            hook_force_n: Some(h),
            hook_pos_m: Some([0.0, zh]),
            ..Default::default()
        },
    )
    .unwrap();
    let k = g.cases.iter().find(|k| k.clause == "3.11.3.4").unwrap();
    let total: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    assert!((total - w).abs() < 1e-6 * w);
    let nose = k.legs.iter().find(|l| l.leg == "nose").unwrap().vertical_n;
    // Static nose share plus H dz / wheelbase (dz = 1 m, wheelbase 7.8 m): an aft force below the CG
    // pitches the nose down, as braking does.
    let static_nose = w * (8.8 - cond.cg_m[0]) / 7.8;
    assert!((nose - (static_nose + h * 1.0 / 7.8)).abs() < 1e-6 * w);
}

#[test]
fn taxi_in_engagement_unloads_a_tail_wheel() {
    let text = include_str!("../../../examples/transport_far25.toml")
        .replace("kind = \"tricycle\"", "kind = \"taildragger\"")
        .replace(
            "position_m = [1.0, 0.0, -2.6]",
            "position_m = [18.0, 0.0, -2.6]",
        );
    let cg = alder_core::loading::conditions(&Contract::from_toml_str(&text).unwrap())[0].cg_m;
    // Mains 1 m ahead of the CG, tail wheel at 18 m.
    let xm = cg[0] - 1.0;
    let text = text.replace("[8.8, ", &format!("[{xm}, "));
    let c = Contract::from_toml_str(&text).unwrap();
    let w = alder_core::loading::conditions(&c)[0].mass_kg * G0;
    let h = 0.25 * w;
    let g = compute(
        &c,
        &GearInput {
            hook_force_n: Some(h),
            hook_pos_m: Some([0.0, cg[2] - 1.0]),
            ..Default::default()
        },
    )
    .unwrap();
    let k = g.cases.iter().find(|k| k.clause == "3.11.3.4").unwrap();
    let tail = k.legs.iter().find(|l| l.leg == "nose").unwrap().vertical_n;
    let base = 18.0 - xm;
    let static_tail = w * (cg[0] - xm) / base;
    assert!((tail - (static_tail - h * 1.0 / base).max(0.0)).abs() < 1e-6 * w);
}

#[test]
fn dual_wheel_rows_cover_the_three_w_taxi_case_and_the_arrested_cases() {
    let (g, w) = run(&GearInput {
        hook_force_n: Some(0.25 * 9.81 * 20000.0),
        hook_pos_m: Some([0.0, -2.6]),
        carrier: true,
        ..Default::default()
    });
    let text = include_str!("../../../examples/transport_far25.toml").replace(
        "position_m = [1.0, 0.0, -2.6]\n",
        "position_m = [1.0, 0.0, -2.6]\nwheels = 2\n",
    );
    let c = Contract::from_toml_str(&text).unwrap();
    let nose = compute(&c, &GearInput::default()).unwrap();
    // 3.14.3.4: 50 % of the separate 3 W nose gear taxi load, not only of the 2 W share.
    let flat3 = nose
        .wheels
        .iter()
        .find(|x| x.case == "flat tire taxiing, auxiliary gear 3 W")
        .unwrap();
    assert!((flat3.wheel_vertical_n - 1.5 * w).abs() < 1e-6 * w);
    // 3.14.3.2 and 3.14.3.3 on the 3.11.3.4 and 3.11.3.9.2 loads.
    for clause in ["3.11.3.4", "3.11.3.9.2"] {
        let k = g.cases.iter().find(|k| k.clause == clause).unwrap();
        let v = k.legs.iter().find(|l| l.leg == "main left").unwrap();
        for (what, f) in [("flat tire", 0.45), ("unequal inflation", 0.6)] {
            let case = format!("{}, {what}", k.label);
            let row = g
                .wheels
                .iter()
                .find(|x| x.case == case && x.leg == "main left")
                .unwrap();
            assert!((row.wheel_vertical_n - f * v.vertical_n).abs() < 1e-6 * w);
        }
    }
}

#[test]
fn frozen_ski_drag_is_the_opposite_side_thrust() {
    let c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let g = compute(
        &c,
        &GearInput {
            thrust_cold_n: Some(120_000.0),
            ..Default::default()
        },
    )
    .unwrap();
    let left = g
        .handling
        .iter()
        .find(|h| h.label == "frozen ski, main left fixed")
        .unwrap();
    assert_eq!(left.forward_n, -120_000.0);
    let nose = g
        .handling
        .iter()
        .find(|h| h.label == "frozen ski, nose fixed")
        .unwrap();
    assert_eq!(nose.forward_n, -240_000.0);
}

#[test]
fn dual_wheel_rows_are_not_listed_for_a_four_wheel_unit() {
    // 3.14.3 gives the distribution for dual wheels only.
    let text = include_str!("../../../examples/transport_far25.toml")
        .replace("stroke_m = 0.50\n", "stroke_m = 0.50\nwheels = 4\n");
    let c = Contract::from_toml_str(&text).unwrap();
    let g = compute(
        &c,
        &GearInput {
            n_ground: Some(2.0),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(g.wheels.is_empty(), "{:?}", g.wheels);
    for leg in ["main left", "main right"] {
        assert!(g
            .issues
            .iter()
            .any(|i| i.path == format!("gear.legs.{leg}.wheels")));
    }
}
