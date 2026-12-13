//! Unit conversions used only at the boundary with regulation formulas that are written in
//! US customary units (14 CFR 23 and 25 quote knots, ft/s, psf, slug/ft3). The core is SI.

/// Standard gravity (m/s2), ISO 80000-3.
pub const G0: f64 = 9.80665;
/// Metres per foot (exact).
pub const M_PER_FT: f64 = 0.3048;
/// Metres per second per knot (exact: 1852 m / 3600 s).
pub const MS_PER_KT: f64 = 1852.0 / 3600.0;
/// Pascals per pound-force per square foot (exact from lbf = 4.4482216152605 N).
pub const PA_PER_PSF: f64 = 4.448_221_615_260_5 / (M_PER_FT * M_PER_FT);
/// kg/m3 per slug/ft3 (slug = 14.593902937 kg).
pub const KGM3_PER_SLUGFT3: f64 = 14.593_902_937 / (M_PER_FT * M_PER_FT * M_PER_FT);
/// Standard gravity in ft/s2.
pub const G0_FTS2: f64 = G0 / M_PER_FT;

pub fn ft_to_m(x: f64) -> f64 {
    x * M_PER_FT
}
pub fn m_to_ft(x: f64) -> f64 {
    x / M_PER_FT
}
pub fn ms_to_kt(x: f64) -> f64 {
    x / MS_PER_KT
}
pub fn kt_to_ms(x: f64) -> f64 {
    x * MS_PER_KT
}
