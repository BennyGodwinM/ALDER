//! The wing loads, the balancing tail load and the fuselage free body must describe one airplane:
//! the lift and the masses act where the pitch balance took them.

use alder_core::contract::{Contract, SpanLoading, Spanwise, SurfaceKind};
use alder_core::{fuselage, vn, wing};

fn swept() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let w = c.surfaces.iter_mut().find(|s| s.kind == SurfaceKind::Wing);
    w.unwrap().sweep_le_deg = 35.0;
    c
}

#[test]
fn a_spanwise_item_keeps_its_centre_of_gravity_on_a_swept_tapered_wing() {
    let mut c = swept();
    let w = c.surfaces[0].clone();
    let item = &mut c.mass.items[0];
    let x = item.position_m[0];
    item.spanwise = Some(Spanwise {
        surface: w.name.clone(),
        eta_start: 0.0,
        eta_end: 0.95,
        pitch_radius_of_gyration_frac: None,
    });
    let name = item.name.clone();
    let loads = wing::compute(&c, &vn::compute(&c).unwrap()).unwrap();
    let x_ref = wing::elastic_axis_x(&w, 0.0);
    let case = &loads.cases[0];
    let part = case
        .components
        .iter()
        .find(|p| p.name == format!("inertia: {name}"))
        .unwrap();
    // My about the root elastic axis of a vertical force at x is -F (x - x_ref).
    let x_cg = x_ref - part.root.my_nm / part.root.shear_n;
    assert!((x_cg - x).abs() < 1e-6, "{x_cg} and {x}");
}

fn worst_end_moment(c: &Contract) -> f64 {
    let v = vn::compute(c).unwrap();
    let w = wing::compute(c, &v).unwrap();
    let t = alder_core::tail::compute(c, &v, &w).ok();
    let f = fuselage::compute(c, &w, t.as_ref()).unwrap();
    f.cases
        .iter()
        .filter(|k| k.plane == "vertical" && !k.label.contains("pitching inertia"))
        .map(|k| k.sections.last().unwrap().bending_nm.abs())
        .fold(0.0, f64::max)
}

#[test]
fn the_fuselage_free_body_closes_with_weissinger_loading() {
    let mut c = swept();
    c.aero.as_mut().unwrap().span_loading = Some(SpanLoading::Weissinger);
    let m = worst_end_moment(&c);
    assert!(m < 1.0, "{m} N m left at the tail end");
}
