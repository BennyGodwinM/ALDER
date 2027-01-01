//! Loads at the centre of gravity of wing-mounted nacelles in all six degrees of freedom: the
//! supplementary gust conditions of 14 CFR 25.341(c), the discrete and continuous gusts of 25.341(a)
//! and (b), and the engine gyroscopic moments of 25.371 from the same gust responses.
//!
//! Source: 14 CFR Part 25, 1 Jan 2017 edition, printed pp. 429-430 (25.341(c)) and p. 434 (25.371), and
//! AC 25.341-1 (12/12/14) paras 6.2.3, 6.2.4 and 7.5.
//!
//! * (c)(1) one discrete gust of 25.341(a) at each angle normal to the flight path: the vertical and
//!   lateral responses share the gradient distance and start, and the load is `max_t sqrt(V^2 + L^2)`.
//! * (c)(2) a vertical and a lateral gust, each tuned on its own:
//!   `P_L = P_L-1g +/- 0.85 sqrt(L_V^2 + L_L^2)`.
//! * 25.371 / AC 25.341-1 para 7.5: the gyroscopic moments of the rotating parts at maximum rotating
//!   speed, superimposed on the solution (they are not fed back into the equations of motion).
//!
//! The nacelle follows the wing modes at its span station, rigidly unless the engine has `mount_modes`
//! (below): a centre of gravity off the elastic axis moves fore and aft and up and down with the section's
//! twist, and sideways with its roll (the bending slope). The loads are
//! those the nacelle puts into its mount: forces `-m a` and moments `-I alpha` (body axes x aft, y right,
//! z up, about the nacelle centre of gravity), with `-(omega x H)` for the rotor. The symmetric model
//! of [`crate::gustdyn`] gives the response to the vertical gust and the model of [`crate::gustlat`]
//! the response to the lateral gust; the two are uncoupled.
//!
//! # Flexible mount (`propulsion.mount_modes`)
//!
//! The nacelle is one rigid body, mass and inertia `D = diag(m, m, m, Ix, Iy, Iz)` about its centre of
//! gravity, on a mount at one wing station. With the fitting held fixed its natural modes `r` have
//! shapes `psi_r` (motion of the centre of gravity), frequencies `w_r` and damping ratios `z_r`, and are
//! orthogonal in `D`. Let `q` be the airplane coordinates (rigid body and wing modes) and `B q` the
//! motion of the centre of gravity of a rigidly attached nacelle, the kinematics used above. With the
//! mount flexible the motion is `B q + Psi u`, `u` the modal deflections relative to the wing. The
//! kinetic and strain energy of `n` engines that move as a mirrored set add, to the airplane with rigid
//! nacelles (whose mass matrix `M` already holds `n B^T D B`),
//!
//! `T = q'^T M q'/2 + n q'^T B^T D Psi u' + n u'^T Psi^T D Psi u'/2`,  `U = ... + n sum_r mu_r w_r^2 u_r^2/2`,
//!
//! with `mu_r = psi_r^T D psi_r`. Lagrange's equations give
//!
//! `M q'' + n B^T D Psi u'' + (airplane forces) = F`,
//! `mu_r (u_r'' + 2 z_r w_r u_r' + w_r^2 u_r) = -psi_r^T D B q''`,
//!
//! the second being the base-excited oscillator, and the mount load `-D (B q'' + Psi u'')`. A mode with
//! `psi_r = (1 in one direction)` therefore gives the mount the load `T(w)` times the rigid-nacelle load
//! for the same fitting motion, `T = (w_r^2 + 2 i z_r w_r w)/(w_r^2 - w^2 + 2 i z_r w_r w)`, and
//! `w_r -> inf` gives `u -> 0`, the rigid mount. (This is fixed-interface component mode synthesis.) It
//! holds when the airplane data are those with rigid nacelles; masses that cannot hold the nacelle are
//! refused. The mirrored engine has the mirrored shapes, `(dx, -dy, dz, -rx, ry, -rz)`.

use crate::contract::{Contract, Issue, MountMode, Propulsor, PropulsorKind};
use crate::gust25::{uds_fps, DynCase};
use crate::gustdyn::{self, GenCoord, GenInputs, Model};
use crate::gustlat::LatAirplane;
use crate::units::*;
use crate::vn::{err, warn};

/// Names of the six load components, in the order of [`NacelleRow::quantity`].
pub const DOF: [(&str, &str); 6] = [
    ("Fx", "N"),
    ("Fy", "N"),
    ("Fz", "N"),
    ("Mx", "N m"),
    ("My", "N m"),
    ("Mz", "N m"),
];

/// A wing-mounted engine station: engines that mirror each other (or coincide) share one.
#[derive(Clone, Debug, PartialEq)]
pub struct Station {
    /// Names of the engines at this station, joined with ", ".
    pub engines: String,
    pub mass_kg: f64,
    /// `[x, |y|, z]` in the contract frame (m).
    pub position_m: [f64; 3],
    /// Own moments of inertia about the nacelle CG `[Ixx, Iyy, Izz]` (kg m2).
    pub inertia_kgm2: Option<[f64; 3]>,
    /// Angular momentum of the rotating parts at maximum rotating speed (kg m2/s).
    pub angular_momentum: Option<f64>,
    /// Engines at this station.
    pub count: usize,
    /// Mount modes of the right-hand engine, each shape scaled so that its largest entry is 1; empty:
    /// rigid.
    pub mount: Vec<MountMode>,
}

/// The mount modes as those of an engine on the right wing, shapes scaled so the largest entry is 1.
fn right_hand_mount(e: &Propulsor) -> Vec<MountMode> {
    let mirror = if e.position_m[1] < 0.0 { -1.0 } else { 1.0 };
    e.mount_modes
        .iter()
        .map(|m| {
            let mut shape = m.shape;
            for d in [1, 3, 5] {
                shape[d] *= mirror;
            }
            let big = shape
                .iter()
                .fold(0.0_f64, |a, &x| if x.abs() > a.abs() { x } else { a });
            if big != 0.0 {
                shape = shape.map(|x| x / big);
            }
            MountMode {
                name: None,
                shape,
                ..m.clone()
            }
        })
        .collect()
}

fn same_mount(a: &[MountMode], b: &[MountMode]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.frequency_hz == y.frequency_hz
                && x.damping_ratio == y.damping_ratio
                && (0..6).all(|d| (x.shape[d] - y.shape[d]).abs() < 1e-9)
        })
}

