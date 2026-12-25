use alder_core::contract::{
    validate, Contract, DeviceDirectional, FlapGeometry, FlapPhase, FlapSetting, HighLift,
    ReserveFuel, Severity, SpeedDevice,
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
            cl_alpha_per_rad: None,
            downwash_gradient: None,
            eta_start: 0.3,
            eta_end: 0.6,
            directional: None,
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
        pitch_radius_of_gyration_frac: None,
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
    for i in fuel_idx {
        dry.mass.items[i].mass_kg = 0.0;
    }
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

#[test]
fn zero_wing_fuel_tail_and_fuselage_loads() {
    let mut c = commuter_with_reserve();
    c.fuselage =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_gear_far23.toml"))
            .unwrap()
            .fuselage;
    let r = fuel::compute(&c).unwrap();
    let t = r.tail.as_ref().expect("tail loads");
    // The same airplane without its wing fuel, at full gust velocity.
    let mut dry = c.clone();
    dry.structural_reserve_fuel = None;
    for i in fuel::wing_fuel_items(&dry) {
        dry.mass.items[i].mass_kg = 0.0;
    }
    let vn = alder_core::vn::compute(&dry).unwrap();
    let w = alder_core::wing::compute(&dry, &vn).unwrap();
    let full = alder_core::tail::compute(&dry, &vn, &w).unwrap();
    let pick = |cases: &[alder_core::tail::TailCase], label: &str| {
        cases
            .iter()
            .find(|k| k.label.ends_with(label))
            .unwrap_or_else(|| panic!("no {label}"))
            .increment_n
    };
    // 23.343(c)(1)(ii): 85 % of the gust velocities on both tails.
    for label in ["up-gust VC", "right lateral gust VC"] {
        let (a, b) = (pick(&t.cases, label), pick(&full.cases, label));
        assert!(close(a, 0.85 * b, 1e-6), "{label}: {a} {b}");
    }
    // (c)(1)(i): 90 % of the 23.337 load factor in the checked manoeuvre of 23.423(b).
    let n = |cases: &[alder_core::tail::TailCase]| {
        cases
            .iter()
            .find(|k| k.label.ends_with("nose-down pitch VC"))
            .unwrap()
            .n
    };
    assert!(close(n(&t.cases), 0.9 * n(&full.cases), 1e-9));
    assert!(t
        .cases
        .iter()
        .all(|k| k.clause.starts_with("23.343(c)(1), ")));
    assert!(!r.fuselage.is_empty());
    assert!(r
        .fuselage
        .iter()
        .all(|k| k.clause.starts_with("23.343(c)(1), ")));
    assert!(r.fuselage.iter().any(|k| k.plane == "lateral"));
}

#[test]
fn fin_loads_with_a_speed_control_device_extended() {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let (vc, vd) = (c.speeds.vc_eas_ms, c.speeds.vd_eas_ms);
    let device = |name: &str, v: f64, dir| SpeedDevice {
        name: name.into(),
        v_design_eas_ms: v,
        v_operating_eas_ms: None,
        high_speed_descent: false,
        delta_cl: -0.2,
        cm_ac: -0.05,
        cl_alpha_per_rad: None,
        downwash_gradient: None,
        eta_start: 0.3,
        eta_end: 0.6,
        directional: dir,
    };
    let vmid = 0.5 * (vc + vd);
    let low = 0.9 * c.speeds.va_eas_ms.unwrap();
    c.high_lift = Some(HighLift {
        flap_settings: Vec::new(),
        flap: None,
        speed_devices: vec![
            device("mid", vmid, None),
            device("slow", low, None),
            device(
                "damped",
                vmid,
                Some(DeviceDirectional {
                    sideslip_per_deflection: Some(0.2),
                    ..Default::default()
                }),
            ),
        ],
    });
    let r = highlift::compute(&c).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let clean = alder_core::tail::compute(&c, &vn, &w).unwrap();
    let find = |device: &str, what: &str| {
        r.fin_cases
            .iter()
            .find(|k| k.label.starts_with(&format!("{device}: ")) && k.label.ends_with(what))
            .unwrap_or_else(|| panic!("no {device} {what}"))
    };
    let clean_of = |what: &str| {
        clean
            .cases
            .iter()
            .find(|k| k.label.ends_with(what))
            .unwrap()
    };
    // No device data: the VA manoeuvre is the clean one.
    let a = find("mid", "yaw VA (a) rudder displaced, right");
    assert!(close(
        a.total_n,
        clean_of("yaw VA (a) rudder displaced, right").total_n,
        1e-6
    ));
    assert!(a.clause.starts_with("25.373(a), 25.351"));
    // Nothing above the device speed, and the VD slot is at it.
    assert!(r.fin_cases.iter().all(|k| k.v_eas_ms <= vmid + 1e-9));
    assert!(close(
        find("mid", "yaw VD (a) rudder displaced, right").v_eas_ms,
        vmid,
        1e-9
    ));
    // Lateral gust between VC and VD: Uref falls linearly to half, the load goes as Ude V.
    let g_vc = clean_of("right lateral gust VC").total_n;
    let g = find("mid", "right lateral gust at the device speed");
    assert!(
        close(g.total_n, g_vc * 0.75 * vmid / vc, 1e-6 * g_vc),
        "{} {g_vc}",
        g.total_n
    );
    let s = find("slow", "right lateral gust at the device speed");
    assert!(close(s.total_n, g_vc * low / vc, 1e-6 * g_vc));
    // The device's own static sideslip per deflection enters the neutral-rudder case.
    let d = |n: &str| find(n, "yaw VA (d) rudder returned to neutral, right").total_n;
    let k = c.rudder.as_ref().unwrap().sideslip_per_deflection;
    assert!(close(
        d("damped"),
        d("mid") * 0.2 / k,
        1e-6 * d("mid").abs()
    ));
}

#[test]
fn sidewash_factor_reduces_the_sideslip_load_of_the_fin() {
    let c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let mut s = c.clone();
    s.directional = Some(alder_core::contract::Directional {
        fin_sidewash_factor: Some(0.8),
        ..Default::default()
    });
    let fin = |c: &Contract, what: &str| {
        let vn = alder_core::vn::compute(c).unwrap();
        let w = alder_core::wing::compute(c, &vn).unwrap();
        alder_core::tail::compute(c, &vn, &w)
            .unwrap()
            .cases
            .iter()
            .find(|k| k.label.ends_with(what))
            .unwrap()
            .total_n
    };
    // 23.331(c): only the sideslip part of the load takes the factor.
    let d = "yaw VA (d) rudder returned to neutral, right";
    let a = "yaw VA (a) rudder displaced, right";
    assert!(close(fin(&s, d), 0.8 * fin(&c, d), 1e-6));
    assert!(close(fin(&s, a), fin(&c, a), 1e-9));
}

#[test]
fn zero_wing_fuel_wing_loads_stay_at_the_reduced_manoeuvring_factor() {
    // 23.343(c)(1)(i): 90 %; 25.343(b)(1)(i): +2.25. Also for the manoeuvre point at VC.
    let c = commuter_with_reserve();
    let n_pos = alder_core::vn::compute(&c).unwrap().n_pos;
    let mut transport =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let fuel = transport
        .mass
        .items
        .iter()
        .position(|it| it.group == alder_core::contract::MassGroup::Fuel)
        .unwrap();
    transport.mass.items[fuel].spanwise = Some(alder_core::contract::Spanwise {
        surface: transport.surfaces[0].name.clone(),
        eta_start: 0.1,
        eta_end: 0.5,
        pitch_radius_of_gyration_frac: None,
    });
    let mut res = transport.mass.items[fuel].clone();
    res.name = "reserve fuel".into();
    res.mass_kg = 100.0;
    res.variable = false;
    transport.mass.items.push(res);
    transport.structural_reserve_fuel = Some(ReserveFuel {
        items: vec!["reserve fuel".into()],
        minutes: 45.0,
    });
    for (c, limit) in [(c, 0.9 * n_pos), (transport, 2.25)] {
        let r = fuel::compute(&c).unwrap();
        let top = r
            .wing
            .cases
            .iter()
            .filter(|k| k.point == "C-man" || k.point == "A" || k.point == "D")
            .map(|k| k.n)
            .fold(0.0, f64::max);
        assert!((top - limit).abs() < 1e-9, "{top} {limit}");
        for k in r.wing.cases.iter().filter(|k| k.point == "C-man") {
            assert!(k.n <= limit + 1e-9, "{}: {}", k.label, k.n);
        }
    }
}

/// The clean wing's `[compressibility]` data (CL max, `cm_ac`) must not reach the flap cases.
#[test]
fn clean_wing_moment_data_do_not_replace_the_flap_moment() {
    let without = with_flaps();
    let mut with = without.clone();
    let a = with.aero.as_ref().unwrap().cl_alpha_per_rad;
    with.compressibility = Some(alder_core::contract::Compressibility {
        mach: vec![0.0, 0.8],
        cl_alpha_per_rad: vec![a, a],
        cl_max_clean: vec![1.5, 1.5],
        cl_max_neg: Vec::new(),
        cm_ac: vec![-0.01, -0.01],
        ac_frac: Vec::new(),
        tail_cl_alpha_ratio: Vec::new(),
    });
    let x = highlift::compute(&without).unwrap();
    let y = highlift::compute(&with).unwrap();
    assert_eq!(x.cases.len(), y.cases.len());
    assert!(!x.cases.is_empty());
    for (p, q) in x.cases.iter().zip(&y.cases) {
        assert!(
            close(p.root_bending_nm, q.root_bending_nm, 1e-6)
                && close(p.root_torsion_nm, q.root_torsion_nm, 1e-6),
            "{} {}: {} vs {}",
            p.item,
            p.point,
            p.root_torsion_nm,
            q.root_torsion_nm
        );
    }
}
