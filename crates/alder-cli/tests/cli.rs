use std::process::Command;

fn alder() -> Command {
    Command::new(env!("CARGO_BIN_EXE_alder"))
}
const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/light_twin_far23.toml"
);

#[test]
fn version_prints_and_exits_zero() {
    let o = alder().arg("--version").output().unwrap();
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).starts_with("alder v"));
}

#[test]
fn validate_example_succeeds_and_writes_manifest() {
    let out = std::env::temp_dir().join("alder-test-manifest.json");
    let o = alder()
        .args(["validate", EXAMPLE, "--manifest", out.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
    let m = std::fs::read_to_string(&out).unwrap();
    assert!(m.contains("inputs_sha256"));
}

#[test]
fn missing_file_is_exit_one_and_names_the_path() {
    let o = alder().args(["validate", "nope.toml"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("nope.toml"));
}

#[test]
fn bad_invocation_is_exit_two() {
    assert_eq!(
        alder().arg("frobnicate").output().unwrap().status.code(),
        Some(2)
    );
    assert_eq!(
        alder().arg("validate").output().unwrap().status.code(),
        Some(2)
    );
}

#[test]
fn vn_prints_cited_points_and_writes_svg() {
    let dir = std::env::temp_dir().join("alder-test-vn");
    let o = alder()
        .args(["vn", EXAMPLE, "--svg", dir.to_str().unwrap()])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    assert!(
        out.contains("23.337(a)") && out.contains("23.341(c)"),
        "{out}"
    );
    let svg = std::fs::read_to_string(dir.join("vn-1-full-load.svg")).unwrap();
    assert!(svg.starts_with("<svg"));
}

const AV: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/avides/");

#[test]
fn import_avides_with_supplement_reproduces_golden_contract() {
    let out = std::env::temp_dir().join("alder-test-import.toml");
    let a = |f: &str| format!("{AV}{f}");
    let o = alder()
        .args([
            "import",
            "avides",
            "--project",
            &a("light_twin_far23.project.toml"),
            "--solution",
            &a("light_twin_far23.solution.json"),
            "--vn",
            &a("light_twin_far23.vn.json"),
            "--avides-version",
            "0.2.4",
            "--supplement",
            &a("light_twin_far23.supplement.toml"),
            "-o",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(
        std::fs::read_to_string(&out).unwrap(),
        std::fs::read_to_string(a("light_twin_far23.contract.toml")).unwrap()
    );
    let v = alder()
        .args(["validate", out.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(v.status.success(), "{}", String::from_utf8_lossy(&v.stdout));
}

#[test]
fn import_avides_without_supplement_writes_a_draft_that_does_not_validate() {
    let out = std::env::temp_dir().join("alder-test-draft.toml");
    let o = alder()
        .args([
            "import",
            "avides",
            &format!("{AV}exchange_light_twin_export.toml"),
            "-o",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).contains("DRAFT"));
    assert_eq!(
        alder()
            .args(["validate", out.to_str().unwrap()])
            .output()
            .unwrap()
            .status
            .code(),
        Some(1)
    );
}

#[test]
fn import_errors_are_exit_one_or_two() {
    let o = alder()
        .args(["import", "avides", "nope.toml", "-o", "/tmp/x.toml"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(
        alder()
            .args(["import", "avides"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        alder()
            .args(["import", "foo", "-o", "x"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn import_stokesfoam_adds_sectional_loads_and_result_validates() {
    let out = std::env::temp_dir().join("alder-test-sf.toml");
    let ex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/stokesfoam/wing_body_cruise.toml"
    );
    let o = alder()
        .args([
            "import",
            "stokesfoam",
            ex,
            "--into",
            &format!("{AV}light_twin_far23.contract.toml"),
            "-o",
            out.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(std::fs::read_to_string(&out)
        .unwrap()
        .contains("cl_c_over_cref"));
    assert!(alder()
        .args(["validate", out.to_str().unwrap()])
        .output()
        .unwrap()
        .status
        .success());
    let bad = alder()
        .args([
            "import",
            "stokesfoam",
            ex,
            "--into",
            "nope.toml",
            "-o",
            "/tmp/x.toml",
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(1));
}

#[test]
fn mil_class_labels_points_with_the_clause() {
    let text = std::fs::read_to_string(EXAMPLE)
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"")
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .collect::<Vec<_>>()
        .join("\n");
    let path = std::env::temp_dir().join("alder-test-mil.toml");
    std::fs::write(&path, text).unwrap();
    let o = alder()
        .args(["vn", path.to_str().unwrap(), "--mil-class", "VO"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    assert!(out.contains("MIL-A-8861B(AS)") && out.contains("Table I") && out.contains("6.000"));
    let bad = alder()
        .args(["vn", path.to_str().unwrap(), "--mil-class", "XX"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn mil_basic_weight_applies_constant_nw() {
    let text = std::fs::read_to_string(EXAMPLE)
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"")
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .collect::<Vec<_>>()
        .join("\n");
    let path = std::env::temp_dir().join("alder-test-mil-nw.toml");
    std::fs::write(&path, text).unwrap();
    // Basic weight 1000 kg, heaviest condition 2000 kg: class VO 6.0 x 1000/2000 = 3.0 (floor 3.0).
    let o = alder()
        .args([
            "vn",
            path.to_str().unwrap(),
            "--mil-class",
            "VO",
            "--mil-basic-kg",
            "1000",
        ])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    assert!(out.contains("[full load] 2000 kg"), "{out}");
    assert!(out.contains("  A") && out.contains("3.000"), "{out}");
}

#[test]
fn mil_class_draws_the_vg_gust_when_vg_is_set() {
    let text = std::fs::read_to_string(EXAMPLE)
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"")
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .map(|l| {
            if l.starts_with("vc_eas_ms") {
                format!("vg_eas_ms = 70.0\nvf_eas_ms = 60.0\n{l}")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let path = std::env::temp_dir().join("alder-test-mil-vg.toml");
    std::fs::write(&path, text).unwrap();
    let o = alder()
        .args(["vn", path.to_str().unwrap(), "--mil-class", "VO"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    assert!(out.contains("VG+") && out.contains("VG-"), "{out}");
    assert!(out.contains("3.2.3"), "{out}");
}

#[test]
fn mil_landing_prints_the_design_sink_speed() {
    let o = alder()
        .args(["mil-landing", "--type", "lbt", "--vpa-kn", "80"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    assert!(
        out.contains("MIL-A-8863C(AS)") && out.contains("17.15 ft/s"),
        "{out}"
    );
    assert_eq!(
        alder()
            .args(["mil-landing"])
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn mil_check_passes_and_fails_with_exit_codes() {
    let ok = alder()
        .args([
            "mil-check",
            "--vflutter",
            "120",
            "--vl",
            "100",
            "--g",
            "0.04",
        ])
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&ok.stdout).contains("MIL-A-8870C(AS) 3.1.1a"));
    let bad = alder()
        .args([
            "mil-check",
            "--surface",
            "all-movable",
            "--freeplay-deg",
            "0.05",
        ])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stdout).contains("FAIL"));
    assert_eq!(
        alder().args(["mil-check"]).output().unwrap().status.code(),
        Some(2)
    );
}

#[test]
fn mil_roll_caps_the_roll_rate_at_270_deg_per_s() {
    let ex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/transport_far25.toml"
    );
    let text = std::fs::read_to_string(ex)
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"none\"")
        .replace("cl_delta_per_rad = 0.14", "cl_delta_per_rad = 1.4")
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .collect::<Vec<_>>()
        .join("\n");
    let path = std::env::temp_dir().join("alder-test-mil-roll.toml");
    std::fs::write(&path, text).unwrap();
    let o = alder()
        .args(["roll", path.to_str().unwrap(), "--mil-class", "VF"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    assert!(
        out.contains("MIL-A-8861B(AS) 3.3.1") && out.contains("270.00"),
        "{out}"
    );
    assert!(out.contains("n = -1 (3.3.1.1)"), "{out}");
    assert!(out.contains("n = 1 (3.3.2)"), "{out}");
    assert!(
        out.contains("initiation, full control") && out.contains("check, full opposite control"),
        "{out}"
    );
    assert!(out.contains("note: 3.3.1 check of the roll"), "{out}");
}

#[test]
fn mil_yaw_lists_the_3_3_3_cases() {
    let ex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/transport_far25.toml"
    );
    let text = std::fs::read_to_string(ex)
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"none\"")
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .collect::<Vec<_>>()
        .join("\n");
    let path = std::env::temp_dir().join("alder-test-mil-yaw.toml");
    std::fs::write(&path, text).unwrap();
    let run = |class: &str| {
        let o = alder()
            .args(["yaw", path.to_str().unwrap(), "--mil-class", class])
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).to_string()
    };
    let vf = run("VF");
    for c in ["3.3.3.1", "3.3.3.2", "3.3.3.3", "3.3.3.4"] {
        assert!(vf.contains(c), "{c}: {vf}");
    }
    assert!(!run("VP").contains("3.3.3.4"));
}

#[test]
fn mil_pitch_reports_the_three_shapes() {
    let ex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/transport_far25.toml"
    );
    let mut text = std::fs::read_to_string(ex)
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"none\"")
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .collect::<Vec<_>>()
        .join("\n");
    text.push_str("\n[pitch_control]\nmax_deflection_deg = 20.0\ncm_delta_per_rad = 1.3\ncm_alpha_per_rad = -1.2\ncm_q_per_rad = -15.0\ncl_alpha_per_rad = 5.2\n");
    let path = std::env::temp_dir().join("alder-test-mil-pitch.toml");
    std::fs::write(&path, text).unwrap();
    let o = alder()
        .args(["pitch", path.to_str().unwrap(), "--mil-class", "VT"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    for sh in [
        "(a)",
        "(b)",
        "(c)",
        "ESTIMATE",
        "3.2.2d recovery",
        "3.2.2.1 speed V_e",
        "3.2.2.2 vertical translation",
    ] {
        assert!(out.contains(sh), "{sh}: {out}");
    }
}

#[test]
fn mil_pitch_and_yaw_run_on_a_contract_with_a_civil_basis() {
    // Both stopped with "unknown argument '--json'" on a Part 23 or Part 25 contract.
    let ex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/transport_far25.toml"
    );
    let mut text = std::fs::read_to_string(ex).unwrap();
    text.push_str("\n[pitch_control]\nmax_deflection_deg = 20.0\ncm_delta_per_rad = 1.3\ncm_alpha_per_rad = -1.2\ncm_q_per_rad = -15.0\ncl_alpha_per_rad = 5.2\n");
    let path = std::env::temp_dir().join("alder-test-mil-civil-basis.toml");
    std::fs::write(&path, text).unwrap();
    for cmd in ["pitch", "yaw"] {
        let o = alder()
            .args([cmd, path.to_str().unwrap(), "--mil-class", "VT"])
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success(), "{cmd}: {err}");
        assert!(String::from_utf8_lossy(&o.stdout).contains("MIL-A-8861B(AS) 3."));
    }
}

#[test]
fn mil_oei_lists_the_engine_out_cases() {
    let ex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/transport_far25.toml"
    );
    let text = std::fs::read_to_string(ex)
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"none\"")
        .replace("mass_kg = 2500.0", "mass_kg = 2500.0\nthrust_n = 120000.0")
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .collect::<Vec<_>>()
        .join("\n");
    let path = std::env::temp_dir().join("alder-test-mil-oei.toml");
    std::fs::write(&path, text).unwrap();
    let o = alder()
        .args(["oei", path.to_str().unwrap(), "--mil-class", "VP"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    for c in ["3.3.3.5", "3.3.3.6a", "3.3.3.6b", "n = 2.25"] {
        assert!(out.contains(c), "{c}: {out}");
    }
}

#[test]
fn mil_spin_gives_inertia_loads_and_says_airloads_are_open() {
    let ex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/transport_far25.toml"
    );
    let text = std::fs::read_to_string(ex)
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"none\"")
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .collect::<Vec<_>>()
        .join("\n");
    let path = std::env::temp_dir().join("alder-test-mil-spin.toml");
    std::fs::write(&path, text).unwrap();
    let run = |class: &str| {
        alder()
            .args(["spin", path.to_str().unwrap(), "--mil-class", class])
            .output()
            .unwrap()
    };
    let o = run("VT");
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    assert!(
        out.contains("INERTIA values only") && out.contains("airloads"),
        "{out}"
    );
    assert!(!run("VP").status.success());
}

#[test]
fn mil_ground_lists_maneuvering_and_handling_cases() {
    let ex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/transport_far25.toml"
    );
    let o = alder().args(["mil-ground", ex]).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    for c in ["3.12.1.3", "3.12.2", "3.12.4", "3.13.1", "3.13.3.1"] {
        assert!(out.contains(c), "{c}: {out}");
    }
    assert!(!alder()
        .args(["mil-ground", ex, "--landing-kg", "x"])
        .output()
        .unwrap()
        .status
        .success());
}

#[test]
fn mil_gear_prints_catapult_loads_and_rejects_bad_numbers() {
    let ex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/transport_far25.toml"
    );
    let o = alder()
        .args([
            "mil-gear",
            ex,
            "--n-ground",
            "2.0",
            "--thrust-n",
            "100000",
            "--holdback-deg",
            "20",
        ])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{out}");
    for c in ["3.11.3.5", "3.11.3.9.2", "holdback tension H, 3.10.1.2.3"] {
        assert!(out.contains(c), "{c}: {out}");
    }
    assert!(!alder()
        .args(["mil-gear", ex, "--n-ground", "x"])
        .output()
        .unwrap()
        .status
        .success());
}

#[test]
fn mil_field_lists_figure_1_and_needs_stiffness_for_responses() {
    let ex = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/transport_far25.toml"
    );
    let out = Command::new(env!("CARGO_BIN_EXE_alder"))
        .args(["mil-field", ex, "--type", "lbt"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let t = String::from_utf8_lossy(&out.stdout);
    assert!(t.contains("paved runway") && !t.contains("unprepared field"));
    assert!(!t.contains("ESTIMATE"));
}

#[test]
fn mil_supplement_runs_and_checks_occupant_factor() {
    let ok = alder()
        .args([
            "mil-supplement",
            "--vpa-kn",
            "120",
            "--strut-pa",
            "1e6",
            "--oil",
            "5",
            "--tire-pa",
            "1.2e6",
            "--seat-g",
            "18",
        ])
        .output()
        .unwrap();
    assert!(ok.status.success());
    let t = String::from_utf8_lossy(&ok.stdout);
    assert!(t.contains("3.11.3.3") && t.contains("3.8") && t.contains("OK"));
    let bad = alder()
        .args(["mil-supplement", "--seat-g", "25"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(1));
}

#[test]
fn water_loads_print_and_write_json() {
    let out = std::env::temp_dir().join("alder-test-water.json");
    let example = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/amphibian_far23.toml"
    );
    let o = alder()
        .args(["water", example, "--json", out.to_str().unwrap()])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{text}");
    assert!(text.contains("23.529(a)(1)") && text.contains("23.535(f)"));
    assert!(text.contains("23.537: seawing loads"));
    assert!(std::fs::read_to_string(&out)
        .unwrap()
        .contains("\"landing\""));
    // A landplane contract names what is missing.
    let o = alder().args(["water", EXAMPLE]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stdout).contains("Add [water]"));
}

#[test]
fn limit_load_commands_state_the_ultimate_loads_25_303() {
    let contract = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/transport_far25.toml"
    );
    let out = alder().args(["roll", contract]).output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Ultimate loads (25.303: limit x 1.5)"));
    assert!(!text.contains("wrote "));

    let json = std::env::temp_dir().join(format!("alder-ult-{}.json", std::process::id()));
    let out = alder()
        .args(["roll", contract, "--json"])
        .arg(&json)
        .output()
        .unwrap();
    assert!(out.status.success());
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json).unwrap()).unwrap();
    let _ = std::fs::remove_file(&json);
    let rows = v["ultimate_loads"].as_array().unwrap();
    let shear = rows
        .iter()
        .find(|r| r["quantity"] == "cases.loaded_side.shear_n")
        .unwrap();
    // The ultimate value is the largest limit shear of the cases times 1.5.
    let limit = v["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["loaded_side"]["shear_n"].as_f64().unwrap())
        .fold(f64::MIN, f64::max);
    assert!((shear["limit_max"].as_f64().unwrap() - limit).abs() < 1e-6);
    assert!((shear["ultimate_max"].as_f64().unwrap() - 1.5 * limit).abs() < 1e-6);
}
