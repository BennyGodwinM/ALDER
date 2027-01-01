//! MIL-A-8863C(AS) ground maneuvering and handling loads (3.12.1 to 3.12.4, 3.13.1 to 3.13.3.1), Navy version.
//!
//! Clause text and Tables II and III and Figure 10 were read from the page images (printed pp. 21 to 27).
//!
//! * 3.12.1.1 two-point braked roll (mains only) and 3.12.1.2 three-point braked roll: vertical factor 1.2 at the landplane
//!   landing design gross weight and 1.0 at the maximum design gross weight, drag 0.8 of the vertical on every braked wheel.
//! * 3.12.1.3 unsymmetrical braking: one main gear braked, drag 0.8 of its vertical reaction, forward inertia force at the CG
//!   equal to that drag, side loads at nose and mains reacting the yawing moment (the nose side load not above 0.8 of its
//!   vertical), vertical loads reacting the pitching moment. The clause gives no vertical factor: ALDER uses 1.0 at the maximum
//!   design gross weight. Tricycle only; the nose gear is aligned fore and aft.
//! * 3.12.1.4 reverse braking: two-point attitude, forward drag 0.8 of the vertical on each braked wheel. No vertical factor is
//!   printed; ALDER uses 1.0 at the maximum design gross weight.
//! * 3.12.2 turning: three-point, no drag, the same side to vertical ratio at every gear, the sum of the side loads 0.5 W unless
//!   that overturns the airplane, and the total resultant through the CG. The vertical load shift between the mains from the side
//!   force at the CG height and from a lateral CG offset is included; the overturning limit is where the inboard main unloads.
//! * 3.12.3 pivoting about each main gear unit, friction 0.8 (the same reading as the Part 25 case in `ground25`).
//! * 3.12.4 taxiing: the vertical loads at the ground sum to 2 W, and separately 3 W on the nose gear (the printed words: a
//!   tail wheel does not get this case).
//! * 3.13.1 towing: Figure 10 gives `T` (kips) from the weight; Table II gives each condition's direction, magnitude and
//!   tow point. The applied force is listed; the balancing inertia and axle reactions are not distributed.
//! * 3.13.2 jacking at the landing gear (Table III, 3-point attitude): 1.35 F vertical, 0.4 F longitudinal and 0.4 F lateral, `F` the static
//!   vertical reaction. 3.13.3.1 normal hoisting: 2.0 W vertical.
//!
//! Jack points other than the gear are not in the contract; [`jack_point`] takes their static reaction from you.
//!
//! Not computed here: 3.12.5 frozen ski and 3.12.6 steering (`alder mil-gear`), 3.13.3.2 emergency hoisting
//! (`alder mil-hoist`), 3.13.4 securing, 3.9 field roughness (`mil-field`), 3.10 and 3.11 take-off and landing and
//! 3.14 supplemental loads (the other `alder mil-*` commands). Positive drag is aft-acting.

use crate::contract::{Contract, GearType, Issue, Severity};
use crate::ground::{GroundCase, LegLoad};
use crate::loading::full_load_first;
use crate::units::G0;

