//! Using a plugin in a run: find it, check it, evaluate its envelope and checks against a
//! contract, and label the result so no one mistakes it for a regulation.

use crate::expr::{self, Env, Val};
use crate::load::{load_dir, Plugin};
use crate::units::parse_unit;
use crate::validate::{validate, INPUTS};
use alder_core::atmosphere::RHO0;
use alder_core::contract::{
    Contract, Issue, PluginRef, Severity, SpecialFactor, SurfaceKind, SPECIAL_FACTOR_CLASSES,
};
use alder_core::units::G0;
use alder_core::vn::VnResult;
use alder_core::vn_user::UserLimits;
use std::path::{Path, PathBuf};

fn issue(
    sev: Severity,
    path: impl Into<String>,
    msg: impl Into<String>,
    act: impl Into<String>,
) -> Issue {
    Issue {
        severity: sev,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

fn err(path: impl Into<String>, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    issue(Severity::Error, path, msg, act)
}

/// Folders searched for plugins, first match wins: `<contract folder>/plugins`, the folders in
/// `ALDER_PLUGIN_PATH`, then `~/.alder/plugins`.
pub fn search_dirs(contract_path: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(d) = contract_path.parent() {
        v.push(d.join("plugins"));
    }
    if let Some(p) = std::env::var_os("ALDER_PLUGIN_PATH") {
        v.extend(std::env::split_paths(&p));
    }
    if let Some(h) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        v.push(PathBuf::from(h).join(".alder").join("plugins"));
    }
    v
}

/// Load the plugin `r` from the first folder that holds that id and version; it must validate
/// without errors and match the pinned hash if one is given.
pub fn find(r: &PluginRef, dirs: &[PathBuf]) -> Result<(Plugin, crate::sign::Trust), Vec<Issue>> {
    let path = format!("plugins[{}]", r.id);
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else {
            continue;
        };
        let mut subs: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        subs.sort();
        for sub in subs {
            if !sub.join("plugin.toml").is_file() {
                continue;
            }
            let pl = load_dir(&sub);
            let Some(m) = &pl.manifest else { continue };
            if m.plugin.id != r.id || m.plugin.version != r.version {
                continue;
            }
            let mut issues: Vec<Issue> = validate(&pl)
                .into_iter()
                .filter(|i| i.severity == Severity::Error)
                .map(|i| err(format!("{path}.{}", i.path), i.message, i.action))
                .collect();
            if let Some(h) = &r.sha256 {
                if !h.eq_ignore_ascii_case(&pl.sha256) {
                    issues.push(err(
                        &path,
                        format!("content hash is {}, but the project pins {h}", pl.sha256),
                        "The plugin changed since it was pinned. Review it, then update 'sha256' in [[plugins]].",
                    ));
                }
            }
            if issues.is_empty() {
                let store = crate::sign::load_store()
                    .map_err(|m| vec![err(&path, m, "Fix or remove the trust store.")])?;
                let t = crate::sign::trust(&pl, &store);
                match &t {
                    crate::sign::Trust::Invalid(why) => issues.push(err(
                        &path,
                        format!("invalid signature: {why}"),
                        "Do not use this plugin. Get it again from its author.",
                    )),
                    crate::sign::Trust::SignedTrusted { .. } => {}
                    _ if store.require_signed => issues.push(err(
                        &path,
                        format!(
                            "the trust policy requires a plugin signed by a trusted key, but this one is {}",
                            t.label()
                        ),
                        "Get a signed version from the author, or add the signer's key to your trust store.",
                    )),
                    _ => {}
                }
                if issues.is_empty() {
                    return Ok((pl, t));
                }
            }
            return Err(issues);
        }
    }
    Err(vec![err(
        path,
        format!("plugin {} {} was not found", r.id, r.version),
        format!(
            "Install it into one of: {}.",
            dirs.iter()
                .map(|d| d.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    )])
}

/// Aircraft inputs available from the contract, in SI.
fn inputs(c: &Contract) -> Env {
    let mut env = Env::new();
    let mut put = |k: &str, v: f64| {
        let unit = INPUTS.iter().find(|(n, _)| *n == k).map_or("1", |(_, u)| u);
        if let Ok((sc, d)) = parse_unit(unit) {
            env.insert(k.to_string(), Val::Num(v * sc, d));
        }
    };
    put("mtow_kg", c.aircraft.mtow_kg);
    put("vc_eas_ms", c.speeds.vc_eas_ms);
    put("vd_eas_ms", c.speeds.vd_eas_ms);
    let wings: Vec<_> = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .collect();
    if let Some(w0) = wings.first() {
        let s: f64 = wings.iter().map(|w| w.area_m2).sum();
        put("wing_area_m2", s);
        put("wing_span_m", w0.span_m);
        if let Some(a) = &c.aero {
            put("cl_max_clean", a.cl_max_clean);
            put("cl_alpha_per_rad", a.cl_alpha_per_rad);
            let vs1 = (2.0 * c.aircraft.mtow_kg * G0 / (RHO0 * s * a.cl_max_clean)).sqrt();
            put("vs1_eas_ms", vs1);
        }
    }
    env
}

/// What a run used, for labelling results and the manifest.
#[derive(Clone, Debug, PartialEq)]
pub struct PluginUse {
    pub id: String,
    pub version: String,
    pub sha256: String,
    pub standard: String,
    pub envelope: String,
    pub clause: String,
    pub cite: String,
    pub source_documents: Vec<String>,
    pub license: String,
    /// Signature status, e.g. `signed by X (trusted)` or `unsigned`.
    pub trust: String,
    pub loadcases: Vec<crate::model::LoadCase>,
    pub factors: Vec<crate::model::Factor>,
    /// Checks evaluated for this run: (id, clause, result, message). `None` result = not evaluated.
    pub checks: Vec<(String, String, Option<bool>, String)>,
    /// Source text of the plugin's checks, to see which factors they use.
    pub check_exprs: Vec<String>,
    /// Compute modules run for this use.
    pub compute: Vec<alder_core::manifest::PluginComputeRecord>,
}

/// Parameter values for this run: defaults, then project overrides (range-checked).
fn params(pl: &Plugin, r: &PluginRef, env: &mut Env) -> Result<(), Vec<Issue>> {
    let mut errs = Vec::new();
    for k in r.params.keys() {
        if !pl.parameters.iter().any(|p| &p.id == k) {
            errs.push(err(
                format!("plugins[{}].params.{k}", r.id),
                "the plugin has no such parameter",
                "Check the spelling against the plugin's parameters.",
            ));
        }
    }
    for p in &pl.parameters {
        let v = r.params.get(&p.id).copied().unwrap_or(p.default);
        if v < p.range[0] || v > p.range[1] {
            errs.push(err(
                format!("plugins[{}].params.{}", r.id, p.id),
                format!(
                    "{v} is outside the allowed range [{}, {}] {}",
                    p.range[0], p.range[1], p.unit
                ),
                format!("Enter a value from {} to {}.", p.range[0], p.range[1]),
            ));
            continue;
        }
        if let Ok((sc, d)) = parse_unit(&p.unit) {
            env.insert(p.id.clone(), Val::Num(v * sc, d));
        }
    }
    if errs.is_empty() {
        Ok(())
    } else {
        Err(errs)
    }
}

/// V-n limits from the project's plugin envelope.
pub fn vn_limits(
    c: &Contract,
    contract_path: &Path,
) -> Result<(UserLimits, PluginUse), Vec<Issue>> {
    let dirs = search_dirs(contract_path);
    let r = c
        .plugins
        .iter()
        .find(|r| r.envelope.is_some())
        .or(c.plugins.first())
        .ok_or_else(|| {
            vec![err(
                "plugins",
                "no plugin listed",
                "Add [[plugins]] to the contract.",
            )]
        })?;
    let (pl, trust) = find(r, &dirs)?;
    let env_id = match (&r.envelope, pl.envelopes.as_slice()) {
        (Some(id), _) => id.clone(),
        (None, [only]) => only.id.clone(),
        _ => {
            return Err(vec![err(
                format!("plugins[{}].envelope", r.id),
                "the plugin has several envelopes, so one must be named",
                "Set 'envelope' to the envelope id.",
            )])
        }
    };
    let e = pl
        .envelopes
        .iter()
        .find(|e| e.id == env_id)
        .ok_or_else(|| {
            vec![err(
                format!("plugins[{}].envelope", r.id),
                format!("the plugin has no envelope '{env_id}'"),
                "Use an envelope id the plugin declares.",
            )]
        })?;
    let mut env = inputs(c);
    params(&pl, r, &mut env)?;
    crate::validate::insert_factors(&pl, &mut env);
    let mut compute_runs = Vec::new();
    if !pl.compute.is_empty() {
        let m = &pl.manifest.as_ref().expect("validated").plugin;
        if !crate::approve::Approvals::load().is_approved(&m.id, &m.version, &pl.sha256) {
            return Err(vec![err(
                format!("plugins[{}]", r.id),
                format!(
                    "{} {} runs WebAssembly compute modules and has not been approved on this computer (content {})",
                    m.id,
                    m.version,
                    &pl.sha256[..12.min(pl.sha256.len())]
                ),
                "Review the plugin, then approve it with 'alder plugin approve <plugin folder>' or in 'alder ui'.",
            )]);
        }
        compute_runs = crate::validate::insert_compute(&pl, &mut env).map_err(|m| {
            vec![err(
                format!("plugins[{}].compute", r.id),
                m,
                "Fix the plugin or the contract inputs it needs.",
            )]
        })?;
    }
    let ev = |name: &str, t: &str, per: &str| -> Result<f64, Issue> {
        let path = format!("plugins[{}].envelope.{env_id}.{name}", r.id);
        let a = expr::parse(t).map_err(|m| err(&path, m, "Fix the plugin."))?;
        match expr::eval(&a, &env) {
            Ok(Val::Num(v, _)) => {
                let (sc, _) = parse_unit(per).unwrap_or((1.0, Default::default()));
                Ok(v / sc)
            }
            Ok(_) => Err(err(&path, "not a number", "Fix the plugin.")),
            Err(m) => Err(err(
                &path,
                m,
                "The contract lacks an input the plugin needs (see 'alder plugin validate' for the names), or the plugin is wrong.",
            )),
        }
    };
    let mut errs = Vec::new();
    let mut get = |name: &str, t: &str, per: &str| match ev(name, t, per) {
        Ok(v) => Some(v),
        Err(i) => {
            errs.push(i);
            None
        }
    };
    let n_pos = get("n_pos", &e.n_pos, "1");
    let n_neg = get("n_neg", &e.n_neg, "1");
    let n_e = get("n_vd_neg", &e.n_vd_neg, "1");
    let uc = e
        .ude_vc_fps
        .as_deref()
        .and_then(|t| get("ude_vc_fps", t, "ft/s"));
    let ud = e
        .ude_vd_fps
        .as_deref()
        .and_then(|t| get("ude_vd_fps", t, "ft/s"));
    if !errs.is_empty() {
        return Err(errs);
    }
    let checks = pl
        .checks
        .iter()
        .map(|ch| {
            let res = expr::parse(&ch.expr)
                .and_then(|a| expr::eval(&a, &env))
                .ok()
                .and_then(|v| if let Val::Bool(b) = v { Some(b) } else { None });
            (ch.id.clone(), ch.clause.clone(), res, ch.message.clone())
        })
        .collect();
    let standard = pl
        .standards
        .iter()
        .filter_map(|s| s.standard.as_ref())
        .map(|s| format!("{} rev {}", s.id, s.revision))
        .collect::<Vec<_>>()
        .join(", ");
    let m = &pl.manifest.as_ref().expect("validated").plugin;
    Ok((
        UserLimits {
            n_pos: n_pos.unwrap_or_default(),
            n_neg: n_neg.unwrap_or_default(),
            n_vd_neg: n_e.unwrap_or_default(),
            ude_vc_fps: uc,
            ude_vd_fps: ud,
            ude_vg_fps: None,
        },
        PluginUse {
            id: m.id.clone(),
            version: m.version.clone(),
            sha256: pl.sha256.clone(),
            standard,
            envelope: env_id,
            clause: e.clause.clone(),
            cite: e.cite.clone(),
            source_documents: pl
                .manifest
                .as_ref()
                .map(|m| m.provenance.source_documents.clone())
                .unwrap_or_default(),
            license: m.license.clone(),
            trust: trust.label(),
            loadcases: pl.loadcases.clone(),
            factors: pl.factors.clone(),
            checks,
            check_exprs: pl.checks.iter().map(|c| c.expr.clone()).collect(),
            compute: compute_runs,
        },
    ))
}

impl PluginUse {
    /// The run-manifest record for this plugin.
    pub fn record(&self) -> alder_core::manifest::PluginRecord {
        use alder_core::manifest::{PluginCheckRecord, PluginFactorRecord};
        let used_names: std::collections::BTreeSet<&str> = self
            .check_exprs
            .iter()
            .flat_map(|e| e.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')))
            .collect();
        alder_core::manifest::PluginRecord {
            id: self.id.clone(),
            compute: self.compute.clone(),
            version: self.version.clone(),
            sha256: self.sha256.clone(),
            standard: self.standard.clone(),
            source_documents: self.source_documents.clone(),
            license: self.license.clone(),
            trust: self.trust.clone(),
            factors: self
                .factors
                .iter()
                .map(|f| PluginFactorRecord {
                    id: f.id.clone(),
                    value: f.value,
                    applies_to: f.applies_to.clone(),
                    clause: f.clause.clone(),
                    cite: f.cite.clone(),
                    status: factor_status(f, &used_names),
                })
                .collect(),
            checks: self
                .checks
                .iter()
                .map(|(id, clause, res, _)| PluginCheckRecord {
                    id: id.clone(),
                    clause: clause.clone(),
                    result: match res {
                        Some(true) => "pass",
                        Some(false) => "fail",
                        None => "not evaluated",
                    }
                    .into(),
                })
                .collect(),
        }
    }
}

/// What a run does with a factor. `ultimate` changes the loads; fitting, joint, attachment,
/// bearing and `all` factors raise the box margin checks; any factor can be used by the
/// plugin's checks as `factor_<id>`.
fn factor_status(
    f: &crate::model::Factor,
    used_names: &std::collections::BTreeSet<&str>,
) -> String {
    let name = crate::validate::factor_name(&f.id);
    let in_check = used_names.contains(name.as_str());
    if f.id != "ultimate" && SPECIAL_FACTOR_CLASSES.contains(&f.applies_to.as_str()) {
        let mut s = String::from(
            "raises the box margin checks (alder box) where it is the highest special factor; loads are unchanged",
        );
        if in_check {
            s.push_str(&format!("; also used by a plugin check as {name}"));
        }
        return s;
    }
    if f.id == "ultimate" {
        let mut s = String::from(
            "applied: ultimate factor on limit loads (a [structure].ultimate_factor in the contract other than 1.5 overrides it)",
        );
        if in_check {
            s.push_str("; also used by a plugin check");
        }
        s
    } else if in_check {
        format!("recorded: used by a plugin check as {name}; ALDER does not apply it to loads")
    } else {
        format!("recorded: not used in this run; ALDER does not apply it to loads (available to checks as {name})")
    }
}

/// Label a user-limits V-n result as coming from the plugin.
pub fn label(r: &mut VnResult, u: &PluginUse) {
    let tag = format!("plugin {} {}", u.id, u.version);
    r.clause_set = format!("{tag} ({})", u.standard);
    for d in &mut r.diagrams {
        for p in &mut d.points {
            p.clause = format!("{tag} clause {}: {}", u.clause, u.cite);
        }
    }
    r.assumptions.remove(0);
    r.assumptions.insert(
        0,
        format!(
            "Limit load factors and gust velocities come from envelope '{}' of {tag} (sha256 {}), {}. They are declared by the plugin author and have not been verified by ALDER.",
            u.envelope, u.sha256, u.cite
        ),
    );
    r.issues.clear();
    // Plugin load cases: they name envelope points the plugin requires, with their own label and
    // citation. Those points are forced into the critical set.
    for lc in &u.loadcases {
        let Some(label) = lc
            .point
            .strip_prefix("envelope.")
            .and_then(|r| r.split_once(':'))
            .filter(|(e, _)| *e == u.envelope)
            .map(|(_, l)| l)
        else {
            continue;
        };
        let mut hit = false;
        for d in &mut r.diagrams {
            for p in d.points.iter_mut().filter(|p| p.label == label) {
                hit = true;
                p.description = format!("{} ({})", lc.name, lc.id);
                p.clause = format!("{tag} clause {}: {}", lc.clause, lc.cite);
                p.governs = true;
            }
        }
        if !hit {
            r.issues.push(issue(
                Severity::Warning,
                format!("plugin.{}.loadcase.{}", u.id, lc.id),
                format!(
                    "{tag} load case '{}' names point '{label}', which the envelope does not have",
                    lc.id
                ),
                "Use one of the points A, D, G, F, E, C+, C-, D+, D-.",
            ));
        }
    }
    r.issues.push(issue(
        Severity::Warning,
        "plugins",
        format!("envelope declared by {tag}; not verified by ALDER and not a regulatory compliance result"),
        "Check the plugin against its source document.",
    ));
    if !u.trust.ends_with("(trusted)") {
        r.issues.push(issue(
            Severity::Warning,
            "plugins",
            format!("{tag} is {}: its author is not verified", u.trust),
            "Ask the author for a package signed with a key you trust, or review the plugin yourself.",
        ));
    }
    for (id, clause, res, msg) in &u.checks {
        match res {
            Some(true) => {}
            Some(false) => r.issues.push(issue(
                Severity::Error,
                format!("plugin.{}.check.{id}", u.id),
                format!("{tag} check failed (clause {clause}): {msg}"),
                "Change the inputs or the plugin parameters so the check passes.",
            )),
            None => r.issues.push(issue(
                Severity::Warning,
                format!("plugin.{}.check.{id}", u.id),
                format!("{tag} check '{id}' could not be evaluated: the contract lacks an input it needs"),
                "Add the missing input to the contract.",
            )),
        }
    }
}

/// V-n for `cert_basis = "plugin"`.
pub fn compute_vn(c: &Contract, contract_path: &Path) -> Result<VnResult, Vec<Issue>> {
    compute_vn_with_use(c, contract_path).map(|(r, _)| r)
}

/// As [`compute_vn`], also returning what was used, for the run manifest.
pub fn compute_vn_with_use(
    c: &Contract,
    contract_path: &Path,
) -> Result<(VnResult, PluginUse), Vec<Issue>> {
    let (lim, used) = vn_limits(c, contract_path)?;
    let mut r = alder_core::vn_user::compute(c, &lim)?;
    label(&mut r, &used);
    Ok((r, used))
}

/// The plugin's ultimate factor (factor id `ultimate`), if it declares one.
pub fn ultimate_factor(pl: &Plugin) -> Option<(f64, String)> {
    pl.factors
        .iter()
        .find(|f| f.id == "ultimate")
        .map(|f| (f.value, format!("clause {}: {}", f.clause, f.cite)))
}

/// For `cert_basis = "plugin"`, hand the plugin's special factors to the margin checks and use
/// its `ultimate` factor as the ultimate factor on limit loads, unless the contract sets its own `[structure].ultimate_factor` (an explicit
/// value other than the 1.5 default wins, with a warning). A contract value equal to the 1.5
/// default cannot be told apart from "not set".
pub fn apply_factors(c: &mut Contract, contract_path: &Path) -> Vec<Issue> {
    use alder_core::contract::Structure;
    c.special_factors.clear();
    if c.aircraft.cert_basis != alder_core::contract::CertBasis::Plugin {
        return Vec::new();
    }
    let Some(r) = c
        .plugins
        .iter()
        .find(|r| r.envelope.is_some())
        .or(c.plugins.first())
    else {
        return Vec::new();
    };
    let Ok((pl, _)) = find(r, &search_dirs(contract_path)) else {
        return Vec::new(); // vn reports the problem
    };
    let id = format!("plugin {} {}", r.id, r.version);
    c.special_factors = pl
        .factors
        .iter()
        .filter(|f| f.id != "ultimate" && SPECIAL_FACTOR_CLASSES.contains(&f.applies_to.as_str()))
        .map(|f| SpecialFactor {
            id: f.id.clone(),
            applies_to: f.applies_to.clone(),
            value: f.value,
            source: format!("{id} clause {}", f.clause),
        })
        .collect();
    let Some((f, src)) = ultimate_factor(&pl) else {
        return Vec::new();
    };
    match &mut c.structure {
        Some(s)
            if (s.ultimate_factor - 1.5).abs() > 1e-12 && (s.ultimate_factor - f).abs() > 1e-12 =>
        {
            vec![issue(
                Severity::Warning,
                "structure.ultimate_factor",
                format!("the contract sets {}, which overrides the {f} declared by {id}", s.ultimate_factor),
                "Remove [structure].ultimate_factor to use the plugin's factor, or keep it knowingly.",
            )]
        }
        other => {
            match other {
                Some(s) => s.ultimate_factor = f,
                None => {
                    *other = Some(Structure {
                        ultimate_factor: f,
                        materials: Vec::new(),
                    })
                }
            }
            vec![issue(
                Severity::Warning,
                "structure.ultimate_factor",
                format!("ultimate factor {f} comes from {id}, {src}; declared by the plugin author, not verified by ALDER"),
                "Check it against the plugin's source document.",
            )]
        }
    }
}
