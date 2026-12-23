//! The MIL screen's API gives the numbers of the alder-core functions the CLI calls.
use alder_core::contract::Contract;
use alder_ui::app::{App, Request};
use alder_ui::service::Ctx;
use serde_json::{json, Value};
use std::path::PathBuf;

const GEAR: &str = "light_twin_gear_far23.toml";

fn example(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(file)
}

fn contract() -> Contract {
    Contract::from_toml_str(&std::fs::read_to_string(example(GEAR)).unwrap()).unwrap()
}

fn request(project: Option<PathBuf>, method: &str, url: &str, body: &Value) -> (u16, Value) {
    let app = App::new(Ctx::from_env(project), 0);
    let token = app.token.clone();
    let body = body.to_string();
    let r = app.respond(&Request {
        method,
        url,
        token: Some(&token),
        file_name: None,
        body: body.as_bytes(),
    });
    (r.status, serde_json::from_slice(&r.body).unwrap())
}

/// Run a tool with the gear example open.
fn run(tool: &str, body: Value) -> Value {
    let (status, v) = request(
        Some(example(GEAR)),
        "POST",
        &format!("/api/mil/{tool}"),
        &body,
    );
    assert_eq!(status, 200, "{v}");
    v
}

/// Run a tool that needs no project and expect a result.
fn free(tool: &str, body: Value) -> Value {
    let (status, v) = request(None, "POST", &format!("/api/mil/{tool}"), &body);
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["state"], "ok", "{v}");
    v
}

/// A SYNTHETIC example as the screen's "Load example" gets it.
fn load(name: &str) -> String {
    let (status, v) = request(None, "GET", &format!("/api/mil/example/{name}"), &json!({}));
    assert_eq!(status, 200, "{v}");
    v["text"].as_str().unwrap().to_string()
}

/// The number went through JSON text, which can differ in the last bit (seen on Windows).
fn close(got: &Value, want: f64) {
    let got = got.as_f64().expect("a number");
    assert!(
        (got - want).abs() <= want.abs() * 1e-12,
        "{got} is not {want}"
    );
}

fn rows<'a>(v: &'a Value, id: &str) -> &'a Vec<Value> {
    v["tables"]
        .as_array()
        .unwrap_or_else(|| panic!("no tables: {v}"))
        .iter()
        .find(|t| t["id"] == id)
        .unwrap_or_else(|| panic!("no table {id}: {v}"))["rows"]
        .as_array()
        .unwrap()
}

fn skipped(v: &Value) -> String {
    v["skipped"].to_string()
}

#[test]
fn ground_loads_match_the_core() {
    let core = alder_core::milspec_ground::compute(&contract(), Some(1700.0)).unwrap();
    let v = run("ground", json!({"landing-kg": "1700"}));
    assert_eq!(v["state"], "ok", "{v}");
    let cases = rows(&v, "cases");
    assert_eq!(
        cases.len(),
        core.cases.iter().map(|k| k.legs.len()).sum::<usize>()
    );
    close(&cases[0]["vertical_n"], core.cases[0].legs[0].vertical_n);
    assert_eq!(cases[0]["clause"], core.cases[0].clause);
    assert_eq!(rows(&v, "handling").len(), core.handling.len());
}

#[test]
fn gear_loads_match_the_core_and_blank_boxes_are_named() {
    let inp = alder_core::milspec_gear::GearInput {
        n_ground: Some(2.0),
        thrust_n: Some(40_000.0),
        holdback_deg: Some(10.0),
        ..Default::default()
    };
    let core = alder_core::milspec_gear::compute(&contract(), &inp).unwrap();
    let v = run(
        "gear",
        json!({"n-ground": "2", "thrust-n": "40000", "holdback-deg": "10"}),
    );
    close(
        &rows(&v, "cases")[0]["side_n"],
        core.cases[0].legs[0].side_n,
    );
    close(&rows(&v, "catapult")[1]["value"], core.catapult[1].1);
    for flag in [
        "--hook-n",
        "--steering-torque-nm",
        "--tow-n",
        "--bumper-x-m",
    ] {
        assert!(skipped(&v).contains(flag), "{flag}: {v}");
    }
    assert!(!skipped(&v).contains("--n-ground"), "{v}");
    assert!(skipped(&run("gear", json!({}))).contains("--n-ground"));
}

