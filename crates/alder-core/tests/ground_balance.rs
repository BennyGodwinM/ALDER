//! Part 25 ground conditions balanced by inertia and carried into the wing and fuselage, the handling
//! conditions that need designer data, and the tie-down point loads of 23.415(c) / 25.519(c).

use alder_core::contract::{validate, Contract, Severity};
use alder_core::ground::{compute, CaseBalance, GroundCase, GroundLoads, LegLoad};
use alder_core::units::G0;

const BASE: &str = include_str!("../../../examples/transport_far25.toml");

// transport_far25: full load 20 000 kg, CG (7.11, 0, -0.026); nose at x = 1.0, mains at x = 8.8,
// y = +-2.6, ground z = -2.6; design landing mass 17 000 kg.
const W: f64 = 20_000.0 * G0;
const WL: f64 = 17_000.0 * G0;
const A: f64 = 6.11;
const B: f64 = 1.69;
const E: f64 = 2.574;

/// The example with `extra` lines added to every main leg, `nose` to the nose leg and `gear` to `[gear]`.
fn contract(gear: &str, nose: &str, mains: &str) -> Contract {
    let mut s = BASE.to_string();
    if !mains.is_empty() {
        s = s.replace("stroke_m = 0.50\n", &format!("stroke_m = 0.50\n{mains}\n"));
    }
    if !nose.is_empty() {
        s = s.replacen(
            "stroke_m = 0.40\n",
            &format!("stroke_m = 0.40\n{nose}\n"),
            1,
        );
    }
    s = s.replacen(
        "kind = \"tricycle\"\n",
        &format!("kind = \"tricycle\"\n{gear}\n"),
        1,
    );
    Contract::from_toml_str(&s).unwrap()
}

fn run(c: &Contract) -> GroundLoads {
    compute(c, Some(2.5)).unwrap()
}

fn case<'a>(g: &'a GroundLoads, label: &str) -> (&'a GroundCase, &'a CaseBalance) {
    let i = g
        .cases
        .iter()
        .position(|k| k.label == label)
        .unwrap_or_else(|| panic!("no case {label}"));
    (&g.cases[i], &g.balance[i])
}

fn leg<'a>(k: &'a GroundCase, name: &str) -> &'a LegLoad {
    k.legs.iter().find(|l| l.leg == name).unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-4 * b.abs().max(1.0), "{a} != {b}");
}

#[test]
fn every_distributed_case_closes_and_lists_what_it_leaves_local() {
    let g = run(&contract("", "", ""));
    let a = g.airframe.as_ref().unwrap();
    assert!(a.fuselage_included && a.cases.len() > 50);
    for c in &a.cases {
        assert!(
            c.closure_force < 1e-9 && c.closure_moment < 1e-9,
            "{}",
            c.label
        );
    }
    // Jacking and rebound are local conditions, not an equilibrium of the airplane.
    assert!(a.local_only.iter().any(|c| c == "25.519(b)(1)"));
    assert!(a.local_only.iter().any(|c| c == "25.487(b)"));
    // Past the last load the fuselage resultant is zero.
    let end = a.fuselage.iter().map(|r| r.station).fold(0.0, f64::max);
    for r in a.fuselage.iter().filter(|r| r.station == end) {
        assert!(r.max.abs() < 1e-3 && r.min.abs() < 1e-3, "{r:?}");
    }
}

