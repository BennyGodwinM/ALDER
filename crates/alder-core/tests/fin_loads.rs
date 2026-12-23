//! Fin loads of ALDER issue 293: the fin gust uses your slope, a propeller slipstream raises the yaw
//! manoeuvre loads, and the rudder return at the overswing is available on request. Hand and consistency
//! checks on SYNTHETIC data, not comparisons with measurements.

use alder_core::contract::{Contract, Directional};
use alder_core::{tail, vn, wing};

fn transport() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    c.rudder.as_mut().unwrap().cl_alpha_per_rad = Some(3.0);
    c
}

fn run(c: &Contract) -> tail::TailLoads {
    let v = vn::compute(c).unwrap();
    let w = wing::compute(c, &v).unwrap();
    tail::compute(c, &v, &w).unwrap()
}

/// The first right-hand case whose label contains `what`.
fn fin(t: &tail::TailLoads, what: &str) -> f64 {
    t.cases
        .iter()
        .find(|k| k.label.contains(what) && k.label.contains("right"))
        .unwrap_or_else(|| panic!("no case {what}"))
        .increment_n
}

/// 23.443(c): `L = Kgt Ude V a S / 498` with `Kgt = 0.88 mu / (5.3 + mu)` and `mu` inversely
/// proportional to `a`, so the ratio of two slopes follows by hand from `Kgt a`.
#[test]
fn the_fin_gust_uses_the_given_lift_slope() {
    let lo = run(&transport());
    let mut c = transport();
    c.rudder.as_mut().unwrap().cl_alpha_per_rad = Some(4.5);
    let hi = run(&c);
    let r = fin(&hi, "lateral gust VC") / fin(&lo, "lateral gust VC");
    // Between the mass parameter fixed (ratio of the slopes, 1.5) and Kgt independent of it (1.0).
    assert!(r > 1.05 && r < 1.5, "{r}");
    // Solving Kgt a by hand from the lower case gives the higher one.
    let kgt = |mu: f64| 0.88 * mu / (5.3 + mu);
    let mu_lo = (1..200_000)
        .map(|i| f64::from(i) * 0.01)
        .find(|&m| (kgt(m / 1.5) * 1.5 / kgt(m) - r).abs() < 2e-4);
    assert!(mu_lo.is_some(), "no mass parameter reproduces {r}");
}

#[test]
fn a_slipstream_ratio_above_one_raises_the_manoeuvre_loads_and_below_one_does_not() {
    let base = run(&transport());
    let with = |q: f64| {
        let mut c = transport();
        c.directional = Some(Directional {
            fin_dynamic_pressure_ratio: Some(q),
            ..c.directional.clone().unwrap_or_default()
        });
        run(&c)
    };
    let (hot, cold) = (with(1.4), with(0.8));
    for what in ["yaw VA (a)", "yaw VC (b)", "yaw VD (d)"] {
        let b = fin(&base, what);
        assert!((fin(&hot, what) - 1.4 * b).abs() < 1e-6 * b.abs(), "{what}");
        assert!((fin(&cold, what) - b).abs() < 1e-6 * b.abs(), "{what}");
    }
    // The gust formula has no slipstream term.
    assert_eq!(fin(&hot, "lateral gust VC"), fin(&base, "lateral gust VC"));
    assert!(hot.assumptions.iter().any(|s| s.starts_with("Slipstream")));
    assert!(!cold.assumptions.iter().any(|s| s.starts_with("Slipstream")));
}

#[test]
fn the_rudder_return_at_the_overswing_is_listed_only_when_asked() {
    let c = transport();
    let base = run(&c);
    assert!(!base
        .cases
        .iter()
        .any(|k| k.label.contains("overswing sideslip (not required")
            || k.label.contains("neutral at the overswing")));
    let mut c = c;
    c.rudder.as_mut().unwrap().return_at_overswing = true;
    let t = run(&c);
    // Neutral at the overswing is the overswing case less the rudder force: (b) - (a).
    let (a, b) = (fin(&t, "yaw VC (a)"), fin(&t, "yaw VC (b)"));
    let back = fin(&t, "yaw VC (extra)");
    assert!((back - (b - a)).abs() < 1e-6 * back.abs(), "{back} {a} {b}");
    assert!(back.abs() > fin(&t, "yaw VC (d)").abs());
}
