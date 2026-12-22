use alder_core::contract::{
    validate, Contract, FlapGeometry, FlapPhase, FlapSetting, HighLift, ReserveFuel, Severity,
    SpeedDevice,
};
use alder_core::{fuel, highlift};

const G: f64 = 9.80665;

fn base() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap()
}

fn setting(name: &str, phase: FlapPhase, vf: f64, cl_max: f64, delta_cl: f64) -> FlapSetting {
    FlapSetting {
        name: name.into(),
        phase,
        v_design_eas_ms: vf,
        v_operating_eas_ms: Some(vf - 5.0),
        automatic: false,
        cl_max,
        delta_cl,
        cm_ac: -0.2,
        cl_alpha_per_rad: None,
        cn_flap: Some(1.2),
        cp_chord_frac: Some(0.4),
    }
}

fn geometry() -> FlapGeometry {
    FlapGeometry {
        eta_start: 0.1,
        eta_end: 0.6,
        area_m2: 1.0,
        chord_m: 0.3,
        hinge_chord_frac: Some(0.1),
        actuator_arm_m: Some(0.06),
        support_eta: Some([0.15, 0.55]),
    }
}

fn with_flaps() -> Contract {
    let mut c = base();
    c.high_lift = Some(HighLift {
        flap_settings: vec![
            setting("takeoff", FlapPhase::Takeoff, 62.0, 1.9, 0.4),
            setting("landing", FlapPhase::Landing, 60.0, 2.2, 0.7),
        ],
        flap: Some(geometry()),
        speed_devices: Vec::new(),
    });
    c
}

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn flap_cases_and_loads_part_23() {
    let c = with_flaps();
    assert!(!validate(&c).iter().any(|i| i.severity == Severity::Error));
    let r = highlift::compute(&c).unwrap();
    // 2.0 g at VF for the heaviest condition (not stall limited at these speeds).
    let ff = r
        .cases
        .iter()
        .find(|k| k.item == "landing" && k.point == "FF" && k.condition == "full load")
        .unwrap();
    assert_eq!(ff.n, 2.0);
    assert!(ff.clause.contains("23.345(a)(1)"));
    // Wing lift plus tail load balances n m g.
    assert!(close(
        ff.wing_lift_n + ff.tail_load_n,
        2.0 * ff.mass_kg * G,
        1e-6 * ff.mass_kg * G
    ));
    assert!(ff.root_bending_nm > 0.0);
    // Flap normal force at VF: CN q S = 1.2 * 0.5 * 1.225 * 60^2 * 1.0.
    let q = 0.5 * 1.225 * 60.0 * 60.0;
    let at_vf = r
        .flap_loads
        .iter()
        .find(|f| f.item == "landing" && f.case == "design flap speed")
        .unwrap();
    assert!(close(at_vf.normal_force_n, 1.2 * q, 0.5));
    // Hinge moment F (0.4 - 0.1) 0.3, actuator M / 0.06.
    let m = at_vf.normal_force_n * 0.3 * 0.3;
    assert!(close(at_vf.hinge_moment_nm.unwrap(), m, 1e-6));
    assert!(close(at_vf.actuator_n.unwrap(), m / 0.06, 1e-6));
    let (a, b) = (
        at_vf.support_inboard_n.unwrap(),
        at_vf.support_outboard_n.unwrap(),
    );
    assert!(close(a + b, at_vf.normal_force_n, 1e-6) && a > 0.0 && b > 0.0);
    // Head-on gust of 25 ft/s: V = 60 + 7.62 m/s (no washed flap area in the example).
    let head = r
        .flap_loads
        .iter()
        .find(|f| f.item == "landing" && f.clause == "23.345(d)(1)")
        .unwrap();
    assert!(close(head.v_eas_ms, 67.62, 1e-9));
    // The minimum VF of 23.345(b) is checked for the fully extended position only.
    assert!(r.speed_checks.iter().all(|s| s.item == "landing"));
    assert!(r.speed_checks[0].passes);
    assert!(highlift::to_json(&r).contains("flap_loads"));
}

