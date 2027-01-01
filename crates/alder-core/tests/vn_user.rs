use alder_core::contract::Contract;
use alder_core::vn_user::{compute, UserLimits};

fn none_basis() -> Contract {
    let s = include_str!("../../../examples/light_twin_far23.toml")
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"");
    Contract::from_toml_str(&s).unwrap()
}

fn lim() -> UserLimits {
    UserLimits {
        n_pos: 6.5,
        n_neg: -3.0,
        n_vd_neg: 0.0,
        ude_vc_fps: Some(40.0),
        ude_vd_fps: None,
        ude_vg_fps: None,
    }
}

#[test]
fn user_limits_set_the_envelope_and_are_labelled_user_defined() {
    let r = compute(&none_basis(), &lim()).unwrap();
    assert_eq!(r.part, "user");
    assert_eq!((r.n_pos, r.n_neg), (6.5, -3.0));
    let d = &r.diagrams[0];
    let a = d.points.iter().find(|p| p.label == "A").unwrap();
    // VA = Vs1 sqrt(6.5), Vs1 from CL max and W/S = 2000 g / 17.
    let vs1 = (2.0 * 2000.0 * 9.80665 / 17.0 / (1.225 * 1.5_f64)).sqrt();
    assert!((a.v_eas_ms - vs1 * 6.5_f64.sqrt()).abs() < 1e-9 && a.n == 6.5);
    assert!(d.points.iter().all(|p| p.clause == "user-defined"));
    assert!(r.clause_set.contains("no regulation applied"));
    assert!(r.issues.iter().any(|i| i.path == "aircraft.cert_basis"));
}

#[test]
fn gust_points_only_where_requested() {
    let r = compute(&none_basis(), &lim()).unwrap();
    let labels: Vec<&str> = r.diagrams[0]
        .points
        .iter()
        .map(|p| p.label.as_str())
        .collect();
    assert!(labels.contains(&"C+") && labels.contains(&"C-") && !labels.contains(&"D+"));
}

#[test]
fn bad_limits_are_errors_with_an_action() {
    let mut l = lim();
    l.n_neg = 1.0;
    let e = compute(&none_basis(), &l).unwrap_err();
    assert!(e[0].path == "n_neg" && !e[0].action.is_empty());
    let mut l = lim();
    l.n_pos = 0.5;
    assert!(compute(&none_basis(), &l).is_err());
}

#[test]
fn wing_loads_run_on_a_user_envelope() {
    let c = none_basis();
    let v = compute(&c, &lim()).unwrap();
    let w = alder_core::wing::compute(&c, &v).unwrap();
    let a = w
        .cases
        .iter()
        .find(|k| k.point == "A" && k.condition == "full load")
        .unwrap();
    assert!(a.root.shear_n > 0.0 && a.n == 6.5);
}

#[test]
fn a_regulation_only_analysis_of_a_none_basis_says_so_in_words() {
    let e = alder_core::vn::compute(&none_basis()).unwrap_err();
    assert!(e[0].message.contains("cert_basis \"none\""), "{e:?}");
    assert!(!e[0].message.contains("None"), "{e:?}");
}
