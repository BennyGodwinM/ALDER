//! 14 CFR 25.471(b) critical CG search, 25.473(c) dynamic landing with the gear curves, 25.305(c)
//! transient response and 25.511(b)(5)-(6), (c)(2), with hand-worked values.

use alder_core::contract::{
    validate, Contract, Envelope, LegDynamics, Severity, StructuralMode, StrutFriction,
};
use alder_core::gear_drop::{load_amplification, simulate, DropLeg};
use alder_core::gear_dyn::wheel_pair_loads;
use alder_core::ground::{compute, GroundCase, GroundLoads};

fn transport() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap()
}

fn close(a: f64, b: f64, rel: f64) {
    assert!((a - b).abs() <= rel * b.abs().max(1.0), "{a} vs {b}");
}

fn warned(g: &GroundLoads, text: &str) -> bool {
    g.issues.iter().any(|i| i.message.contains(text))
}

fn legs<'a>(g: &'a GroundLoads, label: &str) -> &'a GroundCase {
    g.cases
        .iter()
        .find(|c| c.label == label)
        .unwrap_or_else(|| panic!("no case '{label}'"))
}

fn envelope(c: &mut Contract, lateral: Option<[f64; 2]>, vertical: Option<[f64; 2]>) {
    let limit = |mass_kg, x_m| alder_core::contract::CgLimit {
        mass_kg,
        x_m: Some(x_m),
        pct_mac: None,
    };
    c.mass.envelope = Some(Envelope {
        min_mass_kg: 14_000.0,
        max_mass_kg: Some(20_000.0),
        forward: vec![limit(14_000.0, 6.6)],
        aft: vec![limit(14_000.0, 8.2)],
        cases: true,
        vertical_m: vertical,
        lateral_m: lateral,
        lateral_random_loading: None,
    });
}

#[test]
fn cg_search_reaches_the_envelope_limits_25_471_b() {
    let mut c = transport();
    let g = compute(&c, Some(2.0)).unwrap();
    assert!(warned(&g, "are not searched for the critical gear loads"));
    envelope(&mut c, None, Some([-0.5, 0.6]));
    assert!(validate(&c).iter().all(|i| i.severity != Severity::Error));
    let g = compute(&c, Some(2.0)).unwrap();
    assert!(warned(
        &g,
        "certified CG lateral positions are not searched"
    ));
    // The nose gear takes most at the forward limit with the CG high in a braked roll: a condition of the
    // search governs, and its balance uses the exact CG.
    let (k, b) = g
        .cases
        .iter()
        .zip(&g.balance)
        .filter(|(k, _)| k.label.starts_with("braked roll, all wheels"))
        .max_by(|a, b| {
            let nose = |k: &GroundCase| {
                k.legs
                    .iter()
                    .find(|l| l.leg == "nose")
                    .map_or(0.0, |l| l.vertical_n)
            };
            nose(a.0).total_cmp(&nose(b.0))
        })
        .unwrap();
    assert!(k.label.contains("forward CG limit"), "{}", k.label);
    assert!(k.label.contains("CG high"), "{}", k.label);
    close(b.cg_m[0], 6.6, 1e-12);
    close(b.cg_m[2], 0.6, 1e-12);
    // V_main (A + B) = V A - E 0.8 V_main, A = 6.6 - 1.0, B = 8.8 - 6.6, E = 0.6 + 2.6.
    let total: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    let vm = total * 5.6 / (5.6 + 2.2 + 0.8 * 3.2);
    let nose = k.legs.iter().find(|l| l.leg == "nose").unwrap().vertical_n;
    close(nose, total - vm, 1e-9);
}

