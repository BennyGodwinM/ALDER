use alder_core::contract::{
    Contract, ControlKind, ControlSurface, GearPoint, GearType, TailBumper,
};
use alder_core::ground::{compute, GroundCase, GroundLoads};
use alder_core::units::G0;

// light_twin_gear_far23: 2 000 kg, CG x = 1117/2000 = 0.5585 m, z = 315/2000 = 0.1575 m; nose at
// x = -1.6, mains at x = 0.9, y = +-1.6, ground z = -1.2.
const W: f64 = 2000.0 * G0;
const A: f64 = 0.5585 + 1.6;
const B: f64 = 0.9 - 0.5585;
const E: f64 = 0.1575 + 1.2;

fn gear() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_gear_far23.toml")).unwrap()
}

fn run(c: &Contract) -> GroundLoads {
    compute(c, Some(3.0)).unwrap()
}

fn case<'a>(g: &'a GroundLoads, label: &str) -> &'a GroundCase {
    g.cases
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("no case '{label}'"))
}

fn moment(g: &GroundLoads, label: &str) -> [f64; 3] {
    let i = g.cases.iter().position(|c| c.label == label).unwrap();
    g.balance[i].moment_nm
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6 * b.abs().max(1.0), "{a} vs {b}");
}

#[test]
fn level_attitudes_are_balanced_by_inertia_23_471_23_479() {
    let g = run(&gear());
    let i = g
        .cases
        .iter()
        .position(|c| c.label == "level landing, nose wheel just clear")
        .unwrap();
    let b = &g.balance[i];
    close(b.load_factor[2], 3.0);
    close(b.load_factor[0], g.k * 3.0);
    // Nose-down pitching acceleration from the main reactions behind and below the CG.
    let v = (3.0 - 2.0 / 3.0) * W;
    let my = -B * v - E * g.k * 3.0 * W;
    close(b.moment_nm[1], my);
    assert!(b.angular_accel_rad_s2[1] < 0.0);
    // Inclined reactions pass so that there is no pitching moment (Appendix C arms a', b').
    assert!(moment(&g, "level landing, inclined reactions")[1].abs() < 1e-6);
}

#[test]
fn braked_roll_in_both_level_attitudes_with_brake_torque_limit_23_493() {
    let g = run(&gear());
    let k = case(&g, "braked roll");
    let vm = 1.33 * W * A / (A + B + 0.8 * E);
    close(k.legs[0].vertical_n + k.legs[1].vertical_n, vm);
    close(k.legs[2].vertical_n, 1.33 * W - vm);
    assert!(moment(&g, "braked roll")[1].abs() < 1e-6);
    let clear = case(&g, "braked roll, nose wheel just clear");
    close(clear.legs[0].drag_n, 0.8 * 1.33 * W / 2.0);
    // Brake torque 1 000 N m at a rolling radius of 0.25 m caps each main at 4 000 N.
    let mut c = gear();
    for l in &mut c.gear.as_mut().unwrap().legs {
        l.axle_height_m = Some(0.25);
        if l.name != "nose" {
            l.max_brake_torque_nm = Some(1000.0);
        }
    }
    let g = run(&c);
    close(
        case(&g, "braked roll, nose wheel just clear").legs[0].drag_n,
        4000.0,
    );
    let k = case(&g, "braked roll");
    close(k.legs[0].drag_n, 4000.0);
    let vm = (1.33 * W * A - 8000.0 * E) / (A + B);
    close(k.legs[0].vertical_n + k.legs[1].vertical_n, vm);
}

#[test]
fn side_load_is_listed_in_both_senses_23_485() {
    let g = run(&gear());
    let a = case(&g, "side load");
    let b = case(&g, "side load, opposite direction");
    close(a.legs[0].side_n, -b.legs[1].side_n);
    close(a.legs[1].side_n, -b.legs[0].side_n);
}

