use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;

fn get(port: u16, path: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

fn api(contract: Option<PathBuf>) -> serde_json::Value {
    api_q(contract, "")
}

fn api_q(contract: Option<PathBuf>, q: &str) -> serde_json::Value {
    let (app, server) = App::bind(Ctx::from_env(contract), 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    let r = get(port, &format!("/api/cases{q}"));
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

fn none_contract() -> PathBuf {
    let text = std::fs::read_to_string(example("light_twin_far23.toml"))
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"");
    let dir = std::env::temp_dir().join(format!("alder-cases-none-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("none.toml");
    std::fs::write(&p, text).unwrap();
    p
}

#[test]
fn user_limits_project_asks_for_limits_then_computes() {
    let p = none_contract();
    let d = api(Some(p.clone()));
    assert_eq!(d["state"], "needs_limits", "{d}");
    let d = api_q(Some(p.clone()), "?n_pos=abc&n_neg=1");
    assert_eq!(d["state"], "needs_limits");
    assert!(d["field_errors"]["n_pos"]
        .as_str()
        .unwrap()
        .contains("number"));
    assert!(d["field_errors"]["n_neg"]
        .as_str()
        .unwrap()
        .contains("negative"));
    let d = api_q(Some(p.clone()), "?n_pos=3.8&n_neg=-1.5&ude_vc=50&ude_vd=25");
    assert_eq!(d["state"], "ok", "{d}");
    // Same numbers as alder-core with the same limits.
    let text = std::fs::read_to_string(&p).unwrap();
    let c = alder_core::contract::Contract::from_toml_str(&text).unwrap();
    let lim = alder_core::vn_user::UserLimits {
        n_pos: 3.8,
        n_neg: -1.5,
        n_vd_neg: 0.0,
        ude_vc_fps: Some(50.0),
        ude_vd_fps: Some(25.0),
        ude_vg_fps: None,
    };
    let vn = alder_core::vn_user::compute(&c, &lim).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    assert_eq!(d["cases"].as_array().unwrap().len(), w.cases.len());
    assert!((d["critical"][0]["value"].as_f64().unwrap() - w.extremes[0].value).abs() < 1e-6);
}

fn scope(name: &str, file: &str) -> serde_json::Value {
    api_q(Some(example(file)), &format!("?scope={name}"))
}

fn total_rows(d: &serde_json::Value) -> usize {
    d["tables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["rows"].as_array().unwrap().len())
        .sum()
}

#[test]
fn tail_scope_matches_core() {
    let d = scope("tail", "light_twin_far23.toml");
    assert_eq!(d["state"], "ok", "{d}");
    let text = std::fs::read_to_string(example("light_twin_far23.toml")).unwrap();
    let c = alder_core::contract::Contract::from_toml_str(&text).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let t = alder_core::tail::compute(&c, &vn, &w).unwrap();
    assert_eq!(total_rows(&d), t.cases.len());
    let first = &d["tables"][0]["rows"][0];
    assert_eq!(first["clause"], t.cases[0].clause.as_str());
    assert!((first["total_n"].as_f64().unwrap() - t.cases[0].total_n).abs() < 1e-6);
}

#[test]
fn every_scope_computes_for_the_transport_example() {
    for s in [
        "tail",
        "fuselage",
        "controls",
        "ground",
        "engine",
        "components",
    ] {
        let d = scope(s, "transport_far25.toml");
        assert!(d["state"] == "ok" || d["state"] == "empty", "{s}: {d}");
        assert_eq!(d["scope"], s);
    }
    assert!(total_rows(&scope("fuselage", "transport_far25.toml")) > 0);
    assert!(total_rows(&scope("ground", "transport_far25.toml")) > 0);
}

#[test]
fn components_sum_to_the_root_load() {
    let d = scope("components", "light_twin_far23.toml");
    assert_eq!(d["state"], "ok", "{d}");
    let rows = d["tables"][0]["rows"].as_array().unwrap();
    let case = rows[0]["label"].clone();
    let sum: f64 = rows
        .iter()
        .filter(|r| r["label"] == case)
        .map(|r| r["shear_n"].as_f64().unwrap())
        .sum();
    let w = api(Some(example("light_twin_far23.toml")));
    let root = w["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["label"] == case)
        .unwrap()["root"]["shear_n"]
        .as_f64()
        .unwrap();
    assert!(
        (sum - root).abs() < 1e-3 * root.abs().max(1.0),
        "{sum} vs {root}"
    );
}

#[test]
fn missing_section_names_the_fix() {
    // The light twin example has no [fuselage] section.
    let d = scope("fuselage", "light_twin_far23.toml");
    assert_eq!(d["state"], "invalid", "{d}");
    assert!(d["issues"][0]["action"]
        .as_str()
        .unwrap()
        .contains("[fuselage]"));
    let d = scope("nonsense", "light_twin_far23.toml");
    assert_eq!(d["state"], "invalid");
}
