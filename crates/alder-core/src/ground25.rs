//! Ground and landing loads, 14 CFR Part 25 (1 Jan 2017 edition, govinfo PDF).
//!
//! Read from the rendered printed pages 438-441 (PDF pp. 55-58), not from OCR text:
//! * 25.473(a)-(b): limit descent velocity 10 fps at the design landing weight (6 fps at the design
//!   take-off weight); airplane lift, not exceeding the weight, may be assumed. ALDER takes lift = W.
//! * 25.479(d): level landing; (1) aft-acting drag of not less than 25 % of the maximum vertical
//!   ground reaction; (2) lateral drift: 75 % of that vertical with 40 % drag and 25 % side of it.
//! * 25.481 tail-down; 25.483 one-gear (the ground reactions of the level landing on that side);
//!   25.485(b) side load: 0.8 of the vertical inward on one side, 0.6 outward on the other, with one-half of the maximum
//!   vertical reactions of the level landing, drag zero.
//! * 25.493(a)-(b): braked roll, vertical factor 1.2 (landing weight) and drag 0.8 of the vertical on braked wheels;
//!   25.493(d)-(e): nose-gear dynamic braking `V_N = W/(A+B) [B + f mu A E/(A+B+mu E)]`, f = 2.0, mu = 0.8.
//! * 25.487(b) rebound: load factor 20.0 on each leg's unsprung weight (printed p. 440), acting on the airframe through the leg opposite to the motion.
//! * 25.495 turning (1.0 vertical, 0.5 lateral at the CG, side reaction 0.5 of the vertical on each wheel);
//!   25.497(a) tail wheel (side equal to the static load); 25.499(a) nose wheel side 0.8 of the vertical.
//!
//! The limit inertia load factor is not given by a formula (it comes from the 25.723 drop test).
//! ALDER uses the same flagged energy estimate as the Part 23 module (efficiency 0.7, stroke) with
//! lift = W, or `--n-inertia` with the tested value (the load factor at the CG, so the ground
//! reaction factor is `n - 1`). The design landing weight is `aircraft.max_landing_mass_kg` (10 fps
//! landings and the 1.2 braked roll); the condition mass is the take-off and ramp weight (6 fps
//! landings, 25.473(a)(3), and ground handling). Without the landing mass the condition mass is both.
//! Landing loads act at the axle when `gear.legs[].axle_height_m` is given (25.479(d)(3),
//! 25.481(a)(3), Appendix A Figures 2, 3, 6 and 7, printed pp. 566 and 568).
//!
//! 25.507(a) reversed braking (0.55 of the vertical, forward, on braked wheels) and 25.509 towing (F_TOW and the table of
//! loads 1-12, printed p. 442-443; the swiveled-45-degree loads 10 and 11 mirror 9 and 12 and are not listed separately).
//!
//! 25.503 pivoting (printed p. 442 and Appendix A Figure 8, printed p. 569): see the comment at the case; the force split is an interpretation of the figure.
//!
//! 25.511(e)(2)-(3) braked roll with deflated tires and 25.519(b)(1) jacking by the landing gear, both read from printed
//! p. 444 (PDF p. 61); see the comments at the cases. Jacking is in 25.519, not in 25.489.
//!
//! What the printed pages hold for the rest (read from the images, PDF pp. 55-61):
//! * 25.489 (printed p. 440) only fixes the conditions: design ramp weight, no wing lift, shock absorbers and tires static.
//!   ALDER's braked-roll, reversed-braking, turning and towing cases already use the full-load mass without lift.
//! * 25.491 (taxi, take-off and landing roll) gives no value: loads "not less than" those over the roughest ground
//!   reasonably expected. It needs a runway profile or test data ([`crate::gear_dyn`]).
//! * Spin-up and springback are named in 25.473(c)(2) (printed p. 438) as an element the method of analysis must
//!   include. 25.479, 25.481 and 25.485 do not mention them and no clause gives a method; ALDER uses Appendix D of
//!   Part 23 ([`crate::gear_dyn`]).
//! * 25.511(b) lists the factors in the wheel-to-wheel distribution (printed p. 443). Only (b)(2) (tire-diameter
//!   differential of 2/3 of the worst combination), (b)(3) (+-5 % inflation pressure) and (b)(4) (runway crown slope of
//!   1.5 %) carry numbers; [`crate::gear_dyn::wheel_pair_loads`] combines (b)(2)-(4) from the contract's leg data.
//!
//! Not modelled: 25.511(c)(2) strut distribution, 25.511(e)(1) taxiing factors, 25.519(b)(2) jacking by other
//! structure and 25.519(c) tie-down (no jack points or wind loads in the contract), figures of Appendix A.
//! Tail-down drag is assumed to be the 25 % of 25.479(d)(1) because Figure 3 of Appendix A was not read.
//!
//! Gear leg positions are taken as the ground contact points; the CG height above them is `E`.

use crate::contract::{Contract, Gear, GearLeg, Issue, Severity, SurfaceKind};
use crate::gear_dyn::DynamicsResults;
use crate::ground::{
    dedup_issues, envelope, inertia, layout, Computed, GroundCase, GroundLoads, Layout, LegLoad,
    ASSUMED_EFFICIENCY,
};
use crate::loading::{full_load_first, Condition};
use crate::units::*;

