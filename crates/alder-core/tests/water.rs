//! Water loads, 14 CFR 23.521-23.537 and 25.521-25.537. Expected values are hand-calculated from
//! the printed equations.

use alder_core::contract::{validate, CertBasis, Contract, Severity, WaterArrangement};
use alder_core::water::*;

const N_PER_LBF: f64 = 4.448_221_615_260_5;
const LB_PER_KG: f64 = 2.204_622_621_848_776;

fn amphibian() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/amphibian_far23.toml")).unwrap()
}

fn near(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} != {b}");
}

fn case<'a>(r: &'a WaterLoads, condition: &str, label: &str) -> &'a LandingCase {
    r.landing
        .iter()
        .find(|c| c.condition == condition && c.label == label)
        .unwrap()
}

#[test]
fn equations_match_hand_values() {
    // 0.012 x 60^2 / (tan(20)^(2/3) x 5000^(1/3))
    near(step_load_factor(C1, 60.0, 20.0, 5000.0), 4.955831, 1e-6);
    // VS0 35 kt gives 1.6864, so C1 is raised to reach 2.33 (23.527(b)(2)).
    near(operations_factor(35.0, 20.0, 5000.0), 0.0165801, 1e-5);
    assert_eq!(operations_factor(60.0, 20.0, 5000.0), C1);
    near(station_factor(1.5, 1.0), 0.944941, 1e-6);
    near(takeoff_load_factor(65.0, 20.0, 5000.0), 1.938739, 1e-6);
    near(float_load_lbf(60.0, 5000.0, 15.0, 1.0), 8456.099, 1e-6);
}

#[test]
fn figure_2_factors_at_their_lettered_points() {
    // bow 0, CG 4, step 5, stern 9
    assert_eq!(k1(0.0, 0.0, 4.0, 5.0, 9.0), 1.5);
    assert_eq!(k1(2.0, 0.0, 4.0, 5.0, 9.0), 1.25);
    assert_eq!(k1(4.0, 0.0, 4.0, 5.0, 9.0), 1.0);
    assert_eq!(k1(5.0, 0.0, 4.0, 5.0, 9.0), 1.0);
    assert_eq!(k1(9.0, 0.0, 4.0, 5.0, 9.0), 1.0);
    assert!((k1(5.0 + 1e-9, 0.0, 4.0, 5.0, 9.0) - 0.375).abs() < 1e-6);
    assert_eq!(k2_forebody(0.0, 0.0, 4.0), 2.0);
    assert_eq!(k2_forebody(2.0, 0.0, 4.0), 0.75);
    assert_eq!(k2_forebody(4.0, 0.0, 4.0), 1.0);
    assert_eq!(k2_afterbody(4.0, 4.0, 8.0), 0.5);
    assert_eq!(k2_afterbody(8.0, 4.0, 8.0), 1.0);
}

#[test]
fn step_bow_and_unsymmetrical_landing() {
    let c = amphibian();
    let r = compute(&c).unwrap();
    assert_eq!(r.part, "23");
    let w_n = 2000.0 * LB_PER_KG * N_PER_LBF;
    let step = case(&r, "full load", "symmetrical step landing");
    near(step.n_w, 4.881817, 1e-6);
    near(step.up_n, 4.881817 * w_n, 1e-6);
    assert_eq!(step.pitch_moment_nm, 0.0);
    // The step load's line of action passes through the CG: the vector from the CG to the keel
    // point is normal to the keel line.
    let t = step.keel_angle_deg.unwrap().to_radians();
    let cg_z = alder_core::loading::conditions(&c)[0].cg_m[2];
    let dot = (step.x_m - step.cg_x_m) * t.cos() + (step.z_m.unwrap() - cg_z) * t.sin();
    assert!(dot.abs() < 1e-9, "{dot}");
    let uns = case(&r, "full load", "unsymmetrical step landing");
    near(uns.up_n, 0.75 * step.up_n, 1e-12);
    near(
        uns.side_n,
        0.25 * 20f64.to_radians().tan() * step.up_n,
        1e-12,
    );
    // Bow: one fifth of the 3.2 m forebody aft of the bow, K1 and rx at that station.
    let bow = case(&r, "full load", "symmetrical bow landing");
    near(bow.x_m, -1.36, 1e-12);
    assert!(bow.n_w < step.n_w && bow.pitch_moment_nm > 0.0);
    near(
        bow.n_w,
        step_load_factor(C1, 30.0 / (1852.0 / 3600.0), 32.32, 2000.0 * LB_PER_KG)
            * station_factor(k1(-1.36, -2.0, bow.cg_x_m, 1.2, 5.0), bow.rx),
        1e-9,
    );
    near(bow.rx, (bow.cg_x_m + 1.36) / 1.9, 1e-9);
    let stern = case(&r, "full load", "symmetrical stern landing");
    near(stern.x_m, 1.2 + 0.85 * 3.8, 1e-12);
    assert!(stern.pitch_moment_nm < 0.0);
}

