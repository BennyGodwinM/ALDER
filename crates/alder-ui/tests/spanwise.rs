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
fn spanwise_matches_core_wing_loads() {
    let path = example("light_twin_gear_far23.toml");
    let port = serve(Some(path.clone()));
    let (status, body) = get(port, "/api/spanwise");
    assert_eq!(status, 200, "{body}");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();

    // Same numbers as the core library, which `alder loads` prints.
    let c = alder_core::contract::Contract::from_toml_str(&std::fs::read_to_string(&path).unwrap())
        .unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert_eq!(cases.len(), w.cases.len());
    assert!(!cases.is_empty());
    let n = v["eta"].as_array().unwrap().len();
    assert_eq!(n, w.eta.len());
    for (j, k) in cases.iter().zip(&w.cases) {
        assert_eq!(j["label"], k.label.as_str());
        let sh = j["shear_kn"].as_array().unwrap();
        assert_eq!(sh.len(), n);
        let root = j["root"]["shear_kn"].as_f64().unwrap();
        assert!((root - k.root.shear_n / 1000.0).abs() < 1e-9);
        assert!(
            (sh[0].as_f64().unwrap() - root).abs() < 1e-9,
            "series starts at the root"
        );
        // components sum to the root shear
        let sum: f64 = j["components"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["shear_kn"].as_f64().unwrap())
            .sum();
        assert!((sum - root).abs() < 1e-6, "components {sum} vs root {root}");
        // the tip carries no load
        assert!(sh[n - 1].as_f64().unwrap().abs() < 1e-6);
    }
    assert_eq!(v["source"], "schrenk");
    let kinds: Vec<_> = v["markers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["kind"].as_str().unwrap())
        .collect();
    assert!(
        kinds.contains(&"engine") && kinds.contains(&"gear"),
        "{kinds:?}"
    );
    assert!(v["extremes"].as_array().unwrap().len() >= 6);
}

#[test]
fn spanwise_without_project_names_the_next_step() {
    let port = serve(None);
    let (status, body) = get(port, "/api/spanwise");
    assert_eq!(status, 400);
    assert!(
        body.contains("No project is open") && body.contains("alder ui"),
        "{body}"
    );
}

#[test]
fn spanwise_with_unreadable_project_reports_error() {
    let port = serve(Some(example("does_not_exist.toml")));
    let (status, body) = get(port, "/api/spanwise");
    assert_eq!(status, 400);
    assert!(body.contains("Cannot read the project file"), "{body}");
}

#[test]
fn spanwise_far25_runs() {
    let port = serve(Some(example("transport_far25.toml")));
    let (status, body) = get(port, "/api/spanwise");
    assert_eq!(status, 200, "{body}");
}

#[test]
fn spanwise_cert_basis_none_uses_limits_from_query() {
    // A copy of the example with no certification basis.
    let text = std::fs::read_to_string(example("light_twin_gear_far23.toml"))
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"");
    assert!(text.contains("cert_basis = \"none\""));
    let dir = std::env::temp_dir().join(format!("alder-spanwise-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("none.toml");
    std::fs::write(&path, text).unwrap();
    let port = serve(Some(path));
    let (status, body) = get(port, "/api/spanwise");
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("needs_limits"), "{body}");
    let (status, body) = get(port, "/api/spanwise?n_pos=3.8&n_neg=-1.5");
    assert_eq!(status, 200, "{body}");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(!v["cases"].as_array().unwrap().is_empty());
    let (status, body) = get(port, "/api/spanwise?n_pos=0.5&n_neg=-1.5");
    assert_eq!(status, 400, "{body}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn spanwise_names_the_weissinger_method() {
    let text = std::fs::read_to_string(example("light_twin_gear_far23.toml")).unwrap();
    assert!(text.contains("[aero]\n"));
    let path = std::env::temp_dir().join(format!("alder-weissinger-{}.toml", std::process::id()));
    std::fs::write(
        &path,
        text.replacen("[aero]\n", "[aero]\nspan_loading = \"weissinger\"\n", 1),
    )
    .unwrap();
    let port = serve(Some(path.clone()));
    let (status, body) = get(port, "/api/spanwise");
    std::fs::remove_file(&path).ok();
    assert_eq!(status, 200, "{body}");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["source"], "weissinger");
}
