//! `/api/mil`: the MIL-A-886x and JSSG-2006 tools of the MIL screen, the same numbers as the
//! `alder mil-*` and `alder jssg` commands. `POST /api/mil/<tool>` takes a JSON object keyed by
//! the command's flags without `--` (blank or missing means not given); files the command reads are
//! given as their text (a file the command takes by position is keyed `case`, `spectrum`, `panel`,
//! `wing` or `stores`). `GET /api/mil/project` says whether the project tools can run and
//! `GET /api/mil/example/<name>` returns a SYNTHETIC example file. No server-only code here: the
//! browser build uses it too.
//!
//! Every result is `{state: "ok", summary, tables, skipped, warnings, notes, downloads}`, or
//! `empty`, `invalid` (with `issues`) or `bad_input` (with `field` and `error`).

use alder_core::contract::{Contract, Issue, Severity};
use alder_core::{
    jssg, milspec::MilClass, milspec_check as check, milspec_crack as crack,
    milspec_divergence as divergence, milspec_fatigue as fatigue, milspec_field as field,
    milspec_flutter as flutter, milspec_gear as gear, milspec_ground as ground,
    milspec_landing as landing, milspec_stores as stores, milspec_supp as supp,
    milspec_translate as translate, milspec_vibro as vibro,
};
use serde_json::{json, Map, Value};
use std::path::Path;

/// Tools that use the open project.
const PROJECT_TOOLS: [&str; 4] = ["ground", "gear", "field", "translate"];

const EXAMPLES: [(&str, &str, &str); 10] = [
    (
        "flutter",
        "flutter_envelope_SYNTHETIC.csv",
        include_str!("../../../../examples/mil/flutter_envelope_SYNTHETIC.csv"),
    ),
    (
        "exceedance",
        "maneuver_exceedance_SYNTHETIC.csv",
        include_str!("../../../../examples/mil/maneuver_exceedance_SYNTHETIC.csv"),
    ),
    (
        "jssg",
        "program_SYNTHETIC.toml",
        include_str!("../../../../examples/jssg/program_SYNTHETIC.toml"),
    ),
    (
        "crack-case",
        "crack_case_SYNTHETIC.toml",
        include_str!("../../../../examples/mil/crack_case_SYNTHETIC.toml"),
    ),
    (
        "crack-spectrum",
        "crack_spectrum_SYNTHETIC.csv",
        include_str!("../../../../examples/mil/crack_spectrum_SYNTHETIC.csv"),
    ),
    (
        "crack-sequence",
        "crack_sequence_SYNTHETIC.csv",
        include_str!("../../../../examples/mil/crack_sequence_SYNTHETIC.csv"),
    ),
    (
        "sonic",
        "sonic_panel_SYNTHETIC.toml",
        include_str!("../../../../examples/mil/sonic_panel_SYNTHETIC.toml"),
    ),
    (
        "divergence",
        "divergence_wing_SYNTHETIC.toml",
        include_str!("../../../../examples/mil/divergence_wing_SYNTHETIC.toml"),
    ),
    (
        "stores",
        "stores_SYNTHETIC.toml",
        include_str!("../../../../examples/mil/stores_SYNTHETIC.toml"),
    ),
    (
        "stores-results",
        "stores_results_SYNTHETIC.csv",
        include_str!("../../../../examples/mil/stores_results_SYNTHETIC.csv"),
    ),
];

pub fn get(contract_path: Option<&Path>, url: &str) -> Option<Result<Value, String>> {
    if let Some(name) = url.strip_prefix("/api/mil/example/") {
        let found = EXAMPLES.iter().find(|(id, _, _)| *id == name);
        return Some(
            found
                .map(|(_, file, text)| json!({"name": file, "text": text}))
                .ok_or_else(|| "Unknown example. Reload the page.".to_string()),
        );
    }
    (url == "/api/mil/project").then(|| {
        Ok(match load_project(contract_path) {
            Ok((_, issues)) => json!({"state": "ok", "warnings": issues_json(&issues)}),
            Err(state) => state,
        })
    })
}

pub fn post(contract_path: Option<&Path>, url: &str, body: &[u8]) -> Result<Value, String> {
    let tool = url.strip_prefix("/api/mil/").unwrap_or_default();
    let form: Map<String, Value> =
        serde_json::from_slice(body).map_err(|e| format!("bad request: {e}"))?;
    let form = Form(form);
    let project = if PROJECT_TOOLS.contains(&tool) {
        match load_project(contract_path) {
            Ok(p) => Some(p),
            Err(state) => return Ok(state),
        }
    } else {
        None
    };
    let result = match (tool, &project) {
        ("ground", Some(p)) => run_ground(p, &form),
        ("gear", Some(p)) => run_gear(p, &form),
        ("field", Some(p)) => run_field(p, &form),
        ("landing", _) => run_landing(&form),
        ("supplement", _) => run_supplement(&form),
        ("spectrum", _) => run_spectrum(&form),
        ("flutter", _) => run_flutter(&form),
        ("balance", _) => run_balance(&form),
        ("check", _) => run_check(&form),
        ("jssg", _) => run_jssg(&form),
        ("translate", Some(p)) => run_translate(p, &form),
        ("crack", _) => run_crack(&form),
        ("exposure", _) => run_exposure(&form),
        ("sonic", _) => run_sonic(&form),
        ("divergence", _) => run_divergence(&form),
        ("stores", _) => run_stores(&form),
        _ => return Err("Not found.".into()),
    };
    Ok(match result {
        Ok(v) => v,
        Err(Stop::Invalid(issues)) => {
            json!({"state": "invalid", "issues": issues_json(&issues)})
        }
        Err(Stop::Input(field, error)) => {
            json!({"state": "bad_input", "field": field, "error": error})
        }
    })
}

// ---- input ----

/// Why a tool did not produce a result.
enum Stop {
    /// The input named (by flag without `--`) is wrong.
    Input(Option<String>, String),
    /// The project cannot be used by this tool.
    Invalid(Vec<Issue>),
}

fn bad(field: &str, msg: impl Into<String>) -> Stop {
    Stop::Input(Some(field.into()), msg.into())
}

struct Form(Map<String, Value>);

impl Form {
    fn only(&self, known: &[&str]) -> Result<(), Stop> {
        match self.0.keys().find(|k| !known.contains(&k.as_str())) {
            Some(k) => Err(Stop::Input(None, format!("unknown argument '--{k}'"))),
            None => Ok(()),
        }
    }

    fn text(&self, k: &str) -> Option<String> {
        let s = match self.0.get(k)? {
            Value::String(s) => s.trim().to_string(),
            Value::Number(n) => n.to_string(),
            _ => return None,
        };
        (!s.is_empty()).then_some(s)
    }

    fn switch(&self, k: &str) -> bool {
        self.0.get(k).and_then(Value::as_bool).unwrap_or(false)
    }

    fn num(&self, k: &str) -> Result<Option<f64>, Stop> {
        self.text(k)
            .map(|s| {
                // the same ranges as the command line
                alder_core::input::flag(&format!("--{k}"), &s).map_err(|e| bad(k, e))?;
                s.parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| bad(k, format!("--{k} needs a number")))
            })
            .transpose()
    }

    /// A message from alder-core that names flags: point at the first blank one it names.
    fn flagged(&self, msg: String) -> Stop {
        let flags: Vec<String> = msg
            .split("--")
            .skip(1)
            .map(|s| {
                s.chars()
                    .take_while(|c| c.is_ascii_lowercase() || *c == '-')
                    .collect()
            })
            .collect();
        let blank = |f: &String| self.text(f).is_none() && !self.switch(f);
        let field = flags.iter().find(|f| blank(f)).or(flags.first()).cloned();
        Stop::Input(field, msg)
    }
}

// ---- output ----

fn issues_json(issues: &[Issue]) -> Vec<Value> {
    issues
        .iter()
        .map(|i| {
            json!({
                "severity": if i.severity == Severity::Error { "error" } else { "warning" },
                "path": i.path, "message": i.message, "action": i.action,
            })
        })
        .collect()
}

/// `(key, column heading, kind)`; the screen formats by kind, the CSV keeps the raw value.
fn table(id: &str, title: &str, cols: &[(&str, &str, &str)], rows: Vec<Value>) -> Value {
    json!({
        "id": id, "title": title,
        "columns": cols.iter().map(|(k, l, t)| json!({"key": k, "label": l, "kind": t})).collect::<Vec<_>>(),
        "rows": rows,
    })
}

#[derive(Default)]
struct Out {
    summary: Vec<String>,
    tables: Vec<Value>,
    skipped: Vec<String>,
    warnings: Vec<Issue>,
    notes: Vec<String>,
    downloads: Vec<Value>,
}