#[test]
fn takeoff_and_bottom_pressures() {
    let r = compute(&amphibian()).unwrap();
    near(
        r.takeoff.n,
        takeoff_load_factor(33.0 / (1852.0 / 3600.0), 20.0, 2000.0 * LB_PER_KG),
        1e-12,
    );
    let p = r
        .pressures
        .iter()
        .find(|p| p.body == "forebody" && p.x_m == 1.2)
        .unwrap();
    near(p.keel_pa, 166_028.9, 1e-5);
    near(p.chine_pa, 0.75 * 166_028.9, 1e-5);
    near(p.distributed_pa, 60_296.8, 1e-5);
    let a = r
        .pressures
        .iter()
        .find(|p| p.body == "afterbody" && p.x_m == 1.2)
        .unwrap();
    near(a.keel_pa, 0.5 * p.keel_pa, 1e-12);
}

#[test]
fn flared_bottom_uses_keel_dead_rise_and_c3_at_the_chine() {
    let mut c = amphibian();
    c.water.as_mut().unwrap().hull.stations[2].keel_deadrise_deg = Some(30.0);
    let r = compute(&c).unwrap();
    let p = r
        .pressures
        .iter()
        .find(|p| p.body == "forebody" && p.x_m == 1.2)
        .unwrap();
    assert!(p.flared);
    near(
        p.keel_pa,
        166_028.9 * 20f64.to_radians().tan() / 30f64.to_radians().tan(),
        1e-5,
    );
    near(p.chine_pa, 124_716.5 * 1.0, 1e-5);
    // Figure 3: the flare starts on the unflared line from Pk (keel) to 0.75 Pk (chine). Where it
    // starts is not in the contract, so the keel pressure bounds it.
    near(p.flare_start_pa.unwrap(), p.keel_pa, 1e-12);
}

#[test]
fn auxiliary_float_loads() {
    let r = compute(&amphibian()).unwrap();
    let f = r.aux_float.unwrap();
    near(f.ry, 5.0 / 2.2, 1e-12);
    // Three displacements of 0.25 m3 of sea water govern here.
    near(f.limit_load_n, 3.0 * 1025.0 * 9.80665 * 0.25, 1e-12);
    assert_eq!(f.load_n, f.limit_load_n);
    near(
        f.formula_load_n,
        float_load_lbf(
            30.0 / (1852.0 / 3600.0),
            2000.0 * LB_PER_KG,
            20.0,
            5.0 / 2.2,
        ) * N_PER_LBF,
        1e-12,
    );
    let t = 20f64.to_radians().tan();
    let d = &f.cases[2];
    near(d.up_n, 0.75 * f.load_n, 1e-12);
    near(d.side_n, 0.25 * t * f.load_n, 1e-12);
    near(f.printed_d_side_n, 0.025 * t * f.load_n, 1e-12);
    // Immersed: rho g V and Cx rho/2 V^(2/3) (0.8 VS0)^2.
    let i = &f.cases[4];
    near(i.up_n, 1025.0 * 9.80665 * 0.25, 1e-12);
    near(i.aft_n, 15_582.0, 1e-3);
    near(i.side_n, i.aft_n * 0.106 / 0.133, 1e-12);
}

