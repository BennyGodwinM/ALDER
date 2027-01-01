//! The Analyses screen and the extra analyses of the report: every `alder` load command, run by
//! the same code as the command line. The commands live in `alder-cli`, which depends on this
//! crate, so the program hands the interface an [`Engine`].
//!
//! `GET /api/analyses` lists the commands and their forms, `GET
//! /api/analyses/example/<command>/<field>` returns a SYNTHETIC example file and `POST
//! /api/analyses/run` takes `{command, values, files: {key: {name, text}}}`.

pub mod forms;

use alder_core::contract::Contract;
use alder_core::manifest::ExtraInput;
use alder_report::{Analysis, Coverage};
use forms::{Field, Kind, Tool, TOOLS};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// What a run adds to a report.
#[derive(Default)]
pub struct Collected {
    pub analyses: Vec<Analysis>,
    pub coverage: Vec<Coverage>,
    pub extra_inputs: Vec<ExtraInput>,
}

pub struct EngineInput<'a> {
    pub contract: Option<&'a Contract>,
    /// Empty when no project is open.
    pub contract_path: &'a str,
    /// Also run every command that needs only the contract, as `alder report` does.
    pub automatic: bool,
    /// (command, arguments without the contract path).
    pub requests: &'a [(String, Vec<String>)],
    /// The folder the file arguments are relative to.
    pub base: &'a Path,
}

pub type Engine = fn(&EngineInput) -> Collected;

/// Why a request cannot be run: the field at fault, if one is, and the message.
pub struct BadInput {
    pub field: Option<String>,
    pub message: String,
}

fn bad(field: &Field, message: impl Into<String>) -> BadInput {
    BadInput {
        field: Some(field.key.into()),
        message: message.into(),
    }
}

pub fn tool(command: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.command == command)
}

/// The list the screen builds its forms from. `easa`: the open project is on a CS basis.
pub fn list(easa: bool) -> Value {
    let tools: Vec<Value> = TOOLS
        .iter()
        .map(|t| {
            let fields: Vec<Value> = t
                .fields
                .iter()
                .map(|f| {
                    let mut v = json!({"key": f.key, "label": f.label, "required": f.required, "hint": f.hint});
                    match f.kind {
                        Kind::Number => v["type"] = json!("num"),
                        Kind::Text => v["type"] = json!("text"),
                        Kind::Switch => v["type"] = json!("switch"),
                        Kind::List => v["type"] = json!("list"),
                        Kind::Choice(o) => {
                            v["type"] = json!("choice");
                            v["options"] = json!(o);
                        }
                        Kind::File { accept, example, .. } => {
                            v["type"] = json!("file");
                            v["accept"] = json!(accept);
                            v["example"] = json!(example.is_some());
                        }
                    }
                    v
                })
                .collect();
            let basis = if easa {
                alder_core::basis::cs_text(t.basis)
            } else {
                t.basis.to_string()
            };
            json!({"command": t.command, "name": t.name, "group": t.group, "basis": basis,
                   "project": t.project, "fields": fields})
        })
        .collect();
    json!({ "tools": tools })
}

pub fn example(command: &str, key: &str) -> Result<Value, String> {
    let found = tool(command).and_then(|t| t.fields.iter().find(|f| f.key == key));
    match found.map(|f| f.kind) {
        Some(Kind::File {
            example: Some((path, text)),
            ..
        }) => Ok(json!({"name": path.rsplit('/').next(), "text": text})),
        _ => Err("Unknown example. Reload the page.".into()),
    }
}

/// A command line built from a request, with the files it reads.
pub struct Built {
    pub command: String,
    pub args: Vec<String>,
    /// (file name, text), relative names used in `args`.
    pub files: Vec<(String, String)>,
}

fn file_name(given: &str, key: &str, taken: &[(String, String)]) -> String {
    let base = given.rsplit(['/', '\\']).next().unwrap_or("");
    let mut name: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "._-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() || name.starts_with(['.', '-']) {
        name = format!("{key}.txt");
    }
    while taken.iter().any(|(n, _)| *n == name) {
        name = format!("{key}_{name}");
    }
    name
}