#[test]
fn field_tables_match_the_core() {
    let inp = alder_core::milspec_field::FieldInput {
        airplane_type: Some(alder_core::milspec_field::AirplaneType::Lbt),
        max_speed_ms: Some(40.0),
        tire_k_npm: Some(400_000.0),
        strut_k_npm: Some(60_000.0),
        ..Default::default()
    };
    let core = alder_core::milspec_field::compute(&contract(), &inp).unwrap();
    let v = run(
        "field",
        json!({"type": "lbt", "max-speed-ms": "40", "tire-k-npm": "400000", "strut-k-npm": "60000"}),
    );
    assert_eq!(rows(&v, "roughness").len(), core.roughness.len());
    let r = rows(&v, "responses");
    assert_eq!(r.len(), core.responses.len());
    close(&r[0]["peak_tire_n"], core.responses[0].peak_tire_n);
    assert!(skipped(&v).contains("--stroke-time-s"));
}

#[test]
fn project_tools_say_when_there_is_no_usable_project() {
    for tool in ["ground", "gear", "field", "translate"] {
        let (_, v) = request(None, "POST", &format!("/api/mil/{tool}"), &json!({}));
        assert_eq!(v["state"], "empty", "{v}");
    }
    assert_eq!(
        request(None, "GET", "/api/mil/project", &json!({})).1["state"],
        "empty"
    );
    let bad = std::env::temp_dir().join("alder-ui-mil-bad.toml");
    let text = std::fs::read_to_string(example(GEAR)).unwrap().replacen(
        "mass_kg = 240.0",
        "mass_kg = -240.0",
        1,
    );
    std::fs::write(&bad, text).unwrap();
    let (_, v) = request(Some(bad), "GET", "/api/mil/project", &json!({}));
    assert_eq!(v["state"], "invalid", "{v}");
    assert!(v["issues"].to_string().contains("mass"), "{v}");
}

#[test]
fn tools_without_a_project_match_the_core() {
    use alder_core::{milspec_flutter as fl, milspec_landing as l, milspec_supp as s};
    let free = |tool: &str, body: Value| {
        let (status, v) = request(None, "POST", &format!("/api/mil/{tool}"), &body);
        assert_eq!(status, 200, "{v}");
        assert_eq!(v["state"], "ok", "{v}");
        v
    };
    let v = free("landing", json!({"type": "flared", "vpa-kn": "80"}));
    let sink = l::sink_speed(l::LandingType::Flared, l::touchdown_kn(80.0));
    close(&rows(&v, "sink")[6]["value"], sink.design_fps);

    let v = free("balance", json!({"mass-kg": "2.5"}));
    let b = fl::balance_weight(2.5, None).unwrap();
    close(&rows(&v, "loads")[0]["limit_n"], b.normal_limit_n);
    assert!(skipped(&v).contains("--mode-hz"));

    let text = std::fs::read_to_string(example("mil/flutter_envelope_SYNTHETIC.csv")).unwrap();
    let v = free("flutter", json!({"envelope": text}));
    let env = fl::envelope(&fl::parse_points(&text).unwrap()).unwrap();
    close(&rows(&v, "envelope")[1]["vl_eas_mps"], env[1].vl_eas_mps);
    assert_eq!(rows(&v, "envelope")[1]["pass"], env[1].pass.unwrap());

    let v = free("supplement", json!({"vpa-kn": "130", "seat-g": "25"}));
    let f = s::free_flight(130.0);
    assert_eq!(
        rows(&v, "free-flight")[1]["pitch_rate_rad_s"],
        f.cases[1].pitch_rate_rad_s
    );
    assert_eq!(rows(&v, "occupant")[0]["pass"], false);
    assert!(skipped(&v).contains("--strut-pa"));

    let v = free(
        "check",
        json!({"vl": "100", "vflutter": "114", "g": "0.03"}),
    );
    assert_eq!(rows(&v, "checks")[0]["pass"], false);
    assert_eq!(rows(&v, "checks")[1]["pass"], true);
}

