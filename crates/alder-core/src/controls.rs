//! Control surface and control system loads, 14 CFR Part 23 (23.391-23.415, Amdt 23-48 text) and
//! Part 25 (25.391-25.415).
//!
//! Every value below was read from the printed pages of the 1 Jan 2017 edition of 14 CFR (govinfo
//! PDF), rendered as images, not from OCR text:
//!
//! * 23.393 / 25.393 inertia loads parallel to the hinge line, `K W` with K = 24 for vertical and
//!   12 for horizontal surfaces and W the weight of the movable surface (Part 23 pp. 224, Part 25 p. 435).
//! * 23.395 / 25.395 control system loads of at least 125 percent of the computed hinge moments
//!   (a factor as low as 1.0 with accurate flight-test data in Part 23).
//! * 23.397(b) / 25.397(c) limit pilot forces and torques (tables, with the Part 23 weight scaling
//!   of footnote 1).
//! * 23.399 / 25.399 dual control systems: 0.75 of the 23.395 forces, not below the minimum forces.
//! * 23.415 / 25.415 ground gust hinge moments, `H = K c S q` with the K tables of the printed pages
//!   (Part 23 p. 225: `q` from a design speed `14.6 sqrt(W/S) + 14.6` ft/s, at most 88 ft/s; Part 25
//!   p. 436: `H = K (1/2) rho0 V^2 c S` at V = 65 knots, with the 1.25 system factor and the 1.6
//!   dynamic factor of 25.415(d) and (e)).
//!
//! Not modelled (no printed formula, or data ALDER does not hold): hinge moments in the flight
//! conditions of 23.391 and 25.391 (they need the designer's hinge-moment derivatives and the
//! surface angle of attack and deflection in each condition), the pilot-effort limit on the surface
//! load, trim tab effects (23.407, 25.407), tab loads (23.409, 25.409), secondary controls (23.405,
//! 25.405), the tie-down condition of 23.415(c) and system flexibility and impact loads
//! (25.415(e)-(g)). Estimates that are not in the regulation are listed in `assumptions`.

use crate::atmosphere::RHO0;
use crate::contract::{
    Category, CertBasis, Contract, ControlKind, ControlSurface, Issue, Severity, Surface,
    SurfaceKind,
};
use crate::units::*;

const N_PER_LBF: f64 = 4.448_221_615_260_5;
const KG_PER_LB: f64 = 0.453_592_37;
/// Sea-level standard density in slug/ft3, for the 23.415 dynamic pressure in US units.
const RHO0_SLUGFT3: f64 = 1.225 / KGM3_PER_SLUGFT3;

/// One ground-gust hinge-moment case on one piece of one control surface.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundGustCase {
    pub surface: String,
    pub kind: ControlKind,
    pub clause: String,
    /// Position of the controls from the table of 23.415(b) / 25.415(c).
    pub position: String,
    /// Hinge moment factor K; positive tends to depress the surface, negative to raise it. `None`
    /// sign information in the regulation is carried as a magnitude with `either_sign` set.
    pub k: f64,
    /// The table prints the factor without a sign, so the moment may act either way.
    pub either_sign: bool,
    pub v_ms: f64,
    pub q_pa: f64,
    /// Limit hinge moment of one piece, N m.
    pub hinge_moment_nm: f64,
    /// Control system limit load, 1.25 x the hinge moment (23.395(a), 25.415(d)), N m.
    pub system_moment_nm: f64,
    /// Part 25 only: the system moment with the additional 1.6 factor of 25.415(e) (control system
    /// flexible, no rational analysis), N m.
    pub system_dynamic_moment_nm: Option<f64>,
    pub pieces: u32,
}

/// Inertia load parallel to the hinge line of one piece, `K W` (23.393, 25.393).
#[derive(Clone, Debug, PartialEq)]
pub struct HingeParallelLoad {
    pub surface: String,
    pub clause: String,
    pub k: f64,
    pub mass_kg: f64,
    pub force_n: f64,
    pub pieces: u32,
}

