//! Detailed weight and balance: the mass properties of every loading condition.
//!
//! * Mass and centre of gravity from the item list; CG also in percent of the wing mean
//!   aerodynamic chord.
//! * Moments of inertia about the CG by the parallel-axis theorem, with each item's own inertia when
//!   given. A spread item without one gets the inertia of its spread: `spanwise` items in proportion
//!   to the local chord on both sides of the surface, `lengthwise` items with a linear density.
//!   `Ixz` is the product of inertia `sum m dx dz` in the contract axes (x aft, z up).
//! * The weight and CG envelope check (14 CFR 23.23, 23.25, 25.23 to 25.27), including the path of
//!   the CG as fuel burns.
//! * The mass distribution along the semi-span and along the fuselage, which is what relieves the
//!   wing and loads the fuselage in the load cases.
//!
//! The conditions are those of [`crate::loading::conditions`], the same ones every load case uses.

use crate::contract::{Contract, Issue, Lengthwise, MassGroup, MassItem, Severity, SurfaceKind};
use crate::loading::{
    conditions, from_masses, limit_cases, limits, wing_mac, Condition, Limits, Source,
};
use std::fmt::Write;

const STRIPS: usize = 200;
/// Bins of the reported distributions.
const WING_BINS: usize = 20;
const FUSELAGE_BINS: usize = 40;
/// Tolerance on the envelope check (m).
const CG_TOL: f64 = 0.001;

/// Split a lengthwise item into `n` equal lengths: (share of the mass, centroid x) of each. The
/// density is linear along the range and its centroid is `xc`, clamped to the middle third.
pub fn segments(l: &Lengthwise, xc: f64, n: usize) -> Vec<(f64, f64)> {
    let len = l.x_end_m - l.x_start_m;
    let c = if len > 0.0 {
        ((xc - l.x_start_m) / len).clamp(1.0 / 3.0, 2.0 / 3.0)
    } else {
        0.5
    };
    // density = 1 + a (2s - 1) on 0..1, centroid 0.5 + a/6.
    let a = 6.0 * (c - 0.5);
    let area = |s: f64| s + a * (s * s - s);
    let first = |s: f64| s * s / 2.0 + a * (2.0 * s * s * s / 3.0 - s * s / 2.0);
    (0..n)
        .map(|k| {
            let (s0, s1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
            let share = area(s1) - area(s0);
            let s = if share > 0.0 {
                (first(s1) - first(s0)) / share
            } else {
                0.5 * (s0 + s1)
            };
            (share, l.x_start_m + s * len)
        })
        .collect()
}

/// Points (share, dx, dy, dz) of a spread item about its own centre of gravity; empty for a point.
fn spread(c: &Contract, it: &MassItem) -> Vec<(f64, f64, f64, f64)> {
    if let Some(l) = &it.lengthwise {
        return segments(l, it.position_m[0], STRIPS)
            .into_iter()
            .map(|(share, x)| (share, x - it.position_m[0], 0.0, 0.0))
            .collect();
    }
    let Some(sp) = &it.spanwise else {
        return Vec::new();
    };
    let Some(s) = c.surfaces.iter().find(|s| s.name == sp.surface) else {
        return Vec::new();
    };
    // A fin is one surface standing on its root; the others are two halves.
    let fin = s.kind == SurfaceKind::Vtail;
    let reach = if fin { s.span_m } else { 0.5 * s.span_m };
    let cr = 2.0 * s.area_m2 / (s.span_m * (1.0 + s.taper));
    let chord = |eta: f64| cr * (1.0 - (1.0 - s.taper) * eta);
    let x_le = |eta: f64| s.root_le_m[0] + eta * reach * s.sweep_le_deg.to_radians().tan();
    let mid = 0.5 * (sp.eta_start + sp.eta_end);
    let frac = (it.position_m[0] - x_le(mid)) / chord(mid);
    let etas: Vec<f64> = (0..STRIPS)
        .map(|k| sp.eta_start + (sp.eta_end - sp.eta_start) * (k as f64 + 0.5) / STRIPS as f64)
        .collect();
    let total: f64 = etas.iter().map(|&e| chord(e)).sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let pts: Vec<(f64, f64, f64)> = etas
        .iter()
        .map(|&e| (chord(e) / total, x_le(e) + frac * chord(e), e * reach))
        .collect();
    let xm: f64 = pts.iter().map(|p| p.0 * p.1).sum();
    let sm: f64 = pts.iter().map(|p| p.0 * p.2).sum();
    if fin {
        pts.iter()
            .map(|&(w, x, z)| (w, x - xm, 0.0, z - sm))
            .collect()
    } else {
        pts.iter()
            .flat_map(|&(w, x, y)| [(0.5 * w, x - xm, y, 0.0), (0.5 * w, x - xm, -y, 0.0)])
            .collect()
    }
}

/// [Ixx, Iyy, Izz, Ixz] about the centre of gravity of a condition (kg m2).
pub fn inertia(c: &Contract, cond: &Condition) -> [f64; 4] {
    let mut out = [0.0; 4];
    for &(i, m) in &cond.items {
        let it = &c.mass.items[i];
        let d = [
            it.position_m[0] - cond.cg_m[0],
            it.position_m[1] - cond.cg_m[1],
            it.position_m[2] - cond.cg_m[2],
        ];
        out[0] += m * (d[1] * d[1] + d[2] * d[2]);
        out[1] += m * (d[0] * d[0] + d[2] * d[2]);
        out[2] += m * (d[0] * d[0] + d[1] * d[1]);
        out[3] += m * d[0] * d[2];
        if let Some(own) = it.inertia_kgm2 {
            let share = cond.fraction(c, i);
            for k in 0..4 {
                out[k] += share * own[k];
            }
        } else {
            for (w, x, y, z) in spread(c, it) {
                out[0] += m * w * (y * y + z * z);
                out[1] += m * w * (x * x + z * z);
                out[2] += m * w * (x * x + y * y);
                out[3] += m * w * x * z;
            }
        }
    }
    out
}

/// Where a point lies against the envelope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Within,
    ForwardOfLimit,
    AftOfLimit,
    TooHeavy,
    TooLight,
    NoEnvelope,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Within => "within",
            Status::ForwardOfLimit => "forward of limit",
            Status::AftOfLimit => "aft of limit",
            Status::TooHeavy => "above max mass",
            Status::TooLight => "below min mass",
            Status::NoEnvelope => "no envelope",
        }
    }
}