#[test]
fn flap_lift_moves_the_load_over_the_flap() {
    let c = base();
    // All of the lift from a flap on the inner 40 %: the shape vanishes outboard.
    let (eta, shape) = highlift::lift_shape(&c, 1000.0, 1000.0, 0.0, 0.4).unwrap();
    for (e, s) in eta.iter().zip(&shape) {
        if *e > 0.4 {
            assert_eq!(*s, 0.0);
        }
    }
    let area: f64 = eta
        .windows(2)
        .zip(shape.windows(2))
        .map(|(x, f)| 0.5 * (f[0] + f[1]) * (x[1] - x[0]))
        .sum();
    assert!(close(area, 1000.0, 1e-9));
}

#[test]
fn too_low_vf_is_an_error_and_no_data_is_reported() {
    let mut c = with_flaps();
    let h = c.high_lift.as_mut().unwrap();
    h.flap_settings[1].v_design_eas_ms = 30.0;
    h.flap_settings[1].v_operating_eas_ms = None;
    h.flap_settings[0].cn_flap = None;
    let r = highlift::compute(&c).unwrap();
    assert!(r
        .issues
        .iter()
        .any(|i| i.severity == Severity::Error && i.message.contains("23.345(b)")));
    assert!(r
        .not_computed
        .iter()
        .any(|n| n.contains("give cn_flap") && n.contains("takeoff")));
    assert!(highlift::compute(&base()).is_err());
}

#[test]
fn part_25_gust_speed_checks_and_transition() {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let area: f64 = c
        .surfaces
        .iter()
        .filter(|s| s.kind == alder_core::contract::SurfaceKind::Wing)
        .map(|s| s.area_m2)
        .sum();
    let mtow = c.aircraft.mtow_kg;
    c.aircraft.max_landing_mass_kg = Some(0.85 * mtow);
    let vs0 = highlift::stall_speed(0.85 * mtow, area, 2.6);
    let vf = 1.8 * vs0 + 2.0;
    let mut approach = setting("approach", FlapPhase::Approach, vf, 2.2, 0.6);
    approach.v_operating_eas_ms = Some(vf - 8.0);
    let mut en = setting("en route", FlapPhase::EnRoute, vf + 20.0, 1.8, 0.2);
    en.v_operating_eas_ms = None;
    c.high_lift = Some(HighLift {
        flap_settings: vec![
            en,
            approach,
            setting("landing", FlapPhase::Landing, vf, 2.6, 1.1),
        ],
        flap: Some(geometry()),
        speed_devices: vec![SpeedDevice {
            name: "speed brake".into(),
            v_design_eas_ms: c.speeds.vd_eas_ms - 5.0,
            v_operating_eas_ms: Some(c.speeds.vc_eas_ms),
            high_speed_descent: true,
            delta_cl: -0.2,
            cm_ac: -0.05,
            eta_start: 0.3,
            eta_end: 0.6,
        }],
    });
    let r = highlift::compute(&c).unwrap();
    // 25.335(f): VDD below VD for a high speed descent device is an error.
    assert!(r
        .issues
        .iter()
        .any(|i| i.severity == Severity::Error && i.message.contains("25.335(f)")));
    let e3 = r
        .speed_checks
        .iter()
        .find(|s| s.item == "landing" && s.clause == "25.335(e)(3)")
        .unwrap();
    assert!(close(e3.required_eas_ms, 1.8 * vs0, 1e-9) && e3.passes);
    // 25.345(a)(2): the unsteady heave increment is positive and below the quasi-static value.
    let w = c
        .surfaces
        .iter()
        .find(|s| s.kind == alder_core::contract::SurfaceKind::Wing)
        .unwrap();
    let a = c.aero.as_ref().unwrap().cl_alpha_per_rad;
    let dn = highlift::flap_gust_increment(mtow, area, w.span_m, w.taper, a, vf);
    let quasi_static = 1.225 * vf * a * 25.0 * 0.3048 / (2.0 * mtow * G / area);
    assert!(
        dn > 0.3 * quasi_static && dn < quasi_static,
        "{dn} {quasi_static}"
    );
    let g = r
        .cases
        .iter()
        .find(|k| k.item == "landing" && k.point == "FG+" && k.condition == "full load")
        .unwrap();
    assert!(close(g.n, 1.0 + dn, 1e-6));
    // 25.345(c): en route n from 25.337(b); 25.345(d): 1.5 g in the landing position.
    let n1 = alder_core::vn25::n_limit_positive(mtow);
    assert!(r
        .cases
        .iter()
        .any(|k| k.item == "en route" && k.point == "FF" && close(k.n, n1, 1e-9)));
    assert!(r
        .cases
        .iter()
        .any(|k| k.item == "landing" && k.point == "F1.5"));
    // 25.373: manoeuvre points of the device at the limit load factors.
    assert!(r
        .cases
        .iter()
        .any(|k| k.item == "speed brake" && k.point == "D" && close(k.n, n1, 1e-9)));
    // 25.457 transition: larger CN at the higher speed.
    let t = r
        .flap_loads
        .iter()
        .find(|f| f.item == "approach to landing")
        .unwrap();
    assert!(close(t.v_eas_ms, vf, 1e-9) && t.cn == 1.2);
}

