//! Loading conditions derived from the mass items.
//!
//! ALDER builds its conditions from `[[mass.items]]` so that every condition knows which items it
//! contains and how much of each (needed for inertia relief). There are three sources, in this order:
//!
//! 1. **Derived**: every item, then every combination with the variable groups (fuel, payload, ...)
//!    switched off (14 CFR 23.343(a), 23.321(b)(2)-(3)), intermediate fuel (`mass.fuel_steps`), with
//!    the payload of dry combinations limited to the maximum zero fuel mass (23.343(b)).
//! 2. **Declared loadings** (`[[mass.loadings]]`): the fuel, payload and stores the user lists.
//! 3. **Envelope limits** (`[mass.envelope]`): at each corner mass of the envelope, a loading of the
//!    listed items whose centre of gravity lies on the forward limit, and one on the aft limit, or as
//!    close to it as the items allow (14 CFR 23.23, 25.27).
//!
//! When loadings or an envelope are declared, derived combinations heavier than the envelope maximum
//! (normally MTOW) are left out, because they are not permitted loadings.
//!
//! Declared `[[mass.conditions]]` (totals only) are cross-checked against these and reported when
//! they differ.

use crate::contract::{CgLimit, Contract, Envelope, Issue, MassGroup, Severity, SurfaceKind};
use std::collections::BTreeSet;

/// Where a condition comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Derived,
    Loading,
    ForwardLimit,
    AftLimit,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Derived => "derived",
            Source::Loading => "loading",
            Source::ForwardLimit => "forward limit",
            Source::AftLimit => "aft limit",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Condition {
    pub name: String,
    pub mass_kg: f64,
    /// Centre of gravity in the contract frame (m).
    pub cg_m: [f64; 3],
    /// (index into `mass.items`, mass of that item carried in this condition, kg), by index.
    pub items: Vec<(usize, f64)>,
    pub source: Source,
}

impl Condition {
    /// Mass of item `i` carried in this condition (kg); 0 when absent.
    pub fn mass_of(&self, i: usize) -> f64 {
        self.items.iter().find(|k| k.0 == i).map_or(0.0, |k| k.1)
    }

    /// Share of item `i` carried in this condition, 0 to 1.
    pub fn fraction(&self, c: &Contract, i: usize) -> f64 {
        let full = c.mass.items[i].mass_kg;
        if full > 0.0 {
            self.mass_of(i) / full
        } else {
            0.0
        }
    }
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

/// A condition from the mass carried of each item; `None` when nothing is carried.
pub fn from_masses(
    c: &Contract,
    name: String,
    masses: &[f64],
    source: Source,
) -> Option<Condition> {
    let items: Vec<(usize, f64)> = masses
        .iter()
        .enumerate()
        .filter(|(_, m)| **m > 0.0)
        .map(|(i, m)| (i, *m))
        .collect();
    let m: f64 = items.iter().map(|k| k.1).sum();
    if m <= 0.0 {
        return None;
    }
    let mut cg = [0.0; 3];
    for &(i, mi) in &items {
        for (k, c_k) in cg.iter_mut().enumerate() {
            *c_k += mi * c.mass.items[i].position_m[k];
        }
    }
    for c_k in cg.iter_mut() {
        *c_k /= m;
    }
    Some(Condition {
        name,
        mass_kg: m,
        cg_m: cg,
        items,
        source,
    })
}

/// The derived conditions, the full-load one first. At most 16 (four variable groups).
pub fn derived(c: &Contract) -> Vec<Condition> {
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
        let masses: Vec<f64> = c
            .mass
            .items
            .iter()
            .map(|it| {
                if it.variable && off.contains(&group_name(it.group)) {
                    0.0
                } else {
                    it.mass_kg
                }
            })
            .collect();
        if let Some(cond) = from_masses(c, name, &masses, Source::Derived) {
            out.push(cond);
        }
    }
    out
}

