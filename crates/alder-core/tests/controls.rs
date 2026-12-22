use alder_core::contract::{validate, Contract, ControlKind, Severity};
use alder_core::controls::{compute, part23_force_factor, pilot_forces};

fn twin() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap()
}
fn transport() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap()
}

const LBF: f64 = 4.448_221_615_260_5;

#[test]
fn part25_ground_gust_is_k_half_rho_v2_c_s() {
    let r = compute(&transport()).unwrap();
    // q = 1/2 rho0 V^2 at 65 knots (25.415(b)).
    let v = 65.0 * 1852.0 / 3600.0;
    let q = 0.5 * 1.225 * v * v;
    let g = r
        .ground_gust
        .iter()
        .find(|g| g.surface == "aileron" && g.position.contains("mid-position"))
        .unwrap();
    // Example aileron: S = 3.2 m2, c = 0.65 m per piece.
    assert!((g.hinge_moment_nm - 0.75 * 0.65 * 3.2 * q).abs() < 1e-9);
    assert!((g.system_moment_nm - 1.25 * g.hinge_moment_nm).abs() < 1e-9);
    // 25.415(e): a further 1.6 on the control system load.
    assert!((g.system_dynamic_moment_nm.unwrap() - 2.0 * g.hinge_moment_nm).abs() < 1e-9);
    assert!(g.either_sign && g.pieces == 2);
    // Elevator: full down +0.75, full up -0.75; aileron full throw +-0.50.
    let el: Vec<_> = r
        .ground_gust
        .iter()
        .filter(|g| g.kind == ControlKind::Elevator)
        .collect();
    assert!(el.iter().any(|g| g.k == 0.75 && g.hinge_moment_nm > 0.0));
    assert!(el.iter().any(|g| g.k == -0.75 && g.hinge_moment_nm < 0.0));
    let ft = r
        .ground_gust
        .iter()
        .filter(|g| g.position.contains("full throw") && g.kind == ControlKind::Aileron);
    assert_eq!(ft.count(), 2);
}

#[test]
fn part23_ground_gust_uses_the_design_speed_of_23_415() {
    let c = twin();
    let r = compute(&c).unwrap();
    // W/S = 2000 kg g / 17 m2 in psf; V = 14.6 sqrt(W/S) + 14.6 ft/s, at most 88 ft/s.
    let ws_psf: f64 = 2000.0 * 9.80665 / 17.0 / (4.448_221_615_260_5 / (0.3048 * 0.3048));
    let v_fps = (14.6 * ws_psf.sqrt() + 14.6).min(88.0);
    let rho = 0.002_376_9; // slug/ft3
    let q_psf = 0.5 * rho * v_fps * v_fps;
    let g = r
        .ground_gust
        .iter()
        .find(|g| g.surface == "rudder")
        .unwrap();
    // rudder: K 0.75, c 0.35 m, S 0.60 m2; H in N m = K c S q (SI).
    let q_pa = q_psf * 47.880_258_9;
    assert!(
        (g.q_pa - q_pa).abs() / q_pa < 2e-4,
        "{} vs {}",
        g.q_pa,
        q_pa
    );
    assert!((g.hinge_moment_nm - 0.75 * 0.35 * 0.60 * g.q_pa).abs() < 1e-9);
    assert!((g.v_ms - v_fps * 0.3048).abs() < 1e-9);
}

#[test]
fn heavy_wing_loading_caps_the_design_speed_at_88_fps() {
    let mut c = twin();
    c.aircraft.mtow_kg = 5000.0; // W/S = 61.6 psf: 14.6 sqrt + 14.6 = 128 ft/s, capped.
    let r = compute(&c).unwrap();
    assert!((r.ground_gust[0].v_ms - 88.0 * 0.3048).abs() < 1e-9);
}

