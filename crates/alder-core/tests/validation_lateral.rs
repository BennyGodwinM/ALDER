//! Validation of the lateral gust model (`gustlat`) against public published data.
//!
//! 1. Dutch roll and roll mode of three airplanes: NASA CR-2144 (Heffley and Jewell, "Aircraft Handling
//!    Qualities Data", December 1972, <https://ntrs.nasa.gov/citations/19730003312>), Sections VII (JetStar),
//!    VIII (Convair 880M) and IX (Boeing 747). Page numbers below are the printed ones; the PDF page is
//!    the printed page plus 6. Every number was read from the page image.
//! 2. The one-degree-of-freedom fin gust formula of 14 CFR 23.443(c) (1 January 2017 edition).
//! 3. NACA TN 3741 (Funk and Rhyne, 1956): calculated and flight-measured gust loads on the vertical tail
//!    of a jet bomber (B-45), and why ALDER's unsteady load is higher (lift functions of NACA Report 681).
//!
//! See `docs/src/validation/lateral.md` for what is and is not validated.

use alder_core::gustdyn::{self, Planform};
use alder_core::gustlat::{
    antisymmetric_lift_factor, build_model, FinData, LatAirplane, WingLat, FIN_STRIPS,
};
use alder_core::tail::helmbold_slope;
use std::f64::consts::PI;

const FT: f64 = 0.3048;
const LB: f64 = 0.453_592_37;
const SLUG_FT2: f64 = 1.355_817_948;
const PSF: f64 = 47.880_259;
const G_FPS2: f64 = 32.174;

/// One CR-2144 flight condition, in the report's units: W (lb), Ix, Iz, Ixz (slug ft2, body axes), V (ft/s),
/// q (lb/ft2), trim angle of attack (deg), Y_v, L'beta, N'beta, L'p, N'p, L'r, N'r (body axes), C_L_alpha
/// (per rad), then the published roots: 1/Ts (spiral), 1/Tr (roll), zeta_d and omega_d (Dutch roll).
struct Fc([f64; 19]);

struct Aircraft {
    name: &'static str,
    s_ft2: f64,
    b_ft: f64,
    /// Vertical tail, DIGITISED from the three-view drawing (about +/-10 % on area): area (ft2), height (ft),
    /// taper, leading-edge sweep (deg), root leading edge aft of the CG and above the CG (ft).
    fin: [f64; 6],
    /// Wing, DIGITISED from the same drawing: taper, leading-edge sweep (deg), centre-line leading edge
    /// ahead of the CG (ft, negative = ahead).
    wing: [f64; 3],
    cases: &'static [Fc],
}

// JetStar: S, b Figure VII-2 (p. 169); W, I, V, q, alpha Table VII-2 (p. 183); derivatives Table VII-7
// (p. 188); roots Table VII-8 (p. 189); C_L_alpha DIGITISED from the figure on p. 174 (condition 1:
// Table VII-1, p. 171). CG at 0.25 MGC, F.S. 477.9, W.L. 94.2 (Figure VII-1, p. 168).
// Convair 880M: S, b Figure VIII-2 (p. 196); Table VIII-1 (p. 198, C_L_alpha), VIII-3 (p. 200),
// VIII-8 (p. 205), VIII-9 (p. 206). CG F.S. 833.3, W.L. -19.2 (p. 195).
// Boeing 747: S, b Table IX-3 (p. 229); derivatives Table IX-8 (p. 234); roots Table IX-9 (p. 235, SAS off);
// C_L_alpha Tables IX-1, IX-2 (pp. 216-217, conditions 1 and 2) and DIGITISED from the figure on p. 220.
// CG F.S. 1339.9 (Figure IX-2, p. 213); its water line is not given: the fuselage reference line is ASSUMED.
#[rustfmt::skip]
const JETSTAR: &[Fc] = &[
    //  W lb      Ix         Iz         Ixz       V      q     alpha   Yv      L'b    N'b    L'p    N'p     L'r    N'r    CLa   1/Ts      1/Tr   zeta    wd
    Fc([23905.0, 42275.0, 160113.0, 5470.0, 224.0, 59.4, 6.5, -0.14, -4.05, 1.34, -1.85, -0.245, 0.517, -0.19, 5.0, -0.0112, 1.95, 0.0832, 1.45]),
    Fc([38205.0, 118779.0, 243518.0, 5061.0, 257.0, 78.4, 11.2, -0.1, -3.42, 1.1, -0.752, -0.173, 0.234, -0.172, 5.05, 0.00318, 0.958, 0.0229, 1.39]),
    Fc([38205.0, 118779.0, 243518.0, 5061.0, 447.0, 237.0, 4.0, -0.175, -5.27, 3.3, -1.3, -0.164, 0.181, -0.261, 5.15, 0.00535, 1.45, 0.0729, 1.97]),
    Fc([38205.0, 118779.0, 243518.0, 5061.0, 586.0, 408.0, 2.7, -0.229, -7.28, 5.47, -1.75, -0.187, 0.17, -0.333, 5.3, 0.00467, 1.89, 0.0856, 2.47]),
    Fc([38205.0, 118779.0, 243518.0, 5061.0, 363.0, 83.5, 9.9, -0.0756, -3.23, 1.21, -0.582, -0.121, 0.169, -0.125, 5.2, 0.000351, 0.741, 0.0147, 1.37]),
    Fc([38205.0, 118779.0, 243518.0, 5061.0, 570.0, 206.0, 4.5, -0.119, -4.43, 2.99, -0.935, -0.119, 0.124, -0.178, 5.35, 0.00242, 1.04, 0.0499, 1.86]),
    Fc([38205.0, 118779.0, 243518.0, 5061.0, 778.0, 383.0, 2.6, -0.167, -4.93, 5.63, -1.34, -0.137, 0.0868, -0.252, 5.95, 0.00186, 1.42, 0.069, 2.45]),
    Fc([38205.0, 118779.0, 243518.0, 5061.0, 484.0, 69.0, 11.4, -0.0469, -2.75, 1.02, -0.38, -0.084, 0.105, -0.0804, 5.25, -0.0008, 0.499, 0.00352, 1.26]),
    Fc([38205.0, 118779.0, 243518.0, 5061.0, 629.0, 117.0, 7.0, -0.0618, -2.93, 1.75, -0.492, -0.0758, 0.0936, -0.0994, 5.5, -0.000246, 0.576, 0.0267, 1.46]),
    Fc([38205.0, 118779.0, 243518.0, 5061.0, 774.0, 177.0, 4.2, -0.0781, -2.27, 2.66, -0.635, -0.0682, 0.0551, -0.12, 6.35, -0.000201, 0.68, 0.0453, 1.69]),
];
#[rustfmt::skip]
const CV880M: &[Fc] = &[
    //  W lb      Ix         Iz         Ixz       V      q     alpha   Yv      L'b    N'b    L'p    N'p     L'r    N'r    CLa   1/Ts      1/Tr   zeta    wd
    Fc([126007.0, 1150000.0, 3590000.0, 0.0, 226.0, 60.8, 5.2, -0.139, -3.19, 0.499, -1.39, -0.113, 0.98, -0.215, 4.66, 0.00912, 1.5, 0.119, 1.02]),
    Fc([126007.0, 1150000.0, 3590000.0, 0.0, 278.0, 92.2, 4.32, -0.148, -3.96, 0.763, -1.62, -0.0857, 0.756, -0.232, 4.52, 0.0123, 1.69, 0.136, 1.11]),
    Fc([155008.0, 1510000.0, 4100000.0, 0.0, 615.0, 216.0, 5.3, -0.115, -5.98, 1.42, -1.14, -0.0416, 0.434, -0.188, 4.28, 0.00789, 1.12, 0.112, 1.41]),
    Fc([155008.0, 1510000.0, 4100000.0, 0.0, 881.0, 444.0, 2.8, -0.17, -10.6, 2.98, -1.19, -0.0105, 0.409, -0.327, 4.41, 0.0184, 1.17, 0.132, 1.88]),
    Fc([155008.0, 1510000.0, 4100000.0, 0.0, 681.0, 171.0, 8.3, -0.0842, -5.38, 1.02, -0.863, -0.0453, 0.364, -0.13, 4.62, 0.00553, 0.792, 0.105, 1.33]),
    Fc([155008.0, 1510000.0, 4100000.0, 0.0, 779.0, 224.0, 4.65, -0.0969, -6.64, 1.5, -0.884, -0.024, 0.384, -0.156, 4.8, 0.0079, 0.871, 0.0903, 1.43]),
    Fc([155008.0, 1510000.0, 4100000.0, 0.0, 837.0, 259.0, 4.04, -0.108, -7.72, 1.82, -0.893, -0.0165, 0.401, -0.169, 4.9, 0.00837, 0.875, 0.0931, 1.54]),
];
#[rustfmt::skip]
const B747: &[Fc] = &[
    //  W lb      Ix         Iz         Ixz       V      q     alpha   Yv      L'b    N'b    L'p    N'p     L'r    N'r    CLa   1/Ts      1/Tr   zeta    wd
    Fc([564032.0, 14200000.0, 45400000.0, 870050.0, 221.0, 58.1, 8.5, -0.089, -1.33, 0.168, -0.975, -0.166, 0.327, -0.217, 5.67, 0.0427, 1.11, 0.0878, 0.735]),
    Fc([564032.0, 14200000.0, 45400000.0, 870050.0, 278.0, 92.2, 5.7, -0.0997, -1.63, 0.247, -1.1, -0.125, 0.198, -0.229, 5.7, 0.0465, 1.23, 0.107, 0.746]),
    Fc([636636.0, 18200000.0, 49700000.0, 970056.0, 502.0, 300.0, 3.1, -0.143, -3.19, 0.81, -1.12, -0.0706, 0.379, -0.246, 4.4, 0.0194, 1.23, 0.126, 1.06]),
    Fc([636636.0, 18200000.0, 49700000.0, 970056.0, 726.0, 626.0, 0.0, -0.197, -5.45, 1.82, -1.47, -0.0214, 0.256, -0.344, 4.0, 0.0203, 1.56, 0.153, 1.4]),
    Fc([636636.0, 18200000.0, 49700000.0, 970056.0, 518.0, 170.0, 6.8, -0.0822, -2.05, 0.419, -0.652, -0.0701, 0.376, -0.14, 4.65, 0.00903, 0.745, 0.0693, 0.863]),
    Fc([636636.0, 18200000.0, 49700000.0, 970056.0, 674.0, 288.0, 2.5, -0.104, -2.96, 0.923, -0.804, -0.0531, 0.317, -0.193, 4.5, 0.0108, 0.913, 0.0823, 1.07]),
    Fc([636636.0, 18200000.0, 49700000.0, 970056.0, 830.0, 436.0, 0.0, -0.12, -4.12, 1.62, -0.974, -0.0157, 0.292, -0.232, 4.25, 0.0103, 1.06, 0.0981, 1.31]),
    Fc([636636.0, 18200000.0, 49700000.0, 970056.0, 678.0, 135.0, 7.3, -0.0488, -1.45, 0.404, -0.404, -0.0366, 0.312, -0.0963, 5.0, -0.00234, 0.462, 0.0568, 0.788]),
    Fc([636636.0, 18200000.0, 49700000.0, 970056.0, 774.0, 177.0, 4.6, -0.0558, -3.05, 0.598, -0.465, -0.0318, 0.388, -0.115, 4.9, 0.0073, 0.562, 0.0349, 0.947]),
    Fc([636636.0, 18200000.0, 49700000.0, 970056.0, 871.0, 224.0, 2.4, -0.0606, -1.32, 0.971, -0.459, 0.00284, 0.28, -0.141, 5.55, -0.00777, 0.478, 0.0929, 1.02]),
];

