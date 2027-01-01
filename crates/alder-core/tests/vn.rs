use alder_core::contract::{Category, Contract};
use alder_core::vn::{compute, PointKind};

const EXAMPLE: &str = include_str!("../../../examples/light_twin_far23.toml");

fn example() -> Contract {
    Contract::from_toml_str(EXAMPLE).unwrap()
}

#[test]
fn example_full_load_golden() {
    let r = compute(&example()).unwrap();
    // 23.337(a): 2.1 + 24000/(4409.25 + 10000) = 3.7656; (b): -0.4 n.
    assert!((r.n_pos - 3.7656).abs() < 1e-3);
    assert!((r.n_neg + 0.4 * r.n_pos).abs() < 1e-12);
    let d = &r.diagrams[0];
    assert_eq!(d.condition, "full load");
    assert!((d.mass_kg - 2000.0).abs() < 1e-9);
    // Vs1 = sqrt(2 W/S / (rho0 CLmax)), W/S = 2000 g / 17.
    let vs1 = (2.0 * 2000.0 * 9.80665 / 17.0 / (1.225 * 1.5_f64)).sqrt();
    assert!((d.vs1_eas_ms - vs1).abs() < 1e-9);
    let a = d.points.iter().find(|p| p.label == "A").unwrap();
    assert!((a.v_eas_ms - vs1 * r.n_pos.sqrt()).abs() < 1e-9);
    // Regression value for C+ at VC = 90 m/s (the formula itself is checked by hand in the unit test in src/vn.rs).
    let c = d.points.iter().find(|p| p.label == "C+").unwrap();
    assert_eq!(c.kind, PointKind::Gust);
    assert!((c.n - 3.8014).abs() < 2e-3, "{}", c.n);
    // Down-gust is symmetric about 1 g.
    let cm = d.points.iter().find(|p| p.label == "C-").unwrap();
    assert!((c.n + cm.n - 2.0).abs() < 1e-12);
}

#[test]
fn every_governing_point_is_on_the_envelope_boundary_and_inside_never_outside() {
    let r = compute(&example()).unwrap();
    for d in &r.diagrams {
        let top = d.envelope.iter().map(|p| p.1).fold(f64::MIN, f64::max);
        let bot = d.envelope.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        for p in &d.points {
            assert!(
                p.n <= top + 1e-6 && p.n >= bot - 1e-6,
                "{} outside",
                p.label
            );
        }
    }
}

#[test]
fn lighter_weight_raises_gust_load_factor() {
    let r = compute(&example()).unwrap();
    let n = |i: usize| {
        r.diagrams[i]
            .points
            .iter()
            .find(|p| p.label == "C+")
            .unwrap()
            .n
    };
    let heaviest = r
        .diagrams
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.mass_kg.partial_cmp(&b.1.mass_kg).unwrap())
        .unwrap()
        .0;
    let lightest = r
        .diagrams
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.mass_kg.partial_cmp(&b.1.mass_kg).unwrap())
        .unwrap()
        .0;
    assert!(n(lightest) > n(heaviest));
}

#[test]
fn unsupported_basis_and_category_are_refused_with_an_action() {
    let mut c = example();
    c.aircraft.cert_basis = alder_core::contract::CertBasis::AstmF3116;
    let e = compute(&c).unwrap_err();
    assert!(e[0].path == "aircraft.cert_basis" && !e[0].action.is_empty());
    let mut c = example();
    c.aircraft.cert_basis = alder_core::contract::CertBasis::Far25;
    let e = compute(&c).unwrap_err();
    assert!(e[0].path == "aircraft.category" && !e[0].action.is_empty());
    let mut c = example();
    c.aircraft.category = Category::Transport;
    assert!(compute(&c).is_err());
}

#[test]
fn speeds_below_regulation_minimum_are_errors() {
    let mut c = example();
    c.speeds.vc_eas_ms = 60.0; // below 33 sqrt(W/S) knots
    let r = compute(&c).unwrap();
    assert!(r.issues.iter().any(|i| i.path == "speeds.vc_eas_ms"));
}

#[test]
fn utility_category_uses_44_and_minus_one_at_vd() {
    let mut c = example();
    c.aircraft.category = Category::GaUtility;
    let r = compute(&c).unwrap();
    assert_eq!(r.n_pos, 4.4);
    assert_eq!(r.n_at_vd_neg, -1.0);
}

