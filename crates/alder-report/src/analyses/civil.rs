//! Part 23 and Part 25 load commands.

use super::warnings;
use crate::num;
use crate::results::{Analysis, AnalysisGroup};
use alder_core::appendix_a::AppendixALoads;
use alder_core::contract::{ControlKind, Issue, Severity};
use alder_core::controls::ControlLoads;
use alder_core::engine::EngineLoads;
use alder_core::engine_failure::FailureResult;
use alder_core::flaps::FlapResult;
use alder_core::fuel::ReserveResult;
use alder_core::fuselage::FuselageLoads;
use alder_core::ground::GroundLoads;
use alder_core::gust25::GustResult;
use alder_core::gustlat::LatResult;
use alder_core::highlift::HighLiftResult;
use alder_core::pitch::PitchLoads;
use alder_core::residual::ResidualLoads;
use alder_core::rolling::{
    AileronCase, MilRollTransient, RollAccelCase, RollManoeuvre, RollingLoads,
};
use alder_core::special::SpecialLoads;
use alder_core::tail::TailLoads;
use alder_core::tail25::BodySideForce;
use alder_core::truss::TrussLoads;
use alder_core::turbulence::TurbResult;
use alder_core::water::WaterLoads;
use alder_core::yaw::Reversal;

fn kind(k: ControlKind) -> &'static str {
    match k {
        ControlKind::Aileron => "aileron",
        ControlKind::Elevator => "elevator",
        ControlKind::Rudder => "rudder",
        ControlKind::Flap => "flap",
        ControlKind::Tab => "tab",
    }
}

/// `alder controls`.
pub fn controls(r: &ControlLoads) -> Analysis {
    let p = r.part;
    let mut a = Analysis::new(
        AnalysisGroup::Load,
        "Control surface and system loads",
        &format!("14 CFR Part {p}, {p}.391 to {p}.459"),
    );
    a.verification = "K tables, pilot force tables and factors read from images of the 1 Jan 2017 printed pages; the numbers are not compared with an independent tool".into();
    a.notes = warnings(&r.issues);
    a.notes.push(format!(
        "Loads are limit loads of one piece. Pilot force maximum factor {} for a design mass of {} kg.",
        num(r.pilot_weight_factor, 3),
        num(r.design_mass_kg, 0)
    ));
    if let Some(n) = &r.appendix_a_note {
        a.notes.push(n.clone());
    }
    a.table(
        "ground gust hinge moments",
        &[
            "Surface",
            "Kind",
            "Clause",
            "K",
            "V m/s",
            "q Pa",
            "Hinge N.m",
            "System N.m",
            "25.415(e) N.m",
            "Pieces",
            "Position",
        ],
        r.ground_gust
            .iter()
            .map(|g| {
                vec![
                    g.surface.clone(),
                    kind(g.kind).into(),
                    g.clause.clone(),
                    if g.either_sign {
                        format!("+/-{}", num(g.k.abs(), 2))
                    } else {
                        format!("{:+.2}", g.k)
                    },
                    num(g.v_ms, 1),
                    num(g.q_pa, 0),
                    num(g.hinge_moment_nm, 1),
                    num(g.system_moment_nm, 1),
                    g.system_dynamic_moment_nm
                        .map_or_else(|| "-".into(), |v| num(v, 1)),
                    g.pieces.to_string(),
                    g.position.clone(),
                ]
            })
            .collect(),
    );
    a.table(
        "inertia loads parallel to the hinge line",
        &["Surface", "Clause", "K", "Mass kg", "Force N", "Pieces"],
        r.hinge_parallel
            .iter()
            .map(|h| {
                vec![
                    h.surface.clone(),
                    h.clause.clone(),
                    num(h.k, 0),
                    num(h.mass_kg, 2),
                    num(h.force_n, 0),
                    h.pieces.to_string(),
                ]
            })
            .collect(),
    );
    let force = |x: Option<f64>| x.map_or_else(|| "-".into(), |v| num(v, 0));
    a.table(
        "limit pilot forces (wheel couple rows: torque = force x wheel diameter)",
        &["Control", "Clause", "Max N", "Min N", "Dual max N"],
        r.pilot_forces
            .iter()
            .map(|f| {
                vec![
                    f.control.clone(),
                    f.clause.clone(),
                    force(f.max_n),
                    force(f.min_n),
                    force(f.dual_max_n),
                ]
            })
            .collect(),
    );
    if let Some(x) = &r.appendix_a {
        a.table(
            "Appendix A surface loadings (12 lb/ft2 graph floor is digitised)",
            &[
                "Surface",
                "Kind",
                "Clause",
                "Case",
                "w Pa",
                "Force N",
                "Hinge N.m",
                "Pieces",
                "A23.11(b) factor",
            ],
            x.cases
                .iter()
                .map(|k| {
                    vec![
                        k.surface.clone(),
                        kind(k.kind).into(),
                        k.clause.clone(),
                        k.case.clone(),
                        num(k.w_bar_pa, 0),
                        num(k.force_n, 0),
                        force(k.hinge_moment_nm),
                        k.pieces.to_string(),
                        k.pilot_limit_factor
                            .map_or_else(|| "-".into(), |f| num(f, 3)),
                    ]
                })
                .collect(),
        );
    }
    flight_controls(&mut a, r);
    a.assumptions = r.assumptions.clone();
    a.limitations = r.not_modelled.clone();
    a
}

/// Flight-condition loads, control systems, tabs, secondary controls and special devices.
fn flight_controls(a: &mut Analysis, r: &ControlLoads) {
    let f = &r.flight;
    let p = r.part;
    a.table(
        "aileron single tangential force, 1.25 x the couple force",
        &["Control", "Clause", "Max N", "Min N"],
        r.pilot_forces
            .iter()
            .filter(|w| w.wheel_couple)
            .map(|w| {
                vec![
                    w.control.clone(),
                    format!("{p}.397"),
                    opt(w.single_tangential_max_n, 0),
                    opt(w.single_tangential_min_n, 0),
                ]
            })
            .collect(),
    );
    a.table(
        "aileron deflections in unsymmetrical flight (each aileron)",
        &[
            "Speed",
            "Clause",
            "V m/s",
            "Deflection deg",
            "Roll rate deg/s",
        ],
        f.aileron_deflections
            .iter()
            .map(|d| {
                vec![
                    d.speed.into(),
                    d.clause.clone(),
                    num(d.v_eas_ms, 1),
                    num(d.delta_deg, 2),
                    num(d.roll_rate_rad_s.to_degrees(), 1),
                ]
            })
            .collect(),
    );
    a.table(
        "flight-condition hinge moments and normal forces of one piece (your hinge-moment derivatives)",
        &[
            "Surface",
            "Clause",
            "Condition",
            "V m/s",
            "Alpha deg",
            "Delta deg",
            "Hinge N.m",
            "Force N",
            "Pilot-limited delta deg",
            "Pilot-limited hinge N.m",
            "Pilot-limited force N",
            "Pieces",
        ],
        f.cases
            .iter()
            .map(|k| {
                vec![
                    k.surface.clone(),
                    k.clause.clone(),
                    k.condition.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.alpha_deg, 1),
                    num(k.delta_deg, 1),
                    num(k.hinge_moment_nm, 1),
                    opt(k.normal_force_n, 0),
                    opt(k.limited.as_ref().map(|l| l.delta_deg), 1),
                    opt(k.limited.as_ref().map(|l| l.hinge_moment_nm), 1),
                    opt(k.limited.as_ref().and_then(|l| l.normal_force_n), 0),
                    k.pieces.to_string(),
                ]
            })
            .collect(),
    );
    for k in &f.cases {
        if let Some(n) = &k.limit_note {
            let n = format!("{}, {}: {n}", k.surface, k.condition);
            if !a.notes.contains(&n) {
                a.notes.push(n);
            }
        }
    }
    a.table(
        "control system limit loads",
        &[
            "Name",
            "Clause",
            "Condition",
            "Computed N.m",
            "Factor",
            "Floor N.m",
            "Cap N.m",
            "Limit load N.m",
            "Governed by",
            "Pilot force N",
            "Horn force N",
        ],
        f.systems
            .iter()
            .map(|s| {
                vec![
                    s.name.clone(),
                    s.clause.clone(),
                    s.condition.clone().unwrap_or_else(|| "-".into()),
                    opt(s.computed_nm, 1),
                    num(s.factor, 2),
                    opt(s.floor_nm, 1),
                    opt(s.cap_nm, 1),
                    opt(s.design_nm, 1),
                    s.governed_by.into(),
                    opt(s.pilot_force_n, 0),
                    opt(s.horn_force_n, 0),
                ]
            })
            .collect(),
    );
    a.table(
        "dual controls",
        &[
            "System",
            "Clause",
            "Opposed, each N",
            "Same direction, each N",
            "At the surfaces N.m",
        ],
        f.systems
            .iter()
            .filter_map(|s| s.dual.as_ref().map(|d| (s, d)))
            .map(|(s, d)| {
                vec![
                    s.name.clone(),
                    s.clause.clone(),
                    num(d.opposed_each_n, 0),
                    num(d.same_direction_each_n, 0),
                    num(d.same_direction_moment_nm, 1),
                ]
            })
            .collect(),
    );
    a.table(
        "control system ground gust, 25.415(e) to (g)",
        &[
            "System",
            "Clause",
            "Gust lock",
            "1.25 H N.m",
            "Dynamic factor",
            "Stop impact factor",
            "Surface side N.m",
            "Flight deck side N.m",
        ],
        f.systems
            .iter()
            .filter_map(|s| s.ground.as_ref().map(|g| (s, g)))
            .map(|(s, g)| {
                vec![
                    s.name.clone(),
                    s.clause.clone(),
                    if g.gust_lock { "yes" } else { "no" }.into(),
                    num(g.static_nm, 1),
                    num(g.dynamic_factor, 2),
                    opt(g.stop_impact_factor, 2),
                    num(g.surface_side_nm, 1),
                    opt(g.cockpit_side_nm, 1),
                ]
            })
            .collect(),
    );
    a.table(
        "tab loads of one piece",
        &[
            "Tab",
            "Function",
            "Clause",
            "Condition",
            "V m/s",
            "Tab deg",
            "Force N",
            "Hinge N.m",
            "Pieces",
        ],
        f.tabs
            .iter()
            .map(|t| {
                vec![
                    t.tab.clone(),
                    format!("{:?}", t.function).to_lowercase(),
                    t.clause.clone(),
                    t.condition.clone(),
                    num(t.v_eas_ms, 1),
                    num(t.tab_deg, 1),
                    num(t.normal_force_n, 0),
                    opt(t.hinge_moment_nm, 1),
                    t.pieces.to_string(),
                ]
            })
            .collect(),
    );
    a.table(
        "secondary controls",
        &["Control", "Clause", "Force N", "Torque N.m", "Basis"],
        f.secondary
            .iter()
            .map(|x| {
                vec![
                    x.name.clone(),
                    x.clause.clone(),
                    opt(x.force_n, 0),
                    opt(x.torque_nm, 2),
                    x.basis.clone(),
                ]
            })
            .collect(),
    );
    a.table(
        "special devices from your test data",
        &[
            "Device",
            "Clause",
            "Condition",
            "Force N",
            "Hinge N.m",
            "Source",
        ],
        f.special
            .iter()
            .map(|d| {
                vec![
                    d.name.clone(),
                    format!("{p}.459"),
                    d.condition.clone(),
                    num(d.force_n, 0),
                    opt(d.hinge_moment_nm, 1),
                    d.source.clone(),
                ]
            })
            .collect(),
    );
}

/// Like [`warnings`], but an engine error (part of the result was skipped) is not called a warning.
fn notes(issues: &[Issue]) -> Vec<String> {
    issues
        .iter()
        .map(|i| match i.severity {
            Severity::Error => format!("Error: {}: {}. {}", i.path, i.message, i.action),
            Severity::Warning => warnings(std::slice::from_ref(i)).concat(),
        })
        .collect()
}

/// On an EASA basis, cite CS paragraphs and name the CS pages compared, for an analysis whose
/// wording above is that of the US rule. `alder ui` shows the record without the report's rewrite.
fn cite_cs(a: &mut Analysis, cs23_pages: &str, cs25_pages: &str) {
    use alder_core::basis::Cite;
    let is = |doc: &str| {
        let start = format!("Certification basis {doc}");
        a.assumptions.iter().any(|x| x.starts_with(&start))
    };
    let source = if is("CS-23") {
        format!("CS-23 Amendment 4 (PDF {cs23_pages})")
    } else if is("CS-25") {
        format!("CS-25 Amendment 28 ({cs25_pages})")
    } else {
        return;
    };
    a.verification = format!(
        "Conditions and numbers compared with EASA {source} on 2026-12-25; not an independent validation of the results"
    );
    a.cite();
}

fn load(title: &str, basis: &str) -> Analysis {
    Analysis::new(AnalysisGroup::Load, title, basis)
}

fn lines(x: &[&str]) -> Vec<String> {
    x.iter().map(|s| (*s).to_string()).collect()
}

fn opt(x: Option<f64>, dp: usize) -> String {
    x.map_or_else(|| "-".into(), |v| num(v, dp))
}

fn sci(x: f64) -> String {
    format!("{x:.4e}")
}

fn quantity(name: &str, unit: &str) -> String {
    format!("{name} ({unit})")
}

/// One load of a run with a speed-control device extended (25.373(a)).
struct DeviceLoad<'a> {
    device: &'a str,
    condition: &'a str,
    point: &'a str,
    v_eas_ms: f64,
    quantity: &'static str,
    unit: &'static str,
    increment: f64,
    one_g: Option<f64>,
}

