use alder_core::contract::Contract;
use alder_core::{tail, vn, wing};

fn run() -> (Contract, tail::TailLoads) {
    let c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let t = tail::compute(&c, &v, &w).unwrap();
    (c, t)
}

fn case<'a>(t: &'a tail::TailLoads, label: &str) -> &'a tail::TailCase {
    t.cases
        .iter()
        .find(|k| k.label == label && k.surface == "htail")
        .unwrap()
}

#[test]
fn checked_manoeuvre_increments_are_equal_and_opposite() {
    let (_, t) = run();
    let up = case(&t, "full load / nose-up pitch VC");
    let dn = case(&t, "full load / nose-down pitch VC");
    assert!((up.increment_n + dn.increment_n).abs() < 1e-9);
    // Nose-up requires a download increment (23.423(b)); n = 1.0 for nose-up.
    assert!(up.increment_n < 0.0 && (up.n - 1.0).abs() < 1e-12);
}

#[test]
fn increment_matches_hand_formula() {
    let (c, t) = run();
    let k = case(&t, "full load / nose-up pitch VC");
    let v = vn::compute(&c).unwrap();
    let nm = v.n_pos;
    let cond = &alder_core::loading::conditions(&c)[0];
    let (iyy, _) = tail::inertias(&c, cond);
    let vk = k.v_eas_ms / 0.514_444_444;
    let acc = 39.0 * nm / vk * (nm - 1.5);
    // arm from the CG to the tail quarter-chord of the MAC (taper 0.6, span 4, sweep 5 deg, root LE x 5.6).
    let l: f64 = 0.6;
    let cr = 2.0 * 3.6 / (4.0 * (1.0 + l));
    let mac = 2.0 / 3.0 * cr * (1.0 + l + l * l) / (1.0 + l);
    let y = 4.0 / 6.0 * (1.0 + 2.0 * l) / (1.0 + l);
    let x_t = 5.6 + y * 5.0_f64.to_radians().tan() + 0.25 * mac;
    let arm = x_t - cond.cg_m[0];
    assert!((k.increment_n + iyy * acc / arm).abs() < 1e-6 * k.increment_n.abs());
}

#[test]
fn unsymmetrical_split_follows_23_427() {
    let (c, t) = run();
    let nm = vn::compute(&c).unwrap().n_pos;
    let k = case(&t, "full load / up-gust VC");
    let pct = (100.0 - 10.0 * (nm - 1.0)).min(80.0) / 100.0;
    assert!((k.side_opposite_n - k.side_loaded_n * pct).abs() < 1e-9);
}

#[test]
fn vertical_gust_is_symmetric_and_positive_magnitude() {
    let (_, t) = run();
    let r = t
        .cases
        .iter()
        .find(|k| k.label == "full load / right lateral gust VC")
        .unwrap();
    let l = t
        .cases
        .iter()
        .find(|k| k.label == "full load / left lateral gust VC")
        .unwrap();
    assert!(r.total_n > 0.0 && (r.total_n + l.total_n).abs() < 1e-9);
}

#[test]
fn far25_gets_balancing_and_unsymmetrical_cases() {
    let c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let t = tail::compute(&c, &v, &w).unwrap();
    let un: Vec<_> = t.cases.iter().filter(|k| k.clause == "25.427(b)").collect();
    assert!(!un.is_empty());
    for k in un {
        assert!((k.side_opposite_n / k.side_loaded_n - 0.8).abs() < 1e-12);
    }
    assert!(t
        .cases
        .iter()
        .any(|k| k.clause.starts_with("25.331") && k.total_n != 0.0));
    // Vertical tail: preliminary lateral gust with Uref 56 ft/s at VC and half at VD.
    let g: Vec<_> = t
        .cases
        .iter()
        .filter(|k| k.surface == "vtail" && !k.clause.starts_with("25.351"))
        .collect();
    assert!(g.len() >= 4 && g.iter().all(|k| k.clause.contains("preliminary")));
    let vc = g
        .iter()
        .find(|k| k.label.contains("right lateral gust VC"))
        .unwrap();
    let vd = g
        .iter()
        .find(|k| k.label.contains("right lateral gust VD"))
        .unwrap();
    // Load is proportional to Ude V: VD/VC = 0.5 * VD speed / VC speed.
    let want = 0.5 * c.speeds.vd_eas_ms / c.speeds.vc_eas_ms;
    assert!((vd.total_n / vc.total_n - want).abs() < 1e-9);
}

