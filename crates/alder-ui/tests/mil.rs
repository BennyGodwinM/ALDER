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
    for tool in ["ground", "gear", "field"] {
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
