//! MIL-A-8861B(AS) 3.5 gust loads (Navy version): the 3.5.1 discrete gust formulas and the
//! 3.5.2.2 design gust velocities. Read from the page images (printed pp. 19 to 25).
//!
//! * 3.5.1: 66 ft/s EAS at VG, 50 at VH, 25 at VL, 50 up to VLF in the landing approach; above
//!   20,000 ft multiplied by `sqrt(sigma / sigma_20000)`, `sigma = rho / rho0`.
//! * 3.5.1.1a: `n = 1 +- Kw Ve Ude a / (498 W/S)` (Ve in knots); Figure 4: subsonic
//!   `Kw = 0.88 mu / (5.3 + mu)`, above the critical Mach number `mu^1.03 / (6.95 + mu^1.03)`.
//! * 3.5.1.1b: horizontal tail `Kwt Ude Ve S a (1 - de/da) / 498`, `Kwt = 1.1 Kw` supercritical.
//! * 3.5.1.1c: vertical tail `Ude Ve S a / 498` (`Kw = 1.0`).
//! * 3.5.1.2: 25 ft/s during a pull-out at the greatest of the programmed bombing load factor,
//!   0.6 of the design limit load factor and 2.25, up to VH.
//! * 3.5.1.3: aerial delivery at VAD, 50 ft/s before and after extraction, 25 during.

use crate::contract::{Contract, Issue, Severity, Surface, SurfaceKind};
use crate::flight_effects::{tail_ratio_at, wing_slope_ratio};
use crate::loading::conditions;
use crate::units::G0;
use crate::wing::{balancing_tail_load, WingLoads};

const M_PER_FT: f64 = 0.3048;
const N_PER_LBF: f64 = 4.448_221_615_260_5;
const MS_PER_KT: f64 = 0.514_444_444_444_444_4;
const KGM3_PER_SLUGFT3: f64 = 515.378_818_393_195_8;

/// Gust factor `Kw` of Figure 4.
pub fn kw(mu: f64, supercritical: bool) -> f64 {
    if supercritical {
        let m = mu.powf(1.03);
        m / (6.95 + m)
    } else {
        0.88 * mu / (5.3 + mu)
    }
}

/// 3.5.1e factor on the equivalent gust velocity.
pub fn altitude_factor(alt_m: f64) -> f64 {
    let ref_m = 20_000.0 * M_PER_FT;
    if alt_m <= ref_m {
        1.0
    } else {
        (crate::atmosphere::isa(alt_m).density_kgm3 / crate::atmosphere::isa(ref_m).density_kgm3)
            .sqrt()
    }
}

/// 3.5.2.2 design limit true gust velocity `Yd / A`, ft/s.
pub fn design_envelope_fps(alt_ft: f64) -> f64 {
    let points = [
        (0.0, 40.0),
        (1_000.0, 40.0),
        (2_500.0, 58.0),
        (7_000.0, 62.0),
        (27_000.0, 55.0),
        (80_000.0, 14.0),
    ];
    let h = alt_ft.clamp(0.0, 80_000.0);
    points.windows(2).find(|w| h <= w[1].0).map_or(14.0, |w| {
        w[0].1 + (w[1].1 - w[0].1) * (h - w[0].0) / (w[1].0 - w[0].0)
    })
}

/// Table III scale of turbulence `L`, ft.
pub fn scale_of_turbulence_ft(alt_ft: f64) -> f64 {
    if alt_ft <= 1_000.0 {
        500.0
    } else if alt_ft <= 2_500.0 {
        1_750.0
    } else {
        2_500.0
    }
}