const LB_PER_KG_: f64 = 2.204_622_621_848_776;

fn issue(sev: Severity, path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: sev,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

/// Nose gear vertical reaction in sudden braking, 25.493(e) (N). `a`, `b`, `e` in metres.
pub fn nose_dynamic_braking(w_n: f64, a: f64, b: f64, e: f64, mu: f64, f: f64) -> f64 {
    w_n / (a + b) * (b + f * mu * a * e / (a + b + mu * e))
}

/// Wheel loads on a two-wheel unit with a rigid axle when one tire is larger, 25.511(b)(2) (N).
///
/// Interpretation, not printed text: the clause only says the unit load is distributed taking account of a tire-diameter
/// differential of 2/3 of the most unfavourable combination of tolerances, growth and wear. ALDER models linear tire springs
/// `k` (N/m) on a level rigid axle: the larger tire is compressed by half the diameter differential more, so
/// `P_large = P/2 + k d/2` and `P_small = P/2 - k d/2` with `d = (2/3) * worst_diameter_differential / 2`. The small
/// tire carries nothing once `k d >= P`. Returns `(larger, smaller)`.
pub fn unequal_wheel_loads(
    unit_vertical_n: f64,
    tire_stiffness_n_per_m: f64,
    worst_diameter_differential_m: f64,
) -> (f64, f64) {
    let d = (2.0 / 3.0) * worst_diameter_differential_m / 2.0;
    let shift = (tire_stiffness_n_per_m * d / 2.0).min(unit_vertical_n / 2.0);
    (unit_vertical_n / 2.0 + shift, unit_vertical_n / 2.0 - shift)
}

pub fn compute(c: &Contract, n_inertia_override: Option<f64>) -> Result<GroundLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, n_inertia_override))
}

