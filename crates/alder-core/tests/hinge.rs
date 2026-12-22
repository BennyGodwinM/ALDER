//! Flight-condition hinge moments, control systems, tabs and secondary controls (hinge.rs).
//! Hand values use q = 1/2 x 1.225 x V^2.

use alder_core::contract::{
    validate, Contract, ControlKind, ControlSurface, ControlSystem, HingeData, PilotControl,
    SecondaryControl, SecondaryDevice, Severity, SurfaceCondition, TabData, TabFunction,
    TrimTabEffect,
};
use alder_core::controls::{compute, to_json, ControlLoads};

fn twin() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap()
}
fn transport() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap()
}

const LBF: f64 = 4.448_221_615_260_5;
/// q at 69 m/s.
const Q: f64 = 2916.1125;

fn surf<'a>(c: &'a mut Contract, name: &str) -> &'a mut ControlSurface {
    c.control_surfaces
        .iter_mut()
        .find(|s| s.name == name)
        .unwrap()
}

/// Example twin with elevator derivatives and one condition at 69 m/s: alpha 5 deg, delta 15 deg.
fn elevator() -> Contract {
    let mut c = twin();
    let e = surf(&mut c, "elevator");
    e.hinge = Some(HingeData {
        ch0: 0.0,
        ch_alpha_per_rad: -0.1,
        ch_delta_per_rad: -0.6,
        cn0: 0.0,
        cn_alpha_per_rad: Some(3.0),
        cn_delta_per_rad: Some(2.0),
        trim_tab: None,
    });
    e.conditions.push(SurfaceCondition {
        name: "pull-up at VA".into(),
        v_eas_ms: 69.0,
        alpha_deg: 5.0,
        delta_deg: 15.0,
    });
    c
}

fn system(kind: ControlKind, gearing: f64) -> ControlSystem {
    ControlSystem {
        name: "pitch".into(),
        kind,
        pilot_control: PilotControl::Stick,
        gearing_m: Some(gearing),
        boost_ratio: None,
        autopilot_hinge_moment_nm: None,
        power_hinge_moment_nm: None,
        dual: false,
        reliable_hinge_data: false,
        hinge_moment_factor: None,
        horn_arm_m: None,
        gust_lock: false,
        gust_dynamic_factor: None,
        stop_impact_factor: None,
    }
}

// Ch = -0.1 x 5 deg - 0.6 x 15 deg = -0.1658063; q S c = Q x 0.55 x 0.30 = 481.159; H = -79.779 N m.
const H: f64 = 79.779;

#[test]
fn hinge_moment_and_normal_force_follow_the_derivatives() {
    let r = compute(&elevator()).unwrap();
    let k = &r.flight.cases[0];
    assert_eq!(k.condition, "pull-up at VA");
    assert!((k.q_pa - Q).abs() < 1e-6);
    assert!(
        (k.hinge_moment_nm + H).abs() < 0.01,
        "{}",
        k.hinge_moment_nm
    );
    // Cn = 3 x 0.0872665 + 2 x 0.2617994 = 0.7853982; N = Cn q S = 1259.67 N.
    assert!((k.normal_force_n.unwrap() - 1259.67).abs() < 0.05);
    assert_eq!(k.pieces, 2);
    assert!(k.limited.is_none() && r.flight.systems.is_empty());
    assert!(r
        .not_modelled
        .iter()
        .any(|n| n.contains("no [[control_systems]]")));
}

