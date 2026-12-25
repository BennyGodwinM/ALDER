//! Zero fuel in the wing with a structural reserve fuel condition: 14 CFR 23.343(c) (commuter) and
//! 25.343(a)-(b)(1). Read from the rendered printed pages of the 1 Jan 2017 edition (Part 23 p. 220,
//! Part 25 p. 430).
//!
//! The reserve fuel items (`[structural_reserve_fuel]`) are fixed mass items, so every loading
//! condition of the flight loads carries at least the reserve: the reserve is the minimum fuel weight
//! condition of the rule. This module computes the other half, the airplane with no fuel at all in
//! the wing: Part 23 at 90 % of the manoeuvre load factors and 85 % of the gust velocities, Part 25
//! at a manoeuvre load factor of +2.25 and 85 % of the gust velocities.
//!
//! Wing fuel is every fuel item spread along the wing (`spanwise`) or placed off the centreline
//! within the wing semi-span.
//!
//! 25.343(b)(1)(ii) also asks for the gust and turbulence conditions of 25.341 at 85 %: they are the
//! discrete gust of `alder gust` and the continuous turbulence of `alder turbulence` run for the
//! zero-wing-fuel airplane, with every increment scaled by 0.85 (both are linear in the gust speed).
//!
//! The horizontal and vertical tail loads (with the same factors on the manoeuvre load factor of the pitch
//! manoeuvres and on the gust velocities) and the fuselage flight load cases are computed for the same
//! zero-wing-fuel airplane.
//!
//! EASA: CS 23.343(c) (CS-23 Amendment 4, PDF p. 34, ACJ 23.343(c) p. 177) and CS 25.343 (CS-25
//! Amendment 28, pp. 226-227) state the same factors and conditions.
//!
//! Not computed, because they are not load calculations: the fatigue evaluation and the flutter,
//! deformation and vibration requirements of 23.343(c)(2)-(3) and 25.343(b)(2)-(3).

use crate::atmosphere::RHO0;
use crate::contract::{Category, CertBasis, Contract, Issue, MassGroup, SurfaceKind};
use crate::fuselage::FuselageCase;
use crate::tail::TailLoads;
use crate::units::G0;
use crate::vn::{err, warn, PointKind, VnResult};
use crate::wing::WingLoads;

/// 23.343(c)(1)(i): fraction of the manoeuvring load factors.
pub const PART23_MANEUVER_FRACTION: f64 = 0.90;
/// 25.343(b)(1)(i): manoeuvring load factor with zero fuel in the wing.
pub const PART25_MANEUVER_N: f64 = 2.25;
/// 23.343(c)(1)(ii) and 25.343(b)(1)(ii): fraction of the gust velocities.
pub const GUST_FRACTION: f64 = 0.85;

/// A 25.341 increment over 1 g with zero wing fuel, already at 85 %.
#[derive(Clone, Debug, PartialEq)]
pub struct ReserveIncrement {
    /// "25.341(a) rigid", "25.341(a) dynamic" or "25.341(b) continuous turbulence" (CS ones on a
    /// CS basis).
    pub method: String,
    pub condition: String,
    /// "B", "C", "CD" or "D".
    pub point: String,
    pub v_eas_ms: f64,
    pub quantity: String,
    pub unit: String,
    /// Positive and negative (the models are linear).
    pub increment: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReserveResult {
    pub part: &'static str,
    pub reserve_mass_kg: f64,
    pub minutes: f64,
    /// Names of the wing fuel items removed.
    pub wing_fuel_items: Vec<String>,
    pub wing_fuel_kg: f64,
    /// The V-n points at the reduced load factors (zero wing fuel).
    pub vn: VnResult,
    pub wing: WingLoads,
    /// Part 25: the 25.341 gust and turbulence increments at 85 %.
    pub increments: Vec<ReserveIncrement>,
    /// Tail loads of the zero-wing-fuel airplane; `None` when they cannot be computed (see `not_computed`).
    pub tail: Option<TailLoads>,
    /// Fuselage flight cases of the same airplane; empty without `[fuselage]`.
    pub fuselage: Vec<FuselageCase>,
    pub not_computed: Vec<String>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

/// Indices of the mass items that are fuel in the wing.
pub fn wing_fuel_items(c: &Contract) -> Vec<usize> {
    let Some(wing) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing) else {
        return Vec::new();
    };
    c.mass
        .items
        .iter()
        .enumerate()
        .filter(|(_, it)| it.group == MassGroup::Fuel)
        .filter(|(_, it)| match &it.spanwise {
            Some(s) => s.surface == wing.name,
            None => {
                let y = it.position_m[1].abs();
                y > 0.01 && y <= wing.span_m / 2.0
            }
        })
        .map(|(i, _)| i)
        .collect()
}

/// Scale the points of the clean V-n diagrams of the zero-wing-fuel airplane to the reduced values.
fn reduce(vn: &mut VnResult, part25: bool) {
    let part = if part25 {
        "25.343(b)(1)"
    } else {
        "23.343(c)(1)"
    };
    for d in &mut vn.diagrams {
        let vd = d.points.iter().map(|p| p.v_eas_ms).fold(0.0, f64::max);
        let points = std::mem::take(&mut d.points);
        for mut p in points {
            match p.kind {
                PointKind::Gust => p.n = 1.0 + GUST_FRACTION * (p.n - 1.0),
                PointKind::Maneuver if !part25 => {
                    p.n *= PART23_MANEUVER_FRACTION;
                    // The stall-line points move down the stall line.
                    if p.label == "A" || p.label == "G" {
                        p.v_eas_ms *= PART23_MANEUVER_FRACTION.sqrt();
                    }
                }
                PointKind::Maneuver => {
                    if p.n <= 0.0 {
                        continue;
                    }
                    p.n = PART25_MANEUVER_N;
                    if p.label == "A" {
                        p.v_eas_ms = (d.vs1_eas_ms * PART25_MANEUVER_N.sqrt()).min(vd);
                    }
                }
            }
            p.clause = format!("{part}, {}", p.clause);
            p.governs = true;
            d.points.push(p);
        }
    }
}

fn why(e: &[Issue]) -> String {
    e.iter()
        .map(|i| format!("{}: {}", i.path, i.message))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Compute the zero-wing-fuel conditions.
pub fn compute(c: &Contract) -> Result<ReserveResult, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c))
}

