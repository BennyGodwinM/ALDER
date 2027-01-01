//! `alder report` puts the results of the Part 23 and Part 25 load commands in Section 12 (and the
//! MIL rolling cases of `roll --mil-class` in Section 13).

use std::path::{Path, PathBuf};
use std::process::Command;

fn example(name: &str) -> String {
    format!("{}/../../examples/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("alder-civil-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Run the report with an analyses file; returns the Markdown. Stdout must only list files.
fn report(dir: &Path, contract: &str, requests: &[&[&str]]) -> String {
    let analyses: String = requests
        .iter()
        .map(|r| {
            let args: Vec<String> = r[1..].iter().map(|a| format!("\"{a}\"")).collect();
            format!(
                "[[analysis]]\ncommand = \"{}\"\nargs = [{}]\n",
                r[0],
                args.join(", ")
            )
        })
        .collect();
    let list = dir.join("analyses.toml");
    std::fs::write(&list, analyses).unwrap();
    let out_dir = dir.join("out");
    let out = Command::new(env!("CARGO_BIN_EXE_alder"))
        .args(["report", contract, "--format", "md,json", "--analyses"])
        .arg(&list)
        .arg("--out")
        .arg(&out_dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        assert!(Path::new(line).is_file(), "not a file on stdout: {line}");
    }
    std::fs::read_to_string(out_dir.join("alder_report.md")).unwrap()
}

/// The text of the subsection whose heading ends with `title` and that has `command`.
fn subsection<'a>(md: &'a str, title: &str, command: &str) -> &'a str {
    md.split("\n#### ")
        .find(|s| {
            s.lines().next().is_some_and(|h| h.ends_with(title))
                && s.contains(&format!("Command: alder {command}."))
        })
        .unwrap_or_else(|| panic!("no subsection '{title}' for alder {command}"))
}

fn check(md: &str, title: &str, command: &str, expected: &[&str]) {
    let s = subsection(md, title, command);
    assert!(s.contains("| Clause |"), "{title}: no Clause column");
    for e in expected {
        assert!(s.contains(e), "{title} (alder {command}): no '{e}'");
    }
}

