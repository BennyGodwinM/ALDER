//! Tie-down point loads in a 65 knot horizontal wind, 14 CFR 23.415(c) and 25.519(c)
//! (CS 23.415(c) prints 120 km/h).
//!
//! The rules give the wind speed and ask for every direction; they give no aerodynamic coefficients
//! and no load distribution. Both are yours or ALDER's assumption:
//! * **Yours** (`[gear.tie_down]`): the force and moment coefficients of the parked airplane at each
//!   wind azimuth, the tie-down fittings and the ground anchors of their ropes.
//! * **ALDER's** (a rigid-body static solution): the wind force is `q S C` and the moment `q S L C_m`
//!   with `q` at 65 knots and sea-level density; the airplane is rigid; each wheel gives a vertical
//!   reaction only and only in compression (no tyre friction and no chocks, so the ropes hold all the
//!   side and drag load); each rope pulls only, along the line to its anchor; all ropes have the same
//!   stiffness, much softer than the wheels. More ropes than three make the split depend on that
//!   stiffness assumption.

use crate::contract::{CertBasis, Contract, Issue, Severity, TieDownPoint};
use crate::loading::conditions;
use crate::units::{G0, MS_PER_KT};

/// The wind speed of 23.415(c) and 25.519(c).
const WIND_KT: f64 = 65.0;
/// CS 23.415(c) prints the wind as 120 km/h (65 knots).
const CS23_WIND_KMH: f64 = 120.0;
/// Wheel stiffness over rope stiffness.
const WHEEL_STIFFNESS: f64 = 1000.0;

