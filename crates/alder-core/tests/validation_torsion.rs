//! Checks of the wing torsion of the dynamic gust model against results that do not come from the model:
//! the thin-airfoil equations of a pitching and plunging section (Theodorsen, NACA Report 496) written out
//! again here, the closed forms of static divergence and lift effectiveness of a uniform cantilever wing,
//! the published flutter speed of the Goland wing, and rigid limits.
// matrix code reads better with indices
#![allow(clippy::needless_range_loop)]

use alder_core::gustdyn::{
    build, build_general, response, DynInputs, GenCoord, GenGroup, GenInputs, GenOutKind,
    GenOutput, GenStrip, ModeData, Model, Planform, StripTorsion, TorsionGeometry, KUESSNER,
    STRIPS, WAGNER,
};
use std::f64::consts::PI;

const RHO: f64 = 1.225;

#[derive(Clone, Copy, Debug)]
struct C(f64, f64);

impl std::ops::Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        C(self.0 + o.0, self.1 + o.1)
    }
}
impl std::ops::Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        C(self.0 - o.0, self.1 - o.1)
    }
}
impl std::ops::Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        C(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
}
impl std::ops::Div for C {
    type Output = C;
    fn div(self, o: C) -> C {
        let d = o.0 * o.0 + o.1 * o.1;
        C(
            (self.0 * o.0 + self.1 * o.1) / d,
            (self.1 * o.0 - self.0 * o.1) / d,
        )
    }
}
fn re(x: f64) -> C {
    C(x, 0.0)
}
fn close(a: f64, b: f64, rel: f64) {
    assert!(
        (a - b).abs() <= rel * b.abs().max(1e-12),
        "{a} vs {b} (rel {rel})"
    );
}
fn close_c(a: (f64, f64), b: C, rel: f64) {
    let size = b.0.hypot(b.1);
    assert!(
        (a.0 - b.0).hypot(a.1 - b.1) <= rel * size,
        "{a:?} vs ({}, {}) (rel {rel})",
        b.0,
        b.1
    );
}

fn out(m: &Model, name: &str) -> usize {
    m.outputs
        .iter()
        .position(|o| o.name == name)
        .unwrap_or_else(|| panic!("no output {name}"))
}