fn compute_rules(c: &Contract, n_inertia_override: Option<f64>) -> Result<GroundLoads, Vec<Issue>> {
    if !c.aircraft.cert_basis.is_part25() {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "Part 25 ground loads need cert_basis = \"far25\" or \"cs25\"",
            "Use cert_basis = \"far25\" or \"cs25\".",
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
    if !c.surfaces.iter().any(|s| s.kind == SurfaceKind::Wing) {
        return Err(vec![issue(
            Severity::Error,
            "surfaces",
            "no wing",
            "Add the wing to [[surfaces]].",
        )]);
    }
    let mut issues = Vec::new();
    let lay = layout(gear, full.cg_m[0], "25.477", &mut issues)?;
    let mains = &lay.mains;
    let stroke = mains.iter().map(|l| l.stroke_m).sum::<f64>() / mains.len() as f64;
    let v = ft_to_m(10.0);
    let lift = 1.0;
    let estimate = |v: f64| v * v / (2.0 * G0 * ASSUMED_EFFICIENCY * stroke) + lift;
    let (n, basis) = match n_inertia_override {
        Some(n) => (n, "given (drop test)"),
        None => {
            issues.push(issue(
                Severity::Warning,
                "gear.legs.stroke_m",
                format!(
                    "limit inertia load factor estimated by energy balance (10 fps, lift = W, efficiency {ASSUMED_EFFICIENCY}, stroke {stroke:.3} m)"
                ),
                "Use the limit load factor from the 25.723 drop test with --n-inertia.",
            ));
            (estimate(v), "estimated")
        }
    };
    // 25.473(a)(3): 6 fps at the design take-off weight; never more than the 10 fps factor.
    let n_takeoff = estimate(ft_to_m(6.0)).min(n);
    let mlw = c.aircraft.max_landing_mass_kg;
    let mut six_fps = false;
    if (n - lift).max(0.0) < 1.0 {
        issues.push(issue(
            Severity::Warning,
            "gear",
            format!(
                "ground reaction factor {:.2} is below 1.0; static equilibrium needs at least 1.0",
                (n - lift).max(0.0)
            ),
            "Check the stroke or the drop-test load factor.",
        ));
    }
    if mains.len() < 2 {
        issues.push(issue(
            Severity::Warning,
            "gear.legs",
            "fewer than two main legs; one-gear, side-load, turning-transfer and pivoting conditions are incomplete",
            "Add both main legs.",
        ));
    }
    let mut all: Vec<Computed> = Vec::new();
    let mut dynamics = DynamicsResults::default();
    for cond in &conds {
        if lay.shares(cond.cg_m[0]).is_none() {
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
        }
        let m_land = mlw.map_or(cond.mass_kg, |m| cond.mass_kg.min(m));
        let (w_land, w_to) = (m_land * G0, cond.mass_kg * G0);
        let heavier = w_to > w_land * (1.0 + 1e-9);
        let inertia = inertia(c, cond);
        let mut add = |case: GroundCase, w: f64, lift_n: f64| {
            let mut k = Computed::new(case, &cond.name, cond.cg_m, w, lift_n);
            k.inertia_kgm2 = inertia;
            all.push(k)
        };
        for case in landing_cases(&lay, cond.cg_m[0], w_land, n, gear) {
            add(case, w_land, w_land);
        }
        if heavier {
            six_fps = true;
            for mut case in landing_cases(&lay, cond.cg_m[0], w_to, n_takeoff, gear) {
                case.label = format!("{}, 6 fps at take-off weight", case.label);
                case.clause = format!("25.473(a)(3), {}", case.clause);
                add(case, w_to, w_to);
            }
        }
        if c.aircraft.cert_basis == crate::contract::CertBasis::Cs25 {
            for case in discrete_cases(&lay, cond.cg_m[0], w_to) {
                add(case, w_to, 0.0);
            }
        }
        for case in ground_cases(&lay, cond, w_land, w_to, gear, &mut issues) {
            let wc = if case_at_landing_weight(&case) {
                w_land
            } else {
                w_to
            };
            add(case, wc, 0.0);
        }
        for case in crate::gear_dyn::roll_cases(gear, &lay, cond, &mut dynamics, &mut issues) {
            add(case, w_to, 0.0);
        }
    }
    if all.is_empty() {
        issues.push(issue(
            Severity::Error,
            "gear.legs",
            "no loading condition has its CG inside the wheelbase",
            "Check the CG range and the gear positions.",
        ));
        return Err(issues);
    }
    // 25.487(b): a load factor of 20.0 on the unsprung weights, in the direction of their motion as they
    // reach their limits in extending; the force on the airframe is the opposite (downward, negative here).
    let mut rebound = Vec::new();
    for l in &gear.legs {
        if let Some(m) = l.unsprung_mass_kg {
            rebound.push(leg(&l.name, -20.0 * m * G0, 0.0, 0.0));
        }
    }
    if rebound.is_empty() {
        issues.push(issue(
            Severity::Warning,
            "gear.legs",
            "25.487 rebound skipped: no unsprung_mass_kg on any leg",
            "Give each leg's unsprung mass (wheels, brakes, axle, lower leg) to compute the 20 g rebound load.",
        ));
    } else {
        let case = GroundCase {
            label: "rebound".into(),
            clause: "25.487(b)".into(),
            legs: rebound,
        };
        let mut k = Computed::new(case, &full.name, full.cg_m, full.mass_kg * G0, 0.0);
        k.inertia_kgm2 = inertia(c, full);
        all.push(k);
    }
    let axle_missing = gear.legs.iter().any(|l| l.axle_height_m.is_none());
    if axle_missing {
        issues.push(issue(
            Severity::Warning,
            "gear.legs",
            "axle_height_m not given on every leg: the landing loads of 25.479(d) and 25.481 act at the ground contact point instead of the axle",
            "Give each leg's axle height above the ground contact point.",
        ));
    }
    let mut dynamics_assumptions = Vec::new();
    crate::gear_dyn::roll_notes(gear, &mut dynamics_assumptions, &mut issues);
    crate::gear_dyn::overhung(
        c,
        gear,
        &lay,
        &all,
        &mut dynamics,
        &mut dynamics_assumptions,
        &mut issues,
    );
    crate::gear_dyn::add_spin_up(
        c,
        gear,
        &mut all,
        &mut dynamics,
        &mut dynamics_assumptions,
        &mut issues,
    );
    let (cases, balance) = envelope(all, gear, &["25.473", "25.479", "25.481", "25.483"]);
    crate::gear_dyn::prune_spin_up(&cases, &mut dynamics);
    crate::gear_dyn::wheel_loads(
        gear,
        &cases,
        &mut dynamics,
        &mut dynamics_assumptions,
        &mut issues,
    );
    dedup_issues(&mut issues);
    issues.push(issue(
        Severity::Warning,
        "gear",
        "25.305(c) transient stresses, the deflated-tire strut distribution of 25.511(c)(2) and the taxiing factors of 25.511(e)(1) are not computed; the 25.503 pivoting forces are ALDER's reading of Figure 8 (a figure, not a table); the tail-down drag is assumed 25 %",
        "Add them before relying on the gear and fuselage attachment loads.",
    ));
    let mut assumptions = vec![
        "Every loading condition of the mass items is run (25.471(b)); the full-load set of each case is listed, and other conditions where they raise a leg load. The CG envelope beyond these conditions is not searched.".to_string(),
        match mlw {
            Some(m) => format!("Design landing weight is aircraft.max_landing_mass_kg ({m:.0} kg), or the condition mass when lighter; take-off and ramp weight is the condition mass (no separate ramp weight)."),
            None => "aircraft.max_landing_mass_kg is not given: the design landing weight is the condition mass (conservative), and the 6 fps take-off weight case of 25.473(a)(3) is covered by the 10 fps case.".to_string(),
        },
        "Airplane lift of 1.0 W acts at the CG during landing (25.473(b)), so the ground reaction factor is n - 1.".to_string(),
        format!("Limit inertia load factor from an energy estimate (efficiency {ASSUMED_EFFICIENCY}) unless --n-inertia gives the drop-test value."),
        "Wheel shares come from the wheelbase moment balance; leg positions are the ground contact points; landing loads act at the axle where axle_height_m is given.".to_string(),
        "25.485(b): one-half of the level-landing vertical reaction on each main gear (interpretation of 'one-half of the maximum vertical ground reactions').".to_string(),
        "25.489: ground handling cases use no wing lift and static shock struts.".to_string(),
        "Loads are limit loads.".to_string(),
    ];
    if six_fps {
        assumptions.push(format!(
            "25.473(a)(3): the 6 fps factor is the energy estimate, not above the 10 fps factor (n = {n_takeoff:.2}); there is no drop-test value for it."
        ));
    }
    assumptions.extend(dynamics_assumptions);
    issues.extend(crate::basis::cs25_warning(
        c,
        "gear",
        "AMC 25.491: the 1.7 x static case is the static alternative to the bump analysis (5.b); engine thrust and the runway-profile analysis of para 4 are not computed",
        "Run the runway-profile analysis, and add the thrust case where thrust raises a gear load.",
    ));
    issues.extend(crate::basis::cs25_warning(
        c,
        "gear",
        "towbarless towing loads on the nose gear (AMC 25.509) are not computed",
        "Assess towbarless towing if it is to be approved.",
    ));
    Ok(GroundLoads {
        weight_n: full.mass_kg * G0,
        descent_velocity_ms: v,
        n_inertia: n,
        n_inertia_basis: basis.into(),
        lift_fraction: lift,
        k: 0.25,
        cases,
        balance,
        tie_down: Vec::new(),
        dynamics,
        assumptions,
        issues,
    })
}

fn leg(name: &str, v: f64, d: f64, s: f64) -> LegLoad {
    LegLoad {
        leg: name.into(),
        vertical_n: v,
        drag_n: d,
        side_n: s,
    }
}

fn mains_with(lay: &Layout, vert_total: f64, drag_total: f64, side_each: f64) -> Vec<LegLoad> {
    let nm = lay.mains.len() as f64;
    lay.mains
        .iter()
        .map(|l| leg(&l.name, vert_total / nm, drag_total / nm, side_each))
        .collect()
}

/// Deflated-tire variants of 25.511(d) and (f) for the given cases. Landing conditions: the unit load is
/// 60 % (one deflated) or 50 % (two deflated, four or more wheels) of the load with all tires inflated, but
/// 100 % of the vertical load in the side-load condition of 25.485. Towing: F_TOW is 60 % and 50 %. The load
/// per inflated wheel is the unit load divided by the number of inflated wheels (tyre diameter differences,
/// inflation and runway crown of 25.511(b) are not modelled).
fn deflated(gear: &Gear, base: &[GroundCase]) -> Vec<GroundCase> {
    let wheels = |name: &str| wheel_count(gear, name);
    let mut out = Vec::new();
    for (ndef, f) in [(1u32, 0.6), (2u32, 0.5)] {
        for k in base {
            let unit_ok = |name: &str| wheels(name) >= if ndef == 2 { 4 } else { 2 };
            if !k.legs.iter().any(|l| unit_ok(&l.leg)) {
                continue;
            }
            let side_case = k.clause.starts_with("25.485");
            let legs = k
                .legs
                .iter()
                .map(|l| {
                    if unit_ok(&l.leg) {
                        let fv = if side_case { 1.0 } else { f };
                        LegLoad {
                            leg: l.leg.clone(),
                            vertical_n: l.vertical_n * fv,
                            drag_n: l.drag_n * f,
                            side_n: l.side_n * f,
                        }
                    } else {
                        l.clone()
                    }
                })
                .collect();
            out.push(GroundCase {
                label: format!(
                    "{}, {} tire{} deflated",
                    k.label,
                    ndef,
                    if ndef == 1 { "" } else { "s" }
                ),
                clause: format!(
                    "{} with {}",
                    k.clause,
                    if k.clause.starts_with("25.509") {
                        "25.511(f)"
                    } else {
                        "25.511(d)"
                    }
                ),
                legs,
            });
        }
    }
    out
}

fn wheel_count(gear: &Gear, name: &str) -> u32 {
    gear.legs
        .iter()
        .find(|l| l.name == name)
        .and_then(|l| l.wheels)
        .unwrap_or(1)
}

/// The landing conditions of 25.479-25.485 at weight `w` with inertia load factor `n` (lift = W).
/// AMC 25.491 para 5.a and 6 (CS-25 only): the discrete load of the taxi, take-off and landing run,
/// 1.7 x static on every leg, and on the main legs 0.9 of that with 0.2 drag and 0.2 side.
fn discrete_cases(lay: &Layout, cgx: f64, w: f64) -> Vec<GroundCase> {
    let (vr_share, vf_share) = lay.shares(cgx).expect("checked by the caller");
    let nm = lay.mains.len() as f64;
    let bump = 1.7;
    let mut legs = mains_with(lay, bump * vr_share * w, 0.0, 0.0);
    legs.push(leg(&lay.aux.name, bump * vf_share * w, 0.0, 0.0));
    let mut cases = vec![GroundCase {
        label: "discrete load, 1.7 x static, all gears down".into(),
        clause: "AMC 25.491 5.a".into(),
        legs,
    }];
    let v = 0.9 * bump * vr_share * w / nm;
    for (tag, sgn) in [("side inboard", 1.0), ("side outboard", -1.0)] {
        cases.push(GroundCase {
            label: format!("main gear combined, drag and {tag}"),
            clause: "AMC 25.491 6".into(),
            legs: lay
                .mains
                .iter()
                .map(|l| {
                    // Inboard is towards the plane of symmetry.
                    let inboard = -l.position_m[1].signum();
                    leg(&l.name, v, 0.2 * v, sgn * inboard * 0.2 * v)
                })
                .collect(),
        });
    }
    cases
}

fn landing_cases(lay: &Layout, cgx: f64, w: f64, n: f64, gear: &Gear) -> Vec<GroundCase> {
    let (vr_share, vf_share) = lay.shares(cgx).expect("checked by the caller");
    let nm = lay.mains.len() as f64;
    let f = lay.aux;
    let vmax = (n - 1.0).max(0.0) * w;
    let lvl_drag = 0.25 * vmax;
    let mut cases = Vec::new();
    if lay.tricycle {
        cases.push(GroundCase {
            label: "level landing, nose wheel just clear".into(),
            clause: "25.479(c)(1), (d)(1)".into(),
            legs: mains_with(lay, vmax, lvl_drag, 0.0),
        });
        let mut legs = mains_with(lay, vmax * vr_share, lvl_drag * vr_share, 0.0);
        legs.push(leg(&f.name, vmax * vf_share, lvl_drag * vf_share, 0.0));
        cases.push(GroundCase {
            label: "level landing, nose and main wheels together".into(),
            clause: "25.479(c)(2), (d)(1)".into(),
            legs,
        });
        cases.push(GroundCase {
            label: "tail-down landing".into(),
            clause: "25.481(c), (d)(1)".into(),
            legs: mains_with(lay, vmax, lvl_drag, 0.0),
        });
    } else {
        cases.push(GroundCase {
            label: "level landing".into(),
            clause: "25.479(b), (d)(1)".into(),
            legs: mains_with(lay, vmax, lvl_drag, 0.0),
        });
        // 25.481(b): the tail wheel reaction acts vertically, and up and aft through the axle at 45 deg.
        // ALDER keeps the vertical component and adds an equal aft component.
        for (label, clause, drag) in [
            ("tail-down landing", "25.481(b)(1), (d)(1)", 0.0),
            (
                "tail-down landing, tail wheel reaction 45 deg up and aft",
                "25.481(b)(2), (d)(1)",
                1.0,
            ),
        ] {
            let mut legs = mains_with(lay, vmax * vr_share, lvl_drag * vr_share, 0.0);
            legs.push(leg(&f.name, vmax * vf_share, drag * vmax * vf_share, 0.0));
            cases.push(GroundCase {
                label: label.into(),
                clause: clause.into(),
                legs,
            });
        }
    }
    // 25.479(d)(2) lateral drift: vertical 75 %, drag 40 % and side 25 % of that vertical.
    let vd = 0.75 * vmax;
    cases.push(GroundCase {
        label: "lateral drift landing".into(),
        clause: "25.479(d)(2)(i)".into(),
        legs: mains_with(lay, vd, 0.40 * vd, 0.25 * vd / nm),
    });
    if lay.mains.len() >= 2 {
        let one = mains_with(lay, vmax, lvl_drag, 0.0)[0].clone();
        cases.push(GroundCase {
            label: "one-gear landing".into(),
            clause: "25.483".into(),
            legs: vec![one],
        });
        let half = 0.5 * vmax / nm;
        // 0.8 inward on one main and 0.6 outward on the other, then the reverse. Inward = toward the
        // centreline.
        for (label, inboard) in [("side load", 0), ("side load, opposite direction", 1)] {
            let legs: Vec<LegLoad> = lay
                .mains
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let toward = if l.position_m[1] > 0.0 { -1.0 } else { 1.0 };
                    let side = if i == inboard {
                        toward * 0.8 * half
                    } else {
                        -toward * 0.6 * half
                    };
                    leg(&l.name, half, 0.0, side)
                })
                .collect();
            cases.push(GroundCase {
                label: label.into(),
                clause: "25.485(b)".into(),
                legs,
            });
        }
    }
    let extra = deflated(gear, &cases);
    cases.extend(extra);
    cases
}

