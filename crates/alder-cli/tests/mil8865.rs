use std::process::Command;

fn alder() -> Command {
    Command::new(env!("CARGO_BIN_EXE_alder"))
}

fn root(path: &str) -> String {
    format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn mil_misc_lists_the_8865b_loads_and_writes_json() {
    let json = std::env::temp_dir().join("alder-test-mil-misc.json");
    let o = alder()
        .args(["mil-misc", &root("examples/mil/misc_loads_SYNTHETIC.toml")])
        .args(["--json", json.to_str().unwrap()])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    for s in [
        "3.2.1",
        "3.2.2",
        "3.4.1",
        "3.7 Table IV",
        "3.8.1.4",
        "3.10.3",
    ] {
        assert!(out.contains(s), "{s}: {out}");
    }
    assert!(std::fs::read_to_string(json)
        .unwrap()
        .contains("\"ultimate\""));
    let o = alder()
        .args(["mil-misc", "no-such-file.toml"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        alder().args(["mil-misc"]).output().unwrap().status.code(),
        Some(2)
    );
}

#[test]
fn mil_general_gives_design_weights_and_fails_a_weak_casting() {
    let path = root("examples/mil/general_SYNTHETIC.toml");
    let o = alder().args(["mil-general", &path]).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    for s in [
        "6.3.2.4",
        "maximum design gross weight",
        "6.3.3.8",
        "3.2.1.1",
    ] {
        assert!(out.contains(s), "{s}: {out}");
    }
    let weak = std::fs::read_to_string(&path)
        .unwrap()
        .replace("margin_ultimate = 0.38", "margin_ultimate = 0.20");
    let p = std::env::temp_dir().join("alder-test-mil-general.toml");
    std::fs::write(&p, weak).unwrap();
    let o = alder()
        .args(["mil-general", p.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stdout).contains("FAIL"));
}
