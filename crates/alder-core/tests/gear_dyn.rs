//! Gear dynamic loads with hand-worked values: 14 CFR 23.479(b)-(d) and Appendix D, 25.479(a),
//! 25.491, 25.511(b).

use alder_core::contract::{
    validate, CertBasis, Contract, GearDynamicsData, LegDynamics, OverhungMass, Severity,
};
use alder_core::gear_dyn::{half_sine_amplification, landing_speeds, spin_up, wheel_pair_loads};
use alder_core::ground::{compute, GroundCase, GroundLoads};
use alder_core::units::G0;

const W: f64 = 2000.0 * G0;

fn light() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_gear_far23.toml")).unwrap()
}

fn transport() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap()
}

fn wheel(i_w: f64) -> LegDynamics {
    LegDynamics {
        wheel_inertia_kgm2: Some(i_w),
        rolling_radius_m: Some(0.2),
        time_to_peak_load_s: Some(0.1),
        ..Default::default()
    }
}

fn with_wheels(mut c: Contract, d: &LegDynamics) -> Contract {
    for l in &mut c.gear.as_mut().unwrap().legs {
        l.dynamics = Some(d.clone());
    }
    c
}

fn case<'a>(g: &'a GroundLoads, label: &str) -> &'a GroundCase {
    g.cases
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("no case '{label}'"))
}

fn close(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1.0), "{a} vs {b}");
}

fn warned(g: &GroundLoads, text: &str) -> bool {
    g.issues.iter().any(|i| i.message.contains(text))
}

#[test]
fn appendix_d_formula_and_its_friction_limit() {
    // F = sqrt(2 x 1 x 50 x 0.8 x 20000 / 0.2) / 0.5 = sqrt(8e6) / 0.5 = 5656.854 N.
    let s = spin_up(1.0, 0.5, 50.0, 0.8, 20_000.0, 0.2);
    close(s.drag_n, 5656.854, 1e-6);
    close(s.vertical_n, 7071.068, 1e-6);
    close(s.time_s, 0.070_710_68, 1e-6);
    assert!(!s.capped);
    // A heavy wheel is not up to speed at the peak: 0.8 F_Vmax, at the peak load.
    let s = spin_up(100.0, 0.5, 50.0, 0.8, 20_000.0, 0.2);
    assert!(s.capped);
    close(s.drag_n, 16_000.0, 1e-12);
    close(s.vertical_n, 20_000.0, 1e-12);
    // Pre-rotated to the contact speed: nothing to spin up.
    assert_eq!(spin_up(1.0, 0.5, -1.0, 0.8, 20_000.0, 0.2).drag_n, 0.0);
}

#[test]
fn spin_up_and_spring_back_cases_23_479_b() {
    // n = 3, so each main carries (3 - 2/3) W / 2 = 22 881.9 N; V_H = 1.2 x 30 = 36 m/s; Iw = 0.4:
    // F = sqrt(2 x 0.4 x 36 x 0.8 x 22881.9 / 0.1) / 0.2 = 11 481 N, above the Appendix C drag
    // K n W / 2 = 8 460 N.
    let c = with_wheels(light(), &wheel(0.4));
    let g = compute(&c, Some(3.0)).unwrap();
    let v = (3.0 - 2.0 / 3.0) * W / 2.0;
    let f = (2.0_f64 * 0.4 * 36.0 * 0.8 * v / 0.1).sqrt() / 0.2;
    close(f, 11_481.0, 1e-3);
    let up = case(&g, "level landing, nose wheel just clear, spin-up");
    assert_eq!(up.clause, "23.479(b), App. D");
    close(up.legs[0].drag_n, f, 1e-9);
    close(up.legs[0].vertical_n, f / 0.8, 1e-9);
    let back = case(&g, "level landing, nose wheel just clear, spring-back");
    close(back.legs[0].drag_n, -f, 1e-9);
    close(back.legs[0].vertical_n, f / 0.8, 1e-9);
    case(&g, "level landing, inclined reactions, spin-up");
    case(&g, "one-wheel landing, spring-back");
    // 23.481(b): no spin-up in the tail-down landing.
    assert!(!g
        .cases
        .iter()
        .any(|c| c.label.starts_with("tail-down landing, s")));
    // The case is balanced: the forward acceleration reverses with the drag.
    let i = g
        .cases
        .iter()
        .position(|c| c.label == "level landing, nose wheel just clear, spring-back")
        .unwrap();
    close(g.balance[i].load_factor[0], -2.0 * f / W, 1e-9);
    assert_eq!(g.dynamics.speeds.as_ref().unwrap().level_ms, 36.0);
}

