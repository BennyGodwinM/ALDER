//! 23.423(a) and 25.331(c) pitch manoeuvre time histories.

use alder_core::contract::{validate, Contract, Longitudinal, PitchControl, Severity};
use alder_core::{pitch, tail, vn, wing};

const RHO: f64 = 1.225;
const G: f64 = 9.80665;

fn control() -> PitchControl {
    PitchControl {
        max_deflection_deg: 25.0,
        max_deflection_nose_down_deg: Some(15.0),
        deflection_va_deg: None,
        deflection_vc_deg: None,
        deflection_vd_deg: None,
        max_rate_deg_s: None,
        cm_delta_per_rad: 1.5,
        cm_alpha_per_rad: -1.2,
        cm_q_per_rad: -20.0,
        cl_alpha_per_rad: Some(5.5),
        cl_delta_per_rad: Some(-0.3),
    }
}

fn contract(text: &str, iyy: f64) -> Contract {
    let mut c = Contract::from_toml_str(text).unwrap();
    c.pitch_control = Some(control());
    c.longitudinal = Some(Longitudinal {
        iyy_kgm2: Some(iyy),
        ..Default::default()
    });
    c
}

fn light() -> Contract {
    contract(
        include_str!("../../../examples/light_twin_far23.toml"),
        4000.0,
    )
}

fn transport() -> Contract {
    contract(
        include_str!("../../../examples/transport_far25.toml"),
        250_000.0,
    )
}

fn run(c: &Contract) -> (vn::VnResult, wing::WingLoads, pitch::PitchLoads) {
    let v = vn::compute(c).unwrap();
    let w = wing::compute(c, &v).unwrap();
    let p = pitch::compute(c, &v, &w).unwrap();
    (v, w, p)
}

#[test]
fn first_instant_of_23_423a_matches_the_hand_balance() {
    let c = light();
    let (_, w, p) = run(&c);
    let cond = &alder_core::loading::conditions(&c)[0];
    let m = p
        .manoeuvres
        .iter()
        .find(|m| m.condition == cond.name && m.nose_up && m.altitude_m == 0.0)
        .unwrap();
    let s0 = m.history[0];
    let v = 69.0;
    let (s, cbar) = (17.0, 17.0 / 12.0);
    let q = 0.5 * RHO * v * v;
    let d = 25.0_f64.to_radians();
    // Before the airplane responds: dn from the elevator lift only, q' from the elevator moment only.
    let n0 = 1.0 - q * s * 0.3 * d / (cond.mass_kg * G);
    let qd0 = q * s * cbar * 1.5 * d / 4000.0;
    assert!((s0.n - n0).abs() < 1e-9 && (s0.pitch_accel_rad_s2 - qd0).abs() < 1e-9);
    // Wing and tail aerodynamic centres by hand (trapezoid, quarter chord of the MAC).
    let x_w =
        8.0 / 3.0 * 2.0_f64.to_radians().tan() + 0.25 * (2.0 / 3.0 * (34.0 / 18.0) * 1.75 / 1.5);
    let x_t = 5.6
        + 4.0 / 6.0 * 2.2 / 1.6 * 5.0_f64.to_radians().tan()
        + 0.25 * (2.0 / 3.0 * 1.125 * 1.96 / 1.6);
    let arm = x_t - x_w;
    let bal = wing::balancing_tail_load(&c, w.cm_ac, cond.cg_m[0], cond.mass_kg, n0, v).unwrap();
    assert!((s0.inertial_n + 4000.0 * qd0 / arm).abs() < 1e-3 * s0.inertial_n.abs());
    assert!((s0.tail_load_n - (bal + s0.inertial_n)).abs() < 1e-6);
    // Nose-up input gives a download increment; the instantaneous step is the largest one.
    assert!(s0.inertial_n < 0.0 && m.max_down.t_s == 0.0);
}

