//! Pressure-cabin combinations and airplane-level emergency-landing conditions, computed with
//! [`crate::fuselage`].
//!
//! Read from the page images of the 1 Jan 2017 editions:
//! * 23.365(a)-(c), (e) (printed p. 222) and 25.365(a)-(c), (e)-(g) (printed pp. 433-434): flight loads
//!   with 0 to the relief setting, the external pressure distribution, landing loads with the landing
//!   differential, sudden release of pressure on floors and bulkheads.
//! * 23.561(c)-(e) (printed p. 238): wheels-up landing, turnover, inverted airplane, engines aft of the cabin.
//! * 23.562(d)(1) (printed pp. 239-240): load factors times `(VS0 / 61 kt)^2`, capped at 79 kt.
//!
//! ALDER adds forces; it does not do the stress combination, and it has no venting model: a
//! decompression differential comes from the designer, or is the whole cabin differential.

use crate::contract::{Category, CertBasis, Contract, GearType, Issue, PropulsorKind, Severity};
use crate::fuselage::FuselageCase;
use crate::loading::conditions;
use crate::units::G0;
use std::f64::consts::PI;

const KT: f64 = 0.514_444_444_444;
const LB: f64 = 0.453_592_37;

/// Flight loads at one station together with the pressure range of 23.365(a) / 25.365(a), limit.
#[derive(Clone, Debug, PartialEq)]
pub struct CombinedStation {
    pub x_m: f64,
    /// Largest |shear| and the algebraic bending range of the symmetric and lateral flight cases here.
    pub shear_n: f64,
    pub bending_max_nm: f64,
    pub bending_min_nm: f64,
    pub lateral_bending_nm: f64,
    /// Axial force on the section at the relief setting (it is zero at zero differential), N.
    pub axial_max_n: f64,
    /// Hoop line load range over 0 to the relief setting with the external pressure, N/m
    /// (negative is collapse).
    pub hoop_max_n_per_m: f64,
    pub hoop_min_n_per_m: f64,
}

