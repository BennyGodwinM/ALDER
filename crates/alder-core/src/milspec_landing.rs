//! Design sinking speed from MIL-A-8863C(AS) Table I (clause 3.11.3.1), Navy version.
//!
//! Table I was read from the page image (printed p. 14). The specification defines the extreme
//! landing impact conditions statistically: each variable is normal except sinking speed, which is
//! Pearson Type III (mean, standard deviation, skewness), and an extreme value is the one with
//! probability `P0` of being exceeded. This module gives the mean, standard deviation, skewness,
//! `P0` and the extreme (design) sinking speed for each landing type.
//!
//! The extreme is `mean + K sigma`. For a skewness of zero `K` is the normal deviate for `P0`
//! (the standard values 3.0902 for 1e-3 and 3.7190 for 1e-4). For a non-zero skewness `K` is the
//! Pearson Type III quantile, computed from the incomplete gamma function. `P0` is read as the
//! probability of exceeding the maximum on one side.
//!
//! The joint multivariate conditions with constant joint probability PT are
//! [`crate::milspec_multivariate`]; the 3.11.3.2 drop-test condition matrix is
//! [`crate::milspec_drop`].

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
pub const NOTE: &str = "joint initial conditions: alder mil-multivariate; drop-test conditions: alder mil-drop; arresting cases are not computed here; use this speed in your own drop-test value for `alder ground --n-inertia`.";
/// Added to the design sinking speed when the skewness is not zero.
pub const SKEW_NOTE: &str = "Pearson III quantile, solved from the distribution function";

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

/// Natural log of the gamma function (Lanczos, x > 0.5).
fn ln_gamma(x: f64) -> f64 {
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let x = x - 1.0;
    let t = x + 7.5;
    let sum = C
        .iter()
        .enumerate()
        .skip(1)
        .fold(C[0], |a, (i, c)| a + c / (x + i as f64));
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + sum.ln()
}

/// Regularised incomplete gamma: `(P(a, x), Q(a, x))`, lower and upper tail.
fn gamma_tails(a: f64, x: f64) -> (f64, f64) {
    if x <= 0.0 {
        return (0.0, 1.0);
    }
    let scale = (a * x.ln() - x - ln_gamma(a)).exp();
    if x < a + 1.0 {
        let (mut term, mut sum, mut n) = (1.0 / a, 1.0 / a, a);
        while term > 1e-17 * sum {
            n += 1.0;
            term *= x / n;
            sum += term;
        }
        let p = sum * scale;
        (p, 1.0 - p)
    } else {
        // Continued fraction for Q (modified Lentz).
        let tiny = 1e-300;
        let mut b = x + 1.0 - a;
        let (mut c, mut d) = (1.0 / tiny, 1.0 / b);
        let mut h = d;
        for i in 1..500 {
            let an = -f64::from(i) * (f64::from(i) - a);
            b += 2.0;
            d = 1.0 / (an * d + b).max(tiny);
            c = (b + an / c).max(tiny);
            h *= d * c;
            if (d * c - 1.0).abs() < 1e-16 {
                break;
            }
        }
        let q = h * scale;
        (1.0 - q, q)
    }
}

/// Probability that a standardised Pearson Type III variable of skewness `g` exceeds `k`
/// (`upper`), or falls below it.
pub(crate) fn pearson_iii_tail(k: f64, g: f64, upper: bool) -> f64 {
    if g.abs() < 1e-12 {
        let k = if upper { k } else { -k };
        return 0.5 * erfc(k / std::f64::consts::SQRT_2);
    }
    // Pearson III is a shifted gamma with shape 4 / g^2; a negative skew mirrors it.
    let (k, g, upper) = if g < 0.0 {
        (-k, -g, !upper)
    } else {
        (k, g, upper)
    };
    let a = 4.0 / (g * g);
    let (p, q) = gamma_tails(a, a + k * a.sqrt());
    if upper {
        q
    } else {
        p
    }
}

/// Standardised Pearson Type III deviate exceeded with probability `p` on the given side
/// (positive above the mean, negative below for `upper = false`).
pub(crate) fn pearson_iii_k(p: f64, g: f64, upper: bool) -> f64 {
    let (mut lo, mut hi) = (-12.0_f64, 24.0_f64);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        // The upper tail falls with k, the lower tail rises.
        if (pearson_iii_tail(mid, g, upper) > p) == upper {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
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
    let k = pearson_iii_k(p0, skew, true);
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
        assert!((s.k - 4.8214).abs() < 1e-3, "k = {}", s.k);
    }

    #[test]
    fn pearson_iii_tails() {
        // Gamma quantiles of shape 16 (skew 0.5), checked against an independent integration.
        assert!((pearson_iii_k(1e-3, 0.5, true) - 3.8109).abs() < 1e-3);
        assert!((pearson_iii_k(1e-4, 0.5, false) + 2.708).abs() < 1e-2);
        // Zero skew is the normal distribution on both sides.
        assert!((pearson_iii_k(1e-3, 0.0, false) + 3.0902).abs() < 1e-3);
        assert!((pearson_iii_tail(0.0, 0.5, true) - 0.4667).abs() < 1e-3);
    }
}
