//! Routes of the Report & FEA screen. They run the same library calls as `alder report` and
//! `alder fea` (alder-core loads, alder-report, alder-fea), so the files written here are the
//! files the command line writes. Nothing is invented: a part the contract cannot support is
//! listed as unavailable with the reason.

use crate::analyses::{build, Engine, EngineInput, Scratch};
use crate::api::limits;
use crate::service::Ctx;
use crate::state;
use alder_core::contract::{validate, CertBasis, Contract, Severity, SCHEMA_VERSION};
use alder_core::manifest::{ExtraInput, RunManifest};
use alder_core::{fuselage, tail, vn, wing};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Files written by the last export, so "Open last" can serve exactly those and nothing else.
static LAST: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Paths written by the last export (the Traceability screen hashes them).
pub fn last_files() -> Vec<PathBuf> {
    state::load(LAST_FILE).unwrap_or_else(|| LAST.lock().map(|l| l.clone()).unwrap_or_default())
}

const LAST_FILE: &str = "last-export.json";

pub struct Reply {
    pub status: u16,
    pub content_type: String,
    pub body: Vec<u8>,
}

fn json_reply(status: u16, v: Value) -> Reply {
    Reply {
        status,
        content_type: "application/json".into(),
        body: v.to_string().into_bytes(),
    }
}

/// Everything one run computes. Parts that cannot be computed carry their reason in `notes`.
struct Run {
    contract: Contract,
    path: PathBuf,
    manifest: RunManifest,
    loads: alder_report::LoadsResults,
    wing: Option<wing::WingLoads>,
    tail: Option<tail::TailLoads>,
    fuselage: Option<fuselage::FuselageLoads>,
    notes: Vec<String>,
    /// The limits of a `cert_basis = "none"` run, when chosen.
    chosen: Option<limits::Choice>,
}

const NO_LIMITS: &str = "No limit load factors are chosen, so the V-n envelope and the component loads are not computed. Choose them on the Load cases screen.";

/// The errors as one clause, without a final full stop: the callers close the sentence.
fn issues_text(issues: &[alder_core::contract::Issue]) -> String {
    let all = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{}: {} {}", i.path, i.message, i.action))
        .collect::<Vec<_>>()
        .join("; ");
    all.trim_end_matches('.').to_string()
}

fn load(ctx: &Ctx) -> Result<(Contract, Vec<u8>, PathBuf), String> {
    let path = ctx.contract.clone().ok_or(
        "No project is open. Start with 'alder ui <contract.toml>' to export a report.".to_string(),
    )?;
    let bytes = std::fs::read(&path).map_err(|e| {
        format!(
            "cannot read '{}': {e}. Check the path and permissions.",
            path.display()
        )
    })?;
    let text = alder_core::input::text(&bytes)
        .map_err(|e| format!("cannot read '{}': {e}", path.display()))?;
    let c = if path.extension().is_some_and(|e| e == "json") {
        Contract::from_json_str(text)
    } else {
        Contract::from_toml_str(text)
    }
    .map_err(|e| format!("{e}. Fix the contract file and reload this page."))?;
    Ok((c, bytes, path))
}

