use alder_core::contract::{validate, Contract, Severity, SurfaceKind};
use alder_core::gust25;

fn pitch() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25_pitch.toml"))
            .unwrap();
    // one loading condition keeps the run short
    for it in c.mass.items.iter_mut() {
        it.variable = false;
    }
    c
}

#[test]
fn pitch_and_tail_add_three_channels_and_change_the_load_factor() {
    let with = gust25::compute(&pitch()).unwrap();
    let mut c = pitch();
    c.longitudinal = None;
    let without = gust25::compute(&c).unwrap();
    assert_eq!(with.dynamic.len(), 3);
    for (a, b) in with.dynamic.iter().zip(without.dynamic.iter()) {
        let names: Vec<&str> = a.channels.iter().map(|ch| ch.flexible.name).collect();
        assert_eq!(
            names,
            [
                "n_cg",
                "nacelle_force_z",
                "root_shear",
                "root_bending",
                "pitch_accel",
                "tail_load",
                "tail_bending"
            ]
        );
        assert_eq!(b.channels.len(), 4);
        let (na, nb) = (a.channels[0].flexible.peak(), b.channels[0].flexible.peak());
        assert!(
            na > 0.0 && nb > 0.0 && (na - nb).abs() > 1e-3 * nb,
            "{na} {nb}"
        );
        // the tail load is a fraction of the wing root shear of the whole airplane, not larger than it
        let tail = a.channels[5].flexible.peak();
        assert!(tail > 0.0 && tail < 2.0 * a.channels[2].flexible.peak());
    }
}

#[test]
fn a_cg_behind_the_neutral_point_skips_the_pitch_coupling_with_an_error_and_an_action() {
    let mut c = pitch();
    for it in c.mass.items.iter_mut() {
        it.position_m[0] += 4.0;
    }
    let r = gust25::compute(&c).unwrap();
    assert!(r.issues.iter().any(|i| i.path == "longitudinal"
        && i.message.contains("statically unstable")
        && !i.action.is_empty()));
    assert!(r.dynamic.iter().all(|d| d.channels.len() == 4));
}

#[test]
fn longitudinal_without_a_horizontal_tail_is_a_validation_error() {
    let mut c = pitch();
    c.surfaces.retain(|s| s.kind != SurfaceKind::Htail);
    assert!(validate(&c)
        .iter()
        .any(|i| i.severity == Severity::Error && i.path == "longitudinal"));
}

#[test]
fn fuselage_normal_force_changes_the_pitch_response_and_must_come_with_its_position() {
    let base = pitch();
    assert!(base
        .longitudinal
        .as_ref()
        .unwrap()
        .fuselage_normal_force_slope_per_rad
        .is_some());
    let mut c = base.clone();
    c.longitudinal
        .as_mut()
        .unwrap()
        .fuselage_normal_force_slope_per_rad = None;
    c.longitudinal.as_mut().unwrap().fuselage_ac_x_m = None;
    let with = gust25::compute(&base).unwrap();
    let without = gust25::compute(&c).unwrap();
    let peak = |r: &gust25::GustResult| {
        r.dynamic[0]
            .channels
            .iter()
            .find(|ch| ch.flexible.name == "pitch_accel")
            .unwrap()
            .flexible
            .peak()
    };
    let (a, b) = (peak(&with), peak(&without));
    assert!(a > 0.0 && b > 0.0 && (a - b).abs() > 1e-3 * b, "{a} {b}");
    // only one of the two fields: a validation error naming the fix
    c.longitudinal.as_mut().unwrap().fuselage_ac_x_m = Some(1.0);
    assert!(validate(&c).iter().any(|i| i.severity == Severity::Error
        && i.path == "longitudinal.fuselage_ac_x_m"
        && !i.action.is_empty()));
}
