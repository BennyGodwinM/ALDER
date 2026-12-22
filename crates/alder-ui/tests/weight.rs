use alder_ui::server::App;
use alder_ui::service::Ctx;
use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};

fn call(port: u16, method: &str, path: &str, token: Option<&str>, body: &str) -> (u16, Value) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let tok = token
        .map(|t| format!("X-Alder-Token: {t}\r\n"))
        .unwrap_or_default();
    write!(
        s,
        "{method} {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n{tok}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let code = out.split(' ').nth(1).unwrap().parse().unwrap();
    let body = out.split_once("\r\n\r\n").unwrap().1;
    (code, serde_json::from_str(body).unwrap_or(Value::Null))
}

fn serve(path: Option<PathBuf>) -> (u16, String) {
    let (app, server) = App::bind(Ctx::from_env(path), 0).unwrap();
    let (port, token) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(server));
    (port, token)
}

fn project(tag: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/light_twin_wb_far23.toml");
    let dir = std::env::temp_dir().join(format!("alder-ui-weight-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("c.toml");
    std::fs::copy(src, &p).unwrap();
    p
}

fn weight(port: u16) -> Value {
    let (code, v) = call(port, "GET", "/api/weight", None, "");
    assert_eq!(code, 200, "{v}");
    v
}

#[test]
fn no_project_is_an_empty_state() {
    let (port, _) = serve(None);
    assert_eq!(weight(port)["state"], "empty");
}

#[test]
fn conditions_items_and_loadings_of_the_example() {
    let (port, _) = serve(Some(project("read")));
    let v = weight(port);
    assert_eq!(v["state"], "ok", "{v}");
    assert_eq!(v["loadings"].as_array().unwrap().len(), 4);
    assert_eq!(v["items"].as_array().unwrap().len(), 14);
    let conditions = v["conditions"].as_array().unwrap();
    assert!(conditions.iter().any(|c| c["source"] == "forward limit"));
    for c in conditions {
        assert!(c["ixx_kgm2"].as_f64().unwrap() > 0.0, "{c}");
    }
    assert_eq!(
        v["wing_distribution"].as_array().unwrap().len(),
        conditions.len()
    );
    assert_eq!(
        v["fuselage_distribution"].as_array().unwrap().len(),
        conditions.len()
    );
}

#[test]
fn csv_import_replaces_the_items_and_undo_restores_them() {
    let path = project("csv");
    let before = std::fs::read_to_string(&path).unwrap();
    let (port, tok) = serve(Some(path.clone()));
    let csv = "name,group,mass_kg,x_m,y_m,z_m\nwing,structure,900,0.5,0,0\n";

    let (code, _) = call(port, "POST", "/api/weight/items-csv", None, csv);
    assert_eq!(code, 403);

    let bad = "name,group,mass_kg,x_m,y_m,z_m\nwing,structure,ten,0,0,0\n";
    let (code, v) = call(port, "POST", "/api/weight/items-csv", Some(&tok), bad);
    assert_eq!(code, 400, "{v}");
    assert!(v.to_string().contains("row 2"), "{v}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);

    let (code, v) = call(port, "POST", "/api/weight/items-csv", Some(&tok), csv);
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["items"], 1);
    // The declared loadings name items that are gone, so the screen reports it and offers Undo.
    let v = weight(port);
    assert_eq!(v["state"], "invalid", "{v}");
    assert_eq!(v["undo_depth"], 1);

    let (code, v) = call(port, "POST", "/api/project/undo", Some(&tok), "{}");
    assert_eq!(code, 200, "{v}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
}
