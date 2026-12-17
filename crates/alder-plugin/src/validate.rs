//! Plugin rules from the design (`docs/src/plugins/design.md`, "Validation rules").
//!
//! Not yet checked: units and expression types (the expression language is a later step), and
//! evaluation of golden tests. Tests are checked for structure and coverage only.

pub use alder_core::contract::{Issue, Severity};

use crate::load::Plugin;
use crate::PLUGIN_API;
use std::collections::BTreeSet;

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
        }
    }
    unique(
        &mut v,
        "envelope",
        pl.envelopes.iter().map(|e| e.id.as_str()),
    );
    for e in &pl.envelopes {
        need_clause(&mut v, "envelope", &e.id, &e.clause, &e.cite);
        for (n, t) in [
            ("n_pos", &e.n_pos),
            ("n_neg", &e.n_neg),
            ("n_vd_neg", &e.n_vd_neg),
        ] {
            if t.trim().is_empty() {
                v.err(
                    format!("envelope.{}.{n}", e.id),
                    "empty",
                    "Give a number or an expression.",
                );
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
        }
    }
    v.0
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
}
