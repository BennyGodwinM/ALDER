//! Seaplane and amphibian water loads: 14 CFR 23.521-23.537 with Appendix I, and 14 CFR
//! 25.521-25.537 with Appendix B.
//!
//! Read from the printed pages of the 1 Jan 2017 editions (govinfo PDF: Part 23 pp. 234-238 and
//! 366-367, Part 25 pp. 444-448 and 570-572). The K1 and K2 values are those lettered on figure 2,
//! joined by the straight lines the figure draws, so nothing is scaled off a curve. Where the
//! printed text is not usable as printed:
//! * 23.535(d) prints a side component of `0.025 tan beta` and the 2017 print of 25.535(d) has
//!   `3.25 tan beta` (the current 14 CFR 25.535(d) reads 0.25). ALDER uses 0.25 (23.535(e), and the
//!   current 25.535(d)) and reports the printed value beside it.
//! * 23.535(f) and 25.535(f) define VS0 in knots but give no unit factor; ALDER evaluates the drag
//!   and side forces with VS0 as a speed in consistent units (dynamic pressure).
//! * 23.535(d) and 25.535(d) say "0.75 times the load specified in paragraph (a)", which gives no
//!   load; the step load of (b) is used.
//! * 25.525(b) (2017) points to 25.533(b); Amendment 25-148 corrected it to 25.533(c).
//! * 23.533(b)(2) and 25.533(b)(2): the pressure at the beginning of the flare is that of the
//!   unflared bottom there, Pk (1 - 0.25 y / b) on the straight line of figure 3 (0.75 Pk is its
//!   value at the chine, not at the flare). The contract does not say where the flare begins, so
//!   the upper bound Pk is listed.
//!
//! Input is `[water]` of the contract. Without it nothing is computed. The alternative routes of
//! 23.521(b) and 25.521(b) (rational analysis, ANC-3) are not modelled.
//!
//! Axes: x aft, y right, z up. Vertical is positive up, drag positive aft. Pitching moments are
//! about the centre of gravity, nose up positive.

use crate::contract::{
    BottomStation, CertBasis, Contract, Issue, Severity, Water, WaterArrangement,
};
use crate::loading::{full_load_first, Condition};
use crate::units::*;

const LB_PER_KG: f64 = 2.204_622_621_848_776;
const N_PER_LBF: f64 = 4.448_221_615_260_5;
const PA_PER_PSI: f64 = N_PER_LBF / (0.0254 * 0.0254);

/// 23.527(b)(2): empirical seaplane operations factor (raised to give a step load factor of 2.33).
pub const C1: f64 = 0.012;
/// 23.527(b)(2): minimum step landing load factor.
pub const MIN_STEP_LOAD_FACTOR: f64 = 2.33;
/// 23.531: take-off operations factor.
pub const CTO: f64 = 0.004;
/// 23.533(b)(1): keel pressure factor.
pub const C2: f64 = 0.00213;
/// 23.533(b)(2): flared chine pressure factor.
pub const C3: f64 = 0.0016;
/// 23.535(b): auxiliary float load factor.
pub const C5: f64 = 0.0053;
/// 23.535(f): drag and side force coefficients of an immersed float.
pub const CX: f64 = 0.133;
pub const CY: f64 = 0.106;
/// Sea water (kg/m3), assumed when `water.water_density_kgm3` is absent.
pub const ASSUMED_WATER_DENSITY: f64 = 1025.0;

/// 23.527(a)(1): step landing load factor. VS0 in knots, dead rise in degrees, W in pounds.
pub fn step_load_factor(c1: f64, vs0_kt: f64, deadrise_deg: f64, w_lb: f64) -> f64 {
    c1 * vs0_kt * vs0_kt / (deadrise_deg.to_radians().tan().powf(2.0 / 3.0) * w_lb.cbrt())
}

/// 23.527(b)(2): C1, not less than the value that gives a step load factor of 2.33.
pub fn operations_factor(vs0_kt: f64, step_deadrise_deg: f64, w_lb: f64) -> f64 {
    C1.max(C1 * MIN_STEP_LOAD_FACTOR / step_load_factor(C1, vs0_kt, step_deadrise_deg, w_lb))
}

/// 23.527(a)(2): the bow and stern factor `K1 / (1 + rx^2)^(2/3)`.
pub fn station_factor(k1: f64, rx: f64) -> f64 {
    k1 / (1.0 + rx * rx).powf(2.0 / 3.0)
}

/// Figure 2, K1 (vertical loads): 1.5 at the bow falling to 1.0 at the CG, 1.0 to the step;
/// 0.375 aft of the step rising to 1.0 at the stern post. The CG must be forward of the step.
pub fn k1(x: f64, bow: f64, cg: f64, step: f64, stern: f64) -> f64 {
    if x <= step {
        if x < cg {
            1.5 - 0.5 * (x - bow) / (cg - bow)
        } else {
            1.0
        }
    } else {
        0.375 + 0.625 * (x - step) / (stern - step)
    }
}

