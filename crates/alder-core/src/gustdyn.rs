//! Dynamic discrete gust response of a flexible airplane, 14 CFR 25.341(a)(1) to (a)(4).
//!
//! Model (the modal strip model). Generalised coordinates `q_0` (rigid heave, shape 1, mass `m`) and
//! `q_1..q_n` (symmetric free-free elastic modes from a finite element normal-modes run, each with a
//! frequency, a damping ratio, a generalised mass and a vertical shape along the semi-span). The wing
//! is cut into `N` strips of equal width. The quasi-steady lift of a strip is
//! `q_inf c a (U - dz/dt)/V` per unit span, with `c` the local chord of the trapezoidal planform, `a`
//! the whole-airplane lift-curve slope spread in proportion to chord (so that the strips add up to
//! `S a`), `U` the vertical gust velocity and `z = sum_j phi_j q_j` the strip's vertical
//! displacement. With `kappa = rho V a / 2` the equations of motion are
//!
//! `M q'' + (C + B) q' + K q = g U`,  `B_ij = kappa sum_k w_k c_k phi_ik phi_jk`,  `g_i = kappa sum_k w_k c_k phi_ik`,
//!
//! `w_k` the width of strip `k` on both wings together, `C` and `K` the modal damping and stiffness.
//! With no elastic mode this is exactly the heave equation `dw/dt = k (U - w)` of `gust25`, which
//! the tests use as a regression check. The model is linear and time invariant, so a step of
//! the response is `exp(A dt)` applied to the state; the matrix exponential is evaluated by scaling
//! and squaring and the gust is a piecewise linear input over the step (exact for linear input).
//!
//! Load quantities (increments over the 1 g trim): the load factor at the CG `n = z_0''/g`; the
//! net root shear and bending moment of one wing, `integral (l' - m' z'') dy` and the same weighted by
//! the span position, with `m'` the wing mass items that are spread along the wing
//! (`mass.items[].spanwise`). Point masses on the wing (engines, tip tanks) are not included, so the
//! inertia relief is that of the distributed items only.
//!
//! NOT modelled: unsteady aerodynamics (lift lag, the Kuessner and Wagner functions), the gust
//! penetration delay along the wing, rigid pitch and the tail, fuselage flexibility, antisymmetric
//! modes and stability augmentation. 25.341(a)(1) asks for unsteady aerodynamics and all significant
//! degrees of freedom, so this is a quasi-steady, wing-only dynamic analysis and every result says so.
//! The gradient distance is scanned from 30 to 350 ft (25.341(a)(3)) separately for each load
//! quantity, and the extremes of the up gust and the (mirror image) down gust are both reported.

use crate::units::*;
use std::f64::consts::PI;

/// Number of strips over the semi-span.
pub const STRIPS: usize = 40;

/// One elastic mode at the strip stations.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeData {
    pub name: String,
    pub frequency_hz: f64,
    pub damping_ratio: f64,
    pub generalised_mass_kg: f64,
    /// Dimensionless shape at the strip mid-points.
    pub phi: Vec<f64>,
}

/// Wing planform and the strip stations.
#[derive(Clone, Debug, PartialEq)]
pub struct Planform {
    pub area_m2: f64,
    pub span_m: f64,
    pub taper: f64,
}

impl Planform {
    /// Strip mid-point span fractions.
    pub fn eta(&self) -> Vec<f64> {
        (0..STRIPS)
            .map(|k| (k as f64 + 0.5) / STRIPS as f64)
            .collect()
    }
    /// Local chord (m) at span fraction `eta`.
    pub fn chord(&self, eta: f64) -> f64 {
        let c_root = 2.0 * self.area_m2 / (self.span_m * (1.0 + self.taper));
        c_root * (1.0 - (1.0 - self.taper) * eta)
    }
}

/// Interpolate a tabulated mode shape at the strip mid-points; flat beyond the ends.
pub fn shape_at_strips(eta_tab: &[f64], phi_tab: &[f64]) -> Vec<f64> {
    (0..STRIPS)
        .map(|k| {
            let e = (k as f64 + 0.5) / STRIPS as f64;
            if e <= eta_tab[0] {
                return phi_tab[0];
            }
            let n = eta_tab.len();
            if e >= eta_tab[n - 1] {
                return phi_tab[n - 1];
            }
            let i = eta_tab.partition_point(|&x| x <= e) - 1;
            let t = (e - eta_tab[i]) / (eta_tab[i + 1] - eta_tab[i]);
            phi_tab[i] + t * (phi_tab[i + 1] - phi_tab[i])
        })
        .collect()
}

