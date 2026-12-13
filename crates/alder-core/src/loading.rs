//! Loading conditions derived from the mass items.
//!
//! ALDER builds its conditions from `[[mass.items]]` so that every condition knows which items it
//! contains (needed later for inertia relief). The base condition holds every item. Variable
//! items (fuel, payload, ...) are switched off by group in every combination, which covers the
//! range from zero to maximum disposable load (14 CFR 23.343(a), 23.321(b)(2)-(3)).
//! Declared `[[mass.conditions]]` are cross-checked against these and reported when they differ.

use crate::contract::{Contract, Issue, MassGroup, Severity};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
pub struct Condition {
    pub name: String,
    pub mass_kg: f64,
    /// Centre of gravity in the contract frame (m).
    pub cg_m: [f64; 3],
    /// Indices into `mass.items` that are present in this condition.
    pub item_indices: Vec<usize>,
}

fn group_name(g: MassGroup) -> &'static str {
    match g {
        MassGroup::Structure => "structure",
        MassGroup::Propulsion => "propulsion",
        MassGroup::Systems => "systems",
        MassGroup::Equipment => "equipment",
        MassGroup::Fuel => "fuel",
        MassGroup::Payload => "payload",
        MassGroup::Crew => "crew",
        MassGroup::Passengers => "passengers",
        MassGroup::Baggage => "baggage",
        MassGroup::Other => "other",
    }
}

fn build(c: &Contract, name: String, keep: impl Fn(usize) -> bool) -> Option<Condition> {
    let idx: Vec<usize> = (0..c.mass.items.len()).filter(|&i| keep(i)).collect();
    let m: f64 = idx.iter().map(|&i| c.mass.items[i].mass_kg).sum();
    if m <= 0.0 {
        return None;
    }
    let mut cg = [0.0; 3];
    for &i in &idx {
        let it = &c.mass.items[i];
        for (k, c_k) in cg.iter_mut().enumerate() {
            *c_k += it.mass_kg * it.position_m[k];
        }
    }
    for c_k in cg.iter_mut() {
        *c_k /= m;
    }
    Some(Condition {
        name,
        mass_kg: m,
        cg_m: cg,
        item_indices: idx,
    })
}

/// All derived conditions, the full-load one first. At most 16 (four variable groups).
pub fn conditions(c: &Contract) -> Vec<Condition> {
    let groups: BTreeSet<&'static str> = c
        .mass
        .items
        .iter()
        .filter(|i| i.variable)
        .map(|i| group_name(i.group))
        .collect();
    let groups: Vec<&'static str> = groups.into_iter().take(4).collect();
    let mut out = Vec::new();
    for mask in 0u32..(1 << groups.len()) {
        let off: Vec<&str> = groups
            .iter()
            .enumerate()
            .filter(|(k, _)| mask & (1 << k) != 0)
            .map(|(_, g)| *g)
            .collect();
        let name = if off.is_empty() {
            "full load".to_string()
        } else {
            format!("no {}", off.join(" and no "))
        };
        let keep = |i: usize| {
            let it = &c.mass.items[i];
            !(it.variable && off.contains(&group_name(it.group)))
        };
        if let Some(cond) = build(c, name, keep) {
            out.push(cond);
        }
    }
    out
}

/// Compare declared conditions with the derived ones.
pub fn cross_check(c: &Contract) -> Vec<Issue> {
    let derived = conditions(c);
    let mut out = Vec::new();
    for (i, d) in c.mass.conditions.iter().enumerate() {
        let hit = derived.iter().find(|k| {
            (k.mass_kg - d.mass_kg).abs() <= 0.005 * d.mass_kg
                && (0..3).all(|a| (k.cg_m[a] - d.cg_m[a]).abs() <= 0.02)
        });
        if hit.is_none() {
            out.push(Issue {
                severity: Severity::Warning,
                path: format!("mass.conditions[{i}]"),
                message: format!(
                    "declared condition '{}' ({:.1} kg) matches none of the {} conditions built from mass.items",
                    d.name,
                    d.mass_kg,
                    derived.len()
                ),
                action: "ALDER uses conditions built from mass.items. Add or correct the items so this condition appears, or remove it.".to_string(),
            });
        }
    }
    out
}