/// A section with plunge (up) and pitch (nose up) about the elastic axis, the lift and moment written from
/// Theodorsen's equations with h positive down and the axis `a` semichords aft of midchord, the indicial
/// functions as Jones' exponentials, against the strip model.
#[test]
fn a_pitching_and_plunging_section_follows_theodorsen() {
    let (chord, width, v) = (1.6, 2.0, 90.0);
    let b = 0.5 * chord;
    let ea_frac = 0.40;
    let a = 2.0 * ea_frac - 1.0;
    let (m1, f1, m2, f2) = (60.0, 2.5, 9.0, 6.0);
    let zeta = 0.02;
    // a mass 0.2 m aft of the axis, in the loads only
    let (mass, d) = (15.0, 0.2);
    let strip = GenStrip {
        width_m: width,
        chord_m: chord,
        shape: vec![1.0, 0.0],
        wash_shape: None,
        angle: Vec::new(),
        mass_kg: mass,
        torsion: Some(StripTorsion {
            twist: vec![0.0, 1.0],
            pitch: Vec::new(),
            ea_frac,
            ac_frac: 0.25,
            mass_moment_kgm: mass * d,
            mass_inertia_kgm2: mass * d * d,
        }),
    };
    let model = build_general(&GenInputs {
        rho_kgm3: RHO,
        v_tas_ms: v,
        coords: vec![
            GenCoord {
                mass: m1,
                freq_hz: f1,
                zeta,
            },
            GenCoord {
                mass: m2,
                freq_hz: f2,
                zeta,
            },
        ],
        groups: vec![GenGroup {
            a_per_rad: 2.0 * PI,
            gust_gain: 1.0,
            delay_s: 0.0,
            unsteady: true,
            strips: vec![strip],
            extra_wash: None,
        }],
        outputs: vec![
            GenOutput {
                name: "w",
                unit: "m/s2",
                kind: GenOutKind::CoordAcc {
                    coord: 0,
                    scale: 1.0,
                },
            },
            GenOutput {
                name: "alpha",
                unit: "rad/s2",
                kind: GenOutKind::CoordAcc {
                    coord: 1,
                    scale: 1.0,
                },
            },
            GenOutput {
                name: "shear",
                unit: "N",
                kind: GenOutKind::Strips {
                    group: 0,
                    lift_w: vec![0.5],
                    mass_w: vec![1.0],
                },
            },
            GenOutput {
                name: "torque",
                unit: "N m",
                kind: GenOutKind::Torsion {
                    groups: vec![0],
                    cos_sweep: 1.0,
                    points: Vec::new(),
                },
            },
        ],
    });
    for om in [0.3, 4.0, 15.0, 37.7, 90.0, 400.0] {
        let s = C(0.0, om);
        let lag = |table: &[(f64, f64)]| {
            table.iter().fold(re(1.0), |acc, &(amp, eps)| {
                acc - re(amp) * s / (s + re(eps * v / b))
            })
        };
        let theodorsen = lag(&WAGNER);
        let gust = lag(&KUESSNER);
        let (ha, hw) = (re(2.0 * PI * RHO * v * b) * theodorsen, PI * RHO * b * b);
        let gl = re(2.0 * PI * RHO * v * b) * gust;
        // per unit span, per unit w (up) and alpha: downwash at 3/4 chord
        let wash_w = re(-1.0) * s;
        let wash_a = re(v) + s * re(b * (0.5 - a));
        let lift_w = re(hw) * (re(-1.0) * s * s) + ha * wash_w;
        let lift_a = re(hw) * (re(v) * s - re(b * a) * s * s) + ha * wash_a;
        let e = b * (a + 0.5);
        let mom_w = re(hw) * (re(-b * a) * s * s) + re(e) * ha * wash_w;
        let mom_a = re(hw) * (re(-v * b * (0.5 - a)) * s - re(b * b * (0.125 + a * a)) * s * s)
            + re(e) * ha * wash_a;
        let (lg, mg) = (gl, re(e) * gl);
        // structure minus air = gust
        let wn = 2.0 * PI * f1;
        let an = 2.0 * PI * f2;
        let k11 = re(m1) * (s * s + re(2.0 * zeta * wn) * s + re(wn * wn)) - re(width) * lift_w;
        let k12 = re(-width) * lift_a;
        let k21 = re(-width) * mom_w;
        let k22 = re(m2) * (s * s + re(2.0 * zeta * an) * s + re(an * an)) - re(width) * mom_a;
        let det = k11 * k22 - k12 * k21;
        let w = (re(width) * lg * k22 - k12 * re(width) * mg) / det;
        let al = (k11 * re(width) * mg - re(width) * lg * k21) / det;
        let (wdd, add) = (s * s * w, s * s * al);
        // loads of one side: half the strip's air loads, and the offset mass
        let lift = lift_w * w + lift_a * al + lg;
        let moment = mom_w * w + mom_a * al + mg;
        let shear = re(0.5 * width) * lift - re(mass) * (wdd - re(d) * add);
        let torque = re(0.5 * width) * moment + re(mass * d) * wdd - re(mass * d * d) * add;
        let h = response(&model, om);
        close_c(h[out(&model, "w")], wdd, 1e-9);
        close_c(h[out(&model, "alpha")], add, 1e-9);
        close_c(h[out(&model, "shear")], shear, 1e-9);
        close_c(h[out(&model, "torque")], torque, 1e-9);
    }
}

