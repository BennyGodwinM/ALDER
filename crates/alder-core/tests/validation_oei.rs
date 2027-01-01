//! Validation of the engine-failure sideslip method of `milspec_oei` against public lateral-directional data.
//! Summary and limits: `docs/src/validation/engine-out.md`.
//!
//! NASA CR-2144 (Heffley and Jewell, 1972, NTRS 19730003312), Boeing 747: Table IX-3 (printed p. 229, mass and
//! flight conditions), Table IX-8 (p. 234, dimensional lateral-directional derivatives, body axes, primed) and
//! Table IX-10 (p. 236, rudder transfer function factors, SAS off). All numbers read from the page images.
//!
//! There is no public worked example of 3.3.3.6 here: the reference is an independent time integration of the
//! published derivatives with the yawing moment of a failed engine applied as a step.

use alder_core::contract::{Contract, Rudder};
use alder_core::milspec_oei::{compute, OeiResult};

const G_FT: f64 = 32.174;
const FT: f64 = 0.3048;
const LB: f64 = 4.448_221_615_260_5;
const SLUG_FT2: f64 = LB * FT;
const SPAN_FT: f64 = 195.68;

/// One flight condition: Table IX-3 (true speed, q, weight, inertias, angle of attack), IX-8, IX-10.
struct Fc {
    v: f64,
    q: f64,
    w: f64,
    ix: f64,
    iz: f64,
    ixz: f64,
    alpha_deg: f64,
    /// Y_v, L'_beta, N'_beta, L'_p, N'_p, L'_r, N'_r, Y*_dr, L'_dr, N'_dr.
    d: [f64; 10],
    /// IX-10 denominator: 1/T1 (spiral), 1/T2 (roll), dutch-roll damping ratio and frequency.
    den: [f64; 4],
}

#[rustfmt::skip]
// Table values such as L'_dr = 0.318 are data, not 1/pi.
#[allow(clippy::approx_constant)]
const CONDITIONS: [Fc; 10] = [
    Fc { v: 221.0, q: 58.1, w: 564_032.0, ix: 14.2e6, iz: 45.4e6, ixz: 870_050.0, alpha_deg: 8.5,
        d: [-0.0890, -1.33, 0.168, -0.975, -0.166, 0.327, -0.217, 0.0148, 0.0636, -0.151], den: [0.0427, 1.11, 0.0878, 0.735] },
    Fc { v: 278.0, q: 92.2, w: 564_032.0, ix: 14.2e6, iz: 45.4e6, ixz: 870_050.0, alpha_deg: 5.7,
        d: [-0.0997, -1.63, 0.247, -1.10, -0.125, 0.198, -0.229, 0.0182, 0.110, -0.233], den: [0.0465, 1.23, 0.107, 0.746] },
    Fc { v: 502.0, q: 300.0, w: 636_636.0, ix: 18.2e6, iz: 49.7e6, ixz: 970_056.0, alpha_deg: 3.1,
        d: [-0.143, -3.19, 0.810, -1.12, -0.0706, 0.379, -0.246, 0.0226, 0.254, -0.614], den: [0.0194, 1.23, 0.126, 1.06] },
    Fc { v: 726.0, q: 626.0, w: 636_636.0, ix: 18.2e6, iz: 49.7e6, ixz: 970_056.0, alpha_deg: 0.0,
        d: [-0.197, -5.45, 1.82, -1.47, -0.0214, 0.256, -0.344, 0.0213, 0.318, -0.970], den: [0.0205, 1.56, 0.153, 1.40] },
    Fc { v: 518.0, q: 170.0, w: 636_636.0, ix: 18.2e6, iz: 49.7e6, ixz: 970_056.0, alpha_deg: 6.8,
        d: [-0.0822, -2.05, 0.419, -0.652, -0.0701, 0.376, -0.140, 0.0131, 0.148, -0.391], den: [0.00903, 0.745, 0.0693, 0.863] },
    Fc { v: 674.0, q: 288.0, w: 636_636.0, ix: 18.2e6, iz: 49.7e6, ixz: 970_056.0, alpha_deg: 2.5,
        d: [-0.104, -2.96, 0.923, -0.804, -0.0531, 0.317, -0.193, 0.0142, 0.211, -0.616], den: [0.0108, 0.913, 0.0823, 1.07] },
    Fc { v: 830.0, q: 436.0, w: 636_636.0, ix: 18.2e6, iz: 49.7e6, ixz: 970_056.0, alpha_deg: 0.0,
        d: [-0.120, -4.12, 1.62, -0.974, -0.0157, 0.292, -0.232, 0.0124, 0.183, -0.922], den: [0.0103, 1.06, 0.0981, 1.31] },
    Fc { v: 678.0, q: 135.0, w: 636_636.0, ix: 18.2e6, iz: 49.7e6, ixz: 970_056.0, alpha_deg: 7.3,
        d: [-0.0488, -1.45, 0.404, -0.404, -0.0366, 0.312, -0.0963, 0.00777, 0.115, -0.331], den: [-0.00234, 0.462, 0.0568, 0.788] },
    Fc { v: 774.0, q: 177.0, w: 636_636.0, ix: 18.2e6, iz: 49.7e6, ixz: 970_056.0, alpha_deg: 4.6,
        d: [-0.0558, -3.05, 0.598, -0.465, -0.0318, 0.388, -0.115, 0.00729, 0.153, -0.475], den: [0.00730, 0.562, 0.0349, 0.947] },
    Fc { v: 871.0, q: 224.0, w: 636_636.0, ix: 18.2e6, iz: 49.7e6, ixz: 970_056.0, alpha_deg: 2.4,
        d: [-0.0606, -1.32, 0.971, -0.459, 0.00284, 0.280, -0.141, 0.00464, 0.100, -0.442], den: [-0.00777, 0.473, 0.0929, 1.02] },
];

