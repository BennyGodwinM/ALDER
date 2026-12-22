//! Dynamic landing with your gear characteristics: 14 CFR 25.473(c)(1) and (3), and the response of a
//! structural mode to the rate of load application, 25.473(c)(4) and 25.305(c).
//!
//! Read from the rendered printed pages (govinfo PDF, 1 Jan 2017 edition): 25.473(a)-(d), printed p. 438, and
//! 25.305(c), printed p. 422. Both list what the method of analysis must take into account and print **no
//! method**. What follows is ALDER's own, and the results say so:
//!
//! * Rigid airplane in heave and pitch, wing lift equal to the weight (25.473(b)), no roll and no
//!   fore-and-aft motion. Each leg is an unsprung mass between a tire (your load-deflection curve) and a
//!   shock strut (your load-stroke curve, plus linear and velocity-squared damping). Gravity and lift are
//!   taken to cancel on every mass.
//! * Two ways of touching down: all wheels at once, and main wheels only (the nose or tail wheel does not
//!   reach the ground, the airplane pitching freely).
//! * A structural mode is one damped oscillator driven by the time history of the total ground reaction;
//!   the amplification is its peak response over the response to the same peak load applied slowly.
//!
//! The regulation asks for the gear characteristics to be validated by test (25.473(d), 25.723(a)): that is
//! a test, not a computation.

use crate::contract::{Gear, GearLeg, Issue, Severity, StructuralMode};
use crate::ground::{GroundCase, Layout, LegLoad};
use crate::loading::Condition;
use crate::units::{ft_to_m, G0};

/// Drag taken with the simulated vertical loads, 25.479(d)(1).
const DRAG_RATIO: f64 = 0.25;
/// Simulated time (s).
const DURATION_S: f64 = 1.5;

/// Load at `x` on a curve of (deflection, load) points with increasing deflection: linear between the
/// points, the last segment extended beyond them.
pub fn curve_load(points: &[[f64; 2]], x: f64) -> f64 {
    let n = points.len();
    if n == 0 {
        return 0.0;
    }
    if n == 1 {
        return points[0][1];
    }
    let i = points.partition_point(|p| p[0] < x).clamp(1, n - 1);
    let (a, b) = (points[i - 1], points[i]);
    a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])
}

fn steepest(points: &[[f64; 2]]) -> f64 {
    points
        .windows(2)
        .map(|w| (w[1][1] - w[0][1]) / (w[1][0] - w[0][0]))
        .fold(0.0, f64::max)
}