#[test]
fn wing_root_takes_the_gear_half_the_lift_and_the_inertia_relief() {
    // Three wheels without pitching acceleration, n = 2.5 at the CG: the ground reaction is 1.5 W_L and
    // the nose share follows from mu(p) = -(p_x - x_cg) - 0.25 E: nose 5.4665, mains -2.3335.
    let nose = 1.5 * WL * 2.3335 / (2.3335 + 5.4665);
    let main = 0.5 * (1.5 * WL - nose);
    let label = "level landing, three wheels, no pitching acceleration";
    let g = run(&contract("", "", ""));
    let (k, b) = case(&g, label);
    close(leg(k, "nose").vertical_n, nose);
    assert!(b.moment_nm.iter().all(|m| m.abs() < 1e-3));
    let a = g.airframe.as_ref().unwrap();
    let c = a.cases.iter().find(|c| c.label == label).unwrap();
    close(c.right_root.shear_n, main + 0.5 * WL);
    close(c.left_root.shear_n, main + 0.5 * WL);
    close(c.right_root.drag_n, 0.25 * main);
    // The same fuel spread over the wing relieves the root by n m/2 g (scaled to the landing weight).
    let s = BASE.replace(
        "mass_kg = 3200.0\nposition_m = [7.5, 0.0, 0.0]\n",
        "mass_kg = 3200.0\nposition_m = [7.5, 0.0, 0.0]\nspanwise = { surface = \"wing\", eta_start = 0.0, eta_end = 1.0 }\n",
    );
    assert_ne!(s, BASE);
    let g = run(&Contract::from_toml_str(&s).unwrap());
    let a = g.airframe.as_ref().unwrap();
    let c = a.cases.iter().find(|c| c.label == label).unwrap();
    let relief = 2.5 * 0.5 * 3200.0 * (17.0 / 20.0) * G0;
    close(c.right_root.shear_n, main + 0.5 * WL - relief);
}

#[test]
fn a_fuselage_gear_leg_loads_the_fuselage_not_the_wing() {
    let g = run(&contract("", "", "attach = \"fuselage\""));
    let a = g.airframe.as_ref().unwrap();
    let c = a
        .cases
        .iter()
        .find(|c| c.label == "level landing, nose wheel just clear")
        .unwrap();
    // Only the lift is left on the wing.
    close(c.right_root.shear_n, 0.5 * WL);
}

#[test]
fn one_side_braking_25_499_b() {
    // V1 = W/2 - Vn/2 on the braked (+y) main, D = 0.8 V1, pitch: Vn = (b W + 0.8 E W/2)/(a + b + 0.4 E).
    let vn = (B + 0.4 * E) / (A + B + 0.4 * E) * W;
    let v1 = 0.5 * (W - vn);
    let g = run(&contract("", "", ""));
    let (k, b) = case(&g, "one-side braking, +y main gear braked");
    close(leg(k, "nose").vertical_n, vn);
    close(leg(k, "main right").vertical_n, v1);
    close(leg(k, "main left").vertical_n, v1);
    close(leg(k, "main right").drag_n, 0.8 * v1);
    assert_eq!(leg(k, "main left").drag_n, 0.0);
    // Yaw: nose side load = -y D / wheelbase, and no side load factor at the CG.
    close(leg(k, "nose").side_n, -2.6 * 0.8 * v1 / (A + B));
    assert!(k.legs.iter().map(|l| l.side_n).sum::<f64>().abs() < 1e-6);
    assert!(
        b.moment_nm.iter().all(|m| m.abs() < 1e-3),
        "{:?}",
        b.moment_nm
    );
    close(b.load_factor[0], 0.8 * v1 / W);
    assert_eq!(k.clause, "25.499(b)");
}

#[test]
fn steering_torque_with_1_33_static_nose_load_25_499_e() {
    let g = run(&contract("", "steering_torque_nm = 5000.0", ""));
    let (k, b) = case(
        &g,
        "steering torque with 1.33 x static nose load, nose left",
    );
    // The full load has the largest static nose reaction: (8.8 - 7.11)/7.8 W.
    let vn = 1.33 * (8.8 - 7.11) / 7.8 * W;
    close(leg(k, "nose").vertical_n, vn);
    close(leg(k, "main left").vertical_n, 0.5 * (W - vn));
    assert_eq!(b.leg_torques_nm, vec![("nose".to_string(), 5000.0)]);
    close(b.moment_nm[2], 5000.0);
    // Without the torque the case is not computed and a warning says so.
    let g = run(&contract("", "", ""));
    assert!(!g.cases.iter().any(|k| k.clause == "25.499(e)"));
    assert!(g.issues.iter().any(|i| i.message.contains("25.499(e)")));
}