impl Out {
    /// Issues about a flag belong with the skipped cases, the rest are warnings about the project.
    fn issues(&mut self, issues: &[Issue]) {
        for i in issues {
            if i.path.starts_with("--") {
                self.skipped.push(format!("{}. {}", i.message, i.action));
            } else {
                self.warnings.push(i.clone());
            }
        }
    }

    /// Notes that say an input is missing belong with the skipped cases.
    fn assumptions(&mut self, list: &[String]) {
        for a in list {
            if a.contains("needs --") || a.contains("need --") {
                self.skipped.push(a.clone());
            } else {
                self.notes.push(a.clone());
            }
        }
    }

    fn download(&mut self, label: &str, name: &str, mime: &str, text: String) {
        self.downloads
            .push(json!({"label": label, "name": name, "type": mime, "text": text}));
    }

    fn done(self) -> Result<Value, Stop> {
        Ok(json!({
            "state": "ok", "summary": self.summary, "tables": self.tables, "skipped": self.skipped,
            "warnings": issues_json(&self.warnings), "notes": self.notes, "downloads": self.downloads,
        }))
    }
}

// ---- project tools ----

/// The open project and its validation warnings, or the state the screen shows instead.
fn load_project(path: Option<&Path>) -> Result<(Contract, Vec<Issue>), Value> {
    let Some(path) = path else {
        return Err(json!({"state": "empty"}));
    };
    let c = super::spanwise_api::read_contract(path).map_err(|e| {
        json!({"state": "invalid", "issues": [{"severity": "error", "path": "", "message": e, "action": ""}]})
    })?;
    let issues = alder_core::contract::validate(&c);
    if issues.iter().any(|i| i.severity == Severity::Error) {
        return Err(json!({"state": "invalid", "issues": issues_json(&issues)}));
    }
    Ok((c, issues))
}

type Project = (Contract, Vec<Issue>);

fn ground_cases(cases: &[alder_core::ground::GroundCase]) -> Value {
    let rows = cases
        .iter()
        .flat_map(|k| {
            k.legs.iter().map(move |l| {
                json!({"case": k.label, "leg": l.leg, "clause": k.clause,
                    "vertical_n": l.vertical_n, "drag_n": l.drag_n, "side_n": l.side_n})
            })
        })
        .collect();
    table(
        "cases",
        "Cases",
        &[
            ("case", "Case", "text"),
            ("leg", "Leg", "text"),
            ("clause", "Clause", "text"),
            ("vertical_n", "Vertical", "kn"),
            ("drag_n", "Drag (aft)", "kn"),
            ("side_n", "Side", "kn"),
        ],
        rows,
    )
}

fn handling(list: &[ground::HandlingLoad]) -> Value {
    let rows = list
        .iter()
        .map(|h| {
            json!({"case": h.label, "point": h.point, "clause": h.clause, "forward_n": h.forward_n,
                "lateral_n": h.lateral_n, "vertical_n": h.vertical_n, "note": h.note})
        })
        .collect();
    table(
        "handling",
        "Handling loads",
        &[
            ("case", "Handling case", "text"),
            ("point", "Point", "text"),
            ("clause", "Clause", "text"),
            ("forward_n", "Forward", "kn"),
            ("lateral_n", "Lateral", "kn"),
            ("vertical_n", "Vertical", "kn"),
            ("note", "Note", "note"),
        ],
        rows,
    )
}

fn run_ground((c, warnings): &Project, f: &Form) -> Result<Value, Stop> {
    f.only(&["landing-kg", "jack-point"])?;
    let mut jacks = Vec::new();
    for line in f.text("jack-point").unwrap_or_default().lines() {
        if line.trim().is_empty() {
            continue;
        }
        let jack = line.rsplit_once('=').and_then(|(name, load)| {
            let load = load.trim().parse::<f64>().ok()?;
            (load.is_finite() && load > 0.0 && !name.trim().is_empty())
                .then(|| ground::jack_point(name.trim(), load))
        });
        jacks.push(jack.ok_or_else(|| {
            bad(
                "jack-point",
                "--jack-point needs <name>=<static vertical reaction in N>",
            )
        })?);
    }
    // Keep the run time and the table bounded in the browser.
    if jacks.len() > 20 {
        return Err(bad("jack-point", "--jack-point: give at most 20 points."));
    }
    let landing_kg = match f.num("landing-kg")? {
        Some(v) if v <= 0.0 => return Err(bad("landing-kg", "--landing-kg needs a mass in kg")),
        v => v,
    };
    let r = ground::compute(c, landing_kg).map_err(Stop::Invalid)?;
    let mut out = Out {
        warnings: warnings.clone(),
        ..Out::default()
    };
    out.summary.push(format!(
        "Limit loads. Maximum design weight {:.0} N, landing design weight {:.0} N.",
        r.weight_max_n, r.weight_landing_n
    ));
    let mut rows = r.handling.clone();
    rows.extend(jacks);
    out.tables.push(ground_cases(&r.cases));
    out.tables.push(handling(&rows));
    out.issues(&r.issues);
    out.assumptions(&r.assumptions);
    out.done()
}

fn run_gear((c, warnings): &Project, f: &Form) -> Result<Value, Stop> {
    f.only(&[
        "n-ground",
        "steering-torque-nm",
        "hook-n",
        "carrier",
        "thrust-n",
        "holdback-deg",
        "tow-n",
        "thrust-cold-n",
        "primary-mission-kg",
        "hook-radius-m",
        "hook-z-m",
        "bumper-x-m",
        "bumper-z-m",
        "bumper-skid",
    ])?;
    let mut inp = gear::GearInput {
        n_ground: f.num("n-ground")?,
        steering_torque_nm: f.num("steering-torque-nm")?,
        hook_force_n: f.num("hook-n")?,
        carrier: f.switch("carrier"),
        thrust_n: f.num("thrust-n")?,
        holdback_deg: f.num("holdback-deg")?,
        tow_force_n: f.num("tow-n")?,
        thrust_cold_n: f.num("thrust-cold-n")?,
        bumper_skid: f.switch("bumper-skid"),
        primary_mission_kg: f.num("primary-mission-kg")?,
        hook_radius_m: f.num("hook-radius-m")?,
        ..gear::GearInput::default()
    };
    inp.set_points(
        f.num("hook-z-m")?,
        f.num("bumper-x-m")?,
        f.num("bumper-z-m")?,
    )
    .map_err(|e| f.flagged(e))?;
    let r = gear::compute(c, &inp).map_err(Stop::Invalid)?;
    let mut out = Out {
        warnings: warnings.clone(),
        ..Out::default()
    };
    out.tables.push(ground_cases(&r.cases));
    if !r.handling.is_empty() {
        out.tables.push(handling(&r.handling));
    }
    if !r.wheels.is_empty() {
        out.tables.push(table(
            "wheels",
            "Single-wheel loads (dual-wheel units)",
            &[
                ("case", "Case", "text"),
                ("leg", "Leg", "text"),
                ("clause", "Clause", "text"),
                ("wheel_vertical_n", "Wheel vertical", "kn"),
            ],
            r.wheels
                .iter()
                .map(|w| {
                    json!({"case": w.case, "leg": w.leg, "clause": w.clause,
                        "wheel_vertical_n": w.wheel_vertical_n})
                })
                .collect(),
        ));
    }
    if !r.catapult.is_empty() {
        out.tables.push(table(
            "catapult",
            "Catapult",
            &[
                ("item", "Quantity, clause", "text"),
                ("value", "Value", "f2"),
                ("unit", "Unit", "text"),
            ],
            r.catapult
                .iter()
                .map(|(l, v, u)| json!({"item": l, "value": v, "unit": u}))
                .collect(),
        ));
    }
    out.issues(&r.issues);
    out.assumptions(&r.assumptions);
    out.done()
}