/// One leg of the model.
#[derive(Clone, Debug)]
pub struct DropLeg {
    pub name: String,
    /// Distance aft of the CG (m).
    pub x_m: f64,
    pub unsprung_kg: f64,
    pub strut: Vec<[f64; 2]>,
    pub tire: Vec<[f64; 2]>,
    /// Linear damping (N s/m).
    pub c1: f64,
    /// Velocity-squared damping (N s2/m2).
    pub c2: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LegPeak {
    /// Largest tire load (N) and when it occurs (s).
    pub load_n: f64,
    pub time_s: f64,
    /// Largest strut stroke and tire deflection (m).
    pub stroke_m: f64,
    pub tire_deflection_m: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub peaks: Vec<LegPeak>,
    /// The tire loads of all legs at the instant of each leg's peak.
    pub at_peak: Vec<Vec<f64>>,
    /// Total ground reaction against time (s, N).
    pub history: Vec<[f64; 2]>,
}

/// Drop the airplane: `mass_kg` total, pitch inertia `iyy` about the CG, sink speed `sink_ms`, every wheel
/// of `legs` touching at time zero.
pub fn simulate(mass_kg: f64, iyy: f64, sink_ms: f64, legs: &[DropLeg]) -> Drop {
    let n = legs.len();
    let sprung = mass_kg - legs.iter().map(|l| l.unsprung_kg).sum::<f64>();
    // The extension stop: stiff enough that the preload is taken up in 2 mm.
    let stop: Vec<f64> = legs
        .iter()
        .map(|l| (20.0 * steepest(&l.strut)).max(curve_load(&l.strut, 0.0) / 0.002))
        .collect();
    let dt = legs
        .iter()
        .zip(&stop)
        .map(|(l, &k)| {
            let w = ((k + steepest(&l.tire)) / l.unsprung_kg).sqrt();
            let c = l.c1 + 4.0 * l.c2 * sink_ms;
            (0.1 / w).min(l.unsprung_kg / c.max(1e-9))
        })
        .fold(5e-4, f64::min)
        .max(2e-6);
    // State: z, w, theta, q, then z_u, w_u of each leg.
    let mut s = vec![0.0; 4 + 2 * n];
    s[1] = -sink_ms;
    for i in 0..n {
        s[5 + 2 * i] = -sink_ms;
    }
    let forces = |s: &[f64], i: usize| -> (f64, f64, f64, f64) {
        let l = &legs[i];
        let z = s[0] - l.x_m * s[2];
        let w = s[1] - l.x_m * s[3];
        let stroke = s[4 + 2 * i] - z;
        let rate = s[5 + 2 * i] - w;
        let spring = if stroke < 0.0 {
            curve_load(&l.strut, 0.0) + stop[i] * stroke
        } else {
            curve_load(&l.strut, stroke)
        };
        let strut = spring + l.c1 * rate + l.c2 * rate * rate.abs();
        let deflection = -s[4 + 2 * i];
        let tire = if deflection > 0.0 {
            curve_load(&l.tire, deflection).max(0.0)
        } else {
            0.0
        };
        (strut, tire, stroke, deflection)
    };
    let deriv = |s: &[f64], d: &mut [f64]| {
        let (mut f, mut m) = (0.0, 0.0);
        for (i, l) in legs.iter().enumerate() {
            let (strut, tire, _, _) = forces(s, i);
            f += strut;
            m -= l.x_m * strut;
            d[4 + 2 * i] = s[5 + 2 * i];
            d[5 + 2 * i] = (tire - strut) / l.unsprung_kg;
        }
        d[0] = s[1];
        d[1] = f / sprung;
        d[2] = s[3];
        d[3] = m / iyy;
    };
    let mut out = Drop {
        peaks: vec![LegPeak::default(); n],
        at_peak: vec![vec![0.0; n]; n],
        history: vec![[0.0, 0.0]],
    };
    let len = s.len();
    let (mut k1, mut k2, mut k3, mut k4) = (
        vec![0.0; len],
        vec![0.0; len],
        vec![0.0; len],
        vec![0.0; len],
    );
    let mut tmp = vec![0.0; len];
    let steps = (DURATION_S / dt).ceil() as usize;
    let sample = (steps / 3000).max(1);
    for step in 1..=steps {
        deriv(&s, &mut k1);
        for j in 0..len {
            tmp[j] = s[j] + 0.5 * dt * k1[j];
        }
        deriv(&tmp, &mut k2);
        for j in 0..len {
            tmp[j] = s[j] + 0.5 * dt * k2[j];
        }
        deriv(&tmp, &mut k3);
        for j in 0..len {
            tmp[j] = s[j] + dt * k3[j];
        }
        deriv(&tmp, &mut k4);
        for j in 0..len {
            s[j] += dt / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
        }
        let t = step as f64 * dt;
        let loads: Vec<(f64, f64, f64, f64)> = (0..n).map(|i| forces(&s, i)).collect();
        for (i, &(_, tire, stroke, deflection)) in loads.iter().enumerate() {
            let p = &mut out.peaks[i];
            p.stroke_m = p.stroke_m.max(stroke);
            p.tire_deflection_m = p.tire_deflection_m.max(deflection);
            if tire > p.load_n {
                p.load_n = tire;
                p.time_s = t;
                out.at_peak[i] = loads.iter().map(|x| x.1).collect();
            }
        }
        if step % sample == 0 {
            out.history.push([t, loads.iter().map(|x| x.1).sum()]);
        }
    }
    out
}

/// Peak response of a mode of frequency `f_hz` and damping `zeta` to the load history `(t, load)`, over the
/// peak load: the amplification over the static response to that peak. The free vibration after the history
/// ends is followed for three periods.
pub fn load_amplification(history: &[[f64; 2]], f_hz: f64, zeta: f64) -> f64 {
    let peak = history.iter().map(|p| p[1].abs()).fold(0.0, f64::max);
    let Some(&[end, _]) = history.last() else {
        return 0.0;
    };
    if peak <= 0.0 {
        return 0.0;
    }
    let w = 2.0 * std::f64::consts::PI * f_hz;
    let load = |t: f64| {
        if t > end {
            0.0
        } else {
            curve_load(history, t) / peak
        }
    };
    let dt = (1.0 / (200.0 * f_hz)).min(5e-4);
    let deriv = |x: f64, v: f64, t: f64| (v, w * w * (load(t) - x) - 2.0 * zeta * w * v);
    let (mut x, mut v, mut t, mut best) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    while t < end + 3.0 / f_hz {
        let a = deriv(x, v, t);
        let b = deriv(x + a.0 * dt / 2.0, v + a.1 * dt / 2.0, t + dt / 2.0);
        let c = deriv(x + b.0 * dt / 2.0, v + b.1 * dt / 2.0, t + dt / 2.0);
        let d = deriv(x + c.0 * dt, v + c.1 * dt, t + dt);
        x += dt / 6.0 * (a.0 + 2.0 * b.0 + 2.0 * c.0 + d.0);
        v += dt / 6.0 * (a.1 + 2.0 * b.1 + 2.0 * c.1 + d.1);
        t += dt;
        best = best.max(x.abs());
    }
    best
}

/// One leg in one simulated landing.
#[derive(Clone, Debug, PartialEq)]
pub struct DropRow {
    pub condition: String,
    /// "all wheels" or "main wheels only".
    pub touchdown: String,
    pub sink_ms: f64,
    pub weight_n: f64,
    pub leg: String,
    pub peak_n: f64,
    pub time_s: f64,
    pub stroke_m: f64,
    pub tire_deflection_m: f64,
    /// Inertia load factor of the CG: 1 + largest total ground reaction over weight.
    pub n_cg: f64,
    pub over_stroke: bool,
}

impl DropResults {
    /// The row with the largest peak load of each leg, touchdown and sink speed.
    pub fn governing(&self) -> Vec<&DropRow> {
        let mut out: Vec<&DropRow> = Vec::new();
        for r in &self.rows {
            match out.iter_mut().find(|k| {
                k.leg == r.leg && k.touchdown == r.touchdown && (k.sink_ms - r.sink_ms).abs() < 1e-9
            }) {
                Some(k) if r.peak_n > k.peak_n => *k = r,
                Some(_) => {}
                None => out.push(r),
            }
        }
        out
    }
}

/// Response of one structural mode, the largest over the simulated landings.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeResponse {
    pub name: String,
    pub frequency_hz: f64,
    pub amplification: f64,
    /// Where the load history came from.
    pub load: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropResults {
    pub rows: Vec<DropRow>,
    pub modes: Vec<ModeResponse>,
}

fn warn(path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

fn drop_leg(l: &GearLeg, x_cg: f64) -> Option<DropLeg> {
    let d = l.dynamics.as_ref()?;
    if d.strut_curve_m_n.len() < 2 || d.tire_curve_m_n.len() < 2 {
        return None;
    }
    Some(DropLeg {
        name: l.name.clone(),
        x_m: l.position_m[0] - x_cg,
        unsprung_kg: l.unsprung_mass_kg?,
        strut: d.strut_curve_m_n.clone(),
        tire: d.tire_curve_m_n.clone(),
        c1: d.strut_damping_nspm.unwrap_or(0.0),
        c2: d.strut_damping_quadratic_ns2pm2.unwrap_or(0.0),
    })
}

/// The design cases of the simulated landings of one loading condition, each with its weight (N): the
/// instant of each leg's peak load, with 25 % drag. `land` and `takeoff` are the masses (kg) at 10 and
/// 6 ft/s. Nothing without gear curves on every leg.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cases(
    gear: &Gear,
    lay: &Layout,
    cond: &Condition,
    iyy: f64,
    land_kg: f64,
    takeoff_kg: f64,
    out: &mut DropResults,
    histories: &mut Vec<Vec<[f64; 2]>>,
    issues: &mut Vec<Issue>,
) -> Vec<(GroundCase, f64)> {
    let legs: Vec<DropLeg> = gear
        .legs
        .iter()
        .filter_map(|l| drop_leg(l, cond.cg_m[0]))
        .collect();
    if legs.len() != gear.legs.len() || legs.is_empty() {
        issues.push(warn(
            "gear.legs.dynamics",
            "25.473(c)(1), (3) dynamic landing with your gear characteristics not computed: strut and tire curves and the unsprung mass are needed on every leg",
            "Give strut_curve_m_n, tire_curve_m_n and unsprung_mass_kg on each leg.",
        ));
        return Vec::new();
    }
    if iyy <= 0.0 || iyy.is_nan() {
        issues.push(warn(
            "longitudinal.iyy_kgm2",
            "25.473(c)(3) dynamic landing not computed: no pitch inertia",
            "Give the pitch inertia or mass items along the fuselage.",
        ));
        return Vec::new();
    }
    let mains: Vec<DropLeg> = legs
        .iter()
        .filter(|l| lay.is_main(&l.name))
        .cloned()
        .collect();
    let mut landings = vec![(10.0, land_kg)];
    if takeoff_kg > land_kg * (1.0 + 1e-9) {
        landings.push((6.0, takeoff_kg));
    }
    let mut cases = Vec::new();
    for (fps, mass) in landings {
        for (touchdown, set) in [("all wheels", &legs), ("main wheels only", &mains)] {
            let unsprung: f64 = set.iter().map(|l| l.unsprung_kg).sum();
            if unsprung >= mass || set.is_empty() {
                continue;
            }
            let sink = ft_to_m(fps);
            let d = simulate(mass, iyy, sink, set);
            let w = mass * G0;
            let n_cg = 1.0 + d.history.iter().map(|p| p[1]).fold(0.0, f64::max) / w;
            for (i, l) in set.iter().enumerate() {
                let p = d.peaks[i];
                let stroke = gear
                    .legs
                    .iter()
                    .find(|g| g.name == l.name)
                    .map_or(0.0, |g| g.stroke_m);
                out.rows.push(DropRow {
                    condition: cond.name.clone(),
                    touchdown: touchdown.into(),
                    sink_ms: sink,
                    weight_n: w,
                    leg: l.name.clone(),
                    peak_n: p.load_n,
                    time_s: p.time_s,
                    stroke_m: p.stroke_m,
                    tire_deflection_m: p.tire_deflection_m,
                    n_cg,
                    over_stroke: p.stroke_m > stroke,
                });
                cases.push((
                    GroundCase {
                        label: format!(
                            "dynamic landing, {fps:.0} fps, {touchdown}, at peak of {}",
                            l.name
                        ),
                        clause: "25.473(c), 25.479(d)(1)".into(),
                        legs: set
                            .iter()
                            .zip(&d.at_peak[i])
                            .map(|(l, &v)| LegLoad {
                                leg: l.name.clone(),
                                vertical_n: v,
                                drag_n: DRAG_RATIO * v,
                                side_n: 0.0,
                            })
                            .collect(),
                    },
                    w,
                ));
            }
            histories.push(d.history);
        }
    }
    cases
}

/// 25.305(c) and 25.473(c)(4): the amplification of each structural mode under the landing load histories,
/// or without them under a half-sine that peaks at the shortest main-gear `time_to_peak_load_s`.
pub(crate) fn modes(
    modes: &[StructuralMode],
    lay: &Layout,
    histories: &[Vec<[f64; 2]>],
    out: &mut DropResults,
    issues: &mut Vec<Issue>,
) {
    if modes.is_empty() {
        issues.push(warn(
            "gear.dynamics.structural_modes",
            "25.305(c) transient stresses and the 25.473(c)(4) airframe response are not computed: no structural modes given",
            "If structural flexibility can raise transient stresses, list the modes (frequency, damping) from analysis or ground vibration test.",
        ));
        return;
    }
    let t_s = lay
        .mains
        .iter()
        .filter_map(|l| l.dynamics.as_ref().and_then(|d| d.time_to_peak_load_s))
        .fold(f64::INFINITY, f64::min);
    let half_sine: Vec<[f64; 2]> = if histories.is_empty() && t_s.is_finite() {
        (0..=200)
            .map(|i| {
                let x = i as f64 / 200.0;
                [2.0 * t_s * x, (std::f64::consts::PI * x).sin()]
            })
            .collect()
    } else {
        Vec::new()
    };
    let (load, set): (&str, Vec<&Vec<[f64; 2]>>) = if !histories.is_empty() {
        ("simulated landing", histories.iter().collect())
    } else if !half_sine.is_empty() {
        ("half-sine to time_to_peak_load_s", vec![&half_sine])
    } else {
        issues.push(warn(
            "gear.legs.dynamics",
            "25.305(c) transient response not computed: no landing load history",
            "Give the gear curves (dynamic landing) or time_to_peak_load_s on the main legs.",
        ));
        return;
    };
    for m in modes {
        let amplification = set
            .iter()
            .map(|h| load_amplification(h, m.frequency_hz, m.damping_ratio))
            .fold(0.0, f64::max);
        out.modes.push(ModeResponse {
            name: m.name.clone(),
            frequency_hz: m.frequency_hz,
            amplification,
            load: load.into(),
        });
    }
}

/// The method of this module, for the assumptions of the results.
pub(crate) fn assumptions(out: &DropResults, list: &mut Vec<String>) {
    if !out.rows.is_empty() {
        list.push("25.473(c)(1), (3) print no method. ALDER's: rigid airplane in heave and pitch, lift = weight, your strut and tire curves and damping, wheels touching all at once or main wheels only; no roll, no spin-up drag in the motion, gravity and lift cancel on every mass. Each peak instant is a design case with 25 % aft drag (25.479(d)(1)). Validate the characteristics by test (25.473(d)).".into());
    }
    if !out.modes.is_empty() {
        list.push("25.305(c) and 25.473(c)(4) print no method. ALDER's: each structural mode is one damped oscillator driven by the total ground reaction history, without coupling back; the transient stress of that mode is its static value times the amplification. Fore-and-aft loads (spin-up, spring-back) are not included.".into());
    }
}