/// Airplane and flight condition for the dynamic model.
#[derive(Clone, Debug, PartialEq)]
pub struct DynInputs {
    pub mass_kg: f64,
    pub planform: Planform,
    pub a_per_rad: f64,
    pub rho_kgm3: f64,
    pub v_tas_ms: f64,
    /// Mass of the distributed wing items at each strip, one wing (kg); `None` when the contract has none.
    pub wing_mass_per_strip_kg: Option<Vec<f64>>,
    pub modes: Vec<ModeData>,
}

/// A linear output `y = c . x + d U`.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub name: &'static str,
    pub unit: &'static str,
    c: Vec<f64>,
    d: f64,
}

/// State-space model `x' = A x + b U`, `x = [q, q']`.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    /// Number of generalised coordinates (1 + elastic modes).
    pub n: usize,
    a: Vec<f64>,
    b: Vec<f64>,
    pub outputs: Vec<Output>,
    /// Natural frequencies of the elastic modes (Hz), for step selection.
    pub freqs_hz: Vec<f64>,
}

impl Model {
    fn nx(&self) -> usize {
        2 * self.n
    }
}

/// Build the state-space model.
pub fn build(inp: &DynInputs) -> Model {
    let n = 1 + inp.modes.len();
    let p = &inp.planform;
    let kappa = 0.5 * inp.rho_kgm3 * inp.v_tas_ms * inp.a_per_rad;
    let dy = 0.5 * p.span_m / STRIPS as f64;
    let w = 2.0 * dy;
    let eta = p.eta();
    let chord: Vec<f64> = eta.iter().map(|&e| p.chord(e)).collect();
    let ypos: Vec<f64> = eta.iter().map(|&e| e * 0.5 * p.span_m).collect();
    // shape[j][k]
    let mut shape: Vec<Vec<f64>> = vec![vec![1.0; STRIPS]];
    shape.extend(inp.modes.iter().map(|m| m.phi.clone()));
    let mass: Vec<f64> = std::iter::once(inp.mass_kg)
        .chain(inp.modes.iter().map(|m| m.generalised_mass_kg))
        .collect();
    let omega: Vec<f64> = std::iter::once(0.0)
        .chain(inp.modes.iter().map(|m| 2.0 * PI * m.frequency_hz))
        .collect();
    let zeta: Vec<f64> = std::iter::once(0.0)
        .chain(inp.modes.iter().map(|m| m.damping_ratio))
        .collect();
    let mut bmat = vec![0.0; n * n];
    let mut g = vec![0.0; n];
    for i in 0..n {
        g[i] = kappa * (0..STRIPS).map(|k| w * chord[k] * shape[i][k]).sum::<f64>();
        for j in 0..n {
            bmat[i * n + j] = kappa
                * (0..STRIPS)
                    .map(|k| w * chord[k] * shape[i][k] * shape[j][k])
                    .sum::<f64>();
        }
    }
    let nx = 2 * n;
    let mut a = vec![0.0; nx * nx];
    let mut b = vec![0.0; nx];
    for i in 0..n {
        a[i * nx + n + i] = 1.0;
        // q_i'' = (-K_i q_i - C_i q_i' - sum_j B_ij q_j' + g_i U)/M_i
        let r = (n + i) * nx;
        a[r + i] = -mass[i] * omega[i] * omega[i] / mass[i];
        a[r + n + i] += -2.0 * zeta[i] * omega[i];
        for j in 0..n {
            a[r + n + j] += -bmat[i * n + j] / mass[i];
        }
        b[n + i] = g[i] / mass[i];
    }
    // Rows of z_k'' as linear functionals of (x, U): acc_k = sum_j shape[j][k] * row(n+j).
    let acc_row = |k: usize| -> (Vec<f64>, f64) {
        let mut c = vec![0.0; nx];
        let mut d = 0.0;
        for j in 0..n {
            let r = (n + j) * nx;
            for (col, cc) in c.iter_mut().enumerate() {
                *cc += shape[j][k] * a[r + col];
            }
            d += shape[j][k] * b[n + j];
        }
        (c, d)
    };
    let mut outputs = Vec::new();
    {
        let r = n * nx;
        outputs.push(Output {
            name: "n_cg",
            unit: "g",
            c: a[r..r + nx].iter().map(|x| x / G0).collect(),
            d: b[n] / G0,
        });
    }
    if let Some(mk) = &inp.wing_mass_per_strip_kg {
        let mut cs = vec![0.0; nx];
        let mut cb = vec![0.0; nx];
        let (mut ds, mut db) = (0.0, 0.0);
        for k in 0..STRIPS {
            let (ca, da) = acc_row(k);
            // lift' (w/2 per wing) : (w/2) kappa chord (U - z_k'), z_k' = sum_j shape[j][k] q_j'.
            let lw = 0.5 * w * kappa * chord[k];
            let mut c_l = vec![0.0; nx];
            for j in 0..n {
                c_l[n + j] = -lw * shape[j][k];
            }
            for col in 0..nx {
                let v = c_l[col] - mk[k] * ca[col];
                cs[col] += v;
                cb[col] += v * ypos[k];
            }
            let dv = lw - mk[k] * da;
            ds += dv;
            db += dv * ypos[k];
        }
        outputs.push(Output {
            name: "root_shear",
            unit: "N",
            c: cs,
            d: ds,
        });
        outputs.push(Output {
            name: "root_bending",
            unit: "N m",
            c: cb,
            d: db,
        });
    }
    Model {
        n,
        a,
        b,
        outputs,
        freqs_hz: inp.modes.iter().map(|m| m.frequency_hz).collect(),
    }
}