fn run_field((c, warnings): &Project, f: &Form) -> Result<Value, Stop> {
    f.only(&[
        "type",
        "max-speed-ms",
        "tire-k-npm",
        "strut-k-npm",
        "strut-c-nspm",
        "stroke-time-s",
        "skew-deg",
    ])?;
    let airplane_type = f
        .text("type")
        .map(|v| {
            field::AirplaneType::parse(&v)
                .ok_or_else(|| bad("type", "--type is cb, lb, lbt, stol or ski"))
        })
        .transpose()?;
    let mut skews_deg = Vec::new();
    for s in f
        .text("skew-deg")
        .unwrap_or_default()
        .split([',', ' ', ';'])
        .filter(|s| !s.is_empty())
    {
        let v = s.parse::<f64>().ok().filter(|v| v.is_finite());
        skews_deg.push(v.ok_or_else(|| bad("skew-deg", "--skew-deg needs a number"))?);
    }
    // The command takes one --skew-deg per angle; keep the run time bounded in the browser.
    if skews_deg.len() > 12 {
        return Err(bad("skew-deg", "--skew-deg: give at most 12 angles."));
    }
    let inp = field::FieldInput {
        airplane_type,
        max_speed_ms: f.num("max-speed-ms")?,
        tire_k_npm: f.num("tire-k-npm")?,
        strut_k_npm: f.num("strut-k-npm")?,
        strut_c_nspm: f.num("strut-c-nspm")?,
        stroke_time_s: f.num("stroke-time-s")?,
        skews_deg,
    };
    let r = field::compute(c, &inp).map_err(Stop::Invalid)?;
    let mut out = Out {
        warnings: warnings.clone(),
        ..Out::default()
    };
    if !r.responses.is_empty() {
        out.tables.push(table(
            "responses",
            "ESTIMATE (quarter-car, your stiffness values): worst case per leg and case",
            &[
                ("clause", "Clause", "text"),
                ("case", "Case", "text"),
                ("leg", "Leg", "text"),
                ("speed_ms", "V m/s", "f1"),
                ("wavelength_m", "L m", "f1"),
                ("height_m", "H m", "f3"),
                ("skew_deg", "Skew deg", "f0"),
                ("static_n", "Static", "kn"),
                ("peak_tire_n", "Peak", "kn"),
                ("ratio", "Peak / static", "f2"),
                ("static_stroke_m", "Static stroke m", "f3"),
                ("peak_stroke_m", "Beyond static m", "f3"),
                ("note", "Note", "note"),
            ],
            r.responses
                .iter()
                .map(|x| {
                    json!({"clause": x.clause, "case": x.case, "leg": x.leg,
                        "speed_ms": x.speed_ms, "wavelength_m": x.wavelength_m,
                        "height_m": x.height_m, "skew_deg": x.skew_deg, "static_n": x.static_n,
                        "peak_tire_n": x.peak_tire_n, "ratio": x.ratio(),
                        "static_stroke_m": x.static_stroke_m,
                        "peak_stroke_m": x.peak_stroke_m, "note": x.note()})
                })
                .collect(),
        ));
    }
    out.tables.push(table(
        "roughness",
        "Figure 1 bump height against wavelength",
        &[
            ("class", "Field class", "text"),
            ("wavelength_m", "Wavelength m", "f1"),
            ("height_lo_m", "Height from m", "f4"),
            ("height_hi_m", "Height to m", "f4"),
        ],
        r.roughness
            .iter()
            .map(|x| {
                json!({"class": x.class.name(), "wavelength_m": x.wavelength_m,
                    "height_lo_m": x.height_lo_m, "height_hi_m": x.height_hi_m})
            })
            .collect(),
    ));
    out.issues(&r.issues);
    out.assumptions(&r.assumptions);
    out.done()
}

// ---- tools without a project ----

const LANDING_TYPES: &str = "--type needs cb-a, cb-bc, cb-d, flared, lbt or stol";

fn landing_type(f: &Form) -> Result<Option<landing::LandingType>, Stop> {
    f.text("type")
        .map(|v| landing::LandingType::parse(&v).ok_or_else(|| bad("type", LANDING_TYPES)))
        .transpose()
}

fn run_landing(f: &Form) -> Result<Value, Stop> {
    f.only(&["type", "vpa-kn"])?;
    let t = landing_type(f)?.ok_or_else(|| bad("type", LANDING_TYPES))?;
    let vpa = f
        .num("vpa-kn")?
        .filter(|v| *v > 0.0)
        .ok_or_else(|| bad("vpa-kn", "--vpa-kn needs the power approach speed in knots"))?;
    let v_td = landing::touchdown_kn(vpa);
    let s = landing::sink_speed(t, v_td);
    let row = |q: &str, v: f64, kind: &str, unit: &str| json!({"quantity": q, "value": v, "kind": kind, "unit": unit, "clause": "3.11.3.1, Table I"});
    let mut out = Out::default();
    out.summary.push(format!(
        "Design (extreme) sinking speed = mean + {:.3} sigma = {:.2} ft/s ({:.2} m/s).",
        s.k,
        s.design_fps,
        s.design_fps * 0.3048
    ));
    out.tables.push(table(
        "sink",
        "Table I sinking speed",
        &[
            ("quantity", "Quantity", "text"),
            ("value", "Value", "row"),
            ("unit", "Unit", "text"),
            ("clause", "Clause", "text"),
        ],
        vec![
            row("mean touchdown speed 1.05 VPA", v_td, "f1", "kn"),
            row("mean sinking speed", s.mean_fps, "f2", "ft/s"),
            row("sigma", s.sigma_fps, "f2", "ft/s"),
            row("skewness", s.skew, "f2", ""),
            row("probability of exceedance P0", s.p0, "exp", ""),
            row("K (mean + K sigma)", s.k, "f3", ""),
            row("design sinking speed", s.design_fps, "f2", "ft/s"),
            row("design sinking speed", s.design_fps * 0.3048, "f2", "m/s"),
        ],
    ));
    if s.skew != 0.0 {
        out.notes.push(format!("{}.", landing::SKEW_NOTE));
    }
    out.notes.push(landing::NOTE.into());
    out.done()
}

fn run_supplement(f: &Form) -> Result<Value, Stop> {
    let values = [
        "strut-pa",
        "oil",
        "tire-pa",
        "vpa-kn",
        "barricade-drag-n",
        "bumper-landing-n",
        "seat-g",
    ];
    let mut known = values.to_vec();
    known.push("bumper-skid");
    f.only(&known)?;
    if values.iter().all(|k| f.text(k).is_none()) {
        return Err(Stop::Input(None, "Give at least one case value.".into()));
    }
    let num = |k: &str| {
        f.num(k)
            .map_err(|_| bad(k, format!("--{k} needs a positive number")))
    };
    let r = supp::run(&supp::SuppInput {
        strut_pa: num("strut-pa")?,
        oil: num("oil")?,
        tire_pa: num("tire-pa")?,
        vpa_kn: num("vpa-kn")?,
        barricade_drag_n: num("barricade-drag-n")?,
        bumper_landing_n: num("bumper-landing-n")?,
        bumper_skid: f.switch("bumper-skid"),
        seat_g: num("seat-g")?,
    })
    .map_err(|e| f.flagged(e))?;
    let mut out = Out {
        skipped: r.skipped.clone(),
        ..Out::default()
    };
    if !r.servicing.is_empty() {
        out.tables.push(table(
            "servicing",
            "3.8 servicing variations (all 8 combinations)",
            &[
                ("strut_pressure_pa", "Strut pressure Pa", "f0"),
                ("oil_volume", "Oil volume", "f4"),
                ("tire_pressure_pa", "Tire pressure Pa", "f0"),
                ("label", "Variation", "text"),
            ],
            r.servicing
                .iter()
                .map(|s| {
                    json!({"strut_pressure_pa": s.strut_pressure_pa, "oil_volume": s.oil_volume,
                        "tire_pressure_pa": s.tire_pressure_pa, "label": s.label})
                })
                .collect(),
        ));
        out.notes.push("3.8: your recommended values; attainability of +15 % oil and temperature effects not checked.".into());
    }
    if let Some(x) = &r.free_flight {
        out.summary.push(format!(
            "3.11.3.3 free-flight engagement (type (a) carrier landing): mean sinking speed {:.2} ft/s (sigma {:.2}), V_TD {:.1} kn, V_E {:.1} kn.",
            x.mean_sink_fps, x.sigma_fps, x.touchdown_kn, x.engaging_kn
        ));
        out.tables.push(table(
            "free-flight",
            "3.11.3.3 free-flight engagement",
            &[
                ("lift_over_weight", "L/W", "f1"),
                ("touchdown_kn", "Touchdown speed kn", "f1"),
                (
                    "pitch_rate_rad_s",
                    "Pitching velocity rad/s (3.11.3.3(i))",
                    "f4",
                ),
                ("obstruction", "Obstruction run-over", "text"),
            ],
            x.cases
                .iter()
                .map(|c| {
                    json!({"lift_over_weight": c.lift_over_weight,
                        "touchdown_kn": c.touchdown_kn,
                        "pitch_rate_rad_s": c.pitch_rate_rad_s,
                        "obstruction": if c.obstruction_applies { "applies" } else { "need not apply" }})
                })
                .collect(),
        ));
        out.notes.extend(x.notes.iter().cloned());
    }
    if let Some(d) = r.barricade_drag_n {
        out.summary.push(format!("3.11.3.10 barricade engagement: drag {d:.0} N (user-supplied, from your detail specification) in the plane of the straps."));
        out.tables.push(table(
            "barricade",
            "3.11.3.10 barricade engagement",
            &[
                ("offset_m", "Offset m", "f3"),
                ("yaw_moment_nm", "Yaw moment N·m", "f0"),
            ],
            r.barricade
                .iter()
                .map(|b| json!({"offset_m": b.offset_m, "yaw_moment_nm": b.yaw_moment_nm}))
                .collect(),
        ));
        out.notes.push(supp::BARRICADE_NOTE.into());
    }
    if let Some((v, d, s)) = r.bumper {
        out.tables.push(table(
            "bumper",
            "3.14.5.1 tail bumper landing",
            &[
                ("vertical_n", "Vertical N", "f0"),
                ("drag_n", "Drag N", "f0"),
                ("side_n", "Side N", "f0"),
            ],
            vec![json!({"vertical_n": v, "drag_n": d, "side_n": s})],
        ));
        out.notes.push(supp::BUMPER_NOTE.into());
    }
    if let Some((g, margin)) = r.occupant {
        out.tables.push(table(
            "occupant",
            "3.14.6 occupant peak vertical load factor",
            &[
                ("load_factor", "Load factor", "f1"),
                ("limit", "Limit", "f0"),
                ("margin", "Margin", "f1"),
                ("pass", "Result", "pass"),
            ],
            vec![json!({"load_factor": g, "limit": 20.0, "margin": margin, "pass": margin >= 0.0})],
        ));
        out.notes.push(supp::OCCUPANT_NOTE.into());
    }
    out.done()
}