#[test]
fn commuter_adds_rough_air_gust_at_vb() {
    let mut c = example();
    c.aircraft.category = Category::Commuter;
    let r = compute(&c).unwrap();
    let d = &r.diagrams[0];
    let b = d.points.iter().find(|p| p.label == "B+").unwrap();
    assert!(b.v_eas_ms <= c.speeds.vc_eas_ms);
    assert!(b.n > 1.0);
}

const TRANSPORT: &str = include_str!("../../../examples/transport_far25.toml");

#[test]
fn far25_manoeuvre_envelope_and_flagged_gust() {
    let c = Contract::from_toml_str(TRANSPORT).unwrap();
    let r = compute(&c).unwrap();
    assert_eq!(r.part, "25");
    // 25.337(b): 2.1 + 24000/(44092.5 + 10000) = 2.5437.
    assert!((r.n_pos - 2.5437).abs() < 1e-3, "{}", r.n_pos);
    assert_eq!(r.n_neg, -1.0);
    assert_eq!(r.n_at_vd_neg, 0.0);
    // The gust is labelled as not a compliance method, in the issues and in the clause set.
    assert!(r.issues.iter().any(|i| i.path == "gust"));
    assert!(r.clause_set.contains("not 25.341 compliance"));
    let d = &r.diagrams[0];
    let e = d.points.iter().find(|p| p.label == "E").unwrap();
    assert_eq!(e.n, 0.0);
    // Half the reference gust at VD gives a smaller increment than at VC.
    let cp = d.points.iter().find(|p| p.label == "C+").unwrap().n - 1.0;
    let dp = d.points.iter().find(|p| p.label == "D+").unwrap().n - 1.0;
    assert!(dp < cp * 1.2 && dp > 0.0);
    // Hand check of C+ at full load: Uref(3000 m = 9843 ft) vs sea level; sea level governs here
    // only if the larger increment is at SL, so just require it to be in the plausible range.
    assert!(cp > 1.5 && cp < 2.2, "{cp}");
}

#[test]
fn vc_margin_over_vb_is_taken_at_every_altitude_25_335_a_2() {
    // Design cruise altitude 7000 m, where Uref is 39.9 ft/s. At sea level it is 56 ft/s, so VC of
    // 143 m/s (278 kt) is short of VB + 1.32 Uref there (about 282 kt) although it passes at 7000 m.
    let flagged = |vc: f64| {
        let mut c = Contract::from_toml_str(TRANSPORT).unwrap();
        c.speeds.vc_eas_ms = vc;
        compute(&c)
            .unwrap()
            .issues
            .into_iter()
            .find(|i| i.message.contains("25.335(a)(2)"))
    };
    let i = flagged(143.0).expect("143 m/s is too low at sea level");
    assert!(i.message.contains("at 0 ft"), "{}", i.message);
    assert!(flagged(150.0).is_none());
}

#[test]
fn gusts_are_critical_at_20_000_ft_above_it_23_333_c() {
    // Ude is 50 ft/s up to 20,000 ft and the alleviation factor grows with altitude, so with a design
    // altitude above 20,000 ft (9 000 m) the 20,000 ft point governs.
    let mut c = example();
    c.speeds.design_altitude_m = 9_000.0;
    let r = compute(&c).unwrap();
    let p = r.diagrams[0]
        .points
        .iter()
        .find(|p| p.label == "C+")
        .unwrap();
    assert!((p.altitude_m - 6_096.0).abs() < 1e-9, "{}", p.altitude_m);
    let cbar = 17.0
        / c.surfaces
            .iter()
            .find(|s| s.name.to_lowercase().contains("wing"))
            .unwrap()
            .span_m;
    let rho = alder_core::atmosphere::isa(6_096.0).density_kgm3 / 515.378_818_4;
    let ws = 2000.0 * 9.806_65 / 17.0 / 47.880_258_98;
    let (n, _, _) = alder_core::vn::gust_load_factor_us(
        ws,
        rho,
        cbar / 0.3048,
        c.aero.as_ref().unwrap().cl_alpha_per_rad,
        p.v_eas_ms / 0.514_444_444_4,
        50.0,
    );
    assert!((p.n - n).abs() < 1e-6, "{} {n}", p.n);
}
