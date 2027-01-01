//! Continuous turbulence of 14 CFR 25.341(b) on the modal strip model of [`crate::gustdyn`].
//!
//! Source: 14 CFR Part 25, 1 Jan 2017 edition, printed pp. 428-429 (govinfo PDF pp. 45-46), read
//! from the rendered pages:
//!
//! * (b)(1) `P_L = P_L-1g +/- U_sigma A_bar`.
//! * (b)(2) `A_bar = sqrt( integral_0^inf |H(Omega)|^2 Phi(Omega) dOmega )`, `H` the frequency response
//!   from the turbulence velocity to the load, `Omega` in radians per foot, and the normalised power
//!   spectral density `Phi(Omega) = L/pi (1 + 8/3 (1.339 Omega L)^2) / (1 + (1.339 Omega L)^2)^(11/6)`
//!   with the scale of turbulence `L = 2500 ft`.
//! * (b)(3) `U_sigma` in feet per second true airspeed: between VB and VC `U_sigma = U_sigma_ref Fg`
//!   with `U_sigma_ref` varying linearly with altitude from 90 fps (TAS) at sea level to 79 fps at
//!   24,000 ft and constant at 79 fps up to 60,000 ft; at VD half of that; linear interpolation in
//!   between VC and VD. `Fg` is the flight profile alleviation factor of 25.341(a)(6).
//! * (b)(3)(iv) positive and negative incremental loads are both considered.
//!
//! The frequency response comes from the state-space model (rigid heave plus the elastic modes of
//! `[[flexible]]`) at `omega = Omega V` with `V` the true airspeed, and is integrated by the
//! trapezoid rule on a logarithmic grid refined around each elastic frequency. The model is that of
//! `alder gust` (indicial or quasi-steady strip lift; pitch and tail only with `[longitudinal]`), so this is
//! not a 25.341(b) means of compliance (two-dimensional lift functions, no system non-linearities
//! (b)(4)/(5); lateral turbulence is [`crate::gustlat::compute_turbulence`]).
//! The correlated (equiprobable) load set of AC 25.341-1 (12/12/14) para 6.3.2.3 is also given:
//! `rho_ij = integral Phi Re[h_i h_j*] dOmega / (A_i A_j)` and `P_Lj = P_1g +/- U_sigma rho_ij A_j`.
//! The speeds are VB, VC, VD and the point halfway between VC and VD (`CD`), where
//! `U_sigma` is 0.75 of its value at VC.

use crate::contract::{Contract, Issue};
use crate::gust25::{compute_with_cases, DynCase, Trim1g};
use crate::gustdyn::{self, DynInputs};
use crate::units::*;
use crate::vn::warn;
use std::f64::consts::PI;

pub const CLAUSE_SET: &str = "14 CFR 25.341(b) (14 CFR edition of 1 Jan 2017): continuous turbulence, von Karman spectrum, on a modal strip model (indicial lift unless quasi-steady is asked for); not a full 25.341 compliance method";

/// Scale of turbulence `L` (ft), 25.341(b)(2).
pub const L_FT: f64 = 2500.0;

/// Normalised power spectral density of 25.341(b)(2), per radian per foot.
pub fn phi(omega_per_ft: f64) -> f64 {
    let x = 1.339 * omega_per_ft * L_FT;
    let x2 = x * x;
    L_FT / PI * (1.0 + 8.0 / 3.0 * x2) / (1.0 + x2).powf(11.0 / 6.0)
}

/// Reference turbulence intensity (ft/s TAS), 25.341(b)(3)(i): 90 at sea level to 79 at 24,000 ft,
/// then constant (to 60,000 ft, and held above).
pub fn u_sigma_ref_fps(alt_ft: f64) -> f64 {
    let a = alt_ft.clamp(0.0, 24_000.0);
    90.0 - 11.0 * a / 24_000.0
}

/// Factor on `U_sigma` by speed point: 1 at VB and VC, 0.75 halfway to VD, 0.5 at VD.
pub fn speed_factor(label: &str) -> f64 {
    match label {
        "D" => 0.5,
        "CD" => 0.75,
        _ => 1.0,
    }
}