/// The `name` shown in messages about a pasted or chosen file.
fn file_label(f: &Form, key: &str, fallback: &str) -> String {
    f.text(key)
        .map_or_else(|| fallback.to_string(), |n| format!("'{n}'"))
}

fn run_spectrum(f: &Form) -> Result<Value, Stop> {
    f.only(&[
        "landings",
        "kind",
        "vv-fps",
        "sigma-fps",
        "type",
        "vpa-kn",
        "taxi-runs",
        "catapults",
        "arrestments",
        "touch-and-go",
        "gag-cycles",
        "transport",
        "life-hours",
        "exceedance",
        "exceedance-name",
        "sequence-csv",
        "flight-hours",
        "seed",
        "vh-fraction",
    ])?;
    let flared = match f.text("kind").as_deref() {
        None | Some("non-flared") => false,
        Some("flared") => true,
        Some(_) => return Err(bad("kind", "--kind needs flared or non-flared")),
    };
    let count = |k: &str| -> Result<f64, Stop> { Ok(f.num(k)?.unwrap_or(0.0)) };
    let inp = fatigue::SpectrumInput {
        usage: fatigue::Usage {
            landings: count("landings")?,
            flared,
            vv_fps: f.num("vv-fps")?,
            sigma_fps: f.num("sigma-fps")?,
            taxi_runs: count("taxi-runs")?,
            catapults: count("catapults")?,
            arrestments: count("arrestments")?,
            touch_and_go: count("touch-and-go")?,
            ground_air_ground: count("gag-cycles")?,
            large_transport: f.switch("transport"),
        },
        landing_type: landing_type(f)?,
        vpa_kn: f.num("vpa-kn")?,
        exceedance: f
            .text("exceedance")
            .map(|t| (file_label(f, "exceedance-name", "the exceedance table"), t)),
        life_hours: f.num("life-hours")?,
        sequence: f.switch("sequence-csv"),
        flight_hours: f.num("flight-hours")?,
        seed: f.num("seed")?,
        vh_fraction: f.num("vh-fraction")?,
    };
    let r = fatigue::spectrum(&inp).map_err(|e| match e {
        fatigue::SpectrumError::Input(m) | fatigue::SpectrumError::Usage(m) => f.flagged(m),
        fatigue::SpectrumError::Data(m) => bad("exceedance", m),
    })?;
    let mut out = Out::default();
    out.summary.push(
        "Usage spectrum per service life; analysis runs 4 lives, test 2 lives (3.3.2).".into(),
    );
    out.tables.push(table(
        "rows",
        "Events per service life",
        &[
            ("clause", "Clause", "text"),
            ("event", "Event", "text"),
            ("level", "Level", "text"),
            ("cycles", "Cycles / life", "f2"),
            ("analysis", "× 4 (analysis)", "f2"),
            ("test", "× 2 (test)", "f2"),
            ("note", "Note", "note"),
        ],
        r.rows
            .iter()
            .map(|x| {
                let (a, t) = fatigue::scatter_lives(x.cycles);
                json!({"clause": x.clause, "event": x.event, "level": x.level, "cycles": x.cycles,
                    "analysis": a, "test": t, "note": x.note})
            })
            .collect(),
    ));
    if let Some(hours) = r.life_hours {
        out.tables.push(table(
            "bands",
            &format!("3.5 maneuver spectrum, {hours} flight hours per life"),
            &[
                ("lower", "nz from", "f2"),
                ("upper", "nz to (load level)", "f2"),
                ("occurrences", "Occurrences / life", "f2"),
            ],
            r.bands
                .iter()
                .map(|b| json!({"lower": b.lower, "upper": b.upper, "occurrences": b.occurrences}))
                .collect(),
        ));
        out.notes
            .push("3.5: bands are loaded at the UPPER edge, an ALDER choice.".into());
    } else {
        out.skipped.push(
            "3.5 maneuver spectrum needs an exceedance table and --life-hours; not computed."
                .into(),
        );
    }
    if let Some((ok, msg)) = &r.gust {
        out.tables.push(table(
            "gust",
            "3.6 gust usage",
            &[("check", "Check", "text"), ("pass", "Result", "pass")],
            vec![json!({"check": msg, "pass": ok})],
        ));
    } else {
        out.skipped
            .push("3.6 gust usage check needs --vh-fraction; not checked.".into());
    }
    out.notes.extend(r.notes.iter().cloned());
    out.download(
        "Download JSON",
        "spectrum.json",
        "application/json",
        fatigue::spectrum_json(&r),
    );
    if let Some(q) = &r.sequence {
        out.notes.push(format!("{} flights dealt at random with seed {}; the dealing is an ALDER choice (3.3.1 asks for random order consistent with flight-by-flight operation).", q.flights, q.seed));
        out.download(
            "Download flight sequence CSV",
            "flight_sequence.csv",
            "text/csv",
            q.csv.clone(),
        );
    }
    out.done()
}

fn run_flutter(f: &Form) -> Result<Value, Stop> {
    f.only(&[
        "envelope",
        "envelope-name",
        "aeroacoustic-pa",
        "vibro-hours",
    ])?;
    let text = f.text("envelope").ok_or_else(|| {
        bad(
            "envelope",
            "Choose or paste an envelope CSV (label, altitude_m, mach).",
        )
    })?;
    let rows = flutter::parse_points(&text)
        .and_then(|p| flutter::envelope(&p))
        .map_err(|e| {
            bad(
                "envelope",
                format!(
                    "{}: {e}",
                    file_label(f, "envelope-name", "the envelope table")
                ),
            )
        })?;
    let mut out = Out::default();
    let failed = rows.iter().filter(|r| r.pass == Some(false)).count();
    out.summary.push(format!(
        "Required flutter boundary: 15 % equivalent-airspeed margin, damping g ≥ 0.03. {} of {} points fail.",
        failed,
        rows.len()
    ));
    out.tables.push(table(
        "envelope",
        "3.1.1 required flutter boundary",
        &[
            ("label", "Point", "text"),
            ("vl_eas_mps", "VL Ve m/s", "f1"),
            ("req_eas_const_mach_mps", "Req. Ve at const. M", "f1"),
            ("req_mach_const_alt", "Req. M at const. alt.", "f3"),
            ("req_eas_const_alt_mps", "Req. Ve at const. alt.", "f1"),
            ("margin_const_mach", "Margin at M", "pct"),
            ("margin_const_alt", "Margin at alt.", "pct"),
            ("damping", "Damping", "text"),
            ("pass", "Result", "pass"),
        ],
        rows.iter()
            .map(|r| {
                json!({"label": r.label, "vl_eas_mps": r.vl_eas_mps,
                    "req_eas_const_mach_mps": r.req_eas_const_mach_mps,
                    "req_mach_const_alt": r.req_mach_const_alt,
                    "req_eas_const_alt_mps": r.req_eas_const_alt_mps,
                    "margin_const_mach": r.margin_const_mach, "margin_const_alt": r.margin_const_alt,
                    "damping": r.damping_ok.map(|ok| if ok { "ok" } else { "LOW" }),
                    "pass": r.pass.map_or(json!("no flutter data"), |p| json!(p))})
            })
            .collect(),
    ));
    match (f.num("aeroacoustic-pa")?, f.num("vibro-hours")?) {
        (Some(p), Some(h)) => {
            let (dp, eh) = flutter::vibroacoustic(p, h);
            out.tables.push(table(
                "vibro",
                "3.1.2.2 vibroacoustic factors",
                &[
                    ("design_pressure_pa", "Design pressure Pa (× 1.5)", "f1"),
                    ("exposure_hours", "Exposure to demonstrate h (× 2)", "f1"),
                ],
                vec![json!({"design_pressure_pa": dp, "exposure_hours": eh})],
            ));
        }
        _ => out.skipped.push(
            "3.1.2.2 vibroacoustic factors need --aeroacoustic-pa and --vibro-hours; not computed."
                .into(),
        ),
    }
    out.notes.push(flutter::NOTE.into());
    out.done()
}

