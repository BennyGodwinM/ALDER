//! Plugin manager logic: list installed plugins, inspect a package before installing, install,
//! pin to the project and override parameters. Nothing here runs plugin code.

use alder_core::contract::Contract;
use alder_plugin::sign::{load_store, trust, Trust, TrustStore};
use alder_plugin::{load_dir, validate, Plugin, Severity};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Largest package accepted from the browser (bytes).
pub const MAX_UPLOAD: usize = 20_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Project,
    User,
    Organisation,
}

impl Scope {
    pub fn parse(s: &str) -> Option<Scope> {
        match s {
            "project" => Some(Scope::Project),
            "user" => Some(Scope::User),
            "organisation" => Some(Scope::Organisation),
            _ => None,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Scope::Project => "Project folder",
            Scope::User => "My plugins",
            Scope::Organisation => "Organisation folder",
        }
    }
}

/// What the manager works on: an optional contract (the project) and the plugin folders.
#[derive(Clone, Debug)]
pub struct Ctx {
    pub contract: Option<PathBuf>,
    pub project_dir: Option<PathBuf>,
    pub user_dir: Option<PathBuf>,
    pub org_dirs: Vec<PathBuf>,
}

impl Ctx {
    /// Folders from the contract's folder, `ALDER_PLUGIN_PATH` and the home folder (the same
    /// places `alder vn` searches).
    pub fn from_env(contract: Option<PathBuf>) -> Ctx {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        Ctx {
            project_dir: contract
                .as_ref()
                .map(|c| c.parent().unwrap_or(Path::new(".")).join("plugins")),
            contract,
            user_dir: home.map(|h| PathBuf::from(h).join(".alder").join("plugins")),
            org_dirs: std::env::var_os("ALDER_PLUGIN_PATH")
                .map(|p| std::env::split_paths(&p).collect())
                .unwrap_or_default(),
        }
    }

    fn roots(&self) -> Vec<(Scope, PathBuf)> {
        let mut v = Vec::new();
        if let Some(d) = &self.project_dir {
            v.push((Scope::Project, d.clone()));
        }
        v.extend(
            self.org_dirs
                .iter()
                .map(|d| (Scope::Organisation, d.clone())),
        );
        if let Some(d) = &self.user_dir {
            v.push((Scope::User, d.clone()));
        }
        v
    }