/// True for the braked roll of 25.493 at the design landing weight (factor 1.2); the other ground
/// handling conditions are at the take-off (ramp) weight.
fn case_at_landing_weight(k: &GroundCase) -> bool {
    k.clause.starts_with("25.493")
        && !k.label.contains("ramp weight")
        && !k.label.contains("dynamic")
}

/// Main-wheel vertical loads in a turn: `total` shared so that the moment about the mean main-gear
/// line equals `moment` (N m, positive loads the +y wheels). No wheel pulls down: a negative share is
/// set to zero and the total kept, and the flag says the airplane would overturn.
fn turn_verticals(lay: &Layout, total: f64, moment: f64) -> (Vec<f64>, bool) {
    let n = lay.mains.len() as f64;
    let yb = lay.mains.iter().map(|l| l.position_m[1]).sum::<f64>() / n;
    let s2: f64 = lay
        .mains
        .iter()
        .map(|l| (l.position_m[1] - yb).powi(2))
        .sum();
    let mut v: Vec<f64> = lay
        .mains
        .iter()
        .map(|l| {
            let m = if s2 > 0.0 {
                moment * (l.position_m[1] - yb) / s2
            } else {
                0.0
            };
            total / n + m
        })
        .collect();
    let tips = v.iter().any(|x| *x < 0.0);
    if tips {
        let pos: f64 = v.iter().map(|x| x.max(0.0)).sum();
        v = v.iter().map(|x| x.max(0.0) * total / pos).collect();
    }
    (v, tips)
}

