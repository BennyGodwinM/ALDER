use alder_core::contract::{validate, Severity};
use alder_core::import::avides::{self, Export, Options};
use alder_core::import::{self, find_gaps};

const EX: &str = "../../examples/avides/";
fn read(f: &str) -> String {
    std::fs::read_to_string(format!("{}/{EX}{f}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn native(proj: &str, sol: &str, vn: Option<&str>) -> Export {
    let p = read(proj);
    let v = vn.map(read);
    avides::from_native(
        &p,
        &alder_core::manifest::sha256_hex(p.as_bytes()),
        &read(sol),
        v.as_deref(),
        None,
        Some("0.2.4"),
    )
    .unwrap()
}
fn gap_paths(d: &import::Draft) -> Vec<&str> {
    d.gaps.iter().map(|g| g.path.as_str()).collect()
}

#[test]
fn native_light_twin_maps_sizing_in_si() {
    let ex = native(
        "light_twin_far23.project.toml",
        "light_twin_far23.solution.json",
        Some("light_twin_far23.vn.json"),
    );
    assert!((ex.sizing.mtow_kg - 1671.2028).abs() < 1e-3);
    assert!((ex.sizing.wing_area_m2 - 23.8733).abs() < 1e-3);
    assert_eq!(ex.sizing.propulsion_kind.as_deref(), Some("propeller"));
    assert!(ex.sizing.installed_power_w.is_some() && ex.sizing.installed_thrust_n.is_none());
    let l = ex.loads.unwrap();
    assert!((l.vs1_eas_ms.unwrap() - 28.294).abs() < 1e-2);
    assert_eq!(l.vc_eas_ms, Some(69.45));
}

#[test]
fn draft_without_supplement_lists_gaps_and_invents_nothing() {
    let ex = native(
        "light_twin_far23.project.toml",
        "light_twin_far23.solution.json",
        Some("light_twin_far23.vn.json"),
    );
    let d = avides::import(&ex, &Options::default()).unwrap();
    let g = gap_paths(&d);
    for want in [
        "speeds.design_altitude_m",
        "aero.cl_alpha_per_rad",
        "surfaces[wing].span_m",
        "surfaces[wing].root_le_m",
        "mass.items[fuel].position_m",
    ] {
        assert!(g.contains(&want), "missing gap {want}: {g:?}");
    }
    assert!(
        import::into_contract(&d.table).is_err(),
        "a draft with gaps must not parse as a contract"
    );
    assert!(
        !d.table.contains_key("propulsion"),
        "engines are not invented"
    );
}

#[test]
fn supplement_completes_and_matches_golden() {
    let ex = native(
        "light_twin_far23.project.toml",
        "light_twin_far23.solution.json",
        Some("light_twin_far23.vn.json"),
    );
    let mut d = avides::import(&ex, &Options::default()).unwrap();
    let sup = read("light_twin_far23.supplement.toml");
    import::apply_supplement(
        &mut d,
        &sup,
        false,
        "light_twin_far23.supplement.toml",
        sup.as_bytes(),
    )
    .unwrap();
    assert!(d.gaps.is_empty(), "{:?}", d.gaps);
    let c = import::into_contract(&d.table).unwrap();
    assert!(
        !validate(&c).iter().any(|i| i.severity == Severity::Error),
        "{:?}",
        validate(&c)
    );
    // Golden: the committed file is the CLI output (header comment + canonical TOML).
    let golden = read("light_twin_far23.contract.toml");
    assert!(
        golden.ends_with(&c.to_toml_string()),
        "golden contract is stale; regenerate with `alder import avides`"
    );
    // Supplement values replace by name; AVIDES values are untouched.
    assert_eq!(c.surfaces.len(), 3);
    assert_eq!(c.surfaces[0].span_m, 13.65);
    assert!((c.aircraft.mtow_kg - 1671.2028).abs() < 1e-3);
}

#[test]
fn component_weights_convert_lb_to_kg_and_flag_credits() {
    let ex = native(
        "component_weights_gaa.project.toml",
        "component_weights_gaa.solution.json",
        None,
    );
    let wing = ex
        .component_weights
        .iter()
        .find(|c| c.name == "Wing")
        .unwrap();
    assert!((wing.mass_kg - 486.9054935659896 * 0.45359237).abs() < 1e-9);
    let d = avides::import(&ex, &Options::default()).unwrap();
    assert!(d
        .notes
        .iter()
        .any(|n| n.contains("Nose landing gear") && n.contains("credit")));
    // No lumped empty item when a buildup exists; fuel and payload still added.
    let items = d.table["mass"]["items"].as_array().unwrap();
    assert!(!items
        .iter()
        .any(|i| i["name"].as_str() == Some("empty mass (lumped)")));
    assert!(items.iter().any(|i| i["group"].as_str() == Some("payload")));
}

#[test]
fn exchange_example_imports_with_declared_and_found_gaps() {
    let ex = Export::from_toml_str(&read("exchange_light_twin_export.toml")).unwrap();
    let d = avides::import(&ex, &Options::default()).unwrap();
    let g = gap_paths(&d);
    assert!(g.contains(&"speeds.vb_eas_ms"), "{g:?}");
    assert!(g.contains(&"speeds.vs1_eas_ms"), "{g:?}");
    assert_eq!(d.table["aircraft"]["category"].as_str(), Some("ga_normal"));
    // Provenance of the export is carried and the importer adds its own estimated choice.
    let p = d.table["provenance"].as_array().unwrap();
    assert!(p
        .iter()
        .any(|e| e["tool"].as_str() == Some("alder import avides")));
}

#[test]
fn bad_inputs_are_rejected_with_a_next_step() {
    let good = read("exchange_light_twin_export.toml");
    let e =
        Export::from_toml_str(&good.replace("unit_system = \"SI\"", "unit_system = \"imperial\""))
            .unwrap();
    assert!(avides::import(&e, &Options::default())
        .unwrap_err()
        .to_string()
        .contains("SI"));
    let e = Export::from_toml_str(
        &good.replace("schema_version = \"0.1\"", "schema_version = \"1.0\""),
    )
    .unwrap();
    assert!(avides::import(&e, &Options::default())
        .unwrap_err()
        .to_string()
        .contains("schema_version"));
    assert!(Export::from_toml_str(
        &good.replace("mtow_kg = 2000.0", "mtow_kg = 2000.0\nmtow_lb = 1")
    )
    .is_err());
    let e = Export::from_toml_str(&good).unwrap();
    let o = Options {
        cert_basis: Some("far23".into()),
        cert_amendment: None,
    };
    assert!(avides::import(&e, &o)
        .unwrap_err()
        .to_string()
        .contains("cert-amendment"));
    // Native project without [loads] and no override: category is unknown.
    let p = read("light_twin_far23.project.toml").replace("[loads]", "[not_loads]");
    let r = avides::from_native(
        &p,
        "x",
        &read("light_twin_far23.solution.json"),
        None,
        None,
        None,
    );
    assert!(r.unwrap_err().to_string().contains("category"));
}

#[test]
fn category_mapping_is_total_and_bombers_are_flagged() {
    for c in [
        "ga_normal",
        "ga_utility",
        "ga_aerobatic",
        "transport",
        "fighter",
    ] {
        assert_eq!(avides::map_category(c).unwrap().1, None);
    }
    assert_eq!(avides::map_category("strategic_bomber").unwrap().0, "other");
    assert!(avides::map_category("blimp").is_err());
}

#[test]
fn merge_replaces_by_name_and_appends_new() {
    let mut a: toml::Table =
        toml::from_str("[[surfaces]]\nname='wing'\narea_m2=1.0\n[[surfaces]]\nname='x'\n").unwrap();
    let b: toml::Table =
        toml::from_str("[[surfaces]]\nname='wing'\narea_m2=2.0\n[[surfaces]]\nname='y'\n").unwrap();
    import::merge(&mut a, &b);
    let s = a["surfaces"].as_array().unwrap();
    assert_eq!(s.len(), 3);
    assert_eq!(s[0]["area_m2"].as_float(), Some(2.0));
}

#[test]
fn complete_contract_has_no_gaps() {
    let t: toml::Table = toml::from_str(
        &std::fs::read_to_string(format!(
            "{}/../../examples/light_twin_far23.toml",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    )
    .unwrap();
    assert!(find_gaps(&t).is_empty(), "{:?}", find_gaps(&t));
}

#[test]
fn vendored_schema_matches_importer_version() {
    let s: serde_json::Value =
        serde_json::from_str(include_str!("../schemas/avides-to-alder.schema.json")).unwrap();
    assert_eq!(
        s["x-schema-version"].as_str(),
        Some(avides::EXCHANGE_VERSION)
    );
}
