//! Wing spanwise loads and root shear, bending moment and torque for each V-n case.
//!
//! Method (all of it standard and reported with the result):
//! * Quasi-static symmetric flight at the load factor and speed of each V-n point, plus VC at n max
//!   (14 CFR 23.321, 23.331(a)). Pitch acceleration is not modelled.
//! * Compressibility, thrust balance and aeroelastic redistribution from the designer's data, see
//!   [`crate::flight_effects`]; without the data the airplane is rigid, incompressible and thrust-free.
//! * Horizontal-tail (or canard) balancing load from moment equilibrium about the CG, taking the
//!   tail lift at the quarter chord of its mean aerodynamic chord and the wing section moment
//!   about the quarter chord (23.331(a): "appropriate balancing horizontal tail load").
//! * Wing lift distribution: Schrenk's approximation (mean of the chord-proportional and the
//!   elliptic distribution, O. Schrenk, NACA TM 948, 1940), or with `aero.span_loading =
//!   "weissinger"` lifting-surface theory with sweep and twist ([`crate::span_load`]), or a
//!   user-supplied sectional distribution (`aero.sectional`, for example from AVL or StokesFOAM)
//!   scaled to the lift. No flap, and no twist with Schrenk.
//! * Dihedral is ignored: loads are resolved along the vertical body axis.
//! * Inertia relief from every mass item that the wing carries, at n g. Items at the centreline
//!   without a `spanwise` entry are carried by the fuselage and do not relieve the wing.
//!
//! Axes: x aft, y right, z up. Loads are the resultant of everything outboard of a station,
//! about the elastic axis at that station. Shear is positive up; bending moment `Mx` is positive
//! when the outboard loading is upward (tip up); `My` is positive nose-up. For a swept elastic
//! axis `bending` and `torsion` resolve the moment along and across it.

use crate::atmosphere::RHO0;
use crate::contract::{Contract, Issue, Severity, SpanLoading, Surface, SurfaceKind};
use crate::loading::{conditions, Condition};
use crate::span_load::{self, SpanLoad};
use crate::units::G0;
use crate::vn::VnResult;
use std::f64::consts::PI;

