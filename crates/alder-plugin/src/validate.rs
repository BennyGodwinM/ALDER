//! Plugin rules from the design (`docs/src/plugins/design.md`, "Validation rules").
//!
//! Expressions are parsed and unit-checked, and golden tests are evaluated. Names visible to
//! expressions are the aircraft `INPUTS`, the plugin's own parameters, and its factors as
//! `factor_<id>` (dimensionless).

pub use alder_core::contract::{Issue, Severity};

use crate::compute;
use crate::expr::{self, Env, Scope, Ty, Val};
use crate::load::Plugin;
use crate::units::{parse_unit, Dim};
use crate::PLUGIN_API;
use alder_core::manifest::PluginComputeRecord;
use std::collections::{BTreeMap, BTreeSet};

/// Aircraft inputs an expression may use, with their units. Values come from the contract.
pub const INPUTS: [(&str, &str); 8] = [
    ("mtow_kg", "kg"),
    ("wing_area_m2", "m^2"),
    ("wing_span_m", "m"),
    ("vc_eas_ms", "m/s"),
    ("vd_eas_ms", "m/s"),
    ("vs1_eas_ms", "m/s"),
    ("cl_max_clean", "1"),
    ("cl_alpha_per_rad", "1"),
];

/// Allowed `outputs` of a load case.
pub const OUTPUTS: [&str; 7] = [
    "wing_root",
    "tail",
    "fuselage",
    "ground",
    "engine",
    "roll",
    "flaps",
];
/// Largest number of items of one kind.
pub const MAX_ITEMS: usize = 5000;

/// Lower-case letters, digits and `_`, starting with a letter: usable as a name in expressions.
pub(crate) fn is_ident(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The name a factor has in expressions.
pub fn compute_name(id: &str, out: &str) -> String {
    format!("compute_{id}_{out}")
}

pub fn factor_name(id: &str) -> String {
    format!("factor_{id}")
}

/// What a factor may apply to. Others are allowed with a warning (companies have their own
/// classes), but only `all` for `ultimate` takes effect in a run.
pub const FACTOR_CLASSES: [&str; 8] = [
    "all",
    "fittings",
    "castings",
    "bearings",
    "joints",
    "attachments",
    "control_systems",
    "pressurised_structure",
];

struct V(Vec<Issue>);

impl V {
    fn err(&mut self, path: impl Into<String>, msg: impl Into<String>, action: impl Into<String>) {
        self.0.push(Issue {
            severity: Severity::Error,
            path: path.into(),
            message: msg.into(),
            action: action.into(),
        });
    }
    fn warn(&mut self, path: impl Into<String>, msg: impl Into<String>, action: impl Into<String>) {
        self.0.push(Issue {
            severity: Severity::Warning,
            path: path.into(),
            message: msg.into(),
            action: action.into(),
        });
    }
}

fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))
}

fn plugin_id_ok(s: &str) -> bool {
    valid_id(s) && s.split('.').count() >= 2 && s.split('.').all(|p| !p.is_empty())
}

fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let mut it = s.split('.');
    let v = (
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    );
    it.next().is_none().then_some(v)
}

/// `>=M.N` (minor optional) satisfied by the contract schema version `M.N`.
fn contract_ok(req: &str, have: &str) -> Option<bool> {
    let r = req.strip_prefix(">=")?.trim();
    let mm = |s: &str| -> Option<(u32, u32)> {
        let mut it = s.split('.');
        Some((
            it.next()?.parse().ok()?,
            it.next().unwrap_or("0").parse().ok()?,
        ))
    };
    Some(mm(have)? >= mm(r)?)
}

fn unique<'a>(v: &mut V, kind: &str, ids: impl Iterator<Item = &'a str>) {
    let mut seen = BTreeSet::new();
    for id in ids {
        if !valid_id(id) {
            v.err(
                format!("{kind}.{id}"),
                "id may only use lower-case letters, digits, '.', '-' and '_'",
                "Rename the id.",
            );
        }
        if !seen.insert(id) {
            v.err(
                format!("{kind}.{id}"),
                "duplicate id",
                "Give every item of this kind a different id.",
            );
        }
    }
}

