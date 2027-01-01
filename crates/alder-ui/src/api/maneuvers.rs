//! Manoeuvre scopes of the Load cases screen (flaps, rolling, yaw, pitch, engine out, spin): the
//! same alder-core functions, defaults and checks as `alder flaps | roll | yaw | pitch | oei | spin`.

use super::{issues_json, query_get, table, Col};
use alder_core::contract::{validate, CertBasis, Contract, Issue, Severity};
use alder_core::milspec::{self, MilClass};
use alder_core::{flaps, rolling};
use serde_json::{json, Map, Value};
use std::path::Path;

pub const SCOPES: [&str; 6] = ["flaps", "roll", "yaw", "pitch", "oei", "spin"];

/// What one view shows.
#[derive(Default)]
struct View {
    tables: Vec<Value>,
    assumptions: Vec<String>,
    not_modelled: Vec<String>,
    issues: Vec<Issue>,
    /// Warnings of the contract check, which every command prints first.
    input_issues: Vec<Issue>,
}

/// Why a view shows no results.
enum Stop {
    /// An input is missing: what is needed.
    Needs(String),
    /// Bad input values, by field name.
    Fields(Map<String, Value>),
    /// The project cannot be computed.
    Failed(Vec<Issue>),
}

impl From<Vec<Issue>> for Stop {
    fn from(i: Vec<Issue>) -> Self {
        Stop::Failed(i)
    }
}

fn error(path: &str, message: impl Into<String>, action: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Error,
        path: path.into(),
        message: message.into(),
        action: action.into(),
    }
}

fn field(name: &str, problem: &str) -> Stop {
    let mut m = Map::new();
    m.insert(name.into(), json!(problem));
    Stop::Fields(m)
}

fn input(query: &str, key: &str) -> Option<String> {
    query_get(query, key).filter(|v| !v.is_empty())
}

fn class_of(query: &str, command: &str) -> Result<MilClass, Stop> {
    let Some(v) = input(query, "class") else {
        return Err(Stop::Needs(format!(
            "{command} needs --mil-class <VF|VT|VO|VU|VS|VP>"
        )));
    };
    MilClass::parse(&v)
        .ok_or_else(|| field("class", "Choose one of VF, VA, VT, VO, VU, VS, VW, VR, VP."))
}

fn basic_of(query: &str) -> Result<Option<f64>, Stop> {
    match input(query, "basic_kg") {
        None => Ok(None),
        Some(v) => match v.parse::<f64>() {
            Ok(x) if x > 0.0 && x.is_finite() => {
                crate::api::limits::range("--mil-basic-kg", &v)
                    .map_err(|why| field("basic_kg", &why))?;
                Ok(Some(x))
            }
            _ => Err(field("basic_kg", "Enter a positive number of kilograms.")),
        },
    }
}

/// The `--aileron eta0:eta1:deg` override: all three fields, or none.
fn aileron_of(query: &str) -> Result<Option<(f64, f64, f64)>, Stop> {
    let keys = ["eta0", "eta1", "delta"];
    let given: Vec<Option<String>> = keys.iter().map(|k| input(query, k)).collect();
    if given.iter().all(Option::is_none) {
        return Ok(None);
    }
    let mut errs = Map::new();
    let mut v = [0.0; 3];
    for (i, k) in keys.iter().enumerate() {
        match &given[i] {
            None => {
                errs.insert(
                    (*k).into(),
                    json!("Fill all three aileron fields, or none."),
                );
            }
            Some(s) => match s.parse::<f64>() {
                Ok(x) if x.is_finite() => v[i] = x,
                _ => {
                    errs.insert((*k).into(), json!("Enter a number, for example 0.6."));
                }
            },
        }
    }
    if errs.is_empty() {
        Ok(Some((v[0], v[1], v[2])))
    } else {
        Err(Stop::Fields(errs))
    }
}

/// A table of inputs or speeds: the screen does not label it "Limit loads".
fn not_loads(mut t: Value) -> Value {
    t["loads"] = json!(false);
    t
}

