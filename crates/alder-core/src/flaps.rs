//! Flaps-extended flight conditions, 14 CFR 23.345(a)-(c) and 25.345(a), (d) (25.345 read from printed pp. 430-431: n = 2.0, 25 ft/s gust (a rational dynamic analysis is required, so ALDER gives a preliminary quasi-static estimate), 1.5 g at maximum take-off weight (d)).
//!
//! Read from the printed pages of the 1 Jan 2017 edition (govinfo PDF pp. 44-45, printed 220-221):
//! with the high-lift devices extended at VF the airplane is designed for symmetric manoeuvres to a
//! positive limit load factor of 2.0 and for positive and negative gusts of 25 ft/s normal to the
//! flight path in level flight (gust load factor of 23.341(c)); VF is at least 1.4 VS or
//! 1.8 VSF, whichever is greater (VS the clean stall speed, VSF the stall speed with flaps fully
//! extended, both at the design weight); thrust, slipstream and pitching acceleration are taken as
//! zero (23.345(c)).
//!
//! These are V-n points and slipstream forces. Airplane loads per flap position, flap mechanism loads
//! and load limiter schedules are in [`crate::highlift`].

use crate::atmosphere::{isa, RHO0};
use crate::contract::{Contract, Issue, Severity, SurfaceKind};
use crate::loading::full_load_first;
use crate::units::*;
use crate::vn::{gust_divisor, gust_load_factor};

#[derive(Clone, Debug, PartialEq)]
pub struct FlapPoint {
    pub label: String,
    pub v_eas_ms: f64,
    pub n: f64,
    pub clause: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FlapDiagram {
    pub condition: String,
    pub mass_kg: f64,
    pub vs_eas_ms: f64,
    pub vsf_eas_ms: f64,
    pub points: Vec<FlapPoint>,
}

/// Propeller slipstream at the extended flaps, 23.345(d): flight speed, shaft power used, thrust and the
/// slipstream velocity and dynamic pressure from actuator-disc momentum theory.
#[derive(Clone, Debug, PartialEq)]
pub struct SlipstreamPoint {
    pub engine: String,
    pub case: String,
    pub clause: String,
    pub v_flight_ms: f64,
    pub power_w: f64,
    pub thrust_n: f64,
    pub v_slip_ms: f64,
    pub q_slip_pa: f64,
    /// Dynamic pressure of the flight speed alone, Pa.
    pub q_flight_pa: f64,
    /// Local flap normal force q_slip * S * CN (N), when the flap area in the slipstream and `aero.cn_flap` are given.
    pub flap_force_n: Option<f64>,
}

/// Assumed propeller efficiency for the thrust (not in the contract).
pub const ASSUMED_PROP_EFFICIENCY: f64 = 0.8;

#[derive(Clone, Debug, PartialEq)]
pub struct FlapResult {
    pub slipstream: Vec<SlipstreamPoint>,
    pub vf_min_eas_ms: f64,
    pub diagrams: Vec<FlapDiagram>,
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

pub fn compute(c: &Contract) -> Result<FlapResult, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c))
}

