//! Load cases screen data: the governing V-n points turned into wing root load cases, with the
//! clause each comes from and the root quantities each case governs. Computed with alder-core
//! (the same code as `alder loads`); nothing is mocked.

use crate::service::Ctx;
use alder_core::contract::{CertBasis, Contract, Severity};
use alder_core::vn_user::UserLimits;
use serde_json::{json, Value};

#[path = "maneuvers.rs"]
mod maneuvers;

fn issues_json(i: &[alder_core::contract::Issue]) -> Vec<Value> {
    i.iter()
        .map(|x| {
            json!({
                "severity": if x.severity == Severity::Error { "error" } else { "warning" },
                "path": x.path, "message": x.message, "action": x.action,
            })
        })
        .collect()
}

/// Staged cases: computed by other `alder` commands, not by the wing root run.
fn staged(basis: CertBasis) -> Vec<Value> {
    let mut v = vec![
        (
            "Landing and ground loads",
            "alder ground",
            "Gear and airframe",
        ),
        ("Horizontal tail loads", "alder tail", "Tail surfaces"),
        ("Engine mount loads", "alder engine", "Engine mounts"),
        (
            "Control surface loads",
            "alder controls",
            "Control surfaces",
        ),
        ("Fuselage loads", "alder fuselage", "Fuselage"),
    ];
    if basis == CertBasis::Far25 {
        v.push(("Dynamic gust (25.341)", "alder gust", "Wing and fuselage"));
    }
    v.into_iter()
        .map(|(n, c, g)| json!({"name": n, "command": c, "governs": g}))
        .collect()
}

/// User limits from the query string (`n_pos`, `n_neg`, `n_vd_neg`, `ude_vc`, `ude_vd`).
/// `Ok(None)`: none given. `Err`: a map of field name to the problem and the fix.
fn parse_limits(query: &str) -> Result<Option<UserLimits>, Value> {
    let mut m = std::collections::BTreeMap::new();
    for kv in query.split('&').filter(|x| !x.is_empty()) {
        if let Some((k, v)) = kv.split_once('=') {
            m.insert(k.to_string(), v.to_string());
        }
    }
    if !m.contains_key("n_pos") && !m.contains_key("n_neg") {
        return Ok(None);
    }
    let mut errs = serde_json::Map::new();
    let mut num = |k: &str, required: bool| -> Option<f64> {
        match m.get(k).map(|v| v.trim()).filter(|v| !v.is_empty()) {
            None if required => {
                errs.insert(k.into(), json!("Enter a number."));
                None
            }
            None => None,
            Some(v) => match v.parse::<f64>() {
                Ok(x) if x.is_finite() => Some(x),
                _ => {
                    errs.insert(k.into(), json!("Enter a number, for example 3.8."));
                    None
                }
            },
        }
    };
    let n_pos = num("n_pos", true);
    let n_neg = num("n_neg", true);
    let n_vd_neg = num("n_vd_neg", false);
    let ude_vc = num("ude_vc", false);
    let ude_vd = num("ude_vd", false);
    if let Some(p) = n_pos {
        if p <= 1.0 {
            errs.insert("n_pos".into(), json!("Must exceed 1, for example 3.8."));
        }
    }
    if let Some(n) = n_neg {
        if n >= 0.0 {
            errs.insert("n_neg".into(), json!("Must be negative, for example -1.5."));
        }
    }
    if !errs.is_empty() {
        return Err(Value::Object(errs));
    }
    Ok(Some(UserLimits {
        n_pos: n_pos.unwrap_or(0.0),
        n_neg: n_neg.unwrap_or(0.0),
        n_vd_neg: n_vd_neg.unwrap_or(0.0),
        ude_vc_fps: ude_vc,
        ude_vd_fps: ude_vd,
        ude_vg_fps: None,
    }))
}