pub fn validate(pl: &Plugin) -> Vec<Issue> {
    let mut v = V(Vec::new());
    for (p, m, a) in &pl.read_errors {
        v.err(p.clone(), m.clone(), a.clone());
    }
    let Some(m) = &pl.manifest else { return v.0 };
    let i = &m.plugin;
    if !plugin_id_ok(&i.id) {
        v.err(
            "plugin.id",
            format!("'{}' is not a reverse-DNS id", i.id),
            "Use lower-case segments separated by dots, e.g. com.mycompany.str-001.",
        );
    }
    if i.name.trim().is_empty() {
        v.err("plugin.name", "empty", "Give the plugin a name.");
    }
    if i.license.trim().is_empty() {
        v.err(
            "plugin.license",
            "empty",
            "State the licence, e.g. proprietary.",
        );
    }
    if parse_semver(&i.version).is_none() {
        v.err(
            "plugin.version",
            format!("'{}' is not MAJOR.MINOR.PATCH", i.version),
            "Use a version such as 1.0.0.",
        );
    }
    if i.alder_plugin_api != PLUGIN_API {
        v.err(
            "plugin.alder_plugin_api",
            format!(
                "plugin is for API {}, this ALDER supports API {PLUGIN_API}",
                i.alder_plugin_api
            ),
            "Update ALDER, or the plugin, so the API versions match.",
        );
    }
    match contract_ok(&i.requires_contract, alder_core::contract::SCHEMA_VERSION) {
        None => v.err(
            "plugin.requires_contract",
            format!("'{}' is not understood", i.requires_contract),
            "Write it as >=0.10.",
        ),
        Some(false) => v.err(
            "plugin.requires_contract",
            format!(
                "needs contract {}, this ALDER has {}",
                i.requires_contract,
                alder_core::contract::SCHEMA_VERSION
            ),
            "Update ALDER.",
        ),
        Some(true) => {}
    }
    if m.provenance.source_documents.is_empty() {
        v.warn(
            "provenance.source_documents",
            "no source documents listed",
            "List the documents the requirements come from, so reports can cite them.",
        );
    }

    for (kind, n) in [
        ("parameters", pl.parameters.len()),
        ("factors", pl.factors.len()),
        ("envelopes", pl.envelopes.len()),
        ("loadcases", pl.loadcases.len()),
        ("checks", pl.checks.len()),
        ("tests", pl.tests.len()),
    ] {
        if n > MAX_ITEMS {
            v.err(
                kind,
                format!("{n} items exceed the limit of {MAX_ITEMS}"),
                "Split the plugin.",
            );
        }
    }

    let clauses: Vec<_> = pl.standards.iter().flat_map(|s| &s.clause).collect();
    if clauses.is_empty() {
        v.err(
            "standards",
            "no clauses declared",
            "Add a standard file with [[clause]] entries and list it under [content].standards.",
        );
    }
    unique(&mut v, "clause", clauses.iter().map(|c| c.id.as_str()));
    for c in &clauses {
        if c.cite.trim().is_empty() {
            v.err(
                format!("clause.{}", c.id),
                "missing citation",
                "Fill in 'cite'.",
            );
        }
    }
    let clause_ids: BTreeSet<&str> = clauses.iter().map(|c| c.id.as_str()).collect();
    let need_clause = |v: &mut V, kind: &str, id: &str, clause: &str, cite: &str| {
        if cite.trim().is_empty() {
            v.err(
                format!("{kind}.{id}"),
                "missing citation",
                "Fill in 'cite' with document, revision and section.",
            );
        }
        if !clause_ids.contains(clause) {
            v.err(
                format!("{kind}.{id}"),
                format!("refers to clause '{clause}', which is not declared"),
                "Declare the clause in a standards file or fix the id.",
            );
        }
    };

    unique(
        &mut v,
        "parameter",
        pl.parameters.iter().map(|p| p.id.as_str()),
    );
    // Names and units visible to expressions.
    let mut units: BTreeMap<String, String> = INPUTS
        .iter()
        .map(|(k, u)| (k.to_string(), u.to_string()))
        .collect();
    for p in &pl.parameters {
        if !is_ident(&p.id) {
            v.err(
                format!("parameter.{}", p.id),
                "a parameter id is used as a name in expressions, so it may only use lower-case letters, digits and '_', starting with a letter",
                "Rename it, e.g. n_pos.",
            );
        }
        if units.insert(p.id.clone(), p.unit.clone()).is_some() {
            v.err(
                format!("parameter.{}", p.id),
                "name clashes with an aircraft input or another parameter",
                "Rename the parameter.",
            );
        }
    }
    let mut scope = Scope::new();
    for (k, u) in &units {
        match parse_unit(u) {
            Ok((_, d)) => {
                scope.insert(k.clone(), d);
            }
            Err(e) => v.err(
                format!("parameter.{k}"),
                format!("unit: {e}"),
                "Use a unit such as m, ft/s, kg or 1.",
            ),
        }
    }
    // Factors are dimensionless and visible to expressions as `factor_<id>`.
    for f in &pl.factors {
        if !is_ident(&f.id) {
            v.err(
                format!("factor.{}", f.id),
                "a factor id is used as the name factor_<id> in expressions, so it may only use lower-case letters, digits and '_', starting with a letter",
                "Rename it, e.g. fitting.",
            );
            continue;
        }
        if scope.insert(factor_name(&f.id), Dim::NONE).is_some() {
            v.err(
                format!("factor.{}", f.id),
                format!("the name {} clashes with a parameter", factor_name(&f.id)),
                "Rename the parameter or the factor.",
            );
        }
    }
    // Tier 3 compute modules: their outputs are visible to expressions as `compute_<id>_<out>`.
    unique(
        &mut v,
        "compute",
        pl.compute.iter().map(|(d, _)| d.id.as_str()),
    );
    for (d, wasm) in &pl.compute {
        let at = format!("compute.{}", d.id);
        if !is_ident(&d.id) {
            v.err(
                &at,
                "a compute id is used in the names compute_<id>_<output>, so it may only use lower-case letters, digits and '_', starting with a letter",
                "Rename it, e.g. gust_alleviation.",
            );
            continue;
        }
        need_clause(&mut v, "compute", &d.id, &d.clause, &d.cite);
        if d.source.is_none() {
            v.warn(
                &at,
                "no source file listed",
                "Add 'source' so reviewers can audit what the module does.",
            );
        }
        if d.fuel.is_some_and(|f| f == 0 || f > compute::MAX_FUEL) {
            v.err(
                &at,
                format!("fuel must be from 1 to {}", compute::MAX_FUEL),
                "Lower 'fuel'.",
            );
        }
        if d.memory_kib
            .is_some_and(|m| m == 0 || m > compute::MAX_MEMORY_KIB)
        {
            v.err(
                &at,
                format!("memory_kib must be from 1 to {}", compute::MAX_MEMORY_KIB),
                "Lower 'memory_kib'.",
            );
        }
        for i in &d.inputs {
            if !units.contains_key(i) {
                v.err(
                    &at,
                    format!("input '{i}' is not an aircraft input or a parameter"),
                    "Name one of the aircraft inputs or the plugin's parameters.",
                );
            }
        }
        if d.outputs.is_empty() {
            v.err(&at, "no outputs", "List at least one [[compute.outputs]].");
        }
        for o in &d.outputs {
            let name = compute_name(&d.id, &o.id);
            match parse_unit(&o.unit) {
                Ok((_, dim)) if is_ident(&o.id) => {
                    if scope.insert(name.clone(), dim).is_some() {
                        v.err(&at, format!("the name {name} clashes with another name"), "Rename the output.");
                    }
                }
                Ok(_) => v.err(
                    &at,
                    format!("output id '{}' may only use lower-case letters, digits and '_', starting with a letter", o.id),
                    "Rename it.",
                ),
                Err(e) => v.err(&at, format!("output '{}' unit: {e}", o.id), "Use a unit such as m, kg or 1."),
            }
        }
        if !wasm.is_empty() {
            if let Err(e) = compute::check_module(d, wasm) {
                v.err(
                    &at,
                    e,
                    "Rebuild the module following the author guide's compute ABI.",
                );
            }
        }
        v.warn(
            &at,
            "compute modules need the user's explicit approval before a run uses them",
            "Users approve with 'alder plugin approve' or in 'alder ui'.",
        );
    }
    for p in &pl.parameters {
        need_clause(&mut v, "parameter", &p.id, &p.clause, &p.cite);
        if p.unit.trim().is_empty() {
            v.err(
                format!("parameter.{}", p.id),
                "no unit",
                "Give the unit, or \"1\" for a ratio.",
            );
        }
        let [lo, hi] = p.range;
        if !(lo.is_finite() && hi.is_finite() && p.default.is_finite()) || lo >= hi {
            v.err(
                format!("parameter.{}", p.id),
                "range must be two finite numbers, low below high",
                "Fix 'range'.",
            );
        } else if p.default < lo || p.default > hi {
            v.err(
                format!("parameter.{}", p.id),
                format!("default {} is outside the range [{lo}, {hi}]", p.default),
                "Change the default or widen the range.",
            );
        }
    }
    unique(&mut v, "factor", pl.factors.iter().map(|f| f.id.as_str()));
    for f in &pl.factors {
        need_clause(&mut v, "factor", &f.id, &f.clause, &f.cite);
        if !(f.value.is_finite() && f.value > 0.0) {
            v.err(
                format!("factor.{}", f.id),
                "value must be a positive number",
                "Fix 'value'.",
            );
        }
        if f.applies_to.trim().is_empty() {
            v.err(
                format!("factor.{}", f.id),
                "applies_to is empty",
                "Say what it applies to, e.g. all.",
            );
        } else if !FACTOR_CLASSES.contains(&f.applies_to.as_str()) {
            v.warn(
                format!("factor.{}", f.id),
                format!("applies_to '{}' is not one of the usual classes", f.applies_to),
                format!(
                    "Usual classes: {}. A company class is allowed; ALDER records it and checks can use factor_{}.",
                    FACTOR_CLASSES.join(", "),
                    f.id
                ),
            );
        }
        if f.id == "ultimate" {
            if f.value.is_finite() && f.value < 1.0 {
                v.err(
                    "factor.ultimate",
                    format!("the ultimate factor {} is below 1.0", f.value),
                    "An ultimate factor multiplies limit loads and cannot be below 1.0.",
                );
            }
            if f.applies_to != "all" {
                v.warn(
                    "factor.ultimate",
                    format!("the ultimate factor applies_to '{}', but ALDER applies it to all limit loads", f.applies_to),
                    "Set applies_to = \"all\", or rename the factor.",
                );
            }
        }
    }
    unique(
        &mut v,
        "envelope",
        pl.envelopes.iter().map(|e| e.id.as_str()),
    );
    for e in &pl.envelopes {
        need_clause(&mut v, "envelope", &e.id, &e.clause, &e.cite);
        let vel = parse_unit("m/s").map(|x| x.1).unwrap_or_default();
        let fields = [
            ("n_pos", Some(&e.n_pos), Dim::NONE),
            ("n_neg", Some(&e.n_neg), Dim::NONE),
            ("n_vd_neg", Some(&e.n_vd_neg), Dim::NONE),
            ("ude_vc_fps", e.ude_vc_fps.as_ref(), vel),
            ("ude_vd_fps", e.ude_vd_fps.as_ref(), vel),
        ];
        for (n, t, want) in fields {
            let Some(t) = t else { continue };
            let path = format!("envelope.{}.{n}", e.id);
            if t.trim().is_empty() {
                v.err(path, "empty", "Give a number or an expression.");
                continue;
            }
            match expr::parse(t).and_then(|a| expr::type_of(&a, &scope)) {
                Ok(Ty::Num(d)) if d == want => {}
                Ok(ty) => v.err(
                    path,
                    format!(
                        "must be {}, but is {}",
                        Ty::Num(want).describe(),
                        ty.describe()
                    ),
                    "Fix the units, e.g. write 50[ft/s] for a velocity.",
                ),
                Err(m) => v.err(path, m, "Fix the expression; see the plugin author guide."),
            }
        }
    }
    let env_ids: BTreeSet<&str> = pl.envelopes.iter().map(|e| e.id.as_str()).collect();
    unique(
        &mut v,
        "loadcase",
        pl.loadcases.iter().map(|l| l.id.as_str()),
    );
    for l in &pl.loadcases {
        need_clause(&mut v, "loadcase", &l.id, &l.clause, &l.cite);
        match l
            .point
            .strip_prefix("envelope.")
            .and_then(|r| r.split_once(':'))
        {
            Some((e, pt)) if env_ids.contains(e) && !pt.is_empty() => {}
            _ => v.err(
                format!("loadcase.{}", l.id),
                format!(
                    "point '{}' does not name a declared envelope point",
                    l.point
                ),
                "Use envelope.<envelope id>:<point>, e.g. envelope.manoeuvre-gust:A.",
            ),
        }
        if l.outputs.is_empty() {
            v.err(
                format!("loadcase.{}", l.id),
                "no outputs",
                "List at least one output.",
            );
        }
        for o in &l.outputs {
            if !OUTPUTS.contains(&o.as_str()) {
                v.err(
                    format!("loadcase.{}", l.id),
                    format!("unknown output '{o}'"),
                    format!("Use one of: {}.", OUTPUTS.join(", ")),
                );
            }
        }
    }
    unique(&mut v, "check", pl.checks.iter().map(|c| c.id.as_str()));
    for c in &pl.checks {
        need_clause(&mut v, "check", &c.id, &c.clause, &c.cite);
        if c.expr.trim().is_empty() {
            v.err(
                format!("check.{}", c.id),
                "empty expression",
                "Write the condition that must hold.",
            );
        } else {
            match expr::parse(&c.expr).and_then(|a| expr::type_of(&a, &scope)) {
                Ok(Ty::Bool) => {}
                Ok(t) => v.err(
                    format!("check.{}", c.id),
                    format!("expression is {}, not a condition", t.describe()),
                    "Use a comparison such as a >= b.",
                ),
                Err(m) => v.err(
                    format!("check.{}", c.id),
                    m,
                    "Fix the expression; see the plugin author guide.",
                ),
            }
        }
        if c.message.trim().is_empty() {
            v.err(
                format!("check.{}", c.id),
                "no message",
                "Say what is wrong and what to change when the check fails.",
            );
        }
        for want in ["pass", "fail"] {
            if !pl.tests.iter().any(|t| t.check == c.id && t.expect == want) {
                v.err(
                    format!("check.{}", c.id),
                    format!("no golden test expecting '{want}'"),
                    "Add a [[test]] for it in tests/.",
                );
            }
        }
    }
    let check_ids: BTreeSet<&str> = pl.checks.iter().map(|c| c.id.as_str()).collect();
    for (n, t) in pl.tests.iter().enumerate() {
        if !check_ids.contains(t.check.as_str()) {
            v.err(
                format!("test[{n}]"),
                format!("refers to unknown check '{}'", t.check),
                "Fix the check id.",
            );
        }
        if t.expect != "pass" && t.expect != "fail" {
            v.err(
                format!("test[{n}]"),
                "expect must be \"pass\" or \"fail\"",
                "Fix 'expect'.",
            );
        } else if let Some(c) = pl.checks.iter().find(|c| c.id == t.check) {
            match run_test(pl, &units, c, &t.inputs) {
                Ok(got) if got == (t.expect == "pass") => {}
                Ok(got) => v.err(
                    format!("test[{n}]"),
                    format!(
                        "check '{}' {} but the test expects it to {}",
                        t.check,
                        if got { "passes" } else { "fails" },
                        t.expect
                    ),
                    "Fix the test inputs, the expectation, or the check.",
                ),
                Err(m) => v.err(format!("test[{n}]"), m, "Fix the test inputs."),
            }
        }
    }
    v.0
}