fn compute_rules(c: &Contract) -> Result<FlapResult, Vec<Issue>> {
    let part25 = c.aircraft.cert_basis.is_part25();
    if !c.aircraft.cert_basis.is_part23() && !part25 {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "flap conditions are implemented for far23 and far25 only",
            "Use cert_basis = \"far23\", \"cs23\", \"far25\" or \"cs25\".",
        )]);
    }
    let mut errs = Vec::new();
    let vf = c.speeds.vf_eas_ms;
    if vf.is_none() {
        errs.push(issue(
            Severity::Error,
            "speeds.vf_eas_ms",
            "missing",
            "Give the design flap speed VF (EAS, m/s); it must be at least 1.4 VS and 1.8 VSF (23.345(b)).",
        ));
    }
    let aero = c.aero.as_ref();
    let cl_land = aero.and_then(|a| a.cl_max_landing);
    if cl_land.is_none() {
        errs.push(issue(
            Severity::Error,
            "aero.cl_max_landing",
            "missing",
            "Give CL max with flaps fully extended; VSF and the flap stall line need it.",
        ));
    }
    let area: f64 = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .map(|s| s.area_m2)
        .sum();
    let span = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .map_or(0.0, |s| s.span_m);
    if area <= 0.0 || span <= 0.0 {
        errs.push(issue(
            Severity::Error,
            "surfaces",
            "no wing",
            "Add the wing to [[surfaces]].",
        ));
    }
    if !errs.is_empty() {
        return Err(errs);
    }
    let (vf, cl_land, aero) = (vf.unwrap(), cl_land.unwrap(), aero.unwrap());
    let cbar = area / span;
    let rho = isa(0.0).density_kgm3 / KGM3_PER_SLUGFT3;
    let mut issues = Vec::new();
    let mut diagrams = Vec::new();
    let mut vf_min: f64 = 0.0;
    let landing_mass_kg = c.aircraft.max_landing_mass_kg.or_else(|| {
        c.mass
            .conditions
            .iter()
            .filter(|k| k.name.to_lowercase().contains("landing"))
            .map(|k| k.mass_kg)
            .reduce(f64::max)
    });
    // The heaviest condition first: it stands for the design (maximum take-off) weight below.
    for cond in full_load_first(c) {
        let ws_pa = cond.mass_kg * G0 / area;
        let vs = (2.0 * ws_pa / (RHO0 * aero.cl_max_clean)).sqrt();
        let vsf = (2.0 * ws_pa / (RHO0 * cl_land)).sqrt();
        let need = (1.4 * vs).max(1.8 * vsf);
        vf_min = vf_min.max(need);
        // The design weight governs VF (23.345(b)): check on the heaviest condition only.
        if !part25 && diagrams.is_empty() && vf + 1e-9 < need {
            issues.push(issue(
                Severity::Error,
                "speeds.vf_eas_ms",
                format!(
                    "VF {:.1} m/s is below the minimum {:.1} m/s (1.4 VS = {:.1}, 1.8 VSF = {:.1}; 23.345(b))",
                    vf,
                    need,
                    1.4 * vs,
                    1.8 * vsf
                ),
                "Raise VF or reduce the flap stall speed.",
            ));
        }
        // 25.335(e)(3) (printed p. 427): VF not less than (i) 1.6 VS1 with take-off flaps at maximum take-off
        // weight, (ii) 1.8 VS1 with approach flaps at maximum landing weight, (iii) 1.8 VS0 with landing
        // flaps at maximum landing weight. Maximum landing weight is aircraft.max_landing_mass_kg, else the
        // heaviest declared condition whose name contains "landing"; without either the heaviest condition
        // bounds it and a shortfall is a warning.
        // (ii) needs an approach-flap CLmax, which the contract has not, and is listed as not checked.
        if part25 && diagrams.is_empty() {
            if let Some(cl_to) = aero.cl_max_takeoff {
                let vs_to = (2.0 * ws_pa / (RHO0 * cl_to)).sqrt();
                if vf + 1e-9 < 1.6 * vs_to {
                    issues.push(issue(
                        Severity::Error,
                        "speeds.vf_eas_ms",
                        format!("VF {:.1} m/s is below 1.6 VS1 = {:.1} m/s with take-off flaps (25.335(e)(3)(i))", vf, 1.6 * vs_to),
                        "Raise VF, or give a higher aero.cl_max_takeoff if the take-off flap stall speed is lower.",
                    ));
                }
            }
            match landing_mass_kg {
                Some(m_land) => {
                    // 25.335(e)(3)(iii): 1.8 VS0 with the flaps in the landing position at maximum landing weight.
                    let vs0 = (2.0 * m_land * G0 / area / (RHO0 * cl_land)).sqrt();
                    if vf + 1e-9 < 1.8 * vs0 {
                        issues.push(issue(
                            Severity::Error,
                            "speeds.vf_eas_ms",
                            format!("VF {:.1} m/s is below 1.8 VS0 = {:.1} m/s at the maximum landing weight {:.0} kg (25.335(e)(3)(iii))", vf, 1.8 * vs0, m_land),
                            "Raise VF, or give a higher aero.cl_max_landing if the landing-flap stall speed is lower.",
                        ));
                    }
                }
                None => {
                    // No landing weight given: the heaviest condition bounds it from above, so a pass
                    // there is a pass at landing weight; only a shortfall needs a warning.
                    if vf + 1e-9 < 1.8 * vsf {
                        issues.push(issue(
                            Severity::Warning,
                            "speeds.vf_eas_ms",
                            format!("VF {:.1} m/s is below 1.8 VS0 = {:.1} m/s (25.335(e)(3)(iii)) evaluated at the heaviest condition; the rule applies at maximum landing weight, which is not in the contract and is lower", vf, 1.8 * vsf),
                            "Give aircraft.max_landing_mass_kg (maximum landing weight), confirm VF against 1.8 VS0 at that weight, or raise VF.",
                        ));
                    }
                }
            }
        }
        let ws_psf = ws_pa / PA_PER_PSF;
        let (n, _, _) = gust_load_factor(
            gust_divisor(c.aircraft.cert_basis),
            ws_psf,
            rho,
            m_to_ft(cbar),
            aero.cl_alpha_per_rad * crate::flight_effects::wing_slope_ratio(c, vf, 0.0),
            ms_to_kt(vf),
            25.0,
        );
        let v_a = vsf * 2.0_f64.sqrt();
        let (c1, c2) = if part25 {
            (
                "25.345(a)(1)",
                "25.345(a)(2) (preliminary quasi-static gust)",
            )
        } else {
            ("23.345(a)(1)", "23.345(a)(2), 23.341(c)")
        };
        let mut pts = vec![
            FlapPoint {
                label: "FA".into(),
                v_eas_ms: v_a,
                n: 2.0,
                clause: c1.into(),
            },
            FlapPoint {
                label: "FF".into(),
                v_eas_ms: vf,
                n: 2.0,
                clause: c1.into(),
            },
            FlapPoint {
                label: "FG+".into(),
                v_eas_ms: vf,
                n,
                clause: c2.into(),
            },
            FlapPoint {
                label: "FG-".into(),
                v_eas_ms: vf,
                n: 2.0 - n,
                clause: c2.into(),
            },
        ];
        if part25 && diagrams.is_empty() {
            pts.push(FlapPoint {
                label: "F1.5".into(),
                v_eas_ms: vf,
                n: 1.5,
                clause: "25.345(d) (1.5 g at maximum take-off weight, flaps in the landing configuration)".into(),
            });
        }
        diagrams.push(FlapDiagram {
            condition: cond.name.clone(),
            mass_kg: cond.mass_kg,
            vs_eas_ms: vs,
            vsf_eas_ms: vsf,
            points: pts,
        });
    }
    issues.push(issue(
        Severity::Warning,
        "flaps",
        if part25 {
            "these are V-n points only: the slipstream and head-on gust conditions of 25.345(b), the en route flap conditions of 25.345(c), the dynamic gust of 25.345(a)(2) and, of 25.335(e), (e)(1) (VF against the recommended operating speed), (e)(2) (automatic flap devices) and (e)(3)(ii) (1.8 VS1 with approach flaps) are not checked here; `alder highlift` covers them per flap position (needs [high_lift])"
        } else {
            "23.345(d): the local flap normal force is q_slip x flap area x CN (needs propulsion.flap_area_in_slipstream_m2 and aero.cn_flap); airplane loads, mechanism and support loads are in `alder highlift` (needs [high_lift])"
        },
        "Check the flaps, their mechanism and their supports separately; local flap and mechanism loads need propeller slipstream data.",
    ));
    // 23.345(d): head-on gust of 25 ft/s with slipstream at 75 % of maximum continuous power, and slipstream at
    // maximum take-off power, with the flaps fully extended at VF. The contract has one power rating: it is used for
    // both (flagged). Momentum theory: T = eta P / V, V_s = sqrt(V^2 + 2 T / (rho A)); the far-wake velocity is used
    // at the flap (conservative against the slipstream at the disc).
    let mut slipstream = Vec::new();
    if !part25 {
        let rho = isa(0.0).density_kgm3;
        for e in &c.propulsion {
            let (Some(pw), Some(d)) = (e.power_w, e.prop_diameter_m) else {
                continue;
            };
            if !matches!(
                e.kind,
                crate::contract::PropulsorKind::Piston
                    | crate::contract::PropulsorKind::Turboprop
                    | crate::contract::PropulsorKind::Electric
            ) {
                continue;
            }
            let area = std::f64::consts::PI * d * d / 4.0;
            for (case, clause, v, p_used) in [
                (
                    "head-on gust 25 ft/s, 75 % of maximum continuous power",
                    "23.345(d)(1)",
                    vf + ft_to_m(25.0),
                    0.75 * pw,
                ),
                (
                    "slipstream at maximum take-off power",
                    "23.345(d)(2)",
                    vf,
                    pw,
                ),
            ] {
                let t = ASSUMED_PROP_EFFICIENCY * p_used / v;
                let vs = (v * v + 2.0 * t / (rho * area)).sqrt();
                slipstream.push(SlipstreamPoint {
                    engine: e.name.clone(),
                    case: case.into(),
                    clause: clause.into(),
                    v_flight_ms: v,
                    power_w: p_used,
                    thrust_n: t,
                    v_slip_ms: vs,
                    q_slip_pa: 0.5 * rho * vs * vs,
                    q_flight_pa: 0.5 * rho * v * v,
                    flap_force_n: e
                        .flap_area_in_slipstream_m2
                        .zip(aero.cn_flap)
                        .map(|(a, cn)| 0.5 * rho * vs * vs * a * cn),
                });
            }
        }
        if slipstream.is_empty() {
            issues.push(issue(
                Severity::Warning,
                "propulsion",
                "23.345(d) slipstream not computed: no propeller engine with power_w and prop_diameter_m",
                "Give power_w and prop_diameter_m on each propeller [[propulsion]] entry.",
            ));
        }
    }
    Ok(FlapResult {
        slipstream,
        vf_min_eas_ms: vf_min,
        diagrams,
        assumptions: vec![
            "Sea-level density; the flap gust slope is the clean whole-aircraft lift slope (flaps raise it, so this is unconservative for the gust point).".to_string(),
            "Thrust, slipstream and pitching acceleration are zero (23.345(c)).".to_string(),
            "FA is where the flap stall line meets n = 2.0.".to_string(),
            format!("23.345(d) slipstream: actuator-disc momentum theory, propeller efficiency {ASSUMED_PROP_EFFICIENCY} (assumed), sea-level density; the contract's one power rating stands for both maximum continuous (x 0.75) and take-off power; the far-wake velocity is used at the flap."),
        ],
        issues,
    })
}