#[test]
fn cert_basis_none_is_refused_with_an_action() {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    c.aircraft.cert_basis = alder_core::contract::CertBasis::None;
    let e = tail::compute(&c, &v, &w).unwrap_err();
    assert!(e[0].path == "aircraft.cert_basis" && !e[0].action.is_empty());
}

#[test]
fn tail_gusts_use_the_critical_altitude_23_425_d_23_443_c() {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    c.speeds.design_altitude_m = 9_000.0;
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let high = tail::compute(&c, &v, &w).unwrap();
    let up = case(&high, "full load / up-gust VC");
    assert!(
        up.clause.contains("gust at 20000 ft"),
        "{clause}",
        clause = up.clause
    );
    let side = high
        .cases
        .iter()
        .find(|k| k.label == "full load / right lateral gust VC")
        .unwrap();
    assert!(side.clause.contains("gust at 20000 ft"));
    // Both exceed the sea-level values.
    let (_, low) = {
        let mut c = c.clone();
        c.speeds.design_altitude_m = 0.0;
        let v = vn::compute(&c).unwrap();
        let w = wing::compute(&c, &v).unwrap();
        (c.clone(), tail::compute(&c, &v, &w).unwrap())
    };
    assert!(up.increment_n > case(&low, "full load / up-gust VC").increment_n);
    let low_side = low
        .cases
        .iter()
        .find(|k| k.label == "full load / right lateral gust VC")
        .unwrap();
    assert!(side.total_n > low_side.total_n);
}

#[test]
fn commuter_tailplane_gets_the_rough_air_gust_at_vb() {
    // 23.425(a)(1) takes the gust velocities of 23.333(c), which for commuters include 66 ft/s at VB
    // (23.333(c)(1)(iii)).
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    c.aircraft.category = alder_core::contract::Category::Commuter;
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let t = tail::compute(&c, &v, &w).unwrap();
    let vb = v.diagrams[0]
        .points
        .iter()
        .find(|p| p.label == "B+")
        .unwrap()
        .v_eas_ms;
    let up = case(&t, "full load / up-gust VB");
    let down = case(&t, "full load / down-gust VB");
    let vc = case(&t, "full load / up-gust VC");
    assert!((up.v_eas_ms - vb).abs() < 1e-9);
    assert!((up.increment_n + down.increment_n).abs() < 1e-9);
    // Same airplane and altitude: the increment goes with Ude V (23.425(d)).
    let ratio = 66.0 * vb / (50.0 * c.speeds.vc_eas_ms);
    assert!((up.increment_n / vc.increment_n - ratio).abs() < 1e-9);
    // Not a commuter category airplane: no VB gust.
    let (_, normal) = run();
    assert!(!normal.cases.iter().any(|k| k.label.ends_with("gust VB")));
}

/// 23.443(c): K is the radius of gyration in yaw, so a given `[directional] izz_kgm2` sets it, and the
/// load follows Kgt = 0.88 mu/(5.3 + mu) with mu proportional to Izz.
#[test]
fn fin_gust_takes_k_from_a_given_yaw_inertia() {
    let example = include_str!("../../../examples/transport_far25_lateral.toml");
    let side = |izz: f64| {
        let mut c = Contract::from_toml_str(example).unwrap();
        // one altitude (sea level), so the same gust is critical for both inertias
        c.speeds.design_altitude_m = 0.0;
        c.directional.as_mut().unwrap().izz_kgm2 = Some(izz);
        let v = vn::compute(&c).unwrap();
        let w = wing::compute(&c, &v).unwrap();
        let t = tail::compute(&c, &v, &w).unwrap();
        t.cases
            .iter()
            .find(|k| k.label == "full load / right lateral gust VC")
            .unwrap()
            .total_n
    };
    let (a, b) = (side(520_000.0), side(1_040_000.0));
    assert!(b > a);
    let c = side(2_080_000.0);
    // 1/L = (1 + 5.3/mu)/(0.88 X) is linear in 1/Izz
    let slope_1 = (1.0 / a - 1.0 / b) / (1.0 / 520_000.0 - 1.0 / 1_040_000.0);
    let slope_2 = (1.0 / b - 1.0 / c) / (1.0 / 1_040_000.0 - 1.0 / 2_080_000.0);
    assert!(
        (slope_1 / slope_2 - 1.0).abs() < 1e-9,
        "{slope_1} {slope_2}"
    );
}