fn commuter_with_reserve() -> Contract {
    let mut c = base();
    c.aircraft.category = alder_core::contract::Category::Commuter;
    // Put 40 kg of fixed reserve fuel in the wing next to the usable fuel.
    let i = c
        .mass
        .items
        .iter()
        .position(|it| it.group == alder_core::contract::MassGroup::Fuel)
        .unwrap();
    let wing = c.surfaces[0].name.clone();
    c.mass.items[i].spanwise = Some(alder_core::contract::Spanwise {
        surface: wing,
        eta_start: 0.1,
        eta_end: 0.5,
    });
    let mut res = c.mass.items[i].clone();
    res.name = "reserve fuel".into();
    res.mass_kg = 40.0;
    res.variable = false;
    c.mass.items.push(res);
    c.structural_reserve_fuel = Some(ReserveFuel {
        items: vec!["reserve fuel".into()],
        minutes: 45.0,
    });
    c
}

#[test]
fn zero_wing_fuel_at_reduced_factors() {
    let c = commuter_with_reserve();
    assert!(!validate(&c).iter().any(|i| i.severity == Severity::Error));
    let r = fuel::compute(&c).unwrap();
    let clean = alder_core::vn::compute(&c).unwrap();
    assert!(r.wing_fuel_items.contains(&"reserve fuel".to_string()));
    let total: f64 = c.mass.items.iter().map(|i| i.mass_kg).sum();
    assert!(close(
        r.vn.diagrams[0].mass_kg,
        total - r.wing_fuel_kg,
        1e-9
    ));
    // 23.343(c)(1)(i): 90 % of the manoeuvre load factor.
    let d = r.wing.cases.iter().find(|k| k.point == "D").unwrap();
    assert!(close(d.n, 0.9 * clean.n_pos, 1e-9));
    // (ii): 85 % of the gust velocity, so 85 % of the gust increment of the same airplane.
    let mut dry = c.clone();
    let fuel_idx = fuel::wing_fuel_items(&c);
    let mut i = 0;
    dry.mass.items.retain(|_| {
        i += 1;
        !fuel_idx.contains(&(i - 1))
    });
    dry.structural_reserve_fuel = None;
    let full = alder_core::vn::compute(&dry).unwrap();
    let n = |v: &alder_core::vn::VnResult| {
        v.diagrams[0]
            .points
            .iter()
            .find(|p| p.label == "C+")
            .unwrap()
            .n
    };
    assert!(close(n(&r.vn) - 1.0, 0.85 * (n(&full) - 1.0), 1e-9));
    // The wing loads warn that these cases are separate.
    let w = alder_core::wing::compute(&c, &clean).unwrap();
    assert!(w.issues.iter().any(|i| i.path == "structural_reserve_fuel"));
}

#[test]
fn reserve_fuel_is_validated() {
    let mut c = commuter_with_reserve();
    c.structural_reserve_fuel.as_mut().unwrap().minutes = 60.0;
    assert!(validate(&c)
        .iter()
        .any(|i| i.path == "structural_reserve_fuel.minutes"));
    let mut d = commuter_with_reserve();
    d.mass.items.last_mut().unwrap().variable = true;
    assert!(validate(&d)
        .iter()
        .any(|i| i.path == "structural_reserve_fuel.items"));
    let mut e = commuter_with_reserve();
    e.aircraft.category = alder_core::contract::Category::GaNormal;
    assert!(fuel::compute(&e).is_err());
}
