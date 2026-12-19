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
    out.split("\r\n\r\n").nth(1).unwrap_or("").to_string()
}

fn serve(contract: Option<PathBuf>) -> u16 {
    let (app, server) = App::bind(Ctx::from_env(contract), 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    port
}

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

#[test]
fn no_project_is_an_explicit_state() {
    let v: serde_json::Value = serde_json::from_str(&get(serve(None), "/api/overview")).unwrap();
    assert_eq!(v["state"], "none");
}

#[test]
fn real_contract_gives_real_numbers() {
    let v: serde_json::Value = serde_json::from_str(&get(
        serve(Some(example("light_twin_far23.toml"))),
        "/api/overview",
    ))
    .unwrap();
    assert_eq!(v["state"], "ok", "{v}");
    assert_eq!(v["errors"], 0, "{v}");
    assert_eq!(v["vn"]["state"], "computed", "{v}");
    assert!(v["vn"]["diagrams"].as_u64().unwrap() >= 1);
    assert!(!v["conditions"].as_array().unwrap().is_empty());
    assert_eq!(v["sources"][0]["name"], "Native contract");
}

#[test]
fn broken_contract_is_reported_not_hidden() {
    let dir = std::env::temp_dir().join(format!("alder-ov-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("bad.toml");
    std::fs::write(&f, "this is not a contract").unwrap();
    let v: serde_json::Value = serde_json::from_str(&get(serve(Some(f)), "/api/overview")).unwrap();
    assert_eq!(v["state"], "error");
    assert!(v["message"].as_str().unwrap().contains("Fix the file"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn loads_card_counts_real_cases() {
    let v: serde_json::Value = serde_json::from_str(&get(
        serve(Some(example("light_twin_far23.toml"))),
        "/api/overview",
    ))
    .unwrap();
    assert!(v["loads"]["state"].is_string(), "{v}");
    assert!(v["activity"].is_array());
}
