use std::process::{Command, Output};

fn alder(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_alder"))
        .args(args)
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .output()
        .unwrap()
}

fn text(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn exposure_lists_the_prescribed_times_and_scatter_factor() {
    let o = alder(&[
        "mil-exposure",
        "--flight-hours",
        "6000",
        "--catapults",
        "1000",
        "--condition",
        "low-level=600",
    ]);
    let out = text(&o);
    assert!(o.status.success(), "{out}");
    for want in ["3.1.2.1a", "8.33", "3.1.2.1d", "30.00", "60.00", "1200.00"] {
        assert!(out.contains(want), "{want}: {out}");
    }
    assert_eq!(alder(&["mil-exposure"]).status.code(), Some(2));
    assert_eq!(
        alder(&["mil-exposure", "--flight-hours", "0", "--catapults", "0"])
            .status
            .code(),
        Some(1)
    );
}

#[test]
fn sonic_and_divergence_examples_pass_as_estimates() {
    let o = alder(&["mil-sonic", "examples/mil/sonic_panel_SYNTHETIC.toml"]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("result: PASS (ESTIMATE)"));
    let o = alder(&[
        "mil-divergence",
        "examples/mil/divergence_wing_SYNTHETIC.toml",
    ]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("ESTIMATE"));
    assert!(String::from_utf8_lossy(&o.stderr).contains("whirl flutter"));
    for cmd in ["mil-sonic", "mil-divergence", "mil-stores"] {
        assert_eq!(alder(&[cmd]).status.code(), Some(2), "{cmd}");
        assert_eq!(
            alder(&[cmd, "no-such-file"]).status.code(),
            Some(1),
            "{cmd}"
        );
    }
}

#[test]
fn stores_checks_results_and_lists_untested() {
    let input = "examples/mil/stores_SYNTHETIC.toml";
    let o = alder(&[
        "mil-stores",
        input,
        "--results",
        "examples/mil/stores_results_SYNTHETIC.csv",
    ]);
    let out = text(&o);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(
        out.contains("2805 configurations: 3 pass, 0 fail, 1 incomplete"),
        "{}",
        out.lines().rev().take(5).collect::<Vec<_>>().join("\n")
    );
    assert!(out.contains("0f32a7594a7e,PASS"));
    assert!(out.contains(",UNTESTED,"));

    let bad = std::env::temp_dir().join("alder-test-mil-stores.csv");
    std::fs::write(&bad, "0f32a7594a7e,300,0.05\n").unwrap();
    let o = alder(&["mil-stores", input, "--results", bad.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(text(&o).contains("0f32a7594a7e,FAIL"));

    let o = alder(&["mil-stores", input, "--max", "100"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("above the limit of 100"));
}