#[test]
fn part25_commands_are_in_the_report() {
    let dir = scratch("far25");
    let md = report(
        &dir,
        &example("transport_far25.toml"),
        &[
            &["turbulence", "--discrete", "--correlated"],
            &["gust", "--quasi-steady", "--correlated"],
        ],
    );
    check(
        &md,
        "Horizontal and vertical tail loads",
        "tail",
        &["25.331(a)", "25.427(b)", "25.351(a)"],
    );
    check(
        &md,
        "Flaps-extended envelope",
        "flaps",
        &["25.345(a)(1)", "25.345(d)"],
    );
    check(&md, "Ground loads", "ground", &["25.479", "25.509"]);
    check(&md, "Engine mount loads", "engine", &["25.363(a)"]);
    check(&md, "Unsymmetrical wing loads", "roll", &["25.349(b)"]);
    check(
        &md,
        "Steady rolling manoeuvres",
        "roll",
        &["25.349(a)(2)", "25.349(a)(4)", "ESTIMATE"],
    );
    check(
        &md,
        "Rolling maximum angular acceleration",
        "roll",
        &[
            "25.349(a)(1), (a)(2)",
            "Roll accel rad/s2",
            "off the centreline",
        ],
    );
    assert!(md.contains("reacted by the roll inertia of the principal masses (23.347(a), 25.349)"));
    assert!(md.contains("Wing torsion of the aileron deflections not computed"));
    check(&md, "Discrete gust, symmetric", "gust", &["25.341(a)"]);
    check(
        &md,
        "Continuous turbulence, symmetric",
        "turbulence --discrete --correlated",
        &["25.341(b)", "Discrete gust", "AC 25.341-1 para 6.3.2.3"],
    );
    check(
        &md,
        "Discrete gust, symmetric",
        "gust --quasi-steady --correlated",
        &["No time-correlated loads"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn part23_commands_and_the_aileron_increment_are_in_the_report() {
    let dir = scratch("far23");
    let md = report(
        &dir,
        &example("light_twin_far23.toml"),
        &[&["roll", "--aileron", "0.6:0.95:15"]],
    );
    check(
        &md,
        "Horizontal and vertical tail loads",
        "tail",
        &["23.421", "23.423(b)", "23.443"],
    );
    check(&md, "Engine mount loads", "engine", &["23.363"]);
    check(
        &md,
        "Engine gyroscopic loads",
        "engine",
        &["23.371(a)(2)", "ESTIMATE"],
    );
    check(
        &md,
        "Unsymmetrical wing loads",
        "roll --aileron 0.6:0.95:15",
        &["23.349(a)"],
    );
    check(
        &md,
        "Aileron torsion increment",
        "roll --aileron 0.6:0.95:15",
        &["23.349(b)", "down deflection 15 deg"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn mil_class_rolling_manoeuvres_are_in_the_report() {
    let dir = scratch("milroll");
    let contract = dir.join("none.toml");
    let text = std::fs::read_to_string(example("transport_far25.toml"))
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"none\"");
    std::fs::write(&contract, text).unwrap();
    let md = report(
        &dir,
        contract.to_str().unwrap(),
        &[&["roll", "--mil-class", "VF"]],
    );
    check(
        &md,
        "MIL rolling manoeuvres",
        "roll --mil-class VF",
        &["MIL-A-8861B(AS) 3.3.1", "--mil-class: VF", "ESTIMATE"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// The lateral example without its elastic modes: the same commands, much quicker.
fn rigid_lateral(dir: &Path) -> String {
    let mut flexible = false;
    let text: String = std::fs::read_to_string(example("transport_far25_lateral.toml"))
        .unwrap()
        .lines()
        .filter(|l| {
            if l.starts_with('[') {
                flexible = l.starts_with("[[flexible");
            }
            !flexible
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let contract = dir.join("lateral.toml");
    std::fs::write(&contract, text).unwrap();
    contract.to_str().unwrap().to_string()
}

#[test]
fn lateral_gust_and_turbulence_are_in_the_report() {
    let dir = scratch("lateral");
    let md = report(&dir, &rigid_lateral(&dir), &[]);
    check(
        &md,
        "sway-yaw-roll model (lateral)",
        "gust --lateral",
        &["25.341(a)", "critical lateral gust"],
    );
    check(
        &md,
        "sway-yaw-roll model (lateral)",
        "turbulence --lateral",
        &["25.341(b)"],
    );
    // the example engines have no inertia data, so the nacelle moments are pending
    check(
        &md,
        "Gust loads at wing engines (nacelle)",
        "gust --nacelle",
        &["25.341(c)", "25.371", "Pending. Not computed"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
#[ignore = "minutes in a debug build; run with cargo test --release -- --ignored"]
fn multi_axis_and_round_clock_gusts_are_in_the_report() {
    let dir = scratch("multiaxis");
    let md = report(
        &dir,
        &rigid_lateral(&dir),
        &[
            &["gust", "--lateral", "--multi-axis"],
            &["gust", "--lateral", "--round-clock"],
        ],
    );
    check(
        &md,
        "sway-yaw-roll model",
        "gust --lateral --multi-axis",
        &["25.341(c)", "multi-axis gust"],
    );
    check(
        &md,
        "sway-yaw-roll model",
        "gust --lateral --round-clock",
        &["round-the-clock gust"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// `alder water` runs automatically when the contract has `[water]`.
#[test]
fn water_loads_are_in_the_report_when_the_contract_has_water_data() {
    let dir = std::env::temp_dir().join(format!("alder-report-water-{}", std::process::id()));
    let contract = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/amphibian_far23.toml"
    );
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_alder"))
        .args(["report", contract, "--format", "md", "--out"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let md = std::fs::read_to_string(dir.join("alder_report.md")).unwrap();
    for text in [
        "Water loads",
        "23.533",
        "hull or main float landing",
        "balance about the CG",
    ] {
        assert!(md.contains(text), "missing {text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Write an example contract with `edits` (old, new) applied and `extra` appended.
fn edited(dir: &Path, name: &str, edits: &[(&str, &str)], extra: &str) -> String {
    let mut text = std::fs::read_to_string(example(name)).unwrap();
    for (old, new) in edits {
        assert!(text.contains(old), "{name}: no '{old}'");
        text = text.replacen(old, new, 1);
    }
    let contract = dir.join("edited.toml");
    std::fs::write(&contract, text + extra).unwrap();
    contract.to_str().unwrap().to_string()
}

fn covered(md: &str, command: &str) {
    let row = format!("| alder {command} | included |");
    assert!(md.contains(&row), "coverage table: no '{row}'");
}

#[test]
fn high_lift_is_in_the_report() {
    let dir = scratch("highlift");
    let contract = edited(
        &dir,
        "light_twin_far23.toml",
        &[],
        r#"
[[high_lift.flap_settings]]
name = "landing"
phase = "landing"
v_design_eas_ms = 60.0
cl_max = 2.2
delta_cl = 0.7
cm_ac = -0.2
cn_flap = 1.2
cp_chord_frac = 0.4

[high_lift.flap]
eta_start = 0.1
eta_end = 0.6
area_m2 = 1.0
chord_m = 0.3
hinge_chord_frac = 0.1
actuator_arm_m = 0.06
"#,
    );
    let md = report(&dir, &contract, &[]);
    covered(&md, "highlift");
    check(
        &md,
        "High-lift and speed-control devices",
        "highlift",
        &[
            "design speed checks",
            "23.345(b)",
            "airplane cases, right wing root",
            "flap loads, one side",
            "23.345(d)(1)",
            "Assumptions:",
        ],
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn zero_wing_fuel_is_in_the_report() {
    let dir = scratch("fuel");
    let contract = edited(
        &dir,
        "transport_far25.toml",
        &[(
            "position_m = [7.5, 0.0, 0.0]\nvariable = true",
            "position_m = [7.5, 0.0, 0.0]\nspanwise = { surface = \"wing\", eta_start = 0.0, eta_end = 0.6 }\nvariable = true",
        )],
        r#"
[[mass.items]]
name = "reserve fuel"
group = "fuel"
mass_kg = 400.0
position_m = [7.5, 0.0, 0.0]

[structural_reserve_fuel]
items = ["reserve fuel"]
minutes = 45.0
"#,
    );
    let md = report(&dir, &contract, &[]);
    covered(&md, "fuel");
    check(
        &md,
        "Zero fuel in the wing (structural reserve fuel)",
        "fuel",
        &["25.343(b)(1)", "wing fuel removed", "continuous turbulence"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn appendix_a_is_in_the_report_when_it_applies() {
    let dir = scratch("appendixa");
    let contract = edited(
        &dir,
        "light_twin_far23.toml",
        &[
            ("span_m = 12.0", "span_m = 10.5"),
            ("span_m = 4.0", "span_m = 3.6"),
            ("area_m2 = 2.0\nspan_m = 1.8", "area_m2 = 1.6\nspan_m = 1.6"),
            ("va_eas_ms = 69.0", "va_eas_ms = 75.0"),
        ],
        "",
    );
    // One engine only (A23.1): drop the second [[propulsion]].
    let text = std::fs::read_to_string(&contract).unwrap();
    let second = text.rfind("[[propulsion]]").unwrap();
    let end = text[second + 1..]
        .find("\n[")
        .map_or(text.len(), |i| second + 1 + i);
    std::fs::write(&contract, format!("{}{}", &text[..second], &text[end..])).unwrap();
    let md = report(&dir, &contract, &[]);
    covered(&md, "appendix-a");
    check(
        &md,
        "Simplified design load criteria (Appendix A)",
        "appendix-a",
        &["A23.9(b)(1)(i)", "A23.9(c)(2)", "A23.11(c)(1)", "digitised"],
    );
    // As given, the twin does not meet A23.1 and the report says why.
    let md = report(&dir, &example("light_twin_far23.toml"), &[]);
    assert!(md.contains("| alder appendix-a | not run: aircraft: Appendix A to Part 23 does not"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn special_configurations_are_in_the_report() {
    let dir = scratch("special");
    let contract = edited(
        &dir,
        "light_twin_far23.toml",
        &[],
        r#"
[[flick_manoeuvres]]
name = "flick right"
v_eas_ms = 60.0
n = 4.5
wing_left_n = 25000.0
wing_right_n = 12000.0
htail_left_n = 1500.0
htail_right_n = -800.0
source = "SYNTHETIC"
"#,
    );
    let md = report(&dir, &contract, &[]);
    covered(&md, "special");
    check(
        &md,
        "Special configurations (canard, tandem wing, flick manoeuvre)",
        "special",
        &["flick manoeuvre loads", "23.347(b)", "flick right"],
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn rudder_reversal_is_in_the_report_as_ultimate_loads() {
    let dir = scratch("reversal");
    let powered = (
        "yaw_damping_ratio = 0.1",
        "yaw_damping_ratio = 0.1\npowered = true",
    );
    let title = "Rudder control reversal (ULTIMATE loads)";
    let contract = edited(&dir, "transport_far25.toml", &[powered], "");
    let md = report(&dir, &contract, &[]);
    covered(&md, "yaw");
    check(
        &md,
        title,
        "yaw",
        &["25.353(a)", "25.353(e)", "Side force N (ultimate)", "VMC"],
    );
    let contract = edited(
        &dir,
        "transport_far25.toml",
        &[powered, ("cert_basis = \"far25\"", "cert_basis = \"cs25\"")],
        "",
    );
    let md = report(&dir, &contract, &[]);
    check(&md, title, "yaw", &["CS 25.353(a)", "ULTIMATE"]);
    // Asked for where it does not apply: not computed, under the civil title.
    let md = report(&dir, &example("light_twin_far23.toml"), &[&["yaw"]]);
    let s = subsection(
        &md,
        "Yaw: rudder control reversal, fuselage side force and engine failure",
        "yaw",
    );
    assert!(s.contains("Not computed.") && s.contains("25.353 applies"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn engine_failure_and_body_side_force_are_in_the_report() {
    let dir = scratch("failure");
    let data =
        "thrust_n = 60000.0\nengine_failure = { thrust_decay_s = 1.0, windmill_drag_n = 8000.0 }";
    let left = format!("name = \"engine left\"\n{data}");
    let right = format!("name = \"engine right\"\n{data}");
    let left = ("name = \"engine left\"", left.as_str());
    let right = ("name = \"engine right\"", right.as_str());
    let body = (
        "yaw_damping_ratio = 0.1",
        "yaw_damping_ratio = 0.1\nfuselage_cy_beta_per_rad = 0.3",
    );
    let contract = edited(&dir, "transport_far25.toml", &[left, right, body], "");
    let md = report(&dir, &contract, &[]);
    covered(&md, "yaw");
    check(
        &md,
        "Unsymmetrical loads from engine failure",
        "yaw",
        &["25.367(a)(1)", "Fin force N"],
    );
    check(
        &md,
        "Fuselage side force in yawing manoeuvres",
        "yaw",
        &["Side force N"],
    );
    // 25.353 is not decided by this contract: said under its own title.
    let s = subsection(&md, "Rudder control reversal (ULTIMATE loads)", "yaw");
    assert!(s.contains("Not computed.") && s.contains("rudder.powered"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn weight_and_balance_is_in_section_4_and_covered() {
    let dir = scratch("wb");
    let md = report(&dir, &example("light_twin_wb_far23.toml"), &[]);
    assert!(md.contains("| alder wb | included (Section 4) |"));
    assert!(!md.contains("| alder wb | not included"));
    for text in [
        "Wing mean aerodynamic chord",
        "Loading conditions",
        "Zero fuel kg",
        "Moments of inertia about the CG",
        "Weight and CG envelope limits",
        "CG travel as the variable fuel burns",
        "Variable items carried",
        "Spread mass along one semi-span",
        "Point masses on the wing",
        "Mass along the fuselage",
        "carried by the wing",
        "Warning: mass.envelope",
    ] {
        assert!(md.contains(text), "missing {text}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_easa_report_and_its_json_files_cite_cs_only() {
    let dir = scratch("cscite");
    for (name, from, to) in [
        ("light_twin_gear_far23.toml", "far23", "cs23"),
        ("transport_far25.toml", "far25", "cs25"),
    ] {
        let contract = edited(
            &dir,
            name,
            &[(
                &format!("cert_basis = \"{from}\""),
                &format!("cert_basis = \"{to}\""),
            )],
            "",
        );
        let text = std::fs::read_to_string(&contract).unwrap();
        // the example's amendment is a 14 CFR one
        let amendment = if to == "cs23" {
            "CS-23 Amdt 4"
        } else {
            "CS-25 Amdt 28"
        };
        let line = text
            .lines()
            .find(|l| l.starts_with("cert_amendment"))
            .unwrap();
        std::fs::write(
            &contract,
            text.replace(line, &format!("cert_amendment = \"{amendment}\"")),
        )
        .unwrap();
        let md = report(&dir, &contract, &[]);
        let out = dir.join("out");
        for file in ["alder_report_results.json", "alder_report_manifest.json"] {
            let json = std::fs::read_to_string(out.join(file)).unwrap();
            assert!(!json.contains("14 CFR"), "{to} {file}");
        }
        assert!(!md.contains("14 CFR"), "{to}");
        assert!(!md.contains("CS (2017)"), "{to}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// The fuselage stations start at the nose, where every load is zero, so a "root load" table would
/// be all zeros. The report lists the largest loads along the length, and B+ and B- keep their own ids.
#[test]
fn fuselage_cases_show_their_largest_loads_and_have_their_own_ids() {
    let dir = scratch("fuselage");
    let md = report(&dir, &example("transport_far25.toml"), &[]);
    assert!(!md.contains("fuselage: root load by case"));
    assert!(md.contains("fuselage: Shear (limit) along the length"));
    let table = md
        .split("fuselage: largest loads along the length by case (limit)")
        .nth(1)
        .expect("fuselage table");
    // Case, Case name, Clause, Shear kN, at x m, Bending kN.m, at x m, Torque kN.m, at x m
    let rows: Vec<Vec<&str>> = table
        .lines()
        .skip_while(|l| !l.starts_with("| fuselage."))
        .take_while(|l| l.starts_with("| fuselage."))
        .map(|l| l.split('|').map(str::trim).skip(1).take(9).collect())
        .collect();
    assert!(rows.len() > 6);
    for r in &rows {
        assert!(
            !r[1].is_empty() && !r[2].is_empty(),
            "no name or clause: {r:?}"
        );
        // every case with a load factor has load (the n = 0 case may have none)
        let loaded = [r[3], r[5], r[7]]
            .iter()
            .any(|v| v.parse::<f64>().unwrap() != 0.0);
        assert!(loaded || r[0].ends_with("---E"), "all zero: {r:?}");
    }
    let mut ids: Vec<&str> = rows.iter().map(|r| r[0]).collect();
    assert!(ids.iter().any(|i| i.ends_with("B+")) && ids.iter().any(|i| i.ends_with("B-")));
    let n = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), n, "fuselage cases share an id");
    assert!(!md.contains("| not given |"));
    // the largest of each column is the fuselage row of the critical-case table (same unit)
    for (quantity, column) in [("Shear", 3), ("Bending moment", 5)] {
        let critical: f64 = md
            .lines()
            .find(|l| l.starts_with(&format!("| fuselage | {quantity} |")))
            .and_then(|l| l.split('|').nth(4))
            .expect("critical-case row")
            .trim()
            .parse()
            .unwrap();
        let peak = rows
            .iter()
            .map(|r| r[column].parse::<f64>().unwrap())
            .fold(0.0_f64, |a, b| if b.abs() > a.abs() { b } else { a });
        assert_eq!(peak, critical, "{quantity}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn multi_axis_and_round_clock_together_are_refused() {
    let out = Command::new(env!("CARGO_BIN_EXE_alder"))
        .args(["gust", &example("transport_far25_lateral.toml")])
        .args(["--lateral", "--multi-axis", "--round-clock"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("not both"));
}