/// `query` carries the limits chosen on the Load cases screen, for `cert_basis = "none"`.
fn run(ctx: &Ctx, query: &str) -> Result<Run, String> {
    let (mut contract, bytes, path) = load(ctx)?;
    let mut notes = Vec::new();
    notes.extend(
        alder_plugin::runtime::apply_factors(&mut contract, &path)
            .iter()
            .map(|i| format!("{}: {} {}", i.path, i.message, i.action)),
    );
    let issues = validate(&contract);
    if issues.iter().any(|i| i.severity == Severity::Error) {
        return Err(format!(
            "The contract has validation errors: {}. Fix them in the Project screen or run 'alder validate'.",
            issues_text(&issues)
        ));
    }
    let mut manifest = RunManifest::new(&bytes, SCHEMA_VERSION);
    let mut loads = alder_report::LoadsResults::default();
    let none = contract.aircraft.cert_basis == CertBasis::None;
    let chosen = if none {
        limits::parse_or_message(query)?
    } else {
        None
    };
    if none && chosen.is_none() {
        // Nothing is assumed: the report says what is missing, as `alder report` does.
        notes.push(NO_LIMITS.to_string());
        return Ok(Run {
            contract,
            path,
            manifest,
            loads,
            wing: None,
            tail: None,
            fuselage: None,
            notes,
            chosen,
        });
    }
    let vn_r = if let Some(l) = &chosen {
        let used = l.used(&contract);
        manifest.extra_inputs.push(ExtraInput {
            name: "limit load factors (not in the contract)".into(),
            sha256: alder_core::manifest::sha256_hex(used.statement.as_bytes()),
        });
        loads.limits = Some(used);
        l.vn(&contract)
    } else if contract.aircraft.cert_basis == CertBasis::Plugin {
        alder_plugin::runtime::compute_vn_with_use(&contract, &path).map(|(r, used)| {
            manifest.plugins.push(used.record());
            r
        })
    } else {
        vn::compute(&contract)
    }
    .map_err(|i| format!("The V-n envelope cannot be computed: {}.", issues_text(&i)))?;
    let est = contract.provenance.iter().any(|p| {
        matches!(
            p.basis,
            alder_core::contract::Basis::Estimated | alder_core::contract::Basis::Digitised
        )
    });
    manifest
        .results
        .extend(alder_report::vn_manifest_records(&vn_r, est));
    alder_report::merge_missing(&mut loads, alder_report::from_vn(&vn_r));
    let mut wing_o = None;
    let mut tail_o = None;
    let mut fus_o = None;
    match wing::compute(&contract, &vn_r) {
        Ok(w) => {
            manifest
                .results
                .extend(alder_report::wing_manifest_records(&w, est));
            alder_report::add_wing(&mut loads, &w);
            if contract.wing_box.is_some() {
                match alder_core::wingbox::compute(&contract, &w) {
                    Ok(bx) => {
                        manifest
                            .results
                            .extend(alder_report::wing_box_manifest_records(est));
                        alder_report::add_wing_box(&mut loads, &bx);
                    }
                    Err(i) => notes.push(format!(
                        "Wing box margins are not in the report: {}.",
                        issues_text(&i)
                    )),
                }
            }
            tail_o = tail::compute(&contract, &vn_r, &w).ok();
            if !contract.tail_boxes.is_empty() {
                match tail::compute(&contract, &vn_r, &w).and_then(|t| {
                    alder_core::tailbox::compute_all(&contract, &t, w.ultimate_factor)
                }) {
                    Ok(boxes) => {
                        for bx in &boxes {
                            alder_report::add_tail_box(&mut loads, bx);
                        }
                        if contract.wing_box.is_none() {
                            manifest
                                .results
                                .extend(alder_report::wing_box_manifest_records(est));
                        }
                    }
                    Err(i) => notes.push(format!(
                        "Tail box margins are not in the report: {}.",
                        issues_text(&i)
                    )),
                }
            }
            if contract.fuselage.is_some() {
                match fuselage::compute(&contract, &w, tail_o.as_ref()) {
                    Ok(f) => {
                        if let Some(b) = &contract.fuselage_box {
                            match alder_core::fusebox::compute(&contract, b, &f) {
                                Ok(bx) => alder_report::add_fuselage_box(&mut loads, &bx),
                                Err(i) => notes.push(format!(
                                    "Fuselage margins are not in the report: {}.",
                                    issues_text(&i)
                                )),
                            }
                        }
                        manifest
                            .results
                            .extend(alder_report::fuselage_manifest_records(&f, est));
                        alder_report::add_fuselage(&mut loads, &f);
                        fus_o = Some(f);
                    }
                    Err(i) => notes.push(format!(
                        "Fuselage loads are not in the report: {}.",
                        issues_text(&i)
                    )),
                }
            }
            wing_o = Some(w);
        }
        Err(i) => notes.push(format!(
            "Wing loads are not in the report: {}.",
            issues_text(&i)
        )),
    }
    Ok(Run {
        contract,
        path,
        manifest,
        loads,
        wing: wing_o,
        tail: tail_o,
        fuselage: fus_o,
        notes,
        chosen,
    })
}

