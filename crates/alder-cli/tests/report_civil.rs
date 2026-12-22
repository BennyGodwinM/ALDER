//! `alder report` puts the results of the Part 23 and Part 25 load commands in Section 12 (and the
//! MIL rolling cases of `roll --mil-class` in Section 13).

use std::path::{Path, PathBuf};
use std::process::Command;

fn example(name: &str) -> String {
    format!("{}/../../examples/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("alder-civil-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Run the report with an analyses file; returns the Markdown. Stdout must only list files.
fn report(dir: &Path, contract: &str, requests: &[&[&str]]) -> String {
    let analyses: String = requests
        .iter()
        .map(|r| {
            let args: Vec<String> = r[1..].iter().map(|a| format!("\"{a}\"")).collect();
            format!(
                "[[analysis]]\ncommand = \"{}\"\nargs = [{}]\n",
                r[0],
                args.join(", ")
            )
        })
        .collect();
    let list = dir.join("analyses.toml");
    std::fs::write(&list, analyses).unwrap();
    let out_dir = dir.join("out");
    let out = Command::new(env!("CARGO_BIN_EXE_alder"))
        .args(["report", contract, "--format", "md,json", "--analyses"])
        .arg(&list)
        .arg("--out")
        .arg(&out_dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        assert!(Path::new(line).is_file(), "not a file on stdout: {line}");
    }
    std::fs::read_to_string(out_dir.join("alder_report.md")).unwrap()
}

/// The text of the subsection whose heading ends with `title` and that has `command`.
fn subsection<'a>(md: &'a str, title: &str, command: &str) -> &'a str {
    md.split("\n#### ")
        .find(|s| {
            s.lines().next().is_some_and(|h| h.ends_with(title))
                && s.contains(&format!("Command: alder {command}."))
        })
        .unwrap_or_else(|| panic!("no subsection '{title}' for alder {command}"))
}

fn check(md: &str, title: &str, command: &str, expected: &[&str]) {
    let s = subsection(md, title, command);
    assert!(s.contains("| Clause |"), "{title}: no Clause column");
    for e in expected {
        assert!(s.contains(e), "{title} (alder {command}): no '{e}'");
    }
}

#[test]
fn part25_commands_are_in_the_report() {
    let dir = scratch("far25");
    let md = report(
        &dir,
        &example("transport_far25.toml"),
        &[
            &["turbulence", "--discrete", "--correlated"],
            &["gust", "--quasi-steady", "--correlated"],
        ],
    );
    check(
        &md,
        "Horizontal and vertical tail loads",
        "tail",
        &["25.331(a)", "25.427(b)", "25.351(a)"],
    );
    check(
        &md,
        "Flaps-extended envelope",
        "flaps",
        &["25.345(a)(1)", "25.345(d)"],
    );
    check(&md, "Ground loads", "ground", &["25.479", "25.509"]);
    check(&md, "Engine mount loads", "engine", &["25.363(a)"]);
    check(&md, "Unsymmetrical wing loads", "roll", &["25.349(b)"]);
    check(
        &md,
        "Steady rolling manoeuvres",
        "roll",
        &["25.349(a)(2)", "25.349(a)(4)", "ESTIMATE"],
    );
    check(&md, "Discrete gust, symmetric", "gust", &["25.341(a)"]);
    check(
        &md,
        "Continuous turbulence, symmetric",
        "turbulence --discrete --correlated",
        &["25.341(b)", "Discrete gust", "AC 25.341-1 para 6.3.2.3"],
    );
    check(
        &md,
        "Discrete gust, symmetric",
        "gust --quasi-steady --correlated",
        &["No time-correlated loads"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn part23_commands_and_the_aileron_increment_are_in_the_report() {
    let dir = scratch("far23");
    let md = report(
        &dir,
        &example("light_twin_far23.toml"),
        &[&["roll", "--aileron", "0.6:0.95:15"]],
    );
    check(
        &md,
        "Horizontal and vertical tail loads",
        "tail",
        &["23.421", "23.423(b)", "23.443"],
    );
    check(&md, "Engine mount loads", "engine", &["23.363"]);
    check(
        &md,
        "Engine gyroscopic loads",
        "engine",
        &["23.371(a)(2)", "ESTIMATE"],
    );
    check(
        &md,
        "Unsymmetrical wing loads",
        "roll --aileron 0.6:0.95:15",
        &["23.349(a)"],
    );
    check(
        &md,
        "Aileron torsion increment",
        "roll --aileron 0.6:0.95:15",
        &["23.349(b)", "down deflection 15 deg"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn mil_class_rolling_manoeuvres_are_in_the_report() {
    let dir = scratch("milroll");
    let contract = dir.join("none.toml");
    let text = std::fs::read_to_string(example("transport_far25.toml"))
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"none\"");
    std::fs::write(&contract, text).unwrap();
    let md = report(
        &dir,
        contract.to_str().unwrap(),
        &[&["roll", "--mil-class", "VF"]],
    );
    check(
        &md,
        "MIL rolling manoeuvres",
        "roll --mil-class VF",
        &["MIL-A-8861B(AS) 3.3.1", "--mil-class: VF", "ESTIMATE"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// The lateral example without its elastic modes: the same commands, much quicker.
fn rigid_lateral(dir: &Path) -> String {
    let mut flexible = false;
    let text: String = std::fs::read_to_string(example("transport_far25_lateral.toml"))
        .unwrap()
        .lines()
        .filter(|l| {
            if l.starts_with('[') {
                flexible = l.starts_with("[[flexible");
            }
            !flexible
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let contract = dir.join("lateral.toml");
    std::fs::write(&contract, text).unwrap();
    contract.to_str().unwrap().to_string()
}

#[test]
fn lateral_gust_and_turbulence_are_in_the_report() {
    let dir = scratch("lateral");
    let md = report(&dir, &rigid_lateral(&dir), &[]);
    check(
        &md,
        "sway-yaw-roll model (lateral)",
        "gust --lateral",
        &["25.341(a)", "critical lateral gust"],
    );
    check(
        &md,
        "sway-yaw-roll model (lateral)",
        "turbulence --lateral",
        &["25.341(b)"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
#[ignore = "minutes in a debug build; run with cargo test --release -- --ignored"]
fn multi_axis_and_round_clock_gusts_are_in_the_report() {
    let dir = scratch("multiaxis");
    let md = report(
        &dir,
        &rigid_lateral(&dir),
        &[
            &["gust", "--lateral", "--multi-axis"],
            &["gust", "--lateral", "--round-clock"],
        ],
    );
    check(
        &md,
        "sway-yaw-roll model",
        "gust --lateral --multi-axis",
        &["25.341(c)", "multi-axis gust"],
    );
    check(
        &md,
        "sway-yaw-roll model",
        "gust --lateral --round-clock",
        &["round-the-clock gust"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// `alder water` runs automatically when the contract has `[water]`.
#[test]
fn water_loads_are_in_the_report_when_the_contract_has_water_data() {
    let dir = std::env::temp_dir().join(format!("alder-report-water-{}", std::process::id()));
    let contract = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/amphibian_far23.toml"
    );
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_alder"))
        .args(["report", contract, "--format", "md", "--out"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let md = std::fs::read_to_string(dir.join("alder_report.md")).unwrap();
    for text in [
        "Water loads",
        "23.533",
        "hull or main float landing",
        "balance about the CG",
    ] {
        assert!(md.contains(text), "missing {text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