/// Uniform unswept cantilever wing: semi-span `l`, chord `c`, torsion stiffness `gj`, elastic axis at
/// 0.40 chord, aerodynamic centre at 0.25 chord, section lift slope 2 pi, with its first `n` torsion modes.
fn cantilever(l: f64, c: f64, gj: f64, inertia: f64, n: usize, v: f64) -> Model {
    let width = 2.0 * l / STRIPS as f64;
    let eta: Vec<f64> = (0..STRIPS)
        .map(|k| (k as f64 + 0.5) / STRIPS as f64)
        .collect();
    let strips: Vec<GenStrip> = eta
        .iter()
        .map(|&e| GenStrip {
            width_m: width,
            chord_m: c,
            shape: vec![0.0; n],
            wash_shape: None,
            angle: Vec::new(),
            mass_kg: 0.0,
            torsion: Some(StripTorsion {
                twist: (0..n)
                    .map(|j| ((2 * j + 1) as f64 * PI * e / 2.0).sin())
                    .collect(),
                pitch: Vec::new(),
                ea_frac: 0.40,
                ac_frac: 0.25,
                mass_moment_kgm: 0.0,
                mass_inertia_kgm2: 0.0,
            }),
        })
        .collect();
    let coords = (0..n)
        .map(|j| GenCoord {
            // both wings: 2 integral i sin^2 = i l
            mass: inertia * l,
            freq_hz: (2 * j + 1) as f64 * PI / (2.0 * l) * (gj / inertia).sqrt() / (2.0 * PI),
            zeta: 0.02,
        })
        .collect();
    let y: Vec<f64> = eta.iter().map(|e| e * l).collect();
    build_general(&GenInputs {
        rho_kgm3: RHO,
        v_tas_ms: v,
        coords,
        groups: vec![GenGroup {
            a_per_rad: 2.0 * PI,
            gust_gain: 1.0,
            delay_s: 0.0,
            unsteady: true,
            strips,
            extra_wash: None,
        }],
        outputs: vec![
            GenOutput {
                name: "shear",
                unit: "N",
                kind: GenOutKind::Strips {
                    group: 0,
                    lift_w: vec![0.5; STRIPS],
                    mass_w: vec![0.0; STRIPS],
                },
            },
            GenOutput {
                name: "bending",
                unit: "N m",
                kind: GenOutKind::Strips {
                    group: 0,
                    lift_w: y.iter().map(|y| 0.5 * y).collect(),
                    mass_w: vec![0.0; STRIPS],
                },
            },
            GenOutput {
                name: "torque",
                unit: "N m",
                kind: GenOutKind::Torsion {
                    groups: vec![0],
                    cos_sweep: 1.0,
                    points: Vec::new(),
                },
            },
        ],
    })
}

/// Divergence speed of that wing: `q = pi^2 GJ / (4 l^2 c e a)` (Bisplinghoff, Ashley and Halfman, ch. 8).
fn divergence_speed(l: f64, c: f64, gj: f64) -> f64 {
    let q = PI * PI * gj / (4.0 * l * l * c * (0.15 * c) * 2.0 * PI);
    (2.0 * q / RHO).sqrt()
}

#[test]
fn cantilever_wing_diverges_at_the_closed_form_speed() {
    let (l, c, gj) = (10.0, 2.0, 1.0e6);
    let vd = divergence_speed(l, c, gj);
    for n in [1, 4] {
        assert!(cantilever(l, c, gj, 10.0, n, 0.98 * vd).growth_rate() < 1e-3);
        assert!(cantilever(l, c, gj, 10.0, n, 1.02 * vd).growth_rate() > 2e-3);
    }
}

/// Lift, root bending and root torque of the twisting wing in a steady vertical flow `U` (angle `U / V`):
/// `L = q c a alpha tan(k l) / k`, `M = q c a alpha (sec(k l) - 1) / k^2`, `T = e L`, `k^2 = q c a e / GJ`.
#[test]
fn cantilever_wing_static_lift_effectiveness() {
    let (l, c, gj) = (10.0, 2.0, 1.0e6);
    let e = 0.15 * c;
    let vd = divergence_speed(l, c, gj);
    for ratio in [0.3, 0.6, 0.8] {
        let v = ratio * vd;
        let q = 0.5 * RHO * v * v;
        let k = (q * c * 2.0 * PI * e / gj).sqrt();
        let lift = q * c * 2.0 * PI / v * (k * l).tan() / k;
        let bending = q * c * 2.0 * PI / v * (1.0 / (k * l).cos() - 1.0) / (k * k);
        let m = cantilever(l, c, gj, 10.0, 12, v);
        let h = response(&m, 1e-7);
        close(h[out(&m, "shear")].0, lift, 2e-3);
        close(h[out(&m, "bending")].0, bending, 2e-3);
        close(h[out(&m, "torque")].0, e * lift, 2e-3);
        // and the flexible wing carries more than the rigid one, tan(kl)/(kl)
        close(
            h[out(&m, "shear")].0 / (q * c * 2.0 * PI / v * l),
            (k * l).tan() / (k * l),
            2e-3,
        );
    }
}

