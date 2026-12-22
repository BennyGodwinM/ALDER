use alder_core::contract::{Contract, Severity};
use alder_plugin::runtime::compute_vn;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn contract() -> (Contract, PathBuf) {
    let p = root().join("plugin_light_twin.toml");
    let c = Contract::from_toml_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    (c, p)
}

fn errors(i: &[alder_core::contract::Issue]) -> Vec<&alder_core::contract::Issue> {
    i.iter().filter(|x| x.severity == Severity::Error).collect()
}

#[test]
fn plugin_envelope_drives_vn_and_is_labelled() {
    let (c, p) = contract();
    assert!(errors(&alder_core::contract::validate(&c)).is_empty());
    let r = compute_vn(&c, &p).unwrap();
    assert_eq!((r.n_pos, r.n_neg), (3.8, -2.5));
    assert!(r.clause_set.starts_with("plugin com.example.str-001 1.0.0"));
    assert!(r.diagrams[0]
        .points
        .iter()
        .all(|p| p.clause.starts_with("plugin ")));
    assert!(r.assumptions[0].contains("not been verified by ALDER"));
    assert!(errors(&r.issues).is_empty(), "{:?}", r.issues);
    // The plugin's own citation text is never mistaken for a page-checked clause.
    assert!(alder_core::verification::lookup(&r.diagrams[0].points[0].clause).is_none());
}

#[test]
fn parameter_override_changes_the_envelope_and_can_fail_a_check() {
    let (mut c, p) = contract();
    c.plugins[0].params.insert("n_pos".into(), 6.0);
    let r = compute_vn(&c, &p).unwrap();
    assert_eq!(r.n_pos, 6.0);
    let e = errors(&r.issues);
    assert_eq!(e.len(), 1);
    assert!(
        e[0].message.contains("VC must be at least 1.25"),
        "{}",
        e[0].message
    );
}

#[test]
fn bad_overrides_pins_and_missing_plugins_are_errors() {
    let (mut c, p) = contract();
    c.plugins[0].params.insert("n_pos".into(), 12.0);
    let e = compute_vn(&c, &p).unwrap_err();
    assert!(e[0].message.contains("outside the allowed range"));

    let (mut c, p) = contract();
    c.plugins[0].params.insert("bogus".into(), 1.0);
    assert!(compute_vn(&c, &p).unwrap_err()[0]
        .message
        .contains("no such parameter"));

    let (mut c, p) = contract();
    c.plugins[0].sha256 = Some("00".repeat(32));
    assert!(compute_vn(&c, &p).unwrap_err()[0].message.contains("pins"));

    let (mut c, p) = contract();
    c.plugins[0].version = "9.9.9".into();
    assert!(compute_vn(&c, &p).unwrap_err()[0]
        .message
        .contains("was not found"));

    let (mut c, p) = contract();
    let good = alder_plugin::load_dir(&root().join("plugins/example-spec")).sha256;
    c.plugins[0].sha256 = Some(good.to_uppercase());
    assert!(compute_vn(&c, &p).is_ok());
}

#[test]
fn contract_validation_requires_a_plugin_entry() {
    let (mut c, _) = contract();
    c.plugins.clear();
    assert!(errors(&alder_core::contract::validate(&c))
        .iter()
        .any(|i| i.path == "plugins"));
}

#[test]
fn report_names_the_plugin_and_does_not_claim_verification() {
    use alder_core::manifest::RunManifest;
    let (c, p) = contract();
    let (r, used) = alder_plugin::runtime::compute_vn_with_use(&c, &p).unwrap();
    let mut m = RunManifest::new(b"x", alder_core::contract::SCHEMA_VERSION);
    m.plugins.push(used.record());
    let mut loads = alder_report::LoadsResults::default();
    alder_report::merge_missing(&mut loads, alder_report::from_vn(&r));
    let rep = alder_report::build(
        &alder_report::Input {
            contract: &c,
            manifest: &m,
            results: Some(&loads),
        },
        &alder_report::Options::default(),
    );
    let text = serde_json::to_string(&rep).unwrap();
    assert!(text.contains("Plugins used") && text.contains("com.example.str-001"));
    assert!(text.contains("have not been verified by ALDER"));
    assert!(!text.contains("checked against the rendered printed page"));
}

