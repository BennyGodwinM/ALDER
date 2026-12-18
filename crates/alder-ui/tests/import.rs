//! Import screen API: the real AVIDES and ORION importers behind /api/import/*.
use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn project(name: &str) -> (Ctx, PathBuf) {
    let d = std::env::temp_dir().join(format!("alder-ui-import-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let c = d.join("c.toml");
    // Items are matched by name: name the two structure items as the AVIDES export does.
    let t = std::fs::read_to_string(root().join("examples/light_twin_far23.toml"))
        .unwrap()
        .replace("\"wing structure\"", "\"wing\"")
        .replace("\"fuselage and tail structure\"", "\"fuselage and tail\"");
    std::fs::write(&c, t).unwrap();
    (Ctx::from_env(Some(c)), d)
}

fn post(port: u16, token: &str, path: &str, name: &str, body: &[u8]) -> (u16, serde_json::Value) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Alder-Token: {token}\r\nX-File-Name: {name}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    s.write_all(body).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let status = out.split_whitespace().nth(1).unwrap().parse().unwrap();
    let json = out.split("\r\n\r\n").nth(1).unwrap_or("{}");
    (status, serde_json::from_str(json).unwrap())
}

fn serve(ctx: Ctx) -> (u16, String) {
    let (app, server) = App::bind(ctx, 0).unwrap();
    let (port, token) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(server));
    (port, token)
}

