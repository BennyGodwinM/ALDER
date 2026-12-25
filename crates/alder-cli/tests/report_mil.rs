//! `alder report --analyses` with the military commands.

use std::path::{Path, PathBuf};
use std::process::Command;

const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alder-report-mil-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The Part 25 example with what the military commands need in addition. `cert_basis = "none"`, so
/// the report runs no civil command of its own and holds only what the analyses file asks for.
fn contract(dir: &Path) -> PathBuf {
    let text = std::fs::read_to_string(format!("{EXAMPLES}transport_far25.toml"))
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"none\"")
        .replace(
            "mass_kg = 2500.0",
            "mass_kg = 2500.0\nthrust_n = 60000.0",
        )
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n[pitch_control]\nmax_deflection_deg = 20.0\ncm_delta_per_rad = 1.3\ncm_alpha_per_rad = -1.2\ncm_q_per_rad = -15.0\ncl_alpha_per_rad = 5.2\n";
    let path = dir.join("contract.toml");
    std::fs::write(&path, text).unwrap();
    path
}

/// Run the report and return (Markdown, results JSON). stdout must list only the files written.
fn report(dir: &Path, analyses: &Path) -> (String, serde_json::Value) {
    let out_dir = dir.join("out");
    let out = Command::new(env!("CARGO_BIN_EXE_alder"))
        .arg("report")
        .arg(contract(dir))
        .arg("--out")
        .arg(&out_dir)
        .arg("--analyses")
        .arg(analyses)
        .args(["--format", "md,json"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    for line in stdout.lines() {
        assert!(
            Path::new(line).starts_with(&out_dir) && Path::new(line).is_file(),
            "stdout holds more than the files written: {line}"
        );
    }
    let md = std::fs::read_to_string(out_dir.join("alder_report.md")).unwrap();
    let json = std::fs::read_to_string(out_dir.join("alder_report_results.json")).unwrap();
    (md, serde_json::from_str(&json).unwrap())
}

/// The analysis with this id in the results file.
fn analysis<'a>(json: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
    json["analyses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == id)
        .unwrap_or_else(|| panic!("no analysis {id}"))
}

#[test]
fn example_analyses_file_puts_each_command_in_the_report() {
    let dir = temp("example");
    let file = PathBuf::from(format!("{EXAMPLES}mil/report_analyses_SYNTHETIC.toml"));
    let (md, json) = report(&dir, &file);
    for (id, title, citations) in [
        (
            "yaw",
            "Sideslip and rudder kick",
            &["3.3.3.1", "3.3.3.3"][..],
        ),
        ("spin", "Spin inertia loads", &["3.4, Table II"]),
        (
            "mil-ground",
            "Ground maneuvering and handling",
            &["3.12.1.1", "3.13.1, Table II"],
        ),
        (
            "mil-gear",
            "Supplemental gear, arresting and catapult loads",
            &["3.11.3.5", "3.12.6", "3.10.1.2.3"],
        ),
        (
            "mil-field",
            "Field roughness",
            &["3.9, Figure 1", "3.11.3.7.2"],
        ),
        (
            "mil-supplement",
            "Supplemental conditions",
            &["3.8", "3.11.3.3", "3.11.3.10", "3.14.5.1", "3.14.6"],
        ),
        (
            "mil-landing",
            "Design sinking speed",
            &["3.11.3.1, Table I"],
        ),
        (
            "mil-spectrum",
            "Fatigue usage spectrum",
            &["3.7.2.1 Table I", "3.7.3 Table II", "3.5", "3.6"],
        ),
        (
            "mil-flutter",
            "Flutter margin envelope",
            &["3.1.1", "3.1.2.2"],
        ),
        (
            "mil-balance",
            "Balance-weight design loads",
            &["3.2.1.1.1.2", "3.2.1.1.1.3"],
        ),
        (
            "mil-check",
            "Flutter, freeplay and fatigue checks",
            &["MIL-A-8870C(AS) 3.2.1.1.4a", "MIL-A-8866C(AS) 3.3.2"],
        ),
        ("jssg", "JSSG-2006 program record", &["3.2.10.3"]),
        (
            "mil-translate",
            "Vertical translation manoeuvre",
            &["3.2.2.2"],
        ),
        ("mil-crack", "Damage tolerance crack growth", &["3.4.2.1"]),
        ("mil-exposure", "Vibroacoustic exposure time", &["3.1.2.1a"]),
        ("mil-sonic", "Sonic fatigue", &["4.2.2.4"]),
        ("mil-divergence", "Torsional divergence", &["3.1.1a"]),
        ("mil-stores", "Store carriage configurations", &["3.2.1.2"]),
        (
            "mil-deck",
            "Allowable deck reactions",
            &["3.11.3.6, Figures 5 and 3"],
        ),
        (
            "mil-ski",
            "Ski load distribution",
            &["3.14.4, Figure 11", "3.14.4(b), Figure 12"],
        ),
        (
            "mil-barricade",
            "Barricade strap loads",
            &["3.11.3.10, Figure 9"],
        ),
        ("mil-drop", "Drop test conditions", &["3.11.3.2"]),
        (
            "mil-retract",
            "Retraction and braking in air",
            &["3.14.1.2a", "3.14.1.3"],
        ),
        ("mil-hook", "Arresting hook sudden extension", &["3.14.2"]),
        ("mil-hoist", "Emergency hoisting", &["3.13.3.2"]),
        (
            "mil-multivariate",
            "Multivariate landing impact conditions",
            &["3.11.3.1"],
        ),
        (
            "mil-cg",
            "Design centre of gravity positions",
            &["8861B 3.1.2", "8863C 3.2c", "8861B 3.1.2.1", "8863C 3.2b"],
        ),
        (
            "mil-flight",
            "General flight clauses",
            &["3.1.7a", "3.1.12", "3.1.13", "3.3.3.8"],
        ),
        ("mil-gust", "Gust loads", &["3.5.1b", "3.5.1c", "3.5.2.2"]),
    ] {
        assert!(
            md.lines()
                .any(|l| l.starts_with("#### ") && l.ends_with(title)),
            "no subsection '{title}'"
        );
        let a = analysis(&json, id);
        assert!(a["not_computed"].is_null(), "{id}: {a}");
        assert!(!a["verification"].as_str().unwrap().is_empty(), "{id}");
        let tables = a["tables"].to_string();
        for c in citations {
            assert!(tables.contains(c), "{id}: no citation {c}");
            assert!(md.contains(c), "{id}: {c} not in the Markdown");
        }
        for t in a["tables"].as_array().unwrap() {
            assert!(t["head"].as_array().unwrap().len() <= 10, "{id}: {t}");
        }
    }
    // the command line values and the input files are recorded
    for text in [
        "--hook-n: 420000 N",
        "--mass-kg: 4.5 kg",
        "file flutter_envelope_SYNTHETIC.csv: SHA-256",
        "file maneuver_exceedance_SYNTHETIC.csv: SHA-256",
        "summarised, not listed",
        "--stores: stores_SYNTHETIC.toml",
        "file stores_SYNTHETIC.toml: SHA-256",
        "--rated-load-n: 94747 N",
        "DIGITISED from the figures",
    ] {
        assert!(md.contains(text), "{text}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn each_command_has_its_own_mil_class_and_basic_weight() {
    let dir = temp("class");
    let file = dir.join("analyses.toml");
    std::fs::write(
        &file,
        r#"
[[analysis]]
command = "yaw"
args = ["--mil-class", "VF"]
[[analysis]]
command = "yaw"
args = ["--mil-class", "VS"]
[[analysis]]
command = "pitch"
args = ["--mil-class", "VT", "--mil-basic-kg", "18000"]
[[analysis]]
command = "oei"
args = ["--mil-class", "VS"]
"#,
    )
    .unwrap();
    let (md, json) = report(&dir, &file);
    // the reversed rudder of 3.3.3.4 belongs to classes VF, VA and VT only
    assert!(analysis(&json, "yaw").to_string().contains("3.3.3.4"));
    assert!(!analysis(&json, "yaw#2").to_string().contains("3.3.3.4"));
    let pitch = analysis(&json, "pitch").to_string();
    for c in [
        "3.2.2a", "3.2.2b", "3.2.2c", "3.2.2d", "3.2.2.1", "18000 kg",
    ] {
        assert!(pitch.contains(c), "{c}");
    }
    let oei = analysis(&json, "oei");
    assert!(oei["not_computed"].is_null(), "{oei}");
    assert!(oei.to_string().contains("3.3.3.6b"));
    assert!(oei.to_string().contains("No --mil-basic-kg given"));
    for title in ["Accelerated pitch", "Engine-out fin loads", "3.3.3.5"] {
        assert!(md.contains(title), "{title}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn failed_checks_are_results_and_bad_input_says_why() {
    let dir = temp("fail");
    std::fs::write(dir.join("slow.csv"), "SL, 0, 0.8, 280, -, 0.01\n").unwrap();
    std::fs::write(dir.join("bad.csv"), "SL, 0\n").unwrap();
    let file = dir.join("analyses.toml");
    std::fs::write(
        &file,
        r#"
[[analysis]]
command = "mil-check"
args = ["--g", "0.01"]
[[analysis]]
command = "mil-flutter"
args = ["slow.csv"]
[[analysis]]
command = "mil-flutter"
args = ["bad.csv"]
"#,
    )
    .unwrap();
    let (md, json) = report(&dir, &file);
    for id in ["mil-check", "mil-flutter"] {
        let a = analysis(&json, id);
        assert!(a["not_computed"].is_null(), "{a}");
        assert!(a["tables"].to_string().contains("\"FAIL\""), "{a}");
    }
    let why = analysis(&json, "mil-flutter#2")["not_computed"]
        .as_str()
        .unwrap();
    assert!(why.contains("needs label, altitude_m, mach"), "{why}");
    assert!(md.contains("Not computed. line 1"));
    std::fs::remove_dir_all(&dir).ok();
}

/// The commands the example file leaves out, `--stores` relative to the analyses file, and why a
/// command has no result. Nothing but the report's own files is written.
#[test]
fn further_commands_keep_loads_estimates_and_reasons() {
    let dir = temp("further");
    std::fs::copy(
        format!("{EXAMPLES}mil/stores_SYNTHETIC.toml"),
        dir.join("stores.toml"),
    )
    .unwrap();
    let file = dir.join("analyses.toml");
    std::fs::write(
        &file,
        r#"
[[analysis]]
command = "mil-bumper"
args = ["--cl0", "0.6", "--cm0", "0.1", "--cl-max", "2.4", "--takeoff-speed-ms", "90", "--bumper-x-m", "14", "--bumper-z-m", "-1.6", "--stroke-m", "0.2", "--efficiency", "0.5"]
[[analysis]]
command = "mil-flight"
args = ["--mil-class", "VO"]
[[analysis]]
command = "mil-cg"
args = ["--stores", "stores.toml"]
[[analysis]]
command = "mil-cg"
args = ["--stores", "missing.toml"]
[[analysis]]
command = "mil-deck"
args = ["--area", "carrier", "--rated-load-n", "94747", "--tire-pa", "2757903", "--rated-tire-pa", "2482113", "--load-n", "9000000"]
[[analysis]]
command = "mil-multivariate"
args = ["--type", "cb-a", "--vpa-kn", "135", "--pitch-deg", "6"]
[[analysis]]
command = "mil-flight"
"#,
    )
    .unwrap();
    let (_, json) = report(&dir, &file);
    let bumper = analysis(&json, "mil-bumper");
    assert!(bumper["not_computed"].is_null(), "{bumper}");
    assert_eq!(bumper["estimated"], true);
    assert!(bumper.to_string().contains("CONTACT"), "{bumper}");
    assert!(bumper.to_string().contains("bumper loads at contact"));
    // 3.1.13 V-n points with --mil-class
    let flight = analysis(&json, "mil-flight").to_string();
    assert!(flight.contains("unsymmetrical horizontal tail"), "{flight}");
    let cg = analysis(&json, "mil-cg");
    assert!(cg["not_computed"].is_null(), "{cg}");
    assert!(cg.to_string().contains("one side fully loaded"), "{cg}");
    let why = analysis(&json, "mil-cg#2")["not_computed"]
        .as_str()
        .unwrap();
    assert!(why.contains("could not read"), "{why}");
    let deck = analysis(&json, "mil-deck").to_string();
    assert!(deck.contains("\"FAIL\""), "{deck}");
    // 384 cases are summarised, not listed
    let multi = analysis(&json, "mil-multivariate").to_string();
    assert!(multi.contains("384 cases are summarised"), "{multi}");
    assert!(!multi.contains("cases: speeds"), "{multi}");
    let none = &analysis(&json, "mil-flight#2")["not_computed"];
    assert!(none.as_str().unwrap().contains("No clause was computed"));
    for a in json["analyses"].as_array().unwrap() {
        for t in a["tables"].as_array().into_iter().flatten() {
            let head = t["head"].as_array().unwrap().len();
            assert!(head <= 10, "{t}");
            for row in t["rows"].as_array().unwrap() {
                assert_eq!(row.as_array().unwrap().len(), head, "{t}");
            }
        }
    }
    let written: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(written.len(), 4, "{written:?}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ground_test_load_steps_and_drop_plan_are_in_the_report() {
    let dir = temp("steps");
    let program = format!("{EXAMPLES}mil/ground_tests_SYNTHETIC.toml");
    let file = dir.join("a.toml");
    std::fs::write(
        &file,
        format!("[[analysis]]\ncommand = \"mil-test\"\nargs = ['{program}']\n"),
    )
    .unwrap();
    let (md, _) = report(&dir, &file);
    for wanted in [
        // the 3.3.4.4 test load and one of its steps
        "| II.a | symmetric pull-up, wing root bending | 850000 | 1275000.0 | N m |",
        "115%=977500.0",
        "repeated landings, 3.7.1.14",
        "pre-rotation main 1734 rpm",
        "at least 600000 N (150 % of limit)",
        "complete 30 days before release",
    ] {
        assert!(md.contains(wanted), "{wanted}");
    }
    std::fs::remove_dir_all(dir).ok();
}
