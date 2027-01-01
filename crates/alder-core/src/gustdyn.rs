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
//! Wing torsion ([`TorsionGeometry`]): a mode may carry the streamwise twist `psi` of the sections about the
//! elastic axis next to the displacement `phi` of that axis. Thin airfoil theory places the circulatory and
//! gust lift at the aerodynamic centre, takes the downwash of the twist at the three-quarter chord (with the
//! same indicial lag), and adds the apparent mass of the midchord, its inertia `pi rho b^4/8` and the lift
//! `pi rho b^2 V theta'` at the three-quarter chord (Theodorsen, NACA Report 496). Rigid heave and pitch keep
//! their quarter-chord treatment, so modes without twist give the same numbers with or without it.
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
    /// Dimensionless shape at the strip mid-points (vertical displacement of the elastic axis).
    pub phi: Vec<f64>,
    /// Streamwise twist at the strip mid-points (rad per metre of modal coordinate, nose up positive);
    /// empty: the mode has no twist.
    pub twist: Vec<f64>,
}

/// What the wing torsion needs besides the planform: where the elastic axis and the aerodynamic centre are.
/// The elastic axis is a constant chord fraction; the mode shapes are the displacement of that line.
#[derive(Clone, Debug, PartialEq)]
pub struct TorsionGeometry {
    /// Elastic axis, fraction of the local chord aft of the leading edge.
    pub ea_frac: f64,
    /// Aerodynamic centre, fraction of the local chord aft of the leading edge.
    pub ac_frac: f64,
    /// Cosine of the sweep of the elastic axis: the root torque is resolved along that axis.
    pub cos_sweep_ea: f64,
    /// First and second moment of the `spanwise` wing mass of each strip about the elastic axis, one wing
    /// (kg m and kg m2 of the mass at its chord position, positive aft); `None`: none.
    pub mass_moments: Option<(Vec<f64>, Vec<f64>)>,
    /// Pitch inertia of each strip's `spanwise` mass about its own centre of gravity, one wing (kg m2).
    /// `None`: unknown, and the root torque is not computed.
    pub own_inertia: Option<Vec<f64>>,
    /// Point masses of the right wing, which enter the root torque.
    pub points: Vec<PointMass>,
}

/// A point mass on the wing (an engine given as a mass item) as the root torque sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct PointMass {
    pub mass_kg: f64,
    /// Span fraction.
    pub eta: f64,
    /// Behind the elastic axis of its span station (m).
    pub aft_of_ea_m: f64,
    /// Above the elastic axis (m).
    pub above_ea_m: f64,
    /// Distance aft of the CG (m), for rigid pitch.
    pub arm_m: f64,
    /// Own pitch inertia about its centre of gravity (kg m2).
    pub pitch_inertia_kgm2: f64,
}

/// A point mass in the generalised coordinates of a model, see [`GenOutKind::Torsion`].
#[derive(Clone, Debug, PartialEq)]
pub struct TorquePoint {
    pub mass_kg: f64,
    /// Behind the elastic axis (m).
    pub aft_of_ea_m: f64,
    /// Upward displacement of its centre of gravity per unit of each coordinate.
    pub z: Vec<f64>,
    /// Elastic nose-up twist at its station per unit of each coordinate, and the inertia that resists it about
    /// the elastic axis beyond what `z` holds (own inertia plus mass times height squared, kg m2).
    pub twist: Vec<f64>,
    pub twist_inertia_kgm2: f64,
    /// Rigid nose-up rotation per unit of each coordinate, and the own pitch inertia (kg m2).
    pub pitch: Vec<f64>,
    pub pitch_inertia_kgm2: f64,
}

/// Twist of one strip and the chordwise points it acts through, see [`GenStrip::torsion`].
#[derive(Clone, Debug, PartialEq)]
pub struct StripTorsion {
    /// Streamwise twist (rad, nose up) of the strip per unit of each generalised coordinate. It rotates the
    /// section about the elastic axis, where `GenStrip::shape` is the displacement. Rigid-body coordinates
    /// keep their rotation in `GenStrip::angle` and have 0 here.
    pub twist: Vec<f64>,
    /// Geometric nose-up rotation of the section per unit of each rigid-body coordinate (rigid pitch); used by
    /// the inertia in the root torque only. Empty: none.
    pub pitch: Vec<f64>,
    pub ea_frac: f64,
    pub ac_frac: f64,
    /// First moment of the strip's `mass_kg` about the elastic axis (kg m, positive aft).
    pub mass_moment_kgm: f64,
    /// Pitch inertia of that mass about the elastic axis (kg m2): at its chord position and about itself.
    pub mass_inertia_kgm2: f64,
}

impl StripTorsion {
    fn psi(&self, i: usize) -> f64 {
        self.twist.get(i).copied().unwrap_or(0.0)
    }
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
    shape_at(eta_tab, phi_tab, STRIPS)
}

/// As [`shape_at_strips`] for `n` equal strips.
pub fn shape_at(eta_tab: &[f64], phi_tab: &[f64], n: usize) -> Vec<f64> {
    (0..n)
        .map(|k| {
            let e = (k as f64 + 0.5) / n as f64;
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

/// Rigid pitch and the horizontal tail added to the symmetric model. The wing strips and the tail strips see
/// the pitch angle `theta` (nose up) as an angle of attack and the pitch rate as a vertical velocity at their
/// distance behind the CG; the tail sees the gust later than the wing (the time to fly the distance between
/// them) reduced by the downwash `d(epsilon)/d(alpha)` of the wing. With indicial lift and
/// [`DynInputs::downwash_lag`] the downwash of the wing's own motion reaches the tail one travel time later.
#[derive(Clone, Debug, PartialEq)]
pub struct PitchTail {
    pub iyy_kgm2: f64,
    /// Distance of each wing strip's aerodynamic centre aft of the CG (m), `STRIPS` values.
    pub wing_arm_m: Vec<f64>,
    /// Aerodynamic centre of the wing aft of the CG (m), the gust reference point.
    pub wing_ac_arm_m: f64,
    pub tail: Planform,
    /// Distance of the tail root leading edge aft of the CG (m) and the leading edge sweep (rad).
    pub tail_root_le_arm_m: f64,
    pub tail_sweep_le_rad: f64,
    /// Tail lift-curve slope per radian with the dynamic pressure ratio included.
    pub tail_a_per_rad: f64,
    pub downwash_gradient: f64,
    /// Fuselage normal force: lift-curve slope per radian times the reference area (m2), and its centre aft of the CG (m;
    /// negative ahead, destabilising). It sees the gust with no downwash, quasi-steady, and no earlier than the wing.
    pub body: Option<BodyForce>,
}

/// A body (fuselage) normal-force surface of the pitch model.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyForce {
    pub slope_per_rad: f64,
    pub area_m2: f64,
    pub arm_m: f64,
}

/// Strips over the semi-span of the horizontal tail.
pub const TAIL_STRIPS: usize = 10;

/// Airplane and flight condition for the dynamic model.
#[derive(Clone, Debug, PartialEq)]
pub struct DynInputs {
    /// Rigid pitch and the horizontal tail; `None`: heave and the wing only.
    pub pitch: Option<PitchTail>,
    pub mass_kg: f64,
    pub planform: Planform,
    pub a_per_rad: f64,
    pub rho_kgm3: f64,
    pub v_tas_ms: f64,
    /// Mass of the distributed wing items at each strip, one wing (kg); `None` when the contract has none.
    pub wing_mass_per_strip_kg: Option<Vec<f64>>,
    pub modes: Vec<ModeData>,
    /// Indicial (Wagner and Kuessner) lift growth and apparent mass instead of quasi-steady lift.
    pub unsteady: bool,
    /// Streamwise position (m, aft positive, any origin shared with the tail arm) of the quarter chord of each of the
    /// [`STRIPS`] wing strips, for the gust penetration delay along the span (AC 25.341-1 para 7.4.3). `None`, or
    /// the quasi-steady model: the whole wing meets the gust at once.
    pub strip_x_m: Option<Vec<f64>>,
    /// Delay the downwash of the wing at the tail by the travel time between them (needs `unsteady` and `pitch`);
    /// off: the downwash follows the wing at once.
    pub downwash_lag: bool,
    /// A wing-mounted engine for the nacelle load of 25.341(c); `None`: no nacelle output.
    pub nacelle: Option<Nacelle>,
    /// Wing torsion: the twist of the modes acts on the lift, and the root torque is an output; `None`: the
    /// wing does not twist and no torque is computed.
    pub torsion: Option<TorsionGeometry>,
}

/// A wing-mounted engine: its mass, span fraction on the wing and distance behind the CG, for the inertia load at
/// the nacelle centre of gravity (the engine is rigid and follows the wing mode shapes at its span station).
#[derive(Clone, Debug, PartialEq)]
pub struct Nacelle {
    pub mass_kg: f64,
    pub eta: f64,
    pub arm_m: f64,
    /// Distance of the centre of gravity behind the elastic axis of the wing at its span station (m), used
    /// with the twist of the modes.
    pub aft_of_ea_m: f64,
}

/// Jones' exponential approximations of the indicial functions, `1 - sum A_j exp(-eps_j s)` with `s`
/// the distance travelled in semichords (R. T. Jones, NACA TR-635 and TN-681, as quoted in the
/// aeroelasticity literature). Wagner (step in angle of attack): amplitudes 0.165, 0.335, rates
/// 0.0455, 0.3. Kuessner (sharp-edged gust): amplitudes 0.5, 0.5, rates 0.13, 1.0.
pub const WAGNER: [(f64, f64); 2] = [(0.165, 0.0455), (0.335, 0.3)];
/// Wing groups used for the penetration delay, and the smallest spread of arrival times (s) that is worth splitting for.
pub const PENETRATION_GROUPS: usize = 4;
pub const PENETRATION_MIN_SPREAD_S: f64 = 0.002;
pub const KUESSNER: [(f64, f64); 2] = [(0.5, 0.13), (0.5, 1.0)];

/// A linear output `y = c . x + sum_m d_m U_m`, `U_m` the gust input `m` (the gust at the reference
/// point for `m = 0`, delayed copies of it for the others).
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub name: &'static str,
    pub unit: &'static str,
    c: Vec<f64>,
    d: Vec<f64>,
}

/// State-space model `x' = A x + sum_m b_m U_m`, `x = [q, q', lag states]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    /// Number of generalised coordinates.
    pub n: usize,
    nx: usize,
    a: Vec<f64>,
    /// One column per gust input.
    b: Vec<Vec<f64>>,
    /// Delay (s) of each gust input relative to the reference point; input 0 has none.
    delays: Vec<f64>,
    /// Longest travel time (s) of a delayed downwash, 0 when the downwash follows the wing at once.
    pub downwash_delay_s: f64,
    pub outputs: Vec<Output>,
    /// Natural frequencies of the elastic modes (Hz), for step selection.
    pub freqs_hz: Vec<f64>,
    /// Slowest lag rate (1/s) of the unsteady aerodynamics, 0 when quasi-steady.
    pub slowest_lag_rate: f64,
}