/// Eigenvalues and vectors of a symmetric matrix by Jacobi rotations.
fn jacobi(a: &mut [Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut q: Vec<Vec<f64>> = (0..n)
        .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
        .collect();
    for _ in 0..100 {
        for p in 0..n {
            for r in p + 1..n {
                if a[p][r].abs() < 1e-300 {
                    continue;
                }
                let th = 0.5 * (2.0 * a[p][r]).atan2(a[r][r] - a[p][p]);
                let (s, c) = th.sin_cos();
                for k in 0..n {
                    let (x, y) = (a[k][p], a[k][r]);
                    a[k][p] = c * x - s * y;
                    a[k][r] = s * x + c * y;
                }
                for k in 0..n {
                    let (x, y) = (a[p][k], a[r][k]);
                    a[p][k] = c * x - s * y;
                    a[r][k] = s * x + c * y;
                    let (x, y) = (q[k][p], q[k][r]);
                    q[k][p] = c * x - s * y;
                    q[k][r] = s * x + c * y;
                }
            }
        }
    }
    ((0..n).map(|i| a[i][i]).collect(), q)
}

/// The Goland wing (M. Goland, J. Applied Mechanics 12, 1945): cantilever semi-span 6.096 m, chord 1.8288 m,
/// elastic axis at 0.33 and centre of gravity at 0.43 chord, 35.72 kg/m, 8.64 kg m2/m about the elastic axis,
/// EI 9.77e6 and GJ 0.988e6 N m2, sea level. Its natural modes (Rayleigh-Ritz here) are given to the model
/// as `phi` at the elastic axis and `twist`, as a finite element run would.
fn goland(v: f64) -> (Model, Vec<f64>) {
    let (l, c, m, i_ea) = (6.096, 1.8288, 35.72, 8.64);
    let (ei, gj) = (9.77e6, 0.988e6);
    let s_a = m * 0.10 * c;
    // cantilever beam modes and torsion modes
    let beta = [1.875_104_07_f64, 4.694_091_13, 7.854_757_44, 10.995_540_73];
    let bend = |k: usize, e: f64| {
        let (b, x) = (beta[k], beta[k] * e);
        let sig = (b.sinh() - b.sin()) / (b.cosh() + b.cos());
        x.cosh() - x.cos() - sig * (x.sinh() - x.sin())
    };
    let bend_dd = |k: usize, e: f64| {
        let (b, x) = (beta[k], beta[k] * e);
        let sig = (b.sinh() - b.sin()) / (b.cosh() + b.cos());
        (x.cosh() + x.cos() - sig * (x.sinh() + x.sin())) * (b / l).powi(2)
    };
    let tor = |k: usize, e: f64| ((2 * k + 1) as f64 * PI * e / 2.0).sin();
    let tor_d = |k: usize, e: f64| {
        let w = (2 * k + 1) as f64 * PI / 2.0;
        w * (w * e).cos() / l
    };
    let n = 8;
    let mut mm = vec![vec![0.0; n]; n];
    let mut kk = vec![vec![0.0; n]; n];
    let q = 4000;
    for s in 0..q {
        let e = (s as f64 + 0.5) / q as f64;
        let dy = l / q as f64;
        for i in 0..4 {
            for j in 0..4 {
                mm[i][j] += m * bend(i, e) * bend(j, e) * dy;
                mm[4 + i][4 + j] += i_ea * tor(i, e) * tor(j, e) * dy;
                // the centre of gravity is aft of the axis: z = w - theta x
                mm[i][4 + j] -= s_a * bend(i, e) * tor(j, e) * dy;
                mm[4 + j][i] -= s_a * bend(i, e) * tor(j, e) * dy;
                kk[i][j] += ei * bend_dd(i, e) * bend_dd(j, e) * dy;
                kk[4 + i][4 + j] += gj * tor_d(i, e) * tor_d(j, e) * dy;
            }
        }
    }
    // Cholesky of the mass matrix, then the standard eigenproblem
    let mut ch = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let sum: f64 = (0..j).map(|k| ch[i][k] * ch[j][k]).sum();
            ch[i][j] = if i == j {
                (mm[i][i] - sum).sqrt()
            } else {
                (mm[i][j] - sum) / ch[j][j]
            };
        }
    }
    let mut inv = vec![vec![0.0; n]; n];
    for i in 0..n {
        inv[i][i] = 1.0 / ch[i][i];
        for j in 0..i {
            let sum: f64 = (j..i).map(|k| ch[i][k] * inv[k][j]).sum();
            inv[i][j] = -sum / ch[i][i];
        }
    }
    let mut a = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..n {
            for p in 0..n {
                for r in 0..n {
                    a[i][j] += inv[i][p] * kk[p][r] * inv[j][r];
                }
            }
        }
    }
    let (val, vec) = jacobi(&mut a);
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&x, &y| val[x].total_cmp(&val[y]));
    let order = &order[..6];
    // mode k in the assumed shapes, with unit modal mass per wing
    let shape: Vec<Vec<f64>> = order
        .iter()
        .map(|&k| {
            (0..n)
                .map(|p| (0..n).map(|r| inv[r][p] * vec[r][k]).sum())
                .collect()
        })
        .collect();
    let strips: Vec<GenStrip> = (0..STRIPS)
        .map(|s| {
            let e = (s as f64 + 0.5) / STRIPS as f64;
            GenStrip {
                width_m: 2.0 * l / STRIPS as f64,
                chord_m: c,
                shape: shape
                    .iter()
                    .map(|v| (0..4).map(|i| v[i] * bend(i, e)).sum())
                    .collect(),
                wash_shape: None,
                angle: Vec::new(),
                mass_kg: 0.0,
                torsion: Some(StripTorsion {
                    twist: shape
                        .iter()
                        .map(|v| (0..4).map(|i| v[4 + i] * tor(i, e)).sum())
                        .collect(),
                    pitch: Vec::new(),
                    ea_frac: 0.33,
                    ac_frac: 0.25,
                    mass_moment_kgm: 0.0,
                    mass_inertia_kgm2: 0.0,
                }),
            }
        })
        .collect();
    let freqs: Vec<f64> = order.iter().map(|&k| val[k].sqrt()).collect();
    let coords = freqs
        .iter()
        .map(|w| GenCoord {
            mass: 2.0,
            freq_hz: w / (2.0 * PI),
            zeta: 0.0,
        })
        .collect();
    let model = build_general(&GenInputs {
        rho_kgm3: RHO,
        v_tas_ms: v,
        coords,
        groups: vec![GenGroup {
            a_per_rad: 2.0 * PI,
            gust_gain: 1.0,
            delay_s: 0.0,
            unsteady: true,
            strips,
            extra_wash: None,
        }],
        outputs: vec![GenOutput {
            name: "torque",
            unit: "N m",
            kind: GenOutKind::Torsion {
                groups: vec![0],
                cos_sweep: 1.0,
                points: Vec::new(),
            },
        }],
    });
    (model, freqs)
}

