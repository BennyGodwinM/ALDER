//! Lateral discrete gust of 14 CFR 25.341(a) on the vertical tail (and the body), by dynamic analysis.
//!
//! 25.341(a) (printed p. 428, 1 Jan 2017 edition) assumes "symmetrical vertical and lateral gusts in
//! level flight" with the same 1-cosine shape, gradient distances (30 to 350 ft), design velocity
//! `Uds = Uref Fg (H/350)^(1/6)` and reference velocities as the vertical gust; AC 25.341-1 (12/12/14)
//! para 6.2.1 to 6.2.3 and 7.6.1 describe the lateral analysis as a separate, antisymmetric one.
//!
//! Model: the rigid airplane with two degrees of freedom, sway `y` (mass `m`) and yaw `psi` (inertia
//! `Izz`), flying at constant speed. A strip of the vertical tail at distance `l` ahead of the CG sees the
//! lateral relative flow `W = U - y' - l psi' + V psi` (gust velocity `U` toward +y, nose right = `psi > 0`),
//! so the fin side force per unit span is `kappa c W` with `kappa = rho V a_v eta_v s / 2`, the fin
//! lift-curve slope `a_v` (Helmbold or the rudder's `cl_alpha_per_rad`), the dynamic pressure ratio `eta_v`
//! and the sidewash factor `s`. Optionally the body (fuselage, nacelles, wing) adds a side force slope at
//! the point where its yaw-moment slope puts it. The lift lag of the fin follows the same indicial
//! functions as the wing (`gustdyn`, AC 25.341-1 para 7.4.2), and the gust reaches the fin later than
//! the nose or the body by the travel time `(x_fin - x_ref)/V`: the gust input of each surface is the
//! gust delayed by the distance of its aerodynamic centre behind the most forward one (AC 25.341-1 para 7.4.3). The
//! loads are the increments of the fin over level flight (the lateral 1 g load is zero): the net side force (shear)
//! and the bending moment at the fin root, with the inertia relief of the fin mass items that have a
//! `spanwise` range along the fin, and the aerodynamic torque about the elastic axis, plus the
//! lateral load factor at the CG.
//!
//! With a wing the model also has roll: the dihedral effect, roll damping and the antisymmetric wing modes
//! (see [`build_model`]).
//!
//! NOT modelled: the wing's own yawing moments due to roll and yaw rate and rolling moment due to yaw rate,
//! gravity (no spiral mode), products of inertia, fuselage flexibility, rudder deflection and stability
//! augmentation, three-dimensional unsteady aerodynamics,
//! the tail's sidewash lag, the fin torque due to the apparent mass and the centre of pressure shift of unsteady
//! lift, and the combined vertical and lateral (round-the-clock) gust. The result is a preliminary
//! dynamic analysis, not a means of compliance with 25.341(a).

use crate::atmosphere::isa;
use crate::contract::{Contract, Issue, SurfaceKind};
use crate::gust25::{fg_at, flight_profile, speed_points, uds_fps, Trim1g};
use crate::gustdyn::{
    self, GenCoord, GenGroup, GenInputs, GenOutKind, GenOutput, GenStrip, ModeData, Model,
    Planform, KUESSNER, WAGNER,
};
use crate::gustnacelle::NacelleRow;
use crate::loading::{conditions, Condition};
use crate::tail::{helmbold_slope, inertias};
use crate::units::*;
use crate::vn::{err, warn, PointKind};
use crate::vn25::uref_fps;

/// The clauses of the six-component nacelle loads.
pub const NACELLE_CLAUSE_SET: &str = "14 CFR 25.341(a), (b), (c) and 25.371 (14 CFR edition of 1 Jan 2017), AC 25.341-1: nacelle loads of wing-mounted engines on modal strip models; not a full means of compliance";

pub const CLAUSE_SET: &str = "14 CFR 25.341(a) lateral discrete gust (14 CFR edition of 1 Jan 2017): 1-cosine gust on an airplane in sway, yaw and roll with the vertical tail and wing loaded by indicial unsteady lift; preliminary, not a 25.341 compliance method";

/// Strips along the height of the vertical tail.
pub const FIN_STRIPS: usize = 10;

/// Elastic axis position (fraction of chord) assumed when the surface does not give one.
pub const DEFAULT_ELASTIC_AXIS: f64 = 0.40;

#[derive(Clone, Debug, PartialEq)]
pub struct FinData {
    pub area_m2: f64,
    pub height_m: f64,
    pub taper: f64,
    pub sweep_le_rad: f64,
    pub root_le_x_m: f64,
    /// Height of the fin root leading edge (m).
    pub root_le_z_m: f64,
    /// Effective lift-curve slope (with the dynamic pressure ratio and sidewash factor) per radian.
    pub a_per_rad: f64,
    pub elastic_axis_frac: f64,
    /// Fin mass at each strip (kg), `None` without a fin mass item.
    pub mass_per_strip_kg: Option<Vec<f64>>,
}

impl FinData {
    fn root_chord(&self) -> f64 {
        2.0 * self.area_m2 / (self.height_m * (1.0 + self.taper))
    }
    fn chord(&self, eta: f64) -> f64 {
        self.root_chord() * (1.0 - (1.0 - self.taper) * eta)
    }
    /// x of the aerodynamic centre (quarter chord) of the whole fin (m).
    pub fn x_ac(&self) -> f64 {
        let l = self.taper;
        let cr = self.root_chord();
        let mac = 2.0 / 3.0 * cr * (1.0 + l + l * l) / (1.0 + l);
        let s_mac = self.height_m / 3.0 * (1.0 + 2.0 * l) / (1.0 + l);
        self.root_le_x_m + s_mac * self.sweep_le_rad.tan() + 0.25 * mac
    }
}

/// Wing data for the roll degree of freedom and the antisymmetric wing modes of the lateral gust.
#[derive(Clone, Debug, PartialEq)]
pub struct WingLat {
    /// Roll moment of inertia about the CG (kg m2).
    pub ixx_kgm2: f64,
    pub planform: gustdyn::Planform,
    pub sweep_le_rad: f64,
    pub root_le_x_m: f64,
    /// x of the wing aerodynamic centre (m), for the gust arrival time.
    pub x_ac_m: f64,
    /// Whole-airplane (symmetric) lift-curve slope per radian. The wing strips use it reduced by
    /// [`antisymmetric_lift_factor`], because all their loading here is antisymmetric.
    pub a_per_rad: f64,
    /// Effective dihedral angle for the lateral gust (rad).
    pub dihedral_eff_rad: f64,
    /// Wing mass of one wing at each of the strips (kg), `None` without a spanwise wing item.
    pub mass_per_strip_kg: Option<Vec<f64>>,
    /// Antisymmetric elastic modes, shape at the wing strips.
    pub modes: Vec<gustdyn::ModeData>,
    /// Wing torsion, as in the symmetric model: the twist of the modes acts on the lift and the wing root
    /// torque is an output.
    pub torsion: Option<gustdyn::TorsionGeometry>,
}

/// Ratio of the lift-curve slope of an antisymmetric (rolling) load to that of the symmetric load on the
/// same wing, `(A + 2 cos L) / (A + 4 cos L)`, with `A` the aspect ratio and `L` the quarter-chord sweep.
///
/// Lifting-line theory adapted to swept wings (Toll and Queijo, NACA TN 1581, 1948): the symmetric slope is
/// `A a0 cos L / (A + 2 cos L)` (eq. 6, p. 9) and the slope in roll, where the induced angle goes with the
/// aspect ratio of one wing panel, `A a0 cos L / (A + 4 cos L)` (p. 16; eq. 27, p. 17).
pub fn antisymmetric_lift_factor(planform: &gustdyn::Planform, sweep_le_rad: f64) -> f64 {
    let (a, l) = (
        planform.span_m * planform.span_m / planform.area_m2,
        planform.taper,
    );
    let c = (sweep_le_rad.tan() - (1.0 - l) / (a * (1.0 + l)))
        .atan()
        .cos();
    (a + 2.0 * c) / (a + 4.0 * c)
}

/// Geometry and aerodynamics of the vertical tail and body for one loading condition.
#[derive(Clone, Debug, PartialEq)]
pub struct LatAirplane {
    pub mass_kg: f64,
    pub izz_kgm2: f64,
    /// CG position along x and the height of the roll axis (m).
    pub x_cg_m: f64,
    pub z_cg_m: f64,
    pub fin: FinData,
    /// Lateral bending modes of the vertical tail, shape at the fin strips.
    pub fin_modes: Vec<gustdyn::ModeData>,
    /// Side force slope (per rad, on the reference area) and the distance ahead of the CG where it acts (m).
    pub body: Option<(f64, f64, f64)>,
    /// Roll and the antisymmetric wing; `None` leaves the airplane with sway and yaw only.
    pub wing: Option<WingLat>,
    /// A wing-mounted engine for the `nacelle_force_y` output.
    pub nacelle: Option<LatNacelle>,
}

/// A wing-mounted engine, for the side force at its nacelle centre of gravity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LatNacelle {
    pub mass_kg: f64,
    /// Distance behind the airplane CG and height above it (m).
    pub arm_m: f64,
    pub up_m: f64,
    /// Span station (m from the centreline).
    pub y_m: f64,
    /// Height above the elastic axis of the wing at that station (m), used with the bending slope.
    pub above_ea_m: f64,
}

/// Mean aerodynamic chord of a trapezoidal surface from its root chord and taper ratio.
fn mean_chord(root: f64, taper: f64) -> f64 {
    2.0 / 3.0 * root * (1.0 + taper + taper * taper) / (1.0 + taper)
}

fn fin_leading_edge_x(f: &FinData) -> f64 {
    f.x_ac() - 0.25 * mean_chord(f.root_chord(), f.taper)
}

fn wing_leading_edge_x(w: &WingLat) -> f64 {
    let p = &w.planform;
    let root = 2.0 * p.area_m2 / (p.span_m * (1.0 + p.taper));
    w.x_ac_m - 0.25 * mean_chord(root, p.taper)
}

/// x of the point where the gust is at time zero of the unsteady lateral model: the most forward of the fin and
/// wing leading edges (mean chord) and the body force point.
fn gust_reference_x(ap: &LatAirplane) -> f64 {
    let body = ap.body.map(|(_, _, ahead_m)| ap.x_cg_m - ahead_m);
    [
        Some(fin_leading_edge_x(&ap.fin)),
        ap.wing.as_ref().map(wing_leading_edge_x),
        body,
    ]
    .into_iter()
    .flatten()
    .fold(f64::INFINITY, f64::min)
}

/// The symmetric model counts time from the most forward wing leading edge, the lateral one from
/// [`gust_reference_x`]. Delay the one whose reference is further forward, so that one gust crosses both.
pub(crate) fn align_gust_clocks(
    ap: &LatAirplane,
    v_tas: f64,
    vertical: &mut Model,
    lateral: &mut Model,
) {
    let Some(w) = &ap.wing else { return };
    let tan = w.sweep_le_rad.tan();
    let vertical_x = w
        .planform
        .eta()
        .iter()
        .map(|e| w.root_le_x_m + e * 0.5 * w.planform.span_m * tan)
        .fold(f64::INFINITY, f64::min);
    let offset = (gust_reference_x(ap) - vertical_x) / v_tas;
    if offset > 0.0 {
        lateral.delay_gust(offset);
    } else {
        vertical.delay_gust(-offset);
    }
}