#[test]
fn spectrum_and_jssg_match_the_core() {
    use alder_core::milspec_fatigue as f;
    let text = std::fs::read_to_string(example("mil/maneuver_exceedance_SYNTHETIC.csv")).unwrap();
    let core = f::spectrum(&f::SpectrumInput {
        usage: f::Usage {
            landings: 1000.0,
            flared: true,
            ..Default::default()
        },
        exceedance: Some(("x".into(), text.clone())),
        life_hours: Some(600.0),
        sequence: true,
        flight_hours: Some(1.5),
        seed: Some(7.0),
        ..Default::default()
    })
    .unwrap();
    let v = run(
        "spectrum",
        json!({"landings": "1000", "kind": "flared", "exceedance": text, "life-hours": "600",
            "sequence-csv": true, "flight-hours": "1.5", "seed": "7"}),
    );
    assert_eq!(rows(&v, "rows").len(), core.rows.len());
    close(&rows(&v, "rows")[0]["cycles"], core.rows[0].cycles);
    assert_eq!(
        rows(&v, "bands")[0]["occurrences"],
        core.bands[0].occurrences
    );
    assert_eq!(v["downloads"][0]["text"], f::spectrum_json(&core));
    assert_eq!(v["downloads"][1]["text"], core.sequence.unwrap().csv);

    let (_, ex) = request(None, "GET", "/api/mil/example/jssg", &json!({}));
    let program = ex["text"].as_str().unwrap();
    let r = alder_core::jssg::compute(&alder_core::jssg::parse(program).unwrap());
    let v = run("jssg", json!({"program": program}));
    assert_eq!(rows(&v, "entries").len(), r.entries.len());
    assert_eq!(rows(&v, "landing").len(), r.landing_points.len());
    assert_eq!(
        v["downloads"][0]["text"],
        serde_json::to_string_pretty(&r).unwrap()
    );
}

#[test]
fn wrong_inputs_name_the_box_to_fix() {
    for (tool, body, field) in [
        ("balance", json!({"mass-kg": "abc"}), "mass-kg"),
        ("check", json!({"vl": "100"}), "vflutter"),
        ("check", json!({"service-life": "10"}), "analysis-life"),
        ("supplement", json!({"oil": "1"}), "strut-pa"),
        ("spectrum", json!({"type": "lbt"}), "vpa-kn"),
        (
            "spectrum",
            json!({"exceedance": "1.5, 10\n3, 2"}),
            "life-hours",
        ),
        ("gear", json!({"bumper-x-m": "3"}), "bumper-z-m"),
        ("flutter", json!({"envelope": "a, 0"}), "envelope"),
        ("jssg", json!({"program": "nope = 1"}), "program"),
    ] {
        let v = run(tool, body.clone());
        assert_eq!(v["state"], "bad_input", "{tool} {body}: {v}");
        assert_eq!(v["field"], field, "{tool} {body}: {v}");
    }
    assert_eq!(
        run("balance", json!({"nonsense": "1"}))["state"],
        "bad_input"
    );
}

#[test]
fn posts_need_the_session_token() {
    let app = App::new(Ctx::from_env(None), 0);
    let r = app.respond(&Request {
        method: "POST",
        url: "/api/mil/balance",
        token: None,
        file_name: None,
        body: b"{\"mass-kg\":\"1\"}",
    });
    assert_eq!(r.status, 403);
}