fn default_out(ctx: &Ctx) -> String {
    let dir = ctx
        .contract
        .as_ref()
        .and_then(|c| c.parent())
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    // Not `canonicalize`: on Windows it returns `\\?\C:\...`, which the page would show.
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    dir.join("alder_out").to_string_lossy().into_owned()
}

const REPORT_FORMATS: [(&str, &str); 4] = [
    ("pdf", "PDF"),
    ("html", "HTML"),
    ("md", "Markdown"),
    ("xlsx", "Excel"),
];
const FEA_TARGETS: [(&str, &str); 6] = [
    ("nastran", "Nastran BDF"),
    ("abaqus", "Abaqus INP"),
    ("ansys", "ANSYS APDL"),
    ("optistruct", "OptiStruct FEM"),
    ("calculix", "CalculiX INP"),
    ("csv", "CSV table"),
];

fn status(ctx: &Ctx, query: &str) -> Value {
    let base = json!({
        "report_formats": REPORT_FORMATS.iter().map(|(i, l)| json!({"id": i, "label": l})).collect::<Vec<_>>(),
        "default_out": default_out(ctx),
    });
    let mut v = base;
    match run(ctx, query) {
        Err(e) => {
            v["state"] = json!(if ctx.contract.is_none() {
                "empty"
            } else {
                "error"
            });
            v["error"] = json!(e);
        }
        Ok(r) => {
            let est = r.contract.provenance.iter().any(|p| {
                matches!(
                    p.basis,
                    alder_core::contract::Basis::Estimated | alder_core::contract::Basis::Digitised
                )
            });
            let report = build_report(&r, None, &Default::default());
            let sections: Vec<String> = report
                .blocks
                .iter()
                .filter_map(|b| match b {
                    alder_report::Block::Heading { level: 2, text } => Some(text.clone()),
                    _ => None,
                })
                .collect();
            let wing_sets = r
                .wing
                .as_ref()
                .and_then(|w| alder_fea::from_wing(w, &Default::default()).ok())
                .map(|m| m.sets.len())
                .unwrap_or(0);
            let none = r.contract.aircraft.cert_basis == CertBasis::None;
            let wing_why = if none && r.chosen.is_none() {
                NO_LIMITS
            } else {
                "Wing loads could not be computed; see the notes."
            };
            let tail_why = if none {
                "Tail loads need cert_basis far23, far25, cs23 or cs25; limits chosen on Load cases do not give them."
            } else {
                "The horizontal tail loads need a [longitudinal] horizontal tail in the contract."
            };
            if none {
                v["limits"] = match &r.chosen {
                    Some(l) => {
                        json!({"source": l.source(), "statement": l.used(&r.contract).statement})
                    }
                    None => json!({"source": "", "statement": NO_LIMITS}),
                };
            }
            let parts = json!([
                {"id": "wing", "label": "Wing root, elastic axis", "available": r.wing.is_some(),
                 "sets": wing_sets, "why": wing_why},
                {"id": "htail", "label": "Horizontal tail", "available": r.tail.is_some() && r.wing.is_some(),
                 "why": tail_why},
                {"id": "fuselage", "label": "Fuselage", "available": r.fuselage.is_some(),
                 "why": "The fuselage loads need a [fuselage] table in the contract."},
            ]);
            v["state"] = json!("ready");
            v["contract"] = json!(r.path.file_name().map(|n| n.to_string_lossy().into_owned()));
            v["uses_estimated_inputs"] = json!(est);
            // the missing-limits note has its own line on the report card
            v["notes"] = json!(r
                .notes
                .iter()
                .filter(|n| *n != NO_LIMITS)
                .collect::<Vec<_>>());
            v["sections"] = json!(sections);
            v["report_title"] = json!(report.cover.title);
            v["parts"] = parts;
            v["targets"] = json!(FEA_TARGETS
                .iter()
                .map(|(i, l)| json!({"id": i, "label": l, "verified": matches!(*i, "nastran" | "calculix" | "csv")}))
                .collect::<Vec<_>>());
            let last = last_files();
            v["last"] = json!(last
                .iter()
                .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .collect::<Vec<_>>());
        }
    }
    v
}

