//! Flexible (wing bending) gust response against NACA TN 2763. See `docs/src/validation/gust.md`.
//!
//! J. C. Houbolt and E. E. Kordes, "Gust-response analysis of an airplane including wing bending
//! flexibility", NACA TN 2763, August 1952 (NTRS 19930083540). Heave and the first symmetrical wing
//! bending mode, strip theory. All numbers were read from the page images; printed page numbers.
//!
//! * Example airplane A: Table 1 (p. 37), figure 4 (chord, p. 45), figure 5 (mode shape, p. 46),
//!   figure 6 (response to a 10 ft/s sharp-edged gust, p. 47). Its dashed curves are the report's
//!   "more precise" reference 1, which sums the loads along the span as ALDER does.
//! * Example airplane B: Table 1, figure 7 (p. 48): largest wing bending moment in half-sine gusts,
//!   flexible and rigid.
//!
//! Every value read from a figure is DIGITISED.

use alder_core::gustdyn::{
    build, build_general, respond_history, DynInputs, GenCoord, GenGroup, GenInputs, GenOutKind,
    GenOutput, GenStrip, ModeData, Model, Planform, KUESSNER, STRIPS, WAGNER,
};
use std::f64::consts::PI;

const G0: f64 = 9.80665;
const FT: f64 = 0.3048;
const LB: f64 = 0.453_592_37;
/// lbf in per N m.
const LBIN_PER_NM: f64 = 8.850_745_8;
/// lb/ft3 to kg/m3.
const PCF: f64 = 16.018_463;

/// Table 1 (p. 37). Weight (lb), air weight density (lb/ft3), true speed (ft/s), lift-curve slope,
/// midspan chord (in), the two-degree-of-freedom parameters and, at one wing station, `r3`, `eta0`,
/// `eta1`.
struct Table1 {
    w_lb: f64,
    rho_pcf: f64,
    v_fps: f64,
    a: f64,
    c0_in: f64,
    mu0: f64,
    mu1: f64,
    lambda: f64,
    r1: f64,
    r2: f64,
}

#[derive(Clone, Copy)]
struct Station {
    r3: f64,
    eta0: f64,
    eta1: f64,
    /// Stress per bending moment, `z / I` (in-3).
    z_over_i: f64,
}

const A: Table1 = Table1 {
    w_lb: 37_450.0,
    rho_pcf: 0.0765,
    v_fps: 308.0,
    a: 5.41,
    c0_in: 154.0,
    mu0: 64.16,
    mu1: 0.9045,
    lambda: 0.4353,
    r1: 0.2181,
    r2: 0.1358,
};
const A_FUSELAGE: Station = Station {
    r3: 0.452,
    eta0: 23.49,
    eta1: 3.665,
    z_over_i: 0.00537,
};
const A_ENGINE: Station = Station {
    r3: 0.547,
    eta0: 10.19,
    eta1: 3.391,
    z_over_i: 0.00669,
};
// The report's lift-curve slope of example B is 6.28, not 2 pi.
#[allow(clippy::approx_constant)]
const B: Table1 = Table1 {
    w_lb: 33_450.0,
    rho_pcf: 0.0765,
    v_fps: 374.0,
    a: 6.28,
    c0_in: 164.0,
    mu0: 46.8,
    mu1: 0.748,
    lambda: 0.392,
    r1: 0.225,
    r2: 0.143,
};
const B_FUSELAGE: Station = Station {
    r3: 0.457,
    eta0: 15.94,
    eta1: 2.555,
    z_over_i: 0.00537,
};

/// Example A wing: figure 4 is a straight taper from about 13.8 ft to 4.8 ft (DIGITISED).
const A_AREA_FT2: f64 = 870.0;
const A_SPAN_FT: f64 = 1120.0 / 12.0;
const A_TAPER: f64 = 0.35;
/// Example A mode shape, figure 5, at `y / (b/2)` = 0, 0.05, ... 1 (DIGITISED, about +/-0.005).
const A_MODE: [f64; 21] = [
    -0.075, -0.070, -0.059, -0.043, -0.021, 0.007, 0.039, 0.078, 0.121, 0.170, 0.224, 0.283, 0.348,
    0.418, 0.491, 0.568, 0.649, 0.734, 0.822, 0.913, 1.0,
];

fn a_mode(eta: f64) -> f64 {
    let x = (eta * 20.0).clamp(0.0, 20.0);
    let i = (x as usize).min(19);
    A_MODE[i] + (x - i as f64) * (A_MODE[i + 1] - A_MODE[i])
}

