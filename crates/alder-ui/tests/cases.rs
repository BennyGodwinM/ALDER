use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;

fn get(port: u16, path: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

fn api(contract: Option<PathBuf>) -> serde_json::Value {
    let (app, server) = App::bind(Ctx::from_env(contract), 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    let r = get(port, "/api/cases");
    serde_json::from_str(r.split("\r\n\r\n").nth(1).unwrap()).unwrap()
}

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

#[test]
fn no_project_is_empty() {
    assert_eq!(api(None)["state"], "empty");
}

#[test]
fn far23_cases_have_clauses_and_match_core() {
    let d = api(Some(example("light_twin_far23.toml")));
    assert_eq!(d["state"], "ok", "{d}");
    let cases = d["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    assert!(cases
        .iter()
        .all(|c| c["clause"].as_str().unwrap().contains("23.")));
    // The critical table agrees with alder-core run directly.
    let text = std::fs::read_to_string(example("light_twin_far23.toml")).unwrap();
    let c = alder_core::contract::Contract::from_toml_str(&text).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    assert_eq!(cases.len(), w.cases.len());
    let crit = d["critical"].as_array().unwrap();
    assert_eq!(crit.len(), w.extremes.len());
    assert!((crit[0]["value"].as_f64().unwrap() - w.extremes[0].value).abs() < 1e-6);
    assert_eq!(crit[0]["case"], w.extremes[0].case.as_str());
    // Every critical case is marked as governing in the table.
    for e in &w.extremes {
        let row = cases
            .iter()
            .find(|c| c["label"] == e.case.as_str())
            .unwrap();
        assert!(row["governs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q == e.quantity.as_str()));
    }
}

#[test]
fn far25_cases_use_part_25_clauses() {
    let d = api(Some(example("transport_far25.toml")));
    assert_eq!(d["state"], "ok", "{d}");
    assert_eq!(d["part"], "25");
    assert!(d["staged"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["command"] == "alder gust"));
}

#[test]
fn bad_contract_reports_error_with_fix() {
    let dir = std::env::temp_dir().join(format!("alder-cases-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("bad.toml");
    std::fs::write(&p, "not = [valid").unwrap();
    let (app, server) = App::bind(Ctx::from_env(Some(p)), 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    let r = get(port, "/api/cases");
    assert!(r.contains("500") && r.contains("Fix the file"), "{r}");
}