/// Build the lateral model of an airplane at a flight condition. `unsteady` selects the indicial lift lag and
/// the gust arrival delay; without it the lift is quasi-steady and the gust acts everywhere at once.
///
/// Coordinates: sway `y`, yaw `psi` (nose right), then with a wing the roll `phi` (right wing down) and its
/// antisymmetric elastic modes, then the fin bending modes. The wing strips (right wing, with the
/// antisymmetric pairing of the left wing) see the vertical flow `-Gamma (U - y' - l psi' + V psi)` of the
/// dihedral effect (`Gamma` the effective dihedral, `l` the strip's distance ahead of the CG) plus the roll and
/// mode velocities; the fin strips the lateral flow `U - y' - l psi' + V psi - z phi'` (a fin point at height
/// `z` above the roll axis moves `z phi` to the right).
pub fn build_model(ap: &LatAirplane, rho: f64, v_tas: f64, unsteady: bool) -> Model {
    gustdyn::build_general(&general(ap, rho, v_tas, unsteady))
}

/// The coordinates, strips and outputs of [`build_model`].
pub(crate) fn general(ap: &LatAirplane, rho: f64, v_tas: f64, unsteady: bool) -> GenInputs {
    let f = &ap.fin;
    let n = FIN_STRIPS;
    let nwm = ap.wing.as_ref().map_or(0, |w| w.modes.len());
    let nfm = ap.fin_modes.len();
    let has_wing = ap.wing.is_some();
    let nc = 2 + if has_wing { 1 + nwm } else { 0 } + nfm;
    let i_phi = 2;
    let i_wm = |j: usize| 3 + j;
    let i_fm = |j: usize| 2 + if has_wing { 1 + nwm } else { 0 } + j;
    let w = f.height_m / n as f64;
    let eta: Vec<f64> = (0..n).map(|k| (k as f64 + 0.5) / n as f64).collect();
    let chord: Vec<f64> = eta.iter().map(|&e| f.chord(e)).collect();
    let s_pos: Vec<f64> = eta.iter().map(|&e| e * f.height_m).collect();
    let x_ac: Vec<f64> = (0..n)
        .map(|k| f.root_le_x_m + s_pos[k] * f.sweep_le_rad.tan() + 0.25 * chord[k])
        .collect();
    let x_ea: Vec<f64> = (0..n)
        .map(|k| f.root_le_x_m + s_pos[k] * f.sweep_le_rad.tan() + f.elastic_axis_frac * chord[k])
        .collect();
    let fin_strips: Vec<GenStrip> = (0..n)
        .map(|k| {
            let mut shape = vec![0.0; nc];
            let mut angle = vec![0.0; nc];
            shape[0] = 1.0;
            shape[1] = ap.x_cg_m - x_ac[k];
            angle[1] = -1.0;
            if has_wing {
                shape[i_phi] = f.root_le_z_m + s_pos[k] - ap.z_cg_m;
            }
            for (j, m) in ap.fin_modes.iter().enumerate() {
                shape[i_fm(j)] = m.phi[k];
            }
            GenStrip {
                width_m: w,
                chord_m: chord[k],
                shape,
                wash_shape: None,
                angle,
                mass_kg: f.mass_per_strip_kg.as_ref().map_or(0.0, |m| m[k]),
                torsion: None,
            }
        })
        .collect();
    let mut coords = vec![
        GenCoord {
            mass: ap.mass_kg,
            freq_hz: 0.0,
            zeta: 0.0,
        },
        GenCoord {
            mass: ap.izz_kgm2,
            freq_hz: 0.0,
            zeta: 0.0,
        },
    ];
    if let Some(wg) = &ap.wing {
        coords.push(GenCoord {
            mass: wg.ixx_kgm2,
            freq_hz: 0.0,
            zeta: 0.0,
        });
        coords.extend(wg.modes.iter().map(|m| GenCoord {
            mass: m.generalised_mass_kg,
            freq_hz: m.frequency_hz,
            zeta: m.damping_ratio,
        }));
    }
    coords.extend(ap.fin_modes.iter().map(|m| GenCoord {
        mass: m.generalised_mass_kg,
        freq_hz: m.frequency_hz,
        zeta: m.damping_ratio,
    }));
    let mut groups = vec![GenGroup {
        a_per_rad: f.a_per_rad,
        gust_gain: 1.0,
        delay_s: 0.0,
        unsteady,
        strips: fin_strips,
        extra_wash: None,
    }];
    // x of each group for the gust arrival: the leading edge of its mean chord (the body is a point)
    let mut x_groups = vec![fin_leading_edge_x(f)];
    let mut body_group = None;
    if let Some((cy, ref_m2, ahead_m)) = ap.body {
        let mut shape = vec![0.0; nc];
        let mut angle = vec![0.0; nc];
        shape[0] = 1.0;
        shape[1] = ahead_m;
        angle[1] = -1.0;
        body_group = Some(groups.len());
        x_groups.push(ap.x_cg_m - ahead_m);
        groups.push(GenGroup {
            a_per_rad: cy,
            gust_gain: 1.0,
            delay_s: 0.0,
            unsteady: false,
            strips: vec![GenStrip {
                width_m: 1.0,
                chord_m: ref_m2,
                shape,
                wash_shape: None,
                angle,
                mass_kg: 0.0,
                torsion: None,
            }],
            extra_wash: None,
        });
    }
    let mut wing_group = None;
    let mut wing_y: Vec<f64> = Vec::new();
    if let Some(wg) = &ap.wing {
        let pf = &wg.planform;
        let weta = pf.eta();
        wing_y = weta.iter().map(|&e| e * 0.5 * pf.span_m).collect();
        let g = wg.dihedral_eff_rad;
        let strips: Vec<GenStrip> = (0..gustdyn::STRIPS)
            .map(|k| {
                let c = pf.chord(weta[k]);
                let xk = wg.root_le_x_m + wing_y[k] * wg.sweep_le_rad.tan() + 0.25 * c;
                let ahead = ap.x_cg_m - xk;
                let mut shape = vec![0.0; nc];
                let mut wash = vec![0.0; nc];
                let mut angle = vec![0.0; nc];
                // right-wing representative: lift up is a force that rolls the airplane left (negative phi)
                shape[i_phi] = -wing_y[k];
                wash[i_phi] = -wing_y[k];
                wash[0] = -g;
                wash[1] = -g * ahead;
                angle[1] = g;
                for (j, m) in wg.modes.iter().enumerate() {
                    shape[i_wm(j)] = m.phi[k];
                    wash[i_wm(j)] = m.phi[k];
                }
                let torsion = wg.torsion.as_ref().map(|t| {
                    let mut twist = vec![0.0; nc];
                    for (j, m) in wg.modes.iter().enumerate() {
                        twist[i_wm(j)] = m.twist.get(k).copied().unwrap_or(0.0);
                    }
                    let (s1, s2) = t
                        .mass_moments
                        .as_ref()
                        .map_or((0.0, 0.0), |m| (m.0[k], m.1[k]));
                    let own = t.own_inertia.as_ref().map_or(0.0, |v| v[k]);
                    gustdyn::StripTorsion {
                        twist,
                        pitch: Vec::new(),
                        ea_frac: t.ea_frac,
                        ac_frac: t.ac_frac,
                        mass_moment_kgm: s1,
                        mass_inertia_kgm2: s2 + own,
                    }
                });
                GenStrip {
                    width_m: pf.span_m / gustdyn::STRIPS as f64,
                    chord_m: c,
                    shape,
                    wash_shape: Some(wash),
                    angle,
                    mass_kg: wg.mass_per_strip_kg.as_ref().map_or(0.0, |m| m[k]),
                    torsion,
                }
            })
            .collect();
        wing_group = Some(groups.len());
        x_groups.push(wing_leading_edge_x(wg));
        groups.push(GenGroup {
            a_per_rad: wg.a_per_rad * antisymmetric_lift_factor(pf, wg.sweep_le_rad),
            gust_gain: -g,
            delay_s: 0.0,
            unsteady,
            strips,
            extra_wash: None,
        });
    }
    if unsteady {
        // The gust reaches each surface after it has passed the most forward one.
        let x_ref = gust_reference_x(ap);
        groups[0].delay_s = (x_groups[0] - x_ref) / v_tas;
        if let Some(b) = body_group {
            groups[b].delay_s = (x_groups[b] - x_ref) / v_tas;
        }
        if let (Some(wi), Some(wg)) = (wing_group, &ap.wing) {
            groups[wi].delay_s = (wing_leading_edge_x(wg) - x_ref) / v_tas;
        }
    }
    let zero = vec![0.0; n];
    let torque: Vec<f64> = (0..n).map(|k| x_ac[k] - x_ea[k]).collect();
    let mut outputs = vec![
        GenOutput {
            name: "n_y",
            unit: "g",
            kind: GenOutKind::CoordAcc {
                coord: 0,
                scale: 1.0 / G0,
            },
        },
        GenOutput {
            name: "yaw_accel",
            unit: "rad/s2",
            kind: GenOutKind::CoordAcc {
                coord: 1,
                scale: 1.0,
            },
        },
    ];
    if let Some(e) = ap.nacelle {
        // lateral acceleration of the nacelle centre of gravity: sway, the yaw and roll lever arms, and
        // the roll of the wing section with the bending slope
        let m_e = e.mass_kg;
        let mut terms = vec![(0, m_e), (1, -m_e * e.arm_m)];
        if let Some(w) = &ap.wing {
            terms.push((i_phi, m_e * e.up_m));
            let semi = 0.5 * w.planform.span_m;
            for (j, m) in w.modes.iter().enumerate() {
                let slope = crate::gustnacelle::mode_at(&m.phi, (e.y_m / semi).min(1.0), semi).1;
                terms.push((i_wm(j), -m_e * slope * e.above_ea_m));
            }
        }
        outputs.push(GenOutput {
            name: "nacelle_force_y",
            unit: "N",
            kind: GenOutKind::CoordAccSum(terms),
        });
    }
    if has_wing {
        outputs.push(GenOutput {
            name: "roll_accel",
            unit: "rad/s2",
            kind: GenOutKind::CoordAcc {
                coord: i_phi,
                scale: 1.0,
            },
        });
    }
    outputs.extend([
        GenOutput {
            name: "fin_shear",
            unit: "N",
            kind: GenOutKind::Strips {
                group: 0,
                lift_w: vec![1.0; n],
                mass_w: vec![1.0; n],
            },
        },
        GenOutput {
            name: "fin_bending",
            unit: "N m",
            kind: GenOutKind::Strips {
                group: 0,
                lift_w: s_pos.clone(),
                mass_w: s_pos,
            },
        },
        GenOutput {
            name: "fin_torque",
            unit: "N m",
            kind: GenOutKind::Strips {
                group: 0,
                lift_w: torque,
                mass_w: zero,
            },
        },
    ]);
    if let Some(wi) = wing_group {
        let ns = gustdyn::STRIPS;
        outputs.push(GenOutput {
            name: "wing_root_shear",
            unit: "N",
            kind: GenOutKind::Strips {
                group: wi,
                lift_w: vec![0.5; ns],
                mass_w: vec![1.0; ns],
            },
        });
        outputs.push(GenOutput {
            name: "wing_root_bending",
            unit: "N m",
            kind: GenOutKind::Strips {
                group: wi,
                lift_w: wing_y.iter().map(|y| 0.5 * y).collect(),
                mass_w: wing_y,
            },
        });
        let torque = ap.wing.as_ref().and_then(|w| {
            let t = w.torsion.as_ref()?;
            (w.mass_per_strip_kg.is_some() && t.own_inertia.is_some()).then_some((w, t))
        });
        if let Some((w, t)) = torque {
            let points = t
                .points
                .iter()
                .map(|p| {
                    let k = ((p.eta * ns as f64) as usize).min(ns - 1);
                    let (mut z, mut twist) = (vec![0.0; nc], vec![0.0; nc]);
                    // the right wing, where an upward displacement is a negative roll angle
                    z[i_phi] = -p.eta * 0.5 * w.planform.span_m;
                    for (j, m) in w.modes.iter().enumerate() {
                        let psi = m.twist.get(k).copied().unwrap_or(0.0);
                        z[i_wm(j)] = m.phi[k] - psi * p.aft_of_ea_m;
                        twist[i_wm(j)] = psi;
                    }
                    gustdyn::TorquePoint {
                        mass_kg: p.mass_kg,
                        aft_of_ea_m: p.aft_of_ea_m,
                        z,
                        twist,
                        twist_inertia_kgm2: p.pitch_inertia_kgm2 + p.mass_kg * p.above_ea_m.powi(2),
                        pitch: Vec::new(),
                        pitch_inertia_kgm2: 0.0,
                    }
                })
                .collect();
            outputs.push(GenOutput {
                name: "wing_root_torsion",
                unit: "N m",
                kind: GenOutKind::Torsion {
                    groups: vec![wi],
                    cos_sweep: t.cos_sweep_ea,
                    points,
                },
            });
        }
    }
    GenInputs {
        rho_kgm3: rho,
        v_tas_ms: v_tas,
        coords,
        groups,
        outputs,
    }
}

