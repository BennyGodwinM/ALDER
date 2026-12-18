//! Welcome screen data: recent projects, starter templates, and opening or creating a contract.
//! Recent projects are kept in `recent.json` next to the user plugin folder (`~/.alder`).
//! Nothing here changes the project the server was started with; the screen shows the command
//! that opens a project.

use crate::service::Ctx;
use alder_core::contract::{validate, Contract, Severity, TEMPLATE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_RECENT: usize = 10;
const FAR23: &str = include_str!("../../../../examples/light_twin_far23.toml");
const FAR25: &str = include_str!("../../../../examples/transport_far25.toml");

/// Starter files: id, label, description, text.
pub const TEMPLATES: &[(&str, &str, &str, &str)] = &[
    (
        "far23",
        "FAR 23 light aircraft",
        "Synthetic light twin, FAR 23 normal category. Replace every number.",
        FAR23,
    ),
    (
        "far25",
        "FAR 25 transport",
        "Synthetic transport, FAR 25. Replace every number.",
        FAR25,
    ),
    (
        "blank",
        "User-defined envelope",
        "Commented starter file, the same one 'alder new' writes.",
        TEMPLATE,
    ),
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Recent {
    pub path: String,
    pub name: String,
    /// Seconds since the Unix epoch.
    pub opened: u64,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn recent_file(ctx: &Ctx) -> Option<PathBuf> {
    ctx.user_dir
        .as_ref()
        .and_then(|d| d.parent())
        .map(|p| p.join("recent.json"))
}

fn load_recent(ctx: &Ctx) -> Result<Vec<Recent>, String> {
    let Some(f) = recent_file(ctx) else {
        return Ok(vec![]);
    };
    match std::fs::read_to_string(&f) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| {
            format!(
                "The recent projects list '{}' is damaged ({e}). Delete that file to start a new list.",
                f.display()
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(format!(
            "Cannot read the recent projects list '{}': {e}. Check the folder permissions.",
            f.display()
        )),
    }
}

fn save_recent(ctx: &Ctx, list: &[Recent]) -> Result<(), String> {
    let Some(f) = recent_file(ctx) else {
        return Ok(());
    };
    if let Some(p) = f.parent() {
        std::fs::create_dir_all(p).map_err(|e| {
            format!(
                "Cannot create '{}': {e}. Check the folder permissions.",
                p.display()
            )
        })?;
    }
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    let tmp = f.with_extension("json.tmp");
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, &f))
        .map_err(|e| {
            format!(
                "Cannot write '{}': {e}. Check the folder permissions.",
                f.display()
            )
        })
}

fn remember(ctx: &Ctx, path: &Path, name: &str) -> Result<(), String> {
    let mut list = load_recent(ctx).unwrap_or_default();
    let p = path.to_string_lossy().into_owned();
    list.retain(|r| r.path != p);
    list.insert(
        0,
        Recent {
            path: p,
            name: name.to_string(),
            opened: now(),
        },
    );
    list.truncate(MAX_RECENT);
    save_recent(ctx, &list)
}

fn issue_json(i: &alder_core::contract::Issue) -> Value {
    json!({
        "severity": if i.severity == Severity::Error { "error" } else { "warning" },
        "path": i.path, "message": i.message, "action": i.action,
    })
}

/// Read and validate a contract file. Err is a user-facing sentence naming the fix.
fn check_file(path: &Path) -> Result<(Contract, Vec<Value>), String> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "Cannot read '{}': {e}. Check the path and that the file is a contract (.toml).",
            path.display()
        )
    })?;
    let c = if path.extension().is_some_and(|x| x == "json") {
        Contract::from_json_str(&text)
    } else {
        Contract::from_toml_str(&text)
    }
    .map_err(|e| {
        format!(
            "'{}': {e}. Fix the file, then open it again.",
            path.display()
        )
    })?;
    let issues: Vec<Value> = validate(&c).iter().map(issue_json).collect();
    Ok((c, issues))
}

fn open_command(path: &Path) -> String {
    let p = path.to_string_lossy();
    if p.contains(['"', ' ']) {
        format!("alder ui \"{}\"", p.replace('"', ""))
    } else {
        format!("alder ui {p}")
    }
}

