use std::process::{Command, Output};

fn alder() -> Command {
    Command::new(env!("CARGO_BIN_EXE_alder"))
}

fn root(path: &str) -> String {
    format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))
}

/// The light twin with gear, switched to `cert_basis = "none"`, in its own temporary file.
fn contract(name: &str) -> String {
    let text = std::fs::read_to_string(root("examples/light_twin_gear_far23.toml"))
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"")
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .collect::<Vec<_>>()
        .join("\n");
    let path = std::env::temp_dir().join(format!("alder-test-{name}.toml"));
    std::fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_string()
}

fn text(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn run(args: &[&str]) -> String {
    let o = alder().args(args).output().unwrap();
    assert!(
        o.status.success(),
        "{args:?}: {}{}",
        text(&o),
        String::from_utf8_lossy(&o.stderr)
    );
    text(&o)
}

#[test]
fn multivariate_lists_table_i_and_the_cases() {
    let out = run(&[
        "mil-multivariate",
        "--type",
        "cb-a",
        "--vpa-kn",
        "130",
        "--pitch-deg",
        "6",
    ]);
    assert!(
        out.contains("PT 7.8125e-6") && out.contains("384 cases"),
        "{out}"
    );
    assert_eq!(
        alder()
            .args(["mil-multivariate", "--type", "cb-a", "--vpa-kn", "130"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn hoist_reports_every_wheel_and_the_cable() {
    let p = contract("mil-hoist");
    let out = run(&["mil-hoist", &p, "--hoist-m", "0.2,0,0.6"]);
    assert!(
        out.contains("45 degree plane")
            && out.contains("main left")
            && out.contains("Largest cable"),
        "{out}"
    );
}

#[test]
fn cg_reports_both_printed_tolerances_and_store_asymmetry() {
    let p = contract("mil-cg");
    let out = run(&[
        "mil-cg",
        &p,
        "--stores",
        &root("examples/mil/stores_SYNTHETIC.toml"),
    ]);
    assert!(
        out.contains("8861B 3.1.2") && out.contains("8863C 3.2c") && out.contains("the lesser"),
        "{out}"
    );
}

#[test]
fn flight_and_gust_clauses_run_on_the_preset() {
    let p = contract("mil-flight");
    let out = run(&[
        "mil-flight",
        &p,
        "--mil-class",
        "VO",
        "--relief-pa",
        "50000",
        "--valve-tol-pa",
        "2000",
    ]);
    assert!(out.contains("69160") && out.contains(",A,"), "{out}");
    let out = run(&["mil-gust", &p, "--mil-class", "VO", "--low-altitude"]);
    assert!(
        out.contains("3.5.1b") && out.contains("3.5.1.2") && out.contains("3.5.2.2"),
        "{out}"
    );
}