/// A text field of a request. Blank or absent means the command line default.
fn text_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// A whole-number field, blank for the default.
fn number_field<T: std::str::FromStr + std::fmt::Display>(
    v: &Value,
    key: &str,
    label: &str,
    default: T,
) -> Result<T, String> {
    let Some(s) = text_field(v, key) else {
        return Ok(default);
    };
    let n = s
        .parse()
        .map_err(|_| format!("{label} needs a whole number. Leave it blank to use {default}."))?;
    // The same limits as the flag of `alder fea`: larger ids overflow the deck's numbering.
    let flag = format!("--{}", key.replace('_', "-"));
    alder_core::input::flag(&flag, s).map_err(|e| e.replacen(&flag, label, 1))?;
    Ok(n)
}

fn build_report(
    r: &Run,
    fea: Option<Vec<alder_report::FeaExport>>,
    options: &alder_report::Options,
) -> alder_report::Report {
    let mut loads = r.loads.clone();
    if let Some(f) = fea {
        loads.fea_exports.extend(f);
    }
    alder_report::build(
        &alder_report::Input {
            contract: &r.contract,
            manifest: &r.manifest,
            results: Some(&loads),
        },
        options,
    )
}

fn out_dir(v: &Value, ctx: &Ctx) -> Result<PathBuf, String> {
    let s = v
        .get("out")
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| default_out(ctx));
    if s.contains('\0') {
        return Err("The output folder is not a valid path. Enter a folder path.".into());
    }
    let p = PathBuf::from(&s);
    if p.exists() && !p.is_dir() {
        return Err(format!(
            "'{s}' is a file, not a folder. Choose a folder for the output."
        ));
    }
    Ok(p)
}

fn describe(path: &Path) -> Value {
    let bytes = std::fs::read(path).unwrap_or_default();
    json!({
        "file": path.file_name().map(|n| n.to_string_lossy().into_owned()),
        "path": path.to_string_lossy(),
        "bytes": bytes.len(),
        "sha256": alder_core::manifest::sha256_hex(&bytes),
    })
}

fn remember(paths: &[PathBuf]) {
    if let Ok(mut l) = LAST.lock() {
        l.clear();
        l.extend(paths.iter().cloned());
    }
    state::save(LAST_FILE, &paths);
}

fn estimated(c: &Contract) -> bool {
    c.provenance.iter().any(|p| {
        matches!(
            p.basis,
            alder_core::contract::Basis::Estimated | alder_core::contract::Basis::Digitised
        )
    })
}

