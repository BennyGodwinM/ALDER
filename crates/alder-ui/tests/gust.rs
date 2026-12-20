use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;

fn get(port: u16, path: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let status = out[9..12].parse().unwrap();
    (
        status,
        out.split("\r\n\r\n").nth(1).unwrap_or("").to_string(),
    )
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
fn quasi_steady_gust_matches_core() {
    let path = example("transport_far25_flexible.toml");
    let port = serve(Some(path.clone()));
    let (status, body) = get(port, "/api/gust?kind=gust&axis=vertical&quasi_steady=1");
    assert_eq!(status, 200, "{body}");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    let c = alder_core::contract::Contract::from_toml_str(&std::fs::read_to_string(&path).unwrap())
        .unwrap();
    let r = alder_core::gust25::compute_quasi_steady(&c).unwrap();
    assert_eq!(v["rows"].as_array().unwrap().len(), r.rows.len());
    assert_eq!(v["rows"][0]["n_up"].as_f64().unwrap(), r.rows[0].n_up);
    assert_eq!(v["kind"], "gust");
    assert_eq!(v["axis"], "vertical");
    assert_eq!(v["options"]["quasi_steady"], true);
    assert!(!v["dynamic"].as_array().unwrap().is_empty());
}

#[test]
fn lateral_turbulence_matches_core() {
    let path = example("transport_far25_flexible.toml");
    let port = serve(Some(path.clone()));
    let (status, body) = get(
        port,
        "/api/gust?kind=turbulence&axis=lateral&quasi_steady=1",
    );
    assert_eq!(status, 200, "{body}");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    let c = alder_core::contract::Contract::from_toml_str(&std::fs::read_to_string(&path).unwrap())
        .unwrap();
    let r = alder_core::gustlat::compute_turbulence(&c, false).unwrap();
    assert_eq!(
        v["turbulence"].as_array().unwrap().len(),
        r.turbulence.len()
    );
    assert_eq!(v["axis"], "lateral");
}

#[test]
fn gust_without_far25_names_the_next_step() {
    let port = serve(Some(example("light_twin_gear_far23.toml")));
    let (status, body) = get(port, "/api/gust?kind=gust&axis=vertical");
    assert_eq!(status, 400, "{body}");
    assert!(
        body.contains("far25") && body.contains("Project screen"),
        "{body}"
    );
}

#[test]
fn gust_without_project_or_with_bad_query_is_an_error() {
    let port = serve(None);
    let (status, body) = get(port, "/api/gust");
    assert_eq!(status, 400);
    assert!(body.contains("No project is open"), "{body}");
    let port = serve(Some(example("transport_far25_flexible.toml")));
    let (status, body) = get(port, "/api/gust?kind=nonsense");
    assert_eq!(status, 400);
    assert!(body.contains("Unknown analysis"), "{body}");
}
