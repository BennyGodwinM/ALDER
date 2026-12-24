//! Spanwise wing lift by Weissinger's L-method, the option `aero.span_loading = "weissinger"`: a
//! lifting line on the quarter-chord line, the boundary condition of no flow through the wing at the
//! three-quarter chord (J. Weissinger, NACA TM 1120, 1947; J. DeYoung and C. W. Harper, NACA Report
//! 921, 1948). Unlike Schrenk's approximation it knows the sweep, the aspect ratio and the twist.
//!
//! It is solved with horseshoe vortices (one chordwise, [`PANELS`] per semi-span, edges at
//! `eta = sin(theta)`, control points at the mid-`theta`), not with the report's seven-point series;
//! the two agree (see `docs/src/validation/wing_aero.md`). Compressibility by Prandtl-Glauert, as in
//! Report 921: the wing is stretched along x by `1/beta`, which keeps a section lift-curve slope of
//! `2 pi / beta`. Flat wake, no dihedral, no fuselage, no nacelles; attached subsonic flow.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

/// Horseshoe vortices per semi-span.
const PANELS: usize = 100;
/// Highest Mach number of the Prandtl-Glauert stretch; higher Mach numbers are held at it.
pub const MACH_MAX: f64 = 0.95;

/// Wing planform and flow. `sweep_qc_rad` is the quarter-chord sweep, `tip_twist_rad` the twist at
/// the tip relative to the root (negative = washout), linear along the span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    pub aspect_ratio: f64,
    pub taper: f64,
    pub sweep_qc_rad: f64,
    pub tip_twist_rad: f64,
    pub mach: f64,
    /// Section lift-curve slope over `2 pi / beta` (1 in ALDER's loads). The control point lies this
    /// fraction of half a chord behind the lifting line (Report 921, p. 7).
    pub section_slope_ratio: f64,
}

/// Span loading of one semi-span.
#[derive(Clone, Debug, PartialEq)]
pub struct SpanLoad {
    /// Stations of the control points, as `theta = asin(eta)`.
    theta: Vec<f64>,
    /// Additional loading `c cl / (c_mean CL)` at the control points (its integral over `eta` is 1).
    additional: Vec<f64>,
    /// Basic loading of the twist `c cl / c_mean` at zero wing lift, at the control points.
    basic: Vec<f64>,
    /// Wing lift-curve slope per radian.
    pub cl_alpha_per_rad: f64,
}

impl SpanLoad {
    fn at(v: &[f64], theta: &[f64], eta: f64) -> f64 {
        let t = eta.abs().min(1.0).asin();
        let n = theta.len();
        // Symmetric about the centreline, zero at the tip.
        if t <= theta[0] {
            return v[0];
        }
        if t >= theta[n - 1] {
            return v[n - 1] * (FRAC_PI_2 - t).max(0.0) / (FRAC_PI_2 - theta[n - 1]);
        }
        let i = theta.partition_point(|&x| x < t);
        let f = (t - theta[i - 1]) / (theta[i] - theta[i - 1]);
        v[i - 1] + f * (v[i] - v[i - 1])
    }

    /// Additional loading `c cl / (c_mean CL)` at the fraction `eta` of the semi-span.
    pub fn additional(&self, eta: f64) -> f64 {
        Self::at(&self.additional, &self.theta, eta)
    }

    /// Basic loading `c cl / c_mean` of the twist (zero wing lift) at `eta`.
    pub fn basic(&self, eta: f64) -> f64 {
        Self::at(&self.basic, &self.theta, eta)
    }

    /// Spanwise centre of pressure of the additional load, fraction of the semi-span.
    pub fn eta_cp(&self) -> f64 {
        // The horseshoes carry a constant circulation each: integrate them exactly.
        let d = FRAC_PI_2 / self.theta.len() as f64;
        let (mut load, mut moment) = (0.0, 0.0);
        for (j, g) in self.additional.iter().enumerate() {
            let (a, b) = ((j as f64 * d).sin(), ((j + 1) as f64 * d).sin());
            load += g * (b - a);
            moment += g * (b - a) * 0.5 * (a + b);
        }
        moment / load
    }
}

