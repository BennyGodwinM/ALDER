//! Structural margin equations against published data (guide page `docs/src/validation/structures.md`).
//! Every reference number here was read from the rendered page image of the cited report.

use alder_core::contract::{Stiffener, StiffenerForm, WingBoxSection};
use alder_core::milspec_crack::{analyse, parse_case, Block};
use alder_core::milspec_divergence::{divergence, Station, WingInput};
use alder_core::wing::Resultant;
use alder_core::wingbox::*;

const IN: f64 = 0.0254;
const LBF: f64 = 4.448_221_615_260_5;
const PSI: f64 = 6_894.757_293_168;

fn within(got: f64, want: f64, rel: f64) {
    assert!(
        (got / want - 1.0).abs() <= rel,
        "got {got}, reference {want} ({:+.2} %)",
        100.0 * (got / want - 1.0)
    );
}

/// A box with no stiffeners, all lengths in inches.
fn box_in(depth: f64, width: f64, t: f64) -> WingBoxSection {
    WingBoxSection {
        eta: 0.0,
        depth_m: depth * IN,
        width_m: width * IN,
        upper_cap_area_m2: 1e-3,
        lower_cap_area_m2: 1e-3,
        upper_skin_thickness_m: t * IN,
        lower_skin_thickness_m: t * IN,
        front_web_thickness_m: t * IN,
        rear_web_thickness_m: t * IN,
        panel_width_m: None,
        rib_pitch_m: None,
        upper_stiffener: None,
        lower_stiffener: None,
        end_fixity: None,
        joints: Vec::new(),
    }
}

/// Applied stress (psi) of one check of a box under shear `v_lbf` and torque `t_lbf_in` at factor 1.
fn applied_psi(s: &WingBoxSection, v_lbf: f64, t_lbf_in: f64, element: &str) -> f64 {
    let m = Allowables {
        name: "any".into(),
        e: 10.6e6 * PSI,
        nu: 0.33,
        ftu: 1e9,
        fty: 1e9,
        fcy: 1e9,
        fsu: 1e9,
        fsy: 1e9,
    };
    let limit = Resultant {
        shear_n: v_lbf * LBF,
        mx_nm: 0.0,
        my_nm: 0.0,
        bending_nm: 0.0,
        torsion_nm: t_lbf_in * LBF * IN,
    };
    let checks = check_section(s, &m, &m, &m, &limit, 1.0);
    let k = checks
        .iter()
        .find(|c| c.element == element && c.check == "shear strength")
        .unwrap();
    k.applied_pa / PSI
}

/// NASA TM X-73306, section B8.3.4, Example 1, pages 20 and 21: a 6 x 3 x 0.2 in tube under
/// 100,000 in.lbf; `tau = M / (2 A t)` with `A = 16.24 in^2` (mean line 5.8 x 2.8 in) = 15,394 psi.
#[test]
fn bredt_batho_torsion_nasa_example() {
    let s = box_in(2.8, 5.8, 0.2);
    within(applied_psi(&s, 0.0, 1.0e5, "upper skin"), 15_394.0, 1e-3);
}

/// NACA TN 2661, section 7, Example 1, printed p. 57: thin-web beam, `h_e = 41.4 in`, `t = 0.039 in`,
/// `P = 30.3 kip`, web stress `P / (h_e t) = 18.8 ksi`. ALDER shares the shear between two webs, so
/// two equal webs carry twice the load.
#[test]
fn web_shear_naca_example() {
    let s = box_in(41.4, 10.0, 0.039);
    within(
        applied_psi(&s, 2.0 * 30_300.0, 0.0, "front web"),
        18_800.0,
        3e-3,
    );
}

/// NACA TN 2661 printed p. 57: web panel 37.1 x 19.37 in, `E = 10.6e3 ksi`, `tau_cr = 0.416 ksi`
/// with the restraint factor 1.62, so 0.416 / 1.62 ksi on simple supports. Poisson's ratio is not
/// given on the page: 0.33 is assumed.
#[test]
fn web_shear_buckling_naca_example() {
    let (a, b, t) = (37.1, 19.37, 0.039);
    let tau = plate_elastic(k_shear(a, b), 10.6e6, 0.33, t, b);
    within(tau, 416.0 / 1.62, 0.01);
}

