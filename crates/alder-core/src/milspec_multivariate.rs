//! MIL-A-8863C(AS) 3.11.3.1 multivariate landing impact conditions (Navy version).
//!
//! Read from the page images (printed pp. 11-15). The initial conditions of a landing are the
//! approach speed, engaging speed, sinking speed, pitch angle, roll angle, roll rate, yaw angle
//! and (carrier types 3.11.2(a) to (c)) off-centre distance. For each, `P` is the probability that
//! the variable is greater than the given value (value at or above the mean) or less than it
//! (below the mean). The product of the `P` of all variables is the constant `PT` of Table I, and
//! `PT = P0 x 0.5^(N-1)`, so one variable at its extreme with the others at their means sits at
//! `P0`. All variables are normal except sinking speed (Pearson Type III). The skewed sinking speed
//! of flared landings has `P = 0.467` at its mean, not 0.5, so another variable alone off its mean
//! there reaches `P = 1.07 P0`, slightly inside its extreme.
//!
//! The clause asks for **all** values on that surface. This module returns a sample of it: for each
//! chosen order `k`, every set of `k` variables and every sign, with the `k` variables at the same
//! `P` and the others at their means. Order 1 is the single extremes, order N is every variable off
//! its mean together. Intermediate points with unequal `P` are not generated.

use crate::milspec_landing::{pearson_iii_k, pearson_iii_tail, sink_speed, LandingType};

/// Variable names in output order; off-centre distance exists for types (a) to (c) only.
pub const NAMES: [&str; 8] = [
    "v_td_kn",
    "v_e_kn",
    "v_v_fps",
    "pitch_deg",
    "roll_deg",
    "roll_rate_deg_s",
    "yaw_deg",
    "offcentre_ft",
];

/// g of Table I note (c), ft/s2.
const G_FPS2: f64 = 32.2;

