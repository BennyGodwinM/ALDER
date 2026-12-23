//! `alder report` and `alder fea` for a `cert_basis = "none"` contract: the limits come from
//! `--n-pos`/`--n-neg` or `--mil-class`, and nothing is assumed without them.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alder-limits-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contract(dir: &Path) -> PathBuf {
    let text = std::fs::read_to_string(format!("{EXAMPLES}light_twin_far23.toml"))
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"");
    let path = dir.join("contract.toml");
    std::fs::write(&path, text).unwrap();
    path
}

fn alder(cmd: &str, contract: &Path, out: &Path, flags: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_alder"))
        .arg(cmd)
        .arg(contract)
        .arg("--out")
        .arg(out)
        .args(flags)
        .output()
        .unwrap()
}

/// Everything printed: `fea` lists load issues on stdout, `report` on stderr.
fn printed(run: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    )
}

/// The report's Markdown and results file.
fn report(name: &str, flags: &[&str]) -> (String, serde_json::Value) {
    let dir = temp(name);
    let out = dir.join("out");
    let mut all = vec!["--format", "md"];
    all.extend(flags);
    let run = alder("report", &contract(&dir), &out, &all);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let md = std::fs::read_to_string(out.join("alder_report.md")).unwrap();
    let json = std::fs::read_to_string(out.join("alder_report_results.json")).unwrap();
    (md, serde_json::from_str(&json).unwrap())
}

#[test]
fn mil_limits_reach_the_v_n_the_loads_and_the_text() {
    let (md, json) = report("mil", &["--mil-class", "VU", "--mil-basic-kg", "1800"]);
    assert_eq!(
        json["limits"]["label"],
        "MIL-A-8861B(AS) (Navy version) Table I limits, class VU"
    );
    let statement = json["limits"]["statement"].as_str().unwrap();
    assert!(statement.contains("n+ = 4.0") && statement.contains("1800 kg"));
    assert!(md.contains(statement));
    let cases = json["cases"].as_array().unwrap();
    // every case, the manoeuvre at VC included, cites the MIL clause and no civil paragraph
    assert!(cases
        .iter()
        .any(|c| c["name"].as_str().unwrap().contains("C-man")));
    for c in cases {
        let clause = c["clause"].as_str().unwrap();
        assert!(clause.starts_with("MIL-A-8861B(AS)"), "{clause}");
        assert!(!c["name"].as_str().unwrap().contains("user"), "{c}");
    }
    assert!(!json["components"].as_array().unwrap().is_empty());
    assert!(!md.contains("Part user"), "a user envelope is no CFR part");
}

#[test]
fn own_limits_are_stated_as_the_users() {
    let (md, json) = report(
        "own",
        &["--n-pos", "3.8", "--n-neg", "-1.5", "--ude-vc", "50"],
    );
    assert_eq!(json["limits"]["label"], "user-defined limits");
    let statement = json["limits"]["statement"].as_str().unwrap();
    assert!(statement.contains("n+ = 3.8, n- = -1.5"), "{statement}");
    assert!(
        statement.contains("50 ft/s at VC; none at VD"),
        "{statement}"
    );
    assert!(md.contains(statement));
    assert!(json["cases"]
        .as_array()
        .unwrap()
        .iter()
        .all(|c| c["clause"] == "user-defined"));
}

#[test]
fn without_limits_the_loads_are_pending_and_say_why() {
    let (md, json) = report("nothing", &[]);
    assert!(json.get("limits").is_none());
    assert!(json["cases"].as_array().unwrap().is_empty());
    assert!(md.contains("none were chosen"));
}

#[test]
fn incomplete_or_unusable_limits_are_refused() {
    let dir = temp("bad");
    let c = contract(&dir);
    for (flags, code, needle) in [
        (&["--n-pos", "3.8"][..], 2, "both --n-pos and --n-neg"),
        (&["--mil-basic-kg", "900"], 2, "--mil-class only"),
        (
            &["--mil-class", "VU", "--n-pos", "3", "--n-neg", "-1"],
            2,
            "not both",
        ),
        (&["--n-pos", "0.5", "--n-neg", "-1"], 1, "must exceed 1"),
    ] {
        for cmd in ["report", "fea"] {
            let run = alder(cmd, &c, &dir.join("out"), flags);
            let err = printed(&run);
            assert_eq!(run.status.code(), Some(code), "{cmd} {flags:?}: {err}");
            assert!(err.contains(needle), "{cmd} {flags:?}: {err}");
        }
    }
}

#[test]
fn fea_exports_the_loads_of_the_chosen_limits() {
    let dir = temp("fea");
    let c = contract(&dir);
    let flags = ["--format", "nastran", "--mil-class", "VU"];
    let run = alder("fea", &c, &dir.join("out"), &flags);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(dir.join("out/alder_fea_nastran.bdf").is_file());
    let run = alder("fea", &c, &dir.join("none"), &["--format", "nastran"]);
    assert_eq!(run.status.code(), Some(1));
    assert!(printed(&run).contains("--mil-class"));
}