/// NASA TM X-73306, section C1.3.2, sample problem, pages 18 and 19: pin-ended 6061-T6 square tube at
/// 500 F, `L = 60 in`, `rho = 1.73 in`, `E = 7.9e6 psi`, `Fcc = 17,030 psi`; `Fc = 15,960 psi`, read by
/// the manual from its chart (Fig. C1.3.2-3).
#[test]
fn johnson_column_nasa_sample_problem() {
    within(
        column_stress(7.9e6, 17_030.0, 60.0, 1.73, 1.0),
        15_960.0,
        5e-3,
    );
}

fn stringer(corners: u32, form: StiffenerForm, t: f64, area: f64) -> Stiffener {
    Stiffener {
        corners,
        form,
        area_m2: area,
        thickness_m: t,
        radius_of_gyration_m: None,
        cladding_fraction: None,
        cladding_stress_ratio: None,
    }
}

/// The same sample problem's crippling stress is `Fcc/Fcy = 0.64` by the manual's element method
/// (C1.3.1). Gerard's formula as ALDER applies it (four corners, extruded) gives 0.529, on the safe side.
#[test]
fn square_tube_crippling_is_below_the_nasa_element_method() {
    let t = 0.065;
    let tube = stringer(4, StiffenerForm::Extruded, t, 4.0 * 2.935 * t);
    let (f, _) = crippling_stress(&tube, 7.9e6, 26_600.0);
    within(f / 26_600.0, 0.529, 2e-3);
}

