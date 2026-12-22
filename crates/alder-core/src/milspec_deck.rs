//! MIL-A-8863C(AS) allowable deck reactions, Navy version: Figures 2 and 3 (catapult area, 3.10.1.1), Figures 5 and 3
//! (carrier landing area, 3.11.3.6, CB and STOL) and Figures 6 and 7 (amphibious warfare ships, 3.11.3.6, STOL).
//!
//! **DIGITISED.** Figures 2, 5 and 6 are parallel-scale nomograms (`C = K P / p`, `K = sqrt(0.7 p / r + 0.3)`, `F` in
//! kips on the scale beside it) and Figures 3 and 7 are curves of the dual-wheel factor `Ke` against the wheel spacing
//! `b'`. None of them has a printed equation or table. The tick positions below are pixel rows measured on 400 dpi
//! renders of PDF pages 7, 18 and 19 (printed pp. 7, 18, 19); the curves were traced on PDF pages 8 and 20.
//! `C` is interpolated logarithmically between its ticks, `F` linearly between its ticks, and nothing is extrapolated:
//! a value outside the drawn scales is an error. Against the printed worked examples (`C = 55`): Figure 2 reads
//! 176.8 kips (printed 176.5), Figure 5 176.9 (printed 177), Figure 6 52.5 (printed 52.5); Figure 3 at `b' = 14` in
//! reads 0.930 (printed 0.925) and Figure 7 at 16 in reads 0.647 (printed 0.65).
//!
//! ALDER does not compute the maximum gear loads of the landing or catapult dynamics: they are your input, and are
//! compared with the allowable for each landing gear unit separately.

pub const N_PER_LBF: f64 = 4.448_221_615_260_5;
const M_PER_IN: f64 = 0.0254;
const PA_PER_PSI: f64 = 6_894.757_293_168_361;

/// `(scale value, pixel row at 400 dpi)`, top of the scale first.
type Ticks = &'static [(f64, f64)];

const FIG2_C: Ticks = &[
    (700.0, 794.0),
    (600.0, 886.5),
    (500.0, 1009.5),
    (400.0, 1150.5),
    (300.0, 1333.5),
    (200.0, 1588.0),
    (150.0, 1768.5),
    (100.0, 2024.5),
    (90.0, 2094.5),
    (80.0, 2165.5),
    (70.0, 2248.5),
    (60.0, 2347.0),
    (50.0, 2470.5),
    (40.0, 2612.0),
    (30.0, 2792.5),
    (25.0, 2901.0),
    (20.0, 3042.0),
    (15.0, 3216.5),
];
const FIG2_F: Ticks = &[
    (220.0, 810.5),
    (215.0, 913.5),
    (205.0, 1137.5),
    (195.0, 1413.5),
    (190.0, 1592.5),
    (185.0, 1817.5),
    (180.0, 2129.0),
    (175.0, 2558.5),
    (172.5, 2921.0),
    (171.0, 3220.5),
];
const FIG5_C: Ticks = &[
    (700.0, 766.5),
    (600.0, 861.5),
    (500.0, 972.0),
    (400.0, 1121.5),
    (300.0, 1296.0),
    (200.0, 1552.0),
    (150.0, 1724.0),
    (100.0, 1986.5),
    (90.0, 2050.5),
    (80.0, 2125.5),
    (70.0, 2203.0),
    (60.0, 2290.0),
    (50.0, 2411.0),
    (40.0, 2547.5),
    (30.0, 2720.0),
    (20.0, 2958.5),
    (15.0, 3136.0),
];
const FIG5_F: Ticks = &[
    (217.5, 836.0),
    (215.0, 891.5),
    (212.5, 947.0),
    (210.0, 995.5),
    (205.0, 1116.0),
    (200.0, 1245.0),
    (195.0, 1395.0),
    (190.0, 1573.0),
    (187.5, 1678.0),
    (185.0, 1804.5),
    (182.5, 1934.0),
    (180.0, 2106.5),
    (177.5, 2288.5),
    (175.0, 2536.5),
    (172.5, 2866.0),
    (170.0, 3238.5),
];
const FIG6_C: Ticks = &[
    (700.0, 577.0),
    (600.0, 653.0),
    (500.0, 733.5),
    (400.0, 841.5),
    (300.0, 975.5),
    (200.0, 1168.0),
    (150.0, 1305.0),
    (100.0, 1494.0),
    (80.0, 1596.0),
    (60.0, 1739.5),
    (40.0, 1931.5),
    (30.0, 2064.5),
    (20.0, 2255.5),
    (15.0, 2388.5),
    (10.0, 2579.0),
    (8.0, 2685.0),
    (6.0, 2828.0),
    (4.0, 3016.5),
    (3.0, 3137.5),
    (2.0, 3339.5),
];
const FIG6_F: Ticks = &[
    (80.0, 588.0),
    (75.0, 665.5),
    (70.0, 769.5),
    (65.0, 916.5),
    (60.0, 1122.5),
    (59.0, 1175.5),
    (58.0, 1226.0),
    (57.0, 1297.5),
    (56.0, 1363.5),
    (55.0, 1463.5),
    (54.0, 1579.5),
    (53.0, 1709.0),
    (52.0, 1866.5),
    (51.0, 2048.5),
    (50.0, 2381.0),
];