const N: usize = 200;
/// Quarter-chord sweep (degrees) above which the wing loads warn that Schrenk's approximation
/// under-predicts the root bending moment (see `docs/src/validation/wing_aero.md`).
const SCHRENK_SWEEP_LIMIT_DEG: f64 = 15.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Resultant {
    /// Shear, N, positive up.
    pub shear_n: f64,
    /// Moment about the x axis, N m, positive tip-up loading.
    pub mx_nm: f64,
    /// Moment about the y axis, N m, positive nose-up.
    pub my_nm: f64,
    /// Bending about the axis across the elastic axis in the horizontal plane, N m.
    pub bending_nm: f64,
    /// Torsion about the elastic axis, N m, positive nose-up.
    pub torsion_nm: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Component {
    pub name: String,
    pub root: Resultant,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WingCase {
    pub label: String,
    pub condition: String,
    pub point: String,
    pub clause: String,
    pub v_eas_ms: f64,
    pub n: f64,
    pub mass_kg: f64,
    /// Mach number, when `[compressibility]` is given.
    pub mach: Option<f64>,
    /// Pressure altitude of the case, m (0 for a manoeuvre point without compressibility data).
    pub altitude_m: f64,
    /// Total thrust of the case, N (0 or maximum continuous thrust, with the 25.321(d) balance).
    pub thrust_n: f64,
    /// Nose-up moment that the fuselage carries from thrust, drag and body loads, N m.
    pub fuselage_couple_nm: f64,
    /// Nose-up fuselage pitching moment of `aero.body_cm0` and `body_dcm_dcl` in the balance, N m (0 without).
    pub body_moment_nm: f64,
    /// Streamwise incidence change at the tip by deflection, degrees (0 without `[wing_stiffness]`).
    pub tip_incidence_change_deg: f64,
    /// Balancing tail load (N, up), 0 when the contract has no tail or canard.
    pub tail_load_n: f64,
    pub wing_lift_n: f64,
    /// Limit loads at the wing root station (right wing).
    pub root: Resultant,
    /// Limit loads at the left wing root: equal to `root` unless point masses differ between the sides.
    pub root_left: Resultant,
    /// Root contribution of each aerodynamic and inertia component (sums to `root`).
    pub components: Vec<Component>,
    /// The same for the left wing (sums to `root_left`): equal to `components` unless point masses differ between the sides.
    pub components_left: Vec<Component>,
    /// Limit loads at every station, from root to tip (right wing).
    pub stations: Vec<Resultant>,
    /// The same on the left wing: equal to `stations` unless point masses differ between the sides.
    pub stations_left: Vec<Resultant>,
}

impl WingCase {
    /// The station loads to size the structure with, with their labels: the right wing, and the left
    /// wing when it differs.
    pub fn sides(&self) -> impl Iterator<Item = (String, &[Resultant])> {
        let left = (self.stations_left != self.stations).then(|| {
            (
                format!("{} (left wing)", self.label),
                self.stations_left.as_slice(),
            )
        });
        std::iter::once((self.label.clone(), self.stations.as_slice())).chain(left)
    }

    /// The root components of each entry of [`Self::sides`], in the same order.
    pub fn side_components(&self) -> impl Iterator<Item = &[Component]> {
        std::iter::once(self.components.as_slice())
            .chain(std::iter::once(self.components_left.as_slice()))
            .take(self.sides().count())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Extreme {
    pub quantity: String,
    pub value: f64,
    pub case: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WingLoads {
    pub surface: String,
    pub ultimate_factor: f64,
    /// Span position of each station (m from the centreline) and fraction of semi-span.
    pub y_m: Vec<f64>,
    pub eta: Vec<f64>,
    /// Chordwise (x) and vertical (z) position of the elastic axis at each station, m, in the
    /// contract frame. The stick of nodes that the finite-element export builds lies on it.
    pub x_ea_m: Vec<f64>,
    pub z_ea_m: f64,
    pub cases: Vec<WingCase>,
    /// Extreme root loads over all cases, limit.
    pub extremes: Vec<Extreme>,
    /// Per-station maximum and minimum over all cases: shear, Mx, My, bending, torsion.
    pub envelope_max: Vec<Resultant>,
    pub envelope_min: Vec<Resultant>,
    pub cm_ac: f64,
    pub cm_ac_basis: String,
    /// The wing lift is spread by Weissinger's method (`aero.span_loading`, without sectional data).
    pub weissinger: bool,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn issue(sev: Severity, path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: sev,
        path: path.to_string(),
        message: msg.into(),
        action: act.into(),
    }
}

/// Thin-airfoil estimate of the quarter-chord pitching moment of a NACA 4-digit section,
/// `cm = (pi/4)(A2 - A1)` with the Fourier coefficients of the camber-line slope.
pub fn naca4_cm_ac(name: &str) -> Option<f64> {
    let digits: String = name
        .to_uppercase()
        .replace("NACA", "")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if digits.len() != 4 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let m = digits[0..1].parse::<f64>().ok()? / 100.0;
    let p = digits[1..2].parse::<f64>().ok()? / 10.0;
    if m == 0.0 || p == 0.0 {
        return Some(0.0);
    }
    let n = 4000;
    let (mut a1, mut a2) = (0.0, 0.0);
    for i in 0..n {
        let th = (i as f64 + 0.5) * PI / n as f64;
        let x = (1.0 - th.cos()) / 2.0;
        let slope = if x < p {
            2.0 * m / (p * p) * (p - x)
        } else {
            2.0 * m / ((1.0 - p) * (1.0 - p)) * (p - x)
        };
        a1 += slope * th.cos();
        a2 += slope * (2.0 * th).cos();
    }
    let k = 2.0 / PI * PI / n as f64;
    Some(PI / 4.0 * (a2 * k - a1 * k))
}

/// x of the elastic axis of a lifting surface at spanwise station `y` (absolute value used), with the
/// wing default of 0.40 chord when `elastic_axis_frac` is not given.
pub fn elastic_axis_x(s: &crate::contract::Surface, y: f64) -> f64 {
    let p = Planform::new(s, 0.40);
    p.x_le(y.abs()) + p.ea * p.chord(y.abs())
}

fn user_distribution<'a>(
    c: &'a Contract,
    wing: &crate::contract::Surface,
) -> Option<&'a crate::contract::SectionalDistribution> {
    c.aero
        .as_ref()
        .and_then(|a| a.sectional.iter().find(|d| d.surface == wing.name))
}

/// Whether the wing lift is spread by Weissinger's method: asked for, and no sectional data.
pub(crate) fn uses_weissinger(c: &Contract, wing: &crate::contract::Surface) -> bool {
    c.aero.as_ref().and_then(|a| a.span_loading) == Some(SpanLoading::Weissinger)
        && user_distribution(c, wing).is_none()
}

/// Quarter-chord sweep of a straight-tapered surface, radians.
fn quarter_chord_sweep_rad(s: &crate::contract::Surface) -> f64 {
    let aspect = s.span_m * s.span_m / s.area_m2;
    (s.sweep_le_deg.to_radians().tan() - (1.0 - s.taper) / (aspect * (1.0 + s.taper))).atan()
}

fn weissinger_load(wing: &crate::contract::Surface, mach: f64) -> std::rc::Rc<SpanLoad> {
    span_load::weissinger(&span_load::Input {
        aspect_ratio: wing.span_m * wing.span_m / wing.area_m2,
        taper: wing.taper,
        sweep_qc_rad: quarter_chord_sweep_rad(wing),
        tip_twist_rad: wing.tip_twist_deg.unwrap_or(0.0).to_radians(),
        mach,
        section_slope_ratio: 1.0,
    })
}

/// Span stations of the wing-load integration: `eta = sin(theta)` clusters them near the tip, where
/// the elliptic loading is steep.
pub(crate) fn eta_nodes() -> Vec<f64> {
    (0..=N)
        .map(|k| (PI / 2.0 * k as f64 / N as f64).sin())
        .collect()
}

/// The span integral of a density on the nodes `y` (one semi-span).
fn span_integral(y: &[f64], f: &[f64]) -> f64 {
    (0..N)
        .map(|k| 0.5 * (f[k] + f[k + 1]) * (y[k + 1] - y[k]))
        .sum()
}

/// The zero-lift (basic) load of the wing's twist, Weissinger's method only.
pub(crate) struct TwistLoad {
    /// Lift per unit span and unit dynamic pressure at [`eta_nodes`], m; no net lift.
    pub(crate) density: Vec<f64>,
    /// Its nose-up couple, both wings, as a moment coefficient on the wing area and MAC.
    pub(crate) cm: f64,
}

/// `None` without twist or without Weissinger's method. `ac_frac` is the chord fraction at which the
/// section lift acts.
pub(crate) fn twist_load(
    c: &Contract,
    wing: &crate::contract::Surface,
    mach: f64,
    ac_frac: f64,
) -> Option<TwistLoad> {
    if !uses_weissinger(c, wing) || wing.tip_twist_deg.unwrap_or(0.0) == 0.0 {
        return None;
    }
    let pf = Planform::new(wing, 0.40);
    let load = weissinger_load(wing, mach);
    let eta = eta_nodes();
    let y: Vec<f64> = eta.iter().map(|e| e * pf.s).collect();
    let mean_chord = pf.area / (2.0 * pf.s);
    let mut density: Vec<f64> = eta.iter().map(|&e| mean_chord * load.basic(e)).collect();
    // No net lift on these stations exactly: what the interpolation leaves goes as the additional load.
    let additional: Vec<f64> = eta.iter().map(|&e| load.additional(e)).collect();
    let k = span_integral(&y, &density) / span_integral(&y, &additional);
    for (d, a) in density.iter_mut().zip(&additional) {
        *d -= k * a;
    }
    let moment: Vec<f64> = y
        .iter()
        .zip(&density)
        .map(|(&yy, d)| d * (pf.x_le(yy) + ac_frac * pf.chord(yy)))
        .collect();
    // Lift aft of the axis is nose-down; both wings.
    let cm = -2.0 * span_integral(&y, &moment) / (pf.area * pf.mac);
    Some(TwistLoad { density, cm })
}

/// Spanwise lift density of one semi-span at the stations `y` (m), not yet normalised: the supplied
/// sectional distribution of `aero.sectional`, else Weissinger's additional load at `mach` when asked
/// for, else Schrenk's mean of chord and ellipse.
pub(crate) fn lift_density(
    c: &Contract,
    wing: &crate::contract::Surface,
    pf: &Planform,
    y: &[f64],
    mach: f64,
) -> Vec<f64> {
    let user = user_distribution(c, wing);
    if uses_weissinger(c, wing) {
        let load = weissinger_load(wing, mach);
        return y
            .iter()
            .map(|&yy| load.additional(yy / pf.s) / pf.s)
            .collect();
    }
    y.iter()
        .map(|&yy| {
            let e = yy / pf.s;
            match user {
                Some(d) => {
                    let mut v = d.cl_c_over_cref[d.cl_c_over_cref.len() - 1];
                    for w in 0..d.eta.len().saturating_sub(1) {
                        if e <= d.eta[w + 1] {
                            let t = (e - d.eta[w]) / (d.eta[w + 1] - d.eta[w]);
                            v = d.cl_c_over_cref[w]
                                + t * (d.cl_c_over_cref[w + 1] - d.cl_c_over_cref[w]);
                            break;
                        }
                    }
                    v
                }
                None => {
                    let trap = pf.chord(yy) / (pf.area / 2.0);
                    let ell = 4.0 / (PI * pf.s) * (1.0 - e * e).max(0.0).sqrt();
                    0.5 * (trap + ell)
                }
            }
        })
        .collect()
}

/// Planform of one semi-span (trapezoidal, with sweep and dihedral).
pub(crate) struct Planform {
    pub(crate) s: f64,
    cr: f64,
    lambda: f64,
    tan_le: f64,
    pub(crate) root: [f64; 3],
    pub(crate) ea: f64,
    mac: f64,
    y_mac: f64,
    area: f64,
}

impl Planform {
    pub(crate) fn new(s: &crate::contract::Surface, ea_default: f64) -> Planform {
        let lambda = s.taper;
        let cr = 2.0 * s.area_m2 / (s.span_m * (1.0 + lambda));
        Planform {
            s: s.span_m / 2.0,
            cr,
            lambda,
            tan_le: s.sweep_le_deg.to_radians().tan(),
            root: s.root_le_m,
            ea: s.elastic_axis_frac.unwrap_or(ea_default),
            mac: 2.0 / 3.0 * cr * (1.0 + lambda + lambda * lambda) / (1.0 + lambda),
            y_mac: s.span_m / 6.0 * (1.0 + 2.0 * lambda) / (1.0 + lambda),
            area: s.area_m2,
        }
    }
    pub(crate) fn chord(&self, y: f64) -> f64 {
        self.cr * (1.0 - (1.0 - self.lambda) * y / self.s)
    }
    pub(crate) fn x_le(&self, y: f64) -> f64 {
        self.root[0] + y * self.tan_le
    }
    fn x_ac_mac(&self) -> f64 {
        self.x_le(self.y_mac) + 0.25 * self.mac
    }
}

/// Cumulative integrals from the tip inward at each node: of f, f*y, f*x, and of a moment density.
#[derive(Clone)]
struct Cum {
    f: Vec<f64>,
    fy: Vec<f64>,
    fx: Vec<f64>,
    m: Vec<f64>,
}

impl Cum {
    fn zero() -> Cum {
        Cum {
            f: vec![0.0; N + 1],
            fy: vec![0.0; N + 1],
            fx: vec![0.0; N + 1],
            m: vec![0.0; N + 1],
        }
    }
    /// Distributed force density `f` (N/m, up) acting at chordwise positions `x`, and an optional
    /// distributed moment density `m` (N m/m, nose-up), sampled at the nodes `y`.
    fn from_density(y: &[f64], f: &[f64], x: &[f64], m: &[f64]) -> Cum {
        let mut c = Cum::zero();
        for k in (0..N).rev() {
            let dy = y[k + 1] - y[k];
            let tr = |a: f64, b: f64| 0.5 * (a + b) * dy;
            c.f[k] = c.f[k + 1] + tr(f[k], f[k + 1]);
            c.fy[k] = c.fy[k + 1] + tr(f[k] * y[k], f[k + 1] * y[k + 1]);
            c.fx[k] = c.fx[k + 1] + tr(f[k] * x[k], f[k + 1] * x[k + 1]);
            c.m[k] = c.m[k + 1] + tr(m[k], m[k + 1]);
        }
        c
    }
    /// A point couple `m` (N m, nose-up) at `yp`.
    fn from_couple(y: &[f64], m: f64, yp: f64) -> Cum {
        let mut c = Cum::zero();
        for (k, _) in y.iter().enumerate().filter(|(_, &yk)| yk < yp) {
            c.m[k] = m;
        }
        c
    }
    /// A point force `f` (N, up) at (x, y): contributes to every station inboard of y.
    fn from_point(y: &[f64], f: f64, xp: f64, yp: f64) -> Cum {
        let mut c = Cum::zero();
        for (k, _) in y.iter().enumerate().filter(|(_, &yk)| yk < yp) {
            c.f[k] = f;
            c.fy[k] = f * yp;
            c.fx[k] = f * xp;
        }
        c
    }
    fn scaled(&self, k: f64) -> Cum {
        let s = |v: &Vec<f64>| v.iter().map(|a| a * k).collect();
        Cum {
            f: s(&self.f),
            fy: s(&self.fy),
            fx: s(&self.fx),
            m: s(&self.m),
        }
    }
    fn add(&mut self, o: &Cum) {
        for k in 0..=N {
            self.f[k] += o.f[k];
            self.fy[k] += o.fy[k];
            self.fx[k] += o.fx[k];
            self.m[k] += o.m[k];
        }
    }
}

struct Frame<'a> {
    y: &'a [f64],
    x_ea: Vec<f64>,
    tx: f64,
    ty: f64,
}

impl Frame<'_> {
    fn resultant(&self, c: &Cum, k: usize) -> Resultant {
        let v = c.f[k];
        let mx = c.fy[k] - self.y[k] * v;
        let my = -(c.fx[k] - self.x_ea[k] * v) + c.m[k];
        Resultant {
            shear_n: v,
            mx_nm: mx,
            my_nm: my,
            bending_nm: mx * self.ty - my * self.tx,
            torsion_nm: mx * self.tx + my * self.ty,
        }
    }
}

/// Where the wing lift acts in the pitch balance, with the section aerodynamic centre at the chord
/// fraction `ac_frac`. Weissinger's method: the centroid of its additional load, which is what the
/// wing loads apply, so that the free body closes (NACA Report 921 takes the aerodynamic centre
/// there). Otherwise the planform's point on the mean aerodynamic chord.
fn wing_ac_x(c: &Contract, wing: &Surface, pf: &Planform, mach: f64, ac_frac: f64) -> f64 {
    if !uses_weissinger(c, wing) {
        return pf.x_ac_mac() + (ac_frac - 0.25) * pf.mac;
    }
    let y: Vec<f64> = eta_nodes().iter().map(|e| e * pf.s).collect();
    let lift = lift_density(c, wing, pf, &y, mach);
    let moment: Vec<f64> = y
        .iter()
        .zip(&lift)
        .map(|(&yy, l)| l * (pf.x_le(yy) + ac_frac * pf.chord(yy)))
        .collect();
    span_integral(&y, &moment) / span_integral(&y, &lift)
}

/// Streamwise position of the wing aerodynamic centre (low speed) and of the horizontal tail's (or
/// canard's) mean aerodynamic chord quarter point, the points `balancing_tail_load` uses.
pub(crate) fn wing_tail_ac_x(c: &Contract) -> Option<(f64, f64)> {
    let wing = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing)?;
    let tail = c
        .surfaces
        .iter()
        .find(|s| matches!(s.kind, SurfaceKind::Htail | SurfaceKind::Canard))?;
    let pf = Planform::new(wing, 0.40);
    Some((
        wing_ac_x(c, wing, &pf, 0.0, 0.25) - body_moment(c).map_or(0.0, |b| b.1 * pf.mac),
        Planform::new(tail, 0.4).x_ac_mac(),
    ))
}

