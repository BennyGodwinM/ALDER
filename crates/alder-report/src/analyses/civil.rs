//! Part 23 and Part 25 load commands.

use super::warnings;
use crate::num;
use crate::results::{Analysis, AnalysisGroup};
use alder_core::contract::{ControlKind, Issue, Severity};
use alder_core::controls::ControlLoads;
use alder_core::engine::EngineLoads;
use alder_core::flaps::FlapResult;
use alder_core::ground::GroundLoads;
use alder_core::gust25::GustResult;
use alder_core::gustlat::LatResult;
use alder_core::rolling::{AileronCase, RollManoeuvre, RollingLoads};
use alder_core::tail::TailLoads;
use alder_core::turbulence::TurbResult;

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
                    x.basis.into(),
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
    a.assumptions = t.assumptions.clone();
    a.limitations = if part25 {
        lines(&[
            "25.331(c) dynamic pitch-control manoeuvres and the dynamic gust of 25.341.",
            "25.427(a) slipstream and interference effects and 25.427(c) dihedral over 10 degrees.",
        ])
    } else {
        lines(&[
            "23.423(a) abrupt pitch control, 23.441 rudder and yaw manoeuvres, 23.445 fins and flap conditions.",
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
            "14 CFR 23.471 to 23.511 and Appendix C to Part 23"
        },
    );
    a.estimated = g.n_inertia_basis == "estimated";
    a.verification = if part25 {
        "Read from printed pages 438-444 and Figure 8 (p. 569) of the 1 Jan 2017 edition; the 25.503 pivoting forces are ALDER's reading of the figure and Figure 3 was not read; not an independent validation of the results".into()
    } else {
        "Read from printed pages (govinfo PDF pp. 230-232 and 350-351) of the 1 Jan 2017 edition; not an independent validation of the results".into()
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
    a.assumptions = g.assumptions.clone();
    a.limitations = if part25 {
        lines(&[
            "25.491 taxi, take-off and landing roll (needs a runway profile).",
            "25.511(b) wheel-to-wheel distribution, (c)(2) strut distribution and (e)(1) taxiing factors.",
            "Spin-up and springback (25.473(c)(2)).",
            "25.519(b)(2) jacking by other structure and 25.519(c) tie-down.",
        ])
    } else {
        lines(&[
            "Tail wheel supplementary loads (23.497) and steering (23.499(d), (e)).",
            "Spin-up and spring-back (Appendix D), except through the 23.479(b) minimum in K.",
            "Tip tank dynamics (23.479(d)); unbalanced moments are not resolved.",
        ])
    };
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
    a.assumptions = e.assumptions.clone();
    a.limitations = if part25 {
        lines(&["25.362 transient loads other than the torque given in the contract."])
    } else {
        lines(&[
            "Turbine malfunction torques (23.361(b)), engine failure (23.367), pressurised cabin and rear lift truss.",
        ])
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
        "No printed-page check of 3.3.1 or 3.3.2 is recorded for this module; strip-theory estimate, not validated".into()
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
    a.assumptions = lines(&[
        "Aileron lift on the aileron span from the contract's roll control derivative; roll-damping lift over the semi-span set so the rolling moments cancel.",
        "Bending increment is at the aileron's inboard station; the steady roll is moment-balanced at the root.",
    ]);
    a.limitations = if mil {
        lines(&[
            "The rolling acceleration phase and yawing effects (zero sideslip is assumed).",
            "Flap airloads in the 3.3.2 landing approach: the clean wing is used.",
        ])
    } else {
        lines(&["Angular acceleration of outboard masses (25.349(a), zero roll rate)."])
    };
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
    a.assumptions = r.assumptions.clone();
    a
}