#[test]
fn avides_dry_run_then_apply_keeps_a_backup() {
    let (ctx, d) = project("avides");
    let before = std::fs::read(d.join("c.toml")).unwrap();
    let (port, tok) = serve(ctx);
    let ex = std::fs::read(root().join("examples/avides/exchange_light_twin_export.toml")).unwrap();
    let (st, p) = post(port, &tok, "/api/import/avides/preview", "ex.toml", &ex);
    assert_eq!(st, 200, "{p}");
    assert_eq!(p["source"], "avides");
    assert!(
        !p["rows"].as_array().unwrap().is_empty(),
        "the export changes something: {p}"
    );
    assert!(p["blocked"].is_null(), "{p}");
    assert!(
        !p["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["field"] == "aircraft.cert_basis"),
        "the user's certification basis is not overwritten: {p}"
    );
    assert_eq!(
        std::fs::read(d.join("c.toml")).unwrap(),
        before,
        "a preview writes nothing"
    );
    let n = p["changes"].as_u64().unwrap();
    assert!(n > 0);
    let (st, a) = post(
        port,
        &tok,
        "/api/import/apply",
        "x",
        format!("{{\"token\":\"{}\"}}", p["token"].as_str().unwrap()).as_bytes(),
    );
    assert_eq!(st, 200, "{a}");
    let backup = d.join(a["backup"].as_str().unwrap());
    assert_eq!(std::fs::read(backup).unwrap(), before);
    let after = std::fs::read_to_string(d.join("c.toml")).unwrap();
    assert!(
        alder_core::contract::Contract::from_toml_str(&after).is_ok(),
        "written file is a contract"
    );
    assert!(
        after.contains("AVIDES") || after.contains("avides"),
        "provenance names the source"
    );
    // A second apply of the same preview is refused.
    let (st, e) = post(
        port,
        &tok,
        "/api/import/apply",
        "x",
        format!("{{\"token\":\"{}\"}}", p["token"].as_str().unwrap()).as_bytes(),
    );
    assert_eq!(st, 400);
    assert!(e["error"].as_str().unwrap().contains("expired"), "{e}");
}

#[test]
fn orion_adds_sectional_loads_by_path() {
    let (ctx, d) = project("orion");
    let (port, tok) = serve(ctx);
    let f = root().join("examples/orion/wing_body_cruise.toml");
    let body = serde_json::json!({"path": f.to_string_lossy()}).to_string();
    let (st, p) = post(
        port,
        &tok,
        "/api/import/orion/preview-path",
        "",
        body.as_bytes(),
    );
    assert_eq!(st, 200, "{p}");
    assert!(p["rows"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["field"].as_str().unwrap().starts_with("aero.sectional")));
    assert!(
        !p["notes"].as_array().unwrap().is_empty(),
        "importer notes are passed on"
    );
    let (st, _) = post(
        port,
        &tok,
        "/api/import/apply",
        "x",
        format!("{{\"token\":\"{}\"}}", p["token"].as_str().unwrap()).as_bytes(),
    );
    assert_eq!(st, 200);
    assert!(std::fs::read_to_string(d.join("c.toml"))
        .unwrap()
        .contains("sectional"));
}

#[test]
fn errors_name_the_problem_and_the_next_step() {
    let (ctx, d) = project("errors");
    let (port, tok) = serve(ctx);
    let dir = serde_json::json!({"path": d.to_string_lossy()}).to_string();
    let (st, e) = post(
        port,
        &tok,
        "/api/import/orion/preview-path",
        "",
        dir.as_bytes(),
    );
    assert_eq!(st, 400);
    assert!(e["error"].as_str().unwrap().contains("is a folder"), "{e}");
    let (st, e) = post(
        port,
        &tok,
        "/api/import/avides/preview",
        "x.json",
        b"not json",
    );
    assert_eq!(st, 400);
    assert!(
        e["error"]
            .as_str()
            .unwrap()
            .contains("not a valid AVIDES export"),
        "{e}"
    );
    let (st, e) = post(port, &tok, "/api/import/nasa/preview", "x.json", b"{}");
    assert_eq!(st, 400, "{e}");
    let (st, _) = post(port, "wrong", "/api/import/avides/preview", "x.json", b"{}");
    assert_eq!(st, 403, "the session token is required");
    // The contract changed after the preview: apply refuses and says what to do.
    let ex = std::fs::read(root().join("examples/avides/exchange_light_twin_export.toml")).unwrap();
    let (_, p) = post(port, &tok, "/api/import/avides/preview", "ex.toml", &ex);
    let c = d.join("c.toml");
    let t = std::fs::read_to_string(&c).unwrap();
    std::fs::write(&c, format!("{t}\n# edited\n")).unwrap();
    let (st, e) = post(
        port,
        &tok,
        "/api/import/apply",
        "x",
        format!("{{\"token\":\"{}\"}}", p["token"].as_str().unwrap()).as_bytes(),
    );
    assert_eq!(st, 400);
    assert!(
        e["error"]
            .as_str()
            .unwrap()
            .contains("changed after the preview"),
        "{e}"
    );
}

#[test]
fn without_a_project_orion_is_refused_and_avides_cannot_apply() {
    let (port, tok) = serve(Ctx::from_env(None));
    let o = std::fs::read(root().join("examples/orion/wing_body_cruise.toml")).unwrap();
    let (st, e) = post(port, &tok, "/api/import/orion/preview", "o.toml", &o);
    assert_eq!(st, 400);
    assert!(e["error"]
        .as_str()
        .unwrap()
        .contains("alder ui <contract.toml>"));
    let a = std::fs::read(root().join("examples/avides/exchange_light_twin_export.toml")).unwrap();
    let (st, p) = post(port, &tok, "/api/import/avides/preview", "a.toml", &a);
    assert_eq!(st, 200, "{p}");
    assert!(
        p["blocked"].is_string(),
        "apply is blocked with a reason: {p}"
    );
}

#[test]
fn unmatched_names_leave_gaps_and_block_apply() {
    let d = std::env::temp_dir().join(format!("alder-ui-import-gap-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let c = d.join("c.toml");
    std::fs::copy(root().join("examples/light_twin_far23.toml"), &c).unwrap();
    let (port, tok) = serve(Ctx::from_env(Some(c)));
    let a = std::fs::read(root().join("examples/avides/exchange_light_twin_export.toml")).unwrap();
    let (st, p) = post(port, &tok, "/api/import/avides/preview", "a.toml", &a);
    assert_eq!(st, 200);
    assert!(
        p["blocked"].as_str().unwrap().contains("required value"),
        "{p}"
    );
    assert!(!p["gaps"].as_array().unwrap().is_empty());
}

fn ex(name: &str) -> String {
    root()
        .join("examples/avides")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

#[test]
fn native_project_with_supplement_and_cert_basis() {
    let (port, tok) = serve(Ctx::from_env(None));
    let run = |v: serde_json::Value| {
        post(
            port,
            &tok,
            "/api/import/avides/run",
            "",
            v.to_string().as_bytes(),
        )
    };
    let mut req = serde_json::json!({
        "mode": "native",
        "project": {"path": ex("light_twin_far23.project.toml")},
        "solution": {"path": ex("light_twin_far23.solution.json")},
        "vn": {"path": ex("light_twin_far23.vn.json")},
    });
    let (st, p) = run(req.clone());
    assert_eq!(st, 200, "{p}");
    let gaps = p["gaps"].as_array().unwrap().len();
    assert!(gaps > 0, "the native files leave gaps: {p}");
    assert!(p["blocked"].is_string());
    // A supplement closes them; the chosen certification basis is used.
    req["supplement"] = serde_json::json!({"path": ex("light_twin_far23.supplement.toml")});
    req["cert_basis"] = "far23".into();
    req["cert_amendment"] = "Amendment 23-64".into();
    let (st, q) = run(req.clone());
    assert_eq!(st, 200, "{q}");
    assert!(
        q["gaps"].as_array().unwrap().len() < gaps,
        "supplement closes gaps: {q}"
    );
    let rows = q["rows"].as_array().unwrap();
    assert!(
        rows.iter()
            .any(|r| r["field"] == "aircraft.cert_basis" && r["incoming"] == "far23"),
        "{q}"
    );
    // Bad basis and missing inputs say what to do.
    req["cert_basis"] = "faa".into();
    let (st, e) = run(req.clone());
    assert_eq!(st, 400);
    assert!(
        e["error"].as_str().unwrap().contains("Choose one of"),
        "{e}"
    );
    let (st, e) = run(
        serde_json::json!({"mode": "native", "project": {"path": ex("light_twin_far23.project.toml")}}),
    );
    assert_eq!(st, 400);
    assert!(e["error"].as_str().unwrap().contains("solution"), "{e}");
}

#[test]
fn chosen_cert_basis_replaces_the_contract_value() {
    let (ctx, d) = project("cert");
    let (port, tok) = serve(ctx);
    let body = serde_json::json!({
        "file": {"path": ex("exchange_light_twin_export.toml")}, "cert_basis": "cs23", "cert_amendment": "CS-23 Amdt 5"
    });
    let (st, p) = post(
        port,
        &tok,
        "/api/import/avides/run",
        "",
        body.to_string().as_bytes(),
    );
    assert_eq!(st, 200, "{p}");
    assert!(
        p["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["field"] == "aircraft.cert_basis"
                && r["incoming"] == "cs23"
                && r["action"] == "replace"),
        "{p}"
    );
    let (st, _) = post(
        port,
        &tok,
        "/api/import/apply",
        "",
        format!("{{\"token\":\"{}\"}}", p["token"].as_str().unwrap()).as_bytes(),
    );
    assert_eq!(st, 200);
    assert!(std::fs::read_to_string(d.join("c.toml"))
        .unwrap()
        .contains("cs23"));
}
