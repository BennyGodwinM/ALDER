//! Tail boxes: hand-calculated spanwise load of one side and the margins of the example.
use alder_core::contract::{validate, Contract, Severity};
use alder_core::tailbox::{box_span, station_load};
use alder_core::{tail, tailbox, vn, wing, wingbox};
use std::f64::consts::PI;

const EXAMPLE: &str = include_str!("../../../examples/light_twin_wing_box.toml");

fn example() -> Contract {
    Contract::from_toml_str(EXAMPLE).unwrap()
}

#[test]
fn schrenk_station_load_matches_hand_values() {
    // Unswept, untapered tail: half-span 2 m, chord 1 m.
    let c = example();
    let mut s = c
        .surfaces
        .iter()
        .find(|s| s.name == "htail")
        .unwrap()
        .clone();
    (s.span_m, s.area_m2, s.taper, s.sweep_le_deg) = (4.0, 4.0, 1.0, 0.0);
    assert_eq!(box_span(&s), 2.0);
    let r = station_load(&s, 1000.0, 0.25, 0.4, 0.0);
    assert!((r.shear_n - 1000.0).abs() < 0.1, "{}", r.shear_n);
    // Centre of Schrenk's load: half of s/2 (chord) plus half of 4 s / (3 pi) (elliptic).
    let arm = 0.5 * (1.0 + 8.0 / (3.0 * PI));
    assert!(
        (r.bending_nm - 1000.0 * arm).abs() < 0.5,
        "{}",
        r.bending_nm
    );
    // Force 0.15 m ahead of the axis: nose-up torque.
    assert!((r.torsion_nm - 150.0).abs() < 0.1, "{}", r.torsion_nm);
    // An aft force twists the other way; the tip carries nothing.
    assert!(station_load(&s, 1000.0, 0.5, 0.4, 0.0).torsion_nm < 0.0);
    assert!(station_load(&s, 1000.0, 0.25, 0.4, 1.0).shear_n.abs() < 1e-9);
    // Sweep: a force on the swept axis twists nothing, and bends by the arm along the axis.
    s.sweep_le_deg = 30.0;
    let w = station_load(&s, 1000.0, 0.4, 0.4, 0.0);
    assert!(w.torsion_nm.abs() < 1e-6, "{}", w.torsion_nm);
    let want = 1000.0 * arm / 30.0f64.to_radians().cos();
    assert!((w.bending_nm - want).abs() < 0.5, "{}", w.bending_nm);
}

#[test]
fn example_tail_boxes_compute_for_both_tails() {
    let c = example();
    let errors: Vec<_> = validate(&c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let t = tail::compute(&c, &v, &w).unwrap();
    let boxes = tailbox::compute_all(&c, &t, w.ultimate_factor).unwrap();
    let names: Vec<&str> = boxes.iter().map(|b| b.surface.as_str()).collect();
    assert_eq!(names, ["htail", "vtail"]);
    for b in &boxes {
        let (sec, k) = b.critical_check().unwrap();
        assert!(
            k.margin >= 0.0,
            "{}: {} {} {}",
            b.surface,
            k.element,
            k.check,
            k.margin
        );
        assert!(sec.min_margin.is_finite() && k.case.contains("(force at 0."));
    }
    // The wing box JSON keeps its shape and gains the tail boxes beside it.
    let wb = wingbox::compute(&c, &w).unwrap();
    let j: serde_json::Value =
        serde_json::from_str(&wingbox::to_json_all(Some(&wb), &boxes, None)).unwrap();
    assert_eq!(j["surface"], "wing");
    assert_eq!(j["tail_boxes"].as_array().unwrap().len(), 2);
    let alone: serde_json::Value =
        serde_json::from_str(&wingbox::to_json_all(Some(&wb), &[], None)).unwrap();
    assert!(alone.get("tail_boxes").is_none());
}

#[test]
fn tail_box_contract_errors() {
    let mut c = example();
    c.tail_boxes[0].surface = "wing".into();
    c.tail_boxes[1].cap_material = "none".into();
    c.tail_boxes[1].cp_chord_fracs = Some(vec![1.5]);
    let out = validate(&c);
    for want in [
        "tail_boxes[0].surface",
        "tail_boxes[1].cap_material",
        "tail_boxes[1].cp_chord_fracs",
    ] {
        assert!(out.iter().any(|i| i.path == want), "{want}: {out:?}");
    }
}
