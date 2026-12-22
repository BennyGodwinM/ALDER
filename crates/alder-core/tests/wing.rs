use alder_core::contract::{Contract, SectionalDistribution};
use alder_core::vn;
use alder_core::wing::{compute, naca4_cm_ac};
use std::f64::consts::PI;

const EXAMPLE: &str = include_str!("../../../examples/light_twin_far23.toml");

/// A clean rectangular, unswept wing with the mass reduced to a single centreline item, so that
/// closed-form results apply: no inertia relief, no tail, zero section moment.
fn clean() -> Contract {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    for s in c.surfaces.iter_mut() {
        if s.name == "wing" {
            s.taper = 1.0;
            s.sweep_le_deg = 0.0;
            s.dihedral_deg = 0.0;
            s.cm_ac = Some(0.0);
            s.elastic_axis_frac = Some(0.25);
        }
    }
    c.surfaces.retain(|s| s.name == "wing");
    c.mass.items.retain(|i| i.name == "payload");
    c.mass.items[0].variable = false;
    c.mass.items[0].mass_kg = 2000.0;
    c.mass.items[0].position_m = [0.25 * 17.0 / 12.0, 0.0, 0.0];
    c.mass.conditions.clear();
    c
}

fn full_load_case(c: &Contract, point: &str) -> alder_core::wing::WingCase {
    let v = vn::compute(c).unwrap();
    let w = compute(c, &v).unwrap();
    w.cases.into_iter().find(|k| k.point == point).unwrap()
}

#[test]
fn schrenk_on_rectangular_wing_matches_closed_form() {
    let c = clean();
    let k = full_load_case(&c, "A");
    let (s, b) = (6.0, 12.0);
    let semi = k.wing_lift_n / 2.0;
    assert!((k.root.shear_n - semi).abs() < 1e-6 * semi);
    // Centroid of half the load: mean of rectangular (s/2) and elliptic (4s/3pi) distributions.
    let centroid = 0.5 * (s / 2.0) + 0.5 * (4.0 * s / (3.0 * PI));
    assert!(
        (k.root.mx_nm - semi * centroid).abs() < 2e-4 * semi * centroid,
        "{}",
        k.root.mx_nm
    );
    assert!(b > 0.0);
    // Lift at the quarter chord on an elastic axis at the quarter chord, cm 0: no torque.
    assert!(k.root.torsion_nm.abs() < 1e-3 * k.root.mx_nm);
}

