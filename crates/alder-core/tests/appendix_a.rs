//! Appendix A to Part 23 (A23.1 to A23.11): digitised Figures A1 and A2, minimum speeds, flight
//! conditions, unsymmetrical and tail loads, with values worked by hand.

use alder_core::appendix_a::{
    compute, figure_a1, figure_a1_cs23, figure_a2, misfits, FIGURE_A1, FIGURE_A1_CS23, FIGURE_A2,
    FIGURE_A2_CS23,
};
use alder_core::contract::{Aileron, Category, CertBasis, Contract, SurfaceKind};

const PSF: f64 = 4.448_221_615_260_5 / (0.3048 * 0.3048);
const KT: f64 = 1852.0 / 3600.0;
const G: f64 = 9.80665;

/// The example twin turned into a single-engine airplane that meets A23.1.
fn single() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    c.propulsion.truncate(1);
    for s in &mut c.surfaces {
        match s.name.as_str() {
            "wing" => s.span_m = 10.5,
            "htail" => s.span_m = 3.6,
            "vtail" => {
                s.area_m2 = 1.6;
                s.span_m = 1.6;
            }
            _ => {}
        }
    }
    c.speeds.va_eas_ms = Some(75.0);
    c
}

#[test]
fn digitised_charts_hit_their_points_interpolate_and_stop() {
    // Table points and the floors where the curves end.
    assert_eq!(figure_a1(17.5, 1.0), Some(1.055));
    assert_eq!(figure_a1(17.5, 1.5), Some(1.458));
    assert_eq!(figure_a1(92.5, 1.2), Some(1.0));
    assert_eq!(figure_a2(17.5, 1.0), Some(0.540));
    assert_eq!(figure_a2(102.5, 1.5), Some(0.5));
    // Midway in x and K: mean of the four neighbours.
    let v = figure_a1(20.0, 1.45).unwrap();
    assert!(
        (v - (1.370 + 1.458 + 1.298 + 1.383) / 4.0).abs() < 1e-9,
        "{v}"
    );
    // Outside the chart.
    assert!(figure_a1(4.9, 1.0).is_none());
    assert!(figure_a1(40.0, 1.51).is_none());
    assert!(figure_a2(40.0, 0.99).is_none());
}

/// The gust load increment is proportional to VC = K VC min, so every reading of both charts at one
/// `n1 W/S` (with n1 = 3.8) has to give the same `increment / K`: `n3 - 1` and `|n4| + 1`.
#[test]
fn digitised_charts_agree_with_each_other_within_two_percent() {
    for (i, (up, down)) in FIGURE_A1.iter().zip(&FIGURE_A2).enumerate() {
        let mut inc = Vec::new();
        for j in 0..6 {
            let k = 1.0 + 0.1 * j as f64;
            if up[j] > 1.0 {
                inc.push((3.8 * up[j] - 1.0) / k);
            }
            if down[j] > 0.5 {
                inc.push((3.8 * down[j] + 1.0) / k);
            }
        }
        let mean = inc.iter().sum::<f64>() / inc.len() as f64;
        for v in inc {
            assert!((v / mean - 1.0).abs() < 0.02, "row {i}: {v} vs {mean}");
        }
    }
}

#[test]
fn cs23_charts_are_self_consistent_and_close_to_the_us_drawing() {
    for (cs, us) in [(&FIGURE_A1_CS23, &FIGURE_A1), (&FIGURE_A2_CS23, &FIGURE_A2)] {
        for (a, b) in cs.iter().zip(us) {
            for (x, y) in a.iter().zip(b) {
                assert!((x - y).abs() < 0.07, "{x} {y}");
            }
        }
    }
    for (i, (up, down)) in FIGURE_A1_CS23.iter().zip(&FIGURE_A2_CS23).enumerate() {
        let mut inc = Vec::new();
        for j in 0..6 {
            let k = 1.0 + 0.1 * j as f64;
            if up[j] > 1.0 {
                inc.push((3.8 * up[j] - 1.0) / k);
            }
            if down[j] > 0.5 {
                inc.push((3.8 * down[j] + 1.0) / k);
            }
        }
        let mean = inc.iter().sum::<f64>() / inc.len() as f64;
        for v in inc {
            assert!((v / mean - 1.0).abs() < 0.05, "row {i}: {v} vs {mean}");
        }
    }
    assert!(figure_a1_cs23(17.5, 1.0).is_some());
}