/// 25.503 pivoting, also the force split ALDER uses for 23.511(a). Figure 8 of Appendix A to Part 25
/// (printed p. 569, read as an image): the airplane pivots about one main gear unit with the brakes on
/// that side locked; vertical factor 1.0, friction coefficient 0.8, static equilibrium with the loads at
/// the ground contact points. The figure gives the static reactions V_M and V_N and the inertia torque T,
/// not a force table. ALDER's reading: every other wheel slides, so it carries 0.8 times its static
/// vertical, perpendicular to the line from the pivot to that wheel; the pivot unit carries its static
/// vertical and the horizontal force that balances the others (T is a pure couple of the airplane inertia).
pub(crate) fn pivot_cases(
    lay: &Layout,
    legs_all: &[GearLeg],
    w: f64,
    vr_share: f64,
    vf_share: f64,
    clause: &str,
) -> Vec<GroundCase> {
    let mains = &lay.mains;
    let nm = mains.len() as f64;
    let mut cases = Vec::new();
    if mains.len() >= 2 {
        for pivot in mains.iter() {
            let (px, py) = (pivot.position_m[0], pivot.position_m[1]);
            let mut legs: Vec<LegLoad> = Vec::new();
            let (mut sx, mut sy) = (0.0, 0.0);
            for l in legs_all.iter().filter(|l| l.name != pivot.name) {
                let vert = if lay.is_main(&l.name) {
                    w * vr_share / nm
                } else {
                    w * vf_share
                };
                let (rx, ry) = (l.position_m[0] - px, l.position_m[1] - py);
                let r = (rx * rx + ry * ry).sqrt();
                if r < 1e-9 {
                    continue;
                }
                let (fx, fy) = (-0.8 * vert * ry / r, 0.8 * vert * rx / r);
                sx += fx;
                sy += fy;
                legs.push(leg(&l.name, vert, fx, fy));
            }
            legs.insert(0, leg(&pivot.name, w * vr_share / nm, -sx, -sy));
            cases.push(GroundCase {
                label: format!("pivoting about {}", pivot.name),
                clause: clause.into(),
                legs,
            });
        }
    }
    cases
}