#[test]
fn nose_down_uses_its_own_stop_and_history_ends_at_stall() {
    let c = light();
    let (_, _, p) = run(&c);
    let down = p.manoeuvres.iter().find(|m| !m.nose_up).unwrap();
    assert!((down.control_deg + 15.0).abs() < 1e-9);
    let up = p.manoeuvres.iter().find(|m| m.nose_up).unwrap();
    let cond = &alder_core::loading::conditions(&c)[0];
    let stall = 0.5 * RHO * 69.0 * 69.0 * 17.0 * 1.5 / (cond.mass_kg * G);
    assert!(up.reached && up.n_extreme >= stall && up.n_extreme < stall * 1.01);
}

#[test]
fn control_rate_ramps_the_input() {
    let mut c = light();
    c.pitch_control.as_mut().unwrap().max_rate_deg_s = Some(50.0);
    let (_, _, p) = run(&c);
    let m = &p.manoeuvres[0];
    assert_eq!(m.history[0].control_deg, 0.0);
    let s = m
        .history
        .iter()
        .find(|s| (s.t_s - 0.2).abs() < 1e-9)
        .unwrap();
    assert!((s.control_deg - 10.0).abs() < 1e-9);
}

#[test]
fn checked_manoeuvre_reaches_the_limit_load_factors() {
    let c = transport();
    let (v, _, p) = run(&c);
    let checked: Vec<_> = p
        .manoeuvres
        .iter()
        .filter(|m| m.clause == "25.331(c)(2)")
        .collect();
    assert!(!checked.is_empty());
    for m in checked {
        assert!(m.reached && m.scale <= 1.0);
        let target = if m.nose_up { v.n_pos } else { 0.0 };
        assert!((m.n_extreme - target).abs() < 1e-3, "{m:?}");
        let floor = std::f64::consts::PI * m.v_eas_ms / (2.0 * 110.0);
        let w = m.omega_rad_s.unwrap();
        assert!(w >= floor - 1e-12);
        // The input is the scaled sine of (i) until the first peak.
        let d1 = if m.nose_up { 25.0 } else { -15.0 };
        let s = m.history[3];
        assert!((s.control_deg - m.scale * d1 * (w * s.t_s).sin()).abs() < 1e-9);
    }
}

#[test]
fn input_frequency_is_the_short_period_frequency_when_above_the_floor() {
    let c = transport();
    let (_, _, p) = run(&c);
    let cond = &alder_core::loading::conditions(&c)[0];
    let m = p
        .manoeuvres
        .iter()
        .find(|m| m.clause == "25.331(c)(2)" && m.speed == "VA" && m.altitude_m == 0.0)
        .unwrap();
    let (v, s, cbar) = (110.0, 55.0, 55.0 / 26.0);
    let q = 0.5 * RHO * v * v;
    let z = q * s * 5.5 / (cond.mass_kg * v);
    let ma = q * s * cbar / 250_000.0 * -1.2;
    let mq = q * s * cbar / 250_000.0 * -20.0 * cbar / (2.0 * v);
    let wn = (z * -mq - ma).sqrt();
    assert!(wn > std::f64::consts::PI / 2.0);
    // Sea-level TAS of the ISA density is within 1e-5 of the EAS.
    assert!((m.omega_rad_s.unwrap() - wn).abs() < 1e-4);
}

#[test]
fn weak_control_uses_the_extended_hold_of_c2_iii() {
    let mut c = transport();
    // Little travel: the plain sine does not reach the limit load factor.
    let pc = c.pitch_control.as_mut().unwrap();
    pc.max_deflection_deg = 4.0;
    pc.max_deflection_nose_down_deg = None;
    let (v, _, p) = run(&c);
    let up: Vec<_> = p
        .manoeuvres
        .iter()
        .filter(|m| m.clause == "25.331(c)(2)" && m.nose_up && m.speed == "VA")
        .collect();
    let held = up.iter().find(|m| m.hold_s > 0.0).expect("a held case");
    assert!(held.scale == 1.0 && held.hold_s <= 5.0);
    if held.reached {
        assert!((held.n_extreme - v.n_pos).abs() < 1e-3);
    } else {
        assert_eq!(held.hold_s, 5.0);
    }
}

#[test]
fn unchecked_history_stops_when_n_passes_the_limit() {
    let c = transport();
    let (v, _, p) = run(&c);
    let m = p
        .manoeuvres
        .iter()
        .find(|m| m.clause == "25.331(c)(1)")
        .unwrap();
    assert!(m.reached && m.history.last().unwrap().n > v.n_pos);
    assert!(m.history[..m.history.len() - 1]
        .iter()
        .all(|s| s.n <= v.n_pos));
}

