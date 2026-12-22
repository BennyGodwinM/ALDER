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

use crate::contract::{CertBasis, Contract, Gear, GearLeg, GearType, Issue, Severity};
use crate::loading::full_load_first;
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

/// Where a case's loads act and what they add up to about the centre of gravity.
#[derive(Clone, Debug, PartialEq)]
pub struct CaseBalance {
    /// Centre of gravity of the loading condition of this case (m).
    pub cg_m: [f64; 3],
    /// Weight of that condition (N).
    pub weight_n: f64,
    /// Wing lift assumed to act at the CG (N); zero in ground handling.
    pub lift_n: f64,
    /// Application point of each leg load (m), in the order of the case's `legs`.
    pub points_m: Vec<[f64; 3]>,
    /// Moment of the leg loads about the CG (N m), about x (aft), y (right) and z (up).
    pub moment_nm: [f64; 3],
}

/// One case with the loading condition it was computed for, before the envelope over conditions.
#[derive(Clone, Debug)]
pub(crate) struct Computed {
    pub case: GroundCase,
    pub condition: String,
    pub cg_m: [f64; 3],
    pub weight_n: f64,
    pub lift_n: f64,
}

/// Name of the full-load condition of [`crate::loading::conditions`].
const FULL_LOAD: &str = "full load";

/// A gear with one nose or tail leg and the main legs, the arrangement of 23.477 and 25.477.
#[derive(Debug)]
pub(crate) struct Layout<'a> {
    /// True for a nose wheel, false for a tail wheel.
    pub tricycle: bool,
    /// The nose or tail leg.
    pub aux: &'a GearLeg,
    pub mains: Vec<&'a GearLeg>,
}

impl Layout<'_> {
    pub fn is_main(&self, name: &str) -> bool {
        self.mains.iter().any(|m| m.name == name)
    }

    /// Mean x of the main legs (m).
    pub fn x_main(&self) -> f64 {
        self.mains.iter().map(|l| l.position_m[0]).sum::<f64>() / self.mains.len() as f64
    }

    /// Mean height of the main-leg ground contact points (m).
    pub fn z_ground(&self) -> f64 {
        self.mains.iter().map(|l| l.position_m[2]).sum::<f64>() / self.mains.len() as f64
    }

    /// Static shares of the weight on all mains together and on the nose or tail leg, from the moment
    /// balance about the CG. `None` when the CG is outside the wheelbase (the airplane tips).
    pub fn shares(&self, cg_x: f64) -> Option<(f64, f64)> {
        let (xa, xm) = (self.aux.position_m[0], self.x_main());
        let aux = (xm - cg_x) / (xm - xa);
        (aux > 0.0 && aux < 1.0).then_some((1.0 - aux, aux))
    }
}