#[test]
fn hinge_parallel_loads_use_k_24_vertical_and_12_horizontal() {
    let r = compute(&twin()).unwrap();
    let find = |n: &str| r.hinge_parallel.iter().find(|h| h.surface == n).unwrap();
    assert_eq!(find("rudder").k, 24.0);
    assert_eq!(find("elevator").k, 12.0);
    assert_eq!(find("aileron").k, 12.0);
    assert!((find("rudder").force_n - 24.0 * 4.0 * 9.80665).abs() < 1e-9);
}

#[test]
fn pilot_force_tables_match_the_printed_values() {
    let p23 = pilot_forces(false, 1.0);
    let get = |v: &Vec<alder_core::controls::PilotForce>, n: &str| {
        v.iter().find(|p| p.control == n).unwrap().clone()
    };
    assert!((get(&p23, "aileron stick").max_n.unwrap() - 67.0 * LBF).abs() < 1e-9);
    assert!((get(&p23, "elevator stick").max_n.unwrap() - 167.0 * LBF).abs() < 1e-9);
    assert!((get(&p23, "rudder pedals").min_n.unwrap() - 150.0 * LBF).abs() < 1e-9);
    assert!(get(&p23, "elevator wheel, unsymmetrical").max_n.is_none());
    assert!(get(&p23, "aileron wheel (x D)").wheel_couple);
    let p25 = pilot_forces(true, 1.0);
    assert!((get(&p25, "aileron stick").max_n.unwrap() - 100.0 * LBF).abs() < 1e-9);
    assert!((get(&p25, "aileron wheel (x D)").max_n.unwrap() - 80.0 * LBF).abs() < 1e-9);
    assert!((get(&p25, "elevator wheel, symmetrical").max_n.unwrap() - 300.0 * LBF).abs() < 1e-9);
    assert!((get(&p25, "rudder pedals").max_n.unwrap() - 300.0 * LBF).abs() < 1e-9);
    assert!((get(&p25, "rudder pedals").min_n.unwrap() - 130.0 * LBF).abs() < 1e-9);
    // 23.399(a) / 25.399(a): opposing pilots, 0.75 of the force.
    assert!((get(&p25, "elevator stick").dual_max_n.unwrap() - 0.75 * 250.0 * LBF).abs() < 1e-9);
}

#[test]
fn part23_pilot_force_factor_follows_footnote_1() {
    assert_eq!(part23_force_factor(4000.0, false), (1.0, false));
    assert!((part23_force_factor(8750.0, false).0 - 1.09).abs() < 1e-12);
    assert_eq!(part23_force_factor(12_500.0, false), (1.18, false));
    assert_eq!(part23_force_factor(13_000.0, false), (1.18, true));
    // Commuter: linear to 1.35 at 19,000 lb.
    assert!(
        (part23_force_factor(12_000.0, true).0 - (1.0 + 0.35 * 7000.0 / 14_000.0)).abs() < 1e-12
    );
    assert_eq!(part23_force_factor(19_000.0, true), (1.35, false));
    // A 3,000 kg (6,614 lb) twin gets the scaled maxima.
    let mut c = twin();
    c.aircraft.mtow_kg = 3000.0;
    let r = compute(&c).unwrap();
    let f = 1.0 + 0.18 * (3000.0 / 0.453_592_37 - 5000.0) / 7500.0;
    assert!((r.pilot_weight_factor - f).abs() < 1e-12);
    let stick = r
        .pilot_forces
        .iter()
        .find(|p| p.control == "aileron stick")
        .unwrap();
    assert!((stick.max_n.unwrap() - 67.0 * f * LBF).abs() < 1e-9);
    assert!((stick.min_n.unwrap() - 40.0 * LBF).abs() < 1e-9);
}

#[test]
fn other_bases_are_refused_and_missing_data_is_reported() {
    let mut c = twin();
    c.aircraft.cert_basis = alder_core::contract::CertBasis::None;
    assert!(compute(&c).is_err());
    let mut c = twin();
    c.control_surfaces[0].mass_kg = None;
    let r = compute(&c).unwrap();
    assert!(r
        .issues
        .iter()
        .any(|i| i.path.ends_with("mass_kg") && !i.action.is_empty()));
    assert!(r.hinge_parallel.iter().all(|h| h.surface != "aileron"));
    let mut c = twin();
    c.control_surfaces.clear();
    let r = compute(&c).unwrap();
    assert!(r.ground_gust.is_empty() && !r.pilot_forces.is_empty());
}

