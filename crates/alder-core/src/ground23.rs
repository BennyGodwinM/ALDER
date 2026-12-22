//! Part 23 braking, ground handling and supplementary conditions (14 CFR 23.415(c), 23.493, 23.497,
//! 23.499(d)-(e), 23.505-23.511), read from the rendered printed pages 224-225 and 232-234 of the
//! 1 Jan 2017 edition (govinfo PDF pp. 48-49 and 56-58). The landing conditions are in [`crate::ground`].
//!
//! Readings that are ALDER's, not printed text (each is stated in the result):
//! * 23.511(a) pivoting prints only n = 1 and a friction coefficient of 0.8; ALDER uses the force split it
//!   uses for 25.503 ([`crate::ground25::pivot_cases`]).
//! * 23.509(c): the reaction at the loaded wheel is taken equal to the applied horizontal load, up to the
//!   vertical reaction of that wheel; the rest goes to airplane inertia.
//! * Jack points on the airframe share the weight as on equally stiff jacks (exact for three points).

use crate::contract::{Category, Contract, Gear, GearLeg, Issue, Severity, SurfaceKind};
use crate::ground::{GroundCase, Layout, LegLoad};
use crate::units::*;

const LB_PER_KG: f64 = 2.204_622_621_848_776;
const N_PER_LBF: f64 = 4.448_221_615_260_5;

/// A case with what the plain gear legs cannot express: other application points and leg torques.
#[derive(Clone, Debug)]
pub(crate) struct Special {
    pub case: GroundCase,
    /// Application point of each entry of `case.legs`, where it is not the point of the gear leg.
    pub points: Option<Vec<[f64; 3]>>,
    /// Torque about the vertical axis on a leg (N m, positive nose left).
    pub torques: Vec<(String, f64)>,
}

impl From<GroundCase> for Special {
    fn from(case: GroundCase) -> Self {
        Special {
            case,
            points: None,
            torques: Vec::new(),
        }
    }
}

/// One loading condition: the gear, the CG and the static shares.
pub(crate) struct Ctx<'a> {
    pub c: &'a Contract,
    pub gear: &'a Gear,
    pub lay: &'a Layout<'a>,
    pub cg_m: [f64; 3],
    /// Condition (design maximum) weight, N.
    pub w: f64,
    /// Static share of all main wheels together and of the nose or tail wheel.
    pub vr: f64,
    pub vf: f64,
}