/// Evaluate a check with test inputs (values in each name's declared unit). Parameters not
/// given take their defaults.
fn run_test(
    pl: &Plugin,
    units: &BTreeMap<String, String>,
    c: &crate::model::Check,
    inputs: &BTreeMap<String, f64>,
) -> Result<bool, String> {
    let mut env = Env::new();
    for p in &pl.parameters {
        let (sc, d) = parse_unit(&p.unit)?;
        env.insert(p.id.clone(), Val::Num(p.default * sc, d));
    }
    insert_factors(pl, &mut env);
    for (k, x) in inputs {
        // A test may set a factor, to exercise a check at another value.
        if pl.factors.iter().any(|f| factor_name(&f.id) == *k) {
            env.insert(k.clone(), Val::Num(*x, Dim::NONE));
            continue;
        }
        let u = units
            .get(k)
            .ok_or_else(|| format!("input '{k}' is not an aircraft input or a parameter"))?;
        let (sc, d) = parse_unit(u)?;
        env.insert(k.clone(), Val::Num(x * sc, d));
    }
    insert_compute(pl, &mut env)?;
    match expr::eval(&expr::parse(&c.expr)?, &env)? {
        Val::Bool(b) => Ok(b),
        _ => Err("check did not give true/false".into()),
    }
}