const AIRCRAFT: [Aircraft; 3] = [
    Aircraft {
        name: "JetStar",
        s_ft2: 542.5,
        b_ft: 53.75,
        fin: [98.2, 11.36, 0.39, 36.6, 15.5, 3.7],
        wing: [0.30, 33.0, -10.6],
        cases: JETSTAR,
    },
    Aircraft {
        name: "Convair 880M",
        s_ft2: 2000.0,
        b_ft: 120.0,
        fin: [281.0, 21.6, 0.33, 41.0, 42.2, 6.7],
        wing: [0.27, 38.5, -25.3],
        cases: CV880M,
    },
    Aircraft {
        name: "Boeing 747",
        s_ft2: 5500.0,
        b_ft: 195.68,
        fin: [889.0, 34.0, 0.31, 50.4, 71.0, 15.9],
        wing: [0.30, 40.7, -46.0],
        cases: B747,
    },
];

// ---- small complex arithmetic for the roots of a polynomial ----------------------------------

#[derive(Clone, Copy)]
struct C(f64, f64);
impl C {
    fn add(self, o: C) -> C {
        C(self.0 + o.0, self.1 + o.1)
    }
    fn sub(self, o: C) -> C {
        C(self.0 - o.0, self.1 - o.1)
    }
    fn mul(self, o: C) -> C {
        C(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn div(self, o: C) -> C {
        let d = o.0 * o.0 + o.1 * o.1;
        C(
            (self.0 * o.0 + self.1 * o.1) / d,
            (self.1 * o.0 - self.0 * o.1) / d,
        )
    }
}

/// Roots of `x^n + c[0] x^(n-1) + ... + c[n-1]` (Durand-Kerner).
fn roots(c: &[f64]) -> Vec<C> {
    let n = c.len();
    let seed = C(0.4, 0.9);
    let mut z: Vec<C> = Vec::new();
    let mut p = C(1.0, 0.0);
    for _ in 0..n {
        p = p.mul(seed);
        z.push(p);
    }
    for _ in 0..500 {
        for i in 0..n {
            let mut f = C(1.0, 0.0);
            for &ck in c {
                f = f.mul(z[i]).add(C(ck, 0.0));
            }
            let mut d = C(1.0, 0.0);
            for j in 0..n {
                if j != i {
                    d = d.mul(z[i].sub(z[j]));
                }
            }
            z[i] = z[i].sub(f.div(d));
        }
    }
    z
}

/// Characteristic polynomial of a small square matrix (Faddeev-LeVerrier).
fn eigenvalues<const N: usize>(a: &[[f64; N]; N]) -> Vec<C> {
    let mut m = [[0.0; N]; N];
    let mut c = [0.0; N];
    let mut prev = 1.0;
    for (k, ck) in c.iter_mut().enumerate() {
        for (i, row) in m.iter_mut().enumerate() {
            row[i] += prev;
        }
        let mut am = [[0.0; N]; N];
        for i in 0..N {
            for j in 0..N {
                am[i][j] = (0..N).map(|l| a[i][l] * m[l][j]).sum();
            }
        }
        prev = -(0..N).map(|i| am[i][i]).sum::<f64>() / (k + 1) as f64;
        *ck = prev;
        m = am;
    }
    roots(&c)
}

/// Dutch roll natural frequency (rad/s) and damping ratio, and roll mode 1/T (1/s): the complex pair and
/// the fastest real root.
#[derive(Clone, Copy, Debug)]
struct Modes {
    wd: f64,
    zeta: f64,
    roll: f64,
}

fn modes(ev: &[C]) -> Modes {
    let cx = ev.iter().find(|e| e.1 > 1e-5).expect("an oscillatory mode");
    let wd = cx.0.hypot(cx.1);
    let roll = ev
        .iter()
        .filter(|e| e.1.abs() <= 1e-5)
        .map(|e| -e.0)
        .fold(f64::NEG_INFINITY, f64::max);
    Modes {
        wd,
        zeta: -cx.0 / wd,
        roll,
    }
}

// ---- the published airplane ------------------------------------------------------------------

/// Stability-axis inertias (slug ft2) and dimensional moment derivatives `[L; N] / [beta, p, r]` (ft lb
/// per rad or rad/s) from the report's body-axis primed derivatives.
struct Stab {
    ix: f64,
    iz: f64,
    ixz: f64,
    d: [[f64; 3]; 2],
}

fn stability_axes(fc: &Fc) -> Stab {
    let [_, ix, iz, ixz, _, _, al, _, lb, nb, lp, np, lr, nr, ..] = fc.0;
    let (s, c) = al.to_radians().sin_cos();
    let rot = [[c, s], [-s, c]];
    // M = J x_dot: the dimensional derivatives are J times the primed ones.
    let j = [[ix, -ixz], [-ixz, iz]];
    let prim = [[lb, lp, lr], [nb, np, nr]];
    let mut d = [[0.0; 3]; 2];
    for r in 0..2 {
        for k in 0..3 {
            d[r][k] = j[r][0] * prim[0][k] + j[r][1] * prim[1][k];
        }
    }
    // rotate: moments and inertia by R, the roll and yaw rates back by R^T
    let sum2 = |f: &dyn Fn(usize) -> f64| f(0) + f(1);
    let ds: [[f64; 3]; 2] = std::array::from_fn(|r| {
        std::array::from_fn(|k| {
            sum2(&|i| {
                if k == 0 {
                    rot[r][i] * d[i][0]
                } else {
                    rot[r][i] * sum2(&|b| d[i][1 + b] * rot[k - 1][b])
                }
            })
        })
    });
    let js: [[f64; 2]; 2] = std::array::from_fn(|r| {
        std::array::from_fn(|k| sum2(&|i| sum2(&|b| rot[r][i] * j[i][b] * rot[k][b])))
    });
    Stab {
        ix: js[0][0],
        iz: js[1][1],
        ixz: -js[0][1],
        d: ds,
    }
}

/// The report's own linear model in stability axes, states `[beta, p, r, phi]`, level flight. `gravity`
/// and `ixz` switch off the two terms that ALDER's lateral model does not have.
fn reference_modes(fc: &Fc, gravity: bool, ixz: bool) -> Modes {
    let st = stability_axes(fc);
    let (v, yv) = (fc.0[4], fc.0[7]);
    let k = if ixz { st.ixz } else { 0.0 };
    let det = st.ix * st.iz - k * k;
    let inv = [[st.iz / det, k / det], [k / det, st.ix / det]];
    let mut a = [[0.0; 4]; 4];
    a[0] = [yv, 0.0, -1.0, if gravity { G_FPS2 / v } else { 0.0 }];
    for (row, m) in a[1..3].iter_mut().zip(inv) {
        for (x, (l, n)) in row.iter_mut().zip(st.d[0].iter().zip(&st.d[1])) {
            *x = m[0] * l + m[1] * n;
        }
    }
    a[3][1] = 1.0;
    modes(&eigenvalues(&a))
}

/// Non-dimensional stability-axis derivatives.
#[derive(Clone, Copy, Default, Debug)]
struct Derivs {
    cy_b: f64,
    cl_b: f64,
    cn_b: f64,
    cl_p: f64,
    cn_p: f64,
    cl_r: f64,
    cn_r: f64,
    cy_p: f64,
    cy_r: f64,
}

fn published(a: &Aircraft, fc: &Fc) -> Derivs {
    let st = stability_axes(fc);
    let (w, v, q, yv) = (fc.0[0], fc.0[4], fc.0[5], fc.0[7]);
    let qsb = q * a.s_ft2 * a.b_ft;
    let rate = a.b_ft / (2.0 * v);
    Derivs {
        cy_b: yv * w / G_FPS2 * v / (q * a.s_ft2),
        cl_b: st.d[0][0] / qsb,
        cn_b: st.d[1][0] / qsb,
        cl_p: st.d[0][1] / (qsb * rate),
        cn_p: st.d[1][1] / (qsb * rate),
        cl_r: st.d[0][2] / (qsb * rate),
        cn_r: st.d[1][2] / (qsb * rate),
        cy_p: 0.0,
        cy_r: 0.0,
    }
}

// ---- ALDER's inputs --------------------------------------------------------------------------

/// Options of the input derivation, for the sensitivity runs.
#[derive(Clone, Copy)]
struct Opt {
    fin_area_scale: f64,
    fin_arm_scale: f64,
    /// Give the body terms so that C_Y_beta and C_n_beta equal the published values; `false`: fin only.
    body: bool,
}
const BASE: Opt = Opt {
    fin_area_scale: 1.0,
    fin_arm_scale: 1.0,
    body: true,
};

/// ALDER's lateral airplane for one condition, with air density (kg/m3) and true airspeed (m/s).
///
/// * mass, I_xx, I_zz: published, rotated to stability axes (I_xz is not an ALDER input).
/// * fin area, height, taper, sweep, position: digitised. Fin lift slope: ALDER's default (Helmbold,
///   geometric aspect ratio), dynamic pressure ratio 1, sidewash factor 1.
/// * body side force and yaw moment: published C_Y_beta and C_n_beta less the fin's share (derived).
/// * wing: published S, b, C_L_alpha; digitised taper and sweep.
/// * effective dihedral: chosen so that fin plus wing give the published C_l_beta (derived).
///
/// The static derivatives therefore match by construction; C_l_p, C_n_p, C_l_r, C_n_r, C_Y_p and C_Y_r are
/// ALDER's own, and so are the modes.
fn alder(a: &Aircraft, fc: &Fc, o: Opt) -> (LatAirplane, f64, f64) {
    let p = published(a, fc);
    let st = stability_axes(fc);
    let [area, height, taper, sweep, le_aft, above] = a.fin;
    let [wtaper, wsweep, wle] = a.wing;
    let (s, b) = (a.s_ft2 * FT * FT, a.b_ft * FT);
    let fin_area = area * o.fin_area_scale * FT * FT;
    let h = height * FT;
    let a_fin = helmbold_slope(h * h / fin_area);
    let fin = FinData {
        area_m2: fin_area,
        height_m: h,
        taper,
        sweep_le_rad: sweep.to_radians(),
        root_le_x_m: le_aft * FT * o.fin_arm_scale,
        root_le_z_m: above * FT,
        a_per_rad: a_fin,
        elastic_axis_frac: 0.4,
        mass_per_strip_kg: None,
    };
    let cy_fin = a_fin * fin_area / s;
    let body = o.body.then(|| {
        let cy = -p.cy_b - cy_fin;
        assert!(cy > 0.0, "{}: fin alone exceeds C_Y_beta", a.name);
        let cn = cy_fin * fin.x_ac() / b - p.cn_b;
        (cy, s, cn * b / cy)
    });
    // chord-weighted height of the fin strips above the roll axis
    let (mut c0, mut c1) = (0.0, 0.0);
    for k in 0..FIN_STRIPS {
        let eta = (k as f64 + 0.5) / FIN_STRIPS as f64;
        let c = 1.0 - (1.0 - taper) * eta;
        c0 += c;
        c1 += c * (fin.root_le_z_m + eta * h);
    }
    let cl_b_fin = -cy_fin * (c1 / c0) / b;
    let cla = fc.0[14];
    // strip theory: C_l_beta of the wing = -Gamma a (1 + 2 lambda) / (6 (1 + lambda))
    let planform = Planform {
        area_m2: s,
        span_m: b,
        taper: wtaper,
    };
    let a_anti = cla * antisymmetric_lift_factor(&planform, wsweep.to_radians());
    let gamma = -(p.cl_b - cl_b_fin) / (a_anti * (1.0 + 2.0 * wtaper) / (6.0 * (1.0 + wtaper)));
    let mac = 2.0 / 3.0 * planform.chord(0.0) * (1.0 + wtaper + wtaper * wtaper) / (1.0 + wtaper);
    let y_mac = b / 6.0 * (1.0 + 2.0 * wtaper) / (1.0 + wtaper);
    let ap = LatAirplane {
        mass_kg: fc.0[0] * LB,
        izz_kgm2: st.iz * SLUG_FT2,
        x_cg_m: 0.0,
        z_cg_m: 0.0,
        fin,
        fin_modes: Vec::new(),
        body,
        wing: Some(WingLat {
            ixx_kgm2: st.ix * SLUG_FT2,
            planform,
            sweep_le_rad: wsweep.to_radians(),
            root_le_x_m: wle * FT,
            x_ac_m: wle * FT + y_mac * wsweep.to_radians().tan() + 0.25 * mac,
            a_per_rad: cla,
            dihedral_eff_rad: gamma,
            mass_per_strip_kg: None,
            modes: Vec::new(),
            torsion: None,
        }),
        nacelle: None,
    };
    let (v, q) = (fc.0[4] * FT, fc.0[5] * PSF);
    (ap, 2.0 * q / (v * v), v)
}

/// Dutch roll and roll mode of ALDER's model, fitted to its free response: ALDER's time stepping runs a
/// short gust, and after the gust the yaw and roll accelerations obey a third-order linear recurrence
/// (the Dutch roll pair and the roll mode; heading and position do not load the airplane).
fn alder_modes(ap: &LatAirplane, rho: f64, v: f64) -> Modes {
    let model = build_model(ap, rho, v, false);
    let h_ft = 100.0;
    let (dt, t_end, every) = (0.02, 16.0, 5);
    let (step, y) = gustdyn::respond_history(&model, 5.0, v, h_ft, (dt, t_end));
    let first = ((2.0 * h_ft * FT / v + 0.2) / step).ceil() as usize;
    let mut ata = [[0.0; 3]; 3];
    let mut atb = [0.0; 3];
    for name in ["yaw_accel", "roll_accel"] {
        let i = model.outputs.iter().position(|o| o.name == name).unwrap();
        let s: Vec<f64> = y[i][first..].iter().step_by(every).copied().collect();
        let scale = s.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
        for w in s.windows(4) {
            let row = [w[2] / scale, w[1] / scale, w[0] / scale];
            for r in 0..3 {
                for c in 0..3 {
                    ata[r][c] += row[r] * row[c];
                }
                atb[r] += row[r] * w[3] / scale;
            }
        }
    }
    // Cramer's rule on the 3 by 3 normal equations
    let det = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let x: [f64; 3] = std::array::from_fn(|k| {
        let mut m = ata;
        for (row, b) in m.iter_mut().zip(atb) {
            row[k] = b;
        }
        det(&m) / det(&ata)
    });
    let ts = step * every as f64;
    let ev: Vec<C> = roots(&[-x[0], -x[1], -x[2]])
        .into_iter()
        .map(|z| C(z.0.hypot(z.1).ln() / ts, z.1.atan2(z.0) / ts))
        .collect();
    modes(&ev)
}

/// The derivatives that ALDER's strips amount to, written out from the flow each strip sees (see
/// `build_model`). Used to say which derivative causes a difference; `alder_derivatives_reproduce_the_fit`
/// checks that they give the same modes as ALDER's own time history.
fn alder_derivatives(a: &Aircraft, ap: &LatAirplane) -> Derivs {
    let (s, b) = (a.s_ft2 * FT * FT, a.b_ft * FT);
    // per unit 0.5 rho V: force toward +y = k (-V beta + x r - z p); N = -x Y, L = z Y
    let mut y = [0.0; 3]; // per [beta/(-V), p, r]
    let mut l = [0.0; 3];
    let mut n = [0.0; 3];
    let mut add = |k: f64, x: f64, z: f64| {
        let w = [1.0, -z, x];
        for i in 0..3 {
            y[i] += k * w[i];
            n[i] += -x * k * w[i];
            l[i] += z * k * w[i];
        }
    };
    let f = &ap.fin;
    let cr = 2.0 * f.area_m2 / (f.height_m * (1.0 + f.taper));
    for i in 0..FIN_STRIPS {
        let eta = (i as f64 + 0.5) / FIN_STRIPS as f64;
        let c = cr * (1.0 - (1.0 - f.taper) * eta);
        let x = f.root_le_x_m + eta * f.height_m * f.sweep_le_rad.tan() + 0.25 * c;
        add(
            f.a_per_rad * c * f.height_m / FIN_STRIPS as f64,
            x,
            f.root_le_z_m + eta * f.height_m,
        );
    }
    if let Some((cy, area, ahead)) = ap.body {
        // the body force has no roll arm
        add(cy * area, -ahead, 0.0);
    }
    // wing: vertical force k (y p + g V beta - g x r); L = -y F
    let w = ap.wing.as_ref().unwrap();
    let pf = &w.planform;
    let g = w.dihedral_eff_rad;
    // [beta, p, r]
    let mut lw = [0.0; 3];
    let a_wing = w.a_per_rad * antisymmetric_lift_factor(pf, w.sweep_le_rad);
    for eta in pf.eta() {
        let yk = eta * 0.5 * pf.span_m;
        let c = pf.chord(eta);
        let x = w.root_le_x_m + yk * w.sweep_le_rad.tan() + 0.25 * c;
        let k = a_wing * c * pf.span_m / gustdyn::STRIPS as f64;
        // dimensional factor V multiplies the beta term only
        lw[0] += -yk * k * g;
        lw[1] += -yk * k * yk;
        lw[2] += -yk * k * (-g * x);
    }
    // `y`, `n`, `l` of the fin and body are per [-V beta, p, r]; L_beta = -V l[0] + V lw[0]
    let sb = s * b;
    let rate = 0.5 * b;
    // non-dimensional: C = M / (0.5 rho V^2 S b) with the 0.5 rho V of the strips taken out
    Derivs {
        cy_b: -y[0] / s,
        cl_b: (-l[0] + lw[0]) / sb,
        cn_b: -n[0] / sb,
        cl_p: (l[1] + lw[1]) / (sb * rate),
        cn_p: n[1] / (sb * rate),
        cl_r: (l[2] + lw[2]) / (sb * rate),
        cn_r: n[2] / (sb * rate),
        cy_p: y[1] / (s * rate),
        cy_r: y[2] / (s * rate),
    }
}

/// Modes of the three-state system `[beta, p, r]` without gravity or I_xz made from a set of derivatives.
fn modes_from_derivatives(a: &Aircraft, ap: &LatAirplane, rho: f64, v: f64, d: &Derivs) -> Modes {
    let (s, b) = (a.s_ft2 * FT * FT, a.b_ft * FT);
    let q = 0.5 * rho * v * v;
    let rate = b / (2.0 * v);
    let fy = q * s / (ap.mass_kg * v);
    let fl = q * s * b / ap.wing.as_ref().unwrap().ixx_kgm2;
    let fn_ = q * s * b / ap.izz_kgm2;
    let m = [
        [fy * d.cy_b, fy * d.cy_p * rate, fy * d.cy_r * rate - 1.0],
        [fl * d.cl_b, fl * d.cl_p * rate, fl * d.cl_r * rate],
        [fn_ * d.cn_b, fn_ * d.cn_p * rate, fn_ * d.cn_r * rate],
    ];
    modes(&eigenvalues(&m))
}

// ---- tests -----------------------------------------------------------------------------------

fn each() -> impl Iterator<Item = (&'static Aircraft, usize, &'static Fc)> {
    AIRCRAFT.iter().flat_map(|a| {
        a.cases
            .iter()
            .enumerate()
            .map(move |(i, fc)| (a, i + 1, fc))
    })
}

fn rel(x: f64, r: f64) -> f64 {
    x / r - 1.0
}

#[test]
fn transcribed_data_reproduce_the_published_modes() {
    // A check of the reading of the report and of the axis change, not of ALDER: the report's own
    // equations built from the transcribed derivatives give its printed roots, to the three figures
    // the inputs carry.
    for (a, n, fc) in each() {
        let [.., ts, tr, zeta, wd] = fc.0;
        let m = reference_modes(fc, true, true);
        let at = format!("{} {n}", a.name);
        assert!(rel(m.wd, wd).abs() < 0.01, "{at} wd {} {wd}", m.wd);
        assert!(
            (m.zeta - zeta).abs() < 0.0015,
            "{at} zeta {} {zeta}",
            m.zeta
        );
        assert!(rel(m.roll, tr).abs() < 0.01, "{at} 1/Tr {} {tr}", m.roll);
        // The spiral root (1/Ts) is ill-conditioned and not used.
        let _ = ts;
    }
}

#[test]
fn alder_derivatives_reproduce_the_fit() {
    for (a, n, fc) in each() {
        let (ap, rho, v) = alder(a, fc, BASE);
        let fit = alder_modes(&ap, rho, v);
        let d = alder_derivatives(a, &ap);
        let an = modes_from_derivatives(a, &ap, rho, v, &d);
        let at = format!("{} {n}: fit {fit:?} derivatives {an:?}", a.name);
        assert!(rel(fit.wd, an.wd).abs() < 2e-3, "{at}");
        assert!((fit.zeta - an.zeta).abs() < 5e-4, "{at}");
        assert!(rel(fit.roll, an.roll).abs() < 5e-3, "{at}");
        // the statics were set to the published ones
        let p = published(a, fc);
        for (x, y) in [(d.cy_b, p.cy_b), (d.cl_b, p.cl_b), (d.cn_b, p.cn_b)] {
            assert!(rel(x, y).abs() < 0.01, "{at}: static {x} {y}");
        }
    }
}

#[test]
fn alder_with_the_published_rate_derivatives_is_the_report_without_gravity_and_ixz() {
    // Closes the account: the static derivatives match by construction, so whatever separates ALDER from
    // the published modes is its four rate derivatives, gravity and I_xz, and nothing else.
    for (a, n, fc) in each() {
        let (ap, rho, v) = alder(a, fc, BASE);
        let m = modes_from_derivatives(a, &ap, rho, v, &published(a, fc));
        let r = reference_modes(fc, false, false);
        let at = format!("{} {n}: {m:?} {r:?}", a.name);
        assert!(rel(m.wd, r.wd).abs() < 2e-3, "{at}");
        assert!((m.zeta - r.zeta).abs() < 5e-4, "{at}");
        assert!(rel(m.roll, r.roll).abs() < 2e-3, "{at}");
    }
}

#[test]
fn dutch_roll_and_roll_mode_against_cr_2144() {
    // The bounds are the errors actually obtained, rounded outwards. They are not acceptance criteria: the
    // causes are the missing wing C_n_p, C_l_r and C_n_r, gravity and I_xz, and strip-theory C_l_p (see
    // docs/src/validation/lateral.md). A change that moves ALDER outside them must be explained.
    let (mut wd_sum, mut z_sum, mut roll_sum, mut n_cases) = (0.0, 0.0, 0.0, 0.0);
    for (a, n, fc) in each() {
        let [.., tr, zeta, wd] = fc.0;
        let (ap, rho, v) = alder(a, fc, BASE);
        let m = alder_modes(&ap, rho, v);
        let (ew, ez, er) = (rel(m.wd, wd), m.zeta - zeta, rel(m.roll, tr));
        println!(
            "|{}|{n}|{wd}|{:.2}|{:+.0}%|{zeta:.3}|{:.3}|{ez:+.3}|{tr}|{:.2}|{:+.0}%|",
            a.name,
            m.wd,
            100.0 * ew,
            m.zeta,
            m.roll,
            100.0 * er
        );
        let at = format!("{} {n}", a.name);
        // Dutch roll frequency: ALDER is always low, most at the flaps-down conditions.
        assert!((-0.35..0.0).contains(&ew), "{at}: wd {ew}");
        // Damping ratio: ALDER is high except at one condition.
        assert!((-0.012..0.125).contains(&ez), "{at}: zeta {ez}");
        // Roll mode 1/T_r: from 8 % slow to 80 % fast.
        assert!((-0.09..0.80).contains(&er), "{at}: roll {er}");
        wd_sum += ew.abs();
        z_sum += ez.abs();
        roll_sum += er.abs();
        n_cases += 1.0;
    }
    let (w, z, r) = (wd_sum / n_cases, z_sum / n_cases, roll_sum / n_cases);
    println!("mean |wd| {w:.3} |zeta| {z:.3} |roll| {r:.3} over {n_cases}");
    assert!(w < 0.12 && z < 0.06 && r < 0.27, "{w} {z} {r}");
}

#[test]
fn cost_of_leaving_out_gravity_and_ixz() {
    // The report's own equations with and without the two terms ALDER does not have.
    let mut worst = [0.0_f64; 3];
    let mut sum = [0.0_f64; 3];
    let mut n_cases = 0.0;
    for (_, _, fc) in each() {
        let full = reference_modes(fc, true, true);
        let cut = reference_modes(fc, false, false);
        let d = [
            rel(cut.wd, full.wd),
            cut.zeta - full.zeta,
            rel(cut.roll, full.roll),
        ];
        for i in 0..3 {
            if d[i].abs() > worst[i].abs() {
                worst[i] = d[i];
            }
            sum[i] += d[i].abs();
        }
        n_cases += 1.0;
    }
    let mean = sum.map(|s| s / n_cases);
    println!("no gravity, no Ixz: mean {mean:?} worst {worst:?}");
    assert!(
        mean[0] < 0.06 && mean[1] < 0.03 && mean[2] < 0.08,
        "{mean:?}"
    );
    assert!(
        worst[0].abs() < 0.14 && worst[1].abs() < 0.08 && worst[2].abs() < 0.20,
        "{worst:?}"
    );
}

#[test]
fn digitised_fin_geometry_matters_little_to_the_modes() {
    // Static derivatives are held at the published values, so the digitised fin only sets how they split
    // between fin and body: 5 % on the fin station or 10 % on its area.
    let (mut w, mut z) = (0.0_f64, 0.0_f64);
    for (a, _, fc) in each() {
        let run = |o: Opt| {
            let (ap, rho, v) = alder(a, fc, o);
            alder_modes(&ap, rho, v)
        };
        let base = run(BASE);
        for o in [
            Opt {
                fin_arm_scale: 1.05,
                ..BASE
            },
            Opt {
                fin_area_scale: 1.10,
                ..BASE
            },
        ] {
            let m = run(o);
            w = w.max(rel(m.wd, base.wd).abs());
            z = z.max((m.zeta - base.zeta).abs());
        }
    }
    println!("sensitivity: wd {w:.4} zeta {z:.4}");
    assert!(w < 0.01 && z < 0.02, "{w} {z}");
}

/// 14 CFR 23.443(c) (1 January 2017 edition, printed p. 229): fin gust load `L = K_gt U_de V a S / 498`,
/// `K_gt = 0.88 mu / (5.3 + mu)`, `mu = (2 W / (rho c g a S)) (K / l)^2`, with `K` the yaw radius of
/// gyration and `l` the distance from the CG to the fin lift centre. The gust is the 1-cosine of
/// 23.333(c)(2)(i) (printed p. 218), 25 chords long, so the gradient distance is 12.5 chords; the fin's mean
/// geometric chord is used here, the chord that enters `mu` (our reading: the clause defines C for the wing).
/// Returns (`mu`, ALDER / formula) for the fin's peak side force with ALDER's unsteady lift in: the formula's
/// own idealisation (one degree of freedom, mass `I_zz / l^2` at the fin); ALDER's sway and yaw with the fin
/// alone; and the full model with body and wing roll.
fn gust_formula(a: &Aircraft, fc: &Fc) -> (f64, [f64; 3]) {
    let (full, rho, v) = alder(a, fc, BASE);
    let f = &full.fin;
    let chord = f.area_m2 / f.height_m;
    let arm = f.x_ac();
    let m_eq = full.izz_kgm2 / (arm * arm);
    let mu = 2.0 * m_eq / (rho * chord * f.a_per_rad * f.area_m2);
    let kgt = 0.88 * mu / (5.3 + mu);
    let u = 10.0; // m/s true airspeed; the models are linear
    let formula = kgt * 0.5 * rho * v * f.a_per_rad * f.area_m2 * u;

    let mut one = full.clone();
    one.body = None;
    one.wing = None;
    let mut heave = one.clone();
    heave.mass_kg = m_eq;
    heave.x_cg_m = arm;
    let peak = |ap: &LatAirplane| {
        let m = build_model(ap, rho, v, true);
        let i = m
            .outputs
            .iter()
            .position(|o| o.name == "fin_shear")
            .unwrap();
        let pk = gustdyn::respond(&m, u, v, 12.5 * chord / FT);
        pk.max[i] / formula
    };
    (mu, [peak(&heave), peak(&one), peak(&full)])
}

#[test]
fn one_degree_of_freedom_fin_gust_formula_of_23_443() {
    for (a, n, fc) in each() {
        let (mu, [one_dof, sway_yaw, full]) = gust_formula(a, fc);
        println!(
            "#{}|{n}|{mu:.0}|{one_dof:.3}|{sway_yaw:.3}|{full:.3}",
            a.name
        );
        let at = format!("{} {n}", a.name);
        // The formula's own idealisation: 2 %. Two different unsteady lift functions (Pratt's alleviation
        // factor and the Wagner/Kuessner lags used by ALDER) are not expected to agree more closely.
        assert!((0.99..1.02).contains(&one_dof), "{at}: {one_dof}");
        // Sway and yaw add the weathercock stiffness the formula does not have; body and roll add more.
        assert!((0.92..1.01).contains(&sway_yaw), "{at}: {sway_yaw}");
        assert!((0.72..1.01).contains(&full), "{at}: {full}");
    }
}

#[test]
fn one_degree_of_freedom_limit_over_the_range_of_mass_ratio() {
    let a = &AIRCRAFT[0];
    let (full, rho, v) = alder(a, &a.cases[2], BASE);
    for (mu, ratio) in [
        (3.0, 0.90),
        (5.0, 0.93),
        (10.0, 0.96),
        (20.0, 0.98),
        (50.0, 1.00),
        (100.0, 1.01),
    ] {
        let mut ap = full.clone();
        ap.body = None;
        ap.wing = None;
        let f = ap.fin.clone();
        let chord = f.area_m2 / f.height_m;
        ap.mass_kg = 0.5 * mu * rho * chord * f.a_per_rad * f.area_m2;
        ap.x_cg_m = f.x_ac();
        let m = build_model(&ap, rho, v, true);
        let i = m
            .outputs
            .iter()
            .position(|o| o.name == "fin_shear")
            .unwrap();
        let pk = gustdyn::respond(&m, 10.0, v, 12.5 * chord / FT);
        let kgt = 0.88 * mu / (5.3 + mu);
        let got = pk.max[i] / (kgt * 0.5 * rho * v * f.a_per_rad * f.area_m2 * 10.0);
        assert!((got - ratio).abs() < 0.01, "mu {mu}: {got}");
    }
}

// ---- NACA TN 3741: gust load on a vertical tail -----------------------------------------------

/// One flight of the B-45 of NACA TN 3741 (Funk and Rhyne, "An investigation of the loads on the vertical
/// tail of a jet-bomber airplane resulting from flight through rough air", October 1956,
/// <https://ntrs.nasa.gov/citations/19930084537>). Printed page = PDF page - 1. TN 3741 calls it a "jet-powered
/// medium bomber"; its reference 9, NACA RM L52G21 (NTRS 19930087215), names the B-45A, and the span (89.04 ft)
/// and wing area agree.
struct Flight {
    name: &'static str,
    // Table I (p. 24): weight (lb), equivalent airspeed (ft/s), air density (slug/ft3), I_z (slug ft2),
    // tail length (ft)
    w_lb: f64,
    ve_fps: f64,
    rho: f64,
    iz: f64,
    arm_ft: f64,
    // Table IV (p. 27): C_n_beta, C_n_r, C_Y_r of the airplane and C_Y_r of the measured tail part
    cn_b: f64,
    cn_r: f64,
    cy_r: f64,
    cy_r_vt: f64,
    // Figure 5 (pp. 32, 33): rms aerodynamic load on the tail above the strain gages (lb), calculated in
    // the report, measured with the narrow and with the wide filter
    rms_calc: f64,
    rms_measured: [f64; 2],
    // Figure 8 (p. 36), DIGITISED: frequency (cycles/s) and height (lb2 per (ft/s)2) of the peak of |T|^2
    fig8_peak: [f64; 2],
}

const FLIGHTS: [Flight; 2] = [
    Flight {
        name: "rearward c.g.",
        w_lb: 60_200.0,
        ve_fps: 662.0,
        rho: 0.002233,
        iz: 699_000.0,
        arm_ft: 32.1,
        cn_b: 0.072,
        cn_r: -0.052,
        cy_r: 0.14,
        cy_r_vt: 0.11,
        rms_calc: 712.0,
        rms_measured: [852.0, 840.0],
        fig8_peak: [0.333, 56.8e4],
    },
    Flight {
        name: "forward c.g.",
        w_lb: 61_200.0,
        ve_fps: 652.0,
        rho: 0.002337,
        iz: 735_000.0,
        arm_ft: 32.9,
        cn_b: 0.074,
        cn_r: -0.055,
        cy_r: 0.15,
        cy_r_vt: 0.11,
        rms_calc: 829.0,
        rms_measured: [917.0, 910.0],
        fig8_peak: [0.333, 56.8e4],
    },
];

// Table I (p. 24): wing area and span, total vertical tail area, the part above the strain gages, its mean
// aerodynamic chord (ft, ft2) and lift-curve slope (per rad); Table IV: C_Y_beta of the airplane and of the
// measured part.
const B45_S: f64 = 1175.0;
const B45_B: f64 = 89.04;
const B45_SVT: f64 = 127.8;
const B45_SVT_MEASURED: f64 = 96.0;
const B45_CVT: f64 = 9.57;
const B45_AVT: f64 = 1.83;
const B45_CY_B: f64 = -0.25;
const B45_CY_B_VT: f64 = -0.15;

fn true_airspeed_fps(f: &Flight) -> f64 {
    let q = 0.5 * 0.002378 * f.ve_fps * f.ve_fps;
    (2.0 * q / f.rho).sqrt()
}

/// The report's calculated transfer function, eq. (9) on p. 15, with the gust-penetration lag `P + iQ`
/// left at 1 (the report found it had very little effect): |load / gust velocity|, lb per ft/s, at `hz`.
fn report_transfer(f: &Flight, hz: f64) -> f64 {
    let v = true_airspeed_fps(f);
    let q = 0.5 * 0.002378 * f.ve_fps * f.ve_fps;
    let m = f.w_lb / G_FPS2;
    let mu = m / (f.rho * B45_S * B45_B);
    let k2 = f.iz / (m * B45_B * B45_B);
    let two_d = -v * f.cn_r / (4.0 * mu * k2 * B45_B) - v * B45_CY_B / (2.0 * mu * B45_B);
    let w02 = v * v * f.cn_b / (2.0 * mu * k2 * B45_B * B45_B)
        + v * v * (f.cn_r * B45_CY_B - f.cn_b * f.cy_r) / (8.0 * mu * mu * k2 * B45_B * B45_B);
    let w = 2.0 * PI * hz;
    let num = C(
        -w * w,
        w * v / (4.0 * mu * k2 * B45_B) * (f.cn_b * f.cy_r_vt / B45_CY_B_VT - f.cn_r),
    );
    let den = C(v * (w02 - w * w), v * two_d * w);
    let t = num.div(den);
    (q * B45_S * B45_CY_B_VT).abs() * t.0.hypot(t.1)
}

/// ALDER's model of the flight: sway and yaw (the report's two degrees of freedom), a rectangular fin of the
/// report's area and mean chord with its quarter chord at the tail length, and the rest of the airplane's side
/// force at the CG (the report takes the yawing moment to come from the tail alone).
fn b45_model(f: &Flight, unsteady: bool) -> gustdyn::Model {
    let chord = B45_CVT * FT;
    let ap = LatAirplane {
        mass_kg: f.w_lb * LB,
        izz_kgm2: f.iz * SLUG_FT2,
        x_cg_m: 0.0,
        z_cg_m: 0.0,
        fin: FinData {
            area_m2: B45_SVT * FT * FT,
            height_m: B45_SVT / B45_CVT * FT,
            taper: 1.0,
            sweep_le_rad: 0.0,
            root_le_x_m: f.arm_ft * FT - 0.25 * chord,
            root_le_z_m: 0.0,
            a_per_rad: B45_AVT,
            elastic_axis_frac: 0.4,
            mass_per_strip_kg: None,
        },
        fin_modes: Vec::new(),
        body: Some((-B45_CY_B - B45_AVT * B45_SVT / B45_S, B45_S * FT * FT, 0.0)),
        wing: None,
        nacelle: None,
    };
    build_model(&ap, f.rho * 515.378_8, true_airspeed_fps(f) * FT, unsteady)
}

/// ALDER's |tail load above the strain gages / gust velocity|, lb per ft/s.
fn alder_transfer(model: &gustdyn::Model, hz: f64) -> f64 {
    let i = model
        .outputs
        .iter()
        .position(|o| o.name == "fin_shear")
        .unwrap();
    let (re, im) = gustdyn::response(model, 2.0 * PI * hz)[i];
    // N per m/s to lb per ft/s, and the measured part of the tail
    re.hypot(im) * FT / 4.448_222 * B45_SVT_MEASURED / B45_SVT
}

/// Peak frequency (cycles/s) and peak of |T|^2 between 0.2 and 0.8 cycles/s.
fn peak(t: impl Fn(f64) -> f64) -> (f64, f64) {
    (0..=6000)
        .map(|i| 0.2 + 1e-4 * i as f64)
        .map(|f| (f, t(f).powi(2)))
        .fold((0.0, 0.0), |a, b| if b.1 > a.1 { b } else { a })
}

/// RMS load per ft/s of rms gust, `sqrt(integral |T(Omega V)|^2 Phi(Omega) dOmega)`, `Omega` in rad/ft.
fn rms(f: &Flight, t: impl Fn(f64) -> f64, phi: impl Fn(f64) -> f64) -> f64 {
    let v = true_airspeed_fps(f);
    let (lo, hi) = (1e-6_f64, 1.0_f64);
    let n = 6000;
    let mut sum = 0.0;
    let mut prev: Option<(f64, f64)> = None;
    for i in 0..=n {
        let om = lo * (hi / lo).powf(i as f64 / n as f64);
        let y = t(om * v / (2.0 * PI)).powi(2) * phi(om);
        if let Some((o0, y0)) = prev {
            sum += 0.5 * (y + y0) * (om - o0);
        }
        prev = Some((om, y));
    }
    sum.sqrt()
}

/// The report's spectrum of the side gust, eq. (10) on p. 16, per unit mean square, with `L` = 1000 ft (it
/// says L is "of the order of 1,000 feet or greater").
fn phi_report(om: f64) -> f64 {
    let l = 1000.0;
    let x2 = (om * l) * (om * l);
    l / PI * (1.0 + 3.0 * x2) / (1.0 + x2).powi(2)
}

#[test]
fn quasi_steady_tail_load_response_matches_tn_3741_eq_9() {
    for f in &FLIGHTS {
        let m = b45_model(f, false);
        // The two are the same equations of motion; 2 % covers the three-figure inputs of Table IV.
        for hz in [0.2, 0.3, 0.36, 0.4, 0.5, 0.7, 1.0, 1.6] {
            let r = alder_transfer(&m, hz) / report_transfer(f, hz);
            assert!((r - 1.0).abs() < 0.02, "{} {hz}: {r}", f.name);
        }
        // Calculated rms load (Figure 5), scaled from the report's value by the ratio of the two responses
        // under its gust spectrum: 711 against 712 lb and 829 against 829 lb.
        let ratio = rms(f, |h| alder_transfer(&m, h), phi_report)
            / rms(f, |h| report_transfer(f, h), phi_report);
        assert!((ratio - 1.0).abs() < 0.005, "{}: {ratio}", f.name);
        // ...and against the flight measurement the report itself is 9 to 17 % low.
        for meas in f.rms_measured {
            let r = f.rms_calc * ratio / meas;
            assert!((0.83..0.92).contains(&r), "{} measured {meas}: {r}", f.name);
        }
    }
}

#[test]
fn lateral_turbulence_a_bar_integrates_the_tn_3741_response() {
    // ALDER's own continuous-turbulence integral (25.341(b) von Karman spectrum) on the B-45 model against
    // the same spectrum on the report's transfer function.
    for f in &FLIGHTS {
        let m = b45_model(f, false);
        let i = m
            .outputs
            .iter()
            .position(|o| o.name == "fin_shear")
            .unwrap();
        let ab = alder_core::turbulence::a_bar(&m, true_airspeed_fps(f) * FT)[i] / 4.448_222
            * B45_SVT_MEASURED
            / B45_SVT;
        let want = rms(f, |h| report_transfer(f, h), alder_core::turbulence::phi);
        assert!((ab / want - 1.0).abs() < 0.01, "{}: {ab} {want}", f.name);
    }
}

#[test]
fn unsteady_lift_raises_the_resonant_tail_load() {
    // NOT a validation: it pins a known weakness. ALDER's default two-dimensional Wagner lag also acts on
    // the yaw motion of a fin of aspect ratio 1.4, which takes damping out of the Dutch roll. The report
    // lags the gust only. ALDER's rms is 15 to 16 % higher (nearer the flight value, which proves nothing)
    // and the resonant peak of |T| 37 to 38 % higher. The causes are taken apart below.
    for f in &FLIGHTS {
        let m = b45_model(f, true);
        let ratio = rms(f, |h| alder_transfer(&m, h), phi_report)
            / rms(f, |h| report_transfer(f, h), phi_report);
        assert!((1.13..1.18).contains(&ratio), "{}: rms {ratio}", f.name);
        let p = (peak(|h| alder_transfer(&m, h)).1 / peak(|h| report_transfer(f, h)).1).sqrt();
        assert!((1.33..1.43).contains(&p), "{}: peak {p}", f.name);
    }
}

// ---- why the unsteady tail load is higher -----------------------------------------------------

/// Indicial function `1 - sum A exp(-b s)`, `s` in semichords, as (A, b) terms; empty: no lag.
type Indicial = &'static [(f64, f64)];
/// R. T. Jones, two dimensions: ALDER's `WAGNER` (motion) and `KUESSNER` (gust).
const WAGNER_2D: Indicial = &gustdyn::WAGNER;
const KUESSNER_2D: Indicial = &gustdyn::KUESSNER;
/// R. T. Jones, "The unsteady lift of a wing of finite aspect ratio", NACA Report 681 (NTRS 19930091758),
/// elliptic wings, eq. (29) (motion) and eq. (45) (gust), each divided by its final value. Read from the
/// page images; 3 is the lowest aspect ratio it gives.
const MOTION_A3: Indicial = &[(0.283, 0.540)];
const GUST_A3: Indicial = &[(0.679, 0.558), (0.227, 3.20)];
const MOTION_A6: Indicial = &[(0.361, 0.381)];
const GUST_A6: Indicial = &[(0.448, 0.290), (0.272, 0.725), (0.193, 3.00)];

#[derive(Clone, Copy)]
struct Aero {
    motion: Indicial,
    gust: Indicial,
    /// Two-dimensional apparent mass `pi rho b^2` with its `V alpha'` term.
    apparent_mass: bool,
    /// Gust reaches the fin after the body.
    penetration: bool,
    /// Flow angle of the circulatory lift taken at the three-quarter chord (thin-aerofoil theory) instead
    /// of the quarter chord.
    three_quarter_chord: bool,
}

const QUASI_STEADY: Aero = Aero {
    motion: &[],
    gust: &[],
    apparent_mass: false,
    penetration: false,
    three_quarter_chord: false,
};
const ALDER_UNSTEADY: Aero = Aero {
    motion: WAGNER_2D,
    gust: KUESSNER_2D,
    apparent_mass: true,
    penetration: true,
    three_quarter_chord: false,
};

/// The same sway-and-yaw airplane as `b45_model`, solved directly at one frequency, so that each
/// assumption can be changed on its own: |load above the gages / gust velocity|, lb per ft/s.
fn closed_form(f: &Flight, aero: Aero, hz: f64) -> f64 {
    let v = true_airspeed_fps(f) * FT;
    let rho = f.rho * 515.378_8;
    let (c, area) = (B45_CVT * FT, B45_SVT * FT * FT);
    let arm = f.arm_ft * FT;
    let (m, izz) = (f.w_lb * LB, f.iz * SLUG_FT2);
    let w = 2.0 * PI * hz;
    let s = C(0.0, w);
    let real = |x: f64| C(x, 0.0);
    let indicial = |terms: Indicial| {
        let sn = C(0.0, w * 0.5 * c / v);
        terms.iter().fold(C(1.0, 0.0), |acc, &(a, b)| {
            acc.sub(real(a).mul(sn).div(sn.add(real(b))))
        })
    };
    let kf = 0.5 * rho * v * B45_AVT * area;
    let kb = 0.5 * rho * v * (-B45_CY_B - B45_AVT * B45_SVT / B45_S) * B45_S * FT * FT;
    let ma = if aero.apparent_mass {
        PI * rho * (0.5 * c).powi(2) * area / c
    } else {
        0.0
    };
    let tau = if aero.penetration {
        (arm - 0.25 * c) / v
    } else {
        0.0
    };
    let rate_arm = if aero.three_quarter_chord {
        arm + 0.5 * c
    } else {
        arm
    };
    let lag = indicial(aero.motion);
    // fin side force = fu U + fy y + fp psi (sway y, yaw psi)
    let fu = real(kf)
        .mul(indicial(aero.gust))
        .mul(C((w * tau).cos(), -(w * tau).sin()));
    let fy = real(-kf).mul(lag).mul(s).sub(real(ma).mul(s).mul(s));
    let fp = real(kf)
        .mul(lag)
        .mul(real(rate_arm).mul(s).add(real(v)))
        .add(real(ma).mul(real(arm).mul(s).mul(s).add(real(v).mul(s))));
    // equations of motion [a11 a12; a21 a22] [y; psi] = [r1; r2]
    let a11 = real(m).mul(s).mul(s).sub(fy).add(real(kb).mul(s));
    let a12 = real(0.0).sub(fp).sub(real(kb * v));
    let a21 = real(arm).mul(fy);
    let a22 = real(izz).mul(s).mul(s).add(real(arm).mul(fp));
    let (r1, r2) = (fu.add(real(kb)), real(-arm).mul(fu));
    let det = a11.mul(a22).sub(a12.mul(a21));
    let y = r1.mul(a22).sub(a12.mul(r2)).div(det);
    let psi = a11.mul(r2).sub(a21.mul(r1)).div(det);
    let load = fu.add(fy.mul(y)).add(fp.mul(psi));
    load.0.hypot(load.1) * FT / 4.448_222 * B45_SVT_MEASURED / B45_SVT
}

#[test]
fn alder_lateral_model_is_its_stated_theory() {
    // No implementation error behind the difference: ALDER's state-space model and a direct solution of the
    // same equations (Jones' lags, apparent mass, penetration delay, lift and flow at the quarter chord)
    // agree, unsteady and quasi-steady.
    for f in &FLIGHTS {
        for (unsteady, aero) in [(true, ALDER_UNSTEADY), (false, QUASI_STEADY)] {
            let m = b45_model(f, unsteady);
            for hz in [0.05, 0.2, 0.37, 0.5, 1.0, 3.0] {
                let r = alder_transfer(&m, hz) / closed_form(f, aero, hz);
                assert!((r - 1.0).abs() < 1e-5, "{} {unsteady} {hz}: {r}", f.name);
            }
        }
    }
}

#[test]
fn the_tail_load_difference_taken_apart() {
    // rms (TN 3741 spectrum) and resonant peak of |T|, each over the report's eq. (9).
    let cases: [(&str, Aero, f64, f64); 9] = [
        ("quasi-steady", QUASI_STEADY, 1.00, 1.00),
        (
            "+ apparent mass and penetration",
            Aero {
                apparent_mass: true,
                penetration: true,
                ..QUASI_STEADY
            },
            0.92,
            0.85,
        ),
        (
            "+ Kuessner lag of the gust",
            Aero {
                motion: &[],
                ..ALDER_UNSTEADY
            },
            0.90,
            0.84,
        ),
        (
            "+ Wagner lag of the motion (ALDER)",
            ALDER_UNSTEADY,
            1.16,
            1.37,
        ),
        (
            "ALDER with aspect ratio 6 lags",
            Aero {
                motion: MOTION_A6,
                gust: GUST_A6,
                ..ALDER_UNSTEADY
            },
            0.955,
            0.925,
        ),
        (
            "ALDER with aspect ratio 3 lags",
            Aero {
                motion: MOTION_A3,
                gust: GUST_A3,
                ..ALDER_UNSTEADY
            },
            0.94,
            0.89,
        ),
        (
            "ALDER with aspect ratio 3 lags, no apparent mass",
            Aero {
                motion: MOTION_A3,
                gust: GUST_A3,
                apparent_mass: false,
                ..ALDER_UNSTEADY
            },
            1.025,
            1.055,
        ),
        (
            "ALDER with flow at the 3/4 chord",
            Aero {
                three_quarter_chord: true,
                ..ALDER_UNSTEADY
            },
            1.085,
            1.21,
        ),
        (
            "quasi-steady with flow at the 3/4 chord",
            Aero {
                three_quarter_chord: true,
                ..QUASI_STEADY
            },
            0.95,
            0.91,
        ),
    ];
    for f in &FLIGHTS {
        let rms0 = rms(f, |h| report_transfer(f, h), phi_report);
        let peak0 = peak(|h| report_transfer(f, h)).1;
        for (name, aero, want_rms, want_peak) in cases {
            let r = rms(f, |h| closed_form(f, aero, h), phi_report) / rms0;
            let p = (peak(|h| closed_form(f, aero, h)).1 / peak0).sqrt();
            println!("|{}|{name}|{r:.3}|{:.0}|{p:.3}|", f.name, f.rms_calc * r);
            assert!((r - want_rms).abs() < 0.01, "{} {name}: rms {r}", f.name);
            assert!((p - want_peak).abs() < 0.012, "{} {name}: peak {p}", f.name);
        }
    }
}

#[test]
fn figure_8_of_tn_3741_does_not_follow_from_its_own_tables() {
    // The plotted response peaks 10 to 12 % lower in frequency and 14 to 18 % lower in |T|^2 than eq. (9)
    // with Tables I and IV, which ALDER follows (the measured load spectrum peaks at 0.36 cycles/s, p. 19).
    // We cannot explain the difference from the report, so Figure 8 is recorded here and not claimed.
    for f in &FLIGHTS {
        let m = b45_model(f, false);
        let (hz, t2) = peak(|h| alder_transfer(&m, h));
        let (rf, rt) = (hz / f.fig8_peak[0], t2 / f.fig8_peak[1]);
        println!(
            "{}: peak {hz:.3} Hz {t2:.3e}; fig 8 ratios {rf:.3} {rt:.3}",
            f.name
        );
        assert!((1.08..1.16).contains(&rf), "{}: {rf}", f.name);
        assert!((1.13..1.25).contains(&rt), "{}: {rt}", f.name);
    }
}

#[test]
fn helmbold_fin_slope_is_ten_percent_above_the_b45_value() {
    // TN 3741 Table I: fin aspect ratio 1.43, lift-curve slope 1.83 per rad (flight loads, so it includes
    // the fin's flexibility). ALDER's default for the same aspect ratio is 2.02.
    let r = helmbold_slope(1.43) / B45_AVT;
    assert!((1.05..1.15).contains(&r), "{r}");
}
