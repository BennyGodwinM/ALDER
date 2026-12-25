//! Point masses that differ between the wings: the critical loads and the margins of safety take the
//! worse side, so mirroring the airplane changes nothing.

use alder_core::contract::Contract;
use alder_core::{vn, wing, wingbox};

/// The wing box example with a pod on one wing.
fn with_pod(y: f64) -> Contract {
    let mut c = Contract::from_toml_str(include_str!("../../../examples/light_twin_wing_box.toml"))
        .unwrap();
    let mut pod = c.mass.items[0].clone();
    pod.name = "pod".into();
    pod.spanwise = None;
    pod.mass_kg = 60.0;
    pod.position_m = [0.4, y, 0.0];
    c.mass.items.push(pod);
    c
}

fn loads(c: &Contract) -> wing::WingLoads {
    wing::compute(c, &vn::compute(c).unwrap()).unwrap()
}

#[test]
fn critical_root_loads_and_envelopes_mirror() {
    let (r, l) = (loads(&with_pod(3.5)), loads(&with_pod(-3.5)));
    for (a, b) in r.extremes.iter().zip(&l.extremes) {
        assert!(
            (a.value - b.value).abs() < 1e-6 * a.value.abs().max(1.0),
            "{}: {} and {}",
            a.quantity,
            a.value,
            b.value
        );
    }
    let top = |w: &wing::WingLoads| w.envelope_max[0].bending_nm;
    assert!((top(&r) - top(&l)).abs() < 1e-6 * top(&r));
    // The pod relieves its own wing, so the other one sets the maximum.
    let bending = r
        .extremes
        .iter()
        .find(|e| e.quantity.starts_with("max bending"))
        .unwrap();
    assert!(bending.case.ends_with("(left wing)"), "{}", bending.case);
}

#[test]
fn box_margins_mirror() {
    let margin = |c: &Contract| {
        let r = wingbox::compute(c, &loads(c)).unwrap();
        r.sections
            .iter()
            .flat_map(|s| s.checks.iter().map(|k| k.margin))
            .fold(f64::INFINITY, f64::min)
    };
    let (r, l) = (margin(&with_pod(3.5)), margin(&with_pod(-3.5)));
    assert!((r - l).abs() < 1e-9, "{r} and {l}");
}

#[test]
fn symmetric_airplanes_have_one_side() {
    let mut c = with_pod(3.5);
    let mut other = c.mass.items.last().unwrap().clone();
    other.position_m[1] = -3.5;
    c.mass.items.push(other);
    assert!(loads(&c).cases.iter().all(|k| k.sides().count() == 1));
}