/// State [beta, p, r, phi], body axes: matrix and the forcing of a unit yawing acceleration from an engine
/// (no rolling moment, with the Ixz coupling).
fn lateral(k: &Fc) -> ([[f64; 4]; 4], [f64; 4]) {
    let a = k.alpha_deg.to_radians();
    let [yv, lb, nb, lp, np, lr, nr, ..] = k.d;
    let m = [
        [yv, a.sin(), -a.cos(), G_FT / k.v * a.cos()],
        [lb, lp, lr, 0.0],
        [nb, np, nr, 0.0],
        [0.0, 1.0, a.tan(), 0.0],
    ];
    let (rz, rx) = (k.ixz / k.iz, k.ixz / k.ix);
    let r = 1.0 / (1.0 - rx * rz);
    (m, [0.0, rx * r, r, 0.0])
}

/// Unprimed yawing-moment derivatives per unit Iz: N_beta, N_r, |N_dr|.
fn unprimed(k: &Fc) -> (f64, f64, f64) {
    let [_, lb, nb, _, _, lr, nr, _, ldr, ndr] = k.d;
    let rz = k.ixz / k.iz;
    (nb - rz * lb, nr - rz * lr, (ndr - rz * ldr).abs())
}

/// Rudder arm from the published derivatives, `N_dr / Y_dr`, ft.
fn rudder_arm_ft(k: &Fc) -> f64 {
    let y_dr = k.d[7] * k.v * k.w / G_FT;
    unprimed(k).2 * k.iz / y_dr
}

/// Coefficients of `det(sI - m)`, ascending powers (Faddeev-LeVerrier).
fn charpoly(m: &[[f64; 4]; 4]) -> [f64; 5] {
    let mut c = [0.0; 5];
    c[4] = 1.0;
    let mut b = [[0.0; 4]; 4];
    for n in 1..=4 {
        for (i, row) in b.iter_mut().enumerate() {
            row[i] += c[5 - n];
        }
        let mut p = [[0.0; 4]; 4];
        for (i, row) in p.iter_mut().enumerate() {
            for (j, x) in row.iter_mut().enumerate() {
                *x = (0..4).map(|l| m[i][l] * b[l][j]).sum();
            }
        }
        c[4 - n] = -(0..4).map(|i| p[i][i]).sum::<f64>() / n as f64;
        b = p;
    }
    c
}

