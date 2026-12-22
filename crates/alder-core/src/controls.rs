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
//! * Appendix A to Part 23 (A23.3, A23.11, Figures A3 and A5-A7, Tables 1 and 2; printed pp. 340-350),
//!   the simplified design load criteria for single-engine airplanes of 6,000 lb or less: average
//!   surface loadings `w` of the tail (Figure A5), aileron, flap and tab (Figure A6), the chordwise
//!   distributions of Figure A7, the parabolic elevator and rudder loading of A23.11(c)(1)(v) and the
//!   chordwise shapes of Table 2 (printed p. 344 as a graphic), with the Table 2 note that multiplies
//!   the loadings by (V selected / V minimum)^2. The 12 lb/ft2 floor of the graphs is read from the
//!   figures (digitised).
//!
//! The flight-condition loads of 23.391 and 25.391, control system loads, tabs, secondary controls and
//! 25.415(e)-(g) are in [`crate::hinge`]. The tie-down condition of 23.415(c) is not modelled here.
//! Estimates that are not in the regulation are listed in `assumptions`.

use crate::atmosphere::RHO0;
use crate::contract::{
    Category, Contract, ControlKind, ControlSurface, Issue, Severity, Surface, SurfaceKind,
};
use crate::hinge::FlightLoads;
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
    /// Aileron wheel only: limit single tangential force, 1.25 x the couple force (footnote 3 to
    /// 23.397(b), footnote 1 to 25.397(c)), from the maximum and the minimum force.
    pub single_tangential_max_n: Option<f64>,
    pub single_tangential_min_n: Option<f64>,
    /// The values are couple forces: torque = force x wheel diameter.
    pub wheel_couple: bool,
}

/// One Appendix A (A23.11) surface loading on one piece.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceLoading {
    pub surface: String,
    pub kind: ControlKind,
    pub clause: String,
    pub case: String,
    /// Average surface loading `w` of the figure, Pa.
    pub w_bar_pa: f64,
    /// Load on one piece, N (sign: positive in the direction of positive `P2`, see the case text).
    pub force_n: f64,
    /// Hinge moment of one piece, N m, where the appendix prints a chordwise distribution.
    pub hinge_moment_nm: Option<f64>,
    /// A23.11(b): the factor by which the limit pilot forces reduced this loading (the values above
    /// include it); `None` when they did not.
    pub pilot_limit_factor: Option<f64>,
    pub pieces: u32,
    /// The "other side" of an unsymmetrical horizontal tail loading.
    pub unsymmetrical: bool,
}