/// The conditions of `[[mass.loadings]]`.
pub fn declared(c: &Contract) -> Vec<Condition> {
    c.mass
        .loadings
        .iter()
        .filter_map(|l| {
            let mut masses: Vec<f64> = c
                .mass
                .items
                .iter()
                .map(|it| if it.variable { 0.0 } else { it.mass_kg })
                .collect();
            for f in &l.fill {
                let i = c.mass.items.iter().position(|it| it.name == f.item)?;
                let full = c.mass.items[i].mass_kg;
                masses[i] = f
                    .mass_kg
                    .unwrap_or_else(|| f.fraction.unwrap_or(1.0) * full)
                    .clamp(0.0, full.max(0.0));
            }
            from_masses(c, l.name.clone(), &masses, Source::Loading)
        })
        .collect()
}

/// Mean aerodynamic chord of the wing: (x of its leading edge, length), m.
pub fn wing_mac(c: &Contract) -> Option<(f64, f64)> {
    let w = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing)?;
    let (x_quarter, mac) = crate::tail::x_ac_horizontal(w);
    (mac > 0.0).then_some((x_quarter - 0.25 * mac, mac))
}

/// The x position of a limit point (m); `None` when it cannot be resolved.
pub fn limit_x(c: &Contract, p: &CgLimit) -> Option<f64> {
    match (p.x_m, p.pct_mac) {
        (Some(x), None) => Some(x),
        (None, Some(pct)) => wing_mac(c).map(|(le, mac)| le + pct / 100.0 * mac),
        _ => None,
    }
}

/// A limit line as (mass, x) points.
fn line(c: &Contract, pts: &[CgLimit]) -> Vec<(f64, f64)> {
    let mut v: Vec<(f64, f64)> = pts
        .iter()
        .filter_map(|p| limit_x(c, p).map(|x| (p.mass_kg, x)))
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// The envelope resolved to metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    pub min_mass_kg: f64,
    pub max_mass_kg: f64,
    /// (mass kg, x m), by increasing mass.
    pub forward: Vec<(f64, f64)>,
    pub aft: Vec<(f64, f64)>,
}

impl Limits {
    /// (forward, aft) limit x at a mass (m).
    pub fn at(&self, mass_kg: f64) -> (f64, f64) {
        (
            crate::vn::lerp(&self.forward, mass_kg),
            crate::vn::lerp(&self.aft, mass_kg),
        )
    }

    /// The masses at which envelope cases are built: both ends and every limit point between them.
    pub fn corner_masses(&self, landing_kg: Option<f64>) -> Vec<f64> {
        let mut v = vec![self.max_mass_kg, self.min_mass_kg];
        v.extend(landing_kg);
        v.extend(self.forward.iter().chain(&self.aft).map(|p| p.0));
        v.retain(|m| *m >= self.min_mass_kg - 0.5 && *m <= self.max_mass_kg + 0.5);
        v.sort_by(|a, b| b.total_cmp(a));
        v.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        v
    }
}

pub fn limits(c: &Contract) -> Option<Limits> {
    let e: &Envelope = c.mass.envelope.as_ref()?;
    let (forward, aft) = (line(c, &e.forward), line(c, &e.aft));
    if forward.is_empty() || aft.is_empty() {
        return None;
    }
    Some(Limits {
        min_mass_kg: e.min_mass_kg,
        max_mass_kg: e.max_mass_kg.unwrap_or(c.aircraft.mtow_kg),
        forward,
        aft,
    })
}

/// The most forward (`aft == false`) or most aft loading of the items at a total mass, respecting the
/// maximum zero fuel mass. Filling in order of position is exact for this bounded problem. `None`
/// when the items cannot make up the mass.
pub fn extreme_loading(c: &Contract, mass_kg: f64, aft: bool) -> Option<Vec<f64>> {
    fill_to(c, mass_kg, aft, true)
}