    fn target(&self, s: Scope) -> Result<PathBuf, String> {
        match s {
            Scope::Project => self.project_dir.clone().ok_or(
                "No project is open. Start the interface with 'alder ui <contract.toml>' to install into a project.".to_string(),
            ),
            Scope::User => self.user_dir.clone().ok_or(
                "Cannot find your home folder. Set HOME (or USERPROFILE) or choose another location.".to_string(),
            ),
            Scope::Organisation => self.org_dirs.first().cloned().ok_or(
                "No organisation folder is set. Set ALDER_PLUGIN_PATH to your organisation's plugin folder.".to_string(),
            ),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Counts {
    pub clauses: usize,
    pub parameters: usize,
    pub factors: usize,
    pub envelopes: usize,
    pub loadcases: usize,
    pub checks: usize,
    pub tests: usize,
}

#[derive(Debug, Serialize)]
pub struct TrustInfo {
    /// unsigned, invalid, signed_untrusted or signed_trusted
    pub kind: &'static str,
    pub label: String,
}

#[derive(Debug, Serialize)]
pub struct IssueOut {
    pub severity: &'static str,
    pub path: String,
    pub message: String,
    pub action: String,
}

#[derive(Debug, Serialize)]
pub struct ParamOut {
    pub id: String,
    pub unit: String,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub clause: String,
    /// The project's override, if the plugin is pinned and sets one.
    pub value: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Used {
    /// not_used, pinned or hash_mismatch
    pub state: &'static str,
    pub pinned_sha256: Option<String>,
}

/// A sandboxed WebAssembly module the plugin asks to run (Tier 3).
#[derive(Debug, Serialize)]
pub struct ComputeOut {
    pub id: String,
    pub module: String,
    pub source: Option<String>,
    pub bytes: usize,
    pub inputs: Vec<String>,
    /// `id (unit)` for each output.
    pub outputs: Vec<String>,
    pub fuel: u64,
    pub memory_kib: u32,
}

#[derive(Debug, Serialize)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    pub license: String,
    pub author: String,
    pub scope: Scope,
    pub source: &'static str,
    pub sha256: String,
    pub trust: TrustInfo,
    pub counts: Counts,
    pub tests_passed: usize,
    pub tests_total: usize,
    pub errors: usize,
    pub warnings: usize,
    pub issues: Vec<IssueOut>,
    pub used: Used,
    pub parameters: Vec<ParamOut>,
    pub update: Option<String>,
    pub compute: Vec<ComputeOut>,
    /// True when this exact id, version and content hash was approved on this computer.
    /// Meaningful only when `compute` is not empty.
    pub compute_approved: bool,
}

#[derive(Serialize)]
pub struct Summary {
    pub plugins: Vec<Installed>,
    pub project: Option<String>,
    pub pinned_errors: usize,
    pub failing_tests: usize,
    pub pinned_loadcases: usize,
    pub contract_version: &'static str,
    pub can_install: Vec<Scope>,
    pub require_signed: bool,
    pub trust_store_error: Option<String>,
}

fn trust_info(t: &Trust) -> TrustInfo {
    TrustInfo {
        kind: match t {
            Trust::Unsigned => "unsigned",
            Trust::Invalid(_) => "invalid",
            Trust::SignedUntrusted { .. } => "signed_untrusted",
            Trust::SignedTrusted { .. } => "signed_trusted",
        },
        label: t.label(),
    }
}

/// A project's pins: id -> (version, sha256, parameter overrides).
type PinData = (String, Option<String>, BTreeMap<String, f64>);
type Pins = BTreeMap<String, PinData>;

fn version_key(v: &str) -> Vec<u64> {
    v.split(['.', '-', '+'])
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

fn issues_of(pl: &Plugin) -> Vec<IssueOut> {
    let mut v: Vec<IssueOut> = pl
        .read_errors
        .iter()
        .map(|(p, m, a)| IssueOut {
            severity: "error",
            path: p.clone(),
            message: m.clone(),
            action: a.clone(),
        })
        .collect();
    v.extend(validate(pl).into_iter().map(|i| IssueOut {
        severity: if i.severity == Severity::Error {
            "error"
        } else {
            "warning"
        },
        path: i.path,
        message: i.message,
        action: i.action,
    }));
    v
}

fn describe(pl: &Plugin, store: &TrustStore, scope: Scope, pins: &Pins) -> Option<Installed> {
    let m = pl.manifest.as_ref()?;
    let issues = issues_of(pl);
    let results = alder_plugin::validate::test_results(pl);
    let pin = pins.get(&m.plugin.id).filter(|p| p.0 == m.plugin.version);
    let used = match pin {
        None => Used {
            state: "not_used",
            pinned_sha256: None,
        },
        Some((_, Some(h), _)) if !h.eq_ignore_ascii_case(&pl.sha256) => Used {
            state: "hash_mismatch",
            pinned_sha256: Some(h.clone()),
        },
        Some((_, h, _)) => Used {
            state: "pinned",
            pinned_sha256: h.clone(),
        },
    };
    Some(Installed {
        id: m.plugin.id.clone(),
        name: m.plugin.name.clone(),
        version: m.plugin.version.clone(),
        license: m.plugin.license.clone(),
        author: m.provenance.author.clone(),
        scope,
        source: scope.label(),
        sha256: pl.sha256.clone(),
        trust: trust_info(&trust(pl, store)),
        counts: Counts {
            clauses: pl.standards.iter().map(|s| s.clause.len()).sum(),
            parameters: pl.parameters.len(),
            factors: pl.factors.len(),
            envelopes: pl.envelopes.len(),
            loadcases: pl.loadcases.len(),
            checks: pl.checks.len(),
            tests: results.len(),
        },
        tests_passed: results.iter().filter(|r| r.passed()).count(),
        tests_total: results.len(),
        errors: issues.iter().filter(|i| i.severity == "error").count(),
        warnings: issues.iter().filter(|i| i.severity == "warning").count(),
        issues,
        used,
        parameters: pl
            .parameters
            .iter()
            .map(|p| ParamOut {
                id: p.id.clone(),
                unit: p.unit.clone(),
                default: p.default,
                min: p.range[0],
                max: p.range[1],
                clause: p.clause.clone(),
                value: pin.and_then(|x| x.2.get(&p.id).copied()),
            })
            .collect(),
        update: None,
        compute: pl
            .compute
            .iter()
            .map(|(d, w)| ComputeOut {
                id: d.id.clone(),
                module: d.module.clone(),
                source: d.source.clone(),
                bytes: w.len(),
                inputs: d.inputs.clone(),
                outputs: d
                    .outputs
                    .iter()
                    .map(|o| format!("{} ({})", o.id, o.unit))
                    .collect(),
                fuel: alder_plugin::compute::fuel_of(d),
                memory_kib: alder_plugin::compute::memory_kib_of(d),
            })
            .collect(),
        compute_approved: alder_plugin::approve::Approvals::load().is_approved(
            &m.plugin.id,
            &m.plugin.version,
            &pl.sha256,
        ),
    })
}

/// Pins from the project contract: id -> (version, sha256, params).
fn pins_of(ctx: &Ctx) -> Result<Pins, String> {
    let Some(path) = &ctx.contract else {
        return Ok(BTreeMap::new());
    };
    let text = std::fs::read_to_string(path).map_err(|e| {
        format!(
            "cannot read '{}': {e}. Check the path and permissions.",
            path.display()
        )
    })?;
    if path.extension().is_some_and(|e| e == "json") {
        let c = Contract::from_json_str(&text).map_err(|e| e.to_string())?;
        return Ok(c.plugins.into_iter().map(pin_entry).collect());
    }
    let c = Contract::from_toml_str(&text).map_err(|e| format!("{e}. Fix the contract file."))?;
    Ok(c.plugins.into_iter().map(pin_entry).collect())
}

fn pin_entry(r: alder_core::contract::PluginRef) -> (String, PinData) {
    (r.id, (r.version, r.sha256, r.params))
}

/// Everything the Plugins screen shows.
pub fn summary(ctx: &Ctx) -> Summary {
    let (store, trust_store_error) = match load_store() {
        Ok(s) => (s, None),
        Err(e) => (TrustStore::default(), Some(e)),
    };
    let (pins, pin_err) = match pins_of(ctx) {
        Ok(p) => (p, None),
        Err(e) => (BTreeMap::new(), Some(e)),
    };
    let mut plugins: Vec<Installed> = Vec::new();
    for (scope, dir) in ctx.roots() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut subs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        subs.sort();
        for sub in subs {
            if sub.join("plugin.toml").is_file() {
                if let Some(i) = describe(&load_dir(&sub), &store, scope, &pins) {
                    plugins.push(i);
                }
            }
        }
    }
    let latest: BTreeMap<String, String> = plugins.iter().fold(BTreeMap::new(), |mut m, p| {
        let e = m.entry(p.id.clone()).or_insert_with(|| p.version.clone());
        if version_key(&p.version) > version_key(e) {
            *e = p.version.clone();
        }
        m
    });
    for p in &mut plugins {
        if latest[&p.id] != p.version {
            p.update = Some(latest[&p.id].clone());
        }
    }
    let pinned: Vec<&Installed> = plugins
        .iter()
        .filter(|p| p.used.state != "not_used")
        .collect();
    let mut s = Summary {
        pinned_errors: pinned.iter().map(|p| p.errors).sum(),
        failing_tests: pinned.iter().map(|p| p.tests_total - p.tests_passed).sum(),
        pinned_loadcases: pinned.iter().map(|p| p.counts.loadcases).sum(),
        project: ctx
            .contract
            .as_ref()
            .and_then(|c| c.file_name())
            .map(|n| n.to_string_lossy().into_owned()),
        contract_version: alder_core::contract::SCHEMA_VERSION,
        can_install: [Scope::Project, Scope::User, Scope::Organisation]
            .into_iter()
            .filter(|s| ctx.target(*s).is_ok())
            .collect(),
        require_signed: store.require_signed,
        trust_store_error: trust_store_error.or(pin_err),
        plugins: Vec::new(),
    };
    s.plugins = plugins;
    s
}

#[derive(Debug, Serialize)]
pub struct CheckRow {
    pub check: String,
    /// ok, warning or error
    pub result: &'static str,
    pub detail: String,
}

#[derive(Serialize, Debug)]
pub struct Inspection {
    pub token: String,
    pub file_name: String,
    pub package_sha256: String,
    pub plugin: Option<Installed>,
    pub rows: Vec<CheckRow>,
    /// passed, warnings or failed
    pub verdict: &'static str,
    pub blocked_by_policy: Option<String>,
    pub already_installed: Vec<Scope>,
}

fn hex_sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// Unpack `bytes` into a scratch folder, check it and describe the result. Nothing is installed.
pub fn inspect(
    ctx: &Ctx,
    file_name: &str,
    bytes: &[u8],
    token: String,
) -> Result<Inspection, String> {
    if bytes.len() > MAX_UPLOAD {
        return Err("The file is larger than 20 MB. It is not a valid plugin package.".into());
    }
    let scratch = scratch_dir(&token)?;
    let pkg = scratch.join("package.alderplugin");
    let unpacked = scratch.join("unpacked");
    let result = (|| {
        std::fs::write(&pkg, bytes).map_err(|e| format!("cannot write a scratch file: {e}"))?;
        // Name the file the user chose, not the scratch copy of it.
        alder_plugin::package::extract(&pkg, &unpacked)
            .map_err(|e| e.replace(&pkg.display().to_string(), file_name))?;
        let pl = load_dir(&unpacked);
        let (store, _) = match load_store() {
            Ok(s) => (s, None::<String>),
            Err(e) => return Err(format!("{e}. Fix the trust store, then try again.")),
        };
        let issues = issues_of(&pl);
        let results = alder_plugin::validate::test_results(&pl);
        let t = trust(&pl, &store);
        let mut rows = Vec::new();
        let read = pl.read_errors.len();
        rows.push(CheckRow {
            check: "Manifest and files read".into(),
            result: if read == 0 { "ok" } else { "error" },
            detail: if read == 0 {
                "ok".into()
            } else {
                pl.read_errors
                    .iter()
                    .map(|(p, m, a)| format!("{p}: {m}. {a}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            },
        });
        for (sev, name) in [
            ("error", "Rules (citations, units, expressions)"),
            ("warning", "Warnings"),
        ] {
            let list: Vec<&IssueOut> = issues
                .iter()
                .skip(read)
                .filter(|i| i.severity == sev)
                .collect();
            if sev == "warning" && list.is_empty() {
                continue;
            }
            rows.push(CheckRow {
                check: name.into(),
                result: if list.is_empty() {
                    "ok"
                } else if sev == "error" {
                    "error"
                } else {
                    "warning"
                },
                detail: if list.is_empty() {
                    "ok".into()
                } else {
                    list.iter()
                        .map(|i| format!("{}: {}. {}", i.path, i.message, i.action))
                        .collect::<Vec<_>>()
                        .join(" ")
                },
            });
        }
        let passed = results.iter().filter(|r| r.passed()).count();
        rows.push(CheckRow {
            check: format!("Golden tests ({passed} of {})", results.len()),
            result: if passed == results.len() {
                "ok"
            } else {
                "error"
            },
            detail: if results.is_empty() {
                "none".into()
            } else if passed == results.len() {
                "pass".into()
            } else {
                "fail".into()
            },
        });
        if !pl.compute.is_empty() {
            rows.push(CheckRow {
                check: "Runs code".into(),
                result: "warning",
                detail: format!(
                    "Contains {} sandboxed WebAssembly module(s): {}. It cannot be used in a project until you approve the code on the Plugins screen.",
                    pl.compute.len(),
                    pl.compute.iter().map(|(d, _)| d.id.as_str()).collect::<Vec<_>>().join(", ")
                ),
            });
        }
        let (sig_res, sig_detail) = match &t {
            Trust::Unsigned => ("warning", "none. Author cannot be identified.".to_string()),
            Trust::Invalid(why) => ("error", format!("invalid: {why}.")),
            Trust::SignedUntrusted { signer } => (
                "warning",
                format!("signed by {signer}, but the key is not in your trust store."),
            ),
            Trust::SignedTrusted { signer } => ("ok", format!("signed by {signer} (trusted).")),
        };
        rows.push(CheckRow {
            check: "Signature".into(),
            result: sig_res,
            detail: sig_detail,
        });
        let blocked_by_policy = (store.require_signed && !matches!(t, Trust::SignedTrusted { .. }))
            .then(|| {
                "Your trust policy requires a plugin signed by a trusted key. Get a signed version from the author, or add the signer's key to your trust store.".to_string()
            });
        let verdict = if rows.iter().any(|r| r.result == "error") {
            "failed"
        } else if rows.iter().any(|r| r.result == "warning") {
            "warnings"
        } else {
            "passed"
        };
        let mut already = Vec::new();
        if let Some(m) = &pl.manifest {
            for (scope, dir) in ctx.roots() {
                if dir
                    .join(format!("{}-{}", m.plugin.id, m.plugin.version))
                    .exists()
                    && !already.contains(&scope)
                {
                    already.push(scope);
                }
            }
        }
        let plugin = describe(&pl, &store, Scope::Project, &BTreeMap::new());
        Ok(Inspection {
            token: token.clone(),
            file_name: file_name.to_string(),
            package_sha256: hex_sha256(bytes),
            plugin,
            rows,
            verdict,
            blocked_by_policy,
            already_installed: already,
        })
    })();
    let _ = std::fs::remove_dir_all(&unpacked);
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&scratch);
    }
    result
}

fn scratch_dir(token: &str) -> Result<PathBuf, String> {
    if token.len() != 32 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("Invalid upload id. Choose the file again.".into());
    }
    // `ALDER_SCRATCH_DIR`: the browser build (WASI has no temp_dir, and std panics asking for it).
    let base = std::env::var_os("ALDER_SCRATCH_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let d = base.join(format!("alder-ui-{token}"));
    std::fs::create_dir_all(&d).map_err(|e| format!("cannot create a scratch folder: {e}"))?;
    Ok(d)
}

/// Install the package kept from `inspect(token)` into the chosen location. Refuses a package
/// that failed inspection or that the trust policy blocks. Returns the installed folder name.
pub fn install(ctx: &Ctx, token: &str, scope: Scope) -> Result<String, String> {
    let scratch = scratch_dir(token)?;
    let pkg = scratch.join("package.alderplugin");
    if !pkg.is_file() {
        return Err("This upload is no longer available. Choose the file again.".into());
    }
    let bytes = std::fs::read(&pkg).map_err(|e| e.to_string())?;
    let insp = inspect(ctx, "package.alderplugin", &bytes, token.to_string())?;
    if insp.verdict == "failed" {
        return Err(
            "The plugin failed validation. Fix the errors listed, then install again.".into(),
        );
    }
    if let Some(why) = insp.blocked_by_policy {
        return Err(why);
    }
    let dest = ctx.target(scope)?;
    let (path, _) = alder_plugin::package::install(&pkg, &dest)?;
    let _ = std::fs::remove_dir_all(&scratch);
    Ok(path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default())
}

/// Discard a kept upload.
pub fn cancel(token: &str) {
    if let Ok(d) = scratch_dir(token) {
        let _ = std::fs::remove_dir_all(d);
    }
}

fn open_contract(ctx: &Ctx) -> Result<(PathBuf, toml_edit::DocumentMut), String> {
    let path = ctx.contract.clone().ok_or(
        "No project is open. Start the interface with 'alder ui <contract.toml>'.".to_string(),
    )?;
    if path.extension().is_some_and(|e| e == "json") {
        return Err(
            "This contract is JSON; it is edited by the JSON path. Reload the page and try again."
                .into(),
        );
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read '{}': {e}. Check the path.", path.display()))?;
    let doc = text
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| format!("the contract is not valid TOML: {e}. Fix the file."))?;
    Ok((path, doc))
}

fn save_contract(path: &Path, doc: &toml_edit::DocumentMut) -> Result<(), String> {
    let text = doc.to_string();
    // Never write a contract the validator would not parse.
    Contract::from_toml_str(&text).map_err(|e| {
        format!("the edit would make the contract invalid ({e}). Nothing was changed.")
    })?;
    std::fs::write(path, text)
        .map_err(|e| format!("cannot write '{}': {e}. Check permissions.", path.display()))
}

fn find_installed(ctx: &Ctx, id: &str, version: &str) -> Option<Plugin> {
    ctx.roots().into_iter().find_map(|(_, dir)| {
        let rd = std::fs::read_dir(dir).ok()?;
        let mut subs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        subs.sort();
        subs.into_iter()
            .filter(|s| s.join("plugin.toml").is_file())
            .map(|s| load_dir(&s))
            .find(|p| {
                p.manifest
                    .as_ref()
                    .is_some_and(|m| m.plugin.id == id && m.plugin.version == version)
            })
    })
}

/// Approve (or withdraw approval of) the compute modules of an installed plugin version. The
/// approval is for the content hash read from disk now, so a plugin changed after review needs
/// approving again.
pub fn set_compute_approval(
    ctx: &Ctx,
    id: &str,
    version: &str,
    approve: bool,
) -> Result<(), String> {
    let pl = find_installed(ctx, id, version).ok_or_else(|| {
        format!("{id} {version} is not installed. Reload the page and try again.")
    })?;
    if pl.compute.is_empty() {
        return Err("This plugin has no code to approve.".into());
    }
    let mut a = alder_plugin::approve::Approvals::load();
    if approve {
        if let Some(i) = alder_plugin::validate(&pl)
            .into_iter()
            .find(|i| i.severity == alder_plugin::Severity::Error)
        {
            return Err(format!(
                "Fix the validation errors before approving the code: {}: {}. {}",
                i.path, i.message, i.action
            ));
        }
        a.approve(id, version, &pl.sha256)
    } else {
        a.revoke(id, version)
    }
    .map_err(|e| format!("{e}. Check that the folder is writable, then try again."))
}

/// Add `[[plugins]]` for an installed plugin (pinned by version and content hash). Any other
/// version of the same plugin already pinned is replaced, keeping its parameter overrides out.
pub fn pin(ctx: &Ctx, id: &str, version: &str) -> Result<(), String> {
    let pl = find_installed(ctx, id, version)
        .ok_or_else(|| format!("plugin {id} {version} is not installed. Install it first."))?;
    if is_json(ctx) {
        return pin_json(ctx, id, version, &pl.sha256);
    }
    let (path, mut doc) = open_contract(ctx)?;
    let arr = doc
        .entry("plugins")
        .or_insert_with(|| toml_edit::Item::ArrayOfTables(toml_edit::ArrayOfTables::new()))
        .as_array_of_tables_mut()
        .ok_or("'plugins' in the contract is not a list of tables. Fix the contract file.")?;
    let mut keep: Vec<usize> = Vec::new();
    for (i, t) in arr.iter().enumerate() {
        if t.get("id").and_then(|v| v.as_str()) != Some(id) {
            keep.push(i);
        }
    }
    let mut kept = toml_edit::ArrayOfTables::new();
    for i in keep {
        if let Some(t) = arr.get(i) {
            kept.push(t.clone());
        }
    }
    let mut t = toml_edit::Table::new();
    t["id"] = toml_edit::value(id);
    t["version"] = toml_edit::value(version);
    t["sha256"] = toml_edit::value(pl.sha256.as_str());
    kept.push(t);
    *arr = kept;
    save_contract(&path, &doc)
}

/// Remove the project's pin of a plugin.
pub fn unpin(ctx: &Ctx, id: &str) -> Result<(), String> {
    if is_json(ctx) {
        return unpin_json(ctx, id);
    }
    let (path, mut doc) = open_contract(ctx)?;
    let Some(arr) = doc
        .get_mut("plugins")
        .and_then(|i| i.as_array_of_tables_mut())
    else {
        return Err(format!("{id} is not pinned in this project."));
    };
    let mut kept = toml_edit::ArrayOfTables::new();
    let mut found = false;
    for t in arr.iter() {
        if t.get("id").and_then(|v| v.as_str()) == Some(id) {
            found = true;
        } else {
            kept.push(t.clone());
        }
    }
    if !found {
        return Err(format!("{id} is not pinned in this project."));
    }
    if kept.is_empty() {
        doc.remove("plugins");
    } else {
        *arr = kept;
    }
    save_contract(&path, &doc)
}

/// Set (or with `None` clear) a parameter override of a pinned plugin, within the plugin's range.
pub fn set_param(ctx: &Ctx, id: &str, param: &str, value: Option<f64>) -> Result<(), String> {
    let version = pins_of(ctx)?.get(id).map(|p| p.0.clone()).ok_or_else(|| {
        format!("{id} is not pinned in this project. Use it in this project first.")
    })?;
    if let Some(v) = value {
        let pl = find_installed(ctx, id, &version)
            .ok_or_else(|| format!("plugin {id} {version} is not installed."))?;
        let p = pl
            .parameters
            .iter()
            .find(|p| p.id == param)
            .ok_or_else(|| format!("the plugin has no parameter '{param}'."))?;
        if !v.is_finite() || v < p.range[0] || v > p.range[1] {
            return Err(format!(
                "Outside the range. Enter a value from {} to {}.",
                p.range[0], p.range[1]
            ));
        }
    }
    if is_json(ctx) {
        return set_param_json(ctx, id, param, value);
    }
    let (path, mut doc) = open_contract(ctx)?;
    let arr = doc
        .get_mut("plugins")
        .and_then(|i| i.as_array_of_tables_mut())
        .ok_or("the contract has no [[plugins]].")?;
    let t = arr
        .iter_mut()
        .find(|t| t.get("id").and_then(|v| v.as_str()) == Some(id))
        .ok_or("plugin not pinned")?;
    match value {
        Some(v) => {
            if !t.contains_key("params") {
                t["params"] = toml_edit::Item::Table(toml_edit::Table::new());
            }
            t["params"][param] = toml_edit::value(v);
        }
        None => {
            if let Some(p) = t.get_mut("params").and_then(|p| p.as_table_mut()) {
                p.remove(param);
                if p.is_empty() {
                    t.remove("params");
                }
            }
        }
    }
    save_contract(&path, &doc)
}

/// Remove an installed plugin folder. Refused for the organisation folder (its administrator owns
/// it) and for a version the project still pins, so a contract never points at a missing plugin.
pub fn remove(ctx: &Ctx, scope: Scope, id: &str, version: &str) -> Result<(), String> {
    if scope == Scope::Organisation {
        return Err(
            "This plugin is in your organisation's folder. Ask the administrator to remove it."
                .into(),
        );
    }
    if let Ok(pins) = pins_of(ctx) {
        if pins.get(id).is_some_and(|p| p.0 == version) {
            return Err(format!(
                "{id} {version} is used by this project. Choose \"Stop using in this project\" first, then remove it."
            ));
        }
    }
    let (_, root) = ctx
        .roots()
        .into_iter()
        .find(|(s, _)| *s == scope)
        .ok_or_else(|| "That plugin folder is not available.".to_string())?;
    let rd = std::fs::read_dir(&root)
        .map_err(|e| format!("cannot read '{}': {e}. Check the folder.", root.display()))?;
    for sub in rd.flatten().map(|e| e.path()) {
        if !sub.join("plugin.toml").is_file() {
            continue;
        }
        let pl = load_dir(&sub);
        if pl
            .manifest
            .as_ref()
            .is_some_and(|m| m.plugin.id == id && m.plugin.version == version)
        {
            return std::fs::remove_dir_all(&sub).map_err(|e| {
                format!(
                    "cannot remove '{}': {e}. Close programs using it and try again.",
                    sub.display()
                )
            });
        }
    }
    Err(format!(
        "plugin {id} {version} is not installed in that folder."
    ))
}

/// Switch the project's pin of `id` to another installed version. Parameter overrides carry over
/// where the new version has the parameter and the value is in its range; the names of the ones
/// that could not carry over are returned.
pub fn update(ctx: &Ctx, id: &str, version: &str) -> Result<Vec<String>, String> {
    let old = pins_of(ctx)?.get(id).map(|p| p.2.clone()).ok_or_else(|| {
        format!("{id} is not used by this project. Use it in this project first.")
    })?;
    let pl = find_installed(ctx, id, version)
        .ok_or_else(|| format!("plugin {id} {version} is not installed. Install it first."))?;
    pin(ctx, id, version)?;
    let mut dropped = Vec::new();
    for (name, v) in old {
        let ok = pl
            .parameters
            .iter()
            .any(|q| q.id == name && v >= q.range[0] && v <= q.range[1]);
        if ok {
            set_param(ctx, id, &name, Some(v))?;
        } else {
            dropped.push(name);
        }
    }
    Ok(dropped)
}

// ---------------------------------------------------------------- JSON contracts

fn is_json(ctx: &Ctx) -> bool {
    ctx.contract
        .as_ref()
        .is_some_and(|p| p.extension().is_some_and(|e| e == "json"))
}

/// Read, edit and write a JSON contract. serde_json keeps object keys sorted, so a JSON contract is
/// rewritten with sorted keys and 2-space indentation (its values are unchanged). The result must
/// parse as a contract or nothing is written.
fn edit_json(
    ctx: &Ctx,
    f: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>) -> Result<(), String>,
) -> Result<(), String> {
    let path = ctx.contract.clone().ok_or(
        "No project is open. Start the interface with 'alder ui <contract.json>'.".to_string(),
    )?;
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read '{}': {e}. Check the path.", path.display()))?;
    let mut v: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("the contract is not valid JSON: {e}. Fix the file."))?;
    let obj = v
        .as_object_mut()
        .ok_or("the contract is not a JSON object. Fix the file.")?;
    f(obj)?;
    let out = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())? + "\n";
    Contract::from_json_str(&out).map_err(|e| {
        format!("the edit would make the contract invalid ({e}). Nothing was changed.")
    })?;
    std::fs::write(&path, out)
        .map_err(|e| format!("cannot write '{}': {e}. Check permissions.", path.display()))
}

fn json_plugins(
    obj: &mut serde_json::Map<String, serde_json::Value>,
) -> Result<&mut Vec<serde_json::Value>, String> {
    obj.entry("plugins")
        .or_insert_with(|| serde_json::Value::Array(Vec::new()))
        .as_array_mut()
        .ok_or_else(|| "'plugins' in the contract is not a list. Fix the contract file.".into())
}

fn pin_json(ctx: &Ctx, id: &str, version: &str, sha256: &str) -> Result<(), String> {
    edit_json(ctx, |obj| {
        let arr = json_plugins(obj)?;
        arr.retain(|p| p.get("id").and_then(|v| v.as_str()) != Some(id));
        arr.push(serde_json::json!({"id": id, "version": version, "sha256": sha256}));
        Ok(())
    })
}

fn unpin_json(ctx: &Ctx, id: &str) -> Result<(), String> {
    edit_json(ctx, |obj| {
        let arr = json_plugins(obj)?;
        let before = arr.len();
        arr.retain(|p| p.get("id").and_then(|v| v.as_str()) != Some(id));
        if arr.len() == before {
            return Err(format!("{id} is not pinned in this project."));
        }
        if arr.is_empty() {
            obj.remove("plugins");
        }
        Ok(())
    })
}

fn set_param_json(ctx: &Ctx, id: &str, param: &str, value: Option<f64>) -> Result<(), String> {
    edit_json(ctx, |obj| {
        let arr = json_plugins(obj)?;
        let p = arr
            .iter_mut()
            .find(|p| p.get("id").and_then(|v| v.as_str()) == Some(id))
            .ok_or_else(|| {
                format!("{id} is not pinned in this project. Use it in this project first.")
            })?;
        let po = p
            .as_object_mut()
            .ok_or("a plugin entry is not an object.")?;
        match value {
            Some(v) => {
                let n = serde_json::Number::from_f64(v).ok_or("Enter a finite number.")?;
                po.entry("params")
                    .or_insert_with(|| serde_json::json!({}))
                    .as_object_mut()
                    .ok_or("'params' is not an object. Fix the contract file.")?
                    .insert(param.to_string(), serde_json::Value::Number(n));
            }
            None => {
                if let Some(m) = po.get_mut("params").and_then(|m| m.as_object_mut()) {
                    m.remove(param);
                    if m.is_empty() {
                        po.remove("params");
                    }
                }
            }
        }
        Ok(())
    })
}
