//! Ground loads carried into the wing and the fuselage: 14 CFR 23.471 and 25.471(a)(2) ("the external
//! loads must be placed in equilibrium with the linear and angular inertia loads"), 25.483(b) and 25.485
//! (unbalanced loads reacted by airplane inertia) and 25.301(b).
//!
//! Method (ALDER's, the rules prescribe the equilibrium and not how to compute it):
//! * The airplane is rigid. Its mass model is the mass items of the loading condition: an item with a
//!   `spanwise` range on the wing is split over both semi-spans in proportion to chord (shifted in x so
//!   that its centroid stays at the item's x), an item outboard of half the fuselage width and inside
//!   the semi-span is on the wing, everything else is on the fuselage. A condition heavier than its
//!   items (design ramp weight) scales every item alike.
//! * Each case gives the gear loads (and the wing lift of the landing cases, spread by the lift
//!   distribution of the flight loads with its resultant through the CG). The load factor is the sum of
//!   the external forces over the weight and the angular acceleration solves `J a = M` with the full
//!   inertia tensor of that mass model, so each element's inertia load is `-m g n - m (a x r)` and the
//!   free body closes exactly. Angular velocities are zero.
//! * Gear loads enter the structure from the point the case applies them at (ground contact point or
//!   axle), with their moments. The attachment points of the legs are not in the contract.
//! * Only complete conditions are distributed: the ground-vertical external load must be at least the
//!   weight. Jacking, rebound, tie-down and the single-wheel local conditions are left out and listed.

use crate::contract::{Contract, GearAttach, Issue, Severity, SurfaceKind};
use crate::ground::{Computed, GearPoints};
use crate::loading::{conditions, Condition};
use crate::units::G0;
use crate::wing::{elastic_axis_x, lift_density, Planform};
use std::collections::BTreeMap;

/// Strips per semi-span for the lift and for each spanwise mass item.
const STRIPS: usize = 100;
/// Span stations of the wing results, as fractions of the semi-span.
const WING_STATIONS: usize = 21;
/// Evenly spaced fuselage stations, to which the load points are added.
const FUS_STATIONS: usize = 40;

/// Resultant of everything outboard of a wing station, about the elastic axis there, written for the
/// right wing (the left wing is mirrored): x aft, y outboard, z up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WingSection {
    /// In-plane (drag) shear, N, aft positive.
    pub drag_n: f64,
    /// Spanwise (axial) force, N, outboard positive.
    pub span_n: f64,
    /// Shear, N, up positive.
    pub shear_n: f64,
    /// Bending across the elastic axis, N m, positive for upward loading outboard.
    pub bending_nm: f64,
    /// Torsion about the elastic axis, N m, nose-up positive.
    pub torsion_nm: f64,
    /// Bending in the wing plane (about the vertical), N m.
    pub in_plane_nm: f64,
}

/// Fuselage section: resultant of the loads forward of the station, moments about (x, 0, CG height).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FuselageSection {
    /// Axial force, N, compression positive (forward loads acting aft).
    pub axial_n: f64,
    /// Vertical shear, N, up positive.
    pub shear_v_n: f64,
    /// Lateral shear, N, +y positive.
    pub shear_l_n: f64,
    /// Vertical bending, N m, positive for upward loads forward of the station.
    pub bending_v_nm: f64,
    /// Lateral bending, N m, positive for +y loads forward of the station.
    pub bending_l_nm: f64,
    /// Torsion about the fuselage axis, N m, right-hand about x (aft).
    pub torsion_nm: f64,
}

const WING_NAMES: [&str; 6] = [
    "drag_n",
    "span_n",
    "shear_n",
    "bending_nm",
    "torsion_nm",
    "in_plane_nm",
];
const FUS_NAMES: [&str; 6] = [
    "axial_n",
    "shear_v_n",
    "shear_l_n",
    "bending_v_nm",
    "bending_l_nm",
    "torsion_nm",
];

