//! Cabin pressure, emergency landing, residual strength, 25.302 and rear lift truss, against hand values.

use alder_core::contract::{
    CabinPressure, Category, Contract, DamageTolerance, EmergencyLanding, ExternalPressure,
    FailureCondition, GearType, MassGroup, NamedLoad, Partition, RearLiftTruss,
};
use alder_core::fuselage::FuselageLoads;
use alder_core::units::G0;
use alder_core::{cabin, fuselage, residual, truss, vn, wing};
use std::f64::consts::PI;

fn gear() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_gear_far23.toml")).unwrap()
}

fn transport() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let f = c.fuselage.as_mut().unwrap();
    f.pressurised = true;
    f.delta_p_pa = Some(55_000.0);
    c
}

fn run(c: &Contract) -> FuselageLoads {
    let v = vn::compute(c).unwrap();
    let w = wing::compute(c, &v).unwrap();
    let t = alder_core::tail::compute(c, &v, &w).ok();
    fuselage::compute(c, &w, t.as_ref()).unwrap()
}

fn residual_of(c: &Contract) -> residual::ResidualLoads {
    let v = vn::compute(c).unwrap();
    let w = wing::compute(c, &v).unwrap();
    let t = alder_core::tail::compute(c, &v, &w).ok();
    residual::compute(c, &w, t.as_ref()).unwrap()
}

/// The gear example with one crew member aft of the pilot seat station added.
fn crewed() -> Contract {
    let mut c = gear();
    let mut crew = c.mass.items.last().unwrap().clone();
    crew.name = "pilot".into();
    crew.group = MassGroup::Crew;
    crew.mass_kg = 80.0;
    crew.variable = false;
    c.mass.items.push(crew);
    c
}

/// 23.562(d)(1): VS0 = 70 kt gives (70/61)^2 = 4900/3721 on the 23.561(b) factors.
#[test]
fn stall_speed_multiplier_23_562_d() {
    let mut c = crewed();
    let base = run(&c);
    assert_eq!(base.cabin.stall_speed_factor, 1.0);
    c.speeds.vs0_eas_ms = Some(70.0 * 0.514_444_444_444);
    let f = run(&c);
    let k = 4900.0 / 3721.0;
    assert!((f.cabin.stall_speed_factor - k).abs() < 1e-9);
    let occ = f
        .crash_items
        .iter()
        .find(|i| i.clause == "23.561(b)(2)")
        .unwrap();
    assert!((occ.forward_n - 9.0 * k * occ.mass_kg * G0).abs() < 1e-6);
    assert!((occ.up_n - 3.0 * k * occ.mass_kg * G0).abs() < 1e-6);
    // Capped at 79 kt; acrobatic upward need not exceed 5 g.
    assert!(
        (cabin::upward_factor(Category::GaAerobatic, 4.5, 6241.0 / 3721.0) - 5.0).abs() < 1e-12
    );
    c.speeds.vs0_eas_ms = Some(90.0 * 0.514_444_444_444);
    assert!((run(&c).cabin.stall_speed_factor - 6241.0 / 3721.0).abs() < 1e-9);
    // A twin that complies with 23.67(a)(1) is not covered by (d).
    c.emergency_landing = Some(EmergencyLanding {
        complies_23_67_a1: true,
        ..EmergencyLanding::default()
    });
    assert_eq!(run(&c).cabin.stall_speed_factor, 1.0);
}

