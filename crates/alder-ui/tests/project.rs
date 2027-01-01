use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;

fn call(port: u16, method: &str, path: &str, token: Option<&str>, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let tok = token
        .map(|t| format!("X-Alder-Token: {t}\r\n"))
        .unwrap_or_default();
    write!(
        s,
        "{method} {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n{tok}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let code = out.split(' ').nth(1).unwrap().parse().unwrap();
    (code, out.split("\r\n\r\n").nth(1).unwrap_or("").to_string())
}

fn token(port: u16) -> String {
    let (_, page) = call(port, "GET", "/", None, "");
    let i = page.find("alder-token\" content=\"").unwrap() + 22;
    page[i..i + 32].to_string()
}

fn project(tag: &str) -> PathBuf {
    let src = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/light_twin_far23.toml"
    );
    let dir = std::env::temp_dir().join(format!("alder-ui-project-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("c.toml");
    std::fs::copy(src, &p).unwrap();
    p
}

#[test]
fn no_project_open_says_what_to_do() {
    let (app, server) = App::bind(Ctx::from_env(None), 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    let (code, body) = call(port, "GET", "/api/project", None, "");
    assert_eq!(code, 400);
    assert!(
        body.contains("No project is open") && body.contains("alder ui"),
        "{body}"
    );
}

#[test]
fn edit_validate_undo_round_trip_on_the_real_file() {
    let path = project("edit");
    let before = std::fs::read_to_string(&path).unwrap();
    let (app, server) = App::bind(Ctx::from_env(Some(path.clone())), 0).unwrap();
    let (port, tok) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(server));
    assert_eq!(token(port), tok);

    let (code, body) = call(port, "GET", "/api/project", None, "");
    assert_eq!(code, 200, "{body}");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["editable"], true);
    assert!(v["schema"]["$defs"]["Aircraft"].is_object());
    let mtow = v["contract"]["aircraft"]["mtow_kg"].as_f64().unwrap();

    // POST needs the session token.
    let (code, _) = call(port, "POST", "/api/project/set", None, "{}");
    assert_eq!(code, 403);

    // Set a number: the file changes, comments survive, issues come back.
    let new = mtow + 100.0;
    let (code, body) = call(
        port,
        "POST",
        "/api/project/set",
        Some(&tok),
        &format!(r#"{{"path":["aircraft","mtow_kg"],"value":{new}}}"#),
    );
    assert_eq!(code, 200, "{body}");
    let r: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(r["contract"]["aircraft"]["mtow_kg"].as_f64().unwrap(), new);
    assert_eq!(r["undo_depth"], 1);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(&format!("{new}")) && text.contains('#'));

    // An out-of-range value is accepted by the parser but reported by the validator.
    let (code, body) = call(
        port,
        "POST",
        "/api/project/set",
        Some(&tok),
        r#"{"path":["aircraft","mtow_kg"],"value":-5}"#,
    );
    assert_eq!(code, 200);
    let r: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(
        r["issues"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["path"] == "aircraft.mtow_kg" && i["severity"] == "error"),
        "{body}"
    );

    // Wrong type is refused and nothing is written.
    let now = std::fs::read_to_string(&path).unwrap();
    let (code, body) = call(
        port,
        "POST",
        "/api/project/set",
        Some(&tok),
        r#"{"path":["aircraft","mtow_kg"],"value":"heavy"}"#,
    );
    assert_eq!(code, 400);
    assert!(body.contains("Nothing was changed"), "{body}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), now);

    // Add and remove a mass item row, then clear an optional value.
    let n_items = r["contract"]["mass"]["items"].as_array().unwrap().len();
    let item =
        r#"{"name":"Test ballast","group":"other","mass_kg":10.0,"position_m":[1.0,0.0,0.0]}"#;
    let (code, body) = call(
        port,
        "POST",
        "/api/project/set",
        Some(&tok),
        &format!(r#"{{"path":["mass","items",{n_items}],"value":{item}}}"#),
    );
    assert_eq!(code, 200, "{body}");
    let r: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        r["contract"]["mass"]["items"].as_array().unwrap().len(),
        n_items + 1
    );
    let (code, body) = call(
        port,
        "POST",
        "/api/project/remove",
        Some(&tok),
        &format!(r#"{{"path":["mass","items",{n_items}]}}"#),
    );
    assert_eq!(code, 200, "{body}");
    let (code, _) = call(
        port,
        "POST",
        "/api/project/set",
        Some(&tok),
        r#"{"path":["aircraft","cert_amendment"],"value":null}"#,
    );
    assert_eq!(code, 200);

    // Undo every edit: the file returns to its original text.
    loop {
        let (code, body) = call(port, "POST", "/api/project/undo", Some(&tok), "{}");
        assert_eq!(code, 200, "{body}");
        let r: serde_json::Value = serde_json::from_str(&body).unwrap();
        if r["undo_depth"] == 0 {
            break;
        }
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    let (code, body) = call(port, "POST", "/api/project/undo", Some(&tok), "{}");
    assert_eq!(code, 400);
    assert!(body.contains("Nothing to undo"));
}

#[test]
fn undo_never_writes_one_projects_text_into_another() {
    let a = project("undo-a");
    let b = project("undo-b");
    let (app, server) = App::bind(Ctx::from_env(Some(a)), 0).unwrap();
    let (port, tok) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(server));
    let (code, body) = call(
        port,
        "POST",
        "/api/project/set",
        Some(&tok),
        r#"{"path":["aircraft","mtow_kg"],"value":2100}"#,
    );
    assert_eq!(code, 200, "{body}");
    let open = serde_json::json!({"path": b}).to_string();
    let (code, body) = call(port, "POST", "/api/project/open", Some(&tok), &open);
    assert_eq!(code, 200, "{body}");
    let before = std::fs::read_to_string(&b).unwrap();
    let (code, body) = call(port, "POST", "/api/project/undo", Some(&tok), "{}");
    assert_eq!(code, 400);
    assert!(body.contains("Nothing to undo"), "{body}");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), before);
}

#[test]
fn a_row_index_past_any_list_is_an_error_not_a_crash() {
    let path = project("huge-index");
    let before = std::fs::read_to_string(&path).unwrap();
    let (app, server) = App::bind(Ctx::from_env(Some(path.clone())), 0).unwrap();
    let (port, tok) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(server));
    let (code, body) = call(
        port,
        "POST",
        "/api/project/set",
        Some(&tok),
        r#"{"path":["surfaces",18446744073709551615],"value":1}"#,
    );
    assert_eq!(code, 400, "{body}");
    assert!(body.contains("does not exist"), "{body}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn the_first_row_of_a_list_the_file_does_not_have_can_be_added() {
    let path = project("first-row");
    let before = std::fs::read_to_string(&path).unwrap();
    assert!(!before.contains("[[mass.loadings]]") && !before.contains("[[angular_conditions]]"));
    let (app, server) = App::bind(Ctx::from_env(Some(path.clone())), 0).unwrap();
    let (port, tok) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(server));
    // What "Add loading" and "Add angular condition" on the Project screen send.
    for (body, list) in [
        (
            r#"{"path":["mass","loadings",0],"value":{"name":"ferry","fill":[]}}"#,
            "/mass/loadings",
        ),
        (
            r#"{"path":["angular_conditions",0],"value":{"name":"yaw","clause":"23.371(a)","load_factor":2.5}}"#,
            "/angular_conditions",
        ),
    ] {
        let (code, out) = call(port, "POST", "/api/project/set", Some(&tok), body);
        assert_eq!(code, 200, "{list}: {out}");
        let r: serde_json::Value = serde_json::from_str(&out).unwrap();
        let rows = r["contract"].pointer(list).and_then(|v| v.as_array());
        assert_eq!(rows.map(Vec::len), Some(1), "{list}: {out}");
    }
    for _ in 0..2 {
        let (code, out) = call(port, "POST", "/api/project/undo", Some(&tok), "{}");
        assert_eq!(code, 200, "{out}");
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    // A row of a list that belongs to a row that is not there is still refused.
    let (code, out) = call(
        port,
        "POST",
        "/api/project/set",
        Some(&tok),
        r#"{"path":["propulsion","engines",40,"failure_loads",0],"value":{}}"#,
    );
    assert_eq!(code, 400, "{out}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
}