/// Figure 2, K2 (bottom pressures) on the forebody: 2.0 at the bow, 0.75 at half the forebody,
/// 1.0 at the step.
pub fn k2_forebody(x: f64, bow: f64, step: f64) -> f64 {
    let s = (x - bow) / (step - bow);
    if s <= 0.5 {
        2.0 - 2.5 * s
    } else {
        0.75 + 0.5 * (s - 0.5)
    }
}

/// Figure 2, K2 on the afterbody: 0.5 aft of the step rising to 1.0 at the stern post.
pub fn k2_afterbody(x: f64, step: f64, stern: f64) -> f64 {
    0.5 + 0.5 * (x - step) / (stern - step)
}

/// 23.531: take-off inertia load factor.
pub fn takeoff_load_factor(vs1_kt: f64, step_deadrise_deg: f64, w_lb: f64) -> f64 {
    step_load_factor(CTO, vs1_kt, step_deadrise_deg, w_lb)
}

/// 23.535(b): auxiliary float load in pounds, before the three-displacements limit.
pub fn float_load_lbf(vs0_kt: f64, w_lb: f64, beta_s_deg: f64, ry: f64) -> f64 {
    C5 * vs0_kt * vs0_kt * w_lb.powf(2.0 / 3.0)
        / (beta_s_deg.to_radians().tan().powf(2.0 / 3.0) * (1.0 + ry * ry).powf(2.0 / 3.0))
}

/// One hull or main float landing load.
#[derive(Clone, Debug, PartialEq)]
pub struct LandingCase {
    pub clause: String,
    pub label: String,
    /// Loading condition the case belongs to.
    pub condition: String,
    /// Airplane mass (kg). For twin floats the loads are for one float at half this mass.
    pub mass_kg: f64,
    pub cg_x_m: f64,
    /// Water reaction load factor nw of the matching symmetrical case.
    pub n_w: f64,
    pub c1: f64,
    pub k1: f64,
    pub rx: f64,
    pub deadrise_deg: f64,
    /// Point of application of the upward load: x, and z of the keel if given.
    pub x_m: f64,
    pub z_m: Option<f64>,
    /// Local angle of the keel line (deg, positive rising aft), if keel heights are given.
    pub keel_angle_deg: Option<f64>,
    /// Load perpendicular to the keel line (N).
    pub up_n: f64,
    /// Its fore-and-aft (aft positive) and vertical components, if the keel line is known.
    pub fx_aft_n: Option<f64>,
    pub fz_up_n: Option<f64>,
    /// Side load (N), zero in symmetrical cases, directed inboard.
    pub side_n: f64,
    /// Side load application point (y from the plane of symmetry of the hull or float, z),
    /// midway between keel and chine, if the chine geometry is given.
    pub side_point_yz_m: Option<[f64; 2]>,
    /// Pitching moment of the upward load about the CG (N m), nose up positive.
    pub pitch_moment_nm: f64,
    /// Twin floats, bow and stern: upward load with K1 reduced to 0.8 (23.527(c)), for the
    /// carry-through and seaplane structure only.
    pub reduced_up_n: Option<f64>,
}

/// 23.531: the take-off condition.
#[derive(Clone, Debug, PartialEq)]
pub struct Takeoff {
    pub clause: String,
    pub mass_kg: f64,
    pub vs1_eas_ms: f64,
    pub deadrise_deg: f64,
    /// Downward inertia load factor, wing lift zero.
    pub n: f64,
}

/// Bottom pressures at one station (23.533).
#[derive(Clone, Debug, PartialEq)]
pub struct PressureStation {
    /// "forebody", "afterbody" or "auxiliary float".
    pub body: String,
    pub x_m: f64,
    pub k2: f64,
    pub deadrise_deg: f64,
    pub keel_deadrise_deg: f64,
    pub flared: bool,
    /// Local pressure at the keel (Pa).
    pub keel_pa: f64,
    /// Flared bottom only: local pressure at the beginning of the flare (Pa). The upper bound,
    /// the keel pressure: the unflared pressure there is between 0.75 and 1 times it.
    pub flare_start_pa: Option<f64>,
    /// Local pressure at the chine (Pa).
    pub chine_pa: f64,
    /// Distributed symmetrical pressure, uniform from keel to chine (Pa). The unsymmetrical
    /// case has this on one side and half of it on the other.
    pub distributed_pa: f64,
}