#[derive(Clone, Debug)]
pub struct Input {
    pub altitudes_m: Vec<f64>,
    /// Critical Mach number; above it the supersonic Kw is used.
    pub mcrit: Option<f64>,
    /// Horizontal and vertical tail lift slopes per rad; default Helmbold from aspect ratio.
    pub htail_slope: Option<f64>,
    pub vtail_slope: Option<f64>,
    /// de/dalpha at the horizontal tail; default 2 a / (pi AR) of the wing.
    pub downwash: Option<f64>,
    /// 3.5.1.2 low altitude attack: programmed bombing load factor (0 if there is none).
    pub low_altitude_n_labs: Option<f64>,
    /// 3.5.1.3 aerial delivery speed, m/s EAS.
    pub vad_ms: Option<f64>,
    /// Lift slope with flaps and doors open, for approach and aerial delivery; default clean.
    pub extended_slope: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub clause: &'static str,
    pub condition: String,
    pub speed: &'static str,
    pub altitude_m: f64,
    pub v_eas_ms: f64,
    pub ude_fps: f64,
    pub mach: f64,
    pub kw: f64,
    /// Load factor of the wing and fuselage, up and down gust.
    pub n_up: f64,
    pub n_down: f64,
    /// Horizontal tail: balancing load at 1 g and the gust increment, N.
    pub htail_balance_n: Option<f64>,
    pub htail_gust_n: Option<f64>,
    /// Vertical tail lateral gust load, N (all fins).
    pub vtail_gust_n: Option<f64>,
}

fn helmbold(s: &Surface) -> f64 {
    crate::tail::helmbold_slope(s.span_m * s.span_m / s.area_m2)
}