/// GET /api/welcome
pub fn get(ctx: &Ctx) -> Result<Value, String> {
    let (recent, warning) = match load_recent(ctx) {
        Ok(l) => (l, None),
        Err(e) => (vec![], Some(e)),
    };
    let recent: Vec<Value> = recent
        .iter()
        .map(|r| {
            json!({"path": r.path, "name": r.name, "opened": r.opened,
                   "exists": Path::new(&r.path).is_file(), "open_command": open_command(Path::new(&r.path))})
        })
        .collect();
    let templates: Vec<Value> = TEMPLATES
        .iter()
        .map(|(id, label, about, _)| json!({"id": id, "label": label, "about": about}))
        .collect();
    Ok(json!({
        "recent": recent, "templates": templates, "warning": warning,
        "now": now(), "current": ctx.contract.as_ref().map(|c| c.to_string_lossy().into_owned()),
    }))
}

fn str_of(v: &Value, k: &str, what: &str) -> Result<String, String> {
    let s = v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim();
    if s.is_empty() {
        return Err(format!(
            "{what} is empty. Type the full path of the contract file."
        ));
    }
    Ok(s.to_string())
}

/// POST /api/welcome/open {path}: check a contract file and add it to the recent list.
pub fn open(ctx: &Ctx, v: &Value) -> Result<Value, String> {
    let path = PathBuf::from(str_of(v, "path", "The path")?);
    let (c, issues) = check_file(&path)?;
    let errors = issues.iter().filter(|i| i["severity"] == "error").count();
    if errors == 0 {
        remember(ctx, &path, &c.aircraft.name)?;
    }
    Ok(
        json!({"name": c.aircraft.name, "path": path, "issues": issues, "errors": errors,
              "open_command": open_command(&path)}),
    )
}

/// POST /api/welcome/new {template, path}: write a starter contract and add it to the recent list.
pub fn create(ctx: &Ctx, v: &Value) -> Result<Value, String> {
    let id = str_of(v, "template", "The template")?;
    let (_, _, _, text) = TEMPLATES
        .iter()
        .find(|t| t.0 == id)
        .ok_or("Unknown template. Choose one of the templates in the list.")?;
    let path = PathBuf::from(str_of(v, "path", "The path")?);
    if !path.extension().is_some_and(|x| x == "toml") {
        return Err(format!(
            "'{}' does not end in .toml. Name the project file like my_aircraft.toml.",
            path.display()
        ));
    }
    if path.exists() {
        return Err(format!(
            "'{}' already exists. Choose a new file name, or open the existing file.",
            path.display()
        ));
    }
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() && !p.is_dir() => {
            return Err(format!(
                "The folder '{}' does not exist. Create it first or choose another folder.",
                p.display()
            ))
        }
        _ => {}
    }
    std::fs::write(&path, text).map_err(|e| {
        format!(
            "Cannot write '{}': {e}. Choose a writable folder.",
            path.display()
        )
    })?;
    let name = Contract::from_toml_str(text)
        .map(|c| c.aircraft.name)
        .unwrap_or_else(|_| "New project".into());
    remember(ctx, &path, &name)?;
    Ok(json!({"name": name, "path": path, "open_command": open_command(&path)}))
}

/// POST /api/welcome/forget {path}: remove one entry from the recent list (the file stays).
pub fn forget(ctx: &Ctx, v: &Value) -> Result<Value, String> {
    let p = str_of(v, "path", "The path")?;
    let mut list = load_recent(ctx)?;
    list.retain(|r| r.path != p);
    save_recent(ctx, &list)?;
    Ok(json!({}))
}

/// Route a GET. None when the URL is not a welcome route.
pub fn route_get(ctx: &Ctx, url: &str) -> Option<Result<Value, String>> {
    (url == "/api/welcome").then(|| get(ctx))
}

/// Route a POST. None when the URL is not a welcome route.
pub fn route_post(ctx: &Ctx, url: &str, body: &[u8]) -> Option<Result<Value, String>> {
    let f: fn(&Ctx, &Value) -> Result<Value, String> = match url {
        "/api/welcome/open" => open,
        "/api/welcome/new" => create,
        "/api/welcome/forget" => forget,
        _ => return None,
    };
    Some(
        serde_json::from_slice(body)
            .map_err(|e| format!("bad request: {e}"))
            .and_then(|v| f(ctx, &v)),
    )
}