#[test]
fn brake_torque_limits_25_507_a_and_25_493_c() {
    let mains =
        "axle_height_m = 0.5\nstatic_brake_torque_nm = 10000.0\nmax_brake_torque_nm = 20000.0";
    // 25.507(a): 1.2 x 10 000 / 0.5 = 24 000 N per unit, below 0.55 of the static vertical.
    let g = run(&contract("", "", mains));
    let (k, _) = case(&g, "reversed braking");
    close(leg(k, "main left").drag_n, -24_000.0);
    // 25.493(c) only when substantiated.
    let (k, _) = case(&g, "braked roll, main wheels only");
    close(leg(k, "main left").drag_n, 0.8 * 0.6 * WL);
    let g = run(&contract("brake_drag_substantiated = true", "", mains));
    let (k, _) = case(&g, "braked roll, main wheels only");
    close(leg(k, "main left").drag_n, 40_000.0);
    assert!(k.clause.contains("(c)"));
    // All wheels down: V_main (A + B) = 1.2 W_L A - E x 80 000.
    let (k, b) = case(&g, "braked roll, all wheels");
    close(
        2.0 * leg(k, "main left").vertical_n,
        (1.2 * WL * A - E * 80_000.0) / (A + B),
    );
    assert!(b.moment_nm[1].abs() < 1e-3);
}

fn tail_wheel(extra: &str) -> Contract {
    let s = BASE
        .replace("kind = \"tricycle\"", "kind = \"taildragger\"")
        .replace(
            "name = \"nose\"\nposition_m = [1.0, 0.0, -2.6]\n",
            &format!("name = \"tail\"\nposition_m = [15.0, 0.0, -2.6]\n{extra}\n"),
        )
        .replace("8.8, -2.6, -2.6", "6.5, -2.6, -2.6")
        .replace("8.8, 2.6, -2.6", "6.5, 2.6, -2.6");
    Contract::from_toml_str(&s).unwrap()
}

#[test]
fn tail_wheel_reversed_braking_resultant_passes_through_the_cg_25_507_c() {
    let g = run(&tail_wheel(""));
    let (k, b) = case(&g, "reversed braking");
    assert_eq!(k.clause, "25.507(a), (c)");
    assert!(b.moment_nm[1].abs() < 1e-2, "{}", b.moment_nm[1]);
    close(k.legs.iter().map(|l| l.vertical_n).sum(), W);
    // Mains 0.61 m ahead of the CG, tail 7.89 m aft: V_main = W 7.89 / (8.5 + 0.55 E).
    close(
        2.0 * leg(k, "main left").vertical_n,
        W * 7.89 / (8.5 + 0.55 * E),
    );
}

#[test]
fn tail_wheel_swivel_and_lock_25_497_b_c() {
    let g = run(&tail_wheel("swivel_trail_m = 0.2\ntail_wheel_lock = true"));
    let stat = 0.61 / 8.5 * W;
    let (k, b) = case(&g, "tail wheel swivelled 90 deg");
    close(leg(k, "tail").vertical_n, stat);
    close(leg(k, "tail").side_n, stat);
    assert_eq!(k.clause, "25.497(b)");
    let i = k.legs.iter().position(|l| l.leg == "tail").unwrap();
    close(b.points_m[i][0], 14.8);
    close(b.points_m[i][1], 0.2);
    let (k, b) = case(&g, "tail wheel trailing with lock");
    assert_eq!(k.clause, "25.497(c)");
    close(b.points_m[0][0], 15.0);
}