fn run_balance(f: &Form) -> Result<Value, Stop> {
    f.only(&["mass-kg", "mode-hz"])?;
    let m = f
        .num("mass-kg")?
        .ok_or_else(|| bad("mass-kg", "--mass-kg needs the balance-weight mass in kg"))?;
    let hz = f.num("mode-hz")?;
    let b = flutter::balance_weight(m, hz).map_err(|e| bad("mass-kg", e))?;
    let row = |d: &str, limit: f64, rep: f64, g: &str| {
        json!({"direction": d, "factors": g, "limit_n": limit, "repeated_n": rep,
            "cycles": b.repeated_cycles, "clause": "3.2.1.1.1.3"})
    };
    let mut out = Out::default();
    out.tables.push(table(
        "loads",
        "Balance-weight attachment design loads",
        &[
            ("direction", "Direction", "text"),
            ("factors", "Limit / repeated", "text"),
            ("limit_n", "Limit N", "f0"),
            ("repeated_n", "Repeated N", "f0"),
            ("cycles", "Cycles", "f0"),
            ("clause", "Clause", "text"),
        ],
        vec![
            row(
                "normal to the control surface plane",
                b.normal_limit_n,
                b.normal_repeated_n,
                "100 g / 60 g",
            ),
            row(
                "the other two directions",
                b.inplane_limit_n,
                b.inplane_repeated_n,
                "50 g / 30 g",
            ),
        ],
    ));
    match b.min_weight_hz {
        Some(h) => out.tables.push(table(
            "frequency",
            "Attachment frequency",
            &[
                ("min_hz", "Minimum natural frequency Hz", "f1"),
                ("rule", "Rule", "text"),
                ("clause", "Clause", "text"),
            ],
            vec![json!({"min_hz": h, "rule": "twice the flutter mode", "clause": "3.2.1.1.1.2"})],
        )),
        None => out.skipped.push(
            "3.2.1.1.1.2 minimum balance-weight frequency needs --mode-hz; not computed.".into(),
        ),
    }
    out.done()
}

fn run_check(f: &Form) -> Result<Value, Stop> {
    f.only(&[
        "vl",
        "vflutter",
        "g",
        "gain-db",
        "phase-deg",
        "surface",
        "freeplay-deg",
        "service-life",
        "analysis-life",
        "test-life",
    ])?;
    let surface = f
        .text("surface")
        .map(|v| {
            check::Freeplay::parse(&v)
                .ok_or_else(|| bad("surface", "--surface needs a surface kind, see usage"))
        })
        .transpose()?;
    let inp = check::CheckInput {
        vl: f.num("vl")?,
        vflutter: f.num("vflutter")?,
        g: f.num("g")?,
        gain_db: f.num("gain-db")?,
        phase_deg: f.num("phase-deg")?,
        surface,
        freeplay_deg: f.num("freeplay-deg")?,
        service_life: f.num("service-life")?,
        analysis_life: f.num("analysis-life")?,
        test_life: f.num("test-life")?,
    };
    let checks = check::run(&inp).map_err(|e| f.flagged(e))?;
    let mut out = Out::default();
    let failed = checks.iter().filter(|c| !c.pass).count();
    out.summary
        .push(format!("{failed} of {} checks fail.", checks.len()));
    out.tables.push(table(
        "checks",
        "Record checks",
        &[
            ("pass", "Result", "pass"),
            ("item", "Item", "text"),
            ("value", "Value", "text"),
            ("limit", "Limit", "text"),
            ("clause", "Clause", "text"),
        ],
        checks
            .iter()
            .map(|c| {
                json!({"pass": c.pass, "item": c.item, "value": c.value, "limit": c.limit,
                    "clause": c.clause})
            })
            .collect(),
    ));
    if inp.vl.is_none() {
        out.skipped
            .push("3.1.1a airspeed margin needs --vl and --vflutter; not checked.".into());
    }
    if inp.g.is_none() {
        out.skipped
            .push("3.1.1b damping needs --g; not checked.".into());
    }
    if inp.gain_db.is_none() {
        out.skipped.push(
            "3.1.1.1 gain and phase margins need --gain-db and --phase-deg; not checked.".into(),
        );
    }
    if inp.surface.is_none() {
        out.skipped
            .push("3.2.1.1.4 freeplay needs --surface and --freeplay-deg; not checked.".into());
    }
    if inp.service_life.is_none() {
        out.skipped.push("MIL-A-8866C 3.3.2 fatigue lives need --service-life, --analysis-life and --test-life; not checked.".into());
    }
    out.notes.push(check::NOTE.into());
    out.done()
}

fn run_jssg(f: &Form) -> Result<Value, Stop> {
    f.only(&["program", "program-name"])?;
    let text = f
        .text("program")
        .ok_or_else(|| bad("program", "Choose or paste a program file (TOML)."))?;
    let spec = jssg::parse(&text).map_err(|e| bad("program", e))?;
    let r = jssg::compute(&spec);
    let mut out = Out {
        warnings: r.issues.clone(),
        notes: r.assumptions.clone(),
        ..Out::default()
    };
    out.summary.push(if r.program.is_empty() {
        "JSSG-2006 program record.".to_string()
    } else {
        format!("JSSG-2006 program record: {}.", r.program)
    });
    out.tables.push(table(
        "entries",
        "Program record",
        &[
            ("clause", "Clause", "text"),
            ("item", "Item", "text"),
            ("value", "Value", "text"),
            ("source", "Source", "text"),
        ],
        r.entries
            .iter()
            .map(|e| {
                json!({"clause": e.clause, "item": e.item, "value": e.value, "source": e.source})
            })
            .collect(),
    ));
    if !r.unfilled.is_empty() {
        out.tables.push(table(
            "unfilled",
            "Unfilled blanks (left to the program specification)",
            &[("blank", "Clause and blank", "text")],
            r.unfilled.iter().map(|u| json!({"blank": u})).collect(),
        ));
    }
    if !r.landing_points.is_empty() {
        out.tables.push(table(
            "landing",
            "3.2.10.3 landing attitudes",
            &[
                ("label", "Attitude", "text"),
                ("roll_deg", "Roll deg", "f2"),
                ("yaw_deg", "Yaw deg", "f2"),
                ("pitch_deg", "Pitch deg", "f2"),
                ("sink_mps", "Sink m/s", "f2"),
                ("sink_kind", "Sink", "text"),
            ],
            r.landing_points.iter().map(|p| json!(p)).collect(),
        ));
    }
    let record = serde_json::to_string_pretty(&r).map_err(|e| Stop::Input(None, e.to_string()))?;
    out.download("Download JSON", "jssg.json", "application/json", record);
    out.done()
}

// ---- MIL-A-8861B(AS) vertical translation ----

