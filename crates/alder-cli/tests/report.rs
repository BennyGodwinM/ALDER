use std::process::Command;

fn alder() -> Command {
    Command::new(env!("CARGO_BIN_EXE_alder"))
}

#[test]
fn report_writes_all_formats() {
    let dir = std::env::temp_dir().join(format!("alder-cli-report-{}", std::process::id()));
    let ex = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");
    let out = alder()
        .args([
            "report",
            &format!("{ex}light_twin_far23.toml"),
            "--results",
            &format!("{ex}light_twin_far23_results_SYNTHETIC.json"),
            "--out",
            dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for f in [
        "alder_report.pdf",
        "alder_report.html",
        "alder_report.md",
        "alder_report.xlsx",
        "alder_report_tables.csv",
        "alder_report.json",
    ] {
        assert!(dir.join(f).exists(), "{f}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn report_rejects_bad_invocations_with_exit_2() {
    assert_eq!(alder().args(["report"]).status().unwrap().code(), Some(2));
    assert_eq!(
        alder().args(["report", "x.toml"]).status().unwrap().code(),
        Some(2)
    );
    assert_eq!(
        alder()
            .args(["report", "x.toml", "--out", "o", "--format", "doc"])
            .status()
            .unwrap()
            .code(),
        Some(2)
    );
}

#[test]
fn report_missing_contract_exits_1_with_guidance() {
    let out = alder()
        .args(["report", "/nonexistent/x.toml", "--out", "/tmp/x"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("Check the path"));
}

#[test]
fn report_computes_no_loads_from_a_contract_with_validation_errors() {
    let dir = std::env::temp_dir().join(format!("alder-cli-report-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ex = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");
    let good = std::fs::read_to_string(format!("{ex}light_twin_far23.toml")).unwrap();
    // a negative MTOW gave a report with loads; a negative CLmax stopped the program
    for (key, value) in [("mtow_kg", "-2000.0"), ("cl_max_clean", "-1.6")] {
        let line = good
            .lines()
            .find(|l| l.starts_with(&format!("{key} ")))
            .unwrap();
        let file = dir.join(format!("{key}.toml"));
        std::fs::write(&file, good.replace(line, &format!("{key} = {value}"))).unwrap();
        let out_dir = dir.join(key);
        let out = alder()
            .arg("report")
            .arg(&file)
            .args(["--fea", "nastran", "--format", "md", "--out"])
            .arg(&out_dir)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{err}");
        assert!(err.contains("V-n and loads not included"), "{err}");
        assert!(err.contains("no FEA files are written"), "{err}");
        let md = std::fs::read_to_string(out_dir.join("alder_report.md")).unwrap();
        assert!(md.contains(key), "the report names the error");
        assert!(!md.contains("V-n points"));
        assert!(!md.contains("#### Weight and balance"));
        assert!(!out_dir.join("figures/F7-1.svg").exists());
        assert!(!out_dir.join("alder_fea_nastran.bdf").exists());
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn report_without_results_file_includes_the_computed_vn() {
    let dir = std::env::temp_dir().join(format!("alder-cli-report-vn-{}", std::process::id()));
    let ex = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");
    let out = alder()
        .args([
            "report",
            &format!("{ex}light_twin_far23.toml"),
            "--out",
            dir.to_str().unwrap(),
            "--format",
            "md",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let md = std::fs::read_to_string(dir.join("alder_report.md")).unwrap();
    assert!(md.contains("23.337"));
    assert!(md.contains("V-n points"));
    assert!(dir.join("figures/F7-1.svg").exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn report_includes_fuselage_loads_when_the_contract_has_a_fuselage() {
    let dir = std::env::temp_dir().join(format!("alder-cli-report-fus-{}", std::process::id()));
    let ex = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");
    let out = alder()
        .args([
            "report",
            &format!("{ex}light_twin_gear_far23.toml"),
            "--format",
            "md",
            "--out",
            dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let md = std::fs::read_to_string(dir.join("alder_report.md")).unwrap();
    assert!(md.contains("#### fuselage"));
    assert!(md.contains("Emergency landing inertia loads"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn report_includes_fuselage_margins_when_the_contract_has_a_fuselage_box() {
    let dir = std::env::temp_dir().join(format!("alder-cli-report-fusbox-{}", std::process::id()));
    let ex = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");
    let out = alder()
        .args([
            "report",
            &format!("{ex}light_twin_wing_box.toml"),
            "--format",
            "md",
            "--out",
            dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let md = std::fs::read_to_string(dir.join("alder_report.md")).unwrap();
    assert!(md.contains("PRELIMINARY SIZING of the fuselage stations"));
    let _ = std::fs::remove_dir_all(&dir);
}