#[test]
fn vertical_translation_matches_the_core() {
    use alder_core::{milspec::MilClass, milspec_translate as t};
    let ctl = t::Controls {
        dlc_dcl_up: Some(0.2),
        dlc_x_m: Some(2.5),
        tvc_down_n: Some(-3000.0),
        tvc_x_m: Some(6.0),
        ramp_s: t::T_APPLY_MAX_S,
        ..Default::default()
    };
    let core = t::compute_mil(&contract(), &ctl, MilClass::Vu, Some(1500.0)).unwrap();
    let v = run(
        "translate",
        json!({"mil-class": "VU", "mil-basic-kg": "1500", "dlc-dcl": "0.2", "dlc-x-m": "2.5",
            "tvc-down-n": "-3000", "tvc-x-m": "6"}),
    );
    assert_eq!(v["state"], "ok", "{v}");
    let r = rows(&v, "translation");
    assert_eq!(r.len(), core.cases.len());
    for (row, k) in r.iter().zip(&core.cases) {
        close(&row["dlc_force_n"], k.dlc_force_n);
        close(&row["n_peak"], k.n_peak);
        close(&row["n_design"], k.n_design);
        assert_eq!(row["clause"], "3.2.2.2");
    }
}

#[test]
fn crack_growth_matches_the_core_for_both_loadings() {
    use alder_core::milspec_crack as m;
    let (case, spectrum, sequence) = (
        load("crack-case"),
        load("crack-spectrum"),
        load("crack-sequence"),
    );
    let parsed = m::parse_case(&case).unwrap();
    let check = |v: &Value, o: &m::Outcome| {
        let history = rows(v, "history");
        let points = o.summary_points();
        assert_eq!(history.len(), points.len());
        for (row, p) in history.iter().zip(&points) {
            close(&row["lifetimes"], p.lifetimes);
            close(&row["a_mm"], p.a_m * 1e3);
        }
        assert_eq!(rows(v, "criteria")[0]["pass"], o.growth_ok);
        assert_eq!(rows(v, "criteria")[1]["pass"], o.length_ok);
        assert_eq!(v["downloads"][0]["text"], m::history_csv(o));
    };

    let o = m::analyse(&parsed, &m::parse_spectrum(&spectrum).unwrap(), 20).unwrap();
    let v = free("crack", json!({"case": case, "spectrum": spectrum}));
    check(&v, &o);
    assert!(v["summary"].to_string().contains("Result: PASS"), "{v}");

    let blocks = m::sequence_spectrum(&sequence, 30.0 * m::KSI, Some(-20.0)).unwrap();
    let o = m::analyse(&parsed, &blocks, 3).unwrap();
    let v = free(
        "crack",
        json!({"case": case, "sequence": sequence, "stress-per-g-ksi": "30",
            "ground-stress-mpa": "-20", "max-lifetimes": "3"}),
    );
    check(&v, &o);
    assert!(!v["warnings"].to_string().contains("ground-air-ground"));
}

#[test]
fn a_failing_crack_case_says_fail() {
    let case = load("crack-case");
    let v = free(
        "crack",
        json!({"case": case, "spectrum": "min_mpa,max_mpa,cycles\n0,250,10000000"}),
    );
    assert_eq!(rows(&v, "criteria")[0]["pass"], false, "{v}");
    assert!(v["summary"].to_string().contains("Result: FAIL"), "{v}");
}

