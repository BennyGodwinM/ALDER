//! 25.341(c) and 25.371 nacelle loads: cross-checks against the other gust commands, which compute the
//! nacelle forces one direction at a time on the same models.

use alder_core::contract::Contract;
use alder_core::gustlat::{self, LatResult};
use alder_core::gustnacelle::NacelleRow;
use alder_core::{gust25, turbulence};

/// The example with one loading condition (no variable items), to keep the debug run short.
fn light() -> Contract {
    let mut c = Contract::from_toml_str(include_str!(
        "../../../examples/transport_far25_nacelle.toml"
    ))
    .unwrap();
    for it in c.mass.items.iter_mut() {
        it.variable = false;
    }
    c
}

fn cached() -> &'static LatResult {
    static R: std::sync::OnceLock<LatResult> = std::sync::OnceLock::new();
    R.get_or_init(|| gustlat::compute_nacelle(&light(), true).unwrap())
}

fn row<'a>(r: &'a LatResult, q: &str) -> &'a NacelleRow {
    r.nacelle.iter().find(|n| n.quantity == q).unwrap()
}

fn close(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs(), "{a} vs {b}");
}

#[test]
fn mirrored_engines_share_one_station_with_six_components() {
    let r = cached();
    assert_eq!(r.nacelle.len(), 6);
    assert!(r
        .nacelle
        .iter()
        .all(|n| n.engines == "engine left, engine right" && n.computed));
    let names: Vec<&str> = r.nacelle.iter().map(|n| n.quantity).collect();
    assert_eq!(names, ["Fx", "Fy", "Fz", "Mx", "My", "Mz"]);
    // the 1 g load is the weight of one nacelle
    close(row(r, "Fz").one_g, -2500.0 * 9.80665, 1e-12);
    assert!(r.nacelle.iter().filter(|n| n.one_g != 0.0).count() == 1);
}

#[test]
fn vertical_and_lateral_forces_match_the_gust_commands() {
    let c = light();
    let r = cached();
    let v = gust25::compute(&c).unwrap();
    let vertical = v
        .dynamic
        .iter()
        .flat_map(|d| d.channels.iter())
        .filter(|ch| ch.flexible.name == "nacelle_force_z")
        .map(|ch| ch.flexible.peak())
        .fold(0.0, f64::max);
    close(
        row(r, "Fz").vertical.as_ref().unwrap().value,
        vertical,
        0.005,
    );
    let l = gustlat::compute(&c).unwrap();
    let lateral = l
        .rows
        .iter()
        .flat_map(|d| d.channels.iter())
        .filter(|ch| ch.result.name == "nacelle_force_y")
        .map(|ch| ch.result.peak())
        .fold(0.0, f64::max);
    close(row(r, "Fy").lateral.as_ref().unwrap().value, lateral, 0.005);
}

#[test]
fn turbulence_vertical_force_matches_the_turbulence_command() {
    let t = turbulence::compute(&light(), false, true).unwrap();
    let want = t
        .rows
        .iter()
        .flat_map(|d| d.channels.iter())
        .filter(|ch| ch.name == "nacelle_force_z")
        .map(|ch| ch.limit_increment)
        .fold(0.0, f64::max);
    let got = row(cached(), "Fz")
        .turbulence_vertical
        .as_ref()
        .unwrap()
        .value;
    close(got, want, 1e-6);
}

#[test]
fn the_supplementary_conditions_stay_within_their_bounds() {
    for n in &cached().nacelle {
        let v = n.vertical.as_ref().unwrap().value;
        let l = n.lateral.as_ref().unwrap().value;
        let any = n.round_clock.as_ref().unwrap().value;
        let pair = n.pair.as_ref().unwrap().value;
        assert!(any >= v.max(l) * (1.0 - 1e-9), "{}", n.quantity);
        assert!(any <= (v + l) * (1.0 + 1e-9), "{}", n.quantity);
        // (c)(2) of one speed point is at most (c)(2) of the envelopes
        assert!(pair <= 0.85 * v.hypot(l) * (1.0 + 1e-9), "{}", n.quantity);
        assert!(pair >= 0.85 * v.max(l) * 0.99, "{}", n.quantity);
        let (_, g) = n.governing().unwrap();
        assert!(n
            .criteria()
            .iter()
            .all(|(_, p)| p.unwrap().value <= g.value * (1.0 + 1e-6)));
    }
}

#[test]
fn gyroscopic_moments_scale_with_the_angular_momentum() {
    // The lateral model has no pitch, so My of the lateral gust is all gyroscopic (yaw rate), and so is
    // Mz of the vertical gust (pitch rate).
    let r = cached();
    let mut c = light();
    for p in c.propulsion.iter_mut() {
        p.max_rotor_rpm = p.max_rotor_rpm.map(|x| 2.0 * x);
    }
    let twice = gustlat::compute_nacelle(&c, true).unwrap();
    for (q, vertical) in [("My", false), ("Mz", true)] {
        let pick = |r: &LatResult| {
            let n = row(r, q);
            let p = if vertical { &n.vertical } else { &n.lateral };
            p.as_ref().unwrap().value
        };
        assert!(pick(r) > 0.0);
        close(pick(&twice), 2.0 * pick(r), 1e-6);
    }
    for p in c.propulsion.iter_mut() {
        p.max_rotor_rpm = None;
    }
    let none = gustlat::compute_nacelle(&c, true).unwrap();
    assert_eq!(row(&none, "My").lateral.as_ref().unwrap().value, 0.0);
    assert_eq!(row(&none, "Mz").vertical.as_ref().unwrap().value, 0.0);
    assert!(none
        .issues
        .iter()
        .any(|i| i.message.contains("25.371 gyroscopic")));
}

#[test]
fn moments_without_inertia_are_not_computed() {
    let mut c = light();
    for p in c.propulsion.iter_mut() {
        p.inertia_kgm2 = None;
    }
    let r = gustlat::compute_nacelle(&c, false).unwrap();
    for n in &r.nacelle {
        assert_eq!(n.computed, n.quantity.starts_with('F'), "{}", n.quantity);
        assert_eq!(n.governing().is_some(), n.computed);
    }
    assert!(r.issues.iter().any(|i| i.path == "propulsion.inertia_kgm2"));
    let j: serde_json::Value = serde_json::from_str(&gustlat::to_json(&r)).unwrap();
    assert!(j["nacelle"][3]["limit_increment"].is_null());
}

#[test]
fn fuselage_engines_and_centreline_engines_are_not_nacelles() {
    let mut c = light();
    c.emergency_landing = Some(toml::from_str("fuselage_engines = [\"engine left\"]").unwrap());
    let r = gustlat::compute_nacelle(&c, false).unwrap();
    assert!(r.nacelle.iter().all(|n| n.engines == "engine right"));
    for p in c.propulsion.iter_mut() {
        p.position_m[1] = 0.0;
    }
    c.emergency_landing = None;
    let e = gustlat::compute_nacelle(&c, false).unwrap_err();
    assert!(e[0].message.contains("no wing-mounted engine") && !e[0].action.is_empty());
}