/// JSON for one manoeuvre scope. `scope` is one of [`SCOPES`].
pub fn run(c: &Contract, path: &Path, scope: &str, query: &str) -> Value {
    let mut out = match view(c, path, scope, query) {
        Ok(v) => {
            let empty = v
                .tables
                .iter()
                .all(|t| t["rows"].as_array().is_none_or(|r| r.is_empty()));
            json!({"state": if empty { "invalid" } else { "ok" }, "tables": v.tables,
                   "assumptions": v.assumptions, "not_modelled": v.not_modelled,
                   "issues": issues_json(&v.issues), "input_issues": issues_json(&v.input_issues)})
        }
        Err(Stop::Needs(m)) => json!({"state": "needs_input", "message": m}),
        Err(Stop::Fields(f)) => json!({"state": "needs_input", "field_errors": f}),
        Err(Stop::Failed(i)) => json!({"state": "invalid", "issues": issues_json(&i)}),
    };
    // The fixed clause text of the views names 14 CFR paragraphs; a CS project cites CS ones.
    if c.aircraft.cert_basis.is_easa() {
        cite_cs(&mut out);
    }
    out["scope"] = json!(scope);
    out["category"] = json!(format!("{:?}", c.aircraft.category));
    out["cert_basis"] = json!(format!("{:?}", c.aircraft.cert_basis));
    out
}

fn cite_cs(v: &mut Value) {
    match v {
        Value::String(s) => *s = alder_core::basis::cs_text(s),
        Value::Array(a) => a.iter_mut().for_each(cite_cs),
        Value::Object(o) => o.values_mut().for_each(cite_cs),
        _ => {}
    }
}

fn view(c: &Contract, path: &Path, scope: &str, query: &str) -> Result<View, Stop> {
    let checked = validate(c);
    if checked.iter().any(|i| i.severity == Severity::Error) {
        return Err(Stop::Failed(checked));
    }
    let mut v = match scope {
        "flaps" => flap_view(c)?,
        "roll" if input(query, "rules").as_deref() == Some("mil") => mil_roll_view(c, query)?,
        "roll" => roll_view(c, path, query)?,
        "yaw" => yaw_view(c, query)?,
        "pitch" => pitch_view(c, query)?,
        "oei" => oei_view(c, query)?,
        _ => spin_view(c, query)?,
    };
    v.input_issues = checked;
    Ok(v)
}

fn flap_view(c: &Contract) -> Result<View, Stop> {
    let r = flaps::compute(c)?;
    let far25 = c.aircraft.cert_basis.is_part25();
    let (clause, note) = if far25 {
        (
            "25.345",
            "VF is the given value; see the 25.335(e) checks in the messages.".to_string(),
        )
    } else {
        (
            "23.345",
            format!(
                "Minimum VF {:.1} m/s (1.4 VS or 1.8 VSF, 23.345(b)).",
                r.vf_min_eas_ms
            ),
        )
    };
    let mut points = Vec::new();
    let mut stalls = Vec::new();
    for d in &r.diagrams {
        stalls.push(json!({"condition": d.condition, "mass_kg": d.mass_kg,
            "vs": d.vs_eas_ms, "vsf": d.vsf_eas_ms}));
        for p in &d.points {
            points.push(json!({"condition": d.condition, "point": p.label,
                "v_eas_ms": p.v_eas_ms, "n": p.n, "clause": p.clause}));
        }
    }
    let mut tables = vec![
        table(
            &format!("Flaps-extended conditions, {clause}"),
            &note,
            &[
                ("condition", "Mass condition", "text"),
                ("point", "Point", "text"),
                ("v_eas_ms", "V (m/s EAS)", "ms"),
                ("n", "n (g)", "g"),
                ("clause", "Clause", "text"),
            ],
            Value::Array(points),
        ),
        not_loads(table(
            &format!("Stall speeds, {clause}"),
            "VS clean, VSF with flaps fully extended.",
            &[
                ("condition", "Mass condition", "text"),
                ("mass_kg", "Mass (kg)", "ms"),
                ("vs", "VS (m/s EAS)", "ms"),
                ("vsf", "VSF (m/s EAS)", "ms"),
            ],
            Value::Array(stalls),
        )),
    ];
    if !r.slipstream.is_empty() {
        let rows: Vec<Value> = r
            .slipstream
            .iter()
            .map(|p| {
                json!({"engine": p.engine, "case": p.case, "clause": p.clause,
                    "v": p.v_flight_ms, "thrust": p.thrust_n, "v_slip": p.v_slip_ms,
                    "q": p.q_slip_pa, "ratio": p.q_slip_pa / p.q_flight_pa,
                    "force": p.flap_force_n})
            })
            .collect();
        tables.push(table(
            "Propeller slipstream at the extended flaps, 23.345(d)",
            "Actuator-disc momentum theory. Flap force is the local normal force on the flap.",
            &[
                ("engine", "Engine", "text"),
                ("case", "Case", "text"),
                ("clause", "Clause", "text"),
                ("v", "V (m/s)", "ms"),
                ("thrust", "Thrust", "kN"),
                ("v_slip", "V slipstream (m/s)", "ms"),
                ("q", "q slipstream (Pa)", "ms"),
                ("ratio", "q / q flight", "g"),
                ("force", "Flap force", "kN"),
            ],
            Value::Array(rows),
        ));
    }
    Ok(View {
        tables,
        assumptions: r.assumptions,
        not_modelled: vec!["Automatic flap load limiters (23.345(b)(3)).".into()],
        issues: r.issues,
        ..View::default()
    })
}