/// 23.561(b)(2)(iv), (c), (d), (e)(1).
#[test]
fn part23_emergency_landing_cases() {
    let mut c = crewed();
    c.gear.as_mut().unwrap().kind = GearType::Retractable;
    let name = c.propulsion[0].name.clone();
    c.propulsion[0].thrust_n = Some(3000.0);
    let cg = alder_core::loading::conditions(&c)[0].cg_m;
    // Contact point 2 m ahead of and 1 m below the CG: 9 x 1 > 1 x 2, so it turns over.
    c.emergency_landing = Some(EmergencyLanding {
        exits_23_807_d4: true,
        turnover_contact_m: Some([cg[0] - 2.0, 0.0, cg[2] - 1.0]),
        engines_aft_of_cabin: vec![name],
        ..EmergencyLanding::default()
    });
    let f = run(&c);
    let occ = f
        .crash_items
        .iter()
        .find(|i| i.clause == "23.561(b)(2)")
        .unwrap();
    assert!((occ.down_n - 6.0 * occ.mass_kg * G0).abs() < 1e-6);
    let first = &alder_core::loading::conditions(&c)[0];
    let w = first.mass_kg * G0;
    let find = |clause: &str| {
        f.cabin
            .crash_cases
            .iter()
            .find(|k| k.clause == clause && (k.condition == first.name || k.condition == "engine"))
            .unwrap()
    };
    let up = find("23.561(c)");
    assert!((up.normal_n - 3.0 * w).abs() < 1e-6 && (up.longitudinal_n - 1.5 * w).abs() < 1e-6);
    let t = find("23.561(d)(1)");
    assert!(t.label.ends_with("turns over"));
    assert!((t.longitudinal_n - 9.0 * w).abs() < 1e-6);
    assert!((find("23.561(d)(2)").normal_n - 3.0 * w).abs() < 1e-6);
    let e = find("23.561(e)(1)(i)");
    assert!((e.longitudinal_n - (18.0 * c.propulsion[0].mass_kg * G0 + 3000.0)).abs() < 1e-6);
    // A contact point far ahead does not turn over, and the inverted case is not applied.
    c.emergency_landing.as_mut().unwrap().turnover_contact_m =
        Some([cg[0] - 20.0, 0.0, cg[2] - 1.0]);
    assert!(!run(&c)
        .cabin
        .crash_cases
        .iter()
        .any(|k| k.clause == "23.561(d)(2)"));
}

#[test]
fn part25_large_masses_and_removable_items() {
    let mut c = transport();
    let baggage = c
        .mass
        .items
        .iter()
        .find(|i| {
            matches!(
                i.group,
                MassGroup::Baggage | MassGroup::Payload | MassGroup::Equipment
            )
        })
        .unwrap()
        .name
        .clone();
    let engine = c.propulsion[0].name.clone();
    c.emergency_landing = Some(EmergencyLanding {
        frequently_removed: vec![baggage.clone()],
        fuselage_engines: vec![engine.clone()],
        ..EmergencyLanding::default()
    });
    let f = run(&c);
    let b = f.crash_items.iter().find(|i| i.name == baggage).unwrap();
    assert_eq!(b.attachment_factor, 1.33);
    let e = f.crash_items.iter().find(|i| i.name == engine).unwrap();
    assert_eq!(e.clause, "25.561(c)(2)");
    assert!((e.forward_n - 9.0 * e.mass_kg * G0).abs() < 1e-6);
}