#[test]
fn ramp_weight_for_ground_handling_25_489() {
    let s = BASE.replace(
        "mtow_kg = 20000.0\n",
        "mtow_kg = 20000.0\nmax_ramp_mass_kg = 20100.0\n",
    );
    let g = run(&Contract::from_toml_str(&s).unwrap());
    let total = |label: &str| {
        case(&g, label)
            .0
            .legs
            .iter()
            .map(|l| l.vertical_n)
            .sum::<f64>()
    };
    close(total("turning, side reactions +y"), 20_100.0 * G0);
    close(
        total("braked roll, main wheels only, ramp weight 1.0"),
        20_100.0 * G0,
    );
    // 25.493(d) stays at the design take-off weight.
    close(total("nose gear dynamic braking"), W);
    let bad = Contract::from_toml_str(&s.replace("20100.0", "19000.0")).unwrap();
    assert!(validate(&bad)
        .iter()
        .any(|i| i.severity == Severity::Error && i.path == "aircraft.max_ramp_mass_kg"));
}

#[test]
fn tail_down_attitude_turns_the_loads_into_airplane_axes_25_481_c() {
    let g = run(&contract("tail_down_attitude_deg = 10.0", "", ""));
    let (_, b) = case(&g, "tail-down landing");
    let (s, c) = 10.0_f64.to_radians().sin_cos();
    // Ground vertical 1.5 W_L plus lift W_L, drag 0.375 W_L.
    close(b.load_factor[0], 0.375 * c - 2.5 * s);
    close(b.load_factor[2], 2.5 * c + 0.375 * s);
    let (_, level) = case(&g, "level landing, nose wheel just clear");
    assert_eq!(level.attitude_deg, 0.0);
}

#[test]
fn drift_landing_deflection_moves_the_wheels_25_479_d_2_ii() {
    let d = "static_deflection_m = 0.1\nmax_reaction_deflection_m = 0.3";
    let g = run(&contract("", d, d));
    let (k, b) = case(&g, "lateral drift landing");
    let i = k.legs.iter().position(|l| l.leg == "main left").unwrap();
    // 0.75 x 0.3 - 0.1 = 0.125 m higher than static.
    close(b.points_m[i][2], -2.475);
}

#[test]
fn deflated_tires_taxi_and_towing_25_511_e_1_f() {
    let g = run(&contract("", "", "wheels = 4"));
    let side = |label: &str| case(&g, label).0.legs.iter().map(|l| l.side_n).sum::<f64>();
    close(
        side("turning, side reactions +y, 1 tire deflated"),
        0.25 * W,
    );
    close(
        side("turning, side reactions +y, 2 tires deflated"),
        0.20 * W,
    );
    let drag = |label: &str| leg(case(&g, label).0, "main left").drag_n;
    close(
        drag("reversed braking, 1 tire deflated"),
        0.5 * drag("reversed braking"),
    );
    let tow = "towing at the main gear, 1 forward, parallel to drag axis";
    let fitting = |label: &str| leg(case(&g, label).0, "towing fitting main left").drag_n;
    close(
        fitting(&format!("{tow}, 1 tire deflated")),
        0.6 * fitting(tow),
    );
    close(
        fitting(&format!("{tow}, 2 tires deflated")),
        0.5 * fitting(tow),
    );
    // The static vertical loads are not reduced with F_TOW.
    let (k, _) = case(&g, &format!("{tow}, 1 tire deflated"));
    close(k.legs.iter().map(|l| l.vertical_n).sum(), W);
}

