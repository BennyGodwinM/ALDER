use std::process::Command;

fn alder() -> Command {
    Command::new(env!("CARGO_BIN_EXE_alder"))
}
const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/light_twin_far23.toml"
);

#[test]
fn version_prints_and_exits_zero() {
    let o = alder().arg("--version").output().unwrap();
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).starts_with("alder v"));
}

#[test]
fn validate_example_succeeds_and_writes_manifest() {
    let out = std::env::temp_dir().join("alder-test-manifest.json");
    let o = alder()
        .args(["validate", EXAMPLE, "--manifest", out.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
    let m = std::fs::read_to_string(&out).unwrap();
    assert!(m.contains("inputs_sha256"));
}

#[test]
fn missing_file_is_exit_one_and_names_the_path() {
    let o = alder().args(["validate", "nope.toml"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("nope.toml"));
}

#[test]
fn bad_invocation_is_exit_two() {
    assert_eq!(
        alder().arg("frobnicate").output().unwrap().status.code(),
        Some(2)
    );
    assert_eq!(
        alder().arg("validate").output().unwrap().status.code(),
        Some(2)
    );
}

#[test]
fn new_writes_a_template_that_validates_and_refuses_to_overwrite() {
    let p = std::env::temp_dir().join(format!("alder-new-{}.toml", std::process::id()));
    let _ = std::fs::remove_file(&p);
    assert!(alder()
        .args(["new", p.to_str().unwrap()])
        .output()
        .unwrap()
        .status
        .success());
    assert!(alder()
        .args(["validate", p.to_str().unwrap()])
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(
        alder()
            .args(["new", p.to_str().unwrap()])
            .output()
            .unwrap()
            .status
            .code(),
        Some(1)
    );
    let _ = std::fs::remove_file(&p);
}

#[test]
fn schema_prints_json() {
    let o = alder().arg("schema").output().unwrap();
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).contains("\"properties\""));
}