/// The fuselage pitching moment of `aero.body_cm0` and `aero.body_dcm_dcl`: `(cm0, dcm_dcl)`.
pub(crate) fn body_moment(c: &Contract) -> Option<(f64, f64)> {
    let a = c.aero.as_ref()?;
    Some((a.body_cm0?, a.body_dcm_dcl?))
}

/// Balancing tail load (N, up) that holds pitch equilibrium about the CG at load factor `n` and
/// speed `v_eas_ms` with no pitching acceleration (14 CFR 23.421): the same moment balance that
/// `compute` uses for each governing V-n point. `cm_ac` is the wing section moment; the fuselage moment of
/// `aero.body_cm0` and `aero.body_dcm_dcl` is added when given. `None` when there is no wing or tail.
pub fn balancing_tail_load(
    c: &Contract,
    cm_ac: f64,
    cg_x_m: f64,
    mass_kg: f64,
    n: f64,
    v_eas_ms: f64,
) -> Option<f64> {
    let cm0 = body_moment(c).map_or(0.0, |b| b.0);
    wing_body_tail_load(c, cm_ac + cm0, cg_x_m, mass_kg, n, v_eas_ms)
}

/// [`balancing_tail_load`] for a zero-lift moment coefficient that is already the wing-body value
/// (`aero.cm_ac_flaps`): `aero.body_cm0` is not added again; `aero.body_dcm_dcl` still is.
pub(crate) fn wing_body_tail_load(
    c: &Contract,
    cm_ac: f64,
    cg_x_m: f64,
    mass_kg: f64,
    n: f64,
    v_eas_ms: f64,
) -> Option<f64> {
    let wing = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing)?;
    let tail = c
        .surfaces
        .iter()
        .find(|s| matches!(s.kind, SurfaceKind::Htail | SurfaceKind::Canard))?;
    let pf = Planform::new(wing, 0.40);
    let xt = Planform::new(tail, 0.4).x_ac_mac();
    let q = 0.5 * RHO0 * v_eas_ms * v_eas_ms;
    // A twisted wing's basic load is a couple; taken at the sea-level Mach number of the speed.
    let mach = crate::flight_effects::slope_mach(c, v_eas_ms, 0.0).unwrap_or(0.0);
    let cm = cm_ac + twist_load(c, wing, mach, 0.25).map_or(0.0, |t| t.cm);
    let m0 = cm * q * pf.area * pf.mac;
    // The fuselage moment that grows with the wing-body lift moves the aerodynamic centre forward.
    let x_ac = wing_ac_x(c, wing, &pf, mach, 0.25) - body_moment(c).map_or(0.0, |b| b.1 * pf.mac);
    let dw = x_ac - cg_x_m;
    Some((m0 - dw * n * mass_kg * G0) / (xt - x_ac))
}