/// Peak |beta| and the fin angle `beta - r l / V` at that instant, from a step of the yawing acceleration.
/// `wings_level` holds p = phi = 0 (the ailerons keep the wings level).
fn step_peak(k: &Fc, accel: f64, wings_level: bool) -> (f64, f64) {
    let (mut m, mut b) = lateral(k);
    if wings_level {
        let (nb, nr, _) = unprimed(k);
        m = [
            [k.d[0], 0.0, -k.alpha_deg.to_radians().cos(), 0.0],
            [0.0; 4],
            [nb, 0.0, nr, 0.0],
            [0.0; 4],
        ];
        b = [0.0, 0.0, 1.0, 0.0];
    }
    let f = |x: [f64; 4]| {
        let mut dx = [0.0; 4];
        for (i, v) in dx.iter_mut().enumerate() {
            *v = (0..4).map(|j| m[i][j] * x[j]).sum::<f64>() + b[i] * accel;
        }
        dx
    };
    let add = |x: [f64; 4], d: [f64; 4], s: f64| {
        [
            x[0] + s * d[0],
            x[1] + s * d[1],
            x[2] + s * d[2],
            x[3] + s * d[3],
        ]
    };
    let (h, mut x, mut best) = (0.005, [0.0; 4], (0.0_f64, 0.0_f64));
    for _ in 0..6000 {
        let k1 = f(x);
        let k2 = f(add(x, k1, 0.5 * h));
        let k3 = f(add(x, k2, 0.5 * h));
        let k4 = f(add(x, k3, h));
        for (i, v) in x.iter_mut().enumerate() {
            *v += h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
        }
        if x[0].abs() > best.0 {
            best = (x[0].abs(), (x[0] - x[2] * rudder_arm_ft(k) / k.v).abs());
        }
    }
    best
}

const THRUST_N: f64 = 200_000.0;
const Y_ENGINE_M: f64 = 20.0;
const A_FIN: f64 = 3.0;
const FIN_AREA_M2: f64 = 70.0;
const RUDDER_DEG: f64 = 10.0;

/// ALDER on a contract whose rudder moment per radian and sideslip per rudder are those of the condition. The fin
/// area and arm are arbitrary: `cl_delta` is set so that `q S a_d l` equals the published `N_dr`.
fn alder(k: &Fc, zeta: f64) -> (OeiResult, f64, f64) {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let v_eas = (2.0 * k.q * LB / (FT * FT) / alder_core::atmosphere::RHO0).sqrt();
    c.speeds.va_eas_ms = Some(v_eas);
    c.speeds.vc_eas_ms = v_eas;
    let vt = c.surfaces.iter_mut().find(|s| s.name == "vtail").unwrap();
    vt.area_m2 = FIN_AREA_M2;
    vt.span_m = 10.0;
    vt.root_le_m = [30.0, 0.0, 0.0];
    let cg = alder_core::loading::conditions(&c)[0].cg_m[0];
    let l = 30.0 + 0.25 * (FIN_AREA_M2 / 10.0) - cg;
    c.propulsion.truncate(1);
    c.propulsion[0].position_m = [0.0, Y_ENGINE_M, 0.0];
    c.propulsion[0].thrust_n = Some(THRUST_N);
    let (nb, _, ndr) = unprimed(k);
    let n_dr = ndr * k.iz * SLUG_FT2;
    let q_pa = k.q * LB / (FT * FT);
    c.rudder = Some(Rudder {
        fuselage_cy_beta_per_rad: None,
        max_deflection_deg: 30.0,
        deflection_va_deg: Some(RUDDER_DEG),
        deflection_vc_deg: None,
        cl_delta_per_rad: n_dr / (q_pa * FIN_AREA_M2 * l),
        cl_alpha_per_rad: Some(A_FIN),
        return_at_overswing: false,
        sideslip_per_deflection: ndr / nb,
        yaw_damping_ratio: Some(zeta),
        deflection_200lb_va_deg: None,
        max_attainable_yaw_deg: None,
        powered: None,
    });
    let r = compute(&c, &|_| (2.5, -1.0)).unwrap();
    (r, q_pa, l)
}

fn force(r: &OeiResult, label: &str) -> f64 {
    r.cases
        .iter()
        .find(|k| k.label.contains(" VA, ") && k.label.contains(label))
        .unwrap_or_else(|| panic!("{label}"))
        .fin_force_n
}