#[derive(Clone, Debug, PartialEq)]
pub struct TieCase {
    pub azimuth_deg: f64,
    pub condition: String,
    pub mass_kg: f64,
    /// Wind force (aft, right, up), N.
    pub force_n: [f64; 3],
    /// False when the ropes and wheels cannot hold the airplane in this wind.
    pub holds: bool,
    /// Rope tensions, N, in the order of the tie-down points.
    pub tensions_n: Vec<f64>,
    /// Vertical wheel reactions, N, in the order of the gear legs.
    pub wheels_n: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TiePoint {
    pub name: String,
    /// Largest rope tension over all azimuths and weights, N (limit).
    pub tension_n: f64,
    /// That rope's force on the airplane fitting (aft, right, up), N.
    pub force_n: [f64; 3],
    pub azimuth_deg: f64,
    pub condition: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TieDownResult {
    pub clause: String,
    /// The wind speed as the rule prints it.
    pub wind: &'static str,
    pub wind_ms: f64,
    pub q_pa: f64,
    pub cases: Vec<TieCase>,
    pub points: Vec<TiePoint>,
    pub assumptions: Vec<String>,
}

fn issue(path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

fn dot(a: &[f64; 6], b: &[f64; 6]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn solve6(mut a: [[f64; 7]; 6]) -> [f64; 6] {
    for p in 0..6 {
        let best = (p..6)
            .max_by(|&x, &y| a[x][p].abs().total_cmp(&a[y][p].abs()))
            .unwrap_or(p);
        a.swap(p, best);
        let pivot = a[p];
        for (r, row) in a.iter_mut().enumerate() {
            if r != p {
                let k = row[p] / pivot[p];
                for (v, pv) in row.iter_mut().zip(&pivot) {
                    *v -= k * pv;
                }
            }
        }
    }
    std::array::from_fn(|i| a[i][6] / a[i][i])
}

/// One support as a generalised direction: the displacement that loads it is `g . u`.
struct Support {
    g: [f64; 6],
    k: f64,
}

impl Support {
    /// Support at `r` from the CG that pushes or pulls along the unit vector `e`; moving against `e` loads it.
    fn new(r: [f64; 3], e: [f64; 3], k: f64, len: f64) -> Self {
        let c = [
            r[1] * e[2] - r[2] * e[1],
            r[2] * e[0] - r[0] * e[2],
            r[0] * e[1] - r[1] * e[0],
        ];
        Support {
            g: [-e[0], -e[1], -e[2], -c[0] / len, -c[1] / len, -c[2] / len],
            k,
        }
    }
    fn force(&self, u: &[f64; 6]) -> f64 {
        self.k * dot(&self.g, u).max(0.0)
    }
}

/// Static equilibrium of the rigid body on one-sided supports: minimise the convex energy
/// `sum k/2 max(0, g.u)^2 - f.u` by a damped Newton iteration. `None` when no equilibrium exists.
fn equilibrium(supports: &[Support], f: [f64; 6]) -> Option<[f64; 6]> {
    let scale = f.iter().map(|v| v.abs()).fold(0.0, f64::max).max(1e-9);
    let energy = |u: &[f64; 6]| {
        supports
            .iter()
            .map(|s| 0.5 * s.k * dot(&s.g, u).max(0.0).powi(2))
            .sum::<f64>()
            - dot(&f, u)
    };
    let mut u = [0.0; 6];
    for it in 0..500 {
        let mut grad = f.map(|v| -v);
        let mut h = [[0.0; 7]; 6];
        for s in supports {
            let x = dot(&s.g, &u);
            // At the first step every support is taken as active to leave the unloaded start.
            if x > 0.0 || it == 0 {
                for i in 0..6 {
                    grad[i] += s.k * x.max(0.0) * s.g[i];
                    for (h, g) in h[i].iter_mut().zip(s.g) {
                        *h += s.k * s.g[i] * g;
                    }
                }
            }
        }
        if grad.iter().all(|g| g.abs() < 1e-8 * scale) {
            return Some(u);
        }
        for (i, row) in h.iter_mut().enumerate() {
            row[i] += 1e-9;
            row[6] = -grad[i];
        }
        let d = solve6(h);
        let slope = dot(&grad, &d);
        let e0 = energy(&u);
        let mut t = 1.0;
        let mut next = u;
        for _ in 0..60 {
            next = std::array::from_fn(|i| u[i] + t * d[i]);
            if energy(&next) <= e0 + 1e-4 * t * slope {
                break;
            }
            t *= 0.5;
        }
        u = next;
        if u.iter().any(|v| !v.is_finite() || v.abs() > 1e9 * scale) {
            return None;
        }
    }
    None
}

/// Unit vector from the fitting to its anchor.
fn rope(p: &TieDownPoint) -> [f64; 3] {
    let d: [f64; 3] = std::array::from_fn(|i| p.anchor_m[i] - p.position_m[i]);
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
    d.map(|v| v / n)
}

/// The tie-down point loads under `clause`; a warning and `None` when the data is missing.
pub(crate) fn compute(
    c: &Contract,
    clause: &'static str,
    issues: &mut Vec<Issue>,
) -> Option<TieDownResult> {
    let gear = c.gear.as_ref()?;
    let Some(t) = &gear.tie_down else {
        issues.push(issue(
            "gear.tie_down",
            format!("{clause}: the loads at the tie-down points and their structure are not computed (no tie-down data)"),
            "If the airplane has tie-down points, give [gear.tie_down] with the points, rope anchors and wind coefficients.",
        ));
        return None;
    };
    let (wind_ms, wind) = if c.aircraft.cert_basis == CertBasis::Cs23 {
        (CS23_WIND_KMH / 3.6, "120 km/h")
    } else {
        (WIND_KT * MS_PER_KT, "65 knot")
    };
    let q = 0.5 * crate::atmosphere::RHO0 * wind_ms.powi(2);
    let mut az: Vec<f64> = t
        .wind
        .iter()
        .map(|w| w.azimuth_deg.rem_euclid(360.0))
        .collect();
    az.sort_by(f64::total_cmp);
    let gap = az
        .iter()
        .zip(az.iter().skip(1).chain(az.first()))
        .map(|(a, b)| (b - a - 1e-9).rem_euclid(360.0))
        .fold(0.0, f64::max);
    if gap > 45.0 + 1e-6 || az.len() < 2 {
        issues.push(issue(
            "gear.tie_down.wind",
            format!("{clause} asks for a wind from any direction; the largest gap between your azimuths is over 45 degrees and only the listed azimuths are computed"),
            "Add wind rows all round the airplane, including quartering winds.",
        ));
    }
    let len = t.reference_length_m.max(1.0);
    let mut cases = Vec::new();
    for cond in conditions(c) {
        let mass = t.max_mass_kg.map_or(cond.mass_kg, |m| cond.mass_kg.min(m));
        let cg = cond.cg_m;
        let rel = |p: [f64; 3]| [p[0] - cg[0], p[1] - cg[1], p[2] - cg[2]];
        let mut supports: Vec<Support> = gear
            .legs
            .iter()
            .map(|l| Support::new(rel(l.position_m), [0.0, 0.0, 1.0], WHEEL_STIFFNESS, len))
            .collect();
        let ropes: Vec<[f64; 3]> = t.points.iter().map(rope).collect();
        supports.extend(
            t.points
                .iter()
                .zip(&ropes)
                .map(|(p, &e)| Support::new(rel(p.position_m), e, 1.0, len)),
        );
        for w in &t.wind {
            let force = w.force.map(|v| q * t.reference_area_m2 * v);
            let r = rel(t.moment_reference_m);
            let couple = w
                .moment
                .map(|v| q * t.reference_area_m2 * t.reference_length_m * v);
            let m = [
                couple[0] + r[1] * force[2] - r[2] * force[1],
                couple[1] + r[2] * force[0] - r[0] * force[2],
                couple[2] + r[0] * force[1] - r[1] * force[0],
            ];
            let load = [
                force[0],
                force[1],
                force[2] - mass * G0,
                m[0] / len,
                m[1] / len,
                m[2] / len,
            ];
            let u = equilibrium(&supports, load);
            let forces: Vec<f64> = u.map_or_else(
                || vec![0.0; supports.len()],
                |u| supports.iter().map(|s| s.force(&u)).collect(),
            );
            let (wheels, tensions) = forces.split_at(gear.legs.len());
            cases.push(TieCase {
                azimuth_deg: w.azimuth_deg,
                condition: cond.name.clone(),
                mass_kg: mass,
                force_n: force,
                holds: u.is_some(),
                tensions_n: tensions.to_vec(),
                wheels_n: wheels.to_vec(),
            });
        }
    }
    if cases.iter().any(|k| !k.holds) {
        issues.push(issue(
            "gear.tie_down.points",
            format!("{clause}: the ropes cannot hold the airplane in {} of the wind cases (with wheel friction ignored); those cases have no loads", cases.iter().filter(|k| !k.holds).count()),
            "Give ropes that restrain fore-aft, side and yaw along their own lines, with anchors spread outward from the fittings (a rope in the plane of symmetry gives no side restraint in this linear solution).",
        ));
    }
    let points = t
        .points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut best: Option<&TieCase> = None;
            for k in cases.iter().filter(|k| k.holds) {
                if best.is_none_or(|b| k.tensions_n[i] > b.tensions_n[i]) {
                    best = Some(k);
                }
            }
            let tension = best.map_or(0.0, |k| k.tensions_n[i]);
            TiePoint {
                name: p.name.clone(),
                tension_n: tension,
                force_n: rope(p).map(|e| e * tension),
                azimuth_deg: best.map_or(0.0, |k| k.azimuth_deg),
                condition: best.map_or_else(String::new, |k| k.condition.clone()),
            }
        })
        .collect();
    Some(TieDownResult {
        clause: clause.to_string(),
        wind,
        wind_ms,
        q_pa: q,
        cases,
        points,
        assumptions: vec![
            format!("{clause}: {wind} horizontal wind, sea-level density (q = {q:.0} Pa); wind force and moment from your coefficients."),
            "Rigid airplane; wheels react vertically in compression only (no friction, no chocks); ropes pull only, all with the same stiffness, much softer than the wheels.".to_string(),
            "Every loading condition, at most the declared tie-down weight; only the listed azimuths. Limit loads.".to_string(),
        ],
    })
}

impl TieDownResult {
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::json;
        json!({
            "clause": self.clause, "wind_kt": self.wind_ms / MS_PER_KT, "q_pa": self.q_pa,
            "assumptions": self.assumptions,
            "points": self.points.iter().map(|p| json!({"name": p.name, "tension_n": p.tension_n,
                "force_n": p.force_n, "azimuth_deg": p.azimuth_deg, "condition": p.condition})).collect::<Vec<_>>(),
            "cases": self.cases.iter().map(|k| json!({"azimuth_deg": k.azimuth_deg,
                "condition": k.condition, "mass_kg": k.mass_kg, "wind_force_n": k.force_n,
                "holds": k.holds, "rope_tensions_n": k.tensions_n,
                "wheel_vertical_n": k.wheels_n})).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_side_wind_goes_into_the_rope_that_leans_into_it() {
        // Body: weight 100 down on three wheels at z = 0, side force 30 to +y at the CG height z = 0.
        // Ropes at the CG plane toward (+-1, 0, ...) in y at 45 degrees down: the one anchored on the
        // -y side pulls. Its horizontal part is 30, so its tension is 30 sqrt(2) and it adds 30 down.
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let wheels = [[-2.0, 0.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0]];
        let mut s: Vec<Support> = wheels
            .iter()
            .map(|&r| Support::new(r, [0.0, 0.0, 1.0], WHEEL_STIFFNESS, 1.0))
            .collect();
        // Fore and aft ropes on the centreline keep the yaw determinate.
        for x in [-2.0, 1.0] {
            for y in [-h, h] {
                s.push(Support::new([x, 0.0, 0.0], [0.0, y, -h], 1.0, 1.0));
            }
        }
        let u = equilibrium(&s, [0.0, 30.0, -100.0, 0.0, 0.0, 0.0]).unwrap();
        let t: Vec<f64> = s.iter().map(|s| s.force(&u)).collect();
        let horizontal: f64 = (t[3] + t[5]) * h;
        assert!((horizontal - 30.0).abs() < 1e-5, "{t:?}");
        assert!(t[4].abs() < 1e-9 && t[6].abs() < 1e-9);
        assert!((t[0] + t[1] + t[2] - 130.0).abs() < 1e-5, "{t:?}");
        // With vertical ropes only nothing holds the side force.
        let mut v = s.drain(..3).collect::<Vec<_>>();
        v.push(Support::new([0.0; 3], [0.0, 0.0, -1.0], 1.0, 1.0));
        assert!(equilibrium(&v, [0.0, 30.0, -100.0, 0.0, 0.0, 0.0]).is_none());
    }
}

crate::cite_fields! {
    TieCase { condition }
    TiePoint { condition }
    TieDownResult { clause, cases, points, assumptions }
}