#[test]
fn elliptic_distribution_gives_the_textbook_root_bending_moment() {
    let mut c = clean();
    let n = 401;
    let eta: Vec<f64> = (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
    let cl: Vec<f64> = eta.iter().map(|e| (1.0 - e * e).max(0.0).sqrt()).collect();
    c.aero
        .as_mut()
        .unwrap()
        .sectional
        .push(SectionalDistribution {
            surface: "wing".into(),
            source: "analytic ellipse".into(),
            at_cl: 1.0,
            eta,
            cl_c_over_cref: cl,
            cm_c4: vec![],
        });
    let k = full_load_case(&c, "A");
    // Half-wing load L/2 with centroid 4s/(3 pi): M = L b / (3 pi).
    let expect = k.wing_lift_n * 12.0 / (3.0 * PI);
    assert!(
        (k.root.mx_nm - expect).abs() < 1e-3 * expect,
        "{} vs {expect}",
        k.root.mx_nm
    );
}

#[test]
fn engine_inertia_relieves_root_loads_exactly_by_n_m_g() {
    let c = Contract::from_toml_str(EXAMPLE).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = compute(&c, &v).unwrap();
    for k in &w.cases {
        let engine = k
            .components
            .iter()
            .find(|x| x.name == "inertia: engine right")
            .unwrap();
        assert!(
            (engine.root.shear_n + k.n * 190.0 * 9.80665).abs() < 1e-6,
            "{}",
            k.label
        );
        assert!((engine.root.mx_nm + k.n * 190.0 * 9.80665 * 2.2).abs() < 1e-6);
        // Components add up to the total.
        let sum: f64 = k.components.iter().map(|x| x.root.shear_n).sum();
        assert!((sum - k.root.shear_n).abs() < 1e-6 * sum.abs().max(1.0));
        let sum_t: f64 = k.components.iter().map(|x| x.root.torsion_nm).sum();
        assert!((sum_t - k.root.torsion_nm).abs() < 1e-6 * sum_t.abs().max(1.0));
    }
}

#[test]
fn wing_plus_tail_carry_the_whole_load_factor_times_weight() {
    let c = Contract::from_toml_str(EXAMPLE).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = compute(&c, &v).unwrap();
    for k in &w.cases {
        let nw = k.n * k.mass_kg * 9.80665;
        assert!(
            (k.wing_lift_n + k.tail_load_n - nw).abs() < 1e-6 * nw.abs().max(1.0),
            "{}",
            k.label
        );
    }
}

#[test]
fn tip_loads_vanish() {
    let c = Contract::from_toml_str(EXAMPLE).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = compute(&c, &v).unwrap();
    for k in &w.cases {
        let t = k.stations.last().unwrap();
        assert!(t.shear_n.abs() < 1e-9 && t.mx_nm.abs() < 1e-9 && t.my_nm.abs() < 1e-9);
    }
}

#[test]
fn naca4_thin_airfoil_estimates() {
    assert_eq!(naca4_cm_ac("NACA 0012"), Some(0.0));
    let cm = naca4_cm_ac("NACA 2412").unwrap();
    assert!((cm + 0.0531).abs() < 1e-3, "{cm}");
    // 4412 has twice the camber, so twice the moment.
    assert!((naca4_cm_ac("NACA 4412").unwrap() - 2.0 * cm).abs() < 1e-4);
    assert_eq!(naca4_cm_ac("GOE 417"), None);
}

#[test]
fn example_critical_cases_are_physically_sensible() {
    let c = Contract::from_toml_str(EXAMPLE).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = compute(&c, &v).unwrap();
    let max_b = w
        .extremes
        .iter()
        .find(|e| e.quantity.starts_with("max bending"))
        .unwrap();
    // Positive bending is governed by a high-n case, negative by a negative-n case.
    assert!(max_b.value > 0.0);
    let min_b = w
        .extremes
        .iter()
        .find(|e| e.quantity.starts_with("min bending"))
        .unwrap();
    assert!(min_b.value < 0.0);
    // Cm nose-down plus forward engine weight: the worst torsion is nose-down.
    let min_t = w
        .extremes
        .iter()
        .find(|e| e.quantity.starts_with("min torsion"))
        .unwrap();
    assert!(min_t.value < 0.0);
}

#[test]
fn far25_wing_loads_follow_the_vn_cases_and_warn_about_gust() {
    let c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = compute(&c, &v).unwrap();
    assert!(!w.cases.is_empty());
    assert!(w.issues.iter().any(|i| i.path == "aircraft.cert_basis"));
    // Vertical equilibrium at the root: at positive n the root shear is upward and positive.
    let a = w.cases.iter().find(|k| k.point == "A").unwrap();
    assert!(a.root.shear_n > 0.0 && a.root.mx_nm > 0.0);
}

#[test]
fn symmetric_masses_give_equal_left_and_right_roots() {
    let c = Contract::from_toml_str(EXAMPLE).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = compute(&c, &v).unwrap();
    for k in &w.cases {
        assert!(
            (k.root.shear_n - k.root_left.shear_n).abs() < 1e-6 * k.root.shear_n.abs().max(1.0)
        );
        assert!((k.root.mx_nm - k.root_left.mx_nm).abs() < 1e-6 * k.root.mx_nm.abs().max(1.0));
    }
}

#[test]
fn a_one_sided_mass_relieves_only_its_own_wing_by_n_m_g() {
    use alder_core::contract::{MassGroup, MassItem};
    let mut c = clean();
    let base = {
        let v = vn::compute(&c).unwrap();
        compute(&c, &v).unwrap()
    };
    c.mass.items.push(MassItem {
        name: "right tip tank".into(),
        group: MassGroup::Equipment,
        mass_kg: 100.0,
        position_m: [0.35, 2.0, 0.0],
        inertia_kgm2: None,
        variable: false,
        spanwise: None,
        lengthwise: None,
        burn_order: None,
    });
    let v = vn::compute(&c).unwrap();
    let w = compute(&c, &v).unwrap();
    let (b, a) = (&base.cases[0], &w.cases[0]);
    // Total mass grows, so lift grows with it; compare the two sides of the same case instead.
    // The left wing carries the lift only; the right wing also carries the tank inertia, n m g down.
    let diff = a.root_left.shear_n - a.root.shear_n;
    assert!(
        (diff - a.n * 100.0 * 9.80665).abs() < 1e-6 * diff.abs(),
        "{diff}"
    );
    assert!(a.root.mx_nm < a.root_left.mx_nm);
    let _ = b;
}