#[test]
fn pilot_effort_limits_the_surface_load_and_caps_the_system_load() {
    let mut c = elevator();
    let mut s = system(ControlKind::Elevator, 0.15);
    s.dual = true;
    s.horn_arm_m = Some(0.1);
    c.control_systems.push(s);
    let r = compute(&c).unwrap();
    // 167 lbf x 0.15 = 111.43 N m for both pieces; unlimited 159.56.
    let lim = 167.0 * LBF * 0.15;
    let l = r.flight.cases[0].limited.as_ref().unwrap();
    assert!((l.hinge_moment_nm + lim / 2.0).abs() < 1e-9);
    // delta' = (H'/qSc - Ch_a a)/Ch_d = 10.224 deg.
    assert!((l.delta_deg - 10.224).abs() < 0.005, "{}", l.delta_deg);
    let n = (3.0 * 5f64.to_radians() + 2.0 * l.delta_deg.to_radians()) * Q * 0.55;
    assert!((l.normal_force_n.unwrap() - n).abs() < 1e-6);
    let y = &r.flight.systems[0];
    assert!((y.computed_nm.unwrap() - 2.0 * H).abs() < 0.02);
    assert!((y.design_nm.unwrap() - lim).abs() < 1e-9);
    assert_eq!(y.governed_by, "most the pilot or devices can produce");
    assert!((y.floor_nm.unwrap() - 100.0 * LBF * 0.15).abs() < 1e-9);
    let d = y.dual.as_ref().unwrap();
    assert!((d.opposed_each_n - 0.75 * 167.0 * LBF).abs() < 1e-9);
    assert!((d.same_direction_moment_nm - 1.5 * lim).abs() < 1e-9);
    assert!((y.horn_force_n.unwrap() - 15.0 * lim).abs() < 1e-6);
}

#[test]
fn system_load_is_125_percent_with_the_minimum_force_floor() {
    let mut c = elevator();
    c.control_systems.push(system(ControlKind::Elevator, 0.3));
    let y = compute(&c).unwrap().flight.systems.remove(0);
    assert!((y.design_nm.unwrap() - 1.25 * 2.0 * H).abs() < 0.03);
    assert_eq!(y.governed_by, "factored hinge moment");
    // A long-geared system: the 100 lbf minimum governs.
    c.control_systems[0].gearing_m = Some(1.0);
    let y = compute(&c).unwrap().flight.systems.remove(0);
    assert!((y.design_nm.unwrap() - 100.0 * LBF).abs() < 1e-9);
    assert_eq!(y.governed_by, "minimum pilot force");
    // Part 23 flight-test data: factor 1.0.
    c.control_systems[0].gearing_m = Some(0.3);
    c.control_systems[0].hinge_moment_factor = Some(1.0);
    let y = compute(&c).unwrap().flight.systems.remove(0);
    assert!((y.design_nm.unwrap() - 2.0 * H).abs() < 0.02);
    // An autopilot stronger than the pilot sets the cap and the surface-load limit.
    c.control_systems[0].gearing_m = Some(0.15);
    c.control_systems[0].autopilot_hinge_moment_nm = Some(400.0);
    let r = compute(&c).unwrap();
    assert!(r.flight.cases[0].limited.is_none());
    assert_eq!(r.flight.systems[0].cap_nm, Some(400.0));
}

#[test]
fn trim_tab_assists_the_pilot_when_the_load_is_pilot_limited() {
    let mut c = elevator();
    surf(&mut c, "elevator").hinge.as_mut().unwrap().trim_tab = Some(TrimTabEffect {
        ch_delta_per_rad: -0.2,
        cn_delta_per_rad: Some(-0.5),
        max_deflection_deg: 10.0,
    });
    c.control_systems.push(system(ControlKind::Elevator, 0.15));
    let r = compute(&c).unwrap();
    let k = &r.flight.cases[0];
    let l = k.limited.as_ref().unwrap();
    // The elevator hinge moment is negative; a tab trailing edge up (negative) opposes it.
    assert!((l.tab_deg + 10.0).abs() < 1e-9);
    let qsc = Q * 0.55 * 0.30;
    let tab = 0.2 * 10f64.to_radians() * qsc; // 16.795 N m
    let lim = 167.0 * LBF * 0.15 / 2.0;
    // The system still holds the limit; the surface goes further.
    assert!((l.hinge_moment_nm + lim).abs() < 1e-9);
    let d = ((-(lim + tab) / qsc) + 0.1 * 5f64.to_radians()) / -0.6;
    assert!((l.delta_deg - d.to_degrees()).abs() < 1e-9);
    let n = (3.0 * 5f64.to_radians() + 2.0 * d + 0.5 * 10f64.to_radians()) * Q * 0.55;
    assert!((l.normal_force_n.unwrap() - n).abs() < 1e-6);
}