const MANOEUVRE_COLS: &[Col] = &[
    ("label", "Case", "text"),
    ("clause", "Clause", "text"),
    ("v", "V (m/s EAS)", "ms"),
    ("n", "n (g)", "g"),
    ("aileron", "Aileron (deg)", "g"),
    ("p", "Roll rate (deg/s)", "g"),
    ("shear_incr", "Shear increment", "kN"),
    ("bend_incr", "Bending increment at aileron", "kNm"),
    ("down_shear", "Down-aileron wing shear", "kN"),
    ("down_mx", "Down-aileron wing root Mx", "kNm"),
    ("other_shear", "Other wing shear", "kN"),
    ("other_mx", "Other wing root Mx", "kNm"),
    ("torsion", "Down-aileron wing torsion increment", "Nm"),
];

fn manoeuvre_rows(m: &[rolling::RollManoeuvre]) -> Value {
    m.iter()
        .map(|k| {
            json!({"label": k.label, "clause": k.clause, "v": k.v_eas_ms, "n": k.n,
                "aileron": k.aileron_deg, "p": k.roll_rate_rad_s.to_degrees(),
                "shear_incr": k.root_shear_increment_n,
                "bend_incr": k.bending_increment_at_aileron_nm,
                "down_shear": k.down_aileron_wing.0, "down_mx": k.down_aileron_wing.1,
                "other_shear": k.other_wing.0, "other_mx": k.other_wing.1,
                "torsion": k.torsion_increment_nm})
        })
        .collect()
}

/// The 25.349(a)(1) tables: maximum angular acceleration with the roll rate still zero.
fn acceleration_tables(a: &[rolling::RollAccelCase]) -> Vec<Value> {
    if a.is_empty() {
        return Vec::new();
    }
    let rows: Vec<Value> = a
        .iter()
        .map(|k| {
            json!({"label": k.label, "clause": k.clause, "aileron": k.aileron_deg,
                "accel": k.roll_accel_rad_s2,
                "down_shear": k.down_aileron_wing.0, "down_mx": k.down_aileron_wing.1,
                "other_shear": k.other_wing.0, "other_mx": k.other_wing.1,
                "torsion": k.torsion_increment_nm})
        })
        .collect();
    let mut tables = vec![table(
        "Maximum angular acceleration, 25.349(a)(1)",
        "Roll rate zero. ESTIMATE: strip-theory aileron load.",
        &[
            ("label", "Case", "text"),
            ("clause", "Clause", "text"),
            ("aileron", "Aileron (deg)", "g"),
            ("accel", "Roll accel (rad/s2)", "g"),
            ("down_shear", "Down-aileron wing shear", "kN"),
            ("down_mx", "Down-aileron wing root Mx", "kNm"),
            ("other_shear", "Other wing shear", "kN"),
            ("other_mx", "Other wing root Mx", "kNm"),
            ("torsion", "Down-aileron wing torsion increment", "Nm"),
        ],
        Value::Array(rows),
    )];
    let worst: Vec<Value> = rolling::worst_outboard(a)
        .iter()
        .map(|(name, y, dn)| json!({"mass": name, "y": y, "dn": dn}))
        .collect();
    if !worst.is_empty() {
        tables.push(not_loads(table(
            "Outboard masses, 25.349(a)(1)",
            "Vertical load factor increment, either sign.",
            &[
                ("mass", "Mass", "text"),
                ("y", "y (m)", "g"),
                ("dn", "Increment (g)", "g"),
            ],
            Value::Array(worst),
        )));
    }
    tables
}