/// A wing and mode shape on ALDER's strips, SI.
struct Wing {
    planform: Planform,
    chord: Vec<f64>,
    y: Vec<f64>,
    phi: Vec<f64>,
}

impl Wing {
    fn new(area_m2: f64, span_m: f64, taper: f64, mode: impl Fn(f64) -> f64) -> Wing {
        let planform = Planform {
            area_m2,
            span_m,
            taper,
        };
        let eta = planform.eta();
        Wing {
            chord: eta.iter().map(|&e| planform.chord(e)).collect(),
            y: eta.iter().map(|&e| e * 0.5 * span_m).collect(),
            phi: eta.iter().map(|&e| mode(e)).collect(),
            planform,
        }
    }
    /// Width of a strip on one wing.
    fn dy(&self) -> f64 {
        0.5 * self.planform.span_m / STRIPS as f64
    }
    /// `r1 = S1 / S` and `r2 = S2 / S` (equation (13)).
    fn r12(&self) -> (f64, f64) {
        let s: f64 = self.chord.iter().sum();
        let s1: f64 = self.chord.iter().zip(&self.phi).map(|(c, p)| c * p).sum();
        let s2: f64 = self
            .chord
            .iter()
            .zip(&self.phi)
            .map(|(c, p)| c * p * p)
            .sum();
        (s1 / s, s2 / s)
    }
    /// First moment of the area of one wing outboard of `yj` (equation (21), `M_c0`), m3, and `r3`.
    fn area_moment(&self, yj: f64) -> (f64, f64) {
        let (mut m0, mut m1) = (0.0, 0.0);
        for k in 0..STRIPS {
            let arm = (self.y[k] - yj).max(0.0) * self.chord[k] * self.dy();
            m0 += arm;
            m1 += arm * self.phi[k];
        }
        (m0, m1 / m0)
    }
    /// The station whose `r3` is the tabulated one. The report does not give the station positions.
    fn station_y(&self, r3: f64) -> f64 {
        let (mut lo, mut hi) = (0.0, 0.3 * self.planform.span_m);
        for _ in 0..50 {
            let mid = 0.5 * (lo + hi);
            if self.area_moment(mid).1 < r3 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }
}

struct Airplane {
    t: &'static Table1,
    wing: Wing,
    mass_kg: f64,
    modal_mass_kg: f64,
    freq_hz: f64,
    rho: f64,
    v: f64,
    c0: f64,
}

impl Airplane {
    fn new(t: &'static Table1, wing: Wing) -> Airplane {
        let (v, c0) = (t.v_fps * FT, t.c0_in / 12.0 * FT);
        Airplane {
            mass_kg: t.w_lb * LB,
            // equation (18): M1 / M0 = mu1 / mu0
            modal_mass_kg: t.w_lb * LB * t.mu1 / t.mu0,
            freq_hz: 2.0 * v * t.lambda / c0 / (2.0 * PI),
            rho: t.rho_pcf * PCF,
            v,
            c0,
            t,
            wing,
        }
    }

    /// Strip masses of one wing that give the station the report's first moments of mass, `eta0` and
    /// `eta1` (equation (24)). The bending moment depends on the mass distribution only through them.
    fn masses(&self, st: &Station, yj: f64) -> Vec<f64> {
        let w = &self.wing;
        let unit = self.t.a * self.rho * self.c0 * w.area_moment(yj).0 / 8.0;
        let (mm0, mm1) = (st.eta0 * unit, st.eta1 * unit);
        let (ka, kb) = (13, 26);
        let (la, lb) = (w.y[ka] - yj, w.y[kb] - yj);
        let mb = (mm1 - w.phi[ka] * mm0) / (lb * (w.phi[kb] - w.phi[ka]));
        let mut m = vec![0.0; STRIPS];
        m[kb] = mb;
        m[ka] = (mm0 - mb * lb) / la;
        m
    }

