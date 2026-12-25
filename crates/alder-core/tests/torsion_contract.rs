//! Mode twist through the whole contract path: what is computed, and what is held back when the data for
//! the wing root torque are missing or contradict each other. SYNTHETIC modes.

use alder_core::contract::Contract;
use alder_core::gust25::{compute, GustResult};

/// The flexible transport example with a first wing bending mode and a torsion mode of generalised mass
/// `torsion_mass`; `gyradius` is given to every spanwise wing item.
fn run(twist: bool, torsion_mass: f64, gyradius: Option<f64>) -> GustResult {
    let path = format!(
        "{}/../../examples/transport_far25_flexible.toml",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut c = Contract::from_toml_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    // one loading condition and one altitude keep the run short
    c.speeds.design_altitude_m = 0.0;
    c.speeds.max_operating_altitude_m = Some(0.0);
    for it in &mut c.mass.items {
        it.variable = false;
        if let Some(s) = &mut it.spanwise {
            s.pitch_radius_of_gyration_frac = gyradius;
        }
    }
    let modes = &mut c.flexible[0].modes;
    modes.truncate(1);
    let mut torsion = modes[0].clone();
    torsion.name = "torsion".into();
    torsion.frequency_hz = 30.0;
    torsion.generalised_mass_kg = torsion_mass;
    torsion.phi = vec![0.0; torsion.eta.len()];
    if twist {
        torsion.twist_rad_per_m = torsion.eta.iter().map(|e| 0.3 * e).collect();
        modes.push(torsion);
    }
    compute(&c).unwrap()
}

fn has(r: &GustResult, quantity: &str) -> bool {
    r.dynamic
        .iter()
        .any(|d| d.channels.iter().any(|c| c.flexible.name == quantity))
}

fn said(r: &GustResult, what: &str) -> bool {
    r.issues.iter().any(|i| i.message.contains(what))
}

#[test]
fn the_torque_needs_twist_and_consistent_wing_inertia() {
    let plain = run(false, 3000.0, None);
    assert!(has(&plain, "root_bending") && !has(&plain, "root_torsion"));
    assert!(!said(&plain, "torque"));

    // twist, but no radius of gyration: the other loads, no torque, and the reason
    let missing = run(true, 3000.0, None);
    assert!(has(&missing, "root_bending") && !has(&missing, "root_torsion"));
    assert!(said(&missing, "no pitch_radius_of_gyration_frac"));

    let given = run(true, 3000.0, Some(0.25));
    assert!(has(&given, "root_torsion"), "{:?}", given.issues);

    // a torsion mode far lighter than the wing it twists
    let light = run(true, 1.0, Some(0.25));
    assert!(!has(&light, "root_torsion"));
    assert!(said(&light, "do not describe the same wing"));
}
