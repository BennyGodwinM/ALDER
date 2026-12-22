use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;

fn api(contract: Option<&str>) -> serde_json::Value {
    let path = contract.map(|f| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples")
            .join(f)
    });
    let (app, server) = App::bind(Ctx::from_env(path), 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "GET /api/margins HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    // HTTP/1.0 keeps the server from chunking a large body.
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    assert!(out.contains(" 200 "), "{out}");
    serde_json::from_str(out.split_once("\r\n\r\n").unwrap().1).unwrap()
}

#[test]
fn margins_of_the_wing_box_example() {
    let v = api(Some("light_twin_wing_box.toml"));
    assert_eq!(v["state"], "ok", "{v}");
    assert_eq!(v["sections"].as_array().unwrap().len(), 4);
    let lowest = v["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["checks"].as_array().unwrap())
        .filter_map(|k| k["margin"].as_f64())
        .fold(f64::INFINITY, f64::min);
    assert_eq!(v["critical"]["margin"].as_f64().unwrap(), lowest);
    assert!(v["cases"].as_u64().unwrap() > 0);
}

#[test]
fn margins_without_a_box_or_a_project_say_so() {
    assert_eq!(api(Some("light_twin_far23.toml"))["state"], "no_box");
    assert_eq!(api(None)["state"], "empty");
}
