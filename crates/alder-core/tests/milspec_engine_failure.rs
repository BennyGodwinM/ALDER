//! MIL-A-8861B(AS) 3.3.3.6 (printed p. 18): the thrust of the operating engines. Normal-rated power,
//! and take-off power at speeds up to V_SL (landing-configuration stall speed).
use alder_core::contract::Contract;
use alder_core::milspec::{self, MilClass};
use alder_core::milspec_oei::{compute, OeiResult};

fn contract() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    for p in c.propulsion.iter_mut() {
        p.thrust_n = Some(30_000.0);
    }
    c
}

fn run(c: &Contract) -> OeiResult {
    compute(c, &milspec::load_factors(MilClass::Vp, None)).unwrap()
}

#[test]
fn the_larger_of_the_thrust_ratings_is_lost() {
    let mut c = contract();
    assert_eq!(run(&c).cases[0].yaw_moment_nm, 30_000.0 * 6.0);
    for p in c.propulsion.iter_mut() {
        p.max_continuous_thrust_n = Some(35_000.0);
    }
    assert_eq!(run(&c).cases[0].yaw_moment_nm, 35_000.0 * 6.0);
    // maximum continuous thrust alone is the normal rating: computed, not skipped
    for p in c.propulsion.iter_mut() {
        p.thrust_n = None;
    }
    assert_eq!(run(&c).cases[0].yaw_moment_nm, 35_000.0 * 6.0);
}

#[test]
fn speeds_up_to_vsl_ask_for_take_off_power() {
    let said = |c: &Contract| {
        run(c)
            .issues
            .iter()
            .any(|i| i.message.starts_with("3.3.3.6: VMC"))
    };
    let mut c = contract();
    c.speeds.vs0_eas_ms = Some(50.0);
    c.speeds.vmc_eas_ms = Some(60.0);
    assert!(!said(&c));
    c.speeds.vmc_eas_ms = Some(48.0);
    assert!(said(&c));
    assert!(run(&c)
        .assumptions
        .iter()
        .any(|a| a.contains("take-off power up to V_SL")));
}
