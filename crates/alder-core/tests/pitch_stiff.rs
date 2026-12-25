//! A pitch inertia in the wrong unit must not crash the tail loads or fill them with overflow.

use alder_core::contract::Contract;
use alder_core::{pitch, tail, vn, wing};

#[test]
fn a_tiny_pitch_inertia_is_refused_not_integrated() {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25_pitch.toml"))
            .unwrap();
    c.pitch_control = Some(
        toml::from_str(
            "max_deflection_deg = 25.0\ncm_delta_per_rad = 1.2\ncm_alpha_per_rad = -0.8\ncm_q_per_rad = -12.0\n",
        )
        .unwrap(),
    );
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    assert!(pitch::compute(&c, &v, &w).is_ok());
    for iyy in [7.8, 1e-9] {
        c.longitudinal.as_mut().unwrap().iyy_kgm2 = Some(iyy);
        let e = pitch::compute(&c, &v, &w).unwrap_err();
        assert!(e.iter().any(|i| i.path == "longitudinal.iyy_kgm2"), "{e:?}");
        let t = tail::compute(&c, &v, &w).unwrap();
        assert!(t.cases.iter().all(|k| k.total_n.abs() < 1e7));
    }
}
