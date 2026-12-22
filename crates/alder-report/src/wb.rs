//! The weight and balance part of section 4: the loading conditions the load cases use, the weight
//! and CG envelope with the fuel burn travel, the critical mass cases and the mass distributions.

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

/// Conditions per distribution table, so that the columns still fit a page.
const PER_TABLE: usize = 5;

/// The envelope limits as given, the variable items each condition carries and the CG as fuel burns.
fn envelope_and_burn(w: &WeightBalance) -> Vec<Block> {
    let pct = |x: f64| {
        w.mac
            .map_or_else(|| s("-"), |(le, mac)| num(100.0 * (x - le) / mac, 1))
    };
    let mut out = Vec::new();
    if let Some(l) = &w.limits {
        out.push(Block::Para {
            text: format!(
                "Envelope mass range {} kg to {} kg. The CG limits vary linearly with mass between the points below and are constant beyond them.",
                num(l.min_mass_kg, 0),
                num(l.max_mass_kg, 0)
            ),
        });
        let points = |name: &str, p: &[(f64, f64)]| {
            p.iter()
                .map(|&(m, x)| vec![s(name), num(m, 0), num(x, 3), pct(x)])
                .collect::<Vec<_>>()
        };
        let mut rows = points("forward", &l.forward);
        rows.extend(points("aft", &l.aft));
        out.push(table(
            "T4-8d",
            "Weight and CG envelope limits",
            &["Limit", "Mass kg", "x CG m", "% MAC"],
            rows,
        ));
    }
    let burn: Vec<Vec<String>> = w
        .rows
        .iter()
        .flat_map(|r| {
            r.burn
                .iter()
                .map(|&(m, x)| vec![r.name.clone(), num(m, 1), num(x, 3), pct(x)])
        })
        .collect();
    if !burn.is_empty() {
        out.push(table(
            "T4-8e",
            "CG travel as the variable fuel burns, from each condition to empty",
            &["Condition", "Mass kg", "x CG m", "% MAC"],
            burn,
        ));
    }
    let carried: Vec<Vec<String>> = w
        .rows
        .iter()
        .flat_map(|r| {
            r.load
                .iter()
                .map(|(item, m)| vec![r.name.clone(), item.clone(), num(*m, 1)])
        })
        .collect();
    if !carried.is_empty() {
        out.push(table(
            "T4-8f",
            "Variable items carried in each condition",
            &["Condition", "Item", "Mass kg"],
            carried,
        ));
    }
    out
}

/// One table per `PER_TABLE` conditions: the leading columns `key`, then one column per condition.
/// `rows` gives, for each row, the key cells and one value per condition.
fn by_condition(
    id: &str,
    caption: &str,
    key: &[&str],
    conditions: &[&str],
    rows: &[(Vec<String>, Vec<String>)],
) -> Vec<Block> {
    if rows.is_empty() {
        return Vec::new();
    }
    conditions
        .chunks(PER_TABLE)
        .enumerate()
        .map(|(n, names)| Block::Table {
            id: format!("{id}-{}", n + 1),
            caption: s(caption),
            head: key.iter().chain(names).map(|h| s(h)).collect(),
            rows: rows
                .iter()
                .map(|(k, v)| {
                    let values = v.iter().skip(n * PER_TABLE).take(names.len());
                    k.iter().chain(values).cloned().collect()
                })
                .collect(),
        })
        .collect()
}

/// The running mass along the semi-span, the wing point masses and the fuselage mass.
fn distributions(w: &WeightBalance) -> Vec<Block> {
    let mut out = Vec::new();
    if let Some(first) = w.wing.first() {
        let names: Vec<&str> = w.wing.iter().map(|d| d.condition.as_str()).collect();
        let rows: Vec<_> = first
            .bins
            .iter()
            .enumerate()
            .map(|(i, &(y, _))| {
                let values = w.wing.iter().map(|d| num(d.bins[i].1, 1)).collect();
                (vec![num(y, 3)], values)
            })
            .collect();
        out.extend(by_condition(
            "T4-8g",
            "Spread mass along one semi-span of the wing (kg/m, at the centre of each bin)",
            &["y m"],
            &names,
            &rows,
        ));
        let mut points: Vec<(&str, f64)> = Vec::new();
        for (name, y, _) in w.wing.iter().flat_map(|d| &d.points) {
            if !points.contains(&(name.as_str(), *y)) {
                points.push((name, *y));
            }
        }
        let rows: Vec<_> = points
            .iter()
            .map(|&(item, y)| {
                let values = w
                    .wing
                    .iter()
                    .map(|d| {
                        d.points
                            .iter()
                            .find(|p| p.0 == item && p.1 == y)
                            .map_or_else(|| s("-"), |p| num(p.2, 1))
                    })
                    .collect();
                (vec![s(item), num(y, 3)], values)
            })
            .collect();
        out.extend(by_condition(
            "T4-8h",
            "Point masses on the wing (kg)",
            &["Item", "y m"],
            &names,
            &rows,
        ));
    }
    if let Some(first) = w.fuselage.first() {
        let names: Vec<&str> = w.fuselage.iter().map(|d| d.condition.as_str()).collect();
        let mut rows: Vec<_> = first
            .bins
            .iter()
            .enumerate()
            .map(|(i, &(x0, x1, _))| {
                let values = w.fuselage.iter().map(|d| num(d.bins[i].2, 1)).collect();
                (vec![num(x0, 3), num(x1, 3)], values)
            })
            .collect();
        rows.push((
            vec![s("carried by the wing"), s("-")],
            w.fuselage
                .iter()
                .map(|d| num(d.wing_carried_kg, 1))
                .collect(),
        ));
        out.extend(by_condition(
            "T4-8i",
            "Mass along the fuselage (kg in each bin)",
            &["x from m", "x to m"],
            &names,
            &rows,
        ));
    }
    out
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
        text: s("Every load case is computed for the loading conditions below. CG is in the contract axes (x aft, y right, z up) and in percent of the wing mean aerodynamic chord; inertias are about the CG, and Ixz is the product of inertia. The envelope limits are those of 14 CFR 23.23 and 23.25 or 25.23 to 25.27 as given in the input. The results are those of alder wb."),
    });
    if let Some((le, mac)) = w.mac {
        out.push(Block::Para {
            text: format!(
                "Wing mean aerodynamic chord {} m, leading edge at x = {} m.",
                num(mac, 3),
                num(le, 3)
            ),
        });
    }
    out.push(table(
        "T4-8a",
        "Loading conditions",
        &[
            "Condition",
            "Source",
            "Mass kg",
            "Zero fuel kg",
            "x CG m",
            "y CG m",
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
                    num(r.zero_fuel_kg, 1),
                    num(r.cg_m[0], 3),
                    num(r.cg_m[1], 3),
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
    out.extend(envelope_and_burn(&w));
    out.extend(distributions(&w));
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
    notes.extend(crate::analyses::warnings(&w.issues));
    notes.extend(w.assumptions.iter().cloned());
    out.push(Block::Bullets { items: notes });
    out
}
