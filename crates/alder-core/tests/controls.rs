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