#[test]
fn cs23_appendix_a_takes_both_torque_conditions() {
    let mut c = single();
    let far = compute(&c, Some(4)).unwrap();
    c.aircraft.cert_basis = CertBasis::Cs23;
    c.aircraft.cert_amendment = Some("Amdt 4".into());
    // AMC A23.1: the fin aspect ratio of CS-23 is h^2 / 2S, so the same fin still fits.
    let cs = compute(&c, Some(4)).unwrap();
    assert_eq!((cs.n1, cs.n2), (far.n1, far.n2));
    let propeller = far.engines.len();
    assert_eq!(cs.engines.len(), 2 * propeller);
    let (take_off, continuous) = (&cs.engines[0], &cs.engines[1]);
    assert!(take_off.engine.contains("take-off"));
    assert!((take_off.vertical_n - 0.75 * continuous.vertical_n).abs() < 1e-6);
}

#[test]
fn applicability_lists_the_new_exclusions() {
    assert!(misfits(&single()).is_empty(), "{:?}", misfits(&single()));
    let mut c = single();
    c.aircraft.layout = Some("tandem-wing".into());
    assert!(misfits(&c).iter().any(|w| w.contains("layout")));
    let mut c = single();
    c.aircraft.layout = Some("conventional_tail".into());
    assert!(misfits(&c).is_empty());
    let mut c = single();
    let mut canard = c.surfaces[1].clone();
    canard.kind = SurfaceKind::Canard;
    canard.name = "canard".into();
    c.surfaces.push(canard);
    assert!(misfits(&c).iter().any(|w| w.contains("canard")));
    let mut c = single();
    c.surfaces[1].area_m2 = 1.2; // volume coefficient 1.2 x 5.43 / (17 x 1.679) = 0.23
    c.surfaces[1].span_m = 2.0;
    assert!(misfits(&c).iter().any(|w| w.contains("volume coefficient")));
    let r = compute(&c, None).unwrap_err();
    assert!(r[0].message.contains("does not apply"));
}

#[test]
fn speeds_factors_and_conditions_match_hand_values() {
    let c = single();
    let r = compute(&c, Some(4)).unwrap();
    assert_eq!((r.n1, r.n2, r.n_flap), (3.8, -1.9, [1.9, 0.0]));
    // W/S = 2000 g / 17 m2 = 24.10 lb/ft2, n1 W/S = 91.57; VC min = 17 sqrt = 162.7 kt, VD min is
    // the relief 1.4 x VC min (24 sqrt = 229.7 kt is higher).
    let x = 3.8 * 2000.0 * G / 17.0 / PSF;
    let w = &r.weights[0];
    assert!((w.n1_ws_psf - x).abs() < 1e-9);
    assert!((w.min_speeds.va_ms - 15.0 * x.sqrt() * KT).abs() < 1e-9);
    assert!((w.min_speeds.vc_ms - 17.0 * x.sqrt() * KT).abs() < 1e-9);
    assert!((w.min_speeds.vd_ms - 1.4 * w.min_speeds.vc_ms).abs() < 1e-9);
    assert!((w.min_speeds.vf_ms - 11.0 * x.sqrt() * KT).abs() < 1e-9);
    // Above the ends of the curves: n3 = n1, n4 = n2, so no C or F condition.
    assert_eq!((w.n3, w.n4), (Some(3.8), Some(-1.9)));
    let labels: Vec<_> = r.conditions.iter().map(|k| k.label).collect();
    assert_eq!(labels, ["A", "D", "E", "G"]);
    // A: VA from CNA = CL max 1.5; wing load 1.05 n1 W. G: negative, factor 1.0.
    let a = &r.conditions[0];
    let va = (2.0 * 3.8 * 2000.0 * G / 17.0 / (1.225 * 1.5)).sqrt();
    assert!((a.v_eas_ms - va).abs() < 1e-3);
    assert!((a.wing_airload_n - 1.05 * 3.8 * 2000.0 * G).abs() < 1e-6);
    let alpha = 1.05 * 3.8 * 2000.0 * G / (0.5 * 1.225 * va * va * 17.0) / 5.0;
    assert!((a.chordwise_n.unwrap() - a.wing_airload_n * alpha.sin()).abs() < 1.0);
    let g = r.conditions.last().unwrap();
    assert!((g.wing_airload_n + 1.9 * 2000.0 * G).abs() < 1e-6);
    assert!((g.v_eas_ms - (2.0 * 1.9 * 2000.0 * G / 17.0 / 1.225).sqrt()).abs() < 1e-3);
    assert!(r.weights.len() == 2 && r.weights[1].mass_kg < 2000.0);
}