impl Model {
    fn nx(&self) -> usize {
        self.nx
    }
    /// Start the gust `tau` seconds later at every surface, to put two models on one clock.
    pub(crate) fn delay_gust(&mut self, tau: f64) {
        for d in &mut self.delays {
            *d += tau;
        }
    }
    /// An output that is a linear combination of coordinate accelerations (`acc`: coordinate and
    /// coefficient) and coordinate rates (`rate`).
    pub(crate) fn motion_output(
        &self,
        name: &'static str,
        unit: &'static str,
        acc: &[(usize, f64)],
        rate: &[(usize, f64)],
    ) -> Output {
        let (n, nx) = (self.n, self.nx);
        let mut c = vec![0.0; nx];
        let mut d = vec![0.0; self.b.len()];
        // the accelerations are the rows of q' in the state equation
        for &(i, k) in acc {
            for (j, x) in c.iter_mut().enumerate() {
                *x += k * self.a[(n + i) * nx + j];
            }
            for (m, x) in d.iter_mut().enumerate() {
                *x += k * self.b[m][n + i];
            }
        }
        for &(i, k) in rate {
            c[n + i] += k;
        }
        Output { name, unit, c, d }
    }
    /// Set the delay of gust input `m` (tests only).
    #[cfg(test)]
    pub(crate) fn set_delay_for_test(&mut self, m: usize, tau: f64) {
        self.delays[m] = tau;
    }
    /// Largest exponential growth rate of the free motion (1/s): the largest real part of the eigenvalues of
    /// `A`, from the norm of `exp(A T)^(2^20)`. A neutral rigid-body mode gives a value near 0 (below 1e-3).
    pub fn growth_rate(&self) -> f64 {
        const T: f64 = 0.05;
        const SQUARINGS: i32 = 20;
        let nx = self.nx;
        let at: Vec<f64> = self.a.iter().map(|x| x * T).collect();
        let mut m = expm(&at, nx);
        let mut log = 0.0;
        for k in 0..=SQUARINGS {
            if k > 0 {
                crate::cancel::checkpoint();
                m = matmul(&m, &m, nx);
                log *= 2.0;
            }
            let norm = m.iter().fold(0.0f64, |a, x| a.max(x.abs()));
            if !norm.is_finite() {
                return f64::INFINITY;
            }
            if norm == 0.0 {
                return f64::NEG_INFINITY;
            }
            for x in m.iter_mut() {
                *x /= norm;
            }
            log += norm.ln();
        }
        log / (T * 2.0f64.powi(SQUARINGS))
    }
    /// Longest gust delay (s).
    pub fn max_delay(&self) -> f64 {
        self.delays.iter().cloned().fold(0.0, f64::max)
    }
}

/// A linear functional of the state and the gust inputs.
#[derive(Clone, Debug)]
struct Lin {
    c: Vec<f64>,
    d: Vec<f64>,
}

impl Lin {
    fn zero(nx: usize, nin: usize) -> Lin {
        Lin {
            c: vec![0.0; nx],
            d: vec![0.0; nin],
        }
    }
    fn add_scaled(&mut self, o: &Lin, f: f64) {
        for (x, y) in self.c.iter_mut().zip(o.c.iter()) {
            *x += f * y;
        }
        for (x, y) in self.d.iter_mut().zip(o.d.iter()) {
            *x += f * y;
        }
    }
}

/// Inverse of a small dense matrix by Gauss-Jordan elimination.
fn invert(m: &[f64], n: usize) -> Vec<f64> {
    let mut a = m.to_vec();
    let mut inv = vec![0.0; n * n];
    for i in 0..n {
        inv[i * n + i] = 1.0;
    }
    for col in 0..n {
        let piv = (col..n)
            .max_by(|&x, &y| a[x * n + col].abs().total_cmp(&a[y * n + col].abs()))
            .expect("non-empty");
        for j in 0..n {
            a.swap(col * n + j, piv * n + j);
            inv.swap(col * n + j, piv * n + j);
        }
        let p = a[col * n + col];
        for j in 0..n {
            a[col * n + j] /= p;
            inv[col * n + j] /= p;
        }
        for r in 0..n {
            if r != col {
                let f = a[r * n + col];
                if f != 0.0 {
                    for j in 0..n {
                        a[r * n + j] -= f * a[col * n + j];
                        inv[r * n + j] -= f * inv[col * n + j];
                    }
                }
            }
        }
    }
    inv
}

// ---- general strip model ---------------------------------------------------------------------

/// A generalised coordinate of the general model (rigid body or elastic mode).
#[derive(Clone, Debug, PartialEq)]
pub struct GenCoord {
    /// Generalised mass (kg for a translation, kg m2 for a rotation).
    pub mass: f64,
    /// Natural frequency (Hz); 0 for a rigid-body coordinate.
    pub freq_hz: f64,
    /// Critical damping ratio.
    pub zeta: f64,
}

/// One strip of a lifting surface. Its force acts along the surface normal; `shape` is the normal
/// displacement of the strip per unit of each generalised coordinate, `angle` the angle of attack (rad) it
/// gives the strip per unit of each coordinate (a rotation of the whole airplane; empty means none).
#[derive(Clone, Debug, PartialEq)]
pub struct GenStrip {
    /// Width of the strip, both sides together when the surface is a pair (m).
    pub width_m: f64,
    pub chord_m: f64,
    pub shape: Vec<f64>,
    /// Coefficient of each coordinate's velocity in the flow velocity normal to the strip when that is
    /// not the displacement `shape` (for example the dihedral effect, where a lateral velocity gives the
    /// wing strip a vertical relative flow but no vertical displacement). `None`: the same as `shape`.
    pub wash_shape: Option<Vec<f64>>,
    pub angle: Vec<f64>,
    /// Structural mass carried by the strip (kg) for inertia relief; 0 for none.
    pub mass_kg: f64,
    /// Torsion of the strip; `None`: a section that does not twist (lift, mass and moments as if at `shape`).
    pub torsion: Option<StripTorsion>,
}

impl GenStrip {
    fn wash(&self) -> &[f64] {
        self.wash_shape.as_deref().unwrap_or(&self.shape)
    }
    /// Displacement per unit of coordinate `i` whose rate is the velocity in the downwash: at the elastic
    /// axis for a rigid strip, at the three-quarter chord for its twist (thin airfoil theory).
    fn wash_at(&self, i: usize) -> f64 {
        let w = self.wash()[i];
        match &self.torsion {
            Some(t) => w - t.psi(i) * (0.75 - t.ea_frac) * self.chord_m,
            None => w,
        }
    }
    /// The angle of attack entry (`angle`, the negative of the incidence) with the elastic twist.
    fn angle_at(&self, i: usize) -> f64 {
        let a = self.angle.get(i).copied().unwrap_or(0.0);
        match &self.torsion {
            Some(t) => a - t.psi(i),
            None => a,
        }
    }
}

/// A lifting surface: strips with one lift-curve slope, one gust arrival time and one gust gain.
#[derive(Clone, Debug, PartialEq)]
pub struct GenGroup {
    /// Lift-curve slope per radian of the surface.
    pub a_per_rad: f64,
    /// Normal gust velocity at the surface per unit gust velocity at the reference point.
    pub gust_gain: f64,
    /// Time the gust reaches the surface after it reaches the reference point (s); negative when earlier.
    pub delay_s: f64,
    /// Indicial lift growth and apparent mass instead of quasi-steady lift.
    pub unsteady: bool,
    pub strips: Vec<GenStrip>,
    /// Downwash from another surface, delayed by the time the air takes to travel between them.
    pub extra_wash: Option<ExtraWash>,
}

/// A vertical velocity `u_d(t) = u(t - delay)` that every strip of a group meets in addition to its own motion,
/// scaled by `gain` (the lift-producing normal wash of a strip is reduced by `gain u_d`). `u` is a linear
/// function of the coordinates and their rates, `u = sum src_q[i] q_i + sum src_qd[i] q_i'`; the delay is a
/// second order Pade approximation (accurate for `omega delay` below about 2).
#[derive(Clone, Debug, PartialEq)]
pub struct ExtraWash {
    pub gain: f64,
    pub delay_s: f64,
    pub src_q: Vec<f64>,
    pub src_qd: Vec<f64>,
}

