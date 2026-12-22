use alder_core::contract::{Contract, SurfaceKind};
use alder_core::gustlat;
use alder_core::tail::helmbold_slope;

/// The example with one loading condition (no variable items), to keep the debug run short.
fn light() -> Contract {
    let mut c = lateral();
    for it in c.mass.items.iter_mut() {
        it.variable = false;
    }
    c
}

fn cached() -> &'static gustlat::LatResult {
    static R: std::sync::OnceLock<gustlat::LatResult> = std::sync::OnceLock::new();
    R.get_or_init(|| gustlat::compute(&light()).unwrap())
}

fn lateral() -> Contract {
    Contract::from_toml_str(include_str!(
        "../../../examples/transport_far25_lateral.toml"
    ))
    .unwrap()
}

#[test]
fn lateral_example_gives_nine_quantities_at_b_c_d_for_every_condition() {
    let r = cached();
    assert!(r.unsteady);
    assert_eq!(r.rows.len(), 3);
    for w in &r.rows {
        assert_eq!(w.channels.len(), 9);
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
    let c = light();
    let fin = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Vtail)
        .unwrap();
    let a_eff = helmbold_slope(fin.span_m * fin.span_m / fin.area_m2) * 0.95 * 0.85;
    let r = cached();
    let row = r.rows.iter().find(|w| w.label == "C").unwrap();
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
    let r = gustlat::compute_quasi_steady(&light()).unwrap();
    assert!(!r.unsteady);
    let j: serde_json::Value = serde_json::from_str(&gustlat::to_json(&r)).unwrap();
    assert_eq!(j["rows"].as_array().unwrap().len(), 3);
    assert_eq!(j["rows"][0]["channels"].as_array().unwrap().len(), 9);
    assert_eq!(j["unsteady"], false);
}

#[test]
fn multi_axis_combines_the_separately_tuned_wing_root_increments_with_the_factor_0_85() {
    let r = gustlat::compute_multi_axis(&light(), true).unwrap();
    // B, C and D of the one condition, nacelle force, wing root shear and bending
    assert_eq!(r.multi_axis.len(), 9);
    for m in &r.multi_axis {
        assert!(m.vertical > 0.0 && m.lateral > 0.0);
        let want = 0.85 * (m.vertical * m.vertical + m.lateral * m.lateral).sqrt();
        assert!((m.combined - want).abs() < 1e-9 * want, "{}", m.quantity);
        // the result is the lateral row's own wing root increment
        let row = r
            .rows
            .iter()
            .find(|w| w.condition == m.condition && w.label == m.label)
            .unwrap();
        let ch = row
            .channels
            .iter()
            .find(|c| {
                c.result.name
                    == if m.quantity == "nacelle_force" {
                        "nacelle_force_y"
                    } else {
                        m.quantity
                    }
            })
            .unwrap();
        assert_eq!(ch.result.peak(), m.lateral);
    }
    assert!(r.assumptions.iter().any(|a| a.contains("25.341(c)")));
}

#[test]
fn antisymmetric_modes_are_left_out_of_the_vertical_gust_and_used_in_the_lateral_one() {
    let c = light();
    let v = alder_core::gust25::compute(&c).unwrap();
    assert!(v
        .dynamic
        .iter()
        .all(|d| d.source.contains("placeholder modes")));
    let l = cached();
    assert!(l.rows.iter().all(
        |w| w.modes_source.contains("antisymmetric") && w.modes_source.contains("fin bending")
    ));
}

#[test]
fn lateral_turbulence_has_b_c_cd_d_rows_and_a_bar_below_the_quasi_static_gain() {
    let c = light();
    let r = gustlat::compute_turbulence(&c, true).unwrap();
    assert!(r.rows.is_empty());
    let labels: Vec<&str> = r.turbulence.iter().map(|w| w.label.as_str()).collect();
    assert_eq!(labels, ["B", "C", "CD", "D"]);
    // U_sigma factors 1, 1, 0.75, 0.5 of the same altitude's reference value
    let us = |l: &str| {
        let row = r.turbulence.iter().find(|w| w.label == l).unwrap();
        let ch = &row.channels[0];
        ch.u_sigma_fps / alder_core::turbulence::u_sigma_ref_fps(ch.altitude_m / 0.3048) / ch.fg
    };
    assert!(
        (us("B") - 1.0).abs() < 1e-9
            && (us("CD") - 0.75).abs() < 1e-9
            && (us("D") - 0.5).abs() < 1e-9
    );
    // The RMS fin shear per ft/s of turbulence cannot exceed the steady gain of the fin lift to a
    // sustained side gust (rho V S a / 2 per m/s), and the von Karman filtering leaves a real fraction of it.
    let fin = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Vtail)
        .unwrap();
    let a_eff = helmbold_slope(fin.span_m * fin.span_m / fin.area_m2) * 0.95 * 0.85;
    let row = r.turbulence.iter().find(|w| w.label == "C").unwrap();
    let sh = row
        .channels
        .iter()
        .find(|ch| ch.name == "fin_shear")
        .unwrap();
    assert_eq!(row.channels.len(), 9);
    // F = rho V_tas S a w with rho V_tas = rho0 sqrt(sigma) V_eas
    let sigma = alder_core::atmosphere::isa(sh.altitude_m).density_kgm3 / 1.225;
    let gain = 0.5 * 1.225 * sigma.sqrt() * row.v_eas_ms * fin.area_m2 * a_eff * 0.3048;
    let ratio = sh.a_bar / gain;
    assert!(
        ratio > 0.1 && ratio < 1.0,
        "ratio {ratio}, a_bar {}, gain {gain}",
        sh.a_bar
    );
    let j: serde_json::Value = serde_json::from_str(&gustlat::to_json(&r)).unwrap();
    assert_eq!(j["turbulence"].as_array().unwrap().len(), 4);
}