/// The ground handling conditions of 25.493-25.519 for one loading condition: the 1.2 braked roll at
/// the landing weight `w_land`, everything else at the take-off (ramp) weight `w`.
fn ground_cases(
    lay: &Layout,
    cond: &Condition,
    w_land: f64,
    w: f64,
    gear: &Gear,
    issues: &mut Vec<Issue>,
) -> Vec<GroundCase> {
    let (cgx, cgy) = (cond.cg_m[0], cond.cg_m[1]);
    let (vr_share, vf_share) = lay.shares(cgx).expect("checked by the caller");
    let mains = &lay.mains;
    let nm = mains.len() as f64;
    let f = lay.aux;
    let e = cond.cg_m[2] - lay.z_ground();
    let a = (cgx - f.position_m[0]).abs();
    let b = (lay.x_main() - cgx).abs();
    if e <= 0.0 {
        issues.push(issue(
            Severity::Warning,
            "gear.legs",
            "the CG is not above the gear ground contact points: the braking pitching moment, the turning load transfer and the 25.493(e) nose gear braking load are not computed",
            "Give gear leg positions at the ground contact points (z below the CG).",
        ));
    }
    let mut cases: Vec<GroundCase> = Vec::new();
    // 25.493 braked roll: 1.2 at the design landing weight and 1.0 at the ramp weight, drag 0.8 on the
    // braked (main) wheels.
    let mut rolls = vec![("", 1.2 * w_land)];
    if w > w_land * (1.0 + 1e-9) {
        rolls.push((", ramp weight 1.0", w));
    }
    for (tag, vb) in rolls {
        cases.push(GroundCase {
            label: format!("braked roll, main wheels only{tag}"),
            clause: if lay.tricycle {
                "25.493(b)(2)"
            } else {
                "25.493(a)"
            }
            .into(),
            legs: mains_with(lay, vb, 0.8 * vb, 0.0),
        });
        if lay.tricycle {
            // (b)(1): all wheels on the ground, zero pitching acceleration (Appendix A Figure 6, nose
            // wheel without brakes): the drag at the ground, E below the CG, moves load to the nose.
            let vm = if e > 0.0 {
                vb * a / (a + b + 0.8 * e)
            } else {
                vb * vr_share
            };
            let mut legs = mains_with(lay, vm, 0.8 * vm, 0.0);
            legs.push(leg(&f.name, vb - vm, 0.0, 0.0));
            cases.push(GroundCase {
                label: format!("braked roll, all wheels{tag}"),
                clause: "25.493(b)(1)".into(),
                legs,
            });
        }
    }
    let rolls_end = cases.len();
    if lay.tricycle && e > 0.0 {
        // 25.493(d)-(e) dynamic braking on the nose gear.
        cases.push(GroundCase {
            label: "nose gear dynamic braking".into(),
            clause: "25.493(d), (e)".into(),
            legs: vec![leg(
                &f.name,
                nose_dynamic_braking(w, a, b, e, 0.8, 2.0),
                0.0,
                0.0,
            )],
        });
    }
    // 25.495 turning (Appendix A Figure 7): 1.0 vertical and 0.5 lateral at the CG, side reaction 0.5 of
    // the vertical on each wheel. The lateral load at height E moves vertical load to the outer main.
    let nv = w * vf_share;
    let yb = mains.iter().map(|l| l.position_m[1]).sum::<f64>() / nm;
    for (tag, side) in [("+y", 1.0), ("-y", -1.0)] {
        let moment = w * (cgy - yb) - side * 0.5 * w * e.max(0.0);
        let (v, tips) = turn_verticals(lay, w * vr_share, moment);
        if tips {
            issues.push(issue(
                Severity::Warning,
                "gear.legs",
                "25.495 turning: the inner main wheel unloads completely (the airplane would overturn at 0.5 g lateral)",
                "Check the gear track and the CG height.",
            ));
        }
        let mut legs: Vec<LegLoad> = mains
            .iter()
            .zip(&v)
            .map(|(l, &v)| leg(&l.name, v, 0.0, side * 0.5 * v))
            .collect();
        legs.push(leg(&f.name, nv, 0.0, side * 0.5 * nv));
        cases.push(GroundCase {
            label: format!("turning, side reactions {tag}"),
            clause: "25.495".into(),
            legs,
        });
    }
    if lay.tricycle {
        // 25.499(a) nose wheel yaw: 1.0 vertical at the CG, side 0.8 of the nose vertical reaction.
        cases.push(GroundCase {
            label: "nose wheel yaw".into(),
            clause: "25.499(a)".into(),
            legs: vec![leg(&f.name, nv, 0.0, 0.8 * nv)],
        });
    } else {
        cases.push(GroundCase {
            label: "tail wheel yawing".into(),
            clause: "25.497(a)".into(),
            legs: vec![leg(&f.name, nv, 0.0, nv)],
        });
    }
    cases.extend(pivot_cases(
        lay,
        &gear.legs,
        w,
        vr_share,
        vf_share,
        "25.503(a), (b), Appendix A Fig. 8",
    ));
    // 25.507 reversed braking: three-point static attitude, forward horizontal reactions of 0.55 times the
    // vertical load at each braked wheel (the 1.2 x nominal brake torque alternative needs brake data).
    // Positive drag is aft-acting on the gear, so forward is negative.
    {
        let (vm, vn_) = (w * vr_share, w * vf_share);
        let mut legs: Vec<LegLoad> = mains
            .iter()
            .map(|l| leg(&l.name, vm / nm, -0.55 * vm / nm, 0.0))
            .collect();
        legs.push(leg(&f.name, vn_, 0.0, 0.0));
        cases.push(GroundCase {
            label: "reversed braking".into(),
            clause: "25.507(a)".into(),
            legs,
        });
    }
    // 25.509 towing: F_TOW from the design ramp weight (the full-load mass stands in), loads at the towing
    // fittings (forward = negative drag), with a vertical load factor of 1.0 at the CG (static shares).
    {
        let wt_lb = w / G0 * LB_PER_KG_;
        let f_tow = if wt_lb < 30_000.0 {
            0.3 * w
        } else if wt_lb <= 100_000.0 {
            (6.0 * wt_lb + 450_000.0) / 70.0 * (w / wt_lb)
        } else {
            0.15 * w
        };
        let c30 = 30.0_f64.to_radians();
        let c45 = 45.0_f64.to_radians();
        let main_loads: [(&str, f64, f64, &str); 4] = [
            (
                "1 forward, parallel to drag axis",
                -1.0,
                0.0,
                "25.509(d) load 1",
            ),
            (
                "2 forward, 30 deg to drag axis",
                -c30.cos(),
                c30.sin(),
                "25.509(d) load 2",
            ),
            ("3 aft, parallel to drag axis", 1.0, 0.0, "25.509(d) load 3"),
            (
                "4 aft, 30 deg to drag axis",
                c30.cos(),
                c30.sin(),
                "25.509(d) load 4",
            ),
        ];
        let statics = |legs: &mut Vec<LegLoad>| legs.push(leg(&f.name, w * vf_share, 0.0, 0.0));
        for (name, dx, sy, cl) in main_loads {
            let mut legs: Vec<LegLoad> = mains
                .iter()
                .map(|l| {
                    leg(
                        &l.name,
                        w * vr_share / nm,
                        0.75 * f_tow * dx,
                        0.75 * f_tow * sy,
                    )
                })
                .collect();
            statics(&mut legs);
            cases.push(GroundCase {
                label: format!("towing at the main gear, {name}"),
                clause: cl.into(),
                legs,
            });
        }
        {
            let aux: [(&str, f64, f64, &str); 6] = [
                (
                    "swiveled forward, forward (5)",
                    -1.0,
                    0.0,
                    "25.509(d) load 5",
                ),
                ("swiveled forward, aft (6)", 1.0, 0.0, "25.509(d) load 6"),
                ("swiveled aft, forward (7)", -1.0, 0.0, "25.509(d) load 7"),
                ("swiveled aft, aft (8)", 1.0, 0.0, "25.509(d) load 8"),
                (
                    "swiveled 45 deg from forward, forward in plane of wheel (9)",
                    -0.5 * c45.cos(),
                    0.5 * c45.sin(),
                    "25.509(d) load 9",
                ),
                (
                    "swiveled 45 deg from aft, aft in plane of wheel (12)",
                    0.5 * c45.cos(),
                    0.5 * c45.sin(),
                    "25.509(d) load 12",
                ),
            ];
            for (name, dx, sy, cl) in aux {
                let mut legs: Vec<LegLoad> = mains
                    .iter()
                    .map(|l| leg(&l.name, w * vr_share / nm, 0.0, 0.0))
                    .collect();
                legs.push(leg(&f.name, w * vf_share, f_tow * dx, f_tow * sy));
                cases.push(GroundCase {
                    label: format!("towing at the auxiliary gear, {name}"),
                    clause: cl.into(),
                    legs,
                });
            }
        }
    }
    // 25.511(f): towing with deflated tires.
    let towing: Vec<GroundCase> = cases
        .iter()
        .filter(|k| k.clause.starts_with("25.509"))
        .cloned()
        .collect();
    cases.extend(deflated(gear, &towing));
    // 25.511(e)(2)-(3), printed p. 444: braked roll of 25.493(a) and (b)(2) with one or two deflated tires. The vertical
    // load factor at the CG is 60 % or 50 % of the 1.2 with no deflated tires but not below 1 g (so 1.0 in both cases), and
    // the drag on each inflated tire is not less than that on each tire in the symmetrical distribution. ALDER's reading:
    // the unit drag is the symmetrical unit drag times (wheels - deflated) / wheels, which exceeds 0.8 of the reduced vertical.
    // (e)(1) needs the taxiing factors and is not modelled; (e)(4) says pivoting need not be considered.
    {
        let base: Vec<GroundCase> = cases[..rolls_end]
            .iter()
            .filter(|k| k.label.starts_with("braked roll, main wheels only"))
            .cloned()
            .collect();
        let mut extra = Vec::new();
        for k in base {
            // The factor with no deflated tires: 1.2 at the landing weight, 1.0 at the ramp weight.
            let full: f64 = if k.label.contains("ramp weight") {
                1.0
            } else {
                1.2
            };
            for (ndef, f) in [(1u32, 0.6), (2u32, 0.5)] {
                let fv = (f * full).max(1.0) / full;
                let mut any = false;
                let legs = k
                    .legs
                    .iter()
                    .map(|l| {
                        let wh = wheel_count(gear, &l.leg);
                        if wh >= if ndef == 2 { 4 } else { 2 } {
                            any = true;
                            LegLoad {
                                leg: l.leg.clone(),
                                vertical_n: l.vertical_n * fv,
                                drag_n: l.drag_n * f64::from(wh - ndef) / f64::from(wh),
                                side_n: l.side_n,
                            }
                        } else {
                            l.clone()
                        }
                    })
                    .collect();
                if any {
                    extra.push(GroundCase {
                        label: format!(
                            "{}, {} tire{} deflated",
                            k.label,
                            ndef,
                            if ndef == 1 { "" } else { "s" }
                        ),
                        clause: format!("{} with 25.511(e)(2), (e)(3)", k.clause),
                        legs,
                    });
                }
            }
        }
        cases.extend(extra);
    }
    // 25.519(b)(1), printed p. 444: jacking by the landing gear at the maximum ramp weight (full-load mass stands in).
    // Each jack point, acting singly, takes 1.33 times its vertical static reaction, alone and combined with a horizontal
    // load of 0.33 times that static reaction "in any direction". ALDER evaluates aft, forward and lateral (one sign;
    // the unit is symmetrical); a horizontal load at an intermediate angle is not evaluated. Jack points are taken at the
    // gear legs, the static reaction is the wheelbase moment-balance share, and the critical CG is not searched.
    for l in &gear.legs {
        let is_main = lay.is_main(&l.name);
        let stat = if is_main {
            w * vr_share / nm
        } else {
            w * vf_share
        };
        for (what, drag, side) in [
            ("vertical only", 0.0, 0.0),
            ("with horizontal aft", 0.33, 0.0),
            ("with horizontal forward", -0.33, 0.0),
            ("with horizontal lateral", 0.0, 0.33),
        ] {
            cases.push(GroundCase {
                label: format!("jacking at {}, {}", l.name, what),
                clause: "25.519(b)(1)".into(),
                legs: vec![leg(&l.name, 1.33 * stat, drag * stat, side * stat)],
            });
        }
    }
    cases
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nose_braking_matches_a_hand_calculation() {
        // W = 100 kN, A = 8, B = 1, E = 3: 100/9 * (1 + 2*0.8*8*3/(9+2.4)) = 11.111 * (1 + 38.4/11.4)
        let v = nose_dynamic_braking(100_000.0, 8.0, 1.0, 3.0, 0.8, 2.0);
        let want = 100_000.0 / 9.0 * (1.0 + 38.4 / 11.4);
        assert!((v - want).abs() < 1e-6, "{v}");
        assert!((v - 48_538.0).abs() < 1.0);
    }

    #[test]
    fn unequal_tire_loads_match_a_hand_calculation() {
        // P = 100 kN, k = 2 MN/m, worst diameter differential 30 mm: d = (2/3)(0.03/2) = 0.01 m,
        // k d = 20 kN, so 50 +- 10 kN.
        let (big, small) = unequal_wheel_loads(100_000.0, 2.0e6, 0.03);
        assert!((big - 60_000.0).abs() < 1e-6 && (small - 40_000.0).abs() < 1e-6);
        // A stiff tire or a large differential unloads the small tire completely.
        let (b2, s2) = unequal_wheel_loads(100_000.0, 2.0e7, 0.03);
        assert!((b2 - 100_000.0).abs() < 1e-6 && s2.abs() < 1e-6);
    }
}