    /// ALDER's strip model with outputs: heave acceleration, mode acceleration (zero when rigid) and
    /// the bending moment at `yj`.
    fn model(&self, st: &Station, yj: f64, flexible: bool) -> Model {
        let w = &self.wing;
        let n = if flexible { 2 } else { 1 };
        let mass = self.masses(st, yj);
        let strips = (0..STRIPS)
            .map(|k| GenStrip {
                width_m: w.planform.span_m / STRIPS as f64,
                chord_m: w.chord[k],
                shape: [1.0, w.phi[k]][..n].to_vec(),
                wash_shape: None,
                angle: Vec::new(),
                mass_kg: mass[k],
                torsion: None,
            })
            .collect();
        let mut coords = vec![GenCoord {
            mass: self.mass_kg,
            freq_hz: 0.0,
            zeta: 0.0,
        }];
        if flexible {
            coords.push(GenCoord {
                mass: self.modal_mass_kg,
                freq_hz: self.freq_hz,
                zeta: 0.0,
            });
        }
        let arm: Vec<f64> = w.y.iter().map(|y| (y - yj).max(0.0)).collect();
        let acc = |coord| GenOutKind::CoordAcc { coord, scale: 1.0 };
        let mut outputs = vec![
            GenOutput {
                name: "a0",
                unit: "m/s2",
                kind: acc(0),
            },
            GenOutput {
                name: "a1",
                unit: "m/s2",
                kind: acc(n - 1),
            },
        ];
        outputs.push(GenOutput {
            name: "moment",
            unit: "N m",
            kind: GenOutKind::Strips {
                group: 0,
                lift_w: arm.iter().map(|a| 0.5 * a).collect(),
                mass_w: arm,
            },
        });
        build_general(&GenInputs {
            rho_kgm3: self.rho,
            v_tas_ms: self.v,
            coords,
            groups: vec![GenGroup {
                a_per_rad: self.t.a,
                gust_gain: 1.0,
                delay_s: 0.0,
                unsteady: true,
                strips,
                extra_wash: None,
            }],
            outputs,
        })
    }
}

/// Rise time of the step in solver steps.
const RISE: usize = 16;

/// Response of every output to a sharp-edged gust of 10 ft/s. ALDER only takes 1-cosine gusts; equal
/// ones started one half length apart add up to a step with a short rise (0.5 ft), by linearity.
/// `out[o][k]` is at `t = (k - 7) dt` after the middle of the rise.
fn step_response(model: &Model, v: f64, t_end: f64) -> (f64, Vec<Vec<f64>>) {
    let h_ft = 0.5;
    let dt = h_ft * FT / v / RISE as f64;
    let n = (t_end / dt).ceil() + 8.0;
    let (step, mut y) = respond_history(model, 10.0 * FT, v, h_ft, (dt, (n - 1e-6) * dt));
    assert!((step / dt - 1.0).abs() < 1e-6);
    for o in &mut y {
        for k in RISE..o.len() {
            o[k] += o[k - RISE];
        }
    }
    (step, y)
}

// ---- the report's own two equations ----------------------------------------------------------

/// Equations (16), (17) and (22) solved here, independently of ALDER, with chosen lift functions.
struct Theory<'a> {
    p: &'a Airplane,
    st: Station,
    yj: f64,
    /// Lift growth `1 - sum A exp(-beta s)` for a change of angle of attack, `s` in half chords `c0`.
    wagner: &'a [(f64, f64)],
    /// Semichord that the lift functions run on, over `c0 / 2`. The report uses `c0 / 2`; ALDER uses
    /// half of `int c^2 dy / int c dy`, shorter on a tapered wing.
    semichord: f64,
    /// The apparent mass of the air, which the report leaves out and ALDER includes.
    apparent: bool,
    flexible: bool,
    /// Factor on `mu0` and `mu1`. Table 1's `mu0` of example A is 1 % below `8 W / (a rho c0 S)` of its own
    /// data; ALDER takes the weight.
    mass: f64,
}

/// State `[v0, v1, z1, y0.., y1.., g..]`: velocities, mode, lag states of the motion and of the gust.
type State = [f64; 9];