#[test]
fn validator_checks_control_surfaces() {
    let mut c = twin();
    c.control_surfaces[0].parent = "nowhere".into();
    c.control_surfaces[1].area_m2 = -1.0;
    c.control_surfaces[2].name = "aileron".into();
    let v = validate(&c);
    assert!(v
        .iter()
        .any(|i| i.severity == Severity::Error && i.path == "control_surfaces[0].parent"));
    assert!(v
        .iter()
        .any(|i| i.severity == Severity::Error && i.path == "control_surfaces[1].area_m2"));
    assert!(v
        .iter()
        .any(|i| i.severity == Severity::Error && i.path == "control_surfaces[2].name"));
    assert!(validate(&twin())
        .iter()
        .all(|i| i.severity != Severity::Error));
    let mut c = twin();
    c.control_surfaces[0].count = 0;
    assert!(validate(&c)
        .iter()
        .any(|i| i.path == "control_surfaces[0].count"));
}

#[test]
fn json_round_trips_the_numbers() {
    let r = compute(&transport()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&alder_core::controls::to_json(&r)).unwrap();
    assert_eq!(v["part"], "25");
    assert_eq!(
        v["ground_gust"].as_array().unwrap().len(),
        r.ground_gust.len()
    );
    assert!(v["not_modelled"].as_array().unwrap().len() >= 5);
}

// ---- Appendix A to Part 23 (A23.11) ----

use alder_core::contract::{Category, ControlSurface};
use alder_core::controls::{appendix_a_misfits, average_loading_psf};

const PSF: f64 = 4.448_221_615_260_5 / (0.3048 * 0.3048);

/// The example twin turned into a single-engine airplane that meets A23.1.
fn single() -> Contract {
    let mut c = twin();
    c.propulsion.truncate(1);
    for s in &mut c.surfaces {
        match s.name.as_str() {
            "wing" => s.span_m = 10.5, // AR 6.5
            "htail" => s.span_m = 3.6, // AR 3.6, mean chord 1.0 m
            "vtail" => {
                s.area_m2 = 1.6; // 9.4 % of the wing
                s.span_m = 1.6; // AR 1.6
            }
            _ => {}
        }
    }
    c.control_surfaces.push(ControlSurface {
        name: "flap".into(),
        kind: ControlKind::Flap,
        parent: "wing".into(),
        area_m2: 1.2,
        mean_chord_m: 0.3,
        count: 2,
        mass_kg: None,
        cn: None,
        hinge: None,
        conditions: Vec::new(),
        tab: None,
    });
    c
}

#[test]
fn figure_a5_and_a6_formulas_and_floor() {
    // Figure A5: vertical tail, sqrt branch below 47 and linear above, 3.66 sqrt(47) = 0.534 x 47.
    assert!(
        (average_loading_psf(ControlKind::Rudder, true, 30.0, None) - 3.66 * 30f64.sqrt()).abs()
            < 1e-12
    );
    assert!(
        (average_loading_psf(ControlKind::Rudder, true, 80.0, None) - 0.534 * 80.0).abs() < 1e-12
    );
    assert!((3.66 * 47f64.sqrt() - 0.534 * 47.0).abs() < 0.02);
    // Horizontal tail 4.8 + 0.534 x.
    assert!(
        (average_loading_psf(ControlKind::Elevator, false, 80.0, None) - (4.8 + 0.534 * 80.0))
            .abs()
            < 1e-12
    );
    // Figure A6: aileron .466 x, flap .64 x (Cn/1.6), tab .78 x (Cn/.80).
    assert!((average_loading_psf(ControlKind::Aileron, false, 100.0, None) - 46.6).abs() < 1e-12);
    assert!((average_loading_psf(ControlKind::Flap, false, 100.0, None) - 64.0).abs() < 1e-12);
    assert!((average_loading_psf(ControlKind::Flap, false, 100.0, Some(1.2)) - 48.0).abs() < 1e-12);
    assert!((average_loading_psf(ControlKind::Tab, false, 100.0, None) - 78.0).abs() < 1e-12);
    // The graphs stop at 12 lb/ft2.
    assert_eq!(
        average_loading_psf(ControlKind::Aileron, false, 10.0, None),
        12.0
    );
}

