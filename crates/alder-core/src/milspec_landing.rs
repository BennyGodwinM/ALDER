//! Design sinking speed from MIL-A-8863C(AS) Table I (clause 3.11.3.1), Navy version.
//!
//! Table I was read from the page image (printed p. 14). The specification defines the extreme
//! landing impact conditions statistically: each variable is normal except sinking speed, which is
//! Pearson Type III (mean, standard deviation, skewness), and an extreme value is the one with
//! probability `P0` of being exceeded. This module gives the mean, standard deviation, skewness,
//! `P0` and the extreme (design) sinking speed for each landing type.
//!
//! The extreme is `mean + K sigma`. For a skewness of zero `K` is the normal deviate for `P0`
//! (the standard values 3.0902 for 1e-3 and 3.7190 for 1e-4). For a non-zero skewness `K` uses the
//! Wilson-Hilferty approximation of the Pearson Type III quantile, **an estimate, not a table
//! lookup**. `P0` is read as the probability of exceeding the maximum on one side.
//!
//! Not done: the joint multivariate envelope with constant joint probability PT. The 3.11.3.2
//! drop-test condition matrix is [`crate::milspec_drop`]; feed the result to `alder ground
//! --n-inertia` through your own drop-test value.

/// Landing type, as the columns of Table I.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LandingType {
    /// Carrier-based, 3.11.2(a) (column 1).
    CbA,
    /// Carrier-based, 3.11.2(b)(c) (column 2).
    CbBc,
    /// Carrier-based, 3.11.2(d) (column 3).
    CbD,
    /// Flared field landing: CB, LB, ski, STOL, 3.11.2(e)(f) (column 4).
    Flared,
    /// Land-based trainer, 3.11.2(g) (column 5).
    Lbt,
    /// STOL, 3.11.2(h) (column 6).
    Stol,
}

/// What the Table I result does not cover.
pub const NOTE: &str = "the joint multivariate envelope and arresting cases are not computed (drop-test conditions: alder mil-drop); use this speed in your own drop-test value for `alder ground --n-inertia`.";
/// Added to the design sinking speed when the skewness is not zero.
pub const SKEW_NOTE: &str = "Pearson III by the Wilson-Hilferty approximation, an estimate";

/// Table I mean touchdown speed, `1.05 V_PA`, in knots.
pub fn touchdown_kn(vpa_kn: f64) -> f64 {
    1.05 * vpa_kn
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SinkSpeed {
    pub mean_fps: f64,
    pub sigma_fps: f64,
    pub skew: f64,
    pub p0: f64,
    /// Extreme (design) sinking speed, ft/s.
    pub design_fps: f64,
    pub k: f64,
}

impl LandingType {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "cb-a" => Self::CbA,
            "cb-bc" => Self::CbBc,
            "cb-d" => Self::CbD,
            "flared" => Self::Flared,
            "lbt" => Self::Lbt,
            "stol" => Self::Stol,
            _ => return None,
        })
    }
}

/// Standard normal upper-tail deviate for a probability (bisection on erfc).
pub(crate) fn normal_deviate(p: f64) -> f64 {
    let (mut lo, mut hi) = (0.0_f64, 10.0_f64);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if 0.5 * erfc(mid / std::f64::consts::SQRT_2) > p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Complementary error function.
fn erfc(x: f64) -> f64 {
    // Maclaurin series of erf for small x, continued fraction above.
    if x < 2.5 {
        let mut sum = x;
        let mut term = x;
        let x2 = x * x;
        let mut n = 0.0;
        while term.abs() > 1e-17 * sum.abs() {
            n += 1.0;
            term *= -x2 / n;
            sum += term / (2.0 * n + 1.0);
        }
        1.0 - 2.0 / std::f64::consts::PI.sqrt() * sum
    } else {
        let mut f = 0.0;
        for k in (1..=60).rev() {
            f = (k as f64 / 2.0) / (x + f);
        }
        (-x * x).exp() / std::f64::consts::PI.sqrt() / (x + f)
    }
}

/// Wilson-Hilferty approximation of the Pearson Type III standardised deviate.
fn pearson_iii_k(z: f64, g: f64) -> f64 {
    if g.abs() < 1e-12 {
        return z;
    }
    2.0 / g * ((1.0 + g * z / 6.0 - g * g / 36.0).powi(3) - 1.0)
}

/// Sinking speed for a landing type. `v_td_kn` is the mean touchdown (approach) speed,
/// `1.05 V_PA` in Table I, in knots; for the carrier-based type (a) the mean engaging speed is
/// `V_TD - 20`.
pub fn sink_speed(t: LandingType, v_td_kn: f64) -> SinkSpeed {
    let (mean, sigma, skew, p0) = match t {
        LandingType::CbA => {
            let ve = v_td_kn - 20.0;
            (
                (0.128 * ve).max(11.5),
                (0.015 * ve + 1.667).max(3.0),
                0.0,
                1e-3,
            )
        }
        LandingType::CbBc => ((0.0885 * v_td_kn).max(6.0), 2.0, 0.0, 1e-3),
        LandingType::CbD => (0.112 * v_td_kn - 5.32, 0.007 * v_td_kn + 1.097, 0.0, 1e-3),
        LandingType::Flared => (3.6, 1.33, 0.5, 1e-4),
        LandingType::Lbt => (8.5, 2.8, 0.0, 1e-3),
        LandingType::Stol => (0.044 * v_td_kn + 7.5, 0.006 * v_td_kn + 2.5, 0.0, 1e-3),
    };
    let z = normal_deviate(p0);
    let k = pearson_iii_k(z, skew);
    SinkSpeed {
        mean_fps: mean,
        sigma_fps: sigma,
        skew,
        p0,
        design_fps: mean + k * sigma,
        k,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_deviates() {
        assert!((normal_deviate(1e-3) - 3.0902).abs() < 1e-3);
        assert!((normal_deviate(1e-4) - 3.7190).abs() < 1e-3);
    }

    #[test]
    fn lbt_is_mean_plus_k_sigma() {
        let s = sink_speed(LandingType::Lbt, 100.0);
        assert!((s.design_fps - (8.5 + 3.0902 * 2.8)).abs() < 0.01);
    }

    #[test]
    fn carrier_type_a_floors() {
        // V_TD 120 kn: V_E 100, mean 12.8, sigma 3.167.
        let s = sink_speed(LandingType::CbA, 120.0);
        assert!((s.mean_fps - 12.8).abs() < 1e-9 && (s.sigma_fps - 3.167).abs() < 1e-9);
        // Low speed hits the floors 11.5 and 3.0.
        let s = sink_speed(LandingType::CbA, 60.0);
        assert_eq!((s.mean_fps, s.sigma_fps), (11.5, 3.0));
    }

    #[test]
    fn flared_uses_skew() {
        let s = sink_speed(LandingType::Flared, 100.0);
        assert!(s.k > 3.719 && (s.k - 4.848).abs() < 0.01, "k = {}", s.k);
    }
}