// ---- small dense linear algebra --------------------------------------------------------------

fn matmul(a: &[f64], b: &[f64], d: usize) -> Vec<f64> {
    let mut o = vec![0.0; d * d];
    for i in 0..d {
        for k in 0..d {
            let v = a[i * d + k];
            if v != 0.0 {
                for j in 0..d {
                    o[i * d + j] += v * b[k * d + j];
                }
            }
        }
    }
    o
}

/// `exp(M)` by scaling and squaring with a Taylor series.
fn expm(m: &[f64], d: usize) -> Vec<f64> {
    let norm = (0..d)
        .map(|j| (0..d).map(|i| m[i * d + j].abs()).sum::<f64>())
        .fold(0.0, f64::max);
    let s = if norm > 0.5 {
        (norm / 0.5).log2().ceil() as i32
    } else {
        0
    };
    let scale = 0.5f64.powi(s);
    let ms: Vec<f64> = m.iter().map(|x| x * scale).collect();
    let mut result = vec![0.0; d * d];
    let mut term = vec![0.0; d * d];
    for i in 0..d {
        result[i * d + i] = 1.0;
        term[i * d + i] = 1.0;
    }
    for k in 1..=20 {
        term = matmul(&term, &ms, d);
        for x in term.iter_mut() {
            *x /= k as f64;
        }
        for (r, t) in result.iter_mut().zip(term.iter()) {
            *r += t;
        }
    }
    for _ in 0..s {
        result = matmul(&result, &result, d);
    }
    result
}

/// Peak response of every output of `model` to the 1-cosine gust.
#[derive(Clone, Debug, PartialEq)]
pub struct Peaks {
    pub max: Vec<f64>,
    pub min: Vec<f64>,
}

/// The gust: `U = Uds/2 (1 - cos(pi V t / H))` for `0 <= t <= 2H/V`, zero after.
pub fn gust_u(uds: f64, v: f64, h_m: f64, t: f64) -> f64 {
    if (0.0..=2.0 * h_m / v).contains(&t) {
        0.5 * uds * (1.0 - (PI * v * t / h_m).cos())
    } else {
        0.0
    }
}