#[test]
fn aileron_deflections_and_cases_follow_23_455() {
    let mut c = twin();
    c.aileron = Some(alder_core::contract::Aileron {
        section_cm_delta_per_rad: None,
        eta_start: 0.6,
        eta_end: 0.95,
        max_deflection_deg: 20.0,
        max_deflection_va_deg: Some(15.0),
        cl_delta_per_rad: 0.14,
        cl_p: -0.45,
    });
    surf(&mut c, "aileron").hinge = Some(HingeData {
        ch0: 0.0,
        ch_alpha_per_rad: -0.1,
        ch_delta_per_rad: -0.5,
        cn0: 0.0,
        cn_alpha_per_rad: None,
        cn_delta_per_rad: None,
        trim_tab: None,
    });
    let r = compute(&c).unwrap();
    let d = &r.flight.aileron_deflections;
    // VA 69, VC 90, VD 125: 15, 15 x 69/90 = 11.5 and 15 x 69/(3 x 125) = 2.76 degrees.
    assert_eq!(d.len(), 3);
    for (a, want) in d.iter().zip([15.0, 11.5, 2.76]) {
        assert!((a.delta_deg - want).abs() < 1e-9, "{}", a.delta_deg);
    }
    assert!(d[1].clause == "23.455(a)(2)(ii)");
    assert!((d[0].roll_rate_rad_s - d[1].roll_rate_rad_s).abs() < 1e-9);
    assert!((d[2].roll_rate_rad_s - d[0].roll_rate_rad_s / 3.0).abs() < 1e-9);
    // Rolling at VA, n = 0: no angle of attack, H = -0.5 x 15 deg x q S c, one piece down, one up.
    let h = 0.5 * 15f64.to_radians() * Q * 0.55 * 0.25;
    let va: Vec<_> = r
        .flight
        .cases
        .iter()
        .filter(|k| k.condition == "roll at VA, n = 0")
        .collect();
    assert_eq!(va.len(), 2);
    assert!((va[0].hinge_moment_nm + h).abs() < 1e-9 && va[0].pieces == 1);
    assert!((va[1].hinge_moment_nm - h).abs() < 1e-9);
    assert!(va[0].normal_force_n.is_none());
    // n = 2/3 n1 with alpha = n W/(q S CL_alpha): n1 = 2.1 + 24000/(W + 10000).
    let n1 = 2.1 + 24_000.0 / (2000.0 / 0.453_592_37 + 10_000.0);
    let alpha = 2.0 / 3.0 * n1 * 2000.0 * 9.80665 / (Q * 17.0 * 5.0);
    let k = r
        .flight
        .cases
        .iter()
        .find(|k| k.condition == "roll at VA, n = 2/3 n1")
        .unwrap();
    assert!((k.alpha_deg - alpha.to_degrees()).abs() < 1e-6);
    // Neutral ailerons in symmetric flight: largest and smallest of the V-n points.
    let neutral: Vec<_> = r
        .flight
        .cases
        .iter()
        .filter(|k| k.clause == "23.455(a)(1)")
        .collect();
    assert_eq!(neutral.len(), 2);
    assert!(neutral.iter().all(|k| k.delta_deg == 0.0 && k.pieces == 2));
    assert!(neutral[0].hinge_moment_nm > 0.0 && neutral[1].hinge_moment_nm < 0.0);
}