/// Engines mounted on a wing: more than 1 m off the centreline, with a mass, not an APU and not
/// named in `emergency_landing.fuselage_engines`.
pub fn wing_engines(c: &Contract) -> Vec<&Propulsor> {
    let in_fuselage = |name: &str| {
        c.emergency_landing
            .as_ref()
            .is_some_and(|e| e.fuselage_engines.iter().any(|n| n == name))
    };
    c.propulsion
        .iter()
        .filter(|p| {
            p.position_m[1].abs() >= 1.0
                && p.mass_kg > 0.0
                && p.kind != PropulsorKind::Apu
                && !in_fuselage(&p.name)
        })
        .collect()
}

/// The wing engine stations of a contract, outermost first.
pub fn stations(c: &Contract) -> Vec<Station> {
    let mut out: Vec<Station> = Vec::new();
    for e in wing_engines(c) {
        let s = Station {
            engines: e.name.clone(),
            mass_kg: e.mass_kg,
            position_m: [e.position_m[0], e.position_m[1].abs(), e.position_m[2]],
            inertia_kgm2: e.inertia_kgm2,
            angular_momentum: crate::engine::angular_momentum(e, true).0,
            count: 1,
            mount: right_hand_mount(e),
        };
        let same = |a: f64, b: f64| (a - b).abs() < 1e-6;
        if let Some(t) = out.iter_mut().find(|t| {
            (0..3).all(|i| same(t.position_m[i], s.position_m[i]))
                && same(t.mass_kg, s.mass_kg)
                && t.inertia_kgm2 == s.inertia_kgm2
                && t.angular_momentum == s.angular_momentum
                && same_mount(&t.mount, &s.mount)
        }) {
            t.count += 1;
            t.engines = format!("{}, {}", t.engines, s.engines);
        } else {
            out.push(s);
        }
    }
    out.sort_by(|a, b| b.position_m[1].total_cmp(&a.position_m[1]));
    out
}

/// A mode shape and its spanwise slope (per metre) at span fraction `eta`, from the strip values.
pub(crate) fn mode_at(phi: &[f64], eta: f64, semi_span_m: f64) -> (f64, f64) {
    let n = phi.len();
    let k = ((eta * n as f64) as usize).min(n - 1);
    let (lo, hi) = (k.saturating_sub(1), (k + 1).min(n - 1));
    let ds = (hi - lo).max(1) as f64 / n as f64 * semi_span_m;
    (phi[k], (phi[hi] - phi[lo]) / ds)
}

/// Terms of one load component: coefficients on coordinate accelerations and rates.
#[derive(Clone, Debug, Default, PartialEq)]
struct Terms {
    acc: Vec<(usize, f64)>,
    rate: Vec<(usize, f64)>,
}

fn inertial(m: f64, acc: &[(usize, f64)]) -> Terms {
    Terms {
        acc: acc.iter().map(|&(i, k)| (i, -m * k)).collect(),
        rate: Vec::new(),
    }
}

/// Where a station is from the elastic axis of the wing at its span station: behind it, and above it (m).
fn from_elastic_axis(c: &Contract, s: &Station) -> (f64, f64) {
    let Some(w) = c
        .surfaces
        .iter()
        .find(|w| w.kind == crate::contract::SurfaceKind::Wing)
    else {
        return (0.0, 0.0);
    };
    let pf = gustdyn::Planform {
        area_m2: w.area_m2,
        span_m: w.span_m,
        taper: w.taper,
    };
    (
        crate::gust25::aft_of_elastic_axis(w, &pf, s.position_m),
        above_elastic_axis(w, s.position_m),
    )
}

/// Height (m) of a point above the elastic axis of the wing at its span station.
pub(crate) fn above_elastic_axis(w: &crate::contract::Surface, position_m: [f64; 3]) -> f64 {
    position_m[2] - (w.root_le_m[2] + position_m[1].abs() * w.dihedral_deg.to_radians().tan())
}

/// The six components of one station on the symmetric model: heave (0), pitch (1) when there is one,
/// then the symmetric modes. `ea` is the station behind and above the elastic axis, used with mode twist.
fn symmetric_terms(
    s: &Station,
    inp: &gustdyn::DynInputs,
    x_cg: f64,
    z_cg: f64,
    ea: (f64, f64),
) -> [Terms; 6] {
    let semi = 0.5 * inp.planform.span_m;
    let eta = (s.position_m[1] / semi).min(1.0);
    let (dx, dz) = (s.position_m[0] - x_cg, s.position_m[2] - z_cg);
    let pitch = inp.pitch.is_some();
    let off = usize::from(pitch);
    let mut ax = Vec::new();
    // no rigid sway here, and the mirrored engines' side forces cancel on the airplane
    let mut ay = Vec::new();
    let mut az = vec![(0, 1.0)];
    let mut alpha_x = Vec::new();
    let mut alpha_y = Vec::new();
    if pitch {
        // nose-up pitch moves a point above the CG aft and a point aft of it down
        ax.push((1, dz));
        az.push((1, -dx));
        alpha_y.push((1, 1.0));
    }
    let mut twist_rates = Vec::new();
    for (j, m) in inp.modes.iter().enumerate() {
        let (phi, slope) = mode_at(&m.phi, eta, semi);
        let psi = if m.twist.is_empty() {
            0.0
        } else {
            mode_at(&m.twist, eta, semi).0
        };
        // the rigid nacelle turns nose up about the elastic axis with the wing section
        az.push((1 + off + j, phi - psi * ea.0));
        alpha_x.push((1 + off + j, slope));
        // the section rolls with the bending slope: a CG below the elastic axis moves outboard
        ay.push((1 + off + j, -slope * ea.1));
        if psi != 0.0 {
            ax.push((1 + off + j, psi * ea.1));
            alpha_y.push((1 + off + j, psi));
            twist_rates.push((1 + off + j, psi));
        }
    }
    let i = s.inertia_kgm2.unwrap_or([0.0; 3]);
    let mut mz = Terms::default();
    if pitch {
        // -(omega x H) about z is H q in magnitude, H along the rotor axis x
        if let Some(h) = s.angular_momentum {
            mz.rate.push((1, h));
        }
    }
    if let Some(h) = s.angular_momentum {
        mz.rate
            .extend(twist_rates.iter().map(|&(i, psi)| (i, h * psi)));
    }
    [
        inertial(s.mass_kg, &ax),
        inertial(s.mass_kg, &ay),
        inertial(s.mass_kg, &az),
        inertial(i[0], &alpha_x),
        inertial(i[1], &alpha_y),
        mz,
    ]
}