impl Theory<'_> {
    /// `(z0'', K)` and the state derivative for the gust velocity `u` (over `U`) and its rate.
    fn eval(&self, x: &State, u: f64, du: f64) -> (f64, f64, State) {
        let (p, t, w) = (self.p, self.p.t, &self.p.wing);
        let (v0, v1, z1) = (x[0], x[1], x[2]);
        let mut i = [v0, v1];
        for (j, (a, _)) in self.wagner.iter().enumerate() {
            i[0] -= a * x[3 + j];
            i[1] -= a * x[5 + j];
        }
        // gust force, equation (8), with the Kuessner function of equation (10)
        let f = u - KUESSNER[0].0 * x[7] - KUESSNER[1].0 * x[8];
        // apparent mass, in the units of mu and eta
        let mut am = [0.0; 5];
        if self.apparent {
            let s = w.planform.area_m2;
            let mc0 = w.area_moment(self.yj).0;
            for k in 0..STRIPS {
                let q = 2.0 * PI / (t.a * p.c0) * w.chord[k] * w.chord[k] * w.dy();
                let arm = (w.y[k] - self.yj).max(0.0);
                am[0] += q * 2.0 / s;
                am[1] += q * 2.0 / s * w.phi[k];
                am[2] += q * 2.0 / s * w.phi[k] * w.phi[k];
                am[3] += q * arm / mc0;
                am[4] += q * arm * w.phi[k] / mc0;
            }
        }
        let (mu0, mu1) = (t.mu0 * self.mass, t.mu1 * self.mass);
        let (m00, m01, m11) = (mu0 + am[0], am[1], mu1 + am[2]);
        let b0 = -2.0 * (i[0] + t.r1 * i[1]) + f;
        let b1 = -2.0 * (t.r1 * i[0] + t.r2 * i[1]) + t.r1 * f - mu1 * t.lambda * t.lambda * z1;
        let (x0, x1) = if self.flexible {
            let det = m00 * m11 - m01 * m01;
            ((b0 * m11 - m01 * b1) / det, (m00 * b1 - m01 * b0) / det)
        } else {
            (b0 / m00, 0.0)
        };
        let k = -(self.st.eta0 + am[3]) * x0
            - (self.st.eta1 + am[4]) * x1
            - 2.0 * (i[0] + self.st.r3 * i[1])
            + f;
        let mut d = [0.0; 9];
        (d[0], d[1], d[2]) = (x0, x1, v1);
        for (j, (_, beta)) in self.wagner.iter().enumerate() {
            d[3 + j] = x0 - beta / self.semichord * x[3 + j];
            d[5 + j] = x1 - beta / self.semichord * x[5 + j];
        }
        for (j, (_, beta)) in KUESSNER.iter().enumerate() {
            d[7 + j] = du - beta / self.semichord * x[7 + j];
        }
        (x0, k, d)
    }

    /// `(s, z0, z1, K)` for a gust `u(s)` that starts at `u0`; `du` is its rate.
    fn run(
        &self,
        s_end: f64,
        u0: f64,
        u: impl Fn(f64) -> f64,
        du: impl Fn(f64) -> f64,
    ) -> Vec<(f64, f64, f64, f64)> {
        let h = 0.002;
        let (mut x, mut z0, mut out) = ([0.0; 9], 0.0, Vec::new());
        (x[7], x[8]) = (u0, u0);
        let add =
            |x: &State, d: &State, f: f64| -> State { std::array::from_fn(|i| x[i] + f * d[i]) };
        for n in 0..=(s_end / h).round() as usize {
            let s = n as f64 * h;
            let m = s + 0.5 * h;
            let (x0, k, k1) = self.eval(&x, u(s), du(s));
            out.push((s, z0, x[2], k));
            let k2 = self.eval(&add(&x, &k1, 0.5 * h), u(m), du(m)).2;
            let k3 = self.eval(&add(&x, &k2, 0.5 * h), u(m), du(m)).2;
            let k4 = self.eval(&add(&x, &k3, h), u(s + h), du(s + h)).2;
            z0 += h * x[0] + 0.5 * h * h * x0;
            x = std::array::from_fn(|i| {
                x[i] + h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i])
            });
        }
        out
    }

    /// Largest `K` in the half-sine gust of figure 7, `h` in chords (`4 h` half chords long).
    fn half_sine(&self, h: f64) -> f64 {
        let len = 4.0 * h;
        let u = |s: f64| if s < len { (PI * s / len).sin() } else { 0.0 };
        let du = |s: f64| {
            if s < len {
                PI / len * (PI * s / len).cos()
            } else {
                0.0
            }
        };
        self.run(len + 30.0, 0.0, u, du)
            .iter()
            .map(|r| r.3)
            .fold(f64::MIN, f64::max)
    }
}

/// Unsteady lift of equation (8) for example A: the function of the report's reference 1, for
/// aspect ratio 6 (p. 27). Example B uses the two-dimensional equation (9), ALDER's `WAGNER`.
const WAGNER_AR6: [(f64, f64); 1] = [(0.361, 0.381)];