/// What the pitch balance takes for the fuselage, said wherever a balancing tail load is listed
/// (`docs/src/validation/tail_loads.md`).
pub fn body_moment_note(c: &Contract) -> String {
    match body_moment(c) {
        Some((cm0, k)) => format!("Fuselage pitching moment in the pitch balance, from your aero.body_cm0 {cm0} and aero.body_dcm_dcl {k}: Cm = body_cm0 + body_dcm_dcl CL about the wing aerodynamic centre, on the wing area and mean aerodynamic chord, CL of the wing-body lift (n W less the tail load), the same at every Mach number. surfaces.wing.cm_ac (and compressibility.cm_ac and ac_frac, and cm_c4 in aero.sectional) must be wing-alone values: a wing-body value there counts the fuselage twice. The increments that a rule or specification formula adds to the balancing load (gust, checked and unchecked manoeuvre) have no fuselage term."),
        None => {
            let normal_force = c.longitudinal.as_ref().is_some_and(|l| l.fuselage_normal_force_slope_per_rad.is_some());
            format!("The fuselage (and nacelle) pitching moment is NOT included in the balancing tail load, only the wing cm_ac{}. A body moves the wing-body aerodynamic centre forward: if it is dx ahead of the wing's, the up tail load at load factor n is low by about n W dx / l (l between the wing and tail aerodynamic centres). In flight this has been most of the manoeuvre tail load. Give aero.body_cm0 and aero.body_dcm_dcl from tail-off wind-tunnel or CFD data to include it.", if normal_force { " (your longitudinal.fuselage_normal_force_slope_per_rad is used only in the gust dynamics and, when engine thrust is balanced, in the wing load cases)" } else { "" })
        }
    }
}

/// Distance from the wing aerodynamic centre to the tail aerodynamic centre used by
/// [`balancing_tail_load`] (m, positive for an aft tail).
pub(crate) fn balancing_arm_m(c: &Contract) -> Option<f64> {
    let wing = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing)?;
    let tail = c
        .surfaces
        .iter()
        .find(|s| matches!(s.kind, SurfaceKind::Htail | SurfaceKind::Canard))?;
    let pf = Planform::new(wing, 0.40);
    let body = body_moment(c).map_or(0.0, |b| b.1 * pf.mac);
    Some(Planform::new(tail, 0.4).x_ac_mac() - wing_ac_x(c, wing, &pf, 0.0, 0.25) + body)
}

/// The positive manoeuvre point at VC, on the stall line where that limits it.
fn vc_maneuver_point(
    c: &Contract,
    vn: &VnResult,
    d: &crate::vn::VnDiagram,
) -> Option<crate::vn::VnPoint> {
    let vc = c.speeds.vc_eas_ms;
    if !(vn.n_pos > 0.0 && d.vs1_eas_ms > 0.0) || d.points.is_empty() {
        return None;
    }
    let n = vn.n_pos.min((vc / d.vs1_eas_ms).powi(2));
    Some(crate::vn::VnPoint {
        label: "C-man".into(),
        kind: crate::vn::PointKind::Maneuver,
        v_eas_ms: vc,
        n,
        clause: match vn.part {
            "25" => "25.321(c), 25.333(b)".into(),
            // no regulation here: the point has the source of the manoeuvre limit (point A)
            "user" => d.points.iter().find(|p| p.label == "A")?.clause.clone(),
            _ => "23.333(a)-(b)".into(),
        },
        description: "Limit manoeuvring load factor at VC".into(),
        governs: false,
        altitude_m: 0.0,
    })
}

/// Compute wing loads for every point of every V-n diagram and the manoeuvre point at VC.
pub fn compute(c: &Contract, vn: &VnResult) -> Result<WingLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, vn, 0.0, c))
}

/// [`compute`] for a contract whose `aero.sectional` already holds a lift shape with a twist load in
/// it: `twist_cm` is that load's couple ([`TwistLoad::cm`]), which the balancing tail load holds.
/// The aerodynamic centre of the balance stays that of `clean`: the shape's `cm_ac` is about it.
pub(crate) fn compute_shaped(
    c: &Contract,
    vn: &VnResult,
    twist_cm: f64,
    clean: &Contract,
) -> Result<WingLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, vn, twist_cm, clean))
}

