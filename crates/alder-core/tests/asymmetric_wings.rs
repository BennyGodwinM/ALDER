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

#[test]
fn each_side_has_the_breakdown_of_its_own_root_loads() {
    let w = loads(&with_pod(3.5));
    for k in &w.cases {
        for ((label, stations), parts) in k.sides().zip(k.side_components()) {
            let sum =
                |f: fn(&wing::Resultant) -> f64| -> f64 { parts.iter().map(|p| f(&p.root)).sum() };
            let root = &stations[0];
            for (a, b) in [
                (sum(|r| r.shear_n), root.shear_n),
                (sum(|r| r.mx_nm), root.mx_nm),
                (sum(|r| r.my_nm), root.my_nm),
            ] {
                assert!((a - b).abs() < 1e-6 * b.abs().max(1.0), "{label}: {a} {b}");
            }
        }
    }
    // The pod is on the right wing, so only that side lists it.
    let k = w.cases.iter().find(|k| k.sides().count() == 2).unwrap();
    let has_pod = |i: usize| {
        k.side_components()
            .nth(i)
            .unwrap()
            .iter()
            .any(|p| p.name == "inertia: pod")
    };
    assert!(has_pod(0) && !has_pod(1));
}