fn run_translate((c, warnings): &Project, f: &Form) -> Result<Value, Stop> {
    f.only(&[
        "mil-class",
        "mil-basic-kg",
        "dlc-dcl",
        "dlc-dcl-down",
        "dlc-x-m",
        "tvc-n",
        "tvc-down-n",
        "tvc-x-m",
        "ramp-s",
    ])?;
    let class = f
        .text("mil-class")
        .and_then(|v| MilClass::parse(&v))
        .ok_or_else(|| {
            bad(
                "mil-class",
                "--mil-class needs one of VF, VA, VT, VO, VU, VS, VW, VR, VP",
            )
        })?;
    let basic_kg = match f.num("mil-basic-kg")? {
        Some(v) if v <= 0.0 => {
            return Err(bad(
                "mil-basic-kg",
                "--mil-basic-kg needs a positive number (kg)",
            ))
        }
        v => v,
    };
    let ctl = translate::Controls {
        dlc_dcl_up: f.num("dlc-dcl")?,
        dlc_dcl_down: f.num("dlc-dcl-down")?,
        dlc_x_m: f.num("dlc-x-m")?,
        tvc_up_n: f.num("tvc-n")?,
        tvc_down_n: f.num("tvc-down-n")?,
        tvc_x_m: f.num("tvc-x-m")?,
        ramp_s: f.num("ramp-s")?.unwrap_or(translate::T_APPLY_MAX_S),
    };
    let r = translate::compute_mil(c, &ctl, class, basic_kg).map_err(|issues| {
        match issues.iter().find(|i| i.path == "controls") {
            Some(i) => bad(control_box(&ctl), format!("{}. {}", i.message, i.action)),
            None => Stop::Invalid(issues),
        }
    })?;
    let mut out = Out {
        warnings: warnings.clone(),
        notes: r.assumptions.clone(),
        ..Out::default()
    };
    out.summary.push(
        "MIL-A-8861B(AS) 3.2.2.2 vertical translation manoeuvre (ESTIMATE: heave only, pitch held by the tail, ramp control)."
            .into(),
    );
    out.tables.push(table(
        "translation",
        "3.2.2.2 vertical translation (ESTIMATE)",
        &[
            ("condition", "Condition", "text"),
            ("speed", "Speed", "text"),
            ("v_eas_ms", "V m/s", "f1"),
            ("control", "Control", "text"),
            ("dlc_force_n", "DLC", "kn"),
            ("tvc_force_n", "TVC", "kn"),
            ("tail_load_n", "Tail", "kn"),
            ("moment_nm", "Moment N·m", "f0"),
            ("dn_instant", "Δn instant", "f3"),
            ("dn_ramp", "Δn ramp", "f3"),
            ("n_peak", "n peak", "f2"),
            ("n_design", "n design", "f2"),
            ("clause", "Clause", "text"),
            ("note", "Note", "note"),
        ],
        r.cases
            .iter()
            .map(|k| {
                let mut note = Vec::new();
                if k.capped {
                    note.push("capped at design n");
                }
                if k.beyond_lift {
                    note.push("lift beyond K CNmax");
                }
                json!({"condition": k.condition, "speed": k.speed, "v_eas_ms": k.v_eas_ms,
                    "control": k.control, "dlc_force_n": k.dlc_force_n,
                    "tvc_force_n": k.tvc_force_n, "tail_load_n": k.tail_load_n,
                    "moment_nm": k.moment_nm, "dn_instant": k.dn_instant, "dn_ramp": k.dn_ramp,
                    "n_peak": k.n_peak, "n_design": k.n_design, "clause": "3.2.2.2",
                    "note": note.join(", ")})
            })
            .collect(),
    ));
    out.issues(&r.issues);
    out.done()
}

/// The box to fix when the controls of `mil-translate` are refused.
fn control_box(c: &translate::Controls) -> &'static str {
    let wrong = |v: Option<f64>, sign: f64| v.is_some_and(|x| x * sign <= 0.0);
    let dlc = c.dlc_dcl_up.is_some() || c.dlc_dcl_down.is_some();
    let tvc = c.tvc_up_n.is_some() || c.tvc_down_n.is_some();
    if wrong(c.dlc_dcl_up, 1.0) {
        "dlc-dcl"
    } else if wrong(c.tvc_up_n, 1.0) {
        "tvc-n"
    } else if wrong(c.dlc_dcl_down, -1.0) {
        "dlc-dcl-down"
    } else if wrong(c.tvc_down_n, -1.0) {
        "tvc-down-n"
    } else if dlc && c.dlc_x_m.is_none() {
        "dlc-x-m"
    } else if tvc && c.tvc_x_m.is_none() {
        "tvc-x-m"
    } else if !(c.ramp_s > 0.0 && c.ramp_s <= translate::T_APPLY_MAX_S) {
        "ramp-s"
    } else {
        "dlc-dcl"
    }
}

// ---- MIL-A-8866C(AS) crack growth ----

/// Spectrum rows times lifetimes above which the screen does not start: the command line can be stopped, a browser
/// page doing this cannot.
const CRACK_WORK: u64 = 50_000_000;

/// A file the command cannot run without.
fn required(f: &Form, key: &str, msg: &str) -> Result<String, Stop> {
    f.text(key).ok_or_else(|| bad(key, msg))
}

/// The error of reading file `key`, under its box and with its name.
fn in_file<'a>(f: &'a Form, key: &'a str, what: &'a str) -> impl Fn(String) -> Stop + 'a {
    move |e| {
        let name = file_label(f, &format!("{key}-name"), what);
        bad(key, format!("{name}: {e}"))
    }
}

fn warning(message: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: String::new(),
        message: message.into(),
        action: String::new(),
    }
}

/// A PASS or FAIL cell, or the word for neither.
fn verdict(word: &str) -> Value {
    match word {
        "PASS" => json!(true),
        "FAIL" => json!(false),
        w => json!(w),
    }
}

/// A row of a quantity table; `kind` is how the screen formats its value.
fn quantity(q: &str, v: Option<f64>, kind: &str, unit: &str, clause: &str) -> Value {
    json!({"quantity": q, "value": v, "kind": kind, "unit": unit, "clause": clause})
}

const QUANTITY_COLUMNS: [(&str, &str, &str); 4] = [
    ("quantity", "Quantity", "text"),
    ("value", "Value", "row"),
    ("unit", "Unit", "text"),
    ("clause", "Clause", "text"),
];