#[test]
fn twin_does_not_meet_a23_1_and_says_why() {
    let c = twin();
    let why = appendix_a_misfits(&c);
    assert!(why.iter().any(|w| w.contains("single engine")));
    assert!(why.iter().any(|w| w.contains("wing aspect ratio")));
    let r = compute(&c).unwrap();
    assert!(r.appendix_a.is_none());
    assert!(r.appendix_a_note.unwrap().contains("does not apply"));
    // Part 25 has no Appendix A.
    assert!(compute(&transport()).unwrap().appendix_a_note.is_none());
}

#[test]
fn elevator_loads_follow_the_parabolic_and_figure_a7_distributions() {
    let c = single();
    assert!(
        appendix_a_misfits(&c).is_empty(),
        "{:?}",
        appendix_a_misfits(&c)
    );
    let r = compute(&c).unwrap();
    let a = r.appendix_a.as_ref().unwrap();
    assert_eq!(a.n1, 3.8);
    let ws = 2000.0 * 9.80665 / 17.0 / PSF;
    assert!((a.ws_psf - ws).abs() < 1e-9);
    let x = 3.8 * ws;
    let w = (4.8 + 0.534 * x) * PSF * speed_factor(x); // Pa
    let (s, cf, e) = (0.55, 0.30, 0.30);
    let rows: Vec<_> = a.cases.iter().filter(|k| k.surface == "elevator").collect();
    assert_eq!(rows.iter().filter(|k| !k.unsymmetrical).count(), 3);
    // Table 2, horizontal tail b): 65 percent on the other side.
    let un: Vec<_> = rows.iter().filter(|k| k.unsymmetrical).collect();
    assert_eq!(un.len(), 3);
    assert!(un[0].case.contains("65 percent"));
    assert!((un[0].force_n - 0.65 * w * s).abs() < 1e-6);
    let par = rows.iter().find(|k| k.case.contains("parabolic")).unwrap();
    assert!((par.force_n - w * s).abs() < 1e-6);
    assert!((par.hinge_moment_nm.unwrap() - w * s * cf / 4.0).abs() < 1e-6);
    // d' = 0: P2 = 2 w (E - 1); load P2 S/2, hinge moment P2 S cf / 6.
    let a0 = rows.iter().find(|k| k.case.contains("d' = 0.0")).unwrap();
    let p2 = 2.0 * w * (e - 1.0);
    assert!((a0.force_n - p2 * s / 2.0).abs() < 1e-6);
    assert!((a0.hinge_moment_nm.unwrap() - p2 * s * cf / 6.0).abs() < 1e-6);
    let a5 = rows.iter().find(|k| k.case.contains("d' = 0.5")).unwrap();
    assert!((a5.force_n - 2.0 * w * (0.8) * s / 2.0).abs() < 1e-6);
    // The parabolic and Figure A7 distributions put the load centre where they should: the
    // parabolic one a quarter chord aft of the hinge.
    assert!((par.hinge_moment_nm.unwrap() / par.force_n - cf / 4.0).abs() < 1e-12);
}