/// Upwash at `(x, y)` in the wing plane of a horseshoe vortex of unit circulation: the bound segment
/// from `a` to `b` (`b` to the right) and two trailing legs to `x = +infinity`.
fn horseshoe(x: f64, y: f64, a: (f64, f64), b: (f64, f64)) -> f64 {
    let (ax, ay) = (x - a.0, y - a.1);
    let (bx, by) = (x - b.0, y - b.1);
    let (sx, sy) = (b.0 - a.0, b.1 - a.1);
    let (ra, rb) = (ax.hypot(ay), bx.hypot(by));
    let cross = ax * by - ay * bx;
    // On the straight extension of the bound segment its induced velocity is zero.
    let bound = if cross.abs() <= 1e-10 * ra * rb {
        0.0
    } else {
        ((sx * ax + sy * ay) / ra - (sx * bx + sy * by) / rb) / cross
    };
    let legs = (1.0 + bx / rb) / by - (1.0 + ax / ra) / ay;
    (bound + legs) / (4.0 * PI)
}

/// Solve `a x = b` for two right-hand sides by Gaussian elimination with partial pivoting.
fn solve2(mut a: Vec<Vec<f64>>, mut b: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let n = b.len();
    for k in 0..n {
        let p = (k..n)
            .max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))
            .expect("a row");
        a.swap(k, p);
        b.swap(k, p);
        let (top, rest) = a.split_at_mut(k + 1);
        let pivot = &top[k];
        for (i, row) in rest.iter_mut().enumerate() {
            let f = row[k] / pivot[k];
            for (r, p) in row[k..].iter_mut().zip(&pivot[k..]) {
                *r -= f * p;
            }
            let rhs = b[k];
            b[k + 1 + i][0] -= f * rhs[0];
            b[k + 1 + i][1] -= f * rhs[1];
        }
    }
    for k in (0..n).rev() {
        for side in 0..2 {
            let mut s = b[k][side];
            for j in k + 1..n {
                s -= a[k][j] * b[j][side];
            }
            b[k][side] = s / a[k][k];
        }
    }
    b
}

fn compute(i: &Input, panels: usize) -> SpanLoad {
    // Semi-span 1; lengths along x stretched by 1/beta (Prandtl-Glauert).
    let beta = (1.0 - i.mach.clamp(0.0, MACH_MAX).powi(2)).sqrt();
    let c_mean = 2.0 / i.aspect_ratio;
    let cr = 2.0 * c_mean / (1.0 + i.taper);
    let tan = i.sweep_qc_rad.tan() / beta;
    let d = FRAC_PI_2 / panels as f64;
    let edge: Vec<(f64, f64)> = (0..=panels)
        .map(|j| {
            let y = (j as f64 * d).sin();
            (tan * y, y)
        })
        .collect();
    let theta: Vec<f64> = (0..panels).map(|j| (j as f64 + 0.5) * d).collect();
    let mut a = vec![vec![0.0; panels]; panels];
    let mut rhs = vec![[0.0; 2]; panels];
    for (k, t) in theta.iter().enumerate() {
        let y = t.sin();
        let chord = cr * (1.0 - (1.0 - i.taper) * y) / beta;
        let x = tan * y + 0.5 * i.section_slope_ratio * chord;
        for j in 0..panels {
            let (p, q) = (edge[j], edge[j + 1]);
            // The horseshoe and its mirror image on the left wing (symmetric loading).
            a[k][j] = horseshoe(x, y, p, q) + horseshoe(x, y, (q.0, -q.1), (p.0, -p.1));
        }
        // No flow through the wing: the vortices' upwash is minus the incidence (V = 1).
        rhs[k] = [-1.0, -i.tip_twist_rad * y];
    }
    let gamma = solve2(a, rhs);
    // Lift per unit span is rho V Gamma, so c cl = 2 Gamma.
    let width: Vec<f64> = (0..panels).map(|j| edge[j + 1].1 - edge[j].1).collect();
    let total = |side: usize| -> f64 {
        gamma
            .iter()
            .zip(&width)
            .map(|(g, w)| 2.0 * g[side] * w)
            .sum()
    };
    let (l_alpha, l_twist) = (total(0), total(1));
    let additional: Vec<f64> = gamma.iter().map(|g| 2.0 * g[0] / l_alpha).collect();
    let basic = gamma
        .iter()
        .zip(&additional)
        .map(|(g, a)| (2.0 * g[1] - l_twist * a) / c_mean)
        .collect();
    SpanLoad {
        theta,
        additional,
        basic,
        // CL = (both semi-spans' load) / (S = 2 c_mean) per radian, q = 1.
        cl_alpha_per_rad: l_alpha / c_mean,
    }
}