pub fn to_json(r: &FlapResult) -> String {
    use serde_json::json;
    let v = json!({
        "vf_min_eas_ms": r.vf_min_eas_ms, "assumptions": r.assumptions,
        "slipstream": r.slipstream.iter().map(|p| json!({"engine": p.engine, "case": p.case, "clause": p.clause,
            "v_flight_ms": p.v_flight_ms, "power_w": p.power_w, "thrust_n": p.thrust_n,
            "v_slip_ms": p.v_slip_ms, "q_slip_pa": p.q_slip_pa, "q_flight_pa": p.q_flight_pa,
            "flap_force_n": p.flap_force_n})).collect::<Vec<_>>(),
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "diagrams": r.diagrams.iter().map(|d| json!({
            "condition": d.condition, "mass_kg": d.mass_kg, "vs_eas_ms": d.vs_eas_ms,
            "vsf_eas_ms": d.vsf_eas_ms,
            "points": d.points.iter().map(|p| json!({"label": p.label, "v_eas_ms": p.v_eas_ms,
                "n": p.n, "clause": p.clause})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    FlapPoint { label, clause }
    FlapDiagram { points }
    SlipstreamPoint { case, clause }
    FlapResult { slipstream, diagrams, assumptions, issues }
}
crate::cs_result!(FlapResult);