/// Angular frequencies (rad/ft) at which to evaluate: a logarithmic grid and a dense band around
/// each elastic frequency (`freqs_hz`) at true airspeed `v_tas_ms`.
fn grid(freqs_hz: &[f64], v_tas_ms: f64) -> Vec<f64> {
    let (lo, hi) = (1e-6_f64, 10.0_f64);
    let n = 250.0 * (hi / lo).log10();
    let mut g: Vec<f64> = (0..=n as usize)
        .map(|i| lo * (hi / lo).powf(i as f64 / n))
        .collect();
    let v_fps = m_to_ft(v_tas_ms);
    for f in freqs_hz {
        let om0 = 2.0 * PI * f / v_fps;
        for i in 0..=300 {
            g.push(om0 * 0.8 * (1.25f64 / 0.8).powf(i as f64 / 300.0));
        }
    }
    g.sort_by(|a, b| a.total_cmp(b));
    g.dedup();
    g
}

/// `A_bar` of every output of the model per ft/s of turbulence velocity, at true airspeed
/// `v_tas_ms`: `sqrt(integral |H|^2 Phi dOmega)`.
pub fn a_bar(model: &gustdyn::Model, v_tas_ms: f64) -> Vec<f64> {
    a_bar_and_correlation(model, v_tas_ms).0
}

/// `A_bar` of every output and the matrix of correlation coefficients of AC 25.341-1 para 6.3.2.3,
/// `rho_ij = integral Phi Re[h_i h_j*] dOmega / (A_i A_j)`.
pub fn a_bar_and_correlation(model: &gustdyn::Model, v_tas_ms: f64) -> (Vec<f64>, Vec<Vec<f64>>) {
    let om = grid(&model.freqs_hz, v_tas_ms);
    let v_fps = m_to_ft(v_tas_ms);
    let no = model.outputs.len();
    // cov[i][j] = integral Phi Re[h_i conj(h_j)] dOmega, h per ft/s of gust.
    let mut cov = vec![vec![0.0; no]; no];
    let mut prev: Option<(f64, Vec<Vec<f64>>)> = None;
    let fps = 0.3048;
    for &o in &om {
        // omega in rad/s from Omega in rad/ft; a gust of 1 m/s -> per ft/s multiply by 0.3048.
        let h = gustdyn::response(model, o * v_fps);
        let w = phi(o) * fps * fps;
        let f: Vec<Vec<f64>> = (0..no)
            .map(|i| {
                (0..no)
                    .map(|j| w * (h[i].0 * h[j].0 + h[i].1 * h[j].1))
                    .collect()
            })
            .collect();
        if let Some((o0, f0)) = &prev {
            for i in 0..no {
                for j in 0..no {
                    cov[i][j] += 0.5 * (f0[i][j] + f[i][j]) * (o - o0);
                }
            }
        }
        prev = Some((o, f));
    }
    let abar: Vec<f64> = (0..no).map(|i| cov[i][i].sqrt()).collect();
    let rho = (0..no)
        .map(|i| {
            (0..no)
                .map(|j| cov[i][j] / (abar[i] * abar[j]))
                .collect::<Vec<f64>>()
        })
        .collect();
    (abar, rho)
}

