//! MIL-A-8863C(AS) 3.13.3.2 emergency hoisting from carrier-deck catwalks and ditches (Navy version).
//!
//! Read from the page image (printed p. 25): (a) the landing gears rest on a plane inclined 45
//! degrees to the horizontal; (b) the airplane axis is at all angles in azimuth; (c) all wheels are
//! locked, with enough friction to keep them from rolling or skidding; (d) the vertical load factor
//! is 2.0; (e) the hoisting cable is normal to the horizontal.
//!
//! The cable is vertical and the weight is vertical, so ALDER takes the wheel reactions vertical
//! (earth axes) as well: the vertical force and the two tipping moments then fix the three
//! reactions for a given cable tension. The split of the horizontal friction forces among the
//! wheels cancels in total and is statically indeterminate; this is the solution in which every
//! wheel carries its friction in proportion to its normal load. The clause gives no cable tension,
//! so both ends of the range that keeps all three wheels on the plane are reported.

use crate::contract::{Contract, GearType, Issue, Severity};
use crate::loading::conditions;
use crate::units::G0;

pub const PLANE_DEG: f64 = 45.0;
pub const LOAD_FACTOR: f64 = 2.0;

#[derive(Clone, Copy, Debug)]
pub struct Input {
    /// Hoisting point (contract frame, m); without it the cable carries nothing.
    pub hoist_m: Option<[f64; 3]>,
    pub azimuth_step_deg: f64,
}

/// Force on the airplane at one wheel, body axes: forward, lateral (+y), up.
#[derive(Clone, Debug, PartialEq)]
pub struct WheelForce {
    pub leg: String,
    /// Magnitude; the direction is the earth vertical.
    pub reaction_n: f64,
    pub forward_n: f64,
    pub lateral_n: f64,
    pub vertical_n: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub condition: String,
    /// Uphill direction of the plane, from the nose toward the right wing.
    pub azimuth_deg: f64,
    pub cable_n: f64,
    pub cable_forward_n: f64,
    pub cable_lateral_n: f64,
    pub cable_vertical_n: f64,
    pub wheels: Vec<WheelForce>,
}

#[derive(Clone, Debug)]
pub struct Hoisting {
    pub rows: Vec<Row>,
    /// (condition, azimuth) where no cable tension from 0 to 2 W keeps all wheels on the plane.
    pub tipping: Vec<(String, f64)>,
    pub assumptions: Vec<String>,
}

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: V) -> V {
    let n = dot(a, a).sqrt();
    [a[0] / n, a[1] / n, a[2] / n]
}

fn det(m: [V; 3]) -> f64 {
    dot(m[0], cross(m[1], m[2]))
}

/// Solve the 3x3 system with rows `m` (Cramer).
fn solve(m: [V; 3], b: V) -> V {
    let d = det(m);
    [0, 1, 2].map(|col| {
        let mut n = m;
        for (row, x) in n.iter_mut().zip(b) {
            row[col] = x;
        }
        det(n) / d
    })
}

