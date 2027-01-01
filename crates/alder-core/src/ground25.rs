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
//! 25.507 reversed braking (0.55 of the vertical, forward, on braked wheels, or 1.2 times the static brake
//! torque where given and less) and 25.509 towing (F_TOW, the table of loads 1-12, tow points off the gear and
//! the reactions of (c), printed pp. 442-443).
//!
//! 25.503 pivoting (printed p. 442 and Appendix A Figure 8, printed p. 569): see the comment at the case; the force split is an interpretation of the figure.
//!
//! 25.497(b)-(c) tail wheel swivelled 90 degrees and trailing with a lock, 25.499(b)-(e) braking on one side
//! and steering torque with vertical load (printed pp. 441-442), 25.511(e) braked roll and handling with
//! deflated tires and 25.519 jacking by the gear and by airframe points (printed p. 444). Tie-down, 25.519(c),
//! is in [`crate::tiedown`]; the distribution of every complete case into the wing and fuselage with its
//! inertia loads (25.471(a)(2)) is in [`crate::ground_airframe`].
//!
//! What the printed pages hold for the rest (read from the images, PDF pp. 55-61):
//! * 25.489 (printed p. 440): the ground handling conditions are at the design ramp weight, without wing lift,
//!   with shock absorbers and tires static (`aircraft.max_ramp_mass_kg`, else the condition mass).
//! * 25.491 (taxi, take-off and landing roll) gives no value: loads "not less than" those over the roughest ground
//!   reasonably expected. It needs a runway profile or test data ([`crate::gear_dyn`]).
//! * Spin-up and springback are named in 25.473(c)(2) (printed p. 438) as an element the method of analysis must
//!   include. 25.479, 25.481 and 25.485 do not mention them and no clause gives a method; ALDER uses Appendix D of
//!   Part 23 ([`crate::gear_dyn`]).
//! * 25.511(b) lists the factors in the wheel-to-wheel distribution (printed p. 443). Only (b)(2) (tire-diameter
//!   differential of 2/3 of the worst combination), (b)(3) (+-5 % inflation pressure) and (b)(4) (runway crown slope of
//!   1.5 %) carry numbers; [`crate::gear_dyn::wheel_pair_loads`] combines (b)(2)-(4) from the contract's leg data.
//!
//! The certified CG range of 25.471(b) beyond the item loadings is searched with `mass.envelope` (limits, `vertical_m`,
//! `lateral_m`); the dynamic landing with gear curves of 25.473(c) is in [`crate::gear_drop`].
//!
//! Tail-down drag is taken as the 25 % of 25.479(d)(1)
//! (Appendix A Figure 3, printed p. 566, shows a main-wheel drag without a value).
//!
//! Gear leg positions are taken as the ground contact points; the CG height above them is `E`.

