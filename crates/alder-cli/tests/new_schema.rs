use std::process::Command;

fn alder() -> Command {
    Command::new(env!("CARGO_BIN_EXE_alder"))
}

#[test]
fn new_writes_a_template_that_validates_and_refuses_to_overwrite() {
    let p = std::env::temp_dir().join(format!("alder-new-{}.toml", std::process::id()));
    let _ = std::fs::remove_file(&p);
    let run = |args: &[&str]| alder().args(args).output().unwrap();
    assert!(run(&["new", p.to_str().unwrap()]).status.success());
    assert!(run(&["validate", p.to_str().unwrap()]).status.success());
    assert_eq!(run(&["new", p.to_str().unwrap()]).status.code(), Some(1));
    let _ = std::fs::remove_file(&p);
}

#[test]
fn schema_prints_json() {
    let o = alder().arg("schema").output().unwrap();
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).contains("\"properties\""));
}