fn issue(path: &str, msg: &str, act: &str) -> Issue {
    Issue {
        severity: Severity::Error,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

pub fn compute(c: &Contract, inp: &Input) -> Result<Hoisting, Vec<Issue>> {
    let gear = c
        .gear
        .as_ref()
        .filter(|g| {
            g.legs.len() == 3 && matches!(g.kind, GearType::Tricycle | GearType::Taildragger)
        })
        .ok_or_else(|| {
            vec![issue(
                "gear",
                "emergency hoisting needs a tricycle or taildragger gear with three legs",
                "Add [gear] with three [[gear.legs]] (wheel contact points in position_m).",
            )]
        })?;
    let step = inp.azimuth_step_deg;
    if !(step > 0.0 && step <= 90.0) {
        return Err(vec![issue(
            "--azimuth-step-deg",
            "must be above 0 and at most 90",
            "Give a step such as 15.",
        )]);
    }
    let p: Vec<V> = gear.legs.iter().map(|l| l.position_m).collect();
    // Normal of the contact plane, pointing up through the airplane.
    let mut n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
    if n[2] < 0.0 {
        n = [-n[0], -n[1], -n[2]];
    }
    if dot(n, n).sqrt() < 1e-6 || n[2] <= 0.0 {
        return Err(vec![issue(
            "gear.legs",
            "the three wheel contact points do not define a plane under the airplane",
            "Check the leg positions.",
        )]);
    }
    let n = unit(n);
    let nose = [-1.0, 0.0, 0.0];
    let k = dot(nose, n);
    let e1 = unit(sub(nose, [n[0] * k, n[1] * k, n[2] * k]));
    let e2 = cross(e1, n);
    let conds = conditions(c);
    if conds.is_empty() {
        return Err(vec![issue("mass", "no mass items", "Add [[mass.items]].")]);
    }
    let (s, co) = PLANE_DEG.to_radians().sin_cos();
    let count = (360.0 / step).ceil() as usize;
    let mut rows = Vec::new();
    let mut tipping = Vec::new();
    for cond in &conds {
        let total = LOAD_FACTOR * cond.mass_kg * G0;
        let g = cond.cg_m;
        for i in 0..count {
            let az = i as f64 * step;
            let (sa, ca) = az.to_radians().sin_cos();
            // Earth vertical in body axes.
            let u: V = [0, 1, 2].map(|j| co * n[j] + s * (ca * e1[j] + sa * e2[j]));
            let k = dot(e2, u);
            let a = if k.abs() < 0.9 { e2 } else { e1 };
            let k = dot(a, u);
            let h1 = unit(sub(a, [u[0] * k, u[1] * k, u[2] * k]));
            let h2 = cross(u, h1);
            let m = [
                [1.0; 3],
                [0, 1, 2].map(|j| dot(sub(p[j], g), h1)),
                [0, 1, 2].map(|j| dot(sub(p[j], g), h2)),
            ];
            // Reactions are r0 + T dr for cable tension T.
            let r0 = solve(m, [total, 0.0, 0.0]);
            let (dr, t_max) = match inp.hoist_m {
                Some(h) => (
                    solve(m, [-1.0, -dot(sub(h, g), h1), -dot(sub(h, g), h2)]),
                    total,
                ),
                None => ([0.0; 3], 0.0),
            };
            let (mut lo, mut hi) = (0.0_f64, t_max);
            let tol = 1e-9 * total;
            for j in 0..3 {
                if dr[j].abs() < 1e-12 {
                    if r0[j] < -tol {
                        lo = f64::INFINITY;
                    }
                } else if dr[j] > 0.0 {
                    lo = lo.max(-r0[j] / dr[j]);
                } else {
                    hi = hi.min(-r0[j] / dr[j]);
                }
            }
            if lo > hi + tol {
                tipping.push((cond.name.clone(), az));
                continue;
            }
            let mut tensions = vec![lo];
            if hi - lo > 1e-6 * total {
                tensions.push(hi);
            }
            for t in tensions {
                let wheels = gear
                    .legs
                    .iter()
                    .enumerate()
                    .map(|(j, l)| {
                        let r = (r0[j] + t * dr[j]).max(0.0);
                        WheelForce {
                            leg: l.name.clone(),
                            reaction_n: r,
                            forward_n: -r * u[0],
                            lateral_n: r * u[1],
                            vertical_n: r * u[2],
                        }
                    })
                    .collect();
                rows.push(Row {
                    condition: cond.name.clone(),
                    azimuth_deg: az,
                    cable_n: t,
                    cable_forward_n: -t * u[0],
                    cable_lateral_n: t * u[1],
                    cable_vertical_n: t * u[2],
                    wheels,
                });
            }
        }
    }
    let mut assumptions = vec![
        "3.13.3.2: limit loads; wheel reactions taken vertical like the weight and the cable; the friction split among locked wheels is indeterminate, this one is in proportion to the normal load (friction coefficient 1.0 needed on the 45 degree plane).".to_string(),
        "The contact points are [[gear.legs]] position_m with struts and tires as given there; strut and tire deflection do not move them.".to_string(),
    ];
    if inp.hoist_m.is_none() {
        assumptions.push("No hoisting point given (--hoist-m): the cable carries nothing, so the whole 2.0 W is on the wheels.".into());
    }
    Ok(Hoisting {
        rows,
        tipping,
        assumptions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../../examples/light_twin_gear_far23.toml");

    fn contract() -> Contract {
        toml::from_str(EXAMPLE).unwrap()
    }

    #[test]
    fn every_row_is_in_equilibrium() {
        let c = contract();
        let h = [0.2, 0.0, 0.6];
        let r = compute(
            &c,
            &Input {
                hoist_m: Some(h),
                azimuth_step_deg: 15.0,
            },
        )
        .unwrap();
        assert!(!r.rows.is_empty());
        let legs = &c.gear.as_ref().unwrap().legs;
        for row in &r.rows {
            let cond = conditions(&c)
                .into_iter()
                .find(|x| x.name == row.condition)
                .unwrap();
            let w = cond.mass_kg * G0;
            let mut force = [
                row.cable_forward_n,
                row.cable_lateral_n,
                row.cable_vertical_n,
            ];
            // Moments about the CG in body axes (x = -forward).
            let mut moment = cross(
                sub(h, cond.cg_m),
                [
                    -row.cable_forward_n,
                    row.cable_lateral_n,
                    row.cable_vertical_n,
                ],
            );
            for (f, l) in row.wheels.iter().zip(legs) {
                force[0] += f.forward_n;
                force[1] += f.lateral_n;
                force[2] += f.vertical_n;
                let m = cross(
                    sub(l.position_m, cond.cg_m),
                    [-f.forward_n, f.lateral_n, f.vertical_n],
                );
                moment = [moment[0] + m[0], moment[1] + m[1], moment[2] + m[2]];
                assert!(f.reaction_n >= 0.0);
            }
            let total = dot(force, force).sqrt();
            assert!((total / (2.0 * w) - 1.0).abs() < 1e-6, "{row:?}");
            assert!(dot(moment, moment).sqrt() < 1e-6 * w, "{row:?} {moment:?}");
        }
    }

    #[test]
    fn nose_downhill_holds_the_wheels_from_sliding_forward() {
        let r = compute(
            &contract(),
            &Input {
                hoist_m: None,
                azimuth_step_deg: 90.0,
            },
        )
        .unwrap();
        let row = r.rows.iter().find(|r| r.azimuth_deg == 180.0).unwrap();
        for w in &row.wheels {
            assert!(w.forward_n <= 0.0 && w.vertical_n >= 0.0);
            assert!((w.forward_n + w.vertical_n).abs() < 1e-6 * w.reaction_n.max(1.0));
        }
        assert!(row.cable_n == 0.0);
    }

    #[test]
    fn needs_three_legs() {
        let mut c = contract();
        c.gear = None;
        let i = Input {
            hoist_m: None,
            azimuth_step_deg: 15.0,
        };
        assert!(compute(&c, &i).is_err());
    }
}