/// One row of the limit pilot force table.
#[derive(Clone, Debug, PartialEq)]
pub struct PilotForce {
    pub control: String,
    pub clause: String,
    /// Maximum limit force (N) or, for `wheel_couple`, the couple force whose product with the wheel
    /// diameter D (m) is the torque in N m. `None` where the table prints no maximum.
    pub max_n: Option<f64>,
    pub min_n: Option<f64>,
    /// 0.75 x the maximum: the dual-control opposition force cannot exceed it (23.399(a), 25.399(a)).
    pub dual_max_n: Option<f64>,
    /// The values are couple forces: torque = force x wheel diameter.
    pub wheel_couple: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ControlLoads {
    pub part: &'static str,
    pub design_mass_kg: f64,
    /// Part 23 footnote 1 factor applied to the maximum pilot forces (1.0 at or below 5,000 lb).
    pub pilot_weight_factor: f64,
    pub ground_gust: Vec<GroundGustCase>,
    pub hinge_parallel: Vec<HingeParallelLoad>,
    pub pilot_forces: Vec<PilotForce>,
    pub assumptions: Vec<String>,
    pub not_modelled: Vec<String>,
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

/// Maximum pilot force factor of footnote 1 to 23.397(b): linear from 1.0 at 5,000 lb to 1.18 at
/// 12,500 lb, and for commuter category airplanes linear to 1.35 at 19,000 lb. Beyond the end weights
/// the end factor is held and `beyond` is set.
pub fn part23_force_factor(weight_lb: f64, commuter: bool) -> (f64, bool) {
    if weight_lb <= 5000.0 {
        return (1.0, false);
    }
    let (w_end, f_end) = if commuter {
        (19_000.0, 1.35)
    } else {
        (12_500.0, 1.18)
    };
    if weight_lb >= w_end {
        return (f_end, weight_lb > w_end);
    }
    (
        1.0 + (f_end - 1.0) * (weight_lb - 5000.0) / (w_end - 5000.0),
        false,
    )
}

/// Limit pilot forces, 23.397(b) (`part25 = false`) or 25.397(c), in newton. Wheel rows are couple
/// forces (see [`PilotForce::wheel_couple`]); `factor` scales the Part 23 maxima.
pub fn pilot_forces(part25: bool, factor: f64) -> Vec<PilotForce> {
    // (control, max lbf, min lbf, wheel couple)
    let rows: &[(&str, Option<f64>, Option<f64>, bool)] = if part25 {
        &[
            ("aileron stick", Some(100.0), Some(40.0), false),
            ("aileron wheel (x D)", Some(80.0), Some(40.0), true),
            ("elevator stick", Some(250.0), Some(100.0), false),
            (
                "elevator wheel, symmetrical",
                Some(300.0),
                Some(100.0),
                false,
            ),
            ("elevator wheel, unsymmetrical", None, Some(100.0), false),
            ("rudder pedals", Some(300.0), Some(130.0), false),
        ]
    } else {
        &[
            ("aileron stick", Some(67.0), Some(40.0), false),
            ("aileron wheel (x D)", Some(50.0), Some(40.0), true),
            ("elevator stick", Some(167.0), Some(100.0), false),
            (
                "elevator wheel, symmetrical",
                Some(200.0),
                Some(100.0),
                false,
            ),
            ("elevator wheel, unsymmetrical", None, Some(100.0), false),
            ("rudder pedals", Some(200.0), Some(150.0), false),
        ]
    };
    let clause = if part25 { "25.397(c)" } else { "23.397(b)" };
    rows.iter()
        .map(|&(name, max, min, wheel)| {
            let max_n = max.map(|f| f * factor * N_PER_LBF);
            PilotForce {
                control: name.to_string(),
                clause: clause.to_string(),
                max_n,
                min_n: min.map(|f| f * N_PER_LBF),
                dual_max_n: max_n.map(|f| 0.75 * f),
                wheel_couple: wheel,
            }
        })
        .collect()
}

/// Ground gust cases for one kind: `(position text, K, either_sign)` rows of the K table of 23.415(b)
/// (read from printed p. 225) and 25.415(c) (printed p. 436).
fn gust_rows(kind: ControlKind, part25: bool) -> Vec<(&'static str, f64, bool)> {
    match kind {
        ControlKind::Aileron => {
            if part25 {
                vec![
                    (
                        "control column locked or lashed in mid-position",
                        0.75,
                        true,
                    ),
                    ("ailerons at full throw, depressing moment", 0.50, false),
                    ("ailerons at full throw, raising moment", -0.50, false),
                ]
            } else {
                vec![
                    ("control column locked or lashed in mid-position", 0.75, true),
                    (
                        "ailerons at full throw, + moment on one aileron, - on the other (depressing)",
                        0.50,
                        false,
                    ),
                    (
                        "ailerons at full throw, + moment on one aileron, - on the other (raising)",
                        -0.50,
                        false,
                    ),
                ]
            }
        }
        ControlKind::Elevator => vec![
            ("elevator full down (+, depressing)", 0.75, false),
            ("elevator full up (-, raising)", -0.75, false),
        ],
        ControlKind::Rudder => vec![
            ("rudder in neutral", 0.75, true),
            ("rudder at full throw", 0.75, true),
        ],
        ControlKind::Flap | ControlKind::Tab => Vec::new(),
    }
}

fn wing_area(c: &Contract) -> f64 {
    c.surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .map(|s| s.area_m2)
        .sum()
}

fn parent<'a>(c: &'a Contract, cs: &ControlSurface) -> Option<&'a Surface> {
    c.surfaces.iter().find(|s| s.name == cs.parent)
}