fn device_table<'a>(
    a: &mut Analysis,
    title: &str,
    clause: &str,
    rows: impl Iterator<Item = DeviceLoad<'a>>,
) {
    let rows: Vec<Vec<String>> = rows
        .map(|r| {
            let total = |sign: f64| {
                r.one_g
                    .map_or_else(|| "-".into(), |p| sci(p + sign * r.increment))
            };
            vec![
                r.device.to_string(),
                r.condition.to_string(),
                r.point.to_string(),
                clause.to_string(),
                num(r.v_eas_ms, 1),
                quantity(r.quantity, r.unit),
                sci(r.increment),
                r.one_g.map_or_else(|| "-".into(), sci),
                total(1.0),
                total(-1.0),
            ]
        })
        .collect();
    if rows.is_empty() {
        return;
    }
    a.table(
        title,
        &[
            "Device",
            "Condition",
            "Point",
            "Clause",
            "V EAS m/s",
            "Quantity",
            "Limit increment",
            "1 g",
            "1 g + increment",
            "1 g - increment",
        ],
        rows,
    );
}

fn lateral_turbulence_devices(r: &LatResult) -> impl Iterator<Item = DeviceLoad<'_>> {
    r.turbulence_devices.iter().flat_map(|d| {
        d.row.channels.iter().map(move |c| DeviceLoad {
            device: &d.device,
            condition: &d.row.condition,
            point: &d.row.label,
            v_eas_ms: d.row.v_eas_ms,
            quantity: c.name,
            unit: c.unit,
            increment: c.limit_increment,
            one_g: d.one_g.of(c.name),
        })
    })
}

/// `alder tail`.
pub fn tail(t: &TailLoads, part25: bool) -> Analysis {
    let mut a = load(
        "Horizontal and vertical tail loads",
        if part25 {
            "14 CFR 25.331(a), 25.351, 25.427(b), 25.443 and 25.445(b)"
        } else {
            "14 CFR 23.421 to 23.427 and 23.443"
        },
    );
    a.estimated = part25;
    a.verification = if part25 {
        "25.331(a) and 25.427(b) read from printed page 437 and 25.351 from printed pages 431-432 of the 1 Jan 2017 edition; not an independent validation of the results. The fin gust is a preliminary rigid quasi-static estimate, not the dynamic 25.341 analysis".into()
    } else {
        "Formulas read from printed pages (govinfo PDF pp. 226-229) of the 1 Jan 2017 edition; not an independent validation of the results".into()
    };
    a.notes = notes(&t.issues);
    a.notes.push("Limit loads (ultimate = limit x factor, 23.303). Horizontal loads are positive up, vertical loads toward +y.".into());
    a.notes.push(if part25 {
        "The fin gust uses a Helmbold estimate of the fin lift-curve slope.".into()
    } else {
        "Tail lift-curve slopes and downwash are estimates (see the assumptions).".into()
    });
    a.table(
        "tail load cases",
        &[
            "Surface",
            "Case",
            "Clause",
            "V EAS m/s",
            "n",
            "Balancing N",
            "Increment N",
            "Total N",
        ],
        t.cases
            .iter()
            .map(|k| {
                vec![
                    k.surface.clone(),
                    k.label.clone(),
                    k.clause.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.n, 2),
                    num(k.balancing_n, 0),
                    num(k.increment_n, 0),
                    num(k.total_n, 0),
                ]
            })
            .collect(),
    );
    a.table(
        "unsymmetrical distribution between the two sides",
        &[
            "Surface",
            "Case",
            "Clause",
            "Total N",
            "Heavier side N",
            "Other side N",
        ],
        t.cases
            .iter()
            .filter(|k| k.side_loaded_n != 0.0)
            .map(|k| {
                vec![
                    k.surface.clone(),
                    k.label.clone(),
                    k.clause.clone(),
                    num(k.total_n, 0),
                    num(k.side_loaded_n, 0),
                    num(k.side_opposite_n, 0),
                ]
            })
            .collect(),
    );
    if !t.empennage.is_empty() {
        a.table(
            "combined, unsymmetrical and fin-interference empennage cases",
            &[
                "Case",
                "Clause",
                "V EAS m/s",
                "Left N",
                "Right N",
                "Fin N",
                "Rolling moment N m",
            ],
            t.empennage
                .iter()
                .map(|k| {
                    vec![
                        k.label.clone(),
                        k.clause.clone(),
                        num(k.v_eas_ms, 1),
                        num(k.left_n, 0),
                        num(k.right_n, 0),
                        num(k.fin_n, 0),
                        num(k.rolling_moment_nm, 0),
                    ]
                })
                .collect(),
        );
    }
    if !t.pitch_rates.is_empty() {
        a.table(
            "pitch rates of the pull-up and steady-turn manoeuvres",
            &[
                "Condition",
                "Point",
                "Manoeuvre",
                "V EAS m/s",
                "n",
                "Pitch rate deg/s",
                "Yaw rate deg/s",
                "Elevator deg",
                "Out of trim deg",
            ],
            t.pitch_rates
                .iter()
                .map(|k| {
                    vec![
                        k.condition.clone(),
                        k.point.clone(),
                        k.manoeuvre.to_string(),
                        num(k.v_eas_ms, 1),
                        num(k.n, 2),
                        num(k.pitch_rate_rad_s.to_degrees(), 2),
                        num(k.yaw_rate_rad_s.to_degrees(), 2),
                        opt(k.elevator_deg, 2),
                        k.elevator_mistrim_deg.map_or_else(
                            || "-".into(),
                            |(u, n)| format!("{} / {}", num(u, 2), num(n, 2)),
                        ),
                    ]
                })
                .collect(),
        );
    }
    a.assumptions = t.assumptions.clone();
    a.limitations = if part25 {
        lines(&[
            "25.331(c) dynamic pitch-control manoeuvres (run `alder pitch`) and the dynamic gust of 25.341.",
            "Slipstream, interference and buffet loads of 25.427(a) come only from [[empennage_loads]] inputs; none are predicted.",
        ])
    } else {
        lines(&[
            "23.423(a) abrupt pitch control (run `alder pitch`) and the 23.441 rudder and yaw manoeuvres (run `alder yaw`).",
            "Slipstream, interference and buffet loads of 23.427(a) come only from [[empennage_loads]] inputs; none are predicted.",
        ])
    };
    a
}

/// `alder flaps`: the envelope and, when computed, the propeller slipstream of 23.345(d).
pub fn flaps(r: &FlapResult, part25: bool) -> Vec<Analysis> {
    let mut a = load(
        "Flaps-extended envelope",
        if part25 {
            "14 CFR 25.345(a), (d)"
        } else {
            "14 CFR 23.345(a) to (c)"
        },
    );
    a.estimated = part25;
    a.verification = if part25 {
        "25.345 read from printed pages 430-431 of the 1 Jan 2017 edition; not an independent validation of the results. A rational dynamic analysis is required for the gust, so the gust point is a preliminary quasi-static estimate".into()
    } else {
        "23.345 read from printed pages 220-221 of the 1 Jan 2017 edition; not an independent validation of the results".into()
    };
    a.notes = notes(&r.issues);
    a.notes.push(if part25 {
        "VF is the value given in the contract; see the 25.335(e) checks among the warnings.".into()
    } else {
        format!(
            "Minimum VF {} m/s (1.4 VS or 1.8 VSF, 23.345(b)).",
            num(r.vf_min_eas_ms, 1)
        )
    });
    a.table(
        "stall speeds by loading condition",
        &["Condition", "Mass kg", "VS m/s", "VSF m/s"],
        r.diagrams
            .iter()
            .map(|d| {
                vec![
                    d.condition.clone(),
                    num(d.mass_kg, 0),
                    num(d.vs_eas_ms, 1),
                    num(d.vsf_eas_ms, 1),
                ]
            })
            .collect(),
    );
    a.table(
        "flaps-extended envelope points (limit)",
        &["Condition", "Point", "Clause", "V EAS m/s", "n"],
        r.diagrams
            .iter()
            .flat_map(|d| {
                d.points.iter().map(move |p| {
                    vec![
                        d.condition.clone(),
                        p.label.clone(),
                        p.clause.clone(),
                        num(p.v_eas_ms, 1),
                        num(p.n, 3),
                    ]
                })
            })
            .collect(),
    );
    // The last assumption of the engine is about the slipstream and goes with that subsection.
    let (slip_notes, envelope_notes): (Vec<String>, Vec<String>) = r
        .assumptions
        .iter()
        .cloned()
        .partition(|x| x.starts_with("23.345(d)"));
    a.assumptions = envelope_notes;
    a.limitations = if part25 {
        lines(&[
            "25.345(b) slipstream and head-on gust, 25.345(c) en route flaps and the dynamic gust of 25.345(a)(2).",
        ])
    } else {
        lines(&["Automatic flap load limiters (23.345(b)(3))."])
    };
    let mut out = vec![a];
    if !r.slipstream.is_empty() {
        let mut s = load(
            "Propeller slipstream at the extended flaps",
            "14 CFR 23.345(d)",
        );
        s.estimated = true;
        s.verification = "Actuator-disc momentum theory with an assumed propeller efficiency; not validated against propeller or test data".into();
        s.table(
            "slipstream velocity and dynamic pressure",
            &[
                "Engine",
                "Case",
                "Clause",
                "V m/s",
                "Thrust N",
                "Slipstream V m/s",
                "q Pa",
                "q / flight q",
                "Flap force N",
            ],
            r.slipstream
                .iter()
                .map(|p| {
                    vec![
                        p.engine.clone(),
                        p.case.clone(),
                        p.clause.clone(),
                        num(p.v_flight_ms, 1),
                        num(p.thrust_n, 0),
                        num(p.v_slip_ms, 1),
                        num(p.q_slip_pa, 0),
                        num(p.q_slip_pa / p.q_flight_pa, 2),
                        opt(p.flap_force_n, 0),
                    ]
                })
                .collect(),
        );
        s.assumptions = slip_notes;
        out.push(s);
    }
    out
}