/// (shape, corners, `A/t^2 (F_cy/E)^(1/n)`, measured `F_cc/F_cy`); n = 3 for two corners, 2 for more.
type Test = (&'static str, u32, f64, f64);

/// NACA TN 3784, table 10, printed p. 56: formed alclad 2024 two-corner sections.
const TWO_CORNER: &[Test] = &[
    ("E1", 2, 22.10, 0.376),
    ("E2", 2, 14.10, 0.538),
    ("E3", 2, 10.92, 0.588),
    ("E4", 2, 15.45, 0.500),
    ("X785-C", 2, 16.52, 0.478),
    ("X785-C", 2, 10.68, 0.639),
    ("X785-C", 2, 6.93, 0.920),
    ("X785-C", 2, 16.67, 0.431),
    ("X785-C", 2, 11.47, 0.573),
    ("X785-C", 2, 7.45, 0.853),
    ("XLS-165", 2, 15.94, 0.505),
    ("XLS-165", 2, 10.28, 0.648),
    ("XLS-165", 2, 17.12, 0.502),
    ("XLS-165", 2, 11.02, 0.680),
    ("LS-160", 2, 12.97, 0.578),
    ("LS-160", 2, 8.36, 0.790),
    ("LS-160", 2, 13.92, 0.507),
    ("LS-160", 2, 8.98, 0.704),
    ("LS-161", 2, 15.03, 0.525),
    ("LS-161", 2, 9.68, 0.715),
    ("LS-161", 2, 16.15, 0.455),
    ("LS-161", 2, 10.40, 0.596),
];

/// NACA TN 3784, table 12, printed p. 58: formed alclad 2024 sections with three to six corners.
const MULTI_CORNER: &[Test] = &[
    ("A1", 3, 7.30, 0.624),
    ("A2", 3, 8.21, 0.545),
    ("F3", 3, 4.91, 0.839),
    ("G1", 3, 7.32, 0.624),
    ("G2", 3, 11.56, 0.424),
    ("C1", 4, 16.25, 0.412),
    ("C2", 4, 10.42, 0.574),
    ("C3", 4, 8.46, 0.655),
    ("C4", 4, 7.30, 0.748),
    ("C5", 4, 10.32, 0.571),
    ("F1", 4, 10.35, 0.569),
    ("F2", 4, 10.78, 0.567),
    ("D1", 4, 15.70, 0.414),
    ("D2", 4, 8.78, 0.671),
    ("D3", 4, 10.58, 0.555),
    ("D4", 4, 13.07, 0.452),
    ("D5", 4, 8.72, 0.659),
    ("X785-D", 4, 10.72, 0.537),
    ("X785-D", 4, 7.03, 0.760),
    ("X785-D", 4, 11.97, 0.477),
    ("X785-D", 4, 7.83, 0.710),
    ("H", 5, 13.00, 0.595),
    ("LS-152", 5, 9.50, 0.775),
    ("LS-153", 5, 7.75, 0.864),
    ("B1", 6, 19.15, 0.495),
    ("B2", 6, 13.70, 0.645),
];

/// ALDER's `F_cc/F_cy` over the measured one, for a formed section with the test's correlation
/// parameter (the report's `E` includes its cladding factor): minimum, mean and maximum.
fn over_test(rows: &[Test], power: f64) -> (f64, f64, f64) {
    let r: Vec<f64> = rows
        .iter()
        .map(|&(_, c, y, measured)| {
            // t = 1 and A = k t^2; E/F_cy from y = k (F_cy/E)^(1/n).
            let k = 100.0;
            let st = stringer(c, StiffenerForm::Formed, 1.0, k);
            let (f, _) = crippling_stress(&st, (k / y).powf(power), 1.0);
            f / measured
        })
        .collect();
    (
        r.iter().copied().fold(f64::MAX, f64::min),
        r.iter().sum::<f64>() / r.len() as f64,
        r.iter().copied().fold(0.0, f64::max),
    )
}

/// ALDER takes the lowest coefficient of TN 3784 tables 14 and 15 (formed, corners not strengthened),
/// while these specimens were formed heat-treated with stronger corners: it must stay below every test.
#[test]
fn gerard_crippling_against_tn3784_tests() {
    let (min, mean, max) = over_test(TWO_CORNER, 3.0);
    within(min, 0.781, 2e-3);
    within(mean, 0.865, 2e-3);
    within(max, 0.956, 2e-3);
    let (min, mean, max) = over_test(MULTI_CORNER, 2.0);
    within(min, 0.811, 2e-3);
    within(mean, 0.855, 2e-3);
    within(max, 0.908, 2e-3);
    // The report's own coefficient for these specimens (1.3) reproduces them within 8 %.
    assert!(min * 1.3 / 1.1 > 0.92 && max * 1.3 / 1.1 < 1.08);
}

/// TN 3784 table 15, printed p. 60: `beta_c` 1.1 formed, 1.2 extruded (was 1.30 for both).
#[test]
fn multicorner_coefficients_follow_table_15() {
    for (form, beta) in [(StiffenerForm::Formed, 1.1), (StiffenerForm::Extruded, 1.2)] {
        for corners in [3, 4, 6] {
            let q = crippling_params(&stringer(corners, form, 1e-3, 2e-4));
            assert_eq!((q.beta, q.m, q.g), (beta, 0.85, f64::from(corners)));
        }
    }
}

/// NACA TN 1680, equation (7) and table of K1, printed pp. 8 and 9, unswept: linearly tapered wings with
/// `GJ` as chord^4 and the aerodynamic centre a fixed fraction `e1` of chord ahead of the axis diverge at
/// `q = K1 GJ_r / (m c_r^2 e1 L^2)`. K1 is printed to three figures.
#[test]
fn divergence_of_tapered_wings_naca_tn1680() {
    let (span, cr, e1, gj, slope) = (6.0, 1.5, 0.15, 2.0e5, 5.5);
    // With only root and tip stations too: GJ^(1/4) is linear between them, as these wings are.
    for (taper, k1, n) in [
        (0.2, 2.81, 60),
        (0.5, 2.74, 60),
        (1.0, 2.47, 60),
        (1.5, 2.22, 60),
        (0.2, 2.81, 1),
        (0.5, 2.74, 1),
        (1.5, 2.22, 1),
    ] {
        let station = (0..=n)
            .map(|i| {
                let eta = f64::from(i) / f64::from(n);
                let k = 1.0 - (1.0 - taper) * eta;
                Station {
                    y_m: eta * span,
                    chord_m: cr * k,
                    e_m: e1 * cr * k,
                    gj_nm2: gj * k.powi(4),
                }
            })
            .collect();
        let wing = WingInput {
            name: "TN 1680".into(),
            sweep_deg: 0.0,
            lift_slope_per_rad: slope,
            limit_speed_eas_mps: 50.0,
            limit_mach: None,
            station,
        };
        let q = divergence(&wing).unwrap().q_pa.unwrap();
        let k = q * slope * cr * cr * e1 * span * span / gj;
        within(k, k1, 6e-3);
    }
}

/// Crack growth (m) over `cycles` between `min_ksi` and `max_ksi`, Walker law of DOT/FAA/CT-93/69 eq. (3-7).
fn growth_in(min_ksi: f64, max_ksi: f64, cycles: f64) -> f64 {
    let gamma = 1.0 - 1.0 / 2.3;
    let case = parse_case(&format!(
        "[material]\nname=\"7475-T6\"\nsource=\"CT-93/69 eq. 3-7\"\nk_unit=\"ksi*sqrt(in)\"\ngrowth_unit=\"in/cycle\"\nlaw=\"walker\"\nc=4.76e-8\nm=2.3\ngamma={gamma}\ntoughness_kc=100.0\nyield_ksi=60.0\n[crack]\ntype=\"through\"\ninitial_flaw_in=0.5\nresidual_stress_ksi=10.0\nbeta=1.0\n"
    ))
    .unwrap();
    let ksi = alder_core::milspec_crack::KSI;
    let block = Block {
        min_mpa: min_ksi * ksi,
        max_mpa: max_ksi * ksi,
        cycles,
    };
    let out = analyse(&case, &[block], 1).unwrap();
    out.history.last().unwrap().a_m / IN - 0.5
}

/// DOT/FAA/CT-93/69 vol. I, printed pp. 3-7 and 3-8: the data fitted at R = 0.05 by
/// `da/dN = 5e-8 dK^2.3` (in/cycle, ksi sqrt(in)) are written as the Walker equation
/// `4.76e-8 dK^2.3 / (1 - R)`, ALDER's Walker law with `gamma = 1 - 1/m`.
#[test]
fn walker_rate_faa_handbook() {
    let r = 0.05;
    // dK = 10 ksi sqrt(in) at a = 0.5 in.
    let max = 10.0 / ((1.0 - r) * (std::f64::consts::PI * 0.5).sqrt());
    let n = 20.0;
    within(
        growth_in(r * max, max, n),
        n * 5.0e-8 * 10f64.powf(2.3),
        3e-3,
    );
    // Printed p. 3-34: cycles with negative R are truncated to R = 0.
    assert_eq!(growth_in(-max, max, n), growth_in(0.0, max, n));
}

/// DOT/FAA/CT-93/69 equation (3-10): the threshold estimated at stress ratio R is (1 - R) times the value
/// at R = 0. A block at R = 0.6 with dK of 3.0 ksi sqrt(in) grows the crack although
/// dK is below the R = 0 threshold of 5, and not when the threshold was measured at that ratio.
#[test]
fn crack_threshold_is_lower_at_high_stress_ratio() {
    let run = |extra: &str, max: f64| {
        let case = parse_case(&format!(
            "[material]\nname=\"s\"\nsource=\"t\"\nk_unit=\"ksi*sqrt(in)\"\ngrowth_unit=\"in/cycle\"\nlaw=\"paris\"\nc=1e-8\nm=3.0\nthreshold_dk=5.0\n{extra}toughness_kc=100.0\nyield_ksi=60.0\n[crack]\ntype=\"through\"\ninitial_flaw_in=0.5\nresidual_stress_ksi=10.0\nbeta=1.0\n"
        ))
        .unwrap();
        let ksi = alder_core::milspec_crack::KSI;
        let block = Block {
            min_mpa: 0.6 * max * ksi,
            max_mpa: max * ksi,
            cycles: 10_000.0,
        };
        let out = analyse(&case, &[block], 1).unwrap();
        out.history.last().unwrap().a_m / IN - 0.5
    };
    // dK = 0.4 max sqrt(pi 0.5) = 0.501 max: max 6 ksi gives 3.01, between (1 - 0.6) 5 = 2 and 5.
    assert!(run("", 6.0) > 1e-4);
    assert_eq!(run("threshold_r=0.6\n", 6.0), 0.0);
    // Below the lowered threshold nothing grows: max 3 ksi gives dK = 1.50.
    assert_eq!(run("", 3.0), 0.0);
}