fn fill_to(c: &Contract, mass_kg: f64, aft: bool, fuel: bool) -> Option<Vec<f64>> {
    let items = &c.mass.items;
    let mut masses: Vec<f64> = items
        .iter()
        .map(|it| if it.variable { 0.0 } else { it.mass_kg })
        .collect();
    let fixed: f64 = masses.iter().sum();
    let mut left = mass_kg - fixed;
    if left < -0.5 {
        return None;
    }
    let mut dry_left = c
        .aircraft
        .max_zero_fuel_mass_kg
        .map_or(f64::INFINITY, |z| (z - fixed).max(0.0));
    let mut order: Vec<usize> = (0..items.len())
        .filter(|&i| items[i].variable && (fuel || items[i].group != MassGroup::Fuel))
        .collect();
    order.sort_by(|&a, &b| items[a].position_m[0].total_cmp(&items[b].position_m[0]));
    if aft {
        order.reverse();
    }
    for i in order {
        if left <= 0.0 {
            break;
        }
        let mut take = items[i].mass_kg.min(left);
        if items[i].group != MassGroup::Fuel {
            take = take.min(dry_left);
            dry_left -= take;
        }
        masses[i] = take;
        left -= take;
    }
    (left <= 0.5).then_some(masses)
}

/// A loading at a limit of the envelope, and how close to the limit the items get.
#[derive(Clone, Debug, PartialEq)]
pub struct LimitCase {
    pub condition: Condition,
    /// The limit the case was built for (m).
    pub limit_x_m: f64,
    /// False when no loading of the items puts the centre of gravity on the limit.
    pub reached: bool,
}

/// The heaviest mass without variable fuel: the maximum zero fuel mass, or everything but the fuel
/// if that is less, and never above the envelope maximum. `None` without variable fuel.
pub fn zero_fuel_mass(c: &Contract) -> Option<f64> {
    let items = &c.mass.items;
    if !items
        .iter()
        .any(|i| i.variable && i.group == MassGroup::Fuel)
    {
        return None;
    }
    let dry: f64 = items
        .iter()
        .filter(|i| !(i.variable && i.group == MassGroup::Fuel))
        .map(|i| i.mass_kg)
        .sum();
    let mut m = dry.min(c.aircraft.max_zero_fuel_mass_kg.unwrap_or(f64::INFINITY));
    if let Some(l) = limits(c) {
        m = m.min(l.max_mass_kg);
    }
    Some(m)
}

/// Loadings on the forward and aft limits at every corner mass, and at the maximum zero fuel mass
/// with no variable fuel (the case that usually sizes the wing root, 14 CFR 25.343(a)). Masses the
/// items cannot make up are left out.
pub fn limit_cases(c: &Contract) -> Vec<LimitCase> {
    let Some(lim) = limits(c) else {
        return Vec::new();
    };
    let cg = |m: &[f64]| {
        let tot: f64 = m.iter().sum();
        m.iter()
            .zip(&c.mass.items)
            .map(|(m, it)| m * it.position_m[0])
            .sum::<f64>()
            / tot
    };
    let mut masses: Vec<(f64, bool)> = lim
        .corner_masses(c.aircraft.max_landing_mass_kg)
        .into_iter()
        .map(|m| (m, true))
        .collect();
    if let Some(z) = zero_fuel_mass(c).filter(|z| *z >= lim.min_mass_kg) {
        masses.push((z, false));
    }
    let mut out = Vec::new();
    for (mass, fuel) in masses {
        let (Some(f), Some(a)) = (fill_to(c, mass, false, fuel), fill_to(c, mass, true, fuel))
        else {
            continue;
        };
        let (xf, xa) = (cg(&f), cg(&a));
        let (lf, la) = lim.at(mass);
        for (target, source) in [(lf, Source::ForwardLimit), (la, Source::AftLimit)] {
            // Blending the two extreme loadings keeps the mass and moves the CG linearly.
            let t = if (xa - xf).abs() > 1e-9 {
                (target - xf) / (xa - xf)
            } else {
                0.0
            };
            let tc = t.clamp(0.0, 1.0);
            let blend: Vec<f64> = f.iter().zip(&a).map(|(f, a)| f + tc * (a - f)).collect();
            let zf = if fuel { "" } else { "zero fuel " };
            let name = format!("{} {zf}{:.0} kg", source.label(), mass);
            if let Some(condition) = from_masses(c, name, &blend, source) {
                let reached = (condition.cg_m[0] - target).abs() <= 0.005;
                out.push(LimitCase {
                    condition,
                    limit_x_m: target,
                    reached,
                });
            }
        }
    }
    out
}