impl WingSection {
    pub fn values(&self) -> [f64; 6] {
        [
            self.drag_n,
            self.span_n,
            self.shear_n,
            self.bending_nm,
            self.torsion_nm,
            self.in_plane_nm,
        ]
    }
}

impl FuselageSection {
    pub fn values(&self) -> [f64; 6] {
        [
            self.axial_n,
            self.shear_v_n,
            self.shear_l_n,
            self.bending_v_nm,
            self.bending_l_nm,
            self.torsion_nm,
        ]
    }
}

/// Largest and smallest value of one quantity at one station over all distributed cases.
#[derive(Clone, Debug, PartialEq)]
pub struct Range {
    pub quantity: &'static str,
    /// Span fraction (wing) or x in metres (fuselage).
    pub station: f64,
    pub max: f64,
    pub max_case: String,
    pub min: f64,
    pub min_case: String,
}

/// One ground case carried into the airframe.
#[derive(Clone, Debug, PartialEq)]
pub struct AirframeCase {
    pub label: String,
    pub condition: String,
    pub clause: String,
    /// External loads over weight, airplane axes (x aft, y right, z up).
    pub load_factor: [f64; 3],
    /// Angular acceleration about x, y, z (rad/s2) of the distributed mass model.
    pub angular_accel_rad_s2: [f64; 3],
    pub right_root: WingSection,
    pub left_root: WingSection,
    /// Largest magnitude of each fuselage quantity along the stations.
    pub fuselage_max: FuselageSection,
    /// Force and moment of the whole free body over their reference loads; zero to rounding.
    pub closure_force: f64,
    pub closure_moment: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AirframeLoads {
    pub wing_surface: String,
    pub fuselage_included: bool,
    pub cases: Vec<AirframeCase>,
    /// Envelope of the right and left wing at each station (both sides together).
    pub wing: Vec<Range>,
    pub fuselage: Vec<Range>,
    /// Clauses of the conditions that are not distributed (local gear and structure conditions).
    pub local_only: Vec<String>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn warn(path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Force and couple applied at a point of the airframe.
#[derive(Clone, Copy, Debug)]
struct Point {
    at: [f64; 3],
    f: [f64; 3],
    m: [f64; 3],
    /// `Some(+1)` on the right wing, `Some(-1)` on the left, `None` on the fuselage.
    side: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
struct Lump {
    at: [f64; 3],
    mass: f64,
    /// Own inertia [Ixx, Iyy, Izz, Ixz] of the item's share.
    own: [f64; 4],
    side: Option<f64>,
}

struct Wing {
    pf: Planform,
    /// (y, x of the quarter chord, share of the semi-span lift) of each lift strip.
    lift: Vec<(f64, f64, f64)>,
}

struct Structure<'a> {
    c: &'a Contract,
    wing: Wing,
    name: String,
    half_width: f64,
}

impl Structure<'_> {
    /// Wing side that carries a load or a mass at `y`, `None` for the fuselage.
    fn side_of(&self, y: f64) -> Option<f64> {
        (y.abs() > self.half_width + 1e-9 && y.abs() <= self.wing.pf.s).then(|| y.signum())
    }

    /// The mass model of one loading condition.
    fn lumps(&self, cond: &Condition) -> Vec<Lump> {
        let s = self.wing.pf.s;
        let mut out = Vec::new();
        for &(i, carried) in &cond.items {
            let it = &self.c.mass.items[i];
            // A partly carried item (a fuel or payload loading) keeps its place and shape.
            let share = cond.fraction(self.c, i);
            let own = it.inertia_kgm2.unwrap_or([0.0; 4]).map(|v| v * share);
            let x = it.position_m[0];
            match &it.spanwise {
                Some(sw) if sw.surface == self.name => {
                    let (y0, y1) = (sw.eta_start * s, sw.eta_end * s);
                    let dy = (y1 - y0) / STRIPS as f64;
                    let ys: Vec<f64> = (0..STRIPS).map(|k| y0 + (k as f64 + 0.5) * dy).collect();
                    let total: f64 = ys.iter().map(|&y| self.wing.pf.chord(y)).sum();
                    let yc = 0.5 * (y0 + y1);
                    let frac = (x - self.wing.pf.x_le(yc)) / self.wing.pf.chord(yc);
                    let xs: Vec<f64> = ys
                        .iter()
                        .map(|&y| self.wing.pf.x_le(y) + frac * self.wing.pf.chord(y))
                        .collect();
                    let shift = x - ys
                        .iter()
                        .zip(&xs)
                        .map(|(&y, &xx)| self.wing.pf.chord(y) * xx)
                        .sum::<f64>()
                        / total;
                    for (&y, &xx) in ys.iter().zip(&xs) {
                        let w = self.wing.pf.chord(y) / total;
                        for side in [1.0, -1.0] {
                            out.push(Lump {
                                at: [xx + shift, side * y, it.position_m[2]],
                                mass: 0.5 * carried * w,
                                own: own.map(|v| 0.5 * v * w),
                                side: Some(side),
                            });
                        }
                    }
                }
                _ => out.push(Lump {
                    at: it.position_m,
                    mass: carried,
                    own,
                    side: self.side_of(it.position_m[1]),
                }),
            }
        }
        out
    }
}

/// Solve the symmetric 3x3 system `j a = m`; an axis without inertia gets no acceleration.
fn solve(j: [[f64; 3]; 3], m: [f64; 3]) -> [f64; 3] {
    let big = (0..3).map(|i| j[i][i]).fold(0.0, f64::max).max(1e-30);
    let keep: Vec<usize> = (0..3).filter(|&i| j[i][i] > 1e-9 * big).collect();
    let n = keep.len();
    let mut a: Vec<Vec<f64>> = keep
        .iter()
        .map(|&r| {
            let mut row: Vec<f64> = keep.iter().map(|&c| j[r][c]).collect();
            row.push(m[r]);
            row
        })
        .collect();
    for p in 0..n {
        let best = (p..n)
            .max_by(|&x, &y| a[x][p].abs().total_cmp(&a[y][p].abs()))
            .unwrap_or(p);
        a.swap(p, best);
        if a[p][p].abs() < 1e-12 * big {
            continue;
        }
        for r in 0..n {
            if r != p {
                let k = a[r][p] / a[p][p];
                let pivot = a[p].clone();
                for (v, pv) in a[r].iter_mut().zip(&pivot) {
                    *v -= k * pv;
                }
            }
        }
    }
    let mut out = [0.0; 3];
    for (p, &i) in keep.iter().enumerate() {
        if a[p][p].abs() >= 1e-12 * big {
            out[i] = a[p][n] / a[p][p];
        }
    }
    out
}

struct Balanced {
    points: Vec<Point>,
    cg: [f64; 3],
    load_factor: [f64; 3],
    accel: [f64; 3],
}

/// External loads of one case plus the inertia loads of the mass model that balance them.
fn balance(st: &Structure, k: &Computed, lumps: &[Lump], gear: &GearPoints) -> Balanced {
    let mass: f64 = lumps.iter().map(|l| l.mass).sum();
    let scale = k.weight_n / (mass * G0);
    let mut cg = [0.0; 3];
    for l in lumps {
        cg = add(cg, l.at.map(|v| v * l.mass / mass));
    }
    let mut points: Vec<Point> = Vec::new();
    let pts = gear.points(k);
    for (l, p) in k.case.legs.iter().zip(&pts) {
        let f = k.rotate([l.drag_n, l.side_n, l.vertical_n]);
        let side = match gear.attach(&l.leg) {
            Some(wing) => (wing && p[1] != 0.0).then(|| p[1].signum()),
            None => st.side_of(p[1]),
        };
        points.push(Point {
            at: *p,
            f,
            m: [0.0; 3],
            side,
        });
    }
    for (name, t) in &k.torques {
        let i = k.case.legs.iter().position(|l| &l.leg == name).unwrap_or(0);
        points.push(Point {
            at: pts[i],
            f: [0.0; 3],
            m: [0.0, 0.0, *t],
            side: points[i].side,
        });
    }
    if k.lift_n != 0.0 {
        // Spread like the flight lift, placed so that the resultant passes through the CG.
        let dx = cg[0] - st.wing.lift.iter().map(|&(_, x, w)| x * w).sum::<f64>();
        for &(y, x, w) in &st.wing.lift {
            for side in [1.0, -1.0] {
                points.push(Point {
                    at: [x + dx, side * y, cg[2]],
                    f: k.rotate([0.0, 0.0, 0.5 * k.lift_n * w]),
                    m: [0.0; 3],
                    side: Some(side),
                });
            }
        }
    }
    let (mut f, mut m) = ([0.0; 3], [0.0; 3]);
    for p in &points {
        f = add(f, p.f);
        m = add(m, add(p.m, cross(sub(p.at, cg), p.f)));
    }
    let n = f.map(|v| v / k.weight_n);
    let mut j = [[0.0; 3]; 3];
    for l in lumps {
        let r = sub(l.at, cg);
        let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
        for a in 0..3 {
            for b in 0..3 {
                j[a][b] += scale * l.mass * (if a == b { r2 } else { 0.0 } - r[a] * r[b]);
            }
            j[a][a] += scale * l.own[a];
        }
        j[0][2] -= scale * l.own[3];
        j[2][0] -= scale * l.own[3];
    }
    let accel = solve(j, m);
    for l in lumps {
        let ms = scale * l.mass;
        let t = cross(accel, sub(l.at, cg));
        points.push(Point {
            at: l.at,
            f: [
                -ms * (G0 * n[0] + t[0]),
                -ms * (G0 * n[1] + t[1]),
                -ms * (G0 * n[2] + t[2]),
            ],
            m: [
                -scale * (l.own[0] * accel[0] - l.own[3] * accel[2]),
                -scale * l.own[1] * accel[1],
                -scale * (l.own[2] * accel[2] - l.own[3] * accel[0]),
            ],
            side: l.side,
        });
    }
    Balanced {
        points,
        cg,
        load_factor: n,
        accel,
    }
}

/// Resultant outboard of span station `y` of one wing side.
fn wing_section(st: &Structure, b: &Balanced, side: f64, y: f64) -> WingSection {
    let wing =
        st.c.surfaces
            .iter()
            .find(|s| s.kind == SurfaceKind::Wing)
            .expect("checked by the caller");
    let x0 = elastic_axis_x(wing, y);
    let slope = (elastic_axis_x(wing, st.wing.pf.s) - elastic_axis_x(wing, 0.0)) / st.wing.pf.s;
    let norm = (1.0 + slope * slope).sqrt();
    let (tx, ty) = (slope / norm, 1.0 / norm);
    let origin = [x0, side * y, st.wing.pf.root[2]];
    let (mut f, mut m) = ([0.0; 3], [0.0; 3]);
    for p in b
        .points
        .iter()
        .filter(|p| p.side == Some(side) && p.at[1].abs() >= y)
    {
        f = add(f, p.f);
        m = add(m, add(p.m, cross(sub(p.at, origin), p.f)));
    }
    // Mirror the left wing onto the right: y flips for forces, x and z for moments.
    if side < 0.0 {
        f[1] = -f[1];
        m[0] = -m[0];
        m[2] = -m[2];
    }
    WingSection {
        drag_n: f[0],
        span_n: f[1],
        shear_n: f[2],
        bending_nm: m[0] * ty - m[1] * tx,
        torsion_nm: m[0] * tx + m[1] * ty,
        in_plane_nm: m[2],
    }
}

/// Loads on the fuselage: its own points, and each wing's whole resultant at the wing root.
fn fuselage_points(st: &Structure, b: &Balanced) -> Vec<Point> {
    let mut out: Vec<Point> = b
        .points
        .iter()
        .filter(|p| p.side.is_none())
        .copied()
        .collect();
    let wing =
        st.c.surfaces
            .iter()
            .find(|s| s.kind == SurfaceKind::Wing)
            .expect("checked by the caller");
    let root = [elastic_axis_x(wing, 0.0), 0.0, st.wing.pf.root[2]];
    let (mut f, mut m) = ([0.0; 3], [0.0; 3]);
    for p in b.points.iter().filter(|p| p.side.is_some()) {
        f = add(f, p.f);
        m = add(m, add(p.m, cross(sub(p.at, root), p.f)));
    }
    out.push(Point {
        at: root,
        f,
        m,
        side: None,
    });
    out
}

fn fuselage_section(points: &[Point], x: f64, z_cg: f64) -> FuselageSection {
    let (mut f, mut m) = ([0.0; 3], [0.0; 3]);
    let station = [x, 0.0, z_cg];
    for p in points.iter().filter(|p| p.at[0] < x) {
        f = add(f, p.f);
        m = add(m, add(p.m, cross(sub(p.at, station), p.f)));
    }
    FuselageSection {
        axial_n: f[0],
        shear_v_n: f[2],
        shear_l_n: f[1],
        bending_v_nm: m[1],
        bending_l_nm: -m[2],
        torsion_nm: m[0],
    }
}

fn update(ranges: &mut [Range], values: [f64; 6], case: &str) {
    for (r, v) in ranges.iter_mut().zip(values) {
        if v > r.max || r.max_case.is_empty() {
            (r.max, r.max_case) = (v, case.to_string());
        }
        if v < r.min || r.min_case.is_empty() {
            (r.min, r.min_case) = (v, case.to_string());
        }
    }
}

fn ranges(names: [&'static str; 6], station: f64) -> Vec<Range> {
    names
        .into_iter()
        .map(|quantity| Range {
            quantity,
            station,
            max: 0.0,
            max_case: String::new(),
            min: 0.0,
            min_case: String::new(),
        })
        .collect()
}

/// Where the contract gives an inertia (`[directional]` Ixx, Izz, `[longitudinal]` Iyy) larger than
/// that of the mass items, spread the difference over the items as own inertia, so that the airframe
/// loads use the same inertia as the balance table. Warn when the roll inertia is implausibly small.
fn complete_inertia(c: &Contract, lumps: &mut [Lump], span: f64, issues: &mut Vec<Issue>) {
    let mass: f64 = lumps.iter().map(|l| l.mass).sum();
    let mut cg = [0.0; 3];
    for l in lumps.iter() {
        cg = add(cg, l.at.map(|v| v * l.mass / mass));
    }
    let mut model = [0.0; 3];
    for l in lumps.iter() {
        let r = sub(l.at, cg);
        let r2 = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
        for a in 0..3 {
            model[a] += l.mass * (r2 - r[a] * r[a]) + l.own[a];
        }
    }
    let d = c.directional.as_ref();
    let given = [
        d.and_then(|d| d.ixx_kgm2),
        c.longitudinal.as_ref().and_then(|l| l.iyy_kgm2),
        d.and_then(|d| d.izz_kgm2),
    ];
    for a in 0..3 {
        let extra = given[a].map_or(0.0, |g| (g - model[a]).max(0.0));
        for l in lumps.iter_mut() {
            l.own[a] += extra * l.mass / mass;
        }
        model[a] += extra;
    }
    let radius = (model[0] / mass).sqrt();
    if radius < 0.1 * 0.5 * span && !issues.iter().any(|i| i.path == "mass.items") {
        issues.push(warn(
            "mass.items",
            format!("the roll radius of gyration of the mass model is only {radius:.2} m, so the roll accelerations of the one-sided ground cases, and the airframe loads from them, are far too large"),
            "Give wing masses with spanwise ranges or outboard positions, or directional.ixx_kgm2.",
        ));
    }
}

/// True for the conditions that are a complete equilibrium of the airplane standing or moving on its
/// wheels; the others load one unit or one point and stay local.
fn is_complete(k: &Computed) -> bool {
    let c = &k.case.clause;
    let local = c.starts_with("23.507") || c.starts_with("25.519") || c.starts_with("25.487");
    let up: f64 = k.case.legs.iter().map(|l| l.vertical_n).sum::<f64>() + k.lift_n;
    !local && up >= 0.999 * k.weight_n
}

/// Carry every complete ground case into the wing and the fuselage. `None` without a wing.
pub(crate) fn compute(c: &Contract, all: &[Computed], gear: &GearPoints) -> Option<AirframeLoads> {
    let wing = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing)?;
    let pf = Planform::new(wing, 0.40);
    let dy = pf.s / STRIPS as f64;
    let ys: Vec<f64> = (0..STRIPS).map(|k| (k as f64 + 0.5) * dy).collect();
    // Landing speeds: the incompressible load shape, without the twist's zero-lift load.
    let density = lift_density(c, wing, &pf, &ys, 0.0);
    let total: f64 = density.iter().sum();
    let lift = ys
        .iter()
        .zip(&density)
        .map(|(&y, &d)| (y, pf.x_le(y) + 0.25 * pf.chord(y), d / total))
        .collect();
    let fus = c.fuselage.as_ref();
    let mut issues = Vec::new();
    if fus.is_none() {
        issues.push(warn(
            "fuselage",
            "no [fuselage]: the ground cases are not carried into the fuselage, and every load off the centreline goes to the wing",
            "Add [fuselage] with length_m, max_width_m, max_height_m and pressurised.",
        ));
    }
    let st = Structure {
        c,
        wing: Wing { pf, lift },
        name: wing.name.clone(),
        half_width: fus.map_or(0.0, |f| 0.5 * f.max_width_m),
    };
    for l in c.gear.iter().flat_map(|g| &g.legs) {
        let [x, y, _] = l.position_m;
        let on_wing = l
            .attach
            .map_or(st.side_of(y).is_some(), |a| a == GearAttach::Wing);
        let (le, chord) = (
            st.wing.pf.x_le(y.abs()),
            st.wing.pf.chord(y.abs().min(st.wing.pf.s)),
        );
        if l.attach.is_none() && on_wing && (x < le - 0.25 * chord || x > le + 1.25 * chord) {
            issues.push(warn(
                "gear.legs.attach",
                format!("leg '{}' is taken as wing-mounted from its distance to the centreline, but it is well outside the wing chord there", l.name),
                "Set attach = \"fuselage\" or \"wing\" on the leg.",
            ));
        }
    }
    let conds = conditions(c);
    let mut models: BTreeMap<&str, Vec<Lump>> = BTreeMap::new();
    let mut local_only: Vec<String> = Vec::new();
    let mut solved: Vec<(&Computed, Balanced)> = Vec::new();
    for k in all {
        if !is_complete(k) {
            if !local_only.contains(&k.case.clause) {
                local_only.push(k.case.clause.clone());
            }
            continue;
        }
        let Some(cond) = conds.iter().find(|x| x.name == k.condition) else {
            continue;
        };
        let lumps = models.entry(cond.name.as_str()).or_insert_with(|| {
            let mut lumps = st.lumps(cond);
            complete_inertia(c, &mut lumps, wing.span_m, &mut issues);
            lumps
        });
        solved.push((k, balance(&st, k, lumps, gear)));
    }
    // Common fuselage stations: even ones plus both sides of every load point.
    let mut xs: Vec<f64> = Vec::new();
    if fus.is_some() {
        let points: Vec<f64> = solved
            .iter()
            .flat_map(|(_, b)| fuselage_points(&st, b))
            .map(|p| p.at[0])
            .collect();
        let lo = points.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = points.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if lo.is_finite() {
            xs.extend((0..=FUS_STATIONS).map(|i| lo + (hi - lo) * i as f64 / FUS_STATIONS as f64));
            for x in points {
                xs.extend([x - 1e-6, x + 1e-6]);
            }
        }
        xs.sort_by(f64::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() < 1e-7);
    }
    let etas: Vec<f64> = (0..WING_STATIONS)
        .map(|i| i as f64 / (WING_STATIONS - 1) as f64)
        .collect();
    let mut wing_env: Vec<Vec<Range>> = etas.iter().map(|&e| ranges(WING_NAMES, e)).collect();
    let mut fus_env: Vec<Vec<Range>> = xs.iter().map(|&x| ranges(FUS_NAMES, x)).collect();
    let mut cases = Vec::new();
    for (k, b) in &solved {
        let name = if k.condition == crate::ground::FULL_LOAD {
            k.case.label.clone()
        } else {
            format!("{}, condition {}", k.case.label, k.condition)
        };
        for (i, &eta) in etas.iter().enumerate() {
            for (side, tag) in [(1.0, "right"), (-1.0, "left")] {
                let s = wing_section(&st, b, side, eta * st.wing.pf.s);
                update(
                    &mut wing_env[i],
                    s.values(),
                    &format!("{name} ({tag} wing)"),
                );
            }
        }
        let mut max = [0.0_f64; 6];
        if fus.is_some() {
            let points = fuselage_points(&st, b);
            for (i, &x) in xs.iter().enumerate() {
                let v = fuselage_section(&points, x, b.cg[2]).values();
                for (m, v) in max.iter_mut().zip(v) {
                    *m = m.max(v.abs());
                }
                update(&mut fus_env[i], v, &name);
            }
        }
        let (mut f, mut m) = ([0.0; 3], [0.0; 3]);
        for p in &b.points {
            f = add(f, p.f);
            m = add(m, add(p.m, cross(sub(p.at, b.cg), p.f)));
        }
        let norm = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        cases.push(AirframeCase {
            label: name,
            condition: k.condition.clone(),
            clause: k.case.clause.clone(),
            load_factor: b.load_factor,
            angular_accel_rad_s2: b.accel,
            right_root: wing_section(&st, b, 1.0, 0.0),
            left_root: wing_section(&st, b, -1.0, 0.0),
            fuselage_max: FuselageSection {
                axial_n: max[0],
                shear_v_n: max[1],
                shear_l_n: max[2],
                bending_v_nm: max[3],
                bending_l_nm: max[4],
                torsion_nm: max[5],
            },
            closure_force: norm(f) / k.weight_n,
            closure_moment: norm(m) / (k.weight_n * st.wing.pf.s),
        });
    }
    let assumptions = vec![
        "Rigid airplane; inertia loads -m g n - m (a x r) on every mass item, with the load factor n from the external loads and the angular acceleration a from the full inertia tensor of the distributed mass items (it can differ from the balance table, which uses the point masses or the given inertias).".to_string(),
        "Items with a spanwise range are spread on both wings in proportion to chord; items and gear legs outboard of half the fuselage width are on the wing unless gear.legs.attach says otherwise; the rest is on the fuselage.".to_string(),
        if crate::wing::uses_weissinger(c, wing) {
            "Wing lift of the landing cases is spread by Weissinger's incompressible additional load (the twist's zero-lift load is not added) with its resultant through the CG.".to_string()
        } else {
            "Wing lift of the landing cases is spread as in the flight loads (Schrenk or aero.sectional) with its resultant through the CG.".to_string()
        },
        "Each gear load enters the structure with its moment from where the case applies it (axle or ground contact point); the wing loads reach the fuselage as one force and moment at the wing root on the elastic axis.".to_string(),
        "Limit loads. The elastic response of the airframe (25.473(c)(4)) is not included.".to_string(),
    ];
    Some(AirframeLoads {
        wing_surface: wing.name.clone(),
        fuselage_included: fus.is_some(),
        cases,
        wing: wing_env.into_iter().flatten().collect(),
        fuselage: fus_env.into_iter().flatten().collect(),
        local_only,
        assumptions,
        issues,
    })
}

impl AirframeLoads {
    /// The largest and smallest value of each wing quantity over all stations.
    pub fn wing_extremes(&self) -> Vec<Range> {
        extremes(&self.wing, &WING_NAMES)
    }

    /// The largest and smallest value of each fuselage quantity over all stations.
    pub fn fuselage_extremes(&self) -> Vec<Range> {
        extremes(&self.fuselage, &FUS_NAMES)
    }

    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::json;
        let ranges = |r: &[Range]| {
            r.iter()
                .map(|r| {
                    json!({"quantity": r.quantity, "station": r.station, "max": r.max,
                        "max_case": r.max_case, "min": r.min, "min_case": r.min_case})
                })
                .collect::<Vec<_>>()
        };
        let six = |names: [&str; 6], v: [f64; 6]| {
            names
                .iter()
                .zip(v)
                .map(|(n, v)| (n.to_string(), json!(v)))
                .collect::<serde_json::Map<_, _>>()
        };
        json!({
            "wing_surface": self.wing_surface,
            "fuselage_included": self.fuselage_included,
            "local_only": self.local_only,
            "assumptions": self.assumptions,
            "wing_envelope": ranges(&self.wing),
            "fuselage_envelope": ranges(&self.fuselage),
            "cases": self.cases.iter().map(|c| json!({
                "label": c.label, "condition": c.condition, "clause": c.clause,
                "load_factor": c.load_factor, "angular_accel_rad_s2": c.angular_accel_rad_s2,
                "right_wing_root": six(WING_NAMES, c.right_root.values()),
                "left_wing_root": six(WING_NAMES, c.left_root.values()),
                "fuselage_max_abs": six(FUS_NAMES, c.fuselage_max.values()),
                "closure_force": c.closure_force, "closure_moment": c.closure_moment,
            })).collect::<Vec<_>>(),
        })
    }
}

fn extremes(all: &[Range], names: &[&'static str; 6]) -> Vec<Range> {
    names
        .iter()
        .filter_map(|&q| {
            let set: Vec<&Range> = all.iter().filter(|r| r.quantity == q).collect();
            let hi = set.iter().max_by(|a, b| a.max.total_cmp(&b.max))?;
            let lo = set.iter().min_by(|a, b| a.min.total_cmp(&b.min))?;
            Some(Range {
                quantity: q,
                station: if hi.max.abs() >= lo.min.abs() {
                    hi.station
                } else {
                    lo.station
                },
                max: hi.max,
                max_case: hi.max_case.clone(),
                min: lo.min,
                min_case: lo.min_case.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coupled_inertia_solve() {
        // j a = m with a = (1, 2, 3).
        let j = [[4.0, 0.0, -1.0], [0.0, 5.0, 0.0], [-1.0, 0.0, 6.0]];
        let a = solve(j, [1.0, 10.0, 17.0]);
        for (a, w) in a.iter().zip([1.0, 2.0, 3.0]) {
            assert!((a - w).abs() < 1e-12);
        }
        // No roll inertia: no roll acceleration, the other axes unaffected.
        let a = solve(
            [[0.0; 3], [0.0, 5.0, 0.0], [0.0, 0.0, 6.0]],
            [7.0, 5.0, 6.0],
        );
        assert_eq!(a[0], 0.0);
        assert!((a[1] - 1.0).abs() < 1e-12 && (a[2] - 1.0).abs() < 1e-12);
    }
}

crate::cite_fields! {
    Range { max_case, min_case }
    AirframeCase { label, condition, clause }
    AirframeLoads { cases, wing, fuselage, local_only, assumptions, issues }
}