#[test]
fn design_landing_weight_23_473() {
    let mut c = gear();
    c.aircraft.max_landing_mass_kg = Some(1900.0);
    let g = run(&c);
    let k = case(&g, "level landing, nose wheel just clear");
    let v: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    close(v, (3.0 - 2.0 / 3.0) * 1900.0 * G0);
    // Braking stays at the maximum weight (23.473(a)).
    let br = case(&g, "braked roll, nose wheel just clear");
    close(br.legs[0].vertical_n, 1.33 * W / 2.0);
    // 1 900 kg is 95 % of the maximum; 1 700 kg is below what 23.473(b) allows and is reported.
    assert!(g
        .issues
        .iter()
        .all(|i| i.path != "aircraft.max_landing_mass_kg"));
    c.aircraft.max_landing_mass_kg = Some(1700.0);
    assert!(run(&c)
        .issues
        .iter()
        .any(|i| i.path == "aircraft.max_landing_mass_kg" && i.message.contains("23.473(b)")));
}

#[test]
fn jacking_on_gear_and_airframe_points_23_507() {
    let g = run(&gear());
    let nose = W * B / (A + B);
    let k = case(&g, "jacking on landing gear, with horizontal forward");
    close(k.legs[0].vertical_n, 1.35 * nose);
    close(k.legs[0].drag_n, -0.4 * nose);
    assert!(g.cases.iter().all(|c| !c.label.contains("airframe")));
    assert!(g.issues.iter().any(|i| i.path == "gear.jack_points"));
    let mut c = gear();
    let p = |name: &str, x: f64, y: f64| GearPoint {
        name: name.into(),
        position_m: [x, y, -0.3],
    };
    c.gear.as_mut().unwrap().jack_points = vec![
        p("wing left", 0.8, -2.0),
        p("wing right", 0.8, 2.0),
        p("tail", 4.8, 0.0),
    ];
    let g = run(&c);
    let k = case(&g, "jacking on airframe jack points, vertical only");
    // Moment balance: the tail jack takes W (0.5585 - 0.8)/4.0 < 0, so it would be in tension.
    close(k.legs[2].vertical_n, 1.35 * W * (0.5585 - 0.8) / 4.0);
    assert!(moment(&g, "jacking on airframe jack points, vertical only")[1].abs() < 1e-6);
    assert!(g.issues.iter().any(|i| i.message.contains("tension")));
}

#[test]
fn towing_magnitudes_and_reactions_23_509() {
    let g = run(&gear());
    let nose = W * B / (A + B);
    let main = W * A / (A + B) / 2.0;
    let k = case(&g, "towing at main left, load 2 (+y)");
    let get = |n: &str| k.legs.iter().find(|l| l.leg == n).unwrap();
    let f = get("towing fitting main left");
    close(f.drag_n.hypot(f.side_n), 0.225 * W);
    close(get("main left").side_n, -f.side_n);
    close(get("main left axle reaction").drag_n, -f.drag_n);
    close(get("main left").vertical_n, main);
    // Auxiliary gear: 0.3 W forward; the wheel reacts up to its vertical reaction, inertia the rest.
    let label = "towing at nose, load 5, swivelled forward, forward";
    let k = case(&g, label);
    let get = |n: &str| k.legs.iter().find(|l| l.leg == n).unwrap();
    close(get("towing fitting nose").drag_n, -0.3 * W);
    close(get("nose axle reaction").drag_n, nose);
    let i = g.cases.iter().position(|c| c.label == label).unwrap();
    close(g.balance[i].load_factor[0], -(0.3 * W - nose) / W);
    close(g.balance[i].load_factor[2], 1.0);
    let k = case(
        &g,
        "towing at nose, load 9, swivelled 45 deg from forward, forward in plane of wheel",
    );
    let f = k
        .legs
        .iter()
        .find(|l| l.leg == "towing fitting nose")
        .unwrap();
    close(f.drag_n.hypot(f.side_n), 0.15 * W);
    // A tow point near the plane of symmetry takes the auxiliary-gear loads.
    let mut c = gear();
    c.gear.as_mut().unwrap().tow_points = vec![GearPoint {
        name: "tail ring".into(),
        position_m: [5.0, 0.0, -0.2],
    }];
    let g = run(&c);
    let k = case(
        &g,
        "towing at tow point tail ring, load 6, swivelled forward, aft",
    );
    close(k.legs.last().unwrap().drag_n, 0.3 * W);
}