#[derive(Clone, Debug, PartialEq)]
pub struct TurbChannel {
    pub name: &'static str,
    pub unit: &'static str,
    pub altitude_m: f64,
    pub fg: f64,
    /// Limit turbulence intensity (ft/s TAS).
    pub u_sigma_fps: f64,
    /// RMS ratio of the load to the turbulence velocity (unit per ft/s), flexible model.
    pub a_bar: f64,
    /// `U_sigma A_bar`: the limit increment (positive and negative).
    pub limit_increment: f64,
    /// Same model without the elastic modes, at the same altitude.
    pub rigid_a_bar: f64,
    pub rigid_limit_increment: f64,
    /// Equiprobable correlated load set (AC 25.341-1 para 6.3.2.3) when this quantity is at its limit:
    /// `U_sigma rho_ij A_j` for every channel `j` of the row, in row order (the own entry is the limit).
    pub correlated: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TurbRow {
    pub condition: String,
    pub mass_kg: f64,
    /// "B", "C", "CD" (halfway between VC and VD) or "D".
    pub label: String,
    pub v_eas_ms: f64,
    pub source: String,
    pub channels: Vec<TurbChannel>,
    /// Limit increment of the discrete gust (25.341(a)) for the same quantity, when requested.
    pub discrete_limit_increment: Vec<Option<f64>>,
}

/// Continuous turbulence with a speed-control device extended (25.373(a)).
#[derive(Clone, Debug, PartialEq)]
pub struct TurbDeviceRow {
    pub device: String,
    /// Increments over 1 g. Points "DD" and "CDD": the device's maximum speed and halfway from VC to it.
    pub row: TurbRow,
    pub one_g: Trim1g,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TurbResult {
    pub clause_set: String,
    pub fg_sea_level: f64,
    pub rows: Vec<TurbRow>,
    /// Rows with each speed-control device of `[high_lift]` extended.
    pub devices: Vec<TurbDeviceRow>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

/// Compute the continuous turbulence loads. With `with_discrete` the discrete gust limit of the
/// same quantity is added to every row (and the larger one governs).
pub fn compute(
    c: &Contract,
    with_discrete: bool,
    unsteady: bool,
) -> Result<TurbResult, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, with_discrete, unsteady))
}

fn compute_rules(
    c: &Contract,
    with_discrete: bool,
    unsteady: bool,
) -> Result<TurbResult, Vec<Issue>> {
    let g = compute_with_cases(c, unsteady)?;
    let mut issues = g.issues.clone();
    // The rigid-heave warning of gust25 does not apply here; keep the data warnings only.
    issues.retain(|i| i.path != "gust");
    issues.extend(crate::gustnacelle::rigid_mount_warning(c));
    let model_note = if c.longitudinal.is_some() {
        "modal strip model (wing, plus rigid pitch and horizontal tail from [longitudinal])"
    } else {
        "wing-only modal model (no tail or rigid pitch without [longitudinal])"
    };
    issues.push(warn(
        "turbulence",
        format!("{model_note} with two-dimensional indicial (or, with --quasi-steady, quasi-steady) lift: three-dimensional unsteady aerodynamics, fuselage flexibility and system non-linearities (25.341(b)(4), (5)) are not modelled (lateral turbulence is `alder turbulence --lateral`), so this is not a 25.341(b) means of compliance"),
        "Run the continuous turbulence analysis of 25.341(b) with the full aeroelastic model before certification; use these values to size and to check that model.",
    ));
    let discrete = if with_discrete {
        crate::gust25::dynamic_rows_for(c, &g.cases)
    } else {
        Vec::new()
    };
    let mut rows = Vec::new();
    for case in &g.cases {
        rows.push(row_for(case, &discrete));
    }
    let mut devices = Vec::new();
    for d in &g.device_cases {
        let cases: Vec<DynCase> = d.cases.iter().map(|(k, _)| k.clone()).collect();
        let discrete = if with_discrete {
            crate::gust25::device_rows(std::slice::from_ref(d))
                .into_iter()
                .map(|r| r.row)
                .collect()
        } else {
            Vec::new()
        };
        for (case, (_, one_g)) in cases.iter().zip(&d.cases) {
            devices.push(TurbDeviceRow {
                device: d.device.clone(),
                row: row_for(case, &discrete),
                one_g: *one_g,
            });
        }
    }
    let mut assumptions = vec![
        "Turbulence: 25.341(b)(2) von Karman spectrum, L = 2500 ft, A_bar = sqrt(integral |H|^2 Phi dOmega) integrated on a logarithmic grid (250 points per decade from 1e-6 to 10 rad/ft) with a dense band around each elastic frequency; Omega = omega / V with V the true airspeed.".to_string(),
        "Turbulence intensity (b)(3): U_sigma_ref 90 ft/s TAS at sea level to 79 ft/s at 24,000 ft, constant above; U_sigma = U_sigma_ref Fg from VB to VC, half at VD, linear between VC and VD (0.75 at the point CD). Fg as for the discrete gust. Evaluated at sea level, the design altitude and Zmo; the largest limit increment governs. Positive and negative loads are equal (linear model).".to_string(),
    ];
    crate::gust25::dynamic_notes(c, unsteady, &mut assumptions);
    assumptions.push(crate::flight_effects::slope_note(
        c,
        "the turbulence response",
    ));
    if !devices.is_empty() {
        crate::gust25::device_notes(c, &mut assumptions);
    }
    if with_discrete {
        assumptions.push("The discrete gust limit increments are those of `alder gust` (tuned gradient, same model); the larger of the two criteria governs each quantity.".into());
    }
    Ok(TurbResult {
        clause_set: CLAUSE_SET.to_string(),
        fg_sea_level: g.fg_sea_level,
        rows,
        devices,
        assumptions,
        issues,
    })
}

