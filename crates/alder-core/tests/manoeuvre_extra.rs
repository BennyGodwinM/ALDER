//! 23.367 / 25.367, 23.427 / 25.427, 23.445 / 25.445, 25.337(a), 25.349(a)(1), 25.371 and the
//! pitching and torsion fuselage cases.

use alder_core::contract::{
    Contract, Directional, EmpennageLoad, EmpennageLoadSource, EngineFailure, FinInterference,
    PitchControl, SurfaceKind,
};
use alder_core::{engine, engine_failure, fuselage, rolling, tail, tail25, vn, wing};

const G: f64 = 9.80665;
const RHO0: f64 = 1.225;

fn close(a: f64, b: f64, rel: f64) {
    assert!(
        (a - b).abs() <= rel * b.abs().max(1.0),
        "{a} differs from {b}"
    );
}

/// The example transport with the data of these clauses.
fn transport() -> Contract {
    let mut c = Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml"))
        .expect("example");
    c.directional = Some(Directional {
        izz_kgm2: Some(900_000.0),
        ixx_kgm2: Some(300_000.0),
        ..Default::default()
    });
    c.speeds.vmc_eas_ms = Some(62.0);
    for p in &mut c.propulsion {
        p.thrust_n = Some(90_000.0);
        p.engine_failure = Some(EngineFailure {
            thrust_decay_s: 1.0,
            windmill_drag_n: 8_000.0,
            disconnect_decay_s: None,
            disconnect_drag_n: Some(20_000.0),
        });
    }
    c
}

fn run(c: &Contract) -> (vn::VnResult, wing::WingLoads) {
    let v = vn::compute(c).unwrap();
    let w = wing::compute(c, &v).unwrap();
    (v, w)
}

#[test]
fn roll_acceleration_is_the_aileron_moment_over_the_roll_inertia() {
    let c = transport();
    let (_, w) = run(&c);
    let a = c.aileron.clone().unwrap();
    let ws = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .unwrap();
    let cases = rolling::roll_accelerations(&c, &w).unwrap();
    assert!(!cases.is_empty());
    for k in &cases {
        let q = 0.5 * RHO0 * k.v_eas_ms * k.v_eas_ms;
        let l = q * ws.area_m2 * ws.span_m * a.cl_delta_per_rad * k.aileron_deg.to_radians();
        close(k.rolling_moment_nm, l, 1e-3);
        close(k.roll_accel_rad_s2, l / 300_000.0, 1e-3);
        assert!(k.clause.starts_with("25.349(a)(1), (a)("), "{}", k.clause);
        // The engines move with the roll: dn = p' y / g.
        let (_, y, dn) = k.outboard_dn.iter().find(|x| x.1 > 0.0).unwrap();
        close(*dn, k.roll_accel_rad_s2 * y / G, 1e-9);
    }
}

#[test]
fn unsymmetrical_gust_is_balanced_by_roll_inertia() {
    let c = transport();
    let (_, w) = run(&c);
    let r = rolling::compute(&c, &w).unwrap();
    let cond = &alder_core::loading::conditions(&c)[0];
    let i = rolling::roll_inertia(&c, cond).unwrap();
    let k = r
        .cases
        .iter()
        .find(|k| k.label.starts_with(&cond.name))
        .unwrap();
    let p = k.roll_accel_rad_s2.unwrap();
    close(p, k.net_rolling_moment_nm / 300_000.0, 1e-9);
    let (shear, mx) = k.balanced_loaded_side.unwrap();
    close(shear, k.loaded_side.shear_n - p * i.right.first, 1e-9);
    close(mx, k.loaded_side.mx_nm - p * i.right.second, 1e-9);
}

#[test]
fn rotated_gust_on_a_dihedral_tail_by_hand() {
    use alder_core::empennage::rotated_gust_halves as halves;
    let g = 30f64.to_radians();
    let (l, r) = halves(1000.0, 0.8, g, 0.0);
    close(l, 500.0 * g.cos(), 1e-12);
    close(r, l, 1e-12);
    // Side gust: antisymmetric, without the downwash factor of the vertical part.
    let (l, r) = halves(1000.0, 0.8, g, std::f64::consts::FRAC_PI_2);
    close(l, 500.0 * 0.5 / 0.8, 1e-12);
    close(r, -l, 1e-12);
}

