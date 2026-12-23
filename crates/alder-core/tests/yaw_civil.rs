//! 23.441, 23.443(b), 23.445(b) and 25.353.

use alder_core::contract::{validate, Category, Contract, Rudder, Severity, SurfaceKind};
use alder_core::{tail, vn, wing, yaw};

const RHO: f64 = 1.225;

fn rudder() -> Rudder {
    Rudder {
        fuselage_cy_beta_per_rad: None,
        max_deflection_deg: 30.0,
        deflection_va_deg: Some(20.0),
        deflection_vc_deg: Some(12.0),
        cl_delta_per_rad: 1.2,
        cl_alpha_per_rad: Some(3.0),
        return_at_overswing: false,
        sideslip_per_deflection: 0.4,
        yaw_damping_ratio: None,
        powered: None,
        deflection_200lb_va_deg: None,
        max_attainable_yaw_deg: None,
    }
}

fn light() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    c.rudder = Some(rudder());
    c
}

fn run(c: &Contract) -> tail::TailLoads {
    let v = vn::compute(c).unwrap();
    let w = wing::compute(c, &v).unwrap();
    tail::compute(c, &v, &w).unwrap()
}

fn right(t: &tail::TailLoads, what: &str) -> f64 {
    t.cases
        .iter()
        .find(|k| k.label == format!("full load / {what}, right"))
        .unwrap_or_else(|| panic!("{what}"))
        .total_n
}

/// Dynamic pressure times fin area (2.0 m2), N.
fn qs(v: f64) -> f64 {
    0.5 * RHO * v * v * 2.0
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-4 * b.abs().max(1.0), "{a} vs {b}");
}

#[test]
fn manoeuvres_of_23_441_a_match_hand_values() {
    let t = run(&light());
    let (d, va) = (20.0_f64.to_radians(), 69.0);
    close(right(&t, "sudden rudder VA"), qs(va) * 1.2 * d);
    // In lieu of a rational analysis: 1.5 x 15 deg.
    close(
        right(&t, "overswing sideslip VA"),
        qs(va) * (1.2 * d - 3.0 * 22.5_f64.to_radians()),
    );
    close(
        right(&t, "yaw 15.0 deg, rudder neutral, VA"),
        -qs(va) * 3.0 * 15.0_f64.to_radians(),
    );
    // Not commuter: no 23.441(b).
    assert!(!t.cases.iter().any(|k| k.clause.starts_with("23.441(b)")));
}

#[test]
fn damping_ratio_and_justified_yaw_angle_are_used() {
    let mut c = light();
    let r = c.rudder.as_mut().unwrap();
    r.yaw_damping_ratio = Some(0.1);
    r.max_attainable_yaw_deg = Some(10.0);
    let t = run(&c);
    let d = 20.0_f64.to_radians();
    let e = (-std::f64::consts::PI * 0.1 / 0.99_f64.sqrt()).exp();
    close(
        right(&t, "overswing sideslip VA"),
        qs(69.0) * (1.2 * d - 3.0 * 0.4 * d * (1.0 + e)),
    );
    close(
        right(&t, "yaw 10.0 deg, rudder neutral, VA"),
        -qs(69.0) * 3.0 * 10.0_f64.to_radians(),
    );
}

#[test]
fn commuter_gets_23_441_b_and_vb_vf_gusts() {
    let mut c = light();
    c.aircraft.category = Category::Commuter;
    c.speeds.vf_eas_ms = Some(55.0);
    let t = run(&c);
    let (d, vd) = (12.0_f64.to_radians(), 125.0);
    close(
        right(&t, "steady sideslip VD"),
        qs(vd) * (1.2 - 3.0 * 0.4) * d,
    );
    close(
        right(&t, "rudder to neutral from sideslip VD"),
        -qs(vd) * 3.0 * 0.4 * d,
    );
    let gust = |name: &str| {
        t.cases
            .iter()
            .find(|k| k.label == format!("full load / right lateral gust {name}"))
            .unwrap()
    };
    // Same Kgt, fin and weight: load proportional to Ude V.
    let (vb, vf, vc) = (gust("VB"), gust("VF"), gust("VC"));
    assert!(vb.clause.starts_with("23.443(b)") && vf.v_eas_ms == 55.0);
    close(
        vb.total_n / vc.total_n,
        66.0 * vb.v_eas_ms / (50.0 * vc.v_eas_ms),
    );
    close(vf.total_n / vc.total_n, 25.0 * 55.0 / (50.0 * vc.v_eas_ms));
}

