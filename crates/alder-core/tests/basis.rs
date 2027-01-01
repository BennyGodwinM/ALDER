//! EASA CS-23 and CS-25 certification bases.

use alder_core::basis::{cs23_route, cs_text, Cs23Route};
use alder_core::contract::{validate, CertBasis, Contract, Severity};

const FAR23: &str = include_str!("../../../examples/light_twin_far23.toml");
const GEAR23: &str = include_str!("../../../examples/light_twin_gear_far23.toml");
const FAR25: &str = include_str!("../../../examples/transport_far25.toml");

fn contract(text: &str, basis: CertBasis, amendment: &str) -> Contract {
    let mut c = Contract::from_toml_str(text).unwrap();
    c.aircraft.cert_basis = basis;
    c.aircraft.cert_amendment = Some(amendment.into());
    c
}

/// No 14 CFR wording and no unprefixed Part 23 or 25 paragraph is left anywhere in a result.
fn assert_cites_cs<T: std::fmt::Debug>(what: &str, result: &T) {
    let text = format!("{result:?}");
    for bad in ["14 CFR", "FAR 2", "Part 23", "Part 25", "AC 25."] {
        assert!(
            !text.contains(bad),
            "{what}: \"{bad}\" in {}",
            around(&text, bad)
        );
    }
    // cs_text changes nothing that is already cited as CS.
    let again = cs_text(&text);
    if again != text {
        let at = text
            .bytes()
            .zip(again.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        panic!(
            "{what}: uncited paragraph near {}",
            &text[at.saturating_sub(80)..(at + 40).min(text.len())]
        );
    }
}

fn around(text: &str, needle: &str) -> String {
    let i = text.find(needle).unwrap();
    text[i.saturating_sub(60)..(i + 60).min(text.len())].to_string()
}

/// Run every module that accepts the contract and check its citations; returns how many ran.
fn run_all(c: &Contract) -> usize {
    let mut ran = 0;
    macro_rules! check {
        ($name:literal, $r:expr) => {
            match $r {
                Ok(r) => {
                    assert_cites_cs($name, &r);
                    ran += 1;
                    Some(r)
                }
                Err(e) => {
                    assert_cites_cs($name, &e);
                    None
                }
            }
        };
    }
    assert_cites_cs("validate", &validate(c));
    let vn = check!("vn", alder_core::vn::compute(c));
    check!("flaps", alder_core::flaps::compute(c));
    check!("highlift", alder_core::highlift::compute(c));
    check!("fuel", alder_core::fuel::compute(c));
    check!("appendix-a", alder_core::appendix_a::compute(c, None));
    check!("controls", alder_core::controls::compute(c));
    check!("water", alder_core::water::compute(c));
    check!("truss", alder_core::truss::compute(c));
    check!(
        "ground",
        match c.aircraft.cert_basis.is_part25() {
            true => alder_core::ground25::compute(c, None),
            false => alder_core::ground::compute(c, None),
        }
    );
    let Some(vn) = vn else { return ran };
    check!("special", alder_core::special::compute(c, Some(&vn)));
    check!("engine", alder_core::engine::compute(c, &vn, None));
    let Some(wing) = check!("wing", alder_core::wing::compute(c, &vn)) else {
        return ran;
    };
    check!("rolling", alder_core::rolling::compute(c, &wing));
    let tail = check!(
        "tail",
        match c.aircraft.cert_basis.is_part25() {
            true => alder_core::tail25::compute(c, &vn, &wing),
            false => alder_core::tail::compute(c, &vn, &wing),
        }
    );
    check!("pitch", alder_core::pitch::compute(c, &vn, &wing));
    check!(
        "fuselage",
        alder_core::fuselage::compute(c, &wing, tail.as_ref())
    );
    ran
}

#[test]
fn every_module_computes_and_cites_cs() {
    for (text, basis, amendment) in [
        (FAR23, CertBasis::Cs23, "CS-23 Amdt 4"),
        (FAR23, CertBasis::Cs23, "CS-23 Amdt 6"),
        (GEAR23, CertBasis::Cs23, "Amdt 4"),
        (FAR25, CertBasis::Cs25, "CS-25 Amdt 28"),
    ] {
        let c = contract(text, basis, amendment);
        assert!(run_all(&c) >= 6, "{basis:?} {amendment}");
    }
}

#[test]
fn amendments_pick_the_route() {
    use Cs23Route::*;
    assert_eq!(cs23_route("Amdt 4"), Some(Prescriptive { amendment: 4 }));
    assert_eq!(
        cs23_route("CS-23 Amendment 3"),
        Some(Prescriptive { amendment: 3 })
    );
    assert_eq!(
        cs23_route("Initial issue"),
        Some(Prescriptive { amendment: 0 })
    );
    assert_eq!(
        cs23_route("CS-23 Amdt 5"),
        Some(PerformanceBased { amendment: 5 })
    );
    assert_eq!(
        cs23_route("CS 23 Amdt 6 / Issue 5"),
        Some(PerformanceBased { amendment: 6 })
    );
    assert_eq!(cs23_route("Amdt 23-64"), None);
    assert_eq!(cs23_route("latest"), None);
    let c = contract(FAR23, CertBasis::Cs23, "Amdt 23-64");
    assert!(validate(&c)
        .iter()
        .any(|i| i.severity == Severity::Error && i.path == "aircraft.cert_amendment"));
}

#[test]
fn citations_are_rewritten_once_and_values_are_left() {
    assert_eq!(
        cs_text("14 CFR 23.337(a), 23.341"),
        "CS 23.337(a), CS 23.341"
    );
    assert_eq!(cs_text("CS 23.337(a)"), "CS 23.337(a)");
    assert_eq!(
        cs_text("14 CFR Part 25, V-n envelope"),
        "CS-25, V-n envelope"
    );
    assert_eq!(cs_text("see § 25.473"), "see CS 25.473");
    assert_eq!(
        cs_text("speed 25.400 m/s and 23.341 m/s"),
        "speed 25.400 m/s and 23.341 m/s"
    );
    assert_eq!(cs_text("AC 25.341-1 para 7.3"), "AMC 25.341 para 6.c");
    assert_eq!(cs_text("AMC 25.491 5.a"), "AMC 25.491 5.a");
    assert_eq!(cs_text("A23.11(c)"), "CS-23 A23.11(c)");
}

#[test]
fn cs23_gust_formula_is_the_si_one() {
    let far = alder_core::vn::compute(&contract(FAR23, CertBasis::Far23, "Amdt 23-48")).unwrap();
    let cs = alder_core::vn::compute(&contract(FAR23, CertBasis::Cs23, "Amdt 4")).unwrap();
    let inc = |r: &alder_core::vn::VnResult| {
        r.diagrams[0]
            .points
            .iter()
            .find(|p| p.label == "C+")
            .unwrap()
            .n
            - 1.0
    };
    // 498 / 498.54
    assert!((inc(&cs) / inc(&far) - 0.998_92).abs() < 2e-5);
}

#[test]
fn cs23_pilot_forces_are_the_printed_newtons() {
    let c = contract(FAR23, CertBasis::Cs23, "Amdt 4");
    let r = alder_core::controls::compute(&c).unwrap();
    let rudder = r
        .pilot_forces
        .iter()
        .find(|p| p.control == "rudder pedals")
        .unwrap();
    assert_eq!(rudder.min_n, Some(667.0));
    assert_eq!(rudder.clause, "CS 23.397(b)");
    let (f, beyond) = alder_core::controls::cs23_force_factor(5670.0, false);
    assert!((f - 1.18).abs() < 1e-12 && !beyond);
}

#[test]
fn cs25_pressure_factor_is_always_1_33() {
    let mut c = contract(FAR25, CertBasis::Cs25, "Amdt 28");
    c.speeds.max_operating_altitude_m = Some(15_000.0);
    let f = c.fuselage.as_mut().unwrap();
    f.pressurised = true;
    f.delta_p_pa = Some(60_000.0);
    let fuselage = |c: &Contract| {
        let vn = alder_core::vn::compute(c).unwrap();
        let wing = alder_core::wing::compute(c, &vn).unwrap();
        alder_core::fuselage::compute(c, &wing, None).unwrap()
    };
    assert_eq!(fuselage(&c).pressure_factor, 1.33);
    c.aircraft.cert_basis = CertBasis::Far25;
    assert_eq!(fuselage(&c).pressure_factor, 1.67);
}

#[test]
fn flight_control_loads_cite_cs_and_use_the_printed_secondary_values() {
    use alder_core::contract::{
        ControlKind, ControlSystem, PilotControl, SecondaryControl, SecondaryDevice,
    };
    let system = ControlSystem {
        name: "pitch".into(),
        kind: ControlKind::Elevator,
        pilot_control: PilotControl::Stick,
        gearing_m: Some(0.3),
        boost_ratio: None,
        autopilot_hinge_moment_nm: None,
        power_hinge_moment_nm: None,
        dual: true,
        reliable_hinge_data: false,
        hinge_moment_factor: None,
        horn_arm_m: None,
        gust_lock: false,
        gust_dynamic_factor: None,
        stop_impact_factor: None,
    };
    let secondary = |name: &str, device, radius_m| SecondaryControl {
        name: name.into(),
        device,
        radius_m,
        force_n: None,
        torque_nm: None,
    };
    let mut c = contract(FAR25, CertBasis::Cs25, "Amdt 28");
    c.control_systems.push(system.clone());
    c.secondary_controls = vec![
        secondary("flap lever", SecondaryDevice::Lever, Some(0.127)),
        secondary("trim knob", SecondaryDevice::Twist, None),
    ];
    let r = alder_core::controls::compute(&c).unwrap();
    assert_cites_cs("controls cs25", &r);
    // (25.4 + 127)/76.2 x 222 N, and the printed 15 Nm.
    assert!((r.flight.secondary[0].force_n.unwrap() - 444.0).abs() < 1e-9);
    assert_eq!(r.flight.secondary[1].torque_nm, Some(15.0));

    let mut c = contract(FAR23, CertBasis::Cs23, "Amdt 4");
    c.control_systems.push(system);
    let r = alder_core::controls::compute(&c).unwrap();
    assert_cites_cs("controls cs23", &r);
}

#[test]
fn pitch_manoeuvres_run_on_cs_and_join_the_tail_cases() {
    use alder_core::contract::{Longitudinal, PitchControl};
    for (text, basis, amendment, iyy, clause) in [
        (FAR23, CertBasis::Cs23, "Amdt 4", 4_000.0, "CS 23.423"),
        (FAR25, CertBasis::Cs25, "Amdt 28", 250_000.0, "CS 25.331"),
    ] {
        let mut c = contract(text, basis, amendment);
        c.pitch_control = Some(PitchControl {
            max_deflection_deg: 25.0,
            max_deflection_nose_down_deg: Some(15.0),
            deflection_va_deg: None,
            deflection_vc_deg: None,
            deflection_vd_deg: None,
            max_rate_deg_s: None,
            cm_delta_per_rad: 1.5,
            cm_alpha_per_rad: -1.2,
            cm_q_per_rad: -20.0,
            cl_alpha_per_rad: Some(5.5),
            cl_delta_per_rad: Some(-0.3),
            mistrim: None,
            system_input: None,
        });
        c.longitudinal = Some(Longitudinal {
            iyy_kgm2: Some(iyy),
            ..Default::default()
        });
        let vn = alder_core::vn::compute(&c).unwrap();
        let wing = alder_core::wing::compute(&c, &vn).unwrap();
        let p = alder_core::pitch::compute(&c, &vn, &wing).unwrap();
        assert_cites_cs("pitch", &p);
        assert!(p.manoeuvres.iter().all(|m| m.clause.starts_with(clause)));
        let t = alder_core::tail::compute(&c, &vn, &wing).unwrap();
        assert_cites_cs("tail", &t);
        assert!(t.cases.iter().any(|k| k.clause.starts_with(clause)));
    }
}

#[test]
fn rudder_reversal_runs_on_cs25_and_cites_it() {
    let mut c = contract(FAR25, CertBasis::Cs25, "Amdt 28");
    let r = c
        .rudder
        .as_mut()
        .expect("the transport example has [rudder]");
    r.powered = Some(false);
    r.yaw_damping_ratio = Some(0.2);
    let t = alder_core::yaw::rudder_reversal(&c).unwrap();
    assert_cites_cs("rudder reversal", &t);
    assert!(t.cases.iter().all(|k| k.clause.starts_with("CS 25.353(")));

    // 14 CFR 25.353 is for powered rudders only.
    c.aircraft.cert_basis = CertBasis::Far25;
    c.aircraft.cert_amendment = Some("Amdt 25-147".into());
    assert!(alder_core::yaw::rudder_reversal(&c).is_err());
}

#[test]
fn amc_23_371_doubles_two_blade_gyroscopic_couples() {
    let gyro = |basis: CertBasis, amendment: &str, blades: Option<u32>| {
        let mut c = contract(FAR23, basis, amendment);
        for p in &mut c.propulsion {
            p.prop_polar_inertia_kgm2 = Some(4.0);
            p.max_continuous_rpm = Some(2500.0);
            p.propeller_blades = blades;
        }
        let vn = alder_core::vn::compute(&c).unwrap();
        let e = alder_core::engine::compute(&c, &vn, None).unwrap();
        e.gyro[0].clone()
    };
    let far = gyro(CertBasis::Far23, "Amdt 23-48", Some(2));
    let two = gyro(CertBasis::Cs23, "Amdt 4", Some(2));
    let unknown = gyro(CertBasis::Cs23, "Amdt 4", None);
    let three = gyro(CertBasis::Cs23, "Amdt 4", Some(3));
    let m = |g: &alder_core::engine::GyroCase| g.resultant_nm;
    assert!((m(&two) / m(&far) - 2.0).abs() < 1e-9);
    assert!((m(&unknown) - m(&two)).abs() < 1e-9);
    assert!((m(&three) - m(&far)).abs() < 1e-9);
}

#[test]
fn cs25_adds_discrete_ground_loads_and_side_stick_forces() {
    let c = contract(FAR25, CertBasis::Cs25, "Amdt 28");
    let g = alder_core::ground25::compute(&c, None).unwrap();
    let all = g
        .cases
        .iter()
        .find(|k| k.clause == "AMC 25.491 5.a")
        .unwrap();
    let total: f64 = all.legs.iter().map(|l| l.vertical_n).sum();
    assert!((total / (1.7 * g.weight_n) - 1.0).abs() < 1e-9);
    let side = g.cases.iter().find(|k| k.clause == "AMC 25.491 6").unwrap();
    let l = &side.legs[0];
    assert!((l.drag_n - 0.2 * l.vertical_n).abs() < 1e-6);
    assert!((l.side_n.abs() - 0.2 * l.vertical_n).abs() < 1e-6);
    let p = alder_core::controls::compute(&c).unwrap().pilot_forces;
    assert!(p
        .iter()
        .any(|p| p.clause == "CS 25.397(d)" && p.max_n == Some(890.0)));
    let far = contract(FAR25, CertBasis::Far25, "Amdt 25-141");
    let g = alder_core::ground25::compute(&far, None).unwrap();
    assert!(g.cases.iter().all(|k| !k.clause.contains("25.491")));
}

const AMPHIBIAN: &str = include_str!("../../../examples/amphibian_far23.toml");

#[test]
fn water_loads_on_cs23_match_far23_and_cs25_has_none() {
    let far =
        alder_core::water::compute(&contract(AMPHIBIAN, CertBasis::Far23, "Amdt 23-48")).unwrap();
    for amendment in ["Amdt 4", "Amdt 6"] {
        let c = contract(AMPHIBIAN, CertBasis::Cs23, amendment);
        let cs = alder_core::water::compute(&c).unwrap();
        assert_cites_cs("water", &cs);
        assert_eq!(cs.landing.len(), far.landing.len());
        for (a, b) in cs.landing.iter().zip(&far.landing) {
            assert_eq!(a.up_n, b.up_n);
        }
        if let (Some(a), Some(b)) = (&cs.aux_float, &far.aux_float) {
            // CS 23.535(d) prints 3.25 where the 2017 print of 14 CFR 23.535(d) has 0.025.
            assert!((a.printed_d_side_n / b.printed_d_side_n - 130.0).abs() < 1e-9);
        }
    }
    let err =
        alder_core::water::compute(&contract(AMPHIBIAN, CertBasis::Cs25, "Amdt 28")).unwrap_err();
    assert!(err.iter().any(
        |i| i.message.contains("CS-25 has no water load requirements")
            && i.action.contains("far25")
    ));
}

#[test]
fn rear_lift_truss_runs_on_cs23_and_cites_it() {
    let mut c = contract(FAR23, CertBasis::Cs23, "Amdt 4");
    c.rear_lift_truss = Some(alder_core::contract::RearLiftTruss {
        front_spar_frac: 0.15,
        rear_spar_frac: 0.65,
        attach_y_m: 2.0,
        strut_lower_m: [3.0, 0.5, -1.0],
    });
    let t = alder_core::truss::compute(&c).unwrap();
    assert_cites_cs("truss", &t);
}

#[test]
fn residual_strength_runs_on_cs_and_cs25_cites_appendix_k() {
    use alder_core::contract::{DamageTolerance, FailureCondition, NamedLoad};
    for (text, basis, amendment, clause) in [
        (FAR23, CertBasis::Cs23, "Amdt 4", "CS 23.57"),
        (FAR25, CertBasis::Cs25, "Amdt 28", "CS 25.571"),
    ] {
        let mut c = contract(text, basis, amendment);
        c.damage_tolerance = Some(DamageTolerance::default());
        if basis == CertBasis::Cs25 {
            c.failure_conditions = vec![FailureCondition {
                name: "yaw damper hardover".into(),
                probability_per_fh: 1e-6,
                time_in_condition_h: Some(1.0),
                single_failure: false,
                extremely_improbable: false,
                occurrence_loads: vec![NamedLoad {
                    name: "fin root moment".into(),
                    limit: 1000.0,
                    unit: "N m".into(),
                }],
                continuation_loads: vec![],
                qj_dispatch: None,
                strength_ratio: None,
            }];
        }
        let vn = alder_core::vn::compute(&c).unwrap();
        let wing = alder_core::wing::compute(&c, &vn).unwrap();
        let tail = alder_core::tail::compute(&c, &vn, &wing).unwrap();
        let r = alder_core::residual::compute(&c, &wing, Some(&tail)).unwrap();
        assert_cites_cs("residual", &r);
        assert!(r.rows.iter().all(|k| k.clause.starts_with(clause)));
        if basis == CertBasis::Cs25 {
            assert!(r.assumptions.iter().any(|a| a.contains("Appendix K25.2")));
            assert_eq!(r.failure_loads.len(), 1);
        }
    }
}

fn flaps_and_reserve(mut c: Contract) -> Contract {
    use alder_core::contract::{
        Category, FlapPhase, FlapSetting, HighLift, MassGroup, ReserveFuel, Spanwise,
    };
    let setting = |name: &str, phase, vf: f64, cl_max, delta_cl| FlapSetting {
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
    };
    c.high_lift = Some(HighLift {
        flap_settings: vec![
            setting("takeoff", FlapPhase::Takeoff, 62.0, 1.9, 0.4),
            setting("landing", FlapPhase::Landing, 60.0, 2.2, 0.7),
        ],
        flap: Some(alder_core::contract::FlapGeometry {
            eta_start: 0.1,
            eta_end: 0.6,
            area_m2: 1.0,
            chord_m: 0.3,
            hinge_chord_frac: Some(0.1),
            actuator_arm_m: Some(0.06),
            support_eta: Some([0.15, 0.55]),
        }),
        speed_devices: Vec::new(),
    });
    c.aircraft.category = Category::Commuter;
    let i = c
        .mass
        .items
        .iter()
        .position(|it| it.group == MassGroup::Fuel)
        .unwrap();
    c.mass.items[i].spanwise = Some(Spanwise {
        surface: c.surfaces[0].name.clone(),
        eta_start: 0.1,
        eta_end: 0.5,
        pitch_radius_of_gyration_frac: None,
    });
    let mut reserve = c.mass.items[i].clone();
    reserve.name = "reserve fuel".into();
    reserve.mass_kg = 40.0;
    reserve.variable = false;
    c.mass.items.push(reserve);
    c.structural_reserve_fuel = Some(ReserveFuel {
        items: vec!["reserve fuel".into()],
        minutes: 45.0,
    });
    c
}

#[test]
fn flap_positions_and_zero_wing_fuel_run_on_cs23() {
    let far = flaps_and_reserve(contract(FAR23, CertBasis::Far23, "Amdt 23-48"));
    let cs = flaps_and_reserve(contract(FAR23, CertBasis::Cs23, "Amdt 4"));

    let us = alder_core::highlift::compute(&far).unwrap();
    let r = alder_core::highlift::compute(&cs).unwrap();
    assert_cites_cs("highlift", &r);
    assert_eq!(r.cases.len(), us.cases.len());
    assert!(r.cases.iter().any(|k| k.clause.contains("CS 23.345")));
    assert!(r.assumptions.iter().any(|a| a.contains("AMC 23.345(d)")));

    let us = alder_core::fuel::compute(&far).unwrap();
    let r = alder_core::fuel::compute(&cs).unwrap();
    assert_cites_cs("fuel", &r);
    assert_eq!(r.wing.cases.len(), us.wing.cases.len());
    assert!(r.wing.cases.iter().any(|k| k.clause.contains("CS 23.343")));
}

#[test]
fn part_25_devices_give_the_same_numbers_on_cs25() {
    let far = flaps_and_reserve(contract(FAR25, CertBasis::Far25, "Amdt 25-141"));
    let mut cs = far.clone();
    cs.aircraft.cert_basis = CertBasis::Cs25;
    cs.aircraft.cert_amendment = Some("CS-25 Amdt 28".into());
    let us = alder_core::highlift::compute(&far).unwrap();
    let r = alder_core::highlift::compute(&cs).unwrap();
    assert_cites_cs("highlift", &r);
    assert_eq!(r.cases.len(), us.cases.len());
    for (a, b) in r.cases.iter().zip(&us.cases) {
        assert_eq!((a.n, a.root_bending_nm), (b.n, b.root_bending_nm));
    }
    let plain = contract(FAR25, CertBasis::Cs25, "CS-25 Amdt 28");
    for refused in [
        alder_core::appendix_a::compute(&plain, None).err(),
        alder_core::special::compute(&plain, None).err(),
    ] {
        let issues = refused.expect("CS-25 has no such paragraphs");
        assert_cites_cs("refusal", &issues);
        assert_eq!(issues[0].path, "aircraft.cert_basis");
    }
}

#[test]
fn page_records_of_the_us_rule_are_not_turned_into_cs_pages() {
    for c in ["23.301", "25.341", "23.625"] {
        let record = alder_core::verification::describe(&format!("14 CFR {c}"));
        let Some(record) = record else { continue };
        let cs = cs_text(&record);
        assert!(cs.starts_with("US rule, 1 Jan 2017 edition"), "{cs}");
        assert_eq!(cs_text(&cs), cs);
    }
    let cs = cs_text("14 CFR (2017) 23.301(b) printed p. 216");
    assert_eq!(
        cs,
        "US rule (1 Jan 2017 edition) CS 23.301(b) printed p. 216"
    );
    assert_eq!(
        cs_text("14 CFR Part 23 or 25 tail conditions"),
        "CS-23 or CS-25 tail conditions"
    );
    assert_eq!(cs_text("AC 25.341-1 6.3.2.3"), "AMC 25.341 para 5.c(2)");
}
