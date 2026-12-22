//! MIL specification and JSSG-2006 commands.

use super::warnings;
use crate::num;
use crate::results::{Analysis, AnalysisGroup};

/// `alder jssg`.
pub fn jssg(r: &alder_core::jssg::Report) -> Analysis {
    let mut a = Analysis::new(
        AnalysisGroup::Military,
        "JSSG-2006 program record",
        "JSSG-2006 (30 October 1998), 3.2",
    );
    a.verification = "cited pages read as images; the blanks are the program's own values, which ALDER cannot check".into();
    a.notes = warnings(&r.issues);
    if !r.program.is_empty() {
        a.notes.push(format!("Program: {}.", r.program));
    }
    a.table(
        "program values and computed quantities",
        &["Clause", "Item", "Value", "Source"],
        r.entries
            .iter()
            .map(|e| {
                vec![
                    e.clause.clone(),
                    e.item.clone(),
                    e.value.clone(),
                    e.source.clone(),
                ]
            })
            .collect(),
    );
    a.table(
        "blanks not filled",
        &["Blank"],
        r.unfilled.iter().map(|u| vec![u.clone()]).collect(),
    );
    a.table(
        "3.2.10.3 landing attitude combinations",
        &[
            "Point",
            "Roll deg",
            "Yaw deg",
            "Pitch deg",
            "Sink m/s",
            "Sink",
            "Clause",
        ],
        r.landing_points
            .iter()
            .map(|p| {
                vec![
                    p.label.clone(),
                    num(p.roll_deg, 2),
                    num(p.yaw_deg, 2),
                    num(p.pitch_deg, 2),
                    num(p.sink_mps, 2),
                    p.sink_kind.clone(),
                    "3.2.10.3".into(),
                ]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a
}