/// Run each compute module on the inputs in `env` and add its outputs as
/// `compute_<id>_<output>` (SI base values). The caller decides whether the user has approved
/// the modules; this function only runs them, inside the sandbox.
pub fn insert_compute(pl: &Plugin, env: &mut Env) -> Result<Vec<PluginComputeRecord>, String> {
    let mut runs = Vec::new();
    for (d, wasm) in &pl.compute {
        let mut ins = BTreeMap::new();
        for i in &d.inputs {
            match env.get(i) {
                Some(Val::Num(x, _)) => {
                    ins.insert(i.clone(), *x);
                }
                _ => {
                    return Err(format!(
                        "compute '{}' needs '{i}', which this contract does not provide",
                        d.id
                    ))
                }
            }
        }
        let out = compute::run(d, wasm, &ins).map_err(|e| format!("compute '{}': {e}", d.id))?;
        let mut outputs = Vec::new();
        for o in &d.outputs {
            let (scale, dim) = parse_unit(&o.unit)?;
            if let Some(x) = out.get(&o.id) {
                env.insert(compute_name(&d.id, &o.id), Val::Num(*x, dim));
                outputs.push((o.id.clone(), *x / scale, o.unit.clone()));
            }
        }
        runs.push(PluginComputeRecord {
            id: d.id.clone(),
            module: d.module.clone(),
            clause: d.clause.clone(),
            cite: d.cite.clone(),
            inputs: ins
                .iter()
                .map(|(n, x)| (n.clone(), *x, String::new()))
                .collect(),
            outputs,
        });
    }
    Ok(runs)
}