fn roll_view(c: &Contract, path: &Path, query: &str) -> Result<View, Stop> {
    let aileron = aileron_of(query)?;
    let vn = match c.aircraft.cert_basis {
        CertBasis::Plugin => alder_plugin::runtime::compute_vn(c, path)?,
        CertBasis::None => {
            return Err(Stop::Failed(vec![error(
                "aircraft.cert_basis",
                "rolling conditions are implemented for far23 and far25 only",
                "Choose MIL-A-8861B(AS) under Rules, or use cert_basis = \"far23\" or \"far25\".",
            )]))
        }
        _ => alder_core::vn::compute(c)?,
    };
    let w = alder_core::wing::compute(c, &vn)?;
    let r = rolling::compute(c, &w)?;
    let far25 = c.aircraft.cert_basis.is_part25();
    let rows: Vec<Value> = r
        .cases
        .iter()
        .map(|k| {
            json!({"label": k.label, "clause": k.clause, "fraction": k.other_side_fraction,
                "loaded_mx": k.loaded_side.mx_nm, "other_mx": k.other_side.mx_nm,
                "net_roll": k.net_rolling_moment_nm, "net_shear": k.net_shear_n})
        })
        .collect();
    let mut v = View {
        tables: vec![table(
            if far25 {
                "Unsymmetrical gust, 25.349(b)"
            } else {
                "Unsymmetrical loads, 23.349(a)"
            },
            "Wing root loads of the fully loaded and the lightly loaded side.",
            &[
                ("label", "Case", "text"),
                ("clause", "Clause", "text"),
                ("fraction", "Side fraction", "g"),
                ("loaded_mx", "Loaded root Mx", "kNm"),
                ("other_mx", "Other root Mx", "kNm"),
                ("net_roll", "Net roll", "kNm"),
                ("net_shear", "Net shear", "kN"),
            ],
            Value::Array(rows),
        )],
        assumptions: r.assumptions,
        not_modelled: vec![if far25 {
            "Wing torsional flexibility beyond what your cl_delta_per_rad includes."
        } else {
            "Rolling accelerations of the acrobatic category beyond the 60 % rule."
        }
        .into()],
        issues: r.issues,
        ..View::default()
    };
    // Point the CLI's --aileron reminder at the fields of this view.
    for i in v
        .issues
        .iter_mut()
        .filter(|i| i.message.contains("--aileron"))
    {
        i.action = "Fill in the three aileron fields above (command line: --aileron).".into();
    }
    let balanced: Vec<Value> = r
        .cases
        .iter()
        .filter_map(|k| {
            let (l, o) = (k.balanced_loaded_side?, k.balanced_other_side?);
            Some(json!({"label": k.label, "accel": k.roll_accel_rad_s2?,
                "loaded_shear": l.0, "loaded_mx": l.1, "other_shear": o.0, "other_mx": o.1}))
        })
        .collect();
    if !balanced.is_empty() {
        v.tables.push(table(
            "Balanced by roll inertia, 23.347(a) and 25.349",
            "The unbalanced rolling moment reacted by the roll inertia of the principal masses.",
            &[
                ("label", "Case", "text"),
                ("accel", "Roll accel (rad/s2)", "g"),
                ("loaded_shear", "Loaded root shear", "kN"),
                ("loaded_mx", "Loaded root Mx", "kNm"),
                ("other_shear", "Other root shear", "kN"),
                ("other_mx", "Other root Mx", "kNm"),
            ],
            Value::Array(balanced),
        ));
    }
    // As the CLI, a failure in a later part keeps the tables above it and shows the error.
    match rolling::steady_roll_cases(c, &w, None) {
        Some(Ok(m)) => {
            v.tables.push(table(
                "Rolling manoeuvre, 25.349(a)",
                "Steady roll. ESTIMATE: strip-theory loads, symmetric part scaled linearly from point A.",
                MANOEUVRE_COLS,
                manoeuvre_rows(&m),
            ));
            if far25 {
                match rolling::roll_accelerations(c, &w) {
                    Ok(a) => v.tables.extend(acceleration_tables(&a)),
                    Err(i) => v.issues.extend(i),
                }
            }
        }
        Some(Err(i)) => v.issues.extend(i),
        None => {}
    }
    if let Some((e0, e1, d)) = aileron {
        match rolling::aileron_increment(c, &w, e0, e1, d) {
            Ok(a) => {
                // The reminder to give --aileron no longer applies.
                v.issues.retain(|i| !i.message.contains("--aileron"));
                let rows: Vec<Value> = a
                    .iter()
                    .map(|k| {
                        json!({"label": k.label, "clause": k.clause, "v": k.v_eas_ms, "n": k.n,
                            "increment": k.torsion_increment_nm, "torsion": k.root_torsion_nm})
                    })
                    .collect();
                v.tables.push(table(
                    "Aileron torsion increment, 23.349(b)",
                    &format!(
                        "dCm = -0.01 delta, delta = {d} deg, span {e0} to {e1} of the semi-span."
                    ),
                    &[
                        ("label", "Case", "text"),
                        ("clause", "Clause", "text"),
                        ("v", "V (m/s EAS)", "ms"),
                        ("n", "n (g)", "g"),
                        ("increment", "Torsion increment", "kNm"),
                        ("torsion", "Root torsion", "kNm"),
                    ],
                    Value::Array(rows),
                ));
            }
            Err(i) => v.issues.extend(i),
        }
    }
    Ok(v)
}