fn row_for(case: &DynCase, discrete: &[crate::gust25::DynRow]) -> TurbRow {
    let mut best: Vec<Option<TurbChannel>> = Vec::new();
    for alt in &case.altitudes {
        let alt_ft = m_to_ft(alt.altitude_m);
        let u_sigma = u_sigma_ref_fps(alt_ft) * alt.fg * case.speed_factor;
        let flex_model = gustdyn::build(&alt.inputs);
        let rigid_in = DynInputs {
            modes: Vec::new(),
            ..alt.inputs.clone()
        };
        let rigid_model = gustdyn::build(&rigid_in);
        let (af, rho) = a_bar_and_correlation(&flex_model, alt.v_tas_ms);
        let ar = a_bar(&rigid_model, alt.v_tas_ms);
        if best.is_empty() {
            best = vec![None; af.len()];
        }
        for (i, slot) in best.iter_mut().enumerate() {
            let ch = TurbChannel {
                name: flex_model.outputs[i].name,
                unit: flex_model.outputs[i].unit,
                altitude_m: alt.altitude_m,
                fg: alt.fg,
                u_sigma_fps: u_sigma,
                a_bar: af[i],
                limit_increment: u_sigma * af[i],
                rigid_a_bar: ar[i],
                rigid_limit_increment: u_sigma * ar[i],
                correlated: (0..af.len()).map(|j| u_sigma * rho[i][j] * af[j]).collect(),
            };
            if slot
                .as_ref()
                .is_none_or(|b| ch.limit_increment > b.limit_increment)
            {
                *slot = Some(ch);
            }
        }
    }
    let channels: Vec<TurbChannel> = best.into_iter().flatten().collect();
    let discrete_limit_increment = channels
        .iter()
        .map(|ch| {
            discrete
                .iter()
                .find(|d| d.condition == case.condition && d.label == case.label)
                .and_then(|d| d.channels.iter().find(|x| x.flexible.name == ch.name))
                .map(|x| x.flexible.peak())
        })
        .collect();
    TurbRow {
        condition: case.condition.clone(),
        mass_kg: case.mass_kg,
        label: case.label.clone(),
        v_eas_ms: case.v_eas_ms,
        source: case.source.clone(),
        channels,
        discrete_limit_increment,
    }
}

