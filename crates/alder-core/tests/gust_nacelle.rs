//! 25.341(c) and 25.371 nacelle loads: cross-checks against the other gust commands, which compute the
//! nacelle forces one direction at a time on the same models.

use alder_core::contract::{validate, Contract, MountMode};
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

fn mount(frequency_hz: f64, shape: [f64; 6]) -> MountMode {
    MountMode {
        name: None,
        frequency_hz,
        damping_ratio: 0.03,
        shape,
    }
}

/// The light example with masses that hold its two 2500 kg nacelles at |y| = 6 m. The file's are
/// placeholders that do not: its roll inertia of 160 000 kg m2 is less than their own 2 m y^2 = 180 000,
/// and its wing modal masses are less than the nacelles add to them.
fn consistent() -> Contract {
    let mut c = light();
    c.directional.as_mut().unwrap().ixx_kgm2 = Some(600_000.0);
    for m in c.flexible.iter_mut().flat_map(|f| f.modes.iter_mut()) {
        m.generalised_mass_kg *= 4.0;
    }
    c
}

/// [`consistent`] with the same mount modes on both engines, mirrored on the left one.
fn mounted(modes: &[MountMode]) -> Contract {
    let mut c = consistent();
    for p in c.propulsion.iter_mut() {
        let mirror = p.position_m[1] < 0.0;
        p.mount_modes = modes.to_vec();
        for m in p.mount_modes.iter_mut() {
            if mirror {
                for d in [1, 3, 5] {
                    m.shape[d] = -m.shape[d];
                }
            }
        }
    }
    c
}

#[test]
fn stiff_mounts_give_the_rigid_loads_and_soft_ones_do_not() {
    let rigid = &gustlat::compute_nacelle(&consistent(), false).unwrap();
    // the example's own roll inertia cannot hold the nacelles, and says so
    let mut short = mounted(&[mount(6.0, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0])]);
    short.directional = light().directional;
    let e = gustlat::compute_nacelle(&short, false).unwrap_err();
    assert!(e[0].message.contains("roll inertia"), "{}", e[0].message);
    // side bending couples lateral motion and roll; Ix = 900 kg m2, m = 2500 kg: orthogonal pair
    let modes = |f: f64| {
        vec![
            mount(f, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0]),
            mount(1.3 * f, [0.0, 0.6, 0.0, 1.0, 0.0, 0.0]),
            mount(1.5 * f, [0.0, -0.6, 0.0, 1.0, 0.0, 0.0]),
        ]
    };
    let stiff = mounted(&modes(80.0));
    assert!(validate(&stiff)
        .iter()
        .all(|i| i.path.find("mount").is_none()));
    let s = gustlat::compute_nacelle(&stiff, false).unwrap();
    assert_eq!(s.nacelle.len(), 6, "mirrored mounts stay one station");
    for n in &s.nacelle {
        let r = row(rigid, n.quantity);
        // some components are zero for one gust direction with a rigid mount and only tend to zero
        let scale = r.criteria()[..4]
            .iter()
            .map(|(_, p)| p.unwrap().value)
            .fold(0.0, f64::max);
        // discrete gusts only: turbulence reaches the mount resonance however high it is set, so its rigid
        // limit is checked at 2000 Hz in the unit tests
        for ((name, a), (_, b)) in n.criteria().iter().zip(r.criteria()).take(4) {
            let (a, b) = (a.unwrap().value, b.unwrap().value);
            assert!(
                (a - b).abs() <= 0.02 * scale,
                "{} {name}: {a} vs {b}",
                n.quantity
            );
        }
    }
    let soft = gustlat::compute_nacelle(&mounted(&modes(6.0)), false).unwrap();
    let fz = |r: &LatResult| row(r, "Fz").vertical.as_ref().unwrap().value;
    assert!(
        (fz(&soft) / fz(rigid) - 1.0).abs() > 0.05,
        "{} {}",
        fz(&soft),
        fz(rigid)
    );
    assert!(soft
        .assumptions
        .iter()
        .any(|a| a.contains("flexible mounts")));
    assert!(!rigid
        .assumptions
        .iter()
        .any(|a| a.contains("flexible mounts")));
}

#[test]
fn other_gust_commands_say_the_mount_is_not_used() {
    let c = mounted(&[mount(6.0, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0])]);
    let said =
        |i: &[alder_core::contract::Issue]| i.iter().any(|i| i.path == "propulsion.mount_modes");
    let (v, v0) = (
        gust25::compute(&c).unwrap(),
        gust25::compute(&consistent()).unwrap(),
    );
    assert!(said(&v.issues) && !said(&v0.issues));
    // and their numbers are those of the rigid nacelle
    assert_eq!(v.dynamic, v0.dynamic);
    assert!(said(&gustlat::compute(&c).unwrap().issues));
}

#[test]
fn bad_mount_modes_are_named() {
    let check = |m: Vec<MountMode>, want: &str| {
        let mut c = light();
        c.propulsion[0].mount_modes = m;
        let i = validate(&c);
        assert!(i.iter().any(|i| i.message.contains(want)), "{want}: {i:?}");
    };
    let z = [0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
    check(vec![mount(0.0, z)], "greater than 0");
    check(
        vec![MountMode {
            damping_ratio: 0.0,
            ..mount(5.0, z)
        }],
        "above 0",
    );
    check(vec![mount(5.0, [0.0; 6])], "not all zero");
    check(
        vec![mount(5.0, z), mount(6.0, [0.0, 0.0, 1.0, 0.0, 0.1, 0.0])],
        "not orthogonal",
    );
    let mut c = light();
    c.propulsion[0].inertia_kgm2 = None;
    c.propulsion[0].mount_modes = vec![mount(5.0, [0.0, 0.0, 1.0, 0.0, 1.0, 0.0])];
    assert!(validate(&c)
        .iter()
        .any(|i| i.message.contains("no inertia_kgm2")));
}
