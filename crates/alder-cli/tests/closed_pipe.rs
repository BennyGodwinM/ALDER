use std::process::{Command, Stdio};

/// `alder fuselage x | head` closes the pipe early; that stopped the program with a panic.
#[test]
fn a_closed_output_pipe_does_not_stop_the_command() {
    let ex = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");
    let json = std::env::temp_dir().join(format!("alder-cli-pipe-{}.json", std::process::id()));
    for command in ["fuselage", "loads", "vn", "mil-gear"] {
        let mut c = Command::new(env!("CARGO_BIN_EXE_alder"));
        c.args([command, &format!("{ex}light_twin_gear_far23.toml")]);
        if command == "fuselage" {
            c.arg("--json").arg(&json);
        }
        let mut child = c
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // closed before the command prints, so every write fails
        drop(child.stdout.take());
        drop(child.stderr.take());
        assert_eq!(child.wait().unwrap().code(), Some(0), "alder {command}");
    }
    assert!(json.exists(), "the file asked for is still written");
    std::fs::remove_file(&json).ok();
}
