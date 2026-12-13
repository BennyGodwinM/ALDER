//! `alder import orion` and its deprecated alias `alder import stokesfoam`.
use std::process::Command;

const BASE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/avides/light_twin_far23.contract.toml"
);
const NEW: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/orion/wing_body_cruise.toml"
);
const OLD: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/stokesfoam/wing_body_cruise.toml"
);

fn run(word: &str, export: &str, out: &str) -> std::process::Output {
    let out = std::env::temp_dir().join(out);
    Command::new(env!("CARGO_BIN_EXE_alder"))
        .args(["import", word, export, "--into", BASE, "-o"])
        .arg(&out)
        .output()
        .unwrap()
}

#[test]
fn orion_word_imports_an_orion_export_without_a_notice() {
    let o = run("orion", NEW, "alder-orion-new.toml");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!String::from_utf8_lossy(&o.stderr).contains("deprecated"));
}

#[test]
fn orion_word_still_reads_an_export_written_under_the_old_tool_name() {
    let o = run("orion", OLD, "alder-orion-old.toml");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn stokesfoam_alias_works_and_prints_a_one_line_notice() {
    let o = run("stokesfoam", NEW, "alder-orion-alias.toml");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("deprecated alias of `alder import orion`"),
        "{err}"
    );
    assert_eq!(err.matches("deprecated").count(), 1);
}

#[test]
fn both_words_give_the_same_contract() {
    run("orion", NEW, "alder-orion-a.toml");
    run("stokesfoam", NEW, "alder-orion-b.toml");
    let a = std::fs::read_to_string(std::env::temp_dir().join("alder-orion-a.toml")).unwrap();
    let b = std::fs::read_to_string(std::env::temp_dir().join("alder-orion-b.toml")).unwrap();
    assert_eq!(a, b);
}