#[test]
fn lateral_cg_shares_the_main_loads_25_471_b() {
    let mut c = transport();
    envelope(&mut c, Some([-0.13, 0.13]), None);
    let g = compute(&c, Some(2.0)).unwrap();
    // Track 5.2 m: factor 1 + 2 x 0.13 / 5.2 = 1.05 on the unit on that side, 0.95 on the other.
    let k = g
        .cases
        .iter()
        .find(|k| {
            k.label.starts_with("level landing, nose wheel just clear")
                && k.label.contains("CG right")
        })
        .expect("a right-hand CG case governs the right main");
    let v = |n: &str| k.legs.iter().find(|l| l.leg == n).unwrap().vertical_n;
    close(v("main right") / v("main left"), 1.05 / 0.95, 1e-9);
    assert!(g.assumptions.iter().any(|a| a.contains("up to 5.0 %")));
    // 1 % offset of random loading: not above 103 %, so neglected.
    envelope(&mut c, Some([-0.026, 0.026]), None);
    c.mass.envelope.as_mut().unwrap().lateral_random_loading = Some(true);
    let g = compute(&c, Some(2.0)).unwrap();
    assert!(g.cases.iter().all(|k| !k.label.contains("CG right")));
    // Without that declaration the 1 % is applied.
    c.mass.envelope.as_mut().unwrap().lateral_random_loading = None;
    let g = compute(&c, Some(2.0)).unwrap();
    assert!(g.cases.iter().any(|k| k.label.contains("CG right")));
}

#[test]
fn axle_tilt_adds_to_the_crown_25_511_b_5_6() {
    // e = (2/3)(0.015)/2 + 0.015 x 0.5 + 0.5 tan 0.5 deg = 0.0168634 m; delta = (10000 - 421.59) / 1e6.
    let (heavy, light) =
        wheel_pair_loads(10_000.0, 500_000.0, 0.015, 0.5, [0.5_f64.to_radians(), 0.0]);
    close(heavy, 9455.3, 1e-5);
    close(heavy + light, 10_000.0, 1e-12);
}

#[test]
fn deflated_tires_of_multi_strut_units_25_511_c_2() {
    let mut c = transport();
    for l in &mut c.gear.as_mut().unwrap().legs {
        if l.name != "nose" {
            l.wheels = Some(4);
        }
    }
    let g = compute(&c, Some(2.0)).unwrap();
    let k = "level landing, nose wheel just clear, 1 tire deflated";
    let unit = legs(&g, k).legs[0].vertical_n;
    let row = |g: &GroundLoads| {
        g.dynamics
            .deflated_wheel_loads
            .iter()
            .find(|w| w.case == k && w.leg == "main left")
            .unwrap()
            .clone()
    };
    close(row(&g).inflated_wheel_n, unit / 3.0, 1e-12);
    assert_eq!(row(&g).deflated_wheel_n, 0.0);
    for l in &mut c.gear.as_mut().unwrap().legs {
        if l.name != "nose" {
            l.multi_strut_deflated_share = Some(0.1);
        }
    }
    let g = compute(&c, Some(2.0)).unwrap();
    close(row(&g).deflated_wheel_n, 0.1 * unit, 1e-12);
    close(row(&g).inflated_wheel_n, 0.9 * unit / 3.0, 1e-12);
    c.gear.as_mut().unwrap().legs[1].multi_strut_deflated_share = Some(0.25);
    assert!(validate(&c)
        .iter()
        .any(|i| i.path.contains("multi_strut_deflated_share")));
}

#[test]
fn drop_of_a_mass_on_one_spring() {
    // A rigid strut over a linear tire: peak V sqrt(k m) at pi/2 sqrt(m/k).
    let leg = DropLeg {
        name: "one".into(),
        x_m: 0.0,
        unsprung_kg: 5.0,
        strut: vec![[0.0, 0.0], [0.001, 1.0e5]],
        tire: vec![[0.0, 0.0], [0.1, 20_000.0]],
        c1: 0.0,
        c2: 0.0,
        ..Default::default()
    };
    let d = simulate(1000.0, 1000.0, 3.048, &[leg]);
    let k = 1.0 / (1.0 / 2.0e5 + 1.0 / 1.0e8);
    close(d.peaks[0].load_n, 3.048 * (k * 1000.0_f64).sqrt(), 0.02);
    close(
        d.peaks[0].time_s,
        std::f64::consts::FRAC_PI_2 * (1000.0 / k).sqrt(),
        0.03,
    );
}