/// A copy of the example project in a temp folder, with `edit(file, text)` applied to each
/// plugin data file (path relative to the plugin folder).
fn staged(tag: &str, edit: impl Fn(&str, String) -> String) -> (Contract, PathBuf) {
    let d = std::env::temp_dir().join(format!("alder-rt-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let pdir = d.join("plugins/example-spec");
    for f in [
        "plugin.toml",
        "data/standard.toml",
        "data/parameters.toml",
        "data/factors.toml",
        "data/envelope.toml",
        "data/loadcases.toml",
        "data/checks.toml",
        "tests/golden.toml",
    ] {
        let t = std::fs::read_to_string(root().join("plugins/example-spec").join(f)).unwrap();
        let dest = pdir.join(f);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::write(dest, edit(f, t)).unwrap();
    }
    let (c, p) = contract();
    let cp = d.join("plugin_light_twin.toml");
    std::fs::copy(p, &cp).unwrap();
    (c, cp)
}

#[test]
fn plugin_load_case_forces_its_point_into_the_critical_set() {
    let (c, p) = staged("lc", |f, t| {
        if f == "data/loadcases.toml" {
            t.replace("manoeuvre-gust:A", "manoeuvre-gust:C+")
        } else {
            t
        }
    });
    let r = compute_vn(&c, &p).unwrap();
    let pt = r.diagrams[0]
        .points
        .iter()
        .find(|p| p.label == "C+")
        .unwrap();
    assert!(pt.governs, "plugin case must be critical");
    assert!(pt
        .description
        .contains("Symmetric pull-up at VA (pullup-va)"));
    assert!(pt
        .clause
        .contains("clause 4.1: EX-STR-001 rev A, section 4.1"));
    // The wing loads then include that case.
    let w = alder_core::wing::compute(&c, &r).unwrap();
    assert!(w.cases.iter().any(|k| k.label.ends_with("/ C+")));
    std::fs::remove_dir_all(p.parent().unwrap()).ok();

    let (c, p) = staged("lc2", |f, t| {
        if f == "data/loadcases.toml" {
            t.replace("manoeuvre-gust:A", "manoeuvre-gust:Z")
        } else {
            t
        }
    });
    // an unknown point is already refused by `alder plugin validate`? only its form is checked,
    // so the run warns instead of failing
    let r = compute_vn(&c, &p).unwrap();
    assert!(r.issues.iter().any(|i| i.message.contains("does not have")));
    std::fs::remove_dir_all(p.parent().unwrap()).ok();
}

#[test]
fn plugin_ultimate_factor_applies_unless_the_contract_sets_its_own() {
    let (mut c, p) = staged("fac", |f, t| {
        if f == "data/factors.toml" {
            t.replace("value = 1.5", "value = 1.25")
        } else {
            t
        }
    });
    let issues = alder_plugin::runtime::apply_factors(&mut c, &p);
    assert_eq!(c.structure.as_ref().unwrap().ultimate_factor, 1.25);
    assert!(issues[0]
        .message
        .contains("comes from plugin com.example.str-001"));
    let r = compute_vn(&c, &p).unwrap();
    assert_eq!(
        alder_core::wing::compute(&c, &r).unwrap().ultimate_factor,
        1.25
    );

    let (mut c2, _) = staged("fac2", |_, t| t);
    c2.structure = Some(alder_core::contract::Structure {
        ultimate_factor: 2.0,
        materials: vec![],
    });
    let issues = alder_plugin::runtime::apply_factors(&mut c2, &p);
    assert_eq!(c2.structure.unwrap().ultimate_factor, 2.0);
    assert!(issues[0].message.contains("overrides"));
    std::fs::remove_dir_all(p.parent().unwrap()).ok();
}

#[test]
fn manifest_records_factors_and_check_results() {
    let (c, p) = contract();
    let (_, used) = alder_plugin::runtime::compute_vn_with_use(&c, &p).unwrap();
    let rec = used.record();
    let ult = rec.factors.iter().find(|f| f.id == "ultimate").unwrap();
    assert!(ult.status.starts_with("applied:"));
    let fit = rec.factors.iter().find(|f| f.id == "fitting").unwrap();
    assert!(fit.status.starts_with("raises the box margin checks"));
    assert!(fit.status.ends_with("as factor_fitting"), "{}", fit.status);
    assert!(rec.checks.iter().all(|c| c.result == "pass"));

    // A class ALDER cannot place is recorded only, used by a check or not.
    let mut used = used;
    for f in &mut used.factors {
        if f.id == "fitting" {
            f.applies_to = "castings".into();
        }
    }
    assert!(used.record().factors.iter().any(|f| f
        .status
        .starts_with("recorded: used by a plugin check as factor_fitting")));
    used.check_exprs.clear();
    let rec = used.record();
    assert!(rec
        .factors
        .iter()
        .find(|f| f.id == "fitting")
        .unwrap()
        .status
        .starts_with("recorded: not used in this run"));
}

#[test]
fn report_lists_factors_and_checks() {
    use alder_core::manifest::RunManifest;
    let (c, p) = contract();
    let (r, used) = alder_plugin::runtime::compute_vn_with_use(&c, &p).unwrap();
    let mut m = RunManifest::new(b"x", alder_core::contract::SCHEMA_VERSION);
    m.plugins.push(used.record());
    let mut loads = alder_report::LoadsResults::default();
    alder_report::merge_missing(&mut loads, alder_report::from_vn(&r));
    let rep = alder_report::build(
        &alder_report::Input {
            contract: &c,
            manifest: &m,
            results: Some(&loads),
        },
        &alder_report::Options::default(),
    );
    let text = serde_json::to_string(&rep).unwrap();
    assert!(text.contains("Plugin factors") && text.contains("factor_fitting"));
    assert!(text.contains("Plugin checks") && text.contains("fitting-factor"));
}

#[test]
fn compute_plugin_needs_approval_then_drives_a_check() {
    let dir = std::env::temp_dir().join(format!("alder-approvals-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let store = dir.join("approved.toml");
    let _ = std::fs::remove_file(&store);
    std::env::set_var("ALDER_APPROVALS", &store);

    let p = root().join("plugin_compute_twin.toml");
    let c = Contract::from_toml_str(&std::fs::read_to_string(&p).unwrap()).unwrap();

    // The plugin validates and its golden tests pass without any approval (sandbox only).
    let pl = alder_plugin::load_dir(&root().join("plugins/example-compute"));
    assert!(alder_plugin::validate(&pl)
        .iter()
        .all(|i| i.severity != alder_plugin::Severity::Error));
    let t = alder_plugin::validate::test_results(&pl);
    assert_eq!(t.len(), 2);
    assert!(t.iter().all(|r| r.passed()), "{t:?}");

    // A run is refused until the user approves this exact content.
    let e = compute_vn(&c, &p).unwrap_err();
    assert!(
        e[0].message.contains("not been approved"),
        "{}",
        e[0].message
    );

    let mut a = alder_plugin::approve::Approvals::load();
    a.approve("com.example.str-002", "1.0.0", &pl.sha256)
        .unwrap();
    let r = compute_vn(&c, &p).unwrap();
    assert!(errors(&r.issues).is_empty(), "{:?}", r.issues);

    // Approving some other content does not count.
    let mut b = alder_plugin::approve::Approvals::default();
    b.approve("com.example.str-002", "1.0.0", "deadbeef")
        .unwrap();
    assert!(compute_vn(&c, &p).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
