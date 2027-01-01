//! The Analyses screen: its forms match the commands, and it returns their results.

use alder_cli::{command_names, engine, usage};
use alder_ui::analyses::forms::{Kind, TOOLS};
use alder_ui::analyses::{example, run};
use serde_json::{json, Map, Value};
use std::path::PathBuf;

fn contract(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

#[test]
fn every_command_has_a_form_and_the_reverse() {
    let mut forms: Vec<&str> = TOOLS.iter().map(|t| t.command).collect();
    let mut commands = command_names();
    forms.sort_unstable();
    commands.sort_unstable();
    assert_eq!(forms, commands);
}

#[test]
fn every_form_flag_is_in_the_usage_text() {
    for tool in TOOLS {
        let start = format!("  alder {} ", tool.command);
        let lines: String = usage()
            .lines()
            .filter(|l| l.starts_with(&start))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !lines.is_empty(),
            "{} is not in the usage text",
            tool.command
        );
        for f in tool.fields {
            if matches!(
                f.kind,
                Kind::File {
                    positional: true,
                    ..
                }
            ) {
                continue;
            }
            // `--stress-per-g-mpa|ksi` stands for two flags
            let shared = f
                .key
                .strip_suffix("-ksi")
                .is_some_and(|k| lines.contains(&format!("--{k}-mpa|ksi")));
            assert!(
                shared || lines.contains(&format!("--{}", f.key)),
                "{}: --{} is not in the usage text",
                tool.command,
                f.key
            );
        }
    }
}

fn post(path: &str, body: &Value) -> Value {
    run(engine, Some(&contract(path)), body.to_string().as_bytes()).unwrap()
}

/// A request with every example file the form offers.
fn with_examples(command: &str, mut values: Value) -> Value {
    let tool = TOOLS.iter().find(|t| t.command == command).unwrap();
    let mut files = Map::new();
    for f in tool.fields {
        if matches!(f.kind, Kind::File { .. }) && (f.required || f.key == "spectrum") {
            files.insert(f.key.into(), example(command, f.key).unwrap());
        }
    }
    if values.is_null() {
        values = json!({});
    }
    json!({"command": command, "values": values, "files": files})
}

#[test]
fn file_commands_run_on_their_example_files() {
    for command in [
        "mil-general",
        "mil-misc",
        "mil-test",
        "mil-crack",
        "mil-sonic",
        "mil-divergence",
        "mil-stores",
        "mil-flutter",
        "jssg",
    ] {
        let out = post("transport_far25.toml", &with_examples(command, Value::Null));
        assert_eq!(out["state"], "ok", "{command}: {out}");
        let a = &out["analyses"][0];
        assert!(a["not_computed"].is_null(), "{command}: {a}");
        assert!(
            !a["command"].as_str().unwrap().contains(" 0/"),
            "{command}: {a}"
        );
    }
}

#[test]
fn contract_commands_give_the_same_tables_as_the_command_line() {
    let out = post("amphibian_far23.toml", &json!({"command": "water"}));
    assert_eq!(out["state"], "ok", "{out}");
    let a = &out["analyses"][0];
    assert!(a["not_computed"].is_null(), "{a}");
    assert!(!a["tables"].as_array().unwrap().is_empty(), "{a}");
}

#[test]
fn a_wrong_value_is_reported_on_its_field() {
    let out = post(
        "light_twin_far23.toml",
        &json!({"command": "engine", "values": {"cylinders": "six"}}),
    );
    assert_eq!(out["state"], "bad_input");
    assert_eq!(out["field"], "cylinders");
    // no other flag can be passed
    let out = post(
        "light_twin_far23.toml",
        &json!({"command": "tail", "values": {"json": "x.json"}}),
    );
    assert_eq!(out["state"], "ok", "{out}");
    assert_eq!(out["analyses"][0]["command"], "tail");
}

#[test]
fn an_argument_the_command_refuses_does_not_end_the_program() {
    // parses in the form, refused by the command itself
    let out = post(
        "light_twin_far23.toml",
        &json!({"command": "roll", "values": {"aileron": "nonsense"}}),
    );
    assert_eq!(out["state"], "ok", "{out}");
    assert!(out["analyses"][0]["not_computed"]
        .as_str()
        .unwrap()
        .contains("--aileron"));
}

#[test]
fn without_a_project_only_file_commands_run() {
    let body = json!({"command": "tail"}).to_string();
    assert_eq!(
        run(engine, None, body.as_bytes()).unwrap()["state"],
        "empty"
    );
    let body = json!({"command": "mil-balance", "values": {"mass-kg": "2"}}).to_string();
    let out = run(engine, None, body.as_bytes()).unwrap();
    assert!(out["analyses"][0]["not_computed"].is_null(), "{out}");
}

#[test]
fn the_report_screen_writes_the_load_analyses() {
    let out = std::env::temp_dir().join(format!("alder-ui-report-{}", std::process::id()));
    let ctx = alder_ui::service::Ctx {
        contract: Some(contract("amphibian_far23.toml")),
        project_dir: None,
        user_dir: None,
        org_dirs: Vec::new(),
    };
    let body = json!({"format": "md", "out": out, "analyses": [
        {"command": "mil-balance", "values": {"mass-kg": "2"}},
    ]});
    alder_ui::api::report::post(
        &ctx,
        Some(engine),
        "/api/report/generate",
        body.to_string().as_bytes(),
    )
    .unwrap();
    let text = std::fs::read_to_string(out.join("alder_report.md")).unwrap();
    assert!(text.contains("Water loads"));
    assert!(text.contains("alder mil-balance --mass-kg 2"));
    let _ = std::fs::remove_dir_all(&out);
}

#[test]
fn an_easa_project_sees_cs_citations_on_the_analyses_screen() {
    let dir = std::env::temp_dir().join(format!("alder-ui-cs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cs25.toml");
    let text = std::fs::read_to_string(contract("transport_far25.toml"))
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"cs25\"");
    std::fs::write(&path, text).unwrap();
    let list = alder_ui::analyses::list(true).to_string();
    assert!(!list.contains("14 CFR"));
    assert!(alder_ui::analyses::list(false)
        .to_string()
        .contains("14 CFR"));
    // a result, and a command that refuses the project
    for command in ["tail", "truss"] {
        let body = json!({"command": command, "values": {}, "files": {}});
        let v = run(engine, Some(&path), body.to_string().as_bytes()).unwrap();
        assert!(!v.to_string().contains("14 CFR"), "{command}: {v}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_reason_something_did_not_compute_is_given_once() {
    let d = post(
        "transport_far25.toml",
        &json!({"command": "mil-flight", "values": {"mil-class": "VP"}, "files": {}}),
    );
    let why = d["analyses"][0]["not_computed"].as_str().unwrap();
    assert_eq!(why.matches("need cert_basis").count(), 1, "{why}");
}