/// Peak sideslip that ALDER's 3.3.3.6a fin force corresponds to, over the yaw-only equilibrium `N / N_beta`.
/// Also checks the three fin loads against their definitions.
fn alder_peak_ratio(k: &Fc, zeta: f64) -> f64 {
    let (r, q, l) = alder(k, zeta);
    let n = THRUST_N * Y_ENGINE_M;
    let beta_eq = n / (unprimed(k).0 * k.iz * SLUG_FT2);
    let beta_peak = force(&r, "rudder neutral") / (q * FIN_AREA_M2 * A_FIN);
    assert!((force(&r, "n = 2.25") - n / l).abs() < 1.0);
    let cl_delta = unprimed(k).2 * k.iz * SLUG_FT2 / (q * FIN_AREA_M2 * l);
    let restored = q * FIN_AREA_M2 * (A_FIN * beta_peak + cl_delta * RUDDER_DEG.to_radians());
    assert!((force(&r, "300 lb restoring rudder") - restored).abs() < 1.0);
    beta_peak / beta_eq
}

/// The derivatives were transcribed correctly: their characteristic polynomial is the published denominator.
#[test]
fn cr2144_denominators_are_reproduced() {
    for (i, k) in CONDITIONS.iter().enumerate() {
        let ours = charpoly(&lateral(k).0);
        let [t1, t2, z, w] = k.den;
        let (a, b) = ([t1 * t2, t1 + t2, 1.0], [w * w, 2.0 * z * w, 1.0]);
        let mut published = [0.0; 5];
        for (p, x) in a.iter().enumerate() {
            for (q, y) in b.iter().enumerate() {
                published[p + q] += x * y;
            }
        }
        for (p, q) in ours.iter().zip(&published) {
            assert!(
                (p - q).abs() < 0.015 * q.abs() + 0.001,
                "condition {}: {ours:?} vs {published:?}",
                i + 1
            );
        }
    }
}

/// The overshoot factor is exact for the sideslip-yaw model it comes from (wings level, step moment): with that
/// model's own damping ratio, peak over steady sideslip equals `1 + exp(-pi z / sqrt(1 - z^2))`. The yaw-only
/// equilibrium `N / N_beta` is 1 to 10 percent above that model's steady sideslip (conservative).
#[test]
fn overshoot_factor_is_exact_for_two_degrees_of_freedom() {
    for (i, k) in CONDITIONS.iter().enumerate() {
        let (nb, nr, _) = unprimed(k);
        let (yv, cos) = (k.d[0], k.alpha_deg.to_radians().cos());
        let det = yv * nr + cos * nb;
        let zeta = -(yv + nr) / (2.0 * det.sqrt());
        let accel = 0.01;
        let steady = accel * cos / det;
        let peak = step_peak(k, accel, true).0;
        let f_os = alder_peak_ratio(k, zeta);
        assert!(
            (peak / steady / f_os - 1.0).abs() < 1e-3,
            "condition {}: {} vs {f_os}",
            i + 1,
            peak / steady
        );
        let yaw_only = accel / nb;
        assert!(
            (1.0..1.11).contains(&(yaw_only / steady)),
            "condition {}: {}",
            i + 1,
            yaw_only / steady
        );
    }
}

/// ALDER as used (dutch-roll damping ratio) against the published airplane: conservative in all ten conditions,
/// with the fin's yaw-rate angle included in the reference.
#[test]
fn b747_engine_failure_sideslip_is_bounded() {
    let (nb_accel, mut tightest_level, mut tightest_free) = (0.01, f64::MAX, f64::MAX);
    for (i, k) in CONDITIONS.iter().enumerate() {
        let ours = alder_peak_ratio(k, k.den[2]);
        let beta_eq = nb_accel / unprimed(k).0;
        let (level, level_fin) = step_peak(k, nb_accel, true);
        let (free, free_fin) = step_peak(k, nb_accel, false);
        println!(
            "condition {}: ALDER {ours:.3}, wings level {:.3} (fin {:.3}), ailerons fixed {:.3} (fin {:.3}), rudder arm {:.0} ft ({:.2} b)",
            i + 1,
            level / beta_eq,
            level_fin / beta_eq,
            free / beta_eq,
            free_fin / beta_eq,
            rudder_arm_ft(k),
            rudder_arm_ft(k) / SPAN_FT,
        );
        assert!(ours > level / beta_eq && ours > free / beta_eq);
        tightest_level = tightest_level.min(ours / (level_fin / beta_eq));
        tightest_free = tightest_free.min(ours / (free_fin / beta_eq));
    }
    println!("smallest ALDER / fin angle: wings level {tightest_level:.3}, ailerons fixed {tightest_free:.3}");
    assert!(tightest_level > 1.0 && tightest_free > 1.0);
}

