//! Fuselage loads: shear, bending and torsion by station, with a per-component breakdown.
//!
//! Four sets of loads, each reported with the clause it comes from:
//!
//! 1. **Symmetric flight (vertical shear and bending)**, one case per governing wing-load case
//!    (14 CFR 23.321 and 25.321 through the V-n points). The fuselage free body carries the wing
//!    root reaction (force and pitching moment, both sides), the horizontal-tail balancing load
//!    and the inertia of every mass item the wing does not carry, at `n g`. Items are point
//!    masses at their positions: the diagram is stepped, and it is only as good as the item
//!    list (split a structure mass into frames to smooth it). The residual of the free body is
//!    reported as a closure check.
//! 2. **Pressure, 14 CFR 23.365(d)**: axial force and hoop line load from the maximum relief valve
//!    setting times 1.33, other loads omitted. Read from printed page 222. The combinations of
//!    23.365(a)-(c), (e) are in [`crate::cabin`].
//! 3. **Emergency landing, 14 CFR 23.561(b)** (printed page 238): ultimate static inertia loads on
//!    the occupants (3.0 g up, 9.0 g forward, 1.5 g sideways; 4.5 g up for aerobatic) and on items of mass
//!    in the cabin that could injure an occupant (3.0 up, 18.0 forward, 4.5 sideways), with the resulting
//!    forward axial force along the fuselage. The cabin items are chosen by mass group; confirm the list.
//! 4. **Vertical tail (lateral shear, yaw bending and torsion)**: for each vertical-tail case of
//!    `alder tail` (23.441/23.443), the free-body loads of the airplane treated as a rigid body that
//!    is accelerated in sway, yaw and roll by the tail load (point masses, no aerodynamic damping).
//!
//! Axes: x aft, y right, z up. Bending is `M(x) = sum over loads forward of x of F (x - x_i)` (plus any
//! applied couple), positive when upward loads forward of the station act at a lever arm. Shear is
//! the sum of the forward loads (up positive). Torsion is the moment of the forward loads about the
//! x axis through the CG height.

use crate::contract::{
    Category, CertBasis, Contract, Issue, MassGroup, PropulsorKind, Severity, SurfaceKind,
};
use crate::loading::{conditions, Condition};
use crate::tail::{x_ac_horizontal, x_ac_vertical, TailLoads};
use crate::units::G0;
use crate::wing::WingLoads;
use std::f64::consts::PI;