#[test]
fn tow_point_off_the_gear_and_airframe_jack_points() {
    let s = format!(
        "{}\n[[gear.tow_points]]\nname = \"ring\"\nposition_m = [0.5, 0.0, -1.0]\n\
         [[gear.jack_points]]\nname = \"j nose\"\nposition_m = [2.0, 0.0, -1.0]\n\
         [[gear.jack_points]]\nname = \"j left\"\nposition_m = [8.0, -3.0, -1.0]\n\
         [[gear.jack_points]]\nname = \"j right\"\nposition_m = [8.0, 3.0, -1.0]\n",
        BASE
    );
    let g = run(&Contract::from_toml_str(&s).unwrap());
    // 25.509(b): a fitting on the centreline takes the auxiliary-gear loads, F_TOW forward for load 5.
    let (k, _) = case(
        &g,
        "towing at tow point ring, swiveled forward, forward (5)",
    );
    let aux = leg(
        case(
            &g,
            "towing at the auxiliary gear, swiveled forward, forward (5)",
        )
        .0,
        "towing fitting nose",
    )
    .drag_n;
    close(leg(k, "tow point ring").drag_n, aux);
    // 25.519(b)(2): the nose jack takes (8 - 7.11)/6 of the weight.
    let stat = (8.0 - 7.11) / 6.0 * W;
    let (k, _) = case(&g, "jacking structure j nose, vertical only");
    close(k.legs[0].vertical_n, 1.33 * stat);
    let (k, _) = case(&g, "jacking pad j nose, with horizontal aft");
    close(k.legs[0].vertical_n, 2.0 * stat);
    close(k.legs[0].drag_n, 0.33 * stat);
}

const TIE: &str = "
[gear.tie_down]
reference_area_m2 = 55.0
reference_length_m = 2.4
moment_reference_m = [7.0, 0.0, 0.0]
[[gear.tie_down.wind]]
azimuth_deg = 0.0
force = [0.1, 0.0, 0.3]
[[gear.tie_down.wind]]
azimuth_deg = 90.0
force = [0.0, -0.8, 0.2]
moment = [0.0, 0.0, 0.1]
[[gear.tie_down.points]]
name = \"nose\"
position_m = [1.0, 0.0, -1.0]
anchor_m = [-1.0, 0.0, -2.6]
[[gear.tie_down.points]]
name = \"tail left\"
position_m = [15.0, 0.0, 0.0]
anchor_m = [17.0, -1.5, -2.6]
[[gear.tie_down.points]]
name = \"tail right\"
position_m = [15.0, 0.0, 0.0]
anchor_m = [17.0, 1.5, -2.6]
[[gear.tie_down.points]]
name = \"left wing\"
position_m = [8.0, -10.0, 0.0]
anchor_m = [8.0, -11.5, -2.6]
[[gear.tie_down.points]]
name = \"right wing\"
position_m = [8.0, 10.0, 0.0]
anchor_m = [8.0, 11.5, -2.6]
";

#[test]
fn tie_down_ropes_hold_the_65_knot_wind() {
    let c = Contract::from_toml_str(&format!("{BASE}\n{TIE}")).unwrap();
    assert!(!validate(&c).iter().any(|i| i.severity == Severity::Error));
    let g = run(&c);
    let t = g.tie_points.as_ref().unwrap();
    assert_eq!(t.clause, "25.519(c)");
    // q = 0.5 x 1.225 x (65 x 0.514444)^2 = 684.9 Pa.
    assert!((t.q_pa - 684.9).abs() < 0.5, "{}", t.q_pa);
    let dirs: Vec<[f64; 3]> = c
        .gear
        .as_ref()
        .unwrap()
        .tie_down
        .as_ref()
        .unwrap()
        .points
        .iter()
        .map(|p| {
            let d: [f64; 3] = std::array::from_fn(|i| p.anchor_m[i] - p.position_m[i]);
            let n = d.iter().map(|v| v * v).sum::<f64>().sqrt();
            d.map(|v| v / n)
        })
        .collect();
    for k in &t.cases {
        assert!(k.holds, "{k:?}");
        // No tyre friction: the ropes carry all the horizontal wind.
        for axis in 0..2 {
            let ropes: f64 = k
                .tensions_n
                .iter()
                .zip(&dirs)
                .map(|(t, e)| t * e[axis])
                .sum();
            assert!((ropes + k.force_n[axis]).abs() < 1.0, "{ropes} {k:?}");
        }
        // Vertical: wheels + wind = weight + rope pull.
        let pull: f64 = k.tensions_n.iter().zip(&dirs).map(|(t, e)| t * e[2]).sum();
        let wheels: f64 = k.wheels_n.iter().sum();
        assert!((wheels + k.force_n[2] - k.mass_kg * G0 + pull).abs() < 1.0);
    }
    assert!(t.points.iter().any(|p| p.tension_n > 0.0));
    // Only two azimuths: warned.
    assert!(g.issues.iter().any(|i| i.path == "gear.tie_down.wind"));
    // Without data the case is named as not computed.
    let g = run(&contract("", "", ""));
    assert!(g.tie_points.is_none());
    assert!(g.issues.iter().any(|i| i.path == "gear.tie_down"));
    // An anchor above its fitting is refused.
    let bad = Contract::from_toml_str(&format!(
        "{BASE}\n{}",
        TIE.replace("17.0, 1.5, -2.6", "17.0, 1.5, 2.6")
    ))
    .unwrap();
    assert!(validate(&bad).iter().any(|i| i.severity == Severity::Error));
}

