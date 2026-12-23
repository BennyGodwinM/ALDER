//! MIL-A-8870C(AS) (Navy version) 3.2.1.2: external and internal store carriage configurations and the check of your flutter results.
//!
//! Read from the page images (printed pp. 10, 11, 17 and 42 to 45): the requirements of 3.1.1 apply on the VL/ML envelope with
//! stores to all carriage combinations of prescribed stores, including a) with and without wingtip stores, b) single and
//! multiple carriage, c) standard and optional downloadings, d) mixed stores loading, e) hung stores, f) internal stores,
//! stowed and deployed, g) symmetric and asymmetric loadings, h) partial store expenditure. 4.2.1.1.1.1a asks for fuel tanks
//! at least empty, full, half-full forward and half-full aft. Definitions 6.5.7, 6.5.16, 6.5.18, 6.5.20, 6.5.31 and 6.5.38.
//!
//! ALDER enumerates configurations and compares numbers. It does not compute flutter. ALDER choices: a station with `y_m > 0`
//! is a mirrored left and right pair; a left/right mirror image is listed once (laterally symmetric airplane assumed); a
//! partly expended store that is not a fuel tank is taken half expended; multiple carriage is counted by number on the rack,
//! not by which position is empty.

use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::Deserialize;

pub const MARGIN: f64 = 0.15;
pub const MIN_DAMPING: f64 = 0.03;
pub const DEFAULT_LIMIT: usize = 5_000;
pub const HARD_LIMIT: usize = 100_000;
/// What the check of your flutter results leaves out.
pub const NOTE: &str = "a flutter speed is the lowest of your analysis (or the highest speed searched without flutter). Only the equivalent-airspeed ratio is checked here; check constant Mach and constant altitude over the with-stores envelope with alder mil-flutter. Also required and not checked: failure of pylon, rack and store supports (3.2.1.3c), external fuel sequencing (3.2.1.2.1), mass-property variations (4.2.1.1.1.1).";

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Store {
    pub id: String,
    /// Full mass of one store.
    pub mass_kg: f64,
    /// Mass when expended; makes the store expendable (partial and empty states, 3.2.1.2h).
    #[serde(default)]
    pub empty_mass_kg: Option<f64>,
    /// Half-full states forward and aft (4.2.1.1.1.1a); needs `empty_mass_kg`.
    #[serde(default)]
    pub fuel_tank: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loadout {
    pub id: String,
    pub store: String,
    /// Stores on the station's suspension equipment: 1 single carriage, more is multiple carriage (6.5.20).
    #[serde(default = "one")]
    pub count: u32,
    /// Pylon, rack or launcher mass, kept after the stores are released.
    #[serde(default)]
    pub rack_mass_kg: f64,
    /// Numbers of stores left on the rack to consider (3.2.1.2c); default every number from 0 to `count`.
    #[serde(default)]
    pub downloadings: Option<Vec<u32>>,
}

fn one() -> u32 {
    1
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Station {
    pub id: String,
    /// Spanwise distance from the centreline, m; above 0 means a left and right pair.
    pub y_m: f64,
    #[serde(default)]
    pub wingtip: bool,
    /// Internal station: every load is taken stowed and deployed (3.2.1.2f).
    #[serde(default)]
    pub internal: bool,
    pub loadouts: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    /// Every combination of every station state.
    #[default]
    Full,
    /// Symmetric loadings and those that differ on one side of one station pair. NOT all combinations of 3.2.1.2.
    SymmetricPlusOne,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoresInput {
    /// VL equivalent airspeed with stores, m/s.
    pub limit_speed_with_stores_eas_mps: f64,
    #[serde(default)]
    pub scope: Scope,
    pub store: Vec<Store>,
    pub loadout: Vec<Loadout>,
    pub station: Vec<Station>,
}

/// One thing a station can carry.
struct State {
    label: String,
    /// Loadout index, stores left on the rack; `None` for an empty station.
    load: Option<(usize, u32)>,
    mass_kg: f64,
    partial: bool,
    deployed: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Configuration {
    /// Derived from the content (stations, loads and masses), so it survives reordering and a mirror image.
    pub id: String,
    pub description: String,
    pub mass_kg: f64,
    /// Sum of mass x y, kg m, right wing positive.
    pub lateral_moment_kgm: f64,
    pub tags: Vec<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Enumeration {
    pub configurations: Vec<Configuration>,
    /// Items of 3.2.1.2 that the input cannot produce.
    pub not_covered: Vec<String>,
}

pub fn parse(text: &str) -> Result<StoresInput, String> {
    crate::input::check_toml(text)?;
    toml::from_str(text).map_err(|e| format!("the stores file is not valid: {e}"))
}

fn states(input: &StoresInput, st: &Station) -> Result<Vec<State>, String> {
    let mut v = vec![State {
        label: "empty".into(),
        load: None,
        mass_kg: 0.0,
        partial: false,
        deployed: None,
    }];
    let mut seen = BTreeSet::new();
    for name in &st.loadouts {
        if !seen.insert(name) {
            return Err(format!(
                "station '{}': loadout '{name}' is listed twice.",
                st.id
            ));
        }
        let li = input
            .loadout
            .iter()
            .position(|l| l.id == *name)
            .ok_or_else(|| format!("station '{}': unknown loadout '{name}'.", st.id))?;
        let l = &input.loadout[li];
        let s = input
            .store
            .iter()
            .find(|s| s.id == l.store)
            .ok_or_else(|| format!("loadout '{}': unknown store '{}'.", l.id, l.store))?;
        let mut counts: BTreeSet<u32> = match &l.downloadings {
            Some(d) => d.iter().copied().collect(),
            None => (0..=l.count).collect(),
        };
        counts.insert(l.count);
        for k in counts {
            let contents: Vec<(&str, f64, bool)> = match (k, s.empty_mass_kg) {
                (0, _) if l.rack_mass_kg == 0.0 => continue,
                (0, _) => vec![("", 0.0, false)],
                (_, None) => vec![("", s.mass_kg, false)],
                (_, Some(e)) => {
                    let half = 0.5 * (s.mass_kg + e);
                    let mut c = vec![(":full", s.mass_kg, false)];
                    if s.fuel_tank {
                        c.push((":half-fwd", half, true));
                        c.push((":half-aft", half, true));
                    } else {
                        c.push((":partial", half, true));
                    }
                    c.push((":empty-store", e, true));
                    c
                }
            };
            for (suffix, each, partial) in contents {
                let base = if l.count == 1 && k == 1 {
                    format!("{}[{}]{suffix}", l.id, l.store)
                } else {
                    format!("{}[{}]:{k}of{}{suffix}", l.id, l.store, l.count)
                };
                let doors: &[Option<bool>] = if st.internal {
                    &[Some(false), Some(true)]
                } else {
                    &[None]
                };
                for &d in doors {
                    let door = match d {
                        None => "",
                        Some(false) => ":stowed",
                        Some(true) => ":deployed",
                    };
                    v.push(State {
                        label: format!("{base}{door}"),
                        load: Some((li, k)),
                        mass_kg: l.rack_mass_kg + f64::from(k) * each,
                        partial,
                        deployed: d,
                    });
                }
            }
        }
    }
    Ok(v)
}

fn validate(input: &StoresInput) -> Result<(), String> {
    let v = input.limit_speed_with_stores_eas_mps;
    if !(v > 0.0 && v.is_finite()) {
        return Err("limit_speed_with_stores_eas_mps must be above 0.".into());
    }
    if input.station.is_empty() {
        return Err("give at least one [[station]].".into());
    }
    let unique = |ids: Vec<&String>, what: &str| {
        let mut set = BTreeSet::new();
        for i in ids {
            if !set.insert(i) || i.is_empty() || i.contains([',', '|', '=', ';']) {
                return Err(format!(
                    "{what} id '{i}' is repeated, empty, or holds one of , | = ;"
                ));
            }
        }
        Ok(())
    };
    unique(input.store.iter().map(|s| &s.id).collect(), "store")?;
    unique(input.loadout.iter().map(|s| &s.id).collect(), "loadout")?;
    unique(input.station.iter().map(|s| &s.id).collect(), "station")?;
    for s in &input.store {
        let mass_ok = |m: f64| m >= 0.0 && m.is_finite();
        if !(s.mass_kg > 0.0 && s.mass_kg.is_finite())
            || s.empty_mass_kg
                .is_some_and(|e| !mass_ok(e) || e >= s.mass_kg)
        {
            return Err(format!(
                "store '{}': mass_kg must be above 0 and empty_mass_kg from 0 to below mass_kg.",
                s.id
            ));
        }
        if s.fuel_tank && s.empty_mass_kg.is_none() {
            return Err(format!(
                "store '{}': a fuel tank needs empty_mass_kg.",
                s.id
            ));
        }
    }
    for l in &input.loadout {
        if !(1..=24).contains(&l.count)
            || !(l.rack_mass_kg >= 0.0 && l.rack_mass_kg.is_finite())
            || l.downloadings
                .as_ref()
                .is_some_and(|d| d.iter().any(|k| *k > l.count))
        {
            return Err(format!(
                "loadout '{}': count must be 1 to 24, rack_mass_kg 0 or more, downloadings not above count.",
                l.id
            ));
        }
    }
    for s in &input.station {
        if !(s.y_m >= 0.0 && s.y_m.is_finite()) {
            return Err(format!(
                "station '{}': y_m must be 0 (centreline) or above 0 (a left and right pair).",
                s.id
            ));
        }
        if s.wingtip && s.y_m == 0.0 {
            return Err(format!(
                "station '{}': a wingtip station needs y_m above 0.",
                s.id
            ));
        }
    }
    Ok(())
}

/// Number of configurations the scope produces (saturating).
fn count(pairs: &[usize], centre: &[usize], scope: Scope) -> u128 {
    let prod = |v: &[usize]| v.iter().fold(1u128, |a, &n| a.saturating_mul(n as u128));
    let (p, c) = (prod(pairs), prod(centre));
    match scope {
        Scope::Full => (p.saturating_mul(p.saturating_add(1)) / 2).saturating_mul(c),
        Scope::SymmetricPlusOne => {
            let sym = p.saturating_mul(c);
            pairs.iter().fold(sym, |total, &n| {
                total.saturating_add((sym / n as u128).saturating_mul((n * (n - 1) / 2) as u128))
            })
        }
    }
}

/// Call `f` with every index vector of the mixed radix `radix`.
fn product(radix: &[usize], mut f: impl FnMut(&[usize])) {
    let mut i = vec![0; radix.len()];
    loop {
        f(&i);
        let mut k = 0;
        loop {
            if k == radix.len() {
                return;
            }
            i[k] += 1;
            if i[k] < radix[k] {
                break;
            }
            i[k] = 0;
            k += 1;
        }
    }
}

pub fn enumerate(input: &StoresInput, limit: usize) -> Result<Enumeration, String> {
    validate(input)?;
    let limit = limit.min(HARD_LIMIT);
    let pairs: Vec<&Station> = input.station.iter().filter(|s| s.y_m > 0.0).collect();
    let centre: Vec<&Station> = input.station.iter().filter(|s| s.y_m == 0.0).collect();
    let pair_states = pairs
        .iter()
        .map(|s| states(input, s))
        .collect::<Result<Vec<_>, _>>()?;
    let centre_states = centre
        .iter()
        .map(|s| states(input, s))
        .collect::<Result<Vec<_>, _>>()?;
    let np: Vec<usize> = pair_states.iter().map(Vec::len).collect();
    let nc: Vec<usize> = centre_states.iter().map(Vec::len).collect();
    let total = count(&np, &nc, input.scope);
    if total > limit as u128 {
        let hint = match input.scope {
            Scope::Full => format!(
                " scope = \"symmetric-plus-one\" would give {} (it does not cover all combinations).",
                count(&np, &nc, Scope::SymmetricPlusOne)
            ),
            Scope::SymmetricPlusOne => String::new(),
        };
        return Err(format!(
            "{total} configurations, above the limit of {limit}. Raise it with --max (at most {HARD_LIMIT}), list fewer loadouts or downloadings, or split the loading list into several files.{hint}"
        ));
    }

    let mut out = vec![];
    let mut emit = |left: &[usize], right: &[usize], mid: &[usize]| {
        out.push(build(
            input,
            (&pairs, &pair_states),
            (&centre, &centre_states),
            left,
            right,
            mid,
        ));
    };
    product(&nc, |mid| match input.scope {
        Scope::Full => product(&np, |left| {
            product(&np, |right| {
                if left <= right {
                    emit(left, right, mid);
                }
            });
        }),
        Scope::SymmetricPlusOne => product(&np, |base| {
            emit(base, base, mid);
            for (i, &n) in np.iter().enumerate() {
                let mut right = base.to_vec();
                for t in base[i] + 1..n {
                    right[i] = t;
                    emit(base, &right, mid);
                }
            }
        }),
    });

    let mut not_covered = vec![];
    let mut miss = |have: bool, what: &str| {
        if !have {
            not_covered.push(what.to_string());
        }
    };
    let used: Vec<&Loadout> = input
        .loadout
        .iter()
        .filter(|l| input.station.iter().any(|s| s.loadouts.contains(&l.id)))
        .collect();
    miss(
        input.station.iter().any(|s| s.wingtip),
        "3.2.1.2a: no wingtip station given",
    );
    miss(
        used.iter().any(|l| l.count == 1),
        "3.2.1.2b: no single-carriage loadout given",
    );
    miss(
        used.iter().any(|l| l.count > 1),
        "3.2.1.2b: no multiple-carriage loadout given",
    );
    miss(
        used.iter().map(|l| &l.store).collect::<BTreeSet<_>>().len() > 1,
        "3.2.1.2d: only one store type, no mixed loading",
    );
    miss(
        input.station.iter().any(|s| s.internal),
        "3.2.1.2f: no internal station given",
    );
    miss(
        used.iter().any(|l| {
            input
                .store
                .iter()
                .any(|s| s.id == l.store && s.empty_mass_kg.is_some())
        }),
        "3.2.1.2h: no expendable store (empty_mass_kg) given",
    );
    if input.scope == Scope::SymmetricPlusOne {
        not_covered.push(
            "3.2.1.2: scope symmetric-plus-one omits loadings that differ left to right on two or more stations".into(),
        );
    }
    Ok(Enumeration {
        configurations: out,
        not_covered,
    })
}

type Side<'a> = (&'a [&'a Station], &'a [Vec<State>]);

fn build(
    input: &StoresInput,
    (pairs, pair_states): Side,
    (centre, centre_states): Side,
    left: &[usize],
    right: &[usize],
    mid: &[usize],
) -> Configuration {
    let mass_of = |ix: &[usize]| -> (f64, f64) {
        ix.iter()
            .enumerate()
            .map(|(i, &s)| {
                let m = pair_states[i][s].mass_kg;
                (m, m * pairs[i].y_m)
            })
            .fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1))
    };
    let (ml, moment_l) = mass_of(left);
    let (mr, moment_r) = mass_of(right);
    let mc: f64 = mid
        .iter()
        .enumerate()
        .map(|(i, &s)| centre_states[i][s].mass_kg)
        .sum();

    // Text of the configuration with `a` on the left and `b` on the right.
    let text = |a: &[usize], b: &[usize], with_mass: bool| -> Vec<String> {
        let one = |st: &Station, s: &State| {
            if with_mass {
                format!("{}@{:.3}", s.label, s.mass_kg) + if st.y_m > 0.0 { "" } else { "c" }
            } else {
                s.label.clone()
            }
        };
        let mut v: Vec<String> = pairs
            .iter()
            .enumerate()
            .map(|(i, st)| {
                let y = if with_mass {
                    format!("@{:.3}", st.y_m)
                } else {
                    String::new()
                };
                format!(
                    "{}{y}=L:{} R:{}",
                    st.id,
                    one(st, &pair_states[i][a[i]]),
                    one(st, &pair_states[i][b[i]])
                )
            })
            .collect();
        v.extend(
            centre
                .iter()
                .enumerate()
                .map(|(i, st)| format!("{}={}", st.id, one(st, &centre_states[i][mid[i]]))),
        );
        v
    };
    let key = |a: &[usize], b: &[usize]| {
        let mut v = text(a, b, true);
        v.sort();
        v.join("|")
    };
    let (k1, k2) = (key(left, right), key(right, left));
    // Show the image with the heavier moment on the right.
    let swap = if (moment_r - moment_l).abs() > 1e-9 {
        moment_r < moment_l
    } else {
        k2 < k1
    };
    let (left, right) = if swap { (right, left) } else { (left, right) };
    let hash = Sha256::digest(k1.min(k2).as_bytes());
    let id = hash.iter().take(6).map(|b| format!("{b:02x}")).collect();

    let carried: Vec<&State> = (0..pairs.len())
        .flat_map(|i| [&pair_states[i][left[i]], &pair_states[i][right[i]]])
        .chain((0..centre.len()).map(|i| &centre_states[i][mid[i]]))
        .collect();
    let stores_on = |s: &State| s.load.filter(|l| l.1 > 0);
    let mut tags = vec![];
    if pairs.iter().any(|s| s.wingtip) {
        let tip = pairs.iter().enumerate().any(|(i, s)| {
            s.wingtip
                && [left[i], right[i]]
                    .iter()
                    .any(|&x| stores_on(&pair_states[i][x]).is_some())
        });
        tags.push(if tip { "tip" } else { "no-tip" });
    }
    if carried.iter().all(|s| stores_on(s).is_none()) {
        tags.push("no-stores");
    }
    let counts: Vec<(u32, u32)> = carried
        .iter()
        .filter_map(|s| s.load)
        .map(|(l, k)| (k, input.loadout[l].count))
        .collect();
    if counts.iter().any(|&(k, n)| n == 1 && k == 1) {
        tags.push("single");
    }
    if counts.iter().any(|&(k, n)| n > 1 && k > 1) {
        tags.push("multiple");
    }
    if counts.iter().any(|&(k, n)| k < n) {
        tags.push("downloaded");
    }
    let types: BTreeSet<&str> = carried
        .iter()
        .filter_map(|s| stores_on(s))
        .map(|(l, _)| input.loadout[l].store.as_str())
        .collect();
    if types.len() > 1 {
        tags.push("mixed");
    }
    let hung = (0..pairs.len()).any(|i| {
        let (a, b) = (&pair_states[i][left[i]], &pair_states[i][right[i]]);
        let retained = |x: &State, y: &State| {
            stores_on(x).is_some_and(|(l, k)| match y.load {
                None => true,
                Some((other, j)) => other == l && j < k,
            })
        };
        retained(a, b) || retained(b, a)
    });
    if hung {
        tags.push("hung");
    }
    if carried.iter().any(|s| s.deployed == Some(false)) {
        tags.push("stowed");
    }
    if carried.iter().any(|s| s.deployed == Some(true)) {
        tags.push("deployed");
    }
    let symmetric = (0..pairs.len()).all(|i| left[i] == right[i]);
    tags.push(if symmetric { "symmetric" } else { "asymmetric" });
    if carried.iter().any(|s| s.partial) {
        tags.push("partial");
    }

    let moment = (moment_r - moment_l).abs();
    Configuration {
        id,
        description: text(left, right, false).join("; "),
        mass_kg: ml + mr + mc,
        lateral_moment_kgm: if moment < 1e-9 { 0.0 } else { moment },
        tags,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlutterResult {
    pub flutter_eas_mps: Option<f64>,
    pub damping_g: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    /// One of speed and damping given, and it passes.
    Incomplete,
    Untested,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::Pass => "PASS",
            Status::Fail => "FAIL",
            Status::Incomplete => "INCOMPLETE",
            Status::Untested => "UNTESTED",
        }
    }
}

/// The listing of `alder mil-stores`: a header and one CSV line per configuration.
pub fn listing_csv(configurations: &[Configuration], status: &[Status]) -> String {
    let mut s = String::from("config_id,status,mass_kg,lateral_moment_kgm,tags,loading\n");
    for (c, st) in configurations.iter().zip(status) {
        s.push_str(&format!(
            "{},{},{:.1},{:.1},{},\"{}\"\n",
            c.id,
            st.word(),
            c.mass_kg,
            c.lateral_moment_kgm,
            c.tags.join(" "),
            c.description.replace('"', "\"\"")
        ));
    }
    s
}

/// Parse `config_id, flutter_eas_mps, damping_g`; blank or `-` cells are skipped.
pub fn parse_results(text: &str) -> Result<BTreeMap<String, FlutterResult>, String> {
    let mut out = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let c: Vec<&str> = line.split(',').map(str::trim).collect();
        if c[0].eq_ignore_ascii_case("config_id") {
            continue;
        }
        if c.len() > 3 {
            return Err(format!(
                "line {}: needs config_id, flutter_eas_mps, damping_g.",
                i + 1
            ));
        }
        let num = |k: usize| match c.get(k) {
            None | Some(&"") | Some(&"-") => Ok(None),
            Some(s) => s
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map(Some)
                .ok_or_else(|| format!("line {}: '{s}' is not a number.", i + 1)),
        };
        let r = FlutterResult {
            flutter_eas_mps: num(1)?,
            damping_g: num(2)?,
        };
        if out.insert(c[0].to_string(), r).is_some() {
            return Err(format!(
                "line {}: configuration '{}' is given twice.",
                i + 1,
                c[0]
            ));
        }
    }
    Ok(out)
}

/// Status of every configuration, in order. Results for unknown ids are an error (stale results must not pass unnoticed).
pub fn check(
    configurations: &[Configuration],
    results: &BTreeMap<String, FlutterResult>,
    limit_speed_eas_mps: f64,
) -> Result<Vec<Status>, String> {
    let known: HashSet<&str> = configurations.iter().map(|c| c.id.as_str()).collect();
    let unknown: Vec<&str> = results
        .keys()
        .map(String::as_str)
        .filter(|k| !known.contains(k))
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "{} result row(s) name no enumerated configuration (first: {}). The stations, loads, masses or scope changed; list the configurations again.",
            unknown.len(),
            unknown[0]
        ));
    }
    Ok(configurations
        .iter()
        .map(|c| {
            let r = results.get(&c.id).copied().unwrap_or_default();
            let speed = r
                .flutter_eas_mps
                .map(|v| v / limit_speed_eas_mps - 1.0 >= MARGIN - 1e-9);
            let damp = r.damping_g.map(|g| g >= MIN_DAMPING);
            match (speed, damp) {
                (Some(false), _) | (_, Some(false)) => Status::Fail,
                (Some(true), Some(true)) => Status::Pass,
                (None, None) => Status::Untested,
                _ => Status::Incomplete,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const INPUT: &str = r#"
limit_speed_with_stores_eas_mps = 200
[[store]]
id = "missile"
mass_kg = 100
[[loadout]]
id = "rail"
store = "missile"
[[station]]
id = "tip"
y_m = 5
wingtip = true
loadouts = ["rail"]
"#;

    fn rich() -> StoresInput {
        let mut i = parse(INPUT).unwrap();
        i.store.push(Store {
            id: "tank".into(),
            mass_kg: 1000.0,
            empty_mass_kg: Some(100.0),
            fuel_tank: true,
        });
        i.store.push(Store {
            id: "bomb".into(),
            mass_kg: 250.0,
            empty_mass_kg: None,
            fuel_tank: false,
        });
        for (id, store, count, rack) in [("t", "tank", 1, 50.0), ("ter", "bomb", 3, 40.0)] {
            i.loadout.push(Loadout {
                id: id.into(),
                store: store.into(),
                count,
                rack_mass_kg: rack,
                downloadings: None,
            });
        }
        i.station.push(Station {
            id: "wing".into(),
            y_m: 2.0,
            wingtip: false,
            internal: false,
            loadouts: vec!["t".into(), "ter".into()],
        });
        i.station.push(Station {
            id: "bay".into(),
            y_m: 0.0,
            wingtip: false,
            internal: true,
            loadouts: vec!["ter".into()],
        });
        i
    }

    #[test]
    fn one_pair_of_one_store() {
        let e = enumerate(&parse(INPUT).unwrap(), DEFAULT_LIMIT).unwrap();
        // empty/empty, one side, both sides (the mirror image is listed once).
        let c = &e.configurations;
        assert_eq!(c.len(), 3);
        let asym = c.iter().find(|c| c.tags.contains(&"asymmetric")).unwrap();
        assert_eq!((asym.mass_kg, asym.lateral_moment_kgm), (100.0, 500.0));
        assert!(asym.tags.contains(&"hung"));
        assert!(asym.description.contains("R:rail"));
        assert_eq!(c.iter().filter(|c| c.tags.contains(&"no-tip")).count(), 1);
    }

    #[test]
    fn combinations_masses_and_count() {
        let i = rich();
        let e = enumerate(&i, DEFAULT_LIMIT).unwrap();
        // Station states: tip empty, rail = 2. wing: empty, tank rack + 4 contents = 5, TER rack + 1, 2, 3 = 4; total 10.
        // bay (internal): empty + 4 TER states x 2 = 9. Pairs P = 2 x 10 = 20: 20*21/2 * 9 = 1890.
        assert_eq!(e.configurations.len(), 1890);
        let ids: BTreeSet<_> = e.configurations.iter().map(|c| &c.id).collect();
        assert_eq!(ids.len(), 1890);
        // Heaviest: two missiles, two full tanks (1050 each), bay TER full (790).
        let top = e
            .configurations
            .iter()
            .map(|c| c.mass_kg)
            .fold(0.0, f64::max);
        assert_eq!(top, 2.0 * 100.0 + 2.0 * 1050.0 + 790.0);
        for tag in [
            "tip",
            "no-tip",
            "single",
            "multiple",
            "downloaded",
            "mixed",
            "hung",
            "stowed",
            "deployed",
            "symmetric",
            "asymmetric",
            "partial",
        ] {
            assert!(
                e.configurations.iter().any(|c| c.tags.contains(&tag)),
                "{tag}"
            );
        }
        assert!(e.not_covered.is_empty(), "{:?}", e.not_covered);
        assert!(e
            .configurations
            .iter()
            .any(|c| c.description.contains("half-aft")));

        // Reordering stations and loadouts keeps every id.
        let mut r = rich();
        r.station.reverse();
        for s in &mut r.station {
            s.loadouts.reverse();
        }
        let again = enumerate(&r, DEFAULT_LIMIT).unwrap();
        assert_eq!(ids, again.configurations.iter().map(|c| &c.id).collect());
    }

    #[test]
    fn limit_and_reduced_scope() {
        let mut i = rich();
        let err = enumerate(&i, 100).unwrap_err();
        assert!(
            err.contains("1890") && err.contains("symmetric-plus-one"),
            "{err}"
        );
        i.scope = Scope::SymmetricPlusOne;
        let e = enumerate(&i, DEFAULT_LIMIT).unwrap();
        // sym = 20 x 9 = 180; plus 180/2 x 1 + 180/10 x 45 = 90 + 810.
        assert_eq!(e.configurations.len(), 180 + 90 + 810);
        assert!(e.not_covered.iter().any(|n| n.contains("two or more")));
        assert_eq!(count(&[1000; 20], &[], Scope::Full), u128::MAX / 2);
    }

    #[test]
    fn results_are_checked_and_stale_ids_refused() {
        let i = parse(INPUT).unwrap();
        let c = enumerate(&i, DEFAULT_LIMIT).unwrap().configurations;
        let csv = format!(
            "config_id,flutter_eas_mps,damping_g\n{},230,0.03\n{},229,0.05\n",
            c[0].id, c[1].id
        );
        let s = check(&c, &parse_results(&csv).unwrap(), 200.0).unwrap();
        assert_eq!(s, [Status::Pass, Status::Fail, Status::Untested]);
        let low = parse_results(&format!("{},240,0.02\n{},240,-\n", c[0].id, c[1].id)).unwrap();
        let s = check(&c, &low, 200.0).unwrap();
        assert_eq!(s[..2], [Status::Fail, Status::Incomplete]);
        assert!(check(&c, &parse_results("abc,1,1").unwrap(), 200.0).is_err());
        assert!(parse_results("a,1,1\na,2,2").is_err());
    }
}