/// One auxiliary float load (23.535).
#[derive(Clone, Debug, PartialEq)]
pub struct FloatCase {
    pub clause: String,
    pub label: String,
    pub x_m: f64,
    /// Component in the plane of symmetry of the float, perpendicular to the keel (or, immersed,
    /// vertical), N.
    pub up_n: f64,
    pub side_n: f64,
    pub aft_n: f64,
    /// Angle of the keel line used (deg, positive rising aft), if given.
    pub keel_angle_deg: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FloatLoads {
    pub y_m: f64,
    pub ry: f64,
    pub roll_radius_m: f64,
    /// Dead rise used, not below the 15 degrees of 23.535(b).
    pub beta_s_deg: f64,
    /// L of 23.535(b) from the formula (N).
    pub formula_load_n: f64,
    /// Three times the weight of the water displaced by the submerged float (N).
    pub limit_load_n: f64,
    /// L used: the lower of the two.
    pub load_n: f64,
    /// Side component of 23.535(d) with the coefficient as printed (N).
    pub printed_d_side_n: f64,
    pub cases: Vec<FloatCase>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WaterLoads {
    /// "23" or "25".
    pub part: &'static str,
    pub arrangement: WaterArrangement,
    pub design_landing_mass_kg: f64,
    pub takeoff_mass_kg: f64,
    pub vs0_eas_ms: f64,
    /// Wing lift during impact as a fraction of the weight (23.525(d)).
    pub lift_fraction: f64,
    pub pitch_radius_m: f64,
    pub landing: Vec<LandingCase>,
    pub takeoff: Takeoff,
    pub pressures: Vec<PressureStation>,
    pub aux_float: Option<FloatLoads>,
    /// 23.537: design loads from test data, as given.
    pub seawing: Vec<crate::contract::SeawingLoad>,
    /// Clauses that were not computed, with the reason.
    pub not_computed: Vec<String>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

impl WaterLoads {
    /// The text whose 535(d) side coefficient [`FloatLoads::printed_d_side_n`] applies.
    pub fn printed_d_source(&self) -> String {
        // The current 14 CFR 25.535(d) reads 0.25; only the older print has 3.25.
        if self.part == "25" {
            "The 2017 print of 25.535(d)".to_owned()
        } else {
            format!("{}.535(d) as printed", self.part)
        }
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

fn error(path: &str, msg: impl Into<String>, act: impl Into<String>) -> Vec<Issue> {
    vec![issue(Severity::Error, path, msg, act)]
}

/// Linear interpolation of a station value at x; clamped outside the stations.
fn interp(st: &[BottomStation], x: f64, f: impl Fn(&BottomStation) -> f64) -> f64 {
    let i = st.partition_point(|s| s.x_m < x);
    if i == 0 {
        f(&st[0])
    } else if i == st.len() {
        f(&st[st.len() - 1])
    } else {
        let (a, b) = (&st[i - 1], &st[i]);
        f(a) + (f(b) - f(a)) * (x - a.x_m) / (b.x_m - a.x_m)
    }
}

/// Keel height and slope at x from the stations on the same side of the step as `aft` says.
/// The keel jumps at the step, so the two sides are never joined.
fn keel(st: &[BottomStation], step: f64, aft: bool, x: f64) -> Option<(f64, f64)> {
    let pts: Vec<(f64, f64)> = st
        .iter()
        .filter(|s| (s.x_m > step) == aft)
        .filter_map(|s| s.keel_z_m.map(|z| (s.x_m, z)))
        .collect();
    if pts.len() < 2 {
        return None;
    }
    let i = pts.partition_point(|p| p.0 < x).clamp(1, pts.len() - 1);
    let (a, b) = (pts[i - 1], pts[i]);
    let slope = (b.1 - a.1) / (b.0 - a.0);
    Some((a.1 + slope * (x - a.0), slope))
}

/// Point midway between keel and chine at x: (half of the half breadth, z).
fn side_point(st: &[BottomStation], x: f64) -> Option<[f64; 2]> {
    if st
        .iter()
        .any(|s| s.keel_z_m.is_none() || s.chine_z_m.is_none() || s.chine_half_beam_m.is_none())
    {
        return None;
    }
    let b = interp(st, x, |s| s.chine_half_beam_m.unwrap_or(0.0));
    let zk = interp(st, x, |s| s.keel_z_m.unwrap_or(0.0));
    let zc = interp(st, x, |s| s.chine_z_m.unwrap_or(0.0));
    Some([0.5 * b, 0.5 * (zk + zc)])
}

struct Weight {
    name: String,
    mass_kg: f64,
    cg_m: [f64; 3],
}

/// Weights and centres of gravity for the landing cases (23.523): the design landing mass at the
/// forward and aft CG, and every loading condition not above it.
fn weights(c: &Contract, derived: &[Condition], design_kg: f64) -> Vec<Weight> {
    let all: Vec<Weight> = derived
        .iter()
        .map(|k| Weight {
            name: k.name.clone(),
            mass_kg: k.mass_kg,
            cg_m: k.cg_m,
        })
        .chain(c.mass.conditions.iter().map(|k| Weight {
            name: k.name.clone(),
            mass_kg: k.mass_kg,
            cg_m: k.cg_m,
        }))
        .collect();
    let by_x = |a: &&Weight, b: &&Weight| a.cg_m[0].total_cmp(&b.cg_m[0]);
    let mut out: Vec<Weight> = Vec::new();
    let mut push = |w: Weight| {
        if !out
            .iter()
            .any(|o| (o.mass_kg - w.mass_kg).abs() < 0.5 && (o.cg_m[0] - w.cg_m[0]).abs() < 0.005)
        {
            out.push(w);
        }
    };
    for (tag, w) in [
        ("forward CG", all.iter().min_by(by_x)),
        ("aft CG", all.iter().max_by(by_x)),
    ] {
        if let Some(w) = w {
            push(Weight {
                name: format!("design landing, {tag}"),
                mass_kg: design_kg,
                cg_m: w.cg_m,
            });
        }
    }
    for w in all {
        if w.mass_kg <= design_kg * (1.0 + 1e-9) {
            push(w);
        }
    }
    out
}

fn pitch_radius(
    c: &Contract,
    w: &Water,
    full: &Condition,
    issues: &mut Vec<Issue>,
    assumptions: &mut Vec<String>,
) -> Result<f64, Vec<Issue>> {
    if let Some(k) = w.pitch_radius_of_gyration_m {
        return Ok(k);
    }
    if let Some(i) = c.longitudinal.as_ref().and_then(|l| l.iyy_kgm2) {
        let k = (i / c.aircraft.mtow_kg).sqrt();
        assumptions.push(format!(
            "pitch radius of gyration {k:.3} m from longitudinal.iyy_kgm2 at mtow_kg, held for every weight"
        ));
        return Ok(k);
    }
    let i: f64 = full
        .items
        .iter()
        .map(|&(n, mass_kg)| {
            let it = &c.mass.items[n];
            let dx = it.position_m[0] - full.cg_m[0];
            let dz = it.position_m[2] - full.cg_m[2];
            mass_kg * (dx * dx + dz * dz)
                + it.inertia_kgm2.map_or(0.0, |v| v[1]) * full.fraction(c, n)
        })
        .sum();
    let k = (i / full.mass_kg).sqrt();
    if !(k.is_finite() && k > 0.0) {
        return Err(error(
            "water.pitch_radius_of_gyration_m",
            "no pitch inertia can be found in the contract",
            "Give water.pitch_radius_of_gyration_m or longitudinal.iyy_kgm2.",
        ));
    }
    issues.push(issue(
        Severity::Warning,
        "water.pitch_radius_of_gyration_m",
        format!("absent: {k:.3} m computed from mass.items; point masses understate it, which lowers the bow and stern loads"),
        "Give the radius of gyration in pitch from the mass properties.",
    ));
    assumptions.push(format!(
        "pitch radius of gyration {k:.3} m from mass.items (full load), held for every weight"
    ));
    Ok(k)
}

/// Compute the water loads of `[water]`.
pub fn compute(c: &Contract) -> Result<WaterLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c))
}

fn compute_rules(c: &Contract) -> Result<WaterLoads, Vec<Issue>> {
    if c.aircraft.cert_basis == CertBasis::Cs25 {
        return Err(error(
            "aircraft.cert_basis",
            "CS-25 has no water load requirements, so none are computed",
            "Agree a special condition with EASA, or use cert_basis = \"far25\" for the FAA water rules.",
        ));
    }
    let mut issues = Vec::new();
    let mut assumptions = Vec::new();
    let part: &'static str = match c.aircraft.cert_basis {
        CertBasis::Far25 | CertBasis::Cs25 => "25",
        _ => "23",
    };
    if !matches!(
        c.aircraft.cert_basis,
        CertBasis::Far23 | CertBasis::Far25 | CertBasis::Cs23
    ) {
        issues.push(issue(
            Severity::Warning,
            "aircraft.cert_basis",
            format!("is not far23 or far25; the water loads follow 14 CFR Part {part} (2017 text)"),
            "Confirm that these rules are acceptable for your basis.",
        ));
    }
    if c.aircraft.cert_basis == CertBasis::Cs23 {
        assumptions.push(
            "23.527(a)(2): VS0 is squared as in (a)(1); the CS-23 Amendment 4 print of the bow and \
             stern formula has no exponent."
                .into(),
        );
    }
    let Some(w) = &c.water else {
        return Err(error(
            "water",
            "missing, so no water loads are computed",
            "Add [water] with [water.hull] (bow_x_m, step_x_m, stern_x_m and stations).",
        ));
    };
    let errors: Vec<Issue> = crate::contract::validate(c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error && i.path.starts_with("water"))
        .collect();
    if !errors.is_empty() {
        return Err(errors);
    }
    let Some(vs0) = c.speeds.vs0_eas_ms.filter(|v| v.is_finite() && *v > 0.0) else {
        return Err(error(
            "speeds.vs0_eas_ms",
            "needed: the water loads use VS0 (landing flaps, no slipstream)",
            "Give speeds.vs0_eas_ms.",
        ));
    };
    let derived = full_load_first(c);
    let Some(full) = derived.first() else {
        return Err(error("mass", "no mass items", "Add [[mass.items]]."));
    };
    let design_kg = w
        .design_landing_mass_kg
        .or(c.aircraft.max_landing_mass_kg)
        .unwrap_or_else(|| {
            assumptions.push(
                "design landing mass on water = mtow_kg (water.design_landing_mass_kg absent)"
                    .into(),
            );
            c.aircraft.mtow_kg
        });
    let takeoff_kg = w.takeoff_mass_kg.unwrap_or_else(|| {
        assumptions.push(
            "design water take-off mass = mtow_kg (water.takeoff_mass_kg absent, assumed)".into(),
        );
        c.aircraft.mtow_kg.max(design_kg)
    });
    let vs1 = w.vs1_takeoff_eas_ms.unwrap_or_else(|| {
        assumptions.push(
            "VS1 for take-off and bottom pressures = speeds.vs1_eas_ms (water.vs1_takeoff_eas_ms absent; use the take-off flap value)".into(),
        );
        c.speeds.vs1_eas_ms
    });
    let (vs0_kt, vs1_kt) = (ms_to_kt(vs0), ms_to_kt(vs1));
    let twin = w.arrangement == WaterArrangement::TwinFloat;
    // 23.525(c): each float of a twin float seaplane carries half the weight.
    let share = if twin { 0.5 } else { 1.0 };
    if twin {
        assumptions.push(
            "twin floats: each float is a hull at half the airplane weight (23.525(c)), also in the take-off condition; rx uses the airplane pitch radius of gyration; loads are per float".into(),
        );
    }
    assumptions.push(
        "VS0 is used as given at every weight (not rescaled to lighter weights, which raises their load factors)".into(),
    );
    assumptions.push(
        "the hull reference axis of rx is taken as the contract x axis; dead rise, keel and chine are interpolated linearly between stations".into(),
    );
    let pitch_radius_m = pitch_radius(c, w, full, &mut issues, &mut assumptions)?;

    let h = &w.hull;
    let (bow, step, stern) = (h.bow_x_m, h.step_x_m, h.stern_x_m);
    let st = &h.stations;
    let x_bow = bow + (step - bow) / 5.0;
    let x_stern = step + 0.85 * (stern - step);
    let (first, last) = (st[0].x_m, st[st.len() - 1].x_m);
    if first > x_bow + 1e-9 || last < x_stern - 1e-9 || first > step || last < step {
        return Err(error(
            "water.hull.stations",
            format!("cover x = {first:.3} to {last:.3} m; the load points are at x = {x_bow:.3} (bow), {step:.3} (step) and {x_stern:.3} (stern)"),
            "Add stations so that they span all three points.",
        ));
    }
    let beta = |x: f64| interp(st, x, |s| s.deadrise_deg);
    let beta_step = beta(step);

    // Landing load factors, 23.527, and conditions, 23.529.
    let mut landing = Vec::new();
    let mut aft_cg_skipped = false;
    for weight in weights(c, &derived, design_kg) {
        let w_lb = weight.mass_kg * share * LB_PER_KG;
        let c1 = operations_factor(vs0_kt, beta_step, w_lb);
        let cg = weight.cg_m;
        let points: [(&str, &str, f64, bool); 3] = [
            ("step", "(a)(1)", step, false),
            ("bow", "(a)(2)", x_bow, false),
            ("stern", "(a)(3)", x_stern, true),
        ];
        for (kind, para, x_station, aft) in points {
            let is_step = kind == "step";
            if !is_step && cg[0] >= step {
                aft_cg_skipped = true;
                continue;
            }
            let b = beta(x_station);
            let line = keel(st, step, aft, x_station);
            let theta = line.map(|(_, s)| s.atan());
            // The step load passes through the CG, perpendicular to the keel.
            let x = match line {
                // Foot of the normal from the CG on the keel line z(x) = z_step + s (x - step).
                Some((z, s)) if is_step => (cg[0] + s * (cg[2] - z + s * step)) / (1.0 + s * s),
                _ if is_step => cg[0],
                _ => x_station,
            };
            let z = keel(st, step, aft, x).map(|(z, _)| z);
            let (k, rx) = if is_step {
                (1.0, 0.0)
            } else {
                (
                    k1(x, bow, cg[0], step, stern),
                    (x - cg[0]).abs() / pitch_radius_m,
                )
            };
            let n_w = step_load_factor(c1, vs0_kt, b, w_lb) * station_factor(k, rx);
            let f = n_w * w_lb * N_PER_LBF;
            let resolve = |up: f64| {
                let fx = theta.map(|t| -up * t.sin());
                let fz = theta.map(|t| up * t.cos());
                // The step load passes through the CG: no moment.
                let m = if is_step {
                    0.0
                } else {
                    fz.unwrap_or(up) * (cg[0] - x)
                        + match (fx, z) {
                            (Some(fx), Some(z)) => fx * (z - cg[2]),
                            _ => 0.0,
                        }
                };
                (fx, fz, m)
            };
            let mut case =
                |clause: String, label: String, up: f64, side: f64, reduced: Option<f64>| {
                    let (fx_aft_n, fz_up_n, pitch_moment_nm) = resolve(up);
                    landing.push(LandingCase {
                        clause,
                        label,
                        condition: weight.name.clone(),
                        mass_kg: weight.mass_kg,
                        cg_x_m: cg[0],
                        n_w,
                        c1,
                        k1: k,
                        rx,
                        deadrise_deg: b,
                        x_m: x,
                        z_m: z,
                        keel_angle_deg: theta.map(f64::to_degrees),
                        up_n: up,
                        fx_aft_n,
                        fz_up_n,
                        side_n: side,
                        side_point_yz_m: if side > 0.0 { side_point(st, x) } else { None },
                        pitch_moment_nm,
                        reduced_up_n: reduced,
                    });
                };
            let reduced = (twin && !is_step).then_some(0.8 * f);
            case(
                format!("{part}.529{para}"),
                format!("symmetrical {kind} landing"),
                f,
                0.0,
                reduced,
            );
            let side = 0.25 * b.to_radians().tan() * f;
            if !twin {
                case(
                    format!("{part}.529(b)"),
                    format!("unsymmetrical {kind} landing"),
                    0.75 * f,
                    side,
                    None,
                );
            } else if is_step {
                case(
                    format!("{part}.529(c)"),
                    "unsymmetrical landing, float with the side load".into(),
                    0.75 * f,
                    side,
                    None,
                );
                case(
                    format!("{part}.529(c)"),
                    "unsymmetrical landing, other float".into(),
                    0.75 * f,
                    0.0,
                    None,
                );
            }
        }
    }
    if aft_cg_skipped {
        issues.push(issue(
            Severity::Warning,
            "water.hull.step_x_m",
            "a CG is at or aft of the step: figure 2 draws K1 only for a CG forward of it, so bow and stern cases are not computed for that CG",
            "Check the step position and the CG range.",
        ));
    }
    if st.iter().any(|s| s.keel_z_m.is_none()) {
        assumptions.push(
            "where keel heights are not given the loads are stated perpendicular to the keel only, and moments use the whole load as vertical".into(),
        );
    }

    // 23.531 take-off.
    let takeoff = Takeoff {
        clause: format!("{part}.531"),
        mass_kg: takeoff_kg,
        vs1_eas_ms: vs1,
        deadrise_deg: beta_step,
        n: takeoff_load_factor(vs1_kt, beta_step, takeoff_kg * share * LB_PER_KG),
    };

    // 23.533 bottom pressures. C4 = 0.078 C1, with C1 at the design landing weight.
    let c4 = 0.078 * operations_factor(vs0_kt, beta_step, design_kg * share * LB_PER_KG);
    let station = |body: &str, x: f64, k2: f64| {
        let b = beta(x);
        let bk = interp(st, x, |s| s.keel_deadrise_deg.unwrap_or(s.deadrise_deg));
        let flared = (bk - b).abs() > 1e-9;
        pressures_at(body, x, k2, b, bk, flared, vs0_kt, vs1_kt, c4)
    };
    let mut xs: Vec<f64> = st.iter().map(|s| s.x_m).collect();
    xs.extend([bow + 0.5 * (step - bow), step]);
    xs.retain(|&x| x >= first.max(bow) && x <= last.min(stern));
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let mut pressures: Vec<PressureStation> = Vec::new();
    for &x in &xs {
        if x <= step {
            pressures.push(station("forebody", x, k2_forebody(x, bow, step)));
        }
        if x >= step {
            pressures.push(station("afterbody", x, k2_afterbody(x, step, stern)));
        }
    }

    // 23.535 auxiliary floats.
    let mut not_computed = vec![format!(
        "{part}.521(b): a more rational analysis of the water loads is not modelled"
    )];
    let mut aux_float = None;
    match &w.aux_float {
        None => not_computed.push(format!(
            "{part}.535: no [water.aux_float]; auxiliary float loads are not computed"
        )),
        Some(f) => {
            let roll = w.roll_radius_of_gyration_m.or_else(|| {
                let i = c.directional.as_ref().and_then(|d| d.ixx_kgm2)?;
                let k = (i / c.aircraft.mtow_kg).sqrt();
                assumptions.push(format!(
                    "roll radius of gyration {k:.3} m from directional.ixx_kgm2 at mtow_kg"
                ));
                Some(k)
            });
            match roll {
                None => not_computed.push(format!(
                    "{part}.535: no roll radius of gyration (water.roll_radius_of_gyration_m or directional.ixx_kgm2); auxiliary float loads are not computed"
                )),
                Some(roll) => {
                    let rho = w.water_density_kgm3.unwrap_or_else(|| {
                        assumptions.push(format!(
                            "water density {ASSUMED_WATER_DENSITY} kg/m3 (sea water, assumed)"
                        ));
                        ASSUMED_WATER_DENSITY
                    });
                    // The float nearer to a laterally offset CG gives the larger load.
                    let ry = (f.y_m.abs() - full.cg_m[1].abs()).abs() / roll;
                    let beta_s = f.deadrise_deg.max(15.0);
                    let formula =
                        float_load_lbf(vs0_kt, design_kg * LB_PER_KG, beta_s, ry) * N_PER_LBF;
                    let limit = 3.0 * rho * G0 * f.volume_m3;
                    let load = formula.min(limit);
                    let t = beta_s.to_radians().tan();
                    let k = f.submergence_factor.unwrap_or(0.8);
                    let q = 0.5 * rho * f.volume_m3.powf(2.0 / 3.0) * (k * vs0).powi(2);
                    let len = f.step_x_m - f.bow_x_m;
                    let (xs, xb) = (f.bow_x_m + 0.75 * len, f.bow_x_m + 0.25 * len);
                    let case = |para: &str, label: &str, x, up, side, aft, angle| FloatCase {
                        clause: format!("{part}.535{para}"),
                        label: label.into(),
                        x_m: x,
                        up_n: up,
                        side_n: side,
                        aft_n: aft,
                        keel_angle_deg: angle,
                    };
                    let (sa, ba) = (f.step_keel_angle_deg, f.bow_keel_angle_deg);
                    let cases = vec![
                        case("(b)", "step loading", xs, load, 0.0, 0.0, sa),
                        case("(c)", "bow loading", xb, load, 0.0, 0.0, ba),
                        case("(d)", "unsymmetrical step loading", xs, 0.75 * load, 0.25 * t * load, 0.0, sa),
                        case("(e)", "unsymmetrical bow loading", xb, 0.75 * load, 0.25 * t * load, 0.0, ba),
                        case(
                            "(f)",
                            "immersed float",
                            f.bow_x_m + len / 3.0,
                            rho * G0 * f.volume_m3,
                            CY * q,
                            CX * q,
                            None,
                        ),
                    ];
                    // The 2017 print of 23.535(d) has 0.025; that of 25.535(d) and CS 23.535(d) have
                    // 3.25. The current 14 CFR 25.535(d) reads 0.25.
                    let far23_print = part == "23" && c.aircraft.cert_basis != CertBasis::Cs23;
                    let printed = if far23_print { 0.025 } else { 3.25 };
                    let said = if part == "25" {
                        "the 2017 print of 25.535(d) has a side coefficient of 3.25 tan beta, the current text 0.25; 0.25 is used and the 2017 value".to_owned()
                    } else {
                        format!("{part}.535(d) prints a side coefficient of {printed} tan beta; 0.25 is used and the printed value")
                    };
                    issues.push(issue(
                        Severity::Warning,
                        "water.aux_float",
                        format!("{said} is reported beside it"),
                        "Agree the coefficient with your certification authority.",
                    ));
                    // 23.535(g): K2 = 1.0 and the dead rise of (b).
                    let mut p = pressures_at(
                        "auxiliary float",
                        xs,
                        1.0,
                        beta_s,
                        beta_s,
                        f.flared,
                        vs0_kt,
                        vs1_kt,
                        c4,
                    );
                    p.flare_start_pa = f.flared.then_some(p.keel_pa);
                    pressures.push(p);
                    aux_float = Some(FloatLoads {
                        y_m: f.y_m,
                        ry,
                        roll_radius_m: roll,
                        beta_s_deg: beta_s,
                        formula_load_n: formula,
                        limit_load_n: limit,
                        load_n: load,
                        printed_d_side_n: printed * t * load,
                        cases,
                    });
                }
            }
        }
    }
    if pressures.iter().any(|p| p.flared) {
        assumptions.push(
            "flared bottom: where the flare begins is not given, so the pressure there (23.533(b)(2), 25.533(b)(2)) is listed at its upper bound, the keel pressure; the unflared value is Pk (1 - 0.25 y/b), y/b the fraction of the half breadth from keel to chine".into(),
        );
    }
    if w.seawing_loads.is_empty() {
        not_computed.push(format!(
            "{part}.537: seawing loads must be based on test data; none given (water.seawing_loads)"
        ));
    }
    Ok(WaterLoads {
        part,
        arrangement: w.arrangement,
        design_landing_mass_kg: design_kg,
        takeoff_mass_kg: takeoff_kg,
        vs0_eas_ms: vs0,
        lift_fraction: 2.0 / 3.0,
        pitch_radius_m,
        landing,
        takeoff,
        pressures,
        aux_float,
        seawing: w.seawing_loads.clone(),
        not_computed,
        assumptions,
        issues,
    })
}

/// 23.533(b) and (c) at one station; speeds in knots, pressures returned in Pa.
#[allow(clippy::too_many_arguments)]
fn pressures_at(
    body: &str,
    x: f64,
    k2: f64,
    beta_deg: f64,
    keel_deg: f64,
    flared: bool,
    vs0_kt: f64,
    vs1_kt: f64,
    c4: f64,
) -> PressureStation {
    let tan = |a: f64| a.to_radians().tan();
    let keel_pa = C2 * k2 * vs1_kt * vs1_kt / tan(keel_deg) * PA_PER_PSI;
    let chine_pa = if flared {
        C3 * k2 * vs1_kt * vs1_kt / tan(beta_deg) * PA_PER_PSI
    } else {
        0.75 * keel_pa
    };
    PressureStation {
        body: body.into(),
        x_m: x,
        k2,
        deadrise_deg: beta_deg,
        keel_deadrise_deg: keel_deg,
        flared,
        keel_pa,
        flare_start_pa: flared.then_some(keel_pa),
        chine_pa,
        distributed_pa: c4 * k2 * vs0_kt * vs0_kt / tan(beta_deg) * PA_PER_PSI,
    }
}

pub fn to_json(r: &WaterLoads) -> String {
    use serde_json::json;
    let v = json!({
        "part": r.part,
        "arrangement": r.arrangement,
        "design_landing_mass_kg": r.design_landing_mass_kg,
        "takeoff_mass_kg": r.takeoff_mass_kg,
        "vs0_eas_ms": r.vs0_eas_ms,
        "lift_fraction": r.lift_fraction,
        "pitch_radius_of_gyration_m": r.pitch_radius_m,
        "landing": r.landing.iter().map(|l| json!({
            "clause": l.clause, "label": l.label, "condition": l.condition, "mass_kg": l.mass_kg,
            "cg_x_m": l.cg_x_m, "n_w": l.n_w, "c1": l.c1, "k1": l.k1, "rx": l.rx,
            "deadrise_deg": l.deadrise_deg, "x_m": l.x_m, "z_m": l.z_m,
            "keel_angle_deg": l.keel_angle_deg, "up_n": l.up_n, "fx_aft_n": l.fx_aft_n,
            "fz_up_n": l.fz_up_n, "side_n": l.side_n, "side_point_yz_m": l.side_point_yz_m,
            "pitch_moment_nm": l.pitch_moment_nm, "reduced_up_n": l.reduced_up_n,
        })).collect::<Vec<_>>(),
        "takeoff": {"clause": r.takeoff.clause, "mass_kg": r.takeoff.mass_kg,
            "vs1_eas_ms": r.takeoff.vs1_eas_ms, "deadrise_deg": r.takeoff.deadrise_deg, "n": r.takeoff.n},
        "pressures": r.pressures.iter().map(|p| json!({
            "body": p.body, "x_m": p.x_m, "k2": p.k2, "deadrise_deg": p.deadrise_deg,
            "keel_deadrise_deg": p.keel_deadrise_deg, "flared": p.flared, "keel_pa": p.keel_pa,
            "flare_start_pa": p.flare_start_pa, "chine_pa": p.chine_pa,
            "distributed_pa": p.distributed_pa,
        })).collect::<Vec<_>>(),
        "aux_float": r.aux_float.as_ref().map(|f| json!({
            "y_m": f.y_m, "ry": f.ry, "roll_radius_of_gyration_m": f.roll_radius_m,
            "beta_s_deg": f.beta_s_deg, "formula_load_n": f.formula_load_n,
            "limit_load_n": f.limit_load_n, "load_n": f.load_n,
            "printed_d_side_n": f.printed_d_side_n,
            "cases": f.cases.iter().map(|k| json!({
                "clause": k.clause, "label": k.label, "x_m": k.x_m, "up_n": k.up_n,
                "side_n": k.side_n, "aft_n": k.aft_n, "keel_angle_deg": k.keel_angle_deg,
            })).collect::<Vec<_>>(),
        })),
        "seawing_test_loads": r.seawing,
        "not_computed": r.not_computed,
        "assumptions": r.assumptions,
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    LandingCase { clause, label }
    Takeoff { clause }
    FloatCase { clause, label }
    FloatLoads { cases }
    WaterLoads { landing, takeoff, aux_float, not_computed, assumptions, issues }
}
crate::cs_result!(WaterLoads);
