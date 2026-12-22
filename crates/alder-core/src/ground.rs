//! Ground and landing loads, 14 CFR Part 23 (legacy detailed text, Amdt 23-48).
//!
//! Read from the printed pages of the 1 Jan 2017 edition of 14 CFR (govinfo PDF, pp. 230-232 for
//! 23.473-23.499 and p. 350-351 for Appendix C), not from OCR text:
//! * 23.473(d): descent velocity `V = 4.4 (W/S)^(1/4)` ft/s, not above 10 and not below 7.
//! * 23.473(e): wing lift up to 2/3 of the weight acts at the CG; ground reaction factor `n - L/W`.
//! * 23.473(g): inertia load factor not below 2.67, ground reaction load factor not below 2.0.
//! * Appendix C: level and tail-down landing, vertical `n W`, fore-aft `K n W` with K = 0.25 up to
//!   3,000 lb and 0.33 from 6,000 lb, linear between; main wheel and nose/tail wheel shares by
//!   the wheelbase geometry (`a'/d'`, `b'/d'`, `a/d`, `b/d`).
//! * 23.483 one-wheel, 23.485 side load (n = 1.33, side 0.83 W split 0.5 W inboard on one side and
//!   0.33 W outboard on the other), 23.493 braked roll (1.33, drag 0.8 x vertical),
//!   23.499 nose wheel (vertical 2.25 x static; aft drag 0.8, forward 0.4, side 0.7 x vertical).
//!
//! The limit inertia load factor itself comes from a drop test (23.723). ALDER has no shock-absorber
//! data beyond the stroke, so it uses a rational energy estimate with an assumed efficiency and
//! flags it; replace it with the tested value through `--n-inertia`.
//!
//! Not modelled: tail wheel supplementary loads (23.497), steering (23.499(d), (e)), spin-up and
//! spring-back (Appendix D, only the 23.479(b) minimum of 25 % is applied through K), tip tank
//! dynamics (23.479(d)), unbalanced moments (balanced by inertia, not resolved here).
//!
//! Axes: x aft, y right, z up. Vertical is positive up, drag positive aft, side positive +y.

use crate::contract::{Contract, GearType, Issue, Severity};
use crate::loading::conditions;
use crate::units::*;

const LB_PER_KG: f64 = 2.204_622_621_848_776;
/// Shock absorber efficiency assumed in the energy estimate (oleo-pneumatic typical, not from the contract).
pub const ASSUMED_EFFICIENCY: f64 = 0.7;