/// One load quantity of the lateral gust at one speed point: the governing altitude and the critical
/// gradient distance, with the unsteady model and, for comparison, quasi-steady lift with the gust everywhere at once.
#[derive(Clone, Debug, PartialEq)]
pub struct LatChannel {
    pub altitude_m: f64,
    pub uref_fps: f64,
    pub fg: f64,
    pub result: gustdyn::ChannelResult,
    pub quasi_steady: gustdyn::ChannelResult,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LatRow {
    pub condition: String,
    pub mass_kg: f64,
    pub izz_kgm2: f64,
    /// `source` of the antisymmetric and fin modes used, empty for the rigid airplane.
    pub modes_source: String,
    /// "B", "C" or "D".
    pub label: String,
    pub v_eas_ms: f64,
    pub channels: Vec<LatChannel>,
}

/// Multi-axis gust combination of one wing root load at one speed point, 25.341(c) and AC 25.341-1 para 6.2.4.2.
#[derive(Clone, Debug, PartialEq)]
pub struct MultiAxisRow {
    pub condition: String,
    pub label: String,
    pub v_eas_ms: f64,
    pub quantity: &'static str,
    pub unit: &'static str,
    /// Separately tuned vertical and lateral limit increments `L_V` and `L_L`.
    pub vertical: f64,
    pub lateral: f64,
    /// `0.85 sqrt(L_V^2 + L_L^2)`.
    pub combined: f64,
}

/// Continuous lateral turbulence of one load quantity at one speed point (25.341(b)): the governing altitude.
/// Vertical and lateral wing-root outputs combined by [`compute_round_clock`]: (vertical output, lateral output, name, unit).
const ROUND_QUANTITIES: [(&str, &str, &str, &str); 3] = [
    ("root_shear", "wing_root_shear", "wing_root_shear", "N"),
    (
        "root_bending",
        "wing_root_bending",
        "wing_root_bending",
        "N m",
    ),
    // only with mode twist
    (
        "root_torsion",
        "wing_root_torsion",
        "wing_root_torsion",
        "N m",
    ),
];

/// Continuous lateral turbulence of one load quantity at one speed point (25.341(b)): the governing altitude.
#[derive(Clone, Debug, PartialEq)]
pub struct LatTurbChannel {
    pub name: &'static str,
    pub unit: &'static str,
    pub altitude_m: f64,
    pub fg: f64,
    /// Limit turbulence intensity (ft/s TAS).
    pub u_sigma_fps: f64,
    /// RMS ratio of the load to the turbulence velocity (unit per ft/s).
    pub a_bar: f64,
    /// `U_sigma A_bar`: the limit increment, positive and negative.
    pub limit_increment: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LatTurbRow {
    pub condition: String,
    pub mass_kg: f64,
    pub modes_source: String,
    /// "B", "C", "CD" (halfway between VC and VD) or "D".
    pub label: String,
    pub v_eas_ms: f64,
    pub channels: Vec<LatTurbChannel>,
}

/// Round-the-clock gust (25.341(a), AC 25.341-1 para 6.2.3) of one wing root load at one speed point: a single
/// gust of the design velocity at any angle in the plane normal to the flight path, with its vertical and lateral
/// components sharing the gradient distance and the start. The combined load is the peak over time and gust angle.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundClockRow {
    pub condition: String,
    pub label: String,
    pub v_eas_ms: f64,
    pub quantity: &'static str,
    pub unit: &'static str,
    pub altitude_m: f64,
    pub h_ft: f64,
    pub uds_fps: f64,
    /// Peak of the purely vertical gust at the same `H` and altitude, and of the purely lateral one.
    pub vertical: f64,
    pub lateral: f64,
    /// `max over t of sqrt(P_V(t)^2 + P_L(t)^2)`: the limit increment of the round-the-clock gust.
    pub combined: f64,
    /// Gust angle from the vertical (deg, 0 = vertical up, 90 = lateral) at the peak.
    pub angle_deg: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LatResult {
    /// Discrete lateral gust rows with each speed-control device extended (25.373(a)).
    pub devices: Vec<LatDeviceRow>,
    /// Lateral turbulence rows with each speed-control device extended, only from [`compute_turbulence`].
    pub turbulence_devices: Vec<LatTurbDeviceRow>,
    /// Round-the-clock rows, only from [`compute_round_clock`].
    pub round_clock: Vec<RoundClockRow>,
    /// Lateral continuous turbulence rows, only from [`compute_turbulence`].
    pub turbulence: Vec<LatTurbRow>,
    pub multi_axis: Vec<MultiAxisRow>,
    /// Six-component nacelle loads of the wing engines, only from [`compute_nacelle`].
    pub nacelle: Vec<NacelleRow>,
    pub clause_set: String,
    pub fg_sea_level: f64,
    pub zmo_m: f64,
    pub unsteady: bool,
    pub rows: Vec<LatRow>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

/// Lateral discrete gust with a speed-control device extended (25.373(a)).
#[derive(Clone, Debug, PartialEq)]
pub struct LatDeviceRow {
    pub device: String,
    /// Increments over level flight. Point "DD" is the device's maximum speed.
    pub row: LatRow,
    /// The wing root loads in level flight with the device extended.
    pub one_g: Trim1g,
}

/// Lateral continuous turbulence with a speed-control device extended (25.373(a)).
#[derive(Clone, Debug, PartialEq)]
pub struct LatTurbDeviceRow {
    pub device: String,
    pub row: LatTurbRow,
    pub one_g: Trim1g,
}

/// The airplane of the lateral model with a speed-control device extended.
fn with_device(ap: &LatAirplane, d: &crate::contract::SpeedDevice, fin_factor: f64) -> LatAirplane {
    let mut ap = ap.clone();
    if let Some(a) = d.directional.and_then(|x| x.fin_cl_alpha_per_rad) {
        ap.fin.a_per_rad = a * fin_factor;
    }
    if let (Some(a), Some(w)) = (d.cl_alpha_per_rad, ap.wing.as_mut()) {
        w.a_per_rad = a;
    }
    ap
}

/// The lateral airplane with the wing and fin lift-curve slopes at the Mach number of `v_eas_ms` and
/// altitude `h_m` (unchanged without `[compressibility]`). The body side force is the designer's.
pub(crate) fn at_mach(c: &Contract, ap: &LatAirplane, v_eas_ms: f64, h_m: f64) -> LatAirplane {
    let mut ap = ap.clone();
    ap.fin.a_per_rad *= crate::flight_effects::tail_ratio_at(c, v_eas_ms, h_m);
    if let Some(w) = ap.wing.as_mut() {
        w.a_per_rad *= crate::flight_effects::wing_slope_ratio(c, v_eas_ms, h_m);
        if let Some(t) = w.torsion.as_mut() {
            t.ac_frac = crate::gust25::wing_ac_frac_at(c, v_eas_ms, h_m);
        }
    }
    ap
}

/// The altitude, if any, at which the twisting antisymmetric modes make the lateral model unstable
/// (see [`gustdyn::unstable`]).
fn unstable_altitude(
    c: &Contract,
    ap: &LatAirplane,
    alts: &[f64],
    v_eas: f64,
    unsteady: &[bool],
) -> Option<f64> {
    let twisting = ap
        .wing
        .as_ref()
        .is_some_and(|w| w.modes.iter().any(|m| m.twist.iter().any(|x| *x != 0.0)));
    if !twisting {
        return None;
    }
    alts.iter().copied().find(|&h| {
        let iso = isa(h);
        let v_tas = v_eas / (iso.density_kgm3 / crate::atmosphere::RHO0).sqrt();
        let flex = at_mach(c, ap, v_eas, h);
        let mut rigid = flex.clone();
        rigid.fin_modes.clear();
        if let Some(w) = rigid.wing.as_mut() {
            w.modes.clear();
        }
        unsteady.iter().any(|&u| {
            gustdyn::unstable(
                &build_model(&flex, iso.density_kgm3, v_tas, u),
                &build_model(&rigid, iso.density_kgm3, v_tas, u),
            )
        })
    })
}

/// The altitudes and the alleviation data shared by every evaluation.
struct Profile<'a> {
    c: &'a Contract,
    alts: &'a [f64],
    fg0: f64,
    zmo_ft: f64,
    unsteady: bool,
}

/// Tuned discrete lateral gust at one speed: the governing altitude of every quantity.
fn discrete_channels(ap: &LatAirplane, p: &Profile, v_eas: f64, factor: f64) -> Vec<LatChannel> {
    let mut best: Vec<Option<LatChannel>> = Vec::new();
    for &h in p.alts {
        let iso = isa(h);
        let sigma = iso.density_kgm3 / crate::atmosphere::RHO0;
        let v_tas = v_eas / sigma.sqrt();
        let uref = uref_fps(m_to_ft(h)) * factor;
        let fg = fg_at(p.fg0, m_to_ft(h), p.zmo_ft);
        let tune = |m: &Model| gustdyn::tune(m, v_tas, uref, fg, sigma, uds_fps);
        let ap = at_mach(p.c, ap, v_eas, h);
        let main = tune(&build_model(&ap, iso.density_kgm3, v_tas, p.unsteady));
        let simple = tune(&build_model(&ap, iso.density_kgm3, v_tas, false));
        if best.is_empty() {
            best = vec![None; main.len()];
        }
        for (i, (m, s)) in main.into_iter().zip(simple).enumerate() {
            if best[i].as_ref().is_none_or(|b| m.peak() > b.result.peak()) {
                best[i] = Some(LatChannel {
                    altitude_m: h,
                    uref_fps: uref,
                    fg,
                    result: m,
                    quasi_steady: s,
                });
            }
        }
    }
    best.into_iter().flatten().collect()
}

/// Continuous lateral turbulence at one speed: the governing altitude of every quantity.
fn turbulence_channels(
    ap: &LatAirplane,
    p: &Profile,
    v_eas: f64,
    factor: f64,
) -> Vec<LatTurbChannel> {
    let mut best: Vec<Option<LatTurbChannel>> = Vec::new();
    for &h in p.alts {
        let iso = isa(h);
        let sigma = iso.density_kgm3 / crate::atmosphere::RHO0;
        let v_tas = v_eas / sigma.sqrt();
        let fg = fg_at(p.fg0, m_to_ft(h), p.zmo_ft);
        let u_sigma = crate::turbulence::u_sigma_ref_fps(m_to_ft(h)) * fg * factor;
        let ap = at_mach(p.c, ap, v_eas, h);
        let model = build_model(&ap, iso.density_kgm3, v_tas, p.unsteady);
        let ab = crate::turbulence::a_bar(&model, v_tas);
        if best.is_empty() {
            best = vec![None; ab.len()];
        }
        for (i, slot) in best.iter_mut().enumerate() {
            let ch = LatTurbChannel {
                name: model.outputs[i].name,
                unit: model.outputs[i].unit,
                altitude_m: h,
                fg,
                u_sigma_fps: u_sigma,
                a_bar: ab[i],
                limit_increment: u_sigma * ab[i],
            };
            if slot
                .as_ref()
                .is_none_or(|b| ch.limit_increment > b.limit_increment)
            {
                *slot = Some(ch);
            }
        }
    }
    best.into_iter().flatten().collect()
}

/// Mass of the items spread along the fin at each strip (kg), `None` when no item has a `spanwise` range on it.
fn fin_mass_per_strip(
    c: &Contract,
    cond: &Condition,
    fin: &crate::contract::Surface,
    fd: &FinData,
) -> Option<Vec<f64>> {
    let n = FIN_STRIPS;
    let eta: Vec<f64> = (0..n).map(|k| (k as f64 + 0.5) / n as f64).collect();
    let mut out = vec![0.0; n];
    let mut any = false;
    for &(i, mass) in &cond.items {
        let it = &c.mass.items[i];
        let Some(sp) = &it.spanwise else { continue };
        if sp.surface != fin.name {
            continue;
        }
        let ks: Vec<usize> = (0..n)
            .filter(|&k| eta[k] >= sp.eta_start && eta[k] <= sp.eta_end)
            .collect();
        if ks.is_empty() {
            continue;
        }
        let tot: f64 = ks.iter().map(|&k| fd.chord(eta[k])).sum();
        for &k in &ks {
            out[k] += mass * fd.chord(eta[k]) / tot;
        }
        any = true;
    }
    any.then_some(out)
}

/// Roll inertia about the CG of a condition from the mass items (kg m2).
fn ixx_from_items(c: &Contract, cond: &Condition) -> f64 {
    cond.items
        .iter()
        .map(|&(i, mass)| {
            let it = &c.mass.items[i];
            let (dy, dz) = (
                it.position_m[1] - cond.cg_m[1],
                it.position_m[2] - cond.cg_m[2],
            );
            mass * (dy * dy + dz * dz) + it.inertia_kgm2.map_or(0.0, |o| o[0] * cond.fraction(c, i))
        })
        .sum()
}

/// Antisymmetric modes for `condition` on `surface`: the entry named for it, else the one without a condition.
fn lat_modes<'a>(
    c: &'a Contract,
    condition: &str,
    surface: &str,
) -> Option<&'a crate::contract::FlexibleModel> {
    use crate::contract::ModeSymmetry;
    let is = |m: &&crate::contract::FlexibleModel| {
        m.symmetry == ModeSymmetry::Antisymmetric
            && m.surface.as_deref().map_or(
                c.surfaces
                    .iter()
                    .any(|s| s.name == surface && s.kind == SurfaceKind::Wing),
                |n| n == surface,
            )
    };
    c.flexible
        .iter()
        .filter(is)
        .find(|m| m.condition.as_deref() == Some(condition))
        .or_else(|| c.flexible.iter().filter(is).find(|m| m.condition.is_none()))
}