// ---- example A -------------------------------------------------------------------------------

fn airplane_a() -> Airplane {
    let wing = Wing::new(A_AREA_FT2 * FT * FT, A_SPAN_FT * FT, A_TAPER, a_mode);
    Airplane::new(&A, wing)
}

/// Wing tip bending deflection `a1` (in), rigid-body displacement `a0` (in) and stress (ksi) at the
/// two stations, at `s` half chords.
#[derive(Clone, Copy, Debug)]
struct Row {
    s: f64,
    a0: f64,
    a1: f64,
    fuselage: f64,
    engine: f64,
}

/// ALDER's response of example A to the sharp-edged gust, sampled every step.
fn alder_a(p: &Airplane) -> Vec<Row> {
    let s_dt = |t: f64| 2.0 * p.v * t / p.c0;
    let t_end = 10.0 * p.c0 / (2.0 * p.v);
    let yf = p.wing.station_y(A_FUSELAGE.r3);
    let ye = p.wing.station_y(A_ENGINE.r3);
    let (dt, f) = step_response(&p.model(&A_FUSELAGE, yf, true), p.v, t_end);
    let (_, e) = step_response(&p.model(&A_ENGINE, ye, true), p.v, t_end);
    let ksi = |m: f64, st: &Station| m * LBIN_PER_NM * st.z_over_i / 1000.0;
    let (mut v0, mut v1, mut d0, mut d1) = (0.0, 0.0, 0.0, 0.0);
    let mut out = Vec::new();
    for k in 0..f[0].len() {
        let (p0, p1) = if k == 0 {
            (0.0, 0.0)
        } else {
            (f[0][k - 1], f[1][k - 1])
        };
        d0 += dt * v0 + dt * dt * (p0 / 3.0 + f[0][k] / 6.0);
        d1 += dt * v1 + dt * dt * (p1 / 3.0 + f[1][k] / 6.0);
        v0 += 0.5 * dt * (p0 + f[0][k]);
        v1 += 0.5 * dt * (p1 + f[1][k]);
        if k >= 7 {
            out.push(Row {
                s: s_dt((k - 7) as f64 * dt),
                a0: d0 / FT * 12.0,
                a1: d1 / FT * 12.0,
                fuselage: ksi(f[2][k], &A_FUSELAGE),
                engine: ksi(e[2][k], &A_ENGINE),
            });
        }
    }
    out
}

/// The report's equations for example A: `alder` with ALDER's lift functions, semichord and apparent
/// mass, otherwise with the report's.
fn theory_a(p: &Airplane, alder: bool) -> Vec<Row> {
    // equation (15): a = z U c0 / V
    let inches = 10.0 * A.c0_in / A.v_fps;
    let c = &p.wing.chord;
    let mean = c.iter().map(|c| c * c).sum::<f64>() / c.iter().sum::<f64>();
    let run = |st: Station| {
        let yj = p.wing.station_y(st.r3);
        let th = Theory {
            p,
            st,
            yj,
            wagner: if alder { &WAGNER } else { &WAGNER_AR6 },
            semichord: if alder { mean / p.c0 } else { 1.0 },
            apparent: alder,
            flexible: true,
            mass: if alder {
                8.0 * p.mass_kg / (A.a * p.rho * p.c0 * p.wing.planform.area_m2) / A.mu0
            } else {
                1.0
            },
        };
        // K = M / (a/2 rho V U M_c0)
        let unit = 0.5 * A.a * p.rho * p.v * 10.0 * FT * p.wing.area_moment(yj).0;
        let ksi = unit * LBIN_PER_NM * st.z_over_i / 1000.0;
        // sharp-edged gust
        (th.run(10.0, 1.0, |_| 1.0, |_| 0.0), ksi)
    };
    let (f, kf) = run(A_FUSELAGE);
    let (e, ke) = run(A_ENGINE);
    f.iter()
        .zip(&e)
        .map(|(f, e)| Row {
            s: f.0,
            a0: f.1 * inches,
            a1: f.2 * inches,
            fuselage: f.3 * kf,
            engine: e.3 * ke,
        })
        .collect()
}

fn at(rows: &[Row], s: f64) -> Row {
    *rows
        .iter()
        .min_by(|a, b| (a.s - s).abs().total_cmp(&(b.s - s).abs()))
        .unwrap()
}

fn peak(rows: &[Row], f: impl Fn(&Row) -> f64) -> f64 {
    rows.iter().map(f).fold(f64::MIN, f64::max)
}