/// `alder ground`.
pub fn ground(g: &GroundLoads, part25: bool, n_inertia_given: Option<f64>) -> Analysis {
    let mut a = load(
        "Ground loads",
        if part25 {
            "14 CFR 25.471 to 25.519"
        } else {
            "14 CFR 23.415(c), 23.471 to 23.511 and Appendix C to Part 23"
        },
    );
    a.estimated = g.n_inertia_basis == "estimated";
    a.verification = if part25 {
        "Read from printed pages 438-444 and Appendix A Figures 2 to 8 (pp. 566-569) of the 1 Jan 2017 edition; the 25.503 pivoting forces are ALDER's reading of Figure 8; not an independent validation of the results".into()
    } else {
        "Read from printed pages (govinfo PDF pp. 48-49, 56-58, 230-232 and 350-351) of the 1 Jan 2017 edition; the readings of 23.509(c), 23.511(a) and the jack point shares are ALDER's; not an independent validation of the results".into()
    };
    a.notes = notes(&g.issues);
    a.notes.push(format!(
        "Limit loads. W = {} N, descent velocity {} m/s, limit inertia load factor {} ({}), wing lift {} W, {}. Vertical is positive up, drag positive aft, side positive toward +y.",
        num(g.weight_n, 0),
        num(g.descent_velocity_ms, 2),
        num(g.n_inertia, 2),
        g.n_inertia_basis,
        num(g.lift_fraction, 2),
        if part25 {
            "aft drag 25 % of vertical in the landing cases of 25.479(d)".to_string()
        } else {
            format!("K = {}", num(g.k, 3))
        }
    ));
    if a.estimated {
        a.notes.push("The inertia load factor is estimated from an energy balance, so every landing load below is an estimate. Give the drop-test value with --n-inertia.".into());
    }
    if let Some(n) = n_inertia_given {
        a.inputs.push(("--n-inertia".into(), num(n, 3)));
    }
    a.table(
        "loads at the gear legs",
        &["Case", "Clause", "Leg", "Vertical N", "Drag N", "Side N"],
        g.cases
            .iter()
            .flat_map(|k| {
                k.legs.iter().map(move |l| {
                    vec![
                        k.label.clone(),
                        k.clause.clone(),
                        l.leg.clone(),
                        num(l.vertical_n, 0),
                        num(l.drag_n, 0),
                        num(l.side_n, 0),
                    ]
                })
            })
            .collect(),
    );
    let balanced = || g.cases.iter().zip(&g.balance);
    a.table(
        "balance about the CG: x aft, y right, z up; load factors are external loads over weight",
        &[
            "Case",
            "Clause",
            "Mx N.m",
            "My N.m",
            "Mz N.m",
            "nx",
            "ny",
            "nz",
            "ax rad/s2",
            "ay rad/s2",
            "az rad/s2",
        ],
        balanced()
            .map(|(k, b)| {
                let mut row = vec![k.label.clone(), k.clause.clone()];
                row.extend(b.moment_nm.iter().map(|v| num(*v, 0)));
                row.extend(b.load_factor.iter().map(|v| num(*v, 2)));
                row.extend(b.angular_accel_rad_s2.iter().map(|v| num(*v, 2)));
                row
            })
            .collect(),
    );
    a.table(
        "torques on the legs about the vertical axis (positive nose left)",
        &["Case", "Clause", "Leg", "Torque N.m"],
        balanced()
            .flat_map(|(k, b)| {
                b.leg_torques_nm.iter().map(move |(leg, t)| {
                    vec![k.label.clone(), k.clause.clone(), leg.clone(), num(*t, 0)]
                })
            })
            .collect(),
    );
    a.table(
        "tie-down in a 65 knot wind",
        &[
            "Surface",
            "Clause",
            "Position",
            "K",
            "Hinge N.m",
            "System N.m",
            "Pieces",
        ],
        g.tie_down
            .iter()
            .map(|t| {
                vec![
                    t.surface.clone(),
                    "23.415(c)".into(),
                    t.position.clone(),
                    num(t.k, 2),
                    num(t.hinge_moment_nm, 1),
                    num(t.system_moment_nm, 1),
                    t.pieces.to_string(),
                ]
            })
            .collect(),
    );
    if let Some(t) = &g.tie_points {
        a.table(
            &format!(
                "tie-down point loads in a {} wind: rope tension and its force on the fitting",
                t.wind
            ),
            &[
                "Point",
                "Clause",
                "Tension N",
                "x N (aft)",
                "y N",
                "z N",
                "Wind azimuth deg",
                "Condition",
            ],
            t.points
                .iter()
                .map(|p| {
                    let mut row = vec![p.name.clone(), t.clause.clone(), num(p.tension_n, 0)];
                    row.extend(p.force_n.iter().map(|v| num(*v, 0)));
                    row.extend([num(p.azimuth_deg, 0), p.condition.clone()]);
                    row
                })
                .collect(),
        );
    }
    a.assumptions = g.assumptions.clone();
    if let Some(t) = &g.tie_points {
        a.assumptions.extend(t.assumptions.iter().cloned());
    }
    if let Some(f) = &g.airframe {
        let rows = |set: Vec<alder_core::ground_airframe::Range>| {
            set.into_iter()
                .map(|r| {
                    vec![
                        r.quantity.to_string(),
                        num(r.station, 2),
                        num(r.max, 0),
                        r.max_case,
                        num(r.min, 0),
                        r.min_case,
                    ]
                })
                .collect::<Vec<_>>()
        };
        let columns = ["Quantity", "Station", "Max", "Max case", "Min", "Min case"];
        a.table(
            "wing loads of the ground cases with their inertia loads, largest over the span (N, N.m; station is the span fraction)",
            &columns,
            rows(f.wing_extremes()),
        );
        a.table(
            "fuselage loads of the ground cases with their inertia loads, largest over the length (N, N.m; station is x in m)",
            &columns,
            rows(f.fuselage_extremes()),
        );
        a.assumptions.extend(f.assumptions.iter().cloned());
    }
    let d = &g.dynamics;
    a.table(
        "wheel loads, 25.511(b), tires inflated (drag and side of the heavier wheel)",
        &[
            "Case", "Leg", "Unit N", "Heavy N", "Light N", "Drag N", "Side N",
        ],
        d.wheel_loads
            .iter()
            .map(|w| {
                vec![
                    w.case.clone(),
                    w.leg.clone(),
                    num(w.unit_vertical_n, 0),
                    num(w.heavy_wheel_n, 0),
                    num(w.light_wheel_n, 0),
                    num(w.heavy_drag_n, 0),
                    num(w.heavy_side_n, 0),
                ]
            })
            .collect(),
    );
    a.table(
        "wheel loads with deflated tires, 25.511(c)",
        &[
            "Case",
            "Leg",
            "Deflated",
            "Unit N",
            "Inflated wheel N",
            "Deflated wheel N",
        ],
        d.deflated_wheel_loads
            .iter()
            .map(|w| {
                vec![
                    w.case.clone(),
                    w.leg.clone(),
                    w.deflated.to_string(),
                    num(w.unit_vertical_n, 0),
                    num(w.inflated_wheel_n, 0),
                    num(w.deflated_wheel_n, 0),
                ]
            })
            .collect(),
    );
    a.table(
        "dynamic landing with your gear curves, 25.473(c) (ALDER heave and pitch model)",
        &[
            "Condition",
            "Touchdown",
            "Leg",
            "Sink m/s",
            "Peak N",
            "Time s",
            "Stroke m",
            "n CG",
        ],
        d.drop
            .governing()
            .into_iter()
            .map(|r| {
                vec![
                    r.condition.clone(),
                    r.touchdown.clone(),
                    r.leg.clone(),
                    num(r.sink_ms, 2),
                    num(r.peak_n, 0),
                    num(r.time_s, 3),
                    num(r.stroke_m, 3),
                    num(r.n_cg, 2),
                ]
            })
            .collect(),
    );
    a.table(
        "transient response of structural modes to the landing load, 25.305(c)",
        &["Mode", "Frequency Hz", "Amplification", "Load history"],
        d.drop
            .modes
            .iter()
            .map(|m| {
                vec![
                    m.name.clone(),
                    num(m.frequency_hz, 2),
                    num(m.amplification, 3),
                    m.load.clone(),
                ]
            })
            .collect(),
    );
    a.limitations = if part25 {
        lines(&[
            "25.491 taxi, take-off and landing roll (needs a runway profile).",
            "25.511(b) wheel loads, spin-up and springback (25.473(c)(2)), the dynamic landing (25.473(c)) and transient stresses (25.305(c)) need gear and structure data; without it they are not computed (see the warnings).",
            "25.473(d): validation of the gear characteristics is by test.",
            "Cases that need designer data (tail-down attitude, steering torque, brake torque, tie-down and jack points) are left out or not reduced without it (see the warnings).",
        ])
    } else {
        lines(&[
            "Spin-up and spring-back (Appendix D), except through the 23.479(b) minimum in K.",
            "Tip tank dynamics (23.479(d)).",
            "Steering, skiplane, tail bumper, airframe jack point and tie-down point cases are left out when their data is absent (see the warnings).",
        ])
    };
    a
}

/// `alder water`: hull and float landing loads, take-off, bottom pressures, floats and seawings.
pub fn water(w: &WaterLoads) -> Analysis {
    let p = w.part;
    let part25 = p == "25";
    let mut a = load(
        "Water loads",
        if part25 {
            "14 CFR 25.521 to 25.537 and Appendix B to Part 25"
        } else {
            "14 CFR 23.521 to 23.537 and Appendix I to Part 23"
        },
    );
    let pages = if part25 {
        "PDF pp. 444-448 and 570-572"
    } else {
        "PDF pp. 234-238 and 366-367"
    };
    a.verification = format!(
        "Read from printed pages (govinfo {pages}) of the 1 Jan 2017 edition; K1 and K2 are the values lettered on the figure; not an independent validation of the results"
    );
    a.notes = notes(&w.issues);
    a.notes.push(format!(
        "Limit loads. Design landing mass {} kg, take-off mass {} kg, VS0 {} m/s, pitch radius of gyration {} m, wing lift {} W ({p}.525(d)). Up is perpendicular to the keel, pitching moment nose up about the CG, side loads inboard.",
        num(w.design_landing_mass_kg, 0),
        num(w.takeoff_mass_kg, 0),
        num(w.vs0_eas_ms, 2),
        num(w.pitch_radius_m, 3),
        num(w.lift_fraction, 3),
    ));
    a.table(
        "hull or main float landing",
        &[
            "Loading condition",
            "Case",
            "Clause",
            "n_w",
            "x m",
            "Up N",
            "Side N",
            "M N.m",
            "Keel deg",
            "Aft N",
            "Vertical N",
            "Side point y m",
            "Side point z m",
            "K1 x 0.8 up N",
        ],
        w.landing
            .iter()
            .map(|l| {
                vec![
                    l.condition.clone(),
                    l.label.clone(),
                    l.clause.clone(),
                    num(l.n_w, 3),
                    num(l.x_m, 3),
                    num(l.up_n, 0),
                    num(l.side_n, 0),
                    num(l.pitch_moment_nm, 0),
                    opt(l.keel_angle_deg, 2),
                    opt(l.fx_aft_n, 0),
                    opt(l.fz_up_n, 0),
                    opt(l.side_point_yz_m.map(|x| x[0]), 3),
                    opt(l.side_point_yz_m.map(|x| x[1]), 3),
                    opt(l.reduced_up_n, 0),
                ]
            })
            .collect(),
    );
    let t = &w.takeoff;
    a.table(
        "take-off, wing lift zero",
        &[
            "Clause",
            "Mass kg",
            "VS1 m/s",
            "Dead rise deg",
            "Downward n",
        ],
        vec![vec![
            t.clause.clone(),
            num(t.mass_kg, 0),
            num(t.vs1_eas_ms, 2),
            num(t.deadrise_deg, 1),
            num(t.n, 3),
        ]],
    );
    a.table(
        "bottom pressures (keel to chine; unsymmetrical distributed: this on one side, half on the other)",
        &[
            "Body",
            "Clause",
            "x m",
            "K2",
            "Dead rise deg",
            "Keel dead rise deg",
            "Keel kPa",
            "Flare start kPa",
            "Chine kPa",
            "Distributed kPa",
        ],
        w.pressures
            .iter()
            .map(|s| {
                vec![
                    s.body.clone(),
                    format!("{p}.533"),
                    num(s.x_m, 3),
                    num(s.k2, 3),
                    num(s.deadrise_deg, 1),
                    num(s.keel_deadrise_deg, 1),
                    num(s.keel_pa / 1000.0, 1),
                    opt(s.flare_start_pa.map(|v| v / 1000.0), 1),
                    num(s.chine_pa / 1000.0, 1),
                    num(s.distributed_pa / 1000.0, 1),
                ]
            })
            .collect(),
    );
    if let Some(f) = &w.aux_float {
        a.notes.push(format!(
            "Auxiliary float at y = {} m (each of the pair): ry {}, beta_s {} deg, L {} N (formula {} N, three displacements {} N). {} would give a side load of {} N.",
            num(f.y_m, 3),
            num(f.ry, 3),
            num(f.beta_s_deg, 1),
            num(f.load_n, 0),
            num(f.formula_load_n, 0),
            num(f.limit_load_n, 0),
            w.printed_d_source(),
            num(f.printed_d_side_n, 0),
        ));
        a.table(
            "auxiliary float",
            &["Case", "Clause", "x m", "Up N", "Side N", "Aft N"],
            f.cases
                .iter()
                .map(|k| {
                    vec![
                        k.label.clone(),
                        k.clause.clone(),
                        num(k.x_m, 3),
                        num(k.up_n, 0),
                        num(k.side_n, 0),
                        num(k.aft_n, 0),
                    ]
                })
                .collect(),
        );
    }
    let xyz = |v: [f64; 3]| format!("{}, {}, {}", num(v[0], 3), num(v[1], 3), num(v[2], 3));
    a.table(
        "seawing design loads from your test data",
        &[
            "Seawing",
            "Clause",
            "Force x, y, z N",
            "At x, y, z m",
            "Source",
        ],
        w.seawing
            .iter()
            .map(|s| {
                vec![
                    s.name.clone(),
                    format!("{p}.537"),
                    xyz(s.force_n),
                    xyz(s.point_m),
                    s.source.clone(),
                ]
            })
            .collect(),
    );
    a.assumptions = w.assumptions.clone();
    a.limitations = w.not_computed.clone();
    a
}

/// The cabin results of `alder fuselage` that Section 9 does not tabulate.
pub fn cabin(f: &FuselageLoads) -> Analysis {
    let c = &f.cabin;
    let mut a = load(
        "Cabin pressure and emergency-landing cases",
        "14 CFR 23.365 and 23.561 or 25.365 and 25.561",
    );
    a.verification = "See Section 9 for the fuselage loads they combine with; not an independent validation of the results".into();
    a.notes = notes(&f.issues);
    if c.stall_speed_factor > 1.0 {
        a.notes.push(format!(
            "23.562(d)(1): the 23.561(b) factors include x {}.",
            num(c.stall_speed_factor, 3)
        ));
    }
    let sec = if f.pressure_clause.starts_with("25.") {
        "25"
    } else {
        "23"
    };
    a.table(
        "flight loads with pressure from 0 to the relief setting, limit",
        &[
            "x m",
            "Clause",
            "Shear N",
            "Bending max N.m",
            "Bending min N.m",
            "Lateral N.m",
            "Axial N",
            "Hoop max N/m",
            "Hoop min N/m",
        ],
        c.combined
            .iter()
            .map(|p| {
                vec![
                    num(p.x_m, 2),
                    format!("{sec}.365(a), (b)"),
                    num(p.shear_n, 0),
                    num(p.bending_max_nm, 0),
                    num(p.bending_min_nm, 0),
                    num(p.lateral_bending_nm, 0),
                    num(p.axial_max_n, 0),
                    num(p.hoop_max_n_per_m, 0),
                    num(p.hoop_min_n_per_m, 0),
                ]
            })
            .collect(),
    );
    a.table(
        "pressure to combine with the ground cases",
        &["x m", "Clause", "Axial N", "Hoop N/m"],
        c.landing
            .iter()
            .map(|p| {
                vec![
                    num(p.x_m, 2),
                    format!("{sec}.365(c)"),
                    num(p.axial_n, 0),
                    num(p.hoop_n_per_m, 0),
                ]
            })
            .collect(),
    );
    a.table(
        "partition and floor loads from decompression",
        &[
            "Partition",
            "Clause",
            "Pressure Pa",
            "Force N",
            "Basis",
            "Level",
        ],
        c.partitions
            .iter()
            .map(|p| {
                vec![
                    p.name.clone(),
                    p.clause.clone(),
                    num(p.delta_p_pa, 0),
                    num(p.force_n, 0),
                    if p.given {
                        "your venting analysis"
                    } else {
                        "no venting relief"
                    }
                    .into(),
                    if p.ultimate { "ultimate" } else { "limit" }.into(),
                ]
            })
            .collect(),
    );
    a.table(
        "emergency landing, airplane conditions, ultimate",
        &["Case", "Clause", "Condition", "Longitudinal N", "Normal N"],
        c.crash_cases
            .iter()
            .map(|k| {
                vec![
                    k.label.clone(),
                    k.clause.clone(),
                    k.condition.clone(),
                    num(k.longitudinal_n, 0),
                    num(k.normal_n, 0),
                ]
            })
            .collect(),
    );
    if a.tables.is_empty() {
        a.notes.push(
            "No pressure-combination or airplane emergency-landing case applies to this contract."
                .into(),
        );
    }
    a.assumptions = f.assumptions.clone();
    a
}

