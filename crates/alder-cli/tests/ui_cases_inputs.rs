//! The inputs of the Load cases screen (`GET /api/cases`) give the numbers of the command with the
//! matching flag: `--cylinders`, `--n-inertia` and `--mil-basic-kg`.

use alder_ui::app::{App, Request};
use alder_ui::service::Ctx;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn api(contract: &Path, query: &str) -> Value {
    let app = App::new(Ctx::from_env(Some(contract.to_path_buf())), 0);
    let url = format!("/api/cases?{query}");
    let reply = app.respond(&Request {
        method: "GET",
        url: &url,
        token: None,
        file_name: None,
        body: b"",
    });
    serde_json::from_slice(&reply.body).unwrap()
}

/// What `alder <args> <contract> <flags>` prints.
fn cli(command: &str, contract: &Path, flags: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_alder"))
        .arg(command)
        .arg(contract)
        .args(flags)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "alder {command} {flags:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// The `--json` file of the command.
fn cli_json(command: &str, contract: &Path, flags: &[&str]) -> Value {
    let dir = std::env::temp_dir().join(format!(
        "alder-cases-inputs-{command}-{}-{}",
        flags.join("_"),
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("out.json");
    let mut all = flags.to_vec();
    all.extend(["--json", file.to_str().unwrap()]);
    cli(command, contract, &all);
    let v = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    v
}

/// The number as the screen and the command print it, for tables compared by their printed text.
fn p(v: &Value, scale: f64, decimals: usize) -> String {
    format!("{:.decimals$}", v.as_f64().unwrap() / scale)
}

fn note(v: &Value) -> &str {
    v["tables"][0]["note"].as_str().unwrap()
}

/// A piston twin with the power and rpm a torque case needs (SYNTHETIC rpm).
fn piston_twin() -> PathBuf {
    let text = std::fs::read_to_string(example("light_twin_gear_far23.toml")).unwrap();
    let with_rpm = text.replace("power_w = 190000.0", "power_w = 190000.0\nrpm = 2700.0");
    assert_ne!(text, with_rpm);
    let path = std::env::temp_dir().join(format!("alder-piston-twin-{}.toml", std::process::id()));
    std::fs::write(&path, with_rpm).unwrap();
    path
}

#[test]
fn cylinders_match_the_engine_command() {
    let c = piston_twin();
    let blank = api(&c, "scope=engine");
    assert_eq!(blank["input"], "cylinders", "{blank}");
    assert!(note(&blank).ends_with("Piston torque factor ×2 (4 cylinders assumed)."));
    for (n, factor) in [("2", "×4 (2"), ("3", "×3 (3"), ("6", "×1.33 (6")] {
        let d = api(&c, &format!("scope=engine&cylinders={n}"));
        let j = cli_json("engine", &c, &["--cylinders", n]);
        assert_eq!(d["tables"][0]["rows"], j["cases"], "{n} cylinders");
        assert_eq!(d["tables"][1]["rows"], j["gyro"], "{n} cylinders");
        assert!(
            note(&d).contains(&format!("Condition A n = {}.", p(&j["n_a"], 1.0, 3))),
            "{}",
            note(&d)
        );
        assert!(note(&d).contains(factor), "{}", note(&d));
        assert_ne!(d["tables"][0]["rows"], blank["tables"][0]["rows"]);
    }
    std::fs::remove_file(c).unwrap();
}

#[test]
fn cylinders_are_checked_and_only_offered_for_piston_torque() {
    let c = example("light_twin_far23.toml");
    for bad in ["0", "101", "2.5", "six"] {
        let d = api(&c, &format!("scope=engine&cylinders={bad}"));
        assert_eq!(d["state"], "needs_input", "{bad}: {d}");
        assert!(d["field_errors"]["cylinders"].is_string(), "{bad}: {d}");
        assert!(d["tables"].is_null());
    }
    // No power_w and rpm, so no torque case: no factor to state.
    let no_torque = api(
        &example("light_twin_far23.toml"),
        "scope=engine&cylinders=6",
    );
    assert_eq!(no_torque["state"], "ok", "{no_torque}");
    assert!(!note(&no_torque).contains("Piston"), "{}", note(&no_torque));
    // 25.361 has no piston factor, and this transport has no piston engine: no field.
    let far25 = api(&example("transport_far25.toml"), "scope=engine&cylinders=6");
    assert_eq!(far25["state"], "ok", "{far25}");
    assert!(far25["input"].is_null());
    assert!(!note(&far25).contains("Piston"));
}

#[test]
fn drop_test_n_matches_the_ground_command() {
    for name in ["light_twin_gear_far23.toml", "transport_far25.toml"] {
        let c = example(name);
        let blank = api(&c, "scope=ground");
        assert_eq!(blank["input"], "n_inertia", "{blank}");
        assert!(note(&blank).ends_with(", estimated."), "{}", note(&blank));
        for (flags, query) in [
            (vec![], "scope=ground".to_string()),
            (
                vec!["--n-inertia", "3.4"],
                "scope=ground&n_inertia=3.4".into(),
            ),
            (vec!["--n-inertia", "2"], "scope=ground&n_inertia=2".into()),
        ] {
            let d = api(&c, &query);
            let j = cli_json("ground", &c, &flags);
            let mut rows = Vec::new();
            for k in j["cases"].as_array().unwrap() {
                for l in k["legs"].as_array().unwrap() {
                    rows.push(
                        serde_json::json!({"label": k["label"], "clause": k["clause"],
                        "leg": l["leg"], "vertical_n": l["vertical_n"], "drag_n": l["drag_n"],
                        "side_n": l["side_n"]}),
                    );
                }
            }
            assert!(!rows.is_empty());
            assert_eq!(d["tables"][0]["rows"], Value::Array(rows), "{name} {query}");
            let used = format!(
                "n = {}, {}.",
                p(&j["n_inertia"], 1.0, 2),
                j["n_inertia_basis"].as_str().unwrap()
            );
            assert!(note(&d).ends_with(&used), "{name} {query}: {}", note(&d));
        }
    }
    let c = example("light_twin_gear_far23.toml");
    for bad in ["0", "-1", "101", "nan", "x"] {
        let d = api(&c, &format!("scope=ground&n_inertia={bad}"));
        assert!(d["field_errors"]["n_inertia"].is_string(), "{bad}: {d}");
    }
}

/// A `cert_basis = "none"` twin with ailerons, for the MIL views.
fn mil_twin() -> PathBuf {
    let text = std::fs::read_to_string(example("light_twin_far23.toml"))
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"");
    assert!(text.contains("cert_basis = \"none\""));
    // SYNTHETIC aileron data.
    let text = format!(
        "{text}\n[aileron]\neta_start = 0.6\neta_end = 0.95\nmax_deflection_deg = 15.0\ncl_delta_per_rad = 0.12\ncl_p = -0.45\n"
    );
    let path = std::env::temp_dir().join(format!("alder-mil-twin-{}.toml", std::process::id()));
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn basic_mass_matches_the_roll_and_spin_commands() {
    let c = mil_twin();
    let kg = "1500";

    let roll = api(&c, &format!("scope=roll&rules=mil&class=VU&basic_kg={kg}"));
    assert_eq!(roll["state"], "ok", "{roll}");
    let blank = api(&c, "scope=roll&rules=mil&class=VU");
    assert_ne!(roll["tables"][0]["rows"], blank["tables"][0]["rows"]);
    let j = cli_json("roll", &c, &["--mil-class", "VU", "--mil-basic-kg", kg]);
    let cli_rows = j["manoeuvres_25_349_a"].as_array().unwrap();
    let rows = roll["tables"][0]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), cli_rows.len());
    for (r, k) in rows.iter().zip(cli_rows) {
        assert_eq!(r["label"], k["label"]);
        assert_eq!(r["n"], k["n"]);
        assert_eq!(r["v"], k["v_eas_ms"]);
        assert_eq!(r["down_mx"], k["down_aileron_wing_root"]["mx_nm"]);
        assert_eq!(r["other_mx"], k["other_wing_root"]["mx_nm"]);
        assert_eq!(r["down_shear"], k["down_aileron_wing_root"]["shear_n"]);
        assert_eq!(r["other_shear"], k["other_wing_root"]["shear_n"]);
    }

    let spin = api(&c, &format!("scope=spin&class=VU&basic_kg={kg}"));
    assert_eq!(spin["state"], "ok", "{spin}");
    let blank = api(&c, "scope=spin&class=VU");
    assert_ne!(spin["tables"][0]["rows"], blank["tables"][0]["rows"]);
    // `spin` has no --json: compare the two printed tables line by line.
    let printed = cli("spin", &c, &["--mil-class", "VU", "--mil-basic-kg", kg]);
    let words: Vec<String> = printed
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    for r in spin["tables"][0]["rows"].as_array().unwrap() {
        let line = format!(
            "{} {} {} {} {} {}",
            r["no"].as_str().unwrap(),
            r["kind"].as_str().unwrap(),
            p(&r["roll"], 1.0, 1),
            p(&r["pitch"], 1.0, 1),
            p(&r["yaw"], 1.0, 1),
            p(&r["n"], 1.0, 2),
        );
        assert!(words.contains(&line), "{line}\n{printed}");
    }
    let loads = spin["tables"][1]["rows"].as_array().unwrap();
    assert!(!loads.is_empty());
    for r in loads {
        for key in ["fx", "fy", "fz", "resultant"] {
            let shown = p(&r[key], 1.0, 0);
            assert!(
                words
                    .iter()
                    .any(|l| l.contains(r["item"].as_str().unwrap())
                        && l.split(' ').any(|w| w == shown)),
                "{key} {shown} {r}\n{printed}"
            );
        }
    }

    let bad = api(&c, "scope=spin&class=VU&basic_kg=-1");
    assert!(bad["field_errors"]["basic_kg"].is_string(), "{bad}");
    std::fs::remove_file(c).unwrap();
}
