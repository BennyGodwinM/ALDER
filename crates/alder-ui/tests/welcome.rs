use alder_ui::server::App;
use alder_ui::service::Ctx;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alder-ui-welcome-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn request(port: u16, method: &str, path: &str, token: Option<&str>, body: &Value) -> (u16, Value) {
    let body = body.to_string();
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let tok = token
        .map(|t| format!("X-Alder-Token: {t}\r\n"))
        .unwrap_or_default();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{tok}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let status = out[9..12].parse().unwrap();
    let json = out.split("\r\n\r\n").nth(1).unwrap_or("");
    (status, serde_json::from_str(json).unwrap_or(Value::Null))
}

fn server(name: &str) -> (u16, String, PathBuf) {
    let d = tmp(name);
    let mut ctx = Ctx::from_env(None);
    ctx.user_dir = Some(d.join("home").join("plugins"));
    let (app, srv) = App::bind(ctx, 0).unwrap();
    let (port, token) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(srv));
    (port, token, d)
}

#[test]
fn empty_state_lists_templates_and_no_recent() {
    let (port, _t, _d) = server("empty");
    let (st, v) = request(port, "GET", "/api/welcome", None, &json!({}));
    assert_eq!(st, 200);
    assert_eq!(v["recent"].as_array().unwrap().len(), 0);
    assert!(v["warning"].is_null());
    let ids: Vec<_> = v["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["far23", "far25", "blank"]);
}

#[test]
fn every_template_is_a_valid_contract_and_new_project_is_remembered() {
    let (port, tok, d) = server("new");
    for id in ["far23", "far25", "blank"] {
        let p = d.join(format!("{id}.toml"));
        let (st, v) = request(
            port,
            "POST",
            "/api/welcome/new",
            Some(&tok),
            &json!({"template": id, "path": p}),
        );
        assert_eq!(st, 200, "{id}: {v}");
        // The file we wrote opens and has no validation errors (what `alder validate` checks).
        let (st, o) = request(
            port,
            "POST",
            "/api/welcome/open",
            Some(&tok),
            &json!({"path": p}),
        );
        assert_eq!(st, 200, "{id}: {o}");
        assert_eq!(o["errors"], 0, "{id}: {o}");
    }
    let (_, v) = request(port, "GET", "/api/welcome", None, &json!({}));
    let recent = v["recent"].as_array().unwrap();
    assert_eq!(recent.len(), 3);
    assert!(
        recent[0]["path"].as_str().unwrap().ends_with("blank.toml"),
        "newest first"
    );
    assert!(recent.iter().all(|r| r["exists"] == true));
    assert!(recent[0]["open_command"]
        .as_str()
        .unwrap()
        .starts_with("alder ui "));
    // The list survives on disk in the user folder, not the project.
    assert!(d.join("home").join("recent.json").is_file());
}

#[test]
fn refusals_name_the_problem_and_the_next_step() {
    let (port, tok, d) = server("err");
    let p = d.join("a.toml");
    let new = |body: Value| request(port, "POST", "/api/welcome/new", Some(&tok), &body);
    assert_eq!(new(json!({"template": "blank", "path": p})).0, 200);
    let (st, v) = new(json!({"template": "blank", "path": p}));
    assert_eq!(st, 400);
    assert!(
        v["error"].as_str().unwrap().contains("already exists"),
        "{v}"
    );
    let (_, v) = new(json!({"template": "blank", "path": d.join("x.txt")}));
    assert!(v["error"].as_str().unwrap().contains(".toml"), "{v}");
    let (_, v) = new(json!({"template": "blank", "path": d.join("none").join("x.toml")}));
    assert!(
        v["error"].as_str().unwrap().contains("does not exist"),
        "{v}"
    );
    let (_, v) = new(json!({"template": "nope", "path": d.join("y.toml")}));
    assert!(
        v["error"].as_str().unwrap().contains("Unknown template"),
        "{v}"
    );
    let (_, v) = new(json!({"template": "blank", "path": ""}));
    assert!(v["error"].as_str().unwrap().contains("empty"), "{v}");
    // Opening a missing, a broken and an invalid file.
    let open = |path: &PathBuf| {
        request(
            port,
            "POST",
            "/api/welcome/open",
            Some(&tok),
            &json!({"path": path}),
        )
    };
    assert!(open(&d.join("missing.toml")).1["error"]
        .as_str()
        .unwrap()
        .contains("Cannot read"));
    std::fs::write(d.join("broken.toml"), "this = [").unwrap();
    assert!(open(&d.join("broken.toml")).1["error"]
        .as_str()
        .unwrap()
        .contains("not valid TOML"));
    let text = std::fs::read_to_string(&p)
        .unwrap()
        .replace("mtow_kg = 2000.0", "mtow_kg = -5.0");
    std::fs::write(d.join("neg.toml"), text).unwrap();
    let (st, v) = open(&d.join("neg.toml"));
    assert_eq!(st, 200);
    assert!(v["errors"].as_u64().unwrap() >= 1, "{v}");
    let (_, w) = request(port, "GET", "/api/welcome", None, &json!({}));
    let paths: Vec<_> = w["recent"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["path"].as_str().unwrap().to_string())
        .collect();
    assert!(
        !paths.iter().any(|p| p.ends_with("neg.toml")),
        "invalid files are not added to recent"
    );
}

#[test]
fn recent_marks_missing_files_and_forget_removes_only_the_entry() {
    let (port, tok, d) = server("forget");
    let p = d.join("a.toml");
    request(
        port,
        "POST",
        "/api/welcome/new",
        Some(&tok),
        &json!({"template": "far23", "path": p}),
    );
    std::fs::remove_file(&p).unwrap();
    let (_, v) = request(port, "GET", "/api/welcome", None, &json!({}));
    assert_eq!(v["recent"][0]["exists"], false);
    let (st, _) = request(
        port,
        "POST",
        "/api/welcome/forget",
        Some(&tok),
        &json!({"path": p}),
    );
    assert_eq!(st, 200);
    let (_, v) = request(port, "GET", "/api/welcome", None, &json!({}));
    assert_eq!(v["recent"].as_array().unwrap().len(), 0);
}

#[test]
fn damaged_recent_list_is_reported_not_fatal_and_posts_need_the_token() {
    let (port, tok, d) = server("bad");
    std::fs::create_dir_all(d.join("home")).unwrap();
    std::fs::write(d.join("home").join("recent.json"), "{oops").unwrap();
    let (st, v) = request(port, "GET", "/api/welcome", None, &json!({}));
    assert_eq!(st, 200);
    assert!(v["warning"].as_str().unwrap().contains("damaged"), "{v}");
    let (st, _) = request(
        port,
        "POST",
        "/api/welcome/new",
        None,
        &json!({"template": "blank", "path": d.join("z.toml")}),
    );
    assert_eq!(st, 403);
    assert!(!d.join("z.toml").exists());
    // A new project still works and replaces the damaged list.
    let (st, _) = request(
        port,
        "POST",
        "/api/welcome/new",
        Some(&tok),
        &json!({"template": "blank", "path": d.join("z.toml")}),
    );
    assert_eq!(st, 200);
}
