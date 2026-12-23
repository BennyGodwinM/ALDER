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
fn the_mil_commands_of_yaw_and_roll_run_on_a_civil_contract() {
    for cmd in ["yaw", "roll"] {
        let o = alder(&[cmd, "examples/transport_far25.toml", "--mil-class", "VS"]);
        assert_eq!(o.status.code(), Some(0), "{cmd}: {}", err(&o));
    }
}