/// What an output sums.
#[derive(Clone, Debug, PartialEq)]
pub enum GenOutKind {
    /// `scale` times the acceleration of coordinate `coord`.
    CoordAcc { coord: usize, scale: f64 },
    /// `sum_i scale_i` times the acceleration of coordinate `coord_i`.
    CoordAccSum(Vec<(usize, f64)>),
    /// `sum_k lift_w[k] F_k + mass_w[k] (-m_k a_k)` over the strips of a group: `F_k` the strip force
    /// (lift per unit span times width), `a_k` the strip acceleration.
    Strips {
        group: usize,
        lift_w: Vec<f64>,
        mass_w: Vec<f64>,
    },
    /// As `Strips`, summed over several groups: `(group, lift_w, mass_w)` for each.
    StripsMulti(Vec<(usize, Vec<f64>, Vec<f64>)>),
    /// Torque of one wing about the elastic axis at the root (N m, nose up), from the strips of `groups`
    /// (which hold both sides together) that have [`StripTorsion`]: the chordwise offsets of the air loads and
    /// of the `spanwise` masses from the axis, the pitch inertia of those masses, and the `points` of one wing,
    /// times the cosine of the axis sweep.
    Torsion {
        groups: Vec<usize>,
        cos_sweep: f64,
        points: Vec<TorquePoint>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct GenOutput {
    pub name: &'static str,
    pub unit: &'static str,
    pub kind: GenOutKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GenInputs {
    pub rho_kgm3: f64,
    pub v_tas_ms: f64,
    pub coords: Vec<GenCoord>,
    pub groups: Vec<GenGroup>,
    pub outputs: Vec<GenOutput>,
}

/// Build the state-space model of strips on generalised coordinates.
///
/// For strip `k` the wash is `W = g U_in - z' - V alpha`, `z' = sum_l shape_l q_l'`, `alpha = sum_l angle_l q_l`.
/// Quasi-steady lift per unit span `kappa c W`, `kappa = rho V a / 2`. Unsteady: `kappa c [ Ku + Wa ]` with
/// `Ku = -sum A_j wg_j` (Kuessner lag of the gust, `wg_j' = -beta_j (wg_j + g U_in)`) and
/// `Wa = -(1 - sum A_j) (z' + V alpha) + sum A_j (sum_l shape_l wv_jl + sum_l angle_l wp_jl)` (Wagner lag,
/// `wv_jl' = -beta_j (wv_jl + q_l')`, `wp_jl' = -beta_j (wp_jl + V q_l)`), `beta = eps V / b_ref`, `b_ref` the
/// semi mean aerodynamic chord of the surface; plus the apparent mass force `-pi rho b^2 (z'' + V alpha')`.
pub fn build_general(inp: &GenInputs) -> Model {
    build_coupled(inp, &[])
}

/// As [`build_general`] with inertial coupling between coordinates: each `(i, j, m)`, `i != j`, adds `m`
/// to the mass matrix at `(i, j)` and `(j, i)`.
pub(crate) fn build_coupled(inp: &GenInputs, coupling: &[(usize, usize, f64)]) -> Model {
    let n = inp.coords.len();
    let v = inp.v_tas_ms;
    let rho = inp.rho_kgm3;
    // Gust inputs: one per distinct delay, input 0 the undelayed one.
    let mut delays = vec![0.0];
    let input_of: Vec<usize> = inp
        .groups
        .iter()
        .map(
            |g| match delays.iter().position(|d| (d - g.delay_s).abs() < 1e-9) {
                Some(i) => i,
                None => {
                    delays.push(g.delay_s);
                    delays.len() - 1
                }
            },
        )
        .collect();
    let nin = delays.len();
    // State layout: q (n), q' (n), then the lag states of each unsteady group.
    let mut nx = 2 * n;
    struct Lags {
        wv: Vec<Option<[usize; 2]>>,
        wp: Vec<Option<[usize; 2]>>,
        wg: [usize; 2],
        beta: [f64; 2],
        beta_g: [f64; 2],
    }
    let mut lags: Vec<Option<Lags>> = Vec::new();
    let mut slowest: f64 = 0.0;
    for g in &inp.groups {
        if !g.unsteady {
            lags.push(None);
            continue;
        }
        let num: f64 = g.strips.iter().map(|s| s.chord_m * s.chord_m).sum();
        let den: f64 = g.strips.iter().map(|s| s.chord_m).sum();
        let b_ref = 0.5 * num / den;
        let beta = [WAGNER[0].1 * v / b_ref, WAGNER[1].1 * v / b_ref];
        let beta_g = [KUESSNER[0].1 * v / b_ref, KUESSNER[1].1 * v / b_ref];
        let mut wv = vec![None; n];
        let mut wp = vec![None; n];
        for l in 0..n {
            let wash = g.strips.iter().any(|s| s.wash_at(l) != 0.0);
            let angle = g.strips.iter().any(|s| s.angle_at(l) != 0.0);
            // The lag of a twisting coordinate's rate follows from the lag of the coordinate itself
            // (`wv = -beta (wp / V + q)`, both zero at the start), so it needs no states of its own.
            let twists = g
                .strips
                .iter()
                .any(|s| s.torsion.as_ref().is_some_and(|t| t.psi(l) != 0.0));
            if wash && !(angle && twists) {
                wv[l] = Some([nx, nx + 1]);
                nx += 2;
            }
            if angle {
                wp[l] = Some([nx, nx + 1]);
                nx += 2;
            }
        }
        let wg = [nx, nx + 1];
        nx += 2;
        slowest = if slowest == 0.0 {
            beta[0].min(beta[1]).min(beta_g[0])
        } else {
            slowest.min(beta[0].min(beta[1]).min(beta_g[0]))
        };
        lags.push(Some(Lags {
            wv,
            wp,
            wg,
            beta,
            beta_g,
        }));
    }
    // Delayed downwash: Pade states (x, x') and, for an unsteady group, the Wagner lag states of the signal.
    struct Extra {
        x: usize,
        we: Option<[usize; 2]>,
        beta: [f64; 2],
        tau: f64,
    }
    let mut extras: Vec<Option<Extra>> = Vec::new();
    for (gi, g) in inp.groups.iter().enumerate() {
        match &g.extra_wash {
            Some(ew) if ew.delay_s > 0.0 => {
                let x = nx;
                nx += 2;
                let (we, beta) = if let Some(lg) = &lags[gi] {
                    let w = [nx, nx + 1];
                    nx += 2;
                    (Some(w), lg.beta)
                } else {
                    (None, [0.0; 2])
                };
                extras.push(Some(Extra {
                    x,
                    we,
                    beta,
                    tau: ew.delay_s,
                }));
            }
            _ => extras.push(None),
        }
    }
    let a_w_sum: f64 = WAGNER.iter().map(|x| x.0).sum();
    // The delayed downwash velocity of each group as a functional of the state: u - tau x'.
    let ud: Vec<Option<Lin>> = inp
        .groups
        .iter()
        .zip(extras.iter())
        .map(|(g, ex)| {
            let (ew, ex) = (g.extra_wash.as_ref()?, ex.as_ref()?);
            let mut l = Lin::zero(nx, nin);
            for i in 0..n {
                l.c[i] += ew.src_q[i];
                l.c[n + i] += ew.src_qd[i];
            }
            l.c[ex.x + 1] -= ex.tau;
            Some(l)
        })
        .collect();
    // Circulatory strip lift per unit span (along the normal) as a functional, plus the apparent
    // mass term of the angle rate.
    let lin = || Lin::zero(nx, nin);
    let mut lift_circ: Vec<Vec<Lin>> = Vec::new();
    // Apparent mass lift of the angle rate (not in the circulation): the part of the rigid rotations, which
    // is inside `lift_circ` and acts at `shape`, and the part of the elastic twist, which acts at the
    // three-quarter chord and is kept apart. The second is also used by the quasi-steady model, which
    // would otherwise have a negatively damped torsion.
    let mut nc_rigid: Vec<Vec<Lin>> = Vec::new();
    let mut nc_twist: Vec<Vec<Lin>> = Vec::new();
    for (gi, g) in inp.groups.iter().enumerate() {
        let kappa = 0.5 * rho * v * g.a_per_rad;
        let mut per = Vec::new();
        let (mut per_rigid, mut per_twist) = (Vec::new(), Vec::new());
        for s in &g.strips {
            let mut l = lin();
            let (mut rigid, mut tw) = (lin(), lin());
            let ang = |i: usize| s.angle.get(i).copied().unwrap_or(0.0);
            if let Some(t) = &s.torsion {
                let b = 0.5 * s.chord_m;
                for i in 0..n {
                    tw.c[n + i] += PI * rho * b * b * v * t.psi(i);
                    if lags[gi].is_some() {
                        rigid.c[n + i] += -PI * rho * b * b * v * ang(i);
                    }
                }
            }
            if let Some(lg) = &lags[gi] {
                for i in 0..n {
                    l.c[n + i] += -kappa * s.chord_m * (1.0 - a_w_sum) * s.wash_at(i);
                    l.c[i] += -kappa * s.chord_m * (1.0 - a_w_sum) * v * s.angle_at(i);
                    if let Some(js) = lg.wv[i] {
                        for (j, (aw, _)) in WAGNER.iter().enumerate() {
                            l.c[js[j]] += kappa * s.chord_m * aw * s.wash_at(i);
                        }
                    } else if let Some(js) = lg.wp[i] {
                        // no states of its own (or no wash at all, and then this adds nothing)
                        for (j, (aw, _)) in WAGNER.iter().enumerate() {
                            let w = -kappa * s.chord_m * aw * s.wash_at(i) * lg.beta[j];
                            l.c[js[j]] += w / v;
                            l.c[i] += w;
                        }
                    }
                    if let Some(js) = lg.wp[i] {
                        for (j, (aw, _)) in WAGNER.iter().enumerate() {
                            l.c[js[j]] += kappa * s.chord_m * aw * s.angle_at(i);
                        }
                    }
                    // apparent mass of the angle rate, -pi rho b^2 V alpha'
                    let b = 0.5 * s.chord_m;
                    l.c[n + i] += -PI * rho * b * b * v * ang(i);
                }
                for (j, (ak, _)) in KUESSNER.iter().enumerate() {
                    l.c[lg.wg[j]] += -kappa * s.chord_m * ak;
                }
                if let (Some(u), Some(ex), Some(ew)) = (&ud[gi], &extras[gi], &g.extra_wash) {
                    l.add_scaled(u, -kappa * s.chord_m * (1.0 - a_w_sum) * ew.gain);
                    if let Some(we) = ex.we {
                        for (j, (aw, _)) in WAGNER.iter().enumerate() {
                            l.c[we[j]] += kappa * s.chord_m * aw * ew.gain;
                        }
                    }
                }
            } else {
                for i in 0..n {
                    l.c[n + i] += -kappa * s.chord_m * s.wash_at(i);
                    l.c[i] += -kappa * s.chord_m * v * s.angle_at(i);
                }
                l.d[input_of[gi]] = kappa * s.chord_m * g.gust_gain;
                if let (Some(u), Some(ew)) = (&ud[gi], &g.extra_wash) {
                    l.add_scaled(u, -kappa * s.chord_m * ew.gain);
                }
            }
            per.push(l);
            per_rigid.push(rigid);
            per_twist.push(tw);
        }
        lift_circ.push(per);
        nc_rigid.push(per_rigid);
        nc_twist.push(per_twist);
    }
    // Mass matrix (with the apparent mass of the unsteady surfaces).
    let mut mf = vec![0.0; n * n];
    for (i, c) in inp.coords.iter().enumerate() {
        mf[i * n + i] = c.mass;
    }
    for &(i, j, m) in coupling {
        mf[i * n + j] += m;
        mf[j * n + i] += m;
    }
    for g in inp.groups.iter().filter(|g| g.unsteady) {
        for s in &g.strips {
            let b = 0.5 * s.chord_m;
            let m_add = s.width_m * PI * rho * b * b;
            for i in 0..n {
                for j in 0..n {
                    mf[i * n + j] += m_add * s.shape[i] * s.shape[j];
                }
            }
            if let Some(t) = &s.torsion {
                // the apparent mass moves with the midchord, and has the inertia pi rho b^4 / 8 about it
                let mid = |i: usize| s.shape[i] - t.psi(i) * (0.5 - t.ea_frac) * s.chord_m;
                for i in 0..n {
                    for j in 0..n {
                        mf[i * n + j] += m_add
                            * (mid(i) * mid(j) - s.shape[i] * s.shape[j]
                                + b * b / 8.0 * t.psi(i) * t.psi(j));
                    }
                }
            }
        }
    }
    let mfi = invert(&mf, n);
    let mut rhs: Vec<Lin> = (0..n).map(|_| lin()).collect();
    for (i, r) in rhs.iter_mut().enumerate() {
        let c = &inp.coords[i];
        let om = 2.0 * PI * c.freq_hz;
        r.c[i] += -c.mass * om * om;
        r.c[n + i] += -2.0 * c.zeta * om * c.mass;
        for (gi, (g, per)) in inp.groups.iter().zip(lift_circ.iter()).enumerate() {
            for (k, (s, l)) in g.strips.iter().zip(per.iter()).enumerate() {
                r.add_scaled(l, s.width_m * s.shape[i]);
                if let Some(t) = &s.torsion {
                    let psi = t.psi(i);
                    // circulatory (and gust) lift at the aerodynamic centre
                    let d_ac = (t.ac_frac - t.ea_frac) * s.chord_m;
                    let d_34 = (0.75 - t.ea_frac) * s.chord_m;
                    r.add_scaled(l, -s.width_m * psi * d_ac);
                    r.add_scaled(&nc_rigid[gi][k], s.width_m * psi * (d_ac - d_34));
                    r.add_scaled(&nc_twist[gi][k], s.width_m * (s.shape[i] - psi * d_34));
                }
            }
        }
    }
    let acc: Vec<Lin> = (0..n)
        .map(|i| {
            let mut l = lin();
            for (j, r) in rhs.iter().enumerate() {
                l.add_scaled(r, mfi[i * n + j]);
            }
            l
        })
        .collect();
    let mut a = vec![0.0; nx * nx];
    let mut b = vec![vec![0.0; nx]; nin];
    for i in 0..n {
        a[i * nx + n + i] = 1.0;
        let r = (n + i) * nx;
        a[r..r + nx].copy_from_slice(&acc[i].c);
        for (m, col) in b.iter_mut().enumerate() {
            col[n + i] = acc[i].d[m];
        }
    }
    for (gi, g) in inp.groups.iter().enumerate() {
        let Some(lg) = &lags[gi] else { continue };
        for l in 0..n {
            if let Some(js) = lg.wv[l] {
                for j in 0..2 {
                    let r = js[j] * nx;
                    a[r + js[j]] = -lg.beta[j];
                    a[r + n + l] = -lg.beta[j];
                }
            }
            if let Some(js) = lg.wp[l] {
                for j in 0..2 {
                    let r = js[j] * nx;
                    a[r + js[j]] = -lg.beta[j];
                    a[r + l] = -lg.beta[j] * v;
                }
            }
        }
        for j in 0..2 {
            let r = lg.wg[j] * nx;
            a[r + lg.wg[j]] = -lg.beta_g[j];
            b[input_of[gi]][lg.wg[j]] = -lg.beta_g[j] * g.gust_gain;
        }
    }
    for (gi, g) in inp.groups.iter().enumerate() {
        let (Some(ex), Some(ew), Some(u)) = (&extras[gi], &g.extra_wash, &ud[gi]) else {
            continue;
        };
        let tau = ex.tau;
        // x'' = (12 / tau^2) (u - x - tau x' / 2) with u the undelayed signal, so u_d = u - tau x'
        a[ex.x * nx + ex.x + 1] = 1.0;
        let r = (ex.x + 1) * nx;
        for i in 0..n {
            a[r + i] += 12.0 / (tau * tau) * ew.src_q[i];
            a[r + n + i] += 12.0 / (tau * tau) * ew.src_qd[i];
        }
        a[r + ex.x] += -12.0 / (tau * tau);
        a[r + ex.x + 1] += -6.0 / tau;
        if let Some(we) = ex.we {
            for j in 0..2 {
                let r = we[j] * nx;
                for (k, c) in u.c.iter().enumerate() {
                    a[r + k] += -ex.beta[j] * c;
                }
                a[r + we[j]] += -ex.beta[j];
            }
        }
    }
    // Strip accelerations and total strip forces.
    let strip_acc = |s: &GenStrip| -> Lin {
        let mut l = lin();
        for (j, aj) in acc.iter().enumerate() {
            l.add_scaled(aj, s.shape[j]);
        }
        l
    };
    // Angular acceleration of the elastic twist of a strip.
    let strip_twist_acc = |t: &StripTorsion| -> Lin {
        let mut l = lin();
        for (j, aj) in acc.iter().enumerate() {
            l.add_scaled(aj, t.psi(j));
        }
        l
    };
    let strip_force = |gi: usize, k: usize| -> Lin {
        let g = &inp.groups[gi];
        let s = &g.strips[k];
        let mut l = lift_circ[gi][k].clone();
        if g.unsteady {
            let bk = 0.5 * s.chord_m;
            l.add_scaled(&strip_acc(s), -PI * rho * bk * bk);
        }
        if let Some(t) = &s.torsion {
            l.add_scaled(&nc_twist[gi][k], 1.0);
            if g.unsteady {
                let bk = 0.5 * s.chord_m;
                let d_mid = (0.5 - t.ea_frac) * s.chord_m;
                l.add_scaled(&strip_twist_acc(t), PI * rho * bk * bk * d_mid);
            }
        }
        for x in l.c.iter_mut() {
            *x *= s.width_m;
        }
        for x in l.d.iter_mut() {
            *x *= s.width_m;
        }
        l
    };
    let mut outputs = Vec::new();
    for o in &inp.outputs {
        let mut tot = lin();
        match &o.kind {
            GenOutKind::CoordAcc { coord, scale } => tot.add_scaled(&acc[*coord], *scale),
            GenOutKind::CoordAccSum(terms) => {
                for (coord, scale) in terms {
                    tot.add_scaled(&acc[*coord], *scale);
                }
            }
            GenOutKind::Strips {
                group,
                lift_w,
                mass_w,
            } => {
                for (k, s) in inp.groups[*group].strips.iter().enumerate() {
                    if lift_w[k] != 0.0 {
                        tot.add_scaled(&strip_force(*group, k), lift_w[k]);
                    }
                    if mass_w[k] != 0.0 && s.mass_kg != 0.0 {
                        tot.add_scaled(&strip_acc(s), -s.mass_kg * mass_w[k]);
                        if let Some(t) = &s.torsion {
                            tot.add_scaled(&strip_twist_acc(t), t.mass_moment_kgm * mass_w[k]);
                        }
                    }
                }
            }
            GenOutKind::Torsion {
                groups,
                cos_sweep,
                points,
            } => {
                let along = |coef: &[f64]| -> Lin {
                    let mut l = lin();
                    for (aj, k) in acc.iter().zip(coef) {
                        l.add_scaled(aj, *k);
                    }
                    l
                };
                for p in points {
                    tot.add_scaled(&along(&p.z), p.mass_kg * p.aft_of_ea_m * cos_sweep);
                    tot.add_scaled(&along(&p.twist), -p.twist_inertia_kgm2 * cos_sweep);
                    tot.add_scaled(&along(&p.pitch), -p.pitch_inertia_kgm2 * cos_sweep);
                }
                for &gi in groups {
                    let g = &inp.groups[gi];
                    for (k, s) in g.strips.iter().enumerate() {
                        let Some(t) = &s.torsion else { continue };
                        let c = s.chord_m;
                        let half = 0.5 * s.width_m * cos_sweep;
                        let d = |frac: f64| (frac - t.ea_frac) * c;
                        // nose-up moment of an upward force behind the axis is negative
                        let mut circ = lift_circ[gi][k].clone();
                        circ.add_scaled(&nc_rigid[gi][k], -1.0);
                        tot.add_scaled(&circ, -half * d(t.ac_frac));
                        tot.add_scaled(&nc_rigid[gi][k], -half * d(0.75));
                        tot.add_scaled(&nc_twist[gi][k], -half * d(0.75));
                        if g.unsteady {
                            let b = 0.5 * c;
                            let m_a = PI * rho * b * b;
                            let mut force = lin();
                            force.add_scaled(&strip_acc(s), -m_a);
                            force.add_scaled(&strip_twist_acc(t), m_a * d(0.5));
                            tot.add_scaled(&force, -half * d(0.5));
                            tot.add_scaled(&strip_twist_acc(t), -half * m_a * b * b / 8.0);
                        }
                        if s.mass_kg != 0.0 {
                            tot.add_scaled(&strip_acc(s), t.mass_moment_kgm * cos_sweep);
                            tot.add_scaled(&strip_twist_acc(t), -t.mass_inertia_kgm2 * cos_sweep);
                            // rigid pitch: the section rotates, and its mass is not at the quarter chord
                            // where `shape` takes the displacement
                            let lever = t.mass_moment_kgm * (t.ea_frac - 0.25) * c;
                            tot.add_scaled(
                                &along(&t.pitch),
                                -(t.mass_inertia_kgm2 + lever) * cos_sweep,
                            );
                        }
                    }
                }
            }
            GenOutKind::StripsMulti(parts) => {
                for (group, lift_w, mass_w) in parts {
                    for (k, s) in inp.groups[*group].strips.iter().enumerate() {
                        if lift_w[k] != 0.0 {
                            tot.add_scaled(&strip_force(*group, k), lift_w[k]);
                        }
                        if mass_w[k] != 0.0 && s.mass_kg != 0.0 {
                            tot.add_scaled(&strip_acc(s), -s.mass_kg * mass_w[k]);
                            if let Some(t) = &s.torsion {
                                tot.add_scaled(&strip_twist_acc(t), t.mass_moment_kgm * mass_w[k]);
                            }
                        }
                    }
                }
            }
        }
        outputs.push(Output {
            name: o.name,
            unit: o.unit,
            c: tot.c,
            d: tot.d,
        });
    }
    Model {
        n,
        nx,
        a,
        b,
        delays,
        downwash_delay_s: inp
            .groups
            .iter()
            .filter_map(|g| g.extra_wash.as_ref())
            .map(|w| w.delay_s)
            .fold(0.0, f64::max),
        outputs,
        freqs_hz: inp
            .coords
            .iter()
            .map(|c| c.freq_hz)
            .filter(|f| *f > 0.0)
            .collect(),
        slowest_lag_rate: slowest,
    }
}

/// Build the model of the symmetric wing: rigid heave plus the symmetric elastic modes.
///
/// The strips are the 40 equal-width strips of the trapezoidal planform, on both wings together; the
/// lift of a strip is quasi-steady or indicial (see [`build_general`]), the gust acts on all strips at once.
pub fn build(inp: &DynInputs) -> Model {
    build_general(&general(inp))
}

/// The coordinates, strips and outputs of [`build`].
pub(crate) fn general(inp: &DynInputs) -> GenInputs {
    let p = &inp.planform;
    let w = p.span_m / STRIPS as f64;
    let eta = p.eta();
    let chord: Vec<f64> = eta.iter().map(|&e| p.chord(e)).collect();
    let ypos: Vec<f64> = eta.iter().map(|&e| e * 0.5 * p.span_m).collect();
    // Coordinates: heave, then the pitch angle when there is one, then the elastic modes.
    let off = if inp.pitch.is_some() { 1 } else { 0 };
    let nc = 1 + off + inp.modes.len();
    // The whole-airplane lift-curve slope is spread in proportion to chord, so the strips add up to S a.
    let strips: Vec<GenStrip> = (0..STRIPS)
        .map(|k| {
            let mut shape = vec![0.0; nc];
            let mut angle = vec![0.0; nc];
            shape[0] = 1.0;
            if let Some(pt) = &inp.pitch {
                shape[1] = -pt.wing_arm_m[k];
                angle[1] = -1.0;
            }
            for (j, m) in inp.modes.iter().enumerate() {
                shape[1 + off + j] = m.phi[k];
            }
            let torsion = inp.torsion.as_ref().map(|t| {
                let mut twist = vec![0.0; nc];
                for (j, m) in inp.modes.iter().enumerate() {
                    twist[1 + off + j] = m.twist.get(k).copied().unwrap_or(0.0);
                }
                let (s1, s2) = t
                    .mass_moments
                    .as_ref()
                    .map_or((0.0, 0.0), |m| (m.0[k], m.1[k]));
                let mut rotation = vec![0.0; nc];
                if inp.pitch.is_some() {
                    rotation[1] = 1.0;
                }
                let own = t.own_inertia.as_ref().map_or(0.0, |v| v[k]);
                StripTorsion {
                    twist,
                    pitch: rotation,
                    ea_frac: t.ea_frac,
                    ac_frac: t.ac_frac,
                    mass_moment_kgm: s1,
                    mass_inertia_kgm2: s2 + own,
                }
            });
            GenStrip {
                torsion,
                width_m: w,
                chord_m: chord[k],
                shape,
                wash_shape: None,
                angle: if inp.pitch.is_some() {
                    angle
                } else {
                    Vec::new()
                },
                mass_kg: inp.wing_mass_per_strip_kg.as_ref().map_or(0.0, |m| m[k]),
            }
        })
        .collect();
    let mut coords = vec![GenCoord {
        mass: inp.mass_kg,
        freq_hz: 0.0,
        zeta: 0.0,
    }];
    if let Some(pt) = &inp.pitch {
        coords.push(GenCoord {
            mass: pt.iyy_kgm2,
            freq_hz: 0.0,
            zeta: 0.0,
        });
    }
    coords.extend(inp.modes.iter().map(|m| GenCoord {
        mass: m.generalised_mass_kg,
        freq_hz: m.frequency_hz,
        zeta: m.damping_ratio,
    }));
    let mut outputs = vec![GenOutput {
        name: "n_cg",
        unit: "g",
        kind: GenOutKind::CoordAcc {
            coord: 0,
            scale: 1.0 / G0,
        },
    }];
    // Gust penetration: the Kuessner function covers the passage of the gust across each chord and starts when
    // the leading edge meets the gust, so arrival times are those of the strips' leading edges.
    let leading_edge = |quarter_chord: &[f64]| -> Vec<f64> {
        quarter_chord
            .iter()
            .zip(&chord)
            .map(|(x, c)| x - 0.25 * c)
            .collect()
    };
    let wing_le: Option<Vec<f64>> = inp
        .strip_x_m
        .as_deref()
        .or(inp.pitch.as_ref().map(|pt| pt.wing_arm_m.as_slice()))
        .filter(|x| x.len() == STRIPS)
        .map(leading_edge);
    let first_le = wing_le
        .as_ref()
        .map(|x| x.iter().cloned().fold(f64::INFINITY, f64::min));
    // With a swept wing the strips are split into a few groups, each meeting the gust after the most forward
    // strip has met it, and each with the lag rates of its own chord.
    let pen = match (&wing_le, first_le, inp.strip_x_m.is_some() && inp.unsteady) {
        (Some(x), Some(xmin), true) => {
            let xmax = x.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            ((xmax - xmin) / inp.v_tas_ms > PENETRATION_MIN_SPREAD_S).then_some((x.clone(), xmin))
        }
        _ => None,
    };
    let ranges: Vec<std::ops::Range<usize>> = if pen.is_some() {
        let per = STRIPS / PENETRATION_GROUPS;
        (0..PENETRATION_GROUPS)
            .map(|g| g * per..(g + 1) * per)
            .collect()
    } else {
        std::iter::once(0..STRIPS).collect()
    };
    if let Some(nc_) = &inp.nacelle {
        // vertical acceleration of the nacelle centre of gravity: heave, the wing modes at its span station, and the pitch lever arm
        let k = ((nc_.eta * STRIPS as f64) as usize).min(STRIPS - 1);
        let mut terms = vec![(0, nc_.mass_kg)];
        if inp.pitch.is_some() {
            terms.push((1, -nc_.mass_kg * nc_.arm_m));
        }
        for (j, m) in inp.modes.iter().enumerate() {
            let psi = match &inp.torsion {
                Some(_) => m.twist.get(k).copied().unwrap_or(0.0),
                None => 0.0,
            };
            terms.push((
                1 + off + j,
                nc_.mass_kg * (m.phi[k] - psi * nc_.aft_of_ea_m),
            ));
        }
        outputs.push(GenOutput {
            name: "nacelle_force_z",
            unit: "N",
            kind: GenOutKind::CoordAccSum(terms),
        });
    }
    if inp.wing_mass_per_strip_kg.is_some() {
        let lift_s = vec![0.5; STRIPS];
        let mass_s = vec![1.0; STRIPS];
        let lift_b: Vec<f64> = ypos.iter().map(|y| 0.5 * y).collect();
        let mk = |lw: &[f64], mw: &[f64]| {
            GenOutKind::StripsMulti(
                ranges
                    .iter()
                    .enumerate()
                    .map(|(g, r)| (g, lw[r.clone()].to_vec(), mw[r.clone()].to_vec()))
                    .collect(),
            )
        };
        outputs.push(GenOutput {
            name: "root_shear",
            unit: "N",
            kind: mk(&lift_s, &mass_s),
        });
        outputs.push(GenOutput {
            name: "root_bending",
            unit: "N m",
            kind: mk(&lift_b, &ypos),
        });
    }
    let mut strips = strips;
    let mut groups: Vec<GenGroup> = Vec::new();
    for r in ranges.iter().rev() {
        let part: Vec<GenStrip> = strips.drain(r.start..).collect();
        let delay = pen.as_ref().map_or(0.0, |(x, xmin)| {
            (r.clone().map(|k| x[k]).sum::<f64>() / r.len() as f64 - xmin) / inp.v_tas_ms
        });
        groups.push(GenGroup {
            a_per_rad: inp.a_per_rad,
            gust_gain: 1.0,
            delay_s: delay,
            unsteady: inp.unsteady,
            strips: part,
            extra_wash: None,
        });
    }
    groups.reverse();
    let wing_groups = groups.len();
    // the torque needs the inertia of the wing, as the shear does, and its distribution in pitch
    if let Some(t) = inp
        .torsion
        .as_ref()
        .filter(|t| inp.wing_mass_per_strip_kg.is_some() && t.own_inertia.is_some())
    {
        let points = t
            .points
            .iter()
            .map(|p| {
                let k = ((p.eta * STRIPS as f64) as usize).min(STRIPS - 1);
                let (mut z, mut twist, mut pitch) = (vec![0.0; nc], vec![0.0; nc], vec![0.0; nc]);
                z[0] = 1.0;
                if inp.pitch.is_some() {
                    z[1] = -p.arm_m;
                    pitch[1] = 1.0;
                }
                for (j, m) in inp.modes.iter().enumerate() {
                    let psi = m.twist.get(k).copied().unwrap_or(0.0);
                    z[1 + off + j] = m.phi[k] - psi * p.aft_of_ea_m;
                    twist[1 + off + j] = psi;
                }
                TorquePoint {
                    mass_kg: p.mass_kg,
                    aft_of_ea_m: p.aft_of_ea_m,
                    z,
                    twist,
                    twist_inertia_kgm2: p.pitch_inertia_kgm2 + p.mass_kg * p.above_ea_m.powi(2),
                    pitch,
                    pitch_inertia_kgm2: p.pitch_inertia_kgm2,
                }
            })
            .collect();
        outputs.push(GenOutput {
            name: "root_torsion",
            unit: "N m",
            kind: GenOutKind::Torsion {
                groups: (0..wing_groups).collect(),
                cos_sweep: t.cos_sweep_ea,
                points,
            },
        });
    }
    if let Some(pt) = &inp.pitch {
        let tp = &pt.tail;
        let e = pt.downwash_gradient;
        let n = TAIL_STRIPS;
        let teta: Vec<f64> = (0..n).map(|k| (k as f64 + 0.5) / n as f64).collect();
        let tchord: Vec<f64> = teta.iter().map(|&x| tp.chord(x)).collect();
        let ty: Vec<f64> = teta.iter().map(|&x| x * 0.5 * tp.span_m).collect();
        let arm: Vec<f64> = (0..n)
            .map(|k| pt.tail_root_le_arm_m + ty[k] * pt.tail_sweep_le_rad.tan() + 0.25 * tchord[k])
            .collect();
        // Downwash lag: the downwash at the tail is the wing's wash of the time the air needed to travel between them.
        let lagged = inp.unsteady && inp.downwash_lag;
        let tstrips: Vec<GenStrip> = (0..n)
            .map(|k| {
                let mut shape = vec![0.0; nc];
                let mut wash = vec![0.0; nc];
                let mut angle = vec![0.0; nc];
                shape[0] = 1.0;
                shape[1] = -arm[k];
                if lagged {
                    // the downwash arrives later, through the extra wash of the group
                    wash[0] = 1.0;
                    angle[1] = -1.0;
                } else {
                    // the wing's downwash is quasi-steady: the tail sees (1 - e) of the heave and angle terms
                    wash[0] = 1.0 - e;
                    angle[1] = -(1.0 - e);
                }
                wash[1] = -arm[k];
                GenStrip {
                    width_m: tp.span_m / n as f64,
                    chord_m: tchord[k],
                    shape,
                    wash_shape: Some(wash),
                    angle,
                    mass_kg: 0.0,
                    torsion: None,
                }
            })
            .collect();
        // the gust reaches the tail leading edge after the wing's most forward leading edge (the reference of the
        // wing groups)
        let tail_arm = arm.iter().sum::<f64>() / n as f64;
        let tail_le = tail_arm - 0.25 * tchord.iter().sum::<f64>() / n as f64;
        let delay = (tail_le - first_le.unwrap_or(pt.wing_ac_arm_m)).max(0.0) / inp.v_tas_ms;
        // the wing's own wash from its motion at its aerodynamic centre: -z' + ac theta' + V theta
        let extra_wash = (lagged && delay > 0.0).then(|| {
            let mut src_q = vec![0.0; nc];
            let mut src_qd = vec![0.0; nc];
            src_qd[0] = -1.0;
            src_qd[1] = pt.wing_ac_arm_m;
            src_q[1] = inp.v_tas_ms;
            ExtraWash {
                gain: e,
                delay_s: (tail_arm - pt.wing_ac_arm_m).max(0.0) / inp.v_tas_ms,
                src_q,
                src_qd,
            }
        });
        groups.push(GenGroup {
            a_per_rad: pt.tail_a_per_rad,
            gust_gain: 1.0 - e,
            delay_s: if inp.unsteady { delay } else { 0.0 },
            unsteady: inp.unsteady,
            strips: tstrips,
            extra_wash,
        });
        if let Some(b) = &pt.body {
            let mut shape = vec![0.0; nc];
            let mut angle = vec![0.0; nc];
            shape[0] = 1.0;
            shape[1] = -b.arm_m;
            angle[1] = -1.0;
            groups.push(GenGroup {
                a_per_rad: b.slope_per_rad,
                gust_gain: 1.0,
                delay_s: 0.0,
                unsteady: false,
                strips: vec![GenStrip {
                    width_m: 1.0,
                    chord_m: b.area_m2,
                    shape,
                    wash_shape: None,
                    angle,
                    mass_kg: 0.0,
                    torsion: None,
                }],
                extra_wash: None,
            });
        }
        outputs.push(GenOutput {
            name: "pitch_accel",
            unit: "rad/s2",
            kind: GenOutKind::CoordAcc {
                coord: 1,
                scale: 1.0,
            },
        });
        outputs.push(GenOutput {
            name: "tail_load",
            unit: "N",
            kind: GenOutKind::Strips {
                group: wing_groups,
                lift_w: vec![1.0; n],
                mass_w: vec![0.0; n],
            },
        });
        outputs.push(GenOutput {
            name: "tail_bending",
            unit: "N m",
            kind: GenOutKind::Strips {
                group: wing_groups,
                lift_w: ty.iter().map(|y| 0.5 * y).collect(),
                mass_w: vec![0.0; n],
            },
        });
    }
    GenInputs {
        rho_kgm3: inp.rho_kgm3,
        v_tas_ms: inp.v_tas_ms,
        coords,
        groups,
        outputs,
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
    for k in 1..=24 {
        term = matmul(&term, &ms, d);
        for x in term.iter_mut() {
            *x /= k as f64;
        }
        for (r, t) in result.iter_mut().zip(term.iter()) {
            *r += t;
        }
        // The terms shrink at least geometrically once k exceeds the scaled norm (<= 0.5).
        if k >= 3 && term.iter().all(|t| t.abs() < 1e-17) {
            break;
        }
    }
    for _ in 0..s {
        result = matmul(&result, &result, d);
    }
    result
}

/// Growth rate (1/s) above that of the rigid airplane at which a flexible model counts as unstable.
pub const UNSTABLE_GROWTH: f64 = 2e-3;

/// True when the free motion of `flexible` grows faster than that of the same airplane without the modes:
/// torsional divergence, flutter or a coupled instability brought in by the elastic modes.
pub fn unstable(flexible: &Model, rigid: &Model) -> bool {
    let g = flexible.growth_rate();
    // the rigid airplane is only worked out when it matters
    g > UNSTABLE_GROWTH && g > rigid.growth_rate().max(0.0) + UNSTABLE_GROWTH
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

/// Time step and end time (s) that [`respond`] uses for the gust of gradient `h_ft`: the gust, the
/// longest delay of a gust input and then a ringing allowance.
pub fn time_grid(model: &Model, v_tas_ms: f64, h_ft: f64) -> (f64, f64) {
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
    let mut ring = if f_lo.is_finite() {
        (3.0 / f_lo).max(6.0 * t_gust)
    } else {
        6.0 * t_gust
    };
    if model.slowest_lag_rate > 0.0 {
        ring = ring.max(5.0 / model.slowest_lag_rate);
    }
    (dt, t_gust + model.max_delay() + ring)
}

/// Response of the model to the gust of gradient `h_ft`. `uds_ms` is the design velocity in m/s
/// (true airspeed). Time stepping covers the gust, the longest delay of a gust input and then a
/// ringing allowance.
pub fn respond(model: &Model, uds_ms: f64, v_tas_ms: f64, h_ft: f64) -> Peaks {
    crate::cancel::checkpoint();
    let (dt, t_end) = time_grid(model, v_tas_ms, h_ft);
    let no = model.outputs.len();
    let mut mx = vec![f64::MIN; no];
    let mut mn = vec![f64::MAX; no];
    simulate(model, uds_ms, v_tas_ms, h_ft, dt, t_end, |_, y| {
        for o in 0..no {
            mx[o] = mx[o].max(y[o]);
            mn[o] = mn[o].min(y[o]);
        }
    });
    Peaks { max: mx, min: mn }
}

/// Time histories of every output on a given grid: `y[o][k]` at `t = (k + 1) dt`, `k` up to `ceil(t_end / dt)`
/// steps of `t_end / steps`. Returns the actual step. Two models run with the same `(dt, t_end)` share their time axis.
pub fn respond_history(
    model: &Model,
    uds_ms: f64,
    v_tas_ms: f64,
    h_ft: f64,
    grid: (f64, f64),
) -> (f64, Vec<Vec<f64>>) {
    crate::cancel::checkpoint();
    let no = model.outputs.len();
    let mut y = vec![Vec::new(); no];
    let dt = simulate(model, uds_ms, v_tas_ms, h_ft, grid.0, grid.1, |_, v| {
        for o in 0..no {
            y[o].push(v[o]);
        }
    });
    (dt, y)
}

/// Step the model through the gust; `sink(k, outputs)` is called after every step. Returns the step used.
fn simulate(
    model: &Model,
    uds_ms: f64,
    v_tas_ms: f64,
    h_ft: f64,
    dt: f64,
    t_end: f64,
    mut sink: impl FnMut(usize, &[f64]),
) -> f64 {
    let h = ft_to_m(h_ft);
    let steps = ((t_end / dt).ceil() as usize).clamp(1, 200_000);
    let dt = t_end / steps as f64;
    let nx = model.nx();
    let nin = model.b.len();
    let d = nx + 2 * nin;
    // Augmented system [x; u_m, r_m ...] with u_m' = r_m (constant over the step).
    let mut m = vec![0.0; d * d];
    for i in 0..nx {
        for j in 0..nx {
            m[i * d + j] = model.a[i * nx + j] * dt;
        }
        for (k, col) in model.b.iter().enumerate() {
            m[i * d + nx + 2 * k] = col[i] * dt;
        }
    }
    for k in 0..nin {
        m[(nx + 2 * k) * d + nx + 2 * k + 1] = dt;
    }
    let e = expm(&m, d);
    let no = model.outputs.len();
    let mut x = vec![0.0; nx];
    let mut u1 = vec![0.0; nin];
    let mut y = vec![0.0; no];
    for k in 0..steps {
        let t0 = k as f64 * dt;
        let mut xn = vec![0.0; nx];
        for (m_in, delay) in model.delays.iter().enumerate() {
            let u0 = gust_u(uds_ms, v_tas_ms, h, t0 - delay);
            u1[m_in] = gust_u(uds_ms, v_tas_ms, h, t0 + dt - delay);
            let r = (u1[m_in] - u0) / dt;
            for i in 0..nx {
                xn[i] += e[i * d + nx + 2 * m_in] * u0 + e[i * d + nx + 2 * m_in + 1] * r;
            }
        }
        for i in 0..nx {
            let mut s = 0.0;
            for j in 0..nx {
                s += e[i * d + j] * x[j];
            }
            xn[i] += s;
        }
        x = xn;
        for (o, out) in model.outputs.iter().enumerate() {
            y[o] = out.c.iter().zip(x.iter()).map(|(c, x)| c * x).sum::<f64>()
                + out.d.iter().zip(u1.iter()).map(|(d, u)| d * u).sum::<f64>();
        }
        sink(k, &y);
    }
    dt
}

/// Squared magnitude of the frequency response of every output to a sinusoidal gust of angular
/// frequency `omega` (rad/s): `|c (i omega I - A)^-1 b + d|^2`. The complex system is solved as a
/// real one of twice the size with partial pivoting.
pub fn gain_squared(model: &Model, omega: f64) -> Vec<f64> {
    response(model, omega)
        .into_iter()
        .map(|(re, im)| re * re + im * im)
        .collect()
}

/// Complex frequency response `(re, im)` of every output to a unit sinusoidal gust of angular
/// frequency `omega` (rad/s): `c (i omega I - A)^-1 b + d`, a delayed input `m` entering with
/// `exp(-i omega tau_m)`.
pub fn response(model: &Model, omega: f64) -> Vec<(f64, f64)> {
    crate::cancel::checkpoint();
    let nx = model.nx();
    let d = 2 * nx;
    // [[-A, -w I], [w I, -A]] [xr; xi] = [rr; ri]
    let mut m = vec![0.0; d * d];
    let mut rhs = vec![0.0; d];
    for i in 0..nx {
        for j in 0..nx {
            m[i * d + j] = -model.a[i * nx + j];
            m[(nx + i) * d + nx + j] = -model.a[i * nx + j];
        }
        m[i * d + nx + i] = -omega;
        m[(nx + i) * d + i] = omega;
        for (col, tau) in model.b.iter().zip(model.delays.iter()) {
            rhs[i] += col[i] * (omega * tau).cos();
            rhs[nx + i] -= col[i] * (omega * tau).sin();
        }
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
            let (mut fr, mut fi) = (0.0, 0.0);
            for (dm, tau) in o.d.iter().zip(model.delays.iter()) {
                fr += dm * (omega * tau).cos();
                fi -= dm * (omega * tau).sin();
            }
            let re: f64 =
                o.c.iter()
                    .zip(x[..nx].iter())
                    .map(|(c, x)| c * x)
                    .sum::<f64>()
                    + fr;
            let im: f64 =
                o.c.iter()
                    .zip(x[nx..].iter())
                    .map(|(c, x)| c * x)
                    .sum::<f64>()
                    + fi;
            (re, im)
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
    /// Time-correlated loads (AC 25.341-1 para 6.3.2.3): every output of the model, by name, at the instant
    /// this quantity reaches its largest magnitude in the up-gust response at `h_ft` (the down gust is the mirror
    /// image: change every sign).
    pub correlated: Vec<(&'static str, f64)>,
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
                correlated: Vec::new(),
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
    let mut out: Vec<ChannelResult> = best.into_iter().flatten().collect();
    for r in out.iter_mut() {
        let o = model.outputs.iter().position(|x| x.name == r.name).unwrap();
        let u_tas = ft_to_m(r.uds_fps) / sigma.sqrt();
        let y = respond_at_peak(model, u_tas, v_tas_ms, r.h_ft, o, r.max >= -r.min);
        r.correlated = model
            .outputs
            .iter()
            .zip(y)
            .map(|(m, v)| (m.name, v))
            .collect();
    }
    out
}

/// Every output of `model` at the instant output `o` reaches its largest (`up`) or smallest value in the response
/// to the 1-cosine gust of gradient `h_ft`.
pub fn respond_at_peak(
    model: &Model,
    uds_ms: f64,
    v_tas_ms: f64,
    h_ft: f64,
    o: usize,
    up: bool,
) -> Vec<f64> {
    crate::cancel::checkpoint();
    let (dt, t_end) = time_grid(model, v_tas_ms, h_ft);
    let mut best = f64::NEG_INFINITY;
    let mut at: Vec<f64> = vec![0.0; model.outputs.len()];
    simulate(model, uds_ms, v_tas_ms, h_ft, dt, t_end, |_, y| {
        let v = if up { y[o] } else { -y[o] };
        if v > best {
            best = v;
            at.copy_from_slice(y);
        }
    });
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b} (tol {tol})");
    }

    fn base(modes: Vec<ModeData>, with_mass: bool) -> DynInputs {
        DynInputs {
            pitch: None,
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
            unsteady: false,
            strip_x_m: None,
            downwash_lag: false,
            nacelle: None,
            torsion: None,
        }
    }

    fn mode(f_hz: f64, m: f64, phi: Vec<f64>) -> ModeData {
        ModeData {
            name: "m".into(),
            frequency_hz: f_hz,
            damping_ratio: 0.02,
            generalised_mass_kg: m,
            phi,
            twist: Vec::new(),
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
    fn correlated_loads_are_the_outputs_at_the_instant_of_each_peak() {
        let phi: Vec<f64> = (0..STRIPS)
            .map(|k| (k as f64 / STRIPS as f64).powi(2) - 0.33)
            .collect();
        let model = build(&base(vec![mode(3.5, 900.0, phi)], true));
        let res = tune(&model, 150.0, 56.0, 0.8, 1.0, crate::gust25::uds_fps);
        for r in &res {
            assert_eq!(r.correlated.len(), model.outputs.len());
            // the quantity itself, in the correlated set, is its own peak
            let own = r.correlated.iter().find(|c| c.0 == r.name).unwrap().1;
            assert!(
                (own - if r.max >= -r.min { r.max } else { r.min }).abs() <= 1e-9 * r.peak(),
                "{}: {own}",
                r.name
            );
            // no other quantity in the set exceeds its own peak
            for (n, v) in &r.correlated {
                let other = res.iter().find(|x| x.name == *n).unwrap();
                assert!(v.abs() <= other.peak() * (1.0 + 1e-6) + 1e-9, "{n}");
            }
        }
    }

    #[test]
    fn nacelle_force_is_the_engine_mass_times_heave_and_mode_acceleration_at_its_station() {
        let phi: Vec<f64> = (0..STRIPS)
            .map(|k| (k as f64 / STRIPS as f64).powi(2) - 0.33)
            .collect();
        let mut inp = base(vec![mode(3.5, 900.0, phi.clone())], true);
        inp.nacelle = Some(Nacelle {
            mass_kg: 2000.0,
            eta: 0.4,
            arm_m: 0.0,
            aft_of_ea_m: 0.0,
        });
        let model = build(&inp);
        // the same model, with the mode acceleration read out through a second output of coordinate sums
        let i = model
            .outputs
            .iter()
            .position(|o| o.name == "nacelle_force_z")
            .unwrap();
        let pk = respond(&model, 9.0, 150.0, 140.0);
        assert!(pk.max[i] > 0.0 && pk.min[i] < 0.0);
        // a stiff mode follows the rigid response: m a_cg at the engine
        let mut stiff = base(vec![mode(500.0, 900.0, phi)], true);
        stiff.nacelle = inp.nacelle.clone();
        let ms = build(&stiff);
        let ps = respond(&ms, 9.0, 150.0, 140.0);
        let (ic, ir) = (
            ms.outputs.iter().position(|o| o.name == "n_cg").unwrap(),
            ms.outputs
                .iter()
                .position(|o| o.name == "nacelle_force_z")
                .unwrap(),
        );
        close(ps.max[ir], 2000.0 * G0 * ps.max[ic], 0.02 * ps.max[ir]);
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

    fn unsteady(mut inp: DynInputs) -> DynInputs {
        inp.unsteady = true;
        inp
    }

    #[test]
    fn penetration_delay_along_the_span_is_off_for_a_straight_wing_and_lowers_a_short_gust_peak_when_swept(
    ) {
        let mut straight = unsteady(base(Vec::new(), true));
        straight.strip_x_m = Some(vec![3.0; STRIPS]);
        let plain = unsteady(base(Vec::new(), true));
        let (ms, mp) = (build(&straight), build(&plain));
        assert_eq!(ms.delays, vec![0.0]);
        let (h, uds) = (30.0, 9.0);
        let v = plain.v_tas_ms;
        assert_eq!(respond(&ms, uds, v, h).max, respond(&mp, uds, v, h).max);
        // a 35 degree swept-back wing: the tip meets the gust about half a span times tan(sweep) / V later
        let mut swept = plain.clone();
        let half = 0.5 * swept.planform.span_m;
        let x: Vec<f64> = swept
            .planform
            .eta()
            .iter()
            .map(|e| e * half * 35.0f64.to_radians().tan())
            .collect();
        let spread = (x[STRIPS - 1] - x[0]) / v;
        swept.strip_x_m = Some(x);
        let md = build(&swept);
        assert_eq!(md.delays.len(), PENETRATION_GROUPS + 1); // input 0 is the undelayed reference
        assert!(md.max_delay() > 0.0 && md.max_delay() < spread);
        let (a, b) = (
            respond(&mp, uds, v, h).max[0],
            respond(&md, uds, v, h).max[0],
        );
        assert!(b < a, "delay should lower a 30 ft gust peak: {b} vs {a}");
        // the root shear stays of the same order: the lift is not lost, only spread in time
        let (sa, sb) = (
            respond(&mp, uds, v, h).max[1],
            respond(&md, uds, v, h).max[1],
        );
        assert!(sb < sa && sb > 0.5 * sa, "{sb} vs {sa}");
    }

    #[test]
    fn gust_arrival_is_measured_at_the_leading_edges() {
        // straight quarter-chord line on a tapered wing: the tip leading edge is aft of the root one
        let mut inp = unsteady(base(Vec::new(), true));
        inp.planform.taper = 0.25;
        inp.strip_x_m = Some(vec![10.0; STRIPS]);
        let v = inp.v_tas_ms;
        let chord: Vec<f64> = inp
            .planform
            .eta()
            .iter()
            .map(|&e| inp.planform.chord(e))
            .collect();
        let le: Vec<f64> = chord.iter().map(|c| 10.0 - 0.25 * c).collect();
        let spread = (le[STRIPS - 1] - le[0]) / v;
        assert!(spread > PENETRATION_MIN_SPREAD_S, "{spread}");
        let m = build(&inp);
        assert_eq!(m.delays.len(), PENETRATION_GROUPS + 1);
        let per = STRIPS / PENETRATION_GROUPS;
        let last: f64 = le[STRIPS - per..].iter().sum::<f64>() / per as f64;
        assert!((m.max_delay() - (last - le[0]) / v).abs() < 1e-12);
    }

    #[test]
    fn tail_delay_runs_from_the_wing_leading_edge_to_the_tail_leading_edge() {
        let inp = pitch_inputs(12.0, false);
        let pt = inp.pitch.clone().unwrap();
        let v = inp.v_tas_ms;
        let wing_le = pt
            .wing_arm_m
            .iter()
            .zip(inp.planform.eta())
            .map(|(x, e)| x - 0.25 * inp.planform.chord(e))
            .fold(f64::INFINITY, f64::min);
        let n = TAIL_STRIPS as f64;
        let tail_le = (0..TAIL_STRIPS)
            .map(|k| {
                let e = (k as f64 + 0.5) / n;
                pt.tail_root_le_arm_m + e * 0.5 * pt.tail.span_m * pt.tail_sweep_le_rad.tan()
            })
            .sum::<f64>()
            / n;
        let m = build(&inp);
        assert!((m.max_delay() - (tail_le - wing_le) / v).abs() < 1e-12);
    }

    #[test]
    fn unsteady_rigid_model_agrees_with_a_direct_rk4_of_the_indicial_equations() {
        // Independent check: heave with the Jones lags written out by hand (uniform chord, so the
        // semi mean aerodynamic chord is c/2 for every strip).
        let inp = unsteady(base(Vec::new(), false));
        let model = build(&inp);
        let (h_ft, uds) = (60.0, 9.0);
        let v = inp.v_tas_ms;
        let pk = respond(&model, uds, v, h_ft);
        let h_m = ft_to_m(h_ft);
        let (s_area, span) = (inp.planform.area_m2, inp.planform.span_m);
        let b = 0.5 * s_area / span;
        let kappa = 0.5 * inp.rho_kgm3 * v * inp.a_per_rad;
        let m_eff = inp.mass_kg + PI * inp.rho_kgm3 * b * b * span;
        let beta = |eps: f64| eps * v / b;
        // x = [w, wW1, wW2, wg1, wg2]
        let f = |t: f64, x: [f64; 5]| -> [f64; 5] {
            let u = gust_u(uds, v, h_m, t);
            let force = kappa
                * s_area
                * (-(0.5 * x[3] + 0.5 * x[4]) - 0.5 * x[0] + 0.165 * x[1] + 0.335 * x[2]);
            [
                force / m_eff,
                -beta(0.0455) * (x[1] + x[0]),
                -beta(0.3) * (x[2] + x[0]),
                -beta(0.13) * (x[3] + u),
                -beta(1.0) * (x[4] + u),
            ]
        };
        let t_end = 2.0 * h_m / v + 3.0;
        let n = 60_000;
        let dt = t_end / n as f64;
        let (mut x, mut best) = ([0.0; 5], 0.0f64);
        for i in 0..n {
            let t = i as f64 * dt;
            let k1 = f(t, x);
            let xs = |k: &[f64; 5], h: f64| {
                let mut y = x;
                for j in 0..5 {
                    y[j] += h * k[j];
                }
                y
            };
            let k2 = f(t + dt / 2.0, xs(&k1, dt / 2.0));
            let k3 = f(t + dt / 2.0, xs(&k2, dt / 2.0));
            let k4 = f(t + dt, xs(&k3, dt));
            for j in 0..5 {
                x[j] += dt / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
            }
            best = best.max(f(t + dt, x)[0] / G0);
        }
        close(pk.max[0], best, 2e-3 * best);
    }

    #[test]
    fn unsteady_gain_tends_to_the_quasi_steady_gain_at_low_frequency() {
        let qs = build(&base(Vec::new(), true));
        let us = build(&unsteady(base(Vec::new(), true)));
        for o in 0..3 {
            let (a, b) = (gain_squared(&qs, 1e-4)[o], gain_squared(&us, 1e-4)[o]);
            close(b, a, 1e-3 * a);
        }
    }

    #[test]
    fn kuessner_lag_lowers_the_short_gradient_response_and_not_the_long_one() {
        let qs = build(&base(Vec::new(), false));
        let us = build(&unsteady(base(Vec::new(), false)));
        let u30 = ft_to_m(crate::gust25::uds_fps(56.0, 1.0, 30.0));
        let u350 = ft_to_m(crate::gust25::uds_fps(56.0, 1.0, 350.0));
        let (a30, b30) = (
            respond(&qs, u30, 150.0, 30.0),
            respond(&us, u30, 150.0, 30.0),
        );
        let (a350, b350) = (
            respond(&qs, u350, 150.0, 350.0),
            respond(&us, u350, 150.0, 350.0),
        );
        // Short gust (chords of 4.5 m, gradient 9 m): the lift builds up late, so the peak is much lower.
        assert!(
            b30.max[0] < 0.8 * a30.max[0],
            "{} {}",
            b30.max[0],
            a30.max[0]
        );
        // Long gust (107 m): within a few percent of quasi-steady.
        close(b350.max[0], a350.max[0], 0.08 * a350.max[0]);
    }

    #[test]
    fn shape_interpolation_is_linear_and_flat_beyond_the_table() {
        let s = shape_at_strips(&[0.1, 0.5, 1.0], &[0.0, 2.0, 2.0]);
        close(s[0], 0.0, 1e-12); // eta 0.0125 < 0.1
        let k = STRIPS / 4; // eta 0.2625: 0.0 + (0.1625/0.4) * 2.0
        close(s[k], 0.8125, 1e-12);
        close(s[STRIPS - 1], 2.0, 1e-12);
    }

    #[test]
    fn motion_outputs_are_the_coordinate_accelerations_and_rates() {
        // The pitch acceleration and rate built from the state equations: the rate is the running
        // integral of the acceleration, and the heave acceleration is the load factor times g.
        let mut model = build(&pitch_inputs(11.0, true));
        let n_cg = model.outputs[0].clone();
        model.outputs = vec![
            n_cg,
            model.motion_output("heave", "m/s2", &[(0, 1.0)], &[]),
            model.motion_output("pitch_acc", "rad/s2", &[(1, 1.0)], &[]),
            model.motion_output("pitch_rate", "rad/s", &[], &[(1, 1.0)]),
        ];
        let (dt, y) = respond_history(&model, 9.0, 150.0, 100.0, (0.001, 3.0));
        let mut sum = 0.0;
        let mut top = 0.0_f64;
        for k in 1..y[0].len() {
            close(y[1][k], G0 * y[0][k], 1e-9 * G0);
            sum += 0.5 * (y[2][k] + y[2][k - 1]) * dt;
            top = top.max(y[3][k].abs());
            close(y[3][k], sum, 1e-4);
        }
        assert!(top > 1e-3, "{top}");
    }

    #[test]
    fn heave_pitch_and_tail_agree_with_a_direct_rk4_of_the_strip_forces() {
        // Independent check (quasi-steady, so the gust is everywhere at once): heave and pitch of the rigid
        // airplane, rectangular wing 1 m ahead of the CG, rectangular tail 11 m behind it with 35 % downwash (statically stable).
        let (a_w_arm, a_t_arm, e) = (-1.0, 11.0, 0.35);
        let (iyy, a_tail) = (600_000.0, 5.0);
        let tail = Planform {
            area_m2: 20.0,
            span_m: 10.0,
            taper: 1.0,
        };
        let mut inp = base(Vec::new(), false);
        let c_t = tail.area_m2 / tail.span_m;
        inp.pitch = Some(PitchTail {
            iyy_kgm2: iyy,
            wing_arm_m: vec![a_w_arm; STRIPS],
            wing_ac_arm_m: a_w_arm,
            tail: tail.clone(),
            tail_root_le_arm_m: a_t_arm - 0.25 * c_t,
            tail_sweep_le_rad: 0.0,
            tail_a_per_rad: a_tail,
            downwash_gradient: e,
            body: None,
        });
        let model = build(&inp);
        let (h_ft, uds, v) = (70.0, 9.0, inp.v_tas_ms);
        let pk = respond(&model, uds, v, h_ft);
        let h = ft_to_m(h_ft);
        let rho = inp.rho_kgm3;
        let kw = 0.5 * rho * v * inp.a_per_rad * inp.planform.area_m2;
        let kt = 0.5 * rho * v * a_tail * tail.area_m2;
        let f = |t: f64, x: [f64; 4]| -> ([f64; 4], [f64; 3]) {
            let u = gust_u(uds, v, h, t);
            let fw = kw * (u - x[2] + a_w_arm * x[3] + v * x[1]);
            let ft = kt * ((1.0 - e) * (u - x[2] + v * x[1]) + a_t_arm * x[3]);
            let az = (fw + ft) / inp.mass_kg;
            let ath = (fw * (-a_w_arm) + ft * (-a_t_arm)) / iyy;
            ([x[2], x[3], az, ath], [az / G0, ath, ft])
        };
        let t_end = 2.0 * h / v + 12.0;
        let n = 100_000;
        let dt = t_end / n as f64;
        let mut x = [0.0; 4];
        let (mut bmax, mut bmin) = ([f64::MIN; 3], [f64::MAX; 3]);
        for i in 0..n {
            let t = i as f64 * dt;
            let k1 = f(t, x).0;
            let xs = |k: &[f64; 4], s: f64| {
                let mut y = x;
                for j in 0..4 {
                    y[j] += s * k[j];
                }
                y
            };
            let k2 = f(t + dt / 2.0, xs(&k1, dt / 2.0)).0;
            let k3 = f(t + dt / 2.0, xs(&k2, dt / 2.0)).0;
            let k4 = f(t + dt, xs(&k3, dt)).0;
            for j in 0..4 {
                x[j] += dt / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
            }
            let o = f(t + dt, x).1;
            for j in 0..3 {
                bmax[j] = bmax[j].max(o[j]);
                bmin[j] = bmin[j].min(o[j]);
            }
        }
        let idx = |name: &str| model.outputs.iter().position(|o| o.name == name).unwrap();
        for (j, name) in ["n_cg", "pitch_accel", "tail_load"].iter().enumerate() {
            let scale = bmax[j].abs().max(bmin[j].abs());
            close(pk.max[idx(name)], bmax[j], 4e-3 * scale);
            close(pk.min[idx(name)], bmin[j], 4e-3 * scale);
        }
        // and the pitch and tail change the heave response (the test is not degenerate)
        let heave_only = respond(&build(&base(Vec::new(), false)), uds, v, h_ft).max[0];
        assert!((pk.max[0] - heave_only).abs() > 1e-3 * heave_only);
    }

    fn pitch_inputs(tail_arm: f64, lag: bool) -> DynInputs {
        let tail = Planform {
            area_m2: 20.0,
            span_m: 10.0,
            taper: 1.0,
        };
        let mut inp = base(Vec::new(), false);
        inp.unsteady = true;
        inp.downwash_lag = lag;
        let c_t = tail.area_m2 / tail.span_m;
        inp.pitch = Some(PitchTail {
            iyy_kgm2: 600_000.0,
            wing_arm_m: vec![-1.0; STRIPS],
            wing_ac_arm_m: -1.0,
            tail,
            tail_root_le_arm_m: tail_arm - 0.25 * c_t,
            tail_sweep_le_rad: 0.0,
            tail_a_per_rad: 5.0,
            downwash_gradient: 0.35,
            body: None,
        });
        inp
    }

    #[test]
    fn downwash_lag_vanishes_for_a_tail_next_to_the_wing_and_matters_for_a_distant_one() {
        let peaks = |arm: f64, lag: bool| {
            let inp = pitch_inputs(arm, lag);
            let m = build(&inp);
            let pk = respond(&m, 9.0, inp.v_tas_ms, 70.0);
            let i = |n: &str| m.outputs.iter().position(|o| o.name == n).unwrap();
            (pk.max[i("pitch_accel")], pk.max[i("tail_load")])
        };
        // 0.3 m behind the wing's aerodynamic centre at 150 m/s: 2 ms of lag, no visible difference
        let (a0, t0) = peaks(-0.7, false);
        let (a1, t1) = peaks(-0.7, true);
        close(a1, a0, 0.03 * a0.abs());
        close(t1, t0, 0.03 * t0.abs());
        // 12 m behind: 80 ms of lag changes the pitch response clearly, and stays finite and sane
        let (b0, _) = peaks(11.0, false);
        let (b1, tl) = peaks(11.0, true);
        assert!(b1.is_finite() && tl.is_finite() && tl > 0.0);
        assert!((b1 - b0).abs() > 0.01 * b0.abs(), "{b1} {b0}");
    }

    #[test]
    fn downwash_lag_adds_its_states_only_when_asked() {
        let n_on = build(&pitch_inputs(11.0, true)).nx;
        let n_off = build(&pitch_inputs(11.0, false)).nx;
        // two Pade states and two Wagner lag states of the delayed wash
        assert_eq!(n_on, n_off + 4);
    }

    #[test]
    fn fuselage_normal_force_agrees_with_a_direct_rk4_and_changes_the_response() {
        // As the heave, pitch and tail check (quasi-steady) with a fuselage normal force 3 m ahead of the CG.
        let (a_w_arm, a_t_arm, a_b_arm, e) = (-1.0, 11.0, -3.0, 0.35);
        let (iyy, a_tail, cn_b) = (600_000.0, 5.0, 1.2);
        let tail = Planform {
            area_m2: 20.0,
            span_m: 10.0,
            taper: 1.0,
        };
        let mk = |with_body: bool| {
            let mut inp = base(Vec::new(), false);
            let c_t = tail.area_m2 / tail.span_m;
            inp.pitch = Some(PitchTail {
                iyy_kgm2: iyy,
                wing_arm_m: vec![a_w_arm; STRIPS],
                wing_ac_arm_m: a_w_arm,
                tail: tail.clone(),
                tail_root_le_arm_m: a_t_arm - 0.25 * c_t,
                tail_sweep_le_rad: 0.0,
                tail_a_per_rad: a_tail,
                downwash_gradient: e,
                body: with_body.then_some(BodyForce {
                    slope_per_rad: cn_b,
                    area_m2: inp.planform.area_m2,
                    arm_m: a_b_arm,
                }),
            });
            inp
        };
        let inp = mk(true);
        let model = build(&inp);
        let (h_ft, uds, v) = (70.0, 9.0, inp.v_tas_ms);
        let pk = respond(&model, uds, v, h_ft);
        let h = ft_to_m(h_ft);
        let rho = inp.rho_kgm3;
        let s_w = inp.planform.area_m2;
        let kw = 0.5 * rho * v * inp.a_per_rad * s_w;
        let kt = 0.5 * rho * v * a_tail * tail.area_m2;
        let kb = 0.5 * rho * v * cn_b * s_w;
        let f = |t: f64, x: [f64; 4]| -> ([f64; 4], [f64; 2]) {
            let u = gust_u(uds, v, h, t);
            let fw = kw * (u - x[2] + a_w_arm * x[3] + v * x[1]);
            let ft = kt * ((1.0 - e) * (u - x[2] + v * x[1]) + a_t_arm * x[3]);
            let fb = kb * (u - x[2] + a_b_arm * x[3] + v * x[1]);
            let az = (fw + ft + fb) / inp.mass_kg;
            let ath = (-a_w_arm * fw - a_t_arm * ft - a_b_arm * fb) / iyy;
            ([x[2], x[3], az, ath], [az / G0, ath])
        };
        let t_end = 2.0 * h / v + 12.0;
        let n = 100_000;
        let dt = t_end / n as f64;
        let mut x = [0.0; 4];
        let (mut bmax, mut bmin) = ([f64::MIN; 2], [f64::MAX; 2]);
        for i in 0..n {
            let t = i as f64 * dt;
            let k1 = f(t, x).0;
            let xs = |k: &[f64; 4], sc: f64| {
                let mut y = x;
                for j in 0..4 {
                    y[j] += sc * k[j];
                }
                y
            };
            let k2 = f(t + dt / 2.0, xs(&k1, dt / 2.0)).0;
            let k3 = f(t + dt / 2.0, xs(&k2, dt / 2.0)).0;
            let k4 = f(t + dt, xs(&k3, dt)).0;
            for j in 0..4 {
                x[j] += dt / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
            }
            let o = f(t + dt, x).1;
            for j in 0..2 {
                bmax[j] = bmax[j].max(o[j]);
                bmin[j] = bmin[j].min(o[j]);
            }
        }
        let idx = |name: &str| model.outputs.iter().position(|o| o.name == name).unwrap();
        for (j, name) in ["n_cg", "pitch_accel"].iter().enumerate() {
            let scale = bmax[j].abs().max(bmin[j].abs());
            close(pk.max[idx(name)], bmax[j], 4e-3 * scale);
            close(pk.min[idx(name)], bmin[j], 4e-3 * scale);
        }
        // the body changes the load factor and the pitch response
        let without = respond(&build(&mk(false)), uds, v, h_ft);
        let i = idx("n_cg");
        assert!((pk.max[i] - without.max[i]).abs() > 1e-3 * without.max[i]);
        let ip = idx("pitch_accel");
        assert!((pk.max[ip] - without.max[ip]).abs() > 1e-3 * without.max[ip].abs());
    }
}