#[derive(Clone, Debug, PartialEq)]
pub struct LegLoad {
    pub leg: String,
    pub vertical_n: f64,
    pub drag_n: f64,
    pub side_n: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroundCase {
    pub label: String,
    pub clause: String,
    pub legs: Vec<LegLoad>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroundLoads {
    pub weight_n: f64,
    pub descent_velocity_ms: f64,
    pub n_inertia: f64,
    pub n_inertia_basis: String,
    pub lift_fraction: f64,
    pub k: f64,
    pub cases: Vec<GroundCase>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn issue(sev: Severity, path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: sev,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

/// Descent velocity in ft/s, 23.473(d), from the wing loading in lbf/ft2.
pub fn descent_velocity_fps(ws_psf: f64) -> f64 {
    (4.4 * ws_psf.powf(0.25)).clamp(7.0, 10.0)
}

/// Appendix C factor K for the fore-aft component: 0.25 at or below 3,000 lb, 0.33 at or above 6,000 lb.
pub fn k_factor(w_lb: f64) -> f64 {
    0.25 + 0.08 * ((w_lb - 3000.0) / 3000.0).clamp(0.0, 1.0)
}

pub fn compute(c: &Contract, n_inertia_override: Option<f64>) -> Result<GroundLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, n_inertia_override))
}

fn compute_rules(c: &Contract, n_inertia_override: Option<f64>) -> Result<GroundLoads, Vec<Issue>> {
    if c.aircraft.cert_basis.is_part25() {
        return crate::ground25::compute(c, n_inertia_override);
    }
    if !c.aircraft.cert_basis.is_part23() {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "ground loads are implemented for far23 and far25 only",
            "Use cert_basis = \"far23\" or \"cs23\".",
        )]);
    }
    let Some(gear) = &c.gear else {
        return Err(vec![issue(
            Severity::Error,
            "gear",
            "missing",
            "Add [gear] with kind and one [[gear.legs]] entry per leg (name, position_m, stroke_m).",
        )]);
    };
    let cond = conditions(c).into_iter().next().ok_or_else(|| {
        vec![issue(
            Severity::Error,
            "mass",
            "no mass items",
            "Add [[mass.items]].",
        )]
    })?;
    let wing_area: f64 = c
        .surfaces
        .iter()
        .filter(|s| s.kind == crate::contract::SurfaceKind::Wing)
        .map(|s| s.area_m2)
        .sum();
    if wing_area <= 0.0 {
        return Err(vec![issue(
            Severity::Error,
            "surfaces",
            "no wing",
            "Add the wing to [[surfaces]].",
        )]);
    }
    let mut issues = Vec::new();
    let cgx = cond.cg_m[0];
    let (nose_like, mains): (Vec<_>, Vec<_>) = match gear.kind {
        GearType::Tricycle => gear.legs.iter().partition(|l| l.position_m[0] < cgx),
        GearType::Taildragger => gear.legs.iter().partition(|l| l.position_m[0] > cgx),
        _ => (Vec::new(), gear.legs.iter().collect()),
    };
    if mains.is_empty() {
        return Err(vec![issue(
            Severity::Error,
            "gear.legs",
            "no main legs found",
            "Give each leg a position; tricycle nose legs are forward of the CG, tail wheels aft of it.",
        )]);
    }
    if matches!(gear.kind, GearType::Tricycle | GearType::Taildragger) && nose_like.len() != 1 {
        return Err(vec![issue(
            Severity::Error,
            "gear.legs",
            format!(
                "expected exactly one {} leg, found {}",
                if gear.kind == GearType::Tricycle {
                    "nose"
                } else {
                    "tail"
                },
                nose_like.len()
            ),
            "Give exactly one nose (forward of the CG) or tail (aft of the CG) leg.",
        )]);
    }
    let w = cond.mass_kg * G0;
    let w_lb = cond.mass_kg * LB_PER_KG;
    let ws_psf = w / wing_area / PA_PER_PSF;
    let v_fps = descent_velocity_fps(ws_psf);
    let v = ft_to_m(v_fps);
    let lift = 2.0 / 3.0;
    let stroke = mains.iter().map(|l| l.stroke_m).sum::<f64>() / mains.len() as f64;
    let (n, basis) = match n_inertia_override {
        Some(n) => (n.max(2.67), "given (drop test)"),
        None => {
            let n_gr = v * v / (2.0 * G0 * ASSUMED_EFFICIENCY * stroke)
                + (1.0 - lift) / ASSUMED_EFFICIENCY;
            issues.push(issue(
                Severity::Warning,
                "gear.legs.stroke_m",
                format!(
                    "limit inertia load factor estimated by energy balance (efficiency {ASSUMED_EFFICIENCY}, stroke {stroke:.3} m)"
                ),
                "Use the limit load factor from the 23.723 drop test with --n-inertia.",
            ));
            ((n_gr + lift).max(2.67), "estimated")
        }
    };
    let n_gr = (n - lift).max(2.0);
    let k = k_factor(w_lb);
    let nm = mains.len() as f64;
    let (vr_share, vf_share) = match (gear.kind, nose_like.first()) {
        (GearType::Tricycle | GearType::Taildragger, Some(f)) => {
            // Moment balance about the CG: main share = (x_f - x_cg)/(x_f - x_main_mean).
            let xm = mains.iter().map(|l| l.position_m[0]).sum::<f64>() / nm;
            let d = (f.position_m[0] - xm).abs();
            ((f.position_m[0] - cgx).abs() / d, (xm - cgx).abs() / d)
        }
        _ => (1.0, 0.0),
    };
    let mut cases = Vec::new();
    let leg = |name: &str, v: f64, d: f64, s: f64| LegLoad {
        leg: name.into(),
        vertical_n: v,
        drag_n: d,
        side_n: s,
    };
    let split =
        |label: &str, clause: &str, vert: f64, drag: f64, share: f64, nf: Option<(f64, f64)>| {
            let mut legs: Vec<LegLoad> = mains
                .iter()
                .map(|l| leg(&l.name, vert * share / nm, drag * share / nm, 0.0))
                .collect();
            if let (Some(f), Some((fv, fd))) = (nose_like.first(), nf) {
                legs.push(leg(&f.name, fv, fd, 0.0));
            }
            GroundCase {
                label: label.into(),
                clause: clause.into(),
                legs,
            }
        };
    match gear.kind {
        GearType::Taildragger => {
            cases.push(split(
                "level landing",
                "23.479(a)(1), App. C",
                n_gr * w,
                k * n * w,
                1.0,
                None,
            ));
            cases.push(split(
                "tail-down landing",
                "23.481(a)(1), App. C",
                n_gr * w,
                0.0,
                vr_share,
                Some((n_gr * w * vf_share, 0.0)),
            ));
        }
        GearType::Tricycle => {
            cases.push(split(
                "level landing, nose wheel just clear",
                "23.479(a)(2)(ii), App. C",
                n_gr * w,
                k * n * w,
                1.0,
                None,
            ));
            cases.push(split(
                "level landing, inclined reactions",
                "23.479(a)(2)(i), App. C",
                n_gr * w,
                k * n * w,
                vr_share,
                Some((n_gr * w * vf_share, k * n * w * vf_share)),
            ));
            cases.push(split(
                "tail-down landing",
                "23.481(a)(2), (b), App. C",
                n_gr * w,
                0.0,
                1.0,
                None,
            ));
        }
        _ => {
            cases.push(split(
                "level landing",
                "23.479(a), App. C",
                n_gr * w,
                k * n * w,
                1.0,
                None,
            ));
        }
    }
    // 23.483 one-wheel: the side's reactions from the level landing; each main carries its own half.
    if mains.len() >= 2 {
        let lvl = &cases[0];
        let one = &lvl.legs[0];
        cases.push(GroundCase {
            label: "one-wheel landing".into(),
            clause: "23.483".into(),
            legs: vec![leg(&one.leg, one.vertical_n, one.drag_n, 0.0)],
        });
        // 23.485 side load: vertical 1.33 W equally on the main wheels; side 0.83 W, 0.5 W inboard on
        // one side and 0.33 W outboard on the other, at the ground contact point.
        let mut legs: Vec<LegLoad> = mains
            .iter()
            .map(|l| leg(&l.name, 1.33 * w / nm, 0.0, 0.0))
            .collect();
        // Inboard = toward the centreline: the right leg (y > 0) is pushed to -y.
        for (i, l) in mains.iter().enumerate() {
            let right = l.position_m[1] > 0.0;
            let loaded_inboard = i == 0;
            let side = if loaded_inboard {
                if right {
                    -0.5 * w
                } else {
                    0.5 * w
                }
            } else if right {
                0.33 * w
            } else {
                -0.33 * w
            };
            legs[i].side_n = side;
        }
        cases.push(GroundCase {
            label: "side load".into(),
            clause: "23.485".into(),
            legs,
        });
    } else {
        issues.push(issue(
            Severity::Warning,
            "gear.legs",
            "fewer than two main legs; one-wheel and side-load conditions skipped",
            "Add both main legs.",
        ));
    }
    // 23.493 braked roll: vertical factor 1.33 with the 23.479 shares, drag 0.8 x vertical.
    let br_share = if gear.kind == GearType::Tricycle {
        vr_share
    } else {
        1.0
    };
    let mut legs: Vec<LegLoad> = mains
        .iter()
        .map(|l| {
            let vz = 1.33 * w * br_share / nm;
            leg(&l.name, vz, 0.8 * vz, 0.0)
        })
        .collect();
    if let (Some(f), GearType::Tricycle) = (nose_like.first(), gear.kind) {
        legs.push(leg(&f.name, 1.33 * w * vf_share, 0.0, 0.0));
    }
    cases.push(GroundCase {
        label: "braked roll".into(),
        clause: "23.493".into(),
        legs,
    });
    // 23.499 nose wheel supplementary loads: vertical 2.25 x static load on the wheel.
    if let (Some(f), GearType::Tricycle) = (nose_like.first(), gear.kind) {
        let stat = w * vf_share;
        for (label, clause, drag, side) in [
            ("nose wheel aft load", "23.499(a)", 0.8, 0.0),
            ("nose wheel forward load", "23.499(b)", -0.4, 0.0),
            ("nose wheel side load", "23.499(c)", 0.0, 0.7),
        ] {
            cases.push(GroundCase {
                label: label.into(),
                clause: clause.into(),
                legs: vec![leg(
                    &f.name,
                    2.25 * stat,
                    drag * 2.25 * stat,
                    side * 2.25 * stat,
                )],
            });
        }
    }
    issues.push(issue(
        Severity::Warning,
        "gear",
        "23.497 tail wheel loads, 23.499(d), (e) steering and Appendix D spin-up are not modelled; unbalanced moments are not resolved",
        "Add them before relying on the gear and fuselage attachment loads.",
    ));
    let assumptions = vec![
        "Design landing weight is the full-load condition mass (the highest, conservative against 23.473(b)).".to_string(),
        "Wing lift 2/3 W at the CG, so the ground reaction factor is n - 2/3 with a floor of 2.0 (23.473(e), (g)).".to_string(),
        format!("Inertia load factor floor 2.67 (23.473(g)); the energy estimate assumes shock absorber efficiency {ASSUMED_EFFICIENCY}."),
        "Gear shares use the wheelbase moment balance of Appendix C; drag acts at the ground contact point.".to_string(),
        "Loads are limit loads.".to_string(),
    ];
    Ok(GroundLoads {
        weight_n: w,
        descent_velocity_ms: v,
        n_inertia: n,
        n_inertia_basis: basis.into(),
        lift_fraction: lift,
        k,
        cases,
        assumptions,
        issues,
    })
}

