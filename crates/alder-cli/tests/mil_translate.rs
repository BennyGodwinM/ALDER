use std::process::Command;

fn alder() -> Command {
    Command::new(env!("CARGO_BIN_EXE_alder"))
}

fn root(path: &str) -> String {
    format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn mil_translate_lists_forces_tail_loads_and_capped_factors() {
    let text = std::fs::read_to_string(root("examples/transport_far25.toml"))
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"none\"")
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .collect::<Vec<_>>()
        .join("\n");
    let path = std::env::temp_dir().join("alder-test-mil-translate.toml");
    std::fs::write(&path, text).unwrap();
    let p = path.to_str().unwrap();
    let o = alder()
        .args(["mil-translate", p, "--mil-class", "VP"])
        .args(["--dlc-dcl", "2.0", "--dlc-x-m", "2.0"])
        .args(["--tvc-down-n", "-20000", "--tvc-x-m", "8.0"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    for s in [
        "3.2.2.2",
        "ESTIMATE",
        "DLC up",
        "TVC down",
        "VH",
        "capped at design n",
    ] {
        assert!(out.contains(s), "{s}: {out}");
    }
    let o = alder()
        .args(["mil-translate", p, "--mil-class", "VP"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
}