#[test]
fn pivoting_is_in_horizontal_equilibrium_23_511_a() {
    let g = run(&gear());
    let k = case(&g, "pivoting about main left");
    assert!(k.clause == "23.511(a)");
    assert!(k.legs.iter().map(|l| l.drag_n).sum::<f64>().abs() < 1e-6);
    assert!(k.legs.iter().map(|l| l.side_n).sum::<f64>().abs() < 1e-6);
    close(k.legs.iter().map(|l| l.vertical_n).sum(), W);
    for l in k.legs.iter().skip(1) {
        close(l.drag_n.hypot(l.side_n), 0.8 * l.vertical_n);
    }
}

#[test]
fn dual_wheels_and_deflated_tires_23_511_b_c() {
    let mut c = gear();
    for l in &mut c.gear.as_mut().unwrap().legs {
        if l.name == "main left" {
            l.wheels = Some(2);
        }
    }
    let g = run(&c);
    let base = case(&g, "level landing, nose wheel just clear");
    let dual = case(
        &g,
        "level landing, nose wheel just clear, dual wheels 60/40 on main left",
    );
    close(dual.legs[0].vertical_n, 0.6 * base.legs[0].vertical_n);
    close(dual.legs[1].vertical_n, 0.4 * base.legs[0].vertical_n);
    let flat = case(
        &g,
        "level landing, nose wheel just clear, deflated tire on main left",
    );
    close(flat.legs[0].vertical_n, 0.6 * base.legs[0].vertical_n);
    close(flat.legs[0].drag_n, 0.6 * base.legs[0].drag_n);
    let side = case(&g, "side load");
    let flat = case(&g, "side load, deflated tire on main left");
    close(flat.legs[0].vertical_n, side.legs[0].vertical_n);
    close(flat.legs[0].side_n, 0.6 * side.legs[0].side_n);
    let br = case(&g, "braked roll, deflated tire on main left");
    close(
        br.legs[0].vertical_n,
        case(&g, "braked roll").legs[0].vertical_n,
    );
    close(
        br.legs[0].drag_n,
        0.6 * case(&g, "braked roll").legs[0].drag_n,
    );
    // Single wheels: no such cases.
    assert!(run(&gear())
        .cases
        .iter()
        .all(|c| !c.clause.contains("23.511(b)")));
}

#[test]
fn steering_torque_23_499_d_e() {
    let g = run(&gear());
    assert!(g
        .issues
        .iter()
        .any(|i| i.message.contains("23.499(d), (e)")));
    let mut c = gear();
    let nose = &mut c.gear.as_mut().unwrap().legs[0];
    nose.steering_torque_nm = Some(300.0);
    nose.pedal_steering_ratio_m = Some(0.2);
    let g = run(&c);
    let label = "nose wheel power steering, torque nose left";
    close(case(&g, label).legs[0].vertical_n, 1.33 * W * B / (A + B));
    close(moment(&g, label)[2], 1.33 * 300.0 + 0.0);
    // Pedal force 200 lb (below 5 000 lb weight, so no factor) times 0.2 m.
    let label = "nose wheel pedal steering, torque nose right";
    close(moment(&g, label)[2], -0.2 * 200.0 * 4.448_221_615_260_5);
    c.gear.as_mut().unwrap().legs[0].steering_torque_limit_nm = Some(350.0);
    close(
        moment(&run(&c), "nose wheel power steering, torque nose left")[2],
        350.0,
    );
}