/// Figure 3, `(b' in, Ke)`: a straight broken line from about 4 in to 30 in.
const FIG3: &[(f64, f64)] = &[(4.1, 0.989), (10.0, 0.955), (20.0, 0.893), (30.0, 0.832)];
/// Figure 7, `(b' in, Ke)`, LPH-2 and LPD-1 classes.
const FIG7: &[(f64, f64)] = &[
    (0.0, 1.000),
    (2.0, 0.967),
    (4.0, 0.932),
    (6.0, 0.894),
    (8.0, 0.852),
    (10.0, 0.803),
    (12.0, 0.751),
    (14.0, 0.697),
    (16.0, 0.647),
    (18.0, 0.600),
    (20.0, 0.559),
    (22.0, 0.524),
    (24.0, 0.492),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckArea {
    /// Catapult area: Figures 2 and 3, clause 3.10.1.1 (CB).
    Catapult,
    /// Carrier landing area: Figures 5 and 3, clause 3.11.3.6 (CB and STOL).
    Carrier,
    /// Amphibious warfare ships: Figures 6 and 7, clause 3.11.3.6 (STOL).
    Amphibious,
}

impl DeckArea {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "catapult" => Self::Catapult,
            "carrier" => Self::Carrier,
            "amphibious" => Self::Amphibious,
            _ => return None,
        })
    }

    pub fn clause(self) -> &'static str {
        match self {
            Self::Catapult => "3.10.1.1",
            _ => "3.11.3.6",
        }
    }

    pub fn figures(self) -> &'static str {
        match self {
            Self::Catapult => "Figures 2 and 3",
            Self::Carrier => "Figures 5 and 3",
            Self::Amphibious => "Figures 6 and 7",
        }
    }

    fn nomogram(self) -> (Ticks, Ticks) {
        match self {
            Self::Catapult => (FIG2_C, FIG2_F),
            Self::Carrier => (FIG5_C, FIG5_F),
            Self::Amphibious => (FIG6_C, FIG6_F),
        }
    }

    fn dual(self) -> (&'static [(f64, f64)], &'static str) {
        match self {
            Self::Amphibious => (FIG7, "Figure 7"),
            _ => (FIG3, "Figure 3"),
        }
    }
}

/// Linear interpolation in `(x, y)` pairs with `x` increasing; `None` outside them.
fn interp(pairs: impl Iterator<Item = (f64, f64)>, x: f64) -> Option<f64> {
    let mut prev: Option<(f64, f64)> = None;
    for (xi, yi) in pairs {
        if let Some((x0, y0)) = prev {
            if x >= x0 && x <= xi {
                return Some(y0 + (yi - y0) * (x - x0) / (xi - x0));
            }
        }
        prev = Some((xi, yi));
    }
    None
}

/// Nomogram parameter at a pixel row (logarithmic between ticks).
fn c_at_row(c: Ticks, row: f64) -> Option<f64> {
    interp(c.iter().map(|&(v, y)| (y, v.ln())), row).map(f64::exp)
}

/// The range of `C` over which both scales of the nomogram are drawn.
pub fn c_range(area: DeckArea) -> (f64, f64) {
    let (c, f) = area.nomogram();
    let hi = c_at_row(c, f[0].1).unwrap_or(c[0].0);
    let lo = c_at_row(c, f[f.len() - 1].1).unwrap_or(c[c.len() - 1].0);
    (lo, hi)
}

/// Maximum single-wheel deck reaction `F` in kips from the nomogram parameter `C`.
pub fn nomogram_kips(area: DeckArea, c: f64) -> Result<f64, String> {
    let (cs, fs) = area.nomogram();
    let row = interp(cs.iter().rev().map(|&(v, y)| (v.ln(), y)), c.ln());
    row.and_then(|y| interp(fs.iter().map(|&(v, y)| (y, v)), y))
        .ok_or_else(|| {
            let (lo, hi) = c_range(area);
            format!(
                "C = {c:.1} is outside the drawn range {lo:.1} to {hi:.0} of the {} nomogram (ALDER does not extrapolate); get the allowable from the ship or catapult authority",
                area.figures()
            )
        })
}

/// Dual-wheel load factor `Ke` from Figure 3 or 7 at a wheel spacing in inches, centre to centre.
pub fn dual_factor(area: DeckArea, spacing_in: f64) -> Result<f64, String> {
    let (curve, name) = area.dual();
    interp(curve.iter().copied(), spacing_in).ok_or_else(|| {
        format!(
            "dual-wheel spacing {spacing_in:.1} in is outside the {name} curve ({} to {} in)",
            curve[0].0,
            curve[curve.len() - 1].0
        )
    })
}

