//! Point masses that differ between the wings, on the screens: the critical values come with rows,
//! plots and breakdowns of the side that sets them.

use alder_ui::server::App;
use alder_ui::service::Ctx;
use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;

fn get(port: u16, path: &str) -> Value {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    assert_eq!(&out[9..12], "200", "{out}");
    serde_json::from_str(out.split("\r\n\r\n").nth(1).unwrap()).unwrap()
}

/// A store on the right wing: the left wing governs shear and bending.
fn serve() -> (u16, PathBuf) {
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut text = std::fs::read_to_string(examples.join("light_twin_far23.toml")).unwrap();
    text.push_str("\n[[mass.items]]\nname = \"store\"\ngroup = \"payload\"\nmass_kg = 80.0\nposition_m = [0.8, 5.0, 0.0]\n");
    let p = std::env::temp_dir().join(format!("alder-ui-asym-{}.toml", std::process::id()));
    std::fs::write(&p, text).unwrap();
    let (app, server) = App::bind(Ctx::from_env(Some(p.clone())), 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    (port, p)
}

#[test]
fn critical_cases_of_the_left_wing_have_rows_plots_and_breakdowns() {
    let (port, file) = serve();

    let v = get(port, "/api/cases");
    let rows = v["cases"].as_array().unwrap();
    for e in v["critical"].as_array().unwrap() {
        let row = rows.iter().find(|r| r["label"] == e["case"]);
        let row = row.unwrap_or_else(|| panic!("no row for {e}"));
        assert!(row["governs"].as_array().unwrap().contains(&e["quantity"]));
    }
    let parts = get(port, "/api/cases?scope=components");
    let parts = parts["tables"][0]["rows"].as_array().unwrap();
    for e in v["critical"].as_array().unwrap() {
        assert!(parts.iter().any(|r| r["label"] == e["case"]), "{e}");
    }

    let s = get(port, "/api/spanwise");
    let cases = s["cases"].as_array().unwrap();
    let top = cases
        .iter()
        .map(|c| c["root"]["bending_knm"].as_f64().unwrap())
        .fold(f64::MIN, f64::max);
    // The largest plotted root value is the critical one, and it is on the left wing.
    let envelope = s["envelope"]["bending_max_knm"][0].as_f64().unwrap();
    assert!((top - envelope).abs() < 1e-9, "{top} {envelope}");
    let left = cases
        .iter()
        .find(|c| c["root"]["bending_knm"].as_f64().unwrap() == top)
        .unwrap();
    assert_eq!(left["side"], "left");
    assert!(left["label"].as_str().unwrap().ends_with("(left wing)"));

    // The overview counts cases, not sides.
    let right = rows
        .iter()
        .filter(|r| !r["label"].as_str().unwrap().ends_with("(left wing)"))
        .count();
    assert!(right < rows.len());
    assert_eq!(get(port, "/api/overview")["loads"]["computed"], right);
    std::fs::remove_file(file).ok();
}

#[test]
fn overview_computes_the_vn_of_a_plugin_contract() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugin_light_twin.toml");
    let (app, server) = App::bind(Ctx::from_env(Some(p)), 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    assert_eq!(get(port, "/api/overview")["vn"]["state"], "computed");
}