#[test]
fn dead_rise_below_15_degrees_is_taken_as_15_for_the_float() {
    let mut c = amphibian();
    c.water
        .as_mut()
        .unwrap()
        .aux_float
        .as_mut()
        .unwrap()
        .deadrise_deg = 10.0;
    assert_eq!(compute(&c).unwrap().aux_float.unwrap().beta_s_deg, 15.0);
}

#[test]
fn twin_floats_carry_half_the_weight_each() {
    let mut c = amphibian();
    let w = c.water.as_mut().unwrap();
    w.arrangement = WaterArrangement::TwinFloat;
    w.aux_float = None;
    let r = compute(&c).unwrap();
    let step = case(&r, "full load", "symmetrical step landing");
    near(step.n_w, 6.150704, 1e-6);
    near(step.up_n, 6.150704 * 1000.0 * LB_PER_KG * N_PER_LBF, 1e-6);
    let side = case(
        &r,
        "full load",
        "unsymmetrical landing, float with the side load",
    );
    near(
        side.side_n,
        0.25 * 20f64.to_radians().tan() * step.up_n,
        1e-12,
    );
    let other = case(&r, "full load", "unsymmetrical landing, other float");
    assert_eq!(other.side_n, 0.0);
    near(other.up_n, 0.75 * step.up_n, 1e-12);
    assert!(r.landing.iter().all(|l| l.clause != "23.529(b)"));
    let bow = case(&r, "full load", "symmetrical bow landing");
    near(bow.reduced_up_n.unwrap(), 0.8 * bow.up_n, 1e-12);
}

#[test]
fn part_25_cites_its_sections_and_printed_coefficient() {
    let mut c = amphibian();
    c.aircraft.cert_basis = CertBasis::Far25;
    let r = compute(&c).unwrap();
    assert_eq!(r.part, "25");
    assert!(r.landing.iter().all(|l| l.clause.starts_with("25.529")));
    // Only the 2017 print has 3.25: the current 25.535(d) reads 0.25, so say which text is meant.
    assert_eq!(r.printed_d_source(), "The 2017 print of 25.535(d)");
    let warning = r
        .issues
        .iter()
        .find(|i| i.path == "water.aux_float")
        .unwrap();
    assert!(warning.message.contains("2017 print of 25.535(d)"));
    assert!(warning.message.contains("the current text 0.25"));
    let f = r.aux_float.unwrap();
    near(
        f.printed_d_side_n,
        3.25 * 20f64.to_radians().tan() * f.load_n,
        1e-12,
    );
}

#[test]
fn missing_data_is_named_not_skipped() {
    let mut c = amphibian();
    c.water.as_mut().unwrap().roll_radius_of_gyration_m = None;
    let r = compute(&c).unwrap();
    assert!(r.aux_float.is_none());
    assert!(r.not_computed.iter().any(|n| n.contains("23.535")));
    assert!(r.not_computed.iter().any(|n| n.contains("23.537")));
    c.speeds.vs0_eas_ms = None;
    assert_eq!(compute(&c).unwrap_err()[0].path, "speeds.vs0_eas_ms");
    c.water = None;
    assert_eq!(compute(&c).unwrap_err()[0].path, "water");
}

#[test]
fn validation_rejects_bad_geometry() {
    let mut c = amphibian();
    let w = c.water.as_mut().unwrap();
    w.hull.step_x_m = -3.0;
    w.hull.stations[0].deadrise_deg = 0.0;
    let errors: Vec<_> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.path)
        .collect();
    assert!(errors.contains(&"water.hull".to_string()));
    assert!(errors.contains(&"water.hull.stations[0].deadrise_deg".to_string()));
    assert!(compute(&c).is_err());
}

#[test]
fn json_and_page_records() {
    let r = compute(&amphibian()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&to_json(&r)).unwrap();
    assert_eq!(v["part"], "23");
    assert!(v["landing"].as_array().unwrap().len() >= 6);
    for clause in ["23.527(a)(1)", "23.535(b)", "25.533(c)", "25.537"] {
        let p = alder_core::verification::lookup(clause).unwrap();
        assert_eq!(p.checked, "2026-12-22", "{clause}");
    }
}
