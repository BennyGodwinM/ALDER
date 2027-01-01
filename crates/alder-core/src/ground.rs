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
//!   0.33 W outboard on the other, both senses),
//!   23.499 nose wheel (vertical 2.25 x static; aft drag 0.8, forward 0.4, side 0.7 x vertical).
//!
//! The limit inertia load factor itself comes from a drop test (23.723). ALDER has no shock-absorber
//! data beyond the stroke, so it uses a rational energy estimate with an assumed efficiency and
//! flags it; replace it with the tested value through `--n-inertia`.
//!
//! The braked roll, handling and supplementary conditions (23.493, 23.497, 23.499(d)-(e),
//! 23.505-23.511, 23.415(c)) are in [`crate::ground23`].
//!
//! Every case is balanced by inertia (23.471): the result gives the load factors and angular
//! accelerations. Spin-up and spring-back (Appendix D) and the response of tip tanks and overhung masses
//! (23.479(d)) are in [`crate::gear_dyn`], driven by designer data. The distribution of the loads and of
//! the balancing inertia along the wing and fuselage is in [`crate::ground_airframe`].
//!
//! Axes: x aft, y right, z up. Vertical is positive up, drag positive aft, side positive +y.

use crate::contract::{Contract, Gear, GearAttach, GearLeg, GearType, Issue, Severity};
use crate::gear_dyn::DynamicsResults;
use crate::ground23::{Ctx, Special, TieDownLoad};
use crate::loading::{full_load_first, Condition};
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
    /// Nose-up attitude of the airplane to the ground (degrees). The leg loads are along the ground;
    /// the load factor, moments and accelerations are in the airplane axes.
    pub attitude_deg: f64,
    /// Application point of each leg load (m), in the order of the case's `legs`.
    pub points_m: Vec<[f64; 3]>,
    /// Torques about the vertical axis on legs (N m, positive nose left), included in `moment_nm`.
    pub leg_torques_nm: Vec<(String, f64)>,
    /// External loads over the weight (x aft, y right, z up): the inertia forces balance them (23.471).
    pub load_factor: [f64; 3],
    /// Angular acceleration `moment / inertia` about x, y, z (rad/s2); positive is right wing up, nose up,
    /// nose left.
    pub angular_accel_rad_s2: [f64; 3],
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
    /// Application points where they are not those of the gear legs.
    pub points: Option<Vec<[f64; 3]>>,
    pub torques: Vec<(String, f64)>,
    /// Roll, pitch and yaw inertia about the CG (kg m2).
    pub inertia_kgm2: [f64; 3],
    /// Nose-up attitude to the ground (degrees), 25.481(c).
    pub attitude_deg: f64,
}

impl Computed {
    pub fn new(
        case: GroundCase,
        condition: &str,
        cg_m: [f64; 3],
        weight_n: f64,
        lift_n: f64,
    ) -> Self {
        Computed {
            case,
            condition: condition.into(),
            cg_m,
            weight_n,
            lift_n,
            points: None,
            torques: Vec::new(),
            inertia_kgm2: [0.0; 3],
            attitude_deg: 0.0,
        }
    }

    /// A force given along the ground (aft, right, up) in the airplane axes of this case.
    pub fn rotate(&self, f: [f64; 3]) -> [f64; 3] {
        let (s, c) = self.attitude_deg.to_radians().sin_cos();
        [f[0] * c - f[2] * s, f[1], f[2] * c + f[0] * s]
    }
}

/// Where the loads of a case act and which structure carries them.
pub(crate) struct GearPoints<'a> {
    pub gear: &'a Gear,
    /// Clause prefixes whose loads act at the wheel axle when the leg gives `axle_height_m`.
    pub axle_clauses: &'a [&'a str],
}