pub fn compute(c: &Contract) -> Result<LatResult, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c))
}

fn compute_rules(c: &Contract) -> Result<LatResult, Vec<Issue>> {
    compute_with(c, true, Run::Gust)
}

/// As [`compute`] with quasi-steady lift and no gust delay as the primary result.
pub fn compute_quasi_steady(c: &Contract) -> Result<LatResult, Vec<Issue>> {
    crate::basis::finish(c, compute_quasi_steady_rules(c))
}

fn compute_quasi_steady_rules(c: &Contract) -> Result<LatResult, Vec<Issue>> {
    compute_with(c, false, Run::Gust)
}

/// As [`compute`] (or the quasi-steady run) and with the multi-axis combination of the wing root loads of
/// 25.341(c) added, which needs the vertical gust analysis of the same wing as well.
pub fn compute_multi_axis(c: &Contract, unsteady: bool) -> Result<LatResult, Vec<Issue>> {
    crate::basis::finish(c, compute_multi_axis_rules(c, unsteady))
}

fn compute_multi_axis_rules(c: &Contract, unsteady: bool) -> Result<LatResult, Vec<Issue>> {
    compute_with(c, unsteady, Run::MultiAxis)
}

/// Continuous lateral turbulence of 25.341(b): `P = P_1g +/- U_sigma A_bar` on the lateral model, with
/// the same von Karman spectrum and `U_sigma` as the vertical analysis of [`crate::turbulence`]. The
/// discrete lateral gust rows are not computed in this mode.
pub fn compute_turbulence(c: &Contract, unsteady: bool) -> Result<LatResult, Vec<Issue>> {
    crate::basis::finish(c, compute_turbulence_rules(c, unsteady))
}

fn compute_turbulence_rules(c: &Contract, unsteady: bool) -> Result<LatResult, Vec<Issue>> {
    compute_with(c, unsteady, Run::Turbulence)
}

/// Round-the-clock gust (25.341(a), AC 25.341-1 para 6.2.3) of the wing root shear and bending moment: the vertical
/// gust of the symmetric model and the lateral gust of this model act together with a common gradient distance and
/// start, and the combined load is `max_t sqrt(P_V^2 + P_L^2)` (the peak over gust angle at each instant), taken at the
/// gradient distance, altitude and instant that give the largest value.
pub fn compute_round_clock(c: &Contract, unsteady: bool) -> Result<LatResult, Vec<Issue>> {
    crate::basis::finish(c, compute_round_clock_rules(c, unsteady))
}

fn compute_round_clock_rules(c: &Contract, unsteady: bool) -> Result<LatResult, Vec<Issue>> {
    compute_with(c, unsteady, Run::RoundClock)
}

/// Loads at the nacelle CG of every wing engine in all six degrees of freedom: the discrete and continuous
/// gusts of 25.341(a) and (b), the supplementary conditions of 25.341(c) and the 25.371 gyroscopic moments
/// of those responses. See [`crate::gustnacelle`].
pub fn compute_nacelle(c: &Contract, unsteady: bool) -> Result<LatResult, Vec<Issue>> {
    crate::basis::finish(c, compute_nacelle_rules(c, unsteady))
}

fn compute_nacelle_rules(c: &Contract, unsteady: bool) -> Result<LatResult, Vec<Issue>> {
    compute_with(c, unsteady, Run::Nacelle)
}

/// What one run of the lateral analysis computes.
#[derive(Clone, Copy, PartialEq)]
enum Run {
    Gust,
    MultiAxis,
    Turbulence,
    RoundClock,
    Nacelle,
}

