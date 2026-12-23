//! MIL-A-8861B(AS) 3.3.3.1 to 3.3.3.3 (printed p. 17): the speeds of the sideslip and rudder-kick cases.

use alder_core::contract::Contract;
use alder_core::tail25::yaw_mil;

fn contract() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    c.speeds.va_eas_ms = Some(80.0);
    c.speeds.vc_eas_ms = 150.0;
    c.speeds.vd_eas_ms = 175.0;
    c.speeds.vf_eas_ms = None;
    c
}

fn speeds(c: &Contract, fighter_or_trainer: bool, clause: &str) -> Vec<f64> {
    let (cases, _, _) = yaw_mil(c, fighter_or_trainer).unwrap();
    let mut v: Vec<f64> = cases
        .iter()
        .filter(|k| k.clause.ends_with(clause))
        .map(|k| k.v_eas_ms)
        .collect();
    v.sort_by(f64::total_cmp);
    v.dedup();
    v
}

#[test]
fn steady_sideslip_runs_to_the_limit_speed() {
    assert_eq!(speeds(&contract(), false, "3.3.3.1"), [80.0, 175.0]);
}

#[test]
fn low_speed_kick_reaches_0_6_vh_or_vlf() {
    let mut c = contract();
    assert_eq!(speeds(&c, false, "3.3.3.2"), [90.0]);
    c.speeds.vf_eas_ms = Some(95.0);
    assert_eq!(speeds(&c, false, "3.3.3.2"), [95.0]);
}

#[test]
fn high_speed_kick_reaches_the_limit_speed_for_fighters_and_trainers() {
    assert_eq!(speeds(&contract(), true, "3.3.3.3"), [150.0, 175.0]);
    assert_eq!(speeds(&contract(), false, "3.3.3.3"), [150.0]);
}