impl GearPoints<'_> {
    pub fn points(&self, k: &Computed) -> Vec<[f64; 3]> {
        if let Some(p) = &k.points {
            return p.clone();
        }
        let at_axle = self
            .axle_clauses
            .iter()
            .any(|p| k.case.clause.starts_with(p));
        k.case
            .legs
            .iter()
            .map(|l| {
                let g = leg_of(self.gear, &l.leg).expect("case entries are gear legs");
                let mut p = g.position_m;
                if at_axle {
                    p[2] += g.axle_height_m.unwrap_or(0.0);
                }
                p
            })
            .collect()
    }

    /// `Some(true)` when the leg of this entry is given as wing-mounted, `Some(false)` as fuselage-mounted.
    pub fn attach(&self, entry: &str) -> Option<bool> {
        let entry = entry.strip_prefix("towing fitting ").unwrap_or(entry);
        leg_of(self.gear, entry)
            .and_then(|l| l.attach)
            .map(|a| a == GearAttach::Wing)
    }
}

/// Roll, pitch and yaw inertia of a condition: `[directional]` and `[longitudinal]` values when given,
/// else summed from the mass items (point masses plus any own inertia).
pub(crate) fn inertia(c: &Contract, cond: &Condition) -> [f64; 3] {
    let (iyy, izz) = crate::tail::inertias(c, cond);
    let ixx: f64 = cond
        .items
        .iter()
        .map(|&(i, mass_kg)| {
            let it = &c.mass.items[i];
            let (dy, dz) = (
                it.position_m[1] - cond.cg_m[1],
                it.position_m[2] - cond.cg_m[2],
            );
            mass_kg * (dy * dy + dz * dz)
                + it.inertia_kgm2.map_or(0.0, |o| o[0]) * cond.fraction(c, i)
        })
        .sum();
    let d = c.directional.as_ref();
    let l = c.longitudinal.as_ref();
    [
        d.and_then(|d| d.ixx_kgm2).unwrap_or(ixx),
        l.and_then(|l| l.iyy_kgm2).unwrap_or(iyy),
        d.and_then(|d| d.izz_kgm2).unwrap_or(izz),
    ]
}

/// Name of the full-load condition of [`crate::loading::conditions`].
pub(crate) const FULL_LOAD: &str = "full load";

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
    points: &GearPoints,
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
        let mut names: Vec<&str> = Vec::new();
        for k in &set {
            for l in &k.case.legs {
                if !names.contains(&l.leg.as_str()) {
                    names.push(&l.leg);
                }
            }
        }
        for name in names {
            for comp in 0..3 {
                for sign in [1.0, -1.0] {
                    let have = kept
                        .iter()
                        .map(|&i| sign * value(set[i], name, comp))
                        .fold(0.0, f64::max);
                    let (mut best, mut at) = (have, None);
                    for (i, k) in set.iter().enumerate() {
                        let v = sign * value(k, name, comp);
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
            balance.push(balance_of(k, points));
            cases.push(case);
        }
    }
    (cases, balance)
}

/// The gear leg an entry belongs to: its name, or the longest leg name it starts with
/// ("main left wheel A").
fn leg_of<'a>(gear: &'a Gear, entry: &str) -> Option<&'a GearLeg> {
    gear.legs
        .iter()
        .filter(|g| entry == g.name || entry.starts_with(&format!("{} ", g.name)))
        .max_by_key(|g| g.name.len())
}

