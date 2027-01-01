//! Residual-strength load sets (14 CFR 23.571-23.573, 25.571(b), (e)) and the factors of safety for
//! system failure conditions (25.302).
//!
//! Read from the page images: 23.571-23.573 (1 Jan 2017 edition, printed pp. 240-242), 25.571(b), (e)
//! (printed pp. 450-451) and 25.302 with its Figures 1 and 2 (Federal Register, 27 August 2024,
//! 89 FR 68732-68734; the section is newer than the 2017 edition and the figures are not in the eCFR text).
//!
//! These are loads only: whether the damaged or failed structure carries them is the analysis or test.
//! Wing root and tail loads come from the cases `alder loads` and `alder tail` already compute; pressure
//! loads are axial and hoop loads at the fuselage stations.

use crate::cabin::{external_at, sections_of};
use crate::contract::{CertBasis, Contract, Issue, Severity, SurfaceKind};
use crate::tail::TailLoads;
use crate::wing::WingLoads;
use std::f64::consts::PI;

/// Largest and smallest value of one load over the cases of a set, after the set's factor.
#[derive(Clone, Debug, PartialEq)]
pub struct ResidualRow {
    pub clause: String,
    pub description: String,
    pub quantity: String,
    pub factor: f64,
    pub max: f64,
    pub max_case: String,
    pub min: f64,
    pub min_case: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResidualPressure {
    pub clause: String,
    pub description: String,
    pub x_m: f64,
    pub axial_n: f64,
    pub hoop_n_per_m: f64,
}

/// One load of a 25.302 failure condition.
#[derive(Clone, Debug, PartialEq)]
pub struct FailureLoad {
    pub condition: String,
    /// "occurrence" (25.302(c)(1)) or "continuation" (25.302(c)(2)).
    pub phase: &'static str,
    pub name: String,
    pub unit: String,
    pub limit: f64,
    pub factor_of_safety: f64,
    pub ultimate: f64,
    /// Two thirds of the ultimate load, with the normal operating differential for pressurised cabins.
    pub residual: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FailureFactors {
    pub condition: String,
    /// False when the condition is shown extremely improbable and is not from a single failure.
    pub applies: bool,
    pub fs_occurrence: Option<f64>,
    /// `Qj = Tj Pj`; `None` without the time in the condition.
    pub qj: Option<f64>,
    pub fs_continuation: Option<f64>,
    /// 25.302(d)(2): whether the condition must be indicated to the flight crew because the factor of
    /// safety left is below 1.25; `None` without `strength_ratio`.
    pub indication_required: Option<bool>,
}

/// One limit load with the systems fully operative (25.302(b)) and its ultimate value.
#[derive(Clone, Debug, PartialEq)]
pub struct OperativeLoad {
    pub name: String,
    pub unit: String,
    pub limit: f64,
    pub factor_of_safety: f64,
    pub ultimate: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResidualLoads {
    pub rows: Vec<ResidualRow>,
    pub pressure: Vec<ResidualPressure>,
    pub failures: Vec<FailureFactors>,
    pub failure_loads: Vec<FailureLoad>,
    pub operative_loads: Vec<OperativeLoad>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn issue(path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

/// 25.302 Figure 1: factor of safety at the time of occurrence against the failure probability per
/// hour: 1.5 from 1e-5 up, falling to 1.25 at 1e-9 (linear in log10 P, as the figure's log axis is read).
pub fn fs_occurrence(p: f64) -> f64 {
    if p >= 1e-5 {
        1.5
    } else {
        1.25 + 0.25 * ((p.log10() + 9.0) / 4.0).clamp(0.0, 1.0)
    }
}

/// 25.302 Figure 2: factor of safety for continuation of flight against `Qj`: 1.0 up to 1e-5, rising to
/// 1.5 at 1; 1.5 whenever `Pj` exceeds 1e-3 per flight hour (25.302(c)(2)(ii)).
pub fn fs_continuation(qj: f64, pj: f64) -> f64 {
    if pj > 1e-3 {
        1.5
    } else {
        1.0 + 0.5 * ((qj.log10() + 5.0) / 5.0).clamp(0.0, 1.0)
    }
}

/// A case of a set: its label and the value of one quantity.
type Value = (String, f64);

fn row(
    clause: &str,
    description: &str,
    quantity: &str,
    factor: f64,
    values: &[Value],
) -> Option<ResidualRow> {
    let hi = values.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let lo = values.iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(ResidualRow {
        clause: clause.into(),
        description: description.into(),
        quantity: quantity.into(),
        factor,
        max: factor * hi.1,
        max_case: hi.0.clone(),
        min: factor * lo.1,
        min_case: lo.0.clone(),
    })
}

/// Wing root and tail rows for the cases at or below `v_max` (all when `None`). `factor_n` multiplies the
/// wing shear and bending, `factor_other` the torsion and tail loads.
#[allow(clippy::too_many_arguments)]
fn flight_rows(
    out: &mut Vec<ResidualRow>,
    wing: &WingLoads,
    tail: Option<&TailLoads>,
    v_max: Option<f64>,
    factor_n: f64,
    factor_other: f64,
    clause: &str,
    description: &str,
) {
    let within = |v: f64| v_max.is_none_or(|m| v <= m + 1e-6);
    let pick = |f: fn(&crate::wing::Resultant) -> f64| -> Vec<Value> {
        wing.cases
            .iter()
            .filter(|k| within(k.v_eas_ms))
            .flat_map(|k| {
                let name = format!("{} ({})", k.label, k.condition);
                [(name.clone(), f(&k.root)), (name, f(&k.root_left))]
            })
            .collect()
    };
    out.extend(row(
        clause,
        description,
        "wing root shear, N",
        factor_n,
        &pick(|r| r.shear_n),
    ));
    out.extend(row(
        clause,
        description,
        "wing root bending, N m",
        factor_n,
        &pick(|r| r.bending_nm),
    ));
    out.extend(row(
        clause,
        description,
        "wing root torsion, N m",
        factor_other,
        &pick(|r| r.torsion_nm),
    ));
    let Some(t) = tail else { return };
    let mut surfaces: Vec<&str> = t.cases.iter().map(|k| k.surface.as_str()).collect();
    surfaces.sort_unstable();
    surfaces.dedup();
    for s in surfaces {
        let values: Vec<Value> = t
            .cases
            .iter()
            .filter(|k| k.surface == s && within(k.v_eas_ms))
            .map(|k| (format!("{} ({})", k.label, k.condition), k.total_n))
            .collect();
        out.extend(row(
            clause,
            description,
            &format!("{s} load, N"),
            factor_other,
            &values,
        ));
    }
}

/// Axial and hoop loads at each station for a differential given by the external pressure there.
fn pressure_rows(
    c: &Contract,
    out: &mut Vec<ResidualPressure>,
    clause: &str,
    description: &str,
    dp: impl Fn((f64, f64, f64)) -> (f64, f64),
) {
    for (x, w, h) in sections_of(c) {
        // (differential on the bulkheads, differential on the skin)
        let (bulkhead, skin) = dp(external_at(c, x));
        out.push(ResidualPressure {
            clause: clause.into(),
            description: description.into(),
            x_m: x,
            axial_n: bulkhead * PI / 4.0 * w * h,
            hoop_n_per_m: skin * 0.5 * w.max(h),
        });
    }
}

pub fn compute(
    c: &Contract,
    wing: &WingLoads,
    tail: Option<&TailLoads>,
) -> Result<ResidualLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, wing, tail))
}

fn compute_rules(
    c: &Contract,
    wing: &WingLoads,
    tail: Option<&TailLoads>,
) -> Result<ResidualLoads, Vec<Issue>> {
    let basis = c.aircraft.cert_basis;
    if !(basis.is_part23() || basis.is_part25()) {
        return Err(vec![Issue {
            severity: Severity::Error,
            path: "aircraft.cert_basis".into(),
            message: "residual-strength load sets need a FAR or CS Part 23 or 25 basis".into(),
            action: "Use cert_basis = \"far23\", \"cs23\", \"far25\" or \"cs25\".".into(),
        }]);
    }
    let part25 = basis.is_part25();
    let cs25 = basis == CertBasis::Cs25;
    let mut out = ResidualLoads::default();
    let vc = c.speeds.vc_eas_ms;
    let data = c.damage_tolerance.clone().unwrap_or_default();
    // Normal operating differential; the relief setting stands in (higher, so conservative).
    let cabin = c.fuselage.as_ref().filter(|f| f.pressurised);
    let op = cabin.and_then(|f| {
        c.cabin_pressure
            .as_ref()
            .and_then(|p| p.operating_delta_p_pa)
            .or(f.delta_p_pa)
    });
    if let Some(dp) = op {
        if c.cabin_pressure
            .as_ref()
            .and_then(|p| p.operating_delta_p_pa)
            .is_none()
        {
            out.assumptions.push(format!("Normal operating differential not given: the relief setting {dp:.0} Pa is used (conservative)."));
        }
        if c.cabin_pressure
            .as_ref()
            .is_none_or(|p| p.external.is_empty())
        {
            out.issues.push(issue(
                "cabin_pressure.external",
                "no external pressure distribution given; the residual-strength pressure cases take it as zero",
                "Give cabin_pressure.external.",
            ));
        }
    } else if cabin.is_some() {
        out.issues.push(issue(
            "fuselage.delta_p_pa",
            "pressurised cabin without a differential: no residual-strength pressure cases",
            "Give fuselage.delta_p_pa.",
        ));
    }
    if tail.is_none() {
        out.issues.push(issue(
            "surfaces",
            "no tail loads could be computed, so the residual sets hold wing loads only",
            "Run `alder tail` to see what is missing.",
        ));
    }

    if part25 {
        flight_rows(
            &mut out.rows,
            wing,
            tail,
            Some(vc),
            1.0,
            1.0,
            "25.571(b)(1)-(4)",
            "limit flight loads up to VC, taken as ultimate",
        );
        if let Some(op) = op {
            pressure_rows(
                c,
                &mut out.pressure,
                "25.571(b)(5)(i)",
                "operating differential and external pressure, with the flight loads",
                |(min, _, _)| (op, op - min.min(0.0)),
            );
            pressure_rows(
                c,
                &mut out.pressure,
                "25.571(b)(5)(ii)",
                "1.15 x (operating differential with 1 g external pressure), alone",
                |(_, _, g)| (1.15 * op, 1.15 * (op - g.min(0.0))),
            );
        }
        out.assumptions.push("25.571(b)(1)-(4): the wing and tail rows cover the manoeuvre, gust, yaw and unsymmetrical tail cases of `alder loads` and `alder tail` at speeds up to VC (their gust points are the preliminary rigid estimate); the other conditions are the rows below, from the calculations of `alder highlift`, `alder gust`, `alder roll`, `alder yaw` (25.367) and `alder ground`, all taken as ultimate.".into());
        other_sets(c, wing, vc, &mut out);
        discrete_source(c, wing, data.discrete_source, vc, &mut out);
    } else {
        let k = if data.failure_dynamics_considered {
            1.0
        } else {
            1.15
        };
        flight_rows(
            &mut out.rows,
            wing,
            tail,
            Some(vc),
            0.75 * k,
            k,
            "23.571(b), 23.572(a)(2)",
            "fail-safe: 75 % of the limit load factor at VC",
        );
        flight_rows(
            &mut out.rows,
            wing,
            tail,
            None,
            1.0,
            1.0,
            "23.573(a)(3), (b)",
            "damage tolerance: limit flight loads taken as ultimate",
        );
        if let Some(op) = op {
            pressure_rows(
                c,
                &mut out.pressure,
                "23.571(b)",
                "fail-safe: operating differential and external pressure with the flight loads",
                |(min, _, _)| (k * op, k * (op - min.min(0.0))),
            );
            pressure_rows(
                c,
                &mut out.pressure,
                "23.573(a)(3)(i), (b)(1)",
                "operating differential and external pressure, with the flight loads",
                |(min, _, _)| (op, op - min.min(0.0)),
            );
            pressure_rows(
                c,
                &mut out.pressure,
                "23.573(a)(3)(ii), (b)(2)",
                "1.1 x operating differential with 1 g external pressure, alone",
                |(_, _, g)| (1.1 * op, 1.1 * op - g.min(0.0)),
            );
        }
        out.assumptions.push(format!("23.571(b), 23.572(a)(2): wing shear and bending are 0.75 x {k:.2} of the critical case at or below VC (manoeuvre points below VC carry the same limit load factor); torsion, tail loads and pressure do not scale with the load factor and take {k:.2} only. Which of the fatigue, fail-safe and damage-tolerance routes applies is your choice."));
        if !c.failure_conditions.is_empty() {
            out.issues.push(issue(
                "failure_conditions",
                "25.302 is a Part 25 rule; the failure conditions are ignored",
                "Use cert_basis = \"far25\" or \"cs25\", or remove failure_conditions.",
            ));
        }
    }
    if part25 {
        failure_conditions(c, cs25, op.is_some(), &mut out);
    }
    Ok(out)
}

/// The 25.571(b) conditions that come from other calculations: 25.345 flaps, 25.341 dynamic gust,
/// 25.349 rolling, 25.367 engine failure and (b)(6) ground loads.
fn other_sets(c: &Contract, wing: &WingLoads, vc: f64, out: &mut ResidualLoads) {
    let within = |v: f64| v <= vc + 1e-6;
    let skipped = |out: &mut ResidualLoads, what: &str, e: Vec<Issue>| {
        let why = e
            .first()
            .map_or(String::new(), |i| format!("{}: {}", i.path, i.message));
        out.issues.push(issue(
            "residual",
            format!("{what} not tabulated ({why})"),
            "Give the data of that condition, or add its loads to the set yourself.",
        ));
    };
    let add = |out: &mut ResidualLoads,
               clause: &str,
               description: &str,
               quantity: &str,
               values: &[Value]| {
        out.rows
            .extend(row(clause, description, quantity, 1.0, values));
    };

    match crate::highlift::compute(c) {
        Ok(h) => {
            let cases: Vec<_> = h.cases.iter().filter(|k| within(k.v_eas_ms)).collect();
            let values = |f: &dyn Fn(&crate::highlift::AirplaneCase) -> Option<f64>| {
                cases
                    .iter()
                    .filter_map(|k| {
                        f(k).map(|v| (format!("{} {} / {}", k.item, k.condition, k.point), v))
                    })
                    .collect::<Vec<Value>>()
            };
            type Pick = fn(&crate::highlift::AirplaneCase) -> Option<f64>;
            let picks: [(&str, Pick); 6] = [
                ("wing root shear, N", |k| Some(k.root_shear_n)),
                ("wing root bending, N m", |k| Some(k.root_bending_nm)),
                ("wing root torsion, N m", |k| Some(k.root_torsion_nm)),
                ("balancing tail load, N", |k| Some(k.tail_load_n)),
                ("fuselage shear, N", |k| k.fuselage_shear_n),
                ("fuselage bending, N m", |k| k.fuselage_bending_nm),
            ];
            for (quantity, f) in picks {
                add(
                    out,
                    "25.571(b)(1)-(2), 25.345",
                    "flap and speed-device conditions up to VC, taken as ultimate",
                    quantity,
                    &values(&f),
                );
            }
        }
        Err(e) => skipped(out, "25.345 flap conditions", e),
    }

    match crate::gust25::compute(c) {
        Ok(g) => {
            // speed points left out because the twisting wing is unstable there must not pass unnoticed
            out.issues.extend(
                g.issues
                    .iter()
                    .filter(|i| i.path == "flexible" && i.severity == Severity::Error)
                    .cloned(),
            );
            let mut channels: Vec<(&str, &str, Vec<Value>)> = Vec::new();
            for d in g.dynamic.iter().filter(|d| within(d.v_eas_ms)) {
                for ch in &d.channels {
                    let name = ch.flexible.name;
                    let at = match channels.iter().position(|k| k.0 == name) {
                        Some(at) => at,
                        None => {
                            channels.push((name, ch.flexible.unit, Vec::new()));
                            channels.len() - 1
                        }
                    };
                    let case = format!("{} / {}", d.condition, d.label);
                    channels[at].2.push((case.clone(), ch.flexible.peak()));
                    channels[at].2.push((case, -ch.flexible.peak()));
                }
            }
            if channels.is_empty() {
                out.issues.push(issue(
                    "flexible",
                    "25.571(b)(2): no [[flexible]] modes, so the set holds no 25.341 dynamic gust loads",
                    "Add [[flexible]], or add the loads of your 25.341 analysis to the set.",
                ));
            }
            for (name, unit, values) in channels {
                add(
                    out,
                    "25.571(b)(2), 25.341(a)",
                    "dynamic gust increment over 1 g up to VC, taken as ultimate",
                    &format!("{name} increment, {unit}"),
                    &values,
                );
            }
        }
        Err(e) => skipped(out, "25.341 dynamic gust", e),
    }

    match crate::rolling::compute(c, wing) {
        Ok(r) => {
            let cases: Vec<_> = r.cases.iter().filter(|k| within(k.v_eas_ms)).collect();
            type Pick = fn(&crate::rolling::RollingCase) -> Vec<f64>;
            let picks: [(&str, Pick); 4] = [
                ("wing root shear, N", |k| {
                    vec![k.loaded_side.shear_n, k.other_side.shear_n]
                }),
                ("wing root bending, N m", |k| {
                    vec![k.loaded_side.bending_nm, k.other_side.bending_nm]
                }),
                ("wing root torsion, N m", |k| {
                    vec![k.loaded_side.torsion_nm, k.other_side.torsion_nm]
                }),
                ("net rolling moment, N m", |k| vec![k.net_rolling_moment_nm]),
            ];
            for (quantity, f) in picks {
                let values: Vec<Value> = cases
                    .iter()
                    .flat_map(|k| f(k).into_iter().map(|v| (k.label.clone(), v)))
                    .collect();
                add(
                    out,
                    "25.571(b)(3), 25.349",
                    "rolling conditions up to VC, taken as ultimate",
                    quantity,
                    &values,
                );
            }
        }
        Err(e) => skipped(out, "25.349 rolling conditions", e),
    }

    match crate::engine_failure::compute(c) {
        Ok(f) => {
            let values: Vec<Value> = f
                .cases
                .iter()
                .filter(|k| within(k.v_eas_ms))
                .map(|k| {
                    (
                        format!("{} {} / {}", k.condition, k.engine, k.speed),
                        k.fin_force_n,
                    )
                })
                .collect();
            add(
                out,
                "25.571(b)(3), 25.367",
                "engine failure up to VC, fin side force, taken as ultimate",
                "vertical tail side force, N",
                &values,
            );
        }
        Err(e) => skipped(out, "25.367 engine failure", e),
    }

    match crate::ground::compute(c, None) {
        Ok(g) => {
            // 25.473 (with the landing conditions 25.479-25.485 it covers), 25.491 and 25.493.
            let in_set = |clause: &str| {
                ["473", "479", "481", "483", "485", "491", "493"]
                    .iter()
                    .any(|p| clause.contains(&format!("25.{p}")))
            };
            let legs = |f: fn(&crate::ground::LegLoad) -> f64| -> Vec<Value> {
                g.cases
                    .iter()
                    .filter(|k| in_set(&k.clause))
                    .flat_map(|k| {
                        k.legs
                            .iter()
                            .map(move |l| (format!("{} / {}", k.label, l.leg), f(l)))
                    })
                    .collect()
            };
            let desc =
                "limit ground loading conditions of 25.473, 25.491 and 25.493, taken as ultimate";
            let clause = "25.571(b)(6)";
            add(
                out,
                clause,
                desc,
                "gear leg vertical load, N",
                &legs(|l| l.vertical_n),
            );
            add(
                out,
                clause,
                desc,
                "gear leg drag load, N",
                &legs(|l| l.drag_n),
            );
            add(
                out,
                clause,
                desc,
                "gear leg side load, N",
                &legs(|l| l.side_n),
            );
            let Some(a) = &g.airframe else { return };
            let cases: Vec<_> = a.cases.iter().filter(|k| in_set(&k.clause)).collect();
            type Pick = fn(&crate::ground_airframe::AirframeCase) -> Vec<f64>;
            let picks: [(&str, Pick); 5] = [
                ("wing root shear, N", |k| {
                    vec![k.right_root.shear_n, k.left_root.shear_n]
                }),
                ("wing root bending, N m", |k| {
                    vec![k.right_root.bending_nm, k.left_root.bending_nm]
                }),
                ("wing root torsion, N m", |k| {
                    vec![k.right_root.torsion_nm, k.left_root.torsion_nm]
                }),
                ("fuselage largest vertical shear, N", |k| {
                    vec![k.fuselage_max.shear_v_n]
                }),
                ("fuselage largest vertical bending, N m", |k| {
                    vec![k.fuselage_max.bending_v_nm]
                }),
            ];
            for (quantity, f) in picks {
                let values: Vec<Value> = cases
                    .iter()
                    .flat_map(|k| f(k).into_iter().map(|v| (k.label.clone(), v)))
                    .collect();
                add(out, clause, desc, quantity, &values);
            }
        }
        Err(e) => skipped(out, "25.571(b)(6) ground loads", e),
    }
}

fn discrete_source(
    c: &Contract,
    wing: &WingLoads,
    limits: Option<crate::contract::DiscreteSource>,
    vc: f64,
    out: &mut ResidualLoads,
) {
    let Some(d) = limits else {
        out.issues.push(issue(
            "damage_tolerance.discrete_source",
            "25.571(e): discrete-source damage loads not computed, the load factors expected after the damage are not given",
            "Give damage_tolerance.discrete_source (n_pos, n_neg) from your pilot-action assessment.",
        ));
        return;
    };
    if !c.surfaces.iter().any(|s| s.kind == SurfaceKind::Wing) {
        return;
    }
    // Scale the largest positive and negative cases up to VC to the expected load factors.
    for (n_to, name) in [(d.n_pos, "n_pos"), (d.n_neg, "n_neg")] {
        let case = wing
            .cases
            .iter()
            .filter(|k| k.v_eas_ms <= vc + 1e-6 && k.n * n_to > 0.0)
            .max_by(|a, b| a.n.abs().total_cmp(&b.n.abs()));
        let Some(k) = case else {
            continue;
        };
        let label = format!("{} ({}), n = {n_to:.2}", k.label, k.condition);
        let ratio = n_to / k.n;
        for (quantity, value) in [
            ("wing root shear, N", k.root.shear_n),
            ("wing root bending, N m", k.root.bending_nm),
        ] {
            out.rows.extend(row(
                "25.571(e)",
                &format!("discrete-source get-home, {name}, taken as ultimate"),
                quantity,
                1.0,
                &[(label.clone(), ratio * value)],
            ));
        }
    }
    if c.aircraft.cert_basis == CertBasis::Cs25 {
        out.assumptions
            .push("CS 25.571(e) names bird impact (CS 25.631) as the discrete source.".into());
    }
    out.assumptions.push("25.571(e): wing root shear and bending are scaled from the largest case up to VC by the ratio of load factors (approximate); torsion, tail, fuselage and pressure loads after the damage are not computed, and the bird-strike speed does not enter.".into());
}

/// 25.302(b): ultimate loads of the airplane with its systems working.
fn operative_loads(c: &Contract, rule: &str, out: &mut ResidualLoads) {
    let fs = crate::contract::factor_of_safety(c);
    out.operative_loads
        .extend(c.system_operative_loads.iter().map(|l| OperativeLoad {
            name: l.name.clone(),
            unit: l.unit.clone(),
            limit: l.limit,
            factor_of_safety: fs,
            ultimate: fs * l.limit,
        }));
    if !out.operative_loads.is_empty() {
        out.assumptions.push(format!("{rule}(b): the limit loads with the systems working are your analysis, including the behaviour and nonlinearities of the systems up to and, where needed, beyond limit load; ALDER applies the factor of safety {fs}."));
    }
}

fn failure_conditions(c: &Contract, cs25: bool, pressurised: bool, out: &mut ResidualLoads) {
    // CS 25.302 points to Appendix K, where the factors and figures are.
    let rule = if cs25 {
        "CS-25 Appendix K25.2"
    } else {
        "25.302"
    };
    operative_loads(c, rule, out);
    if c.failure_conditions.is_empty() {
        out.issues.push(issue(
            "failure_conditions",
            format!("{rule}: no system failure conditions given, so no interaction of systems and structures is computed"),
            "Add [[failure_conditions]] if a system affects structural performance.",
        ));
        return;
    }
    for f in &c.failure_conditions {
        let applies = !f.extremely_improbable || f.single_failure;
        let pj = f.probability_per_fh;
        let fs1 = applies.then(|| fs_occurrence(pj));
        // 25.302(e): dispatched in a known failure condition, Qj is the combined probability.
        let qj = f.qj_dispatch.or(f.time_in_condition_h.map(|t| t * pj));
        let fs2 = match qj {
            Some(q) if applies => Some(fs_continuation(q, pj)),
            None if applies && pj > 1e-3 => Some(1.5),
            _ => None,
        };
        if applies && fs2.is_none() {
            out.issues.push(issue(
                "failure_conditions",
                format!(
                    "{rule}(c)(2): no continuation factor for '{}', time_in_condition_h not given",
                    f.name
                ),
                "Give the average time spent in the failure condition.",
            ));
        }
        out.failures.push(FailureFactors {
            condition: f.name.clone(),
            applies,
            fs_occurrence: fs1,
            qj,
            fs_continuation: fs2,
            indication_required: f.strength_ratio.map(|r| r < 1.25),
        });
        for (phase, fs, loads) in [
            ("occurrence", fs1, &f.occurrence_loads),
            ("continuation", fs2, &f.continuation_loads),
        ] {
            let Some(fs) = fs else { continue };
            for l in loads {
                out.failure_loads.push(FailureLoad {
                    condition: f.name.clone(),
                    phase,
                    name: l.name.clone(),
                    unit: l.unit.clone(),
                    limit: l.limit,
                    factor_of_safety: fs,
                    ultimate: fs * l.limit,
                    residual: 2.0 / 3.0 * fs * l.limit,
                });
            }
        }
        if applies && f.occurrence_loads.is_empty() && f.continuation_loads.is_empty() {
            out.issues.push(issue(
                "failure_conditions",
                format!("{rule}: '{}' has factors of safety but no loads", f.name),
                "Give occurrence_loads and continuation_loads from your system simulation.",
            ));
        }
    }
    let source = if cs25 {
        "CS 25.302 and CS-25 Appendix K25.2"
    } else {
        "25.302 (89 FR 68732)"
    };
    out.assumptions.push(format!(
        "{source}: the loads are your system analysis (limit); ALDER applies Figure 1 and Figure 2, \
         interpolating linearly in log10 of the probability (the printed axes are schematic). \
         Residual strength is two thirds of the ultimate load{}",
        if pressurised {
            ", combined with the normal operating differential."
        } else {
            "."
        }
    ));
    if cs25 {
        out.assumptions.push("Appendix K25.2(c) names conditions not shown to be extremely improbable; ALDER also keeps single failures in, as for the US rule (CS 25.1309(b)(1)(ii) does not accept a catastrophic failure condition from a single failure).".into());
    }
    if c.failure_conditions.iter().any(|f| f.qj_dispatch.is_some()) {
        out.assumptions.push(format!("{rule}(e): for the conditions with qj_dispatch, Qj is your combined probability of dispatch in the failure condition and the subsequent failure; probability_per_fh is the subsequent failure rate, above 1e-3 per hour the factor stays 1.5."));
    }
    out.assumptions.push(format!("{rule}: not computed, because they are not load calculations: the effect of oscillatory failures on deformation ((c)(1)(iv)), of failure loads on fatigue and damage tolerance ((c)(2)(iv)), the failure detection and indication system ((d)(1)) and the flutter speeds (25.629)."));
}

pub fn to_json(r: &ResidualLoads) -> String {
    use serde_json::json;
    let v = json!({
        "rows": r.rows.iter().map(|k| json!({
            "clause": k.clause, "description": k.description, "quantity": k.quantity, "factor": k.factor,
            "max": k.max, "max_case": k.max_case, "min": k.min, "min_case": k.min_case})).collect::<Vec<_>>(),
        "pressure": r.pressure.iter().map(|p| json!({
            "clause": p.clause, "description": p.description, "x_m": p.x_m,
            "axial_n": p.axial_n, "hoop_n_per_m": p.hoop_n_per_m})).collect::<Vec<_>>(),
        "failure_conditions": r.failures.iter().map(|f| json!({
            "condition": f.condition, "applies": f.applies, "fs_occurrence": f.fs_occurrence,
            "qj": f.qj, "fs_continuation": f.fs_continuation,
            "indication_required": f.indication_required})).collect::<Vec<_>>(),
        "operative_loads": r.operative_loads.iter().map(|l| json!({
            "name": l.name, "unit": l.unit, "limit": l.limit,
            "factor_of_safety": l.factor_of_safety, "ultimate": l.ultimate})).collect::<Vec<_>>(),
        "failure_loads": r.failure_loads.iter().map(|l| json!({
            "condition": l.condition, "phase": l.phase, "name": l.name, "unit": l.unit,
            "limit": l.limit, "factor_of_safety": l.factor_of_safety, "ultimate": l.ultimate,
            "residual": l.residual})).collect::<Vec<_>>(),
        "assumptions": r.assumptions,
        "issues": r.issues.iter().map(|i| json!({
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    ResidualRow { clause, description }
    ResidualPressure { clause, description }
    ResidualLoads { rows, pressure, assumptions, issues }
}
crate::cs_result!(ResidualLoads);
