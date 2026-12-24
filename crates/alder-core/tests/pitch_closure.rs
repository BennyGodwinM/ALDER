//! The wing loads, the balancing tail load and the fuselage free body must describe one airplane:
//! the lift and the masses act where the pitch balance took them.

use alder_core::contract::{Contract, Spanwise, SurfaceKind};
use alder_core::{vn, wing};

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
