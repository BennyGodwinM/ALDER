//! The vendored schema and golden examples must match the types. Regenerate with
//! `ALDER_BLESS=1 cargo test -p alder-core --test schema`, then copy `contracts/alder-contract/`
//! into the interface-contracts repository (CI compares the two).

use alder_core::contract::{schema_json, validate, Contract, Severity, SCHEMA_VERSION};
use std::fs;
use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts/alder-contract")
}

#[test]
fn vendored_schema_matches_types() {
    let path = dir().join("schema.json");
    let generated = schema_json();
    if std::env::var_os("ALDER_BLESS").is_some() {
        fs::write(&path, &generated).unwrap();
    }
    let vendored = fs::read_to_string(&path).expect("contracts/alder-contract/schema.json exists");
    assert_eq!(
        vendored, generated,
        "vendored schema is stale: run ALDER_BLESS=1 cargo test -p alder-core --test schema"
    );
}

#[test]
fn version_file_agrees_with_schema_version() {
    let v = fs::read_to_string(dir().join("VERSION")).unwrap();
    let mut parts = v.trim().split('.');
    let mm = format!("{}.{}", parts.next().unwrap(), parts.next().unwrap());
    assert_eq!(mm, SCHEMA_VERSION);
}

#[test]
fn valid_golden_examples_parse_and_validate() {
    for entry in fs::read_dir(dir().join("examples/valid")).unwrap() {
        let p = entry.unwrap().path();
        let text = fs::read_to_string(&p).unwrap();
        let c = Contract::from_toml_str(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        let errors: Vec<_> = validate(&c)
            .into_iter()
            .filter(|i| i.severity == Severity::Error)
            .collect();
        assert!(errors.is_empty(), "{}: {errors:?}", p.display());
    }
}

#[test]
fn invalid_golden_examples_are_rejected() {
    for entry in fs::read_dir(dir().join("examples/invalid")).unwrap() {
        let p = entry.unwrap().path();
        let text = fs::read_to_string(&p).unwrap();
        let rejected = match Contract::from_toml_str(&text) {
            Err(_) => true,
            Ok(c) => validate(&c).iter().any(|i| i.severity == Severity::Error),
        };
        assert!(rejected, "{} should be rejected", p.display());
    }
}

#[test]
fn repo_example_equals_golden_example() {
    let a = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/light_twin_far23.toml"),
    )
    .unwrap();
    let b = fs::read_to_string(dir().join("examples/valid/light_twin_far23.toml")).unwrap();
    assert_eq!(a, b);
}
