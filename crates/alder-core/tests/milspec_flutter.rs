use alder_core::milspec_flutter::*;

#[test]
fn sea_level_equivalent_airspeed_is_mach_times_a0() {
    assert!((eas(0.0, 0.8) - 0.8 * 340.294).abs() < 0.1);
    assert!(eas(10_000.0, 0.8) < eas(0.0, 0.8));
}

#[test]
fn required_boundaries_are_fifteen_percent_beyond_the_limit_point() {
    let p = parse_points("a, 0, 0.8, 320, 0.95, 0.035\nb, 5000, 0.9\n").unwrap();
    let r = envelope(&p).unwrap();
    let vl = eas(0.0, 0.8);
    assert!((r[0].req_eas_const_mach_mps - 1.15 * vl).abs() < 1e-9);
    assert!((r[0].req_mach_const_alt - 0.92).abs() < 1e-12);
    // 320 / 272.2 - 1 = 17.6 % and 0.95 / 0.8 - 1 = 18.75 %: both pass, damping 0.035 passes.
    assert_eq!(r[0].pass, Some(true));
    assert_eq!(r[1].pass, None);
}

#[test]
fn a_short_margin_or_low_damping_fails() {
    let r = envelope(&parse_points("a, 0, 0.8, 300, -, 0.04\nb, 0, 0.8, -, 0.95, 0.02\n").unwrap())
        .unwrap();
    assert_eq!(r[0].pass, Some(false)); // 300/272.2 = 10.2 %
    assert_eq!(r[1].pass, Some(false)); // damping below 0.03
    assert_eq!(r[1].damping_ok, Some(false));
}

#[test]
fn balance_weight_loads_and_frequency_rule() {
    let b = balance_weight(2.0, Some(30.0)).unwrap();
    assert!((b.normal_limit_n - 100.0 * 9.80665 * 2.0).abs() < 1e-9);
    assert!((b.inplane_repeated_n - 30.0 * 9.80665 * 2.0).abs() < 1e-9);
    assert_eq!(b.min_weight_hz, Some(60.0));
    assert!(balance_weight(0.0, None).is_err());
    assert_eq!(vibroacoustic(1000.0, 50.0), (1500.0, 100.0));
}

#[test]
fn bad_files_name_the_line() {
    assert!(parse_points("a, 0\n").unwrap_err().contains("line 1"));
    assert!(parse_points("a, x, 0.8\n")
        .unwrap_err()
        .contains("not a number"));
    assert!(envelope(&[]).is_err());
}