pub fn status(lim: Option<&Limits>, mass_kg: f64, x_m: f64) -> Status {
    let Some(l) = lim else {
        return Status::NoEnvelope;
    };
    let (f, a) = l.at(mass_kg);
    if mass_kg > l.max_mass_kg * 1.0005 {
        Status::TooHeavy
    } else if mass_kg < l.min_mass_kg * 0.9995 {
        Status::TooLight
    } else if x_m < f - CG_TOL {
        Status::ForwardOfLimit
    } else if x_m > a + CG_TOL {
        Status::AftOfLimit
    } else {
        Status::Within
    }
}

/// One loading condition.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub source: Source,
    pub mass_kg: f64,
    /// Mass without the variable fuel (kg).
    pub zero_fuel_kg: f64,
    pub cg_m: [f64; 3],
    pub pct_mac: Option<f64>,
    /// [Ixx, Iyy, Izz, Ixz] about the CG (kg m2).
    pub inertia_kgm2: [f64; 4],
    pub status: Status,
    /// (mass, CG x) as the variable fuel burns from this condition to empty; empty without fuel.
    pub burn: Vec<(f64, f64)>,
    /// The worst status along the burn path that is not `Within`, if any.
    pub burn_status: Option<Status>,
    /// Variable items carried: (name, kg).
    pub load: Vec<(String, f64)>,
}

/// Running mass along one semi-span in one condition.
#[derive(Clone, Debug, PartialEq)]
pub struct WingDistribution {
    pub condition: String,
    /// (centre of the bin y m, spread mass per metre kg/m), one side.
    pub bins: Vec<(f64, f64)>,
    /// Point masses on the wing: (name, y m, kg).
    pub points: Vec<(String, f64, f64)>,
}