/// 3.3.3.6b lets the restoring rudder start at any time up to the maximum sideslip; ALDER adds it at the maximum.
/// That bounds the fin load for every start time: here the published airplane is flown with the rudder put in
/// over 0.2 s from start times 0 to 6 s (side force and yawing moment of the rudder included).
#[test]
fn restoring_rudder_start_time_is_bounded() {
    let delta = RUDDER_DEG.to_radians();
    for (i, k) in CONDITIONS.iter().enumerate() {
        let (r, q, _) = alder(k, k.den[2]);
        let bound = force(&r, "300 lb restoring rudder");
        let rudder_only = force(&r, "300 lb restoring rudder") - force(&r, "rudder neutral");
        let (nb, nr, ndr) = unprimed(k);
        let accel = THRUST_N * Y_ENGINE_M / (k.iz * SLUG_FT2);
        let cos = k.alpha_deg.to_radians().cos();
        let arm = rudder_arm_ft(k) / k.v;
        let mut worst = 0.0_f64;
        for start in 0..=24 {
            let t0 = f64::from(start) * 0.25;
            let d = |t: f64| delta * ((t - t0) / 0.2).clamp(0.0, 1.0);
            // Wings level: beta' = Yv beta - r + Y*dr d, r' = N_beta beta + N_r r + engine - N_dr d.
            let f = |x: (f64, f64), t: f64| {
                (
                    k.d[0] * x.0 - cos * x.1 + k.d[7] * d(t),
                    nb * x.0 + nr * x.1 + accel - ndr * d(t),
                )
            };
            let (h, mut x) = (0.005, (0.0, 0.0));
            for step in 0..3000 {
                let t = f64::from(step) * h;
                let a = f(x, t);
                let b = f((x.0 + 0.5 * h * a.0, x.1 + 0.5 * h * a.1), t + 0.5 * h);
                let c = f((x.0 + 0.5 * h * b.0, x.1 + 0.5 * h * b.1), t + 0.5 * h);
                let e = f((x.0 + h * c.0, x.1 + h * c.1), t + h);
                x.0 += h / 6.0 * (a.0 + 2.0 * b.0 + 2.0 * c.0 + e.0);
                x.1 += h / 6.0 * (a.1 + 2.0 * b.1 + 2.0 * c.1 + e.1);
                let fin = -(x.0 - x.1 * arm);
                let load = q * FIN_AREA_M2 * A_FIN * fin + rudder_only * d(t + h) / delta;
                worst = worst.max(load);
            }
        }
        println!(
            "condition {}: worst start gives {:.3} of ALDER",
            i + 1,
            worst / bound
        );
        assert!(worst < bound, "condition {}: {worst} vs {bound}", i + 1);
    }
}