#[test]
fn tab_loads_for_trim_and_servo_tabs() {
    let mut c = elevator();
    c.control_systems.push(system(ControlKind::Elevator, 0.15));
    let tab = |name: &str, function| ControlSurface {
        name: name.into(),
        kind: ControlKind::Tab,
        parent: "htail".into(),
        area_m2: 0.05,
        mean_chord_m: 0.08,
        count: 1,
        mass_kg: None,
        cn: None,
        hinge: None,
        conditions: Vec::new(),
        tab: Some(TabData {
            function,
            cn_delta_per_rad: 2.0,
            cn0: 0.0,
            ch_delta_per_rad: Some(-0.5),
            max_deflection_deg: Some(10.0),
            v_eas_ms: None,
            primary: Some("elevator".into()),
            deflection_ratio: Some(-0.5),
            trim_offset_deg: None,
        }),
    };
    c.control_surfaces.push(tab("trim", TabFunction::Trim));
    c.control_surfaces.push(tab("servo", TabFunction::Servo));
    let r = compute(&c).unwrap();
    assert!(validate(&c).iter().all(|i| i.severity != Severity::Error));
    // Trim tab at VD = 125: q = 9570.3 Pa, N = 2 x 10 deg x q x 0.05 = 167.03 N.
    let t = &r.flight.tabs[0];
    assert!((t.normal_force_n - 167.03).abs() < 0.01 && t.v_eas_ms == 125.0);
    // Servo tab follows the pilot-limited elevator deflection, 0.5 x 10.224 deg.
    let s = &r.flight.tabs[1];
    let d = r.flight.cases[0].limited.as_ref().unwrap().delta_deg;
    assert!((s.tab_deg - 0.5 * d).abs() < 1e-9);
    assert!((s.normal_force_n - 2.0 * s.tab_deg.to_radians() * Q * 0.05).abs() < 1e-6);
    // Balance tab: the unlimited 15 degrees.
    c.control_surfaces
        .last_mut()
        .unwrap()
        .tab
        .as_mut()
        .unwrap()
        .function = TabFunction::Balance;
    let r = compute(&c).unwrap();
    assert!((r.flight.tabs[1].tab_deg - 7.5).abs() < 1e-9);
}

fn lever(name: &str, device: SecondaryDevice, radius_m: Option<f64>) -> SecondaryControl {
    SecondaryControl {
        name: name.into(),
        device,
        radius_m,
        force_n: None,
        torque_nm: None,
    }
}

#[test]
fn secondary_controls_of_25_405_and_23_405() {
    let mut c = transport();
    c.secondary_controls = vec![
        lever("flap lever", SecondaryDevice::Lever, Some(5.0 * 0.0254)),
        lever("small knob", SecondaryDevice::Lever, Some(0.0254)),
        lever("long lever", SecondaryDevice::Lever, Some(0.5)),
        lever("trim knob", SecondaryDevice::Twist, None),
        lever("parking brake", SecondaryDevice::PushPull, None),
    ];
    let r = compute(&c).unwrap();
    let s = &r.flight.secondary;
    assert_eq!(s.len(), 4);
    // ((1 + 5)/3) x 50 = 100 lb; floor 50 and ceiling 150 lb; twist 133 in-lb = 15.027 N m.
    assert!((s[0].force_n.unwrap() - 100.0 * LBF).abs() < 1e-9);
    assert!((s[1].force_n.unwrap() - 50.0 * LBF).abs() < 1e-9);
    assert!((s[2].force_n.unwrap() - 150.0 * LBF).abs() < 1e-9);
    assert!((s[3].torque_nm.unwrap() - 15.027).abs() < 0.001);
    assert!(r
        .issues
        .iter()
        .any(|i| i.path == "secondary_controls.parking brake"));
    // Part 23 prints no values.
    let mut c = twin();
    c.secondary_controls = vec![lever("flap", SecondaryDevice::Lever, Some(0.1))];
    let r = compute(&c).unwrap();
    assert!(r.flight.secondary.is_empty());
    c.secondary_controls[0].force_n = Some(250.0);
    assert_eq!(
        compute(&c).unwrap().flight.secondary[0].force_n,
        Some(250.0)
    );
}

