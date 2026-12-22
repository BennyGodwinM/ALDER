//! `mil-deck`, `mil-ski`, `mil-barricade`, `mil-drop`, `mil-retract`, `mil-hook` and `mil-bumper`.

use std::process::{Command, Output};

fn run(args: &[&str]) -> (Output, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_alder"))
        .args(args)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    (o, out, err)
}

const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/transport_far25.toml"
);

#[test]
fn deck_passes_and_fails_against_the_printed_tire() {
    // Figure 5 worked example in SI: P 21,300 lb, p 400 psi, r 360 psi, b' 14 in.
    let base = [
        "mil-deck",
        "--area",
        "carrier",
        "--rated-load-n",
        "94747",
        "--tire-pa",
        "2757903",
        "--rated-tire-pa",
        "2482113",
        "--dual-spacing-m",
        "0.3556",
    ];
    let (o, out, _) = run(&[&base[..], &["--load-n", "main=800000"]].concat());
    assert!(o.status.success(), "{out}");
    assert!(out.contains("Ke = 0.930") && out.contains("PASS: main"));
    let (o, out, _) = run(&[&base[..], &["--load-n", "900000"]].concat());
    assert_eq!(o.status.code(), Some(1), "{out}");
    assert!(out.contains("FAIL: load 1"));
    let (o, _, err) = run(&["mil-deck", "--area", "carrier"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err.contains("--rated-load-n, --tire-pa, --rated-tire-pa"));
}

#[test]
fn ski_and_barricade() {
    let (o, out, err) = run(&[
        "mil-ski",
        "--length-m",
        "3",
        "--width-m",
        "0.5",
        "--vertical-n",
        "12000",
    ]);
    assert!(o.status.success(), "{out}");
    assert!(out.contains("treadwise 3:1") && err.contains("2P to P"));
    let (o, out, _) = run(&[
        "mil-barricade",
        "--drag-n",
        "600000",
        "--sweep-deg",
        "45",
        "--span-m",
        "12",
        "--inboard-m",
        "1",
    ]);
    assert!(o.status.success(), "{out}");
    assert!(
        out.contains("6 straps per wing") && out.contains("Ps = 70711 N"),
        "{out}"
    );
}

#[test]
fn drop_lists_the_matrix_and_names_the_missing_lift_curve() {
    let (o, out, _) = run(&["mil-drop", EXAMPLE, "--type", "lbt", "--vpa-kn", "100"]);
    assert!(o.status.success(), "{out}");
    assert!(out.contains("--alpha-tail-down-deg") && !out.contains("tail-down      "));
    let (o, out, _) = run(&[
        "mil-drop",
        EXAMPLE,
        "--type",
        "lbt",
        "--vpa-kn",
        "100",
        "--alpha-tail-down-deg",
        "12",
    ]);
    assert!(o.status.success(), "{out}");
    assert!(out.contains("tail-down") && out.contains("12.00"));
}

#[test]
fn retract_and_hook_name_missing_inputs() {
    let (o, _, err) = run(&["mil-retract"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err.contains("--brake-torque-nm"), "{err}");
    let (o, out, _) = run(&["mil-retract", "--cda-m2", "0.5", "--limit-speed-ms", "100"]);
    assert!(o.status.success(), "{out}");
    assert!(out.contains("3062.500") && out.contains("--gear-mass-kg"));
    let (o, _, err) = run(&["mil-hook"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err.contains("MIL-A-18717") && err.contains("--inertia-kgm2"));
}

#[test]
fn bumper_reports_contact_and_load() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/transport_far25_pitch.toml"
    ))
    .unwrap()
    // Main wheels moved forward so that the elevator can rotate the airplane.
    .replace("[8.8, -2.6, -2.6]", "[5.6, -2.6, -2.6]")
    .replace("[8.8, 2.6, -2.6]", "[5.6, 2.6, -2.6]")
        + "\n[pitch_control]\nmax_deflection_deg = 25.0\ncm_delta_per_rad = 1.6\ncm_alpha_per_rad = -0.9\ncm_q_per_rad = -20.0\ncl_alpha_per_rad = 5.2\n";
    let path = std::env::temp_dir().join(format!("alder-bumper-{}.toml", std::process::id()));
    std::fs::write(&path, text).unwrap();
    let p = path.to_str().unwrap();
    let args = [
        "mil-bumper",
        p,
        "--cl0",
        "0.5",
        "--cm0",
        "0",
        "--cl-max",
        "2.0",
        "--takeoff-speed-ms",
        "75",
        "--bumper-x-m",
        "15",
        "--bumper-z-m",
        "-1.6",
        "--stroke-m",
        "0.2",
        "--efficiency",
        "0.5",
    ];
    let (o, out, _) = run(&args);
    std::fs::remove_file(&path).ok();
    assert!(o.status.success(), "{out}");
    assert!(
        out.contains("CONTACT") && out.contains("largest bumper load"),
        "{out}"
    );
}
