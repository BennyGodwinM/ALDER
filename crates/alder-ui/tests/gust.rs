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

fn stop(port: u16, token: &str, run: &str) -> String {
    let body = format!(r#"{{"run":"{run}"}}"#);
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "POST /api/stop HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nX-Alder-Token: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn stop_ends_the_computation_on_the_server() {
    let path = example("transport_far25_flexible.toml");
    let (app, server) = App::bind(Ctx::from_env(Some(path)), 0).unwrap();
    let (port, token) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(server));
    // The full dynamic analysis takes many seconds, so it is still running when Stop arrives. A 409
    // can only come from a checkpoint inside it: a run that finishes answers 200.
    let request =
        std::thread::spawn(move || get(port, "/api/gust?kind=gust&axis=vertical&run=abc"));
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(&stop(port, &token, "abc")[9..12], "200");
    let (status, body) = request.join().unwrap();
    assert_eq!(status, 409, "{body}");
    assert!(body.contains("\"stopped\":true"), "{body}");
    // The same id can be used again; the old Stop does not carry over.
    let (status, body) = get(
        port,
        "/api/gust?kind=gust&axis=vertical&quasi_steady=1&run=abc",
    );
    assert_eq!(status, 200, "{body}");
}

#[test]
fn a_stop_that_arrives_first_still_stops_the_run() {
    let path = example("transport_far25_flexible.toml");
    let (app, server) = App::bind(Ctx::from_env(Some(path)), 0).unwrap();
    let (port, token) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(server));
    assert_eq!(&stop(port, &token, "early")[9..12], "200");
    let (status, body) = get(port, "/api/gust?kind=turbulence&axis=lateral&run=early");
    assert_eq!(status, 409, "{body}");
    assert_eq!(&stop(port, "wrong", "x")[9..12], "403");
}

#[test]
fn nacelle_loads_name_the_engines_on_flexible_mounts() {
    // one loading condition, quasi-steady, to keep the debug run short
    let text = std::fs::read_to_string(example("transport_far25_nacelle.toml"))
        .unwrap()
        .replace("variable = true", "variable = false");
    let path = std::env::temp_dir().join(format!("alder-ui-nacelle-{}.toml", std::process::id()));
    std::fs::write(&path, text).unwrap();
    let port = serve(Some(path.clone()));
    let (status, body) = get(port, "/api/gust?kind=nacelle&quasi_steady=1");
    std::fs::remove_file(&path).ok();
    assert_eq!(status, 200, "{body}");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        v["flexible_mounts"],
        serde_json::json!(["engine left", "engine right"])
    );
    assert_eq!(v["nacelle"].as_array().unwrap().len(), 6);
}