/// Make the plugin's factors visible to expressions as `factor_<id>`.
pub fn insert_factors(pl: &Plugin, env: &mut Env) {
    for f in &pl.factors {
        if is_ident(&f.id) {
            env.insert(factor_name(&f.id), Val::Num(f.value, Dim::NONE));
        }
    }
}

/// One golden test and its outcome.
#[derive(Clone, Debug, PartialEq)]
pub struct TestResult {
    pub check: String,
    pub expect: String,
    /// The check's value with the test inputs, or why it could not be evaluated.
    pub got: Result<bool, String>,
}

impl TestResult {
    pub fn passed(&self) -> bool {
        self.got == Ok(self.expect == "pass")
    }
}

/// Evaluate every golden test of a loaded plugin.
pub fn test_results(pl: &Plugin) -> Vec<TestResult> {
    let mut units: BTreeMap<String, String> = INPUTS
        .iter()
        .map(|(k, u)| (k.to_string(), u.to_string()))
        .collect();
    for p in &pl.parameters {
        units.insert(p.id.clone(), p.unit.clone());
    }
    pl.tests
        .iter()
        .map(|t| TestResult {
            check: t.check.clone(),
            expect: t.expect.clone(),
            got: match pl.checks.iter().find(|c| c.id == t.check) {
                Some(c) => run_test(pl, &units, c, &t.inputs),
                None => Err(format!("unknown check '{}'", t.check)),
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load::load_dir;
    use std::path::Path;

    fn example() -> Plugin {
        load_dir(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/plugins/example-spec"
        )))
    }

    fn errors(pl: &Plugin) -> Vec<Issue> {
        validate(pl)
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .collect()
    }

    #[test]
    fn worked_example_is_valid() {
        let pl = example();
        assert!(errors(&pl).is_empty(), "{:?}", errors(&pl));
        assert_eq!(pl.sha256.len(), 64);
        assert_eq!(pl.sha256, example().sha256, "hash is deterministic");
    }

    #[test]
    fn missing_citation_and_unknown_clause_are_errors() {
        let mut pl = example();
        pl.parameters[0].cite = " ".into();
        pl.factors[0].clause = "9.9".into();
        let e = errors(&pl);
        assert!(e
            .iter()
            .any(|i| i.path == "parameter.n_pos" && i.message.contains("citation")));
        assert!(e
            .iter()
            .any(|i| i.path == "factor.ultimate" && i.message.contains("9.9")));
    }

    #[test]
    fn default_outside_range_and_duplicates() {
        let mut pl = example();
        pl.parameters[0].default = 12.0;
        let dup = pl.parameters[1].clone();
        pl.parameters.push(dup);
        let e = errors(&pl);
        assert!(e.iter().any(|i| i.message.contains("outside the range")));
        assert!(e.iter().any(|i| i.message == "duplicate id"));
    }

    #[test]
    fn check_needs_pass_and_fail_tests() {
        let mut pl = example();
        pl.tests.retain(|t| t.expect == "pass");
        assert!(errors(&pl).iter().any(|i| i.message.contains("'fail'")));
    }

    #[test]
    fn expressions_are_unit_checked_and_tests_evaluated() {
        let mut pl = example();
        pl.checks[0].expr = "vc_eas_ms >= 70".into();
        assert!(errors(&pl)
            .iter()
            .any(|i| i.message.contains("cannot compare")));
        let mut pl = example();
        pl.tests[0].expect = "fail".into(); // 75 m/s passes, so this expectation is wrong
        assert!(errors(&pl)
            .iter()
            .any(|i| i.message.contains("expects it to fail")));
        let mut pl = example();
        pl.envelopes[0].ude_vc_fps = Some("50".into());
        assert!(errors(&pl)
            .iter()
            .any(|i| i.path == "envelope.manoeuvre-gust.ude_vc_fps"));
        let mut pl = example();
        pl.tests[0].inputs.remove("n_pos");
        pl.tests[0].inputs.insert("bogus".into(), 1.0);
        assert!(errors(&pl).iter().any(|i| i.message.contains("bogus")));
    }

    #[test]
    fn loadcase_point_and_outputs() {
        let mut pl = example();
        pl.loadcases[0].point = "envelope.nope:A".into();
        pl.loadcases[0].outputs.push("wings".into());
        let e = errors(&pl);
        assert!(e.iter().any(|i| i.message.contains("envelope point")));
        assert!(e.iter().any(|i| i.message.contains("unknown output")));
    }

    #[test]
    fn compatibility_fields() {
        let mut pl = example();
        let m = pl.manifest.as_mut().unwrap();
        m.plugin.alder_plugin_api = "2".into();
        m.plugin.requires_contract = ">=9.0".into();
        m.plugin.id = "Bad Id".into();
        let e = errors(&pl);
        assert!(e.iter().any(|i| i.path == "plugin.alder_plugin_api"));
        assert!(e.iter().any(|i| i.path == "plugin.requires_contract"));
        assert!(e.iter().any(|i| i.path == "plugin.id"));
    }

    #[test]
    fn unsafe_and_missing_paths_are_read_errors() {
        let d = std::env::temp_dir().join(format!("alder-plugin-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(
            d.join("plugin.toml"),
            "[plugin]\nid=\"a.b\"\nname=\"n\"\nversion=\"1.0.0\"\nalder_plugin_api=\"1\"\nrequires_contract=\">=0.10\"\nlicense=\"x\"\n[content]\nchecks=[\"../x.toml\",\"data/none.toml\"]\n",
        )
        .unwrap();
        let e = errors(&load_dir(&d));
        assert!(e
            .iter()
            .any(|i| i.message.contains("inside the plugin folder")));
        assert!(e.iter().any(|i| i.path == "data/none.toml"));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn unknown_manifest_key_is_rejected() {
        let d = std::env::temp_dir().join(format!("alder-plugin-test2-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("plugin.toml"), "[plugin]\nbogus=1\n").unwrap();
        assert!(!errors(&load_dir(&d)).is_empty());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn factors_are_named_typed_and_testable() {
        // A factor is visible to expressions and is dimensionless.
        let mut pl = example();
        pl.checks[0].expr = "factor_fitting * 2 >= 1".into();
        assert!(!errors(&pl).iter().any(|i| i.path == "check.vc-margin"));
        pl.checks[0].expr = "factor_fitting >= 70[m/s]".into();
        assert!(errors(&pl).iter().any(|i| i.path == "check.vc-margin"));
        pl.checks[0].expr = "factor_missing >= 1".into();
        assert!(errors(&pl)
            .iter()
            .any(|i| i.path == "check.vc-margin" && i.message.contains("factor_missing")));
        // The golden tests can set a factor.
        let mut pl = example();
        assert!(test_results(&pl).iter().all(|t| t.passed()));
        pl.tests
            .last_mut()
            .unwrap()
            .inputs
            .insert("factor_fitting".into(), 1.5);
        assert!(!test_results(&pl).last().unwrap().passed());
    }

    #[test]
    fn factor_ids_and_classes_are_checked() {
        let mut pl = example();
        pl.factors[1].id = "Fitting-1".into();
        assert!(errors(&pl)
            .iter()
            .any(|i| i.path == "factor.Fitting-1" && i.message.contains("lower-case")));

        let mut pl = example();
        pl.factors[1].applies_to = "gizmos".into();
        let w: Vec<_> = validate(&pl)
            .into_iter()
            .filter(|i| i.severity == Severity::Warning && i.path == "factor.fitting")
            .collect();
        assert_eq!(w.len(), 1);
        assert!(w[0].message.contains("gizmos"));

        // A parameter and a factor cannot share the name factor_<id>.
        let mut pl = example();
        pl.parameters[0].id = "factor_fitting".into();
        assert!(errors(&pl)
            .iter()
            .any(|i| i.message.contains("clashes with a parameter")));
    }

    #[test]
    fn ultimate_factor_below_one_is_an_error() {
        let mut pl = example();
        pl.factors[0].value = 0.9;
        assert!(errors(&pl)
            .iter()
            .any(|i| i.path == "factor.ultimate" && i.message.contains("below 1.0")));
        let mut pl = example();
        pl.factors[0].applies_to = "fittings".into();
        assert!(validate(&pl)
            .iter()
            .any(|i| i.severity == Severity::Warning && i.path == "factor.ultimate"));
    }
}