/// Pressure to superpose on the landing loads, 23.365(c) / 25.365(c), limit.
#[derive(Clone, Debug, PartialEq)]
pub struct LandingPressure {
    pub x_m: f64,
    pub axial_n: f64,
    pub hoop_n_per_m: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PartitionLoad {
    pub name: String,
    pub clause: String,
    pub delta_p_pa: f64,
    /// True when the differential is the designer's venting result, false for the no-venting bound.
    pub given: bool,
    pub force_n: f64,
    /// Ultimate (25.365(f)) or limit.
    pub ultimate: bool,
}

/// One airplane-level emergency-landing condition, ultimate.
#[derive(Clone, Debug, PartialEq)]
pub struct CrashCase {
    pub label: String,
    pub clause: String,
    pub condition: String,
    /// Forward inertia force (friction or deceleration), N.
    pub longitudinal_n: f64,
    /// Force normal to the ground, N.
    pub normal_n: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CabinLoads {
    pub combined: Vec<CombinedStation>,
    pub landing: Vec<LandingPressure>,
    pub partitions: Vec<PartitionLoad>,
    pub crash_cases: Vec<CrashCase>,
    /// 23.562(d)(1) multiplier on the 23.561(b) factors, 1 when it does not apply.
    pub stall_speed_factor: f64,
}

fn issue(path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

/// Fuselage sections `(x, width, height)`: the stations, or one at mid-length.
pub fn sections_of(c: &Contract) -> Vec<(f64, f64, f64)> {
    let Some(f) = &c.fuselage else {
        return Vec::new();
    };
    if f.stations.is_empty() {
        vec![(0.5 * f.length_m, f.max_width_m, f.max_height_m)]
    } else {
        f.stations
            .iter()
            .map(|s| (s.x_m, s.width_m, s.height_m))
            .collect()
    }
}

/// External pressure `(min, max, 1 g)` at `x`, linear between the given stations and constant outside.
pub fn external_at(c: &Contract, x: f64) -> (f64, f64, f64) {
    let Some(p) = &c.cabin_pressure else {
        return (0.0, 0.0, 0.0);
    };
    let mut e = p.external.clone();
    e.sort_by(|a, b| a.x_m.total_cmp(&b.x_m));
    let v = |k: &crate::contract::ExternalPressure| {
        [k.min_pa, k.max_pa, k.one_g_pa.unwrap_or(k.min_pa)]
    };
    let (Some(first), Some(last)) = (e.first(), e.last()) else {
        return (0.0, 0.0, 0.0);
    };
    let r = if x <= first.x_m {
        v(first)
    } else if x >= last.x_m {
        v(last)
    } else {
        let i = e.iter().position(|k| k.x_m > x).unwrap_or(e.len() - 1);
        let (a, b) = (&e[i - 1], &e[i]);
        let t = (x - a.x_m) / (b.x_m - a.x_m);
        let (va, vb) = (v(a), v(b));
        [0, 1, 2].map(|k| va[k] + t * (vb[k] - va[k]))
    };
    (r[0], r[1], r[2])
}

/// 23.562(d)(1): `(VS0 / 61 kt)^2`, capped at 79 kt, for single-engine airplanes and multiengine
/// airplanes of 6,000 lb or less that do not comply with 23.67(a)(1); 1 otherwise.
pub fn stall_speed_factor(c: &Contract, issues: &mut Vec<Issue>) -> f64 {
    if !c.aircraft.cert_basis.is_part23() {
        return 1.0;
    }
    let engines = c
        .propulsion
        .iter()
        .filter(|p| p.kind != PropulsorKind::Apu)
        .count();
    let complies = c
        .emergency_landing
        .as_ref()
        .is_some_and(|e| e.complies_23_67_a1);
    let applies = engines == 1 || (engines > 1 && c.aircraft.mtow_kg <= 6000.0 * LB && !complies);
    if !applies {
        return 1.0;
    }
    let Some(vs0) = c.speeds.vs0_eas_ms else {
        issues.push(issue(
            "speeds.vs0_eas_ms",
            "23.562(d): not checked, VS0 is not given; the 23.561(b) factors are not increased",
            "Give vs0_eas_ms (stalling speed in the landing configuration at maximum weight).",
        ));
        return 1.0;
    };
    let kt = vs0 / KT;
    if kt <= 61.0 {
        1.0
    } else {
        (kt.min(79.0) / 61.0).powi(2)
    }
}

/// Pressure combinations and airplane-level emergency-landing cases.
pub fn compute(
    c: &Contract,
    cases: &[FuselageCase],
    issues: &mut Vec<Issue>,
    assumptions: &mut Vec<String>,
) -> CabinLoads {
    let mut out = CabinLoads {
        stall_speed_factor: 1.0,
        ..CabinLoads::default()
    };
    if !c.aircraft.cert_basis.is_part23() && !c.aircraft.cert_basis.is_part25() {
        return out;
    }
    pressure(c, cases, issues, assumptions, &mut out);
    if c.aircraft.cert_basis.is_part23() {
        crash_cases(c, issues, assumptions, &mut out);
    }
    out
}

fn pressure(
    c: &Contract,
    cases: &[FuselageCase],
    issues: &mut Vec<Issue>,
    assumptions: &mut Vec<String>,
    out: &mut CabinLoads,
) {
    let Some(fus) = c.fuselage.as_ref().filter(|f| f.pressurised) else {
        return;
    };
    let Some(relief) = fus.delta_p_pa else {
        return;
    };
    let part25 = c.aircraft.cert_basis.is_part25();
    let sec = if part25 { "25.365" } else { "23.365" };
    let data = c.cabin_pressure.as_ref();
    if data.is_none_or(|d| d.external.is_empty()) {
        issues.push(issue(
            "cabin_pressure.external",
            format!("{sec}(b): no external pressure distribution given; it is taken as zero"),
            "Give cabin_pressure.external from wind-tunnel or CFD data.",
        ));
    }
    let stations = sections_of(c);
    for &(x, w, h) in &stations {
        let (area, radius) = (PI / 4.0 * w * h, 0.5 * w.max(h));
        let (ext_min, ext_max, _) = external_at(c, x);
        let mut row = CombinedStation {
            x_m: x,
            shear_n: 0.0,
            bending_max_nm: 0.0,
            bending_min_nm: 0.0,
            lateral_bending_nm: 0.0,
            axial_max_n: relief * area,
            hoop_max_n_per_m: (relief - ext_min.min(0.0)) * radius,
            hoop_min_n_per_m: -ext_max.max(0.0) * radius + 0.0,
        };
        for case in cases {
            // The stations on the two sides of a point load bracket the jump.
            let near = case
                .sections
                .iter()
                .map(|s| (s.x_m - x).abs())
                .fold(f64::INFINITY, f64::min);
            for s in case
                .sections
                .iter()
                .filter(|s| (s.x_m - x).abs() <= near + 1e-8)
            {
                row.shear_n = row.shear_n.max(s.shear_n.abs());
                if case.plane == "vertical" {
                    row.bending_max_nm = row.bending_max_nm.max(s.bending_nm);
                    row.bending_min_nm = row.bending_min_nm.min(s.bending_nm);
                } else {
                    row.lateral_bending_nm = row.lateral_bending_nm.max(s.bending_nm.abs());
                }
            }
        }
        out.combined.push(row);
    }
    assumptions.push(format!("{sec}(a), (b): at each station the flight-load envelope acts with any differential from 0 to the relief setting; suction adds to the hoop load and positive external pressure gives the collapse value at zero differential. Stress concentrations, cutouts and fatigue are the stress analysis."));
    match data.and_then(|d| d.landing_delta_p_pa) {
        Some(dp) if dp > 0.0 => {
            for &(x, w, h) in &stations {
                out.landing.push(LandingPressure {
                    x_m: x,
                    axial_n: dp * PI / 4.0 * w * h,
                    hoop_n_per_m: dp * 0.5 * w.max(h),
                });
            }
            assumptions.push(format!("{sec}(c): superpose these on the ground load cases of `alder ground` (0 to the landing differential); ALDER does not build fuselage shear and bending for landing."));
        }
        Some(_) => {}
        None => issues.push(issue(
            "cabin_pressure.landing_delta_p_pa",
            format!("{sec}(c): landing pressure case not computed, the landing differential is not given"),
            "Give cabin_pressure.landing_delta_p_pa (0 if landings are never made pressurised).",
        )),
    }
    let partitions = data.map(|d| d.partitions.as_slice()).unwrap_or_default();
    if partitions.is_empty() {
        issues.push(issue(
            "cabin_pressure.partitions",
            format!("{sec}(e): sudden-release loads on floors and bulkheads not computed, no partitions given"),
            "Add cabin_pressure.partitions (none needed for a single compartment).",
        ));
        return;
    }
    let suction = stations
        .iter()
        .map(|&(x, _, _)| external_at(c, x).0)
        .fold(0.0, f64::min);
    for p in partitions {
        let dp = p.delta_p_pa.unwrap_or(relief - suction);
        out.partitions.push(PartitionLoad {
            name: p.name.clone(),
            clause: if part25 {
                "25.365(e), (f), (g)".into()
            } else {
                "23.365(e)".into()
            },
            delta_p_pa: dp,
            given: p.delta_p_pa.is_some(),
            force_n: dp * p.area_m2,
            ultimate: part25,
        });
    }
    assumptions.push(format!("{sec}(e): pressure force = differential x area, either direction, to be combined with 1 g flight loads; where the differential is not given it is the whole relief differential plus the peak suction (no venting relief). The openings of (e) enter only through your venting analysis.{}", if part25 { " 25.365(f) lets these be ultimate." } else { "" }));
}

fn crash_cases(
    c: &Contract,
    issues: &mut Vec<Issue>,
    assumptions: &mut Vec<String>,
    out: &mut CabinLoads,
) {
    let conds = conditions(c);
    let data = c.emergency_landing.clone().unwrap_or_default();
    let add =
        |out: &mut CabinLoads, label: String, clause: &str, cond: &str, long: f64, normal: f64| {
            out.crash_cases.push(CrashCase {
                label,
                clause: clause.into(),
                condition: cond.into(),
                longitudinal_n: long,
                normal_n: normal,
            })
        };
    if c.gear
        .as_ref()
        .is_some_and(|g| g.kind == GearType::Retractable)
    {
        for k in &conds {
            let w = k.mass_kg * G0;
            add(
                out,
                "wheels-up landing: 3 g down, friction 0.5".into(),
                "23.561(c)",
                &k.name,
                1.5 * w,
                3.0 * w,
            );
        }
    }
    let mut turnover = data.turnover_contact_m.is_none();
    match data.turnover_contact_m {
        Some(p) => {
            for k in &conds {
                let w = k.mass_kg * G0;
                let (h, d) = (k.cg_m[2] - p[2], k.cg_m[0] - p[0]);
                let over = 9.0 * h > d;
                turnover |= over;
                add(
                    out,
                    format!(
                        "turnover analysis, 9 g forward and 1 g vertical at the failed-nose-strut contact: {}",
                        if over { "turns over" } else { "no turnover" }
                    ),
                    "23.561(d)(1)",
                    &k.name,
                    9.0 * w,
                    w,
                );
            }
            assumptions.push("23.561(d)(1): the airplane turns over when 9 x (CG height above the contact point) exceeds 1 x (CG distance aft of it); every loading condition is checked (your conditions must include the most adverse weight and CG).".into());
        }
        None => issues.push(issue(
            "emergency_landing.turnover_contact_m",
            "23.561(d)(1): turnover analysis not done, so turnover is not shown unlikely and the inverted case is applied",
            "Give emergency_landing.turnover_contact_m, the point touching the ground with the nose strut failed.",
        )),
    }
    if turnover {
        for k in &conds {
            let w = k.mass_kg * G0;
            add(
                out,
                "inverted after turnover: 3 g, friction 0.5".into(),
                "23.561(d)(2)",
                &k.name,
                1.5 * w,
                3.0 * w,
            );
        }
    }
    // 23.561(e)(1), an engine aft of the cabin, is a 14 CFR rule that CS-23 does not have.
    let engines_aft: &[String] = if c.aircraft.cert_basis == CertBasis::Cs23 {
        &[]
    } else {
        &data.engines_aft_of_cabin
    };
    for name in engines_aft {
        let Some(e) = c.propulsion.iter().find(|p| &p.name == name) else {
            continue;
        };
        if e.thrust_n.is_none() {
            issues.push(issue(
                "propulsion.thrust_n",
                format!("23.561(e)(1): takeoff thrust of '{name}' not given; only the 18 g inertia load is included"),
                "Add thrust_n to the propulsor.",
            ));
        }
        add(
            out,
            format!("engine '{name}' aft of cabin: 18 g forward plus takeoff thrust"),
            "23.561(e)(1)(i)",
            "engine",
            18.0 * e.mass_kg * G0 + e.thrust_n.unwrap_or(0.0),
            0.0,
        );
    }
}

/// The upward factor of 23.561(b) after 23.562(d)(1): acrobatic category need not exceed 5.0 g.
pub fn upward_factor(category: Category, basic: f64, multiplier: f64) -> f64 {
    let n = basic * multiplier;
    if category == Category::GaAerobatic && multiplier > 1.0 {
        n.min(5.0_f64.max(basic))
    } else {
        n
    }
}

crate::cite_fields! {
    PartitionLoad { clause }
    CrashCase { label, clause }
    CabinLoads { partitions, crash_cases }
}