/// The six components of one station on the lateral model: sway (0), yaw (1), roll (2), then the
/// antisymmetric wing modes.
fn lateral_terms(s: &Station, ap: &LatAirplane, ea: (f64, f64)) -> [Terms; 6] {
    let (dx, y, dz) = (
        s.position_m[0] - ap.x_cg_m,
        s.position_m[1],
        s.position_m[2] - ap.z_cg_m,
    );
    // nose-right yaw moves the right side aft and the tail left; right-wing-down roll moves a high
    // point right and the right wing down
    let mut ax = vec![(1, y)];
    let mut ay = vec![(0, 1.0), (1, -dx)];
    let mut az = Vec::new();
    let mut alpha_x = Vec::new();
    let mut alpha_y = Vec::new();
    let mut twist_rates = Vec::new();
    if let Some(w) = &ap.wing {
        let semi = 0.5 * w.planform.span_m;
        let eta = (y / semi).min(1.0);
        ay.push((2, dz));
        az.push((2, -y));
        alpha_x.push((2, -1.0));
        for (j, m) in w.modes.iter().enumerate() {
            let (phi, slope) = mode_at(&m.phi, eta, semi);
            let psi = if m.twist.is_empty() || w.torsion.is_none() {
                0.0
            } else {
                mode_at(&m.twist, eta, semi).0
            };
            az.push((3 + j, phi - psi * ea.0));
            alpha_x.push((3 + j, slope));
            ay.push((3 + j, -slope * ea.1));
            if psi != 0.0 {
                ax.push((3 + j, psi * ea.1));
                alpha_y.push((3 + j, psi));
                twist_rates.push((3 + j, psi));
            }
        }
    }
    let i = s.inertia_kgm2.unwrap_or([0.0; 3]);
    let mut my = Terms::default();
    if let Some(h) = s.angular_momentum {
        my.rate.push((1, -h));
    }
    let mut mz = inertial(i[2], &[(1, -1.0)]);
    if let Some(h) = s.angular_momentum {
        mz.rate
            .extend(twist_rates.iter().map(|&(i, psi)| (i, h * psi)));
    }
    if !alpha_y.is_empty() {
        my.acc = inertial(i[1], &alpha_y).acc;
    }
    [
        inertial(s.mass_kg, &ax),
        inertial(s.mass_kg, &ay),
        inertial(s.mass_kg, &az),
        inertial(i[0], &alpha_x),
        my,
        mz,
    ]
}

/// The first coordinate at which `a` (symmetric, row major) stops being positive definite.
fn short_of_mass(mut a: Vec<f64>, n: usize) -> Option<usize> {
    for k in 0..n {
        let p = a[k * n + k];
        if p <= 0.0 || p.is_nan() {
            return Some(k);
        }
        for i in k + 1..n {
            let f = a[i * n + k] / p;
            for j in k + 1..n {
                a[i * n + j] -= f * a[k * n + j];
            }
        }
    }
    None
}

/// Build a model with the mount modes of the stations as extra coordinates (the equations in the module
/// documentation), and add their part to the load terms of each station. Without mount modes this is
/// [`gustdyn::build_general`]. `Err`: the coordinate whose airplane mass or inertia cannot hold the
/// nacelles that move.
fn with_mounts(
    mut inp: GenInputs,
    stations: &[Station],
    terms: &mut [[Terms; 6]],
) -> Result<Model, usize> {
    let n0 = inp.coords.len();
    // airplane mass less the rigidly attached nacelles that are to move
    let mut rest = vec![0.0; n0 * n0];
    for (i, c) in inp.coords.iter().enumerate() {
        rest[i * n0 + i] = c.mass;
    }
    let mut coupling = Vec::new();
    for (s, t) in stations.iter().zip(terms.iter_mut()) {
        if s.mount.is_empty() {
            continue;
        }
        let n = s.count as f64;
        let i = s.inertia_kgm2.unwrap_or([0.0; 3]);
        let d = [s.mass_kg, s.mass_kg, s.mass_kg, i[0], i[1], i[2]];
        // D B, dof by dof
        let db: Vec<Vec<f64>> = t
            .iter()
            .map(|t| {
                let mut row = vec![0.0; n0];
                for &(j, k) in &t.acc {
                    row[j] -= k;
                }
                row
            })
            .collect();
        for (row, &m) in db.iter().zip(&d) {
            if m > 0.0 {
                for a in 0..n0 {
                    for b in 0..n0 {
                        rest[a * n0 + b] -= n * row[a] * row[b] / m;
                    }
                }
            }
        }
        let first = inp.coords.len();
        for (r, mode) in s.mount.iter().enumerate() {
            let psi = mode.shape;
            let u = first + r;
            let mu = |o: &[f64; 6]| (0..6).map(|k| d[k] * psi[k] * o[k]).sum::<f64>();
            inp.coords.push(GenCoord {
                mass: n * mu(&psi),
                freq_hz: mode.frequency_hz,
                zeta: mode.damping_ratio,
            });
            for (q, other) in s.mount[..r].iter().enumerate() {
                coupling.push((u, first + q, n * mu(&other.shape)));
            }
            // psi' D B
            let mut l = vec![0.0; n0];
            for (p, row) in psi.iter().zip(&db) {
                for (l, x) in l.iter_mut().zip(row) {
                    *l += p * x;
                }
            }
            coupling.extend(
                l.iter()
                    .enumerate()
                    .filter(|(_, l)| **l != 0.0)
                    .map(|(j, l)| (j, u, n * l)),
            );
            for (k, t) in t.iter_mut().enumerate() {
                if d[k] * psi[k] != 0.0 {
                    t.acc.push((u, -d[k] * psi[k]));
                }
            }
            // the rotor turns with the nacelle: pitch rate into Mz, yaw rate into My
            if let Some(h) = s.angular_momentum {
                if psi[4] != 0.0 {
                    t[5].rate.push((u, h * psi[4]));
                }
                if psi[5] != 0.0 {
                    t[4].rate.push((u, h * psi[5]));
                }
            }
        }
    }
    let n = inp.coords.len();
    if n > n0 {
        if let Some(k) = short_of_mass(rest, n0) {
            return Err(k);
        }
        // the mount coordinates move no strip
        for g in &mut inp.groups {
            for s in &mut g.strips {
                s.shape.resize(n, 0.0);
                if let Some(w) = &mut s.wash_shape {
                    w.resize(n, 0.0);
                }
            }
            if let Some(w) = &mut g.extra_wash {
                w.src_q.resize(n, 0.0);
                w.src_qd.resize(n, 0.0);
            }
        }
    }
    let mut model = gustdyn::build_coupled(&inp, &coupling);
    set_outputs(&mut model, terms);
    Ok(model)
}