#[test]
fn outboard_fins_of_23_445_b_take_80_percent_on_the_other_side() {
    let mut c = light();
    let ht = c
        .surfaces
        .iter_mut()
        .find(|s| s.kind == SurfaceKind::Htail)
        .unwrap();
    ht.fin_above_m2 = Some(0.6);
    ht.fin_below_m2 = Some(0.2);
    let t = run(&c);
    let worst = t
        .cases
        .iter()
        .filter(|k| k.surface == "vtail" && k.condition == "full load")
        .map(|k| k.total_n.abs())
        .fold(0.0, f64::max);
    let fin = |tag: &str| {
        t.cases
            .iter()
            .find(|k| k.label == format!("full load / outboard fins {tag}"))
            .unwrap()
    };
    close(fin("above 100 %, below 80 %").total_n, worst / 2.0 * 0.76);
    close(fin("below 100 %, above 80 %").total_n, worst / 2.0 * 0.68);
    assert_eq!(fin("above 100 %, below 80 %").clause, "23.445(b)");
}

#[test]
fn without_rudder_data_23_441_is_reported_as_not_computed() {
    let mut c = light();
    c.rudder = None;
    let t = run(&c);
    assert!(t
        .issues
        .iter()
        .any(|i| i.path == "rudder" && i.message.contains("23.441")));
}

fn transport() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let r = c.rudder.as_mut().unwrap();
    r.powered = Some(true);
    r.yaw_damping_ratio = Some(0.1);
    r.deflection_200lb_va_deg = Some(25.0);
    c.speeds.vmc_eas_ms = Some(60.0);
    c
}

#[test]
fn rudder_reversal_follows_the_five_conditions_of_25_353() {
    let c = transport();
    let t = yaw::rudder_reversal(&c).unwrap();
    let r = c.rudder.as_ref().unwrap();
    let cond = &alder_core::loading::conditions(&c)[0].name;
    let va: Vec<_> = t
        .cases
        .iter()
        .filter(|k| &k.condition == cond && k.speed == "VA")
        .collect();
    assert_eq!(va.len(), 5);
    let e = (-std::f64::consts::PI * 0.1 / 0.99_f64.sqrt()).exp();
    let k = r.sideslip_per_deflection;
    let d = 25.0;
    // Peaks of the sideslip, as multiples of k d.
    let want = [
        0.0,
        1.0 + e,
        -(1.0 + 2.0 * e + e * e),
        1.0 + 2.0 * e + 2.0 * e * e + e * e * e,
        -(1.0 + 2.0 * e + 2.0 * e * e + 2.0 * e * e * e + e * e * e * e),
    ];
    for (case, w) in va.iter().zip(want) {
        assert!((case.sideslip_deg - w * k * d).abs() < 1e-9, "{case:?}");
    }
    assert_eq!(va[4].rudder_deg, 0.0);
    assert_eq!(va[1].rudder_deg, -25.0);
    // Condition (b) by hand: F = q S (-a_d d - a beta).
    let fin = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Vtail)
        .unwrap();
    let a = r
        .cl_alpha_per_rad
        .unwrap_or_else(|| tail::helmbold_slope(fin.span_m * fin.span_m / fin.area_m2));
    let q = 0.5 * RHO * c.speeds.va_eas_ms.unwrap().powi(2) * fin.area_m2;
    let want_b = q * (-r.cl_delta_per_rad * d - a * want[1] * k * d).to_radians();
    assert!((va[1].ultimate_n - want_b).abs() < 1e-3 * want_b.abs());
    assert!(t.cases.iter().any(|k| k.speed == "VMC"));
}

#[test]
fn rudder_reversal_needs_the_powered_flag_and_damping() {
    let mut c = transport();
    c.rudder.as_mut().unwrap().powered = None;
    assert_eq!(
        yaw::rudder_reversal(&c).unwrap_err()[0].path,
        "rudder.powered"
    );
    let mut c = transport();
    c.rudder.as_mut().unwrap().yaw_damping_ratio = None;
    assert_eq!(
        yaw::rudder_reversal(&c).unwrap_err()[0].path,
        "rudder.yaw_damping_ratio"
    );
    let mut c = transport();
    c.speeds.vmc_eas_ms = Some(500.0);
    assert!(validate(&c)
        .iter()
        .any(|i| i.severity == Severity::Error && i.path == "speeds.vmc_eas_ms"));
}