fn mil_roll_view(c: &Contract, query: &str) -> Result<View, Stop> {
    if c.aircraft.cert_basis != CertBasis::None {
        return Err(Stop::Failed(vec![error(
            "aircraft.cert_basis",
            "the MIL-A-8861B(AS) rolling cases are computed only for cert_basis = \"none\"; 'alder roll' without --mil-class gives this project's certification-basis cases",
            "Choose the certification basis under Rules, or set cert_basis = \"none\" in the contract.",
        )]));
    }
    let class = class_of(query, "roll")?;
    let vn = milspec::vn(c, class, &milspec::limits(class), basic_of(query)?)?;
    let w = alder_core::wing::compute(c, &vn)?;
    // Without [aileron] the core call names what to add.
    let m = rolling::mil_manoeuvres(c, &w, rolling::MilRoll::for_class(class))?;
    let t = rolling::mil_roll_transients(c, &w, rolling::MilRoll::for_class(class))?;
    let mut tables = vec![
        table(
            "Rolling manoeuvres, MIL-A-8861B(AS) 3.3.1",
            "ESTIMATE: strip-theory steady roll, 270 deg/s cap, symmetric part scaled linearly from point A.",
            MANOEUVRE_COLS,
            manoeuvre_rows(&m),
        ),
        mil_transient_table(&t),
    ];
    let worst: Vec<Value> = rolling::worst_outboard_mil(&t)
        .iter()
        .map(|(name, y, dn)| json!({"mass": name, "y": y, "dn": dn}))
        .collect();
    if !worst.is_empty() {
        tables.push(not_loads(table(
            "Outboard masses, MIL-A-8861B(AS) 3.3.1",
            "Vertical load factor increment, either sign.",
            &[
                ("mass", "Mass", "text"),
                ("y", "y (m)", "g"),
                ("dn", "Increment (g)", "g"),
            ],
            Value::Array(worst),
        )));
    }
    Ok(View {
        tables,
        assumptions: rolling::mil_roll_notes(c),
        issues: rolling::roll_inertia_warnings(c),
        not_modelled: vec![
            "Yaw and sideslip, and the time the control takes to move.".into(),
            "Flap airloads in the 3.3.2 landing approach: the clean wing is used.".into(),
        ],
        ..View::default()
    })
}