#[test]
fn engine_failure_without_pilot_rudder_reaches_the_overswing_sideslip() {
    let mut c = transport();
    // A negligible pilot deflection leaves the step response of the ramp.
    let r = c.rudder.as_mut().unwrap();
    r.deflection_va_deg = Some(1e-6);
    r.yaw_damping_ratio = Some(0.1);
    for p in &mut c.propulsion {
        p.engine_failure.as_mut().unwrap().thrust_decay_s = 1e-3;
    }
    let f = engine_failure::compute(&c).unwrap();
    let k = f
        .cases
        .iter()
        .find(|k| k.clause == "25.367(a)(1)" && k.speed == "VD")
        .unwrap();
    let e = &c.propulsion[0];
    close(
        k.yaw_moment_nm,
        (90_000.0 + 8_000.0) * e.position_m[1].abs(),
        1e-12,
    );
    let vt = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Vtail)
        .unwrap();
    let cond = alder_core::loading::conditions(&c)
        .into_iter()
        .find(|x| x.name == k.condition)
        .unwrap();
    let cr = 2.0 * vt.area_m2 / (vt.span_m * (1.0 + vt.taper));
    let mac = 2.0 / 3.0 * cr * (1.0 + vt.taper + vt.taper * vt.taper) / (1.0 + vt.taper);
    let z = vt.span_m / 3.0 * (1.0 + 2.0 * vt.taper) / (1.0 + vt.taper);
    let l = vt.root_le_m[0] + z * vt.sweep_le_deg.to_radians().tan() + 0.25 * mac - cond.cg_m[0];
    let rud = c.rudder.as_ref().unwrap();
    let q_sv = 0.5 * RHO0 * k.v_eas_ms * k.v_eas_ms * vt.area_m2;
    let beta_ss = rud.sideslip_per_deflection * k.yaw_moment_nm / (q_sv * rud.cl_delta_per_rad * l);
    let f_os = 1.0 + (-std::f64::consts::PI * 0.1 / (1.0f64 - 0.01).sqrt()).exp();
    close(k.max_sideslip_deg, (f_os * beta_ss).to_degrees(), 2e-3);
    assert!(k.pilot_time_s >= 2.0);
    // Disconnection loads are ultimate.
    assert!(f
        .cases
        .iter()
        .any(|k| k.clause == "25.367(a)(2)" && k.ultimate));
    // Without failure data the clause is reported, not skipped.
    for p in &mut c.propulsion {
        p.engine_failure = None;
    }
    assert!(engine_failure::compute(&c).is_err());
}

#[test]
fn yaw_conditions_include_vmc_the_force_limit_speed_and_body_force() {
    let mut c = transport();
    let r = c.rudder.as_mut().unwrap();
    r.fuselage_cy_beta_per_rad = Some(0.3);
    let stop = r.max_deflection_deg;
    r.deflection_va_deg = None;
    r.deflection_vc_deg = Some(0.4 * stop);
    let (va, vc) = (c.speeds.va_eas_ms.unwrap(), c.speeds.vc_eas_ms);
    let body = tail25::body_side_forces(&c);
    assert!(body.iter().any(|k| k.speed == "VMC"));
    let v = body.iter().find(|k| k.speed == "V(stop)").unwrap().v_eas_ms;
    // Hinge force k V^2 d: 200 lb gives 0.4 stop at VC; at V* the linear limit just holds the stop.
    let force = 300.0 - 100.0 * (v - va) / (vc - va);
    close(force, 200.0 / (vc * vc * 0.4) * v * v, 1e-9);
    let ws = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .unwrap();
    let k = &body[0];
    close(
        k.force_n,
        0.5 * RHO0 * k.v_eas_ms * k.v_eas_ms * ws.area_m2 * 0.3 * k.sideslip_deg.to_radians(),
        1e-9,
    );
}

#[test]
fn pitch_rates_of_pull_up_and_turn() {
    let mut c = transport();
    c.pitch_control = None;
    let (v, w) = run(&c);
    let t = tail::compute(&c, &v, &w).unwrap();
    let pull = t
        .pitch_rates
        .iter()
        .find(|k| k.point == "A" && k.manoeuvre == "pull-up")
        .unwrap();
    close(
        pull.pitch_rate_rad_s,
        G * (pull.n - 1.0) / pull.v_eas_ms,
        1e-12,
    );
    let turn = t
        .pitch_rates
        .iter()
        .find(|k| k.point == "A" && k.manoeuvre == "steady turn")
        .unwrap();
    close(
        turn.pitch_rate_rad_s,
        G * (turn.n - 1.0 / turn.n) / turn.v_eas_ms,
        1e-12,
    );
    assert!(pull.elevator_deg.is_none());
}