#[test]
fn light_wing_loading_gives_gust_conditions_and_flaps_add_theirs() {
    let mut c = single();
    for i in &mut c.mass.items {
        i.mass_kg *= 0.5;
    }
    c.mass.conditions.clear();
    c.aircraft.mtow_kg = 1000.0;
    c.speeds.vc_eas_ms = 70.0;
    c.speeds.va_eas_ms = Some(55.0);
    c.speeds.vf_eas_ms = Some(40.0);
    let r = compute(&c, None).unwrap();
    // x = 45.79, VC min = 59.18 m/s, K = 1.1829: between K 1.1 (1.0) and 1.2 (1.0192 at x).
    let w = &r.weights[0];
    let x = 3.8 * 1000.0 * G / 17.0 / PSF;
    let k = 70.0 / (17.0 * x.sqrt() * KT);
    assert!((w.k - k).abs() < 1e-9);
    let f = (x - 42.5) / 5.0;
    let col = |a: f64, b: f64| a + (b - a) * f;
    let want = col(1.0, 1.0) + (col(1.033, 1.012) - 1.0) * (k - 1.1) / 0.1;
    assert!((w.n3.unwrap() - want * 3.8).abs() < 1e-9, "{:?}", w.n3);
    let labels: Vec<_> = r.conditions.iter().map(|k| k.label).collect();
    assert!(labels.contains(&"C"));
    let flap: Vec<_> = r
        .conditions
        .iter()
        .filter(|k| k.label.starts_with("flaps"))
        .collect();
    assert_eq!(flap.len(), 2);
    assert_eq!((flap[0].n, flap[0].v_eas_ms, flap[1].n), (1.9, 40.0, 0.0));
}

#[test]
fn outside_the_charts_is_reported_not_guessed() {
    let mut c = single();
    c.speeds.vc_eas_ms = 140.0;
    c.speeds.vd_eas_ms = 200.0;
    let r = compute(&c, Some(4)).unwrap();
    assert_eq!(r.weights[0].n3, None);
    assert!(r.issues.iter().any(|i| i.message.contains("outside")));
    // A speed below the minimum is an error.
    let mut c = single();
    c.speeds.va_eas_ms = Some(60.0);
    let r = compute(&c, Some(4)).unwrap();
    assert!(r.issues.iter().any(|i| i.path == "speeds.va_eas_ms"));
}