fn mil_transient_table(t: &[rolling::MilRollTransient]) -> Value {
    let rows: Vec<Value> = t
        .iter()
        .map(|k| {
            json!({"label": k.label, "clause": k.clause, "v": k.v_eas_ms, "n": k.n,
                "aileron": k.aileron_deg, "p": k.roll_rate_rad_s.to_degrees(),
                "accel": k.roll_accel_rad_s2,
                "shear_incr": k.root_shear_increment_n,
                "bend_incr": k.bending_airload_at_aileron_nm,
                "down_shear": k.down_aileron_wing.0, "down_mx": k.down_aileron_wing.1,
                "other_shear": k.other_wing.0, "other_mx": k.other_wing.1,
                "torsion": k.torsion_increment_nm})
        })
        .collect();
    table(
        "Rolling acceleration and check of the roll, MIL-A-8861B(AS) 3.3.1",
        "ESTIMATE: lateral control taken as a step, roll inertia relief; \"down\" is the wing whose aileron is down at that instant.",
        &[
            ("label", "Case", "text"),
            ("clause", "Clause", "text"),
            ("v", "V (m/s EAS)", "ms"),
            ("n", "n (g)", "g"),
            ("aileron", "Aileron (deg)", "g"),
            ("p", "Roll rate (deg/s)", "g"),
            ("accel", "Roll accel (rad/s2)", "g"),
            ("shear_incr", "Shear increment", "kN"),
            ("bend_incr", "Bending airload at aileron", "kNm"),
            ("down_shear", "Down-aileron wing shear", "kN"),
            ("down_mx", "Down-aileron wing root Mx", "kNm"),
            ("other_shear", "Other wing shear", "kN"),
            ("other_mx", "Other wing root Mx", "kNm"),
            ("torsion", "Down-aileron wing torsion increment", "Nm"),
        ],
        Value::Array(rows),
    )
}

fn yaw_view(c: &Contract, query: &str) -> Result<View, Stop> {
    let class = class_of(query, "yaw")?;
    let (cases, assumptions, issues) =
        alder_core::tail25::yaw_mil(c, class.is_fighter_or_trainer())?;
    let rows: Vec<Value> = cases
        .iter()
        .map(|k| {
            json!({"label": format!("{} {}", k.surface, k.label), "clause": k.clause,
                "v": k.v_eas_ms, "n": k.n, "force": k.total_n})
        })
        .collect();
    Ok(View {
        tables: vec![table(
            "Sideslip and yaw on the vertical tail, MIL-A-8861B(AS) 3.3.3",
            "ESTIMATE: 25.351 rudder model, sudden control, n = 1.",
            &[
                ("label", "Case", "text"),
                ("clause", "Clause", "text"),
                ("v", "V (m/s EAS)", "ms"),
                ("n", "n (g)", "g"),
                ("force", "Side force", "kN"),
            ],
            Value::Array(rows),
        )],
        assumptions,
        not_modelled: vec![
            "Take-off and landing speeds and the inertia reaction.".into(),
            "Engine failure (3.3.3.5, 3.3.3.6): see Engine out.".into(),
        ],
        issues,
        ..View::default()
    })
}

