//! AVIDES importer. Maps the `avides-to-alder` exchange (v0.1, vendored in `schemas/`) into a draft
//! contract. Because AVIDES has no exporter yet, [`from_native`] builds the same exchange from files
//! AVIDES writes today: the project TOML, `solution.json` (from `acd run --out`) and optionally the
//! V-n JSON (from `acd loads --json`).
//!
//! AVIDES never supplies: component positions, CG range, inertias, surface geometry beyond wing
//! area, elastic axes, gear, fuselage sections. Those become gaps, not guesses.

use super::{find_gaps, Draft, ImportError};
use serde::{Deserialize, Serialize};
use toml::{Table, Value};

/// Exchange schema version this importer reads (major.minor).
pub const EXCHANGE_VERSION: &str = "0.1";
const LB_TO_KG: f64 = 0.453_592_37;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Export {
    pub schema_version: String,
    pub unit_system: String,
    pub producer: Producer,
    pub aircraft: ExAircraft,
    pub sizing: Sizing,
    #[serde(default)]
    pub masses: Option<Masses>,
    #[serde(default)]
    pub component_weights: Vec<ComponentWeight>,
    #[serde(default)]
    pub aero: Option<ExAero>,
    #[serde(default)]
    pub loads: Option<Loads>,
    #[serde(default)]
    pub gaps: Vec<String>,
    pub provenance: Vec<ExProvenance>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Producer {
    pub tool: String,
    pub tool_version: String,
    pub project_name: String,
    #[serde(default)]
    pub project_file_sha256: Option<String>,
    #[serde(default)]
    pub git_commit: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ExAircraft {
    pub category: String,
    #[serde(default)]
    pub layout: Option<String>,
    #[serde(default)]
    pub lift_system: Option<String>,
    #[serde(default)]
    pub objective: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sizing {
    pub mtow_kg: f64,
    pub wing_area_m2: f64,
    #[serde(default)]
    pub wing_loading_n_m2: Option<f64>,
    #[serde(default)]
    pub thrust_or_power_loading: Option<f64>,
    #[serde(default)]
    pub propulsion_kind: Option<String>,
    #[serde(default)]
    pub installed_power_w: Option<f64>,
    #[serde(default)]
    pub installed_thrust_n: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Masses {
    #[serde(default)]
    pub payload_kg: Option<f64>,
    #[serde(default)]
    pub fuel_kg: Option<f64>,
    #[serde(default)]
    pub empty_kg: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ComponentWeight {
    pub name: String,
    #[serde(default)]
    pub group: Option<String>,
    pub mass_kg: f64,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub position_m: Option<[f64; 3]>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ExAero {
    #[serde(default)]
    pub cd0: Option<f64>,
    #[serde(default)]
    pub k1: Option<f64>,
    #[serde(default)]
    pub cl_max_clean: Option<f64>,
    #[serde(default)]
    pub cl_max_takeoff: Option<f64>,
    #[serde(default)]
    pub cl_max_landing: Option<f64>,
    #[serde(default)]
    pub source: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Loads {
    #[serde(default)]
    pub n_max: Option<f64>,
    #[serde(default)]
    pub n_min: Option<f64>,
    #[serde(default)]
    pub vs1_eas_ms: Option<f64>,
    #[serde(default)]
    pub va_eas_ms: Option<f64>,
    #[serde(default)]
    pub vc_eas_ms: Option<f64>,
    #[serde(default)]
    pub vd_eas_ms: Option<f64>,
    #[serde(default)]
    pub design_altitude_m: Option<f64>,
    #[serde(default)]
    pub gust_profile: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ExProvenance {
    pub covers: String,
    pub basis: String,
    #[serde(default)]
    pub note: Option<String>,
}

/// Choices the user makes; the importer does not infer a certification basis from AVIDES.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// ALDER `cert_basis` value (far23, cs23, astm_f3116, far25, cs25, none). Default none.
    pub cert_basis: Option<String>,
    pub cert_amendment: Option<String>,
}

fn pos(v: f64) -> bool {
    v.is_finite() && v > 0.0
}

impl Export {
    pub fn from_json_str(s: &str) -> Result<Export, ImportError> {
        serde_json::from_str(s)
            .map_err(|e| ImportError::Read(format!("not a valid AVIDES export: {e}")))
    }
    pub fn from_toml_str(s: &str) -> Result<Export, ImportError> {
        crate::input::check_toml(s).map_err(ImportError::Read)?;
        toml::from_str(s).map_err(|e| ImportError::Read(format!("not a valid AVIDES export: {e}")))
    }

    fn check(&self) -> Result<(), ImportError> {
        let bad = |m: String| Err(ImportError::Invalid(m));
        if self.schema_version.split('.').next() != EXCHANGE_VERSION.split('.').next() {
            return bad(format!(
                "export schema_version {} is not readable by this ALDER (reads {EXCHANGE_VERSION}). Update ALDER or re-export.",
                self.schema_version
            ));
        }
        if self.unit_system != "SI" {
            return bad(format!(
                "unit_system must be \"SI\", got \"{}\". The exporter converts imperial projects.",
                self.unit_system
            ));
        }
        if self.producer.tool != "AVIDES" {
            return bad(format!(
                "producer.tool is \"{}\", expected \"AVIDES\". Use the matching importer.",
                self.producer.tool
            ));
        }
        if !pos(self.sizing.mtow_kg) || !pos(self.sizing.wing_area_m2) {
            return bad("sizing.mtow_kg and sizing.wing_area_m2 must be positive numbers. Check the export.".into());
        }
        for c in &self.component_weights {
            if !c.mass_kg.is_finite() {
                return bad(format!(
                    "component_weights '{}' has a non-finite mass_kg",
                    c.name
                ));
            }
        }
        Ok(())
    }
}

/// ALDER category for an AVIDES `LoadCategory`. Documented choice: AVIDES has two bomber classes
/// that ALDER's category list does not, so they map to `other` and the user picks the cert basis.
pub fn map_category(avides: &str) -> Result<(&'static str, Option<&'static str>), ImportError> {
    Ok(match avides {
        "ga_normal" => ("ga_normal", None),
        "ga_utility" => ("ga_utility", None),
        "ga_aerobatic" => ("ga_aerobatic", None),
        "transport" => ("transport", None),
        "fighter" => ("fighter", None),
        "strategic_bomber" | "tactical_bomber" => (
            "other",
            Some("AVIDES bomber categories have no ALDER equivalent; mapped to `other`. Set cert_basis and load factors yourself."),
        ),
        other => return Err(ImportError::Invalid(format!("unknown AVIDES category '{other}'"))),
    })
}

fn group_of(g: Option<&str>) -> &'static str {
    match g {
        Some("structure") => "structure",
        Some("propulsion") => "propulsion",
        Some("systems") => "systems",
        Some("equipment") => "equipment",
        Some("fuel") => "fuel",
        Some("payload") => "payload",
        Some("crew") => "crew",
        Some("passengers") => "passengers",
        Some("baggage") => "baggage",
        _ => "other",
    }
}

fn t(pairs: Vec<(&str, Value)>) -> Table {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}
fn s(x: &str) -> Value {
    Value::String(x.to_string())
}
fn f(x: f64) -> Value {
    Value::Float(x)
}

/// Map an export to a draft contract.
pub fn import(ex: &Export, opts: &Options) -> Result<Draft, ImportError> {
    ex.check()?;
    let mut notes = Vec::new();
    let (cat, cat_note) = map_category(&ex.aircraft.category)?;
    if let Some(n) = cat_note {
        notes.push(n.to_string());
    }
    let basis = opts.cert_basis.clone().unwrap_or_else(|| "none".into());
    if basis != "none" && opts.cert_amendment.is_none() {
        return Err(ImportError::Invalid(
            "--cert-basis needs --cert-amendment (for example \"Amdt 23-64\"); a basis without its amendment is not traceable".into(),
        ));
    }
    if basis == "none" && cat.starts_with("ga_") {
        notes.push(
            "cert_basis is `none`: AVIDES does not say which regulation applies. Pass --cert-basis far23 (or cs23) with --cert-amendment to get clause citations.".into(),
        );
    }

    let mut ac = t(vec![
        ("name", s(&ex.producer.project_name)),
        ("category", s(cat)),
        ("cert_basis", s(&basis)),
        ("mtow_kg", f(ex.sizing.mtow_kg)),
    ]);
    if let Some(a) = &opts.cert_amendment {
        ac.insert("cert_amendment".into(), s(a));
    }
    if let Some(l) = &ex.aircraft.layout {
        ac.insert("layout".into(), s(l));
    }
    if let Some(l) = &ex.aircraft.lift_system {
        ac.insert("lift_system".into(), s(l));
    }

    let mut root = Table::new();
    root.insert("schema_version".into(), s(crate::contract::SCHEMA_VERSION));
    root.insert("aircraft".into(), Value::Table(ac));

    // Wing: only the area is known. The other geometry is a gap.
    root.insert(
        "surfaces".into(),
        Value::Array(vec![Value::Table(t(vec![
            ("name", s("wing")),
            ("kind", s("wing")),
            ("area_m2", f(ex.sizing.wing_area_m2)),
        ]))]),
    );

    // Speeds.
    if let Some(l) = &ex.loads {
        let mut sp = Table::new();
        for (k, v) in [
            ("vs1_eas_ms", l.vs1_eas_ms),
            ("va_eas_ms", l.va_eas_ms),
            ("vc_eas_ms", l.vc_eas_ms),
            ("vd_eas_ms", l.vd_eas_ms),
            ("design_altitude_m", l.design_altitude_m),
        ] {
            if let Some(v) = v {
                sp.insert(k.into(), f(v));
            }
        }
        if !sp.is_empty() {
            root.insert("speeds".into(), Value::Table(sp));
        }
        if l.n_max.is_some() || l.n_min.is_some() {
            notes.push(format!(
                "AVIDES [loads] n_max/n_min ({}/{}) are not copied: the contract has no load-factor fields, ALDER derives limits from the cert basis. Compare them with the V-n result.",
                l.n_max.map_or("-".into(), |v| format!("{v:.2}")),
                l.n_min.map_or("-".into(), |v| format!("{v:.2}"))
            ));
        }
    }

    // Aero.
    if let Some(a) = &ex.aero {
        let mut at = Table::new();
        for (k, v) in [
            ("cl_max_clean", a.cl_max_clean),
            ("cl_max_takeoff", a.cl_max_takeoff),
            ("cl_max_landing", a.cl_max_landing),
            ("cd0", a.cd0),
            ("k1", a.k1),
        ] {
            if let Some(v) = v {
                at.insert(k.into(), f(v));
            }
        }
        if !at.is_empty() {
            root.insert("aero".into(), Value::Table(at));
        }
    }

    // Mass items.
    let mut items: Vec<Value> = Vec::new();
    let have = |g: &str, items: &[Value]| {
        items
            .iter()
            .any(|i| i.get("group").and_then(Value::as_str) == Some(g))
    };
    if ex.component_weights.is_empty() {
        if let Some(e) = ex.masses.as_ref().and_then(|m| m.empty_kg) {
            items.push(Value::Table(t(vec![
                ("name", s("empty mass (lumped)")),
                ("group", s("other")),
                ("mass_kg", f(e)),
            ])));
            notes.push("AVIDES gave only a lumped empty mass. Split it into components (structure, propulsion, systems, equipment) in a supplement for per-component loads.".into());
        }
    }
    for c in &ex.component_weights {
        let mut it = t(vec![
            ("name", s(&c.name)),
            ("group", s(group_of(c.group.as_deref()))),
            ("mass_kg", f(c.mass_kg)),
        ]);
        if let Some(p) = c.position_m {
            it.insert(
                "position_m".into(),
                Value::Array(p.iter().map(|x| f(*x)).collect()),
            );
        }
        if c.mass_kg <= 0.0 {
            notes.push(format!(
                "Component '{}' has mass {:.2} kg (a credit in the AVIDES buildup). ALDER requires positive masses: merge it into another component in a supplement.",
                c.name, c.mass_kg
            ));
        }
        items.push(Value::Table(it));
    }
    if let Some(m) = &ex.masses {
        for (name, g, v) in [
            ("fuel", "fuel", m.fuel_kg),
            ("payload", "payload", m.payload_kg),
        ] {
            if let (Some(v), false) = (v, have(g, &items)) {
                items.push(Value::Table(t(vec![
                    ("name", s(name)),
                    ("group", s(g)),
                    ("mass_kg", f(v)),
                    ("variable", Value::Boolean(true)),
                ])));
            }
        }
    }
    if !items.is_empty() {
        root.insert(
            "mass".into(),
            Value::Table(t(vec![("items", Value::Array(items))])),
        );
    }
    notes.push("Propulsion: AVIDES gives installed power/thrust for the whole aircraft, not per engine or engine positions. Add [[propulsion]] entries in a supplement.".into());

    // Provenance: carry the producer's, rewritten to contract paths, then the importer's own.
    let mut prov: Vec<Value> = Vec::new();
    for p in &ex.provenance {
        let covers = match p.covers.as_str() {
            "sizing" => "aircraft.mtow_kg and surfaces[wing].area_m2",
            "component_weights" => "mass.items",
            "masses" => "mass.items",
            "loads" => "speeds",
            other => other,
        };
        let basis = match p.basis.as_str() {
            "computed" | "measured" | "estimated" | "digitised" => p.basis.as_str(),
            _ => "estimated",
        };
        let mut e = t(vec![
            ("covers", s(covers)),
            ("tool", s("AVIDES")),
            ("tool_version", s(&ex.producer.tool_version)),
            ("basis", s(basis)),
        ]);
        if let Some(c) = &ex.producer.git_commit {
            e.insert("git_commit".into(), s(c));
        }
        if let Some(h) = &ex.producer.project_file_sha256 {
            e.insert("source_file_sha256".into(), s(h));
        }
        prov.push(Value::Table(e));
    }
    prov.push(Value::Table(t(vec![
        ("covers", s("aircraft.category and aircraft.cert_basis")),
        ("tool", s("alder import avides")),
        ("tool_version", s(crate::VERSION)),
        ("basis", s("estimated")),
    ])));
    root.insert("provenance".into(), Value::Array(prov));

    let mut gaps = find_gaps(&root);
    // Exporter-declared gaps that the draft does not already show.
    for g in &ex.gaps {
        if !gaps.iter().any(|x| x.path == *g)
            && !g.starts_with("mass.items[]")
            && !g.starts_with("surfaces[]")
        {
            gaps.push(super::Gap {
                path: g.clone(),
                hint: "declared by the AVIDES export".into(),
            });
        }
    }
    Ok(Draft {
        table: root,
        gaps,
        notes,
    })
}

// ---------------------------------------------------------------- native AVIDES files

fn num(v: &serde_json::Value, path: &[&str]) -> Option<f64> {
    let mut c = v;
    for p in path {
        c = c.get(p)?;
    }
    c.as_f64()
}

fn tnum(v: &Value, path: &[&str]) -> Option<f64> {
    let mut c = v;
    for p in path {
        c = c.get(p)?;
    }
    c.as_float().or_else(|| c.as_integer().map(|i| i as f64))
}

/// Build an exchange from the files AVIDES writes today. `project` is the project TOML text,
/// `solution` is `solution.json` from `acd run --out`, `vn` is the optional JSON from
/// `acd loads --json`. `project_sha256` is the hash of the project file bytes.
pub fn from_native(
    project: &str,
    project_sha256: &str,
    solution: &str,
    vn: Option<&str>,
    category_override: Option<&str>,
    avides_version: Option<&str>,
) -> Result<Export, ImportError> {
    crate::input::check_toml(project).map_err(ImportError::Read)?;
    let p: Value = toml::from_str(project)
        .map_err(|e| ImportError::Read(format!("AVIDES project file is not valid TOML: {e}")))?;
    let sol: serde_json::Value = serde_json::from_str(solution)
        .map_err(|e| ImportError::Read(format!("solution.json is not valid JSON: {e}")))?;
    let name = p
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| ImportError::Invalid("AVIDES project has no `name`".into()))?
        .to_string();
    let d = sol
        .get("design")
        .filter(|d| !d.is_null())
        .ok_or_else(|| ImportError::Invalid("solution.json has no feasible design point (`design` is null). Fix the AVIDES project so it sizes, then re-run `acd run`.".into()))?;
    let w0 = num(d, &["sized", "w0"])
        .ok_or_else(|| ImportError::Invalid("solution.json design.sized.w0 missing".into()))?;
    let s_ref = num(d, &["wing_area"])
        .ok_or_else(|| ImportError::Invalid("solution.json design.wing_area missing".into()))?;
    let installed = num(d, &["installed"]);
    let prop_kind = if p
        .get("propulsion")
        .and_then(|x| x.get("kind"))
        .and_then(Value::as_str)
        == Some("propeller")
    {
        "propeller"
    } else {
        "jet"
    };

    let cat = category_override
        .map(str::to_string)
        .or_else(|| p.get("loads").and_then(|l| l.get("category")).and_then(Value::as_str).map(str::to_string))
        .ok_or_else(|| ImportError::Invalid("the AVIDES project has no [loads] category, so ALDER cannot tell the aircraft category. Add `[loads] category = \"ga_normal\"` (and vc_eas_ms) to the project or pass --category.".into()))?;

    let mut loads = Loads::default();
    if let Some(l) = p.get("loads") {
        loads.n_max = tnum(l, &["n_max"]);
        loads.n_min = tnum(l, &["n_min"]);
        loads.vc_eas_ms = tnum(l, &["vc_eas_ms"]);
        loads.vd_eas_ms = tnum(l, &["vd_eas_ms"]);
        loads.design_altitude_m = tnum(l, &["gust_altitude_m"]);
        loads.gust_profile = l.get("gust").and_then(Value::as_str).map(str::to_string);
    }
    if let Some(vn) = vn {
        let v: serde_json::Value = serde_json::from_str(vn)
            .map_err(|e| ImportError::Read(format!("V-n JSON is not valid: {e}")))?;
        loads.vs1_eas_ms = num(&v, &["vs1"]);
        loads.va_eas_ms = num(&v, &["va"]);
        loads.vc_eas_ms = num(&v, &["vc"]).or(loads.vc_eas_ms);
        loads.vd_eas_ms = num(&v, &["vd"]).or(loads.vd_eas_ms);
        loads.n_max = num(&v, &["n_max"]).or(loads.n_max);
        loads.n_min = num(&v, &["n_min"]).or(loads.n_min);
    }

    let cfd = p.get("aero_cfd");
    let aero_src = if cfd.is_some() {
        "aero_cfd"
    } else if p.get("aero_buildup").is_some() {
        "aero_buildup"
    } else {
        "constraint_inputs"
    };
    let a = p.get("aero");
    let mut aero = ExAero {
        cl_max_clean: a.and_then(|a| tnum(a, &["cl_max_clean"])),
        cl_max_takeoff: a.and_then(|a| tnum(a, &["cl_max_takeoff"])),
        cl_max_landing: a.and_then(|a| tnum(a, &["cl_max_landing"])),
        source: Some(aero_src.into()),
        ..Default::default()
    };
    match aero_src {
        "aero_cfd" => {
            aero.cd0 = cfd.and_then(|c| tnum(c, &["cd0"]));
            aero.k1 = cfd.and_then(|c| tnum(c, &["k1"]));
        }
        // The buildup polar is computed inside AVIDES and is not in solution.json: leave it out.
        "aero_buildup" => {}
        _ => {
            aero.cd0 = a.and_then(|a| tnum(a, &["cd0"]));
            aero.k1 = a.and_then(|a| tnum(a, &["k1"]));
        }
    }

    let mut cw = Vec::new();
    if let Some(c) = sol
        .get("component_weights")
        .and_then(|c| c.get("components"))
        .and_then(|c| c.as_array())
    {
        let method = sol["component_weights"]
            .get("method")
            .and_then(|m| m.as_str())
            .unwrap_or("")
            .to_string();
        for x in c {
            let lb = x
                .get("lb")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| ImportError::Invalid("component without `lb`".into()))?;
            cw.push(ComponentWeight {
                name: x
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("component")
                    .to_string(),
                group: x.get("group").and_then(|v| v.as_str()).map(str::to_string),
                mass_kg: lb * LB_TO_KG,
                method: Some(format!(
                    "{method}; {}",
                    x.get("source").and_then(|v| v.as_str()).unwrap_or("")
                )),
                position_m: None,
            });
        }
    }

    let mut prov = vec![
        ExProvenance {
            covers: "sizing".into(),
            basis: "computed".into(),
            note: Some("AVIDES solution.json design point".into()),
        },
        ExProvenance {
            covers: "aero".into(),
            basis: if aero_src == "constraint_inputs" {
                "estimated".into()
            } else {
                "computed".into()
            },
            note: Some(format!("source: {aero_src}")),
        },
    ];
    if !cw.is_empty() {
        prov.push(ExProvenance {
            covers: "component_weights".into(),
            basis: "estimated".into(),
            note: Some("statistical weight equations (Class II)".into()),
        });
    }
    if loads.vc_eas_ms.is_some() {
        prov.push(ExProvenance {
            covers: "loads".into(),
            basis: "computed".into(),
            note: Some("AVIDES report-only V-n; rigid, quasi-steady".into()),
        });
    }
    let payload = num(d, &["sized", "payload"]);
    Ok(Export {
        schema_version: EXCHANGE_VERSION.into(),
        unit_system: "SI".into(),
        producer: Producer {
            tool: "AVIDES".into(),
            tool_version: avides_version.unwrap_or("unknown (native files)").into(),
            project_name: name,
            project_file_sha256: Some(project_sha256.into()),
            git_commit: None,
        },
        aircraft: ExAircraft {
            category: cat,
            layout: p
                .get("layout")
                .and_then(|l| l.get("kind"))
                .and_then(Value::as_str)
                .map(str::to_string),
            lift_system: p
                .get("layout")
                .and_then(|l| l.get("lift_system"))
                .and_then(Value::as_str)
                .map(str::to_string),
            objective: p
                .get("objective")
                .and_then(Value::as_str)
                .map(str::to_string),
        },
        sizing: Sizing {
            mtow_kg: w0,
            wing_area_m2: s_ref,
            wing_loading_n_m2: num(d, &["ws"]),
            thrust_or_power_loading: num(d, &["loading"]),
            propulsion_kind: Some(prop_kind.into()),
            installed_power_w: if prop_kind == "propeller" {
                installed
            } else {
                None
            },
            installed_thrust_n: if prop_kind == "jet" { installed } else { None },
        },
        masses: Some(Masses {
            payload_kg: payload,
            fuel_kg: num(d, &["sized", "fuel"]),
            empty_kg: num(d, &["sized", "empty"]),
        }),
        component_weights: cw,
        aero: Some(aero),
        loads: if p.get("loads").is_some() || vn.is_some() {
            Some(loads)
        } else {
            None
        },
        gaps: vec![],
        provenance: prov,
    })
}