fn balance_of(k: &Computed, gear: &GearPoints) -> CaseBalance {
    let points = gear.points(k);
    let mut m = [0.0; 3];
    let mut sum = k.rotate([0.0, 0.0, k.lift_n]);
    for (l, p) in k.case.legs.iter().zip(&points) {
        let r = [p[0] - k.cg_m[0], p[1] - k.cg_m[1], p[2] - k.cg_m[2]];
        let f = k.rotate([l.drag_n, l.side_n, l.vertical_n]);
        m[0] += r[1] * f[2] - r[2] * f[1];
        m[1] += r[2] * f[0] - r[0] * f[2];
        m[2] += r[0] * f[1] - r[1] * f[0];
        for (s, f) in sum.iter_mut().zip(f) {
            *s += f;
        }
    }
    for (_, t) in &k.torques {
        m[2] += t;
    }
    let ang = |i: usize| {
        if k.inertia_kgm2[i] > 0.0 {
            m[i] / k.inertia_kgm2[i]
        } else {
            0.0
        }
    };
    CaseBalance {
        cg_m: k.cg_m,
        weight_n: k.weight_n,
        lift_n: k.lift_n,
        attitude_deg: k.attitude_deg,
        points_m: points,
        leg_torques_nm: k.torques.clone(),
        load_factor: sum.map(|s| s / k.weight_n),
        angular_accel_rad_s2: [ang(0), ang(1), ang(2)],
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
    pub n_inertia_basis: String,
    pub lift_fraction: f64,
    pub k: f64,
    pub cases: Vec<GroundCase>,
    /// Application points and moment about the CG of each case, in the order of `cases`.
    pub balance: Vec<CaseBalance>,
    /// Part 23 tie-down hinge moments of 23.415(c).
    pub tie_down: Vec<TieDownLoad>,
    /// Tie-down point loads in a 65 knot wind, 23.415(c) and 25.519(c), when `gear.tie_down` is given.
    pub tie_points: Option<crate::tiedown::TieDownResult>,
    /// The complete ground conditions carried into the wing and fuselage; `None` without a wing.
    pub airframe: Option<crate::ground_airframe::AirframeLoads>,
    /// Spin-up, rough-ground, wheel-distribution and overhung-mass results.
    pub dynamics: DynamicsResults,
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
    let mlw = c.aircraft.max_landing_mass_kg;
    if let Some(m) = mlw {
        check_design_landing_mass(c, full, m, &mut issues);
    }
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
        // 23.473(a): the landing conditions of 23.479-23.483 are at the design landing weight, the rest
        // at the design maximum weight.
        let w = cond.mass_kg * G0;
        let m_land = mlw.map_or(cond.mass_kg, |m| cond.mass_kg.min(m));
        let w_land = m_land * G0;
        let v_fps = descent_velocity_fps(w_land / wing_area / PA_PER_PSF);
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
        let k = k_factor(m_land * LB_PER_KG);
        header.get_or_insert((w, v, n, basis, k));
        let ctx = Ctx {
            c,
            gear,
            lay: &lay,
            cg_m: cond.cg_m,
            w,
            vr: vr_share,
            vf: vf_share,
        };
        let inertia = inertia(c, cond);
        let mut add = |s: Special, w: f64, lift_n: f64| {
            let mut k = Computed::new(s.case, &cond.name, cond.cg_m, w, lift_n);
            (k.points, k.torques, k.inertia_kgm2) = (s.points, s.torques, inertia);
            all.push(k)
        };
        let (landing, obstruction) = landing_cases(&ctx, cond, w_land, n, n_gr, k, &mut issues);
        let side = side_cases(&ctx);
        let braking = crate::ground23::braked_roll(&ctx, &mut issues);
        let side_and_braking: Vec<GroundCase> = side
            .iter()
            .chain(braking.iter().map(|s| &s.case))
            .cloned()
            .collect();
        let dual = crate::ground23::multiple_wheels(gear, &landing, &side_and_braking);
        for case in dual {
            let landing_case =
                !case.clause.starts_with("23.485") && !case.clause.starts_with("23.493");
            if landing_case {
                add(case.into(), w_land, lift * w_land);
            } else {
                add(case.into(), w, 0.0);
            }
        }
        for case in landing.into_iter().chain(obstruction) {
            add(case.into(), w_land, lift * w_land);
        }
        for case in side {
            add(case.into(), w, 0.0);
        }
        for s in braking {
            add(s, w, 0.0);
        }
        for case in nose_wheel(&ctx) {
            add(case.into(), w, 0.0);
        }
        for s in crate::ground23::handling(&ctx, &mut issues) {
            add(s, w, 0.0);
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
    let tie_down = crate::ground23::tie_down(c, &mut issues);
    if gear.legs.iter().any(|l| l.axle_height_m.is_none()) {
        issues.push(issue(
            Severity::Warning,
            "gear.legs",
            "axle_height_m not given on every leg: the loads that act at the axle are taken at the ground contact point",
            "Give each leg's axle height above the ground contact point.",
        ));
    }
    let mut dynamics = DynamicsResults::default();
    let mut dynamics_assumptions = Vec::new();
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
    if gear
        .dynamics
        .as_ref()
        .is_some_and(|d| d.taxi_load_factor.is_some() || !d.runway_profile_m.is_empty())
    {
        issues.push(issue(
            Severity::Warning,
            "gear.dynamics",
            "the taxi load factor and runway profile are not used: Part 23 has no rough-ground clause (25.491 is Part 25)",
            "Use a drop-test or design load factor that covers taxiing, 23.473(g).",
        ));
    }
    let points = GearPoints {
        gear,
        axle_clauses: &[
            "23.479",
            "23.481",
            "23.483",
            "23.497(a)",
            "23.499(a)",
            "23.499(b)",
        ],
    };
    let airframe = crate::ground_airframe::compute(c, &all, &points);
    if let Some(a) = &airframe {
        issues.extend(a.issues.iter().cloned());
    }
    let tie_points = crate::tiedown::compute(c, "23.415(c)", &mut issues);
    let (cases, balance) = envelope(all, &points);
    crate::gear_dyn::prune_spin_up(&cases, &mut dynamics);
    dedup_issues(&mut issues);
    let mut assumptions = vec![
        "Every loading condition of the mass items is run (23.321(b)(2), 23.473(a)); the full-load set of each case is listed, and other conditions where they raise a leg load. The header values are those of the full load.".to_string(),
        match mlw {
            Some(m) => format!("Design landing weight is aircraft.max_landing_mass_kg ({m:.0} kg), or the condition mass when lighter, for 23.479-23.483; everything else is at the condition mass (23.473(a))."),
            None => "Design landing weight is the condition mass (aircraft.max_landing_mass_kg is not given; the highest is conservative against 23.473(b)).".to_string(),
        },
        "Wing lift 2/3 W at the CG in the landing conditions, so the ground reaction factor is n - 2/3 with a floor of 2.0 (23.473(e), (g)).".to_string(),
        format!("Inertia load factor floor 2.67 (23.473(g)); the energy estimate assumes shock absorber efficiency {ASSUMED_EFFICIENCY}."),
        "Each case is balanced by inertia (23.471): load factor = external loads over weight, angular acceleration = moment about the CG over the inertia of that condition (products of inertia neglected).".to_string(),
        "Appendix C: the inclined reactions of the nose wheel level landing are shared by the arms a', b' measured normal to them; axle loads act at the axle where axle_height_m is given.".to_string(),
        "23.511(a): pivoting forces split as for 25.503 (the rule prints only n = 1 and friction 0.8).".to_string(),
        "23.509(c): the wheel reaction equals the applied horizontal load up to that wheel's vertical reaction; airplane inertia takes the rest.".to_string(),
        "Conditions on one wheel or point (23.497, 23.499, the tail bumper) list only that load: the reactions of the other wheels are not prescribed, so the balance is of the listed loads alone.".to_string(),
        "Loads are limit loads; the 23.505 skiplane force takes a factor of safety of 1.".to_string(),
    ];
    assumptions.extend(dynamics_assumptions);
    Ok(GroundLoads {
        weight_n: w,
        descent_velocity_ms: v,
        n_inertia: n,
        n_inertia_basis: basis.into(),
        lift_fraction: lift,
        k,
        cases,
        balance,
        tie_down,
        tie_points,
        airframe,
        dynamics,
        assumptions,
        issues,
    })
}

/// 23.473(b), (c): the lowest design landing weight a small reduction may use.
fn check_design_landing_mass(c: &Contract, full: &Condition, mlw: f64, issues: &mut Vec<Issue>) {
    let fuel: f64 = full
        .items
        .iter()
        .filter(|(i, _)| c.mass.items[*i].group == crate::contract::MassGroup::Fuel)
        .map(|(_, mass_kg)| mass_kg)
        .sum();
    let mtow = c.aircraft.mtow_kg;
    let lowest = (0.95 * mtow).min(mtow - 0.25 * fuel);
    if mlw < lowest * (1.0 - 1e-9) {
        issues.push(issue(
            Severity::Warning,
            "aircraft.max_landing_mass_kg",
            format!(
                "design landing mass {mlw:.0} kg is below {lowest:.0} kg, the lowest of 23.473(b) (95 % of the maximum, or the maximum less 25 % of the fuel)"
            ),
            "Only a multiengine airplane meeting 23.473(c) (one-engine climb and fuel jettisoning) may go lower; confirm it or raise the landing mass.",
        ));
    }
}

fn leg(name: &str, v: f64, d: f64, s: f64) -> LegLoad {
    LegLoad {
        leg: name.into(),
        vertical_n: v,
        drag_n: d,
        side_n: s,
    }
}

/// Arms of Appendix C for the inclined reactions of a nose wheel airplane: the distances `a'` (nose)
/// and `b'` (main) from the CG to the reaction lines, inclined aft by `drag / vertical = slope`.
fn inclined_arms(nose: [f64; 3], main: [f64; 3], cg: [f64; 3], slope: f64) -> (f64, f64) {
    let (ux, uz) = {
        let h = (1.0 + slope * slope).sqrt();
        (slope / h, 1.0 / h)
    };
    // Pitching moment (positive nose up) per unit reaction at each point.
    let moment = |p: [f64; 3]| (p[2] - cg[2]) * ux - (p[0] - cg[0]) * uz;
    (moment(nose).max(0.0), (-moment(main)).max(0.0))
}

/// The landing conditions of 23.479-23.483 (and, second, the tail wheel obstruction of 23.497(a)) at
/// the design landing weight `w`.
fn landing_cases(
    x: &Ctx,
    cond: &Condition,
    w: f64,
    n: f64,
    n_gr: f64,
    k: f64,
    issues: &mut Vec<Issue>,
) -> (Vec<GroundCase>, Option<GroundCase>) {
    let lay = x.lay;
    let mains = &lay.mains;
    let nm = mains.len() as f64;
    let f = lay.aux;
    let mains_with = |vert: f64, drag: f64| -> Vec<LegLoad> {
        mains
            .iter()
            .map(|l| leg(&l.name, vert / nm, drag / nm, 0.0))
            .collect()
    };
    let case = |label: &str, clause: &str, legs: Vec<LegLoad>| GroundCase {
        label: label.into(),
        clause: clause.into(),
        legs,
    };
    let mut cases = Vec::new();
    let mut obstruction = None;
    if lay.tricycle {
        cases.push(case(
            "level landing, nose wheel just clear",
            "23.479(a)(2)(ii), App. C",
            mains_with(n_gr * w, k * n * w),
        ));
        // Inclined reactions: D / V = K n / (n - L) on every wheel, shared by the arms a', b'.
        let at_axle = |l: &GearLeg| {
            let p = l.position_m;
            [p[0], p[1], p[2] + l.axle_height_m.unwrap_or(0.0)]
        };
        let mut main_pt = [0.0; 3];
        for l in mains {
            for (m, p) in main_pt.iter_mut().zip(at_axle(l)) {
                *m += p / nm;
            }
        }
        let (a, b) = inclined_arms(at_axle(f), main_pt, cond.cg_m, k * n / n_gr);
        if a <= 0.0 || b <= 0.0 {
            issues.push(issue(
                Severity::Warning,
                "gear.legs",
                "an inclined level-landing reaction passes on the wrong side of the CG, so one wheel takes no load (Appendix C)",
                "Check the gear positions and the CG height.",
            ));
        }
        let main_share = if a + b > 0.0 { a / (a + b) } else { x.vr };
        let mut legs = mains_with(n_gr * w * main_share, k * n * w * main_share);
        let ns = 1.0 - main_share;
        legs.push(leg(&f.name, n_gr * w * ns, k * n * w * ns, 0.0));
        cases.push(case(
            "level landing, inclined reactions",
            "23.479(a)(2)(i), App. C",
            legs,
        ));
        cases.push(case(
            "tail-down landing",
            "23.481(a)(2), (b), App. C",
            mains_with(n_gr * w, 0.0),
        ));
    } else {
        cases.push(case(
            "level landing",
            "23.479(a)(1), App. C",
            mains_with(n_gr * w, k * n * w),
        ));
        let mut legs = mains_with(n_gr * w * x.vr, 0.0);
        let tail = n_gr * w * x.vf;
        legs.push(leg(&f.name, tail, 0.0, 0.0));
        cases.push(case(
            "tail-down landing",
            "23.481(a)(1), App. C",
            legs.clone(),
        ));
        // 23.497(a): that reaction acting up and aft through the axle at 45 degrees.
        if let Some(t) = legs.last_mut() {
            t.vertical_n = tail * std::f64::consts::FRAC_1_SQRT_2;
            t.drag_n = tail * std::f64::consts::FRAC_1_SQRT_2;
        }
        obstruction = Some(case("tail wheel obstruction", "23.497(a)", legs));
    }
    // 23.483 one-wheel: the reactions of that side in the level landing.
    if mains.len() >= 2 {
        let one = cases[0].legs[0].clone();
        cases.push(case("one-wheel landing", "23.483", vec![one]));
    }
    (cases, obstruction)
}

/// 23.485 side load at the condition weight: 1.33 vertical, 0.5 W inboard on one main and 0.33 W
/// outboard on the other, at the ground contact point, in both directions.
fn side_cases(x: &Ctx) -> Vec<GroundCase> {
    let mains = &x.lay.mains;
    let nm = mains.len() as f64;
    let w = x.w;
    if mains.len() < 2 {
        return Vec::new();
    }
    [("side load", 0), ("side load, opposite direction", 1)]
        .into_iter()
        .map(|(label, inboard)| GroundCase {
            label: label.into(),
            clause: "23.485".into(),
            legs: mains
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    // Inboard is toward the centreline: the right leg (y > 0) is pushed to -y.
                    let toward = if l.position_m[1] > 0.0 { -1.0 } else { 1.0 };
                    let side = if i == inboard {
                        toward * 0.5 * w
                    } else {
                        -toward * 0.33 * w
                    };
                    leg(&l.name, 1.33 * w / nm, 0.0, side)
                })
                .collect(),
        })
        .collect()
}