#[derive(Clone, Debug)]
pub struct Input {
    pub landing: LandingType,
    /// Power-approach speed VPA, knots; the mean approach speed is 1.05 VPA.
    pub vpa_kn: f64,
    /// Mean pitch angle(s), degrees. Table I note (a) asks for the trimmed power-approach values
    /// at lift/weight 1.1 for VPA and, separately, for the mean touchdown speed.
    pub pitch_deg: Vec<f64>,
    /// Lift/weight used for the pitching velocity of note (c).
    pub lift_ratio: f64,
    /// Table I note (b): flared field landings at maximum landing design weight, sigmas halved.
    pub reduced_sigma: bool,
    /// Numbers of variables off their means together; empty means 1, 2 and all.
    pub orders: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Variable {
    pub name: &'static str,
    pub mean: f64,
    pub sigma: f64,
    pub skew: f64,
    /// Extreme values with probability `P0` beyond them on each side.
    pub min: f64,
    pub max: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    /// Index into `Input::pitch_deg`.
    pub pitch_index: usize,
    /// Number of variables off their means.
    pub order: usize,
    /// One value per variable of `Envelope::variables`.
    pub values: Vec<f64>,
    /// Table I note (c) pitching velocity, deg/s, nose up positive.
    pub pitch_rate_deg_s: f64,
    /// A speed below zero was set to zero.
    pub clipped: bool,
}

#[derive(Clone, Debug)]
pub struct Envelope {
    pub p0: f64,
    pub pt: f64,
    /// Variables for the first pitch mean; other pitch means shift only `pitch_deg`.
    pub variables: Vec<Variable>,
    pub cases: Vec<Case>,
}

fn value(v: &Variable, p: f64, upper: bool) -> f64 {
    v.mean + v.sigma * pearson_iii_k(p, v.skew, upper)
}

/// All subsets of `0..n` of size `k`, as bit masks.
fn subsets(n: usize, k: usize) -> impl Iterator<Item = u32> {
    (0..1u32 << n).filter(move |m| m.count_ones() as usize == k)
}

pub fn generate(inp: &Input) -> Result<Envelope, String> {
    if !(inp.vpa_kn > 20.0 && inp.vpa_kn.is_finite()) {
        return Err("the power approach speed must be above 20 knots".into());
    }
    if inp.pitch_deg.is_empty() || inp.pitch_deg.iter().any(|p| !p.is_finite()) {
        return Err("give at least one mean pitch angle".into());
    }
    if !(inp.lift_ratio > 0.0 && inp.lift_ratio.is_finite()) {
        return Err("the lift/weight ratio must be above 0".into());
    }
    if inp.reduced_sigma && inp.landing != LandingType::Flared {
        return Err("Table I note (b) halves the sigmas for flared field landings only".into());
    }
    let t = inp.landing;
    let carrier_centreline = matches!(t, LandingType::CbA | LandingType::CbBc);
    let v_td = 1.05 * inp.vpa_kn;
    let v_e = if t == LandingType::CbA {
        v_td - 20.0
    } else {
        v_td
    };
    let sink = sink_speed(t, v_td);
    let (s_td, s_e) = if t == LandingType::CbA {
        (4.0, 5.0)
    } else {
        (5.0, 8.0)
    };
    let s_yaw = if matches!(t, LandingType::Flared | LandingType::Lbt) {
        2.5
    } else {
        3.0
    };
    let mut spec = vec![
        (v_td, s_td, 0.0),
        (v_e, s_e, 0.0),
        (sink.mean_fps, sink.sigma_fps, sink.skew),
        (inp.pitch_deg[0], 2.25, 0.0),
        (2.0, 2.5, 0.0),
        (0.0, 3.0, 0.0),
        (0.0, s_yaw, 0.0),
    ];
    if carrier_centreline {
        spec.push((0.0, 6.0, 0.0));
    }
    let halve = if inp.reduced_sigma { 0.5 } else { 1.0 };
    let n = spec.len();
    let p0 = sink.p0;
    let pt = p0 * 0.5_f64.powi(n as i32 - 1);
    let variables: Vec<Variable> = spec
        .into_iter()
        .zip(NAMES)
        .map(|((mean, sigma, skew), name)| {
            let mut v = Variable {
                name,
                mean,
                sigma: sigma * halve,
                skew,
                min: 0.0,
                max: 0.0,
            };
            v.min = value(&v, p0, false);
            v.max = value(&v, p0, true);
            // Speeds cannot be negative.
            if name.starts_with("v_") {
                v.min = v.min.max(0.0);
            }
            v
        })
        .collect();
    let mut orders = if inp.orders.is_empty() {
        vec![1, 2, n]
    } else {
        inp.orders.clone()
    };
    orders.sort_unstable();
    orders.dedup();
    if orders.iter().any(|&k| k == 0 || k > n) {
        return Err(format!("orders must be 1 to {n} for this landing type"));
    }
    // P of a variable left at its mean: "greater than", since the value is at the mean.
    let at_mean: Vec<f64> = variables
        .iter()
        .map(|v| pearson_iii_tail(0.0, v.skew, true))
        .collect();

    let mut cases = Vec::new();
    for (pitch_index, &pitch) in inp.pitch_deg.iter().enumerate() {
        for &k in &orders {
            for set in subsets(n, k) {
                let rest: f64 = (0..n)
                    .filter(|i| set & (1 << i) == 0)
                    .map(|i| at_mean[i])
                    .product();
                let p = (pt / rest).powf(1.0 / k as f64).max(p0);
                // Deviates depend only on (skew, side), so compute each once per set.
                let normal = pearson_iii_k(p, 0.0, true);
                let skewed = [
                    pearson_iii_k(p, sink.skew, false),
                    pearson_iii_k(p, sink.skew, true),
                ];
                for signs in 0..1u32 << k {
                    let mut bit = 0;
                    let mut clipped = false;
                    let values: Vec<f64> = variables
                        .iter()
                        .enumerate()
                        .map(|(i, v)| {
                            let mean = if i == 3 { pitch } else { v.mean };
                            let mut x = mean;
                            if set & (1 << i) != 0 {
                                let upper = signs & (1 << bit) != 0;
                                bit += 1;
                                let dev = if v.skew != 0.0 {
                                    skewed[usize::from(upper)]
                                } else if upper {
                                    normal
                                } else {
                                    -normal
                                };
                                x = mean + v.sigma * dev;
                            }
                            // Speeds cannot be negative (indices 0..=2).
                            if i < 3 && x < 0.0 {
                                clipped = true;
                                x = 0.0;
                            }
                            x
                        })
                        .collect();
                    let pitch_rate_deg_s =
                        (G_FPS2 / (1.69 * values[0]) * (inp.lift_ratio - 1.0)).to_degrees();
                    cases.push(Case {
                        pitch_index,
                        order: k,
                        values,
                        pitch_rate_deg_s,
                        clipped,
                    });
                }
            }
        }
    }
    Ok(Envelope {
        p0,
        pt,
        variables,
        cases,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(t: LandingType) -> Input {
        Input {
            landing: t,
            vpa_kn: 130.0,
            pitch_deg: vec![6.0],
            lift_ratio: 1.1,
            reduced_sigma: false,
            orders: vec![],
        }
    }

    #[test]
    fn pt_matches_table_i() {
        for (t, pt, n) in [
            (LandingType::CbA, 7.8125e-6, 8),
            (LandingType::CbBc, 7.8125e-6, 8),
            (LandingType::CbD, 1.5625e-5, 7),
            (LandingType::Flared, 1.5625e-6, 7),
            (LandingType::Lbt, 1.5625e-5, 7),
            (LandingType::Stol, 1.5625e-5, 7),
        ] {
            let e = generate(&input(t)).unwrap();
            assert!((e.pt - pt).abs() < 1e-12, "{t:?} {}", e.pt);
            assert_eq!(e.variables.len(), n, "{t:?}");
        }
    }

    #[test]
    fn every_case_has_the_joint_probability_pt() {
        for t in [LandingType::CbA, LandingType::Flared] {
            let e = generate(&input(t)).unwrap();
            for c in e.cases.iter().filter(|c| !c.clipped) {
                let product: f64 = e
                    .variables
                    .iter()
                    .zip(&c.values)
                    .map(|(v, &x)| {
                        let k = (x - v.mean) / v.sigma;
                        pearson_iii_tail(k, v.skew, k >= -1e-9)
                    })
                    .product();
                assert!((product / e.pt - 1.0).abs() < 1e-6, "{t:?} {c:?} {product}");
            }
        }
    }

    #[test]
    fn counts_and_single_extremes() {
        let e = generate(&input(LandingType::CbA)).unwrap();
        // 8 variables: 16 single, 28 x 4 pairs, 256 with all.
        assert_eq!(e.cases.len(), 16 + 112 + 256);
        let max_sink = e
            .cases
            .iter()
            .filter(|c| c.order == 1)
            .map(|c| c.values[2])
            .fold(f64::MIN, f64::max);
        let s = sink_speed(LandingType::CbA, 136.5);
        assert!((max_sink - s.design_fps).abs() < 1e-9);
        // Pitch rate, note (c), at the mean touchdown speed 136.5 kn.
        let q = (32.2_f64 / (1.69 * 136.5) * 0.1).to_degrees();
        assert!(e
            .cases
            .iter()
            .any(|c| (c.pitch_rate_deg_s - q).abs() < 1e-9));
    }

    #[test]
    fn reduced_sigma_is_for_flared_only() {
        let mut i = input(LandingType::Lbt);
        i.reduced_sigma = true;
        assert!(generate(&i).is_err());
        i.landing = LandingType::Flared;
        let e = generate(&i).unwrap();
        assert!((e.variables[0].sigma - 2.5).abs() < 1e-12);
    }
}