pub fn compute(c: &Contract) -> Result<ControlLoads, Vec<Issue>> {
    let part25 = c.aircraft.cert_basis == CertBasis::Far25;
    if c.aircraft.cert_basis != CertBasis::Far23 && !part25 {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "control surface loads are implemented for far23 and far25 only",
            "Use cert_basis = \"far23\" or \"far25\".",
        )]);
    }
    let part = if part25 { "25" } else { "23" };
    let mut issues = Vec::new();
    let mut assumptions = Vec::new();

    // Pilot forces and the Part 23 weight scaling.
    let w_lb = c.aircraft.mtow_kg / KG_PER_LB;
    let commuter = c.aircraft.category == Category::Commuter;
    let factor = if part25 {
        1.0
    } else {
        let (f, beyond) = part23_force_factor(w_lb, commuter);
        if beyond {
            issues.push(issue(
                Severity::Warning,
                "aircraft.mtow_kg",
                format!(
                    "the design weight {w_lb:.0} lb is beyond the {} lb at which footnote 1 to 23.397(b) ends",
                    if commuter { "19,000" } else { "12,500" }
                ),
                "The end factor is held; check the pilot forces with the certifying authority.",
            ));
        }
        f
    };
    let pilot = pilot_forces(part25, factor);

    // Ground gust.
    let mut ground_gust = Vec::new();
    let (v_ms, q_pa) = if part25 {
        let v = 65.0 * MS_PER_KT;
        (v, 0.5 * RHO0 * v * v)
    } else {
        let s = wing_area(c);
        if s <= 0.0 && !c.control_surfaces.is_empty() {
            return Err(vec![issue(
                Severity::Error,
                "surfaces",
                "no wing surface: the wing loading for the 23.415 design speed is undefined",
                "Add a [[surfaces]] entry of kind \"wing\".",
            )]);
        }
        let ws_psf = if s > 0.0 {
            c.aircraft.mtow_kg * G0 / s / PA_PER_PSF
        } else {
            0.0
        };
        let v_fps = (14.6 * ws_psf.sqrt() + 14.6).min(88.0);
        let q_psf = 0.5 * RHO0_SLUGFT3 * v_fps * v_fps;
        assumptions.push(format!(
            "23.415(a)(2): design speed 14.6 sqrt(W/S) + 14.6 = {:.1} ft/s at W/S = {:.1} lb/ft2, limited to 88 ft/s: V = {:.1} ft/s ({:.1} m/s), q = {:.2} lb/ft2 at sea-level density. The regulation says 'not less than'; ALDER uses the lowest permitted speed, so a higher design speed scales the moments with V squared.",
            14.6 * ws_psf.sqrt() + 14.6, ws_psf, v_fps, v_fps * M_PER_FT, q_psf
        ));
        (v_fps * M_PER_FT, q_psf * PA_PER_PSF)
    };
    if part25 {
        assumptions.push(format!(
            "25.415(b): H = K (1/2) rho0 V^2 c S with V = 65 knots ({:.2} m/s) and sea-level standard density {RHO0} kg/m3: q = {:.0} Pa. The 25.415(a) gust may come from any direction; the table gives K for the surface position, so one hinge moment per position is listed.",
            v_ms, q_pa
        ));
    }
    for cs in &c.control_surfaces {
        let rows = gust_rows(cs.kind, part25);
        if rows.is_empty() {
            issues.push(issue(
                Severity::Warning,
                &format!("control_surfaces.{}", cs.name),
                format!(
                    "{:?}s have no hinge moment factor in the ground gust table of {}",
                    cs.kind,
                    if part25 { "25.415(c)" } else { "23.415(b)" }
                ),
                "No ground gust case is listed for this surface; 23.415/25.415 cover ailerons, elevators and rudders.",
            ));
            continue;
        }
        for (pos, k, either) in rows {
            let h = k.abs() * cs.mean_chord_m * cs.area_m2 * q_pa;
            let h = if k < 0.0 { -h } else { h };
            let sys = 1.25 * h;
            ground_gust.push(GroundGustCase {
                surface: cs.name.clone(),
                kind: cs.kind,
                clause: if part25 { "25.415" } else { "23.415" }.to_string(),
                position: pos.to_string(),
                k,
                either_sign: either,
                v_ms,
                q_pa,
                hinge_moment_nm: h,
                system_moment_nm: sys,
                system_dynamic_moment_nm: part25.then_some(sys * 1.6),
                pieces: cs.count,
            });
        }
    }

    // Loads parallel to the hinge line.
    let mut hinge_parallel = Vec::new();
    for cs in &c.control_surfaces {
        let Some(m) = cs.mass_kg else {
            issues.push(issue(
                Severity::Warning,
                &format!("control_surfaces.{}.mass_kg", cs.name),
                "no mass: the load parallel to the hinge line (K W) is not computed for this surface",
                "Give the mass of one piece of the movable surface in kg.",
            ));
            continue;
        };
        let vertical = parent(c, cs).is_some_and(|p| p.kind == SurfaceKind::Vtail)
            || cs.kind == ControlKind::Rudder;
        let k = if vertical { 24.0 } else { 12.0 };
        hinge_parallel.push(HingeParallelLoad {
            surface: cs.name.clone(),
            clause: if part25 { "25.393(b)" } else { "23.393(b)" }.to_string(),
            k,
            mass_kg: m,
            force_n: k * m * G0,
            pieces: cs.count,
        });
    }
    if !hinge_parallel.is_empty() {
        assumptions.push(
            "23.393(b) / 25.393(b): 'in the absence of more rational data' K W with K = 24 for vertical and 12 for horizontal surfaces; W is the weight of one movable piece, so the force acts on the hinges of that piece.".to_string(),
        );
    }
    if c.control_surfaces.is_empty() {
        issues.push(issue(
            Severity::Warning,
            "control_surfaces",
            "no control surfaces given: only the pilot force limits are listed",
            "Add [[control_surfaces]] with area, mean chord and mass aft of the hinge line for the ground gust and hinge-parallel loads.",
        ));
    }

    let mut not_modelled = vec![
        format!("Hinge moments in the flight conditions of {} (the surface loads of the manoeuvre, gust and yaw cases): no printed formula; they need the designer's hinge-moment derivatives and the surface angle and deflection in each condition", if part25 { "25.391" } else { "23.391" }),
        format!("{}: pilot-effort limit on the surface load and the effects of servo mechanisms, tabs and autopilot", if part25 { "25.397(b)" } else { "23.397(a)" }),
        format!("{}: effect of trim tabs on the surface design conditions", if part25 { "25.407" } else { "23.407" }),
        format!("{}: tab loads", if part25 { "25.409" } else { "23.409" }),
        format!("{}: secondary controls (wheel brakes, spoilers, tab controls)", if part25 { "25.405" } else { "23.405" }),
    ];
    if part25 {
        not_modelled.push("25.415(e)-(g): control system flexibility (the 1.6 factor is listed but not applied automatically), control stops and locks, impact loads".to_string());
    } else {
        not_modelled.push(
            "23.415(c): tie-down condition (65 knot wind with the airplane tied down)".to_string(),
        );
    }
    assumptions.push(format!(
        "Control system limit load = 1.25 x the computed hinge moment ({}); a factor as low as 1.0 is allowed with accurate flight-test hinge-moment data (23.395(b)) and is not applied.",
        if part25 { "25.395(a), 25.415(d)" } else { "23.395" }
    ));

    Ok(ControlLoads {
        part,
        design_mass_kg: c.aircraft.mtow_kg,
        pilot_weight_factor: factor,
        ground_gust,
        hinge_parallel,
        pilot_forces: pilot,
        assumptions,
        not_modelled,
        issues,
    })
}