/// Response of the model to the gust of gradient `h_ft`. `uds_ms` is the design velocity in m/s
/// (true airspeed). Time stepping covers the gust and then a ringing allowance.
pub fn respond(model: &Model, uds_ms: f64, v_tas_ms: f64, h_ft: f64) -> Peaks {
    let h = ft_to_m(h_ft);
    let t_gust = 2.0 * h / v_tas_ms;
    let f_hi = model.freqs_hz.iter().cloned().fold(0.0, f64::max);
    let f_lo = model.freqs_hz.iter().cloned().fold(f64::INFINITY, f64::min);
    let mut dt = t_gust / 200.0;
    if f_hi > 0.0 {
        dt = dt.min(1.0 / (40.0 * f_hi));
    }
    // After the gust the response rings (elastic modes) and the heave rebounds (negative increments
    // matter for the down gust), so keep integrating for a while.
    let ring = if f_lo.is_finite() {
        (3.0 / f_lo).max(6.0 * t_gust)
    } else {
        6.0 * t_gust
    };
    let t_end = t_gust + ring;
    let steps = ((t_end / dt).ceil() as usize).clamp(1, 200_000);
    let dt = t_end / steps as f64;
    let nx = model.nx();
    let d = nx + 2;
    // Augmented system [x; u; r] with u' = r (constant over the step).
    let mut m = vec![0.0; d * d];
    for i in 0..nx {
        for j in 0..nx {
            m[i * d + j] = model.a[i * nx + j] * dt;
        }
        m[i * d + nx] = model.b[i] * dt;
    }
    m[nx * d + nx + 1] = dt;
    let e = expm(&m, d);
    let no = model.outputs.len();
    let mut x = vec![0.0; nx];
    let mut mx = vec![f64::MIN; no];
    let mut mn = vec![f64::MAX; no];
    for k in 0..steps {
        let t0 = k as f64 * dt;
        let u0 = gust_u(uds_ms, v_tas_ms, h, t0);
        let u1 = gust_u(uds_ms, v_tas_ms, h, t0 + dt);
        let r = (u1 - u0) / dt;
        let mut xn = vec![0.0; nx];
        for i in 0..nx {
            let mut s = e[i * d + nx] * u0 + e[i * d + nx + 1] * r;
            for j in 0..nx {
                s += e[i * d + j] * x[j];
            }
            xn[i] = s;
        }
        x = xn;
        let u = u1;
        for (o, out) in model.outputs.iter().enumerate() {
            let y: f64 = out.c.iter().zip(x.iter()).map(|(c, x)| c * x).sum::<f64>() + out.d * u;
            mx[o] = mx[o].max(y);
            mn[o] = mn[o].min(y);
        }
    }
    Peaks { max: mx, min: mn }
}

/// Squared magnitude of the frequency response of every output to a sinusoidal gust of angular
/// frequency `omega` (rad/s): `|c (i omega I - A)^-1 b + d|^2`. The complex system is solved as a
/// real one of twice the size with partial pivoting.
pub fn gain_squared(model: &Model, omega: f64) -> Vec<f64> {
    let nx = model.nx();
    let d = 2 * nx;
    // [[-A, -w I], [w I, -A]] [xr; xi] = [b; 0]
    let mut m = vec![0.0; d * d];
    let mut rhs = vec![0.0; d];
    for i in 0..nx {
        for j in 0..nx {
            m[i * d + j] = -model.a[i * nx + j];
            m[(nx + i) * d + nx + j] = -model.a[i * nx + j];
        }
        m[i * d + nx + i] = -omega;
        m[(nx + i) * d + i] = omega;
        rhs[i] = model.b[i];
    }
    // Gaussian elimination with partial pivoting.
    for col in 0..d {
        let piv = (col..d)
            .max_by(|&a, &b| m[a * d + col].abs().total_cmp(&m[b * d + col].abs()))
            .expect("non-empty");
        if piv != col {
            for j in 0..d {
                m.swap(col * d + j, piv * d + j);
            }
            rhs.swap(col, piv);
        }
        let p = m[col * d + col];
        for r in col + 1..d {
            let f = m[r * d + col] / p;
            if f != 0.0 {
                for j in col..d {
                    m[r * d + j] -= f * m[col * d + j];
                }
                rhs[r] -= f * rhs[col];
            }
        }
    }
    let mut x = vec![0.0; d];
    for i in (0..d).rev() {
        let mut v = rhs[i];
        for j in i + 1..d {
            v -= m[i * d + j] * x[j];
        }
        x[i] = v / m[i * d + i];
    }
    model
        .outputs
        .iter()
        .map(|o| {
            let re: f64 =
                o.c.iter()
                    .zip(x[..nx].iter())
                    .map(|(c, x)| c * x)
                    .sum::<f64>()
                    + o.d;
            let im: f64 = o.c.iter().zip(x[nx..].iter()).map(|(c, x)| c * x).sum();
            re * re + im * im
        })
        .collect()
}