/// `alder truss`: rear lift truss, reversed airflow.
pub fn truss(t: &TrussLoads) -> Analysis {
    let mut a = load("Rear lift truss, reversed airflow", "14 CFR 23.369");
    a.verification = "Read from the page image of printed p. 223 of the 1 Jan 2017 edition; not an independent validation of the results".into();
    a.notes = notes(&t.issues);
    a.notes.push("Limit loads, air load only.".into());
    a.table(
        "design condition and wing root loads",
        &[
            "Clause",
            "W/S lb/ft2",
            "V m/s EAS",
            "q Pa",
            "Total N",
            "Root shear N",
            "Root bending N.m",
            "Root torsion N.m",
        ],
        vec![vec![
            "23.369(a), (b)".into(),
            num(t.wing_loading_lb_ft2, 2),
            num(t.v_eas_ms, 1),
            num(t.q_pa, 0),
            num(t.total_n, 0),
            num(t.root_shear_n, 0),
            num(t.root_bending_nm, 0),
            num(t.root_torsion_nm, 0),
        ]],
    );
    a.table(
        "strut load (tension positive)",
        &["Rear spar share", "Vertical N", "Axial N", "Angle deg"],
        t.strut
            .iter()
            .map(|s| {
                vec![
                    num(s.rear_spar_share, 3),
                    num(s.vertical_n, 0),
                    num(s.axial_n, 0),
                    num(s.angle_deg, 1),
                ]
            })
            .collect(),
    );
    a.assumptions = t.assumptions.clone();
    a
}

/// `alder pitch` without `--mil-class`: the pitch manoeuvres of 23.423(a) or 25.331(c).
pub fn pitch_manoeuvres(p: &PitchLoads) -> Analysis {
    let part25 = p.manoeuvres.iter().any(|m| m.clause.starts_with("25."));
    let mut a = load(
        "Pitch manoeuvres, horizontal tail loads",
        if part25 {
            "14 CFR 25.331(c)"
        } else {
            "14 CFR 23.423(a)"
        },
    );
    a.estimated = true;
    a.verification = "Control inputs read from the printed pages of the 1 Jan 2017 edition (pp. 226 and 423-425); the response is ALDER's linear short-period model with your [pitch_control] derivatives".into();
    a.notes = notes(&p.issues);
    a.notes.push("Limit horizontal tail loads, positive up: balancing load at the instantaneous load factor plus the pitching inertia term. The time histories are not tabulated here; alder pitch --json writes them.".into());
    a.table(
        "manoeuvres and largest tail loads (ESTIMATE)",
        &[
            "Loading condition",
            "Clause",
            "Direction",
            "Speed",
            "V m/s EAS",
            "Altitude m",
            "w rad/s",
            "Hold s",
            "Scale",
            "Control deg",
            "n extreme",
            "q rad/s",
            "q' rad/s2",
            "Tail up N",
            "Tail down N",
            "Reached",
            "Trim offset deg",
            "System input",
        ],
        p.manoeuvres
            .iter()
            .map(|m| {
                vec![
                    m.condition.clone(),
                    m.clause.clone(),
                    if m.nose_up { "nose up" } else { "nose down" }.into(),
                    m.speed.into(),
                    num(m.v_eas_ms, 1),
                    num(m.altitude_m, 0),
                    opt(m.omega_rad_s, 2),
                    num(m.hold_s, 2),
                    num(m.scale, 2),
                    num(m.control_deg, 1),
                    num(m.n_extreme, 2),
                    num(m.pitch_rate_max_rad_s, 2),
                    num(m.pitch_accel_max_rad_s2, 2),
                    num(m.max_up.tail_load_n, 0),
                    num(m.max_down.tail_load_n, 0),
                    if m.reached { "yes" } else { "no" }.into(),
                    num(m.trim_offset_deg, 1),
                    m.system.clone().unwrap_or_else(|| "-".into()),
                ]
            })
            .collect(),
    );
    a.assumptions = p.assumptions.clone();
    a
}