/// `Ok` carries the JSON for the screen. `Err` is a message that names the fix.
pub fn cases(ctx: &Ctx, query: &str) -> Result<Value, String> {
    let Some(path) = &ctx.contract else {
        return Ok(json!({"state": "empty"}));
    };
    let text = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "Cannot read '{}': {e}. Check the file and restart 'alder ui'.",
            path.display()
        )
    })?;
    let parsed = if path.extension().is_some_and(|e| e == "json") {
        Contract::from_json_str(&text)
    } else {
        Contract::from_toml_str(&text)
    };
    let mut c = parsed.map_err(|e| format!("{e}. Fix the file and reload."))?;
    // The manoeuvre scopes have their own inputs and V-n (MIL class, no user limits).
    if let Some(scope) = query_get(query, "scope") {
        if maneuvers::SCOPES.contains(&scope.as_str()) {
            return Ok(maneuvers::run(&c, path, &scope, query));
        }
    }
    let bad = alder_core::contract::validate(&c);
    if bad.iter().any(|i| i.severity == Severity::Error) {
        return Ok(json!({"state": "invalid", "issues": issues_json(&bad)}));
    }
    let mut issues = alder_plugin::runtime::apply_factors(&mut c, path);
    let basis = c.aircraft.cert_basis;
    let vn = match basis {
        CertBasis::Plugin => alder_plugin::runtime::compute_vn(&c, path),
        CertBasis::None => match parse_limits(query) {
            Ok(Some(l)) => alder_core::vn_user::compute(&c, &l),
            Ok(None) => return Ok(json!({"state": "needs_limits"})),
            Err(fields) => return Ok(json!({"state": "needs_limits", "field_errors": fields})),
        },
        _ => alder_core::vn::compute(&c),
    };
    let vn = match vn {
        Ok(v) => v,
        Err(i) => return Ok(json!({"state": "invalid", "issues": issues_json(&i)})),
    };
    let w = match alder_core::wing::compute(&c, &vn) {
        Ok(w) => w,
        Err(i) => return Ok(json!({"state": "invalid", "issues": issues_json(&i)})),
    };
    issues.extend(vn.issues.clone());
    issues.extend(w.issues.clone());
    if let Some(scope) = query_get(query, "scope").filter(|s| s != "wing") {
        let mut v = scope_tables(&c, &vn, &w, &scope);
        v["category"] = json!(format!("{:?}", vn.category));
        v["cert_basis"] = json!(format!("{basis:?}"));
        v["scope"] = json!(scope);
        return Ok(v);
    }
    let rows: Vec<Value> = w
        .cases
        .iter()
        .map(|k| {
            let governs: Vec<&str> = w
                .extremes
                .iter()
                .filter(|e| e.case == k.label)
                .map(|e| e.quantity.as_str())
                .collect();
            json!({
                "label": k.label, "condition": k.condition, "point": k.point,
                "clause": k.clause, "n": k.n, "v_eas_ms": k.v_eas_ms, "mass_kg": k.mass_kg,
                "governs": governs,
                "root": {"shear_n": k.root.shear_n, "bending_nm": k.root.bending_nm,
                         "torsion_nm": k.root.torsion_nm},
            })
        })
        .collect();
    let critical: Vec<Value> = w
        .extremes
        .iter()
        .map(|e| json!({"quantity": e.quantity, "value": e.value, "case": e.case}))
        .collect();
    Ok(json!({
        "state": if rows.is_empty() { "empty" } else { "ok" },
        "category": format!("{:?}", vn.category), "clause_set": vn.clause_set,
        "cert_basis": format!("{basis:?}"), "part": vn.part,
        "surface": w.surface, "ultimate_factor": w.ultimate_factor,
        "cases": rows, "critical": critical, "staged": staged(basis),
        "assumptions": w.assumptions, "issues": issues_json(&issues),
    }))
}

fn query_get(query: &str, key: &str) -> Option<String> {
    query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.to_string())
}

