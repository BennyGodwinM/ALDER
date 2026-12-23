//! The Import screen writes the same contract as `alder import mass|modes`.

use alder_ui::app::{App, Request};
use alder_ui::service::Ctx;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A folder holding a copy of an example contract.
fn project(name: &str) -> (PathBuf, PathBuf) {
    let d = std::env::temp_dir().join(format!("alder-cli-import-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let c = d.join("c.toml");
    std::fs::copy(root().join("examples/light_twin_far23.toml"), &c).unwrap();
    (d, c)
}

/// What the command writes for these arguments, with `-o <file>` added.
fn cli(args: &[&str], out: &Path) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_alder"))
        .args(args)
        .arg("-o")
        .arg(out)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    std::fs::read_to_string(out).unwrap()
}

fn post(app: &App, url: &str, body: &[u8]) -> Value {
    let r = app.respond(&Request {
        method: "POST",
        url,
        token: Some(&app.token),
        file_name: None,
        body,
    });
    let v: Value = serde_json::from_slice(&r.body).unwrap();
    assert_eq!(r.status, 200, "{v}");
    v
}

/// Upload `file` with the request `req`, apply the preview, and return the written contract.
fn screen(contract: &Path, source: &str, req: Value, file: &[u8]) -> String {
    let app = App::new(Ctx::from_env(Some(contract.to_path_buf())), 0);
    let mut body = req.to_string().into_bytes();
    body.push(b'\n');
    body.extend_from_slice(file);
    let p = post(&app, &format!("/api/import/{source}/upload"), &body);
    let token = json!({"token": p["token"]}).to_string();
    post(&app, "/api/import/apply", token.as_bytes());
    std::fs::read_to_string(contract).unwrap()
}

#[test]
fn mass_list() {
    let csv = "name,group,mass_kg,x_m,y_m,z_m,variable\n\
        wing,structure,190,3.1,0,0.1,\n\
        ballast,other,12.5,0.4,0,0,yes\n";
    for append in [false, true] {
        let (d, c) = project(&format!("mass-{append}"));
        let f = d.join("items.csv");
        std::fs::write(&f, csv).unwrap();
        let (f, into) = (f.to_string_lossy(), c.to_string_lossy());
        let mut args = vec!["import", "mass", &f, "--into", &into];
        if append {
            args.push("--append");
        }
        let expected = cli(&args, &d.join("cli.toml"));
        let req = json!({"append": append, "file": {"name": "items.csv"}});
        assert_eq!(screen(&c, "mass", req, csv.as_bytes()), expected);
    }
}

#[test]
fn normal_modes_from_a_binary_op2_and_every_option() {
    let data = root().join("crates/alder-core/tests/data");
    let (d, c) = project("modes");
    let op2 = data.join("mystran_cantilever.op2");
    let nodes = data.join("mystran_cantilever_nodes.txt");
    let (f, n, into) = (
        op2.to_string_lossy(),
        nodes.to_string_lossy(),
        c.to_string_lossy(),
    );
    let expected = cli(
        &[
            "import",
            "modes",
            &f,
            "--nodes",
            &n,
            "--into",
            &into,
            "--condition",
            "mtow",
            "--surface",
            "wing",
            "--mass-scale",
            "2",
            "--generalised-mass",
            "1.5",
            "--max-modes",
            "2",
            "--fmax",
            "500",
            "--damping",
            "0.02",
            "--component",
            "T3",
        ],
        &d.join("cli.toml"),
    );
    let req = json!({
        "file": {"name": "mystran_cantilever.op2"},
        "nodes": {"path": n},
        "condition": "mtow", "surface": "wing", "mass_scale": "2", "generalised_mass": "1.5",
        "max_modes": "2", "fmax": "500", "damping": "0.02", "component": "T3",
    });
    assert_eq!(
        screen(&c, "modes", req, &std::fs::read(&op2).unwrap()),
        expected
    );
}