#[test]
fn example_a_inputs_reproduce_the_tabulated_wing_integrals() {
    // The check on the digitised chord and mode shape: r1, r2 of Table 1.
    let p = airplane_a();
    let (r1, r2) = p.wing.r12();
    let yf = p.wing.station_y(A_FUSELAGE.r3) / (0.5 * p.wing.planform.span_m);
    let ye = p.wing.station_y(A_ENGINE.r3) / (0.5 * p.wing.planform.span_m);
    println!(
        "r1 {r1:.4} (0.2181), r2 {r2:.4} (0.1358), stations {yf:.3}, {ye:.3} of the semi-span"
    );
    assert!((r1 / A.r1 - 1.0).abs() < 0.015, "{r1}");
    assert!((r2 / A.r2 - 1.0).abs() < 0.015, "{r2}");
    // equation (18), lambda = w1 c0 / 2V with w1 = 20.9 rad/s (figure 5)
    assert!((p.freq_hz * 2.0 * PI / 20.9 - 1.0).abs() < 0.001);
    for k in p.masses(&A_FUSELAGE, p.wing.station_y(A_FUSELAGE.r3)) {
        assert!(k >= 0.0);
    }
}

/// Figure 6 (DIGITISED; about +/-0.04 in and +/-0.05 ksi). Solid: the report's own analysis; dashed:
/// its reference 1. `(s, a0, a1 solid, a1 dashed)`.
const FIG6A: [(f64, f64, f64, f64); 4] = [
    (4.0, 0.203, 2.36, 2.19),
    (6.0, 0.574, 4.41, 4.07),
    (8.0, 1.102, 5.61, 5.32),
    (10.0, 1.87, 5.57, 5.40),
];
/// Peaks: `a1`, fuselage station stress, engine station stress.
const FIG6_SOLID: [f64; 3] = [5.74, 5.59, 4.91];
const FIG6_DASHED: [f64; 3] = [5.51, 5.70, 5.05];

#[test]
fn the_reports_equations_solved_here_reproduce_its_figure_6() {
    let p = airplane_a();
    let r = theory_a(&p, false);
    for (s, a0, a1, _) in FIG6A {
        let x = at(&r, s);
        println!("s {s}: a0 {:.3} ({a0}), a1 {:.3} ({a1})", x.a0, x.a1);
        assert!((x.a0 - a0).abs() < 0.04, "{s}: {}", x.a0);
        assert!((x.a1 - a1).abs() < 0.12, "{s}: {}", x.a1);
    }
    let got = [
        peak(&r, |x| x.a1),
        peak(&r, |x| x.fuselage),
        peak(&r, |x| x.engine),
    ];
    for (g, f) in got.iter().zip(FIG6_SOLID) {
        println!("peak {g:.3}, figure 6 {f}");
        assert!((g / f - 1.0).abs() < 0.04, "{g} vs {f}");
    }
}

#[test]
fn most_of_the_example_a_difference_is_the_lift_lag() {
    // The report's equations with ALDER's assumptions swapped in one at a time: largest fuselage
    // station stress (ksi).
    let p = airplane_a();
    let c = &p.wing.chord;
    let mean = c.iter().map(|c| c * c).sum::<f64>() / c.iter().sum::<f64>();
    let yj = p.wing.station_y(A_FUSELAGE.r3);
    let unit = 0.5 * A.a * p.rho * p.v * 10.0 * FT * p.wing.area_moment(yj).0;
    let stress = |wagner: &[(f64, f64)], apparent: bool, semichord: f64| {
        let th = Theory {
            p: &p,
            st: A_FUSELAGE,
            yj,
            wagner,
            semichord,
            apparent,
            flexible: true,
            mass: 1.0,
        };
        let r = th.run(10.0, 1.0, |_| 1.0, |_| 0.0);
        let k = r.iter().map(|r| r.3).fold(f64::MIN, f64::max);
        k * unit * LBIN_PER_NM * A_FUSELAGE.z_over_i / 1000.0
    };
    let report = stress(&WAGNER_AR6, false, 1.0);
    let apparent = stress(&WAGNER_AR6, true, 1.0);
    let two_d = stress(&WAGNER, true, 1.0);
    let alder = stress(&WAGNER, true, mean / p.c0);
    println!(
        "report {report:.3}, + apparent mass {apparent:.3}, + 2-D Wagner {two_d:.3}, \
         + shorter semichord ({:.3}) {alder:.3}",
        mean / p.c0
    );
    assert!(
        (apparent / report - 1.004).abs() < 0.003,
        "{}",
        apparent / report
    );
    assert!(
        (two_d / apparent - 1.083).abs() < 0.01,
        "{}",
        two_d / apparent
    );
    assert!((alder / two_d - 1.043).abs() < 0.01, "{}", alder / two_d);
}

