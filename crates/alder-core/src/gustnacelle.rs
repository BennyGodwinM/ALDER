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
//! The nacelle is rigid on a rigid pylon and follows the wing modes at its span station. The loads are
//! those the nacelle puts into its mount: forces `-m a` and moments `-I alpha` (body axes x aft, y right,
//! z up, about the nacelle centre of gravity), with `-(omega x H)` for the rotor. The symmetric model
//! of [`crate::gustdyn`] gives the response to the vertical gust and the model of [`crate::gustlat`]
//! the response to the lateral gust; the two are uncoupled.

use crate::contract::{Contract, Issue, Propulsor, PropulsorKind};
use crate::gust25::{uds_fps, DynCase};
use crate::gustdyn::{self, Model};
use crate::gustlat::LatAirplane;
use crate::units::*;
use crate::vn::warn;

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
        };
        let same = |a: f64, b: f64| (a - b).abs() < 1e-6;
        if let Some(t) = out.iter_mut().find(|t| {
            (0..3).all(|i| same(t.position_m[i], s.position_m[i]))
                && same(t.mass_kg, s.mass_kg)
                && t.inertia_kgm2 == s.inertia_kgm2
                && t.angular_momentum == s.angular_momentum
        }) {
            t.engines = format!("{}, {}", t.engines, s.engines);
        } else {
            out.push(s);
        }
    }
    out.sort_by(|a, b| b.position_m[1].total_cmp(&a.position_m[1]));
    out
}

/// A mode shape and its spanwise slope (per metre) at span fraction `eta`, from the strip values.
fn mode_at(phi: &[f64], eta: f64, semi_span_m: f64) -> (f64, f64) {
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
    let z_wing = w.root_le_m[2] + s.position_m[1] * w.dihedral_deg.to_radians().tan();
    (
        crate::gust25::aft_of_elastic_axis(w, &pf, s.position_m),
        s.position_m[2] - z_wing,
    )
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
        Terms::default(),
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

fn set_outputs(model: &mut Model, terms: &[[Terms; 6]]) {
    let outs = terms
        .iter()
        .flat_map(|t| t.iter().enumerate())
        .map(|(d, t)| model.motion_output(DOF[d].0, DOF[d].1, &t.acc, &t.rate))
        .collect();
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
) -> Vec<NacelleRow> {
    let Some(first) = cases.first() else {
        return Vec::new();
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
            let sym: Vec<[Terms; 6]> = stations
                .iter()
                .map(|s| symmetric_terms(s, &alt.inputs, ap.x_cg_m, z_cg, from_elastic_axis(c, s)))
                .collect();
            let mut vm = gustdyn::build(&alt.inputs);
            let ap = crate::gustlat::at_mach(c, ap, case.v_eas_ms, alt.altitude_m);
            let mut lm =
                crate::gustlat::build_model(&ap, alt.inputs.rho_kgm3, alt.v_tas_ms, unsteady);
            set_outputs(&mut vm, &sym);
            set_outputs(&mut lm, &lat);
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
            let av = crate::turbulence::a_bar(&vm, alt.v_tas_ms);
            let al = crate::turbulence::a_bar(&lm, alt.v_tas_ms);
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
    rows
}

/// Warnings about data that is missing for the nacelle loads.
pub(crate) fn data_warnings(stations: &[Station], issues: &mut Vec<Issue>) {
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
pub(crate) fn notes(pitch: bool) -> Vec<String> {
    let mut v = vec![
        "Nacelle loads, 25.341(c): forces and moments that the nacelle puts into its mount at the nacelle CG, body axes x aft, y right, z up: -m a and -I alpha from the accelerations of the airplane and of the wing modes at the engine span station (rigid nacelle and pylon, mode shape and its spanwise slope for bending and roll, the mode twist about the elastic axis when `twist_rad_per_m` is given and no wing torsion otherwise, no in-plane modes, inertia products neglected). The engines are not fed back into the equations of motion beyond what the airplane mass, inertias and generalised modal masses already hold. Aerodynamic loads on the nacelle and propeller, thrust and torque are not included: add thrust and torque from `alder engine`.".to_string(),
        "Gust criteria: 25.341(a) vertical and lateral discrete gusts tuned separately (H 30 to 350 ft, 5 ft steps then 1 ft around each maximum); (c)(1) one gust at any angle, the combined load max over time of sqrt(V^2 + L^2) with a common gradient distance and start; (c)(2) 0.85 sqrt(L_V^2 + L_L^2) with each gust at its own governing altitude and gradient at the same speed; 25.341(b) vertical and lateral continuous turbulence, U_sigma A_bar. Points VB, VC and VD (and halfway from VC to VD for turbulence) at sea level, the design altitude and Zmo. P_L = P_1g +/- the governing increment; the 1 g load here is the weight. Clean airplane only.".to_string(),
        "25.371 gyroscopic moments (AC 25.341-1 para 7.5): angular momentum at maximum rotating speed times the pitch rate (My is lateral-gust yaw rate, Mz vertical-gust pitch rate), superimposed on the solution and not fed back into the equations of motion; the sense of rotation does not change the peak values. The pitch rate of the engine includes the wing twist rate when the modes give it; bending rotation rates are not included.".to_string(),
    ];
    if !pitch {
        v.push("No [longitudinal]: the vertical gust model has no rigid pitch, so the pitch terms in Fx, Fz and My and the vertical-gust gyroscopic moment Mz are missing.".to_string());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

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