/// The six outputs of every station for one sense of rotation of the rotors, then all of them again for
/// the other. The two differ where a gyroscopic moment adds to an inertia moment; the caller takes the
/// larger of each pair. Mirrored engines that turn the same way are in opposite senses.
fn set_outputs(model: &mut Model, terms: &[[Terms; 6]]) {
    let mut outs = Vec::new();
    for sense in [1.0, -1.0] {
        for (d, t) in terms.iter().flat_map(|t| t.iter().enumerate()) {
            let rate: Vec<_> = t.rate.iter().map(|&(i, k)| (i, sense * k)).collect();
            outs.push(model.motion_output(DOF[d].0, DOF[d].1, &t.acc, &rate));
        }
    }
    model.outputs = outs;
}

/// The largest increment of one criterion and where it occurs.
#[derive(Clone, Debug, PartialEq)]
pub struct Peak {
    pub value: f64,
    /// "B", "C", "CD" (halfway between VC and VD, turbulence only) or "D".
    pub point: String,
    pub v_eas_ms: f64,
    pub altitude_m: f64,
    /// Gradient distance (ft); `None` for turbulence and for the pair, whose two gusts differ.
    pub h_ft: Option<f64>,
    /// Round-the-clock only: gust angle from vertical towards the lateral component (deg), for the
    /// engine on the right wing.
    pub angle_deg: Option<f64>,
}

/// The loads of one component at one engine station for one loading condition.
#[derive(Clone, Debug, PartialEq)]
pub struct NacelleRow {
    pub condition: String,
    pub mass_kg: f64,
    /// Engines at this station.
    pub engines: String,
    /// "Fx", "Fy", "Fz", "Mx", "My" or "Mz", nacelle CG, body axes x aft, y right, z up.
    pub quantity: &'static str,
    pub unit: &'static str,
    /// Steady 1 g load: the weight in Fz. Thrust, torque and aerodynamic loads are not included.
    pub one_g: f64,
    /// False for the moments of an engine without `inertia_kgm2`: nothing below is computed.
    pub computed: bool,
    /// Vertical discrete gust, 25.341(a).
    pub vertical: Option<Peak>,
    /// Lateral discrete gust, 25.341(a).
    pub lateral: Option<Peak>,
    /// Gust at any angle, 25.341(c)(1).
    pub round_clock: Option<Peak>,
    /// Vertical and lateral pair, 25.341(c)(2).
    pub pair: Option<Peak>,
    /// Vertical continuous turbulence, 25.341(b).
    pub turbulence_vertical: Option<Peak>,
    /// Lateral continuous turbulence, 25.341(b).
    pub turbulence_lateral: Option<Peak>,
}

