use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn get(ctx: Ctx) -> serde_json::Value {
    let (app, server) = App::bind(ctx, 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "GET /api/trace HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    // HTTP/1.0 avoids chunked framing: take the outermost JSON object
    let body = out.split("\r\n\r\n").nth(1).unwrap();
    serde_json::from_str(&body[body.find('{').unwrap()..=body.rfind('}').unwrap()]).unwrap()
}

#[test]
fn no_project_is_an_empty_state() {
    let v = get(Ctx::from_env(None));
    assert_eq!(v["state"], "empty");
    assert!(v["message"].as_str().unwrap().contains("alder ui"));
}

#[test]
fn unreadable_project_is_an_error_state_with_next_action() {
    let v = get(Ctx::from_env(Some("/nonexistent/x.toml".into())));
    assert_eq!(v["state"], "error");
    assert!(v["message"].as_str().unwrap().contains("reload"));
}

#[test]
fn real_contract_gives_records_with_clauses_and_hashes() {
    let p = root().join("examples/light_twin_far23.toml");
    let bytes = std::fs::read(&p).unwrap();
    let v = get(Ctx::from_env(Some(p)));
    assert_eq!(v["state"], "ok", "{v}");
    assert_eq!(
        v["contract_sha256"],
        alder_core::manifest::sha256_hex(&bytes)
    );
    let rs = v["results"].as_array().unwrap();
    assert!(rs.iter().any(|r| r["group"] == "V-n"));
    assert!(rs.iter().any(|r| r["group"] == "Wing root"));
    for r in rs {
        assert!(!r["clauses"].as_array().unwrap().is_empty(), "{r}");
        assert_eq!(r["record_sha256"].as_str().unwrap().len(), 64);
    }
    // deterministic: a second request gives the same hashes
    let v2 = get(Ctx::from_env(Some(
        root().join("examples/light_twin_far23.toml"),
    )));
    assert_eq!(v["results"], v2["results"]);
}

#[test]
fn plugin_override_and_outputs_are_reported() {
    let p = root().join("examples/plugin_light_twin.toml");
    let v = get(Ctx::from_env(Some(p)));
    let o = v["overrides"].as_array().unwrap();
    assert!(
        o.iter()
            .any(|x| x["param"] == "n_pos" && x["value"] == 3.8 && x["in_range"] == true),
        "{v}"
    );
    assert!(v["outputs"].is_array());
    // a project without plugins has no overrides
    let v = get(Ctx::from_env(Some(
        root().join("examples/light_twin_far23.toml"),
    )));
    assert!(v["overrides"].as_array().unwrap().is_empty());
}

#[test]
fn outputs_list_the_last_export_with_the_hash_of_each_file() {
    let d = std::env::temp_dir().join(format!("alder-trace-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let ctx = Ctx::from_env(Some(root().join("examples/light_twin_far23.toml")));
    let body = serde_json::json!({"format": "html", "out": d.to_string_lossy()}).to_string();
    alder_ui::api::report::post(&ctx, None, "/api/report/generate", body.as_bytes()).unwrap();
    let v = get(ctx);
    let outs = v["outputs"].as_array().unwrap();
    assert!(!outs.is_empty(), "{v}");
    for o in outs {
        let bytes = std::fs::read(d.join(o["file"].as_str().unwrap())).unwrap();
        assert_eq!(o["sha256"], alder_core::manifest::sha256_hex(&bytes));
        assert_eq!(o["status"], "on_disk");
    }
}