fn compute_rules(c: &Contract) -> Result<ReserveResult, Vec<Issue>> {
    let part25 = c.aircraft.cert_basis.is_part25();
    if !c.aircraft.cert_basis.is_part23() && !part25 {
        return Err(vec![err(
            "aircraft.cert_basis",
            "the reserve fuel conditions are implemented for far23, cs23, far25 and cs25 only",
            "Use cert_basis = \"far23\", \"cs23\", \"far25\" or \"cs25\".",
        )]);
    }
    if !part25 && c.aircraft.category != Category::Commuter {
        return Err(vec![err(
            "aircraft.category",
            "23.343(c) applies to commuter category airplanes only",
            "Remove [structural_reserve_fuel], or use category = \"commuter\".",
        )]);
    }
    let Some(res) = &c.structural_reserve_fuel else {
        return Err(vec![err(
            "structural_reserve_fuel",
            "missing: no reserve fuel condition is selected, so the flight loads run down to zero fuel at full load factors and nothing is reduced",
            "Add [structural_reserve_fuel] with the reserve fuel items to select one.",
        )]);
    };
    let fuel = wing_fuel_items(c);
    if fuel.is_empty() {
        return Err(vec![err(
            "mass.items",
            "no fuel item in the wing (spread along it with `spanwise`, or off the centreline)",
            "Give the wing fuel a `spanwise` range, or remove [structural_reserve_fuel].",
        )]);
    }
    let reserve_mass_kg = c
        .mass
        .items
        .iter()
        .filter(|it| res.items.contains(&it.name))
        .map(|it| it.mass_kg)
        .sum();
    let wing_fuel_items: Vec<String> = fuel.iter().map(|&i| c.mass.items[i].name.clone()).collect();
    let wing_fuel_kg = fuel.iter().map(|&i| c.mass.items[i].mass_kg).sum();
    let mut dry = c.clone();
    dry.structural_reserve_fuel = None;
    // Zero mass rather than removal, so declared loadings and envelope cases keep their item names.
    for &i in &fuel {
        dry.mass.items[i].mass_kg = 0.0;
    }
    let mut vn = crate::vn::compute(&dry)?;
    reduce(&mut vn, part25);
    // The reduced manoeuvring factors: the wing's manoeuvre point at VC, the pitch manoeuvres and
    // 23.423(b) take them from the limits, not from the points.
    let mut limits = vn.clone();
    if part25 {
        limits.n_pos = PART25_MANEUVER_N;
    } else {
        limits.n_pos *= PART23_MANEUVER_FRACTION;
        limits.n_neg *= PART23_MANEUVER_FRACTION;
    }
    let wing = crate::wing::compute(&dry, &limits)?;
    let mut issues: Vec<Issue> = vn
        .issues
        .iter()
        .chain(&wing.issues)
        .filter(|i| i.severity == crate::contract::Severity::Error)
        .cloned()
        .collect();
    if res.minutes > 45.0 {
        issues.push(warn(
            "structural_reserve_fuel.minutes",
            "a structural reserve fuel may not exceed 45 minutes of operation",
            "Reduce the reserve fuel.",
        ));
    }
    let mut not_computed = vec![if part25 {
        "25.343(b)(2)-(3): fatigue evaluation, flutter, deformation and vibration with zero fuel (not load calculations)".to_string()
    } else {
        "23.343(c)(2)-(3): fatigue evaluation, flutter, deformation and vibration with zero fuel in the wing (not load calculations)".to_string()
    }];
    let increments = if part25 {
        turbulence_increments(&dry, &mut not_computed)
    } else {
        Vec::new()
    };
    let add = |issues: &mut Vec<Issue>, more: &[Issue]| {
        for i in more {
            if !issues.contains(i) {
                issues.push(i.clone());
            }
        }
    };
    let part = if part25 {
        "25.343(b)(1)"
    } else {
        "23.343(c)(1)"
    };
    let tail = match crate::tail::compute_reduced(&dry, &limits, &wing, GUST_FRACTION) {
        Ok(mut t) => {
            add(&mut issues, &t.issues);
            for k in &mut t.cases {
                k.clause = format!("{part}, {}", k.clause);
            }
            for k in &mut t.empennage {
                k.clause = format!("{part}, {}", k.clause);
            }
            Some(t)
        }
        Err(e) => {
            not_computed.push(format!(
                "tail loads of the zero-wing-fuel cases: {}",
                why(&e)
            ));
            None
        }
    };
    let mut fuselage = Vec::new();
    if c.fuselage.is_some() {
        match crate::fuselage::compute(&dry, &wing, tail.as_ref()) {
            Ok(f) => {
                add(&mut issues, &f.issues);
                fuselage = f.cases;
                for k in &mut fuselage {
                    // The wing cases may already carry it, rewritten as a CS citation.
                    if !k.clause.starts_with(part) && !k.clause.starts_with(&format!("CS {part}")) {
                        k.clause = format!("{part}, {}", k.clause);
                    }
                }
            }
            Err(e) => not_computed.push(format!(
                "fuselage loads of the zero-wing-fuel cases: {}",
                why(&e)
            )),
        }
    } else {
        not_computed.push("fuselage loads of the zero-wing-fuel cases: no [fuselage]".to_string());
    }
    // ACJ 23.343(c): where there are tanks outside the wing, the reserve belongs there first.
    let reserve_in_wing = fuel
        .iter()
        .any(|&i| res.items.contains(&c.mass.items[i].name));
    let fuel_elsewhere = c
        .mass
        .items
        .iter()
        .enumerate()
        .any(|(i, it)| it.group == MassGroup::Fuel && !fuel.contains(&i));
    if c.aircraft.cert_basis == CertBasis::Cs23 && reserve_in_wing && fuel_elsewhere {
        issues.push(warn(
            "structural_reserve_fuel.items",
            "ACJ 23.343(c): with fuel tanks in the fuselage and in the wing, as much of the reserve as possible is assumed in the fuselage tanks",
            "Check that the wing part of the reserve could not be carried in the fuselage tanks.",
        ));
    }
    let q_note = format!(
        "Stall-line points use sea-level density {RHO0} kg/m3 and CL max clean; g = {G0} m/s2."
    );
    let assumptions = vec![
        if part25 {
            format!("Zero wing fuel: positive manoeuvre points at n = {PART25_MANEUVER_N}; the V-n gust points of the cases at {GUST_FRACTION} of the preliminary rigid estimate, and separately the 25.341(a) gust and 25.341(b) turbulence increments of `alder gust` and `alder turbulence` at {GUST_FRACTION} (their modelling limits apply).")
        } else {
            format!("Zero wing fuel: manoeuvre load factors at {PART23_MANEUVER_FRACTION} and gust increments at {GUST_FRACTION} of the values of 23.337 and 23.333(c).")
        },
        format!("Tail and fuselage: the same zero-wing-fuel airplane; balancing tail loads at the reduced V-n points, the pitch manoeuvres to n = {:.2}, tail gusts at {GUST_FRACTION} of their velocities, rudder and yaw manoeuvres in full (they have no load factor). The emergency-landing, pressurisation and ground cases are not flight load conditions of this clause and are not repeated; a given longitudinal.iyy_kgm2 or directional.izz_kgm2 is used as it is (give none to have the inertia follow the removed fuel).", limits.n_pos),
        "The reserve fuel items are fixed, so the flight loads of the other commands never go below the reserve; if the reserve itself is in the wing it is removed here too.".to_string(),
        q_note,
    ];
    Ok(ReserveResult {
        part: if part25 { "25" } else { "23" },
        reserve_mass_kg,
        minutes: res.minutes,
        wing_fuel_items,
        wing_fuel_kg,
        vn,
        wing,
        increments,
        tail,
        fuselage,
        not_computed,
        assumptions,
        issues,
    })
}