#[derive(Clone, Copy, Debug)]
pub struct Tire {
    pub rated_load_n: f64,
    pub pressure_pa: f64,
    pub rated_pressure_pa: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Allowable {
    pub area: DeckArea,
    pub k: f64,
    /// Nomogram parameter `C = K P / p` (P in lb, p in psi).
    pub c: f64,
    pub single_n: f64,
    /// `(b' in, Ke)` for a dual-wheel unit.
    pub dual: Option<(f64, f64)>,
    /// Allowable vertical load of one landing gear unit.
    pub allowable_n: f64,
}

/// Allowable vertical deck reaction of one landing gear unit. `dual_spacing_m` is the wheel spacing of a dual unit.
pub fn allowable(
    area: DeckArea,
    tire: Tire,
    dual_spacing_m: Option<f64>,
) -> Result<Allowable, String> {
    for (v, name) in [
        (tire.rated_load_n, "tire rated load"),
        (tire.pressure_pa, "tire operating pressure"),
        (tire.rated_pressure_pa, "tire rated pressure"),
    ] {
        if !(v.is_finite() && v > 0.0) {
            return Err(format!("the {name} must be a positive number"));
        }
    }
    let k = (0.7 * tire.pressure_pa / tire.rated_pressure_pa + 0.3).sqrt();
    let c = k * (tire.rated_load_n / N_PER_LBF) / (tire.pressure_pa / PA_PER_PSI);
    let single_n = nomogram_kips(area, c)? * 1000.0 * N_PER_LBF;
    let dual = match dual_spacing_m {
        Some(m) => {
            let inches = m / M_PER_IN;
            Some((inches, dual_factor(area, inches)?))
        }
        None => None,
    };
    Ok(Allowable {
        area,
        k,
        c,
        single_n,
        dual,
        allowable_n: single_n / dual.map_or(1.0, |d| d.1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b}");
    }

    #[test]
    fn printed_nomogram_examples() {
        close(nomogram_kips(DeckArea::Catapult, 55.0).unwrap(), 176.5, 0.3);
        close(nomogram_kips(DeckArea::Carrier, 55.0).unwrap(), 177.0, 0.3);
        close(
            nomogram_kips(DeckArea::Amphibious, 55.0).unwrap(),
            52.5,
            0.1,
        );
    }

    #[test]
    fn printed_dual_wheel_examples() {
        close(dual_factor(DeckArea::Carrier, 14.0).unwrap(), 0.925, 0.006);
        close(
            dual_factor(DeckArea::Amphibious, 16.0).unwrap(),
            0.65,
            0.005,
        );
    }

    #[test]
    fn ticks_are_reproduced_and_monotonic() {
        for a in [DeckArea::Catapult, DeckArea::Carrier, DeckArea::Amphibious] {
            let (c, f) = a.nomogram();
            assert!(c.windows(2).all(|w| w[0].0 > w[1].0 && w[0].1 < w[1].1));
            assert!(f.windows(2).all(|w| w[0].0 > w[1].0 && w[0].1 < w[1].1));
        }
        // A C tick on the same row as nothing else: F at C = 100 on Figure 2 lies between 185 and 180.
        // Row 2024.5: 185 - 5 * (2024.5 - 1817.5) / (2129.0 - 1817.5) = 181.677.
        close(
            nomogram_kips(DeckArea::Catapult, 100.0).unwrap(),
            181.677,
            0.001,
        );
    }

    #[test]
    fn printed_tire_example() {
        // 30 x 7.7: P = 21,300 lb, p = 400 psi, r = 360 psi; the figure prints K = 1.04 and C = 55.
        let t = Tire {
            rated_load_n: 21_300.0 * N_PER_LBF,
            pressure_pa: 400.0 * PA_PER_PSI,
            rated_pressure_pa: 360.0 * PA_PER_PSI,
        };
        let a = allowable(DeckArea::Carrier, t, Some(14.0 * M_PER_IN)).unwrap();
        close(a.k, 1.04, 0.005);
        close(a.c, 55.0, 0.5);
        // Printed: 177 / 0.925 = 191.3 kips.
        close(a.allowable_n / N_PER_LBF / 1000.0, 191.3, 1.5);
        close(a.dual.unwrap().0, 14.0, 1e-9);
    }

    #[test]
    fn nothing_is_extrapolated() {
        assert!(nomogram_kips(DeckArea::Catapult, 10.0).is_err());
        assert!(nomogram_kips(DeckArea::Catapult, 700.0).is_err());
        assert!(nomogram_kips(DeckArea::Amphibious, 10.0).is_err());
        assert!(dual_factor(DeckArea::Carrier, 2.0).is_err());
        assert!(dual_factor(DeckArea::Carrier, 31.0).is_err());
        assert!(dual_factor(DeckArea::Amphibious, 25.0).is_err());
        let (lo, hi) = c_range(DeckArea::Amphibious);
        assert!(lo > 15.0 && lo < 15.5 && hi > 670.0 && hi < 700.0);
    }
}