pub fn to_json(r: &TurbResult) -> String {
    use crate::contract::Severity;
    use serde_json::json;
    let channels = |w: &TurbRow| {
        w.channels.iter().zip(w.discrete_limit_increment.iter()).map(|(ch, d)| json!({
            "quantity": ch.name, "unit": ch.unit, "altitude_m": ch.altitude_m, "fg": ch.fg,
            "u_sigma_fps_tas": ch.u_sigma_fps, "a_bar_per_fps": ch.a_bar,
            "limit_increment": ch.limit_increment,
            "rigid_a_bar_per_fps": ch.rigid_a_bar, "rigid_limit_increment": ch.rigid_limit_increment,
            "flexibility_ratio": ch.a_bar / ch.rigid_a_bar,
            "correlated_loads": ch.correlated,
            "discrete_limit_increment": d,
            "governing": d.map(|x| if x >= ch.limit_increment {"discrete gust 25.341(a)"} else {"continuous turbulence 25.341(b)"}),
        })).collect::<Vec<_>>()
    };
    let v = json!({
        "clause_set": r.clause_set, "fg_sea_level": r.fg_sea_level,
        "assumptions": r.assumptions,
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "rows": r.rows.iter().map(|w| json!({
            "condition": w.condition, "mass_kg": w.mass_kg, "point": w.label,
            "v_eas_ms": w.v_eas_ms, "modes_source": w.source,
            "clause": "25.341(b), modal strip model",
            "channels": channels(w),
        })).collect::<Vec<_>>(),
        "speed_devices": r.devices.iter().map(|d| json!({
            "speed_device": d.device, "condition": d.row.condition, "mass_kg": d.row.mass_kg,
            "point": d.row.label, "v_eas_ms": d.row.v_eas_ms, "modes_source": d.row.source,
            "clause": "25.373(a), 25.341(b)",
            "one_g": d.one_g.json(),
            "channels": channels(&d.row).into_iter().zip(&d.row.channels).map(|(mut j, ch)| {
                d.one_g.add_totals(&mut j, ch.name, ch.unit, ch.limit_increment);
                j
            }).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    TurbRow { label, source }
    TurbDeviceRow { row }
    TurbResult { clause_set, rows, devices, assumptions, issues }
}
crate::cs_result!(TurbResult);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gustdyn::{build, Planform, STRIPS};

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b} (tol {tol})");
    }

    #[test]
    fn psd_integrates_to_one() {
        // integral_0^inf Phi dOmega = 1 (unit variance), by the trapezoid rule in ln(Omega) from
        // 1e-9 to 1e5 rad/ft; the tail beyond is below 1e-4 (Phi ~ Omega^(-5/3)).
        let n = 200_000;
        let (lo, hi) = (1e-9_f64, 1e5_f64);
        let mut s = 0.0;
        for i in 0..n {
            let a = lo * (hi / lo).powf(i as f64 / n as f64);
            let b = lo * (hi / lo).powf((i + 1) as f64 / n as f64);
            s += 0.5 * (phi(a) + phi(b)) * (b - a);
        }
        close(s, 1.0, 5e-4);
    }

    #[test]
    fn psd_values_by_hand() {
        // Omega = 0: Phi = L/pi = 795.775. At 1.339 Omega L = 1: Phi = (L/pi)(1 + 8/3)/2^(11/6).
        close(phi(0.0), 2500.0 / PI, 1e-9);
        let om = 1.0 / (1.339 * 2500.0);
        let want = 2500.0 / PI * (1.0 + 8.0 / 3.0) / 2f64.powf(11.0 / 6.0);
        close(phi(om), want, 1e-9);
        close(want, 818.8, 0.5); // 795.775 x 3.66667 / 3.5636, 2^(11/6) = 3.5636
    }

    #[test]
    fn u_sigma_ref_25_341_b_3() {
        close(u_sigma_ref_fps(0.0), 90.0, 1e-12);
        close(u_sigma_ref_fps(12_000.0), 84.5, 1e-12);
        close(u_sigma_ref_fps(24_000.0), 79.0, 1e-12);
        close(u_sigma_ref_fps(41_000.0), 79.0, 1e-12);
    }

    fn rigid_inputs() -> DynInputs {
        DynInputs {
            pitch: None,
            mass_kg: 20_000.0,
            planform: Planform {
                area_m2: 55.0,
                span_m: 28.0,
                taper: 1.0,
            },
            a_per_rad: 5.2,
            rho_kgm3: 1.225,
            v_tas_ms: 150.0,
            wing_mass_per_strip_kg: None,
            modes: Vec::new(),
            unsteady: false,
            strip_x_m: None,
            downwash_lag: false,
            nacelle: None,
            torsion: None,
        }
    }

    /// Analytic heave: `|a/g|^2 = (k/g)^2 w^2/(k^2 + w^2)`, `k = rho V S a/(2 m)`.
    fn heave_gain2(k: f64, w: f64) -> f64 {
        (k / crate::units::G0).powi(2) * w * w / (k * k + w * w)
    }

    #[test]
    fn rigid_frequency_response_is_the_analytic_heave_filter() {
        let inp = rigid_inputs();
        let model = build(&inp);
        let k = 1.225 * 150.0 * 55.0 * 5.2 / (2.0 * 20_000.0);
        for w in [0.01, 0.1, 0.5, 2.0, 10.0, 100.0] {
            let g = gustdyn::gain_squared(&model, w)[0];
            close(g, heave_gain2(k, w), 1e-9 * g.max(1e-12));
        }
    }

    #[test]
    fn rigid_a_bar_matches_an_independent_quadrature_of_the_analytic_filter() {
        let inp = rigid_inputs();
        let model = build(&inp);
        let got = a_bar(&model, 150.0)[0];
        // Independent: Simpson in x = ln(Omega) over [1e-7, 1e3] rad/ft with the analytic filter,
        // gust velocity in ft/s -> m/s factor, omega = Omega V (V in ft/s).
        let k = 1.225 * 150.0 * 55.0 * 5.2 / (2.0 * 20_000.0);
        let v_fps = m_to_ft(150.0);
        let n = 20_000; // even
        let (a, b) = (1e-7_f64.ln(), 1e3_f64.ln());
        let h = (b - a) / n as f64;
        let f = |x: f64| {
            let om = x.exp();
            heave_gain2(k, om * v_fps) * 0.3048 * 0.3048 * phi(om) * om
        };
        let mut s = f(a) + f(b);
        for i in 1..n {
            s += f(a + i as f64 * h) * if i % 2 == 1 { 4.0 } else { 2.0 };
        }
        let want = (s * h / 3.0).sqrt();
        close(got, want, 2e-3 * want);
        // Order of magnitude: about 0.1 g per 10 ft/s, i.e. A_bar of order 0.01 g per ft/s.
        assert!(got > 0.002 && got < 0.05, "{got}");
    }

    #[test]
    fn correlation_matrix_is_symmetric_unit_diagonal_and_one_for_a_rigid_quasi_steady_wing() {
        // Quasi-steady rigid heave: every load is proportional to one signal (the heave
        // acceleration), so all correlation coefficients are 1.
        let mut inp = rigid_inputs();
        inp.wing_mass_per_strip_kg = Some(vec![3000.0 / STRIPS as f64; STRIPS]);
        let (a, rho) = a_bar_and_correlation(&build(&inp), 150.0);
        for (i, row) in rho.iter().enumerate() {
            close(row[i], 1.0, 1e-9);
            for (j, r) in row.iter().enumerate() {
                close(*r, rho[j][i], 1e-9);
                close(*r, 1.0, 1e-6);
            }
        }
        assert_eq!(a, a_bar(&build(&inp), 150.0));
        // An elastic mode decorrelates the loads: |rho| <= 1 and the bending/load-factor pair drops below 1.
        inp.modes = vec![gustdyn::ModeData {
            name: "b1".into(),
            frequency_hz: 2.5,
            damping_ratio: 0.015,
            generalised_mass_kg: 700.0,
            phi: (0..STRIPS)
                .map(|k| ((k as f64 + 0.5) / STRIPS as f64).powi(2))
                .collect(),
            twist: Vec::new(),
        }];
        let (_, rho) = a_bar_and_correlation(&build(&inp), 150.0);
        for row in &rho {
            assert!(row.iter().all(|r| r.abs() <= 1.0 + 1e-9));
        }
        assert!(rho[0][2] < 0.9999, "{}", rho[0][2]);
    }

    #[test]
    fn elastic_mode_adds_a_resonance_to_the_wing_root_bending_response() {
        let mut inp = rigid_inputs();
        inp.wing_mass_per_strip_kg = Some(vec![3000.0 / STRIPS as f64; STRIPS]);
        let rigid = build(&inp);
        inp.modes = vec![gustdyn::ModeData {
            name: "b1".into(),
            frequency_hz: 2.5,
            damping_ratio: 0.02,
            generalised_mass_kg: 700.0,
            phi: (0..STRIPS)
                .map(|k| ((k as f64 + 0.5) / STRIPS as f64).powi(2))
                .collect(),
            twist: Vec::new(),
        }];
        let flex = build(&inp);
        let (ar, af) = (a_bar(&rigid, 150.0), a_bar(&flex, 150.0));
        // Bending moment: the elastic mode raises A_bar.
        assert!(af[2] > ar[2] * 1.01, "{} {}", af[2], ar[2]);
        // At the mode frequency the response is far above the rigid one.
        let w = 2.0 * PI * 2.5;
        assert!(gustdyn::gain_squared(&flex, w)[2] > 3.0 * gustdyn::gain_squared(&rigid, w)[2]);
    }
}
