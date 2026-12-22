//! 14 CFR 23.303 / 25.303: the ultimate loads that go with a command's limit loads.
//!
//! The limit values are read back from the command's own JSON result, so every load the command
//! reports has its ultimate value stated without a second calculation of it.

use serde_json::Value;

/// Extremes of one quantity of a result.
#[derive(Debug, PartialEq)]
pub struct Extreme {
    pub quantity: String,
    pub max: f64,
    pub max_case: String,
    pub min: f64,
    pub min_case: String,
}

/// Units of a row that states its quantity and unit (gust and turbulence channels).
const LOAD_UNITS: [&str; 6] = ["N", "N m", "Nm", "N/m", "Pa", "N*m"];

/// Keys that are not limit loads: ultimate already, inputs, parts of a listed total, checks.
fn skipped(key: &str) -> bool {
    key.contains("ultimate")
        || matches!(
            key,
            "emergency_landing"
                | "components"
                | "components_at_max_bending"
                | "issues"
                | "assumptions"
                | "factor_of_safety"
                | "one_g"
                | "weight_n"
                | "thrust_n"
                | "q_pa"
        )
}

fn is_load_key(key: &str) -> bool {
    key.ends_with("_n") || key.ends_with("_nm") || key.ends_with("_pa") || key.ends_with("_n_per_m")
}

fn label(v: &serde_json::Map<String, Value>) -> Option<String> {
    let parts: Vec<&str> = [
        "id",
        "case",
        "condition",
        "point",
        "label",
        "surface",
        "name",
    ]
    .iter()
    .filter_map(|k| v.get(*k).and_then(Value::as_str))
    .take(2)
    .collect();
    let case = match parts.as_slice() {
        [] => None,
        [a, b] if b.starts_with(a) => Some(b.to_string()),
        _ => Some(parts.join(" ")),
    };
    // A row of a run with a speed-control device extended also names the device.
    match v.get("speed_device").and_then(Value::as_str) {
        Some(d) => Some(format!("{d}: {}", case.unwrap_or_default())),
        None => case,
    }
}

fn add(out: &mut Vec<Extreme>, quantity: String, value: f64, case: &str) {
    match out.iter_mut().find(|e| e.quantity == quantity) {
        Some(e) => {
            if value > e.max {
                (e.max, e.max_case) = (value, case.to_string());
            }
            if value < e.min {
                (e.min, e.min_case) = (value, case.to_string());
            }
        }
        None => out.push(Extreme {
            quantity,
            max: value,
            max_case: case.to_string(),
            min: value,
            min_case: case.to_string(),
        }),
    }
}

fn walk(v: &Value, path: &mut Vec<String>, case: &str, out: &mut Vec<Extreme>) {
    match v {
        Value::Object(map) => {
            let is_ultimate = map.get("ultimate").and_then(Value::as_bool) == Some(true)
                || map.get("load_level").and_then(Value::as_str) == Some("ultimate");
            // The top level may mix ultimate and limit parts; a row is one or the other.
            if is_ultimate && !path.is_empty() {
                return;
            }
            let own = label(map);
            let case = own.as_deref().unwrap_or(case);
            if let (Some(unit), Some(name)) = (
                map.get("unit").and_then(Value::as_str),
                map.get("quantity").and_then(Value::as_str),
            ) {
                if LOAD_UNITS.contains(&unit) {
                    for key in ["limit_increment", "limit", "increment", "total"] {
                        if let Some(x) = map.get(key).and_then(Value::as_f64) {
                            add(out, format!("{name} {key} ({unit})"), x, case);
                        }
                    }
                }
            }
            for (key, x) in map {
                if skipped(key) {
                    continue;
                }
                path.push(key.clone());
                walk(x, path, case, out);
                path.pop();
            }
        }
        Value::Array(a) => {
            for x in a {
                walk(x, path, case, out);
            }
        }
        Value::Number(n) => {
            if let (Some(x), Some(key)) = (n.as_f64(), path.last()) {
                if is_load_key(key) {
                    add(out, path.join("."), x, case);
                }
            }
        }
        _ => {}
    }
}

/// The largest and smallest limit value of every load quantity in a result.
pub fn extremes(result: &Value) -> Vec<Extreme> {
    let mut out = Vec::new();
    walk(result, &mut Vec::new(), "", &mut out);
    out.retain(|e| e.max.abs() >= 0.5 || e.min.abs() >= 0.5);
    out
}

/// The `ultimate_loads` entry of the JSON file.
pub fn to_json(rows: &[Extreme], factor: f64) -> Value {
    rows.iter()
        .map(|e| {
            serde_json::json!({
                "quantity": e.quantity,
                "limit_max": e.max, "ultimate_max": e.max * factor, "case_max": e.max_case,
                "limit_min": e.min, "ultimate_min": e.min * factor, "case_min": e.min_case,
            })
        })
        .collect()
}

pub fn print(rows: &[Extreme], factor: f64, clause: &str) {
    if rows.is_empty() {
        return;
    }
    println!("\nUltimate loads ({clause}: limit x {factor}), extremes of each limit load above:");
    println!(
        "  {:<52} {:>12} {:>12}  {:<24} {:>12} {:>12}  case",
        "quantity", "limit max", "ultimate", "case", "limit min", "ultimate"
    );
    for e in rows {
        println!(
            "  {:<52} {:>12.0} {:>12.0}  {:<24} {:>12.0} {:>12.0}  {}",
            e.quantity,
            e.max,
            e.max * factor,
            e.max_case,
            e.min,
            e.min * factor,
            e.min_case
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extremes_skip_ultimate_and_inputs() {
        let v = serde_json::json!({
            "load_level": "ultimate",
            "weight_n": 5.0,
            "cases": [
                {"id": "A", "root": {"shear_n": 100.0}, "root_ultimate": {"shear_n": 150.0}},
                {"id": "B", "root": {"shear_n": -40.0}},
                {"id": "U", "ultimate": true, "root": {"shear_n": 900.0}},
            ],
            "rows": [{"point": "D", "channels": [
                {"quantity": "root bending", "unit": "N m", "limit_increment": 7.0}]}],
        });
        let rows = extremes(&v);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].quantity, "cases.root.shear_n");
        assert_eq!((rows[0].max, rows[0].max_case.as_str()), (100.0, "A"));
        assert_eq!((rows[0].min, rows[0].min_case.as_str()), (-40.0, "B"));
        assert_eq!(rows[1].max, 7.0);
        let j = to_json(&rows, 1.5);
        assert_eq!(j[0]["ultimate_max"], 150.0);
        assert_eq!(j[0]["ultimate_min"], -60.0);
    }
}