#[test]
fn drag_is_not_below_appendix_c_23_479_c() {
    // Iw = 0.2 gives 8 118 N, below the Appendix C drag 8 460 N of the same case.
    let c = with_wheels(light(), &wheel(0.2));
    let g = compute(&c, Some(3.0)).unwrap();
    let row = g
        .dynamics
        .spin_up
        .iter()
        .find(|r| r.case == "level landing, nose wheel just clear" && r.leg == "main left")
        .unwrap();
    let base = case(&g, "level landing, nose wheel just clear").legs[0].drag_n;
    close(row.drag_appendix_d_n, 8118.0, 1e-3);
    close(row.drag_design_n, base, 1e-12);
    close(base, 8460.0, 1e-3);
}

#[test]
fn two_wheels_share_the_load_before_appendix_d() {
    let mut c = with_wheels(light(), &wheel(0.4));
    for l in &mut c.gear.as_mut().unwrap().legs {
        l.wheels = Some(2);
    }
    let g = compute(&c, Some(3.0)).unwrap();
    let row = &g.dynamics.spin_up[0];
    let v = row.vertical_max_n;
    let one = (2.0_f64 * 0.4 * 36.0 * 0.8 * (v / 2.0) / 0.1).sqrt() / 0.2;
    close(row.drag_appendix_d_n, 2.0 * one, 1e-9);
}

#[test]
fn fore_aft_frequency_adds_alders_later_spring_back_case() {
    let mut d = wheel(0.4);
    d.fore_aft_frequency_hz = Some(10.0);
    let g = compute(&with_wheels(light(), &d), Some(3.0)).unwrap();
    let row = &g.dynamics.spin_up[0];
    let k = case(
        &g,
        "level landing, nose wheel just clear, spring-back at gear half period",
    );
    // Vertical at t_spin_up + 0.05 s on the linear rise to 0.1 s.
    let frac = ((row.time_s + 0.05) / 0.1).min(1.0);
    close(k.legs[0].vertical_n, row.vertical_max_n * frac, 1e-9);
    close(k.legs[0].drag_n, -row.drag_design_n, 1e-9);
}

#[test]
fn without_data_the_dynamic_loads_are_said_to_be_missing() {
    let g = compute(&light(), Some(3.0)).unwrap();
    assert!(g.cases.iter().all(|c| !c.label.contains("spin-up")));
    assert!(warned(&g, "spin-up and spring-back not computed"));
    assert!(warned(&g, "overhung masses not computed"));
    let g = compute(&transport(), Some(2.5)).unwrap();
    assert!(warned(
        &g,
        "25.491 taxi, take-off and landing roll not computed"
    ));
    assert!(warned(&g, "spin-up and spring-back not computed"));
    // A leg without data: the cases that load it are left out, and said to be.
    let mut c = light();
    for l in c.gear.as_mut().unwrap().legs.iter_mut().skip(1) {
        l.dynamics = Some(wheel(0.4));
    }
    let g = compute(&c, Some(3.0)).unwrap();
    assert!(warned(&g, "that load leg(s) nose"));
    case(&g, "level landing, nose wheel just clear, spin-up");
    assert!(g
        .cases
        .iter()
        .all(|c| c.label != "level landing, inclined reactions, spin-up"));
}

#[test]
fn landing_speeds_25_479_a() {
    // Sea level hot day: 288.15 / (288.15 + 41 / 1.8) = 0.926741, VL2 = 50 / sqrt = 51.939 m/s.
    let s = landing_speeds(CertBasis::Far25, 50.0, &[], Some(5.0));
    close(s.vl1_ms, 50.0, 1e-12);
    close(s.vl2_ms.unwrap(), 51.939, 1e-4);
    close(s.level_ms, 1.25 * 51.939, 1e-4);
    // 5 m/s is 9.7 kt, not above 10 kt.
    assert_eq!(s.tailwind_added_ms, 0.0);
    let s = landing_speeds(CertBasis::Far25, 50.0, &[0.0, 2000.0], Some(7.0));
    assert_eq!(s.vl2_altitude_m, Some(2000.0));
    close(s.tail_down_ms.unwrap(), s.vl2_ms.unwrap() + 7.0, 1e-12);
    let s = landing_speeds(CertBasis::Far23, 30.0, &[], None);
    close(s.level_ms, 36.0, 1e-12);
    assert!(s.vl2_ms.is_none());
}