/// 25.365(a)-(c), (e): axial = dp x pi/4 w h, hoop = (dp - suction) x r.
#[test]
fn pressure_combinations_and_decompression() {
    let mut c = transport();
    c.cabin_pressure = Some(CabinPressure {
        landing_delta_p_pa: Some(7000.0),
        external: vec![ExternalPressure {
            x_m: 0.0,
            min_pa: -3000.0,
            max_pa: 1000.0,
            one_g_pa: Some(-1500.0),
        }],
        partitions: vec![
            Partition {
                name: "floor".into(),
                area_m2: 20.0,
                delta_p_pa: None,
            },
            Partition {
                name: "bulkhead".into(),
                area_m2: 4.0,
                delta_p_pa: Some(10_000.0),
            },
        ],
        ..CabinPressure::default()
    });
    let f = run(&c);
    let (x, w, h) = cabin::sections_of(&c)[0];
    let (area, r) = (PI / 4.0 * w * h, 0.5 * w.max(h));
    let p = &f.cabin.combined[0];
    assert_eq!(p.x_m, x);
    assert!((p.axial_max_n - 55_000.0 * area).abs() < 1e-6);
    assert!((p.hoop_max_n_per_m - 58_000.0 * r).abs() < 1e-6);
    assert!((p.hoop_min_n_per_m + 1000.0 * r).abs() < 1e-6);
    assert!(p.shear_n > 0.0);
    assert!((f.cabin.landing[0].axial_n - 7000.0 * area).abs() < 1e-6);
    assert!((f.cabin.partitions[0].force_n - 58_000.0 * 20.0).abs() < 1e-6);
    assert!(f.cabin.partitions[0].ultimate && !f.cabin.partitions[0].given);
    assert!((f.cabin.partitions[1].force_n - 40_000.0).abs() < 1e-6);

    // 25.571(b)(5)(ii): 1.15 x (operating + 1 g suction).
    let res = residual_of(&c);
    let ii = res
        .pressure
        .iter()
        .find(|p| p.clause == "25.571(b)(5)(ii)")
        .unwrap();
    assert!((ii.hoop_n_per_m - 1.15 * 56_500.0 * r).abs() < 1e-6);
}

/// 23.571(b): 0.75 x 1.15 on shear and bending at or below VC, 1.15 on pressure; 23.573: 1.1 dp + 1 g.
#[test]
fn part23_residual_strength_sets() {
    let mut c = gear();
    let f = c.fuselage.as_mut().unwrap();
    f.pressurised = true;
    f.delta_p_pa = Some(30_000.0);
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let r = residual_of(&c);
    let n_vc = w
        .cases
        .iter()
        .filter(|k| k.v_eas_ms <= c.speeds.vc_eas_ms + 1e-6)
        .flat_map(|k| [k.root.bending_nm, k.root_left.bending_nm])
        .fold(f64::NEG_INFINITY, f64::max);
    let row = r
        .rows
        .iter()
        .find(|k| k.clause.starts_with("23.571") && k.quantity.contains("bending"))
        .unwrap();
    assert!((row.max - 0.75 * 1.15 * n_vc).abs() < 1e-6);
    let (_, wd, h) = cabin::sections_of(&c)[0];
    let rad = 0.5 * wd.max(h);
    let p = |clause: &str| r.pressure.iter().find(|p| p.clause == clause).unwrap();
    assert!((p("23.571(b)").hoop_n_per_m - 1.15 * 30_000.0 * rad).abs() < 1e-6);
    assert!((p("23.573(a)(3)(ii), (b)(2)").hoop_n_per_m - 33_000.0 * rad).abs() < 1e-6);
    c.damage_tolerance = Some(DamageTolerance {
        failure_dynamics_considered: true,
        ..DamageTolerance::default()
    });
    assert!(residual_of(&c)
        .rows
        .iter()
        .any(|k| k.clause.starts_with("23.571") && k.factor == 0.75));
}

/// 25.302 Figures 1 and 2 (89 FR 68732-68734).
#[test]
fn factors_of_safety_25_302() {
    assert_eq!(residual::fs_occurrence(1e-3), 1.5);
    assert_eq!(residual::fs_occurrence(1e-5), 1.5);
    assert!((residual::fs_occurrence(1e-7) - 1.375).abs() < 1e-12);
    assert!((residual::fs_occurrence(1e-9) - 1.25).abs() < 1e-12);
    assert_eq!(residual::fs_continuation(1e-7, 1e-7), 1.0);
    assert!((residual::fs_continuation(1e-3, 1e-4) - 1.2).abs() < 1e-12);
    assert_eq!(residual::fs_continuation(1.0, 1e-4), 1.5);
    assert_eq!(residual::fs_continuation(1e-7, 2e-3), 1.5);

    let mut c = transport();
    let fail = |name: &str, single: bool| FailureCondition {
        name: name.into(),
        probability_per_fh: 1e-7,
        time_in_condition_h: Some(2.0),
        single_failure: single,
        qj_dispatch: None,
        strength_ratio: None,
        extremely_improbable: true,
        occurrence_loads: vec![NamedLoad {
            name: "root bending".into(),
            limit: 1000.0,
            unit: "N m".into(),
        }],
        continuation_loads: vec![],
    };
    c.failure_conditions = vec![fail("excluded", false), fail("single", true)];
    let r = residual_of(&c);
    assert!(!r.failures[0].applies && r.failures[1].applies);
    assert_eq!(r.failure_loads.len(), 1);
    let l = &r.failure_loads[0];
    assert!((l.ultimate - 1375.0).abs() < 1e-9);
    assert!((l.residual - 1375.0 * 2.0 / 3.0).abs() < 1e-9);
}