fn run_crack(f: &Form) -> Result<Value, Stop> {
    f.only(&[
        "case",
        "case-name",
        "spectrum",
        "spectrum-name",
        "sequence",
        "sequence-name",
        "max-lifetimes",
        "stress-per-g-mpa",
        "stress-per-g-ksi",
        "ground-stress-mpa",
        "ground-stress-ksi",
    ])?;
    let case_text = required(f, "case", "Choose or paste a crack case file (TOML).")?;
    let (spectrum, sequence) = (f.text("spectrum"), f.text("sequence"));
    // MPa, from whichever of the two boxes is filled.
    let stress = |mpa: &str, ksi: &str| -> Result<Option<f64>, Stop> {
        match (f.num(mpa)?, f.num(ksi)?) {
            (Some(_), Some(_)) => Err(bad(ksi, format!("Give --{mpa} or --{ksi}, not both."))),
            (m, k) => Ok(m.or(k.map(|v| v * crack::KSI))),
        }
    };
    let per_g = stress("stress-per-g-mpa", "stress-per-g-ksi")?;
    let ground_mpa = stress("ground-stress-mpa", "ground-stress-ksi")?;
    if !crack::loading_ok(spectrum.is_some(), sequence.is_some(), per_g, ground_mpa) {
        return Err(match (&spectrum, &sequence) {
            (Some(_), Some(_)) => bad(
                "sequence",
                "Give a stress spectrum or a maneuver sequence, not both.",
            ),
            (Some(_), None) => {
                let k = [
                    "stress-per-g-mpa",
                    "stress-per-g-ksi",
                    "ground-stress-mpa",
                    "ground-stress-ksi",
                ]
                .into_iter()
                .find(|k| f.text(k).is_some())
                .unwrap_or("spectrum");
                bad(
                    k,
                    "Stress per g and ground stress go with a maneuver sequence, not with a spectrum.",
                )
            }
            (None, Some(_)) => bad("stress-per-g-mpa", crack::LOADING_NEEDS),
            (None, None) => bad("spectrum", crack::LOADING_NEEDS),
        });
    }
    let max_lives = match f.text("max-lifetimes") {
        None => crack::DEFAULT_MAX_LIFETIMES,
        Some(v) => v
            .parse()
            .ok()
            .filter(|n| (1..=crack::MAX_LIFETIMES_LIMIT).contains(n))
            .ok_or_else(|| {
                bad(
                    "max-lifetimes",
                    "--max-lifetimes needs a whole number from 1 to 10000",
                )
            })?,
    };
    let case = crack::parse_case(&case_text).map_err(in_file(f, "case", "the case file"))?;
    let blocks = match (&spectrum, &sequence) {
        (Some(t), _) => crack::parse_spectrum(t).map_err(in_file(f, "spectrum", "the spectrum"))?,
        (None, t) => crack::sequence_spectrum(
            t.as_deref().unwrap_or_default(),
            per_g.unwrap_or(0.0),
            ground_mpa,
        )
        .map_err(in_file(f, "sequence", "the sequence"))?,
    };
    if (blocks.len() as u64).saturating_mul(u64::from(max_lives)) > CRACK_WORK {
        return Err(bad(
            "max-lifetimes",
            format!(
                "{} stress rows times {max_lives} lifetimes is too long a run for this screen. Ask for fewer lifetimes, or run this case on the command line.",
                blocks.len()
            ),
        ));
    }
    let o = crack::analyse(&case, &blocks, max_lives).map_err(|e| bad("case", e))?;

    let mut out = Out::default();
    out.summary.push(
        "MIL-A-8866C(AS) 3.4 damage tolerance, metals: linear elastic crack growth (ESTIMATE from your data)."
            .into(),
    );
    out.summary
        .push(format!("Result: {}.", if o.pass { "PASS" } else { "FAIL" }));
    out.summary.push(format!(
        "Life: {}; {:.0} cycles run.",
        o.life_text(),
        o.cycles
    ));
    out.summary
        .push(format!("Onset of rapid propagation: {}.", o.mode));
    out.tables.push(table(
        "criteria",
        "3.4.2.1 criteria",
        &[
            ("clause", "Clause", "text"),
            ("check", "Check", "text"),
            ("pass", "Result", "pass"),
        ],
        [
            (
                "flaw does not reach critical size within one lifetime",
                o.growth_ok,
            ),
            (
                "flaw at failure not smaller than 0.25 in surface length (ALDER's reading)",
                o.length_ok,
            ),
        ]
        .into_iter()
        .map(|(check, ok)| {
            json!({"clause": "3.4.2.1", "check": check, "pass": verdict(o.criterion(ok))})
        })
        .collect(),
    ));
    let row =
        |q: &str, v: Option<f64>, kind: &str, unit: &str| quantity(q, v, kind, unit, "3.4.2.1");
    let mm = |a: f64| a * 1e3;
    let inch = |a: f64| a / crack::IN;
    let surface0 = case.surface_length_m(case.a0_m);
    out.tables.push(table(
        "sizes",
        &format!("Flaw sizes: {}", case.kind_text()),
        &QUANTITY_COLUMNS,
        vec![
            row("initial flaw a", Some(mm(case.a0_m)), "f3", "mm"),
            row("initial flaw a", Some(inch(case.a0_m)), "f4", "in"),
            row("initial surface length", Some(mm(surface0)), "f3", "mm"),
            row("initial surface length", Some(inch(surface0)), "f4", "in"),
            row(
                "critical a at the residual strength stress",
                o.critical_a_m.map(mm),
                "f3",
                "mm",
            ),
            row(
                "critical a at the residual strength stress",
                o.critical_a_m.map(inch),
                "f4",
                "in",
            ),
            row(
                "critical surface length",
                o.critical_length_m.map(mm),
                "f3",
                "mm",
            ),
            row(
                "critical surface length",
                o.critical_length_m.map(inch),
                "f4",
                "in",
            ),
            row("thickness", case.thickness_m.map(mm), "f3", "mm"),
            row(
                "residual strength stress",
                Some(case.residual_mpa),
                "f1",
                "MPa",
            ),
            row(
                "residual strength stress",
                Some(case.residual_mpa / crack::KSI),
                "f2",
                "ksi",
            ),
            row(
                "one lifetime",
                Some(o.cycles_per_lifetime),
                "f0",
                "cycles of the spectrum",
            ),
            row("life run", Some(o.lifetimes), "f3", "lifetimes"),
            row("cycles run", Some(o.cycles), "f0", "cycles"),
        ],
    ));
    if o.critical_a_m.is_none() {
        out.notes
            .push("No critical size at the residual strength stress up to the thickness.".into());
    }
    out.tables.push(table(
        "history",
        "Size against life",
        &[
            ("lifetimes", "Lifetimes", "f3"),
            ("a_mm", "a mm", "f3"),
            ("surface_length_mm", "Surface length mm", "f3"),
            ("kmax_residual", "K at residual stress, MPa·√m", "f2"),
        ],
        o.summary_points()
            .iter()
            .map(|p| {
                json!({"lifetimes": p.lifetimes, "a_mm": p.a_m * 1e3,
                    "surface_length_mm": p.surface_length_m * 1e3, "kmax_residual": p.kmax_residual})
            })
            .collect(),
    ));
    out.tables.push(table(
        "data",
        "Data used (3.4.2.1)",
        &[("item", "Data", "text")],
        case.data.iter().map(|d| json!({"item": d})).collect(),
    ));
    out.download(
        "Download inspection data CSV (size against life)",
        "crack_history.csv",
        "text/csv",
        crack::history_csv(&o),
    );
    out.warnings.extend(o.warnings.iter().map(warning));
    if sequence.is_some() {
        out.notes.push(crack::SEQUENCE_NOTE.into());
        if ground_mpa.is_none() {
            out.warnings.push(warning(crack::NO_GROUND_WARNING));
        }
    }
    out.notes.push(crack::METHOD_NOTE.into());
    out.done()
}

// ---- MIL-A-8870C(AS) vibration, divergence and stores ----

fn run_exposure(f: &Form) -> Result<Value, Stop> {
    f.only(&["flight-hours", "catapults", "jbd", "condition"])?;
    const NEEDS: &str = "mil-exposure needs --flight-hours and --catapults (0 if not shipboard)";
    let count = |k: &str| -> Result<Option<u32>, Stop> {
        f.text(k)
            .map(|v| {
                v.parse()
                    .map_err(|_| bad(k, format!("--{k} needs a number, not '{v}'")))
            })
            .transpose()
    };
    let flight_hours = f
        .num("flight-hours")?
        .ok_or_else(|| bad("flight-hours", NEEDS))?;
    let service = vibro::Service {
        flight_hours,
        catapult_launches: count("catapults")?.ok_or_else(|| bad("catapults", NEEDS))?,
        jbd_exposures: count("jbd")?,
    };
    // One `name=hours` per line, as one --condition each.
    let flight = f
        .text("condition")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            let tidy = l
                .rsplit_once('=')
                .map(|(n, h)| format!("{}={}", n.trim(), h.trim()));
            vibro::parse_condition(tidy.as_deref().unwrap_or(l))
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| bad("condition", e))?;
    let e = vibro::exposure(service, &flight).map_err(|e| {
        let k = if e.starts_with("condition") {
            "condition"
        } else {
            "flight-hours"
        };
        bad(k, e)
    })?;
    let mut out = Out::default();
    out.summary.push("MIL-A-8870C(AS) 3.1.2.1 vibroacoustic exposure time (Navy version); 3.1.2.2b scatter factor 2 for demonstration.".into());
    out.tables.push(table(
        "exposure",
        "3.1.2.1 exposure times",
        &[
            ("condition", "Condition", "text"),
            ("clause", "Clause", "text"),
            ("hours", "Service h", "f2"),
            ("demonstrate", "Demonstrate h", "f2"),
            ("basis", "Basis", "text"),
        ],
        e.iter()
            .map(|x| {
                json!({"condition": x.name, "clause": x.clause, "hours": x.hours,
                    "demonstrate": x.demonstration_hours(), "basis": x.basis})
            })
            .collect(),
    ));
    if flight.is_empty() {
        out.warnings.push(warning(vibro::NO_FLIGHT_WARNING));
    }
    out.warnings
        .extend(vibro::flight_time_warning(service, &e).map(warning));
    out.notes.push(vibro::EXPOSURE_NOTE.into());
    out.done()
}