/// Measured flight test: Douglas DC-3, right engine cut in the take-off configuration, controls held.
/// NACA TN 3088 (Assadourian and Harper, 1953; NTRS 19930083829). All values DIGITISED from page images.
///
/// * Figure 21(a), printed p. 55: the first sideslip peak with no corrective control is about 9.5 deg.
/// * Figure 21(b), p. 56: the rudder that holds the sideslip near zero after the same cut, about 10 deg.
/// * Figures 16 and 19, pp. 46 and 51: sideslip per rudder deflection in steady sideslips, 0.6 to 0.8.
/// * p. 11: oscillations damp to half amplitude in about one cycle (cruise), damping ratio 0.11.
///
/// ALDER's method is `f_os * sideslip_per_deflection * (rudder needed)`; flight data give all three inputs,
/// so no derivatives, inertia or thrust estimate enters.
#[test]
fn dc3_flight_test_peak_sideslip() {
    const MEASURED_DEG: f64 = 9.5;
    let peak_deg = |per_deflection: f64, rudder_needed_deg: f64| {
        let mut c = Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml"))
            .unwrap();
        let v = 110.0 * 0.447_04; // m/s, speed at the cut
        c.speeds.va_eas_ms = Some(v);
        c.speeds.vc_eas_ms = v;
        let vt = c.surfaces.iter_mut().find(|s| s.name == "vtail").unwrap();
        vt.area_m2 = FIN_AREA_M2;
        vt.span_m = 10.0;
        vt.root_le_m = [30.0, 0.0, 0.0];
        let cg = alder_core::loading::conditions(&c)[0].cg_m[0];
        let l = 30.0 + 0.25 * (FIN_AREA_M2 / 10.0) - cg;
        c.propulsion.truncate(1);
        c.propulsion[0].position_m = [0.0, Y_ENGINE_M, 0.0];
        c.propulsion[0].thrust_n = Some(THRUST_N);
        let q = 0.5 * alder_core::atmosphere::RHO0 * v * v;
        // cl_delta chosen so that the rudder which balances the failed engine is the measured one.
        let needed = rudder_needed_deg.to_radians();
        c.rudder = Some(Rudder {
            max_deflection_deg: 30.0,
            deflection_va_deg: Some(RUDDER_DEG),
            deflection_vc_deg: None,
            cl_delta_per_rad: THRUST_N * Y_ENGINE_M / (q * FIN_AREA_M2 * l * needed),
            cl_alpha_per_rad: Some(A_FIN),
            return_at_overswing: false,
            sideslip_per_deflection: per_deflection,
            yaw_damping_ratio: Some(0.11),
            powered: None,
            deflection_200lb_va_deg: None,
            max_attainable_yaw_deg: None,
            fuselage_cy_beta_per_rad: None,
        });
        let r = compute(&c, &|_| (2.5, -1.0)).unwrap();
        (force(&r, "rudder neutral") / (q * FIN_AREA_M2 * A_FIN)).to_degrees()
    };
    let (low, mid, high) = (peak_deg(0.6, 8.0), peak_deg(0.7, 10.0), peak_deg(0.8, 12.0));
    println!("ALDER {low:.1} / {mid:.1} / {high:.1} deg, measured {MEASURED_DEG}");
    // Central readings: about 25 percent above the flight test. The reading ranges reach from 14 percent
    // below to 70 percent above, so this is a coarse check.
    assert!((1.15..1.35).contains(&(mid / MEASURED_DEG)), "{mid}");
    assert!(low > 0.83 * MEASURED_DEG && high < 1.8 * MEASURED_DEG);
}

#[test]
fn power_only_engines_are_also_run_at_vmc() {
    // 3.3.3.5 and 3.3.3.6 start at the minimum take-off speed: 0.8 P / V is largest there.
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    for e in &mut c.propulsion {
        e.thrust_n = None;
        e.power_w = Some(2.0e6);
    }
    c.speeds.va_eas_ms = Some(100.0);
    c.speeds.vmc_eas_ms = None;
    let lim = |_| (3.0, -1.0);
    let without = compute(&c, &lim).unwrap();
    assert!(without.issues.iter().any(|i| i.path == "speeds.vmc_eas_ms"));
    c.speeds.vmc_eas_ms = Some(50.0);
    let with = compute(&c, &lim).unwrap();
    assert!(!with.issues.iter().any(|i| i.path == "speeds.vmc_eas_ms"));
    let largest = |r: &OeiResult, clause: &str| {
        r.cases
            .iter()
            .filter(|k| k.clause.ends_with(clause))
            .map(|k| k.fin_force_n)
            .fold(0.0, f64::max)
    };
    // Rudder neutral: the fin force follows the yawing moment, so twice the thrust at half the speed.
    let ratio = largest(&with, "3.3.3.6a") / largest(&without, "3.3.3.6a");
    assert!((ratio - 2.0).abs() < 1e-9, "{ratio}");
    assert!(with.cases.iter().any(|k| k.label.contains("VMC")));
}