/// `alder residual`: residual-strength load sets and the 25.302 factors.
pub fn residual(r: &ResidualLoads) -> Analysis {
    let mut a = load(
        "Residual-strength load sets",
        "14 CFR 23.571 to 23.573, 25.571(b), (e) and 25.302",
    );
    a.verification = "Read from page images (23.571-23.573 and 25.571 of the 1 Jan 2017 edition; 25.302 from Federal Register 89 FR 68732-68734); not an independent validation of the results".into();
    a.notes = notes(&r.issues);
    a.notes
        .push("Loads only: the strength showing is your analysis or test.".into());
    a.table(
        "largest and smallest loads of each set, after its factor",
        &[
            "Clause",
            "Description",
            "Quantity",
            "Factor",
            "Max",
            "Max case",
            "Min",
            "Min case",
        ],
        r.rows
            .iter()
            .map(|k| {
                vec![
                    k.clause.clone(),
                    k.description.clone(),
                    k.quantity.clone(),
                    num(k.factor, 3),
                    num(k.max, 0),
                    k.max_case.clone(),
                    num(k.min, 0),
                    k.min_case.clone(),
                ]
            })
            .collect(),
    );
    a.table(
        "pressure loads",
        &["Clause", "x m", "Axial N", "Hoop N/m", "Description"],
        r.pressure
            .iter()
            .map(|p| {
                vec![
                    p.clause.clone(),
                    num(p.x_m, 2),
                    num(p.axial_n, 0),
                    num(p.hoop_n_per_m, 0),
                    p.description.clone(),
                ]
            })
            .collect(),
    );
    a.table(
        "loads with the systems working (25.302(b))",
        &["Load", "Unit", "Limit", "FS", "Ultimate"],
        r.operative_loads
            .iter()
            .map(|l| {
                vec![
                    l.name.clone(),
                    l.unit.clone(),
                    num(l.limit, 0),
                    num(l.factor_of_safety, 3),
                    num(l.ultimate, 0),
                ]
            })
            .collect(),
    );
    a.table(
        "system failure conditions, factors of safety (25.302)",
        &[
            "Condition",
            "Clause",
            "Applies",
            "FS occurrence",
            "Qj",
            "FS continuation",
            "Indicate (d)(2)",
        ],
        r.failures
            .iter()
            .map(|f| {
                vec![
                    f.condition.clone(),
                    "25.302".into(),
                    if f.applies {
                        "yes"
                    } else {
                        "no (extremely improbable)"
                    }
                    .into(),
                    opt(f.fs_occurrence, 3),
                    f.qj.map_or_else(|| "-".into(), |q| format!("{q:.2e}")),
                    opt(f.fs_continuation, 3),
                    f.indication_required
                        .map_or("-", |x| if x { "yes" } else { "no" })
                        .into(),
                ]
            })
            .collect(),
    );
    a.table(
        "system failure conditions, loads (25.302)",
        &[
            "Condition",
            "Clause",
            "Phase",
            "Load",
            "Unit",
            "Limit",
            "FS",
            "Ultimate",
            "Residual",
        ],
        r.failure_loads
            .iter()
            .map(|l| {
                vec![
                    l.condition.clone(),
                    "25.302".into(),
                    l.phase.into(),
                    l.name.clone(),
                    l.unit.clone(),
                    num(l.limit, 0),
                    num(l.factor_of_safety, 3),
                    num(l.ultimate, 0),
                    num(l.residual, 0),
                ]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a
}

/// `alder engine`: mount torque and side loads and, when computed, the gyroscopic loads.
pub fn engine(e: &EngineLoads, part25: bool, cylinders: Option<u32>) -> Vec<Analysis> {
    let mut a = load(
        "Engine mount loads",
        if part25 {
            "14 CFR 25.361 to 25.363"
        } else {
            "14 CFR 23.361 and 23.363"
        },
    );
    let pages = if part25 { "432-434" } else { "222-223" };
    a.verification = format!(
        "Read from printed pages {pages} of the 1 Jan 2017 edition; not an independent validation of the results"
    );
    a.notes = notes(&e.issues);
    a.notes.push(format!(
        "Limit loads unless the case says ULTIMATE. Condition A load factor n = {}.",
        num(e.n_a, 3)
    ));
    if let Some(c) = cylinders {
        a.inputs.push(("--cylinders".into(), c.to_string()));
    }
    a.table(
        "torque and inertia loads on the engine mount",
        &[
            "Engine",
            "Case",
            "Clause",
            "Torque N.m",
            "Vertical N",
            "Side N",
        ],
        e.cases
            .iter()
            .map(|k| {
                vec![
                    k.engine.clone(),
                    k.label.clone(),
                    k.clause.clone(),
                    num(k.torque_nm, 0),
                    num(k.vertical_n, 0),
                    num(k.side_n, 0),
                ]
            })
            .collect(),
    );
    let v3 = |v: [f64; 3]| v.map(|x| num(x, 0));
    a.table(
        "loads into the supporting structure (force N, moment N.m about the reference point; side load and torque act either way)",
        &[
            "Engine",
            "Case",
            "Clause",
            "Carried by",
            "Ref x, y, z m",
            "Fx",
            "Fy",
            "Fz",
            "Mx",
            "My",
            "Mz",
            "Torque",
        ],
        e.support
            .iter()
            .map(|k| {
                let mut row = vec![
                    k.engine.clone(),
                    k.label.clone(),
                    k.clause.clone(),
                    k.carried_by.into(),
                    k.ref_m.map(|x| num(x, 2)).join(", "),
                ];
                row.extend(v3(k.force_n));
                row.extend(v3(k.moment_nm));
                row.push(num(k.torque_nm, 0));
                row
            })
            .collect(),
    );
    a.table(
        "25.362 ULTIMATE transient loads with 1 g flight load, at the engine CG (N, N.m)",
        &[
            "Engine", "Set", "Clause", "Fx", "Fy", "Fz", "Mx", "My", "Mz",
        ],
        e.transient
            .iter()
            .map(|k| {
                let mut row = vec![k.engine.clone(), k.name.clone(), k.clause.clone()];
                row.extend(v3(k.force_n));
                row.extend(v3(k.moment_nm));
                row
            })
            .collect(),
    );
    a.assumptions = e.assumptions.clone();
    a.limitations = if part25 {
        lines(&[
            "25.362 transient loads other than those given in the contract (they come from your dynamic analysis).",
        ])
    } else {
        lines(&["Engine failure (23.367)."])
    };
    let mut out = vec![a];
    if !e.gyro.is_empty() {
        let mut g = load(
            "Engine gyroscopic loads",
            if part25 {
                "14 CFR 25.371"
            } else {
                "14 CFR 23.371"
            },
        );
        g.estimated = e.gyro.iter().any(|k| k.label.contains("(estimate)"));
        let pages = if part25 { "pages 432-434" } else { "page 223" };
        g.verification = format!(
            "Read from printed {pages} of the 1 Jan 2017 edition; not an independent validation of the results. Cases marked (estimate) use an angular velocity that the rule does not print"
        );
        g.notes.push("Limit moments on the engine mount at the maximum rotating speed. Signed (nose-up pitch rate and nose-right yaw rate positive; reversing a rate reverses its moment) where the propulsor has rotation_sense, magnitudes otherwise. The warnings of the run are with the engine mount loads.".into());
        g.table(
            "gyroscopic moments",
            &[
                "Engine",
                "Case",
                "Clause",
                "q rad/s",
                "r rad/s",
                "n",
                "H kg.m2/s",
                "Pitch N.m",
                "Yaw N.m",
                "Resultant N.m",
            ],
            e.gyro
                .iter()
                .map(|k| {
                    vec![
                        k.engine.clone(),
                        k.label.clone(),
                        k.clause.clone(),
                        num(k.pitch_rate_rad_s, 3),
                        num(k.yaw_rate_rad_s, 3),
                        num(k.load_factor, 2),
                        num(k.angular_momentum_nms, 1),
                        num(
                            k.pitching_moment_signed_nm.unwrap_or(k.pitching_moment_nm),
                            0,
                        ),
                        num(k.yawing_moment_signed_nm.unwrap_or(k.yawing_moment_nm), 0),
                        num(k.resultant_nm, 0),
                    ]
                })
                .collect(),
        );
        if !part25 {
            g.limitations = lines(&[
                "Propeller aerodynamic loads and maximum continuous thrust of 23.371, and the additions of 23.371(b) and (c) beyond the cases listed.",
            ]);
        }
        out.push(g);
    }
    out
}

/// `alder roll`: the unsymmetrical wing airload cases.
pub fn rolling(r: &RollingLoads, part25: bool) -> Analysis {
    let mut a = load(
        "Unsymmetrical wing loads",
        if part25 {
            "14 CFR 25.349(b)"
        } else {
            "14 CFR 23.349(a)"
        },
    );
    a.estimated = part25;
    let page = if part25 { "431" } else { "221" };
    a.verification = format!(
        "Read from printed page {page} of the 1 Jan 2017 edition; not an independent validation of the results"
    );
    a.notes = notes(&r.issues);
    a.notes.push(
        "Limit loads at the wing root. Net roll and shear are reacted by the fuselage and centre section."
            .into(),
    );
    a.table(
        "root loads of the two sides",
        &[
            "Case",
            "Clause",
            "n",
            "V EAS m/s",
            "Other side fraction",
            "Loaded root Mx kN.m",
            "Other root Mx kN.m",
            "Net roll kN.m",
            "Net shear kN",
        ],
        r.cases
            .iter()
            .map(|k| {
                vec![
                    k.label.clone(),
                    k.clause.clone(),
                    num(k.n, 2),
                    num(k.v_eas_ms, 1),
                    num(k.other_side_fraction, 2),
                    num(k.loaded_side.mx_nm / 1000.0, 1),
                    num(k.other_side.mx_nm / 1000.0, 1),
                    num(k.net_rolling_moment_nm / 1000.0, 1),
                    num(k.net_shear_n / 1000.0, 1),
                ]
            })
            .collect(),
    );
    let balanced: Vec<Vec<String>> = r
        .cases
        .iter()
        .filter_map(|k| {
            let (p, l, o) = (
                k.roll_accel_rad_s2?,
                k.balanced_loaded_side?,
                k.balanced_other_side?,
            );
            Some(vec![
                k.label.clone(),
                num(p, 2),
                num(l.0 / 1000.0, 1),
                num(l.1 / 1000.0, 1),
                num(o.0 / 1000.0, 1),
                num(o.1 / 1000.0, 1),
            ])
        })
        .collect();
    if !balanced.is_empty() {
        a.table(
            "root loads with the unbalanced moment reacted by the roll inertia of the principal masses (23.347(a), 25.349)",
            &[
                "Case",
                "Roll accel rad/s2",
                "Loaded root shear kN",
                "Loaded root Mx kN.m",
                "Other root shear kN",
                "Other root Mx kN.m",
            ],
            balanced,
        );
    }
    a.assumptions = r.assumptions.clone();
    a
}

/// `alder roll`: the steady rolling manoeuvres of 25.349(a), or with `mil` those of
/// MIL-A-8861B(AS) 3.3.1 and 3.3.2 (`--mil-class`).
pub fn roll_manoeuvres(m: &[RollManoeuvre], mil: bool) -> Analysis {
    let mut a = if mil {
        Analysis::new(
            AnalysisGroup::Military,
            "MIL rolling manoeuvres",
            "MIL-A-8861B(AS) 3.3.1 and 3.3.2",
        )
    } else {
        load("Steady rolling manoeuvres", "14 CFR 25.349(a)")
    };
    a.estimated = true;
    a.verification = if mil {
        "Speeds, load factors and roll-rate cap compared with printed pages 15 and 16 of MIL-A-8861B(AS); strip-theory estimate, not validated".into()
    } else {
        "25.349(a) read from printed page 431 of the 1 Jan 2017 edition; the load distribution is ALDER's strip-theory reading (the rule states none) and is not validated".into()
    };
    a.notes.push("Limit loads, ESTIMATE: strip-theory steady roll, symmetric part scaled linearly from point A. Root loads are (shear, Mx) of each wing.".into());
    a.table(
        "roll conditions and increments",
        &[
            "Case",
            "Clause",
            "V EAS m/s",
            "n",
            "Aileron deg",
            "Roll rate deg/s",
            "Shear increment kN",
            "Bending increment kN.m",
        ],
        m.iter()
            .map(|k| {
                vec![
                    k.label.clone(),
                    k.clause.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.n, 2),
                    num(k.aileron_deg, 2),
                    num(k.roll_rate_rad_s.to_degrees(), 2),
                    num(k.root_shear_increment_n / 1000.0, 2),
                    num(k.bending_increment_at_aileron_nm / 1000.0, 1),
                ]
            })
            .collect(),
    );
    a.table(
        "total root loads",
        &[
            "Case",
            "Clause",
            "Down-aileron wing shear kN",
            "Down-aileron wing Mx kN.m",
            "Other wing shear kN",
            "Other wing Mx kN.m",
        ],
        m.iter()
            .map(|k| {
                vec![
                    k.label.clone(),
                    k.clause.clone(),
                    num(k.down_aileron_wing.0 / 1000.0, 1),
                    num(k.down_aileron_wing.1 / 1000.0, 1),
                    num(k.other_wing.0 / 1000.0, 1),
                    num(k.other_wing.1 / 1000.0, 1),
                ]
            })
            .collect(),
    );
    let torsion: Vec<Vec<String>> = m
        .iter()
        .filter_map(|k| {
            Some(vec![
                k.label.clone(),
                k.clause.clone(),
                num(k.torsion_increment_nm?, 0),
            ])
        })
        .collect();
    if torsion.is_empty() {
        a.notes.push(
            "Wing torsion of the aileron deflections not computed: give aileron.section_cm_delta_per_rad."
                .into(),
        );
    } else {
        a.table(
            "wing root torsion increment of the down-going aileron's wing (the other wing takes the opposite)",
            &["Case", "Clause", "Torsion increment N.m"],
            torsion,
        );
    }
    a.assumptions = lines(&[
        "Aileron lift on the aileron span from the contract's roll control derivative; roll-damping lift over the semi-span set so the rolling moments cancel.",
        "Bending increment is at the aileron's inboard station; the steady roll is moment-balanced at the root.",
    ]);
    a.limitations = if mil {
        lines(&[
            "Yawing effects (zero sideslip is assumed). The rolling acceleration and the check of the roll of 3.3.1, which can be much larger, are in \"MIL rolling acceleration and check\".",
            "Flap airloads in the 3.3.2 landing approach: the clean wing is used.",
        ])
    } else {
        Vec::new()
    };
    a
}

/// `alder roll --mil-class`: the rolling acceleration and the check of the roll of MIL-A-8861B(AS) 3.3.1.
pub fn mil_roll_transients(
    cases: &[MilRollTransient],
    assumptions: &[String],
    warnings: &[Issue],
) -> Analysis {
    let mut a = Analysis::new(
        AnalysisGroup::Military,
        "MIL rolling acceleration and check",
        "MIL-A-8861B(AS) 3.3.1 and 3.3.2",
    );
    a.estimated = true;
    a.verification = "3.3.1 and 3.3.2 compared with printed pages 15 and 16 of MIL-A-8861B(AS); the step-input strip model and the reading of the check are ALDER's, not validated".into();
    // the roll inertia divides these loads, so its warning goes with them
    a.notes = notes(warnings);
    a.notes.push("Limit loads, ESTIMATE: lateral control taken as a step, rigid-wing strip loads, the rolling moment reacted by the roll inertia. Root loads are (shear, Mx) of each wing, \"down\" being the wing whose aileron is down at that instant.".into());
    a.table(
        "total root loads",
        &[
            "Case",
            "Clause",
            "V EAS m/s",
            "n",
            "Aileron deg",
            "Roll rate deg/s",
            "Roll accel rad/s2",
            "Down-aileron wing shear kN",
            "Down-aileron wing Mx kN.m",
            "Other wing shear kN",
            "Other wing Mx kN.m",
        ],
        cases
            .iter()
            .map(|k| {
                vec![
                    k.label.clone(),
                    k.clause.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.n, 2),
                    num(k.aileron_deg, 2),
                    num(k.roll_rate_rad_s.to_degrees(), 2),
                    k.roll_accel_rad_s2
                        .map_or_else(|| "no inertia".into(), |x| num(x, 3)),
                    num(k.down_aileron_wing.0 / 1000.0, 1),
                    num(k.down_aileron_wing.1 / 1000.0, 1),
                    num(k.other_wing.0 / 1000.0, 1),
                    num(k.other_wing.1 / 1000.0, 1),
                ]
            })
            .collect(),
    );
    a.table(
        "airload increments without inertia relief",
        &[
            "Case",
            "Clause",
            "Root shear kN",
            "Root Mx kN.m",
            "Bending at aileron station kN.m",
            "Torsion increment N.m",
        ],
        cases
            .iter()
            .map(|k| {
                vec![
                    k.label.clone(),
                    k.clause.clone(),
                    num(k.root_shear_increment_n / 1000.0, 2),
                    num(k.root_mx_increment_nm / 1000.0, 1),
                    num(k.bending_airload_at_aileron_nm / 1000.0, 1),
                    k.torsion_increment_nm
                        .map_or_else(|| "not computed".into(), |t| num(t, 0)),
                ]
            })
            .collect(),
    );
    let worst = alder_core::rolling::worst_outboard_mil(cases);
    if !worst.is_empty() {
        a.table(
            "vertical load factor increment of the engines and point masses off the centreline",
            &["Mass", "y m", "Increment +/-"],
            worst
                .iter()
                .map(|(name, y, dn)| vec![name.to_string(), num(*y, 2), num(*dn, 3)])
                .collect(),
        );
    }
    a.assumptions = assumptions.to_vec();
    a
}

/// `alder roll`: the maximum angular acceleration of 25.349(a)(1), roll rate zero.
pub fn roll_accelerations(cases: &[RollAccelCase], issues: &[Issue]) -> Analysis {
    let mut a = load(
        "Rolling maximum angular acceleration",
        "14 CFR 25.349(a)(1)",
    );
    a.estimated = true;
    a.verification = "25.349(a) read from printed page 431 of the 1 Jan 2017 edition; the load distribution is ALDER's strip-theory reading (the rule states none) and is not validated".into();
    // the roll inertia divides these loads, so its warning goes with them
    let inertia: Vec<Issue> = issues
        .iter()
        .filter(|i| i.path == "directional.ixx_kgm2")
        .cloned()
        .collect();
    a.notes = notes(&inertia);
    a.notes.push("Limit loads, ESTIMATE: strip-theory aileron load with no roll damping, the rolling moment reacted by the roll inertia. Root loads are (shear, Mx) of each wing.".into());
    a.table(
        "total root loads",
        &[
            "Case",
            "Clause",
            "Aileron deg",
            "Roll accel rad/s2",
            "Down-aileron wing shear kN",
            "Down-aileron wing Mx kN.m",
            "Other wing shear kN",
            "Other wing Mx kN.m",
            "Torsion increment N.m",
        ],
        cases
            .iter()
            .map(|k| {
                vec![
                    k.label.clone(),
                    k.clause.clone(),
                    num(k.aileron_deg, 2),
                    num(k.roll_accel_rad_s2, 3),
                    num(k.down_aileron_wing.0 / 1000.0, 1),
                    num(k.down_aileron_wing.1 / 1000.0, 1),
                    num(k.other_wing.0 / 1000.0, 1),
                    num(k.other_wing.1 / 1000.0, 1),
                    k.torsion_increment_nm
                        .map_or_else(|| "not computed".into(), |t| num(t, 0)),
                ]
            })
            .collect(),
    );
    let worst = alder_core::rolling::worst_outboard(cases);
    if !worst.is_empty() {
        a.table(
            "vertical load factor increment of the engines and point masses off the centreline",
            &["Mass", "y m", "Increment +/-"],
            worst
                .iter()
                .map(|(name, y, dn)| vec![name.to_string(), num(*y, 2), num(*dn, 3)])
                .collect(),
        );
    }
    a
}

/// `alder roll --aileron`: the torsion increment of 23.349(b).
pub fn aileron_torsion(cases: &[AileronCase], eta0: f64, eta1: f64, delta_deg: f64) -> Analysis {
    let mut a = load("Aileron torsion increment", "14 CFR 23.349(b)");
    a.verification = "Read from printed page 221 of the 1 Jan 2017 edition; the aileron deflection and span are inputs (23.455 was not read); not an independent validation of the results".into();
    a.inputs.push((
        "--aileron".into(),
        format!("semi-span {eta0} to {eta1}, down deflection {delta_deg} deg"),
    ));
    a.notes.push(
        "Limit loads; dCm = -0.01 x deflection in degrees, added to the down-going side.".into(),
    );
    a.table(
        "wing root torsion",
        &[
            "Case",
            "Clause",
            "V EAS m/s",
            "n",
            "dCm",
            "Torsion increment N.m",
            "Root torsion N.m",
        ],
        cases
            .iter()
            .map(|k| {
                vec![
                    k.label.clone(),
                    k.clause.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.n, 2),
                    num(k.delta_cm, 3),
                    num(k.torsion_increment_nm, 0),
                    num(k.root_torsion_nm, 0),
                ]
            })
            .collect(),
    );
    a
}