#[derive(Clone, Debug, PartialEq)]
pub struct HandlingLoad {
    pub label: String,
    pub clause: String,
    pub point: String,
    /// Forward force (N), lateral force (N, contract +y) and vertical force (N, up).
    pub forward_n: f64,
    pub lateral_n: f64,
    pub vertical_n: f64,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MilGround {
    pub weight_max_n: f64,
    pub weight_landing_n: f64,
    pub cases: Vec<GroundCase>,
    pub handling: Vec<HandlingLoad>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

const LB_PER_KG: f64 = 2.204_622_621_848_776;
const N_PER_LBF: f64 = 4.448_221_615_260_5;

/// Figure 10 towing load `T` in kips from the weight in kips.
pub fn towing_load_kips(w_kips: f64) -> f64 {
    if w_kips <= 30.0 {
        0.3 * w_kips
    } else if w_kips <= 100.0 {
        (6.0 * w_kips + 450.0) / 70.0
    } else {
        0.15 * w_kips
    }
}

fn issue(sev: Severity, path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: sev,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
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

/// Table II rows: (condition numbers, direction from forward in degrees, magnitude factor of T, at aux gear, aux wheel rotation).
const TOWING: [(&str, f64, f64, bool, &str); 12] = [
    ("1", 0.0, 0.75, false, ""),
    ("2", 30.0, 0.75, false, ""),
    ("3", 180.0, 0.75, false, ""),
    ("4", 150.0, 0.75, false, ""),
    ("5", 0.0, 1.0, true, "0"),
    ("6", 180.0, 1.0, true, "0"),
    ("7", 0.0, 1.0, true, "180"),
    ("8", 180.0, 1.0, true, "180"),
    ("9", 45.0, 0.5, true, "45"),
    ("10", 135.0, 0.5, true, "45"),
    ("11", 45.0, 0.5, true, "135"),
    ("12", 135.0, 0.5, true, "135"),
];

/// 3.13.2, Table III, a jack point other than the landing gear: level attitude, `static_n` the
/// static vertical reaction there.
pub fn jack_point(name: &str, static_n: f64) -> HandlingLoad {
    HandlingLoad {
        label: format!("jacking at {name}"),
        clause: "3.13.2, Table III".into(),
        point: name.into(),
        forward_n: 0.5 * static_n,
        lateral_n: 0.5 * static_n,
        vertical_n: 2.0 * static_n,
        note: "other jack point, level attitude: vertical 2.0 F alone and with the 0.5 F longitudinal, the 0.5 F lateral, and both".into(),
    }
}

/// `landing_kg`: the landplane landing design gross weight (kg); `None` takes `aircraft.max_landing_mass_kg`, else the full load.
pub fn compute(c: &Contract, landing_kg: Option<f64>) -> Result<MilGround, Vec<Issue>> {
    let Some(gear) = &c.gear else {
        return Err(vec![issue(
            Severity::Error,
            "gear",
            "missing",
            "Add [gear] with kind and one [[gear.legs]] entry per leg (name, position_m, stroke_m).",
        )]);
    };
    let cond = full_load_first(c).into_iter().next().ok_or_else(|| {
        vec![issue(
            Severity::Error,
            "mass",
            "no mass items",
            "Add [[mass.items]].",
        )]
    })?;
    let cgx = cond.cg_m[0];
    let (aux, mains): (Vec<_>, Vec<_>) = match gear.kind {
        GearType::Tricycle => gear.legs.iter().partition(|l| l.position_m[0] < cgx),
        GearType::Taildragger => gear.legs.iter().partition(|l| l.position_m[0] > cgx),
        _ => (Vec::new(), gear.legs.iter().collect()),
    };
    if mains.is_empty()
        || (matches!(gear.kind, GearType::Tricycle | GearType::Taildragger) && aux.len() != 1)
    {
        return Err(vec![issue(
            Severity::Error,
            "gear.legs",
            "expected the main legs and exactly one nose (forward of the CG) or tail (aft of the CG) leg",
            "Give each leg a position.",
        )]);
    }
    let mut issues = Vec::new();
    let mut assumptions = vec![
        "Navy (AS) version of MIL-A-8863C. Loads are limit. Static shares are by the longitudinal position of the legs; the mains share equally.".to_string(),
    ];
    let w = cond.mass_kg * G0;
    let (wl, basis) = match (landing_kg, c.aircraft.max_landing_mass_kg) {
        (Some(m), _) => (m * G0, "--landing-kg"),
        (None, Some(m)) => (m * G0, "aircraft.max_landing_mass_kg"),
        (None, None) => {
            issues.push(issue(
                Severity::Warning,
                "aircraft.max_landing_mass_kg",
                "the landplane landing design gross weight is not given; the full-load weight is used for the 1.2 braked-roll factor (conservative)",
                "Set aircraft.max_landing_mass_kg or pass --landing-kg.",
            ));
            (w, "full load (assumed)")
        }
    };
    assumptions.push(format!(
        "Maximum design gross weight {:.0} kg (full load); landing design gross weight {:.0} kg ({basis}).",
        cond.mass_kg,
        wl / G0
    ));
    let nm = mains.len() as f64;
    let xm = mains.iter().map(|l| l.position_m[0]).sum::<f64>() / nm;
    let ym = mains.iter().map(|l| l.position_m[1]).sum::<f64>() / nm;
    let gz = mains.iter().map(|l| l.position_m[2]).sum::<f64>() / nm;
    let e = cond.cg_m[2] - gz;
    let (vr, vf) = match aux.first() {
        Some(f) => {
            let d = (f.position_m[0] - xm).abs();
            ((f.position_m[0] - cgx).abs() / d, (xm - cgx).abs() / d)
        }
        None => (1.0, 0.0),
    };
    let mut cases: Vec<GroundCase> = Vec::new();
    let mains_with = |vert: f64, drag_frac: f64| -> Vec<LegLoad> {
        mains
            .iter()
            .map(|l| leg(&l.name, vert / nm, drag_frac * vert / nm, 0.0))
            .collect()
    };
    let all_static = |total: f64, drag_frac_mains: f64| -> Vec<LegLoad> {
        let mut v = mains_with(total * vr, drag_frac_mains);
        if let Some(f) = aux.first() {
            v.push(leg(&f.name, total * vf, 0.0, 0.0));
        }
        v
    };
    // 3.12.1.1 and 3.12.1.2.
    for (wt, n, tag) in [
        (wl, 1.2, "landing weight"),
        (w, 1.0, "maximum design weight"),
    ] {
        cases.push(GroundCase {
            label: format!("two-point braked roll, {tag}"),
            clause: "3.12.1.1".into(),
            legs: mains_with(n * wt, 0.8),
        });
        if !aux.is_empty() {
            cases.push(GroundCase {
                label: format!("three-point braked roll, {tag}"),
                clause: "3.12.1.2".into(),
                legs: all_static(n * wt, 0.8),
            });
        }
    }
    // 3.12.1.3 unsymmetrical braking (tricycle).
    if gear.kind == GearType::Tricycle && mains.len() >= 2 && e > 0.0 {
        let f = aux[0];
        let l = xm - f.position_m[0];
        let ycg = cond.cg_m[1];
        for b in &mains {
            let s = 1.0 / nm;
            let vb = s * w * vr / (1.0 + 0.8 * s * e / l);
            let d = 0.8 * vb;
            let m_tot = w * vr - d * e / l;
            let vn = w * vf + d * e / l;
            let sn_raw = -(b.position_m[1] - ycg) * d / l;
            let cap = 0.8 * vn;
            let sn = sn_raw.clamp(-cap, cap);
            if sn != sn_raw {
                issues.push(issue(
                    Severity::Warning,
                    "gear.legs",
                    format!(
                        "unsymmetrical braking on {}: the nose side load needed for the yawing moment ({:.0} N) exceeds 0.8 of its vertical; the clause allows it to be capped and ALDER does so",
                        b.name,
                        sn_raw.abs()
                    ),
                    "Check the gear geometry.",
                ));
            }
            let sm_each = -sn / nm;
            let mut legs: Vec<LegLoad> = mains
                .iter()
                .map(|m| {
                    if m.name == b.name {
                        leg(&m.name, vb, d, sm_each)
                    } else {
                        leg(&m.name, (m_tot - vb) / (nm - 1.0), 0.0, sm_each)
                    }
                })
                .collect();
            legs.push(leg(&f.name, vn, 0.0, sn));
            cases.push(GroundCase {
                label: format!("unsymmetrical braking, {} braked", b.name),
                clause: "3.12.1.3".into(),
                legs,
            });
        }
        assumptions.push("3.12.1.3: vertical factor 1.0 at the maximum design gross weight (the clause gives none); the CG inertia force equals the braked drag; side loads on the mains are shared equally, signed along contract +y.".into());
    } else if gear.kind == GearType::Tricycle {
        issues.push(issue(
            Severity::Warning,
            "gear.legs",
            "3.12.1.3 unsymmetrical braking skipped: it needs two main legs and a CG above the gear ground contact points",
            "Give the legs positions with z below the CG.",
        ));
    }
    // 3.12.1.4 reverse braking.
    cases.push(GroundCase {
        label: "reverse braking".into(),
        clause: "3.12.1.4".into(),
        legs: mains
            .iter()
            .map(|l| leg(&l.name, w / nm, -0.8 * w / nm, 0.0))
            .collect(),
    });
    assumptions.push("3.12.1.4 reverse braking: vertical factor 1.0 at the maximum design gross weight (the clause gives none); forward drag is negative here.".into());
    // 3.12.2 turning. The resultant of the vertical and side loads passes through the CG, lateral offset included.
    if mains.len() >= 2 {
        let syy: f64 = mains.iter().map(|l| (l.position_m[1] - ym).powi(2)).sum();
        let v0 = w * vr / nm;
        let y_aux = aux.first().map_or(0.0, |f| f.position_m[1]);
        // Roll moment of the CG about the centre of the static reactions.
        let static_moment = w * (cond.cg_m[1] - (vr * ym + vf * y_aux));
        // Load a main gets per unit of roll moment.
        let per_moment = |l: &crate::contract::GearLeg| {
            if syy > 0.0 {
                (l.position_m[1] - ym) / syy
            } else {
                0.0
            }
        };
        if mains
            .iter()
            .any(|l| v0 + static_moment * per_moment(l) < 0.0)
        {
            issues.push(issue(
                Severity::Warning,
                "gear.legs",
                "turning: the CG is so far off centre that a main gear is unloaded before turning; the turning loads are not valid",
                "Check the lateral CG and the track.",
            ));
        }
        let mut limited: Vec<(String, f64)> = Vec::new();
        for d in [1.0_f64, -1.0] {
            let outer = mains
                .iter()
                .max_by(|a, b| {
                    (d * a.position_m[1])
                        .partial_cmp(&(d * b.position_m[1]))
                        .unwrap()
                })
                .unwrap();
            // The side force at which an inboard main just unloads.
            let mut fy = 0.5 * w;
            if e > 0.0 {
                for l in &mains {
                    let k = per_moment(l);
                    if d * k < 0.0 {
                        fy = fy.min(((v0 + static_moment * k) / (e * k.abs())).max(0.0));
                    }
                }
            }
            if fy < 0.5 * w - 1e-9 {
                limited.push((outer.name.clone(), fy / w));
            }
            let r = fy / w;
            let moment = static_moment + d * fy * e.max(0.0);
            let mut legs: Vec<LegLoad> = mains
                .iter()
                .map(|l| {
                    let v = v0 + moment * per_moment(l);
                    leg(&l.name, v, 0.0, -d * r * v)
                })
                .collect();
            if let Some(f) = aux.first() {
                let v = w * vf;
                legs.push(leg(&f.name, v, 0.0, -d * r * v));
            }
            cases.push(GroundCase {
                label: format!("turning, outer main {}", outer.name),
                clause: "3.12.2".into(),
                legs,
            });
        }
        if !limited.is_empty() {
            let by_turn: Vec<String> = limited
                .iter()
                .map(|(name, r)| format!("{r:.3} W with {name} outer"))
                .collect();
            issues.push(issue(
                Severity::Warning,
                "gear.legs",
                format!(
                    "turning: the side force 0.5 W would overturn the airplane; the sum of the side loads is limited to {} (the inboard main just unloads)",
                    by_turn.join(" and ")
                ),
                "Check the track and CG height.",
            ));
        }
        assumptions.push("3.12.2 turning: total vertical 1.0 W; the mains carry the roll moment of the side force at the CG height and of the CG's lateral offset (full-load CG), so that the resultant passes through the CG; side loads act at the ground toward the centre of the turn (contract y sign shown), the same ratio of side to vertical at every gear.".into());
    }
    // 3.12.3 pivoting.
    if mains.len() >= 2 {
        for pivot in &mains {
            let (px, py) = (pivot.position_m[0], pivot.position_m[1]);
            let (mut sx, mut sy) = (0.0, 0.0);
            let mut legs: Vec<LegLoad> = Vec::new();
            for l in gear.legs.iter().filter(|l| l.name != pivot.name) {
                let is_main = mains.iter().any(|m| m.name == l.name);
                let vert = if is_main { w * vr / nm } else { w * vf };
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
            legs.insert(0, leg(&pivot.name, w * vr / nm, -sx, -sy));
            cases.push(GroundCase {
                label: format!("pivoting about {}", pivot.name),
                clause: "3.12.3".into(),
                legs,
            });
        }
        assumptions.push("3.12.3 pivoting: friction 0.8, vertical 1.0 (the clause gives no factor), each unit taken as one point; every other wheel carries 0.8 of its static vertical perpendicular to the line from the pivot and the pivot unit carries the balancing horizontal force (the same reading as 25.503).".into());
    }
    // 3.12.4 taxiing.
    cases.push(GroundCase {
        label: "taxiing, sum of vertical loads 2 W".into(),
        clause: "3.12.4".into(),
        legs: all_static(2.0 * w, 0.0),
    });
    match (gear.kind, aux.first()) {
        (GearType::Tricycle, Some(f)) => cases.push(GroundCase {
            label: "taxiing, nose gear 3 W".into(),
            clause: "3.12.4".into(),
            legs: vec![leg(&f.name, 3.0 * w, 0.0, 0.0)],
        }),
        (GearType::Taildragger, _) => assumptions.push("3.12.4: the separate 3 W case is printed for the nose gear only, so it is not applied to a tail-wheel airplane (the 2 W case is). Check the detail specification for a tail-gear requirement.".into()),
        _ => {}
    }
    // 3.13 handling.
    let mut handling = Vec::new();
    let w_kips = cond.mass_kg * LB_PER_KG / 1000.0;
    let t = towing_load_kips(w_kips) * 1000.0 * N_PER_LBF;
    for (n, deg, f, at_aux, rot) in TOWING {
        if at_aux && aux.is_empty() {
            continue;
        }
        let th = deg.to_radians();
        let ang = if deg == 0.0 || deg == 180.0 {
            ""
        } else {
            "+/-"
        };
        handling.push(HandlingLoad {
            label: format!("tow condition {n}"),
            clause: "3.13.1, Table II".into(),
            point: if at_aux {
                aux[0].name.clone()
            } else {
                "each main gear".into()
            },
            forward_n: f * t * th.cos(),
            lateral_n: f * t * th.sin(),
            vertical_n: 0.0,
            note: format!(
                "{:.2} T at {ang}{deg:.0} deg from forward{}",
                f,
                if rot.is_empty() {
                    String::new()
                } else {
                    format!(", auxiliary wheel rotated {rot} deg")
                }
            ),
        });
    }
    assumptions.push(format!(
        "3.13.1 towing: T = {:.1} kN from Figure 10 at {:.1} kips (maximum design gross weight); tow loads act parallel to the ground at the tow point, lateral sign shown for the positive direction (the +/- conditions apply to both). Balancing inertia and axle reactions are not distributed.",
        t / 1000.0,
        w_kips
    ));
    for l in &gear.legs {
        let share = if mains.iter().any(|m| m.name == l.name) {
            w * vr / nm
        } else {
            w * vf
        };
        handling.push(HandlingLoad {
            label: format!("jacking at {}", l.name),
            clause: "3.13.2, Table III".into(),
            point: l.name.clone(),
            forward_n: 0.4 * share,
            lateral_n: 0.4 * share,
            vertical_n: 1.35 * share,
            note: "vertical 1.35 F alone and with the 0.4 F longitudinal, the 0.4 F lateral, and both; F is the static vertical reaction in the 3-point attitude".into(),
        });
    }
    handling.push(HandlingLoad {
        label: "normal hoisting".into(),
        clause: "3.13.3.1".into(),
        point: "hoist points".into(),
        forward_n: 0.0,
        lateral_n: 0.0,
        vertical_n: 2.0 * w,
        note: "level attitude, vertical component 2.0 W".into(),
    });
    assumptions.push("Not in this command: 3.12.5 and 3.12.6 (mil-gear), 3.9 to 3.11 and 3.14 (the other mil-* commands). 3.13.3.2 emergency hoisting is alder mil-hoist; other jack points need --jack-point. Not computed: 3.13.4 securing (MIL-T-81259).".into());
    Ok(MilGround {
        weight_max_n: w,
        weight_landing_n: wl,
        cases,
        handling,
        assumptions,
        issues,
    })
}
