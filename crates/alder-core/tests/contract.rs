use alder_core::contract::{validate, Contract, Severity};
use alder_core::manifest::{sha256_hex, RunManifest};

const EXAMPLE: &str = include_str!("../../../examples/light_twin_far23.toml");

fn paths(c: &Contract, sev: Severity) -> Vec<String> {
    validate(c)
        .into_iter()
        .filter(|i| i.severity == sev)
        .map(|i| i.path)
        .collect()
}

#[test]
fn example_is_valid_with_only_the_estimated_warning() {
    let c = Contract::from_toml_str(EXAMPLE).unwrap();
    assert!(paths(&c, Severity::Error).is_empty(), "{:?}", validate(&c));
    assert!(paths(&c, Severity::Warning).contains(&"provenance[0]".to_string()));
}

#[test]
fn round_trips_through_toml_and_json() {
    let c = Contract::from_toml_str(EXAMPLE).unwrap();
    assert_eq!(c, Contract::from_toml_str(&c.to_toml_string()).unwrap());
    assert_eq!(c, Contract::from_json_str(&c.to_json_string()).unwrap());
}

#[test]
fn unknown_field_is_rejected_by_name() {
    let bad = EXAMPLE.replace("mtow_kg = 2000.0", "mtow_kg = 2000.0\nmtow_lb = 4409");
    let e = Contract::from_toml_str(&bad).unwrap_err().to_string();
    assert!(e.contains("mtow_lb"), "{e}");
}

#[test]
fn knots_instead_of_ms_is_flagged() {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    c.speeds.vd_eas_ms = 600.0;
    assert!(paths(&c, Severity::Warning).contains(&"speeds".to_string()));
}

#[test]
fn bad_inputs_are_errors_with_paths() {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    c.aircraft.mtow_kg = f64::NAN;
    c.surfaces[0].taper = 0.0;
    c.speeds.vc_eas_ms = 10.0;
    c.aircraft.cert_amendment = None;
    c.schema_version = "1.0".into();
    let e = paths(&c, Severity::Error);
    for p in [
        "aircraft.mtow_kg",
        "surfaces[0].taper",
        "speeds.vc_eas_ms",
        "aircraft.cert_amendment",
        "schema_version",
    ] {
        assert!(e.contains(&p.to_string()), "missing {p} in {e:?}");
    }
}

#[test]
fn every_issue_has_an_action() {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    c.mass.items.clear();
    c.surfaces.clear();
    assert!(validate(&c)
        .iter()
        .all(|i| !i.action.is_empty() && !i.message.is_empty()));
}

#[test]
fn sha256_known_answer() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn manifest_hashes_the_input_bytes() {
    let m = RunManifest::new(EXAMPLE.as_bytes(), "0.2");
    assert_eq!(m.inputs_sha256, sha256_hex(EXAMPLE.as_bytes()));
    assert!(m.to_json_string().contains("alder_version"));
}

#[test]
fn omitted_frame_defaults_to_the_fixed_axes() {
    let no_frame: String = EXAMPLE.split("[frame]").next().unwrap().to_string()
        + &EXAMPLE[EXAMPLE.find("[[surfaces]]").unwrap()..];
    let c = Contract::from_toml_str(&no_frame).unwrap();
    assert_eq!(c.frame.axes, "x_aft_y_right_z_up");
    assert!(paths(&c, Severity::Error).is_empty(), "{:?}", validate(&c));
}

#[test]
fn template_parses_and_has_no_errors() {
    let c = Contract::from_toml_str(alder_core::contract::TEMPLATE).unwrap();
    assert!(paths(&c, Severity::Error).is_empty(), "{:?}", validate(&c));
}

#[test]
fn schema_names_the_top_level_fields_and_example_matches_required() {
    let schema: serde_json::Value = serde_json::from_str(&Contract::json_schema_string()).unwrap();
    let props = schema["properties"].as_object().unwrap();
    for k in ["schema_version", "aircraft", "speeds", "mass"] {
        assert!(props.contains_key(k), "{k}");
    }
    let required: Vec<&str> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let example: toml::Table = toml::from_str(EXAMPLE).unwrap();
    for r in required {
        assert!(example.contains_key(r), "example lacks required {r}");
    }
}
