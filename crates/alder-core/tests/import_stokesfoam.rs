use alder_core::contract::{validate, Severity};
use alder_core::import::stokesfoam::{self, Export};
use alder_core::import::{self, read_table};

fn read(p: &str) -> String {
    std::fs::read_to_string(format!("{}/../../examples/{p}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
fn base() -> toml::Table {
    read_table(&read("avides/light_twin_far23.contract.toml"), false).unwrap()
}
fn wing() -> Export {
    Export::from_toml_str(&read("stokesfoam/wing_body_cruise.toml")).unwrap()
}

#[test]
fn sectional_loads_are_normalised_by_q_and_cref() {
    let d = stokesfoam::import(&wing(), &base()).unwrap();
    let c = import::into_contract(&d.table).unwrap();
    assert!(
        !validate(&c).iter().any(|i| i.severity == Severity::Error),
        "{:?}",
        validate(&c)
    );
    let s = &c.aero.unwrap().sectional[0];
    let q = 0.5 * 0.9 * 90.0 * 90.0;
    assert!((s.cl_c_over_cref[0] - 1500.0 / (q * 1.5)).abs() < 1e-12);
    assert_eq!(s.eta, vec![0.0, 0.5, 1.0]);
    assert_eq!(s.at_cl, 0.32);
    assert!(s.source.contains("wing-body cruise"));
    // Provenance added, computed because the case converged.
    let p = c.provenance.last().unwrap();
    assert_eq!(p.covers, "aero.sectional");
}

#[test]
fn inconsistent_export_raises_notes_not_silence() {
    let d = stokesfoam::import(&wing(), &base()).unwrap();
    // The synthetic example's integral and CL do not agree with its own distribution.
    assert!(d.notes.iter().any(|n| n.contains("apart")), "{:?}", d.notes);
    assert!(
        d.notes
            .iter()
            .any(|n| n.contains("CL from the coefficient file")),
        "{:?}",
        d.notes
    );
}

#[test]
fn unconverged_case_is_marked_estimated() {
    let t =
        read("stokesfoam/wing_body_cruise.toml").replace("converged = true", "converged = false");
    let d = stokesfoam::import(&Export::from_toml_str(&t).unwrap(), &base()).unwrap();
    let c = import::into_contract(&d.table).unwrap();
    assert_eq!(
        format!("{:?}", c.provenance.last().unwrap().basis),
        "Estimated"
    );
    assert!(d.notes.iter().any(|n| n.contains("NOT converged")));
}

#[test]
fn coefficients_only_export_is_refused_with_the_reason() {
    let ex = Export::from_toml_str(&read("stokesfoam/coefficients_only.toml")).unwrap();
    let e = stokesfoam::import(&ex, &base()).unwrap_err().to_string();
    assert!(e.contains("sectional_loads"), "{e}");
}

#[test]
fn unknown_surface_missing_aero_and_bad_frame_are_errors() {
    let t = read("stokesfoam/wing_body_cruise.toml");
    let e = stokesfoam::import(
        &Export::from_toml_str(&t.replace("surface = \"wing\"", "surface = \"canard\"")).unwrap(),
        &base(),
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("canard") && e.contains("wing"), "{e}");
    let mut b = base();
    b.remove("aero");
    assert!(stokesfoam::import(&wing(), &b)
        .unwrap_err()
        .to_string()
        .contains("[aero]"));
    let z = t.replace("lift_dir = [0.0, 0.0, 1.0]", "lift_dir = [0.0, 0.0, 0.0]");
    assert!(
        stokesfoam::import(&Export::from_toml_str(&z).unwrap(), &base())
            .unwrap_err()
            .to_string()
            .contains("lift_dir")
    );
    let v = t.replace("schema_version = \"0.1\"", "schema_version = \"2.0\"");
    assert!(stokesfoam::import(&Export::from_toml_str(&v).unwrap(), &base()).is_err());
    let u = t.replace("[case]", "[case]\nunexpected = 1");
    assert!(Export::from_toml_str(&u).is_err());
}

#[test]
fn reimport_replaces_the_same_surface() {
    let once = stokesfoam::import(&wing(), &base()).unwrap().table;
    let twice = stokesfoam::import(&wing(), &once).unwrap().table;
    assert_eq!(twice["aero"]["sectional"].as_array().unwrap().len(), 1);
}

#[test]
fn vendored_schema_matches_importer_version() {
    let s: serde_json::Value =
        serde_json::from_str(include_str!("../schemas/stokesfoam-to-alder.schema.json")).unwrap();
    assert_eq!(
        s["x-schema-version"].as_str(),
        Some(stokesfoam::EXCHANGE_VERSION)
    );
}