fn pitch_view(c: &Contract, query: &str) -> Result<View, Stop> {
    let class = class_of(query, "pitch")?;
    let lim = milspec::load_factors(class, basic_of(query)?);
    let cm_alpha_dot = match input(query, "cm_alpha_dot") {
        None => None,
        Some(v) => Some(
            v.parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .ok_or_else(|| field("cm_alpha_dot", "Enter a number, per radian."))?,
        ),
    };
    let t = class.table_i();
    let r =
        alder_core::milspec_pitch::compute_with(c, t.t1_s, &lim, t.n_min_vl, true, cm_alpha_dot)?;
    let cases: Vec<Value> = r
        .cases
        .iter()
        .map(|k| {
            json!({"condition": k.condition, "clause": k.clause, "v": k.v_eas_ms,
                "n_target": k.n_target, "shape": k.shape, "delta": k.delta_deg,
                "hold": k.hold_s, "n_peak": k.n_peak, "qdot": k.pitch_accel_rad_s2,
                "tail": k.tail_inertia_n,
                "tail_up": k.tail_total_n.map(|x| x.0), "tail_down": k.tail_total_n.map(|x| x.1),
                "reached": k.reached.label()})
        })
        .collect();
    let recoveries: Vec<Value> = r
        .recoveries
        .iter()
        .map(|k| {
            json!({"condition": k.condition, "clause": k.clause, "v": k.v_eas_ms,
                "n_target": k.n_target, "reversal": k.reversal_s, "n_far": k.n_recovery,
                "qdot": k.pitch_accel_rad_s2, "tail": k.tail_inertia_n,
                "tail_up": k.tail_total_n.map(|x| x.0), "tail_down": k.tail_total_n.map(|x| x.1)})
        })
        .collect();
    let mut tables = vec![
        table(
            "Accelerated pitch, MIL-A-8861B(AS) 3.2.2",
            "ESTIMATE: linear short-period model with your derivatives. Tail inertia is Iyy q' over the tail arm.",
            &[
                ("condition", "Mass condition", "text"),
                ("clause", "Clause", "text"),
                ("v", "V (m/s EAS)", "ms"),
                ("n_target", "n target (g)", "g"),
                ("shape", "Shape", "text"),
                ("delta", "Deflection (deg)", "g"),
                ("hold", "Hold (s)", "g"),
                ("n_peak", "n peak (g)", "g"),
                ("qdot", "q' (rad/s2)", "g"),
                ("tail", "Tail inertia", "kN"),
                ("tail_up", "Tail total up", "kN"),
                ("tail_down", "Tail total down", "kN"),
                ("reached", "Reached", "text"),
            ],
            Value::Array(cases),
        ),
        table(
            "Recovery, 3.2.2d",
            "Abrupt opposite stop from the largest load factor of the 3.2.2a case.",
            &[
                ("condition", "Mass condition", "text"),
                ("clause", "Clause", "text"),
                ("v", "V (m/s EAS)", "ms"),
                ("n_target", "n target (g)", "g"),
                ("reversal", "Reversal (s)", "g"),
                ("n_far", "n at far end (g)", "g"),
                ("qdot", "q' (rad/s2)", "g"),
                ("tail", "Tail inertia", "kN"),
                ("tail_up", "Tail total up", "kN"),
                ("tail_down", "Tail total down", "kN"),
            ],
            Value::Array(recoveries),
        ),
    ];
    let mut not_modelled = vec![
        "3.2.2.2 vertical translation (DLC or thrust vectoring): apply your own control-system loads if the airplane has such controls.".to_string(),
        "3.2.2e augmented systems.".to_string(),
    ];
    if r.entry_speeds.is_empty() {
        not_modelled
            .push("3.2.2.1 speed of point A not computed: add [aero] (cl_max_clean).".to_string());
    } else {
        let rows: Vec<Value> = r
            .entry_speeds
            .iter()
            .map(|k| {
                json!({"condition": k.condition, "clause": "MIL-A-8861B(AS) 3.2.2.1",
                    "n": k.n_limit, "a": k.v_a_ms,
                    "b": if k.v_b_ms.is_nan() { json!("not reached") } else { json!(k.v_b_ms) },
                    "va": k.contract_va_ms})
            })
            .collect();
        tables.push(not_loads(table(
            "Speed of point A, 3.2.2.1",
            "V_e is either speed; compare your VA with both.",
            &[
                ("condition", "Mass condition", "text"),
                ("clause", "Clause", "text"),
                ("n", "n limit (g)", "g"),
                ("a", "(a) formula (m/s EAS)", "ms"),
                ("b", "(b) pull-out (m/s EAS)", "ms"),
                ("va", "Contract VA (m/s EAS)", "ms"),
            ],
            Value::Array(rows),
        )));
    }
    Ok(View {
        tables,
        assumptions: r.assumptions,
        not_modelled,
        issues: r.issues,
        ..View::default()
    })
}