impl NacelleRow {
    /// The criteria in print order with their clause.
    pub fn criteria(&self) -> [(&'static str, Option<&Peak>); 6] {
        [
            ("vertical gust 25.341(a)", self.vertical.as_ref()),
            ("lateral gust 25.341(a)", self.lateral.as_ref()),
            ("round-the-clock 25.341(c)(1)", self.round_clock.as_ref()),
            ("gust pair 25.341(c)(2)", self.pair.as_ref()),
            (
                "vertical turbulence 25.341(b)",
                self.turbulence_vertical.as_ref(),
            ),
            (
                "lateral turbulence 25.341(b)",
                self.turbulence_lateral.as_ref(),
            ),
        ]
    }

    /// The criterion with the largest increment; the first listed wins a tie.
    pub fn governing(&self) -> Option<(&'static str, &Peak)> {
        let mut best: Option<(&'static str, &Peak)> = None;
        for (name, p) in self.criteria() {
            let Some(p) = p else { continue };
            if best.is_none_or(|(_, b)| p.value > b.value * (1.0 + 1e-9)) {
                best = Some((name, p));
            }
        }
        best
    }
}

crate::cite_fields! {
    NacelleRow { condition }
}

fn keep(slot: &mut Option<Peak>, cand: Peak) {
    if slot.as_ref().is_none_or(|b| cand.value > b.value) {
        *slot = Some(cand);
    }
}

/// Peaks of one output pair over the gradient distances: vertical, lateral and combined (with the angle).
#[derive(Clone, Copy, Default)]
struct Swept {
    v: (f64, f64),
    l: (f64, f64),
    c: (f64, f64, f64),
}

impl Swept {
    /// The larger of each peak.
    fn or(self, o: Swept) -> Swept {
        Swept {
            v: if o.v.0 > self.v.0 { o.v } else { self.v },
            l: if o.l.0 > self.l.0 { o.l } else { self.l },
            c: if o.c.0 > self.c.0 { o.c } else { self.c },
        }
    }
}

/// Scan `H` from 30 to 350 ft (5 ft steps, then 1 ft around every maximum).
fn sweep(
    vertical: &Model,
    lateral: &Model,
    v_tas: f64,
    uref: f64,
    fg: f64,
    sigma: f64,
) -> Vec<Swept> {
    let n = lateral.outputs.len();
    let mut best = vec![Swept::default(); n];
    let eval = |h_ft: f64, best: &mut Vec<Swept>| {
        let u_tas = ft_to_m(uds_fps(uref, fg, h_ft)) / sigma.sqrt();
        let (g1, g2) = (
            gustdyn::time_grid(vertical, v_tas, h_ft),
            gustdyn::time_grid(lateral, v_tas, h_ft),
        );
        let grid = (g1.0.min(g2.0), g1.1.max(g2.1));
        let (_, yv) = gustdyn::respond_history(vertical, u_tas, v_tas, h_ft, grid);
        let (_, yl) = gustdyn::respond_history(lateral, u_tas, v_tas, h_ft, grid);
        for (o, b) in best.iter_mut().enumerate() {
            for (&a, &l) in yv[o].iter().zip(&yl[o]) {
                if a.abs() > b.v.0 {
                    b.v = (a.abs(), h_ft);
                }
                if l.abs() > b.l.0 {
                    b.l = (l.abs(), h_ft);
                }
                let r = a.hypot(l);
                if r > b.c.0 {
                    b.c = (r, h_ft, l.atan2(a).to_degrees());
                }
            }
        }
    };
    let mut h = 30.0;
    while h <= 350.0 + 1e-9 {
        eval(h, &mut best);
        h += 5.0;
    }
    let mut centres: Vec<f64> = best
        .iter()
        .flat_map(|b| [(b.v.0, b.v.1), (b.l.0, b.l.1), (b.c.0, b.c.1)])
        .filter(|x| x.0 > 0.0)
        .map(|x| x.1)
        .collect();
    centres.sort_by(f64::total_cmp);
    centres.dedup();
    let mut done: Vec<f64> = Vec::new();
    for c in centres {
        for d in -4..=4 {
            let hf = c + d as f64;
            if (30.0..=350.0).contains(&hf) && hf % 5.0 != 0.0 && !done.contains(&hf) {
                done.push(hf);
                eval(hf, &mut best);
            }
        }
    }
    best
}

/// The nacelle rows of one loading condition. `cases` are the vertical dynamic cases of the condition
/// (points B, C, CD, D), `ap` its lateral airplane.
pub(crate) fn condition_rows(
    c: &crate::contract::Contract,
    stations: &[Station],
    ap: &LatAirplane,
    cases: &[&DynCase],
    z_cg: f64,
    unsteady: bool,
) -> Result<Vec<NacelleRow>, Issue> {
    let Some(first) = cases.first() else {
        return Ok(Vec::new());
    };
    let mut rows: Vec<NacelleRow> = stations
        .iter()
        .flat_map(|s| {
            DOF.iter()
                .enumerate()
                .map(move |(d, (name, unit))| NacelleRow {
                    condition: first.condition.clone(),
                    mass_kg: first.mass_kg,
                    engines: s.engines.clone(),
                    quantity: name,
                    unit,
                    one_g: if d == 2 { -s.mass_kg * G0 } else { 0.0 },
                    computed: d < 3 || s.inertia_kgm2.is_some(),
                    vertical: None,
                    lateral: None,
                    round_clock: None,
                    pair: None,
                    turbulence_vertical: None,
                    turbulence_lateral: None,
                })
        })
        .collect();
    let lat: Vec<[Terms; 6]> = stations
        .iter()
        .map(|s| lateral_terms(s, ap, from_elastic_axis(c, s)))
        .collect();
    for case in cases {
        let turbulence_only = case.label == "CD";
        // the largest tuned increments of this speed point, for the pair of (c)(2)
        let mut lv: Vec<Option<Peak>> = vec![None; rows.len()];
        let mut ll: Vec<Option<Peak>> = vec![None; rows.len()];
        for alt in &case.altitudes {
            let mut sym: Vec<[Terms; 6]> = stations
                .iter()
                .map(|s| symmetric_terms(s, &alt.inputs, ap.x_cg_m, z_cg, from_elastic_axis(c, s)))
                .collect();
            let ap = crate::gustlat::at_mach(c, ap, case.v_eas_ms, alt.altitude_m);
            let vg = gustdyn::general(&alt.inputs);
            let lg = crate::gustlat::general(&ap, alt.inputs.rho_kgm3, alt.v_tas_ms, unsteady);
            let mut lat = lat.clone();
            let too_light = |what: String| {
                err(
                    "propulsion.mount_modes",
                    format!(
                        "in '{}' the {what} is too small to hold the nacelles that move on their mounts",
                        first.condition
                    ),
                    "Give masses, inertias and [[flexible]] modes computed with the nacelles rigidly attached, their mass included.",
                )
            };
            // coordinates of the two models, in order
            let mode = |m: &gustdyn::ModeData| format!("generalised mass of mode '{}'", m.name);
            let heave = "airplane mass".to_string();
            let sym_names: Vec<String> = std::iter::once(heave.clone())
                .chain(
                    alt.inputs
                        .pitch
                        .iter()
                        .map(|_| "pitch inertia (longitudinal.iyy_kgm2)".to_string()),
                )
                .chain(alt.inputs.modes.iter().map(mode))
                .collect();
            let lat_names: Vec<String> = [heave, "yaw inertia (directional.izz_kgm2)".to_string()]
                .into_iter()
                .chain(ap.wing.iter().flat_map(|w| {
                    std::iter::once("roll inertia (directional.ixx_kgm2)".to_string())
                        .chain(w.modes.iter().map(mode))
                }))
                .chain(ap.fin_modes.iter().map(mode))
                .collect();
            // flexible mounts must not bring in flutter or divergence
            let flexible = stations.iter().any(|s| !s.mount.is_empty());
            let rigid_mounts =
                flexible.then(|| (gustdyn::build_general(&vg), gustdyn::build_general(&lg)));
            let mut vm =
                with_mounts(vg, stations, &mut sym).map_err(|k| too_light(sym_names[k].clone()))?;
            let mut lm =
                with_mounts(lg, stations, &mut lat).map_err(|k| too_light(lat_names[k].clone()))?;
            if let Some((v0, l0)) = &rigid_mounts {
                if gustdyn::unstable(&vm, v0) || gustdyn::unstable(&lm, l0) {
                    return Err(err(
                        "propulsion.mount_modes",
                        format!(
                            "in '{}' the airplane on flexible mounts is unstable (flutter or divergence) at {:.1} m/s EAS and {:.0} m",
                            first.condition, case.v_eas_ms, alt.altitude_m
                        ),
                        "Check the mount modes, the [[flexible]] modes and twist; no gust loads exist for an unstable airplane.",
                    ));
                }
            }
            let peak = |value: f64, h_ft: Option<f64>, angle_deg: Option<f64>| Peak {
                value,
                point: case.label.clone(),
                v_eas_ms: case.v_eas_ms,
                altitude_m: alt.altitude_m,
                h_ft,
                angle_deg,
            };
            let u_sigma = crate::turbulence::u_sigma_ref_fps(m_to_ft(alt.altitude_m))
                * alt.fg
                * case.speed_factor;
            // the larger of the two senses of rotation (see `set_outputs`)
            let a_bar = |m: &Model| -> Vec<f64> {
                let a = crate::turbulence::a_bar(m, alt.v_tas_ms);
                let (one, other) = a.split_at(a.len() / 2);
                one.iter().zip(other).map(|(x, y)| x.max(*y)).collect()
            };
            let (av, al) = (a_bar(&vm), a_bar(&lm));
            for (o, row) in rows.iter_mut().enumerate() {
                if row.computed {
                    keep(
                        &mut row.turbulence_vertical,
                        peak(u_sigma * av[o], None, None),
                    );
                    keep(
                        &mut row.turbulence_lateral,
                        peak(u_sigma * al[o], None, None),
                    );
                }
            }
            if turbulence_only {
                continue;
            }
            if unsteady {
                crate::gustlat::align_gust_clocks(&ap, alt.v_tas_ms, &mut vm, &mut lm);
            }
            let swept = sweep(&vm, &lm, alt.v_tas_ms, alt.uref_fps, alt.fg, alt.sigma);
            let (one, other) = swept.split_at(swept.len() / 2);
            let swept = one.iter().zip(other).map(|(x, y)| x.or(*y));
            for (o, (row, s)) in rows.iter_mut().zip(swept).enumerate() {
                if !row.computed {
                    continue;
                }
                let v = peak(s.v.0, (s.v.0 > 0.0).then_some(s.v.1), None);
                let l = peak(s.l.0, (s.l.0 > 0.0).then_some(s.l.1), None);
                keep(&mut lv[o], v.clone());
                keep(&mut ll[o], l.clone());
                keep(&mut row.vertical, v);
                keep(&mut row.lateral, l);
                keep(
                    &mut row.round_clock,
                    peak(
                        s.c.0,
                        (s.c.0 > 0.0).then_some(s.c.1),
                        (s.c.0 > 0.0).then_some(s.c.2),
                    ),
                );
            }
        }
        for (o, row) in rows.iter_mut().enumerate() {
            let (Some(v), Some(l)) = (&lv[o], &ll[o]) else {
                continue;
            };
            // each gust at its own governing altitude and gradient, as the AC allows
            let main = if v.value >= l.value { v } else { l };
            let cand = Peak {
                value: 0.85 * v.value.hypot(l.value),
                h_ft: None,
                ..main.clone()
            };
            keep(&mut row.pair, cand);
        }
    }
    Ok(rows)
}

/// For the commands that take the nacelle as rigid: a note that `mount_modes` is not used.
pub(crate) fn rigid_mount_warning(c: &Contract) -> Option<Issue> {
    wing_engines(c)
        .iter()
        .any(|e| !e.mount_modes.is_empty())
        .then(|| {
            warn(
                "propulsion.mount_modes",
                "not used in this analysis: the wing loads and the nacelle_force rows take nacelle and pylon as rigid",
                "Take the nacelle loads on flexible mounts from `alder gust --nacelle`.",
            )
        })
}

/// Warnings about data that is missing for the nacelle loads.
pub(crate) fn data_warnings(c: &Contract, stations: &[Station], issues: &mut Vec<Issue>) {
    let on_wing = wing_engines(c);
    for p in &c.propulsion {
        if !p.mount_modes.is_empty() && !on_wing.iter().any(|e| std::ptr::eq(*e, p)) {
            issues.push(warn(
                "propulsion.mount_modes",
                format!("of {} is not used: it is not a wing-mounted engine", p.name),
                "Only engines on the wing (more than 1 m off the centreline) have nacelle loads here.",
            ));
        }
    }
    for s in stations {
        if s.inertia_kgm2.is_none() {
            issues.push(warn(
                "propulsion.inertia_kgm2",
                format!(
                    "not given for {}: the moments Mx, My and Mz at its nacelle CG are not computed",
                    s.engines
                ),
                "Give the moments of inertia [Ixx, Iyy, Izz] of the engine, propeller and nacelle about their CG.",
            ));
        }
        if s.angular_momentum.is_none() {
            issues.push(warn(
                "propulsion",
                format!(
                    "no rotor data for {}: the 25.371 gyroscopic moments are not in its My and Mz",
                    s.engines
                ),
                "Give rotor_polar_inertia_kgm2 with max_rotor_rpm, or prop_polar_inertia_kgm2 with max_continuous_rpm.",
            ));
        }
    }
}

/// The assumptions of the nacelle rows.
pub(crate) fn notes(stations: &[Station], pitch: bool) -> Vec<String> {
    let flexible: Vec<&str> = stations
        .iter()
        .filter(|s| !s.mount.is_empty())
        .map(|s| s.engines.as_str())
        .collect();
    let (mount, feedback) = if flexible.is_empty() {
        (
            "rigid nacelle and pylon".to_string(),
            "The engines are not fed back into the equations of motion beyond what the airplane mass, inertias and generalised modal masses already hold.".to_string(),
        )
    } else {
        (
            format!("{} on the flexible mounts of `mount_modes`, any other engine rigid", flexible.join("; ")),
            "Each mount mode is an oscillator (frequency and damping with the wing fitting fixed) driven by the wing station and fed back inertially into the airplane coordinates; the airplane masses, inertias and generalised modal masses are taken as those with the nacelles rigidly attached. The wing itself is as flexible as `[[flexible]]` makes it: the modes carry no in-plane (chordwise or fore-aft) wing motion.".to_string(),
        )
    };
    let mut v = vec![
        format!("Nacelle loads, 25.341(c): forces and moments that the nacelle puts into its mount at the nacelle CG, body axes x aft, y right, z up: -m a and -I alpha from the accelerations of the airplane and of the wing modes at the engine span station ({mount}, mode shape and its spanwise slope for bending, roll and the side motion of a centre of gravity above or below the elastic axis, the mode twist about the elastic axis when `twist_rad_per_m` is given and no wing torsion otherwise, no in-plane modes, inertia products neglected). {feedback} Aerodynamic loads on the nacelle and propeller, thrust and torque are not included: add thrust and torque from `alder engine`."),
        "Gust criteria: 25.341(a) vertical and lateral discrete gusts tuned separately (H 30 to 350 ft, 5 ft steps then 1 ft around each maximum); (c)(1) one gust at any angle, the combined load max over time of sqrt(V^2 + L^2) with a common gradient distance and start; (c)(2) 0.85 sqrt(L_V^2 + L_L^2) with each gust at its own governing altitude and gradient at the same speed; 25.341(b) vertical and lateral continuous turbulence, U_sigma A_bar. Points VB, VC and VD (and halfway from VC to VD for turbulence) at sea level, the design altitude and Zmo. P_L = P_1g +/- the governing increment; the 1 g load here is the weight. Clean airplane only.".to_string(),
        "25.371 gyroscopic moments (AC 25.341-1 para 7.5): angular momentum at maximum rotating speed times the pitch rate (My is lateral-gust yaw rate, Mz vertical-gust pitch rate), superimposed on the solution and not fed back into the equations of motion; both senses of rotation are run and the larger value is listed (mirrored engines that turn the same way are opposite senses). The pitch rate of the engine includes the wing twist rate when the modes give it; bending rotation rates are not included.".to_string(),
    ];
    if !flexible.is_empty() {
        v.push("With flexible mounts the gyroscopic moments take the pitch and yaw rates of the mount deflection too, but they do not act on the mount or the wing: whirl modes are not represented. The `nacelle_force` rows and wing loads of the other gust commands keep the nacelle rigid.".to_string());
    }
    if !pitch {
        v.push("No [longitudinal]: the vertical gust model has no rigid pitch, so the pitch terms in Fx, Fz and My and the vertical-gust gyroscopic moment Mz are missing.".to_string());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gustdyn::{DynInputs, ModeData, Planform};

    type C = (f64, f64);
    fn mul(a: C, b: C) -> C {
        (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
    }
    fn div(a: C, b: C) -> C {
        let d = b.0 * b.0 + b.1 * b.1;
        let n = mul(a, (b.0, -b.1));
        (n.0 / d, n.1 / d)
    }
    fn near(a: C, b: C, rel: f64) {
        let e = (a.0 - b.0).hypot(a.1 - b.1);
        assert!(e <= rel * b.0.hypot(b.1), "{a:?} vs {b:?}");
    }
    /// `T = (wn^2 + 2 i z wn w) / (wn^2 - w^2 + 2 i z wn w)`.
    fn transmissibility(f_n: f64, z: f64, w: f64) -> C {
        let wn = 2.0 * std::f64::consts::PI * f_n;
        div(
            (wn * wn, 2.0 * z * wn * w),
            (wn * wn - w * w, 2.0 * z * wn * w),
        )
    }

    fn inputs(modes: Vec<ModeData>, unsteady: bool) -> DynInputs {
        DynInputs {
            pitch: None,
            mass_kg: 20_000.0,
            planform: Planform {
                area_m2: 60.0,
                span_m: 24.0,
                taper: 0.4,
            },
            a_per_rad: 5.0,
            rho_kgm3: 1.0,
            v_tas_ms: 150.0,
            wing_mass_per_strip_kg: None,
            modes,
            unsteady,
            strip_x_m: None,
            downwash_lag: false,
            nacelle: None,
            torsion: None,
        }
    }

    fn station(mount: &[(f64, f64, [f64; 6])]) -> Station {
        Station {
            engines: "left, right".into(),
            mass_kg: 1500.0,
            position_m: [0.0, 4.0, -1.0],
            inertia_kgm2: Some([300.0, 900.0, 1100.0]),
            angular_momentum: Some(2000.0),
            count: 2,
            mount: mount
                .iter()
                .map(|&(frequency_hz, damping_ratio, shape)| MountMode {
                    name: None,
                    frequency_hz,
                    damping_ratio,
                    shape,
                })
                .collect(),
        }
    }

    const Z: [f64; 6] = [0.0, 0.0, 1.0, 0.0, 0.0, 0.0];

    /// The Fz output of the station and the Fz a rigidly attached nacelle would have with the same
    /// airplane motion (the last output).
    fn fz_and_base(inp: &DynInputs, s: &Station) -> (Model, usize) {
        let rigid = symmetric_terms(s, inp, 0.0, 0.0, (0.0, 0.0));
        let mut t = [rigid.clone()];
        let mut m = with_mounts(gustdyn::general(inp), std::slice::from_ref(s), &mut t).unwrap();
        let base = m.motion_output("base", "N", &rigid[2].acc, &[]);
        m.outputs.push(base);
        let last = m.outputs.len() - 1;
        (m, last)
    }

    #[test]
    fn harmonic_motion_of_the_fitting_gives_the_analytic_transmissibility() {
        let mode = ModeData {
            name: "bending".into(),
            frequency_hz: 3.0,
            damping_ratio: 0.02,
            generalised_mass_kg: 1500.0,
            phi: (0..gustdyn::STRIPS)
                .map(|k| ((k as f64 + 0.5) / 40.0).powi(2))
                .collect(),
            twist: Vec::new(),
        };
        // flexible wing, unsteady lift and the two-way coupling: the relation holds whatever moves the
        // fitting
        let inp = inputs(vec![mode], true);
        let (m, base) = fz_and_base(&inp, &station(&[(5.0, 0.03, Z)]));
        for f in [0.3, 2.0, 3.1, 4.9, 5.0, 5.4, 9.0, 40.0] {
            let w = 2.0 * std::f64::consts::PI * f;
            let h = gustdyn::response(&m, w);
            near(h[2], mul(transmissibility(5.0, 0.03, w), h[base]), 1e-7);
        }
    }

    #[test]
    fn heave_and_mount_match_the_closed_form_two_mass_system() {
        // quasi-steady lift K (U - z') on the heaving airplane (mass M with both nacelles) and n = 2
        // nacelles m on mounts: s^2 z (M - n m s^2 / D) + K s z = K U, D = s^2 + 2 z wn s + wn^2,
        // Fz = -m s^2 z (2 z wn s + wn^2) / D
        let inp = inputs(Vec::new(), false);
        let (fn_, zeta) = (2.0, 0.05);
        let s = station(&[(fn_, zeta, Z)]);
        let (m, _) = fz_and_base(&inp, &s);
        let k = 0.5 * inp.rho_kgm3 * inp.v_tas_ms * inp.a_per_rad * inp.planform.area_m2;
        let wn = 2.0 * std::f64::consts::PI * fn_;
        for f in [0.05, 0.5, 1.9, 2.0, 2.3, 6.0, 25.0] {
            let w = 2.0 * std::f64::consts::PI * f;
            let s1: C = (0.0, w);
            let s2 = mul(s1, s1);
            let d = (wn * wn - w * w, 2.0 * zeta * wn * w);
            let r = div(mul((2.0 * s.mass_kg, 0.0), s2), d);
            let lhs = mul(s2, (inp.mass_kg - r.0, -r.1));
            let z = div((k, 0.0), (lhs.0, lhs.1 + k * w));
            let want = mul(
                (-s.mass_kg, 0.0),
                mul(mul(s2, z), div((wn * wn, 2.0 * zeta * wn * w), d)),
            );
            near(gustdyn::response(&m, w)[2], want, 1e-8);
        }
    }

    #[test]
    fn a_stiff_mount_in_all_six_directions_is_the_rigid_mount() {
        let mut inp = inputs(Vec::new(), true);
        inp.modes.push(ModeData {
            name: "bending".into(),
            frequency_hz: 3.0,
            damping_ratio: 0.02,
            generalised_mass_kg: 1500.0,
            phi: (0..gustdyn::STRIPS)
                .map(|k| ((k as f64 + 0.5) / 40.0).powi(2))
                .collect(),
            twist: Vec::new(),
        });
        let axes: Vec<(f64, f64, [f64; 6])> = (0..6)
            .map(|d| {
                let mut shape = [0.0; 6];
                shape[d] = 1.0;
                (2000.0, 0.02, shape)
            })
            .collect();
        let s = station(&axes);
        let rigid = symmetric_terms(&s, &inp, 0.0, 0.0, (0.0, 0.0));
        let mut r = gustdyn::build(&inp);
        set_outputs(&mut r, std::slice::from_ref(&rigid));
        let mut t = [rigid];
        let m = with_mounts(gustdyn::general(&inp), std::slice::from_ref(&s), &mut t).unwrap();
        for f in [0.5, 3.0, 8.0] {
            let w = 2.0 * std::f64::consts::PI * f;
            let (a, b) = (gustdyn::response(&m, w), gustdyn::response(&r, w));
            for d in 0..6 {
                let e = (a[d].0 - b[d].0).hypot(a[d].1 - b[d].1);
                assert!(e <= 1e-4 * b[d].0.hypot(b[d].1), "{d} at {f} Hz: {e}");
            }
        }
        // continuous turbulence too
        let (a, b) = (
            crate::turbulence::a_bar(&m, inp.v_tas_ms),
            crate::turbulence::a_bar(&r, inp.v_tas_ms),
        );
        for d in 0..6 {
            assert!(
                (a[d] - b[d]).abs() <= 2e-3 * b[d],
                "{d}: {} vs {}",
                a[d],
                b[d]
            );
        }
        // gyroscopic moments take the mount rotation rates: ry (mode 4) into Mz, rz (mode 5) into My
        let u = m.n - 6;
        assert!(t[0][5].rate.contains(&(u + 4, 2000.0)));
        assert!(t[0][4].rate.contains(&(u + 5, 2000.0)));
    }

    #[test]
    fn masses_that_cannot_hold_the_nacelle_are_refused() {
        let mut inp = inputs(Vec::new(), false);
        inp.mass_kg = 2900.0;
        let s = station(&[(5.0, 0.03, Z)]);
        let mut t = [symmetric_terms(&s, &inp, 0.0, 0.0, (0.0, 0.0))];
        let m = with_mounts(gustdyn::general(&inp), std::slice::from_ref(&s), &mut t);
        assert_eq!(m.err(), Some(0));
    }

    #[test]
    fn a_cg_below_the_elastic_axis_moves_sideways_with_the_bending_slope() {
        // bending tip up rolls the section right side up (+rx); a point h below it moves outboard by
        // h slope, so Fy = -m h slope q'' and Mx = -Ix slope q''
        let mut inp = inputs(Vec::new(), false);
        inp.modes.push(ModeData {
            name: "bending".into(),
            frequency_hz: 3.0,
            damping_ratio: 0.02,
            generalised_mass_kg: 1500.0,
            phi: (0..gustdyn::STRIPS)
                .map(|k| ((k as f64 + 0.5) / 40.0).powi(2))
                .collect(),
            twist: Vec::new(),
        });
        let s = station(&[]);
        let (_, slope) = mode_at(&inp.modes[0].phi, 4.0 / 12.0, 12.0);
        assert!(slope > 0.0);
        let t = symmetric_terms(&s, &inp, 0.0, 0.0, (0.0, -1.2));
        assert_eq!(t[1].acc, [(1, -s.mass_kg * 1.2 * slope)]);
        assert_eq!(t[3].acc, [(1, -300.0 * slope)]);
        // a CG on the elastic axis does not move sideways
        let t = symmetric_terms(&s, &inp, 0.0, 0.0, (0.0, 0.0));
        assert!(t[1].acc.iter().all(|a| a.1 == 0.0));
    }

    #[test]
    fn both_senses_of_rotation_are_run() {
        // wing twist pitches the nacelle, and its mount mode also yaws it: My is an inertia moment plus
        // a gyroscopic one, not in quadrature
        let mode = ModeData {
            name: "bending".into(),
            frequency_hz: 3.0,
            damping_ratio: 0.02,
            generalised_mass_kg: 1500.0,
            phi: (0..gustdyn::STRIPS)
                .map(|k| ((k as f64 + 0.5) / 40.0).powi(2))
                .collect(),
            twist: (0..gustdyn::STRIPS)
                .map(|k| -0.05 * (k as f64 + 0.5) / 40.0)
                .collect(),
        };
        let inp = inputs(vec![mode], true);
        let response = |h: f64| {
            let mut s = station(&[(5.0, 0.03, [0.0, 0.0, 1.0, 0.0, 0.3, 0.3])]);
            s.angular_momentum = Some(h);
            let mut t = [symmetric_terms(&s, &inp, 0.0, 0.0, (0.0, 0.0))];
            let m = with_mounts(gustdyn::general(&inp), std::slice::from_ref(&s), &mut t).unwrap();
            gustdyn::response(&m, 2.0 * std::f64::consts::PI * 4.5)
        };
        let (one, other) = (response(20_000.0), response(-20_000.0));
        assert_eq!(one.len(), 12);
        for k in 0..6 {
            near(one[6 + k], other[k], 1e-12);
        }
        let size = |c: C| c.0.hypot(c.1);
        assert!((size(one[4]) / size(one[10]) - 1.0).abs() > 0.01);
    }

    #[test]
    fn mode_value_and_slope() {
        let phi: Vec<f64> = (0..40).map(|k| (k as f64 + 0.5) / 40.0 * 2.0).collect();
        // linear shape 2 eta on a 10 m semi-span: slope 0.2 per metre everywhere
        for eta in [0.0, 0.3, 0.99, 1.0] {
            let (_, s) = mode_at(&phi, eta, 10.0);
            assert!((s - 0.2).abs() < 1e-12, "{eta} {s}");
        }
    }

    #[test]
    fn governing_takes_the_largest_and_the_first_on_a_tie() {
        let p = |v: f64| {
            Some(Peak {
                value: v,
                point: "C".into(),
                v_eas_ms: 100.0,
                altitude_m: 0.0,
                h_ft: None,
                angle_deg: None,
            })
        };
        let mut r = NacelleRow {
            condition: "c".into(),
            mass_kg: 1.0,
            engines: "e".into(),
            quantity: "Fz",
            unit: "N",
            one_g: -9.8,
            computed: true,
            vertical: p(5.0),
            lateral: p(1.0),
            round_clock: p(5.0),
            pair: p(4.3),
            turbulence_vertical: p(3.0),
            turbulence_lateral: None,
        };
        assert_eq!(r.governing().unwrap().0, "vertical gust 25.341(a)");
        r.turbulence_vertical = p(6.0);
        assert_eq!(r.governing().unwrap().0, "vertical turbulence 25.341(b)");
    }
}