/// `alder gust` (vertical). The dynamic rows of the indicial-lift run are in Section 11 and are not
/// repeated; those of a quasi-steady run differ from it, so they are tabulated here.
pub fn gust(r: &GustResult, quasi_steady: bool, correlated: bool) -> Analysis {
    let mut a = load("Discrete gust, symmetric", "14 CFR 25.341(a)");
    a.estimated = true;
    a.verification = "25.341(a) read from printed page 428 of the 1 Jan 2017 edition; a rigid-body heave check, not independently verified and not a 25.341 means of compliance".into();
    a.notes = notes(&r.issues);
    a.notes.push(format!(
        "Limit values. Fg at sea level {} (Zmo {} m), rising linearly to 1.0 at Zmo. Gust velocities in ft/s EAS and gradient distances in ft, as the rule states them.",
        num(r.fg_sea_level, 4),
        num(r.zmo_m, 0)
    ));
    let clause = "25.341(a)";
    a.table(
        "governing gust by speed point",
        &[
            "Condition",
            "Point",
            "Clause",
            "V EAS m/s",
            "Altitude m",
            "Uref ft/s",
            "Fg",
            "H ft",
            "Uds ft/s",
        ],
        r.rows
            .iter()
            .map(|w| {
                vec![
                    w.condition.clone(),
                    w.label.clone(),
                    clause.into(),
                    num(w.v_eas_ms, 1),
                    num(w.altitude_m, 0),
                    num(w.uref_fps, 1),
                    num(w.fg, 3),
                    num(w.response.h_ft, 1),
                    num(w.response.uds_fps, 2),
                ]
            })
            .collect(),
    );
    a.table(
        "load factors",
        &[
            "Condition",
            "Mass kg",
            "Point",
            "Clause",
            "dn quasi-static",
            "dn rigid",
            "n up",
            "n down",
            "n preliminary (vn)",
        ],
        r.rows
            .iter()
            .map(|w| {
                vec![
                    w.condition.clone(),
                    num(w.mass_kg, 0),
                    w.label.clone(),
                    clause.into(),
                    num(w.response.dn_quasi_static, 3),
                    num(w.response.dn, 3),
                    num(w.n_up, 3),
                    num(w.n_down, 3),
                    num(w.n_up_preliminary, 3),
                ]
            })
            .collect(),
    );
    device_table(
        &mut a,
        "speed-control device extended, dynamic discrete gust",
        "25.373(a), 25.341(a)",
        r.devices.iter().flat_map(|d| {
            d.row.channels.iter().map(move |c| DeviceLoad {
                device: &d.device,
                condition: &d.row.condition,
                point: &d.row.label,
                v_eas_ms: d.row.v_eas_ms,
                quantity: c.flexible.name,
                unit: c.flexible.unit,
                increment: c.flexible.peak(),
                one_g: d.one_g.of(c.flexible.name),
            })
        }),
    );
    a.assumptions = r.assumptions.clone();
    if r.dynamic.is_empty() {
        if correlated {
            a.notes.push("No time-correlated loads: the contract has no symmetric [[flexible]] modes, so there is no dynamic model.".into());
        }
    } else if !quasi_steady {
        a.notes.push(
            "The dynamic response of the flexible model, with its time-correlated loads and assumptions, is not repeated here: it is in Section 11 (which stays Pending if the report was built from a --results file without it)."
                .into(),
        );
        a.assumptions.retain(|x| {
            ![
                "Dynamic analysis",
                "Wing torsion",
                "Pitch and tail",
                "Gradient distance scanned from 30 to 350 ft for each",
                "Mode damping",
            ]
            .iter()
            .any(|p| x.starts_with(p))
        });
    } else {
        a.table(
            "quasi-steady dynamic response (increments over 1 g)",
            &[
                "Condition",
                "Point",
                "Clause",
                "Quantity",
                "Altitude m",
                "H ft",
                "Flexible",
                "Rigid H ft",
                "Rigid",
                "Ratio",
            ],
            r.dynamic
                .iter()
                .flat_map(|d| {
                    d.channels.iter().map(move |c| {
                        vec![
                            d.condition.clone(),
                            d.label.clone(),
                            clause.into(),
                            quantity(c.flexible.name, c.flexible.unit),
                            num(c.altitude_m, 0),
                            num(c.flexible.h_ft, 1),
                            sci(c.flexible.peak()),
                            num(c.rigid.h_ft, 1),
                            sci(c.rigid.peak()),
                            num(c.flexible.peak() / c.rigid.peak(), 3),
                        ]
                    })
                })
                .collect(),
        );
        if correlated {
            a.table(
                "quasi-steady time-correlated loads (up gust; the down gust changes every sign)",
                &[
                    "Condition",
                    "Point",
                    "Clause",
                    "Governing quantity",
                    "H ft",
                    "Quantities at that instant",
                ],
                r.dynamic
                    .iter()
                    .flat_map(|d| {
                        d.channels.iter().map(move |c| {
                            vec![
                                d.condition.clone(),
                                d.label.clone(),
                                "AC 25.341-1 para 6.3.2.3".into(),
                                quantity(c.flexible.name, c.flexible.unit),
                                num(c.flexible.h_ft, 1),
                                c.flexible
                                    .correlated
                                    .iter()
                                    .map(|(n, v)| format!("{n} {v:.4e}"))
                                    .collect::<Vec<_>>()
                                    .join("; "),
                            ]
                        })
                    })
                    .collect(),
            );
        }
    }
    a
}

/// `alder gust --lateral`, with the tables of `--round-clock` and `--multi-axis` when computed.
pub fn gust_lateral(r: &LatResult) -> Analysis {
    let mut a = load(
        "Discrete gust, sway-yaw-roll model",
        "14 CFR 25.341(a) and (c), AC 25.341-1",
    );
    a.estimated = true;
    a.verification = "25.341(a) read from printed page 428 of the 1 Jan 2017 edition; preliminary dynamic analysis, not independently verified and not a 25.341 means of compliance".into();
    a.notes = notes(&r.issues);
    a.notes.push(format!(
        "Limit increments over level flight; the opposite gust is the mirror image. Fg at sea level {} (Zmo {} m); {}. Uds in ft/s EAS and H in ft.",
        num(r.fg_sea_level, 4),
        num(r.zmo_m, 0),
        if r.unsteady {
            "indicial unsteady lift with gust delay"
        } else {
            "quasi-steady lift with a simultaneous gust"
        }
    ));
    let mut conditions: Vec<&str> = Vec::new();
    for d in &r.rows {
        if !conditions.contains(&d.condition.as_str()) {
            conditions.push(&d.condition);
            a.notes.push(format!(
                "Condition {}: {} kg, Izz {} kg.m2.",
                d.condition,
                num(d.mass_kg, 0),
                num(d.izz_kgm2, 0)
            ));
        }
    }
    let clause = "25.341(a)";
    a.table(
        "critical lateral gust",
        &[
            "Condition",
            "Point",
            "Clause",
            "V EAS m/s",
            "Quantity",
            "Altitude m",
            "H ft",
            "Uds ft/s",
            "Limit increment",
        ],
        r.rows
            .iter()
            .flat_map(|d| {
                d.channels.iter().map(move |c| {
                    vec![
                        d.condition.clone(),
                        d.label.clone(),
                        clause.into(),
                        num(d.v_eas_ms, 1),
                        quantity(c.result.name, c.result.unit),
                        num(c.altitude_m, 0),
                        num(c.result.h_ft, 1),
                        num(c.result.uds_fps, 2),
                        sci(c.result.peak()),
                    ]
                })
            })
            .collect(),
    );
    a.table(
        "comparison with quasi-steady lift",
        &[
            "Condition",
            "Point",
            "Clause",
            "Quantity",
            "Limit increment",
            "Quasi-steady H ft",
            "Quasi-steady increment",
            "Ratio",
        ],
        r.rows
            .iter()
            .flat_map(|d| {
                d.channels.iter().map(move |c| {
                    vec![
                        d.condition.clone(),
                        d.label.clone(),
                        clause.into(),
                        quantity(c.result.name, c.result.unit),
                        sci(c.result.peak()),
                        num(c.quasi_steady.h_ft, 1),
                        sci(c.quasi_steady.peak()),
                        num(c.result.peak() / c.quasi_steady.peak(), 3),
                    ]
                })
            })
            .collect(),
    );
    a.table(
        "round-the-clock gust (peak of sqrt(vertical^2 + lateral^2); angle from vertical)",
        &[
            "Condition",
            "Point",
            "Clause",
            "Quantity",
            "Altitude m",
            "H ft",
            "Vertical",
            "Lateral",
            "Combined",
            "Angle deg",
        ],
        r.round_clock
            .iter()
            .map(|m| {
                vec![
                    m.condition.clone(),
                    m.label.clone(),
                    clause.into(),
                    quantity(m.quantity, m.unit),
                    num(m.altitude_m, 0),
                    num(m.h_ft, 1),
                    sci(m.vertical),
                    sci(m.lateral),
                    sci(m.combined),
                    num(m.angle_deg, 1),
                ]
            })
            .collect(),
    );
    a.table(
        "multi-axis gust, 0.85 sqrt(vertical^2 + lateral^2)",
        &[
            "Condition",
            "Point",
            "Clause",
            "V EAS m/s",
            "Quantity",
            "Vertical",
            "Lateral",
            "Combined",
        ],
        r.multi_axis
            .iter()
            .map(|m| {
                vec![
                    m.condition.clone(),
                    m.label.clone(),
                    "25.341(c)".into(),
                    num(m.v_eas_ms, 1),
                    quantity(m.quantity, m.unit),
                    sci(m.vertical),
                    sci(m.lateral),
                    sci(m.combined),
                ]
            })
            .collect(),
    );
    device_table(
        &mut a,
        "speed-control device extended, lateral discrete gust",
        "25.373(a), 25.341(a)",
        r.devices.iter().flat_map(|d| {
            d.row.channels.iter().map(move |c| DeviceLoad {
                device: &d.device,
                condition: &d.row.condition,
                point: &d.row.label,
                v_eas_ms: d.row.v_eas_ms,
                quantity: c.result.name,
                unit: c.result.unit,
                increment: c.result.peak(),
                one_g: d.one_g.of(c.result.name),
            })
        }),
    );
    a.assumptions = r.assumptions.clone();
    a
}