/// Published: flutter at 137 m/s and about 70 rad/s with Theodorsen's strip aerodynamics (Goland and Luke,
/// J. Applied Mechanics 15, 1948, as quoted throughout the literature).
#[test]
fn goland_wing_flutters_at_the_published_speed() {
    let (_, freqs) = goland(100.0);
    // the coupled natural frequencies usually quoted: 48.1 and 95.7 rad/s
    close(freqs[0], 48.1, 0.01);
    close(freqs[1], 95.7, 0.01);
    let (mut lo, mut hi) = (100.0, 180.0);
    assert!(goland(lo).0.growth_rate() < 1e-3);
    assert!(goland(hi).0.growth_rate() > 2e-3);
    for _ in 0..12 {
        let mid = 0.5 * (lo + hi);
        if goland(mid).0.growth_rate() > 1e-3 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let vf = 0.5 * (lo + hi);
    close(vf, 137.2, 0.02);
    // the response just below flutter peaks at the flutter frequency
    let (m, _) = goland(0.995 * vf);
    let peak = (400..1000)
        .map(|i| 0.1 * f64::from(i))
        .max_by(|&a, &b| {
            let g = |w: f64| {
                let h = response(&m, w)[0];
                h.0.hypot(h.1)
            };
            g(a).total_cmp(&g(b))
        })
        .unwrap();
    close(peak, 70.5, 0.02);
}

fn wing_inputs(modes: Vec<ModeData>, ea_frac: Option<f64>, sweep_cos: f64, v: f64) -> DynInputs {
    DynInputs {
        pitch: None,
        mass_kg: 8000.0,
        planform: Planform {
            area_m2: 40.0,
            span_m: 20.0,
            taper: 1.0,
        },
        a_per_rad: 5.0,
        rho_kgm3: RHO,
        v_tas_ms: v,
        wing_mass_per_strip_kg: Some(vec![12.0; STRIPS]),
        modes,
        unsteady: true,
        strip_x_m: None,
        downwash_lag: false,
        nacelle: None,
        torsion: ea_frac.map(|ea_frac| TorsionGeometry {
            ea_frac,
            ac_frac: 0.25,
            cos_sweep_ea: sweep_cos,
            mass_moments: None,
            own_inertia: Some(vec![0.0; STRIPS]),
            points: Vec::new(),
        }),
    }
}

/// A free-free wing bending mode `eta^2 - c` (most of the mass is at the centre, so the tips go up) and, with it, the streamwise twist `-k d(phi)/dy`: `k` is the tangent of the
/// sweep for a wing that bends about a swept axis.
fn swept_mode(f_hz: f64, k: f64) -> ModeData {
    let eta: Vec<f64> = (0..STRIPS)
        .map(|i| (i as f64 + 0.5) / STRIPS as f64)
        .collect();
    ModeData {
        name: "bending".into(),
        frequency_hz: f_hz,
        damping_ratio: 0.02,
        generalised_mass_kg: 120.0,
        phi: eta.iter().map(|e| e * e - 0.08).collect(),
        twist: eta.iter().map(|e| -k * 2.0 * e / 10.0).collect(),
    }
}

#[test]
fn sweep_back_washes_out_and_sweep_forward_washes_in() {
    let root_bending = |k: f64| {
        let m = build(&wing_inputs(
            vec![swept_mode(3.0, k)],
            Some(0.40),
            1.0,
            120.0,
        ));
        // below the mode frequency, where the deflection follows the load
        let h = response(&m, 3.0)[out(&m, "root_bending")];
        h.0.hypot(h.1)
    };
    let tan = 30f64.to_radians().tan();
    let (aft, none, forward) = (root_bending(tan), root_bending(0.0), root_bending(-tan));
    assert!(aft < 0.99 * none, "{aft} vs {none}");
    assert!(forward > 1.01 * none, "{forward} vs {none}");
}

#[test]
fn a_stiff_torsion_mode_is_the_rigid_wing_and_the_torque_is_lift_times_offset() {
    let cos = 0.9;
    // quasi-steady, no wing mass: the torque is the lift times the offset of the aerodynamic centre
    let mut rigid = wing_inputs(Vec::new(), Some(0.40), cos, 120.0);
    rigid.unsteady = false;
    rigid.wing_mass_per_strip_kg = Some(vec![0.0; STRIPS]);
    let m = build(&rigid);
    for om in [1.0, 5.0, 20.0] {
        let h = response(&m, om);
        let (s, t) = (h[out(&m, "root_shear")], h[out(&m, "root_torsion")]);
        let e = 0.15 * 2.0;
        close(t.0, e * cos * s.0, 1e-9);
        close(t.1, e * cos * s.1, 1e-9);
    }
    // a torsion mode far above the gust frequencies changes nothing
    let stiff = ModeData {
        frequency_hz: 2000.0,
        phi: vec![0.0; STRIPS],
        ..swept_mode(1.0, 1.0)
    };
    let a = build(&wing_inputs(Vec::new(), Some(0.40), cos, 120.0));
    let b = build(&wing_inputs(vec![stiff], Some(0.40), cos, 120.0));
    for om in [0.5, 4.0, 15.0] {
        let (ha, hb) = (response(&a, om), response(&b, om));
        for name in ["n_cg", "root_shear", "root_bending", "root_torsion"] {
            let (x, y) = (ha[out(&a, name)], hb[out(&b, name)]);
            close_c(y, C(x.0, x.1), 1e-4);
        }
    }
}

#[test]
fn without_twist_the_other_loads_do_not_change() {
    let plain = ModeData {
        twist: Vec::new(),
        ..swept_mode(3.0, 0.0)
    };
    let a = build(&wing_inputs(vec![plain.clone()], None, 1.0, 130.0));
    let b = build(&wing_inputs(vec![plain], Some(0.40), 1.0, 130.0));
    assert!(a.outputs.iter().all(|o| o.name != "root_torsion"));
    for om in [0.5, 4.0, 18.8, 60.0] {
        let (ha, hb) = (response(&a, om), response(&b, om));
        for (i, o) in a.outputs.iter().enumerate() {
            let y = hb[out(&b, o.name)];
            close_c(y, C(ha[i].0, ha[i].1), 1e-12);
        }
    }
}

/// Near a torsion mode the air load and the pitch inertia of the wing nearly cancel or add to several times
/// either one, so a torque from the air loads alone is wrong. With the inertia the torque summed from the loads
/// must be the structural one, `GJ d(theta)/dy` at the root, of the modal deflection.
#[test]
fn the_torque_near_resonance_is_the_structural_torque() {
    let (l, c, gj, inertia, n, v) = (10.0_f64, 2.0, 1.0e6_f64, 10.0, 10, 25.0);
    let width = 2.0 * l / STRIPS as f64;
    let shape = |j: usize, e: f64| ((2 * j + 1) as f64 * PI * e / 2.0).sin();
    let freq = |j: usize| (2 * j + 1) as f64 * PI / (2.0 * l) * (gj / inertia).sqrt();
    let model = |with_inertia: bool| {
        let strips = (0..STRIPS)
            .map(|k| {
                let e = (k as f64 + 0.5) / STRIPS as f64;
                let j = if with_inertia {
                    inertia * l / STRIPS as f64
                } else {
                    0.0
                };
                GenStrip {
                    width_m: width,
                    chord_m: c,
                    shape: vec![0.0; n],
                    wash_shape: None,
                    angle: Vec::new(),
                    mass_kg: 1.0,
                    torsion: Some(StripTorsion {
                        twist: (0..n).map(|m| shape(m, e)).collect(),
                        pitch: Vec::new(),
                        ea_frac: 0.40,
                        ac_frac: 0.25,
                        mass_moment_kgm: 0.0,
                        mass_inertia_kgm2: j,
                    }),
                }
            })
            .collect();
        let mut outputs: Vec<GenOutput> = (0..n)
            .map(|j| GenOutput {
                name: "q",
                unit: "rad/s2",
                kind: GenOutKind::CoordAcc {
                    coord: j,
                    scale: 1.0,
                },
            })
            .collect();
        outputs.push(GenOutput {
            name: "torque",
            unit: "N m",
            kind: GenOutKind::Torsion {
                groups: vec![0],
                cos_sweep: 1.0,
                points: Vec::new(),
            },
        });
        // the structural inertia is in the modes; the apparent inertia is the air's
        build_general(&GenInputs {
            rho_kgm3: RHO,
            v_tas_ms: v,
            coords: (0..n)
                .map(|j| GenCoord {
                    mass: inertia * l,
                    freq_hz: freq(j) / (2.0 * PI),
                    zeta: 0.0,
                })
                .collect(),
            groups: vec![GenGroup {
                a_per_rad: 2.0 * PI,
                gust_gain: 1.0,
                delay_s: 0.0,
                unsteady: true,
                strips,
                extra_wash: None,
            }],
            outputs,
        })
    };
    let om = 0.97 * freq(0);
    let structural = {
        let h = response(&model(true), om);
        (0..n).fold((0.0, 0.0), |a, j| {
            let k = -gj * (2 * j + 1) as f64 * PI / (2.0 * l) / (om * om);
            (a.0 + k * h[j].0, a.1 + k * h[j].1)
        })
    };
    let summed = response(&model(true), om)[n];
    let without = response(&model(false), om)[n];
    let size = structural.0.hypot(structural.1);
    let error = |t: (f64, f64)| (t.0 - structural.0).hypot(t.1 - structural.1) / size;
    assert!(error(summed) < 0.02, "{}", error(summed));
    assert!(error(without) > 0.5, "{}", error(without));
}

/// The pitch inertia of the wing mass and a point mass on the wing, in rigid heave and pitch, by Newton.
#[test]
fn wing_inertia_and_point_masses_enter_the_torque() {
    use alder_core::gustdyn::{PitchTail, PointMass};
    let (cos, own, m, d, arm, iyy) = (0.9, 3.0, 400.0, -0.7, -0.4, 150.0);
    let model = |own_per_strip: f64, points: Vec<PointMass>| {
        let mut inp = wing_inputs(Vec::new(), Some(0.25), cos, 120.0);
        inp.wing_mass_per_strip_kg = Some(vec![1e-9; STRIPS]);
        let t = inp.torsion.as_mut().unwrap();
        t.own_inertia = Some(vec![own_per_strip; STRIPS]);
        t.points = points;
        inp.pitch = Some(PitchTail {
            iyy_kgm2: 30_000.0,
            wing_arm_m: vec![0.1; STRIPS],
            wing_ac_arm_m: 0.1,
            tail: Planform {
                area_m2: 10.0,
                span_m: 7.0,
                taper: 0.5,
            },
            tail_root_le_arm_m: 9.0,
            tail_sweep_le_rad: 0.3,
            tail_a_per_rad: 4.0,
            downwash_gradient: 0.35,
            body: None,
        });
        build(&inp)
    };
    let point = PointMass {
        mass_kg: m,
        eta: 0.3,
        aft_of_ea_m: d,
        above_ea_m: -0.9,
        arm_m: arm,
        pitch_inertia_kgm2: iyy,
    };
    let base = model(0.0, Vec::new());
    let heavy = model(own, Vec::new());
    let engine = model(0.0, vec![point]);
    for om in [1.0, 6.0, 25.0] {
        let h = response(&base, om);
        let (nz, q) = (h[out(&base, "n_cg")], h[out(&base, "pitch_accel")]);
        let t0 = h[out(&base, "root_torsion")];
        // the added inertia does not change the motion, which is in the airplane mass and pitch inertia
        let t1 = response(&heavy, om)[out(&heavy, "root_torsion")];
        let strips = own * STRIPS as f64;
        close_c(
            (t1.0 - t0.0, t1.1 - t0.1),
            C(-strips * cos * q.0, -strips * cos * q.1),
            1e-6,
        );
        let t2 = response(&engine, om)[out(&engine, "root_torsion")];
        // acceleration of the engine CG: heave less the arm times the pitch acceleration
        let z = C(9.806_65 * nz.0 - arm * q.0, 9.806_65 * nz.1 - arm * q.1);
        let want = re(cos) * (re(m * d) * z - re(iyy) * C(q.0, q.1));
        close_c((t2.0 - t0.0, t2.1 - t0.1), want, 1e-6);
    }
}