/// Critical response of one load quantity over the gradient distances of 25.341(a)(3).
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelResult {
    pub name: &'static str,
    pub unit: &'static str,
    /// Gradient distance that gives the largest magnitude (ft).
    pub h_ft: f64,
    /// Design gust velocity at that gradient (ft/s EAS).
    pub uds_fps: f64,
    /// Largest and smallest value of the up-gust response; the down gust is the mirror image.
    pub max: f64,
    pub min: f64,
}

impl ChannelResult {
    /// Largest magnitude of the increment, for the up or the down gust.
    pub fn peak(&self) -> f64 {
        self.max.max(-self.min)
    }
}

/// Scan `H` from 30 to 350 ft for every output: coarse steps of 5 ft, then 1 ft steps around each
/// output's best value. `uref_fps` is the reference velocity (EAS) of the speed point, `fg` the
/// flight profile alleviation factor and `sigma` the density ratio (true airspeed = EAS / sqrt(sigma)).
pub fn tune(
    model: &Model,
    v_tas_ms: f64,
    uref_fps: f64,
    fg: f64,
    sigma: f64,
    uds: impl Fn(f64, f64, f64) -> f64,
) -> Vec<ChannelResult> {
    let no = model.outputs.len();
    let eval = |h_ft: f64| -> (f64, Peaks) {
        let u_eas = uds(uref_fps, fg, h_ft);
        let u_tas = ft_to_m(u_eas) / sigma.sqrt();
        (u_eas, respond(model, u_tas, v_tas_ms, h_ft))
    };
    let mut best: Vec<Option<ChannelResult>> = vec![None; no];
    let consider = |h: f64, u_eas: f64, pk: &Peaks, best: &mut Vec<Option<ChannelResult>>| {
        for (o, slot) in best.iter_mut().enumerate() {
            let cand = ChannelResult {
                name: model.outputs[o].name,
                unit: model.outputs[o].unit,
                h_ft: h,
                uds_fps: u_eas,
                max: pk.max[o],
                min: pk.min[o],
            };
            if slot.as_ref().is_none_or(|b| cand.peak() > b.peak()) {
                *slot = Some(cand);
            }
        }
    };
    let mut h = 30.0;
    while h <= 350.0 + 1e-9 {
        let (u, pk) = eval(h);
        consider(h, u, &pk, &mut best);
        h += 5.0;
    }
    let centres: Vec<f64> = best.iter().flatten().map(|b| b.h_ft).collect();
    let mut done: Vec<f64> = Vec::new();
    for c in centres {
        for d in -4..=4 {
            let h = c + d as f64;
            if !(30.0..=350.0).contains(&h) || h % 5.0 == 0.0 || done.contains(&h) {
                continue;
            }
            done.push(h);
            let (u, pk) = eval(h);
            consider(h, u, &pk, &mut best);
        }
    }
    best.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b} (tol {tol})");
    }

    fn base(modes: Vec<ModeData>, with_mass: bool) -> DynInputs {
        DynInputs {
            mass_kg: 20_000.0,
            planform: Planform {
                area_m2: 55.0,
                span_m: 28.0,
                taper: 1.0,
            },
            a_per_rad: 5.2,
            rho_kgm3: 1.225,
            v_tas_ms: 150.0,
            // 3000 kg of wing structure per wing, spread in proportion to chord (here uniform).
            wing_mass_per_strip_kg: with_mass.then(|| vec![3000.0 / STRIPS as f64; STRIPS]),
            modes,
        }
    }

    fn mode(f_hz: f64, m: f64, phi: Vec<f64>) -> ModeData {
        ModeData {
            name: "m".into(),
            frequency_hz: f_hz,
            damping_ratio: 0.02,
            generalised_mass_kg: m,
            phi,
        }
    }

    #[test]
    fn expm_of_a_rotation_generator() {
        // exp([[0,-t],[t,0]]) is the rotation by t.
        let t = 1.3;
        let e = expm(&[0.0, -t, t, 0.0], 2);
        close(e[0], t.cos(), 1e-12);
        close(e[1], -t.sin(), 1e-12);
        close(e[2], t.sin(), 1e-12);
        close(e[3], t.cos(), 1e-12);
        // A large generator exercises scaling and squaring: exp(diag(-8, 3)).
        let e = expm(&[-8.0, 0.0, 0.0, 3.0], 2);
        close(e[0], (-8.0f64).exp(), 1e-12);
        close(e[3], 3.0f64.exp(), 1e-9);
    }

    #[test]
    fn rigid_model_matches_the_closed_form_heave_response_of_gust25() {
        // Same airplane as gust25's hand-checked case (m 20000, S 55, a 5.2, V 150, sea level).
        let model = build(&base(Vec::new(), false));
        for h_ft in [30.0, 60.0, 100.0, 200.0, 350.0] {
            let uds_fps = crate::gust25::uds_fps(56.0, 0.8, h_ft);
            let pk = respond(&model, ft_to_m(uds_fps), 150.0, h_ft);
            let case = crate::gust25::GustCase {
                mass_kg: 20_000.0,
                wing_area_m2: 55.0,
                a_per_rad: 5.2,
                v_eas_ms: 150.0,
                altitude_m: 0.0,
                uref_fps: 56.0,
                fg: 0.8,
            };
            let want = crate::gust25::response_at_gradient(&case, h_ft).dn;
            close(pk.max[0], want, 2e-3 * want);
            // The heave rebounds after the gust, so the minimum is negative but smaller than the maximum.
            assert!(pk.min[0] < 0.0 && -pk.min[0] < pk.max[0]);
        }
    }

    #[test]
    fn rigid_shear_and_bending_follow_from_load_factor_by_hand() {
        // Rigid heave: total lift increment = m z'', half on each wing, so the root shear of one
        // wing is (m/2 - m_w) z'' with m_w the wing mass; the lift and the wing mass are both uniform
        // over the span, so the bending moment is that shear times b/4.
        let model = build(&base(Vec::new(), true));
        assert_eq!(model.outputs.len(), 3);
        let h_ft = 120.0;
        let pk = respond(&model, ft_to_m(30.0), 150.0, h_ft);
        let shear_per_g = (20_000.0 / 2.0 - 3000.0) * G0;
        close(pk.max[1], pk.max[0] * shear_per_g, 1e-3 * pk.max[1]);
        close(pk.max[2], pk.max[1] * 28.0 / 4.0, 1e-3 * pk.max[2]);
    }

    #[test]
    fn mode_without_lift_participation_does_not_change_the_load_factor() {
        // An antisymmetric-about-mid-span shape (sum of chord x phi = 0) is not forced by the gust
        // and does not couple to heave through the aerodynamic damping, so n_cg is the rigid one.
        let phi: Vec<f64> = (0..STRIPS)
            .map(|k| if k < STRIPS / 2 { 1.0 } else { -1.0 })
            .collect();
        let rigid = build(&base(Vec::new(), false));
        let flex = build(&base(vec![mode(3.0, 800.0, phi)], false));
        let a = respond(&rigid, 10.0, 150.0, 100.0);
        let b = respond(&flex, 10.0, 150.0, 100.0);
        close(a.max[0], b.max[0], 1e-4 * a.max[0]);
        close(a.min[0], b.min[0], 1e-4 * a.max[0]);
    }

    #[test]
    fn very_stiff_mode_approaches_the_rigid_response() {
        // A tip-weighted mode with orthogonality to heave is not needed for this limit: at 400 Hz
        // the mode follows the quasi-static lift and adds almost nothing to the heave response.
        let phi: Vec<f64> = (0..STRIPS)
            .map(|k| (k as f64 / STRIPS as f64).powi(2))
            .collect();
        let rigid = build(&base(Vec::new(), true));
        let flex = build(&base(vec![mode(400.0, 500.0, phi)], true));
        let a = respond(&rigid, 10.0, 150.0, 100.0);
        let b = respond(&flex, 10.0, 150.0, 100.0);
        close(b.max[0], a.max[0], 0.01 * a.max[0]);
    }

    #[test]
    fn tuned_scan_picks_a_gradient_inside_the_range_and_is_the_maximum() {
        let phi: Vec<f64> = (0..STRIPS)
            .map(|k| (k as f64 / STRIPS as f64).powi(2) - 0.33)
            .collect();
        let model = build(&base(vec![mode(3.5, 900.0, phi)], true));
        let res = tune(&model, 150.0, 56.0, 0.8, 1.0, crate::gust25::uds_fps);
        assert_eq!(res.len(), 3);
        for r in &res {
            assert!((30.0..=350.0).contains(&r.h_ft), "{} H {}", r.name, r.h_ft);
            // No 5 ft grid value exceeds the reported maximum.
            for i in 0..=64 {
                let h = 30.0 + 5.0 * i as f64;
                let u = ft_to_m(crate::gust25::uds_fps(56.0, 0.8, h));
                let pk = respond(&model, u, 150.0, h);
                let o = model.outputs.iter().position(|o| o.name == r.name).unwrap();
                assert!(
                    pk.max[o].max(-pk.min[o]) <= r.peak() * (1.0 + 1e-9),
                    "{} H {h}",
                    r.name
                );
            }
        }
    }

    #[test]
    fn matrix_exponential_stepping_agrees_with_a_direct_rk4_of_the_strip_forces() {
        // Independent check of the modal model: integrate heave + one elastic mode with RK4,
        // computing the strip lift force by force from the strip velocities, and compare n_cg.
        let phi: Vec<f64> = (0..STRIPS)
            .map(|k| {
                let e = (k as f64 + 0.5) / STRIPS as f64;
                e * e // tip-weighted: couples to the gust and to heave through the strip lift
            })
            .collect();
        let md = mode(4.0, 700.0, phi.clone());
        let rigid_only = respond(&build(&base(Vec::new(), false)), 9.0, 150.0, 140.0).max[0];
        let inp = base(vec![md.clone()], false);
        let model = build(&inp);
        let (h_ft, uds) = (140.0, 9.0);
        let v = inp.v_tas_ms;
        let pk = respond(&model, uds, v, h_ft);
        // Direct integration.
        let h_m = ft_to_m(h_ft);
        let kappa = 0.5 * inp.rho_kgm3 * v * inp.a_per_rad;
        let dy = 0.5 * inp.planform.span_m / STRIPS as f64;
        let c_strip = inp.planform.area_m2 / inp.planform.span_m; // taper 1
        let om = 2.0 * PI * md.frequency_hz;
        let f = |t: f64, x: [f64; 4]| -> [f64; 4] {
            let u = gust_u(uds, v, h_m, t);
            let (mut q0f, mut q1f) = (0.0, 0.0);
            for &ph in phi.iter() {
                let zdot = x[2] + x[3] * ph;
                let lift = kappa * c_strip * 2.0 * dy * (u - zdot);
                q0f += lift;
                q1f += lift * ph;
            }
            let a0 = q0f / inp.mass_kg;
            let a1 = (q1f
                - 2.0 * 0.02 * om * md.generalised_mass_kg * x[3]
                - md.generalised_mass_kg * om * om * x[1])
                / md.generalised_mass_kg;
            [x[2], x[3], a0, a1]
        };
        let t_end = 2.0 * h_m / v + 3.0 / 4.0;
        let n = 40_000;
        let dt = t_end / n as f64;
        let (mut x, mut best) = ([0.0; 4], 0.0f64);
        for i in 0..n {
            let t = i as f64 * dt;
            let k1 = f(t, x);
            let xs = |k: &[f64; 4], s: f64| {
                [
                    x[0] + s * k[0],
                    x[1] + s * k[1],
                    x[2] + s * k[2],
                    x[3] + s * k[3],
                ]
            };
            let k2 = f(t + dt / 2.0, xs(&k1, dt / 2.0));
            let k3 = f(t + dt / 2.0, xs(&k2, dt / 2.0));
            let k4 = f(t + dt, xs(&k3, dt));
            for j in 0..4 {
                x[j] += dt / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
            }
            best = best.max(f(t + dt, x)[2] / G0);
        }
        close(pk.max[0], best, 2e-3 * best);
        // and the mode does change the heave response (the test is not degenerate)
        assert!(
            (best - rigid_only).abs() > 1e-3 * best,
            "{best} {rigid_only}"
        );
    }

    #[test]
    fn shape_interpolation_is_linear_and_flat_beyond_the_table() {
        let s = shape_at_strips(&[0.1, 0.5, 1.0], &[0.0, 2.0, 2.0]);
        close(s[0], 0.0, 1e-12); // eta 0.0125 < 0.1
        let k = STRIPS / 4; // eta 0.2625: 0.0 + (0.1625/0.4) * 2.0
        close(s[k], 0.8125, 1e-12);
        close(s[STRIPS - 1], 2.0, 1e-12);
    }
}