#[test]
fn unsymmetrical_wing_aileron_torsion_tail_and_engine() {
    let mut c = single();
    c.aileron = Some(Aileron {
        eta_start: 0.5,
        eta_end: 1.0,
        max_deflection_deg: 20.0,
        max_deflection_va_deg: None,
        cl_delta_per_rad: 0.1,
        cl_p: -0.4,
        section_cm_delta_per_rad: None,
    });
    c.surfaces[0].cm_ac = Some(-0.05);
    let r = compute(&c, Some(4)).unwrap();
    let w = 2000.0 * G;
    let half = 0.5 * 1.05 * 3.8 * w;
    assert!((r.unsymmetrical.loaded_side_n - half).abs() < 1e-6);
    assert!((r.unsymmetrical.other_side_n - 0.7 * half).abs() < 1e-6);
    // A23.9(c)(4): delta p = 40, da = (75/90) 40 = 33.33, db = 0.5 (75/125) 40 = 12.
    let a = r.aileron.as_ref().unwrap();
    assert!((a.delta_a_deg - 33.333_333).abs() < 1e-5);
    assert!((a.delta_b_deg - 12.0).abs() < 1e-9);
    let k = (-0.05 - 0.06) * 125.0f64.powi(2) / ((-0.05 - 0.166_666_67) * 90.0f64.powi(2));
    assert!((a.k - k).abs() < 1e-6, "{} {k}", a.k);
    assert!(a.k < 1.0 && a.critical_speed == "VC");
    assert!((a.delta_deg - 16.666_667).abs() < 1e-5);
    assert!((a.per_side_n - 0.75 * half).abs() < 1e-6);
    // Basic torsion q cm int c^2 dy over the semi-span, plus/minus q 0.01 delta over the aileron.
    let cr = 2.0 * 17.0 / (10.5 * 1.5);
    let c2 = |e0: f64, e1: f64| {
        let n = 100_000;
        (0..n)
            .map(|i| {
                let e = e0 + (e1 - e0) * (i as f64 + 0.5) / n as f64;
                (cr * (1.0 - 0.5 * e)).powi(2)
            })
            .sum::<f64>()
            * (e1 - e0)
            * 5.25
            / n as f64
    };
    let q = 0.5 * 1.225 * 90.0 * 90.0;
    let basic = q * -0.05 * c2(0.0, 1.0);
    let inc = q * 0.01 * a.delta_deg * c2(0.5, 1.0);
    assert!((a.torsion_up_side_nm - (basic + inc)).abs() < 0.5);
    assert!((a.torsion_down_side_nm - (basic - inc)).abs() < 0.5);
    // Tail: w = 4.8 + 0.534 x lb/ft2 times the speed factor (90 / VC min)^2.
    let x = 3.8 * w / 17.0 / PSF;
    let f = (90.0 / (17.0 * x.sqrt() * KT)).powi(2);
    assert!((r.speed_factor - f).abs() < 1e-9);
    let h = r.tail.iter().find(|t| !t.vertical).unwrap();
    let wh = (4.8 + 0.534 * x) * PSF * f;
    assert!((h.load_n - wh * 3.6).abs() < 1e-6);
    let [one, other] = h.unsymmetrical_n.unwrap();
    assert!((one - 0.5 * h.load_n).abs() < 1e-9 && (other - 0.65 * one).abs() < 1e-9);
    let v = r.tail.iter().find(|t| t.vertical).unwrap();
    assert!((v.load_n - 0.534 * x * PSF * f * 1.6).abs() < 1e-6); // x > 47: linear branch
    assert_eq!(r.aft_attachment_side_n, Some(v.load_n));
    // Figure A7 with E = 0.3 m / (3.6 / 3.6) = 0.30 at d' = 0.25.
    let k = r
        .chordwise
        .iter()
        .find(|k| k.surface == "htail" && k.d == 0.25)
        .unwrap();
    assert!((k.p1_pa - 2.0 * wh * (2.0 - 0.3 - 0.75) / 0.7).abs() < 1e-6);
    assert!((k.p2_pa - 2.0 * wh * 0.05).abs() < 1e-6);
    // Leading 10 percent raised by 50 percent, total unchanged: integrate the piecewise shape.
    let le = r
        .leading_edge
        .iter()
        .find(|k| k.surface == "htail")
        .unwrap();
    let (p1, p2) = (2.0 * wh * 1.7 / 0.7, 2.0 * wh * -0.7);
    let p = |x: f64| {
        if x < 0.7 {
            p1 + (p2 - p1) * x / 0.7
        } else {
            p2 * (1.0 - x) / 0.3
        }
    };
    let n = 200_000;
    let total: f64 = (0..n)
        .map(|i| {
            let x = (i as f64 + 0.5) / n as f64;
            p(x) * if x < 0.1 { 1.5 } else { le.aft_factor }
        })
        .sum::<f64>()
        / n as f64;
    assert!((total / wh - 1.0).abs() < 1e-6, "{total} {wh}");
    assert!((le.p_le_pa - 1.5 * p1).abs() < 1e-6);
    // Engine: 190 kW at 2575 rpm = 704.6 N m, factor 2; side 1.47 x 190 kg.
    let e = &r.engines[0];
    // The example gives max_continuous_rpm but no rpm: no torque, and it says so.
    assert_eq!(e.torque_nm, None);
    assert!(r.not_computed.iter().any(|n| n.contains("torque")));
    assert!((e.side_n - 1.47 * 190.0 * G).abs() < 1e-6);
    c.propulsion[0].rpm = Some(2575.0);
    let r = compute(&c, Some(4)).unwrap();
    let t = 2.0 * 190_000.0 / (2575.0 * std::f64::consts::PI / 30.0);
    assert!((r.engines[0].torque_nm.unwrap() - t).abs() < 1e-6);
    assert!((r.engines[0].vertical_n - 3.8 * 190.0 * G).abs() < 1e-6);
    // Acrobatic: 60 percent other side, 50 percent tail, side factor 2.
    c.aircraft.category = Category::GaAerobatic;
    let r = compute(&c, Some(6)).unwrap();
    assert_eq!(r.n1, 6.0);
    assert_eq!(r.unsymmetrical.other_fraction, 0.6);
    assert_eq!(r.engines[0].side_factor, 2.0);
    assert_eq!(r.engines[0].torque_factor, Some(1.33));
    let h = r.tail.iter().find(|t| !t.vertical).unwrap();
    let [one, other] = h.unsymmetrical_n.unwrap();
    assert!((other - 0.5 * one).abs() < 1e-9);
}