#[test]
fn part_25_spin_up_uses_appendix_d_at_1_25_vl2() {
    let mut c = with_wheels(transport(), &wheel(10.0));
    c.speeds.vs0_eas_ms = Some(50.0);
    let g = compute(&c, Some(2.5)).unwrap();
    let up = case(&g, "level landing, nose wheel just clear, spin-up");
    assert!(up.clause.starts_with("25.473(c)(2), 23 App. D"));
    let row = g
        .dynamics
        .spin_up
        .iter()
        .find(|r| r.case == "level landing, nose wheel just clear")
        .unwrap();
    close(row.contact_speed_ms, 1.25 * 51.939, 1e-4);
    let v = row.vertical_max_n;
    let f = (2.0_f64 * 10.0 * row.contact_speed_ms * 0.8 * v / 0.1).sqrt() / 0.2;
    close(row.drag_appendix_d_n, f.min(0.8 * v), 1e-9);
    case(&g, "tail-down landing, spring-back");
    // Lateral drift, side load and deflated tires get no spin-up case.
    assert!(!g
        .cases
        .iter()
        .any(|c| c.label.contains("drift") && c.label.contains("spin")));
    // Friction of 25.473(e) is the designer's, at most 0.8.
    c.gear.as_mut().unwrap().dynamics = Some(GearDynamicsData {
        friction_coefficient: Some(0.5),
        ..Default::default()
    });
    let low = compute(&c, Some(2.5)).unwrap();
    assert!(low.dynamics.spin_up[0].drag_appendix_d_n < g.dynamics.spin_up[0].drag_appendix_d_n);
}

fn roll_leg() -> LegDynamics {
    LegDynamics {
        tire_stiffness_npm: Some(2.0e6),
        strut_stiffness_npm: Some(6.0e5),
        strut_damping_nspm: Some(6.0e4),
        ..Default::default()
    }
}

#[test]
fn rough_ground_profile_and_test_factor_25_491() {
    let mut c = with_wheels(transport(), &roll_leg());
    c.gear.as_mut().unwrap().dynamics = Some(GearDynamicsData {
        runway_profile_m: vec![[0.0, 0.0], [100.0, 0.0]],
        roll_speeds_ms: vec![20.0],
        taxi_load_factor: Some(1.7),
        ..Default::default()
    });
    let flat = compute(&c, Some(2.5)).unwrap();
    // Flat ground: the static load.
    for r in &flat.dynamics.roll {
        close(r.peak_n, r.static_n, 1e-6);
    }
    let t = case(&flat, "taxi, take-off and landing roll, test load factor");
    assert_eq!(t.clause, "25.491");
    let total: f64 = t.legs.iter().map(|l| l.vertical_n).sum();
    close(total, 1.7 * flat.weight_n, 1e-9);
    c.gear
        .as_mut()
        .unwrap()
        .dynamics
        .as_mut()
        .unwrap()
        .runway_profile_m = vec![
        [0.0, 0.0],
        [20.0, 0.0],
        [23.0, 0.08],
        [26.0, 0.0],
        [80.0, 0.0],
    ];
    let bump = compute(&c, Some(2.5)).unwrap();
    for r in &bump.dynamics.roll {
        assert!(r.peak_n > 1.05 * r.static_n, "{} {}", r.peak_n, r.static_n);
    }
    case(&bump, "rough-ground roll over the profile");
    // Without the stiffness data the profile is not run.
    for l in &mut c.gear.as_mut().unwrap().legs {
        l.dynamics = None;
    }
    let none = compute(&c, Some(2.5)).unwrap();
    assert!(warned(&none, "25.491 profile roll not computed"));
    assert!(none.dynamics.roll.is_empty());
}