/// Fuel states between empty and full (`mass.fuel_steps`) and the maximum zero fuel mass, for the
/// derived conditions (14 CFR 23.343(a)-(b), 25.343(a)). A dry combination heavier than
/// `aircraft.max_zero_fuel_mass_kg` is not a permitted loading: its variable payload is reduced in
/// proportion to that mass (its forward and aft extremes come from the `mass.envelope` cases).
fn fuel_and_zero_fuel(c: &Contract, out: &mut Vec<Condition>) {
    let is_fuel = |i: usize| c.mass.items[i].variable && c.mass.items[i].group == MassGroup::Fuel;
    if !(0..c.mass.items.len()).any(is_fuel) {
        return;
    }
    if let Some(z) = c.aircraft.max_zero_fuel_mass_kg {
        for k in out.iter_mut() {
            if k.mass_kg <= 1.005 * z || k.items.iter().any(|&(i, _)| is_fuel(i)) {
                continue;
            }
            let payload: f64 = k
                .items
                .iter()
                .filter(|&&(i, _)| c.mass.items[i].variable)
                .map(|&(_, m)| m)
                .sum();
            let keep = z - (k.mass_kg - payload);
            if payload <= 0.0 || keep < 0.0 {
                continue;
            }
            let mut masses = vec![0.0; c.mass.items.len()];
            for &(i, m) in &k.items {
                masses[i] = if c.mass.items[i].variable {
                    m * keep / payload
                } else {
                    m
                };
            }
            if let Some(reduced) = from_masses(c, k.name.clone(), &masses, Source::Derived) {
                *k = reduced;
            }
        }
    }
    let steps = c.mass.fuel_steps.min(9);
    for n in 1..=steps {
        let f = f64::from(n) / f64::from(steps + 1);
        let masses: Vec<f64> = c
            .mass
            .items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                if is_fuel(i) {
                    f * it.mass_kg
                } else {
                    it.mass_kg
                }
            })
            .collect();
        let name = format!("fuel {:.0} %", 100.0 * f);
        out.extend(from_masses(c, name, &masses, Source::Derived));
    }
}

/// Every condition the load cases are computed for.
pub fn conditions(c: &Contract) -> Vec<Condition> {
    let mut extra = declared(c);
    if c.mass.envelope.as_ref().is_some_and(|e| e.cases) {
        extra.extend(limit_cases(c).into_iter().map(|k| k.condition));
    }
    let mut out = if c.mass.derived_conditions || extra.is_empty() {
        let mut d = derived(c);
        fuel_and_zero_fuel(c, &mut d);
        d
    } else {
        Vec::new()
    };
    if !c.mass.loadings.is_empty() || c.mass.envelope.is_some() {
        let max = c
            .mass
            .envelope
            .as_ref()
            .and_then(|e| e.max_mass_kg)
            .unwrap_or(c.aircraft.mtow_kg);
        out.retain(|k| k.mass_kg <= 1.005 * max);
    }
    out.append(&mut extra);
    out
}

/// [`conditions`] with the heaviest one (the first of equals) moved to the front, for the ground
/// and water rules, which take the first as the full load. With `mass.loadings` or a
/// `mass.envelope` the first listed condition need not be the heaviest.
pub fn full_load_first(c: &Contract) -> Vec<Condition> {
    let mut out = conditions(c);
    let top = out
        .iter()
        .map(|k| k.mass_kg)
        .fold(f64::NEG_INFINITY, f64::max);
    if let Some(i) = out.iter().position(|k| k.mass_kg >= top - 1e-6) {
        let k = out.remove(i);
        out.insert(0, k);
    }
    out
}

/// Compare declared conditions with the built ones.
pub fn cross_check(c: &Contract) -> Vec<Issue> {
    let built = conditions(c);
    let mut out = Vec::new();
    for (i, d) in c.mass.conditions.iter().enumerate() {
        let hit = built.iter().find(|k| {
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
                    built.len()
                ),
                action: "ALDER uses conditions built from mass.items. Add or correct the items or a [[mass.loadings]] entry so this condition appears, or remove it.".to_string(),
            });
        }
    }
    out
}
