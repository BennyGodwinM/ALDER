//! Part 23 and Part 25 load commands.

use super::warnings;
use crate::num;
use crate::results::{Analysis, AnalysisGroup};
use alder_core::contract::ControlKind;
use alder_core::controls::ControlLoads;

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
        &format!("14 CFR Part {p}, {p}.391 to {p}.415"),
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
    a.assumptions = r.assumptions.clone();
    a.limitations = r.not_modelled.clone();
    a
}