#[test]
fn figure_a7_distribution_is_consistent_with_its_own_equations() {
    // Numerical check of P1 and P2: pressure P1 at the leading edge, P2 at the elevator leading edge,
    // zero at the trailing edge integrates to w c and has its centre at d' c (unit chord, w = 1).
    for &(e, d) in &[(0.3, 0.25), (0.4, 0.1), (0.25, 0.5), (0.35, 0.0)] {
        let p1 = 2.0 * (2.0 - e - 3.0 * d) / (1.0 - e);
        let p2 = 2.0 * (3.0 * d + e - 1.0);
        let n = 20_000;
        let (mut f, mut m) = (0.0, 0.0);
        for i in 0..n {
            let x = (i as f64 + 0.5) / n as f64;
            let p = if x < 1.0 - e {
                p1 + (p2 - p1) * x / (1.0 - e)
            } else {
                p2 * (1.0 - x) / e
            };
            f += p / n as f64;
            m += p * x / n as f64;
        }
        assert!((f - 1.0).abs() < 1e-6, "force {f}");
        assert!((m / f - d).abs() < 1e-6, "centre {}", m / f);
    }
}

#[test]
fn rudder_aileron_flap_use_the_right_curves_and_acrobatic_adds_the_unsymmetrical_case() {
    let mut c = single();
    let r = compute(&c).unwrap();
    let a = r.appendix_a.as_ref().unwrap();
    let x = 3.8 * a.ws_psf;
    let rud = a.cases.iter().find(|k| k.surface == "rudder").unwrap();
    let f = speed_factor(x);
    assert!((rud.w_bar_pa - 0.534 * x * PSF * f).abs() < 1e-6); // x > 47: linear branch
    let ail = a.cases.iter().find(|k| k.surface == "aileron").unwrap();
    let wa = 0.466 * x * PSF * f;
    assert!((ail.force_n - wa * 0.55).abs() < 1e-6);
    // Table 2 (C): triangle aft of the hinge line, w S cf / 6.
    assert!((ail.hinge_moment_nm.unwrap() - wa * 0.55 * 0.25 / 6.0).abs() < 1e-6);
    // Table 2 (D): 2w to w, so 1.5 w S and (2/3) w S cf; down load a quarter. No VF: factor 1.
    let wf = 0.64 * x * PSF;
    let flap: Vec<_> = a.cases.iter().filter(|k| k.surface == "flap").collect();
    assert!((flap[0].force_n - 1.5 * wf * 1.2).abs() < 1e-6);
    assert!((flap[0].hinge_moment_nm.unwrap() - 2.0 / 3.0 * wf * 1.2 * 0.3).abs() < 1e-6);
    assert!((flap[1].force_n - 0.25 * flap[0].force_n).abs() < 1e-9);
    assert!(compute(&c)
        .unwrap()
        .issues
        .iter()
        .any(|i| i.path == "speeds.vf_eas_ms"));
    // Utility category: n1 = 4.4.
    c.aircraft.category = Category::GaUtility;
    assert_eq!(compute(&c).unwrap().appendix_a.unwrap().n1, 4.4);
    // Acrobatic: n1 = 6.0 and the 50 percent other-side elevator case (A23.11(c)(2)).
    c.aircraft.category = Category::GaAerobatic;
    let a = compute(&c).unwrap().appendix_a.unwrap();
    assert_eq!(a.n1, 6.0);
    let un = a
        .cases
        .iter()
        .find(|k| k.case.contains("acrobatic unsymmetrical"))
        .unwrap();
    let par = a
        .cases
        .iter()
        .find(|k| k.surface == "elevator" && k.case.contains("parabolic"))
        .unwrap();
    assert!((un.force_n - 0.5 * par.force_n).abs() < 1e-9);
}

/// Table 2 note for the example speeds (VA 69, VC 90 m/s): the higher of the VA and VC ratios.
fn speed_factor(x: f64) -> f64 {
    let kt = 1852.0 / 3600.0;
    let va_min = 15.0 * x.sqrt() * kt;
    let vc_min = 17.0 * x.sqrt() * kt;
    (69.0 / va_min)
        .powi(2)
        .max((90.0 / vc_min).powi(2))
        .max(1.0)
}

