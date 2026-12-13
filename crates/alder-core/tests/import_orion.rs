//! ORION importer: both producer names are accepted, others are not, and the vendored exchange
//! schema matches the importer's version.
use alder_core::import::orion::{self, Export};
use alder_core::import::read_table;

fn read(p: &str) -> String {
    std::fs::read_to_string(format!("{}/../../examples/{p}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn base() -> toml::Table {
    read_table(&read("avides/light_twin_far23.contract.toml"), false).unwrap()
}

#[test]
fn golden_orion_export_imports() {
    let ex = Export::from_toml_str(&read("orion/wing_body_cruise.toml")).unwrap();
    assert_eq!(ex.producer.tool, "ORION");
    assert!(orion::import(&ex, &base()).is_ok());
}

#[test]
fn golden_export_from_before_the_rename_still_imports() {
    let ex = Export::from_toml_str(&read("stokesfoam/wing_body_cruise.toml")).unwrap();
    assert_eq!(ex.producer.tool, orion::LEGACY_TOOL);
    assert!(orion::import(&ex, &base()).is_ok());
}

#[test]
fn old_and_new_names_give_the_same_loads() {
    let new = Export::from_toml_str(&read("orion/wing_body_cruise.toml")).unwrap();
    let old = Export::from_toml_str(&read("stokesfoam/wing_body_cruise.toml")).unwrap();
    let a = orion::import(&new, &base()).unwrap().table["aero"]["sectional"].clone();
    let b = orion::import(&old, &base()).unwrap().table["aero"]["sectional"].clone();
    assert_eq!(a, b);
}

#[test]
fn another_tool_name_is_refused_naming_both_accepted_names() {
    let text = read("orion/wing_body_cruise.toml").replace("tool = \"ORION\"", "tool = \"Other\"");
    let ex = Export::from_toml_str(&text).unwrap();
    let e = orion::import(&ex, &base()).unwrap_err().to_string();
    assert!(e.contains("ORION") && e.contains("StokesFOAM"), "{e}");
}

#[test]
fn vendored_orion_schema_matches_importer_version() {
    let s: serde_json::Value =
        serde_json::from_str(include_str!("../schemas/orion-to-alder.schema.json")).unwrap();
    assert_eq!(
        s["x-schema-version"].as_str(),
        Some(orion::EXCHANGE_VERSION)
    );
}