/// `alder gust --nacelle`.
pub fn gust_nacelle(r: &LatResult) -> Analysis {
    let mut a = load(
        "Gust loads at wing engines",
        "14 CFR 25.341(a), (b), (c) and 25.371, AC 25.341-1",
    );
    a.estimated = true;
    a.verification = "25.341(c) and 25.371 read from printed pages 429, 430 and 434 of the 1 Jan 2017 edition; preliminary dynamic analysis, not independently verified and not a means of compliance".into();
    a.notes = notes(&r.issues);
    let not_computed = "Pending. Not computed".to_string();
    a.table(
        "governing limit loads at the nacelle CG (x aft, y right, z up)",
        &[
            "Condition",
            "Engines",
            "Clause",
            "Quantity",
            "1 g",
            "Increment",
            "Limit min",
            "Limit max",
            "Governing",
            "Point",
        ],
        r.nacelle
            .iter()
            .map(|n| {
                let head = vec![
                    n.condition.clone(),
                    n.engines.clone(),
                    "25.341, 25.371".into(),
                    quantity(n.quantity, n.unit),
                    sci(n.one_g),
                ];
                let rest = match n.governing() {
                    Some((name, p)) => vec![
                        sci(p.value),
                        sci(n.one_g - p.value),
                        sci(n.one_g + p.value),
                        name.into(),
                        p.point.clone(),
                    ],
                    None => vec![
                        not_computed.clone(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                    ],
                };
                [head, rest].concat()
            })
            .collect(),
    );
    let value = |p: &Option<alder_core::gustnacelle::Peak>| {
        p.as_ref()
            .map_or_else(|| not_computed.clone(), |p| sci(p.value))
    };
    a.table(
        "nacelle load increments by criterion",
        &[
            "Condition",
            "Engines",
            "Clause",
            "Quantity",
            "Vertical 25.341(a)",
            "Lateral 25.341(a)",
            "Any angle (c)(1)",
            "Pair (c)(2)",
            "Vertical turbulence",
            "Lateral turbulence",
        ],
        r.nacelle
            .iter()
            .filter(|n| n.computed)
            .map(|n| {
                vec![
                    n.condition.clone(),
                    n.engines.clone(),
                    "25.341, 25.371".into(),
                    quantity(n.quantity, n.unit),
                    value(&n.vertical),
                    value(&n.lateral),
                    value(&n.round_clock),
                    value(&n.pair),
                    value(&n.turbulence_vertical),
                    value(&n.turbulence_lateral),
                ]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a
}

fn turbulence_analysis(title: &str, unsteady: bool) -> Analysis {
    let mut a = load(title, "14 CFR 25.341(b)");
    a.estimated = true;
    a.verification = "25.341(b) read from printed pages 428-429 of the 1 Jan 2017 edition; not independently verified and not a 25.341(b) means of compliance".into();
    a.notes.push(format!(
        "Limit increments, positive and negative: P = P_1g +/- U_sigma A_bar, von Karman spectrum, {} lift. U_sigma in ft/s TAS.",
        if unsteady {
            "indicial unsteady"
        } else {
            "quasi-steady"
        }
    ));
    a
}

/// `alder turbulence` (vertical), with `--discrete` and `--correlated`.
pub fn turbulence(r: &TurbResult, unsteady: bool, correlated: bool) -> Analysis {
    let mut a = turbulence_analysis("Continuous turbulence, symmetric", unsteady);
    a.notes.splice(0..0, notes(&r.issues));
    a.notes.push(format!(
        "Fg at sea level {}; U_sigma_ref 90 ft/s at sea level to 79 ft/s at 24,000 ft.",
        num(r.fg_sea_level, 4)
    ));
    let mut conditions: Vec<&str> = Vec::new();
    for w in &r.rows {
        if !conditions.contains(&w.condition.as_str()) {
            conditions.push(&w.condition);
            a.notes.push(format!(
                "Condition {}: {} kg, modes: {}.",
                w.condition,
                num(w.mass_kg, 0),
                w.source.trim_end_matches('.')
            ));
        }
    }
    let clause = "25.341(b)";
    a.table(
        "turbulence intensity and RMS ratio",
        &[
            "Condition",
            "Point",
            "Clause",
            "V EAS m/s",
            "Quantity",
            "Altitude m",
            "Fg",
            "U_sigma ft/s",
            "A_bar per ft/s",
        ],
        r.rows
            .iter()
            .flat_map(|w| {
                w.channels.iter().map(move |c| {
                    vec![
                        w.condition.clone(),
                        w.label.clone(),
                        clause.into(),
                        num(w.v_eas_ms, 1),
                        quantity(c.name, c.unit),
                        num(c.altitude_m, 0),
                        num(c.fg, 3),
                        num(c.u_sigma_fps, 1),
                        sci(c.a_bar),
                    ]
                })
            })
            .collect(),
    );
    let discrete = r
        .rows
        .iter()
        .any(|w| w.discrete_limit_increment.iter().any(Option::is_some));
    let mut head = vec![
        "Condition",
        "Point",
        "Clause",
        "Quantity",
        "Limit increment",
        "Without elastic modes",
        "Ratio",
    ];
    if discrete {
        head.extend(["Discrete gust", "Governs"]);
    }
    a.table(
        "limit increments",
        &head,
        r.rows
            .iter()
            .flat_map(|w| {
                w.channels
                    .iter()
                    .zip(w.discrete_limit_increment.iter())
                    .map(move |(c, d)| {
                        let mut row = vec![
                            w.condition.clone(),
                            w.label.clone(),
                            if discrete {
                                "25.341(a), (b)".into()
                            } else {
                                clause.into()
                            },
                            quantity(c.name, c.unit),
                            sci(c.limit_increment),
                            sci(c.rigid_limit_increment),
                            num(c.a_bar / c.rigid_a_bar, 3),
                        ];
                        if discrete {
                            row.push(d.map_or_else(|| "-".into(), sci));
                            row.push(
                                match d {
                                    Some(x) if *x >= c.limit_increment => "discrete",
                                    Some(_) => "turbulence",
                                    None => "-",
                                }
                                .into(),
                            );
                        }
                        row
                    })
            })
            .collect(),
    );
    if correlated {
        a.table(
            "correlated (equiprobable) load sets: the loads that go with each quantity at its limit",
            &[
                "Condition",
                "Point",
                "Clause",
                "Quantity at limit",
                "Correlated loads",
            ],
            r.rows
                .iter()
                .flat_map(|w| {
                    w.channels.iter().map(move |ch| {
                        vec![
                            w.condition.clone(),
                            w.label.clone(),
                            "AC 25.341-1 para 6.3.2.3".into(),
                            ch.name.to_string(),
                            w.channels
                                .iter()
                                .zip(ch.correlated.iter())
                                .map(|(c, v)| format!("{} {:.4e} {}", c.name, v, c.unit))
                                .collect::<Vec<_>>()
                                .join("; "),
                        ]
                    })
                })
                .collect(),
        );
    }
    device_table(
        &mut a,
        "speed-control device extended, continuous turbulence",
        "25.373(a), 25.341(b)",
        r.devices.iter().flat_map(|d| {
            d.row.channels.iter().map(move |c| DeviceLoad {
                device: &d.device,
                condition: &d.row.condition,
                point: &d.row.label,
                v_eas_ms: d.row.v_eas_ms,
                quantity: c.name,
                unit: c.unit,
                increment: c.limit_increment,
                one_g: d.one_g.of(c.name),
            })
        }),
    );
    a.assumptions = r.assumptions.clone();
    a
}

/// `alder turbulence --lateral`.
pub fn turbulence_lateral(r: &LatResult) -> Analysis {
    let mut a = turbulence_analysis("Continuous turbulence, sway-yaw-roll model", r.unsteady);
    a.notes.splice(0..0, notes(&r.issues));
    let mut conditions: Vec<&str> = Vec::new();
    for d in &r.turbulence {
        if !conditions.contains(&d.condition.as_str()) {
            conditions.push(&d.condition);
            a.notes.push(format!(
                "Condition {}: {} kg (increments over level flight).",
                d.condition,
                num(d.mass_kg, 0)
            ));
        }
    }
    a.table(
        "lateral turbulence",
        &[
            "Condition",
            "Point",
            "Clause",
            "V EAS m/s",
            "Quantity",
            "Altitude m",
            "Fg",
            "U_sigma ft/s",
            "A_bar per ft/s",
            "Limit increment",
        ],
        r.turbulence
            .iter()
            .flat_map(|d| {
                d.channels.iter().map(move |c| {
                    vec![
                        d.condition.clone(),
                        d.label.clone(),
                        "25.341(b)".into(),
                        num(d.v_eas_ms, 1),
                        quantity(c.name, c.unit),
                        num(c.altitude_m, 0),
                        num(c.fg, 3),
                        num(c.u_sigma_fps, 1),
                        sci(c.a_bar),
                        sci(c.limit_increment),
                    ]
                })
            })
            .collect(),
    );
    device_table(
        &mut a,
        "speed-control device extended, lateral turbulence",
        "25.373(a), 25.341(b)",
        lateral_turbulence_devices(r),
    );
    a.assumptions = r.assumptions.clone();
    a
}

/// `alder highlift`.
pub fn highlift(r: &HighLiftResult) -> Analysis {
    let mut a = load(
        "High-lift and speed-control devices",
        if r.part == "25" {
            "14 CFR 25.335(e), (f), 25.345, 25.373 and 25.457"
        } else {
            "14 CFR 23.345 and 23.373"
        },
    );
    a.estimated = true;
    a.verification = "Read from the rendered printed pages of the 1 Jan 2017 edition (Part 23 pp. 219-223; Part 25 pp. 427, 430-431, 434, 437); not an independent validation of the results".into();
    a.notes = notes(&r.issues);
    a.notes.push(
        "Limit loads. Airplane cases are at the right wing root; flap loads are for one side."
            .into(),
    );
    a.table(
        "design speed checks (EAS)",
        &[
            "Item",
            "Clause",
            "Requirement",
            "Design m/s",
            "Required m/s",
            "Result",
        ],
        r.speed_checks
            .iter()
            .map(|s| {
                vec![
                    s.item.clone(),
                    s.clause.clone(),
                    s.requirement.clone(),
                    num(s.design_eas_ms, 1),
                    num(s.required_eas_ms, 1),
                    if s.passes { "ok" } else { "SHORT" }.into(),
                ]
            })
            .collect(),
    );
    a.table(
        "airplane cases, right wing root (limit)",
        &[
            "Item",
            "Condition",
            "Point",
            "Clause",
            "V EAS m/s",
            "n",
            "Tail N",
            "Shear N",
            "Bending N.m",
            "Torsion N.m",
            "Fuselage bending N.m",
        ],
        r.cases
            .iter()
            .map(|k| {
                vec![
                    k.item.clone(),
                    k.condition.clone(),
                    k.point.clone(),
                    k.clause.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.n, 2),
                    num(k.tail_load_n, 0),
                    num(k.root_shear_n, 0),
                    num(k.root_bending_nm, 0),
                    num(k.root_torsion_nm, 0),
                    opt(k.fuselage_bending_nm, 0),
                ]
            })
            .collect(),
    );
    if !r.fin_cases.is_empty() {
        a.table(
            "fin side load with a speed-control device extended (limit, + toward +y)",
            &["Case", "Clause", "V EAS m/s", "Force N"],
            r.fin_cases
                .iter()
                .map(|k| {
                    vec![
                        k.label.clone(),
                        k.clause.clone(),
                        num(k.v_eas_ms, 1),
                        num(k.total_n, 0),
                    ]
                })
                .collect(),
        );
    }
    a.table(
        "flap loads, one side (limit)",
        &[
            "Item",
            "Case",
            "Clause",
            "V EAS m/s",
            "CN",
            "Normal N",
            "Hinge N.m",
            "Actuator N",
            "Inboard support N",
            "Outboard support N",
        ],
        r.flap_loads
            .iter()
            .map(|f| {
                vec![
                    f.item.clone(),
                    f.case.clone(),
                    f.clause.clone(),
                    num(f.v_eas_ms, 1),
                    num(f.cn, 2),
                    num(f.normal_force_n, 0),
                    opt(f.hinge_moment_nm, 0),
                    opt(f.actuator_n, 0),
                    opt(f.support_inboard_n, 0),
                    opt(f.support_outboard_n, 0),
                ]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a.limitations = r.not_computed.clone();
    cite_cs(
        &mut a,
        "pp. 33-34, 37 and 177",
        "pp. 200-202, 227-228, 241 and 248",
    );
    a
}

/// `alder fuel`: the flight conditions with no fuel in the wing.
pub fn reserve_fuel(r: &ReserveResult) -> Analysis {
    let mut a = load(
        "Zero fuel in the wing (structural reserve fuel)",
        if r.part == "25" {
            "14 CFR 25.343(b)(1)"
        } else {
            "14 CFR 23.343(c)(1)"
        },
    );
    a.estimated = r.part == "25";
    a.verification = "Read from the rendered printed pages of the 1 Jan 2017 edition (Part 23 p. 220, Part 25 p. 430); not an independent validation of the results".into();
    a.notes = notes(&r.issues);
    a.notes.push(format!(
        "Limit loads. Reserve fuel {} kg ({} min); wing fuel removed: {} kg ({}).",
        num(r.reserve_mass_kg, 0),
        num(r.minutes, 0),
        num(r.wing_fuel_kg, 0),
        r.wing_fuel_items.join(", ")
    ));
    a.table(
        "wing root loads with zero wing fuel (limit)",
        &[
            "Condition",
            "Point",
            "Clause",
            "V EAS m/s",
            "n",
            "Shear N",
            "Bending N.m",
            "Torsion N.m",
        ],
        r.wing
            .cases
            .iter()
            .map(|k| {
                vec![
                    k.condition.clone(),
                    k.point.clone(),
                    k.clause.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.n, 2),
                    num(k.root.shear_n, 0),
                    num(k.root.bending_nm, 0),
                    num(k.root.torsion_nm, 0),
                ]
            })
            .collect(),
    );
    if !r.increments.is_empty() {
        a.table(
            "25.341 increments over 1 g with zero wing fuel at 85 % (25.343(b)(1)(ii))",
            &[
                "Method",
                "Condition",
                "Point",
                "V EAS m/s",
                "Quantity",
                "Increment",
                "Unit",
            ],
            r.increments
                .iter()
                .map(|k| {
                    vec![
                        k.method.clone(),
                        k.condition.clone(),
                        k.point.clone(),
                        num(k.v_eas_ms, 1),
                        k.quantity.clone(),
                        num(k.increment, 3),
                        k.unit.clone(),
                    ]
                })
                .collect(),
        );
    }
    if let Some(t) = &r.tail {
        a.table(
            "tail loads with zero wing fuel (limit; horizontal positive up, vertical toward +y)",
            &["Case", "Clause", "V EAS m/s", "n", "Total N"],
            t.cases
                .iter()
                .map(|k| {
                    vec![
                        k.label.clone(),
                        k.clause.clone(),
                        num(k.v_eas_ms, 1),
                        num(k.n, 2),
                        num(k.total_n, 0),
                    ]
                })
                .collect(),
        );
        if !t.empennage.is_empty() {
            a.table(
                "combined and unsymmetrical empennage loads with zero wing fuel (limit)",
                &["Case", "Clause", "V EAS m/s", "Left N", "Right N", "Fin N"],
                t.empennage
                    .iter()
                    .map(|k| {
                        vec![
                            k.label.clone(),
                            k.clause.clone(),
                            num(k.v_eas_ms, 1),
                            num(k.left_n, 0),
                            num(k.right_n, 0),
                            num(k.fin_n, 0),
                        ]
                    })
                    .collect(),
            );
        }
    }
    if !r.fuselage.is_empty() {
        a.table(
            "fuselage flight cases with zero wing fuel (limit)",
            &[
                "Case",
                "Clause",
                "Plane",
                "n",
                "Max shear N",
                "Max bending N.m",
                "Max torsion N.m",
            ],
            r.fuselage
                .iter()
                .map(|k| {
                    vec![
                        k.label.clone(),
                        k.clause.clone(),
                        k.plane.to_string(),
                        num(k.n, 2),
                        num(k.max_shear_n, 0),
                        num(k.max_bending_nm, 0),
                        num(k.max_torsion_nm, 0),
                    ]
                })
                .collect(),
        );
    }
    a.assumptions = r.assumptions.clone();
    a.limitations = r.not_computed.clone();
    cite_cs(&mut a, "pp. 34 and 177", "pp. 226-227");
    a
}

/// `alder appendix-a`.
pub fn appendix_a(r: &AppendixALoads, cylinders: Option<u32>) -> Analysis {
    let mut a = load(
        "Simplified design load criteria (Appendix A)",
        "14 CFR Part 23, Appendix A (A23.1 to A23.11)",
    );
    a.verification = "Read from the rendered printed pages of the 1 Jan 2017 edition (govinfo PDF pp. 164-174); Figures A1 and A2 are digitised; not an independent validation of the results".into();
    if let Some(c) = cylinders {
        a.inputs.push(("--cylinders".into(), c.to_string()));
    }
    a.notes = notes(&r.issues);
    a.notes
        .push("Limit loads (ultimate = limit x factor, 23.303).".into());
    a.notes.push(format!(
        "Table 1: n1 = {}, n2 = {}, flaps down {} and {}; CNA {:+.2} / {:+.2}. Tail speed factor {}.",
        num(r.n1, 2),
        num(r.n2, 2),
        num(r.n_flap[0], 2),
        num(r.n_flap[1], 2),
        r.cna[0],
        r.cna[1],
        num(r.speed_factor, 3)
    ));
    a.table(
        "minimum design speeds (EAS) and gust factors (n3, n4 digitised)",
        &[
            "Weight",
            "Clause",
            "Mass kg",
            "n1 W/S lb/ft2",
            "K",
            "VA m/s",
            "VC m/s",
            "VD m/s",
            "VF m/s",
            "n3",
            "n4",
        ],
        r.weights
            .iter()
            .map(|w| {
                let m = w.min_speeds;
                vec![
                    w.name.clone(),
                    "A23.7(e)(2), Figures A1 to A3".into(),
                    num(w.mass_kg, 0),
                    num(w.n1_ws_psf, 1),
                    num(w.k, 2),
                    num(m.va_ms, 1),
                    num(m.vc_ms, 1),
                    num(m.vd_ms, 1),
                    num(m.vf_ms, 1),
                    opt(w.n3, 2),
                    opt(w.n4, 2),
                ]
            })
            .collect(),
    );
    a.table(
        "flight conditions at design weight (limit; wing load normal to the wind)",
        &[
            "Condition",
            "Clause",
            "V EAS m/s",
            "n",
            "Wing load N",
            "Normal N (estimate)",
            "Chordwise N (estimate)",
        ],
        r.conditions
            .iter()
            .map(|k| {
                vec![
                    k.label.into(),
                    k.clause.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.n, 2),
                    num(k.wing_airload_n, 0),
                    opt(k.normal_n, 0),
                    opt(k.chordwise_n, 0),
                ]
            })
            .collect(),
    );
    let u = &r.unsymmetrical;
    a.table(
        "unsymmetrical wing loads",
        &[
            "Clause",
            "One side N",
            "Other side N",
            "Other / one side",
            "Rolling moment N.m (estimate)",
        ],
        vec![vec![
            "A23.9(c)(2)".into(),
            num(u.loaded_side_n, 0),
            num(u.other_side_n, 0),
            num(u.other_fraction, 2),
            num(u.rolling_moment_nm, 0),
        ]],
    );
    if let Some(t) = &r.aileron {
        a.table(
            "aileron displacement, wing torsion about the aerodynamic centre per semi-wing",
            &[
                "Clause",
                "Per side N",
                "Deflection at VA deg",
                "at VC deg",
                "at VD deg",
                "K",
                "Critical",
                "V EAS m/s",
                "Deflection used deg",
                "Up-aileron side N.m",
                "Down-aileron side N.m",
            ],
            vec![vec![
                "A23.9(c)(3), (4)".into(),
                num(t.per_side_n, 0),
                num(t.delta_p_deg, 1),
                num(t.delta_a_deg, 1),
                num(t.delta_b_deg, 1),
                num(t.k, 3),
                t.critical_speed.into(),
                num(t.v_eas_ms, 1),
                num(t.delta_deg, 1),
                num(t.torsion_up_side_nm, 0),
                num(t.torsion_down_side_nm, 0),
            ]],
        );
    }
    a.table(
        "tail surface loads, whole surface (limit)",
        &[
            "Surface",
            "Clause",
            "Direction",
            "w Pa",
            "Load N",
            "Unsymmetrical, one side N",
            "Other side N",
        ],
        r.tail
            .iter()
            .map(|t| {
                vec![
                    t.surface.clone(),
                    "A23.11(c)(1), Figure A5".into(),
                    if t.vertical {
                        "right or left"
                    } else {
                        "up or down"
                    }
                    .into(),
                    num(t.w_pa, 0),
                    num(t.load_n, 0),
                    opt(t.unsymmetrical_n.map(|x| x[0]), 0),
                    opt(t.unsymmetrical_n.map(|x| x[1]), 0),
                ]
            })
            .collect(),
    );
    a.table(
        "tail chordwise pressures, Figure A7",
        &["Surface", "Clause", "d'", "E", "P1 Pa", "P2 Pa"],
        r.chordwise
            .iter()
            .map(|k| {
                vec![
                    k.surface.clone(),
                    "A23.11(c)(1), Figure A7".into(),
                    num(k.d, 2),
                    num(k.e, 2),
                    num(k.p1_pa, 0),
                    num(k.p2_pa, 0),
                ]
            })
            .collect(),
    );
    a.table(
        "tail leading 10 percent of chord raised by 50 percent",
        &[
            "Surface",
            "Clause",
            "Leading edge Pa",
            "10 percent chord Pa",
            "Factor aft",
        ],
        r.leading_edge
            .iter()
            .map(|k| {
                vec![
                    k.surface.clone(),
                    "A23.11(c)(1)(iv)".into(),
                    num(k.p_le_pa, 0),
                    num(k.p_10_pa, 0),
                    num(k.aft_factor, 3),
                ]
            })
            .collect(),
    );
    a.table(
        "aft fuselage-to-wing attachment",
        &["Clause", "Vertical surface load N"],
        r.aft_attachment_side_n
            .iter()
            .map(|v| vec!["A23.9(c)(1)".into(), num(*v, 0)])
            .collect(),
    );
    a.table(
        "supplementary engine mount conditions (limit)",
        &[
            "Engine",
            "Clause",
            "Vertical N",
            "Torque factor",
            "Torque N.m",
            "Side factor",
            "Side N",
        ],
        r.engines
            .iter()
            .map(|e| {
                vec![
                    e.engine.clone(),
                    "A23.9(d)(2), (3)".into(),
                    num(e.vertical_n, 0),
                    opt(e.torque_factor, 2),
                    opt(e.torque_nm, 0),
                    num(e.side_factor, 2),
                    num(e.side_n, 0),
                ]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a.limitations = r.not_computed.clone();
    cite_cs(&mut a, "pp. 140-149 and 198", "");
    a
}

/// `alder special`: canard and tandem wing loads and the flick manoeuvre.
pub fn special(r: &SpecialLoads) -> Analysis {
    let mut a = load(
        "Special configurations (canard, tandem wing, flick manoeuvre)",
        "14 CFR 23.302, 23.341(b), 23.347(b), 23.349(a) and 23.423",
    );
    a.verification = "Read from the printed pages of the 1 Jan 2017 edition (govinfo PDF pp. 216-226); the interference and flick data are yours; not an independent validation of the results".into();
    a.notes = notes(&r.issues);
    a.notes
        .push("Limit loads (ultimate = limit x factor, 23.303), up positive.".into());
    if let Some(f) = &r.forward {
        a.notes.push(format!(
            "Forward surface '{}' with aft wing '{}': largest up load {} N, largest down load {} N (mean-chord station {} m).",
            f.surface,
            f.aft_surface,
            num(f.max_up_n, 0),
            num(f.max_down_n, 0),
            num(f.y_mean_m, 2)
        ));
        a.table(
            "loads on the two surfaces (limit)",
            &[
                "Condition",
                "Case",
                "Clause",
                "V EAS m/s",
                "n",
                "Forward N",
                "Aft N",
                "Pitch accel rad/s2",
            ],
            f.balance
                .iter()
                .chain(f.gusts.iter().map(|g| &g.pair))
                .chain(&f.manoeuvres)
                .map(|p| {
                    vec![
                        p.condition.clone(),
                        p.case.clone(),
                        p.clause.clone(),
                        num(p.v_eas_ms, 1),
                        num(p.n, 2),
                        num(p.forward_n, 0),
                        num(p.aft_n, 0),
                        num(p.pitch_accel, 2),
                    ]
                })
                .collect(),
        );
        a.table(
            "gust load factors and gust penetration",
            &[
                "Condition",
                "Case",
                "Clause",
                "Rational n",
                "23.341(c) n",
                "Altitude m",
                "Forward surface alone rad/s2",
            ],
            f.gusts
                .iter()
                .map(|g| {
                    vec![
                        g.pair.condition.clone(),
                        g.pair.case.clone(),
                        g.pair.clause.clone(),
                        num(g.n_rational, 2),
                        num(g.n_formula_c, 2),
                        num(g.altitude_m, 0),
                        num(g.pitch_accel_forward_alone, 2),
                    ]
                })
                .collect(),
        );
        a.table(
            "forward surface in unsymmetrical flight (limit)",
            &["Condition", "Point", "Clause", "One half N", "Other half N"],
            f.unsymmetrical
                .iter()
                .map(|u| {
                    vec![
                        u.condition.clone(),
                        u.point.clone(),
                        "23.302(a), 23.349(a)".into(),
                        num(u.loaded_side_n, 0),
                        num(u.other_side_n, 0),
                    ]
                })
                .collect(),
        );
    }
    a.table(
        "flick manoeuvre loads (limit)",
        &[
            "Case",
            "Clause",
            "V EAS m/s",
            "n",
            "Wing N",
            "Tail N",
            "Rolling moment N.m",
            "Roll accel rad/s2",
            "Unbalanced force N",
            "Source",
        ],
        r.flick
            .iter()
            .map(|k| {
                vec![
                    k.name.clone(),
                    "23.347(b)".into(),
                    num(k.v_eas_ms, 1),
                    num(k.n, 2),
                    num(k.wing_total_n, 0),
                    num(k.htail_total_n, 0),
                    num(k.rolling_moment_nm, 0),
                    num(k.roll_accel, 2),
                    num(k.unbalanced_force_n, 0),
                    k.source.clone(),
                ]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a.limitations = r.not_computed.clone();
    cite_cs(&mut a, "pp. 30, 33-40, 177 and 178", "");
    // AMC 23.341(b) gives the two surfaces of a canard or tandem wing airplane Kg = 1.2.
    for h in a.tables.iter_mut().flat_map(|t| &mut t.head) {
        if h == "CS 23.341(c) n" {
            *h = "CS 23.341(c) n, AMC 23.341(b) Kg".into();
        }
    }
    a
}

/// `alder yaw` without `--mil-class`: the rudder reversals of 25.353. ULTIMATE loads.
pub fn rudder_reversal(t: &Reversal) -> Analysis {
    let mut a = load("Rudder control reversal (ULTIMATE loads)", "14 CFR 25.353");
    a.estimated = true;
    a.verification = "The source read for 25.353 is stated in the assumptions; the overswing sideslips are ALDER's second-order response with your damping ratio; not an independent validation of the results".into();
    a.notes = notes(&t.issues);
    a.notes.push(
        "ULTIMATE loads, unlike the limit loads of the other analyses: do not apply a factor of safety. Only the first input to the right is listed; the left one is its mirror image."
            .into(),
    );
    a.table(
        "vertical tail side force, ULTIMATE",
        &[
            "Condition",
            "Speed",
            "Clause",
            "V EAS m/s",
            "Rudder deg",
            "Sideslip deg",
            "Side force N (ultimate)",
        ],
        t.cases
            .iter()
            .map(|k| {
                vec![
                    k.condition.clone(),
                    k.speed.into(),
                    k.clause.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.rudder_deg, 1),
                    num(k.sideslip_deg, 2),
                    num(k.ultimate_n, 0),
                ]
            })
            .collect(),
    );
    a.assumptions = t.assumptions.clone();
    a
}

/// `alder yaw`: the 25.351 fuselage side force.
pub fn body_side_force(rows: &[BodySideForce]) -> Analysis {
    let mut a = load("Fuselage side force in yawing manoeuvres", "14 CFR 25.351");
    a.estimated = true;
    a.verification = "q S_w Cy_beta beta with your side-force slope at the sideslips of the 25.351 conditions; not an independent validation of the results".into();
    a.table(
        "fuselage side force, limit (acts with the fin's sideslip force)",
        &[
            "Speed",
            "Clause",
            "V EAS m/s",
            "Sideslip deg",
            "Side force N",
        ],
        rows.iter()
            .map(|k| {
                vec![
                    k.speed.to_string(),
                    k.clause.to_string(),
                    num(k.v_eas_ms, 1),
                    num(k.sideslip_deg, 2),
                    num(k.force_n, 0),
                ]
            })
            .collect(),
    );
    a
}

/// `alder yaw`: the engine-failure time histories of 23.367 or 25.367.
pub fn engine_failure(r: &FailureResult, part25: bool) -> Analysis {
    let mut a = load(
        "Unsymmetrical loads from engine failure",
        if part25 {
            "14 CFR 25.367"
        } else {
            "14 CFR 23.367"
        },
    );
    a.estimated = true;
    a.verification = "Read from the rendered printed pages of the 1 Jan 2017 edition (Part 23 pp. 222-223, Part 25 p. 434); the response is ALDER's one-degree-of-freedom yaw history with your data".into();
    a.notes = notes(&r.issues);
    a.notes.push("Disconnection and blade-loss loads are ULTIMATE (do not apply a factor of safety); the fuel-flow interruption loads are limit.".into());
    a.table(
        "vertical tail side force",
        &[
            "Condition",
            "Engine",
            "Speed",
            "V EAS m/s",
            "Clause",
            "Load level",
            "Yaw moment N.m",
            "Pilot action s",
            "Sideslip deg",
            "Yaw rate rad/s",
            "Fin force N",
        ],
        r.cases
            .iter()
            .map(|k| {
                vec![
                    k.condition.clone(),
                    k.engine.clone(),
                    k.speed.to_string(),
                    num(k.v_eas_ms, 1),
                    k.clause.clone(),
                    if k.ultimate { "ULTIMATE" } else { "limit" }.into(),
                    num(k.yaw_moment_nm, 0),
                    num(k.pilot_time_s, 2),
                    num(k.max_sideslip_deg, 2),
                    num(k.max_yaw_rate_rad_s, 3),
                    num(k.fin_force_n, 0),
                ]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a
}