#[test]
fn exposure_sonic_and_divergence_match_the_core() {
    use alder_core::{milspec_divergence as dv, milspec_vibro as vb};
    let service = vb::Service {
        flight_hours: 6000.0,
        catapult_launches: 1000,
        jbd_exposures: None,
    };
    let core = vb::exposure(service, &[("low level".into(), 600.0)]).unwrap();
    let v = free(
        "exposure",
        json!({"flight-hours": "6000", "catapults": "1000", "condition": "low level = 600\n\n"}),
    );
    let r = rows(&v, "exposure");
    assert_eq!(r.len(), core.len());
    for (row, e) in r.iter().zip(&core) {
        assert_eq!(row["condition"], e.name);
        close(&row["hours"], e.hours);
        close(&row["demonstrate"], e.demonstration_hours());
    }

    let text = load("sonic");
    let core = vb::sonic(&vb::parse_sonic(&text).unwrap()).unwrap();
    let v = free("sonic", json!({"panel": text}));
    close(&rows(&v, "damage")[0]["damage"], core.damage_with_scatter);
    assert_eq!(rows(&v, "damage")[0]["pass"], core.pass().unwrap());
    let r = rows(&v, "conditions");
    assert_eq!(r.len(), core.conditions.len());
    close(&r[1]["stress_rms_mpa"], core.conditions[1].stress_rms_mpa);
    // A condition left out is INCOMPLETE, not a pass.
    let cut = text.split("[[condition]]\nname = \"high-speed").next();
    let v = free("sonic", json!({"panel": cut.unwrap()}));
    assert_eq!(rows(&v, "damage")[0]["pass"], "INCOMPLETE", "{v}");
    assert!(!rows(&v, "missing").is_empty());

    let text = load("divergence");
    let core = dv::divergence(&dv::parse(&text).unwrap()).unwrap();
    let v = free("divergence", json!({"wing": text}));
    close(&rows(&v, "divergence")[2]["value"], core.eas_mps.unwrap());
    assert_eq!(rows(&v, "result")[0]["pass"], core.pass);
}

#[test]
fn store_configurations_match_the_core() {
    use alder_core::milspec_stores as st;
    let (text, results) = (load("stores"), load("stores-results"));
    let input = st::parse(&text).unwrap();
    let e = st::enumerate(&input, st::DEFAULT_LIMIT).unwrap();
    let status = st::check(
        &e.configurations,
        &st::parse_results(&results).unwrap(),
        input.limit_speed_with_stores_eas_mps,
    )
    .unwrap();
    let v = free("stores", json!({"stores": text, "results": results}));
    assert_eq!(
        v["downloads"][0]["text"],
        st::listing_csv(&e.configurations, &status)
    );
    // More than the table holds: the checked configurations are kept in view.
    assert!(e.configurations.len() > 500);
    let r = rows(&v, "configurations");
    assert_eq!(r.len(), 500);
    let passes = status.iter().filter(|s| **s == st::Status::Pass).count();
    assert_eq!(r.iter().filter(|x| x["status"] == true).count(), passes);

    let v = free("stores", json!({"stores": text}));
    assert!(skipped(&v).contains("--results"), "{v}");

    let first = &e.configurations[0].id;
    let v = free(
        "stores",
        json!({"stores": text, "results": format!("{first},1,0.5")}),
    );
    assert_eq!(rows(&v, "configurations")[0]["status"], false, "{v}");
}