#[test]
fn combined_induced_and_given_empennage_loads() {
    let mut c = transport();
    let ht = c
        .surfaces
        .iter_mut()
        .find(|s| s.kind == SurfaceKind::Htail)
        .unwrap();
    ht.supported_by_vertical_tail = Some(true);
    ht.fin_above_m2 = Some(1.0);
    ht.fin_interference = Some(FinInterference {
        force_height_m: 0.4,
        induced_load_ratio: 0.3,
        endplate_factor: None,
    });
    let name = ht.name.clone();
    c.empennage_loads.push(EmpennageLoad {
        name: "tail buffet".into(),
        source: EmpennageLoadSource::Buffet,
        surface: name,
        left_n: 1000.0,
        right_n: -500.0,
    });
    let (v, w) = run(&c);
    let t = tail::compute(&c, &v, &w).unwrap();
    let e = &t.empennage;
    // 25.427(c): the gust turned to 90 degrees loads the fin; turned to 0 it does not.
    let at = |deg: &str| {
        e.iter()
            .find(|k| {
                k.clause == "25.427(c)" && k.label.ends_with(&format!("at {deg} deg from vertical"))
            })
            .unwrap()
    };
    assert!(at("90").fin_n > 0.0 && at("0").fin_n == 0.0);
    // 25.427(d): the buffet increments on top of the symmetric load.
    let b = e.iter().find(|k| k.clause == "25.427(d)").unwrap();
    close(b.right_n - b.left_n, -1500.0, 1e-9);
    // 25.445(a): induced halves differ by twice the induced load.
    let f = e.iter().find(|k| k.clause == "25.445(a)").unwrap();
    close(f.right_n - f.left_n, 2.0 * 0.3 * f.fin_n, 1e-9);
    // The rolling moments reach the fuselage as torsion.
    let fus = fuselage::compute(&c, &w, Some(&t)).unwrap();
    let k = fus
        .cases
        .iter()
        .find(|k| k.label.contains("tail buffet") && k.label.ends_with("(torsion)"))
        .unwrap();
    assert!(k.max_torsion_nm.abs() > 0.0 && k.max_bending_nm == 0.0);
}

#[test]
fn pitch_manoeuvre_increments_close_in_the_fuselage() {
    let mut c = transport();
    c.pitch_control = Some(PitchControl {
        max_deflection_deg: 20.0,
        max_deflection_nose_down_deg: None,
        deflection_va_deg: None,
        deflection_vc_deg: None,
        deflection_vd_deg: None,
        max_rate_deg_s: None,
        cm_delta_per_rad: 1.3,
        cm_alpha_per_rad: -1.1,
        cm_q_per_rad: -25.0,
        cl_alpha_per_rad: None,
        cl_delta_per_rad: None,
        mistrim: None,
        system_input: None,
    });
    for p in &mut c.propulsion {
        p.rotor_polar_inertia_kgm2 = Some(10.0);
        p.max_rotor_rpm = Some(8000.0);
    }
    let (v, w) = run(&c);
    let t = tail::compute(&c, &v, &w).unwrap();
    let fus = fuselage::compute(&c, &w, Some(&t)).unwrap();
    let pitching: Vec<_> = fus
        .cases
        .iter()
        .filter(|k| k.label.ends_with("(pitching inertia)"))
        .collect();
    assert!(!pitching.is_empty());
    for k in &pitching {
        assert!(k.closure_force.abs() < 1e-9, "{}", k.label);
        assert!(k.closure_moment.abs() < 1e-9, "{}", k.label);
    }
    // 25.371: the turn and the computed manoeuvre rates.
    let e = engine::compute(&c, &v, None).unwrap();
    let turn = e
        .gyro
        .iter()
        .find(|k| k.label.starts_with("level steady turn"))
        .unwrap();
    let n = turn.load_factor;
    close(
        turn.yaw_rate_rad_s / turn.pitch_rate_rad_s,
        (1.0 - 1.0 / (n * n)).sqrt() / (n - 1.0 / n),
        1e-12,
    );
    assert!(e
        .gyro
        .iter()
        .any(|k| k.clause == "25.371, 25.331(c)(1)" && k.label.ends_with("(computed)")));
    assert!(e.gyro.iter().any(|k| k.clause == "25.371, 25.351(a)"));
}
