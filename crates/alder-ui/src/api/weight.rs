//! `GET /api/weight`: the detailed weight and balance of the open project, the same numbers as
//! `alder wb`, plus the mass items and declared loadings the screen edits. Loadings are saved
//! through the project editor (`/api/project/set` and `remove`), so Undo covers them.
//! `POST /api/weight/items-csv` replaces the mass items with a CSV list the same way.

use crate::service::Ctx;
use alder_core::contract::{validate, Contract, Issue, Severity};
use serde_json::{json, Value};
use std::path::Path;

fn issue_json(i: &Issue) -> Value {
    json!({
        "severity": if i.severity == Severity::Error { "error" } else { "warning" },
        "path": i.path, "message": i.message, "action": i.action,
    })
}

pub fn weight(contract_path: Option<&Path>) -> Result<Value, String> {
    let Some(path) = contract_path else {
        return Ok(json!({"state": "empty"}));
    };
    let c = super::spanwise_api::read_contract(path)?;
    let undo = super::project_api::undo_depth(path);
    let editable = path.extension().is_none_or(|e| e != "json");
    let checks = validate(&c);
    if checks.iter().any(|i| i.severity == Severity::Error) {
        return Ok(json!({
            "state": "invalid", "undo_depth": undo, "editable": editable,
            "issues": checks.iter().map(issue_json).collect::<Vec<_>>(),
        }));
    }
    let mut v = match alder_core::massprops::compute(&c) {
        Ok(w) => {
            let mut v: Value =
                serde_json::from_str(&alder_core::massprops::to_json(&w)).map_err(|e| {
                    format!("The weight and balance could not be read ({e}). Report this as a bug.")
                })?;
            v["state"] = json!("ok");
            v
        }
        Err(i) => {
            json!({"state": "invalid", "issues": i.iter().map(issue_json).collect::<Vec<_>>()})
        }
    };
    v["undo_depth"] = json!(undo);
    v["editable"] = json!(editable);
    add_inputs(&mut v, &c)?;
    Ok(v)
}

fn add_inputs(v: &mut Value, c: &Contract) -> Result<(), String> {
    let as_json = |x: serde_json::Result<Value>| x.map_err(|e| e.to_string());
    v["items"] = as_json(serde_json::to_value(&c.mass.items))?;
    v["loadings"] = as_json(serde_json::to_value(&c.mass.loadings))?;
    Ok(())
}

/// Replace `mass.items` with the items of a CSV file.
pub fn import_items(ctx: &Ctx, body: &[u8]) -> Result<Value, String> {
    let text = std::str::from_utf8(body)
        .map_err(|_| "The file is not UTF-8 text. Save it as CSV (UTF-8) and try again.")?;
    let items = alder_core::import::mass::parse(text)?;
    let n = items.len();
    let edit = json!({"path": ["mass", "items"], "value": items});
    super::project_api::post(ctx, "/api/project/set", edit.to_string().as_bytes())
        .unwrap_or_else(|| Err("Not found.".into()))?;
    Ok(json!({"items": n}))
}