fn compute_with(c: &Contract, unsteady: bool, run: Run) -> Result<LatResult, Vec<Issue>> {
    let (multi_axis, turb, round) = (
        run == Run::MultiAxis,
        run == Run::Turbulence,
        run == Run::RoundClock,
    );
    let nacelle = run == Run::Nacelle;
    let vn = crate::vn25::compute(c)?;
    let Some(fin) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail) else {
        return Err(vec![err(
            "surfaces",
            "no vertical tail; the lateral gust loads act on it",
            "Add the vertical tail ([[surfaces]] with kind = \"vtail\").",
        )]);
    };
    let wings: Vec<&crate::contract::Surface> = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .collect();
    let s_ref: f64 = wings.iter().map(|s| s.area_m2).sum();
    let stations = if nacelle {
        crate::gustnacelle::stations(c)
    } else {
        Vec::new()
    };
    if nacelle && stations.is_empty() {
        return Err(vec![err(
            "propulsion",
            "no wing-mounted engine (more than 1 m off the centreline and not in emergency_landing.fuselage_engines): 25.341(c) does not apply",
            "Add the wing engines to [[propulsion]] with their position and mass, or run the gust analysis without the nacelle loads.",
        )]);
    }
    let mut issues = vec![warn(
        "gust",
        "the lateral gust analysis is a sway, yaw and roll model (with antisymmetric wing and fin modes when the contract has them) loaded by two-dimensional indicial lift; fuselage flexibility, three-dimensional unsteady aerodynamics and the sweep contribution to the dihedral effect are not modelled, so it is not a 25.341(a) means of compliance",
        "Run the full dynamic analysis of 25.341 with the flexible model before certification; use these values to size and to check that model.",
    )];
    let mut assumptions = vec![
        "Lateral gust: 25.341(a) vertical and lateral gusts have the same 1-cosine shape, gradient distances H from 30 to 350 ft, Uds = Uref Fg (H/350)^(1/6), Uref (0.5 Uref at VD) and Fg as the vertical gust; read from printed p. 428.".to_string(),
    ];
    let (zmo_m, zmo_ft, fg0) = flight_profile(c, &mut issues, &mut assumptions);
    let dir = c.directional.clone().unwrap_or_default();
    let a_fin = c
        .rudder
        .as_ref()
        .and_then(|r| r.cl_alpha_per_rad)
        .unwrap_or_else(|| helmbold_slope(fin.span_m * fin.span_m / fin.area_m2));
    let eta_v = dir.fin_dynamic_pressure_ratio.unwrap_or(1.0);
    let sidewash = dir.fin_sidewash_factor.unwrap_or(1.0);
    if dir.fin_dynamic_pressure_ratio.is_none() {
        assumptions.push("Vertical tail dynamic pressure ratio 1.0 (directional.fin_dynamic_pressure_ratio not given).".into());
    }
    if dir.fin_sidewash_factor.is_none() {
        assumptions.push("Sidewash factor 1.0 (directional.fin_sidewash_factor not given): no reduction of the flow angle at the fin, which is conservative for the fin load.".into());
    }
    if c.rudder.as_ref().and_then(|r| r.cl_alpha_per_rad).is_none() {
        assumptions.push(format!(
            "Fin lift-curve slope {a_fin:.3} per rad by the Helmbold formula for the fin aspect ratio (rudder.cl_alpha_per_rad not given)."
        ));
    }
    let ea = match fin.elastic_axis_frac {
        Some(x) => x,
        None => {
            assumptions.push(format!(
                "Fin elastic axis at {DEFAULT_ELASTIC_AXIS:.2} of chord (surface.elastic_axis_frac not given; estimated) for the torque."
            ));
            DEFAULT_ELASTIC_AXIS
        }
    };
    let mut fd = FinData {
        area_m2: fin.area_m2,
        height_m: fin.span_m,
        taper: fin.taper,
        sweep_le_rad: fin.sweep_le_deg.to_radians(),
        root_le_x_m: fin.root_le_m[0],
        root_le_z_m: fin.root_le_m[2],
        a_per_rad: a_fin * eta_v * sidewash,
        elastic_axis_frac: ea,
        mass_per_strip_kg: None,
    };
    let wing = *wings.first().expect("vn25 requires a wing");
    let aero = c.aero.as_ref().expect("vn25 checked aero");
    let gamma_eff = match dir.wing_effective_dihedral_deg {
        Some(g) => g.to_radians(),
        None => {
            assumptions.push(format!(
                "Wing effective dihedral {:.1} deg for the dihedral effect of the lateral gust is the wing dihedral_deg (directional.wing_effective_dihedral_deg not given): the sweep and wing-body contributions to the rolling moment due to sideslip are left out (estimated).",
                wing.dihedral_deg
            ));
            wing.dihedral_deg.to_radians()
        }
    };
    let b_wing = wings
        .iter()
        .map(|s| s.span_m)
        .fold(0.0_f64, f64::max)
        .max(1e-9);
    let mut alts = vec![0.0, c.speeds.design_altitude_m, zmo_m];
    alts.dedup_by(|x, y| (*x - *y).abs() < 1.0);
    let alts = crate::flight_effects::load_altitudes_m(c, alts);
    let conds = conditions(c);
    let mut rows = Vec::new();
    let mut turb_rows: Vec<LatTurbRow> = Vec::new();
    let mut round_rows: Vec<RoundClockRow> = Vec::new();
    let mut nacelle_rows: Vec<NacelleRow> = Vec::new();
    let mut device_rows: Vec<LatDeviceRow> = Vec::new();
    let mut device_turb: Vec<LatTurbDeviceRow> = Vec::new();
    let vert = if round || nacelle {
        Some(crate::gust25::compute_with_cases(c, unsteady)?)
    } else {
        None
    };
    let mut warned_mass = false;
    let mut warned_body = false;
    let mut warned_izz = false;
    let mut warned_ixx = false;
    let mut warned_wing_mass = false;
    let mut errors = Vec::new();
    for (diag, cond) in vn.diagrams.iter().zip(conds.iter()) {
        let x_cg = cond.cg_m[0];
        if fd.x_ac() <= x_cg {
            errors.push(err(
                "surfaces",
                format!(
                    "the vertical tail aerodynamic centre (x = {:.2} m) is not aft of the CG ({:.2} m) in '{}'",
                    fd.x_ac(),
                    x_cg,
                    cond.name
                ),
                "Check the vertical tail position and the mass CG; x points aft.",
            ));
            continue;
        }
        let izz = match dir.izz_kgm2 {
            Some(x) => x,
            None => {
                if !warned_izz {
                    warned_izz = true;
                    issues.push(warn(
                        "directional.izz_kgm2",
                        "not given: the yaw inertia is summed from the mass items (point masses plus any own inertia), which under-estimates it unless the items carry their own inertia and so over-states the yaw response",
                        "Give directional.izz_kgm2 from the mass properties model.",
                    ));
                }
                inertias(c, cond).1
            }
        };
        fd.mass_per_strip_kg = fin_mass_per_strip(c, cond, fin, &fd);
        if fd.mass_per_strip_kg.is_none() && !warned_mass {
            warned_mass = true;
            issues.push(warn(
                "mass.items",
                "no mass item is spread along the vertical tail (`spanwise` with the fin's surface name): the fin shear and bending moment have no inertia relief",
                "Give the fin structure a `spanwise` range on the vertical tail.",
            ));
        }
        if dir.body_side_force_per_rad.is_none()
            && dir.body_cn_beta_per_rad.is_some_and(|x| x != 0.0)
            && !warned_body
        {
            warned_body = true;
            issues.push(warn(
                "directional.body_cn_beta_per_rad",
                "given without body_side_force_per_rad: the body yaw moment is not applied",
                "Give directional.body_side_force_per_rad as well.",
            ));
        }
        let body = match (dir.body_side_force_per_rad, dir.body_cn_beta_per_rad) {
            // a negative (stabilising) yaw moment puts the force aft of the CG
            (Some(cy), Some(cn)) if cy > 0.0 => Some((cy, s_ref, cn * b_wing / cy)),
            (Some(cy), None) => Some((cy, s_ref, 0.0)),
            _ => None,
        };
        let ixx = match dir.ixx_kgm2 {
            Some(x) => x,
            None => {
                if !warned_ixx {
                    warned_ixx = true;
                    issues.push(warn(
                        "directional.ixx_kgm2",
                        "not given: the roll inertia is summed from the mass items (point masses plus any own inertia), which under-estimates it unless the items carry their own inertia",
                        "Give directional.ixx_kgm2 from the mass properties model.",
                    ));
                }
                ixx_from_items(c, cond)
            }
        };
        let pf = Planform {
            area_m2: wing.area_m2,
            span_m: wing.span_m,
            taper: wing.taper,
        };
        let wing_mass = crate::gust25::wing_mass_per_strip(c, &cond.items, wing, &pf);
        if wing_mass.is_none() && !warned_wing_mass {
            warned_wing_mass = true;
            issues.push(warn(
                "mass.items",
                "no mass item is spread along the wing (`spanwise`): the lateral-gust wing root shear and bending have no inertia relief",
                "Give the wing structure and wing fuel a `spanwise` range.",
            ));
        }
        let wm = lat_modes(c, &cond.name, wing.name.as_str());
        let fm = lat_modes(c, &cond.name, fin.name.as_str());
        let to_modes = |m: Option<&crate::contract::FlexibleModel>, n: usize| -> Vec<ModeData> {
            m.map(|f| {
                f.modes
                    .iter()
                    .map(|k| crate::gust25::mode_data(k, n))
                    .collect()
            })
            .unwrap_or_default()
        };
        let mut torsion = crate::gust25::has_wing_twist(c)
            .then(|| crate::gust25::torsion_geometry(c, &cond.items, wing, &pf, x_cg));
        if let Some(t) = &mut torsion {
            crate::gust25::torque_data_issues(c, &cond.items, wing, t, &mut issues);
            crate::gust25::check_mode_inertia(t, &to_modes(wm, gustdyn::STRIPS), &mut issues);
        }
        let ap = LatAirplane {
            mass_kg: cond.mass_kg,
            izz_kgm2: izz,
            x_cg_m: x_cg,
            z_cg_m: cond.cg_m[2],
            fin: fd.clone(),
            fin_modes: to_modes(fm, FIN_STRIPS),
            body,
            wing: Some(WingLat {
                ixx_kgm2: ixx,
                planform: pf,
                sweep_le_rad: wing.sweep_le_deg.to_radians(),
                root_le_x_m: wing.root_le_m[0],
                x_ac_m: crate::tail::x_ac_horizontal(wing).0,
                a_per_rad: aero.cl_alpha_per_rad,
                dihedral_eff_rad: gamma_eff,
                mass_per_strip_kg: wing_mass,
                modes: to_modes(wm, gustdyn::STRIPS),
                torsion,
            }),
            nacelle: crate::gust25::wing_engine(c).map(|e| LatNacelle {
                mass_kg: e.mass_kg,
                arm_m: e.position_m[0] - x_cg,
                up_m: e.position_m[2] - cond.cg_m[2],
                y_m: e.position_m[1].abs(),
                above_ea_m: crate::gustnacelle::above_elastic_axis(wing, e.position_m),
            }),
        };
        let modes_source = [wm, fm]
            .iter()
            .flatten()
            .map(|f| f.source.clone())
            .collect::<Vec<_>>()
            .join("; ");
        let find = |prefix: &str| {
            diag.points
                .iter()
                .find(|p| p.label == prefix && p.kind == PointKind::Gust)
        };
        if round {
            for (label, prefix, scale) in [("B", "B+", 1.0), ("C", "C+", 1.0), ("D", "D+", 0.5)] {
                let Some(p) = find(prefix) else { continue };
                let Some(vcase) = vert.as_ref().and_then(|g| {
                    g.cases
                        .iter()
                        .find(|k| k.condition == cond.name && k.label == label)
                }) else {
                    continue;
                };
                if let Some(h) = unstable_altitude(c, &ap, &alts, p.v_eas_ms, &[unsteady]) {
                    errors.push(crate::gust25::unstable_issue(&cond.name, p.v_eas_ms, h));
                    continue;
                }
                let mut best: Vec<Option<RoundClockRow>> = vec![None; ROUND_QUANTITIES.len()];
                for &h in &alts {
                    let iso = isa(h);
                    let sigma = iso.density_kgm3 / crate::atmosphere::RHO0;
                    let v_tas = p.v_eas_ms / sigma.sqrt();
                    let uref = uref_fps(m_to_ft(h)) * scale;
                    let fg = fg_at(fg0, m_to_ft(h), zmo_ft);
                    let Some(valt) = vcase
                        .altitudes
                        .iter()
                        .find(|a| (a.altitude_m - h).abs() < 1.0)
                    else {
                        continue;
                    };
                    let mut vmodel = gustdyn::build(&valt.inputs);
                    let mut lmodel = build_model(
                        &at_mach(c, &ap, p.v_eas_ms, h),
                        iso.density_kgm3,
                        v_tas,
                        unsteady,
                    );
                    if unsteady {
                        align_gust_clocks(&ap, v_tas, &mut vmodel, &mut lmodel);
                    }
                    let idx = |m: &Model, n: &str| m.outputs.iter().position(|o| o.name == n);
                    let eval = |h_ft: f64| -> Vec<(f64, f64, f64, f64, f64)> {
                        let u_eas = uds_fps(uref, fg, h_ft);
                        let u_tas = ft_to_m(u_eas) / sigma.sqrt();
                        let (g1, g2) = (
                            gustdyn::time_grid(&vmodel, v_tas, h_ft),
                            gustdyn::time_grid(&lmodel, v_tas, h_ft),
                        );
                        let grid = (g1.0.min(g2.0), g1.1.max(g2.1));
                        let (_, yv) = gustdyn::respond_history(&vmodel, u_tas, v_tas, h_ft, grid);
                        let (_, yl) = gustdyn::respond_history(&lmodel, u_tas, v_tas, h_ft, grid);
                        ROUND_QUANTITIES
                            .iter()
                            .map(|(vn, ln, _, _)| {
                                let (Some(iv), Some(il)) = (idx(&vmodel, vn), idx(&lmodel, ln))
                                else {
                                    return (0.0, 0.0, 0.0, 0.0, u_eas);
                                };
                                let (mut pk, mut ang, mut pv, mut pl) =
                                    (0.0_f64, 0.0, 0.0_f64, 0.0_f64);
                                let n = yv[iv].len().min(yl[il].len());
                                for k in 0..n {
                                    let r = yv[iv][k].hypot(yl[il][k]);
                                    if r > pk {
                                        pk = r;
                                        ang = yl[il][k].atan2(yv[iv][k]).to_degrees();
                                    }
                                    pv = pv.max(yv[iv][k].abs());
                                    pl = pl.max(yl[il][k].abs());
                                }
                                (pk, ang, pv, pl, u_eas)
                            })
                            .collect()
                    };
                    let consider =
                        |best: &mut Vec<Option<RoundClockRow>>,
                         h_ft: f64,
                         r: Vec<(f64, f64, f64, f64, f64)>| {
                            for (q, ((vn, _, qname, unit), (pk, ang, pv, pl, u))) in
                                ROUND_QUANTITIES.iter().zip(r).enumerate()
                            {
                                let _ = vn;
                                if pk > 0.0 && best[q].as_ref().is_none_or(|b| pk > b.combined) {
                                    best[q] = Some(RoundClockRow {
                                        condition: cond.name.clone(),
                                        label: label.into(),
                                        v_eas_ms: p.v_eas_ms,
                                        quantity: qname,
                                        unit,
                                        altitude_m: h,
                                        h_ft,
                                        uds_fps: u,
                                        vertical: pv,
                                        lateral: pl,
                                        combined: pk,
                                        angle_deg: ang,
                                    });
                                }
                            }
                        };
                    let mut hh = 30.0;
                    while hh <= 350.0 + 1e-9 {
                        consider(&mut best, hh, eval(hh));
                        hh += 5.0;
                    }
                    let centres: Vec<f64> = best
                        .iter()
                        .flatten()
                        .filter(|b| b.altitude_m == h)
                        .map(|b| b.h_ft)
                        .collect();
                    let mut done: Vec<f64> = Vec::new();
                    for ctr in centres {
                        for d in -4..=4 {
                            let hf = ctr + d as f64;
                            if !(30.0..=350.0).contains(&hf)
                                || hf % 5.0 == 0.0
                                || done.contains(&hf)
                            {
                                continue;
                            }
                            done.push(hf);
                            consider(&mut best, hf, eval(hf));
                        }
                    }
                }
                round_rows.extend(best.into_iter().flatten());
            }
            continue;
        }
        if nacelle {
            let cases: Vec<&crate::gust25::DynCase> = vert
                .iter()
                .flat_map(|g| g.cases.iter())
                .filter(|k| k.condition == cond.name)
                .filter(|k| {
                    let bad = unstable_altitude(c, &ap, &alts, k.v_eas_ms, &[unsteady]);
                    if let Some(h) = bad {
                        errors.push(crate::gust25::unstable_issue(&cond.name, k.v_eas_ms, h));
                    }
                    bad.is_none()
                })
                .collect();
            match crate::gustnacelle::condition_rows(
                c,
                &stations,
                &ap,
                &cases,
                cond.cg_m[2],
                unsteady,
            ) {
                Ok(rows) => nacelle_rows.extend(rows),
                Err(e) => errors.push(e),
            }
            continue;
        }
        let profile = Profile {
            c,
            alts: &alts,
            fg0,
            zmo_ft,
            unsteady,
        };
        if turb {
            let (vb, vc, vd) = (find("B+"), find("C+"), find("D+"));
            let mid = match (vc, vd) {
                (Some(c1), Some(d1)) => Some(0.5 * (c1.v_eas_ms + d1.v_eas_ms)),
                _ => None,
            };
            for (label, v_eas) in [
                ("B", vb.map(|p| p.v_eas_ms)),
                ("C", vc.map(|p| p.v_eas_ms)),
                ("CD", mid),
                ("D", vd.map(|p| p.v_eas_ms)),
            ] {
                let Some(v_eas) = v_eas else { continue };
                if let Some(h) = unstable_altitude(c, &ap, &alts, v_eas, &[unsteady]) {
                    errors.push(crate::gust25::unstable_issue(&cond.name, v_eas, h));
                    continue;
                }
                turb_rows.push(LatTurbRow {
                    condition: cond.name.clone(),
                    mass_kg: cond.mass_kg,
                    modes_source: modes_source.clone(),
                    label: label.into(),
                    v_eas_ms: v_eas,
                    channels: turbulence_channels(
                        &ap,
                        &profile,
                        v_eas,
                        crate::turbulence::speed_factor(label),
                    ),
                });
            }
        } else {
            for (label, v_eas, factor) in speed_points(diag, None, false) {
                if let Some(h) = unstable_altitude(c, &ap, &alts, v_eas, &[unsteady, false]) {
                    errors.push(crate::gust25::unstable_issue(&cond.name, v_eas, h));
                    continue;
                }
                rows.push(LatRow {
                    condition: cond.name.clone(),
                    mass_kg: cond.mass_kg,
                    izz_kgm2: izz,
                    modes_source: modes_source.clone(),
                    label: label.into(),
                    v_eas_ms: v_eas,
                    channels: discrete_channels(&ap, &profile, v_eas, factor),
                });
            }
        }
        // 25.373(a): the same with every setting of every speed-control device.
        let k = conds
            .iter()
            .position(|x| x.name == cond.name)
            .expect("this condition");
        for d in c.high_lift.iter().flat_map(|h| &h.speed_devices) {
            let dev = with_device(&ap, d, eta_v * sidewash);
            for (label, v_eas, factor) in speed_points(diag, Some(d.v_design_eas_ms), turb) {
                let checked: &[bool] = if turb {
                    &[unsteady]
                } else {
                    &[unsteady, false]
                };
                if let Some(h) = unstable_altitude(c, &dev, &alts, v_eas, checked) {
                    errors.push(crate::gust25::unstable_issue(&cond.name, v_eas, h));
                    continue;
                }
                let t = crate::highlift::level_flight_trim(c, d, k, v_eas)?;
                let one_g = Trim1g {
                    root_shear_n: t.root_shear_n,
                    root_bending_nm: t.root_mx_nm,
                    root_torsion_nm: t.root_torsion_nm,
                    tail_load_n: t.tail_load_n,
                };
                if turb {
                    device_turb.push(LatTurbDeviceRow {
                        device: d.name.clone(),
                        row: LatTurbRow {
                            condition: cond.name.clone(),
                            mass_kg: cond.mass_kg,
                            modes_source: modes_source.clone(),
                            label: label.into(),
                            v_eas_ms: v_eas,
                            channels: turbulence_channels(&dev, &profile, v_eas, factor),
                        },
                        one_g,
                    });
                } else {
                    device_rows.push(LatDeviceRow {
                        device: d.name.clone(),
                        row: LatRow {
                            condition: cond.name.clone(),
                            mass_kg: cond.mass_kg,
                            izz_kgm2: izz,
                            modes_source: modes_source.clone(),
                            label: label.into(),
                            v_eas_ms: v_eas,
                            channels: discrete_channels(&dev, &profile, v_eas, factor),
                        },
                        one_g,
                    });
                }
            }
        }
    }
    // the speed points that the symmetric model could not give (the nacelle path takes all its issues)
    if round {
        if let Some(g) = &vert {
            errors.extend(
                g.issues
                    .iter()
                    .filter(|i| {
                        i.path == "flexible" && i.severity == crate::contract::Severity::Error
                    })
                    .cloned(),
            );
        }
    }
    if rows.is_empty() && turb_rows.is_empty() && round_rows.is_empty() && nacelle_rows.is_empty() {
        return Err(errors);
    }
    issues.extend(errors);
    if !nacelle {
        issues.extend(crate::gustnacelle::rigid_mount_warning(c));
    }
    if nacelle {
        crate::gustnacelle::data_warnings(c, &stations, &mut issues);
        if let Some(g) = &vert {
            issues.extend(g.issues.iter().filter(|i| i.path != "gust").cloned());
        }
        assumptions.extend(crate::gustnacelle::notes(
            &stations,
            c.longitudinal.is_some(),
        ));
        crate::gust25::dynamic_notes(c, unsteady, &mut assumptions);
    }
    assumptions.push(crate::flight_effects::slope_note(
        c,
        "the lateral gust response",
    ));
    assumptions.push("Gradient distance scanned from 30 to 350 ft for each load quantity (5 ft steps, then 1 ft around the maximum); evaluated at sea level, the design altitude and Zmo. The gust is lateral, the response is the increment over level flight (no steady lateral load); the opposite gust gives the mirror image.".into());
    assumptions.push(format!(
        "Model: sway, yaw and roll of the airplane (Ixz neglected) with the antisymmetric wing and fin modes of `[[flexible]]` (`symmetry = \"antisymmetric\"`) when given, the vertical tail in {FIN_STRIPS} strips over its height and the wing in 40 strips with the dihedral effect (a lateral relative flow gives the wing a vertical one of the effective dihedral times it), each surface's lift-curve slope spread in proportion to chord (the wing's reduced by (A + 2 cos L)/(A + 4 cos L) for its antisymmetric loading, lifting-line theory of NACA TN 1581), constant speed. Unsteady lift (default) is the indicial Wagner and Kuessner lag of AC 25.341-1 para 7.4.2 as Jones' approximations ({:.3}/{:.4} and {:.3}/{:.4}, {:.2}/{:.2} and {:.2}/{:.2}) with the lag rates at the fin semi mean aerodynamic chord and the apparent mass, and the gust arrives at the fin, measured between the leading edges of the mean chords, after it passes the most forward lifting surface (AC 25.341-1 para 7.4.3).",
        WAGNER[0].0, WAGNER[0].1, WAGNER[1].0, WAGNER[1].1, KUESSNER[0].0, KUESSNER[0].1, KUESSNER[1].0, KUESSNER[1].1
    ));
    if crate::gust25::has_wing_twist(c) {
        assumptions.push(format!("{} In the lateral model the same applies to the antisymmetric wing modes, and `wing_root_torsion` is that of the right wing; fin modes do not twist.", crate::gust25::TORSION_NOTE));
    }
    assumptions.push("Fin loads: net side force and bending moment about the fin root of the lift and the inertia of the `spanwise` fin items; torque is the aerodynamic side force of each strip about the elastic axis, summed (no sweep coupling and no apparent-mass or centre-of-pressure shift of unsteady lift). The yaw inertia and the fin and body aerodynamic factors come from `directional` where given.".into());
    assumptions.push("NOT modelled: the products of inertia and the drag and sweep yaw-roll couplings, fuselage flexibility, rudder motion and stability augmentation (25.341(a)(7)), three-dimensional unsteady aerodynamics, sidewash lag. 25.341 requires all significant degrees of freedom, so this is a preliminary analysis, not a means of compliance.".into());
    let mut multi = Vec::new();
    if multi_axis {
        let g = crate::gust25::compute_with_cases(c, unsteady)?;
        let vrows = crate::gust25::dynamic_rows_for(c, &g.cases);
        issues.extend(
            g.issues
                .iter()
                .filter(|i| i.path == "flexible" && i.severity == crate::contract::Severity::Error)
                .cloned(),
        );
        for lr in &rows {
            let Some(vr) = vrows
                .iter()
                .find(|v| v.condition == lr.condition && v.label == lr.label)
            else {
                continue;
            };
            for (vname, lname, quantity, unit) in [
                ("root_shear", "wing_root_shear", "wing_root_shear", "N"),
                (
                    "root_bending",
                    "wing_root_bending",
                    "wing_root_bending",
                    "N m",
                ),
                (
                    "root_torsion",
                    "wing_root_torsion",
                    "wing_root_torsion",
                    "N m",
                ),
            ] {
                let v = vr.channels.iter().find(|ch| ch.flexible.name == vname);
                let l = lr.channels.iter().find(|ch| ch.result.name == lname);
                if let (Some(v), Some(l)) = (v, l) {
                    let (lv, ll) = (v.flexible.peak(), l.result.peak());
                    multi.push(MultiAxisRow {
                        condition: lr.condition.clone(),
                        label: lr.label.clone(),
                        v_eas_ms: lr.v_eas_ms,
                        quantity,
                        unit,
                        vertical: lv,
                        lateral: ll,
                        combined: 0.85 * lv.hypot(ll),
                    });
                }
            }
        }
        let wing_engines = c.propulsion.iter().any(|p| p.position_m[1].abs() >= 1.0);
        assumptions.push(format!("Multi-axis gust, 25.341(c) and AC 25.341-1 para 6.2.4.2: the separately tuned vertical and lateral limit increments of the wing root loads (the vertical one from `alder gust`'s model of the same wing, rigid or with the symmetric modes) are combined as 0.85 sqrt(L_V^2 + L_L^2) and added to the 1 g load. Each is taken at its own governing altitude and gradient, as the AC allows. 25.341(c) applies to the engine mounts, pylons and wing supporting structure of airplanes with wing-mounted engines; {}. The vertical gust of 25.341(a) is analysed separately and may govern, because 0.85 sqrt(L_V^2 + L_L^2) can be smaller than L_V. The round-the-clock gust of para 6.2.3 (a single gust at any angle, with the same gradient and start for both components) is computed by `--round-clock`. The loads at the nacelles, in all six degrees of freedom, are computed by `--nacelle`.", if wing_engines { "this contract has engines off the centreline" } else { "no engine is more than 1 m off the centreline in this contract, so the combination is shown for information" }));
    }
    if turb {
        assumptions.push("Continuous lateral turbulence, 25.341(b): A_bar = sqrt(integral |H|^2 Phi dOmega) of the lateral model (frozen turbulence, the fin and wing gust inputs delayed as for the discrete gust) with the von Karman spectrum, L = 2500 ft, and U_sigma = U_sigma_ref Fg of 25.341(b)(3) (the same as for vertical turbulence; the spectrum is the von Karman transverse one), half at VD, 0.75 at the point CD halfway between VC and VD. Evaluated at sea level, the design altitude and Zmo; the largest limit increment governs. Positive and negative loads are equal (linear model). The gust rows above (tuned discrete gust) are not part of this mode. Not independently verified; not a means of compliance.".into());
    }
    if round {
        assumptions.push("Round-the-clock gust, 25.341(a) and AC 25.341-1 para 6.2.3: one gust of the design velocity at any angle in the plane normal to the flight path; its vertical and lateral components have the same gradient distance and start. The vertical component acts on the symmetric model of `alder gust` (rigid or with the symmetric modes) and the lateral one on this model, the load being the sum, so the combined wing root load is max over time of sqrt(P_V(t)^2 + P_L(t)^2), which is the peak over gust angle at each instant (the models are linear and separate; the coupling of the two is not modelled). It is taken at the gradient distance, altitude and instant that give the largest value, so it is never below the separately tuned vertical or lateral peak at that H. Not independently verified; not a means of compliance.".into());
    }
    if !device_rows.is_empty() || !device_turb.is_empty() {
        crate::gust25::device_notes(c, &mut assumptions);
    }
    Ok(LatResult {
        devices: device_rows,
        turbulence_devices: device_turb,
        round_clock: round_rows,
        turbulence: turb_rows,
        multi_axis: multi,
        nacelle: nacelle_rows,
        clause_set: if nacelle {
            NACELLE_CLAUSE_SET
        } else {
            CLAUSE_SET
        }
        .to_string(),
        fg_sea_level: fg0,
        zmo_m,
        unsteady,
        rows,
        assumptions,
        issues,
    })
}

