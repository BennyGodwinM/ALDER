//! What the other outputs say must be what `alder loads` computes: the side that governs, and the
//! plugin's ultimate factor.

use std::path::{Path, PathBuf};
use std::process::Command;

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn alder(args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_alder"))
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alder-cli-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A store on the right wing: it relieves that wing, so the left wing governs the root bending.
fn with_right_store(dir: &Path) -> String {
    let mut text = std::fs::read_to_string(examples().join("light_twin_far23.toml")).unwrap();
    text.push_str("\n[[mass.items]]\nname = \"store\"\ngroup = \"payload\"\nmass_kg = 80.0\nposition_m = [0.8, 5.0, 0.0]\n");
    let p = dir.join("store.toml");
    std::fs::write(&p, text).unwrap();
    p.to_str().unwrap().to_string()
}

#[test]
fn loads_breaks_down_the_side_that_governs() {
    let dir = scratch("left");
    let contract = with_right_store(&dir);
    let svg = dir.join("svg");
    let out = alder(&["loads", &contract, "--svg", svg.to_str().unwrap()]);
    let block = out
        .split("Component breakdown at the root for the critical bending case")
        .nth(1)
        .unwrap()
        .split("\n\n")
        .next()
        .unwrap();
    assert!(
        block.lines().next().unwrap().ends_with(", left wing:"),
        "{block}"
    );
    assert!(!block.contains("inertia: store"), "{block}");
    // the case table has the left wing's own row, the one the critical root loads name
    let table = out.split("Critical root loads").next().unwrap();
    let critical = out
        .lines()
        .find(|l| l.trim_start().starts_with("max bending moment"))
        .unwrap();
    let case = critical.rsplit("  ").next().unwrap().trim();
    assert!(case.ends_with("(left wing)"), "{critical}");
    assert!(
        table
            .lines()
            .any(|l| l.trim_start().starts_with(&format!("{case} "))),
        "{table}"
    );
    let plot = std::fs::read_to_string(svg.join("wing-bending.svg")).unwrap();
    assert!(plot.contains(", left wing"));

    let rep = dir.join("report");
    alder(&[
        "report",
        &contract,
        "--out",
        rep.to_str().unwrap(),
        "--format",
        "md",
    ]);
    let results: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(rep.join("alder_report_results.json")).unwrap(),
    )
    .unwrap();
    let parts = results["root_breakdown"].as_array().unwrap();
    assert!(parts.iter().any(
        |p| p["component"] == "wing (left wing)" && p["contributor"] == "wing aerodynamic lift"
    ));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn fea_takes_the_plugin_ultimate_factor() {
    let dir = scratch("factor");
    let plugin = dir.join("plugins/example-spec");
    for f in [
        "plugin.toml",
        "data/standard.toml",
        "data/parameters.toml",
        "data/factors.toml",
        "data/envelope.toml",
        "data/loadcases.toml",
        "data/checks.toml",
        "tests/golden.toml",
    ] {
        let mut t =
            std::fs::read_to_string(examples().join("plugins/example-spec").join(f)).unwrap();
        if f == "data/factors.toml" {
            t = t.replace("value = 1.5", "value = 2.0");
        }
        std::fs::create_dir_all(plugin.join(f).parent().unwrap()).unwrap();
        std::fs::write(plugin.join(f), t).unwrap();
    }
    let contract = dir.join("c.toml");
    std::fs::copy(examples().join("plugin_light_twin.toml"), &contract).unwrap();
    let shear = |level: &str| -> Vec<f64> {
        let out = dir.join(level);
        alder(&[
            "fea",
            contract.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--format",
            "csv",
            "--level",
            level,
        ]);
        let csv = std::fs::read_to_string(out.join("alder_fea_loads.csv")).unwrap();
        // fz of the rows of load set 1 (the clause column is quoted and holds commas)
        csv.lines()
            .filter(|l| l.starts_with("1,"))
            .map(|l| l.rsplit(',').nth(2).unwrap().parse().unwrap())
            .collect()
    };
    let (limit, ultimate): (f64, f64) =
        (shear("limit").iter().sum(), shear("ultimate").iter().sum());
    assert!(
        (ultimate - 2.0 * limit).abs() < 1e-3 * limit.abs(),
        "{limit} {ultimate}"
    );
    std::fs::remove_dir_all(dir).ok();
}