pub fn to_json(r: &ControlLoads) -> String {
    use serde_json::json;
    let v = json!({
        "part": r.part,
        "design_mass_kg": r.design_mass_kg,
        "pilot_weight_factor": r.pilot_weight_factor,
        "assumptions": r.assumptions,
        "not_modelled": r.not_modelled,
        "ground_gust": r.ground_gust.iter().map(|g| json!({
            "surface": g.surface, "kind": format!("{:?}", g.kind).to_lowercase(), "clause": g.clause,
            "position": g.position, "k": g.k, "either_sign": g.either_sign, "v_ms": g.v_ms, "q_pa": g.q_pa,
            "hinge_moment_nm": g.hinge_moment_nm, "system_moment_nm": g.system_moment_nm,
            "system_dynamic_moment_nm": g.system_dynamic_moment_nm, "pieces": g.pieces})).collect::<Vec<_>>(),
        "hinge_parallel": r.hinge_parallel.iter().map(|h| json!({
            "surface": h.surface, "clause": h.clause, "k": h.k, "mass_kg": h.mass_kg,
            "force_n": h.force_n, "pieces": h.pieces})).collect::<Vec<_>>(),
        "pilot_forces": r.pilot_forces.iter().map(|p| json!({
            "control": p.control, "clause": p.clause, "max_n": p.max_n, "min_n": p.min_n,
            "dual_max_n": p.dual_max_n, "wheel_couple": p.wheel_couple})).collect::<Vec<_>>(),
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}