#[test]
fn table_2_note_scales_the_loadings_by_the_speed_ratio_squared() {
    let mut c = single();
    // W/S = 24.10 psf, n1 W/S = 91.57: VC min = 17 sqrt = 162.7 kt = 83.69 m/s, VA min 73.84 m/s.
    // VC = 90 is selected: factor (90/83.69)^2 = 1.1565.
    let a = compute(&c).unwrap().appendix_a.unwrap();
    assert!((a.vc_min_ms - 83.69).abs() < 0.01, "{}", a.vc_min_ms);
    assert!((a.va_min_ms - 73.84).abs() < 0.01);
    assert!((a.speed_factor - 1.1565).abs() < 5e-4, "{}", a.speed_factor);
    assert_eq!(a.flap_speed_factor, 1.0);
    // VF min = 11 sqrt(91.57) = 105.3 kt = 54.15 m/s; VF = 60 gives (60/54.15)^2 = 1.228.
    c.speeds.vf_eas_ms = Some(60.0);
    let b = compute(&c).unwrap().appendix_a.unwrap();
    assert!((b.flap_speed_factor - 1.228).abs() < 1e-3);
    // The 0.9 VH relief lowers VC min to 0.9 x 85 = 76.5 m/s: factor (90/76.5)^2.
    c.speeds.vh_eas_ms = Some(85.0);
    let b = compute(&c).unwrap().appendix_a.unwrap();
    assert!((b.speed_factor - (90.0f64 / 76.5).powi(2)).abs() < 1e-12);
    // Minimum speeds selected: no reduction below 1.
    c.speeds.vh_eas_ms = None;
    c.speeds.vc_eas_ms = 80.0;
    c.speeds.va_eas_ms = Some(70.0);
    let b = compute(&c).unwrap().appendix_a.unwrap();
    assert_eq!(b.speed_factor, 1.0);
}

/// A23.11(b): a movable surface need not carry more than the limit pilot forces can obtain.
#[test]
fn appendix_a_loadings_are_capped_by_the_pilot_forces_a23_11_b() {
    use alder_core::contract::{ControlKind, ControlSystem, PilotControl};
    let mut c = single();
    let free = alder_core::controls::compute(&c).unwrap();
    let elevator = |r: &alder_core::controls::ControlLoads| {
        r.appendix_a
            .as_ref()
            .unwrap()
            .cases
            .iter()
            .filter(|k| k.kind == ControlKind::Elevator)
            .cloned()
            .collect::<Vec<_>>()
    };
    let full = elevator(&free);
    let largest = full
        .iter()
        .filter(|k| !k.unsymmetrical)
        .map(|k| k.hinge_moment_nm.unwrap().abs() * k.pieces as f64)
        .fold(0.0, f64::max);
    // A gearing that lets the pilot obtain half the largest hinge moment (167 lbf = 742.8 N on a stick).
    let force = free
        .pilot_forces
        .iter()
        .find(|p| p.control == "elevator stick")
        .unwrap()
        .max_n
        .unwrap();
    c.control_systems = vec![ControlSystem {
        name: "pitch".into(),
        kind: ControlKind::Elevator,
        pilot_control: PilotControl::Stick,
        gearing_m: Some(0.5 * largest / force),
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
    }];
    let r = alder_core::controls::compute(&c).unwrap();
    let limited = elevator(&r);
    assert_eq!(limited.len(), full.len());
    for (a, b) in full.iter().zip(&limited) {
        let h = a.hinge_moment_nm.unwrap().abs() * a.pieces as f64;
        if a.unsymmetrical {
            continue;
        }
        if h > 0.5 * largest * (1.0 + 1e-9) {
            let f = b.pilot_limit_factor.unwrap();
            assert!((f * h - 0.5 * largest).abs() < 1e-9 * largest);
            assert!((b.force_n - f * a.force_n).abs() < 1e-9 * a.force_n.abs());
        } else {
            assert_eq!(b, a);
        }
    }
    assert!(limited.iter().any(|k| k.pilot_limit_factor.is_some()));
    assert!(r.assumptions.iter().any(|n| n.starts_with("A23.11(b)")));
}