#[test]
fn ramp_load_amplification_25_305_c() {
    // Undamped: 1 + |sin(pi f tr) / (pi f tr)|; f = 5 Hz, tr = 0.1 s gives 1 + 2/pi.
    let h = [[0.0, 0.0], [0.1, 1.0], [2.0, 1.0]];
    close(
        load_amplification(&h, 5.0, 0.0),
        1.0 + std::f64::consts::FRAC_2_PI,
        1e-3,
    );
    // Slow application of the same load: static.
    let slow = [[0.0, 0.0], [20.0, 1.0], [21.0, 1.0]];
    close(load_amplification(&slow, 5.0, 0.0), 1.0, 0.01);
}

fn curves(c: &mut Contract) {
    for l in &mut c.gear.as_mut().unwrap().legs {
        let main = l.name != "nose";
        let f = if main { 1.0 } else { 0.25 };
        l.dynamics = Some(LegDynamics {
            strut_curve_m_n: vec![[0.0, 40_000.0 * f], [0.5, 400_000.0 * f]],
            tire_curve_m_n: vec![[0.0, 0.0], [0.1, 300_000.0 * f]],
            strut_damping_quadratic_ns2pm2: Some(40_000.0 * f),
            time_to_peak_load_s: Some(0.12),
            ..Default::default()
        });
    }
}

#[test]
fn dynamic_landing_cases_and_structural_modes_25_473_c() {
    let mut c = transport();
    let g = compute(&c, Some(2.0)).unwrap();
    assert!(warned(&g, "not computed: strut and tire curves"));
    assert!(warned(&g, "no structural modes given"));
    curves(&mut c);
    c.gear.as_mut().unwrap().dynamics = Some(alder_core::contract::GearDynamicsData {
        structural_modes: vec![StructuralMode {
            name: "wing bending".into(),
            frequency_hz: 4.0,
            damping_ratio: 0.02,
        }],
        ..Default::default()
    });
    assert!(validate(&c).iter().all(|i| i.severity != Severity::Error));
    let g = compute(&c, Some(2.0)).unwrap();
    let rows = &g.dynamics.drop.rows;
    assert!(rows.iter().any(|r| r.touchdown == "all wheels"));
    assert!(rows.iter().any(|r| r.touchdown == "main wheels only"));
    for r in rows {
        assert!(r.peak_n > 0.0 && r.n_cg > 1.0 && r.time_s > 0.0, "{r:?}");
    }
    let mode = &g.dynamics.drop.modes[0];
    assert_eq!(mode.load, "simulated landing");
    assert!(mode.amplification > 0.2 && mode.amplification < 2.0);
    let (i, k) = g
        .cases
        .iter()
        .enumerate()
        .find(|(_, k)| k.label.starts_with("dynamic landing, 10 fps"))
        .expect("the simulated loads enter the envelope");
    assert_eq!(k.clause, "25.473(c), 25.479(d)(1)");
    // Balanced: lift = W, so the load factor up is (lift + gear) / W.
    let b = &g.balance[i];
    let up: f64 = k.legs.iter().map(|l| l.vertical_n).sum();
    close(b.load_factor[2], (b.lift_n + up) / b.weight_n, 1e-9);
}

/// A light wheel under an inclined strut: stiff tire `kt`, linear strut `ks`, 1000 kg.
fn inclined(deg: f64, friction: Option<StrutFriction>) -> alder_core::gear_drop::Drop {
    let leg = DropLeg {
        name: "one".into(),
        unsprung_kg: 0.01,
        strut: vec![[0.0, 0.0], [0.5, 1.0e5]],
        tire: vec![[0.0, 0.0], [0.1, 40_000.0]],
        // Damps the wheel's own vibration, which would flip the friction; under 1 % on the load.
        c1: 100.0,
        incline_rad: deg.to_radians(),
        friction,
        ..Default::default()
    };
    simulate(1000.0, 1000.0, 3.048, &[leg])
}