/// `n_design(mass_kg)` is the design limit load factor (3.5.1.2b).
pub fn compute(
    c: &Contract,
    wing_loads: &WingLoads,
    n_design: &dyn Fn(f64) -> f64,
    inp: &Input,
) -> Result<Vec<Row>, Issue> {
    let missing = |path: &str, message: &str, action: &str| Issue {
        severity: Severity::Error,
        path: path.into(),
        message: message.into(),
        action: action.into(),
    };
    let wing = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .ok_or_else(|| {
            missing(
                "surfaces",
                "no surface of kind \"wing\"",
                "Add the wing to [[surfaces]].",
            )
        })?;
    let a_w = c
        .aero
        .as_ref()
        .map(|a| a.cl_alpha_per_rad)
        .ok_or_else(|| missing("aero", "missing", "Add [aero] with cl_alpha_per_rad."))?;
    if inp
        .altitudes_m
        .iter()
        .any(|h| !(0.0..=25_000.0).contains(h))
    {
        return Err(missing(
            "--altitude-m",
            "altitudes must be 0 to 25000 m",
            "Check the altitude.",
        ));
    }
    let htail = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail);
    let fins: Vec<&Surface> = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Vtail)
        .collect();
    let ar_w = wing.span_m * wing.span_m / wing.area_m2;
    let s_ft2 = wing.area_m2 / (M_PER_FT * M_PER_FT);
    let c_ft = wing.area_m2 / wing.span_m / M_PER_FT;
    let sp = &c.speeds;

    let mut rows = Vec::new();
    for k in conditions(c) {
        let w_lb = k.mass_kg * G0 / N_PER_LBF;
        // One row: speed v (m/s EAS) and gust ude (ft/s EAS) at altitude h with wing slope a, about n0.
        let mut add = |clause, speed, h: f64, v: f64, ude: f64, a: f64, n0: (f64, f64), tails| {
            // 23.321(c)-style compressibility: the slopes at the Mach number of this speed and altitude.
            let a = a * wing_slope_ratio(c, v, h);
            let rt = tail_ratio_at(c, v, h);
            let de = inp
                .downwash
                .unwrap_or(2.0 * a_w * wing_slope_ratio(c, v, h) / (std::f64::consts::PI * ar_w));
            let atm = crate::atmosphere::isa(h);
            let mu = 2.0 * w_lb / (atm.density_kgm3 / KGM3_PER_SLUGFT3 * 32.2 * c_ft * a * s_ft2);
            let tas = v * (crate::atmosphere::RHO0 / atm.density_kgm3).sqrt();
            let mach = tas / atm.speed_of_sound_ms;
            let supercritical = inp.mcrit.is_some_and(|m| mach > m);
            let k_w = kw(mu, supercritical);
            let ve_kt = v / MS_PER_KT;
            let dn = k_w * ve_kt * ude * a / (498.0 * w_lb / s_ft2);
            let (mut bal, mut ht, mut vt) = (None, None, None);
            if tails {
                if let Some(t) = htail {
                    let a_t = rt * inp.htail_slope.unwrap_or_else(|| helmbold(t));
                    let k_t = if supercritical { 1.1 * k_w } else { k_w };
                    let s_t = t.area_m2 / (M_PER_FT * M_PER_FT);
                    ht = Some(k_t * ude * ve_kt * s_t * a_t * (1.0 - de) / 498.0 * N_PER_LBF);
                    bal = balancing_tail_load(c, wing_loads.cm_ac, k.cg_m[0], k.mass_kg, 1.0, v);
                }
                if !fins.is_empty() {
                    vt = Some(
                        fins.iter()
                            .map(|f| {
                                let a_v = rt * inp.vtail_slope.unwrap_or_else(|| helmbold(f));
                                let s_v = f.area_m2 / (M_PER_FT * M_PER_FT);
                                ude * ve_kt * s_v * a_v / 498.0 * N_PER_LBF
                            })
                            .sum(),
                    );
                }
            }
            rows.push(Row {
                clause,
                condition: k.name.clone(),
                speed,
                altitude_m: h,
                v_eas_ms: v,
                ude_fps: ude,
                mach,
                kw: k_w,
                n_up: n0.0 + dn,
                n_down: n0.1 - dn,
                htail_balance_n: bal,
                htail_gust_n: ht,
                vtail_gust_n: vt,
            });
        };
        let extended = inp.extended_slope.unwrap_or(a_w);
        for &h in &inp.altitudes_m {
            let f = altitude_factor(h);
            if let Some(vg) = sp.vg_eas_ms.filter(|v| *v > 0.0) {
                add("3.5.1a", "VG", h, vg, 66.0 * f, a_w, (1.0, 1.0), true);
            }
            add(
                "3.5.1b",
                "VH",
                h,
                sp.vc_eas_ms,
                50.0 * f,
                a_w,
                (1.0, 1.0),
                true,
            );
            add(
                "3.5.1c",
                "VL",
                h,
                sp.vd_eas_ms,
                25.0 * f,
                a_w,
                (1.0, 1.0),
                true,
            );
            if let Some(vlf) = sp.vf_eas_ms.filter(|v| *v > 0.0) {
                add(
                    "3.5.1d",
                    "VLF",
                    h,
                    vlf,
                    50.0 * f,
                    extended,
                    (1.0, 1.0),
                    true,
                );
            }
        }
        if let Some(labs) = inp.low_altitude_n_labs {
            let n = labs.max(0.6 * n_design(k.mass_kg)).max(2.25);
            add("3.5.1.2", "VH", 0.0, sp.vc_eas_ms, 25.0, a_w, (n, n), false);
        }
        if let Some(v) = inp.vad_ms {
            for h in [0.0, 20_000.0 * M_PER_FT] {
                add(
                    "3.5.1.3 before/after",
                    "VAD",
                    h,
                    v,
                    50.0,
                    extended,
                    (1.0, 1.0),
                    false,
                );
                add(
                    "3.5.1.3 extraction",
                    "VAD",
                    h,
                    v,
                    25.0,
                    extended,
                    (1.0, 1.0),
                    false,
                );
            }
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figure4_and_envelope_values() {
        assert!((kw(5.3, false) - 0.44).abs() < 1e-12);
        assert!((kw(1.0, true) - 1.0 / 7.95).abs() < 1e-12);
        for (h, u) in [
            (0.0, 40.0),
            (1_750.0, 49.0),
            (7_000.0, 62.0),
            (27_000.0, 55.0),
            (80_000.0, 14.0),
        ] {
            assert!((design_envelope_fps(h) - u).abs() < 1e-9, "{h}");
        }
        assert_eq!(scale_of_turbulence_ft(500.0), 500.0);
        assert_eq!(scale_of_turbulence_ft(10_000.0), 2500.0);
        assert_eq!(altitude_factor(3000.0), 1.0);
        assert!(altitude_factor(12_000.0) < 1.0);
    }
}