/// The stroke used up is counted from full extension: static compression plus the compression beyond it.
#[test]
fn rough_ground_stroke_counts_the_static_compression_25_491() {
    let mut c = with_wheels(transport(), &roll_leg());
    c.gear.as_mut().unwrap().dynamics = Some(GearDynamicsData {
        runway_profile_m: vec![
            [0.0, 0.0],
            [20.0, 0.0],
            [23.0, 0.08],
            [26.0, 0.0],
            [80.0, 0.0],
        ],
        roll_speeds_ms: vec![5.0, 20.0, 40.0],
        ..Default::default()
    });
    for l in &mut c.gear.as_mut().unwrap().legs {
        l.stroke_m = 100.0;
        l.static_deflection_m = None;
        l.max_reaction_deflection_m = None;
    }
    let g = compute(&c, Some(2.5)).unwrap();
    let r = g.dynamics.roll[0].clone();
    // Linear strut without preload: sprung weight over 600 kN/m.
    let leg = c.gear.as_ref().unwrap().legs.iter();
    let unsprung = leg
        .clone()
        .find(|l| l.name == r.leg)
        .unwrap()
        .unsprung_mass_kg
        .unwrap_or(0.03 * r.static_n / G0);
    close(
        r.static_stroke_m,
        (r.static_n / G0 - unsprung) * G0 / 6.0e5,
        1e-9,
    );
    assert!(r.peak_stroke_m > 0.0 && !r.over_stroke);

    // A stroke that holds either part alone but not their sum is exceeded.
    let stroke =
        0.5 * (r.static_stroke_m.max(r.peak_stroke_m) + r.static_stroke_m + r.peak_stroke_m);
    let set = |c: &mut Contract, stroke: f64, deflection: Option<f64>| {
        for l in &mut c.gear.as_mut().unwrap().legs {
            if l.name == r.leg {
                l.stroke_m = stroke;
                l.static_deflection_m = deflection;
            }
        }
    };
    set(&mut c, stroke, None);
    let g = compute(&c, Some(2.5)).unwrap();
    let over = g.dynamics.roll.iter().find(|x| x.leg == r.leg).unwrap();
    assert!(over.over_stroke && over.peak_stroke_m < stroke && over.static_stroke_m < stroke);
    assert!(warned(&g, "in the static position and"));

    // With static_deflection_m (strut plus tire), the tire's part is taken off.
    set(&mut c, 100.0, Some(r.static_n / 2.0e6 + 0.25));
    let g = compute(&c, Some(2.5)).unwrap();
    let from_leg = g.dynamics.roll.iter().find(|x| x.leg == r.leg).unwrap();
    assert!(from_leg.static_stroke_m >= 0.25 - 1e-9 && !from_leg.over_stroke);

    // Less than the tire's own deflection: not usable, and the strut spring is used.
    set(&mut c, 100.0, Some(1e-4));
    let g = compute(&c, Some(2.5)).unwrap();
    assert!(warned(&g, "is not above the tire's static deflection"));
}

#[test]
fn unequal_wheel_loads_25_511_b() {
    // d/2 term: (2/3)(0.015)/2 = 0.005 m; crown 0.015 x 0.5 = 0.0075 m; e = 0.0125 m.
    // k1 = 525 kN/m, k2 = 475 kN/m: delta = (10000 - 312.5) / 1e6 = 9.6875 mm.
    let (heavy, light) = wheel_pair_loads(10_000.0, 500_000.0, 0.015, 0.5, [0.0, 0.0]);
    close(heavy, 8367.19, 1e-5);
    close(light, 1632.81, 1e-4);
    // A very stiff tire: one wheel carries everything.
    assert_eq!(
        wheel_pair_loads(1000.0, 1.0e7, 0.015, 0.5, [0.0, 0.0]),
        (1000.0, 0.0)
    );
}