use crate::contract::{Contract, Gear, GearLeg, Issue, Severity, SurfaceKind};
use crate::gear_dyn::DynamicsResults;
use crate::ground::{
    dedup_issues, envelope, inertia, layout, Computed, GearPoints, GroundCase, GroundLoads, Layout,
    LegLoad, ASSUMED_EFFICIENCY,
};
use crate::ground23::{jack_reactions, tow_reacted, Special};
use crate::loading::{full_load_first, Condition, Source};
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
    let Some(full) = conds.first().cloned() else {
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
    let full = &full;
    // 25.471(b): the certified CG range beyond the loadings the mass items give.
    let item_conditions = conds.len();
    let mut conds = conds;
    let positions = cg_positions(c, gear, full);
    conds.extend(positions);
    let mut issues = Vec::new();
    cg_search_notes(c, &mut issues);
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
    let ramp = c.aircraft.max_ramp_mass_kg;
    let ramp_of = |cond: &Condition| match ramp {
        Some(r) if cond.name == full.name || cond.mass_kg >= full.mass_kg - 0.5 => {
            cond.mass_kg.max(r)
        }
        _ => cond.mass_kg,
    };
    // 25.499(e): the maximum static reaction on the nose gear, over the conditions at the ramp weight.
    let max_nose_static = conds
        .iter()
        .filter_map(|k| lay.shares(k.cg_m[0]).map(|(_, vf)| ramp_of(k) * G0 * vf))
        .fold(0.0, f64::max);
    check_data(gear, &lay, &mut issues);
    let mut dynamics = DynamicsResults::default();
    let mut histories = Vec::new();
    let random = c
        .mass
        .envelope
        .as_ref()
        .is_some_and(|e| e.lateral_random_loading == Some(true));
    let mut lateral_max = 1.0_f64;
    let mut lateral_relieved = false;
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
        let w_ramp = ramp_of(cond) * G0;
        let heavier = w_to > w_land * (1.0 + 1e-9);
        let inertia = inertia(c, cond);
        let (lateral, largest, relieved) = lateral_factors(&lay, cond.cg_m[1], random);
        lateral_max = lateral_max.max(largest);
        lateral_relieved |= relieved;
        let mut add = |mut special: Special, attitude_deg: f64, w: f64, lift_n: f64| {
            apply_lateral(&mut special.case, &lay, &lateral);
            let mut k = Computed::new(special.case, &cond.name, cond.cg_m, w, lift_n);
            k.points = special.points;
            k.torques = special.torques;
            k.inertia_kgm2 = inertia;
            k.attitude_deg = attitude_deg;
            all.push(k)
        };
        let attitude = |case: &GroundCase| {
            if lay.tricycle && case.label.starts_with("tail-down landing") {
                gear.tail_down_attitude_deg.unwrap_or(0.0)
            } else {
                0.0
            }
        };
        for case in landing_cases(&lay, cond.cg_m, w_land, n, gear) {
            let a = attitude(&case);
            add(drift_points(gear, case), a, w_land, w_land);
        }
        if heavier {
            six_fps = true;
            for mut case in landing_cases(&lay, cond.cg_m, w_to, n_takeoff, gear) {
                case.label = format!("{}, 6 fps at take-off weight", case.label);
                case.clause = format!("25.473(a)(3), {}", case.clause);
                let a = attitude(&case);
                add(drift_points(gear, case), a, w_to, w_to);
            }
        }
        if c.aircraft.cert_basis == crate::contract::CertBasis::Cs25 {
            for case in discrete_cases(&lay, cond.cg_m[0], w_to) {
                add(case.into(), 0.0, w_to, 0.0);
            }
        }
        let weights = Weights {
            land: w_land,
            takeoff: w_to,
            ramp: w_ramp,
            max_nose_static,
            lateral: lateral.clone(),
        };
        for (special, w) in ground_cases(c, &lay, cond, &weights, gear, &mut issues) {
            add(special, 0.0, w, 0.0);
        }
        for case in crate::gear_dyn::roll_cases(gear, &lay, cond, &mut dynamics, &mut issues) {
            add(case.into(), 0.0, w_to, 0.0);
        }
        for (case, w) in crate::gear_drop::cases(
            gear,
            &lay,
            cond,
            inertia[1],
            m_land,
            cond.mass_kg,
            &mut dynamics.drop,
            &mut histories,
            &mut issues,
        ) {
            add(case.into(), 0.0, w, w);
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
    let n_drop = dynamics
        .drop
        .rows
        .iter()
        .map(|r| r.n_cg)
        .fold(0.0, f64::max);
    if n_drop > n * (1.0 + 1e-6) {
        issues.push(issue(
            Severity::Warning,
            "gear.legs.dynamics",
            format!(
                "the dynamic landing with your gear curves gives an inertia load factor of {n_drop:.2}, above the {n:.2} used in the landing conditions"
            ),
            "Check the curves against the drop test, then rerun with --n-inertia.",
        ));
    }
    let mut dynamics_assumptions = Vec::new();
    crate::gear_drop::modes(
        gear.dynamics
            .as_ref()
            .map_or(&[][..], |d| d.structural_modes.as_slice()),
        &lay,
        &histories,
        &mut dynamics.drop,
        &mut issues,
    );
    crate::gear_drop::assumptions(&dynamics.drop, &mut dynamics_assumptions);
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
    let points = GearPoints {
        gear,
        axle_clauses: &["25.473", "25.479", "25.481", "25.483"],
    };
    let airframe = crate::ground_airframe::compute(c, &all, &points);
    if let Some(a) = &airframe {
        issues.extend(a.issues.iter().cloned());
    }
    let tie_points = crate::tiedown::compute(c, "25.519(c)", &mut issues);
    let (cases, balance) = envelope(all, &points);
    crate::gear_dyn::prune_spin_up(&cases, &mut dynamics);
    crate::gear_dyn::wheel_loads(
        gear,
        &cases,
        &mut dynamics,
        &mut dynamics_assumptions,
        &mut issues,
    );
    crate::gear_dyn::deflated_wheel_loads(gear, &cases, &mut dynamics, &mut dynamics_assumptions);
    dedup_issues(&mut issues);
    issues.push(issue(
        Severity::Warning,
        "gear",
        "the 25.503 pivoting forces are ALDER's reading of Figure 8 (a figure, not a table); the tail-down drag is assumed 25 %",
        "Add them before relying on the gear and fuselage attachment loads.",
    ));
    let mut assumptions = vec![
        "Every loading condition of the mass items is run (25.471(b)); the full-load set of each case is listed, and other conditions where they raise a leg load.".to_string(),
        match mlw {
            Some(m) => format!("Design landing weight is aircraft.max_landing_mass_kg ({m:.0} kg), or the condition mass when lighter; take-off and ramp weight is the condition mass (no separate ramp weight)."),
            None => "aircraft.max_landing_mass_kg is not given: the design landing weight is the condition mass (conservative), and the 6 fps take-off weight case of 25.473(a)(3) is covered by the 10 fps case.".to_string(),
        },
        match ramp {
            Some(r) => format!("25.489: the ground handling conditions of the loadings at the maximum mass are at the design ramp weight (aircraft.max_ramp_mass_kg = {r:.0} kg) at their CG; 25.493(d) stays at the take-off weight."),
            None => "25.489: no aircraft.max_ramp_mass_kg, so the condition mass is used as the design ramp weight.".to_string(),
        },
        "25.471(a)(2): every case is balanced by linear and angular inertia; complete conditions are also carried into the wing and fuselage. Where a clause names only one unit's loads (25.493(d), 25.497, 25.499(a), (e)), the other wheels take their share of 1 g so that the airplane is in equilibrium (ALDER's completion).".to_string(),
        "25.479(c)(2), 25.481(b): besides the static wheel shares, the three-wheel contact is also run with the shares that give no pitching acceleration (ALDER's choice; the rule prints no split).".to_string(),
        "25.499(b)-(c): the braked main carries a drag of 0.8 of its vertical; the nose side load is limited to 0.8 of its vertical with the yawing moment left to inertia; main side loads are split equally; the reductions of (d) for the rest of the structure are not taken (conservative).".to_string(),
        "25.511(e)(1): turning and reversed braking are repeated for units with deflated tires with 50 % (one) and 40 % (two) of their side or drag factor at 1 g vertical (ALDER's reading of the most severe handling conditions); the loads are per gear unit.".to_string(),
        "Airplane lift of 1.0 W acts at the CG during landing (25.473(b)), so the ground reaction factor is n - 1.".to_string(),
        format!("Limit inertia load factor from an energy estimate (efficiency {ASSUMED_EFFICIENCY}) unless --n-inertia gives the drop-test value."),
        "Wheel shares come from the wheelbase moment balance; leg positions are the ground contact points; landing loads act at the axle where axle_height_m is given.".to_string(),
        "25.485(b): one-half of the level-landing vertical reaction on each main gear (interpretation of 'one-half of the maximum vertical ground reactions').".to_string(),
        "25.489: ground handling cases use no wing lift and static shock struts.".to_string(),
        "25.519(a): the largest load listed at each jack point or pad is the maximum jack pad load to specify.".to_string(),
        "Loads are limit loads.".to_string(),
    ];
    if conds.len() > item_conditions {
        assumptions.push(format!(
            "25.471(b): {} more CG positions at the corners of mass.envelope (forward and aft limits, vertical_m, lateral_m) are run for the gear loads. They have no mass distribution of their own, so they are not carried into the wing and fuselage; their inertias are those of the nearest loading of the items.",
            conds.len() - item_conditions
        ));
    }
    if lateral_max > 1.0 + 1e-9 {
        assumptions.push(format!(
            "25.471(b): a lateral CG offset shares the main gear loads by the lever rule (ALDER's choice), up to {:.1} % above the centred share{}. Drag follows the vertical (also where a brake torque limits it); pivoting side forces are those of the centred CG.",
            100.0 * (lateral_max - 1.0),
            if lateral_relieved {
                "; offsets of random loading that raise no main gear load above 103 % are neglected"
            } else {
                ""
            }
        ));
    } else if lateral_relieved {
        assumptions.push("25.471(b): the lateral CG offsets come from random loading and raise no main gear load above 103 %, so they are neglected.".into());
    }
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
        tie_points,
        airframe,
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

/// Warnings for the designer data that some ground clauses need.
fn check_data(gear: &Gear, lay: &Layout, issues: &mut Vec<Issue>) {
    let mut warn = |path: &str, msg: &str, act: &str| {
        issues.push(issue(Severity::Warning, path, msg, act));
    };
    if lay.tricycle {
        if gear.tail_down_attitude_deg.is_none() {
            warn(
                "gear.tail_down_attitude_deg",
                "25.481(c): no tail-down attitude, so the tail-down loads are resolved as in the level attitude",
                "Give the lesser of the stalling angle and the ground-clearance angle.",
            );
        }
        if lay.aux.steering_torque_nm.is_none() {
            warn(
                "gear.legs.steering_torque_nm",
                "25.499(e) is not computed: no full steering torque on the nose gear",
                "Give steering_torque_nm of the nose leg if it is steered by power.",
            );
        }
    }
    if gear
        .legs
        .iter()
        .any(|l| l.static_deflection_m.is_none() || l.max_reaction_deflection_m.is_none())
    {
        warn(
            "gear.legs",
            "25.479(d)(2)(ii): no deflection data on every leg, so the lateral drift loads act at the static deflection",
            "Give static_deflection_m and max_reaction_deflection_m (shock absorber plus tyre).",
        );
    }
    if lay
        .mains
        .iter()
        .any(|l| l.static_brake_torque_nm.is_none() || l.axle_height_m.is_none())
    {
        warn(
            "gear.legs.static_brake_torque_nm",
            "25.507(a): without the static brake torque and axle height the reversed-braking load is 0.55 of the vertical; the lower load of 1.2 times the torque is not applied",
            "Give static_brake_torque_nm and axle_height_m on the braked legs to take it.",
        );
    }
    if gear.brake_drag_substantiated == Some(true)
        && lay
            .mains
            .iter()
            .any(|l| l.max_brake_torque_nm.is_none() || l.axle_height_m.is_none())
    {
        warn(
            "gear.brake_drag_substantiated",
            "25.493(c): max_brake_torque_nm and axle_height_m are missing on a main leg, so its drag stays 0.8 of the vertical",
            "Give both on every braked leg.",
        );
    }
}

/// The lateral drift loads of 25.479(d)(2)(ii) act with the shock absorbers and tires at 75 % of the
/// deflection of the maximum ground reaction: the wheels sit that much higher than in the static attitude.
fn drift_points(gear: &Gear, case: GroundCase) -> Special {
    let shift = |l: &GearLeg| match (l.static_deflection_m, l.max_reaction_deflection_m) {
        (Some(s), Some(m)) => Some(0.75 * m - s),
        _ => None,
    };
    let applies =
        case.clause.contains("25.479(d)(2)") && gear.legs.iter().any(|l| shift(l).is_some());
    let points = applies.then(|| {
        case.legs
            .iter()
            .map(|e| {
                let g = gear
                    .legs
                    .iter()
                    .find(|l| l.name == e.leg)
                    .expect("landing cases name the legs");
                let mut p = g.position_m;
                p[2] += g.axle_height_m.unwrap_or(0.0) + shift(g).unwrap_or(0.0);
                p
            })
            .collect()
    });
    Special {
        case,
        points,
        torques: Vec::new(),
    }
}

/// Deflated-tire variants of 25.511(d) for the given landing cases. Landing conditions: the unit load is
/// 60 % (one deflated) or 50 % (two deflated, four or more wheels) of the load with all tires inflated, but
/// 100 % of the vertical load in the side-load condition of 25.485. The load per inflated wheel is the unit load divided by the number of inflated wheels (tyre diameter differences,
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
                clause: format!("{} with 25.511(d)", k.clause),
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

/// The vertical load on the nose or tail wheel, of `vmax` in all, when the three wheels touch with no
/// pitching acceleration: drags `k_main` and `k_aux` times the verticals, at the axles. `None` when no
/// positive split balances the moment.
fn no_pitch_split(lay: &Layout, cg: [f64; 3], vmax: f64, k_main: f64, k_aux: f64) -> Option<f64> {
    let at_axle = |l: &GearLeg| {
        let p = l.position_m;
        [p[0], p[1], p[2] + l.axle_height_m.unwrap_or(0.0)]
    };
    // Nose-up moment about the CG per unit vertical at a wheel.
    let mu = |p: [f64; 3], k: f64| (p[2] - cg[2]) * k - (p[0] - cg[0]);
    let nm = lay.mains.len() as f64;
    let main = lay
        .mains
        .iter()
        .map(|l| mu(at_axle(l), k_main))
        .sum::<f64>()
        / nm;
    let aux = mu(at_axle(lay.aux), k_aux);
    (main * aux < 0.0).then_some(vmax * main / (main - aux))
}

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

/// The landing conditions of 25.479-25.485 at weight `w` with inertia load factor `n` (lift = W).
fn landing_cases(lay: &Layout, cg: [f64; 3], w: f64, n: f64, gear: &Gear) -> Vec<GroundCase> {
    let (vr_share, vf_share) = lay.shares(cg[0]).expect("checked by the caller");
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
        if let Some(va) = no_pitch_split(lay, cg, vmax, 0.25, 0.25) {
            let vm = vmax - va;
            let mut legs = mains_with(lay, vm, 0.25 * vm, 0.0);
            legs.push(leg(&f.name, va, 0.25 * va, 0.0));
            cases.push(GroundCase {
                label: "level landing, three wheels, no pitching acceleration".into(),
                clause: "25.479(c)(2), (d)(1)".into(),
                legs,
            });
        }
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
            if let Some(va) = no_pitch_split(lay, cg, vmax, 0.25, drag) {
                let vm = vmax - va;
                let mut legs = mains_with(lay, vm, 0.25 * vm, 0.0);
                legs.push(leg(&f.name, va, drag * va, 0.0));
                cases.push(GroundCase {
                    label: format!("{label}, no pitching acceleration"),
                    clause: clause.into(),
                    legs,
                });
            }
        }
    }
    // 25.479(d)(2) lateral drift: vertical 75 %, drag 40 % and side 25 % of that vertical.
    let vd = 0.75 * vmax;
    // The drift may be to either side, so both senses are listed, as for the side load of 25.485(b).
    for (label, sense) in [
        ("lateral drift landing", 1.0),
        ("lateral drift landing, opposite direction", -1.0),
    ] {
        cases.push(GroundCase {
            label: label.into(),
            clause: "25.479(d)(2)(i)".into(),
            legs: mains_with(lay, vd, 0.40 * vd, sense * 0.25 * vd / nm),
        });
    }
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

/// Lever factor on each main unit for a CG at lateral position `y`: the main gear reacts the rolling moment.
/// With random loading (25.471(b)(1)-(2)) a factor not above 1.03 is neglected. Returns the factors in
/// use, the largest before that relief, and whether the relief applied.
fn lateral_factors(lay: &Layout, y: f64, random: bool) -> (Vec<f64>, f64, bool) {
    let n = lay.mains.len();
    let yb = lay.mains.iter().map(|l| l.position_m[1]).sum::<f64>() / n as f64;
    if n < 2 || (y - yb).abs() < 1e-9 {
        return (vec![1.0; n], 1.0, false);
    }
    let (shares, _) = turn_verticals(lay, 1.0, y - yb);
    let factors: Vec<f64> = shares.iter().map(|s| s * n as f64).collect();
    let largest = factors.iter().copied().fold(1.0, f64::max);
    if random && largest <= 1.03 + 1e-12 {
        (vec![1.0; n], 1.0, true)
    } else {
        (factors, largest, false)
    }
}

/// Apply the lateral lever factors to a case whose main units are loaded equally (the symmetrical
/// conditions), and to the single-unit cases that take that unit's symmetrical load. Turning and one-side
/// braking already balance about the CG, and pivoting takes the factors where it is built.
fn apply_lateral(case: &mut GroundCase, lay: &Layout, factors: &[f64]) {
    if ["25.495", "25.499(b)", "25.503"]
        .iter()
        .any(|p| case.clause.starts_with(p))
    {
        return;
    }
    let mains: Vec<(usize, f64)> = case
        .legs
        .iter()
        .filter_map(|l| {
            lay.mains
                .iter()
                .position(|m| m.name == l.leg)
                .map(|i| (i, l.vertical_n))
        })
        .collect();
    let symmetrical = mains.len() == lay.mains.len()
        && mains.len() >= 2
        && mains
            .iter()
            .all(|m| (m.1 - mains[0].1).abs() <= 1e-6 * mains[0].1.abs() + 1e-9);
    let single = mains.len() == 1
        && (case.clause.starts_with("25.483") || case.clause.starts_with("25.519(b)(1)"));
    if !(symmetrical || single) {
        return;
    }
    let jacking = case.clause.starts_with("25.519(b)(1)");
    for l in &mut case.legs {
        if let Some(i) = lay.mains.iter().position(|m| m.name == l.leg) {
            l.vertical_n *= factors[i];
            l.drag_n *= factors[i];
            // The horizontal jacking load is a fraction of the static reaction.
            if jacking {
                l.side_n *= factors[i];
            }
        }
    }
}

/// The CG positions of `mass.envelope` to be searched beyond the item loadings, 25.471(b): at each corner
/// mass the forward and aft limit, with the lowest and highest CG and the left and right limit where given.
fn cg_positions(c: &Contract, gear: &Gear, full: &Condition) -> Vec<Condition> {
    let Some(env) = c.mass.envelope.as_ref().filter(|e| e.cases) else {
        return Vec::new();
    };
    let Some(lim) = crate::loading::limits(c) else {
        return Vec::new();
    };
    let landing = c.aircraft.max_landing_mass_kg;
    let random = env.lateral_random_loading == Some(true);
    let mut out: Vec<Condition> = Vec::new();
    for m in lim.corner_masses(landing) {
        let (forward, aft) = lim.at(m);
        for (is_aft, x, side) in [(false, forward, "forward"), (true, aft, "aft")] {
            // The mass distribution for the inertias: the items as close to the limit as they get.
            let base = crate::loading::extreme_loading(c, m, is_aft)
                .and_then(|v| {
                    let source = if is_aft {
                        Source::AftLimit
                    } else {
                        Source::ForwardLimit
                    };
                    crate::loading::from_masses(c, String::new(), &v, source)
                })
                .unwrap_or_else(|| {
                    let mut k = full.clone();
                    let r = m / k.mass_kg;
                    k.items.iter_mut().for_each(|i| i.1 *= r);
                    k.mass_kg = m;
                    k
                });
            let zs = match env.vertical_m {
                Some([lo, hi]) => vec![(", CG low", lo), (", CG high", hi)],
                None => vec![("", base.cg_m[2])],
            };
            // An offset that the 103 % relief neglects adds nothing.
            let relieved = |y: f64| {
                random
                    && crate::ground::layout(gear, x, "25.477", &mut Vec::new())
                        .map(|lay| lateral_factors(&lay, y, true).2)
                        .unwrap_or(false)
            };
            let mut ys: Vec<(&str, f64)> = match env.lateral_m {
                Some([lo, hi]) => vec![(", CG left", lo), (", CG right", hi)]
                    .into_iter()
                    .filter(|&(_, y)| !relieved(y))
                    .collect(),
                None => Vec::new(),
            };
            if ys.is_empty() {
                ys.push(("", base.cg_m[1]));
            }
            for &(zt, z) in &zs {
                for &(yt, y) in &ys {
                    let cg = [x, y, z];
                    let same = |a: [f64; 3]| (0..3).all(|i| (a[i] - cg[i]).abs() < 1e-3);
                    let known = same(base.cg_m)
                        || out
                            .iter()
                            .any(|k| (k.mass_kg - m).abs() < 0.5 && same(k.cg_m));
                    if known {
                        continue;
                    }
                    out.push(Condition {
                        name: format!("{side} CG limit at {m:.0} kg{zt}{yt}"),
                        cg_m: cg,
                        mass_kg: m,
                        ..base.clone()
                    });
                }
            }
        }
    }
    out
}

/// What of the 25.471(b) CG range is not given.
fn cg_search_notes(c: &Contract, issues: &mut Vec<Issue>) {
    let env = c.mass.envelope.as_ref().filter(|e| e.cases);
    let missing: Vec<&str> = match env {
        None => vec!["forward and aft limits", "heights", "lateral positions"],
        Some(e) => [
            (e.vertical_m.is_none(), "heights"),
            (e.lateral_m.is_none(), "lateral positions"),
        ]
        .iter()
        .filter(|m| m.0)
        .map(|m| m.1)
        .collect(),
    };
    if !missing.is_empty() {
        issues.push(issue(
            Severity::Warning,
            "mass.envelope",
            format!(
                "25.471(b): the certified CG {} are not searched for the critical gear loads; only the loadings of the mass items give them",
                missing.join(" and ")
            ),
            "Give mass.envelope with its forward and aft limits, vertical_m and lateral_m.",
        ));
    }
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
    main_factor: &[f64],
    clause: &str,
) -> Vec<GroundCase> {
    let mains = &lay.mains;
    let nm = mains.len() as f64;
    let mut cases = Vec::new();
    if mains.len() >= 2 {
        let factor = |name: &str| {
            mains
                .iter()
                .position(|m| m.name == name)
                .map_or(1.0, |i| main_factor[i])
        };
        for pivot in mains.iter() {
            let (px, py) = (pivot.position_m[0], pivot.position_m[1]);
            let mut legs: Vec<LegLoad> = Vec::new();
            let (mut sx, mut sy) = (0.0, 0.0);
            for l in legs_all.iter().filter(|l| l.name != pivot.name) {
                let vert = if lay.is_main(&l.name) {
                    w * vr_share / nm * factor(&l.name)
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
            legs.insert(
                0,
                leg(
                    &pivot.name,
                    w * vr_share / nm * factor(&pivot.name),
                    -sx,
                    -sy,
                ),
            );
            cases.push(GroundCase {
                label: format!("pivoting about {}", pivot.name),
                clause: clause.into(),
                legs,
            });
        }
    }
    cases
}

/// Weights of one loading condition for the ground handling cases (N).
struct Weights {
    /// Design landing weight.
    land: f64,
    /// Design take-off weight.
    takeoff: f64,
    /// Design ramp weight, 25.489.
    ramp: f64,
    /// Maximum static reaction on the nose gear at the ramp weight, 25.499(e).
    max_nose_static: f64,
    /// Lever factor of each main unit for a lateral CG offset, 25.471(b).
    lateral: Vec<f64>,
}

/// Brake limit on the drag of one unit: `factor x torque / axle height` when both are given.
fn torque_drag(l: &GearLeg, torque: Option<f64>, factor: f64) -> Option<f64> {
    match (torque, l.axle_height_m) {
        (Some(t), Some(r)) if r > 0.0 => Some(factor * t / r),
        _ => None,
    }
}

/// Drag on the braked main gears, `mu` of each vertical `v_each` and not above the brake limit.
fn braked_drag(
    mains: &[&GearLeg],
    v_each: f64,
    mu: f64,
    cap: impl Fn(&GearLeg) -> Option<f64>,
) -> Vec<f64> {
    mains
        .iter()
        .map(|l| (mu * v_each).min(cap(l).unwrap_or(f64::INFINITY)))
        .collect()
}

/// Total main-gear vertical for a braked attitude with all wheels down, from the pitching balance
/// `V_main (A + B) = total A - E H(V_main)`, `H` the total braking force (positive aft).
fn braked_main_vertical(
    total: f64,
    start: f64,
    a: f64,
    b: f64,
    e: f64,
    h: impl Fn(f64) -> f64,
) -> f64 {
    let mut vm = start;
    for _ in 0..200 {
        vm = (total * a - e * h(vm)) / (a + b);
    }
    vm
}

/// The ground handling conditions of 25.493-25.519 for one loading condition, each with its weight.
fn ground_cases(
    c: &Contract,
    lay: &Layout,
    cond: &Condition,
    weights: &Weights,
    gear: &Gear,
    issues: &mut Vec<Issue>,
) -> Vec<(Special, f64)> {
    let (cgx, cgy) = (cond.cg_m[0], cond.cg_m[1]);
    let (vr_share, vf_share) = lay.shares(cgx).expect("checked by the caller");
    let mains = &lay.mains;
    let nm = mains.len() as f64;
    let f = lay.aux;
    let w = weights.ramp;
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
    let plain = |label: String, clause: &str, legs: Vec<LegLoad>| GroundCase {
        label,
        clause: clause.into(),
        legs,
    };
    // Static wheel loads at 1 g of the weight `wt`, mains first.
    let statics = |wt: f64| -> Vec<LegLoad> {
        let mut legs = mains_with(lay, wt * vr_share, 0.0, 0.0);
        legs.push(leg(&f.name, wt * vf_share, 0.0, 0.0));
        legs
    };
    // Mains sharing `total` equally, after the nose or tail wheel load.
    let with_mains = |first: LegLoad, total: f64| -> Vec<LegLoad> {
        let mut legs = vec![first];
        legs.extend(mains_with(lay, total, 0.0, 0.0));
        legs
    };
    let substantiated = gear.brake_drag_substantiated == Some(true);
    let cap_493 = |l: &GearLeg| {
        if substantiated {
            torque_drag(l, l.max_brake_torque_nm, 1.0)
        } else {
            None
        }
    };
    let mut cases: Vec<(GroundCase, f64)> = Vec::new();
    let mut specials: Vec<(Special, f64)> = Vec::new();
    // 25.493 braked roll: 1.2 at the design landing weight and 1.0 at the ramp weight, drag 0.8 on the
    // braked (main) wheels unless the brakes cannot reach it, 25.493(c).
    let mut rolls = vec![("", 1.2 * weights.land, weights.land)];
    if w > weights.land * (1.0 + 1e-9) {
        rolls.push((", ramp weight 1.0", w, w));
    }
    for (tag, vb, wt) in rolls {
        let drags = braked_drag(mains, vb / nm, 0.8, cap_493);
        let capped = drags.iter().any(|d| *d < 0.8 * vb / nm - 1e-9);
        let c_tag = if capped { ", (c)" } else { "" };
        let legs = mains
            .iter()
            .zip(&drags)
            .map(|(l, &d)| leg(&l.name, vb / nm, d, 0.0))
            .collect();
        let clause = if lay.tricycle {
            "25.493(b)(2)"
        } else {
            "25.493(a)"
        };
        cases.push((
            plain(
                format!("braked roll, main wheels only{tag}"),
                &format!("{clause}{c_tag}"),
                legs,
            ),
            wt,
        ));
        if lay.tricycle {
            // (b)(1): all wheels on the ground, zero pitching acceleration (Appendix A Figure 6, nose
            // wheel without brakes): the drag at the ground, E below the CG, moves load to the nose.
            let h = |vm: f64| {
                braked_drag(mains, vm / nm, 0.8, cap_493)
                    .iter()
                    .sum::<f64>()
            };
            let vm = if e > 0.0 {
                braked_main_vertical(vb, vb * a / (a + b + 0.8 * e), a, b, e, h)
            } else {
                vb * vr_share
            };
            let drags = braked_drag(mains, vm / nm, 0.8, cap_493);
            let mut legs: Vec<LegLoad> = mains
                .iter()
                .zip(&drags)
                .map(|(l, &d)| leg(&l.name, vm / nm, d, 0.0))
                .collect();
            legs.push(leg(&f.name, vb - vm, 0.0, 0.0));
            cases.push((
                plain(
                    format!("braked roll, all wheels{tag}"),
                    &format!("25.493(b)(1){c_tag}"),
                    legs,
                ),
                wt,
            ));
        }
    }
    let rolls_end = cases.len();
    if lay.tricycle && e > 0.0 {
        // 25.493(d)-(e) dynamic braking on the nose gear at the take-off weight; the mains carry the rest of 1 g
        // and the braking drag, the unbalanced pitching moment goes to inertia.
        let wt = weights.takeoff;
        let vn = nose_dynamic_braking(wt, a, b, e, 0.8, 2.0);
        let each = (wt - vn).max(0.0) / nm;
        let drags = braked_drag(mains, each, 0.8, cap_493);
        let mut legs = vec![leg(&f.name, vn, 0.0, 0.0)];
        legs.extend(
            mains
                .iter()
                .zip(&drags)
                .map(|(l, &d)| leg(&l.name, each, d, 0.0)),
        );
        cases.push((
            plain("nose gear dynamic braking".into(), "25.493(d), (e)", legs),
            wt,
        ));
    }
    // 25.495 turning (Appendix A Figure 7): 1.0 vertical and `k` = 0.5 lateral at the CG, side reaction k of
    // the vertical on each wheel. The lateral load at height E moves vertical load to the outer main.
    let nv = w * vf_share;
    let yb = mains.iter().map(|l| l.position_m[1]).sum::<f64>() / nm;
    let turn = |side: f64, k: f64| -> (Vec<LegLoad>, bool) {
        let moment = w * (cgy - yb) - side * k * w * e.max(0.0);
        let (v, tips) = turn_verticals(lay, w * vr_share, moment);
        let mut legs: Vec<LegLoad> = mains
            .iter()
            .zip(&v)
            .map(|(l, &v)| leg(&l.name, v, 0.0, side * k * v))
            .collect();
        legs.push(leg(&f.name, nv, 0.0, side * k * nv));
        (legs, tips)
    };
    for (tag, side) in [("+y", 1.0), ("-y", -1.0)] {
        let (legs, tips) = turn(side, 0.5);
        if tips {
            issues.push(issue(
                Severity::Warning,
                "gear.legs",
                "25.495 turning: the inner main wheel unloads completely (the airplane would overturn at 0.5 g lateral)",
                "Check the gear track and the CG height.",
            ));
        }
        cases.push((
            plain(format!("turning, side reactions {tag}"), "25.495", legs),
            w,
        ));
    }
    // 25.497 tail wheel, 25.499(a) nose wheel yaw: 1.0 g vertical, the side load on the nose or tail wheel,
    // both senses; the other wheels keep their static load and inertia takes the side force.
    for (tag, s) in [("", 1.0), (", opposite direction", -1.0)] {
        if lay.tricycle {
            let mut legs = vec![leg(&f.name, nv, 0.0, s * 0.8 * nv)];
            legs.extend(mains_with(lay, w * vr_share, 0.0, 0.0));
            cases.push((plain(format!("nose wheel yaw{tag}"), "25.499(a)", legs), w));
        } else {
            let tail = leg(&f.name, nv, 0.0, s * nv);
            cases.push((
                plain(
                    format!("tail wheel yawing{tag}"),
                    "25.497(a)",
                    with_mains(tail.clone(), w * vr_share),
                ),
                w,
            ));
            if f.tail_wheel_lock == Some(true) {
                cases.push((
                    plain(
                        format!("tail wheel trailing with lock{tag}"),
                        "25.497(c)",
                        with_mains(tail.clone(), w * vr_share),
                    ),
                    w,
                ));
            }
            if let Some(trail) = f.swivel_trail_m {
                // Swivelled 90 degrees: the axle moves forward and sideways by the trail.
                let legs = with_mains(tail, w * vr_share);
                let mut points: Vec<[f64; 3]> = Vec::new();
                let h = f.axle_height_m.unwrap_or(0.0);
                let p = f.position_m;
                points.push([p[0] - trail, p[1] + s * trail, p[2] + h]);
                points.extend(mains.iter().map(|m| m.position_m));
                specials.push((
                    Special {
                        case: plain(
                            format!("tail wheel swivelled 90 deg{tag}"),
                            "25.497(b)",
                            legs,
                        ),
                        points: Some(points),
                        torques: Vec::new(),
                    },
                    w,
                ));
            }
        }
    }
    if !lay.tricycle && f.swivel_trail_m.is_none() && f.tail_wheel_lock.is_none() {
        issues.push(issue(
            Severity::Warning,
            "gear.legs",
            "25.497(b), (c): no swivel or lock data for the tail wheel, so only the loads of 25.497(a) are computed",
            "Give swivel_trail_m for a swivelling wheel and tail_wheel_lock for a lock, steering device or shimmy damper.",
        ));
    }
    if lay.tricycle && e > 0.0 {
        // 25.499(b)-(c): 1 g, brakes on one side of the main gear, a forward inertia load at the CG equal to
        // the drag of 0.8 of that side's vertical load, side and vertical loads at the nose for equilibrium.
        for (tag, side) in [("+y", 1.0), ("-y", -1.0)] {
            let group = |s: f64| -> Vec<&&GearLeg> {
                mains.iter().filter(|l| l.position_m[1] * s > 0.0).collect()
            };
            let (braked, other) = (group(side), group(-side));
            if braked.is_empty() || other.is_empty() {
                continue;
            }
            let centre = |g: &[&&GearLeg]| {
                g.iter().map(|l| l.position_m[1]).sum::<f64>() / g.len() as f64 - cgy
            };
            let (p1, p2, pn) = (centre(&braked), centre(&other), f.position_m[1] - cgy);
            // V1 = alpha + beta Vn from the vertical and roll balances.
            let (alpha, beta) = (w * p2 / (p2 - p1), (pn - p2) / (p2 - p1));
            let vn = (b * w + 0.8 * e * alpha) / (a + b - 0.8 * e * beta);
            let v1 = alpha + beta * vn;
            let v2 = w - vn - v1;
            if v1 <= 0.0 || v2 < 0.0 || vn <= 0.0 {
                issues.push(issue(
                    Severity::Warning,
                    "gear.legs",
                    "25.499(b): a wheel would unload completely with one side braked, so the case is not computed",
                    "Check the gear track, the wheelbase and the CG height.",
                ));
                continue;
            }
            let drag = 0.8 * v1;
            let needed = -p1 * drag / (a + b);
            let sn = needed.clamp(-0.8 * vn, 0.8 * vn);
            let capped = (needed - sn).abs() > 1e-9;
            let mut legs: Vec<LegLoad> = mains
                .iter()
                .map(|l| {
                    let on = l.position_m[1] * side > 0.0;
                    let n = if on { braked.len() } else { other.len() } as f64;
                    let v = if on { v1 } else { v2 };
                    leg(&l.name, v / n, if on { drag / n } else { 0.0 }, -sn / nm)
                })
                .collect();
            legs.push(leg(&f.name, vn, 0.0, sn));
            cases.push((
                plain(
                    format!("one-side braking, {tag} main gear braked"),
                    if capped {
                        "25.499(b), (c)"
                    } else {
                        "25.499(b)"
                    },
                    legs,
                ),
                w,
            ));
        }
        // 25.499(e): full steering torque with 1.33 times the maximum static nose reaction.
        if let Some(t) = f.steering_torque_nm {
            let vn = 1.33 * weights.max_nose_static;
            for (tag, s) in [("nose left", 1.0), ("nose right", -1.0)] {
                let mut legs = vec![leg(&f.name, vn, 0.0, 0.0)];
                legs.extend(mains_with(lay, (w - vn).max(0.0), 0.0, 0.0));
                specials.push((
                    Special {
                        case: plain(
                            format!("steering torque with 1.33 x static nose load, {tag}"),
                            "25.499(e)",
                            legs,
                        ),
                        points: None,
                        torques: vec![(f.name.clone(), s * t)],
                    },
                    w,
                ));
            }
        }
    }
    for k in pivot_cases(
        lay,
        &gear.legs,
        w,
        vr_share,
        vf_share,
        &weights.lateral,
        "25.503(a), (b), Appendix A Fig. 8",
    ) {
        cases.push((k, w));
    }
    // 25.507 reversed braking: three-point static attitude, forward horizontal reactions at each braked wheel of
    // 0.55 times the vertical or, if less, the load of 1.2 times the static brake torque. A nose wheel airplane's
    // pitching moment goes to inertia (b); a tail wheel airplane's resultant passes through the CG (c).
    let reversed = |factor: f64| -> Vec<LegLoad> {
        let cap = |l: &GearLeg| torque_drag(l, l.static_brake_torque_nm, 1.2);
        let h = |vm: f64| braked_drag(mains, vm / nm, 0.55, cap).iter().sum::<f64>() * factor;
        let vm = if lay.tricycle || e <= 0.0 {
            w * vr_share
        } else {
            // V_main (A + B) = W B_tail - E H, with B_tail the tail wheel arm and H forward.
            braked_main_vertical(w, w * vr_share, a, b, e, h)
        };
        let drags = braked_drag(mains, vm / nm, 0.55, cap);
        // Positive drag is aft-acting on the gear, so forward is negative.
        let mut legs: Vec<LegLoad> = mains
            .iter()
            .zip(&drags)
            .map(|(l, &d)| leg(&l.name, vm / nm, -d * factor, 0.0))
            .collect();
        legs.push(leg(&f.name, w - vm, 0.0, 0.0));
        legs
    };
    let reversed_clause = if lay.tricycle {
        "25.507(a), (b)"
    } else {
        "25.507(a), (c)"
    };
    cases.push((
        plain("reversed braking".into(), reversed_clause, reversed(1.0)),
        w,
    ));
    // 25.511(e)(1), (e)(3): with one or two deflated tires the side or drag factor at the CG is up to 50 % or
    // 40 % of the most severe taxiing and handling condition, at 1 g.
    for (ndef, share) in [(1u32, 0.5), (2u32, 0.4)] {
        let min_wheels = if ndef == 2 { 4 } else { 2 };
        if !gear
            .legs
            .iter()
            .any(|l| l.wheels.unwrap_or(1) >= min_wheels)
        {
            continue;
        }
        let tires = if ndef == 1 { "1 tire" } else { "2 tires" };
        for (tag, side) in [("+y", 1.0), ("-y", -1.0)] {
            cases.push((
                plain(
                    format!("turning, side reactions {tag}, {tires} deflated"),
                    "25.495 with 25.511(e)(1), (e)(3)",
                    turn(side, 0.5 * share).0,
                ),
                w,
            ));
        }
        cases.push((
            plain(
                format!("reversed braking, {tires} deflated"),
                &format!("{reversed_clause} with 25.511(e)(1), (e)(3)"),
                reversed(share),
            ),
            w,
        ));
    }
    // 25.509 towing: F_TOW from the design ramp weight, loads at the towing fittings parallel to the ground,
    // 1.0 g vertical at the CG, reacted as in (c). 25.511(f): 60 % or 50 % of F_TOW with deflated tires.
    for k in towing(lay, gear, &statics(w), w) {
        specials.push((k, w));
    }
    // 25.511(e)(2)-(3), printed p. 444: braked roll of 25.493(a) and (b)(2) with one or two deflated tires. The vertical
    // load factor at the CG is 60 % or 50 % of the 1.2 with no deflated tires but not below 1 g (so 1.0 in both cases), and
    // the drag on each inflated tire is not less than that on each tire in the symmetrical distribution. ALDER's reading:
    // the unit drag is the symmetrical unit drag times (wheels - deflated) / wheels, which exceeds 0.8 of the reduced vertical.
    // (e)(4) says pivoting need not be considered.
    {
        let base: Vec<(GroundCase, f64)> = cases[..rolls_end]
            .iter()
            .filter(|(k, _)| k.label.starts_with("braked roll, main wheels only"))
            .cloned()
            .collect();
        for (k, wt) in base {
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
                    cases.push((
                        GroundCase {
                            label: format!(
                                "{}, {} tire{} deflated",
                                k.label,
                                ndef,
                                if ndef == 1 { "" } else { "s" }
                            ),
                            clause: format!("{} with 25.511(e)(2), (e)(3)", k.clause),
                            legs,
                        },
                        wt,
                    ));
                }
            }
        }
    }
    // 25.519(b)(1), printed p. 444: jacking by the landing gear at the maximum ramp weight. Each jack point, acting
    // singly, takes 1.33 times its vertical static reaction, alone and combined with a horizontal load of 0.33
    // times that static reaction "in any direction". ALDER evaluates aft, forward and lateral (one sign; the unit
    // is symmetrical); a horizontal load at an intermediate angle is not evaluated. Jack points are taken at the
    // gear legs, the static reaction is the wheelbase moment-balance share.
    const HORIZONTAL: [(&str, f64, f64); 4] = [
        ("vertical only", 0.0, 0.0),
        ("with horizontal aft", 0.33, 0.0),
        ("with horizontal forward", -0.33, 0.0),
        ("with horizontal lateral", 0.0, 0.33),
    ];
    for l in &gear.legs {
        let is_main = lay.is_main(&l.name);
        let stat = if is_main {
            w * vr_share / nm
        } else {
            w * vf_share
        };
        for (what, drag, side) in HORIZONTAL {
            cases.push((
                GroundCase {
                    label: format!("jacking at {}, {}", l.name, what),
                    clause: "25.519(b)(1)".into(),
                    legs: vec![leg(&l.name, 1.33 * stat, drag * stat, side * stat)],
                },
                w,
            ));
        }
    }
    // 25.519(b)(2): jacking by other structure at the maximum approved jacking weight: 1.33 (structure) and 2.0
    // (jacking pads and local structure) times the static reaction, each point singly, with 0.33 horizontal.
    let pts: Vec<[f64; 3]> = gear.jack_points.iter().map(|p| p.position_m).collect();
    if !pts.is_empty() {
        let limit = gear
            .max_jacking_mass_kg
            .or(c.aircraft.max_ramp_mass_kg)
            .map_or(f64::INFINITY, |m| m * G0);
        let wj = w.min(limit);
        match jack_reactions(&pts, cond.cg_m, wj) {
            Some(v) if v.iter().all(|r| *r >= 0.0) => {
                for (p, stat) in gear.jack_points.iter().zip(v) {
                    for (factor, what, clause) in [
                        (1.33, "structure", "25.519(b)(2)(i)"),
                        (2.0, "pad", "25.519(b)(2)(ii)"),
                    ] {
                        for (dir, drag, side) in HORIZONTAL
                            .into_iter()
                            .chain([("with horizontal lateral, other side", 0.0, -0.33)])
                        {
                            specials.push((
                                Special {
                                    case: GroundCase {
                                        label: format!("jacking {what} {}, {dir}", p.name),
                                        clause: clause.into(),
                                        legs: vec![leg(
                                            &format!("jack point {}", p.name),
                                            factor * stat,
                                            drag * stat,
                                            side * stat,
                                        )],
                                    },
                                    points: Some(vec![p.position_m]),
                                    torques: Vec::new(),
                                },
                                wj,
                            ));
                        }
                    }
                }
            }
            _ => issues.push(issue(
                Severity::Warning,
                "gear.jack_points",
                "25.519(b)(2): the jack points do not carry this CG in compression (at least three, not in line, around the CG), so their loads are not computed",
                "Check the jack positions against the CG range.",
            )),
        }
    } else {
        issues.push(issue(
            Severity::Warning,
            "gear.jack_points",
            "25.519(b)(2): jacking by airframe structure is not computed (no jack points); jacking at the gear is",
            "Give [[gear.jack_points]] if the airplane is jacked on its structure.",
        ));
    }
    cases
        .into_iter()
        .map(|(k, wt)| (Special::from(k), wt))
        .chain(specials)
        .collect()
}

/// The towing loads of 25.509 at the ramp weight `w`, with the deflated-tire factors of 25.511(f).
fn towing(lay: &Layout, gear: &Gear, statics: &[LegLoad], w: f64) -> Vec<Special> {
    let (mains, f) = (&lay.mains, lay.aux);
    let wt_lb = w / G0 * LB_PER_KG_;
    let f_tow = if wt_lb < 30_000.0 {
        0.3 * w
    } else if wt_lb <= 100_000.0 {
        (6.0 * wt_lb + 450_000.0) / 70.0 * (w / wt_lb)
    } else {
        0.15 * w
    };
    let c30 = 30.0_f64.to_radians().cos();
    let c45 = std::f64::consts::FRAC_1_SQRT_2;
    let main_loads: [(&str, f64, f64, u32); 6] = [
        ("1 forward, parallel to drag axis", -1.0, 0.0, 1),
        ("2 forward, 30 deg to drag axis", -c30, 0.5, 2),
        (
            "2 forward, 30 deg to drag axis, opposite side",
            -c30,
            -0.5,
            2,
        ),
        ("3 aft, parallel to drag axis", 1.0, 0.0, 3),
        ("4 aft, 30 deg to drag axis", c30, 0.5, 4),
        ("4 aft, 30 deg to drag axis, opposite side", c30, -0.5, 4),
    ];
    // Factor of F_TOW and direction (aft, right) of the auxiliary gear loads 5-12.
    let aux_loads: [(&str, f64, f64, f64, u32); 8] = [
        ("swiveled forward, forward (5)", 1.0, -1.0, 0.0, 5),
        ("swiveled forward, aft (6)", 1.0, 1.0, 0.0, 6),
        ("swiveled aft, forward (7)", 1.0, -1.0, 0.0, 7),
        ("swiveled aft, aft (8)", 1.0, 1.0, 0.0, 8),
        (
            "swiveled 45 deg from forward, forward in plane of wheel (9)",
            0.5,
            -c45,
            c45,
            9,
        ),
        (
            "swiveled 45 deg from forward, aft in plane of wheel (10)",
            0.5,
            c45,
            -c45,
            10,
        ),
        (
            "swiveled 45 deg from aft, forward in plane of wheel (11)",
            0.5,
            -c45,
            -c45,
            11,
        ),
        (
            "swiveled 45 deg from aft, aft in plane of wheel (12)",
            0.5,
            c45,
            c45,
            12,
        ),
    ];
    let points: Vec<[f64; 3]> = statics
        .iter()
        .map(|e| {
            gear.legs
                .iter()
                .find(|l| l.name == e.leg)
                .expect("static loads are on gear legs")
                .position_m
        })
        .collect();
    let static_of = |name: &str| {
        statics
            .iter()
            .find(|e| e.leg == name)
            .map_or(0.0, |e| e.vertical_n)
    };
    // 25.511(f): towing with one or two deflated tires, F_TOW at 60 % and 50 %.
    let factors = |units: &[&GearLeg]| -> Vec<(f64, &'static str)> {
        let most = units
            .iter()
            .map(|l| l.wheels.unwrap_or(1))
            .max()
            .unwrap_or(1);
        let mut v = vec![(1.0, "")];
        if most >= 2 {
            v.push((0.6, ", 1 tire deflated"));
        }
        if most >= 4 {
            v.push((0.5, ", 2 tires deflated"));
        }
        v
    };
    let tagged = |clause: String, tag: &str| {
        if tag.is_empty() {
            clause
        } else {
            format!("{clause} with 25.511(f)")
        }
    };
    let mut out = Vec::new();
    for (ft, tag) in factors(mains) {
        for (name, dx, dy, no) in main_loads {
            let mag = 0.75 * f_tow * ft;
            let loaded: Vec<(&GearLeg, f64, f64, f64)> = mains
                .iter()
                .map(|&l| (l, static_of(&l.name), mag * dx, mag * dy))
                .collect();
            out.push(tow_reacted(
                &tagged(format!("25.509(c), (d) load {no}"), tag),
                format!("towing at the main gear, {name}{tag}"),
                statics,
                &points,
                &loaded,
                true,
            ));
        }
    }
    for (ft, tag) in factors(&[f]) {
        for (name, factor, dx, dy, no) in aux_loads {
            let mag = factor * f_tow * ft;
            let loaded = [(f, static_of(&f.name), mag * dx, mag * dy)];
            out.push(tow_reacted(
                &tagged(format!("25.509(c), (d) load {no}"), tag),
                format!("towing at the auxiliary gear, {name}{tag}"),
                statics,
                &points,
                &loaded,
                false,
            ));
        }
    }
    // 25.509(b): fittings off the gear take the auxiliary-gear components near the plane of symmetry and the
    // main-gear components outboard of the main gear; the airplane inertia reacts them.
    let half_track = mains
        .iter()
        .map(|l| l.position_m[1].abs())
        .fold(0.0, f64::max);
    for t in &gear.tow_points {
        let loads: Vec<(&str, f64, f64, f64, u32)> = if t.position_m[1].abs() > half_track {
            main_loads
                .iter()
                .map(|&(n, dx, dy, no)| (n, 0.75, dx, dy, no))
                .collect()
        } else {
            aux_loads.to_vec()
        };
        for (name, factor, dx, dy, no) in loads {
            let mag = factor * f_tow;
            let mut legs = statics.to_vec();
            let mut pts = points.clone();
            legs.push(leg(
                &format!("tow point {}", t.name),
                0.0,
                mag * dx,
                mag * dy,
            ));
            pts.push(t.position_m);
            out.push(Special {
                case: GroundCase {
                    label: format!("towing at tow point {}, {name}", t.name),
                    clause: format!("25.509(b), (d) load {no}"),
                    legs,
                },
                points: Some(pts),
                torques: Vec::new(),
            });
        }
    }
    out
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