#[test]
fn wrong_inputs_of_the_newer_tools_name_the_box_to_fix() {
    let case = load("crack-case");
    let stores = load("stores");
    let seq = "flight,event,nz\n1,1,3";
    for (tool, body, field) in [
        ("translate", json!({}), "mil-class"),
        ("translate", json!({"mil-class": "VF"}), "dlc-dcl"),
        (
            "translate",
            json!({"mil-class": "VF", "dlc-dcl": "0.2"}),
            "dlc-x-m",
        ),
        (
            "translate",
            json!({"mil-class": "VF", "tvc-down-n": "5", "tvc-x-m": "1"}),
            "tvc-down-n",
        ),
        ("crack", json!({}), "case"),
        ("crack", json!({"case": case}), "spectrum"),
        (
            "crack",
            json!({"case": case, "sequence": seq}),
            "stress-per-g-mpa",
        ),
        (
            "crack",
            json!({"case": case, "spectrum": "min_mpa,max_mpa,cycles\n0,1,1", "ground-stress-mpa": "1"}),
            "ground-stress-mpa",
        ),
        (
            "crack",
            json!({"case": case, "spectrum": "a,b"}),
            "spectrum",
        ),
        (
            "crack",
            json!({"case": case, "sequence": seq, "stress-per-g-mpa": "1", "max-lifetimes": "0"}),
            "max-lifetimes",
        ),
        ("exposure", json!({"flight-hours": "1"}), "catapults"),
        (
            "exposure",
            json!({"flight-hours": "1", "catapults": "0", "condition": "cruise"}),
            "condition",
        ),
        (
            "exposure",
            json!({"flight-hours": "0", "catapults": "0"}),
            "flight-hours",
        ),
        ("sonic", json!({"panel": "x = 1"}), "panel"),
        ("divergence", json!({}), "wing"),
        ("stores", json!({"stores": stores, "max": "10"}), "max"),
        (
            "stores",
            json!({"stores": stores, "results": "nope,1,1"}),
            "results",
        ),
    ] {
        let v = run(tool, body.clone());
        assert_eq!(v["state"], "bad_input", "{tool} {body}: {v}");
        assert_eq!(v["field"], field, "{tool} {body}: {v}");
    }
}

#[test]
fn ground_and_gear_take_every_flag_of_the_command() {
    let v = run(
        "ground",
        json!({"jack-point": "tail = 4000\n\nnose pad=2500"}),
    );
    assert_eq!(v["state"], "ok", "{v}");
    let cases: Vec<&str> = rows(&v, "handling")
        .iter()
        .filter_map(|r| r["case"].as_str())
        .collect();
    assert!(cases.contains(&"jacking at tail"), "{cases:?}");
    assert!(cases.contains(&"jacking at nose pad"), "{cases:?}");
    for wrong in ["tail", "tail=-1", "=4000", "tail=heavy"] {
        let v = run("ground", json!({ "jack-point": wrong }));
        assert_eq!(v["state"], "bad_input", "{wrong}: {v}");
        assert_eq!(v["field"], "jack-point");
    }
    let v = run(
        "gear",
        json!({"primary-mission-kg": "1500", "hook-radius-m": "1.5"}),
    );
    assert_eq!(v["state"], "ok", "{v}");
}

/// "Add to report" sends a MIL form as the Analyses request of the same command, so every box
/// has to be a field there too, or its value would be dropped.
#[test]
fn every_box_of_a_mil_form_is_a_field_of_its_command() {
    let js = include_str!("../assets/screens/mil.js");
    let start = js.find("const TOOLS = {").unwrap();
    let end = start + js[start..].find("\n};").unwrap();
    let mut tools: Vec<(String, Vec<String>)> = Vec::new();
    for line in js[start..end].lines().skip(1) {
        if let Some((id, _)) = line
            .strip_prefix("  ")
            .filter(|l| !l.starts_with(' '))
            .and_then(|l| l.split_once(": {name:"))
        {
            tools.push((id.to_string(), Vec::new()));
        }
        for kind in ["num(\"", "pick(\"", "tick(\"", "file(\"", "lines(\""] {
            for part in line.split(kind).skip(1) {
                let key = part.split('"').next().unwrap().to_string();
                tools.last_mut().unwrap().1.push(key);
            }
        }
    }
    assert!(tools.len() >= 16, "{tools:?}");
    for (id, keys) in tools {
        let command = if id == "jssg" {
            id.clone()
        } else {
            format!("mil-{id}")
        };
        let analysis = alder_ui::analyses::tool(&command).unwrap_or_else(|| panic!("{command}"));
        for key in keys {
            // writes a file, which the report does not take
            if key == "sequence-csv" {
                continue;
            }
            assert!(
                analysis.fields.iter().any(|f| f.key == key),
                "{command}: {key}"
            );
        }
    }
}