/// Mass along the fuselage in one condition (items the wing does not carry).
#[derive(Clone, Debug, PartialEq)]
pub struct FuselageDistribution {
    pub condition: String,
    /// (x start m, x end m, kg).
    pub bins: Vec<(f64, f64, f64)>,
    /// Mass carried by the wing, which reaches the fuselage through the wing root (kg).
    pub wing_carried_kg: f64,
}

/// A condition that sets an extreme of a mass property.
#[derive(Clone, Debug, PartialEq)]
pub struct Critical {
    pub what: &'static str,
    pub condition: String,
    pub value: f64,
    pub unit: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WeightBalance {
    pub rows: Vec<Row>,
    /// (x of the MAC leading edge, MAC), m.
    pub mac: Option<(f64, f64)>,
    pub limits: Option<Limits>,
    /// Envelope limits no loading of the items reaches: (condition name, limit x m, achieved x m).
    pub unreached: Vec<(String, f64, f64)>,
    pub critical: Vec<Critical>,
    pub wing: Vec<WingDistribution>,
    pub fuselage: Vec<FuselageDistribution>,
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

fn is_fuel(it: &MassItem) -> bool {
    it.variable && it.group == MassGroup::Fuel
}

/// (mass, CG x) from the condition down to no variable fuel, burning in `burn_order`.
fn burn_path(c: &Contract, cond: &Condition) -> Vec<(f64, f64)> {
    const STEPS: usize = 10;
    let mut masses = vec![0.0; c.mass.items.len()];
    for &(i, m) in &cond.items {
        masses[i] = m;
    }
    let mut tanks: Vec<(u32, usize)> = cond
        .items
        .iter()
        .filter(|k| is_fuel(&c.mass.items[k.0]))
        .map(|k| (c.mass.items[k.0].burn_order.unwrap_or(u32::MAX), k.0))
        .collect();
    if tanks.is_empty() {
        return Vec::new();
    }
    tanks.sort();
    let mut path = vec![(cond.mass_kg, cond.cg_m[0])];
    let mut orders: Vec<u32> = tanks.iter().map(|t| t.0).collect();
    orders.dedup();
    for order in orders {
        let start = masses.clone();
        for step in 1..=STEPS {
            let left = 1.0 - step as f64 / STEPS as f64;
            for &(o, i) in &tanks {
                if o == order {
                    masses[i] = start[i] * left;
                }
            }
            if let Some(k) = from_masses(c, String::new(), &masses, cond.source) {
                path.push((k.mass_kg, k.cg_m[0]));
            }
        }
    }
    path
}

fn wing_distribution(c: &Contract, cond: &Condition) -> Option<WingDistribution> {
    let w = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing)?;
    let semi = 0.5 * w.span_m;
    if semi <= 0.0 {
        return None;
    }
    let cr = 2.0 * w.area_m2 / (w.span_m * (1.0 + w.taper));
    let chord = |eta: f64| cr * (1.0 - (1.0 - w.taper) * eta);
    let dy = semi / WING_BINS as f64;
    let mut kg = [0.0; WING_BINS];
    let mut points = Vec::new();
    for &(i, m) in &cond.items {
        let it = &c.mass.items[i];
        match &it.spanwise {
            Some(sp) if sp.surface == w.name => {
                let etas: Vec<f64> = (0..STRIPS)
                    .map(|k| {
                        sp.eta_start
                            + (sp.eta_end - sp.eta_start) * (k as f64 + 0.5) / STRIPS as f64
                    })
                    .collect();
                let total: f64 = etas.iter().map(|&e| chord(e)).sum();
                for &e in &etas {
                    let b = ((e * WING_BINS as f64) as usize).min(WING_BINS - 1);
                    kg[b] += 0.5 * m * chord(e) / total;
                }
            }
            Some(_) => {}
            None => {
                let y = it.position_m[1];
                if y.abs() > 1e-9 && y.abs() <= semi {
                    points.push((it.name.clone(), y, m));
                }
            }
        }
    }
    Some(WingDistribution {
        condition: cond.name.clone(),
        bins: (0..WING_BINS)
            .map(|b| ((b as f64 + 0.5) * dy, kg[b] / dy))
            .collect(),
        points,
    })
}

/// The x range the fuselage distribution covers.
fn x_range(c: &Contract) -> (f64, f64) {
    let mut xs: Vec<f64> = c
        .fuselage
        .iter()
        .flat_map(|f| f.stations.iter().map(|s| s.x_m))
        .collect();
    for it in &c.mass.items {
        match &it.lengthwise {
            Some(l) => xs.extend([l.x_start_m, l.x_end_m]),
            None => xs.push(it.position_m[0]),
        }
    }
    let lo = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if hi > lo {
        (lo, hi)
    } else {
        (lo - 0.5, lo + 0.5)
    }
}

fn fuselage_distribution(c: &Contract, cond: &Condition) -> FuselageDistribution {
    let (x0, x1) = x_range(c);
    let dx = (x1 - x0) / FUSELAGE_BINS as f64;
    let bin = |x: f64| (((x - x0) / dx).floor().max(0.0) as usize).min(FUSELAGE_BINS - 1);
    let mut kg = [0.0; FUSELAGE_BINS];
    let mut wing = 0.0;
    for &(i, m) in &cond.items {
        let it = &c.mass.items[i];
        if crate::fuselage::is_wing_carried(c, i) {
            wing += m;
        } else if let Some(l) = &it.lengthwise {
            for (share, x) in segments(l, it.position_m[0], STRIPS) {
                kg[bin(x)] += m * share;
            }
        } else {
            kg[bin(it.position_m[0])] += m;
        }
    }
    FuselageDistribution {
        condition: cond.name.clone(),
        bins: (0..FUSELAGE_BINS)
            .map(|b| (x0 + b as f64 * dx, x0 + (b + 1) as f64 * dx, kg[b]))
            .collect(),
        wing_carried_kg: wing,
    }
}

fn critical(rows: &[Row]) -> Vec<Critical> {
    type Pick = (&'static str, &'static str, bool, fn(&Row) -> f64);
    let picks: [Pick; 8] = [
        ("largest mass", "kg", true, |r| r.mass_kg),
        ("smallest mass", "kg", false, |r| r.mass_kg),
        ("largest zero fuel mass", "kg", true, |r| r.zero_fuel_kg),
        ("most forward CG", "m", false, |r| r.cg_m[0]),
        ("most aft CG", "m", true, |r| r.cg_m[0]),
        ("largest roll inertia Ixx", "kg m2", true, |r| {
            r.inertia_kgm2[0]
        }),
        ("largest pitch inertia Iyy", "kg m2", true, |r| {
            r.inertia_kgm2[1]
        }),
        ("largest yaw inertia Izz", "kg m2", true, |r| {
            r.inertia_kgm2[2]
        }),
    ];
    picks
        .iter()
        .filter_map(|&(what, unit, high, f)| {
            let mut best: Option<&Row> = None;
            for r in rows {
                // The first of equal values wins, so the simplest condition is named.
                let better = best.is_none_or(|b| {
                    let d = f(r) - f(b);
                    let tol = 1e-9 * f(b).abs().max(1.0);
                    if high {
                        d > tol
                    } else {
                        d < -tol
                    }
                });
                if better {
                    best = Some(r);
                }
            }
            best.map(|r| Critical {
                what,
                condition: r.name.clone(),
                value: f(r),
                unit,
            })
        })
        .collect()
}

pub fn compute(c: &Contract) -> Result<WeightBalance, Vec<Issue>> {
    let conds = conditions(c);
    if conds.is_empty() {
        return Err(vec![Issue {
            severity: Severity::Error,
            path: "mass.items".into(),
            message: "no mass".into(),
            action: "Add [[mass.items]] with masses and positions.".into(),
        }]);
    }
    let mac = wing_mac(c);
    let lim = limits(c);
    let mzfw = c.aircraft.max_zero_fuel_mass_kg;
    let mut issues = Vec::new();
    let rows: Vec<Row> = conds
        .iter()
        .map(|k| {
            let fuel: f64 = k
                .items
                .iter()
                .filter(|i| is_fuel(&c.mass.items[i.0]))
                .map(|i| i.1)
                .sum();
            let burn = burn_path(c, k);
            let burn_status = burn
                .iter()
                .map(|&(m, x)| status(lim.as_ref(), m, x))
                .find(|s| !matches!(s, Status::Within | Status::NoEnvelope));
            Row {
                name: k.name.clone(),
                source: k.source,
                mass_kg: k.mass_kg,
                zero_fuel_kg: k.mass_kg - fuel,
                cg_m: k.cg_m,
                pct_mac: mac.map(|(le, mac)| 100.0 * (k.cg_m[0] - le) / mac),
                inertia_kgm2: inertia(c, k),
                status: status(lim.as_ref(), k.mass_kg, k.cg_m[0]),
                burn,
                burn_status,
                load: k
                    .items
                    .iter()
                    .filter(|i| c.mass.items[i.0].variable)
                    .map(|i| (c.mass.items[i.0].name.clone(), i.1))
                    .collect(),
            }
        })
        .collect();

    for r in &rows {
        if r.source == Source::Loading {
            if !matches!(r.status, Status::Within | Status::NoEnvelope) {
                issues.push(issue(
                    "mass.loadings",
                    format!("loading '{}' is {}", r.name, r.status.label()),
                    "Change the loading, or the envelope if this loading must be permitted.",
                ));
            } else if let Some(s) = r.burn_status {
                issues.push(issue(
                    "mass.loadings",
                    format!("loading '{}' goes {} as fuel burns", r.name, s.label()),
                    "Change the burn order or the loading, or add a fuel management limit.",
                ));
            }
        }
        if let Some(z) = mzfw {
            if r.zero_fuel_kg > z * 1.0005 {
                issues.push(issue(
                    "aircraft.max_zero_fuel_mass_kg",
                    format!(
                        "'{}' has {:.0} kg without fuel, above the maximum zero fuel mass of {z:.0} kg",
                        r.name, r.zero_fuel_kg
                    ),
                    "Declare the permitted loadings in [[mass.loadings]] or check the item masses.",
                ));
            }
        }
    }
    let outside = rows
        .iter()
        .filter(|r| {
            r.source == Source::Derived && !matches!(r.status, Status::Within | Status::NoEnvelope)
        })
        .count();
    if outside > 0 {
        issues.push(issue(
            "mass.envelope",
            format!("{outside} of the derived conditions (variable groups switched off) lie outside the envelope; they stay in the load cases"),
            "Loads at these conditions are extra cases. Check that the envelope covers every permitted loading.",
        ));
    }
    let mut unreached = Vec::new();
    for k in limit_cases(c) {
        if !k.reached {
            unreached.push((k.condition.name, k.limit_x_m, k.condition.cg_m[0]));
        }
    }
    if !unreached.is_empty() {
        issues.push(issue(
            "mass.envelope",
            format!(
                "{} envelope limit case(s) cannot be reached with the listed items; the nearest loading is used",
                unreached.len()
            ),
            "Add variable items (seats, baggage, stores, ballast) further forward or aft, or tighten the envelope to the loadings that exist.",
        ));
    }
    match &lim {
        None => issues.push(issue(
            "mass.envelope",
            "no weight and CG envelope; nothing is checked against limits",
            "Add [mass.envelope] with min_mass_kg and forward and aft limit points.",
        )),
        Some(l) => {
            for m in l.corner_masses(c.aircraft.max_landing_mass_kg) {
                if crate::loading::extreme_loading(c, m, false).is_none() {
                    issues.push(issue(
                        "mass.envelope",
                        format!("the items cannot make up {m:.0} kg; no limit cases at that mass"),
                        "Check the fixed (not variable) masses, the disposable load and the maximum zero fuel mass.",
                    ));
                }
            }
        }
    }

    let mut assumptions = vec![
        "Every item keeps its position whatever share of it is carried (no fuel slosh or tank shape effects).".to_string(),
        "Inertia: parallel-axis sum of the items with their own inertia where given; spread items without one get the inertia of their spread, point items none, which under-estimates the total.".to_string(),
        "Conditions are the derived variable-group combinations, the declared loadings and the envelope limit loadings; the same conditions feed every load case.".to_string(),
    ];
    if c.mass.envelope.is_some() {
        assumptions.push("Envelope limit cases blend the most forward and most aft loading of the variable items at each corner mass. They are a mass distribution that puts the CG on the limit, not an operational loading.".to_string());
    }
    Ok(WeightBalance {
        critical: critical(&rows),
        wing: conds
            .iter()
            .filter_map(|k| wing_distribution(c, k))
            .collect(),
        fuselage: conds.iter().map(|k| fuselage_distribution(c, k)).collect(),
        rows,
        mac,
        limits: lim,
        unreached,
        assumptions,
        issues,
    })
}

pub fn to_json(w: &WeightBalance) -> String {
    use serde_json::json;
    let v = json!({
        "mac": w.mac.map(|(le, mac)| json!({"leading_edge_x_m": le, "length_m": mac})),
        "envelope": w.limits.as_ref().map(|l| json!({
            "min_mass_kg": l.min_mass_kg, "max_mass_kg": l.max_mass_kg,
            "forward": l.forward.iter().map(|p| json!({"mass_kg": p.0, "x_m": p.1})).collect::<Vec<_>>(),
            "aft": l.aft.iter().map(|p| json!({"mass_kg": p.0, "x_m": p.1})).collect::<Vec<_>>(),
        })),
        "conditions": w.rows.iter().map(|r| json!({
            "name": r.name, "source": r.source.label(), "mass_kg": r.mass_kg,
            "zero_fuel_kg": r.zero_fuel_kg, "cg_m": r.cg_m, "pct_mac": r.pct_mac,
            "ixx_kgm2": r.inertia_kgm2[0], "iyy_kgm2": r.inertia_kgm2[1],
            "izz_kgm2": r.inertia_kgm2[2], "ixz_kgm2": r.inertia_kgm2[3],
            "status": r.status.label(), "burn_status": r.burn_status.map(Status::label),
            "fuel_burn": r.burn.iter().map(|p| json!({"mass_kg": p.0, "x_m": p.1})).collect::<Vec<_>>(),
            "variable_load": r.load.iter().map(|l| json!({"item": l.0, "mass_kg": l.1})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "critical": w.critical.iter().map(|k| json!({
            "what": k.what, "condition": k.condition, "value": k.value, "unit": k.unit})).collect::<Vec<_>>(),
        "unreached_limits": w.unreached.iter().map(|u| json!({
            "condition": u.0, "limit_x_m": u.1, "achieved_x_m": u.2})).collect::<Vec<_>>(),
        "wing_distribution": w.wing.iter().map(|d| json!({
            "condition": d.condition,
            "bins": d.bins.iter().map(|b| json!({"y_m": b.0, "kg_per_m": b.1})).collect::<Vec<_>>(),
            "point_masses": d.points.iter().map(|p| json!({"item": p.0, "y_m": p.1, "mass_kg": p.2})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "fuselage_distribution": w.fuselage.iter().map(|d| json!({
            "condition": d.condition, "wing_carried_kg": d.wing_carried_kg,
            "bins": d.bins.iter().map(|b| json!({"x_start_m": b.0, "x_end_m": b.1, "mass_kg": b.2})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "assumptions": w.assumptions,
        "issues": w.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

fn csv_cell(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// (file name, contents) of the three tables: conditions, wing and fuselage distributions.
pub fn to_csv(w: &WeightBalance) -> Vec<(&'static str, String)> {
    let mut a = String::from("condition,source,mass_kg,zero_fuel_kg,x_cg_m,y_cg_m,z_cg_m,pct_mac,ixx_kgm2,iyy_kgm2,izz_kgm2,ixz_kgm2,status,fuel_burn_status\n");
    for r in &w.rows {
        let _ = writeln!(
            a,
            "{},{},{:.2},{:.2},{:.4},{:.4},{:.4},{},{:.1},{:.1},{:.1},{:.1},{},{}",
            csv_cell(&r.name),
            r.source.label(),
            r.mass_kg,
            r.zero_fuel_kg,
            r.cg_m[0],
            r.cg_m[1],
            r.cg_m[2],
            r.pct_mac.map(|p| format!("{p:.2}")).unwrap_or_default(),
            r.inertia_kgm2[0],
            r.inertia_kgm2[1],
            r.inertia_kgm2[2],
            r.inertia_kgm2[3],
            r.status.label(),
            r.burn_status.map(Status::label).unwrap_or_default()
        );
    }
    let mut b = String::from("condition,kind,name,y_m,kg_per_m,mass_kg\n");
    for d in &w.wing {
        for (y, kg) in &d.bins {
            let _ = writeln!(b, "{},spread,,{y:.4},{kg:.3},", csv_cell(&d.condition));
        }
        for (name, y, m) in &d.points {
            let _ = writeln!(
                b,
                "{},point,{},{y:.4},,{m:.2}",
                csv_cell(&d.condition),
                csv_cell(name)
            );
        }
    }
    let mut f = String::from("condition,x_start_m,x_end_m,mass_kg,kg_per_m\n");
    for d in &w.fuselage {
        for (x0, x1, kg) in &d.bins {
            let _ = writeln!(
                f,
                "{},{x0:.4},{x1:.4},{kg:.3},{:.3}",
                csv_cell(&d.condition),
                kg / (x1 - x0)
            );
        }
    }
    vec![
        ("wb_conditions.csv", a),
        ("wb_wing_distribution.csv", b),
        ("wb_fuselage_distribution.csv", f),
    ]
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The weight and CG envelope chart with the loading conditions and fuel burn paths.
pub fn envelope_svg(w: &WeightBalance) -> String {
    const W: f64 = 900.0;
    const H: f64 = 600.0;
    const ML: f64 = 80.0;
    const MR: f64 = 30.0;
    const MT: f64 = 60.0;
    const MB: f64 = 96.0;
    // CG in percent MAC when the wing is known, otherwise in metres.
    let cg = |x: f64| w.mac.map_or(x, |(le, mac)| 100.0 * (x - le) / mac);
    let outline: Vec<(f64, f64)> = w.limits.as_ref().map_or_else(Vec::new, |l| {
        let mut ms = l.corner_masses(None);
        ms.reverse();
        let fwd = ms.iter().map(|&m| (cg(l.at(m).0), m));
        let aft = ms.iter().rev().map(|&m| (cg(l.at(m).1), m));
        fwd.chain(aft).collect()
    });
    let mut xs: Vec<f64> = outline.iter().map(|p| p.0).collect();
    let mut ys: Vec<f64> = outline.iter().map(|p| p.1).collect();
    for r in &w.rows {
        xs.push(cg(r.cg_m[0]));
        ys.push(r.mass_kg);
        for &(m, x) in &r.burn {
            xs.push(cg(x));
            ys.push(m);
        }
    }
    let lo = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let pad = |a: f64, b: f64| {
        let p = 0.08 * (b - a).max(1e-6);
        (a - p, b + p)
    };
    let (x0, x1) = pad(lo(&xs), hi(&xs));
    let (y0, y1) = pad(lo(&ys), hi(&ys));
    let px = |x: f64| ML + (x - x0) / (x1 - x0) * (W - ML - MR);
    let py = |y: f64| H - MB - (y - y0) / (y1 - y0) * (H - MT - MB);
    let step = |range: f64| {
        let raw = range / 7.0;
        let mag = 10f64.powf(raw.log10().floor());
        let f = raw / mag;
        mag * if f < 1.5 {
            1.0
        } else if f < 3.5 {
            2.0
        } else if f < 7.5 {
            5.0
        } else {
            10.0
        }
    };
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{W}\" height=\"{H}\" viewBox=\"0 0 {W} {H}\" font-family=\"sans-serif\" font-size=\"12\">\n<rect width=\"{W}\" height=\"{H}\" fill=\"#ffffff\"/>\n<text x=\"{ML}\" y=\"30\" font-size=\"18\" fill=\"#1b2430\">Weight and centre of gravity envelope</text>\n"
    );
    let dx = step(x1 - x0);
    let mut x = (x0 / dx).ceil() * dx;
    while x <= x1 {
        let label = if dx >= 1.0 {
            format!("{x:.0}")
        } else {
            format!("{x:.2}")
        };
        let _ = writeln!(s, "<line x1=\"{0:.1}\" y1=\"{MT}\" x2=\"{0:.1}\" y2=\"{1:.1}\" stroke=\"#e3e8ee\"/><text x=\"{0:.1}\" y=\"{2:.1}\" text-anchor=\"middle\" fill=\"#6b7785\">{label}</text>", px(x), H - MB, H - MB + 18.0);
        x += dx;
    }
    let dy = step(y1 - y0);
    let mut y = (y0 / dy).ceil() * dy;
    while y <= y1 {
        let _ = writeln!(s, "<line x1=\"{ML}\" y1=\"{0:.1}\" x2=\"{1:.1}\" y2=\"{0:.1}\" stroke=\"#e3e8ee\"/><text x=\"{2:.1}\" y=\"{3:.1}\" text-anchor=\"end\" fill=\"#6b7785\">{y:.0}</text>", py(y), W - MR, ML - 8.0, py(y) + 4.0);
        y += dy;
    }
    let axis = if w.mac.is_some() {
        "CG, percent of mean aerodynamic chord"
    } else {
        "CG x, m"
    };
    let _ = writeln!(s, "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" fill=\"#1b2430\">{axis}</text><text transform=\"translate(22 {:.1}) rotate(-90)\" text-anchor=\"middle\" fill=\"#1b2430\">Mass, kg</text>", (ML + W - MR) / 2.0, H - MB + 40.0, (MT + H - MB) / 2.0);
    if !outline.is_empty() {
        let pts: Vec<String> = outline
            .iter()
            .map(|p| format!("{:.1},{:.1}", px(p.0), py(p.1)))
            .collect();
        let _ = writeln!(s, "<polygon points=\"{}\" fill=\"#338ced\" fill-opacity=\"0.08\" stroke=\"#1f6fc4\" stroke-width=\"2\"/>", pts.join(" "));
    }
    for r in w.rows.iter().filter(|r| r.source == Source::Loading) {
        if r.burn.len() > 1 {
            let pts: Vec<String> = r
                .burn
                .iter()
                .map(|&(m, x)| format!("{:.1},{:.1}", px(cg(x)), py(m)))
                .collect();
            let _ = writeln!(s, "<polyline points=\"{}\" fill=\"none\" stroke=\"#1b2430\" stroke-width=\"1\" stroke-dasharray=\"4 3\"/>", pts.join(" "));
        }
    }
    // Derived and limit cases first so the named loadings sit on top.
    let mut order: Vec<&Row> = w.rows.iter().collect();
    order.sort_by_key(|r| r.source == Source::Loading);
    let mut number = 0;
    let mut legend = Vec::new();
    for r in order {
        let (x, y) = (px(cg(r.cg_m[0])), py(r.mass_kg));
        let bad = !matches!(r.status, Status::Within | Status::NoEnvelope);
        let title = esc(&format!(
            "{}: {:.0} kg, CG {:.3} m, {}",
            r.name,
            r.mass_kg,
            r.cg_m[0],
            r.status.label()
        ));
        let _ = match r.source {
            Source::Derived => writeln!(s, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"4\" fill=\"#ffffff\" stroke=\"{}\" stroke-width=\"1.5\"><title>{title}</title></circle>", if bad { "#c0392b" } else { "#6b7785" }),
            Source::ForwardLimit | Source::AftLimit => writeln!(s, "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"8\" height=\"8\" fill=\"{}\"><title>{title}</title></rect>", x - 4.0, y - 4.0, if bad { "#c0392b" } else { "#c25a00" }),
            Source::Loading => {
                number += 1;
                legend.push(format!("{number} {}", r.name));
                writeln!(s, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"8\" fill=\"{}\"><title>{title}</title></circle><text x=\"{x:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"10\" fill=\"#ffffff\">{number}</text>", if bad { "#c0392b" } else { "#1f6fc4" }, y + 3.5)
            }
        };
    }
    let key = "Circle: derived condition. Square: envelope limit case. Numbered: declared loading, dashed line: its fuel burn. Red: outside the envelope.";
    let _ = writeln!(
        s,
        "<text x=\"{ML}\" y=\"{:.1}\" fill=\"#6b7785\">{key}</text>",
        H - MB + 62.0
    );
    let _ = writeln!(
        s,
        "<text x=\"{ML}\" y=\"{:.1}\" fill=\"#1b2430\">{}</text>",
        H - MB + 82.0,
        esc(&legend.join(",  "))
    );
    s.push_str("</svg>\n");
    s
}
