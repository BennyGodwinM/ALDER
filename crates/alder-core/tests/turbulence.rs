use alder_core::contract::Contract;
use alder_core::turbulence;

fn flexible() -> Contract {
    Contract::from_toml_str(include_str!(
        "../../../examples/transport_far25_flexible.toml"
    ))
    .unwrap()
}

#[test]
fn flexible_example_gives_turbulence_rows_with_u_sigma_by_speed_point() {
    let r = turbulence::compute(&flexible(), false, true).unwrap();
    // 4 conditions x B, C, CD, D, with load factor, nacelle force, root shear and root bending.
    assert_eq!(r.rows.len(), 16);
    for w in &r.rows {
        assert_eq!(w.channels.len(), 4);
        for ch in &w.channels {
            // U_sigma = U_sigma_ref(h) Fg x speed factor, (b)(3): 90 fps at sea level.
            let alt_ft = ch.altitude_m / 0.3048;
            let want = (90.0 - 11.0 * alt_ft.clamp(0.0, 24_000.0) / 24_000.0)
                * ch.fg
                * match w.label.as_str() {
                    "D" => 0.5,
                    "CD" => 0.75,
                    _ => 1.0,
                };
            assert!((ch.u_sigma_fps - want).abs() < 1e-9, "{}", w.label);
            assert!(ch.a_bar > 0.0);
            assert!((ch.limit_increment - ch.u_sigma_fps * ch.a_bar).abs() < 1e-9);
            assert!(ch.a_bar / ch.rigid_a_bar > 0.5 && ch.a_bar / ch.rigid_a_bar < 2.0);
        }
        assert!(w.discrete_limit_increment.iter().all(|d| d.is_none()));
    }
    assert!(r
        .issues
        .iter()
        .any(|i| i.path == "turbulence" && i.message.contains("not a 25.341(b)")));
}

#[test]
fn discrete_comparison_fills_the_b_c_d_points_only() {
    let r = turbulence::compute(&flexible(), true, true).unwrap();
    for w in &r.rows {
        let has = w.discrete_limit_increment.iter().all(|d| d.is_some());
        assert_eq!(has, w.label != "CD", "{}", w.label);
    }
}

#[test]
fn a_rigid_contract_without_modes_still_gives_the_load_factor() {
    let c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let r = turbulence::compute(&c, false, true).unwrap();
    assert_eq!(r.rows.len(), 16);
    // No spanwise wing items: load factor and nacelle force only, and a warning says so.
    assert!(r.rows.iter().all(|w| w.channels.len() == 2));
    assert!(r.issues.iter().any(|i| i.path == "mass.items"));
    assert!(r.rows.iter().all(|w| w.source.contains("rigid")));
}