/// 23.499(a)-(c) nose wheel supplementary loads: vertical 2.25 x the static load on the wheel.
fn nose_wheel(x: &Ctx) -> Vec<GroundCase> {
    if !x.lay.tricycle {
        return Vec::new();
    }
    let f = x.lay.aux;
    let v = 2.25 * x.w * x.vf;
    [
        ("nose wheel aft load", "23.499(a)", 0.8, 0.0),
        ("nose wheel forward load", "23.499(b)", -0.4, 0.0),
        ("nose wheel side load", "23.499(c)", 0.0, 0.7),
        (
            "nose wheel side load, opposite direction",
            "23.499(c)",
            0.0,
            -0.7,
        ),
    ]
    .into_iter()
    .map(|(label, clause, drag, side)| GroundCase {
        label: label.into(),
        clause: clause.into(),
        legs: vec![leg(&f.name, v, drag * v, side * v)],
    })
    .collect()
}

fn dynamics_json(d: &DynamicsResults) -> serde_json::Value {
    use serde_json::json;
    json!({
        "speeds": d.speeds.as_ref().map(|s| json!({
            "vs0_eas_ms": s.vs0_eas_ms, "vl1_ms": s.vl1_ms, "vl2_ms": s.vl2_ms,
            "vl2_altitude_m": s.vl2_altitude_m, "tailwind_added_ms": s.tailwind_added_ms,
            "level_contact_ms": s.level_ms, "tail_down_contact_ms": s.tail_down_ms})),
        "spin_up": d.spin_up.iter().map(|r| json!({
            "case": r.case, "condition": r.condition, "leg": r.leg, "wheels": r.wheels,
            "vertical_max_n": r.vertical_max_n, "contact_speed_ms": r.contact_speed_ms,
            "time_s": r.time_s, "vertical_spin_up_n": r.vertical_spin_up_n,
            "drag_appendix_d_n": r.drag_appendix_d_n, "drag_design_n": r.drag_design_n,
            "friction_limited": r.capped})).collect::<Vec<_>>(),
        "rough_ground": d.roll.iter().map(|r| json!({
            "condition": r.condition, "leg": r.leg, "speed_ms": r.speed_ms, "static_n": r.static_n,
            "peak_n": r.peak_n, "static_stroke_m": r.static_stroke_m,
            "peak_stroke_m": r.peak_stroke_m, "over_stroke": r.over_stroke,
            "liftoff": r.liftoff})).collect::<Vec<_>>(),
        "wheel_loads": d.wheel_loads.iter().map(|w| json!({
            "case": w.case, "leg": w.leg, "unit_vertical_n": w.unit_vertical_n,
            "heavy_wheel_n": w.heavy_wheel_n, "light_wheel_n": w.light_wheel_n,
            "heavy_drag_n": w.heavy_drag_n, "heavy_side_n": w.heavy_side_n})).collect::<Vec<_>>(),
        "overhung": d.overhung.iter().map(|o| json!({
            "name": o.name, "clause": o.clause, "ground_factor": o.ground_factor,
            "amplification": o.amplification, "load_factor": o.load_factor,
            "vertical_n": o.vertical_n})).collect::<Vec<_>>(),
        "deflated_wheel_loads": d.deflated_wheel_loads.iter().map(|w| json!({
            "case": w.case, "leg": w.leg, "deflated": w.deflated,
            "unit_vertical_n": w.unit_vertical_n, "inflated_wheel_n": w.inflated_wheel_n,
            "deflated_wheel_n": w.deflated_wheel_n})).collect::<Vec<_>>(),
        "dynamic_landing": d.drop.rows.iter().map(|r| json!({
            "condition": r.condition, "touchdown": r.touchdown, "sink_ms": r.sink_ms,
            "weight_n": r.weight_n, "leg": r.leg, "peak_n": r.peak_n, "time_s": r.time_s,
            "stroke_m": r.stroke_m, "tire_deflection_m": r.tire_deflection_m, "n_cg": r.n_cg,
            "over_stroke": r.over_stroke})).collect::<Vec<_>>(),
        "structural_modes": d.drop.modes.iter().map(|m| json!({
            "name": m.name, "frequency_hz": m.frequency_hz, "amplification": m.amplification,
            "load": m.load})).collect::<Vec<_>>(),
    })
}

