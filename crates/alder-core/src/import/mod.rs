//! Optional importers. ALDER never needs them: a contract file written by hand is complete on its
//! own. An importer produces a *draft* contract plus the list of fields its source cannot supply
//! (the gaps). The user closes the gaps with a supplement file (same shape as a contract, merged
//! over the draft), and `alder validate` is the gate before anything runs.
//!
//! Rules: an importer never invents a value. A choice that is the importer's own (for example
//! mapping an AVIDES category to an ALDER category) is recorded in provenance as `estimated`.

pub mod avides;
pub mod mass;
pub mod modes;
pub mod orion;
/// Deprecated name of [`orion`] (ORION was called StokesFOAM). Kept so existing code and scripts work.
pub use self::orion as stokesfoam;

use crate::contract::{Contract, ReadError};
use toml::{Table, Value};

/// A required contract field the source could not supply.
#[derive(Clone, Debug, PartialEq)]
pub struct Gap {
    pub path: String,
    pub hint: String,
}

/// Result of an import: the draft contract table, what is missing, and notes for the user.
#[derive(Clone, Debug)]
pub struct Draft {
    pub table: Table,
    pub gaps: Vec<Gap>,
    pub notes: Vec<String>,
}

#[derive(Debug)]
pub enum ImportError {
    Read(String),
    Invalid(String),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Read(m) | ImportError::Invalid(m) => write!(f, "{m}"),
        }
    }
}
impl std::error::Error for ImportError {}

/// Array-of-tables sections whose entries are matched by `name` when merging.
const KEYED: &[&str] = &[
    "surfaces",
    "items",
    "propulsion",
    "conditions",
    "legs",
    "materials",
];

/// Deep-merge `over` into `base`. Tables merge key by key, arrays of tables with a `name` key merge
/// entry by entry (new names are appended), `provenance` is appended, anything else is replaced.
pub fn merge(base: &mut Table, over: &Table) {
    for (k, v) in over {
        match (base.get_mut(k), v) {
            (Some(Value::Table(b)), Value::Table(o)) => merge(b, o),
            (Some(Value::Array(b)), Value::Array(o)) if k == "provenance" => b.extend(o.clone()),
            (Some(Value::Array(b)), Value::Array(o))
                if KEYED.contains(&k.as_str()) && all_named(b) && all_named(o) =>
            {
                for item in o {
                    let name = item.get("name").and_then(Value::as_str).unwrap_or("");
                    let pos = b
                        .iter()
                        .position(|x| x.get("name").and_then(Value::as_str) == Some(name));
                    match (pos, item) {
                        (Some(i), Value::Table(ot)) => {
                            if let Value::Table(bt) = &mut b[i] {
                                merge(bt, ot)
                            }
                        }
                        _ => b.push(item.clone()),
                    }
                }
            }
            _ => {
                base.insert(k.clone(), v.clone());
            }
        }
    }
}

fn all_named(a: &[Value]) -> bool {
    a.iter()
        .all(|x| x.get("name").and_then(Value::as_str).is_some())
}

fn get<'a>(t: &'a Table, path: &[&str]) -> Option<&'a Value> {
    let mut cur = t.get(path[0])?;
    for p in &path[1..] {
        cur = cur.get(p)?;
    }
    Some(cur)
}