thread_local! {
    static SOLVED: RefCell<HashMap<[u64; 6], Rc<SpanLoad>>> = RefCell::new(HashMap::new());
}

/// The span loading of a wing. The Mach number is rounded to 0.001, and solutions are kept: the
/// balancing tail load asks for the same wing at many speeds.
pub fn weissinger(i: &Input) -> Rc<SpanLoad> {
    let i = Input {
        mach: (i.mach.clamp(0.0, MACH_MAX) * 1000.0).round() / 1000.0,
        ..*i
    };
    let key = [
        i.aspect_ratio,
        i.taper,
        i.sweep_qc_rad,
        i.tip_twist_rad,
        i.mach,
        i.section_slope_ratio,
    ]
    .map(f64::to_bits);
    SOLVED.with(|s| {
        if let Some(found) = s.borrow().get(&key) {
            return found.clone();
        }
        let out = Rc::new(compute(&i, PANELS));
        let mut s = s.borrow_mut();
        // A long-running process (the app) must not keep every wing it was ever given.
        if s.len() >= 512 {
            s.clear();
        }
        s.insert(key, out.clone());
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refining_the_lattice_hardly_moves_the_load() {
        for (a, taper, sweep) in [(6.0, 0.5, 35.0), (8.0, 1.0, 45.0), (4.0, 0.3, -30.0)] {
            let i = Input {
                aspect_ratio: a,
                taper,
                sweep_qc_rad: f64::to_radians(sweep),
                tip_twist_rad: -0.05,
                mach: 0.0,
                section_slope_ratio: 1.0,
            };
            let (c, f) = (compute(&i, PANELS), compute(&i, 2 * PANELS));
            println!(
                "A {a} taper {taper} sweep {sweep}: cp {} {} cla {} {} basic0 {} {}",
                c.eta_cp(),
                f.eta_cp(),
                c.cl_alpha_per_rad,
                f.cl_alpha_per_rad,
                c.basic(0.0),
                f.basic(0.0)
            );
            assert!((c.eta_cp() / f.eta_cp() - 1.0).abs() < 2e-3);
            assert!((c.cl_alpha_per_rad / f.cl_alpha_per_rad - 1.0).abs() < 4e-3);
        }
    }

    #[test]
    fn a_long_unswept_wing_tends_to_the_section_slope() {
        let cl = |a: f64| {
            weissinger(&Input {
                aspect_ratio: a,
                taper: 1.0,
                sweep_qc_rad: 0.0,
                tip_twist_rad: 0.0,
                mach: 0.0,
                section_slope_ratio: 1.0,
            })
            .cl_alpha_per_rad
        };
        assert!(cl(6.0) < cl(20.0) && cl(20.0) < cl(200.0) && cl(200.0) < 2.0 * PI);
        assert!(cl(200.0) > 0.95 * 2.0 * PI);
    }
}