/// Check a request against the command's form and build its arguments. Positional files come
/// first, as the form lists them.
pub fn build(request: &Value) -> Result<Built, BadInput> {
    let command = request["command"].as_str().unwrap_or_default();
    let Some(t) = tool(command) else {
        return Err(BadInput {
            field: None,
            message: "Unknown analysis. Reload the page.".into(),
        });
    };
    let mut args = Vec::new();
    let mut flags = Vec::new();
    let mut files: Vec<(String, String)> = Vec::new();
    for f in t.fields {
        let missing = || bad(f, format!("{} is needed.", f.label));
        if let Kind::File { positional, .. } = f.kind {
            let v = &request["files"][f.key];
            let Some(text) = v["text"].as_str().filter(|x| !x.trim().is_empty()) else {
                if f.required {
                    return Err(missing());
                }
                continue;
            };
            let name = file_name(v["name"].as_str().unwrap_or_default(), f.key, &files);
            if positional {
                args.push(name.clone());
            } else {
                flags.push(format!("--{}", f.key));
                flags.push(name.clone());
            }
            files.push((name, text.to_string()));
            continue;
        }
        let v = &request["values"][f.key];
        if matches!(f.kind, Kind::Switch) {
            if v.as_bool() == Some(true) {
                flags.push(format!("--{}", f.key));
            }
            continue;
        }
        let raw = match v {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        let given: Vec<&str> = if matches!(f.kind, Kind::List) {
            raw.lines()
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .collect()
        } else {
            Some(raw.trim())
                .filter(|x| !x.is_empty())
                .into_iter()
                .collect()
        };
        if given.is_empty() && f.required {
            return Err(missing());
        }
        for value in given {
            if value.starts_with("--") {
                return Err(bad(f, "A value cannot start with --."));
            }
            match f.kind {
                Kind::Number if !value.parse::<f64>().is_ok_and(f64::is_finite) => {
                    return Err(bad(f, "Enter a number."));
                }
                Kind::Choice(o) if !o.iter().any(|(id, _)| *id == value) => {
                    return Err(bad(f, "Choose one of the listed values."));
                }
                _ => {}
            }
            flags.push(format!("--{}", f.key));
            flags.push(value.to_string());
        }
    }
    args.extend(flags);
    Ok(Built {
        command: command.to_string(),
        args,
        files,
    })
}

/// A folder for one run's input files, removed when dropped.
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Write the files of `built` into a fresh folder.
    pub fn new(built: &[Built]) -> Result<Scratch, String> {
        let root = crate::state::scratch_dir();
        let dir = root.join(format!("alder-run-{}", crate::app::random_hex(8)));
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(&dir)?;
            for (i, b) in built.iter().enumerate() {
                let sub = dir.join(i.to_string());
                std::fs::create_dir_all(&sub)?;
                for (name, text) in &b.files {
                    std::fs::write(sub.join(name), text)?;
                }
            }
            Ok(())
        };
        let made = Scratch(dir.clone());
        write().map_err(|e| {
            format!("Could not store the input files ({e}). Free some space and try again.")
        })?;
        Ok(made)
    }

    /// The requests with their file arguments pointing into this folder.
    pub fn requests(&self, built: &[Built]) -> Vec<(String, Vec<String>)> {
        built
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let args = b
                    .args
                    .iter()
                    .map(|a| {
                        if b.files.iter().any(|(n, _)| n == a) {
                            format!("{i}/{a}")
                        } else {
                            a.clone()
                        }
                    })
                    .collect();
                (b.command.clone(), args)
            })
            .collect()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `POST /api/analyses/run`.
pub fn run(engine: Engine, contract_path: Option<&Path>, body: &[u8]) -> Result<Value, String> {
    let request: Value = serde_json::from_slice(body).map_err(|e| format!("bad request: {e}"))?;
    let built = match build(&request) {
        Ok(b) => b,
        Err(e) => return Ok(json!({"state": "bad_input", "field": e.field, "error": e.message})),
    };
    let needs_project = tool(&built.command).is_some_and(|t| t.project);
    if needs_project && contract_path.is_none() {
        return Ok(json!({"state": "empty"}));
    }
    let path = contract_path
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let built = [built];
    let scratch = Scratch::new(&built)?;
    let got = engine(&EngineInput {
        contract: None,
        contract_path: &path,
        automatic: false,
        requests: &scratch.requests(&built),
        base: scratch.path(),
    });
    let mut analyses = got.analyses;
    for a in &mut analyses {
        // the command line as the user would type it, without the scratch folder
        a.command = a.command.replace(" 0/", " ");
    }
    Ok(json!({"state": "ok", "analyses": analyses}))
}