fn run_sonic(f: &Form) -> Result<Value, Stop> {
    f.only(&["panel", "panel-name"])?;
    let text = required(f, "panel", "Choose or paste a panel file (TOML).")?;
    let fix = in_file(f, "panel", "the panel file");
    let input = vibro::parse_sonic(&text).map_err(&fix)?;
    let r = vibro::sonic(&input).map_err(&fix)?;
    let result = match r.pass() {
        Some(true) => "PASS (ESTIMATE)",
        Some(false) => "FAIL (ESTIMATE)",
        None => "INCOMPLETE",
    };
    let mut out = Out::default();
    out.summary.push(format!(
        "ESTIMATE: sonic fatigue of panel '{}' {}",
        input.panel.name,
        vibro::SONIC_METHOD
    ));
    out.summary.push(format!(
        "fn = {} Hz, damping ratio = {:.4}, pressure factor {} (3.1.2.2a), scatter factor {} on exposure (3.1.2.2b).",
        input.panel.natural_frequency_hz,
        r.damping_ratio,
        vibro::PRESSURE_FACTOR,
        vibro::SCATTER_FACTOR
    ));
    out.summary.push(format!("Result: {result}."));
    out.tables.push(table(
        "damage",
        "Miner damage with the scatter factor",
        &[
            ("clause", "Clause", "text"),
            ("damage", "Damage (scatter factor 2)", "sci"),
            ("limit", "Limit", "f0"),
            ("pass", "Result", "pass"),
        ],
        vec![
            json!({"clause": "3.1.2.2b", "damage": r.damage_with_scatter, "limit": 1.0,
            "pass": r.pass().map_or(json!("INCOMPLETE"), |p| json!(p))}),
        ],
    ));
    out.tables.push(table(
        "conditions",
        "3.1.2.1 conditions",
        &[
            ("condition", "Condition", "text"),
            ("clause", "Clause", "text"),
            ("hours", "Service h", "f2"),
            ("psd", "PSD Pa²/Hz", "sci"),
            ("stress_rms_mpa", "RMS stress MPa", "f3"),
            ("cycles", "Cycles", "sci"),
            ("damage", "Damage (1 life)", "sci"),
            ("note", "Note", "note"),
        ],
        r.conditions
            .iter()
            .map(|c| {
                json!({"condition": c.name, "clause": c.clause, "hours": c.hours,
                "psd": c.psd_pa2_hz, "stress_rms_mpa": c.stress_rms_mpa, "cycles": c.cycles,
                "damage": c.damage_one_life,
                "note": if c.few_samples_margin {
                    "+3.5 dB, 4.2.2.6d: fewer than 3 samples"
                } else {
                    ""
                }})
            })
            .collect(),
    ));
    if !r.missing.is_empty() {
        out.tables.push(table(
            "missing",
            "Not assessed",
            &[("item", "NOT ASSESSED", "text")],
            r.missing.iter().map(|m| json!({"item": m})).collect(),
        ));
    }
    out.warnings.extend(r.warnings.iter().map(warning));
    out.notes.push(vibro::SONIC_NOTE.into());
    out.done()
}

fn run_divergence(f: &Form) -> Result<Value, Stop> {
    f.only(&["wing", "wing-name"])?;
    let text = required(f, "wing", "Choose or paste a wing file (TOML).")?;
    let fix = in_file(f, "wing", "the wing file");
    let input = divergence::parse(&text).map_err(&fix)?;
    let r = divergence::divergence(&input).map_err(&fix)?;
    let mut out = Out::default();
    out.summary.push(format!(
        "ESTIMATE: torsional divergence of '{}' by strip theory (MIL-A-8870C(AS) 3.1.1a and 4.2.1.2, Navy version; method is ALDER's choice).",
        input.name
    ));
    if r.q_pa.is_none() {
        out.summary.push(
            "No torsional divergence: the aerodynamic centre is nowhere ahead of the elastic axis."
                .into(),
        );
    }
    out.summary.push(format!(
        "Result: {} (ESTIMATE).",
        if r.pass { "PASS" } else { "FAIL" }
    ));
    let row = |q: &str, v: Option<f64>, kind: &str, unit: &str| {
        quantity(q, v, kind, unit, "3.1.1a, 4.2.1.2")
    };
    let slope = input.limit_mach.map_or_else(
        || "lift-curve slope used".to_string(),
        |m| {
            format!(
                "lift-curve slope used (Prandtl-Glauert at Mach {:.3} = 1.15 ML)",
                1.15 * m
            )
        },
    );
    out.tables.push(table(
        "divergence",
        "Torsional divergence",
        &QUANTITY_COLUMNS,
        vec![
            row(&slope, Some(r.lift_slope_used), "f3", "/rad"),
            row("divergence dynamic pressure", r.q_pa, "f0", "Pa"),
            row("divergence equivalent airspeed", r.eas_mps, "f1", "m/s"),
            row(
                "limit speed VL",
                Some(input.limit_speed_eas_mps),
                "f1",
                "m/s",
            ),
            row("required (1.15 VL)", Some(r.required_eas_mps), "f1", "m/s"),
            row("margin over VL", r.margin.map(|m| 100.0 * m), "f1", "%"),
        ],
    ));
    out.tables.push(table(
        "result",
        "Check against 1.15 VL",
        &[
            ("clause", "Clause", "text"),
            ("check", "Check", "text"),
            ("pass", "Result", "pass"),
        ],
        vec![json!({"clause": "3.1.1a", "check": "no divergence below 1.15 VL", "pass": r.pass})],
    ));
    out.notes.push(divergence::NOTE.into());
    out.notes.push(flutter::OUTSIDE.into());
    out.done()
}

/// Rows of the store configuration table; the download has all of them.
const STORE_ROWS: usize = 500;

fn run_stores(f: &Form) -> Result<Value, Stop> {
    f.only(&["stores", "stores-name", "results", "results-name", "max"])?;
    let text = required(f, "stores", "Choose or paste a stores file (TOML).")?;
    let limit = match f.text("max") {
        None => stores::DEFAULT_LIMIT,
        Some(v) => {
            let n: usize = v
                .parse()
                .map_err(|_| bad("max", format!("--max needs a number, not '{v}'")))?;
            if n == 0 || n > stores::HARD_LIMIT {
                return Err(bad(
                    "max",
                    format!("--max must be 1 to {}", stores::HARD_LIMIT),
                ));
            }
            n
        }
    };
    let fix = in_file(f, "stores", "the stores file");
    let input = stores::parse(&text).map_err(&fix)?;
    let e = stores::enumerate(&input, limit).map_err(|e| {
        if e.contains("--max") {
            bad("max", e)
        } else {
            fix(e)
        }
    })?;
    let fix_results = in_file(f, "results", "the results file");
    let results = match f.text("results") {
        Some(t) => stores::parse_results(&t).map_err(&fix_results)?,
        None => Default::default(),
    };
    let v = input.limit_speed_with_stores_eas_mps;
    let status = stores::check(&e.configurations, &results, v).map_err(&fix_results)?;
    let count = |s: stores::Status| status.iter().filter(|x| **x == s).count();

    let mut out = Out::default();
    out.summary.push(format!(
        "MIL-A-8870C(AS) 3.2.1.2 store carriage configurations (Navy version): VL with stores {v:.1} m/s EAS, required flutter speed {:.1} m/s (15 %), damping g >= {}.",
        (1.0 + stores::MARGIN) * v,
        stores::MIN_DAMPING
    ));
    out.summary.push(format!(
        "{} configurations: {} pass, {} fail, {} incomplete (speed or damping missing), {} untested.",
        e.configurations.len(),
        count(stores::Status::Pass),
        count(stores::Status::Fail),
        count(stores::Status::Incomplete),
        count(stores::Status::Untested)
    ));
    let mut shown: Vec<_> = e.configurations.iter().zip(&status).collect();
    let mut title = "3.2.1.2 configurations".to_string();
    if shown.len() > STORE_ROWS {
        // Keep what has a result in view.
        shown.sort_by_key(|(_, s)| match s {
            stores::Status::Fail => 0,
            stores::Status::Incomplete => 1,
            stores::Status::Pass => 2,
            stores::Status::Untested => 3,
        });
        shown.truncate(STORE_ROWS);
        title = format!(
            "3.2.1.2 configurations: {STORE_ROWS} of {} shown, those with results first",
            e.configurations.len()
        );
    }
    out.tables.push(table(
        "configurations",
        &title,
        &[
            ("config_id", "Config id", "text"),
            ("status", "Result", "pass"),
            ("mass_kg", "Mass kg", "f1"),
            ("lateral_moment_kgm", "Lateral moment kg·m", "f1"),
            ("tags", "Tags", "text"),
            ("loading", "Loading", "note"),
        ],
        shown
            .iter()
            .map(|(c, s)| {
                json!({"config_id": c.id, "status": verdict(s.word()), "mass_kg": c.mass_kg,
                    "lateral_moment_kgm": c.lateral_moment_kgm, "tags": c.tags.join(" "),
                    "loading": c.description})
            })
            .collect(),
    ));
    if !e.not_covered.is_empty() {
        out.tables.push(table(
            "not-covered",
            "Not covered by this input",
            &[("item", "Item of 3.2.1.2", "text")],
            e.not_covered.iter().map(|m| json!({"item": m})).collect(),
        ));
    }
    if results.is_empty() {
        out.skipped.push(
            "3.2.1.2 check of your flutter speed and damping needs --results; every configuration is UNTESTED."
                .into(),
        );
    }
    out.download(
        "Download all configurations CSV",
        "stores_configurations.csv",
        "text/csv",
        stores::listing_csv(&e.configurations, &status),
    );
    out.notes.push(stores::NOTE.into());
    out.notes.push(flutter::OUTSIDE.into());
    out.done()
}