#[test]
fn part25_ground_gust_system_loads_of_25_415_e_to_g() {
    let mut c = transport();
    let q = 0.5 * 1.225 * (65.0f64 * 1852.0 / 3600.0).powi(2);
    // Two elevator pieces, K = 0.75, c 0.45, S 1.9; x 1.25 x 1.6.
    let h = 2.0 * 0.75 * 0.45 * 1.9 * q;
    let mut s = system(ControlKind::Elevator, 0.5);
    s.dual = true;
    c.control_systems.push(s);
    let g = |c: &Contract| -> ControlLoads { compute(c).unwrap() };
    let r = g(&c);
    let y = r.flight.systems[0].ground.clone().unwrap();
    assert!((y.surface_side_nm - 1.25 * 1.6 * h).abs() < 1e-9);
    // Stops to cockpit: at most 2 x 0.75 x 250 lbf (stick) x gearing.
    let cap = 1.5 * 250.0 * LBF * 0.5;
    assert!((y.cockpit_side_nm.unwrap() - cap.min(y.surface_side_nm)).abs() < 1e-9);
    // Rational analysis (>= 1.2) and a stop impact factor.
    c.control_systems[0].gust_dynamic_factor = Some(1.2);
    c.control_systems[0].stop_impact_factor = Some(1.5);
    let r = g(&c);
    let y = r.flight.systems[0].ground.clone().unwrap();
    assert!((y.surface_side_nm - 1.25 * 1.2 * 1.5 * h).abs() < 1e-9);
    let e = r
        .ground_gust
        .iter()
        .find(|e| e.kind == ControlKind::Elevator)
        .unwrap();
    assert!(
        (e.system_dynamic_moment_nm.unwrap().abs() - 1.2 * e.system_moment_nm.abs()).abs() < 1e-9
    );
    // Wheel rows: single tangential force 1.25 x the couple force (80 and 40 lb).
    let w = r
        .pilot_forces
        .iter()
        .find(|p| p.control == "aileron wheel (x D)")
        .unwrap();
    assert!((w.single_tangential_max_n.unwrap() - 100.0 * LBF).abs() < 1e-9);
    assert!((w.single_tangential_min_n.unwrap() - 50.0 * LBF).abs() < 1e-9);
    // Two-thirds of the maximum force for reliable data.
    let v: serde_json::Value = serde_json::from_str(&to_json(&r)).unwrap();
    assert_eq!(v["control_systems"][0]["ground"]["dynamic_factor"], 1.2);
}

#[test]
fn reliable_hinge_data_uses_two_thirds_of_the_part25_force() {
    let mut c = transport();
    let e = surf(&mut c, "elevator");
    e.hinge = elevator().control_surfaces[1].hinge.clone();
    e.conditions = vec![SurfaceCondition {
        name: "x".into(),
        v_eas_ms: 180.0,
        alpha_deg: 0.0,
        delta_deg: 15.0,
    }];
    c.control_systems.push(system(ControlKind::Elevator, 0.5));
    let full = compute(&c).unwrap();
    c.control_systems[0].reliable_hinge_data = true;
    let two = compute(&c).unwrap();
    let h = |r: &ControlLoads| {
        r.flight.cases[0]
            .limited
            .as_ref()
            .unwrap()
            .hinge_moment_nm
            .abs()
    };
    assert!((h(&full) - 250.0 * LBF * 0.5 / 2.0).abs() < 1e-9);
    assert!((h(&two) - 2.0 / 3.0 * h(&full)).abs() < 1e-9);
}

#[test]
fn validator_rejects_bad_control_system_and_tab_data() {
    let mut c = elevator();
    let mut s = system(ControlKind::Rudder, -1.0);
    s.gust_dynamic_factor = Some(1.1);
    c.control_systems.push(s);
    surf(&mut c, "elevator").tab = Some(TabData {
        function: TabFunction::Servo,
        cn_delta_per_rad: 1.0,
        cn0: 0.0,
        ch_delta_per_rad: None,
        max_deflection_deg: None,
        v_eas_ms: None,
        primary: None,
        deflection_ratio: None,
        trim_offset_deg: None,
    });
    let v = validate(&c);
    for path in [
        "control_systems[0].pilot_control",
        "control_systems[0].gearing_m",
        "control_systems[0].gust_dynamic_factor",
        "control_surfaces[1].tab",
        "control_surfaces[1].tab.primary",
        "control_surfaces[1].tab.deflection_ratio",
    ] {
        assert!(
            v.iter()
                .any(|i| i.path == path && i.severity == Severity::Error),
            "{path}: {v:?}"
        );
    }
}
