use std::io::Write;
use std::process::{Command, Stdio};

fn call(head: &str) -> (String, String) {
    let mut p = Command::new(env!("CARGO_BIN_EXE_alder-web"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    p.stdin.take().unwrap().write_all(head.as_bytes()).unwrap();
    let out = p.wait_with_output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let (meta, body) = text.split_once('\n').unwrap();
    (meta.to_string(), body.to_string())
}

#[test]
fn shell_says_it_is_the_web_build() {
    let (meta, body) = call("{\"method\":\"GET\",\"url\":\"/api/shell\"}\n");
    assert!(meta.contains("\"status\":200"), "{meta}");
    assert!(body.contains("\"web\":true"), "{body}");
}

#[test]
fn every_example_is_a_valid_contract() {
    let (_, body) = call("{\"method\":\"GET\",\"url\":\"/api/web/examples\"}\n");
    let list: serde_json::Value = serde_json::from_str(&body).unwrap();
    let files: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["file"].as_str().unwrap())
        .collect();
    assert!(files.contains(&"light_twin_far23.toml"));
    for f in files {
        let text =
            std::fs::read_to_string(format!("{}/../../examples/{f}", env!("CARGO_MANIFEST_DIR")))
                .unwrap();
        let c = alder_core::contract::Contract::from_toml_str(&text).unwrap();
        let issues = alder_core::contract::validate(&c);
        assert!(
            !issues
                .iter()
                .any(|i| i.severity == alder_core::contract::Severity::Error),
            "{f}: {issues:?}"
        );
    }
}

#[test]
fn unknown_routes_are_404() {
    let (meta, _) = call("{\"method\":\"GET\",\"url\":\"/api/nope\"}\n");
    assert!(meta.contains("404"), "{meta}");
}
