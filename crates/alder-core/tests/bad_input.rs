//! Input an engineer can give by accident must be refused with the field named, never turned into
//! a number.

use alder_core::contract::{validate, Contract, Severity};
use alder_core::{import, input, jssg, milspec_crack, milspec_fatigue, milspec_flutter};

const TWIN: &str = include_str!("../../../examples/light_twin_far23.toml");

fn errors(c: &Contract) -> Vec<String> {
    validate(c)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.path)
        .collect()
}

/// The example with one value replaced must report an error at `path`.
fn refused(from: &str, to: &str, path: &str) {
    assert!(TWIN.contains(from), "{from}");
    let c = Contract::from_toml_str(&TWIN.replacen(from, to, 1)).unwrap();
    let e = errors(&c);
    assert!(e.iter().any(|p| p == path), "{to}: {e:?}");
}

#[test]
fn the_example_is_accepted() {
    assert!(errors(&Contract::from_toml_str(TWIN).unwrap()).is_empty());
}

#[test]
fn non_finite_and_huge_numbers_are_refused_wherever_they_are() {
    refused(
        "dihedral_deg = 3.0",
        "dihedral_deg = nan",
        "surfaces[0].dihedral_deg",
    );
    refused("va_eas_ms = 69.0", "va_eas_ms = nan", "speeds.va_eas_ms");
    refused(
        "power_w = 190000.0",
        "power_w = inf",
        "propulsion[0].power_w",
    );
    refused(
        "position_m = [0.8, 0.0, 0.0]",
        "position_m = [0.8, 1e30, 0.0]",
        "mass.items[0].position_m[1]",
    );
}

#[test]
fn wrong_signs_and_unit_scales_are_refused() {
    // a negative value here made NaN in the V-n table and a panic in `alder loads`
    refused("cl_max_neg = 1.0", "cl_max_neg = -1.0", "aero.cl_max_neg");
    refused("cl_max_neg = 1.0", "cl_max_neg = 0.0", "aero.cl_max_neg");
    refused("span_m = 12.0", "span_m = 12000.0", "surfaces[0].span_m");
    refused("area_m2 = 17.0", "area_m2 = 1e-30", "surfaces[0].area_m2");
    refused(
        "thickness_ratio = 0.12",
        "thickness_ratio = 12.0",
        "surfaces[0].thickness_ratio",
    );
    // millimetres
    refused(
        "position_m = [-0.8, -2.2, 0.0]",
        "position_m = [-800.0, -2200.0, 0.0]",
        "mass.items[2].position_m[1]",
    );
    refused("mtow_kg = 2000.0", "mtow_kg = 2e9", "aircraft.mtow_kg");
}

#[test]
fn input_files_are_checked_before_they_are_read() {
    let e = input::check_toml("[a]\nb = [1.0, nan]\n").unwrap_err();
    assert!(e.starts_with("a.b[1]: "), "{e}");
    assert_eq!(input::text(b"\xef\xbb\xbfa = 1").unwrap(), "a = 1");
    let e = input::text(b"a = 1\nname = \"Ex\xe9\"").unwrap_err();
    assert!(e.contains("not UTF-8") && e.contains("line 2"), "{e}");
    let e = jssg::parse("[weights]\noperating_kg = -1.0\n").unwrap_err();
    assert!(e.contains("weights.operating_kg"), "{e}");
}

#[test]
fn csv_inputs_refuse_values_that_were_ignored_or_passed() {
    assert!(milspec_flutter::parse_points("a, 0, 0.8, inf\n").is_err());
    assert!(milspec_flutter::parse_points("a, 0, 0.8, -300\n").is_err());
    assert!(milspec_fatigue::parse_exceedance("3.0, nan\n", "e.csv").is_err());
    assert!(milspec_fatigue::parse_exceedance("3.0, oops, 100\n", "e.csv").is_err());
    let case = include_str!("../../../examples/mil/crack_case_SYNTHETIC.toml");
    let line = case.lines().find(|l| l.starts_with("m = ")).unwrap();
    assert!(milspec_crack::parse_case(&case.replace(line, "m = 100.0")).is_err());
}

#[test]
fn a_mass_list_loses_no_row_silently() {
    let head = "name,group,mass_kg,x_m,y_m,z_m\n";
    for (rows, want) in [
        ("a,structure,-5,0,0,0\n", "negative"),
        ("a,structure,1e30,0,0,0\n", "not a number"),
        (
            "\"a,structure,5,0,0,0\nb,structure,5,0,0,0\n",
            "never closed",
        ),
        ("a,structure,5,0,0,0,7\n", "no header"),
    ] {
        let e = import::mass::parse(&format!("{head}{rows}")).unwrap_err();
        assert!(e.contains(want), "{rows}: {e}");
    }
    let e = import::mass::parse("name,group,mass_kg,x_m,y_m,z_m,x_m\n").unwrap_err();
    assert!(e.contains("given twice"), "{e}");
}

#[test]
fn a_lift_slope_per_degree_is_warned_about() {
    // per degree in the per-radian field made the gust load factors about 1, with no warning
    let warned = |slope: &str| {
        let text = TWIN.replacen("cl_alpha_per_rad = 5.0", slope, 1);
        validate(&Contract::from_toml_str(&text).unwrap())
            .iter()
            .any(|i| i.path == "aero.cl_alpha_per_rad" && i.severity == Severity::Warning)
    };
    assert!(warned("cl_alpha_per_rad = 0.087"));
    assert!(warned("cl_alpha_per_rad = 57.0"));
    assert!(!warned("cl_alpha_per_rad = 5.0"));
    assert!(!warned("cl_alpha_per_rad = 1.6"));
}

/// A mass item of 0 kg is accepted (a placeholder). Spread along the wing it made 0/0 in the
/// torsion, and `alder fuselage` and `alder residual` printed NaN.
#[test]
fn a_wing_item_of_zero_mass_leaves_every_load_finite() {
    let item = "mass_kg = 240.0";
    assert!(TWIN.contains(item));
    let c = Contract::from_toml_str(&TWIN.replacen(item, "mass_kg = 0.0", 1)).unwrap();
    assert!(errors(&c).is_empty());
    let vn = alder_core::vn::compute(&c).unwrap();
    let wing = alder_core::wing::compute(&c, &vn).unwrap();
    for case in &wing.cases {
        for r in case.stations.iter().chain([&case.root, &case.root_left]) {
            assert!(
                [r.shear_n, r.mx_nm, r.my_nm, r.torsion_nm, r.bending_nm]
                    .iter()
                    .all(|v| v.is_finite()),
                "{}",
                case.label
            );
        }
    }
}
