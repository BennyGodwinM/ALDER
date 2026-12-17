use alder_core::contract::{Contract, SurfaceKind};
use alder_core::gustlat;
use alder_core::tail::helmbold_slope;

fn lateral() -> Contract {
    Contract::from_toml_str(include_str!(
        "../../../examples/transport_far25_lateral.toml"
    ))
    .unwrap()
}

#[test]
fn lateral_example_gives_eight_quantities_at_b_c_d_for_every_condition() {
    let r = gustlat::compute(&lateral()).unwrap();
    assert!(r.unsteady);
    assert_eq!(r.rows.len(), 12);
    for w in &r.rows {
        assert_eq!(w.channels.len(), 8);
        assert!(
            (w.izz_kgm2 - 520_000.0).abs() < 1e-9,
            "directional.izz_kgm2 is used"
        );
        for ch in &w.channels {
            assert!(ch.result.peak() > 0.0 && ch.quasi_steady.peak() > 0.0);
            assert!((30.0..=350.0).contains(&ch.result.h_ft));
            // the up and the down gust are mirror images, so the increments are about symmetric
            assert!(ch.result.max > 0.0 && ch.result.min < 0.0);
        }
    }
    assert!(r
        .issues
        .iter()
        .any(|i| i.path == "gust" && i.message.contains("not a 25.341(a) means of compliance")));
}

#[test]
fn fin_shear_is_near_the_hand_calculated_quasi_static_gust_load() {
    // At VC and sea level: F = q S a_eff Uds/V = rho0 V S a_eff Uds / 2 (EAS), for the fin with the
    // Helmbold slope, the dynamic pressure ratio and the sidewash factor of the example. The dynamic
    // analysis (rigid sway and yaw, lag, delay) must be within 25 % of it.
    let c = lateral();
    let fin = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Vtail)
        .unwrap();
    let a_eff = helmbold_slope(fin.span_m * fin.span_m / fin.area_m2) * 0.95 * 0.85;
    let r = gustlat::compute(&c).unwrap();
    let row = r
        .rows
        .iter()
        .find(|w| w.condition == "full load" && w.label == "C")
        .unwrap();
    let sh = row
        .channels
        .iter()
        .find(|ch| ch.result.name == "fin_shear")
        .unwrap();
    let uds_ms = sh.result.uds_fps * 0.3048;
    let f_qs = 0.5 * 1.225 * 150.0 * fin.area_m2 * a_eff * uds_ms;
    let ratio = sh.result.peak() / f_qs;
    assert!(ratio > 0.75 && ratio < 1.05, "ratio {ratio}, F_qs {f_qs}");
}

#[test]
fn missing_vertical_tail_is_an_error_with_an_action() {
    let mut c = lateral();
    c.surfaces.retain(|s| s.kind != SurfaceKind::Vtail);
    let e = gustlat::compute(&c).unwrap_err();
    assert!(e
        .iter()
        .any(|i| i.path == "surfaces" && i.action.contains("vertical tail")));
}

#[test]
fn quasi_steady_run_reports_itself_and_json_lists_every_channel() {
    let r = gustlat::compute_quasi_steady(&lateral()).unwrap();
    assert!(!r.unsteady);
    let j: serde_json::Value = serde_json::from_str(&gustlat::to_json(&r)).unwrap();
    assert_eq!(j["rows"].as_array().unwrap().len(), 12);
    assert_eq!(j["rows"][0]["channels"].as_array().unwrap().len(), 8);
    assert_eq!(j["unsteady"], false);
}