/// Find the nose or tail leg and the main legs. `retractable` says nothing about the arrangement, so it
/// is taken from the leg positions about the full-load CG; bicycle, skid and no gear are refused.
pub(crate) fn layout<'a>(
    gear: &'a Gear,
    cg_x: f64,
    clause: &str,
    issues: &mut Vec<Issue>,
) -> Result<Layout<'a>, Vec<Issue>> {
    let ahead = gear.legs.iter().filter(|l| l.position_m[0] < cg_x).count();
    let behind = gear.legs.iter().filter(|l| l.position_m[0] > cg_x).count();
    let tricycle = match gear.kind {
        GearType::Tricycle => true,
        GearType::Taildragger => false,
        GearType::Retractable if ahead == 1 && behind >= 2 => true,
        GearType::Retractable if behind == 1 && ahead >= 2 => false,
        GearType::Retractable => {
            return Err(vec![issue(
                Severity::Error,
                "gear.legs",
                format!("cannot tell the arrangement of the retractable gear: {ahead} legs ahead of the CG and {behind} behind it"),
                "Set gear.kind = \"tricycle\" or \"taildragger\" with one nose or tail leg and two main legs.",
            )])
        }
        GearType::Bicycle | GearType::Skid | GearType::None => {
            return Err(vec![issue(
                Severity::Error,
                "gear.kind",
                format!("ground loads are not computed for bicycle, skid or no gear: {clause} covers arrangements of main and nose or tail wheels only"),
                "Use gear.kind = \"tricycle\" or \"taildragger\" if that is the arrangement; otherwise give these loads from a rational analysis.",
            )])
        }
    };
    if gear.kind == GearType::Retractable {
        issues.push(issue(
            Severity::Warning,
            "gear.kind",
            format!(
                "\"retractable\" does not give the arrangement; taken as {} from the leg positions",
                if tricycle { "tricycle" } else { "taildragger" }
            ),
            "Set gear.kind to tricycle or taildragger to confirm it.",
        ));
    }
    let (aux, mains): (Vec<_>, Vec<_>) = gear
        .legs
        .iter()
        .partition(|l| (l.position_m[0] < cg_x) == tricycle && l.position_m[0] != cg_x);
    if mains.is_empty() || aux.len() != 1 {
        return Err(vec![issue(
            Severity::Error,
            "gear.legs",
            format!(
                "expected the main legs and exactly one {} leg, found {} and {}",
                if tricycle { "nose" } else { "tail" },
                mains.len(),
                aux.len()
            ),
            "Give exactly one nose (forward of the CG) or tail (aft of the CG) leg.",
        )]);
    }
    Ok(Layout {
        tricycle,
        aux: aux[0],
        mains,
    })
}

/// Envelope over the loading conditions: for every case label keep the full-load set, and add the set of
/// another condition when it raises a leg load component (either sign) above the sets already kept.
/// Then give each kept set its application points and moment about the CG; `axle_clauses` are the
/// clause prefixes whose loads act at the wheel axle when the leg gives `axle_height_m`.
pub(crate) fn envelope(
    all: Vec<Computed>,
    gear: &Gear,
    axle_clauses: &[&str],
) -> (Vec<GroundCase>, Vec<CaseBalance>) {
    let mut labels: Vec<String> = Vec::new();
    for k in &all {
        if !labels.contains(&k.case.label) {
            labels.push(k.case.label.clone());
        }
    }
    let value = |k: &Computed, leg: &str, comp: usize| {
        k.case
            .legs
            .iter()
            .find(|l| l.leg == leg)
            .map_or(0.0, |l| [l.vertical_n, l.drag_n, l.side_n][comp])
    };
    let mut cases = Vec::new();
    let mut balance = Vec::new();
    for label in labels {
        let set: Vec<&Computed> = all.iter().filter(|k| k.case.label == label).collect();
        let mut kept = vec![0usize];
        for l in &gear.legs {
            for comp in 0..3 {
                for sign in [1.0, -1.0] {
                    let have = kept
                        .iter()
                        .map(|&i| sign * value(set[i], &l.name, comp))
                        .fold(0.0, f64::max);
                    let (mut best, mut at) = (have, None);
                    for (i, k) in set.iter().enumerate() {
                        let v = sign * value(k, &l.name, comp);
                        if v > best * (1.0 + 1e-9) + 1e-6 {
                            (best, at) = (v, Some(i));
                        }
                    }
                    kept.extend(at);
                }
            }
        }
        kept.sort_unstable();
        for i in kept {
            let k = set[i];
            let mut case = k.case.clone();
            if k.condition != FULL_LOAD {
                case.label = format!("{}, condition {}", case.label, k.condition);
            }
            balance.push(balance_of(k, gear, axle_clauses));
            cases.push(case);
        }
    }
    (cases, balance)
}