fn compute_rules(
    c: &Contract,
    vn: &VnResult,
    shape_cm: f64,
    clean: &Contract,
) -> Result<WingLoads, Vec<Issue>> {
    if !(c.aircraft.cert_basis.is_part23() || c.aircraft.cert_basis.is_part25())
        && vn.part != "user"
    {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "wing loads need V-n cases: far23, far25 or user-defined limits",
            "Use cert_basis = \"far23\", \"cs23\", \"far25\" or \"cs25\", or give --n-pos and --n-neg or --mil-class with cert_basis = \"none\".",
        )]);
    }
    let wing = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .ok_or_else(|| {
            vec![issue(
                Severity::Error,
                "surfaces",
                "no wing",
                "Add the wing to [[surfaces]].",
            )]
        })?;
    let mut issues = Vec::new();
    if c.aircraft.cert_basis.is_part25() {
        issues.push(issue(
            Severity::Warning,
            "aircraft.cert_basis",
            "gust cases (B, C, D points) come from a preliminary rigid estimate, not 25.341",
            "Treat gust-case wing loads as preliminary until the dynamic gust analysis is done.",
        ));
    }
    if wing.elastic_axis_frac.is_none() {
        issues.push(issue(
            Severity::Warning,
            "surfaces.wing.elastic_axis_frac",
            "missing; 0.40 chord assumed (estimated)",
            "Give the elastic axis position from the wing box layout.",
        ));
    }
    let (cm_ac, cm_basis) = match (wing.cm_ac, wing.airfoil.as_deref().and_then(naca4_cm_ac)) {
        (Some(v), _) => (v, "given"),
        (None, Some(v)) => {
            issues.push(issue(
                Severity::Warning,
                "surfaces.wing.cm_ac",
                format!("estimated {v:.3} from the NACA 4-digit name by thin-airfoil theory"),
                "Give cm_ac from wind-tunnel or XFOIL data; thin-airfoil theory over-predicts by about 10%.",
            ));
            (v, "estimated")
        }
        (None, None) => {
            issues.push(issue(
                Severity::Warning,
                "surfaces.wing.cm_ac",
                "missing and the airfoil is not a NACA 4-digit name; zero assumed",
                "Give cm_ac; torque is unconservative without the section moment if it is nose-down.",
            ));
            (0.0, "assumed zero")
        }
    };
    let pf = Planform::new(wing, 0.40);
    let tail = c
        .surfaces
        .iter()
        .find(|s| matches!(s.kind, SurfaceKind::Htail | SurfaceKind::Canard));
    let x_ac_tail = tail.map(|t| Planform::new(t, 0.4).x_ac_mac());
    if tail.is_none() {
        issues.push(issue(
            Severity::Warning,
            "surfaces",
            "no horizontal tail or canard; the wing is assumed to carry the whole load and the trim moment is ignored",
            "Add the balancing surface to include the tail load of 23.331(a).",
        ));
    }

    let weissinger = uses_weissinger(c, wing);
    if !weissinger && user_distribution(c, wing).is_none() {
        if wing.tip_twist_deg.unwrap_or(0.0) != 0.0 {
            issues.push(issue(
                Severity::Warning,
                "surfaces.wing.tip_twist_deg",
                "Schrenk's approximation ignores twist: the given tip twist is not in these loads",
                "Set aero.span_loading = \"weissinger\" to include it.",
            ));
        }
        let sweep_qc = quarter_chord_sweep_rad(wing).to_degrees();
        if sweep_qc > SCHRENK_SWEEP_LIMIT_DEG {
            issues.push(issue(
                Severity::Warning,
                "surfaces.wing.sweep_le_deg",
                format!(
                    "Schrenk's approximation ignores sweep: at {sweep_qc:.0} degrees quarter-chord sweep lifting-surface theory (NACA Report 921) moves the lift outboard, and the root bending moment from the airload is low by a few percent (about 4 to 5 % at 25 to 35 degrees)"
                ),
                "Give aero.sectional from a vortex-lattice or panel method.",
            ));
        }
    }

    let eta = eta_nodes();
    let y: Vec<f64> = eta.iter().map(|e| e * pf.s).collect();
    let chord: Vec<f64> = y.iter().map(|&yy| pf.chord(yy)).collect();
    let x_le: Vec<f64> = y.iter().map(|&yy| pf.x_le(yy)).collect();
    let x_ea: Vec<f64> = (0..=N).map(|k| x_le[k] + pf.ea * chord[k]).collect();
    let x_qc: Vec<f64> = (0..=N).map(|k| x_le[k] + 0.25 * chord[k]).collect();
    let slope = (x_ea[N] - x_ea[0]) / (y[N] - y[0]);
    let norm = (1.0 + slope * slope).sqrt();
    let fr = Frame {
        y: &y,
        x_ea: x_ea.clone(),
        tx: slope / norm,
        ty: 1.0 / norm,
    };

    // Unit lift density (per newton of semi-span lift).
    if let Some(d) = user_distribution(c, wing) {
        issues.push(issue(
            Severity::Warning,
            "aero.sectional",
            format!(
                "using the supplied distribution from '{}' instead of {}",
                d.source,
                match c.aero.as_ref().and_then(|a| a.span_loading) {
                    Some(SpanLoading::Weissinger) => "Weissinger",
                    _ => "Schrenk",
                }
            ),
            "Check it was computed for the wing alone or with the right interference.",
        ));
    }
    let user = user_distribution(c, wing);
    let unit_at = |mach: f64| -> Vec<f64> {
        let mut v = lift_density(c, wing, &pf, &y, mach);
        let area_under = span_integral(&y, &v);
        for x in v.iter_mut() {
            *x /= area_under;
        }
        v
    };
    let low_speed_density = unit_at(0.0);
    let zeros = vec![0.0; N + 1];
    let cm_density_unit: Vec<f64> = chord.iter().map(|ch| ch * ch).collect();
    let pitch_unit = Cum::from_density(&y, &zeros, &x_qc, &cm_density_unit);

    // Inertia components, per unit of (n g): force is -m g n.
    let mut inertia: Vec<(usize, String, Cum)> = Vec::new();
    // Off-centre point masses on the left wing (mirrored onto the same stations), for the left root.
    let mut inertia_left: Vec<(usize, String, Cum)> = Vec::new();
    let mut asym = (0.0, 0.0);
    for (i, it) in c.mass.items.iter().enumerate() {
        if let Some(sw) = &it.spanwise {
            if sw.surface != wing.name {
                continue;
            }
            let (y0, y1) = (sw.eta_start * pf.s, sw.eta_end * pf.s);
            let yc = 0.5 * (y0 + y1);
            let frac = (it.position_m[0] - pf.x_le(yc)) / pf.chord(yc);
            let dens: Vec<f64> = (0..=N)
                .map(|k| {
                    if y[k] >= y0 && y[k] <= y1 {
                        chord[k]
                    } else {
                        0.0
                    }
                })
                .collect();
            let tot: f64 = (0..N)
                .map(|k| 0.5 * (dens[k] + dens[k + 1]) * (y[k + 1] - y[k]))
                .sum();
            let tot = if tot > 0.0 {
                tot
            } else {
                issues.push(issue(
                    Severity::Error,
                    &format!("mass.items[{i}].spanwise"),
                    "range holds no stations",
                    "Widen the span fraction range.",
                ));
                continue;
            };
            let f: Vec<f64> = dens
                .iter()
                .map(|d| -0.5 * it.mass_kg * G0 * d / tot)
                .collect();
            let mut xs: Vec<f64> = (0..=N).map(|k| x_le[k] + frac * chord[k]).collect();
            // Taper and sweep put the mean of that line away from the item's x: move it there, so
            // the distributed mass keeps the centre of gravity the pitch balance takes.
            let fx: Vec<f64> = f.iter().zip(&xs).map(|(f, x)| f * x).collect();
            // an item of 0 kg (a placeholder) has no centre to move; 0/0 would make every sum NaN
            let total = span_integral(&y, &f);
            let shift = if total == 0.0 {
                0.0
            } else {
                it.position_m[0] - span_integral(&y, &fx) / total
            };
            xs.iter_mut().for_each(|x| *x += shift);
            inertia.push((i, it.name.clone(), Cum::from_density(&y, &f, &xs, &zeros)));
        } else if it.position_m[1].abs() > 1e-9 && it.position_m[1].abs() <= pf.s {
            if it.position_m[1] > 0.0 {
                asym.0 += it.mass_kg;
                inertia.push((
                    i,
                    it.name.clone(),
                    Cum::from_point(&y, -it.mass_kg * G0, it.position_m[0], it.position_m[1]),
                ));
            } else {
                asym.1 += it.mass_kg;
                inertia_left.push((
                    i,
                    it.name.clone(),
                    Cum::from_point(&y, -it.mass_kg * G0, it.position_m[0], -it.position_m[1]),
                ));
            }
        }
    }
    let mut sides = [Cum::zero(), Cum::zero()];
    for (i, _, cum) in &inertia {
        if c.mass.items[*i].spanwise.is_none() {
            sides[0].add(cum);
        }
    }
    for (_, _, cum) in &inertia_left {
        sides[1].add(cum);
    }
    let differ = |a: &[f64], b: &[f64]| a.iter().zip(b).any(|(a, b)| (a - b).abs() > 1e-6);
    let asymmetric = differ(&sides[0].f, &sides[1].f)
        || differ(&sides[0].fy, &sides[1].fy)
        || differ(&sides[0].fx, &sides[1].fx);
    if (asym.0 - asym.1).abs() > 0.01 * asym.0.max(asym.1).max(1.0) {
        issues.push(issue(
            Severity::Warning,
            "mass.items",
            "point masses on the right and left wing differ; `root` is the right wing and `root_left` the left, with the net rolling moment at the root reported",
            "Aerodynamic loads are symmetric, so the mass difference shows up as an unbalanced rolling moment that the fuselage reacts by inertia; check the asymmetric case against the requirement. The critical loads, `alder box` and `alder fea` take the worse wing; `alder roll`, `highlift` and `fuel` list the right wing only.",
        ));
    }

    if c.structural_reserve_fuel.is_some() {
        issues.push(issue(
            Severity::Warning,
            "structural_reserve_fuel",
            "the zero-fuel-in-the-wing cases of 23.343(c)(1) / 25.343(b)(1) are not part of these wing loads",
            "Run `alder fuel` and cover its cases too.",
        ));
    }

    let conds: Vec<Condition> = conditions(c);
    let ult = crate::contract::factor_of_safety(c);
    let mut cases = Vec::new();
    let balanced = crate::flight_effects::thrust_balance(c);
    let area_m2: f64 = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .map(|s| s.area_m2)
        .sum();
    let mut highest_mach: Option<f64> = None;
    let mut diverged: Option<String> = None;
    for (d, cond) in vn.diagrams.iter().zip(conds.iter()) {
        // Every point of the diagram, not only the governing corners, and the manoeuvre point at VC:
        // a part may be critical inside the envelope (23.333(a), 25.321(c), 25.333(a)).
        let mut points = d.points.clone();
        if let Some(p) = vc_maneuver_point(c, vn, d) {
            points.push(p);
        }
        let air = crate::flight_effects::Airplane {
            c,
            part: vn.part,
            n_pos: vn.n_pos,
            wing_area_m2: area_m2,
            cbar_m: area_m2 / wing.span_m,
            mass_kg: cond.mass_kg,
            cm_ac,
        };
        let thrusts: &[bool] = if balanced { &[false, true] } else { &[false] };
        for p in &air.points(&points) {
            highest_mach = p
                .mach
                .map(|m| highest_mach.map_or(m, |h| h.max(m)))
                .or(highest_mach);
            let q = 0.5 * RHO0 * p.v_eas_ms * p.v_eas_ms;
            let weight = p.n * cond.mass_kg * G0;
            // Only Weissinger's load shape changes with Mach number.
            let mach = p.mach.unwrap_or(0.0);
            let unit_density = if weissinger {
                unit_at(mach)
            } else {
                low_speed_density.clone()
            };
            let twist = twist_load(c, wing, mach, p.ac_frac);
            let twist_cm = shape_cm + twist.as_ref().map_or(0.0, |t| t.cm);
            let m0 = (p.cm_ac + twist_cm) * q * pf.area * pf.mac;
            // The wing lift acts at the aerodynamic centre of each section.
            let x_lift: Vec<f64> = (0..=N).map(|k| x_le[k] + p.ac_frac * chord[k]).collect();
            let x_ac = wing_ac_x(clean, wing, &pf, mach, p.ac_frac);
            let lift_unit = Cum::from_density(&y, &unit_density, &x_lift, &zeros);
            let pitch = pitch_unit.scaled(p.cm_ac * q);
            let basic = twist.map(|t| {
                let f: Vec<f64> = t.density.iter().map(|d| d * q).collect();
                Cum::from_density(&y, &f, &x_lift, &zeros)
            });
            for &thrust_on in thrusts {
                let lg = crate::flight_effects::longitudinal(
                    c,
                    cond.cg_m,
                    cond.mass_kg,
                    p.n,
                    p.v_eas_ms,
                    thrust_on,
                    pf.root[2],
                    x_ac,
                );
                // Fuselage moment `body_m0 + body_dx L_wb`: a couple and a forward shift of the point the
                // wing-body lift acts at. Ignored, like the trim moment, without a balancing surface.
                let (body_m0, body_dx) = body_moment(c)
                    .filter(|_| x_ac_tail.is_some())
                    .map_or((0.0, 0.0), |(cm0, k)| {
                        (cm0 * q * pf.area * pf.mac, k * pf.mac)
                    });
                let tail_load = |couple: f64| match x_ac_tail {
                    Some(xt) => {
                        let x_wb = x_ac - body_dx;
                        let dw = x_wb - cond.cg_m[0];
                        (m0 + body_m0 + lg.moment_nm + couple - dw * weight) / (xt - x_wb)
                    }
                    None => 0.0,
                };
                // Thrust twist and the fore-and-aft inertia of off-centre masses, on each wing.
                let thrust_couple = |side: f64| -> Vec<(f64, f64)> {
                    if !thrust_on {
                        return Vec::new();
                    }
                    c.propulsion
                        .iter()
                        .filter(|e| {
                            let out = side * e.position_m[1];
                            out > 0.01 && out <= pf.s
                        })
                        .filter_map(|e| {
                            let t = e.max_continuous_thrust_n?;
                            Some((t * (pf.root[2] - e.position_m[2]), side * e.position_m[1]))
                        })
                        .collect()
                };
                let inertia_couple = |i: usize| -> Option<(f64, f64)> {
                    let it = &c.mass.items[i];
                    if it.spanwise.is_some() || lg.accel_ms2 == 0.0 {
                        return None;
                    }
                    let f = it.mass_kg * cond.fraction(c, i) * lg.accel_ms2;
                    Some(((it.position_m[2] - pf.root[2]) * f, it.position_m[1].abs()))
                };
                let couples_right: Vec<(f64, f64)> = thrust_couple(1.0)
                    .into_iter()
                    .chain(inertia.iter().filter_map(|(i, _, _)| inertia_couple(*i)))
                    .filter(|k| k.0 != 0.0)
                    .collect();
                let couples_left: Vec<(f64, f64)> = thrust_couple(-1.0)
                    .into_iter()
                    .chain(
                        inertia_left
                            .iter()
                            .filter_map(|(i, _, _)| inertia_couple(*i)),
                    )
                    .filter(|k| k.0 != 0.0)
                    .collect();
                let couple_cum = |list: &[(f64, f64)]| {
                    let mut sum = Cum::zero();
                    for &(m, yp) in list {
                        sum.add(&Cum::from_couple(&y, m, yp));
                    }
                    sum
                };
                let thrust_right = couple_cum(&couples_right);
                let inertia_parts: Vec<(String, Cum)> = inertia
                    .iter()
                    .filter_map(|(i, name, cum)| {
                        let share = cond.fraction(c, *i);
                        (share > 0.0).then(|| (format!("inertia: {name}"), cum.scaled(p.n * share)))
                    })
                    .collect();

                // Static aeroelasticity: the added lift of the deflected wing, iterated with the
                // balancing tail load. `extra` is the lift density it adds, `shift` the part of it
                // that does not change the total lift.
                let mut shift = vec![0.0; N + 1];
                let mut tip_twist = 0.0;
                let mut l_t = tail_load(0.0);
                if let Some(stiff) = &c.wing_stiffness {
                    let mut fixed = pitch.clone();
                    if let Some(b) = &basic {
                        fixed.add(b);
                    }
                    fixed.add(&thrust_right);
                    for (_, cum) in &inertia_parts {
                        fixed.add(cum);
                    }
                    let gj: Vec<f64> = eta
                        .iter()
                        .map(|&e| crate::flight_effects::interp(&stiff.eta, &stiff.gj_nm2, e))
                        .collect();
                    let ei: Vec<f64> = eta
                        .iter()
                        .map(|&e| crate::flight_effects::interp(&stiff.eta, &stiff.ei_nm2, e))
                        .collect();
                    let mut extra = vec![0.0; N + 1];
                    let mut converged = false;
                    for _ in 0..300 {
                        let l_w = weight - l_t;
                        let mut total = fixed.clone();
                        total.add(&lift_unit.scaled(l_w / 2.0));
                        total.add(&Cum::from_density(&y, &shift, &x_lift, &zeros));
                        let res: Vec<Resultant> =
                            (0..=N).map(|k| fr.resultant(&total, k)).collect();
                        let (mut twist, mut slope_w) = (0.0, 0.0);
                        let mut next = vec![0.0; N + 1];
                        for k in 1..=N {
                            let ds = (y[k] - y[k - 1]) * norm;
                            twist += 0.5
                                * (res[k - 1].torsion_nm / gj[k - 1] + res[k].torsion_nm / gj[k])
                                * ds;
                            slope_w += 0.5
                                * (res[k - 1].bending_nm / ei[k - 1] + res[k].bending_nm / ei[k])
                                * ds;
                            let alpha = twist * fr.ty - slope_w * fr.tx;
                            next[k] = q * p.cl_alpha * chord[k] * alpha;
                            tip_twist = alpha.to_degrees();
                        }
                        let change = next
                            .iter()
                            .zip(&extra)
                            .map(|(a, b)| (a - b).abs())
                            .fold(0.0, f64::max);
                        extra = next;
                        let added = span_integral(&y, &extra);
                        shift = extra
                            .iter()
                            .zip(&unit_density)
                            .map(|(e, u)| e - added * u)
                            .collect();
                        let moment: Vec<f64> =
                            shift.iter().zip(&x_lift).map(|(f, x)| f * x).collect();
                        // Both wings; aft lift is nose-down.
                        let shift_couple = -2.0 * span_integral(&y, &moment);
                        let before = l_t;
                        l_t = tail_load(shift_couple);
                        let scale = weight.abs() + l_t.abs() + 1.0;
                        if change * pf.s <= 1e-7 * scale && (l_t - before).abs() <= 1e-7 * scale {
                            converged = true;
                            break;
                        }
                        if !(change.is_finite() && l_t.is_finite() && change * pf.s < 1e3 * scale) {
                            break;
                        }
                    }
                    if !converged {
                        diverged.get_or_insert_with(|| format!("{} / {}", cond.name, p.id));
                        continue;
                    }
                }
                let l_w = weight - l_t;
                let mut comps: Vec<(String, Cum)> = Vec::new();
                comps.push(("wing aerodynamic lift".into(), lift_unit.scaled(l_w / 2.0)));
                comps.push(("wing section pitching moment".into(), pitch.clone()));
                if let Some(b) = &basic {
                    comps.push(("wing twist lift (zero net)".into(), b.clone()));
                }
                if c.wing_stiffness.is_some() {
                    comps.push((
                        "aeroelastic redistribution of lift".into(),
                        Cum::from_density(&y, &shift, &x_lift, &zeros),
                    ));
                }
                let mut total_left = Cum::zero();
                for (_, cum) in &comps {
                    total_left.add(cum);
                }
                // The left wing's own breakdown: the shared air loads, then its inertia parts in item order.
                let mut comps_left = comps.clone();
                let mut left_items: Vec<&(usize, String, Cum)> = inertia
                    .iter()
                    .filter(|(i, _, _)| c.mass.items[*i].spanwise.is_some())
                    .chain(&inertia_left)
                    .collect();
                left_items.sort_by_key(|k| k.0);
                comps_left.extend(left_items.iter().filter_map(|(i, name, cum)| {
                    let share = cond.fraction(c, *i);
                    (share > 0.0).then(|| (format!("inertia: {name}"), cum.scaled(p.n * share)))
                }));
                if !couples_left.is_empty() {
                    comps_left.push((
                        "thrust and fore-and-aft inertia twist".into(),
                        couple_cum(&couples_left),
                    ));
                }
                total_left.add(&couple_cum(&couples_left));
                for (i, _, cum) in &inertia_left {
                    total_left.add(&cum.scaled(p.n * cond.fraction(c, *i)));
                }
                // Spanwise items are shared by both wings; their inertia is already in the right-wing sum.
                for (i, _, cum) in &inertia {
                    if c.mass.items[*i].spanwise.is_some() {
                        total_left.add(&cum.scaled(p.n * cond.fraction(c, *i)));
                    }
                }
                comps.extend(inertia_parts);
                if !couples_right.is_empty() {
                    comps.push(("thrust and fore-and-aft inertia twist".into(), thrust_right));
                }
                let mut total = Cum::zero();
                for (_, cum) in &comps {
                    total.add(cum);
                }
                let root_left = fr.resultant(&total_left, 0);
                let stations: Vec<Resultant> = (0..=N).map(|k| fr.resultant(&total, k)).collect();
                // Only unpaired point masses make the sides differ; keep rounding out of it.
                let stations_left: Vec<Resultant> = if asymmetric {
                    (0..=N).map(|k| fr.resultant(&total_left, k)).collect()
                } else {
                    stations.clone()
                };
                let root_parts = |list: &[(String, Cum)]| -> Vec<Component> {
                    list.iter()
                        .map(|(name, cum)| Component {
                            name: name.clone(),
                            root: fr.resultant(cum, 0),
                        })
                        .collect()
                };
                let components = root_parts(&comps);
                let components_left = if asymmetric {
                    root_parts(&comps_left)
                } else {
                    components.clone()
                };
                let thrust_n = if thrust_on {
                    crate::flight_effects::max_continuous_thrust_n(c)
                } else {
                    0.0
                };
                let id = if thrust_on {
                    format!("{}+thrust", p.id)
                } else {
                    p.id.clone()
                };
                let in_wing: f64 = couples_right.iter().chain(&couples_left).map(|k| k.0).sum();
                cases.push(WingCase {
                    label: format!("{} / {}", cond.name, id),
                    condition: cond.name.clone(),
                    point: id,
                    clause: p.clause.clone(),
                    v_eas_ms: p.v_eas_ms,
                    n: p.n,
                    mass_kg: cond.mass_kg,
                    mach: p.mach,
                    altitude_m: p.altitude_m,
                    thrust_n,
                    fuselage_couple_nm: lg.moment_nm - in_wing,
                    body_moment_nm: body_m0 + body_dx * l_w,
                    tip_incidence_change_deg: tip_twist,
                    tail_load_n: l_t,
                    wing_lift_n: l_w,
                    root: stations[0].clone(),
                    root_left,
                    components,
                    components_left,
                    stations,
                    stations_left,
                });
            }
        }
    }
    if let Some(case) = diverged {
        return Err(vec![issue(
            Severity::Error,
            "wing_stiffness",
            format!("the static aeroelastic iteration did not converge (first at {case}): the speed is at or above the divergence speed of this stiffness"),
            "Check wing_stiffness (EI and GJ in N m2) and the speeds.",
        )]);
    }
    if cases.is_empty() {
        return Err(vec![issue(
            Severity::Error,
            "vn",
            "no flight point to compute",
            "Check the V-n diagram.",
        )]);
    }

    let mut extremes = Vec::new();
    let q = |name: &str, f: &dyn Fn(&Resultant) -> f64, hi: bool| {
        let (case, root) = cases
            .iter()
            .flat_map(|k| k.sides().map(|(label, s)| (label, &s[0])))
            .max_by(|a, b| {
                let (x, y) = (f(a.1), f(b.1));
                if hi {
                    x.partial_cmp(&y)
                } else {
                    y.partial_cmp(&x)
                }
                .unwrap()
            })
            .expect("at least one case");
        Extreme {
            quantity: name.to_string(),
            value: f(root),
            case,
        }
    };
    extremes.push(q("max shear (N)", &|r| r.shear_n, true));
    extremes.push(q("min shear (N)", &|r| r.shear_n, false));
    extremes.push(q("max bending moment (N m)", &|r| r.bending_nm, true));
    extremes.push(q("min bending moment (N m)", &|r| r.bending_nm, false));
    extremes.push(q("max torsion, nose-up (N m)", &|r| r.torsion_nm, true));
    extremes.push(q("min torsion, nose-down (N m)", &|r| r.torsion_nm, false));

    let pick = |hi: bool| -> Vec<Resultant> {
        (0..=N)
            .map(|k| {
                let f = |g: &dyn Fn(&Resultant) -> f64| {
                    let it = cases
                        .iter()
                        .flat_map(|cs| [g(&cs.stations[k]), g(&cs.stations_left[k])]);
                    if hi {
                        it.fold(f64::MIN, f64::max)
                    } else {
                        it.fold(f64::MAX, f64::min)
                    }
                };
                Resultant {
                    shear_n: f(&|r| r.shear_n),
                    mx_nm: f(&|r| r.mx_nm),
                    my_nm: f(&|r| r.my_nm),
                    bending_nm: f(&|r| r.bending_nm),
                    torsion_nm: f(&|r| r.torsion_nm),
                }
            })
            .collect()
    };
    let (env_max, env_min) = (pick(true), pick(false));
    let mut assumptions = vec![
        "Quasi-static symmetric flight; pitch acceleration and its inertia relief are not modelled.".to_string(),
        "Tail load from moment balance about the CG with the wing lift at its aerodynamic centre (quarter chord unless compressibility data move it; with Weissinger's method, at the spanwise centre of pressure of its additional load) and the tail lift at its MAC quarter chord.".to_string(),
        body_moment_note(c),
        if user.is_some() {
            "Wing lift distribution supplied by the user (aero.sectional), scaled to the wing lift.".to_string()
        } else if weissinger {
            format!("Wing lift distribution by Weissinger's L-method (NACA Report 921), aero.span_loading: straight-tapered planform with its quarter-chord sweep of {:.1} degrees, flat wake, section lift-curve slope 2 pi/beta, linear tip twist {:.1} degrees; no fuselage, nacelle or flap effects. Each case takes the Prandtl-Glauert stretch at its Mach number (incompressible without [compressibility]). The twist adds a load proportional to q with no net lift, whose couple is in the balancing tail load; the wing aerodynamic centre of that balance is not changed by the method. On swept-back wings the method's root bending moment was about 2 percent below wind-tunnel pressure measurements (validation page).", quarter_chord_sweep_rad(wing).to_degrees(), wing.tip_twist_deg.unwrap_or(0.0))
        } else {
            "Wing lift distribution by Schrenk's approximation (NACA TM 948); no built-in twist or flap effects.".to_string()
        },
        "Spanwise mass is distributed in proportion to local chord over its span range; it lies along a line of constant chord fraction, moved fore or aft so that its centre of gravity is at the item's x.".to_string(),
        "Items at the centreline without a spanwise entry are carried by the fuselage and give no wing relief.".to_string(),
        "Loads are limit loads; ultimate is limit times the ultimate factor (x.303 of the certification part).".to_string(),
    ];
    crate::flight_effects::notes(c, vn.part, highest_mach, &mut assumptions, &mut issues);
    if let Some(m) = highest_mach.filter(|m| weissinger && *m > 0.9) {
        issues.push(issue(
            Severity::Warning,
            "aero.span_loading",
            format!("the cases reach M {m:.2}: the Prandtl-Glauert stretch of the span loading is not reliable above about M 0.9 (it is held at M {:.2})", span_load::MACH_MAX),
            "Give aero.sectional from a transonic method.",
        ));
    }
    Ok(WingLoads {
        surface: wing.name.clone(),
        ultimate_factor: ult,
        y_m: y,
        eta,
        x_ea_m: x_ea.clone(),
        z_ea_m: pf.root[2],
        cases,
        extremes,
        envelope_max: env_max,
        envelope_min: env_min,
        cm_ac,
        cm_ac_basis: cm_basis.into(),
        weissinger,
        assumptions,
        issues,
    })
}

