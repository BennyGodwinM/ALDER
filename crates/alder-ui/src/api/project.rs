//! Project editor API: read the open contract with its JSON Schema and validation issues, and apply
//! one edit at a time (set, remove, undo). Edits go through `toml_edit` so comments and layout of a
//! hand-written contract survive, and nothing is written unless the result still parses as a contract.

use crate::service::Ctx;
use crate::state;
use alder_core::contract::{validate, Contract, Severity};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use toml_edit::{value, Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, Value as TV};

/// Previous file texts with their path, newest last, so Undo can step back. One history per file:
/// Undo never writes one project's text into another.
static UNDO: Mutex<Vec<(PathBuf, String)>> = Mutex::new(Vec::new());
const UNDO_LIMIT: usize = 200;
/// The browser build rewrites the history to storage after every edit, so its size is bounded too.
const UNDO_BYTES: usize = 4_000_000;
const UNDO_FILE: &str = "undo.json";

fn history() -> Result<MutexGuard<'static, Vec<(PathBuf, String)>>, String> {
    let mut u = UNDO
        .lock()
        .map_err(|_| "undo history is unavailable".to_string())?;
    if let Some(saved) = state::load(UNDO_FILE) {
        *u = saved;
    }
    Ok(u)
}

fn depth(history: &[(PathBuf, String)], path: &Path) -> usize {
    history.iter().filter(|(p, _)| p == path).count()
}

/// Edits of this file that Undo can step back.
pub(crate) fn undo_depth(path: &Path) -> usize {
    history().map(|u| depth(&u, path)).unwrap_or(0)
}

fn path_of(ctx: &Ctx) -> Result<PathBuf, String> {
    ctx.contract.clone().ok_or_else(|| {
        "No project is open. Start the interface with 'alder ui <contract.toml>'.".to_string()
    })
}

fn read_text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read '{}': {e}. Check the path.", path.display()))
}

fn is_json(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "json")
}

fn parse(path: &Path, text: &str) -> Result<Contract, String> {
    let r = if is_json(path) {
        Contract::from_json_str(text)
    } else {
        Contract::from_toml_str(text)
    };
    r.map_err(|e| format!("{e}. Fix the file, then reload."))
}

fn issues_json(c: &Contract) -> Value {
    let list: Vec<Value> = validate(c)
        .into_iter()
        .map(|i| {
            json!({
                "severity": match i.severity { Severity::Error => "error", Severity::Warning => "warning" },
                "path": i.path, "message": i.message, "action": i.action,
            })
        })
        .collect();
    Value::Array(list)
}