/// 23.369: W = 2000 kg on 17 m2 is 24.0954 lb/ft2, V = 8.7 sqrt(W/S) + 8.7 = 51.41 kt, q = 428.4 Pa,
/// total = -0.8 q S = -5826 N.
#[test]
fn rear_lift_truss_23_369() {
    let mut c = gear();
    assert!(truss::compute(&c).is_err());
    c.rear_lift_truss = Some(RearLiftTruss {
        front_spar_frac: 0.15,
        rear_spar_frac: 0.65,
        attach_y_m: 3.0,
        strut_lower_m: [1.2, 0.5, -0.8],
    });
    let t = truss::compute(&c).unwrap();
    assert!((t.wing_loading_lb_ft2 - 24.095).abs() < 1e-2);
    assert!((t.v_kt - 51.41).abs() < 1e-2);
    assert!((t.total_n + 5826.0).abs() < 2.0, "{}", t.total_n);
    let s = t.strut.unwrap();
    // Lever rule: (2/3 - 0.15) / 0.50; moments about the root pin.
    assert!((s.rear_spar_share - (2.0 / 3.0 - 0.15) / 0.5).abs() < 1e-12);
    assert!((s.vertical_n + s.rear_spar_share * t.root_bending_nm / 3.0).abs() < 1e-9);
    assert!(
        s.axial_n < 0.0,
        "down load puts a lift strut in compression"
    );
}

/// 25.302(b), (d)(2) and (e) (89 FR 68732, 68734), and the 25.571(b) sets that other calculations give.
#[test]
fn operative_systems_indication_dispatch_and_the_other_residual_sets() {
    let mut c = transport();
    c.system_operative_loads = vec![NamedLoad {
        name: "root bending".into(),
        limit: 1000.0,
        unit: "N m".into(),
    }];
    c.failure_conditions = vec![FailureCondition {
        name: "dispatched with one channel off".into(),
        probability_per_fh: 1e-4,
        time_in_condition_h: Some(100.0),
        single_failure: false,
        extremely_improbable: false,
        qj_dispatch: Some(1e-3),
        strength_ratio: Some(1.2),
        occurrence_loads: vec![],
        continuation_loads: vec![],
    }];
    let r = residual_of(&c);
    assert!((r.operative_loads[0].ultimate - 1500.0).abs() < 1e-9);
    let f = &r.failures[0];
    // Qj is the dispatch value, not Tj Pj = 1e-2: FS = 1 + 0.5 x (-3 + 5)/5 = 1.2.
    assert_eq!(f.qj, Some(1e-3));
    assert!((f.fs_continuation.unwrap() - 1.2).abs() < 1e-12);
    assert_eq!(f.indication_required, Some(true));

    // (b)(3) rolling and (b)(6) ground rows where the data exist, else a statement of why not.
    let has = |clause: &str| r.rows.iter().any(|k| k.clause.starts_with(clause));
    let said = |text: &str| r.issues.iter().any(|i| i.message.contains(text));
    assert!(has("25.571(b)(3), 25.349") || said("25.349"));
    assert!(has("25.571(b)(3), 25.367") || said("25.367"));
    assert!(has("25.571(b)(6)") || said("(b)(6)"));
    assert!(said("25.345 flap conditions not tabulated") || has("25.571(b)(1)-(2), 25.345"));
}
