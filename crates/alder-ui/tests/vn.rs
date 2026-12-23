use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Status line and body of `GET path` against a fresh server for `ctx`.
fn get(ctx: Ctx, path: &str) -> (String, serde_json::Value) {
    let (app, server) = App::bind(ctx, 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap();
    let status = head.lines().next().unwrap().to_string();
    (status, serde_json::from_str(body).unwrap_or_default())
}

fn ctx_of(example: &str) -> Ctx {
    Ctx::from_env(Some(root().join("examples").join(example)))
}

#[test]
fn no_project_is_the_empty_state() {
    let (st, v) = get(Ctx::from_env(None), "/api/vn");
    assert!(st.contains("200"), "{st}");
    assert_eq!(v["state"], "empty");
}

#[test]
fn far23_example_matches_the_core_result() {
    let (st, v) = get(ctx_of("light_twin_far23.toml"), "/api/vn");
    assert!(st.contains("200"), "{st} {v}");
    assert_eq!(v["state"], "ok");
    let c = alder_core::contract::Contract::from_toml_str(
        &std::fs::read_to_string(root().join("examples/light_twin_far23.toml")).unwrap(),
    )
    .unwrap();
    let r = alder_core::vn::compute(&c).unwrap();
    assert!((v["n_pos"].as_f64().unwrap() - r.n_pos).abs() < 1e-12);
    assert!((v["n_neg"].as_f64().unwrap() + 1.5).abs() < 0.1);
    let d = v["diagrams"].as_array().unwrap();
    assert_eq!(d.len(), r.diagrams.len());
    assert!(d.len() >= 2, "light and heavy conditions");
    let first = &d[0];
    assert!(first["envelope"].as_array().unwrap().len() > 8);
    let labels: Vec<&str> = first["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["label"].as_str().unwrap())
        .collect();
    for want in ["A", "D", "G", "C+", "C-"] {
        assert!(labels.contains(&want), "{want} in {labels:?}");
    }
    assert_eq!(v["aircraft"]["cert_basis"], "far23");
    assert!(first["points"][0]["clause"]
        .as_str()
        .unwrap()
        .contains("23.33"));
}

#[test]
fn far25_example_is_served() {
    let (_, v) = get(ctx_of("transport_far25.toml"), "/api/vn");
    assert_eq!(v["state"], "ok", "{v}");
    assert_eq!(v["part"], "25");
}

#[test]
fn unreadable_or_invalid_project_is_an_error_with_the_fix() {
    let (st, v) = get(
        Ctx::from_env(Some(root().join("examples/nope.toml"))),
        "/api/vn",
    );
    assert!(st.contains("400"), "{st}");
    assert!(
        v["error"].as_str().unwrap().contains("Check the path"),
        "{v}"
    );

    let d = std::env::temp_dir().join(format!("alder-ui-vn-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let bad = d.join("bad.toml");
    std::fs::write(&bad, "this is not a contract").unwrap();
    let (st, v) = get(Ctx::from_env(Some(bad)), "/api/vn");
    assert!(st.contains("400"), "{st}");
    assert!(
        v["error"].as_str().unwrap().contains("Fix the project"),
        "{v}"
    );
}

#[test]
fn user_limits_project_needs_limits_then_draws_from_them() {
    let text = std::fs::read_to_string(root().join("examples/light_twin_far23.toml"))
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"");
    let d = std::env::temp_dir().join(format!("alder-ui-vn-none-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("none.toml");
    std::fs::write(&p, &text).unwrap();
    let (_, v) = get(Ctx::from_env(Some(p.clone())), "/api/vn");
    assert_eq!(v["state"], "needs_limits", "{v}");
    assert!(v["message"].as_str().unwrap().contains("Load cases"));
    let (st, v) = get(
        Ctx::from_env(Some(p.clone())),
        "/api/vn?n_pos=abc&n_neg=-1.5",
    );
    assert!(
        st.contains("400") && v["error"].as_str().unwrap().contains("number"),
        "{st} {v}"
    );
    let (_, v) = get(
        Ctx::from_env(Some(p.clone())),
        "/api/vn?n_pos=3.8&n_neg=-1.5&ude_vc=50&ude_vd=25",
    );
    assert_eq!(v["state"], "ok", "{v}");
    let c = alder_core::contract::Contract::from_toml_str(&text).unwrap();
    let lim = alder_core::vn_user::UserLimits {
        n_pos: 3.8,
        n_neg: -1.5,
        n_vd_neg: 0.0,
        ude_vc_fps: Some(50.0),
        ude_vd_fps: Some(25.0),
        ude_vg_fps: None,
    };
    let r = alder_core::vn_user::compute(&c, &lim).unwrap();
    assert!((v["n_pos"].as_f64().unwrap() - r.n_pos).abs() < 1e-12);
    assert_eq!(v["diagrams"].as_array().unwrap().len(), r.diagrams.len());
    assert_eq!(v["aircraft"]["cert_basis"], "none");
}

#[test]
fn screen_is_the_real_one_not_the_placeholder() {
    let js = alder_ui::assets::get("screens/vn.js").unwrap().1;
    assert!(js.contains("/api/vn") && js.contains("ALDER.chart"));
    assert!(!js.contains("Not built yet"));
}

#[test]
fn mil_table_i_choice_draws_the_mil_envelope() {
    let text = std::fs::read_to_string(root().join("examples/light_twin_far23.toml"))
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"");
    let d = std::env::temp_dir().join(format!("alder-ui-vn-mil-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("none.toml");
    std::fs::write(&p, &text).unwrap();
    let (_, v) = get(Ctx::from_env(Some(p)), "/api/vn?mil_class=VF");
    assert_eq!(v["state"], "ok", "{v}");
    assert!(v["clause_set"]
        .as_str()
        .unwrap()
        .starts_with("MIL-A-8861B(AS)"));
    assert!((v["n_pos"].as_f64().unwrap() - 7.5).abs() < 1e-12);
}