#[test]
fn example_a_sharp_edged_gust_matches_figure_6() {
    let p = airplane_a();
    let alder = alder_a(&p);
    let same = theory_a(&p, true);
    for (s, a0, a1, a1_ref) in FIG6A {
        let (x, t) = (at(&alder, s), at(&same, s));
        println!(
            "s {s}: a0 {:.3} (figure {a0}), a1 {:.3} (figure {a1}, reference 1 {a1_ref}), \
             stress {:.3} / {:.3} ksi",
            x.a0, x.a1, x.fuselage, x.engine
        );
        // ALDER is the report's equations with ALDER's lift functions and apparent mass.
        assert!((x.a0 - t.a0).abs() < 0.005, "{s}: {} {}", x.a0, t.a0);
        assert!((x.a1 - t.a1).abs() < 0.02, "{s}: {} {}", x.a1, t.a1);
        assert!((x.fuselage - t.fuselage).abs() < 0.03, "{s}");
        assert!((x.engine - t.engine).abs() < 0.03, "{s}");
    }
    let got = [
        peak(&alder, |x| x.a1),
        peak(&alder, |x| x.fuselage),
        peak(&alder, |x| x.engine),
    ];
    for ((g, f), solid) in got.iter().zip(FIG6_DASHED).zip(FIG6_SOLID) {
        println!(
            "peak {g:.3}: reference 1 {f} ({:+.1} %), solid {solid} ({:+.1} %)",
            100.0 * (g / f - 1.0),
            100.0 * (g / solid - 1.0)
        );
        // Observed: tip deflection +16 %, fuselage station +9 %, engine station +7 %.
        assert!(g / f > 1.0 && g / f < 1.17, "{g} vs {f}");
    }
}

#[test]
fn build_general_station_moment_is_the_root_bending_of_build() {
    // `alder gust` uses `build`, which prints the moment at the centre line; the tests above need it at
    // the report's stations. At yj = 0 the two are the same numbers.
    let p = airplane_a();
    let w = &p.wing;
    let mass = p.masses(&A_FUSELAGE, 0.0);
    let product = build(&DynInputs {
        pitch: None,
        mass_kg: p.mass_kg,
        planform: w.planform.clone(),
        a_per_rad: A.a,
        rho_kgm3: p.rho,
        v_tas_ms: p.v,
        wing_mass_per_strip_kg: Some(mass),
        modes: vec![ModeData {
            name: "bending".into(),
            frequency_hz: p.freq_hz,
            damping_ratio: 0.0,
            generalised_mass_kg: p.modal_mass_kg,
            phi: w.phi.clone(),
            twist: Vec::new(),
        }],
        unsteady: true,
        strip_x_m: None,
        downwash_lag: false,
        nacelle: None,
        torsion: None,
    });
    let general = p.model(&A_FUSELAGE, 0.0, true);
    let grid = (0.001, 0.2);
    let (_, a) = respond_history(&product, 3.0, p.v, 50.0, grid);
    let (_, b) = respond_history(&general, 3.0, p.v, 50.0, grid);
    let i = product
        .outputs
        .iter()
        .position(|o| o.name == "root_bending")
        .unwrap();
    for (x, y) in a[i].iter().zip(&b[2]) {
        assert!((x - y).abs() < 1e-6 * x.abs().max(1.0), "{x} {y}");
    }
    for (x, y) in a[0].iter().zip(&b[0]) {
        assert!((x * G0 - y).abs() < 1e-9, "{x} {y}");
    }
}

// ---- example B -------------------------------------------------------------------------------

