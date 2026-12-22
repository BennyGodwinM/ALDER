use std::process::Command;

fn alder() -> Command {
    Command::new(env!("CARGO_BIN_EXE_alder"))
}

fn root(path: &str) -> String {
    format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn mil_test_runs_the_synthetic_programme_and_writes_json_and_csv() {
    let json = std::env::temp_dir().join("alder-test-mil-test.json");
    let csv = std::env::temp_dir().join("alder-test-mil-test.csv");
    let o = alder()
        .args([
            "mil-test",
            &root("examples/mil/ground_tests_SYNTHETIC.toml"),
        ])
        .args(["--json", json.to_str().unwrap()])
        .args(["--csv", csv.to_str().unwrap()])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        o.status.success(),
        "{out}{}",
        String::from_utf8_lossy(&o.stderr)
    );
    for s in [
        "Amendment 1",
        "SYNTHETIC",
        "II.a",
        "design ultimate only",
        "cabin proof pressure",
        "Table X drop tests",
        "repeated landings",
        "complete by 2028-05-02",
        "PASS",
        "3.8, 3.9: deleted",
    ] {
        assert!(out.contains(s), "{s}: {out}");
    }
    assert!(!out.contains("FAIL"), "{out}");
    assert!(std::fs::read_to_string(&json)
        .unwrap()
        .contains("\"matrix\""));
    assert!(std::fs::read_to_string(&csv)
        .unwrap()
        .starts_with("test,phase,component"));
}

#[test]
fn mil_test_fails_on_a_failed_result_and_bad_input() {
    let text = std::fs::read_to_string(root("examples/mil/ground_tests_SYNTHETIC.toml"))
        .unwrap()
        .replace("achieved_pct_limit = 156.0", "achieved_pct_limit = 140.0");
    let path = std::env::temp_dir().join("alder-test-mil-test-fail.toml");
    std::fs::write(&path, text).unwrap();
    let o = alder()
        .args(["mil-test", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stdout).contains("FAIL       3.3.6.6a"));
    std::fs::write(&path, "[program]\nname = 1\n").unwrap();
    let o = alder()
        .args(["mil-test", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    let o = alder().args(["mil-test"]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
}