#[test]
fn round_the_clock_is_between_the_vertical_peak_and_the_vector_sum_and_never_above_the_separate_tuned_peaks_combined(
) {
    let c = light();
    let r = gustlat::compute_round_clock(&c, true).unwrap();
    assert!(r.rows.is_empty());
    // B, C, D of the one condition, nacelle force, wing root shear and bending
    assert_eq!(r.round_clock.len(), 9);
    let v = alder_core::gust25::compute(&c).unwrap();
    let lat = cached();
    for m in &r.round_clock {
        assert!(m.combined >= m.vertical * (1.0 - 1e-12), "{}", m.quantity);
        assert!(m.combined >= m.lateral * (1.0 - 1e-12));
        assert!(m.combined <= m.vertical + m.lateral);
        assert!((-180.0..=180.0).contains(&m.angle_deg));
        // The vertical peak at this H cannot exceed the separately tuned vertical peak of `alder gust`
        // (same model, tuned over H), nor the lateral one the tuned lateral peak.
        let vname = match m.quantity {
            "wing_root_shear" => "root_shear",
            "nacelle_force" => "nacelle_force_z",
            _ => "root_bending",
        };
        let lname = if m.quantity == "nacelle_force" {
            "nacelle_force_y"
        } else {
            m.quantity
        };
        let tuned_v = v
            .dynamic
            .iter()
            .find(|d| d.condition == m.condition && d.label == m.label)
            .and_then(|d| d.channels.iter().find(|ch| ch.flexible.name == vname))
            .map(|ch| ch.flexible.peak());
        if let Some(tv) = tuned_v {
            assert!(
                m.vertical <= tv * 1.001,
                "{} {} vs {tv}",
                m.quantity,
                m.vertical
            );
        }
        let tuned_l = lat
            .rows
            .iter()
            .find(|d| d.condition == m.condition && d.label == m.label)
            .and_then(|d| d.channels.iter().find(|ch| ch.result.name == lname))
            .map(|ch| ch.result.peak())
            .unwrap();
        assert!(
            m.lateral <= tuned_l * 1.001,
            "{} {} vs {tuned_l}",
            m.quantity,
            m.lateral
        );
    }
    let j: serde_json::Value = serde_json::from_str(&gustlat::to_json(&r)).unwrap();
    assert_eq!(j["round_clock"].as_array().unwrap().len(), 9);
}

#[test]
fn antisymmetric_lift_factor_is_the_lifting_line_ratio() {
    use alder_core::gustdyn::Planform;
    // unswept: (A + 2) / (A + 4) of NACA TN 1581 eq. 6 and 27
    let p = Planform {
        area_m2: 10.0,
        span_m: 8.0,
        taper: 1.0,
    };
    let f = gustlat::antisymmetric_lift_factor(&p, 0.0);
    assert!((f - 8.4 / 10.4).abs() < 1e-12, "{f}");
    // sweep lowers cos L and brings the two slopes closer
    assert!(gustlat::antisymmetric_lift_factor(&p, 0.6) > f);
}

#[test]
fn a_stabilising_body_yaw_moment_is_applied_and_a_moment_without_side_force_warns() {
    // body_cn_beta below zero puts the body side force aft of the CG; it used to be clamped to the CG
    let yaw = |cn: f64| {
        let mut c = light();
        c.directional.as_mut().unwrap().body_cn_beta_per_rad = Some(cn);
        let r = gustlat::compute_quasi_steady(&c).unwrap();
        let row = r.rows.iter().find(|w| w.label == "C").unwrap();
        row.channels
            .iter()
            .find(|ch| ch.result.name == "yaw_accel")
            .unwrap()
            .result
            .peak()
    };
    let (aft, at_cg) = (yaw(-0.05), yaw(0.0));
    assert!(aft > 1.02 * at_cg, "{aft} {at_cg}");

    let mut c = light();
    c.directional.as_mut().unwrap().body_side_force_per_rad = None;
    let r = gustlat::compute_quasi_steady(&c).unwrap();
    assert!(r
        .issues
        .iter()
        .any(|i| i.path == "directional.body_cn_beta_per_rad" && !i.action.is_empty()));
}