/// Required fields of the contract, given what the table already holds. Order is stable.
pub fn find_gaps(t: &Table) -> Vec<Gap> {
    let mut g = Vec::new();
    let mut need = |path: &str, hint: &str, present: bool| {
        if !present {
            g.push(Gap {
                path: path.to_string(),
                hint: hint.to_string(),
            });
        }
    };
    need(
        "aircraft.name",
        "text",
        get(t, &["aircraft", "name"]).is_some(),
    );
    need(
        "aircraft.mtow_kg",
        "kg",
        get(t, &["aircraft", "mtow_kg"]).is_some(),
    );
    for (k, hint) in [
        ("vs1_eas_ms", "m/s EAS, 1-g stall speed, clean"),
        ("vc_eas_ms", "m/s EAS, design cruise speed"),
        ("vd_eas_ms", "m/s EAS, design dive speed"),
        ("design_altitude_m", "m, design cruise altitude"),
    ] {
        need(
            &format!("speeds.{k}"),
            hint,
            get(t, &["speeds", k]).is_some(),
        );
    }
    if get(t, &["aero"]).is_some() {
        need(
            "aero.cl_alpha_per_rad",
            "per rad, whole-aircraft lift-curve slope",
            get(t, &["aero", "cl_alpha_per_rad"]).is_some(),
        );
        need(
            "aero.cl_max_clean",
            "clean maximum lift coefficient",
            get(t, &["aero", "cl_max_clean"]).is_some(),
        );
    }
    if let Some(Value::Array(ss)) = t.get("surfaces") {
        for s in ss {
            let n = s.get("name").and_then(Value::as_str).unwrap_or("?");
            for (k, hint) in [
                ("kind", "wing, htail, vtail, canard, strut or boom"),
                ("area_m2", "m2, planform area of the whole surface"),
                ("span_m", "m, tip to tip"),
                ("taper", "tip chord / root chord"),
                ("sweep_le_deg", "degrees"),
                ("root_le_m", "[x, y, z] m in the contract frame"),
            ] {
                need(&format!("surfaces[{n}].{k}"), hint, s.get(k).is_some());
            }
        }
    }
    if let Some(Value::Array(items)) = get(t, &["mass"])
        .and_then(|m| m.get("items"))
        .cloned()
        .as_ref()
    {
        for it in items {
            let n = it.get("name").and_then(Value::as_str).unwrap_or("?");
            need(
                &format!("mass.items[{n}].position_m"),
                "[x, y, z] m of the item's centre of mass",
                it.get("position_m").is_some(),
            );
        }
    }
    g
}

/// Read a supplement file (TOML or JSON by extension) as a table.
pub fn read_table(text: &str, is_json: bool) -> Result<Table, ReadError> {
    if is_json {
        serde_json::from_str::<Table>(text).map_err(|e| ReadError::Json(e.to_string()))
    } else {
        toml::from_str::<Table>(text).map_err(|e| ReadError::Toml(e.to_string()))
    }
}

/// Try to turn a draft table into a complete contract.
pub fn into_contract(t: &Table) -> Result<Contract, ReadError> {
    Contract::from_toml_str(&toml::to_string(t).map_err(|e| ReadError::Toml(e.to_string()))?)
}

/// Merge a supplement over a draft, add a provenance entry for it (`estimated` unless the
/// supplement states its own provenance), and recompute the gaps.
pub fn apply_supplement(
    draft: &mut Draft,
    text: &str,
    is_json: bool,
    label: &str,
    bytes: &[u8],
) -> Result<(), ReadError> {
    let table = read_table(text, is_json)?;
    let own = table.contains_key("provenance");
    merge(&mut draft.table, &table);
    if !own {
        draft.notes.push(
            "The supplement has no [[provenance]] entry, so one marked `estimated` was added. State where your values come from.".into(),
        );
    }
    let mut e = Table::new();
    e.insert(
        "covers".into(),
        Value::String(format!("supplement {label}")),
    );
    e.insert("tool".into(), Value::String("user supplement".into()));
    e.insert("tool_version".into(), Value::String("n/a".into()));
    e.insert(
        "source_file_sha256".into(),
        Value::String(crate::manifest::sha256_hex(bytes)),
    );
    e.insert("basis".into(), Value::String("estimated".into()));
    match draft.table.get_mut("provenance") {
        Some(Value::Array(a)) => a.push(Value::Table(e)),
        _ => {
            draft
                .table
                .insert("provenance".into(), Value::Array(vec![Value::Table(e)]));
        }
    }
    draft.gaps = find_gaps(&draft.table);
    Ok(())
}

impl Draft {
    /// The draft as TOML text (what `alder import` writes when gaps remain).
    pub fn to_toml_string(&self) -> String {
        toml::to_string_pretty(&self.table).expect("draft serialises to TOML")
    }
}
