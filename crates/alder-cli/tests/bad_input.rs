//! Bad flags and unreadable files end with a message, not a result, a panic or a hang.

use std::process::{Command, Output};

fn alder(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_alder"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .args(args)
        .output()
        .unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn flags_that_cannot_be_physical_are_usage_errors() {
    let twin = "examples/transport_far25.toml";
    for args in [
        vec!["ground", twin, "--n-inertia", "nan"],
        vec!["mil-hoist", twin, "--azimuth-step-deg", "1e-30"],
        vec![
            "mil-barricade",
            "--drag-n",
            "1e6",
            "--sweep-deg",
            "20",
            "--span-m",
            "1e30",
            "--inboard-m",
            "1.4",
        ],
        vec!["mil-balance", "--mass-kg", "inf"],
        vec!["mil-check", "--vl", "220", "--vflutter", "inf"],
    ] {
        let o = alder(&args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", err(&o));
        assert!(err(&o).starts_with("Error: --"), "{}", err(&o));
    }
}

#[test]
fn a_contract_that_is_not_utf8_is_refused() {
    let path = std::env::temp_dir().join("alder-test-latin1.toml");
    std::fs::write(&path, b"schema_version = \"0.2\"\nname = \"Ex\xe9\"\n").unwrap();
    let o = alder(&["validate", path.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("not UTF-8"), "{}", err(&o));
}

#[test]
fn the_mil_command_of_yaw_runs_on_a_civil_contract() {
    let o = alder(&["yaw", "examples/transport_far25.toml", "--mil-class", "VS"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
}

/// A flag the command would not use is a usage error that names it, not dropped.
#[test]
fn flags_that_would_be_ignored_are_refused() {
    let far25 = "examples/transport_far25.toml";
    let far23 = "examples/light_twin_far23.toml";
    let cases: &[(&[&str], &str)] = &[
        (
            &["gust", far25, "--lateral", "--correlated"],
            "--correlated",
        ),
        (&["gust", far25, "--nacelle", "--correlated"], "--nacelle"),
        (
            &["turbulence", far25, "--lateral", "--correlated"],
            "--correlated",
        ),
        (
            &["turbulence", far25, "--lateral", "--discrete"],
            "--discrete",
        ),
        (&["vn", far23, "--mil-class", "VU"], "--mil-class"),
        (&["vn", far23, "--n-pos", "4", "--n-neg", "-2"], "--n-pos"),
        (&["loads", far23, "--mil-class", "VU"], "--mil-class"),
        (&["box", far23, "--mil-class", "VU"], "--mil-class"),
        (&["roll", far25, "--mil-class", "VS"], "--mil-class"),
        (
            &["fea", far23, "--out", "x", "--mil-class", "VU"],
            "--mil-class",
        ),
        (&["vn", far23, "--n-pos", "4"], "both --n-pos and --n-neg"),
        (&["vn", far23, "--ude-vc", "50"], "both --n-pos and --n-neg"),
        (&["vn", far23, "--mil-basic-kg", "900"], "--mil-class only"),
        (
            &["pitch", far25, "--n-pos", "4", "--n-neg", "-2"],
            "--n-pos",
        ),
        (&["yaw", far25, "--n-pos", "4", "--n-neg", "-2"], "--n-pos"),
        (&["oei", far25, "--n-neg", "-2"], "--n-neg"),
        (&["spin", far25, "--ude-vc", "40"], "--ude-vc"),
        (
            &["yaw", far25, "--mil-class", "VS", "--mil-basic-kg", "900"],
            "--mil-basic-kg",
        ),
        (&["mil-translate", far25, "--n-pos", "4"], "--n-pos"),
        (
            &[
                "mil-translate",
                far25,
                "--mil-class",
                "VS",
                "--tvc-n",
                "1",
                "--tvc-x-m",
                "1",
                "--dlc-x-m",
                "2",
            ],
            "--dlc-x-m",
        ),
        (&["mil-gust", far25, "--n-pos", "4"], "--n-pos"),
        (&["mil-flight", far25, "--n-pos", "4"], "--n-pos"),
        (
            &["mil-flight", far25, "--htail-dihedral-deg", "2"],
            "--htail-dihedral-deg",
        ),
        (&["engine", far25, "--cylinders", "6"], "--cylinders"),
        (
            &["report", far25, "--out", "x", "--fea-level", "ultimate"],
            "--fea-level",
        ),
        (
            &[
                "fea",
                far25,
                "--out",
                "x",
                "--part",
                "fuselage",
                "--segments",
                "5",
            ],
            "--segments",
        ),
        (
            &[
                "fea",
                far25,
                "--out",
                "x",
                "--format",
                "csv",
                "--check-model",
            ],
            "--check-model",
        ),
        (
            &["mil-check", "--g", "0.03", "--vfluter", "200"],
            "--vfluter",
        ),
        (
            &["mil-check", "--g", "0.03", "--freeplay-deg", "0.1"],
            "--surface",
        ),
        (
            &["mil-check", "--g", "0.03", "--test-life", "100"],
            "--service-life",
        ),
        (&["mil-balance", "--mass-kg", "2", "--mode", "10"], "--mode"),
        (&["mil-balance", "--mass-kg", "2", "--mode-hz"], "--mode-hz"),
        (
            &[
                "mil-landing",
                "--type",
                "lbt",
                "--vpa-kn",
                "80",
                "--mass-kg",
                "2",
            ],
            "--mass-kg",
        ),
        (
            &["mil-flutter", "e.csv", "--vibro-hours", "10"],
            "--aeroacoustic-pa",
        ),
        (&["jssg", "p.toml", "--csv", "o.csv"], "--csv"),
        (
            &["mil-supplement", "--seat-g", "5", "--bumper-skid"],
            "--bumper-landing-n",
        ),
        (&["mil-supplement", "--seat-g", "5", "stray"], "stray"),
        (
            &[
                "mil-spectrum",
                "--landings",
                "10",
                "--kind",
                "flared",
                "--vv-fps",
                "3",
            ],
            "--vv-fps",
        ),
        (
            &[
                "mil-spectrum",
                "--landings",
                "10",
                "--type",
                "cb-a",
                "--vpa-kn",
                "120",
                "--sigma-fps",
                "1",
            ],
            "--sigma-fps",
        ),
        (
            &[
                "mil-spectrum",
                "--landings",
                "10",
                "--kind",
                "flared",
                "--type",
                "cb-a",
                "--vpa-kn",
                "120",
            ],
            "--kind",
        ),
        (
            &["mil-spectrum", "--taxi-runs", "10", "--vpa-kn", "120"],
            "--landings",
        ),
        (
            &["mil-spectrum", "--taxi-runs", "10", "--seed", "3"],
            "--exceedance",
        ),
        (
            &[
                "mil-spectrum",
                "--taxi-runs",
                "10",
                "--exceedance",
                "e.csv",
                "--seed",
                "3",
            ],
            "--sequence-csv",
        ),
        (
            &["mil-spectrum", "--taxi-runs", "10", "--catapult", "3"],
            "--catapult",
        ),
        (
            &[
                "mil-crack",
                "c.toml",
                "--sequence",
                "s.csv",
                "--stress-per-g-mpa",
                "50",
                "--stress-per-g-ksi",
                "7",
            ],
            "not both",
        ),
        (
            &["ground", far25, "--n-inertia", "2", "--n-inertia", "3"],
            "more than once",
        ),
        (
            &["validate", far25, "--manifest", "m.json", "extra"],
            "extra",
        ),
        (&["new", "n.toml", "extra"], "extra"),
        (&["schema", "extra"], "extra"),
        (&["--version", "extra"], "extra"),
        (&["plugin", "validate", "p", "extra"], "extra"),
        (&["plugin", "revoke", "p", "--yes"], "--yes"),
        (
            &["import", "avides", "a.toml", "b.toml", "-o", "o.toml"],
            "b.toml",
        ),
        (
            &[
                "import",
                "avides",
                "a.toml",
                "--category",
                "u",
                "-o",
                "o.toml",
            ],
            "--category",
        ),
        (
            &[
                "import", "orion", "a.toml", "b.toml", "--into", "c", "-o", "o",
            ],
            "b.toml",
        ),
        (
            &["import", "mass", "a.csv", "b.csv", "--into", "c", "-o", "o"],
            "b.csv",
        ),
        (
            &[
                "import",
                "modes",
                "m.f06",
                "--nodes",
                "n",
                "--into",
                "c",
                "-o",
                "o",
                "--generalised-mass",
                "2",
            ],
            "--generalised-mass",
        ),
    ];
    for (args, named) in cases {
        let o = alder(args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", err(&o));
        let first = err(&o).lines().next().unwrap_or_default().to_string();
        assert!(first.contains(named), "{args:?}: {first}");
    }
    assert!(!std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../n.toml")).exists());
}
