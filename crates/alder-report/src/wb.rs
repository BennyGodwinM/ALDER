//! The weight and balance part of section 4: the loading conditions the load cases use, the critical
//! mass cases and the weight and CG envelope.

use crate::build::num;
use crate::model::*;
use alder_core::contract::Contract;
use alder_core::massprops::{self, Status, WeightBalance};

fn s(x: &str) -> String {
    x.to_string()
}

fn table(id: &str, caption: &str, head: &[&str], rows: Vec<Vec<String>>) -> Block {
    Block::Table {
        id: s(id),
        caption: s(caption),
        head: head.iter().map(|h| s(h)).collect(),
        rows,
    }
}

fn chart(w: &WeightBalance) -> Option<Chart> {
    let l = w.limits.as_ref()?;
    let cg = |x: f64| w.mac.map_or(x, |(le, mac)| 100.0 * (x - le) / mac);
    let mut masses = l.corner_masses(None);
    masses.reverse();
    let mut outline: Vec<(f64, f64)> = masses.iter().map(|&m| (cg(l.at(m).0), m)).collect();
    outline.extend(masses.iter().rev().map(|&m| (cg(l.at(m).1), m)));
    outline.extend(outline.first().copied());
    let mut series = vec![Series {
        name: s("envelope"),
        points: outline,
    }];
    let loadings = w
        .rows
        .iter()
        .filter(|r| r.source == alder_core::loading::Source::Loading);
    let mut markers = Vec::new();
    for (n, r) in loadings.enumerate() {
        if r.burn.len() > 1 {
            series.push(Series {
                name: format!("fuel burn {}", n + 1),
                points: r.burn.iter().map(|&(m, x)| (cg(x), m)).collect(),
            });
        }
        markers.push(Marker {
            label: format!("{}", n + 1),
            x: cg(r.cg_m[0]),
            y: r.mass_kg,
        });
    }
    Some(Chart {
        x_label: s(if w.mac.is_some() {
            "CG (% MAC)"
        } else {
            "CG x (m)"
        }),
        y_label: s("Mass (kg)"),
        series,
        markers,
    })
}

/// The blocks of the subsection; empty when the contract has no mass.
pub(crate) fn blocks(c: &Contract) -> Vec<Block> {
    let Ok(w) = massprops::compute(c) else {
        return Vec::new();
    };
    let mut out = vec![Block::Heading {
        level: 3,
        text: s("Weight and balance"),
    }];
    out.push(Block::Para {
        text: s("Every load case is computed for the loading conditions below. CG is in the contract axes (x aft, z up) and in percent of the wing mean aerodynamic chord; inertias are about the CG, and Ixz is the product of inertia. The envelope limits are those of 14 CFR 23.23 and 23.25 or 25.23 to 25.27 as given in the input."),
    });
    out.push(table(
        "T4-8a",
        "Loading conditions",
        &[
            "Condition",
            "Source",
            "Mass kg",
            "x CG m",
            "z CG m",
            "% MAC",
            "Envelope",
        ],
        w.rows
            .iter()
            .map(|r| {
                vec![
                    r.name.clone(),
                    s(r.source.label()),
                    num(r.mass_kg, 1),
                    num(r.cg_m[0], 3),
                    num(r.cg_m[2], 3),
                    r.pct_mac.map(|p| num(p, 1)).unwrap_or_else(|| s("-")),
                    match r.burn_status {
                        Some(b) if b != r.status => {
                            format!("{}; fuel burn {}", r.status.label(), b.label())
                        }
                        _ if r.status == Status::NoEnvelope => s("-"),
                        _ => s(r.status.label()),
                    },
                ]
            })
            .collect(),
    ));
    out.push(table(
        "T4-8b",
        "Moments of inertia about the CG (kg m2)",
        &["Condition", "Ixx", "Iyy", "Izz", "Ixz"],
        w.rows
            .iter()
            .map(|r| {
                let mut row = vec![r.name.clone()];
                row.extend(r.inertia_kgm2.iter().map(|v| num(*v, 0)));
                row
            })
            .collect(),
    ));
    out.push(table(
        "T4-8c",
        "Critical mass cases",
        &["Extreme", "Value", "Unit", "Condition"],
        w.critical
            .iter()
            .map(|k| {
                vec![
                    s(k.what),
                    num(k.value, if k.unit == "m" { 3 } else { 0 }),
                    s(k.unit),
                    k.condition.clone(),
                ]
            })
            .collect(),
    ));
    if let Some(chart) = chart(&w) {
        out.push(Block::Figure {
            id: s("F4-1"),
            caption: s("Weight and CG envelope with the declared loadings (numbered in the order of the input) and their fuel burn paths"),
            chart,
        });
    }
    let mut notes: Vec<String> = w
        .unreached
        .iter()
        .map(|(n, limit, got)| {
            format!(
                "Limit case '{n}': the items cannot put the CG at x = {} m; the nearest loading ({} m) is used.",
                num(*limit, 3),
                num(*got, 3)
            )
        })
        .collect();
    notes.extend(
        w.issues
            .iter()
            .filter(|i| i.path == "mass.loadings")
            .map(|i| format!("{}.", i.message)),
    );
    notes.extend(w.assumptions.iter().cloned());
    out.push(Block::Bullets { items: notes });
    out
}