fn balance_of(k: &Computed, gear: &Gear, axle_clauses: &[&str]) -> CaseBalance {
    let at_axle = axle_clauses.iter().any(|p| k.case.clause.starts_with(p));
    let mut points = Vec::new();
    let mut m = [0.0; 3];
    for l in &k.case.legs {
        let Some(g) = gear.legs.iter().find(|g| g.name == l.leg) else {
            continue;
        };
        let mut p = g.position_m;
        if at_axle {
            p[2] += g.axle_height_m.unwrap_or(0.0);
        }
        let r = [p[0] - k.cg_m[0], p[1] - k.cg_m[1], p[2] - k.cg_m[2]];
        let f = [l.drag_n, l.side_n, l.vertical_n];
        m[0] += r[1] * f[2] - r[2] * f[1];
        m[1] += r[2] * f[0] - r[0] * f[2];
        m[2] += r[0] * f[1] - r[1] * f[0];
        points.push(p);
    }
    CaseBalance {
        cg_m: k.cg_m,
        weight_n: k.weight_n,
        lift_n: k.lift_n,
        points_m: points,
        moment_nm: m,
    }
}

/// Drop repeated issues (the same message for several loading conditions).
pub(crate) fn dedup_issues(issues: &mut Vec<Issue>) {
    let mut seen: Vec<String> = Vec::new();
    issues.retain(|i| {
        let new = !seen.contains(&i.message);
        seen.push(i.message.clone());
        new
    });
}