/// The 25.341(a) and (b) increments of the airplane `dry`, at 85 %.
fn turbulence_increments(dry: &Contract, not_computed: &mut Vec<String>) -> Vec<ReserveIncrement> {
    let mut out = Vec::new();
    let mut push = |method: &'static str,
                    condition: &str,
                    point: &str,
                    v: f64,
                    quantity: &str,
                    unit: &str,
                    value: f64| {
        out.push(ReserveIncrement {
            method: method.to_string(),
            condition: condition.to_string(),
            point: point.to_string(),
            v_eas_ms: v,
            quantity: quantity.to_string(),
            unit: unit.to_string(),
            increment: GUST_FRACTION * value,
        });
    };
    let why = |e: Vec<Issue>| {
        e.first()
            .map_or(String::new(), |i| format!("{}: {}", i.path, i.message))
    };
    match crate::gust25::compute(dry) {
        Ok(g) => {
            // speed points without dynamic loads (unstable with the mode twist)
            not_computed.extend(
                g.issues
                    .iter()
                    .filter(|i| {
                        i.path == "flexible" && i.severity == crate::contract::Severity::Error
                    })
                    .map(|i| format!("25.343(b)(1)(ii) dynamic gust: {}", i.message)),
            );
            for k in &g.rows {
                push(
                    "25.341(a) rigid",
                    &k.condition,
                    &k.label,
                    k.v_eas_ms,
                    "load factor",
                    "-",
                    k.response.dn,
                );
            }
            for d in &g.dynamic {
                for ch in &d.channels {
                    push(
                        "25.341(a) dynamic",
                        &d.condition,
                        &d.label,
                        d.v_eas_ms,
                        ch.flexible.name,
                        ch.flexible.unit,
                        ch.flexible.peak(),
                    );
                }
            }
        }
        Err(e) => not_computed.push(format!(
            "25.343(b)(1)(ii) discrete gust at 85 %: {}",
            why(e)
        )),
    }
    match crate::turbulence::compute(dry, false, true) {
        Ok(t) => {
            for row in &t.rows {
                for ch in &row.channels {
                    push(
                        "25.341(b) continuous turbulence",
                        &row.condition,
                        &row.label,
                        row.v_eas_ms,
                        ch.name,
                        ch.unit,
                        ch.limit_increment,
                    );
                }
            }
        }
        Err(e) => not_computed.push(format!(
            "25.343(b)(1)(ii) continuous turbulence at 85 %: {}",
            why(e)
        )),
    }
    out
}