#[test]
fn skiplane_side_force_23_505() {
    assert!(run(&gear()).cases.iter().all(|c| c.clause != "23.505"));
    let mut c = gear();
    let g = c.gear.as_mut().unwrap();
    g.skiplane = Some(true);
    g.ski_side_force_point_m = Some([5.5, 0.0, 0.2]);
    let g = run(&c);
    let label = "skiplane, main left frozen, side force +y";
    let k = case(&g, label);
    close(k.legs.last().unwrap().side_n, 0.036 * W);
    close(k.legs[1].side_n, -0.036 * W);
    // The frozen ski holds the side force and its yawing moment, so the airplane does not accelerate.
    let m = moment(&g, label);
    assert!(m[2].abs() < 1e-6, "{m:?}");
}

fn tail_wheel() -> Contract {
    let mut c = gear();
    let g = c.gear.as_mut().unwrap();
    g.kind = GearType::Taildragger;
    g.legs[0].name = "tail".into();
    g.legs[0].position_m = [5.0, 0.0, -0.8];
    g.legs[1].position_m[0] = 0.2;
    g.legs[2].position_m[0] = 0.2;
    c
}

#[test]
fn tail_wheel_supplementary_loads_23_497() {
    let g = run(&tail_wheel());
    // Tail-down: the tail wheel takes (n - L) W a/d, a = 0.5585 - 0.2, d = 4.8.
    let r = (3.0 - 2.0 / 3.0) * W * 0.3585 / 4.8;
    let k = case(&g, "tail wheel obstruction");
    close(k.legs[2].vertical_n, r / 2.0_f64.sqrt());
    close(k.legs[2].drag_n, r / 2.0_f64.sqrt());
    let stat = W * 0.3585 / 4.8;
    let k = case(&g, "tail wheel side load +y, trailing");
    close(k.legs[0].vertical_n, stat);
    close(k.legs[0].side_n, stat);
    assert!(g
        .issues
        .iter()
        .any(|i| i.message.contains("swivel or lock")));
    assert!(g.issues.iter().any(|i| i.path == "gear.tail_bumper"));
    let mut c = tail_wheel();
    let gr = c.gear.as_mut().unwrap();
    gr.legs[0].swivel_trail_m = Some(0.1);
    gr.legs[0].tail_wheel_lock = Some(true);
    gr.tail_bumper = Some(TailBumper {
        position_m: [6.0, 0.0, -0.3],
        vertical_n: 2000.0,
        drag_n: 500.0,
        side_n: 0.0,
    });
    let g = run(&c);
    let label = "tail wheel side load -y, swivelled 90 deg";
    let i = g.cases.iter().position(|c| c.label == label).unwrap();
    assert!((g.balance[i].points_m[0][1] + 0.1).abs() < 1e-12);
    assert!(case(&g, "tail wheel side load -y, trailing").clause == "23.497(b)(2)");
    close(
        case(&g, "tail bumper, designer's load").legs[0].vertical_n,
        2000.0,
    );
}

#[test]
fn tie_down_hinge_moments_at_65_knots_23_415_c() {
    let mut c = gear();
    c.control_surfaces = vec![ControlSurface {
        name: "rudder".into(),
        kind: ControlKind::Rudder,
        parent: "vtail".into(),
        area_m2: 0.6,
        mean_chord_m: 0.35,
        count: 1,
        mass_kg: None,
        cn: None,
        hinge: None,
        conditions: Vec::new(),
        tab: None,
    }];
    let g = run(&c);
    let v = 65.0 * 0.514_444_444_444;
    let q = 0.5 * 1.225 * v * v;
    let t = &g.tie_down[0];
    assert!(
        (t.hinge_moment_nm - 0.75 * 0.35 * 0.6 * q).abs() < 1e-3,
        "{}",
        t.hinge_moment_nm
    );
    close(t.system_moment_nm, 1.25 * t.hinge_moment_nm);
    assert!(run(&gear()).tie_down.is_empty());
}