#[derive(Clone, Debug, PartialEq)]
pub struct GroundLoads {
    pub weight_n: f64,
    pub descent_velocity_ms: f64,
    pub n_inertia: f64,
    pub n_inertia_basis: &'static str,
    pub lift_fraction: f64,
    pub k: f64,
    pub cases: Vec<GroundCase>,
    /// Application points and moment about the CG of each case, in the order of `cases`.
    pub balance: Vec<CaseBalance>,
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
    if c.aircraft.cert_basis == CertBasis::Far25 {
        return crate::ground25::compute(c, n_inertia_override);
    }
    if c.aircraft.cert_basis != CertBasis::Far23 {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "ground loads are implemented for far23 and far25 only",
            "Use cert_basis = \"far23\".",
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
    let conds = full_load_first(c);
    let Some(full) = conds.first() else {
        return Err(vec![issue(
            Severity::Error,
            "mass",
            "no mass items",
            "Add [[mass.items]].",
        )]);
    };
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
    let lay = layout(gear, full.cg_m[0], "23.477", &mut issues)?;
    let mains = &lay.mains;
    let lift = 2.0 / 3.0;
    let stroke = mains.iter().map(|l| l.stroke_m).sum::<f64>() / mains.len() as f64;
    let mut all: Vec<Computed> = Vec::new();
    let mut header = None;
    for cond in &conds {
        let Some((vr_share, vf_share)) = lay.shares(cond.cg_m[0]) else {
            issues.push(issue(
                Severity::Warning,
                "mass",
                format!(
                    "condition '{}': the CG is outside the wheelbase, so its ground loads are not computed",
                    cond.name
                ),
                "Check the CG range and the gear positions.",
            ));
            continue;
        };
        let w = cond.mass_kg * G0;
        let w_lb = cond.mass_kg * LB_PER_KG;
        let v_fps = descent_velocity_fps(w / wing_area / PA_PER_PSF);
        let v = ft_to_m(v_fps);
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
        header.get_or_insert((w, v, n, basis, k));
        for (case, landing) in cases_for(&lay, w, n, n_gr, k, vr_share, vf_share) {
            all.push(Computed {
                case,
                condition: cond.name.clone(),
                cg_m: cond.cg_m,
                weight_n: w,
                lift_n: if landing { lift * w } else { 0.0 },
            });
        }
    }
    let Some((w, v, n, basis, k)) = header else {
        issues.push(issue(
            Severity::Error,
            "gear.legs",
            "no loading condition has its CG inside the wheelbase",
            "Check the CG range and the gear positions.",
        ));
        return Err(issues);
    };
    if mains.len() < 2 {
        issues.push(issue(
            Severity::Warning,
            "gear.legs",
            "fewer than two main legs; one-wheel and side-load conditions skipped",
            "Add both main legs.",
        ));
    }
    let (cases, balance) = envelope(all, gear, &[]);
    dedup_issues(&mut issues);
    issues.push(issue(
        Severity::Warning,
        "gear",
        "23.497 tail wheel loads, 23.499(d), (e) steering and Appendix D spin-up are not modelled; unbalanced moments are not resolved",
        "Add them before relying on the gear and fuselage attachment loads.",
    ));
    let assumptions = vec![
        "Every loading condition of the mass items is run (23.321(b)(2), 23.473(a)); the full-load set of each case is listed, and other conditions where they raise a leg load. The header values are those of the full load.".to_string(),
        "Design landing weight is the condition mass (the highest is conservative against 23.473(b)).".to_string(),
        "Wing lift 2/3 W at the CG, so the ground reaction factor is n - 2/3 with a floor of 2.0 (23.473(e), (g)).".to_string(),
        format!("Inertia load factor floor 2.67 (23.473(g)); the energy estimate assumes shock absorber efficiency {ASSUMED_EFFICIENCY}."),
        "Gear shares use the wheelbase moment balance of Appendix C; drag acts at the ground contact point.".to_string(),
        "Loads are limit loads.".to_string(),
    ];
    Ok(GroundLoads {
        weight_n: w,
        descent_velocity_ms: v,
        n_inertia: n,
        n_inertia_basis: basis,
        lift_fraction: lift,
        k,
        cases,
        balance,
        assumptions,
        issues,
    })
}

/// The Part 23 cases of one loading condition; the flag marks landing conditions (wing lift acts).
fn cases_for(
    lay: &Layout,
    w: f64,
    n: f64,
    n_gr: f64,
    k: f64,
    vr_share: f64,
    vf_share: f64,
) -> Vec<(GroundCase, bool)> {
    let mains = &lay.mains;
    let nm = mains.len() as f64;
    let f = lay.aux;
    let mut cases = Vec::new();
    // Level, tail-down and one-wheel landings come first; only they carry wing lift.
    let mut landing: usize;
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
            if let Some((fv, fd)) = nf {
                legs.push(leg(&f.name, fv, fd, 0.0));
            }
            GroundCase {
                label: label.into(),
                clause: clause.into(),
                legs,
            }
        };
    match lay.tricycle {
        false => {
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
        true => {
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
    }
    landing = cases.len();
    // 23.483 one-wheel: the side's reactions from the level landing; each main carries its own half.
    if mains.len() >= 2 {
        let lvl = &cases[0];
        let one = &lvl.legs[0];
        cases.push(GroundCase {
            label: "one-wheel landing".into(),
            clause: "23.483".into(),
            legs: vec![leg(&one.leg, one.vertical_n, one.drag_n, 0.0)],
        });
        landing = cases.len();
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
    }
    // 23.493 braked roll: vertical factor 1.33 with the 23.479 shares, drag 0.8 x vertical.
    let br_share = if lay.tricycle { vr_share } else { 1.0 };
    let mut legs: Vec<LegLoad> = mains
        .iter()
        .map(|l| {
            let vz = 1.33 * w * br_share / nm;
            leg(&l.name, vz, 0.8 * vz, 0.0)
        })
        .collect();
    if lay.tricycle {
        legs.push(leg(&f.name, 1.33 * w * vf_share, 0.0, 0.0));
    }
    cases.push(GroundCase {
        label: "braked roll".into(),
        clause: "23.493".into(),
        legs,
    });
    // 23.499 nose wheel supplementary loads: vertical 2.25 x static load on the wheel.
    if lay.tricycle {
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
    cases
        .into_iter()
        .enumerate()
        .map(|(i, k)| (k, i < landing))
        .collect()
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
        "cases": g.cases.iter().zip(&g.balance).map(|(k, b)| json!({
            "label": k.label, "clause": k.clause,
            "cg_m": b.cg_m, "weight_n": b.weight_n, "lift_n": b.lift_n,
            "moment_about_cg_nm": b.moment_nm, "points_m": b.points_m,
            "legs": k.legs.iter().map(|l| json!({"leg": l.leg, "vertical_n": l.vertical_n, "drag_n": l.drag_n, "side_n": l.side_n})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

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