type Col = (&'static str, &'static str, &'static str);

/// One table for the screen: columns are `(key, label, kind)`, kind being `text`, `g`, `ms`,
/// `kN` (value in N shown in kN) or `kNm` (N m shown in kN m).
fn table(title: &str, note: &str, cols: &[Col], rows: Value) -> Value {
    json!({"title": title, "note": note,
           "cols": cols.iter().map(|c| json!([c.0, c.1, c.2])).collect::<Vec<_>>(), "rows": rows})
}

fn parse(s: String) -> Value {
    serde_json::from_str(&s).unwrap_or(Value::Null)
}

fn failed(i: &[alder_core::contract::Issue]) -> Value {
    json!({"state": "invalid", "issues": issues_json(i)})
}

fn done(tables: Vec<Value>, assumptions: Value, issues: Value, extra: &[(&str, Value)]) -> Value {
    let empty = tables
        .iter()
        .all(|t| t["rows"].as_array().is_none_or(|r| r.is_empty()));
    let mut v = json!({"state": if empty { "empty" } else { "ok" }, "tables": tables,
                       "assumptions": assumptions, "issues": issues});
    for (k, x) in extra {
        v[*k] = x.clone();
    }
    v
}

/// The non-wing scopes, from the same alder-core code the matching `alder` commands run.
fn scope_tables(
    c: &Contract,
    vn: &alder_core::vn::VnResult,
    w: &alder_core::wing::WingLoads,
    scope: &str,
) -> Value {
    match scope {
        "tail" => match alder_core::tail::compute(c, vn, w) {
            Ok(t) => {
                let j = parse(alder_core::tail::to_json(&t));
                done(
                    vec![table(
                        "Tail surface cases",
                        "Limit loads on the tail surfaces. Total = balancing + increment.",
                        &[
                            ("label", "Case", "text"),
                            ("surface", "Surface", "text"),
                            ("clause", "Clause", "text"),
                            ("n", "n (g)", "g"),
                            ("v_eas_ms", "V (m/s EAS)", "ms"),
                            ("balancing_n", "Balancing", "kN"),
                            ("increment_n", "Increment", "kN"),
                            ("total_n", "Total", "kN"),
                        ],
                        j["cases"].clone(),
                    )],
                    j["assumptions"].clone(),
                    j["issues"].clone(),
                    &[],
                )
            }
            Err(i) => failed(&i),
        },
        "fuselage" => {
            let t = alder_core::tail::compute(c, vn, w).ok();
            match alder_core::fuselage::compute(c, w, t.as_ref()) {
                Ok(f) => {
                    let j = parse(alder_core::fuselage::to_json(&f));
                    done(
                        vec![
                            table(
                                "Fuselage flight cases",
                                "Maximum shear, bending moment and torsion along the fuselage.",
                                &[
                                    ("label", "Case", "text"),
                                    ("clause", "Clause", "text"),
                                    ("plane", "Plane", "text"),
                                    ("n", "n (g)", "g"),
                                    ("max_shear_n", "Max shear", "kN"),
                                    ("max_bending_nm", "Max bending", "kNm"),
                                    ("max_torsion_nm", "Max torsion", "kNm"),
                                ],
                                j["cases"].clone(),
                            ),
                            table(
                                "Emergency landing items",
                                "Inertia loads on heavy items.",
                                &[
                                    ("name", "Item", "text"),
                                    ("clause", "Clause", "text"),
                                    ("mass_kg", "Mass (kg)", "ms"),
                                    ("forward_n", "Forward", "kN"),
                                    ("up_n", "Up", "kN"),
                                    ("down_n", "Down", "kN"),
                                    ("side_n", "Side", "kN"),
                                ],
                                j["emergency_landing"]["items"].clone(),
                            ),
                        ],
                        j["assumptions"].clone(),
                        j["issues"].clone(),
                        &[],
                    )
                }
                Err(i) => failed(&i),
            }
        }
        "controls" => match alder_core::controls::compute(c) {
            Ok(r) => {
                let j = parse(alder_core::controls::to_json(&r));
                done(
                    vec![
                        table(
                            "Ground gust, control surfaces",
                            "Hinge moments from the ground gust conditions.",
                            &[
                                ("surface", "Surface", "text"),
                                ("clause", "Clause", "text"),
                                ("position", "Position", "text"),
                                ("hinge_moment_nm", "Hinge moment", "Nm"),
                            ],
                            j["ground_gust"].clone(),
                        ),
                        table(
                            "Pilot forces",
                            "Limit pilot forces on the primary controls.",
                            &[
                                ("control", "Control", "text"),
                                ("clause", "Clause", "text"),
                                ("max_n", "Max (N)", "ms"),
                                ("min_n", "Min (N)", "ms"),
                            ],
                            j["pilot_forces"].clone(),
                        ),
                        table(
                            "Flight-condition hinge moments",
                            "One piece, from your hinge-moment derivatives (23.391, 25.391).",
                            &[
                                ("surface", "Surface", "text"),
                                ("condition", "Condition", "text"),
                                ("hinge_moment_nm", "Hinge moment", "Nm"),
                                ("normal_force_n", "Normal force", "kN"),
                            ],
                            j["hinge_cases"].clone(),
                        ),
                        table(
                            "Control systems",
                            "Limit system loads as surface hinge moments (23.395, 25.395).",
                            &[
                                ("name", "System", "text"),
                                ("design_nm", "Limit load", "Nm"),
                                ("governed_by", "Governed by", "text"),
                            ],
                            j["control_systems"].clone(),
                        ),
                        table(
                            "Tab loads",
                            "One piece (23.409, 25.409).",
                            &[
                                ("tab", "Tab", "text"),
                                ("condition", "Condition", "text"),
                                ("normal_force_n", "Normal force", "kN"),
                            ],
                            j["tab_loads"].clone(),
                        ),
                    ],
                    j["assumptions"].clone(),
                    j["issues"].clone(),
                    &[("not_modelled", j["not_modelled"].clone())],
                )
            }
            Err(i) => failed(&i),
        },
        "ground" => match alder_core::ground::compute(c, None) {
            Ok(g) => {
                let j = parse(alder_core::ground::to_json(&g));
                let mut rows = Vec::new();
                for k in j["cases"].as_array().into_iter().flatten() {
                    for l in k["legs"].as_array().into_iter().flatten() {
                        rows.push(json!({"label": k["label"], "clause": k["clause"], "leg": l["leg"],
                            "vertical_n": l["vertical_n"], "drag_n": l["drag_n"], "side_n": l["side_n"]}));
                    }
                }
                done(
                    vec![table(
                        "Landing gear cases",
                        "Limit ground reactions at each gear leg.",
                        &[
                            ("label", "Case", "text"),
                            ("clause", "Clause", "text"),
                            ("leg", "Leg", "text"),
                            ("vertical_n", "Vertical", "kN"),
                            ("drag_n", "Drag", "kN"),
                            ("side_n", "Side", "kN"),
                        ],
                        Value::Array(rows),
                    )],
                    j["assumptions"].clone(),
                    j["issues"].clone(),
                    &[],
                )
            }
            Err(i) => failed(&i),
        },
        "engine" => match alder_core::engine::compute(c, vn, None) {
            Ok(e) => {
                let j = parse(alder_core::engine::to_json(&e));
                done(
                    vec![
                        table(
                            "Engine mount cases",
                            "Torque and side loads on the engine mounts.",
                            &[
                                ("engine", "Engine", "text"),
                                ("label", "Case", "text"),
                                ("clause", "Clause", "text"),
                                ("torque_nm", "Torque", "kNm"),
                                ("vertical_n", "Vertical", "kN"),
                                ("side_n", "Side", "kN"),
                            ],
                            j["cases"].clone(),
                        ),
                        table(
                            "Gyroscopic moments",
                            "Propeller or rotor gyroscopic moments.",
                            &[
                                ("engine", "Engine", "text"),
                                ("label", "Case", "text"),
                                ("clause", "Clause", "text"),
                                ("pitching_moment_nm", "Pitching", "kNm"),
                                ("yawing_moment_nm", "Yawing", "kNm"),
                            ],
                            j["gyro"].clone(),
                        ),
                    ],
                    j["assumptions"].clone(),
                    j["issues"].clone(),
                    &[],
                )
            }
            Err(i) => failed(&i),
        },
        "components" => {
            let gov: std::collections::BTreeSet<&str> =
                w.extremes.iter().map(|e| e.case.as_str()).collect();
            let mut rows = Vec::new();
            for k in w.cases.iter().filter(|k| gov.contains(k.label.as_str())) {
                for p in &k.components {
                    rows.push(
                        json!({"label": k.label, "clause": k.clause, "component": p.name,
                        "shear_n": p.root.shear_n, "bending_nm": p.root.bending_nm,
                        "torsion_nm": p.root.torsion_nm}),
                    );
                }
            }
            done(
                vec![table(
                    "Wing root load by component, governing cases",
                    "Each aerodynamic and inertia component's contribution; they sum to the root load.",
                    &[
                        ("label", "Case", "text"),
                        ("component", "Component", "text"),
                        ("shear_n", "Shear", "kN"),
                        ("bending_nm", "Bending", "kNm"),
                        ("torsion_nm", "Torsion", "kNm"),
                    ],
                    Value::Array(rows),
                )],
                json!(w.assumptions),
                json!([]),
                &[],
            )
        }
        _ => json!({"state": "invalid", "issues": [{"severity": "error", "path": "scope",
            "message": format!("Unknown scope '{scope}'."), "action": "Choose a scope from the list on the left."}]}),
    }
}
