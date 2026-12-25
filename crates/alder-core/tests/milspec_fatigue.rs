use alder_core::milspec_fatigue::*;

fn usage() -> Usage {
    Usage {
        landings: 2000.0,
        vv_fps: Some(10.0),
        sigma_fps: Some(2.0),
        taxi_runs: 1500.0,
        catapults: 600.0,
        arrestments: 800.0,
        touch_and_go: 300.0,
        ground_air_ground: 1800.0,
        ..Default::default()
    }
}

fn sum(rows: &[Row], event: &str) -> f64 {
    rows.iter()
        .filter(|r| r.event == event)
        .map(|r| r.cycles)
        .sum()
}

#[test]
fn table_i_frequencies_sum_to_one_thousand_landings() {
    let (rows, _) = ground_spectrum(&usage()).unwrap();
    assert!((sum(&rows, "landing, non-flared") - 2000.0).abs() < 1e-9);
    let (rows, _) = ground_spectrum(&Usage {
        flared: true,
        ..usage()
    })
    .unwrap();
    assert!((sum(&rows, "landing, flared field") - 2000.0).abs() < 1e-9);
    // 4 ft/s row is 252 per 1000 and carries the drift note.
    let r = rows.iter().find(|r| r.level == "4 ft/s").unwrap();
    assert!((r.cycles - 504.0).abs() < 1e-9 && r.note.contains("drift"));
}

#[test]
fn non_flared_levels_follow_vv_plus_minus_k_sigma() {
    let (rows, _) = ground_spectrum(&usage()).unwrap();
    let r = rows
        .iter()
        .find(|r| r.level.starts_with("16.20") && r.level.contains("+ 3.1"))
        .unwrap();
    assert!((r.cycles - 4.0).abs() < 1e-9); // 2 per 1000 x 2 thousand
    assert!(rows
        .iter()
        .find(|r| r.level.contains("Vv + 0.31"))
        .unwrap()
        .note
        .contains("drift"));
}

#[test]
fn per_event_counts_follow_the_printed_rules() {
    let (rows, _) = ground_spectrum(&usage()).unwrap();
    assert!((sum(&rows, "hard braking") - 3000.0).abs() < 1e-9);
    assert!((sum(&rows, "pivoting") - 500.0).abs() < 1e-9);
    assert!((sum(&rows, "catapult buffing") - 1200.0).abs() < 1e-9);
    assert!((sum(&rows, "sudden gear extension") - 900.0).abs() < 1e-9);
    assert!((sum(&rows, "cabin pressurization") - 4000.0).abs() < 1e-9);
    let (a, t) = scatter_lives(10.0);
    assert_eq!((a, t), (40.0, 20.0));
}

#[test]
fn arrestment_rows_say_the_hook_force_is_the_horizontal_component() {
    // 3.7.2.2 sets the horizontal component of the hook force, not the resultant P.
    let (rows, _) = ground_spectrum(&usage()).unwrap();
    let hook: Vec<&Row> = rows.iter().filter(|r| r.clause == "3.7.2.2").collect();
    assert_eq!(hook.len(), 2);
    assert!(hook
        .iter()
        .all(|r| r.event.contains("horizontal hook force")));
    assert_eq!((hook[0].cycles, hook[1].cycles), (720.0, 80.0));
}

#[test]
fn non_flared_needs_sigma_and_negative_counts_are_rejected() {
    assert!(ground_spectrum(&Usage {
        sigma_fps: None,
        ..usage()
    })
    .is_err());
    assert!(ground_spectrum(&Usage {
        landings: -1.0,
        ..usage()
    })
    .is_err());
}

#[test]
fn exceedances_become_band_occurrences_and_a_seeded_sequence() {
    let pts = [
        (1.5, 100_000.0),
        (3.0, 8_000.0),
        (4.5, 600.0),
        (6.0, 40.0),
        (7.5, 2.0),
    ];
    let b = exceedance_to_bands(&pts, 6000.0).unwrap();
    assert_eq!(b.len(), 5);
    assert!((b[0].occurrences - 92_000.0 * 6.0).abs() < 1e-6);
    assert!((b[4].occurrences - 12.0).abs() < 1e-9 && b[4].upper == 7.5);
    // total occurrences equal the first exceedance count
    let tot: f64 = b.iter().map(|x| x.occurrences).sum();
    assert!((tot - 600_000.0).abs() < 1e-6);
    let s1 = flight_sequence(&b, 3000, 7);
    let s2 = flight_sequence(&b, 3000, 7);
    assert_eq!(s1, s2);
    assert_eq!(s1.iter().map(Vec::len).sum::<usize>(), 600_000);
    assert!(exceedance_to_bands(&[(1.0, 5.0), (2.0, 9.0)], 100.0).is_err());
}

#[test]
fn gust_usage_needs_four_percent() {
    assert!(gust_check(0.04).0 && !gust_check(0.03).0);
}

#[test]
fn a_flared_landing_type_uses_the_flared_column_of_table_i() {
    use alder_core::milspec_landing::LandingType;
    // Table I, 8866C p. 7: flared field landings are 10 to 1 ft/s, 0.5 per 1000 at 10 ft/s.
    let s = spectrum(&SpectrumInput {
        usage: Usage {
            landings: 2000.0,
            ..Default::default()
        },
        landing_type: Some(LandingType::Flared),
        ..Default::default()
    })
    .unwrap();
    let r = s.rows.iter().find(|r| r.level == "10 ft/s").unwrap();
    assert_eq!((r.event.as_str(), r.cycles), ("landing, flared field", 1.0));
    assert!(!s.rows.iter().any(|r| r.event == "landing, non-flared"));
    assert!(s.notes.iter().any(|n| n == FLARED_TYPE_NOTE));
}

#[test]
fn catapult_release_is_at_half_the_spotting_eccentricity() {
    // 8866C 3.7.1, p. 5.
    let (rows, _) = ground_spectrum(&usage()).unwrap();
    let r: Vec<&Row> = rows.iter().filter(|r| r.clause == "3.7.1c").collect();
    assert_eq!(r.len(), 2);
    assert!(r.iter().all(|r| r
        .level
        .contains("half the MIL-L-22589 spotting eccentricity")));
}