#[test]
fn tail_cases_take_the_manoeuvres_into_25_427b() {
    let c = transport();
    let (v, w, p) = run(&c);
    let t = tail::compute(&c, &v, &w).unwrap();
    for (m, s, _) in pitch::governing(&p) {
        assert!(t.cases.iter().any(|k| k.condition == m.condition
            && k.clause == m.clause
            && (k.total_n - s.tail_load_n).abs() < 1e-9));
    }
    // 25.427(b) is taken over every case of the condition, once per condition and sign.
    let conds = alder_core::loading::conditions(&c);
    for cond in &conds {
        let un: Vec<_> = t
            .cases
            .iter()
            .filter(|k| k.clause == "25.427(b)" && k.condition == cond.name)
            .collect();
        assert!(un.len() <= 2);
        let top = t
            .cases
            .iter()
            .filter(|k| k.surface == "htail" && k.condition == cond.name)
            .map(|k| k.total_n)
            .fold(f64::MIN, f64::max);
        assert!(un.iter().any(|k| (k.total_n - top).abs() < 1e-9));
    }
}

#[test]
fn part_23_tail_cases_include_23_423a() {
    let c = light();
    let (v, w, _) = run(&c);
    let t = tail::compute(&c, &v, &w).unwrap();
    assert!(t.cases.iter().any(|k| k.clause.starts_with("23.423(a)")));
}

#[test]
fn without_data_the_manoeuvres_are_reported_as_not_computed() {
    let mut c = transport();
    c.pitch_control = None;
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    assert_eq!(
        pitch::compute(&c, &v, &w).unwrap_err()[0].path,
        "pitch_control"
    );
    let t = tail::compute(&c, &v, &w).unwrap();
    assert!(t
        .issues
        .iter()
        .any(|i| i.path == "pitch_control" && i.message.contains("25.331(c)")));
    assert!(!t.cases.iter().any(|k| k.clause.contains("25.331(c)")));
}

#[test]
fn pilot_limit_above_the_stop_is_an_error() {
    let mut c = transport();
    c.pitch_control.as_mut().unwrap().deflection_vc_deg = Some(40.0);
    assert!(validate(&c)
        .iter()
        .any(|i| i.severity == Severity::Error && i.path == "pitch_control.deflection_vc_deg"));
}

#[test]
fn flaps_extended_tail_loads_follow_23_345() {
    let mut c = light();
    c.speeds.vf_eas_ms = Some(55.0);
    c.aero.as_mut().unwrap().cm_ac_flaps = Some(-0.25);
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let t = tail::compute(&c, &v, &w).unwrap();
    let cond = &alder_core::loading::conditions(&c)[0];
    let case = |l: &str| {
        t.cases
            .iter()
            .find(|k| k.label == format!("{} / {l}", cond.name))
            .unwrap()
    };
    let two = case("flaps balancing VF n=2");
    let bal = wing::balancing_tail_load(&c, -0.25, cond.cg_m[0], cond.mass_kg, 2.0, 55.0).unwrap();
    assert!((two.total_n - bal).abs() < 1e-9);
    let (up, dn) = (case("flaps up-gust VF"), case("flaps down-gust VF"));
    assert!((up.increment_n + dn.increment_n).abs() < 1e-9 && up.increment_n > 0.0);
    // Same formula as the VC gust, with Ude 25 ft/s: proportional to Ude V Kg, Kg the same.
    let vc = case("up-gust VC");
    let want = 25.0 * 55.0 / (50.0 * c.speeds.vc_eas_ms);
    assert!((up.increment_n / vc.increment_n - want).abs() < 1e-6);
}

#[test]
fn flaps_without_the_moment_coefficient_are_reported() {
    let mut c = light();
    c.speeds.vf_eas_ms = Some(55.0);
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let t = tail::compute(&c, &v, &w).unwrap();
    assert!(t.issues.iter().any(|i| i.path == "aero.cm_ac_flaps"));
}