#[test]
fn inclined_strut_and_friction_on_springs_naca_1154() {
    // Equations (6) and (7) with a massless wheel: vertical strut stiffness ks / cos^2, in series with kt.
    // With friction on a long bearing spacing (K = mu2), equation (4): ks / (cos (cos - mu sin)).
    let (ks, kt, v, m) = (2.0e5, 4.0e5, 3.048, 1000.0_f64);
    let (sin, cos) = 30f64.to_radians().sin_cos();
    let mu = 0.3;
    let friction = StrutFriction {
        upper_coefficient: 0.0,
        lower_coefficient: mu,
        bearing_spacing_m: 1.0e9,
        axle_to_lower_bearing_m: 1.0,
    };
    for (f, strut) in [
        (None, ks / (cos * cos)),
        (Some(friction), ks / (cos * (cos - mu * sin))),
    ] {
        let k = 1.0 / (1.0 / strut + 1.0 / kt);
        let d = inclined(30.0, f);
        close(d.peaks[0].load_n, v * (k * m).sqrt(), 0.01);
        // The stroke is along the strut.
        close(d.peaks[0].stroke_m, d.peaks[0].load_n / strut / cos, 0.01);
    }
    // A vertical strut has no normal force, so no friction (no drag load in the motion).
    assert_eq!(inclined(0.0, Some(friction)), inclined(0.0, None));
}

#[test]
fn optional_gear_terms_are_validated_and_reported() {
    let mut c = transport();
    curves(&mut c);
    let base = compute(&c, Some(2.0)).unwrap();
    let assumed = |g: &GroundLoads, what: &str| g.assumptions.iter().any(|a| a.contains(what));
    assert!(!assumed(&base, "NACA Report 1154"));
    let set = |c: &mut Contract, f: &dyn Fn(&mut LegDynamics)| {
        for l in &mut c.gear.as_mut().unwrap().legs {
            f(l.dynamics.as_mut().unwrap());
        }
    };
    let good = |d: &mut LegDynamics| {
        let top = d.tire_curve_m_n[1];
        d.tire_unload_curve_m_n = vec![[0.0, 0.0], [top[0], 0.7 * top[1]]];
        d.tire_unload_exponent = Some(9.7);
        d.strut_inclination_deg = Some(8.0);
        d.strut_friction = Some(StrutFriction {
            upper_coefficient: 0.1,
            lower_coefficient: 0.1,
            bearing_spacing_m: 0.3,
            axle_to_lower_bearing_m: 0.8,
        });
    };
    set(&mut c, &good);
    assert!(validate(&c).iter().all(|i| i.severity != Severity::Error));
    let g = compute(&c, Some(2.0)).unwrap();
    for what in [
        "Tire hysteresis",
        "Inclined shock struts",
        "bearing friction",
    ] {
        assert!(assumed(&g, what), "{what}");
    }
    assert!(g.dynamics.drop.rows.iter().all(|r| r.peak_n > 0.0));
    assert_ne!(g.dynamics.drop.rows, base.dynamics.drop.rows);

    type Spoil = fn(&mut LegDynamics);
    let bad: [(&str, Spoil); 8] = [
        ("tire_unload_exponent", |d| d.tire_unload_exponent = None),
        ("tire_unload_exponent", |d| {
            d.tire_unload_exponent = Some(0.5)
        }),
        ("tire_unload_curve_m_n", |d| {
            d.tire_unload_curve_m_n[1][1] *= 2.0
        }),
        ("strut_inclination_deg", |d| {
            d.strut_inclination_deg = Some(60.0)
        }),
        ("strut_inclination_deg", |d| {
            d.strut_inclination_deg = Some(f64::NAN)
        }),
        ("upper_coefficient", |d| {
            d.strut_friction.as_mut().unwrap().upper_coefficient = -0.1
        }),
        ("axle_to_lower_bearing_m", |d| {
            d.strut_friction.as_mut().unwrap().axle_to_lower_bearing_m = 0.01
        }),
        ("strut_friction", |d| {
            d.strut_inclination_deg = Some(40.0);
            d.strut_friction.as_mut().unwrap().upper_coefficient = 0.9;
        }),
    ];
    for (path, spoil) in bad {
        let mut c = c.clone();
        set(&mut c, &spoil);
        assert!(
            validate(&c)
                .iter()
                .any(|i| i.severity == Severity::Error && i.path.contains(path)),
            "{path}"
        );
    }
    set(&mut c, &|d| d.strut_inclination_deg = None);
    assert!(validate(&c)
        .iter()
        .any(|i| i.severity == Severity::Warning && i.path.contains("strut_friction")));
}