/// Cite CS paragraphs in the field help of the editor. A text that compares the two rules keeps
/// only what it says from the CS paragraph on.
fn cite_descriptions(v: &mut Value) {
    match v {
        Value::Object(o) => {
            for (k, x) in o.iter_mut() {
                match x {
                    Value::String(s) if k == "description" => {
                        *s = match s.find("CS 2") {
                            Some(i) => s[i..].to_string(),
                            None => alder_core::basis::cs_text(s),
                        };
                    }
                    _ => cite_descriptions(x),
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(cite_descriptions),
        _ => {}
    }
}

/// GET /api/project
pub fn get(ctx: &Ctx) -> Result<Value, String> {
    let path = path_of(ctx)?;
    let text = read_text(&path)?;
    let c = parse(&path, &text)?;
    let mut schema: Value =
        serde_json::from_str(&Contract::json_schema_string()).unwrap_or(Value::Null);
    if c.aircraft.cert_basis.is_easa() {
        cite_descriptions(&mut schema);
    }
    let undo = history().map(|u| depth(&u, &path)).unwrap_or(0);
    Ok(json!({
        "file": path.file_name().map(|n| n.to_string_lossy().into_owned()),
        "editable": !is_json(&path),
        "contract": serde_json::to_value(&c).map_err(|e| e.to_string())?,
        "schema": schema,
        "issues": issues_json(&c),
        "undo_depth": undo,
    }))
}

/// POST /api/project/{set,remove,undo}. `None` when the route is not ours.
pub fn post(ctx: &Ctx, url: &str, body: &[u8]) -> Option<Result<Value, String>> {
    let op = url.strip_prefix("/api/project/")?;
    Some(run(ctx, op, body))
}

fn run(ctx: &Ctx, op: &str, body: &[u8]) -> Result<Value, String> {
    let path = path_of(ctx)?;
    if is_json(&path) {
        return Err("The editor changes TOML contracts. Convert this contract to TOML, or edit the JSON by hand.".into());
    }
    let old = read_text(&path)?;
    let new = match op {
        "undo" => history()?
            .iter()
            .rev()
            .find(|(p, _)| p == &path)
            .map(|(_, text)| text.clone())
            .ok_or("Nothing to undo.")?,
        "set" | "remove" => {
            let v: Value = serde_json::from_slice(body).map_err(|e| format!("bad request: {e}"))?;
            let segs = segments(v.get("path"))?;
            let mut doc = old
                .parse::<DocumentMut>()
                .map_err(|e| format!("the contract is not valid TOML: {e}. Fix the file."))?;
            if op == "set" {
                set(&mut doc, &segs, v.get("value").unwrap_or(&Value::Null))?;
            } else {
                remove(&mut doc, &segs)?;
            }
            doc.to_string()
        }
        _ => return Err("Not found.".into()),
    };
    let c = Contract::from_toml_str(&new).map_err(|e| {
        format!("that edit would make the contract unreadable ({e}). Nothing was changed.")
    })?;
    if new != old {
        let tmp = path.with_extension("toml.alder-tmp");
        std::fs::write(&tmp, &new)
            .and_then(|_| std::fs::rename(&tmp, &path))
            .map_err(|e| format!("cannot write '{}': {e}. Check permissions.", path.display()))?;
    }
    let mut u = history()?;
    if op == "undo" {
        if let Some(i) = u.iter().rposition(|(p, _)| p == &path) {
            u.remove(i);
        }
    } else if new != old {
        u.push((path.clone(), old));
        while u.len() > UNDO_LIMIT
            || (u.len() > 1 && u.iter().map(|(_, t)| t.len()).sum::<usize>() > UNDO_BYTES)
        {
            u.remove(0);
        }
    }
    state::save(UNDO_FILE, &*u);
    let depth = depth(&u, &path);
    drop(u);
    Ok(json!({
        "contract": serde_json::to_value(&c).map_err(|e| e.to_string())?,
        "issues": issues_json(&c),
        "undo_depth": depth,
    }))
}

#[derive(Debug, Clone, PartialEq)]
enum Seg {
    Key(String),
    Idx(usize),
}

fn segments(p: Option<&Value>) -> Result<Vec<Seg>, String> {
    let a = p
        .and_then(|x| x.as_array())
        .filter(|a| !a.is_empty())
        .ok_or("bad request: 'path' must be a non-empty list")?;
    a.iter()
        .map(|s| match s {
            Value::String(k) if !k.is_empty() => Ok(Seg::Key(k.clone())),
            Value::Number(n) => n
                .as_u64()
                .map(|i| Seg::Idx(i as usize))
                .ok_or("bad request: index must be a whole number".to_string()),
            _ => Err("bad request: path entries are names or indexes".to_string()),
        })
        .collect()
}

fn scalar(v: &Value) -> Result<TV, String> {
    Ok(match v {
        Value::Bool(b) => TV::from(*b),
        Value::String(s) => TV::from(s.as_str()),
        Value::Number(n) => match n.as_i64() {
            Some(i) if n.is_i64() => TV::from(i),
            _ => TV::from(n.as_f64().ok_or("number out of range")?),
        },
        Value::Array(a) => {
            let mut arr = Array::new();
            for x in a {
                arr.push(scalar(x)?);
            }
            TV::Array(arr)
        }
        Value::Object(o) => {
            let mut t = InlineTable::new();
            for (k, x) in o {
                if !x.is_null() {
                    t.insert(k, scalar(x)?);
                }
            }
            TV::InlineTable(t)
        }
        Value::Null => return Err("null has no TOML form".into()),
    })
}

fn to_item(v: &Value) -> Result<Item, String> {
    match v {
        Value::Object(o) => {
            let mut t = Table::new();
            for (k, x) in o {
                if !x.is_null() {
                    t.insert(k, to_item(x)?);
                }
            }
            Ok(Item::Table(t))
        }
        Value::Array(a) if !a.is_empty() && a.iter().all(|x| x.is_object()) => {
            let mut aot = ArrayOfTables::new();
            for x in a {
                if let Item::Table(t) = to_item(x)? {
                    aot.push(t);
                }
            }
            Ok(Item::ArrayOfTables(aot))
        }
        _ => Ok(value(scalar(v)?)),
    }
}

fn walk<'a>(mut cur: &'a mut Item, segs: &[Seg], create: bool) -> Result<&'a mut Item, String> {
    for s in segs {
        cur = match s {
            Seg::Key(k) => {
                if create && cur.is_none() {
                    *cur = Item::Table(Table::new());
                }
                let t = cur
                    .as_table_like_mut()
                    .ok_or_else(|| format!("'{k}' is not inside a table"))?;
                if create && !t.contains_key(k) {
                    t.insert(k, Item::Table(Table::new()));
                }
                t.get_mut(k)
                    .ok_or_else(|| format!("'{k}' is not in the contract"))?
            }
            Seg::Idx(i) => cur
                .get_mut(*i)
                .ok_or_else(|| format!("row {} does not exist", i.saturating_add(1)))?,
        };
    }
    Ok(cur)
}

fn set(doc: &mut DocumentMut, segs: &[Seg], v: &Value) -> Result<(), String> {
    let (last, parents) = segs.split_last().ok_or("empty path")?;
    // The first row of a list the file does not have yet: write the list itself.
    if *last == Seg::Idx(0) && walk(doc.as_item_mut(), parents, false).is_err() {
        return set(doc, parents, &Value::Array(vec![v.clone()]));
    }
    let parent = walk(doc.as_item_mut(), parents, true)?;
    match last {
        Seg::Key(k) => {
            if v.is_null() {
                return remove(doc, segs);
            }
            let item = to_item(v)?;
            let t = parent
                .as_table_like_mut()
                .ok_or_else(|| format!("'{k}' is not inside a table"))?;
            // Keep the comment and layout of an existing scalar when only its value changes.
            if let (Some(Item::Value(old)), Item::Value(new)) = (t.get_mut(k), &item) {
                let dec = old.decor().clone();
                let mut nv = new.clone();
                *nv.decor_mut() = dec;
                *old = nv;
            } else {
                t.insert(k, item);
            }
            Ok(())
        }
        Seg::Idx(i) => {
            if let Some(a) = parent.as_array_mut() {
                if *i < a.len() {
                    a.replace(*i, scalar(v)?);
                    return Ok(());
                }
                if *i == a.len() {
                    a.push(scalar(v)?);
                    return Ok(());
                }
            }
            if let Some(aot) = parent.as_array_of_tables_mut() {
                if let (Item::Table(t), true) = (to_item(v)?, *i == aot.len()) {
                    aot.push(t);
                    return Ok(());
                }
            }
            Err(format!("row {} does not exist", i.saturating_add(1)))
        }
    }
}

fn remove(doc: &mut DocumentMut, segs: &[Seg]) -> Result<(), String> {
    let (last, parents) = segs.split_last().ok_or("empty path")?;
    // Do not create tables just to delete something from them.
    let parent = walk(doc.as_item_mut(), parents, false);
    let Ok(parent) = parent else { return Ok(()) };
    match last {
        Seg::Key(k) => {
            if let Some(t) = parent.as_table_like_mut() {
                t.remove(k);
            }
        }
        Seg::Idx(i) => {
            if let Some(a) = parent.as_array_mut() {
                if *i < a.len() {
                    a.remove(*i);
                }
            } else if let Some(a) = parent.as_array_of_tables_mut() {
                if *i < a.len() {
                    a.remove(*i);
                }
            }
        }
    }
    Ok(())
}