/// Example B has no published chord or mode shape, and its equations do not need them: any wing with
/// the tabulated `r1`, `r2`, `r3` gives the same numbers. A wing of constant chord `c0` (so that
/// ALDER's lag uses the report's reference chord) with the mode `-d + (1 + d) eta^n`.
fn airplane_b() -> Airplane {
    let c0 = B.c0_in / 12.0 * FT;
    let span = A_AREA_FT2 * FT * FT / c0;
    // r1 fixes d for a given n; bisect n for r2.
    let wing = |n: f64| {
        let shape = |d: f64| {
            Wing::new(A_AREA_FT2 * FT * FT, span, 1.0, move |e: f64| {
                -d + (1.0 + d) * e.powf(n)
            })
        };
        let (r10, r11) = (shape(0.0).r12().0, shape(1.0).r12().0);
        shape((B.r1 - r10) / (r11 - r10))
    };
    let (mut lo, mut hi) = (1.5, 4.0);
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if wing(mid).r12().1 > B.r2 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Airplane::new(&B, wing(lo))
}

/// Largest bending moment factor `K` in a half-sine gust `U sin(pi x / 2H)`, `0 < x < 2H`, `H` in
/// chords, from ALDER's step response (Duhamel).
fn k_alder(p: &Airplane, h: f64, flexible: bool) -> f64 {
    let yj = p.wing.station_y(B_FUSELAGE.r3);
    let length = 2.0 * h * p.c0 / p.v;
    let (dt, y) = step_response(
        &p.model(&B_FUSELAGE, yj, flexible),
        p.v,
        length + 15.0 * p.c0 / p.v,
    );
    let s = &y[2];
    let f = |t: f64| {
        if t < length {
            (PI * t / length).sin()
        } else {
            0.0
        }
    };
    let steps: Vec<f64> = (0..(length / (RISE as f64 * dt)).ceil() as usize)
        .map(|j| f((j + 1) as f64 * RISE as f64 * dt) - f(j as f64 * RISE as f64 * dt))
        .collect();
    let mut best = f64::MIN;
    for n in (0..s.len()).step_by(4) {
        let m: f64 = steps
            .iter()
            .enumerate()
            .take_while(|(j, _)| j * RISE < n)
            .map(|(j, df)| df * s[n - 1 - j * RISE])
            .sum();
        best = best.max(m);
    }
    // the step response is for 10 ft/s; K = M / (a/2 rho V U M_c0)
    best / (0.5 * B.a * p.rho * p.v * 10.0 * FT * p.wing.area_moment(yj).0)
}

/// Figure 7(a), DIGITISED (about +/-0.008): `(H in chords, K rigid, K flexible)`.
const FIG7: [(f64, f64, f64); 7] = [
    (1.0, 0.338, 0.291),
    (2.0, 0.410, 0.472),
    (3.0, 0.430, 0.529),
    (4.0, 0.440, 0.531),
    (6.0, 0.440, 0.490),
    (8.0, 0.431, 0.455),
    (10.0, 0.411, 0.421),
];

#[test]
fn example_b_bending_moment_and_dynamic_factor_match_figure_7() {
    let p = airplane_b();
    let (r1, r2) = p.wing.r12();
    assert!(
        (r1 - B.r1).abs() < 1e-6 && (r2 - B.r2).abs() < 1e-6,
        "{r1} {r2}"
    );
    let theory = |flexible, apparent| Theory {
        p: &p,
        st: B_FUSELAGE,
        yj: p.wing.station_y(B_FUSELAGE.r3),
        wagner: &WAGNER,
        semichord: 1.0,
        apparent,
        flexible,
        mass: 1.0,
    };
    for (h, rigid, flex) in FIG7 {
        let (r, f) = (k_alder(&p, h, false), k_alder(&p, h, true));
        let (tr, tf) = (
            theory(false, false).half_sine(h),
            theory(true, false).half_sine(h),
        );
        let (ar, af) = (
            theory(false, true).half_sine(h),
            theory(true, true).half_sine(h),
        );
        println!(
            "H {h}: figure {rigid} / {flex} / {:.3}; its equations {tr:.3} / {tf:.3} / {:.3}; \
             with apparent mass {ar:.3} / {af:.3}; ALDER {r:.3} / {f:.3} / {:.3}",
            flex / rigid,
            tf / tr,
            f / r
        );
        // The report's equations, solved here, give its figure.
        assert!((tr - rigid).abs() < 0.012, "{h}: {tr} vs {rigid}");
        assert!((tf - flex).abs() < 0.012, "{h}: {tf} vs {flex}");
        // ALDER is those equations plus the apparent mass of the air.
        assert!((r - ar).abs() < 0.003, "{h}: {r} vs {ar}");
        assert!((f - af).abs() < 0.003, "{h}: {f} vs {af}");
    }
}