#[test]
fn part_23_tie_down_and_airframe() {
    let s = include_str!("../../../examples/light_twin_gear_far23.toml");
    let tie = TIE
        .replace("[7.0, 0.0, 0.0]", "[0.5, 0.0, 0.0]")
        .replace("[1.0, 0.0, -1.0]", "[-1.0, 0.0, -0.5]")
        .replace("[-1.0, 0.0, -2.6]", "[-1.5, 0.0, -1.2]")
        .replace("[15.0, 0.0, 0.0]", "[5.0, 0.0, 0.0]")
        .replace("[17.0, -1.5, -2.6]", "[5.5, -0.8, -1.2]")
        .replace("[17.0, 1.5, -2.6]", "[5.5, 0.8, -1.2]")
        .replace("[8.0, -10.0, 0.0]", "[0.5, -4.0, 0.0]")
        .replace("[8.0, -11.5, -2.6]", "[0.5, -4.6, -1.2]")
        .replace("[8.0, 10.0, 0.0]", "[0.5, 4.0, 0.0]")
        .replace("[8.0, 11.5, -2.6]", "[0.5, 4.6, -1.2]");
    let g = run(&Contract::from_toml_str(&format!("{s}\n{tie}")).unwrap());
    assert_eq!(g.tie_points.as_ref().unwrap().clause, "23.415(c)");
    let a = g.airframe.as_ref().unwrap();
    assert!(a
        .cases
        .iter()
        .all(|c| c.closure_force < 1e-9 && c.closure_moment < 1e-9));
    assert!(a.local_only.iter().any(|c| c == "23.507"));
    let json: serde_json::Value = serde_json::from_str(&alder_core::ground::to_json(&g)).unwrap();
    assert!(json["airframe"]["wing_envelope"].as_array().unwrap().len() > 100);
    assert!(json["tie_down_points"]["points"].as_array().unwrap().len() == 5);

    // CS 23.415(c) prints 120 km/h: q = 0.5 x 1.225 x (120 / 3.6)^2 = 680.6 Pa, and the
    // airframe and tie-down results cite CS paragraphs.
    let cs = s
        .replace("cert_basis = \"far23\"", "cert_basis = \"cs23\"")
        .replace(
            "cert_amendment = \"",
            "cert_amendment = \"CS-23 Amdt 4\" # ",
        );
    let g = run(&Contract::from_toml_str(&format!("{cs}\n{tie}")).unwrap());
    let t = g.tie_points.as_ref().unwrap();
    assert_eq!((t.clause.as_str(), t.wind), ("CS 23.415(c)", "120 km/h"));
    assert!((t.q_pa - 680.6).abs() < 0.5, "{}", t.q_pa);
    let a = g.airframe.as_ref().unwrap();
    assert!(
        a.local_only.iter().any(|c| c == "CS 23.507"),
        "{:?}",
        a.local_only
    );
    assert!(a.cases.iter().all(|c| c.clause.starts_with("CS ")));
}