#[derive(Clone, Debug, PartialEq)]
pub struct Load {
    pub name: String,
    /// "mass", "wing", "tail", "tail-vertical", ...
    pub kind: &'static str,
    pub x_m: f64,
    /// Force on the fuselage, N (up positive for vertical sets, +y for lateral).
    pub force_n: f64,
    /// Applied couple about the y axis (vertical set), N m, nose-up positive.
    pub couple_nm: f64,
    /// Moment about the x axis of this load (lateral set), N m.
    pub roll_nm: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub x_m: f64,
    pub shear_n: f64,
    pub bending_nm: f64,
    pub torsion_nm: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Contribution {
    pub name: String,
    pub kind: &'static str,
    pub shear_n: f64,
    pub bending_nm: f64,
    pub torsion_nm: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FuselageCase {
    pub label: String,
    pub condition: String,
    pub clause: String,
    /// "vertical" or "lateral".
    pub plane: &'static str,
    pub n: f64,
    pub sections: Vec<Section>,
    /// The free-body loads the sections are built from (used by the FEA export).
    pub loads: Vec<Load>,
    /// Largest |shear| and |bending| over the stations (limit), with the x position.
    pub max_shear_n: f64,
    pub max_shear_x_m: f64,
    pub max_bending_nm: f64,
    pub max_bending_x_m: f64,
    pub max_torsion_nm: f64,
    /// Contribution of each load to the section at the largest bending.
    pub components: Vec<Contribution>,
    /// Sum of forces and of moments of the free body, as a fraction of the reference load; ~0.
    pub closure_force: f64,
    pub closure_moment: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PressureStation {
    pub x_m: f64,
    pub area_m2: f64,
    pub radius_m: f64,
    /// Axial force over the section (N) and hoop line load (N/m) at 1.33 times the relief setting.
    pub axial_n: f64,
    pub hoop_n_per_m: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrashItem {
    pub name: String,
    pub group: String,
    pub mass_kg: f64,
    pub clause: String,
    pub up_n: f64,
    pub forward_n: f64,
    pub side_n: f64,
    /// Downward and rearward inertia loads (14 CFR 25.561(b)(3); downward for Part 23 only with the
    /// 23.807(d)(4) exits of 23.561(b)(2)(iv)).
    pub down_n: f64,
    pub rear_n: f64,
    /// Factor on these loads for the local attachments (1.33 for frequently removed items, 25.561(c)(2)).
    pub attachment_factor: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FuselageLoads {
    pub x_nose_m: f64,
    pub x_tail_m: f64,
    pub ultimate_factor: f64,
    pub cases: Vec<FuselageCase>,
    pub pressure_delta_p_pa: Option<f64>,
    /// Factor on the relief setting and the clause it comes from (23.365(d) or 25.365(d)).
    pub pressure_factor: f64,
    pub pressure_clause: String,
    /// Maximum sudden-release opening Ho in m2 (25.365(e)(2)), Part 25 only.
    pub decompression_opening_m2: Option<f64>,
    pub pressure: Vec<PressureStation>,
    pub crash_items: Vec<CrashItem>,
    /// Pressure combinations and airplane-level emergency-landing cases.
    pub cabin: crate::cabin::CabinLoads,
    /// Ultimate forward emergency-landing axial force at each station, N (compression).
    pub crash_axial: Vec<(f64, f64)>,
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

const NSTA: usize = 120;

/// Sections at the evenly spaced stations and just past every load, so extremes are exact.
fn sections(loads: &[Load], x0: f64, x1: f64) -> Vec<Section> {
    let mut xs: Vec<f64> = (0..=NSTA)
        .map(|k| x0 + (x1 - x0) * k as f64 / NSTA as f64)
        .collect();
    for l in loads {
        if l.x_m > x0 && l.x_m < x1 {
            xs.push(l.x_m - 1e-9);
            xs.push(l.x_m + 1e-9);
        }
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    xs.into_iter().map(|x| section_at(loads, x)).collect()
}

pub(crate) fn section_at(loads: &[Load], x: f64) -> Section {
    let (mut v, mut m, mut t) = (0.0, 0.0, 0.0);
    for l in loads.iter().filter(|l| l.x_m < x) {
        v += l.force_n;
        m += l.force_n * (x - l.x_m) + l.couple_nm;
        t += l.roll_nm;
    }
    Section {
        x_m: x,
        shear_n: v,
        bending_nm: m,
        torsion_nm: t,
    }
}

fn contribution(l: &Load, x: f64) -> Contribution {
    let fwd = l.x_m < x;
    Contribution {
        name: l.name.clone(),
        kind: l.kind,
        shear_n: if fwd { l.force_n } else { 0.0 },
        bending_nm: if fwd {
            l.force_n * (x - l.x_m) + l.couple_nm
        } else {
            0.0
        },
        torsion_nm: if fwd { l.roll_nm } else { 0.0 },
    }
}

#[allow(clippy::too_many_arguments)]
fn make_case(
    label: String,
    condition: String,
    clause: String,
    plane: &'static str,
    n: f64,
    loads: &[Load],
    x0: f64,
    x1: f64,
    reference_n: f64,
) -> FuselageCase {
    let secs = sections(loads, x0, x1);
    let (mut vs, mut xv) = (0.0f64, x0);
    let (mut ms, mut xm) = (0.0f64, x0);
    let mut ts = 0.0f64;
    for s in &secs {
        if s.shear_n.abs() > vs.abs() {
            vs = s.shear_n;
            xv = s.x_m;
        }
        if s.bending_nm.abs() > ms.abs() {
            ms = s.bending_nm;
            xm = s.x_m;
        }
        if s.torsion_nm.abs() > ts.abs() {
            ts = s.torsion_nm;
        }
    }
    let mut components: Vec<Contribution> = loads.iter().map(|l| contribution(l, xm)).collect();
    merge_by_name(&mut components);
    components.retain(|c| c.shear_n != 0.0 || c.bending_nm != 0.0 || c.torsion_nm != 0.0);
    components.sort_by(|a, b| b.bending_nm.abs().partial_cmp(&a.bending_nm.abs()).unwrap());
    // Closure: everything, taken about the aft end.
    let sum_f: f64 = loads.iter().map(|l| l.force_n).sum();
    let end = section_at(loads, x1 + 1.0);
    let m_ref = reference_n.abs() * (x1 - x0).max(1e-9);
    FuselageCase {
        label,
        condition,
        clause,
        plane,
        n,
        sections: secs,
        loads: loads.to_vec(),
        max_shear_n: vs,
        max_shear_x_m: xv,
        max_bending_nm: ms,
        max_bending_x_m: xm,
        max_torsion_nm: ts,
        components,
        closure_force: sum_f / reference_n.abs().max(1e-9),
        closure_moment: (end.bending_nm - sum_f * 1.0) / m_ref,
    }
}

/// Free bodies of the horizontal-tail cases that carry a manoeuvre or gust increment: the
/// increment pitches the airplane (`q' = -dL arm / Iyy`), and that pitching inertia reacts it.
#[allow(clippy::too_many_arguments)]
fn pitching_cases(
    c: &Contract,
    tail: &TailLoads,
    ht: &crate::contract::Surface,
    conds: &[Condition],
    wing_x_root: f64,
    x_nose: f64,
    x_tail: f64,
    cases: &mut Vec<FuselageCase>,
) {
    let x_t = x_ac_horizontal(ht).0;
    for tc in &tail.cases {
        if tc.surface != ht.name
            || tc.increment_n == 0.0
            || tc.clause.contains("25.427")
            || tc.is_fin_side_load()
        {
            continue;
        }
        let Some(cond) = conds.iter().find(|k| k.name == tc.condition) else {
            continue;
        };
        let (point, own) = cond.items.iter().fold((0.0, 0.0), |(p, o), &(i, m)| {
            let it = &c.mass.items[i];
            let dx = it.position_m[0] - cond.cg_m[0];
            (
                p + m * dx * dx,
                o + it.inertia_kgm2.map_or(0.0, |v| v[1]) * cond.fraction(c, i),
            )
        });
        let iyy = c
            .longitudinal
            .as_ref()
            .and_then(|l| l.iyy_kgm2)
            .unwrap_or_else(|| crate::tail::inertias(c, cond).0);
        if iyy <= 0.0 || point <= 0.0 {
            continue;
        }
        // Upward acceleration per metre aft of the CG.
        let alpha = tc.increment_n * (x_t - cond.cg_m[0]) / iyy;
        let mut loads = Vec::new();
        for &(i, m) in &cond.items {
            if is_wing_carried(c, i) {
                continue;
            }
            let it = &c.mass.items[i];
            let dx = it.position_m[0] - cond.cg_m[0];
            loads.push(Load {
                name: it.name.clone(),
                kind: "mass",
                x_m: it.position_m[0],
                force_n: -m * (tc.n * G0 + alpha * dx),
                couple_nm: 0.0,
                roll_nm: 0.0,
            });
        }
        // Inertia not carried by the point masses (own inertia, a given Iyy): a couple at the CG.
        let rest = iyy - point;
        if rest.abs() > 1e-6 * iyy || own > 0.0 {
            loads.push(Load {
                name: "distributed pitching inertia".into(),
                kind: "mass",
                x_m: cond.cg_m[0],
                force_n: 0.0,
                couple_nm: alpha * rest,
                roll_nm: 0.0,
            });
        }
        loads.push(Load {
            name: format!("{} load", ht.name),
            kind: "tail",
            x_m: x_t,
            force_n: tc.total_n,
            couple_nm: 0.0,
            roll_nm: 0.0,
        });
        // The wing root closes the free body in force and moment.
        let force = -loads.iter().map(|l| l.force_n).sum::<f64>();
        let moment: f64 = loads
            .iter()
            .map(|l| l.force_n * (x_tail - l.x_m) + l.couple_nm)
            .sum::<f64>()
            + force * (x_tail - wing_x_root);
        loads.push(Load {
            name: "wing root reaction".into(),
            kind: "wing",
            x_m: wing_x_root,
            force_n: force,
            couple_nm: -moment,
            roll_nm: 0.0,
        });
        let clause = if c.aircraft.cert_basis.is_part25() {
            format!("25.331, {}", tc.clause)
        } else {
            format!("23.331(b), {}", tc.clause)
        };
        cases.push(make_case(
            format!("{} {} (pitching inertia)", ht.name, tc.label),
            tc.condition.clone(),
            clause,
            "vertical",
            tc.n,
            &loads,
            x_nose,
            x_tail,
            (tc.n.abs().max(1.0) * cond.mass_kg * G0).abs(),
        ));
    }
}

/// Point masses an item with a lengthwise range is split into.
const SEGMENTS: usize = 20;

/// The contract and conditions with every lengthwise item replaced by [`SEGMENTS`] point masses of
/// the same name. Totals and centres of gravity are unchanged.
fn expand_lengthwise(c: &Contract, conds: &[Condition]) -> (Contract, Vec<Condition>) {
    let mut out = c.clone();
    out.mass.items.clear();
    // For each original item: (new index, share of its mass).
    let mut map: Vec<Vec<(usize, f64)>> = Vec::new();
    for it in &c.mass.items {
        let parts = match &it.lengthwise {
            Some(l) => crate::massprops::segments(l, it.position_m[0], SEGMENTS),
            None => vec![(1.0, it.position_m[0])],
        };
        let mut row = Vec::new();
        for (share, x) in parts {
            let mut p = it.clone();
            p.lengthwise = None;
            // The segments themselves carry the item's inertia about its own CG.
            p.inertia_kgm2 = None;
            p.mass_kg = it.mass_kg * share;
            p.position_m[0] = x;
            row.push((out.mass.items.len(), share));
            out.mass.items.push(p);
        }
        map.push(row);
    }
    let conds = conds
        .iter()
        .map(|k| {
            let mut k2 = k.clone();
            k2.items = k
                .items
                .iter()
                .flat_map(|&(i, m)| map[i].iter().map(move |&(j, s)| (j, m * s)))
                .collect();
            k2
        })
        .collect();
    (out, conds)
}

/// One component per load name: the segments of a lengthwise item add up.
fn merge_by_name(v: &mut Vec<Contribution>) {
    let mut out: Vec<Contribution> = Vec::new();
    for c in v.drain(..) {
        match out
            .iter_mut()
            .find(|o| o.name == c.name && o.kind == c.kind)
        {
            Some(o) => {
                o.shear_n += c.shear_n;
                o.bending_nm += c.bending_nm;
                o.torsion_nm += c.torsion_nm;
            }
            None => out.push(c),
        }
    }
    *v = out;
}

/// Items the wing carries, as in `wing::compute`: a `spanwise` entry on the wing, or an
/// off-centre point mass inside the semi-span (an engine, a pod, a tip tank).
pub(crate) fn is_wing_carried(c: &Contract, i: usize) -> bool {
    let it = &c.mass.items[i];
    let semi = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .map_or(0.0, |s| 0.5 * s.span_m);
    match &it.spanwise {
        Some(sp) => c
            .surfaces
            .iter()
            .any(|s| s.name == sp.surface && s.kind == SurfaceKind::Wing),
        None => it.position_m[1].abs() > 1e-9 && it.position_m[1].abs() <= semi,
    }
}

/// Solve the free-body accelerations (sway, yaw, roll) for a lateral force at `at` (relative to the CG),
/// and return the inertia loads of each item, as (index, Fy, Fz, x).
fn lateral_inertia(
    c: &Contract,
    cond: &Condition,
    fy: f64,
    at: [f64; 3],
) -> Vec<(usize, f64, f64, f64)> {
    let (mut mt, mut izz, mut ixx, mut pxz) = (0.0, 0.0, 0.0, 0.0);
    for &(i, m) in &cond.items {
        let it = &c.mass.items[i];
        let d = [
            it.position_m[0] - cond.cg_m[0],
            it.position_m[1] - cond.cg_m[1],
            it.position_m[2] - cond.cg_m[2],
        ];
        mt += m;
        izz += m * (d[0] * d[0] + d[1] * d[1]);
        ixx += m * (d[1] * d[1] + d[2] * d[2]);
        pxz += m * d[0] * d[2];
    }
    let ay0 = fy / mt;
    // [izz -pxz; -pxz ixx] [psi; phi] = [fy*dx_t; -fy*dz_t]
    let (r1, r2) = (fy * at[0], -fy * at[2]);
    let det = izz * ixx - pxz * pxz;
    let (psi, phi) = if det.abs() > 1e-12 {
        ((r1 * ixx + pxz * r2) / det, (izz * r2 + pxz * r1) / det)
    } else {
        (0.0, 0.0)
    };
    cond.items
        .iter()
        .map(|&(i, m)| {
            let it = &c.mass.items[i];
            let d = [
                it.position_m[0] - cond.cg_m[0],
                it.position_m[1] - cond.cg_m[1],
                it.position_m[2] - cond.cg_m[2],
            ];
            let ay = ay0 + psi * d[0] - phi * d[2];
            let az = phi * d[1];
            let ax = -psi * d[1];
            (i, -m * ay, -m * az, -m * ax)
        })
        .collect()
}

pub fn compute(
    c: &Contract,
    wing: &WingLoads,
    tail: Option<&TailLoads>,
) -> Result<FuselageLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, wing, tail))
}

fn compute_rules(
    c: &Contract,
    wing: &WingLoads,
    tail: Option<&TailLoads>,
) -> Result<FuselageLoads, Vec<Issue>> {
    let Some(fus) = &c.fuselage else {
        return Err(vec![issue(
            Severity::Error,
            "fuselage",
            "missing",
            "Add [fuselage] with length_m, max_width_m, max_height_m and pressurised.",
        )]);
    };
    let mut issues = Vec::new();
    let mut assumptions = vec![
        "Mass items are point masses at their positions; the shear diagram is stepped.".to_string(),
        "Rigid airframe, quasi-static, no pitch acceleration in the flight cases (as the wing loads).".to_string(),
    ];
    // Items spread along the fuselage act as a row of point masses, which smooths the diagrams.
    assumptions.push(match crate::wing::body_moment(c) {
        Some(_) => "The fuselage pitching moment of aero.body_cm0 and body_dcm_dcl acts in the flight cases as one couple at the wing root: how it is spread along the fuselage (local up and down air loads) is not known, so the fuselage shear and bending do not show that spread.".into(),
        None => crate::wing::body_moment_note(c),
    });
    let original = c;
    let (expanded, conds) = expand_lengthwise(c, &conditions(c));
    let c = &expanded;
    if original.mass.items.iter().any(|i| i.lengthwise.is_some()) {
        assumptions.push(format!("Items with a lengthwise range are split into {SEGMENTS} point masses with a linearly varying density whose centre of gravity is the item position."));
    }
    let (x_nose, x_tail) = if fus.stations.len() >= 2 {
        let lo = fus
            .stations
            .iter()
            .map(|s| s.x_m)
            .fold(f64::INFINITY, f64::min);
        let hi = fus
            .stations
            .iter()
            .map(|s| s.x_m)
            .fold(f64::NEG_INFINITY, f64::max);
        (lo, hi)
    } else {
        issues.push(issue(
            Severity::Warning,
            "fuselage.stations",
            "no stations; the fuselage is assumed to run from x = 0 to length_m (estimated)",
            "Give fuselage.stations so the x range and the section sizes are known.",
        ));
        (0.0, fus.length_m)
    };
    let (x_nose, x_tail) = {
        // Every load must lie inside the range, otherwise the diagram would not close.
        let mut lo = x_nose;
        let mut hi = x_tail;
        for it in &c.mass.items {
            lo = lo.min(it.position_m[0]);
            hi = hi.max(it.position_m[0]);
        }
        if lo < x_nose || hi > x_tail {
            issues.push(issue(
                Severity::Warning,
                "mass.items",
                "some mass items lie outside the fuselage stations; the x range was extended to include them",
                "Check item positions and the fuselage stations.",
            ));
        }
        (lo, hi)
    };
    let wing_x_root = wing.x_ea_m.first().copied().unwrap_or(0.0);
    let htail = c
        .surfaces
        .iter()
        .find(|s| matches!(s.kind, SurfaceKind::Htail | SurfaceKind::Canard));
    let mut cases = Vec::new();

    // 1. Symmetric flight.
    for wc in &wing.cases {
        let Some(cond) = conds.iter().find(|k| k.name == wc.condition) else {
            continue;
        };
        let mut loads: Vec<Load> = Vec::new();
        for &(i, m) in &cond.items {
            if is_wing_carried(c, i) {
                continue;
            }
            let it = &c.mass.items[i];
            loads.push(Load {
                name: it.name.clone(),
                kind: "mass",
                x_m: it.position_m[0],
                force_n: -wc.n * m * G0,
                couple_nm: 0.0,
                roll_nm: 0.0,
            });
        }
        loads.push(Load {
            name: "wing root reaction".into(),
            kind: "wing",
            x_m: wing_x_root,
            force_n: wc.root.shear_n + wc.root_left.shear_n,
            couple_nm: wc.root.my_nm + wc.root_left.my_nm,
            roll_nm: 0.0,
        });
        if let Some(t) = htail {
            if wc.tail_load_n != 0.0 {
                loads.push(Load {
                    name: format!("{} load", t.name),
                    kind: "tail",
                    x_m: x_ac_horizontal(t).0,
                    force_n: wc.tail_load_n,
                    couple_nm: 0.0,
                    roll_nm: 0.0,
                });
            }
        }
        if wc.fuselage_couple_nm != 0.0 {
            loads.push(Load {
                name: "thrust, drag and body moment".into(),
                kind: "thrust",
                x_m: wing_x_root,
                force_n: 0.0,
                couple_nm: wc.fuselage_couple_nm,
                roll_nm: 0.0,
            });
        }
        if wc.body_moment_nm != 0.0 {
            loads.push(Load {
                name: "fuselage aerodynamic pitching moment".into(),
                kind: "body",
                x_m: wing_x_root,
                force_n: 0.0,
                couple_nm: wc.body_moment_nm,
                roll_nm: 0.0,
            });
        }
        // At least the 1 g weight, so that a zero load factor case is not measured against nothing.
        let reference = (wc.n.abs().max(1.0) * cond.mass_kg * G0).max(1.0);
        let case = make_case(
            wc.label.clone(),
            wc.condition.clone(),
            wc.clause.clone(),
            "vertical",
            wc.n,
            &loads,
            x_nose,
            x_tail,
            reference,
        );
        if case.closure_force.abs() > 0.02 || case.closure_moment.abs() > 0.02 {
            issues.push(issue(
                Severity::Warning,
                &format!("fuselage.cases.{}", wc.label),
                format!(
                    "free body does not close ({:.1} % force, {:.1} % moment)",
                    100.0 * case.closure_force,
                    100.0 * case.closure_moment
                ),
                "Check item positions against the wing and tail positions; the loads are not balanced.",
            ));
        }
        cases.push(case);
    }

    // Incremental horizontal-tail loads (manoeuvres, gusts) reacted by the pitching inertia,
    // 23.331(b) and 25.331.
    if let (Some(tl), Some(ht)) = (tail, htail) {
        pitching_cases(c, tl, ht, &conds, wing_x_root, x_nose, x_tail, &mut cases);
        if cases
            .iter()
            .any(|k| k.label.ends_with("(pitching inertia)"))
        {
            assumptions.push("Pitching cases (23.331(b), 25.331): the tail load of the manoeuvre or gust increment case acts at the tail quarter MAC with every fuselage-carried mass at n g plus the pitching acceleration increment x arm / Iyy (linear in x); the wing root force and couple close the free body; the wing's own gust lift is in the symmetric gust cases, not superposed here; point masses only (an item's own pitch inertia, or [longitudinal] iyy_kgm2 above the point-mass sum, is carried by a couple at its station).".into());
        }
        // 23.427(a), 25.427: rolling moments of unsymmetrical horizontal-tail loads.
        let x_t = x_ac_horizontal(ht).0;
        for k in &tl.empennage {
            if k.rolling_moment_nm.abs() < 1.0 {
                continue;
            }
            let couple = |name: &str, x: f64, m: f64| Load {
                name: name.into(),
                kind: "tail",
                x_m: x,
                force_n: 0.0,
                couple_nm: 0.0,
                roll_nm: m,
            };
            let loads = [
                couple("unsymmetrical tail load", x_t, k.rolling_moment_nm),
                couple("wing roll inertia", wing_x_root, -k.rolling_moment_nm),
            ];
            cases.push(make_case(
                format!("{} {} (torsion)", ht.name, k.label),
                k.condition.clone(),
                k.clause.clone(),
                "lateral",
                1.0,
                &loads,
                x_nose,
                x_tail,
                k.rolling_moment_nm.abs(),
            ));
        }
    }

    // 4. Vertical tail (lateral) cases.
    if let (Some(t), Some(vt)) = (
        tail,
        c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail),
    ) {
        let xv = x_ac_vertical(vt).0;
        let l = vt.taper;
        let zv = vt.root_le_m[2] + vt.span_m / 3.0 * (1.0 + 2.0 * l) / (1.0 + l);
        for tc in t.cases.iter().filter(|k| k.surface == vt.name) {
            let Some(cond) = conds.iter().find(|k| k.name == tc.condition) else {
                continue;
            };
            let at = [xv - cond.cg_m[0], 0.0, zv - cond.cg_m[2]];
            let inertia = lateral_inertia(c, cond, tc.total_n, at);
            let mut loads = vec![Load {
                name: format!("{} load", vt.name),
                kind: "tail-vertical",
                x_m: xv,
                force_n: tc.total_n,
                couple_nm: 0.0,
                roll_nm: -(zv - cond.cg_m[2]) * tc.total_n,
            }];
            for (i, fy, fz, fx) in inertia {
                let it = &c.mass.items[i];
                // Wing-carried items load the fuselage at the wing root, not at their own position.
                let (x, y, z) = if is_wing_carried(c, i) {
                    (wing_x_root, 0.0, it.position_m[2])
                } else {
                    (it.position_m[0], it.position_m[1], it.position_m[2])
                };
                loads.push(Load {
                    name: it.name.clone(),
                    kind: "mass",
                    x_m: x,
                    force_n: fy,
                    // The fore-aft inertia of an off-axis mass yaws the airframe about its own y offset.
                    couple_nm: (it.position_m[1] - cond.cg_m[1]) * fx + fy * (x - it.position_m[0]),
                    roll_nm: (y - cond.cg_m[1]) * fz - (z - cond.cg_m[2]) * fy,
                });
            }
            let reference = tc.total_n.abs().max(1.0);
            let case = make_case(
                format!("{} {}", tc.surface, tc.label),
                tc.condition.clone(),
                tc.clause.clone(),
                "lateral",
                tc.n,
                &loads,
                x_nose,
                x_tail,
                reference,
            );
            cases.push(case);
        }
        assumptions.push(
            "Lateral cases: rigid body accelerated in sway, yaw and roll by the vertical-tail load, point masses, no aerodynamic damping or sideslip moments; the fuselage axis is taken at the CG height.".into(),
        );
    } else if c.aircraft.cert_basis.is_part25() {
        issues.push(issue(
            Severity::Warning,
            "aircraft.cert_basis",
            "no lateral fuselage cases: no vertical-tail loads (needs a vtail surface and a Part 23 or Part 25 basis)",
            "Add a surface of kind \"vtail\"; for Part 25 add [rudder] too, so the 25.351 yaw manoeuvre cases are included.",
        ));
    }

    // 2. Pressure, 23.365(d).
    let mut pressure = Vec::new();
    let mut dp_out = None;
    let mut factor = 1.33;
    let mut clause = "23.365(d)";
    let mut opening = None;
    if fus.pressurised {
        match (fus.delta_p_pa, c.aircraft.cert_basis) {
            (Some(dp), basis) if basis.is_part23() || basis.is_part25() => {
                let part25 = basis.is_part25();
                // CS 25.365(d) has one factor; the 1.67 above 45,000 ft is 14 CFR 25 only.
                let far25 = basis == CertBasis::Far25;
                // 25.365(d): 1.33 up to 45,000 ft, 1.67 above. The contract has no maximum operating
                // altitude, so the design cruise altitude stands in for it (flagged below).
                let alt_m = c
                    .speeds
                    .max_operating_altitude_m
                    .unwrap_or(c.speeds.design_altitude_m);
                let high = far25 && alt_m > 45_000.0 * 0.3048;
                factor = if high { 1.67 } else { 1.33 };
                clause = if part25 { "25.365(d)" } else { "23.365(d)" };
                let dp_d = factor * dp;
                dp_out = Some(dp);
                let stations: Vec<(f64, f64, f64)> = if fus.stations.is_empty() {
                    vec![(0.5 * (x_nose + x_tail), fus.max_width_m, fus.max_height_m)]
                } else {
                    fus.stations
                        .iter()
                        .map(|s| (s.x_m, s.width_m, s.height_m))
                        .collect()
                };
                for (x, w, h) in stations {
                    let area = PI / 4.0 * w * h;
                    let radius = 0.5 * w.max(h);
                    pressure.push(PressureStation {
                        x_m: x,
                        area_m2: area,
                        radius_m: radius,
                        axial_n: dp_d * area,
                        hoop_n_per_m: dp_d * radius,
                    });
                }
                let sec = &clause[..2];
                assumptions.push(format!("Pressure: {factor} x the relief valve setting ({clause}), ellipse area for the axial force, hoop line load from the larger half-dimension (conservative); cutouts are not modelled; the flight-load combinations of {sec}.365(a) are in the combined table."));
                if part25 {
                    let a_s = pressure.iter().map(|p| p.area_m2).fold(0.0, f64::max) / 0.092_903_04;
                    let ho_ft2 = ((a_s / 6240.0 + 0.024) * a_s).min(20.0);
                    opening = Some(ho_ft2 * 0.092_903_04);
                    assumptions.push(format!("25.365(e)(2) sudden-release opening Ho = P As with P = As/6240 + 0.024, As the largest cross-section area, not above 20 ft2: {:.2} m2. Decompression loads on floors and bulkheads come from cabin_pressure.partitions.", ho_ft2 * 0.092_903_04));
                    if far25 && c.speeds.max_operating_altitude_m.is_none() {
                        assumptions.push("The design cruise altitude stands in for the maximum operating altitude (set speeds.max_operating_altitude_m) when choosing 1.33 or 1.67 in 25.365(d).".into());
                    }
                }
            }
            (None, _) => issues.push(issue(
                Severity::Warning,
                "fuselage.delta_p_pa",
                "pressurised without a pressure differential; no pressure loads computed",
                "Give delta_p_pa, the maximum relief valve setting.",
            )),
            (Some(_), _) => issues.push(issue(
                Severity::Warning,
                "aircraft.cert_basis",
                "pressure loads are implemented for 14 CFR / CS 23.365 and 25.365 only",
                "Use far23, cs23, far25 or cs25, or take the pressure case from the structural criteria.",
            )),
        }
    }

    let mut cabin = crate::cabin::compute(c, &cases, &mut issues, &mut assumptions);

    // 3. Emergency landing, 23.561(b).
    let mut crash_items = Vec::new();
    let mut crash_axial = Vec::new();
    if c.aircraft.cert_basis.is_part23() || c.aircraft.cert_basis.is_part25() {
        let part25 = c.aircraft.cert_basis.is_part25();
        let acro = c.aircraft.category == Category::GaAerobatic;
        let up_occ = if acro { 4.5 } else { 3.0 };
        let landing = c.emergency_landing.clone().unwrap_or_default();
        // 23.562(d)(1): faster-stalling light airplanes take larger 23.561(b) factors.
        let k = crate::cabin::stall_speed_factor(c, &mut issues);
        cabin.stall_speed_factor = k;
        let up = |basic| crate::cabin::upward_factor(c.aircraft.category, basic, k);
        // Every item at its full mass, listed once.
        for it in &original.mass.items {
            let occupant = matches!(it.group, MassGroup::Crew | MassGroup::Passengers);
            let cabin_item = matches!(
                it.group,
                MassGroup::Baggage | MassGroup::Payload | MassGroup::Equipment
            );
            let (f_up, f_fwd, f_side, clause) = if part25 {
                // 25.561(b)(3): 3.0 up, 9.0 forward, 3.0 side on the airframe and 4.0 on seats, 6.0 down, 1.5 rear;
                // 25.561(c)(2) restrains other large masses to the same loads.
                if occupant {
                    (3.0, 9.0, 4.0, "25.561(b)(3)")
                } else if cabin_item {
                    (3.0, 9.0, 3.0, "25.561(c)(2)")
                } else {
                    continue;
                }
            } else if occupant {
                (up(up_occ), 9.0 * k, 1.5 * k, "23.561(b)(2)")
            } else if cabin_item {
                (up(3.0), 18.0 * k, 4.5 * k, "23.561(b)(3)")
            } else {
                continue;
            };
            let w = it.mass_kg * G0;
            crash_items.push(CrashItem {
                name: it.name.clone(),
                group: format!("{:?}", it.group).to_lowercase(),
                mass_kg: it.mass_kg,
                clause: clause.into(),
                up_n: f_up * w,
                forward_n: f_fwd * w,
                side_n: f_side * w,
                down_n: if part25 {
                    6.0 * w
                } else if occupant && landing.exits_23_807_d4 {
                    6.0 * k * w
                } else {
                    0.0
                },
                rear_n: if part25 { 1.5 * w } else { 0.0 },
                attachment_factor: if part25 && landing.frequently_removed.contains(&it.name) {
                    1.33
                } else {
                    1.0
                },
            });
        }
        // 25.561(c)(2): fuselage-mounted engines and auxiliary power units are restrained for the (b)(3) loads.
        if part25 {
            for e in c.propulsion.iter().filter(|e| {
                e.kind == PropulsorKind::Apu
                    || e.position_m[1].abs() < 1e-9
                    || landing.fuselage_engines.contains(&e.name)
            }) {
                let w = e.mass_kg * G0;
                crash_items.push(CrashItem {
                    name: e.name.clone(),
                    group: "engine".into(),
                    mass_kg: e.mass_kg,
                    clause: "25.561(c)(2)".into(),
                    up_n: 3.0 * w,
                    forward_n: 9.0 * w,
                    side_n: 3.0 * w,
                    down_n: 6.0 * w,
                    rear_n: 1.5 * w,
                    attachment_factor: 1.0,
                });
            }
        }
        // Forward axial force: items aft of the station push forward through it (9 g all fuselage-carried masses).
        let dx = (x_tail - x_nose) / NSTA as f64;
        for j in 0..=NSTA {
            let x = x_nose + dx * j as f64;
            let n: f64 = c
                .mass
                .items
                .iter()
                .enumerate()
                .filter(|(i, it)| !is_wing_carried(c, *i) && it.position_m[0] > x)
                .map(|(_, it)| 9.0 * k * it.mass_kg * G0)
                .sum();
            crash_axial.push((x, n));
        }
        if part25 {
            assumptions.push("Emergency landing (25.561): all factors are ultimate; occupants and cabin items at 3.0 up, 9.0 forward, 6.0 down, 1.5 rear, 3.0 side (4.0 on seats, taken for occupant items), which items lie in the cabin is an assumption; fuselage-mounted engines and APUs (centreline, or listed in emergency_landing.fuselage_engines) take the same loads, and the items in emergency_landing.frequently_removed carry 1.33 on their local attachments (25.561(c)(2)). The dynamic conditions of 25.562 are tests and are not modelled.".into());
        } else {
            assumptions.push("Emergency landing: occupants (crew, passengers) at 3.0/9.0/1.5 g (4.5 g up for aerobatic) and cabin items (baggage, payload, equipment) at 3.0/18.0/4.5 g are an assumption about which items lie in the cabin; the forward axial diagram applies 9 g to every fuselage-carried mass and puts the reaction at the nose. These are ultimate loads (static inertia factors of 23.561 are ultimate).".into());
        }
        if k > 1.0 {
            assumptions.push(format!("23.562(d)(1): the 23.561(b) factors are multiplied by (VS0/61 kt)^2 = {k:.3} (VS0 taken at most 79 kt; VS0 as an equivalent airspeed)."));
        }
        if crash_items.is_empty() {
            issues.push(issue(
                Severity::Warning,
                "mass.items",
                "no occupant or cabin items found for the emergency landing case",
                "Put crew, passengers, baggage, payload or equipment in mass items with those groups.",
            ));
        }
    }
    Ok(FuselageLoads {
        x_nose_m: x_nose,
        x_tail_m: x_tail,
        ultimate_factor: wing.ultimate_factor,
        cases,
        pressure_delta_p_pa: dp_out,
        pressure_factor: factor,
        pressure_clause: clause.into(),
        decompression_opening_m2: opening,
        pressure,
        crash_items,
        cabin,
        crash_axial,
        assumptions,
        issues,
    })
}

pub fn to_json(f: &FuselageLoads) -> String {
    use serde_json::json;
    let v = json!({
        "x_nose_m": f.x_nose_m, "x_tail_m": f.x_tail_m, "ultimate_factor": f.ultimate_factor,
        "assumptions": f.assumptions,
        "cases": f.cases.iter().map(|k| json!({
            "label": k.label, "condition": k.condition, "clause": k.clause, "plane": k.plane, "n": k.n,
            "max_shear_n": k.max_shear_n, "max_shear_x_m": k.max_shear_x_m,
            "max_bending_nm": k.max_bending_nm, "max_bending_x_m": k.max_bending_x_m,
            "max_torsion_nm": k.max_torsion_nm,
            "closure_force": k.closure_force, "closure_moment": k.closure_moment,
            "components_at_max_bending": k.components.iter().map(|c| json!({
                "name": c.name, "kind": c.kind, "shear_n": c.shear_n, "bending_nm": c.bending_nm,
                "torsion_nm": c.torsion_nm})).collect::<Vec<_>>(),
            "sections": k.sections.iter().map(|s| json!({
                "x_m": s.x_m, "shear_n": s.shear_n, "bending_nm": s.bending_nm,
                "torsion_nm": s.torsion_nm})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "pressure": {
            "relief_setting_pa": f.pressure_delta_p_pa,
            "factor": f.pressure_factor, "clause": f.pressure_clause,
            "decompression_opening_m2": f.decompression_opening_m2,
            "stations": f.pressure.iter().map(|p| json!({
                "x_m": p.x_m, "area_m2": p.area_m2, "radius_m": p.radius_m,
                "axial_n": p.axial_n, "hoop_n_per_m": p.hoop_n_per_m})).collect::<Vec<_>>(),
        },
        "pressure_combined": f.cabin.combined.iter().map(|p| json!({
            "x_m": p.x_m, "shear_n": p.shear_n, "bending_max_nm": p.bending_max_nm,
            "bending_min_nm": p.bending_min_nm, "lateral_bending_nm": p.lateral_bending_nm,
            "axial_max_n": p.axial_max_n, "hoop_max_n_per_m": p.hoop_max_n_per_m,
            "hoop_min_n_per_m": p.hoop_min_n_per_m})).collect::<Vec<_>>(),
        "pressure_landing": f.cabin.landing.iter().map(|p| json!({
            "x_m": p.x_m, "axial_n": p.axial_n, "hoop_n_per_m": p.hoop_n_per_m})).collect::<Vec<_>>(),
        "decompression": f.cabin.partitions.iter().map(|p| json!({
            "name": p.name, "clause": p.clause, "delta_p_pa": p.delta_p_pa, "given": p.given,
            "force_n": p.force_n, "ultimate": p.ultimate})).collect::<Vec<_>>(),
        "emergency_landing": {
            "items": f.crash_items.iter().map(|i| json!({
                "name": i.name, "group": i.group, "mass_kg": i.mass_kg, "clause": i.clause,
                "up_n": i.up_n, "forward_n": i.forward_n, "side_n": i.side_n,
                "down_n": i.down_n, "rear_n": i.rear_n,
                "attachment_factor": i.attachment_factor})).collect::<Vec<_>>(),
            "stall_speed_factor": f.cabin.stall_speed_factor,
            "airplane_cases": f.cabin.crash_cases.iter().map(|k| json!({
                "label": k.label, "clause": k.clause, "condition": k.condition,
                "longitudinal_n": k.longitudinal_n, "normal_n": k.normal_n})).collect::<Vec<_>>(),
            "forward_axial_n": f.crash_axial.iter().map(|(x, n)| json!({"x_m": x, "axial_n": n})).collect::<Vec<_>>(),
        },
        "issues": f.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    FuselageCase { label, condition, clause }
    CrashItem { clause }
    FuselageLoads { cases, pressure_clause, crash_items, cabin, assumptions, issues }
}
crate::cs_result!(FuselageLoads);

#[cfg(test)]
mod tests {
    use super::*;

    fn load(x: f64, f: f64) -> Load {
        Load {
            name: "l".into(),
            kind: "mass",
            x_m: x,
            force_n: f,
            couple_nm: 0.0,
            roll_nm: 0.0,
        }
    }

    #[test]
    fn simply_supported_beam_with_a_central_point_load() {
        // Down 1000 N at mid-span, up 500 N at each end: peak M = P L / 4 = 1000 * 4 / 4.
        let loads = vec![load(0.0, 500.0), load(2.0, -1000.0), load(4.0, 500.0)];
        let secs = sections(&loads, 0.0, 4.0);
        let peak = secs.iter().map(|s| s.bending_nm).fold(0.0f64, f64::max);
        assert!((peak - 1000.0).abs() < 1e-3, "{peak}");
        let end = section_at(&loads, 5.0);
        assert!(end.shear_n.abs() < 1e-9 && end.bending_nm.abs() < 1e-9);
    }

    #[test]
    fn components_sum_to_the_section() {
        let loads = vec![load(0.0, 500.0), load(2.0, -1000.0), load(4.0, 500.0)];
        let case = make_case(
            "t".into(),
            "c".into(),
            "x".into(),
            "vertical",
            1.0,
            &loads,
            0.0,
            4.0,
            1000.0,
        );
        let m: f64 = case.components.iter().map(|c| c.bending_nm).sum();
        assert!((m - case.max_bending_nm).abs() < 1e-6);
        assert!(case.closure_force.abs() < 1e-12 && case.closure_moment.abs() < 1e-9);
    }

    #[test]
    fn nose_up_couple_gives_a_step_in_bending() {
        let loads = vec![
            Load {
                couple_nm: 300.0,
                ..load(1.0, 0.0)
            },
            Load {
                couple_nm: -300.0,
                ..load(3.0, 0.0)
            },
        ];
        assert!((section_at(&loads, 2.0).bending_nm - 300.0).abs() < 1e-9);
        assert!(section_at(&loads, 3.5).bending_nm.abs() < 1e-9);
    }
}