fn nacelle_json(r: &NacelleRow) -> serde_json::Value {
    use serde_json::json;
    let peak = |p: &Option<crate::gustnacelle::Peak>| {
        p.as_ref().map(|p| {
            json!({
                "limit_increment": p.value, "point": p.point, "v_eas_ms": p.v_eas_ms,
                "altitude_m": p.altitude_m, "critical_h_ft": p.h_ft, "gust_angle_deg": p.angle_deg,
            })
        })
    };
    let governing = r.governing();
    let gov = governing.map(|(_, p)| p.value);
    json!({
        "condition": r.condition, "mass_kg": r.mass_kg, "engines": r.engines,
        "quantity": r.quantity, "unit": r.unit, "one_g": r.one_g, "computed": r.computed,
        "vertical_gust": peak(&r.vertical), "lateral_gust": peak(&r.lateral),
        "round_clock": peak(&r.round_clock), "gust_pair": peak(&r.pair),
        "vertical_turbulence": peak(&r.turbulence_vertical),
        "lateral_turbulence": peak(&r.turbulence_lateral),
        "governing": governing.map(|g| g.0),
        "limit_increment": gov,
        "limit_min": gov.map(|g| r.one_g - g),
        "limit_max": gov.map(|g| r.one_g + g),
    })
}