pub fn to_json(g: &GroundLoads) -> String {
    use serde_json::json;
    let v = json!({
        "weight_n": g.weight_n, "descent_velocity_ms": g.descent_velocity_ms,
        "n_inertia": g.n_inertia, "n_inertia_basis": g.n_inertia_basis,
        "lift_fraction": g.lift_fraction, "k": g.k,
        "dynamics": dynamics_json(&g.dynamics),
        "assumptions": g.assumptions,
        "tie_down": g.tie_down.iter().map(|t| json!({
            "surface": t.surface, "position": t.position, "k": t.k, "clause": t.clause,
            "hinge_moment_nm": t.hinge_moment_nm, "system_moment_nm": t.system_moment_nm,
            "pieces": t.pieces})).collect::<Vec<_>>(),
        "issues": g.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "tie_down_points": g.tie_points.as_ref().map(|t| t.to_json()),
        "airframe": g.airframe.as_ref().map(|a| a.to_json()),
        "cases": g.cases.iter().zip(&g.balance).map(|(k, b)| json!({
            "label": k.label, "clause": k.clause,
            "cg_m": b.cg_m, "weight_n": b.weight_n, "lift_n": b.lift_n,
            "moment_about_cg_nm": b.moment_nm, "points_m": b.points_m,
            "attitude_deg": b.attitude_deg,
            "leg_torques_nm": b.leg_torques_nm, "load_factor": b.load_factor,
            "angular_accel_rad_s2": b.angular_accel_rad_s2,
            "legs": k.legs.iter().map(|l| json!({"leg": l.leg, "vertical_n": l.vertical_n, "drag_n": l.drag_n, "side_n": l.side_n})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    GroundCase { label, clause }
    TieDownLoad { position, clause }
    GroundLoads { cases, tie_down, tie_points, airframe, n_inertia_basis, assumptions, issues }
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
