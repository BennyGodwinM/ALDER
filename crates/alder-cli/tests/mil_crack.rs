use std::process::Command;

fn alder() -> Command {
    Command::new(env!("CARGO_BIN_EXE_alder"))
}

fn root(path: &str) -> String {
    format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn mil_crack_runs_the_synthetic_example_and_writes_the_table() {
    let csv = std::env::temp_dir().join("alder-test-mil-crack.csv");
    let o = alder()
        .args([
            "mil-crack",
            &root("examples/mil/crack_case_SYNTHETIC.toml"),
            &root("examples/mil/crack_spectrum_SYNTHETIC.csv"),
            "--csv",
            csv.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    for s in [
        "SYNTHETIC",
        "critical after",
        "0.25 in surface length",
        "Result: PASS",
    ] {
        assert!(out.contains(s), "{s}: {out}");
    }
    let table = std::fs::read_to_string(&csv).unwrap();
    assert!(table.starts_with("lifetimes,cycles,a_mm"));
    assert!(table.lines().count() > 10);
}

#[test]
fn mil_crack_takes_a_maneuver_sequence_and_fails_a_short_life() {
    let seq = std::env::temp_dir().join("alder-test-mil-crack-seq.csv");
    std::fs::write(&seq, "flight,event,nz\n1,1,6.0\n2,1,4.0\n").unwrap();
    let case = root("examples/mil/crack_case_SYNTHETIC.toml");
    let run = |per_g: &str| {
        alder()
            .args(["mil-crack", &case, "--sequence", seq.to_str().unwrap()])
            .args(["--stress-per-g-mpa", per_g, "--ground-stress-mpa", "-20"])
            .output()
            .unwrap()
    };
    // 6 g at 180 MPa, below the residual strength stress: many lifetimes of two flights.
    let o = run("30");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    assert!(String::from_utf8_lossy(&o.stderr).contains("maneuvers only"));
    // Far above the residual strength stress the crack fractures within one lifetime.
    let o = run("400");
    assert_eq!(o.status.code(), Some(1));
    // A stress per g without a unit in the flag name is not accepted.
    let o = alder()
        .args(["mil-crack", &case, "--sequence", seq.to_str().unwrap()])
        .args(["--stress-per-g", "30"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}