impl Ctx<'_> {
    fn stat(&self, l: &GearLeg) -> f64 {
        if self.lay.is_main(&l.name) {
            self.w * self.vr / self.lay.mains.len() as f64
        } else {
            self.w * self.vf
        }
    }

    /// Every leg at its static vertical reaction (1 g).
    fn statics(&self) -> Vec<LegLoad> {
        self.gear
            .legs
            .iter()
            .map(|l| leg(&l.name, self.stat(l), 0.0, 0.0))
            .collect()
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

fn case(label: impl Into<String>, clause: &str, legs: Vec<LegLoad>) -> GroundCase {
    GroundCase {
        label: label.into(),
        clause: clause.into(),
        legs,
    }
}

fn issue(path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

/// The wheel axle of a leg: `axle_height_m` above the ground contact point, else the contact point.
fn axle(l: &GearLeg) -> [f64; 3] {
    let p = l.position_m;
    [p[0], p[1], p[2] + l.axle_height_m.unwrap_or(0.0)]
}

/// Drag limit of a braked leg from its brake torque and rolling radius (the axle height), N.
fn drag_cap(l: &GearLeg) -> Option<f64> {
    Some(l.max_brake_torque_nm? / l.axle_height_m?)
}

/// 23.493 braked roll: n = 1.33, the level attitudes of 23.479, drag 0.8 of the vertical on the braked
/// (main) wheels, not above the brake torque limit, at the ground contact points.
pub(crate) fn braked_roll(x: &Ctx, issues: &mut Vec<Issue>) -> Vec<Special> {
    let mains = &x.lay.mains;
    let nm = mains.len() as f64;
    if mains
        .iter()
        .any(|l| l.max_brake_torque_nm.is_some() && l.axle_height_m.is_none())
    {
        issues.push(issue(
            "gear.legs",
            "max_brake_torque_nm needs axle_height_m (the rolling radius): the 23.493(c) drag limit is not applied",
            "Give axle_height_m on the braked legs.",
        ));
    }
    let drag = |l: &GearLeg, v: f64| drag_cap(l).map_or(0.8 * v, |cap| cap.min(0.8 * v));
    let mains_only = |total: f64| -> Vec<LegLoad> {
        mains
            .iter()
            .map(|l| leg(&l.name, total / nm, drag(l, total / nm), 0.0))
            .collect()
    };
    let total = 1.33 * x.w;
    if !x.lay.tricycle {
        return vec![case("braked roll", "23.493", mains_only(total)).into()];
    }
    // All wheels, no pitching acceleration: V_nose a = V_main b + D E, E the CG height above the ground.
    let f = x.lay.aux;
    let e = x.cg_m[2] - x.lay.z_ground();
    let a = (x.cg_m[0] - f.position_m[0]).abs();
    let b = (x.lay.x_main() - x.cg_m[0]).abs();
    let main_total = if e > 0.0 {
        // The residual grows with the main load, so bisect it.
        let (mut lo, mut hi) = (0.0, total);
        for _ in 0..80 {
            let vm = 0.5 * (lo + hi);
            let d: f64 = mains_only(vm).iter().map(|l| l.drag_n).sum();
            if vm * (a + b) + d * e > total * a {
                hi = vm;
            } else {
                lo = vm;
            }
        }
        0.5 * (lo + hi)
    } else {
        issues.push(issue(
            "gear.legs",
            "the CG is not above the gear ground contact points: the braking pitching moment of 23.493 is not computed",
            "Give gear leg positions at the ground contact points (z below the CG).",
        ));
        total * x.vr
    };
    let mut all = mains_only(main_total);
    all.push(leg(&f.name, total - main_total, 0.0, 0.0));
    vec![
        case("braked roll", "23.493", all).into(),
        case(
            "braked roll, nose wheel just clear",
            "23.493",
            mains_only(total),
        )
        .into(),
    ]
}

/// 23.497(b) tail wheel side load (both senses, swivelled and locked positions) and the 23.497(c)
/// bumper; 23.497(a) is a landing case in [`crate::ground`].
fn tail_wheel(x: &Ctx, issues: &mut Vec<Issue>) -> Vec<Special> {
    let mut out = Vec::new();
    if !x.lay.tricycle {
        let t = x.lay.aux;
        let v = x.w * x.vf;
        let locked = t.tail_wheel_lock == Some(true);
        if t.swivel_trail_m.is_none() && t.tail_wheel_lock.is_none() {
            issues.push(issue(
                "gear.legs",
                "23.497(b): no swivel or lock data for the tail wheel; the side load is taken at the ground contact point of the trailing wheel only",
                "Give swivel_trail_m for a swivelling wheel (90 degree position) and tail_wheel_lock for a lock, steering device or shimmy damper.",
            ));
        }
        for (tag, s) in [("+y", 1.0), ("-y", -1.0)] {
            if let Some(trail) = t.swivel_trail_m {
                // Swivelled 90 degrees: the contact point moves sideways by the trail and forward by it.
                let p = axle(t);
                out.push(Special {
                    case: case(
                        format!("tail wheel side load {tag}, swivelled 90 deg"),
                        "23.497(b)(1)",
                        vec![leg(&t.name, v, 0.0, s * v)],
                    ),
                    points: Some(vec![[p[0] - trail, p[1] + s * trail, p[2]]]),
                    torques: Vec::new(),
                });
            }
            if locked || t.swivel_trail_m.is_none() {
                out.push(
                    case(
                        format!("tail wheel side load {tag}, trailing"),
                        "23.497(b)(2)",
                        vec![leg(&t.name, v, 0.0, s * v)],
                    )
                    .into(),
                );
            }
        }
    }
    match &x.gear.tail_bumper {
        Some(b) => out.push(Special {
            case: case(
                "tail bumper, designer's load",
                "23.497(c)",
                vec![leg("tail bumper", b.vertical_n, b.drag_n, b.side_n)],
            ),
            points: Some(vec![b.position_m]),
            torques: Vec::new(),
        }),
        None => issues.push(issue(
            "gear.tail_bumper",
            "23.497(c) is not computed: no tail bumper or energy absorber load is given",
            "If the airplane has one, give [gear.tail_bumper] with its position and the design load you established.",
        )),
    }
    out
}

/// Maximum rudder-pedal pilot force of 23.397(b), N: 200 lb, raised with weight by footnote 1.
fn rudder_pedal_force(c: &Contract) -> f64 {
    let (factor, _) = crate::controls::part23_force_factor(
        c.aircraft.mtow_kg * LB_PER_KG,
        c.aircraft.category == Category::Commuter,
    );
    200.0 * factor * N_PER_LBF
}

/// 23.499(d), (e) steering torque on the nose wheel, either sense.
fn steering(x: &Ctx, issues: &mut Vec<Issue>) -> Vec<Special> {
    let mut out = Vec::new();
    if !x.lay.tricycle {
        return out;
    }
    let f = x.lay.aux;
    let both = |out: &mut Vec<Special>, what: &str, clause: &str, v: f64, t: f64| {
        for (tag, s) in [("nose left", 1.0), ("nose right", -1.0)] {
            out.push(Special {
                case: case(
                    format!("{what}, torque {tag}"),
                    clause,
                    vec![leg(&f.name, v, 0.0, 0.0)],
                ),
                points: None,
                torques: vec![(f.name.clone(), s * t)],
            });
        }
    };
    if let Some(t) = f.steering_torque_nm {
        let t = 1.33 * t;
        let t = f.steering_torque_limit_nm.map_or(t, |lim| t.min(lim));
        both(
            &mut out,
            "nose wheel power steering",
            "23.499(d)",
            1.33 * x.w * x.vf,
            t,
        );
    }
    if let Some(r) = f.pedal_steering_ratio_m {
        both(
            &mut out,
            "nose wheel pedal steering",
            "23.499(e)",
            0.0,
            r * rudder_pedal_force(x.c),
        );
    }
    if f.steering_torque_nm.is_none() && f.pedal_steering_ratio_m.is_none() {
        issues.push(issue(
            "gear.legs",
            "23.499(d), (e) steering torque is not computed: no steering data on the nose leg",
            "For a steerable nose wheel give steering_torque_nm (power steering) or pedal_steering_ratio_m (linked to the rudder pedals).",
        ));
    }
    out
}

/// 23.505: one main ski frozen, the others free, a side force of 0.036 W near the tail.
fn skiplane(x: &Ctx, issues: &mut Vec<Issue>) -> Vec<Special> {
    if x.gear.skiplane != Some(true) {
        return Vec::new();
    }
    let point = x.gear.ski_side_force_point_m.or_else(|| {
        let h = x.c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail)?;
        let (xh, _) = crate::tail::x_ac_horizontal(h);
        Some([xh, 0.0, h.root_le_m[2]])
    });
    let Some(p) = point else {
        issues.push(issue(
            "gear.ski_side_force_point_m",
            "23.505 skiplane case is not computed: no horizontal tail and no side force point",
            "Give [gear] ski_side_force_point_m near the tail assembly.",
        ));
        return Vec::new();
    };
    let force = 0.036 * x.w;
    let mut out = Vec::new();
    for frozen in &x.lay.mains {
        for (tag, s) in [("+y", 1.0), ("-y", -1.0)] {
            let mut legs = x.statics();
            let mut points: Vec<[f64; 3]> = x.gear.legs.iter().map(|l| l.position_m).collect();
            for l in legs.iter_mut().filter(|l| l.leg == frozen.name) {
                l.side_n = 0.0 - s * force;
            }
            legs.push(leg("side force near tail", 0.0, 0.0, s * force));
            points.push(p);
            out.push(Special {
                case: case(
                    format!("skiplane, {} frozen, side force {tag}", frozen.name),
                    "23.505",
                    legs,
                ),
                points: Some(points),
                torques: vec![(
                    frozen.name.clone(),
                    -(p[0] - frozen.position_m[0]) * s * force,
                )],
            });
        }
    }
    out
}

/// Static reactions of jacks at `points` under weight `w` at `cg`: `V = k0 + k1 x + k2 y` (equally
/// stiff jacks on a rigid airplane; statically exact for three points). `None` when the points do not
/// define a plane.
pub(crate) fn jack_reactions(points: &[[f64; 3]], cg: [f64; 3], w: f64) -> Option<Vec<f64>> {
    if points.len() < 3 {
        return None;
    }
    // Normal equations about the CG, so the right-hand side is (W, 0, 0).
    let mut g = [[0.0; 3]; 3];
    for p in points {
        let r = [1.0, p[0] - cg[0], p[1] - cg[1]];
        for i in 0..3 {
            for j in 0..3 {
                g[i][j] += r[i] * r[j];
            }
        }
    }
    let det3 = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let det = det3(&g);
    if det.abs() < 1e-9 {
        return None;
    }
    let rhs = [w, 0.0, 0.0];
    let mut k = [0.0; 3];
    for (col, k_col) in k.iter_mut().enumerate() {
        let mut m = g;
        for row in 0..3 {
            m[row][col] = rhs[row];
        }
        *k_col = det3(&m) / det;
    }
    Some(
        points
            .iter()
            .map(|p| k[0] + k[1] * (p[0] - cg[0]) + k[2] * (p[1] - cg[1]))
            .collect(),
    )
}

/// 23.507: every jack loaded together, vertical 1.35 x static alone and with 0.4 x static aft, forward
/// and to each side; on the gear (three-point attitude) and on airframe jack points (level attitude).
fn jacking(x: &Ctx, issues: &mut Vec<Issue>) -> Vec<Special> {
    // (name, position, static reaction) of each jack.
    type Jack = (String, [f64; 3], f64);
    let mut sets: Vec<(&str, Vec<Jack>)> = vec![(
        "landing gear",
        x.gear
            .legs
            .iter()
            .map(|l| (l.name.clone(), l.position_m, x.stat(l)))
            .collect(),
    )];
    let pts: Vec<[f64; 3]> = x.gear.jack_points.iter().map(|p| p.position_m).collect();
    if pts.is_empty() {
        issues.push(issue(
            "gear.jack_points",
            "23.507: jacking on primary flight structure is not computed (no jack points); jacking at the gear is",
            "Give [[gear.jack_points]] (name, position_m) for the airframe jacking points.",
        ));
    } else if let Some(v) = jack_reactions(&pts, x.cg_m, x.w) {
        if v.iter().any(|&r| r < 0.0) {
            issues.push(issue(
                "gear.jack_points",
                "23.507: a jack point would be in tension (the CG is outside the jack points)",
                "Check the jack positions against the CG range.",
            ));
        }
        sets.push((
            "airframe jack points",
            x.gear
                .jack_points
                .iter()
                .zip(v)
                .map(|(p, v)| (p.name.clone(), p.position_m, v))
                .collect(),
        ));
    } else {
        issues.push(issue(
            "gear.jack_points",
            "23.507: the airframe jack points do not define a plane (at least three, not in line), so their loads are not computed",
            "Give three or more jack points that are not in one line.",
        ));
    }
    let mut out = Vec::new();
    for (what, set) in sets {
        for (dir, drag, side) in [
            ("vertical only", 0.0, 0.0),
            ("with horizontal aft", 0.4, 0.0),
            ("with horizontal forward", -0.4, 0.0),
            ("with horizontal +y", 0.0, 0.4),
            ("with horizontal -y", 0.0, -0.4),
        ] {
            out.push(Special {
                case: case(
                    format!("jacking on {what}, {dir}"),
                    "23.507",
                    set.iter()
                        .map(|(n, _, v)| leg(n, 1.35 * v, drag * v, side * v))
                        .collect(),
                ),
                points: Some(set.iter().map(|s| s.1).collect()),
                torques: Vec::new(),
            });
        }
    }
    out
}

/// Horizontal direction of a tow load: (aft, right).
type Dir = (f64, f64);

/// The loads of the 23.509(d) table for the main gear: number, direction (0.225 W).
fn main_tow_loads() -> [(&'static str, Dir); 6] {
    let (c, s) = (30.0_f64.to_radians().cos(), 30.0_f64.to_radians().sin());
    [
        ("1", (-1.0, 0.0)),
        ("2 (+y)", (-c, s)),
        ("2 (-y)", (-c, -s)),
        ("3", (1.0, 0.0)),
        ("4 (+y)", (c, s)),
        ("4 (-y)", (c, -s)),
    ]
}

/// The loads of the 23.509(d) table for the auxiliary gear: number and position, factor of W, direction.
fn aux_tow_loads() -> [(&'static str, f64, Dir); 8] {
    let k = std::f64::consts::FRAC_1_SQRT_2;
    [
        ("5, swivelled forward, forward", 0.3, (-1.0, 0.0)),
        ("6, swivelled forward, aft", 0.3, (1.0, 0.0)),
        ("7, swivelled aft, forward", 0.3, (-1.0, 0.0)),
        ("8, swivelled aft, aft", 0.3, (1.0, 0.0)),
        (
            "9, swivelled 45 deg from forward, forward in plane of wheel",
            0.15,
            (-k, k),
        ),
        (
            "10, swivelled 45 deg from forward, aft in plane of wheel",
            0.15,
            (k, -k),
        ),
        (
            "11, swivelled 45 deg from aft, forward in plane of wheel",
            0.15,
            (-k, -k),
        ),
        (
            "12, swivelled 45 deg from aft, aft in plane of wheel",
            0.15,
            (k, k),
        ),
    ]
}

/// Towing loads applied at gear units and reacted as in 23.509(c) and 25.509(c): the static wheel loads
/// `statics` at `points`, then for each loaded unit (leg, static vertical, drag, side) the load at its
/// towing fitting (taken at the axle) and the reactions. A side load at a main gear is reacted at the
/// static ground line of that wheel; a drag load there, and any load at the auxiliary gear, by a force
/// at the axle up to the wheel's vertical reaction. The airplane inertia takes the rest.
pub(crate) fn tow_reacted(
    clause: &str,
    label: String,
    statics: &[LegLoad],
    points: &[[f64; 3]],
    loaded: &[(&GearLeg, f64, f64, f64)],
    main: bool,
) -> Special {
    let mut legs = statics.to_vec();
    let mut pts = points.to_vec();
    for &(l, v, drag, side) in loaded {
        legs.push(leg(&format!("towing fitting {}", l.name), 0.0, drag, side));
        pts.push(axle(l));
        let (rd, rs) = if main {
            for g in legs.iter_mut().filter(|g| g.leg == l.name) {
                g.side_n = 0.0 - side;
            }
            (0.0 - drag.signum() * drag.abs().min(v), 0.0)
        } else {
            let h = (drag * drag + side * side).sqrt();
            let k = if h > 0.0 { (v / h).min(1.0) } else { 0.0 };
            (0.0 - k * drag, 0.0 - k * side)
        };
        legs.push(leg(&format!("{} axle reaction", l.name), 0.0, rd, rs));
        pts.push(axle(l));
    }
    Special {
        case: case(label, clause, legs),
        points: Some(pts),
        torques: Vec::new(),
    }
}

/// 23.509 towing: each load at one tow fitting with 1.0 g vertical at the CG (static wheel loads),
/// reacted as in (c); tow points off the gear as in (b).
fn towing(x: &Ctx) -> Vec<Special> {
    let mut out = Vec::new();
    let statics = x.statics();
    let points: Vec<[f64; 3]> = x.gear.legs.iter().map(|l| l.position_m).collect();
    let fitting = |l: &GearLeg, label: String, mag: f64, d: Dir, main: bool| {
        let loaded = [(l, x.stat(l), mag * d.0, mag * d.1)];
        tow_reacted("23.509", label, &statics, &points, &loaded, main)
    };
    for l in &x.lay.mains {
        for (no, d) in main_tow_loads() {
            out.push(fitting(
                l,
                format!("towing at {}, load {no}", l.name),
                0.225 * x.w,
                d,
                true,
            ));
        }
    }
    let f = x.lay.aux;
    for (no, factor, d) in aux_tow_loads() {
        out.push(fitting(
            f,
            format!("towing at {}, load {no}", f.name),
            factor * x.w,
            d,
            false,
        ));
    }
    // (b): a point off the gear takes the auxiliary-gear components near the plane of symmetry and the
    // main-gear components outboard of the main gear.
    let half_track = x
        .lay
        .mains
        .iter()
        .map(|l| l.position_m[1].abs())
        .fold(0.0, f64::max);
    for t in &x.gear.tow_points {
        let loads: Vec<(&str, f64, Dir)> = if t.position_m[1].abs() > half_track {
            main_tow_loads()
                .iter()
                .map(|&(n, d)| (n, 0.225, d))
                .collect()
        } else {
            aux_tow_loads().to_vec()
        };
        for (no, factor, d) in loads {
            let mut legs = statics.clone();
            let mut pts = points.clone();
            legs.push(leg(
                &format!("tow point {}", t.name),
                0.0,
                factor * x.w * d.0,
                factor * x.w * d.1,
            ));
            pts.push(t.position_m);
            out.push(Special {
                case: case(
                    format!("towing at tow point {}, load {no}", t.name),
                    "23.509(b)",
                    legs,
                ),
                points: Some(pts),
                torques: Vec::new(),
            });
        }
    }
    out
}

/// Tail wheel, steering, skiplane, jacking, towing and pivoting cases at the condition weight.
pub(crate) fn handling(x: &Ctx, issues: &mut Vec<Issue>) -> Vec<Special> {
    let mut out = tail_wheel(x, issues);
    out.extend(steering(x, issues));
    out.extend(skiplane(x, issues));
    out.extend(jacking(x, issues));
    out.extend(towing(x));
    out.extend(
        crate::ground25::pivot_cases(
            x.lay,
            &x.gear.legs,
            x.w,
            x.vr,
            x.vf,
            &vec![1.0; x.lay.mains.len()],
            "23.511(a)",
        )
        .into_iter()
        .map(Special::from),
    );
    out
}

fn wheels(gear: &Gear, name: &str) -> u32 {
    gear.legs
        .iter()
        .find(|l| l.name == name)
        .and_then(|l| l.wheels)
        .unwrap_or(1)
}

/// 23.511(b), (c): the 60/40 split between dual wheels and the deflated-tire cases, derived from the
/// landing cases of 23.479-23.483 (`landing`) and the 23.485 and 23.493 cases (`side_and_braking`).
pub(crate) fn multiple_wheels(
    gear: &Gear,
    landing: &[GroundCase],
    side_and_braking: &[GroundCase],
) -> Vec<GroundCase> {
    let mut out = Vec::new();
    let scaled = |l: &LegLoad, name: String, fv: f64, fh: f64| LegLoad {
        leg: name,
        vertical_n: l.vertical_n * fv,
        drag_n: l.drag_n * fh,
        side_n: l.side_n * fh,
    };
    let mut variant = |k: &GroundCase,
                       unit: &str,
                       label: String,
                       clause: &str,
                       replace: &dyn Fn(&LegLoad) -> Vec<LegLoad>| {
        out.push(GroundCase {
            label,
            clause: format!("{} with {clause}", k.clause),
            legs: k
                .legs
                .iter()
                .flat_map(|l| {
                    if l.leg == unit {
                        replace(l)
                    } else {
                        vec![l.clone()]
                    }
                })
                .collect(),
        });
    };
    for l in &gear.legs {
        let n = wheels(gear, &l.name);
        if n < 2 {
            continue;
        }
        let name = l.name.as_str();
        let has = |k: &&GroundCase| k.legs.iter().any(|x| x.leg == name);
        for k in landing.iter().filter(has) {
            if n == 2 {
                variant(
                    k,
                    name,
                    format!("{}, dual wheels 60/40 on {name}", k.label),
                    "23.511(b)",
                    &|u| {
                        vec![
                            scaled(u, format!("{name} wheel A"), 0.6, 0.6),
                            scaled(u, format!("{name} wheel B"), 0.4, 0.4),
                        ]
                    },
                );
            }
            variant(
                k,
                name,
                format!("{}, deflated tire on {name}", k.label),
                "23.511(c)(1)",
                &|u| vec![scaled(u, format!("{name} inflated wheel"), 0.6, 0.6)],
            );
        }
        if n == 2 {
            for k in side_and_braking.iter().filter(has) {
                variant(
                    k,
                    name,
                    format!("{}, deflated tire on {name}", k.label),
                    "23.511(c)(2)",
                    &|u| vec![scaled(u, format!("{name} inflated wheel"), 1.0, 0.6)],
                );
            }
        }
    }
    out
}

/// One 23.415(c) tie-down hinge moment.
#[derive(Clone, Debug, PartialEq)]
pub struct TieDownLoad {
    pub clause: String,
    pub surface: String,
    pub position: String,
    /// Hinge moment factor of the 23.415(b) table.
    pub k: f64,
    /// Limit hinge moment of one piece, N m; also the load on its gust lock.
    pub hinge_moment_nm: f64,
    /// System moment with the 1.25 factor of 23.395(b), N m.
    pub system_moment_nm: f64,
    pub pieces: u32,
}

/// 23.415(c): control surface, system and gust lock loads tied down in a 65 knot wind (CS: 120 km/h),
/// from the 23.415 hinge moment `K c S q` at that speed. The loads at the tie-down points are in
/// [`crate::tiedown`].
pub(crate) fn tie_down(c: &Contract, issues: &mut Vec<Issue>) -> Vec<TieDownLoad> {
    // CS 23.415(c) prints the wind as 120 km/h (65 knots); 14 CFR prints 65 knots.
    let cs = c.aircraft.cert_basis == crate::contract::CertBasis::Cs23;
    let v = if cs { 120.0 / 3.6 } else { 65.0 * MS_PER_KT };
    let rows = if c.control_surfaces.is_empty() {
        Vec::new()
    } else {
        match crate::controls::compute(c) {
            Ok(r) => r.ground_gust,
            Err(e) => {
                issues.extend(e.into_iter().map(|mut i| {
                    i.severity = Severity::Warning;
                    i
                }));
                Vec::new()
            }
        }
    };
    if rows.is_empty() {
        issues.push(issue(
            "control_surfaces",
            "23.415(c) tie-down hinge moments are not computed: no aileron, elevator or rudder data",
            "Add [[control_surfaces]] with area and mean chord aft of the hinge line.",
        ));
    }
    let q = 0.5 * crate::atmosphere::RHO0 * v * v;
    rows.into_iter()
        .map(|r| {
            let h = r.hinge_moment_nm * q / r.q_pa;
            TieDownLoad {
                clause: "23.415(c)".to_string(),
                surface: r.surface,
                position: r.position,
                k: r.k,
                hinge_moment_nm: h,
                system_moment_nm: 1.25 * h,
                pieces: r.pieces,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_jacks_are_statically_determinate() {
        // Weight 100 at x = 1, jacks at x = 0 (two, y = -1 and +1) and x = 3 (one): the single jack
        // carries 100/3, each of the others 100/3.
        let p = [[0.0, -1.0, 0.0], [0.0, 1.0, 0.0], [3.0, 0.0, 0.0]];
        let v = jack_reactions(&p, [1.0, 0.0, 0.0], 100.0).unwrap();
        for r in v {
            assert!((r - 100.0 / 3.0).abs() < 1e-9);
        }
        assert!(jack_reactions(&p[..2], [1.0, 0.0, 0.0], 100.0).is_none());
    }
}