pub fn to_json(g: &GroundLoads) -> String {
    use serde_json::json;
    let v = json!({
        "weight_n": g.weight_n, "descent_velocity_ms": g.descent_velocity_ms,
        "n_inertia": g.n_inertia, "n_inertia_basis": g.n_inertia_basis,
        "lift_fraction": g.lift_fraction, "k": g.k,
        "assumptions": g.assumptions,
        "issues": g.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "cases": g.cases.iter().map(|k| json!({
            "label": k.label, "clause": k.clause,
            "legs": k.legs.iter().map(|l| json!({"leg": l.leg, "vertical_n": l.vertical_n, "drag_n": l.drag_n, "side_n": l.side_n})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    GroundCase { label, clause }
    GroundLoads { cases, n_inertia_basis, assumptions, issues }
}
crate::cs_result!(GroundLoads);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descent_velocity_23_473_d() {
        // 4.4 (W/S)^0.25: 16 psf -> 8.8; bounded to 7..10 ft/s.
        assert!((descent_velocity_fps(16.0) - 8.8).abs() < 1e-9);
        assert_eq!(descent_velocity_fps(100.0), 10.0);
        assert_eq!(descent_velocity_fps(1.0), 7.0);
    }

    #[test]
    fn k_factor_appendix_c() {
        assert_eq!(k_factor(2000.0), 0.25);
        assert!((k_factor(4500.0) - 0.29).abs() < 1e-12);
        assert_eq!(k_factor(9000.0), 0.33);
    }
}