crate::cite_fields! {
    ReserveIncrement { method }
    ReserveResult { vn, wing, increments, tail, fuselage, not_computed, assumptions, issues }
}
crate::cs_result!(ReserveResult);

pub fn to_json(r: &ReserveResult) -> String {
    use serde_json::json;
    let v = json!({
        "part": r.part, "reserve_mass_kg": r.reserve_mass_kg, "minutes": r.minutes,
        "wing_fuel_items": r.wing_fuel_items, "wing_fuel_kg": r.wing_fuel_kg,
        "cases": r.wing.cases.iter().map(|k| json!({"condition": k.condition, "point": k.point,
            "clause": k.clause, "v_eas_ms": k.v_eas_ms, "n": k.n, "mass_kg": k.mass_kg,
            "tail_load_n": k.tail_load_n, "root_shear_n": k.root.shear_n,
            "root_bending_nm": k.root.bending_nm, "root_torsion_nm": k.root.torsion_nm})).collect::<Vec<_>>(),
        "increments_25_341_at_85_percent": r.increments.iter().map(|k| json!({"method": k.method,
            "condition": k.condition, "point": k.point, "v_eas_ms": k.v_eas_ms,
            "quantity": k.quantity, "unit": k.unit, "increment": k.increment})).collect::<Vec<_>>(),
        "tail_cases": r.tail.iter().flat_map(|t| &t.cases).map(|k| json!({"label": k.label,
            "surface": k.surface, "condition": k.condition, "clause": k.clause, "v_eas_ms": k.v_eas_ms,
            "n": k.n, "total_n": k.total_n})).collect::<Vec<_>>(),
        "empennage": r.tail.as_ref().map(|t| crate::empennage::to_json(&t.empennage)),
        "fuselage_cases": r.fuselage.iter().map(|k| json!({"label": k.label, "condition": k.condition,
            "clause": k.clause, "plane": k.plane, "n": k.n, "max_shear_n": k.max_shear_n,
            "max_shear_x_m": k.max_shear_x_m, "max_bending_nm": k.max_bending_nm,
            "max_bending_x_m": k.max_bending_x_m, "max_torsion_nm": k.max_torsion_nm})).collect::<Vec<_>>(),
        "not_computed": r.not_computed, "assumptions": r.assumptions,
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == crate::contract::Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}