/// The simplified criteria of Appendix A to Part 23 applied to the control surfaces.
#[derive(Clone, Debug, PartialEq)]
pub struct AppendixA {
    /// Positive manoeuvring limit load factor of Table 1.
    pub n1: f64,
    /// Design maximum weight over wing area, lb/ft2.
    pub ws_psf: f64,
    /// Minimum design speeds of Figure A3 used by the Table 2 note (m/s EAS).
    pub va_min_ms: f64,
    pub vc_min_ms: f64,
    pub vf_min_ms: f64,
    /// Table 2 note factor on the tail, aileron and tab loadings (the higher of the VA and VC ratios
    /// squared, not below 1) and on the flap loading (VF ratio squared, not below 1).
    pub speed_factor: f64,
    pub flap_speed_factor: f64,
    pub cases: Vec<SurfaceLoading>,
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
    /// Part 23 only: the Appendix A loadings, when the airplane meets A23.1.
    pub appendix_a: Option<AppendixA>,
    /// Why Appendix A was or was not applied (Part 23 only).
    pub appendix_a_note: Option<String>,
    /// Flight-condition loads, control systems, tabs and secondary controls.
    pub flight: FlightLoads,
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

/// CS 23.397(b) footnote 1: the factor on the maximum forces above 2,268 kg, linear to 1.18 at
/// 5,670 kg (1.35 at 8,618 kg for commuters). The flag is true beyond the end mass.
pub fn cs23_force_factor(mass_kg: f64, commuter: bool) -> (f64, bool) {
    let (end_kg, f_end) = if commuter {
        (8618.0, 1.35)
    } else {
        (5670.0, 1.18)
    };
    if mass_kg <= 2268.0 {
        (1.0, false)
    } else if mass_kg >= end_kg {
        (f_end, mass_kg > end_kg)
    } else {
        (
            1.0 + (f_end - 1.0) * (mass_kg - 2268.0) / (end_kg - 2268.0),
            false,
        )
    }
}

/// Limit pilot forces as CS 23.397(b) prints them, in newton (they are the 14 CFR pound values
/// rounded).
pub fn cs23_pilot_forces(factor: f64) -> Vec<PilotForce> {
    let mut rows = pilot_forces(false, factor);
    let cs = [
        (Some(298.0), Some(178.0)),
        (Some(222.0), Some(178.0)),
        (Some(743.0), Some(445.0)),
        (Some(890.0), Some(445.0)),
        (None, Some(445.0)),
        (Some(890.0), Some(667.0)),
    ];
    for (row, (max, min)) in rows.iter_mut().zip(cs) {
        row.max_n = max.map(|f| f * factor);
        row.min_n = min;
        row.dual_max_n = row.max_n.map(|f| 0.75 * f);
    }
    rows
}

/// Side-stick forces of CS 25.397(d), listed for every CS-25 aeroplane because the contract does
/// not say which cockpit controls it has.
fn cs25_side_stick_forces() -> Vec<PilotForce> {
    [
        ("side-stick pitch, handle to stops (if fitted)", 890.0),
        ("side-stick roll, handle to stops (if fitted)", 445.0),
        ("side-stick pitch, all other parts (if fitted)", 556.0),
        ("side-stick roll, all other parts (if fitted)", 222.0),
    ]
    .into_iter()
    .map(|(control, max_n)| PilotForce {
        control: control.to_string(),
        clause: "25.397(d)".to_string(),
        max_n: Some(max_n),
        min_n: None,
        dual_max_n: None,
        single_tangential_max_n: None,
        single_tangential_min_n: None,
        wheel_couple: false,
    })
    .collect()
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
                single_tangential_max_n: max_n.filter(|_| wheel).map(|f| 1.25 * f),
                single_tangential_min_n: min.filter(|_| wheel).map(|f| 1.25 * f * N_PER_LBF),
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
    crate::basis::finish(c, compute_rules(c))
}

fn compute_rules(c: &Contract) -> Result<ControlLoads, Vec<Issue>> {
    let part25 = c.aircraft.cert_basis.is_part25();
    if !c.aircraft.cert_basis.is_part23() && !part25 {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "control surface loads are implemented for far23 and far25 only",
            "Use cert_basis = \"far23\", \"cs23\", \"far25\" or \"cs25\".",
        )]);
    }
    let part = if part25 { "25" } else { "23" };
    let mut issues = Vec::new();
    let (appendix_a, appendix_a_note) = if part25 {
        (None, None)
    } else {
        let (a, n) = appendix_a(c, &mut issues);
        (a, Some(n))
    };
    let mut assumptions = Vec::new();

    // Pilot forces and the Part 23 weight scaling.
    let w_lb = c.aircraft.mtow_kg / KG_PER_LB;
    let commuter = c.aircraft.category == Category::Commuter;
    let cs23 = c.aircraft.cert_basis == crate::contract::CertBasis::Cs23;
    let factor = if part25 {
        1.0
    } else if cs23 {
        let (f, beyond) = cs23_force_factor(c.aircraft.mtow_kg, commuter);
        if beyond {
            issues.push(issue(
                Severity::Warning,
                "aircraft.mtow_kg",
                format!(
                    "the design weight {:.0} kg is beyond the {} kg at which footnote 1 to 23.397(b) ends",
                    c.aircraft.mtow_kg,
                    if commuter { "8618" } else { "5670" }
                ),
                "The end factor is held; check the pilot forces with the certifying authority.",
            ));
        }
        f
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
    let pilot = if cs23 {
        cs23_pilot_forces(factor)
    } else {
        pilot_forces(part25, factor)
    };
    let mut pilot = pilot;
    if c.aircraft.cert_basis == crate::contract::CertBasis::Cs25 {
        pilot.extend(cs25_side_stick_forces());
    }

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
        let dynamic = c
            .control_systems
            .iter()
            .find(|s| s.kind == cs.kind)
            .and_then(|s| s.gust_dynamic_factor)
            .unwrap_or(1.6);
        let rows = gust_rows(cs.kind, part25);
        if rows.is_empty() {
            // Tabs have their own loads (23.409, 25.409).
            if cs.kind == ControlKind::Tab {
                continue;
            }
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
                system_dynamic_moment_nm: part25.then_some(sys * dynamic),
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
        let mut k = if vertical { 24.0 } else { 12.0 };
        // AMC 23.393(b): high dihedral and V-tail surfaces (CS-23 only).
        if cs23 && !vertical {
            if let Some(nu) = parent(c, cs)
                .map(|p| p.dihedral_deg.abs())
                .filter(|d| *d > 10.0)
            {
                let t = nu.to_radians().tan();
                k = 12.0 * (4.0 - 3.0 / (1.0 + t * t)).sqrt();
                assumptions.push(format!(
                    "AMC 23.393(b): {} is on a surface with {nu:.0} degrees of dihedral, K = 12 sqrt(4 - 3/(1 + tan^2 v)) = {k:.1}.",
                    cs.name
                ));
            }
        }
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

    let mut appendix_a = appendix_a;
    if let Some(a) = appendix_a.as_mut() {
        limit_by_pilot(c, a, &pilot, &mut assumptions);
    }
    let mut flight = crate::hinge::compute(c, part25, &pilot, &ground_gust, appendix_a.as_ref());
    if let Some(a) = &appendix_a {
        cap_tab_loads(c, a, &mut flight.tabs, &mut assumptions);
    }
    issues.append(&mut flight.issues);
    assumptions.append(&mut flight.assumptions);
    let mut not_modelled = flight.not_computed.clone();
    if !part25 {
        not_modelled.push(
            "23.415(c): tie-down (65 knot wind) is listed by `alder ground`, not here; tie-down point loads are not computed".to_string(),
        );
    }
    assumptions.push(format!(
        "Control system limit load = 1.25 x the computed hinge moment ({}).{}",
        if part25 { "25.395(a), 25.415(d)" } else { "23.395" },
        if part25 { "" } else { " A factor as low as 1.0 is allowed with accurate flight-test hinge-moment data (23.395(b)) and is not applied." }
    ));

    Ok(ControlLoads {
        part,
        design_mass_kg: c.aircraft.mtow_kg,
        pilot_weight_factor: factor,
        ground_gust,
        hinge_parallel,
        pilot_forces: pilot,
        appendix_a,
        appendix_a_note,
        flight,
        assumptions,
        not_modelled,
        issues,
    })
}

/// Applicability of Appendix A to Part 23 (A23.1), see [`crate::appendix_a::misfits`].
pub use crate::appendix_a::misfits as appendix_a_misfits;

/// Average surface loadings of Figures A5 and A6 in lb/ft2 for the design maneuvering wing loading
/// `x = n1 W/S` (lb/ft2). The graphs stop at 12 lb/ft2 at low loading (read from the figures).
pub fn average_loading_psf(kind: ControlKind, vertical: bool, x: f64, cn: Option<f64>) -> f64 {
    let w = match kind {
        ControlKind::Elevator | ControlKind::Rudder if vertical => {
            if x < 47.0 {
                3.66 * x.sqrt()
            } else {
                0.534 * x
            }
        }
        ControlKind::Elevator | ControlKind::Rudder => 4.8 + 0.534 * x,
        ControlKind::Aileron => 0.466 * x,
        ControlKind::Flap => 0.64 * x * (cn.unwrap_or(1.6) / 1.6),
        ControlKind::Tab => 0.78 * x * (cn.unwrap_or(0.80) / 0.80),
    };
    w.max(12.0)
}

fn appendix_a(c: &Contract, issues: &mut Vec<Issue>) -> (Option<AppendixA>, String) {
    if c.control_surfaces.is_empty() {
        return (
            None,
            "Appendix A (A23.11) loadings need [[control_surfaces]].".to_string(),
        );
    }
    let why = appendix_a_misfits(c);
    if !why.is_empty() {
        return (
            None,
            format!(
                "Appendix A to Part 23 does not apply (A23.1): {}. Its simplified surface loadings are not computed; the flight-condition hinge moments follow from your own hinge-moment data.",
                why.join("; ")
            ),
        );
    }
    let n1 = crate::appendix_a::n1(c.aircraft.category);
    let s_wing = wing_area(c);
    let ws_psf = c.aircraft.mtow_kg * G0 / s_wing / PA_PER_PSF;
    let x = n1 * ws_psf;
    let acro = c.aircraft.category == Category::GaAerobatic;
    // Figure A3 minimum design speeds (knots) and the Table 2 note.
    let sp = &c.speeds;
    let crate::appendix_a::MinSpeeds {
        va_ms: va_min,
        vc_ms: vc_min,
        vf_ms: vf_min,
        ..
    } = crate::appendix_a::min_speeds(n1, x, sp.vc_eas_ms, sp.vh_eas_ms);
    let va = sp.va_eas_ms.unwrap_or(sp.vs1_eas_ms * n1.sqrt());
    let speed_factor = (va / va_min)
        .powi(2)
        .max((sp.vc_eas_ms / vc_min).powi(2))
        .max(1.0);
    let flap_speed_factor = sp
        .vf_eas_ms
        .map_or(1.0, |vf| (vf / vf_min).powi(2).max(1.0));
    if sp.vf_eas_ms.is_none()
        && c.control_surfaces
            .iter()
            .any(|s| s.kind == ControlKind::Flap)
    {
        issues.push(issue(
            Severity::Warning,
            "speeds.vf_eas_ms",
            format!(
                "no VF: the Appendix A flap loading is at the minimum VF = {:.1} m/s; a higher selected VF raises it by (VF / VF min)^2",
                vf_min
            ),
            "Give speeds.vf_eas_ms.",
        ));
    }
    let mut cases = Vec::new();
    for cs in &c.control_surfaces {
        let Some(par) = parent(c, cs) else { continue };
        let vertical = par.kind == SurfaceKind::Vtail;
        let cn = cs.cn.or(if cs.kind == ControlKind::Flap {
            c.aero.as_ref().and_then(|a| a.cn_flap)
        } else {
            None
        });
        let w_psf = average_loading_psf(cs.kind, vertical, x, cn);
        let factor = if cs.kind == ControlKind::Flap {
            flap_speed_factor
        } else {
            speed_factor
        };
        let w_pa = w_psf * PA_PER_PSF * factor;
        let (clause_fig, label) = match cs.kind {
            ControlKind::Elevator | ControlKind::Rudder => ("A23.11(c)(1), Figure A5", "tail"),
            _ => ("A23.11(c)(1), Figure A6", "surface"),
        };
        let mk = |case: String, f: f64, h: Option<f64>, wf: f64| SurfaceLoading {
            surface: cs.name.clone(),
            kind: cs.kind,
            clause: clause_fig.to_string(),
            case,
            w_bar_pa: w_pa * wf,
            force_n: f,
            hinge_moment_nm: h,
            pilot_limit_factor: None,
            pieces: cs.count,
            unsymmetrical: false,
        };
        match cs.kind {
            ControlKind::Elevator | ControlKind::Rudder => {
                let chord = par.area_m2 / par.span_m;
                let e = cs.mean_chord_m / chord;
                if !(0.0 < e && e < 1.0) {
                    issues.push(issue(
                        Severity::Warning,
                        &format!("control_surfaces.{}", cs.name),
                        format!("chord ratio E = {e:.2} (control chord over the mean chord of '{}') is outside 0..1", par.name),
                        "Check the mean chord aft of the hinge line and the parent surface span and area.",
                    ));
                    continue;
                }
                let sp = cs.area_m2;
                let cf = cs.mean_chord_m;
                let mut rows: Vec<(String, f64, f64)> = Vec::new();
                // A23.11(c)(1)(v): parabolic, three times the mean loading at the control leading edge.
                rows.push((
                    format!("{label} load, parabolic distribution (A23.11(c)(1)(v)), E = {e:.2}"),
                    w_pa * sp,
                    w_pa * sp * cf / 4.0,
                ));
                // Figure A7 at the two ends of the centre-of-pressure range (A23.11(c)(1)(iii)).
                for d in [0.0, 0.5] {
                    let p2 = 2.0 * w_pa * (3.0 * d + e - 1.0);
                    rows.push((
                        format!("{label} load, Figure A7 with the centre of pressure at d' = {d:.1} (P2 = 2w(3d' + E - 1), positive in the direction of w), E = {e:.2}"),
                        p2 * sp / 2.0,
                        p2 * sp * cf / 6.0,
                    ));
                }
                for (case, f, h) in rows {
                    cases.push(mk(case.clone(), f, Some(h), 1.0));
                    if cs.kind != ControlKind::Elevator {
                        continue;
                    }
                    // Table 2, horizontal tail b), and A23.11(c)(2) for the acrobatic category.
                    let (other, clause) = if acro {
                        (
                            0.5,
                            "acrobatic unsymmetrical load, other side 50 percent (A23.11(c)(2))",
                        )
                    } else {
                        (0.65, "unsymmetrical load, other side 65 percent (Table 2)")
                    };
                    let mut k = mk(
                        format!("{clause}: {case}"),
                        other * f,
                        Some(other * h),
                        other,
                    );
                    k.unsymmetrical = true;
                    cases.push(k);
                }
            }
            ControlKind::Aileron => {
                // Table 2 (C): w up to the hinge line, then tapering to zero at the trailing edge.
                let s = cs.area_m2;
                cases.push(mk(
                    "average surface loading, up and down; hinge moment w S cf/6 from the Table 2 (C) shape aft of the hinge line (no balance-area credit)".to_string(),
                    w_pa * s,
                    Some(w_pa * s * cs.mean_chord_m / 6.0),
                    1.0,
                ));
            }
            ControlKind::Flap | ControlKind::Tab => {
                // Table 2 (D): 2w at the leading edge, w at the trailing edge.
                let f = 1.5 * w_pa * cs.area_m2;
                let h = 2.0 / 3.0 * w_pa * cs.area_m2 * cs.mean_chord_m;
                if cs.kind == ControlKind::Flap {
                    for (name, k) in [("up", 1.0), ("down, 0.25 x the up load", 0.25)] {
                        cases.push(mk(
                            format!("flap load {name}, Table 2 (D) shape (2w leading edge, w trailing edge)"),
                            k * f,
                            Some(k * h),
                            1.0,
                        ));
                    }
                } else {
                    cases.push(mk(
                        "tab load up and down, Table 2 (D) shape (2w leading edge, w trailing edge)"
                            .to_string(),
                        f,
                        Some(h),
                        1.0,
                    ));
                }
            }
        }
    }
    (
        Some(AppendixA {
            n1,
            ws_psf,
            va_min_ms: va_min,
            vc_min_ms: vc_min,
            vf_min_ms: vf_min,
            speed_factor,
            flap_speed_factor,
            cases,
        }),
        format!(
            "Appendix A to Part 23 applied (A23.1 criteria met except the ones ALDER cannot check: symmetrical tail airfoils, and no T-tail, V-tail, cruciform, delta, slatted or winglet arrangement unless aircraft.layout says so): n1 = {n1} (Table 1), W/S = {ws_psf:.1} lb/ft2, n1 W/S = {x:.1} lb/ft2. Figure A3 minimum speeds VA {va_min:.1}, VC {vc_min:.1}, VF {vf_min:.1} m/s EAS{}; the Table 2 note multiplies the tail, aileron and tab loadings by {speed_factor:.3} and the flap loading by {flap_speed_factor:.3}. Table 2 (D) is applied with its printed ordinates (2w and w), 1.5 w on average, although the table heading calls w the average loading.",
            if sp.vh_eas_ms.is_none() {
                " (no speeds.vh_eas_ms, so the 0.9 VH relief of VC min is not taken; if it applied the factor would be higher)"
            } else {
                ""
            }
        ),
    )
}

/// A23.11(b): the airloads on a movable surface need not exceed what the maximum limit pilot forces of
/// 23.397(b) (or a stronger autopilot or power device) can obtain, a trim tab set to assist the pilot.
fn limit_by_pilot(c: &Contract, a: &mut AppendixA, pilot: &[PilotForce], notes: &mut Vec<String>) {
    use ControlKind::{Aileron, Elevator, Rudder};
    let q_vd = 0.5 * crate::atmosphere::RHO0 * c.speeds.vd_eas_ms * c.speeds.vd_eas_ms;
    for kind in [Aileron, Elevator, Rudder] {
        let surfaces: Vec<&ControlSurface> = c
            .control_surfaces
            .iter()
            .filter(|s| s.kind == kind)
            .collect();
        if surfaces.is_empty() {
            continue;
        }
        let name = format!("{kind:?}").to_lowercase();
        let limit = c
            .control_systems
            .iter()
            .find(|s| s.kind == kind)
            .and_then(|s| crate::hinge::effort(s, false, pilot).airload_limit);
        let Some(limit) = limit else {
            notes.push(format!("A23.11(b): no pilot-force relief for the {name}: give a [[control_systems]] entry with gearing_m."));
            continue;
        };
        // Largest symmetrical hinge moment of one piece of each surface.
        let largest = |s: &ControlSurface| {
            a.cases
                .iter()
                .filter(|k| k.surface == s.name && !k.unsymmetrical)
                .filter_map(|k| k.hinge_moment_nm)
                .map(f64::abs)
                .fold(0.0, f64::max)
        };
        let all: f64 = surfaces.iter().map(|s| largest(s) * s.count as f64).sum();
        let assist: f64 = surfaces
            .iter()
            .filter_map(|s| {
                let t = s.hinge.as_ref()?.trim_tab.as_ref()?;
                let ch = t.ch_delta_per_rad * t.max_deflection_deg.to_radians();
                Some(ch.abs() * q_vd * s.area_m2 * s.mean_chord_m * s.count as f64)
            })
            .sum();
        let own: Vec<(String, f64)> = surfaces
            .iter()
            .map(|s| (s.name.clone(), largest(s) * s.count as f64))
            .collect();
        let mut factor = 1.0;
        let mut reduced = false;
        for k in a.cases.iter_mut() {
            let Some((_, mine)) = own.iter().find(|(n, _)| *n == k.surface) else {
                continue;
            };
            // An unsymmetrical loading follows the symmetrical one before it.
            if !k.unsymmetrical {
                let total = k.hinge_moment_nm.unwrap_or(0.0).abs() * k.pieces as f64 + all - mine;
                factor = if total > limit + assist {
                    (limit + assist) / total
                } else {
                    1.0
                };
            }
            if factor < 1.0 {
                k.force_n *= factor;
                k.w_bar_pa *= factor;
                k.hinge_moment_nm = k.hinge_moment_nm.map(|h| h * factor);
                k.pilot_limit_factor = Some(factor);
                reduced = true;
            }
        }
        if reduced {
            notes.push(format!(
                "A23.11(b): the {name} loadings are reduced to what the pilot can obtain, {limit:.0} N m at the hinge{}. The other total tail loads of `alder appendix-a` are not reduced.",
                if assist > 0.0 {
                    format!(" plus {assist:.0} N m of the trim tab set to assist at its largest deflection and VD (conservative)")
                } else {
                    " (no trim tab data: a tab set to assist the pilot would raise it; give [control_surfaces.hinge.trim_tab])".to_string()
                }
            ));
        } else {
            notes.push(format!("A23.11(b): the {name} hinge moments are within the {:.0} N m the pilot can obtain; no reduction.", limit + assist));
        }
    }
}

/// A23.11(b): with a surface limited by the pilot forces, its tab load need not exceed the Table 2 value.
fn cap_tab_loads(
    c: &Contract,
    a: &AppendixA,
    tabs: &mut [crate::hinge::TabLoad],
    notes: &mut Vec<String>,
) {
    let parent_of = |name: &str| {
        c.control_surfaces
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.parent.as_str())
    };
    for t in tabs {
        let limited = a
            .cases
            .iter()
            .any(|k| k.pilot_limit_factor.is_some() && parent_of(&k.surface) == parent_of(&t.tab));
        let table = a
            .cases
            .iter()
            .find(|k| k.surface == t.tab && k.kind == ControlKind::Tab)
            .map(|k| k.force_n.abs());
        if let Some(table) = table {
            if limited && t.normal_force_n > table {
                notes.push(format!(
                    "A23.11(b): the load of tab '{}' is held to the Table 2 value, {table:.0} N (computed {:.0} N).",
                    t.tab, t.normal_force_n
                ));
                if let Some(h) = t.hinge_moment_nm.as_mut() {
                    *h *= table / t.normal_force_n;
                }
                t.normal_force_n = table;
            }
        }
    }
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
            "dual_max_n": p.dual_max_n, "wheel_couple": p.wheel_couple,
            "single_tangential_max_n": p.single_tangential_max_n,
            "single_tangential_min_n": p.single_tangential_min_n})).collect::<Vec<_>>(),
        "aileron_deflections": r.flight.aileron_deflections.iter().map(|d| json!({
            "speed": d.speed, "clause": d.clause, "v_eas_ms": d.v_eas_ms, "delta_deg": d.delta_deg,
            "roll_rate_rad_s": d.roll_rate_rad_s})).collect::<Vec<_>>(),
        "hinge_cases": r.flight.cases.iter().map(|k| json!({
            "surface": k.surface, "clause": k.clause, "condition": k.condition, "v_eas_ms": k.v_eas_ms,
            "q_pa": k.q_pa, "alpha_deg": k.alpha_deg, "delta_deg": k.delta_deg, "pieces": k.pieces,
            "hinge_moment_nm": k.hinge_moment_nm, "normal_force_n": k.normal_force_n,
            "limited": k.limited.as_ref().map(|l| json!({
                "delta_deg": l.delta_deg, "tab_deg": l.tab_deg, "hinge_moment_nm": l.hinge_moment_nm,
                "normal_force_n": l.normal_force_n})),
            "limit_note": k.limit_note})).collect::<Vec<_>>(),
        "control_systems": r.flight.systems.iter().map(|s| json!({
            "name": s.name, "kind": format!("{:?}", s.kind).to_lowercase(), "clause": s.clause,
            "factor": s.factor, "computed_nm": s.computed_nm, "condition": s.condition,
            "cap_nm": s.cap_nm, "floor_nm": s.floor_nm, "design_nm": s.design_nm,
            "governed_by": s.governed_by, "pilot_force_n": s.pilot_force_n,
            "horn_force_n": s.horn_force_n,
            "dual": s.dual.as_ref().map(|d| json!({
                "opposed_each_n": d.opposed_each_n, "same_direction_each_n": d.same_direction_each_n,
                "same_direction_moment_nm": d.same_direction_moment_nm})),
            "ground": s.ground.as_ref().map(|g| json!({
                "static_nm": g.static_nm, "dynamic_factor": g.dynamic_factor,
                "stop_impact_factor": g.stop_impact_factor, "surface_side_nm": g.surface_side_nm,
                "cockpit_side_nm": g.cockpit_side_nm, "gust_lock": g.gust_lock}))})).collect::<Vec<_>>(),
        "tab_loads": r.flight.tabs.iter().map(|t| json!({
            "tab": t.tab, "function": format!("{:?}", t.function).to_lowercase(), "clause": t.clause,
            "condition": t.condition, "v_eas_ms": t.v_eas_ms, "tab_deg": t.tab_deg,
            "normal_force_n": t.normal_force_n, "hinge_moment_nm": t.hinge_moment_nm,
            "pieces": t.pieces})).collect::<Vec<_>>(),
        "secondary_controls": r.flight.secondary.iter().map(|x| json!({
            "name": x.name, "clause": x.clause, "force_n": x.force_n, "torque_nm": x.torque_nm,
            "basis": x.basis})).collect::<Vec<_>>(),
        "special_devices": r.flight.special,
        "appendix_a_note": r.appendix_a_note,
        "appendix_a": r.appendix_a.as_ref().map(|a| json!({
            "n1": a.n1, "ws_psf": a.ws_psf,
            "cases": a.cases.iter().map(|k| json!({
                "surface": k.surface, "kind": format!("{:?}", k.kind).to_lowercase(), "clause": k.clause,
                "case": k.case, "w_bar_pa": k.w_bar_pa, "force_n": k.force_n,
                "hinge_moment_nm": k.hinge_moment_nm, "pilot_limit_factor": k.pilot_limit_factor,
                "pieces": k.pieces})).collect::<Vec<_>>()})),
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    GroundGustCase { clause, position }
    HingeParallelLoad { clause }
    PilotForce { control, clause }
    SurfaceLoading { clause, case }
    AppendixA { cases }
    ControlLoads { ground_gust, hinge_parallel, pilot_forces, appendix_a, appendix_a_note, flight, assumptions, not_modelled, issues }
}
crate::cs_result!(ControlLoads);