#[test]
fn wheel_loads_of_the_cases_and_the_truck_seesaw() {
    let mut c = transport();
    for l in &mut c.gear.as_mut().unwrap().legs {
        let main = l.name != "nose";
        l.wheels = Some(if main { 4 } else { 2 });
        l.dynamics = Some(LegDynamics {
            tire_stiffness_npm: Some(if main { 4.0e6 } else { 1.0e6 }),
            tire_diameter_differential_m: Some(0.01),
            wheel_spacing_m: Some(0.5),
            truck_pair_fraction: main.then_some(0.55),
            ..Default::default()
        });
    }
    let g = compute(&c, Some(2.5)).unwrap();
    let k = "level landing, nose wheel just clear";
    let row = g
        .dynamics
        .wheel_loads
        .iter()
        .find(|w| w.case == k && w.leg == "main left")
        .unwrap();
    let unit = case(&g, k).legs[0].vertical_n;
    let (heavy, light) = wheel_pair_loads(0.55 * unit, 1.0e6, 0.01, 0.5, [0.0, 0.0]);
    close(row.heavy_wheel_n, heavy, 1e-9);
    close(row.light_wheel_n, light, 1e-9);
    assert!(g
        .dynamics
        .wheel_loads
        .iter()
        .all(|w| !w.case.contains("deflated")));
    // Seesaw not given: said so.
    for l in &mut c.gear.as_mut().unwrap().legs {
        l.dynamics.as_mut().unwrap().truck_pair_fraction = None;
    }
    let g = compute(&c, Some(2.5)).unwrap();
    assert!(warned(&g, "truck seesaw"));
}

#[test]
fn half_sine_pulse_on_one_mode() {
    // Pulse of half the natural period (forcing at resonance): pi/2 without damping.
    close(
        half_sine_amplification(5.0, 0.0, 0.05),
        std::f64::consts::FRAC_PI_2,
        1e-4,
    );
    // A mode much faster than the pulse follows it.
    close(half_sine_amplification(100.0, 0.02, 0.25), 1.0, 0.02);
    assert!(half_sine_amplification(5.0, 0.1, 0.05) < std::f64::consts::FRAC_PI_2);
}

#[test]
fn overhung_mass_response_23_479_d() {
    let mut c = with_wheels(light(), &wheel(0.4));
    c.gear.as_mut().unwrap().dynamics = Some(GearDynamicsData {
        overhung_masses: vec![OverhungMass {
            name: "tip tank".into(),
            mass_kg: 80.0,
            vertical_frequency_hz: 5.0,
            damping_ratio: 0.0,
        }],
        ..Default::default()
    });
    let g = compute(&c, Some(3.0)).unwrap();
    let o = &g.dynamics.overhung[0];
    close(o.ground_factor, 3.0 - 2.0 / 3.0, 1e-9);
    // t_s = 0.1 s, f = 5 Hz: the pulse is one natural period.
    close(
        o.amplification,
        half_sine_amplification(5.0, 0.0, 0.1),
        1e-12,
    );
    close(
        o.vertical_n,
        80.0 * G0 * (1.0 + o.amplification * o.ground_factor),
        1e-12,
    );
    assert_eq!(o.clause, "23.479(d)");
}

#[test]
fn bad_gear_dynamic_data_is_refused() {
    let mut c = with_wheels(light(), &wheel(-1.0));
    c.gear.as_mut().unwrap().dynamics = Some(GearDynamicsData {
        friction_coefficient: Some(1.5),
        runway_profile_m: vec![[1.0, 0.0], [0.0, 0.0]],
        taxi_load_factor: Some(0.5),
        ..Default::default()
    });
    let paths: Vec<String> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.path)
        .collect();
    for p in [
        "gear.legs[0].dynamics.wheel_inertia_kgm2",
        "gear.dynamics.friction_coefficient",
        "gear.dynamics.runway_profile_m",
        "gear.dynamics.taxi_load_factor",
    ] {
        assert!(paths.iter().any(|x| x == p), "{p}: {paths:?}");
    }
}

#[test]
fn the_commented_template_gear_block_parses() {
    // A Windows checkout may give the embedded template CRLF line endings.
    let t = alder_core::contract::TEMPLATE.replace("\r\n", "\n");
    let block = &t[t.find("# [gear]\n").unwrap()..t.find("# Add [[structure.materials]]").unwrap()];
    let open: String = block
        .lines()
        .map(|l| format!("{}\n", l.strip_prefix("# ").unwrap_or(l)))
        .collect();
    let c = Contract::from_toml_str(&format!("{t}\n{open}")).unwrap();
    let gear = c.gear.unwrap();
    assert!(gear.legs[0].dynamics.is_some() && gear.dynamics.is_some());
}