pub fn to_json(r: &LatResult) -> String {
    use crate::contract::Severity;
    use serde_json::json;
    let v = json!({
        "clause_set": r.clause_set, "fg_sea_level": r.fg_sea_level, "zmo_m": r.zmo_m,
        "unsteady": r.unsteady,
        "assumptions": r.assumptions,
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "multi_axis": r.multi_axis.iter().map(|m| json!({
            "condition": m.condition, "point": m.label, "v_eas_ms": m.v_eas_ms,
            "quantity": m.quantity, "unit": m.unit, "vertical_limit_increment": m.vertical,
            "lateral_limit_increment": m.lateral, "combined_limit_increment": m.combined,
            "clause": "25.341(c), AC 25.341-1 6.2.4.2",
        })).collect::<Vec<_>>(),
        "nacelle": r.nacelle.iter().map(nacelle_json).collect::<Vec<_>>(),
        "round_clock": r.round_clock.iter().map(|m| json!({
            "condition": m.condition, "point": m.label, "v_eas_ms": m.v_eas_ms,
            "quantity": m.quantity, "unit": m.unit, "altitude_m": m.altitude_m,
            "critical_h_ft": m.h_ft, "uds_fps": m.uds_fps,
            "vertical_peak": m.vertical, "lateral_peak": m.lateral,
            "combined_limit_increment": m.combined, "gust_angle_deg": m.angle_deg,
            "clause": "25.341(a), AC 25.341-1 6.2.3",
        })).collect::<Vec<_>>(),
        "speed_devices": r.devices.iter().map(|d| json!({
            "speed_device": d.device, "condition": d.row.condition, "mass_kg": d.row.mass_kg,
            "point": d.row.label, "v_eas_ms": d.row.v_eas_ms, "modes_source": d.row.modes_source,
            "clause": "25.373(a), 25.341(a), lateral gust",
            "one_g": d.one_g.json(),
            "channels": d.row.channels.iter().map(|ch| {
                let mut j = json!({
                    "quantity": ch.result.name, "unit": ch.result.unit,
                    "altitude_m": ch.altitude_m, "uref_fps": ch.uref_fps, "fg": ch.fg,
                    "critical_h_ft": ch.result.h_ft, "uds_fps": ch.result.uds_fps,
                    "limit_increment": ch.result.peak(),
                });
                d.one_g.add_totals(&mut j, ch.result.name, ch.result.unit, ch.result.peak());
                j
            }).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "speed_devices_turbulence": r.turbulence_devices.iter().map(|d| json!({
            "speed_device": d.device, "condition": d.row.condition, "mass_kg": d.row.mass_kg,
            "point": d.row.label, "v_eas_ms": d.row.v_eas_ms, "modes_source": d.row.modes_source,
            "clause": "25.373(a), 25.341(b), lateral continuous turbulence",
            "one_g": d.one_g.json(),
            "channels": d.row.channels.iter().map(|ch| {
                let mut j = json!({
                    "quantity": ch.name, "unit": ch.unit, "altitude_m": ch.altitude_m,
                    "fg": ch.fg, "u_sigma_fps": ch.u_sigma_fps, "a_bar": ch.a_bar,
                    "limit_increment": ch.limit_increment,
                });
                d.one_g.add_totals(&mut j, ch.name, ch.unit, ch.limit_increment);
                j
            }).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "turbulence": r.turbulence.iter().map(|d| json!({
            "condition": d.condition, "mass_kg": d.mass_kg, "point": d.label,
            "v_eas_ms": d.v_eas_ms, "modes_source": d.modes_source,
            "clause": "25.341(b), lateral continuous turbulence",
            "channels": d.channels.iter().map(|ch| json!({
                "quantity": ch.name, "unit": ch.unit, "altitude_m": ch.altitude_m,
                "fg": ch.fg, "u_sigma_fps": ch.u_sigma_fps, "a_bar": ch.a_bar,
                "limit_increment": ch.limit_increment,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "rows": r.rows.iter().map(|d| json!({
            "condition": d.condition, "mass_kg": d.mass_kg, "izz_kgm2": d.izz_kgm2,
            "point": d.label, "v_eas_ms": d.v_eas_ms, "modes_source": d.modes_source,
            "clause": "25.341(a), lateral gust",
            "channels": d.channels.iter().map(|ch| json!({
                "quantity": ch.result.name, "unit": ch.result.unit,
                "altitude_m": ch.altitude_m, "uref_fps": ch.uref_fps, "fg": ch.fg,
                "critical_h_ft": ch.result.h_ft, "uds_fps": ch.result.uds_fps,
                "increment_max": ch.result.max, "increment_min": ch.result.min,
                "limit_increment": ch.result.peak(),
                "quasi_steady_critical_h_ft": ch.quasi_steady.h_ft,
                "quasi_steady_limit_increment": ch.quasi_steady.peak(),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    LatRow { label, modes_source }
    MultiAxisRow { label }
    LatTurbRow { label, modes_source }
    RoundClockRow { label }
    LatDeviceRow { row }
    LatTurbDeviceRow { row }
    LatResult { devices, turbulence_devices, round_clock, turbulence, multi_axis, nacelle, clause_set, rows, assumptions, issues }
}
crate::cs_result!(LatResult);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gust25::{response_at_gradient, GustCase};
    use std::f64::consts::PI;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b} (tol {tol})");
    }

    fn airplane(x_root: f64, taper: f64, sweep_deg: f64) -> LatAirplane {
        LatAirplane {
            mass_kg: 20_000.0,
            izz_kgm2: 400_000.0,
            x_cg_m: 11.0,
            z_cg_m: 0.0,
            fin_modes: Vec::new(),
            wing: None,
            nacelle: None,
            fin: FinData {
                area_m2: 20.0,
                height_m: 5.0,
                taper,
                sweep_le_rad: sweep_deg.to_radians(),
                root_le_x_m: x_root,
                root_le_z_m: 1.0,
                a_per_rad: 3.2,
                elastic_axis_frac: 0.4,
                mass_per_strip_kg: None,
            },
            body: None,
        }
    }

    fn out(m: &Model, name: &str) -> usize {
        m.outputs.iter().position(|o| o.name == name).unwrap()
    }

    #[test]
    fn fin_at_the_cg_reduces_to_the_closed_form_heave_response() {
        // Rectangular fin of chord 4 m whose quarter chord is at the CG: no yaw coupling, so sway obeys
        // the heave equation of gust25 with the fin area and lift-curve slope.
        let ap = airplane(11.0 - 0.25 * 4.0, 1.0, 0.0);
        let model = build_model(&ap, 1.225, 150.0, false);
        let iso = isa(0.0);
        let gc = GustCase {
            mass_kg: ap.mass_kg,
            wing_area_m2: 20.0,
            a_per_rad: 3.2,
            v_eas_ms: 150.0,
            altitude_m: 0.0,
            uref_fps: 56.0,
            fg: 1.0,
        };
        assert!((iso.density_kgm3 - 1.225).abs() < 1e-3);
        for h in [30.0, 80.0, 200.0, 350.0] {
            let r = response_at_gradient(&gc, h);
            let pk = gustdyn::respond(&model, ft_to_m(r.uds_fps), 150.0, h);
            close(pk.max[out(&model, "n_y")], r.dn, 2e-3 * r.dn);
        }
    }

    #[test]
    fn nacelle_side_force_is_the_engine_mass_times_the_sway_acceleration_at_the_cg() {
        let mut ap = airplane(6.0, 0.5, 20.0);
        let engine = |arm_m| {
            Some(LatNacelle {
                mass_kg: 500.0,
                arm_m,
                up_m: 0.0,
                y_m: 4.0,
                above_ea_m: 0.0,
            })
        };
        ap.nacelle = engine(0.0);
        let m = build_model(&ap, 1.0, 120.0, false);
        let (h, u) = (100.0, 8.0);
        let pk = gustdyn::respond(&m, u, 120.0, h);
        let (i, j) = (out(&m, "n_y"), out(&m, "nacelle_force_y"));
        let want = 500.0 * 9.80665;
        assert!((pk.max[j] - want * pk.max[i]).abs() <= 1e-9 * pk.max[j].abs());
        // an engine ahead of the CG sees the yaw acceleration too
        ap.nacelle = engine(-4.0);
        let m2 = build_model(&ap, 1.0, 120.0, false);
        let pk2 = gustdyn::respond(&m2, u, 120.0, h);
        assert!((pk2.max[out(&m2, "nacelle_force_y")] - pk.max[j]).abs() > 1e-6 * pk.max[j].abs());
    }

    #[test]
    fn sway_and_yaw_agree_with_a_direct_rk4_integration() {
        // Independent check: the 2-DOF equations integrated by hand for a rectangular fin 8 m behind the CG.
        let ap = airplane(19.0 - 0.25 * 4.0, 1.0, 0.0);
        let (rho, v, h_ft, uds) = (1.225, 150.0, 90.0, 9.0);
        let model = build_model(&ap, rho, v, false);
        let pk = gustdyn::respond(&model, uds, v, h_ft);
        let h = ft_to_m(h_ft);
        let kt = 0.5 * rho * v * ap.fin.a_per_rad * ap.fin.area_m2;
        let l = ap.x_cg_m - 19.0; // distance ahead of the CG, negative
        let f = |t: f64, x: [f64; 4]| -> ([f64; 4], f64) {
            let u = gustdyn::gust_u(uds, v, h, t);
            let force = kt * (u - x[1] - l * x[3] + v * x[2]);
            (
                [x[1], force / ap.mass_kg, x[3], force * l / ap.izz_kgm2],
                force,
            )
        };
        let t_end = 2.0 * h / v + 6.0;
        let n = 60_000;
        let dt = t_end / n as f64;
        let (mut x, mut best_n, mut best_f, mut worst_f) = ([0.0; 4], 0.0f64, 0.0f64, 0.0f64);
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
            let (d, force) = f(t + dt, x);
            best_n = best_n.max(d[1] / G0);
            best_f = best_f.max(force);
            worst_f = worst_f.min(force);
        }
        close(pk.max[out(&model, "n_y")], best_n, 3e-3 * best_n);
        close(pk.max[out(&model, "fin_shear")], best_f, 3e-3 * best_f);
        close(
            pk.min[out(&model, "fin_shear")],
            worst_f,
            3e-3 * worst_f.abs(),
        );
    }

    #[test]
    fn fin_bending_is_the_shear_times_the_centroid_height_for_a_rectangular_fin() {
        // Uniform chord: the load is uniform in height, so the bending moment is shear x height/2.
        let ap = airplane(19.0 - 0.25 * 4.0, 1.0, 0.0);
        let model = build_model(&ap, 1.225, 150.0, false);
        let pk = gustdyn::respond(&model, 9.0, 150.0, 90.0);
        let (s, m) = (out(&model, "fin_shear"), out(&model, "fin_bending"));
        close(pk.max[m], pk.max[s] * 2.5, 1e-6 * pk.max[m].abs());
    }

    #[test]
    fn a_gust_delay_changes_the_phase_and_not_the_gain_or_the_peak() {
        let ap = airplane(19.0 - 0.25 * 4.0, 1.0, 0.0);
        let build = |delay: f64| {
            let mut m = build_model(&ap, 1.225, 150.0, false);
            // Same model, the single gust input delayed.
            m.set_delay_for_test(0, delay);
            m
        };
        let (m0, m1) = (build(0.0), build(0.07));
        let p0 = gustdyn::respond(&m0, 9.0, 150.0, 60.0);
        let p1 = gustdyn::respond(&m1, 9.0, 150.0, 60.0);
        close(p0.max[0], p1.max[0], 1e-3 * p0.max[0]); // sampled peaks differ by the time grid
        let w = 12.0;
        let (r0, r1) = (gustdyn::response(&m0, w)[0], gustdyn::response(&m1, w)[0]);
        close(r0.0.hypot(r0.1), r1.0.hypot(r1.1), 1e-9);
        let dphi = (r1.1.atan2(r1.0) - r0.1.atan2(r0.0)).rem_euclid(2.0 * PI);
        close(dphi, (2.0 * PI - w * 0.07).rem_euclid(2.0 * PI), 1e-9);
    }

    #[test]
    fn unsteady_lift_and_gust_delay_do_not_raise_the_fin_load_above_quasi_steady_much() {
        // Sanity bound: the quasi-steady, simultaneous-gust model is the conservative one for the fin load
        // of an airplane this heavy (the lag lowers the response), within the apparent-mass allowance.
        let ap = airplane(19.0 - 0.25 * 4.0, 1.0, 0.0);
        let qs = build_model(&ap, 1.225, 150.0, false);
        let us = build_model(&ap, 1.225, 150.0, true);
        let a = gustdyn::respond(&qs, 9.0, 150.0, 60.0);
        let b = gustdyn::respond(&us, 9.0, 150.0, 60.0);
        let s = out(&qs, "fin_shear");
        assert!(b.max[s] > 0.3 * a.max[s] && b.max[s] < 1.1 * a.max[s]);
    }

    fn with_wing(modes: Vec<ModeData>) -> LatAirplane {
        let mut ap = airplane(19.0 - 0.25 * 4.0, 1.0, 0.0);
        ap.wing = Some(WingLat {
            ixx_kgm2: 250_000.0,
            planform: Planform {
                area_m2: 55.0,
                span_m: 26.0,
                taper: 1.0,
            },
            sweep_le_rad: 0.0,
            root_le_x_m: 8.0,
            x_ac_m: 8.0 + 0.25 * 55.0 / 26.0,
            a_per_rad: 5.2,
            dihedral_eff_rad: 4.0_f64.to_radians(),
            mass_per_strip_kg: None,
            modes,
            torsion: None,
        });
        ap
    }

    #[test]
    fn roll_and_dihedral_effect_agree_with_a_direct_rk4_integration() {
        // Independent check of the 3-DOF quasi-steady equations: sway, yaw and roll with a rectangular
        // wing (dihedral effect, roll damping) and a rectangular fin, strip by strip.
        let ap = with_wing(Vec::new());
        let (rho, v, h_ft, uds) = (1.225, 150.0, 80.0, 9.0);
        let model = build_model(&ap, rho, v, false);
        let pk = gustdyn::respond(&model, uds, v, h_ft);
        let h = ft_to_m(h_ft);
        let wg = ap.wing.as_ref().unwrap();
        let gam = wg.dihedral_eff_rad;
        let (kf, kw) = (
            0.5 * rho * v * ap.fin.a_per_rad,
            0.5 * rho * v * wg.a_per_rad * antisymmetric_lift_factor(&wg.planform, wg.sweep_le_rad),
        );
        let (cf, cw) = (4.0, 55.0 / 26.0);
        let (wf, ww) = (5.0 / FIN_STRIPS as f64, 26.0 / gustdyn::STRIPS as f64);
        let l_f = ap.x_cg_m - 19.0;
        let l_w = ap.x_cg_m - wg.x_ac_m;
        let zf: Vec<f64> = (0..FIN_STRIPS)
            .map(|k| 1.0 + (k as f64 + 0.5) * wf)
            .collect();
        let yw: Vec<f64> = (0..gustdyn::STRIPS)
            .map(|k| (k as f64 + 0.5) * ww * 0.5)
            .collect();
        // x = [y, psi, phi, y', psi', phi'] -> (derivative, n_y, roll accel, wing shear, fin shear)
        let f = |t: f64, x: [f64; 6]| -> ([f64; 6], [f64; 4]) {
            let u = gustdyn::gust_u(uds, v, h, t);
            let lat = u - x[3] - l_f * x[4] + v * x[1];
            let (mut qy, mut qp, mut qr, mut fsh) = (0.0, 0.0, 0.0, 0.0);
            for z in &zf {
                let force = kf * cf * wf * (lat - z * x[5]);
                qy += force;
                qp += force * l_f;
                qr += force * z;
                fsh += force;
            }
            let latw = u - x[3] - l_w * x[4] + v * x[1];
            let mut wsh = 0.0;
            for y in &yw {
                let wash = -gam * latw + y * x[5];
                let force = kw * cw * ww * wash;
                qr += force * (-y);
                wsh += 0.5 * force;
            }
            let (ay, ap_, ar) = (qy / ap.mass_kg, qp / ap.izz_kgm2, qr / wg.ixx_kgm2);
            ([x[3], x[4], x[5], ay, ap_, ar], [ay / G0, ar, wsh, fsh])
        };
        let t_end = 2.0 * h / v + 8.0;
        let n = 80_000;
        let dt = t_end / n as f64;
        let mut x = [0.0; 6];
        let (mut bmax, mut bmin) = ([f64::MIN; 4], [f64::MAX; 4]);
        for i in 0..n {
            let t = i as f64 * dt;
            let k1 = f(t, x).0;
            let xs = |k: &[f64; 6], s: f64| {
                let mut y = x;
                for j in 0..6 {
                    y[j] += s * k[j];
                }
                y
            };
            let k2 = f(t + dt / 2.0, xs(&k1, dt / 2.0)).0;
            let k3 = f(t + dt / 2.0, xs(&k2, dt / 2.0)).0;
            let k4 = f(t + dt, xs(&k3, dt)).0;
            for j in 0..6 {
                x[j] += dt / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
            }
            let o = f(t + dt, x).1;
            for j in 0..4 {
                bmax[j] = bmax[j].max(o[j]);
                bmin[j] = bmin[j].min(o[j]);
            }
        }
        for (j, name) in ["n_y", "roll_accel", "wing_root_shear", "fin_shear"]
            .iter()
            .enumerate()
        {
            let o = out(&model, name);
            close(pk.max[o], bmax[j], 4e-3 * bmax[j].abs().max(bmin[j].abs()));
            close(pk.min[o], bmin[j], 4e-3 * bmax[j].abs().max(bmin[j].abs()));
        }
    }

    #[test]
    fn a_gust_from_the_left_rolls_the_airplane_to_the_right() {
        // Dihedral effect: the wind from the left (gust toward +y) lifts the left wing, so the right wing
        // goes down (positive roll acceleration first), and the airplane is pushed to the right.
        let ap = with_wing(Vec::new());
        let model = build_model(&ap, 1.225, 150.0, false);
        let pk = gustdyn::respond(&model, 9.0, 150.0, 60.0);
        assert!(pk.max[out(&model, "roll_accel")] > 0.0);
        assert!(pk.max[out(&model, "n_y")] > 0.0);
    }

    #[test]
    fn a_stiff_antisymmetric_wing_mode_approaches_the_rigid_roll_response_and_a_soft_one_does_not()
    {
        let strips = gustdyn::STRIPS;
        let phi: Vec<f64> = (0..strips)
            .map(|k| {
                let e = (k as f64 + 0.5) / strips as f64;
                e * e
            })
            .collect();
        let mode = |f_hz: f64| ModeData {
            name: "a1".into(),
            frequency_hz: f_hz,
            damping_ratio: 0.02,
            generalised_mass_kg: 600.0,
            phi: phi.clone(),
            twist: Vec::new(),
        };
        let run = |ap: &LatAirplane| {
            let m = build_model(ap, 1.225, 150.0, false);
            let pk = gustdyn::respond(&m, 9.0, 150.0, 60.0);
            pk.max[out(&m, "wing_root_bending")].max(-pk.min[out(&m, "wing_root_bending")])
        };
        let rigid = run(&with_wing(Vec::new()));
        let stiff = run(&with_wing(vec![mode(400.0)]));
        let soft = run(&with_wing(vec![mode(3.0)]));
        close(stiff, rigid, 0.02 * rigid);
        assert!((soft - rigid).abs() > 0.02 * rigid, "{soft} vs {rigid}");
    }
}