impl WingLoads {
    /// Ultimate value of a limit quantity.
    pub fn ultimate(&self, limit: f64) -> f64 {
        limit * self.ultimate_factor
    }
}

/// JSON form of a result, for tools and reports.
pub fn to_json(w: &WingLoads) -> String {
    use serde_json::{json, Value};
    let r = |x: &Resultant| {
        json!({"shear_n": x.shear_n, "mx_nm": x.mx_nm, "my_nm": x.my_nm,
               "bending_nm": x.bending_nm, "torsion_nm": x.torsion_nm})
    };
    let cases: Vec<Value> = w
        .cases
        .iter()
        .map(|c| {
            let mut v = json!({
                "label": c.label, "condition": c.condition, "point": c.point, "clause": c.clause,
                "v_eas_ms": c.v_eas_ms, "n": c.n, "mass_kg": c.mass_kg,
                "mach": c.mach, "altitude_m": c.altitude_m, "thrust_n": c.thrust_n,
                "tip_incidence_change_deg": c.tip_incidence_change_deg,
                "tail_load_n": c.tail_load_n, "wing_lift_n": c.wing_lift_n,
                "root_limit": r(&c.root),
                "root_left_limit": r(&c.root_left),
                "net_root_roll_moment_nm": c.root.mx_nm - c.root_left.mx_nm,
                "root_ultimate": r(&Resultant {
                    shear_n: w.ultimate(c.root.shear_n), mx_nm: w.ultimate(c.root.mx_nm),
                    my_nm: w.ultimate(c.root.my_nm), bending_nm: w.ultimate(c.root.bending_nm),
                    torsion_nm: w.ultimate(c.root.torsion_nm)}),
                "components": c.components.iter().map(|k| json!({"name": k.name, "root_limit": r(&k.root)})).collect::<Vec<_>>(),
            });
            if c.body_moment_nm != 0.0 {
                v["body_moment_nm"] = c.body_moment_nm.into();
            }
            v
        })
        .collect();
    let v = json!({
        "surface": w.surface, "ultimate_factor": w.ultimate_factor,
        "cm_ac": w.cm_ac, "cm_ac_basis": w.cm_ac_basis,
        "extremes": w.extremes.iter().map(|e| json!({"quantity": e.quantity, "limit_value": e.value, "case": e.case})).collect::<Vec<_>>(),
        "assumptions": w.assumptions,
        "issues": w.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "cases": cases,
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    WingCase { label, clause }
    Extreme { case }
    WingLoads { cases, extremes, cm_ac_basis, assumptions, issues }
}
crate::cs_result!(WingLoads);