fn oei_view(c: &Contract, query: &str) -> Result<View, Stop> {
    let class = class_of(query, "oei")?;
    let lim = milspec::load_factors(class, basic_of(query)?);
    let r = alder_core::milspec_oei::compute(c, &lim)?;
    let rows: Vec<Value> = r
        .cases
        .iter()
        .map(|k| {
            json!({"condition": k.condition, "engine": k.engine, "label": k.label,
                "clause": k.clause, "v": k.v_eas_ms, "n": k.n,
                "yaw": k.yaw_moment_nm, "force": k.fin_force_n})
        })
        .collect();
    Ok(View {
        tables: vec![table(
            "Engine-out vertical-tail loads, MIL-A-8861B(AS) 3.3.3.5 and 3.3.3.6",
            "ESTIMATE: the failed engine's lost thrust gives the yawing moment.",
            &[
                ("condition", "Mass condition", "text"),
                ("engine", "Engine", "text"),
                ("label", "Case", "text"),
                ("clause", "Clause", "text"),
                ("v", "V (m/s EAS)", "ms"),
                ("n", "n (g)", "g"),
                ("yaw", "Yawing moment", "kNm"),
                ("force", "Fin force", "kN"),
            ],
            Value::Array(rows),
        )],
        assumptions: r.assumptions,
        not_modelled: vec![
            "Automatic feathering devices and reverse thrust.".into(),
            "Rolling moment from the lost thrust and the wing flow, and the inertia reaction."
                .into(),
        ],
        issues: r.issues,
        ..View::default()
    })
}

fn spin_view(c: &Contract, query: &str) -> Result<View, Stop> {
    let engines = match input(query, "engines").as_deref() {
        None => None,
        Some("wing") => Some(true),
        Some("fuselage") => Some(false),
        Some(_) => return Err(field("engines", "Choose wing or fuselage.")),
    };
    let class = class_of(query, "spin")?;
    let wing = engines.unwrap_or_else(|| alder_core::milspec_spin::wing_mounted(c));
    let lim = milspec::load_factors(class, basic_of(query)?);
    let r = alder_core::milspec_spin::compute(c, class, wing, &lim)?;
    let rows: Vec<Value> = r
        .rows
        .iter()
        .map(|k| {
            json!({"no": k.no.to_string(), "kind": k.kind, "roll": k.roll, "pitch": k.pitch,
                "yaw": k.yaw, "n": k.n})
        })
        .collect();
    let loads: Vec<Value> = r
        .loads
        .iter()
        .map(|k| {
            json!({"condition": k.condition, "item": k.item, "mass_kg": k.mass_kg,
                "row": k.row.to_string(), "q": k.pitch_rad_s, "fx": k.force_n[0],
                "fy": k.force_n[1], "fz": k.force_n[2], "resultant": k.resultant_n})
        })
        .collect();
    let used = format!(
        "Engine position used: {}{}.",
        if wing { "wing" } else { "fuselage" },
        if engines.is_none() {
            " (from the project)"
        } else {
            ""
        }
    );
    Ok(View {
        tables: vec![
            not_loads(table(
                "Spin parameters, MIL-A-8861B(AS) 3.4 Table II",
                &format!("First loading condition. {used}"),
                &[
                    ("no", "Row", "text"),
                    ("kind", "Type", "text"),
                    ("roll", "Roll (rad/s)", "g"),
                    ("pitch", "Pitch (rad/s)", "g"),
                    ("yaw", "Yaw (rad/s)", "g"),
                    ("n", "n (g)", "g"),
                ],
                Value::Array(rows),
            )),
            table(
                "Attachment inertia loads, MIL-A-8861B(AS) 3.4",
                "Governing row per mass item. INERTIA values only; frame x aft, y right, z up.",
                &[
                    ("condition", "Mass condition", "text"),
                    ("item", "Mass item", "text"),
                    ("mass_kg", "Mass (kg)", "ms"),
                    ("row", "Row", "text"),
                    ("q", "q (rad/s)", "g"),
                    ("fx", "Fx", "kN"),
                    ("fy", "Fy", "kN"),
                    ("fz", "Fz", "kN"),
                    ("resultant", "Resultant", "kN"),
                ],
                Value::Array(loads),
            ),
        ],
        assumptions: r.assumptions,
        not_modelled: vec![
            "Spin airloads: they stay input-driven (your spin data or approved spin-parameter data)."
                .into(),
        ],
        issues: r.issues,
        ..View::default()
    })
}