/// Section 12 and 13: the other load commands, as `alder report` runs them, plus the ones the
/// page asked for (`analyses`, the request bodies of the Analyses screen).
fn add_analyses(engine: Engine, r: &mut Run, v: &Value) -> Result<(), String> {
    let built = v["analyses"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|q| {
            build(q).map_err(|e| {
                format!(
                    "The analysis '{}' cannot be run: {} Open it on the Analyses screen and add it again.",
                    q["command"].as_str().unwrap_or("?"),
                    e.message
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    // Section 11, dynamic gust, as `alder report` adds it.
    if !r.contract.flexible.is_empty() && r.contract.aircraft.cert_basis.is_part25() {
        match alder_core::gust25::compute(&r.contract) {
            Ok(g) => {
                r.manifest
                    .results
                    .extend(alder_report::gust_dynamic_manifest_records(estimated(
                        &r.contract,
                    )));
                alder_report::add_gust_dynamic(&mut r.loads, &g);
            }
            Err(i) => r.notes.push(format!(
                "Dynamic gust is not in the report: {}.",
                issues_text(&i)
            )),
        }
    }
    let scratch = Scratch::new(&built)?;
    let path = r.path.to_string_lossy().into_owned();
    let got = engine(&EngineInput {
        contract: Some(&r.contract),
        contract_path: &path,
        automatic: true,
        requests: &scratch.requests(&built),
        base: scratch.path(),
    });
    r.loads.analyses = got.analyses;
    r.loads.coverage = got.coverage;
    for (i, _) in built.iter().enumerate() {
        for a in &mut r.loads.analyses {
            a.command = a.command.replace(&format!(" {i}/"), " ");
        }
        for c in &mut r.loads.coverage {
            c.command = c.command.replace(&format!(" {i}/"), " ");
        }
    }
    r.manifest.extra_inputs.extend(got.extra_inputs);
    r.manifest
        .results
        .extend(alder_report::analysis_manifest_records(
            &r.loads.analyses,
            estimated(&r.contract),
        ));
    Ok(())
}

/// The limits the page sends with a request.
fn request_limits(v: &Value) -> &str {
    v.get("limits").and_then(|x| x.as_str()).unwrap_or_default()
}

fn generate(ctx: &Ctx, engine: Option<Engine>, v: &Value) -> Result<Value, String> {
    let fmt_id = v.get("format").and_then(|x| x.as_str()).unwrap_or("pdf");
    if !REPORT_FORMATS.iter().any(|(i, _)| *i == fmt_id) {
        return Err(format!(
            "Unknown report format '{fmt_id}'. Choose PDF, HTML, Markdown or Excel."
        ));
    }
    let fmt = alder_report::Format::parse(fmt_id).ok_or("Unknown report format.")?;
    let dir = out_dir(v, ctx)?;
    let mut r = run(ctx, request_limits(v))?;
    if let Some(engine) = engine {
        add_analyses(engine, &mut r, v)?;
    }
    // `--author`, `--date` and `--title` of `alder report`.
    let options = alder_report::Options {
        author: text_field(v, "author").map(String::from),
        date: text_field(v, "date").map(String::from),
        title: text_field(v, "title").map(String::from),
        ..Default::default()
    };
    let report = build_report(&r, None, &options);
    if r.contract.aircraft.cert_basis.is_easa() {
        alder_core::basis::Cite::cite(&mut r.manifest.results);
    }
    let mut files = alder_report::write_all(&report, &dir, &[fmt])
        .map_err(|e| format!("{e}. Choose a writable output folder."))?;
    let mpath = dir.join("alder_report_manifest.json");
    std::fs::write(&mpath, r.manifest.to_json_string()).map_err(|e| {
        format!(
            "cannot write '{}': {e}. Choose a writable output folder.",
            mpath.display()
        )
    })?;
    files.push(mpath);
    remember(&files);
    Ok(json!({"files": files.iter().map(|p| describe(p)).collect::<Vec<_>>(), "notes": r.notes}))
}

fn fea(ctx: &Ctx, v: &Value) -> Result<Value, String> {
    let targets: Vec<alder_fea::Format> = v
        .get("targets")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|t| t.as_str())
                .map(|t| {
                    alder_fea::Format::parse(t).ok_or_else(|| format!("Unknown FEA target '{t}'."))
                })
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?
        .unwrap_or_default();
    if targets.is_empty() {
        return Err("Choose at least one FEA target.".into());
    }
    let part = v.get("part").and_then(|x| x.as_str()).unwrap_or("wing");
    let level = alder_fea::Level::parse(v.get("level").and_then(|x| x.as_str()).unwrap_or("limit"))
        .ok_or("The load level is limit or ultimate.")?;
    let check = v
        .get("check_model")
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    // `--segments`, `--first-node-id` and `--first-set-id` of `alder fea`.
    let defaults = alder_fea::Options::default();
    let opts = alder_fea::Options {
        level,
        segments: number_field(v, "segments", "Beam segments", defaults.segments)?,
        first_node_id: number_field(v, "first_node_id", "First node id", defaults.first_node_id)?,
        first_set_id: number_field(
            v,
            "first_set_id",
            "First load set id",
            defaults.first_set_id,
        )?,
    };
    let dir = out_dir(v, ctx)?;
    let r = run(ctx, request_limits(v))?;
    if r.contract.aircraft.cert_basis == CertBasis::None && r.chosen.is_none() {
        return Err(NO_LIMITS.into());
    }
    let w = r
        .wing
        .as_ref()
        .ok_or("Wing loads are not available, so there is nothing to export. See the notes on this screen.")?;
    let model = match part {
        "wing" => alder_fea::from_wing(w, &opts)?,
        "htail" => alder_fea::from_tail(
            &r.contract,
            r.tail
                .as_ref()
                .ok_or("The horizontal tail loads are not available for this contract.")?,
            w.ultimate_factor,
            &opts,
        )?,
        "fuselage" => alder_fea::from_fuselage(
            r.fuselage
                .as_ref()
                .ok_or("The fuselage loads are not available for this contract.")?,
            &opts,
        )?,
        other => {
            return Err(format!(
                "Unknown part '{other}'. Choose wing, htail or fuselage."
            ))
        }
    };
    let written = alder_fea::write_files(&model, &targets, &dir, check)?;
    let paths: Vec<PathBuf> = written.iter().map(|w| w.path.clone()).collect();
    remember(&paths);
    Ok(json!({
        "sets": model.sets.len(),
        "nodes": model.nodes.len(),
        "files": written.iter().map(|w| {
            let mut d = describe(&w.path);
            d["format"] = json!(w.format.id());
            d
        }).collect::<Vec<_>>(),
        "notes": model.notes,
    }))
}

pub fn get(ctx: &Ctx, url: &str) -> Reply {
    let (url, query) = url.split_once('?').unwrap_or((url, ""));
    if url == "/api/report/status" {
        return json_reply(200, status(ctx, query));
    }
    if let Some(name) = url.strip_prefix("/api/report/file/") {
        let last = last_files();
        let hit = last
            .iter()
            .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy() == name));
        let Some(p) = hit else {
            return json_reply(
                404,
                json!({"error": "That file was not written by the last export."}),
            );
        };
        return match std::fs::read(p) {
            Ok(b) => {
                let ext = p
                    .extension()
                    .map(|e| e.to_string_lossy().to_string())
                    .unwrap_or_default();
                let ct = match ext.as_str() {
                    "pdf" => "application/pdf",
                    "html" => "text/html; charset=utf-8",
                    "json" => "application/json",
                    "md" | "bdf" | "inp" | "mac" => "text/plain; charset=utf-8",
                    _ => "application/octet-stream",
                };
                Reply {
                    status: 200,
                    content_type: ct.into(),
                    body: b,
                }
            }
            Err(e) => json_reply(
                404,
                json!({"error": format!("cannot read the file: {e}. Export again.")}),
            ),
        };
    }
    json_reply(404, json!({"error": "Not found."}))
}

pub fn post(ctx: &Ctx, engine: Option<Engine>, url: &str, body: &[u8]) -> Result<Value, String> {
    let v: Value = if body.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(body).map_err(|e| format!("bad request: {e}"))?
    };
    match url {
        "/api/report/generate" => generate(ctx, engine, &v),
        "/api/report/fea" => fea(ctx, &v),
        _ => Err("Not found.".into()),
    }
}
