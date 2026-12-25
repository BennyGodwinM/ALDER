//! Detailed weight and balance: loadings, envelope limit cases, inertias and their use in the loads.

use alder_core::contract::{validate, Contract, Severity};
use alder_core::loading::{conditions, limit_cases, Source};
use alder_core::massprops::{self, Status};
use alder_core::{fuselage, vn, wing};

const EXAMPLE: &str = include_str!("../../../examples/light_twin_wb_far23.toml");
const PLAIN: &str = include_str!("../../../examples/light_twin_far23.toml");

fn contract(s: &str) -> Contract {
    Contract::from_toml_str(s).unwrap()
}

/// Two point masses and one variable item, small enough to work by hand.
fn hand() -> Contract {
    let mut c = contract(PLAIN);
    c.mass.conditions.clear();
    let items = r#"
        [[items]]
        name = "a"
        group = "structure"
        mass_kg = 100.0
        position_m = [0.0, 0.0, 0.0]
        [[items]]
        name = "b"
        group = "payload"
        mass_kg = 100.0
        position_m = [-1.0, 0.0, 0.0]
        variable = true
        [[items]]
        name = "c"
        group = "payload"
        mass_kg = 100.0
        position_m = [2.0, 0.0, 1.0]
        variable = true
        [envelope]
        min_mass_kg = 150.0
        max_mass_kg = 200.0
        forward = [{ mass_kg = 200.0, x_m = 0.0 }]
        aft = [{ mass_kg = 200.0, x_m = 0.5 }]
    "#;
    c.mass = toml::from_str(items).unwrap();
    c
}

#[test]
fn example_is_valid_and_its_loadings_are_inside_the_envelope() {
    let c = contract(EXAMPLE);
    assert!(validate(&c).iter().all(|i| i.severity != Severity::Error));
    let w = massprops::compute(&c).unwrap();
    let loadings: Vec<_> = w
        .rows
        .iter()
        .filter(|r| r.source == Source::Loading)
        .collect();
    assert_eq!(loadings.len(), 4);
    assert!(loadings.iter().all(|r| r.status == Status::Within));
    // derived_conditions = false leaves only loadings and limit cases.
    assert!(w.rows.iter().all(|r| r.source != Source::Derived));
}

#[test]
fn envelope_limit_cases_put_the_cg_on_the_limit_or_say_they_cannot() {
    let c = hand();
    // At 200 kg: a plus 100 kg of b and c. Limit x 0 is a plus half b and half c: (-50 + 100) / 200.
    // All b gives -0.5, all c gives +1.0, so both limits (0.0 and 0.5) are reachable.
    let cases = limit_cases(&c);
    let at200: Vec<_> = cases
        .iter()
        .filter(|k| (k.condition.mass_kg - 200.0).abs() < 1e-9)
        .collect();
    assert_eq!(at200.len(), 2);
    for (k, x) in at200.iter().zip([0.0, 0.5]) {
        assert!(k.reached);
        assert!((k.condition.cg_m[0] - x).abs() < 1e-9, "{:?}", k.condition);
        assert!(k.condition.items.iter().all(|i| i.1 <= 100.0 + 1e-9));
    }
    // A forward limit further forward than all of b is reported, not invented.
    let mut c = c;
    c.mass.envelope.as_mut().unwrap().forward[0].x_m = Some(-0.8);
    let k = &limit_cases(&c)[0];
    assert!(!k.reached);
    assert!((k.condition.cg_m[0] + 0.5).abs() < 1e-9);
}

#[test]
fn inertia_is_the_parallel_axis_sum() {
    let mut c = hand();
    c.mass.envelope = None;
    let full = &conditions(&c)[0];
    // Items at x 0, -1, 2 and z 0, 0, 1 with 100 kg each: CG (1/3, 0, 1/3).
    let [ixx, iyy, izz, ixz] = massprops::inertia(&c, full);
    let dx: [f64; 3] = [-1.0 / 3.0, -4.0 / 3.0, 5.0 / 3.0];
    let dz: [f64; 3] = [-1.0 / 3.0, -1.0 / 3.0, 2.0 / 3.0];
    let sum = |f: &dyn Fn(usize) -> f64| (0..3).map(|k| 100.0 * f(k)).sum::<f64>();
    assert!((ixx - sum(&|k| dz[k] * dz[k])).abs() < 1e-9);
    assert!((iyy - sum(&|k| dx[k] * dx[k] + dz[k] * dz[k])).abs() < 1e-9);
    assert!((izz - sum(&|k| dx[k] * dx[k])).abs() < 1e-9);
    assert!((ixz - sum(&|k| dx[k] * dz[k])).abs() < 1e-9);
}

#[test]
fn a_spread_item_has_the_inertia_of_its_spread() {
    let mut c = hand();
    c.mass.envelope = None;
    c.mass.items.truncate(1);
    // Uniform along 3 m, centred: m L^2 / 12 about the pitch and yaw axes, nothing about roll.
    c.mass.items[0].lengthwise = Some(alder_core::contract::Lengthwise {
        x_start_m: -1.5,
        x_end_m: 1.5,
    });
    let [ixx, iyy, izz, _] = massprops::inertia(&c, &conditions(&c)[0]);
    assert!(ixx.abs() < 1e-9);
    assert!((iyy - 100.0 * 9.0 / 12.0).abs() < 0.01, "{iyy}");
    assert!((izz - iyy).abs() < 1e-9);
    // Spread over a rectangular wing semi-span of 6 m on both sides: m (12 m)^2 / 12 in roll.
    let w = &mut c.surfaces[0];
    (w.taper, w.span_m, w.sweep_le_deg) = (1.0, 12.0, 0.0);
    c.mass.items[0].lengthwise = None;
    c.mass.items[0].spanwise = Some(alder_core::contract::Spanwise {
        surface: "wing".into(),
        eta_start: 0.0,
        eta_end: 1.0,
        pitch_radius_of_gyration_frac: None,
    });
    let [ixx, ..] = massprops::inertia(&c, &conditions(&c)[0]);
    assert!((ixx - 100.0 * 144.0 / 12.0).abs() < 0.1, "{ixx}");
}

#[test]
fn lengthwise_segments_keep_mass_and_centre_of_gravity() {
    let l = alder_core::contract::Lengthwise {
        x_start_m: 1.0,
        x_end_m: 7.0,
    };
    for xc in [3.0, 3.4, 4.0, 5.0] {
        let s = massprops::segments(&l, xc, 20);
        let m: f64 = s.iter().map(|p| p.0).sum();
        let x: f64 = s.iter().map(|p| p.0 * p.1).sum();
        assert!(
            (m - 1.0).abs() < 1e-12 && (x - xc).abs() < 1e-12,
            "{xc} {x}"
        );
        assert!(s.iter().all(|p| p.0 >= -1e-15));
    }
}

#[test]
fn a_partial_fuel_load_relieves_the_wing_by_its_share() {
    let mut c = contract(PLAIN);
    c.mass.loadings = vec![toml::from_str(
        r#"name = "half fuel"
           fill = [{ item = "fuel", fraction = 0.5 }, { item = "payload" }]"#,
    )
    .unwrap()];
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let cond = conditions(&c)
        .into_iter()
        .find(|k| k.name == "half fuel")
        .unwrap();
    assert!((cond.mass_kg - (2000.0 - 110.0)).abs() < 1e-9);
    let case = w.cases.iter().find(|k| k.condition == "half fuel").unwrap();
    let fuel = case
        .components
        .iter()
        .find(|k| k.name == "inertia: fuel")
        .unwrap();
    // Half of 220 kg, half of that on each wing, at n g.
    let expect = -0.5 * 110.0 * 9.80665 * case.n;
    assert!(
        (fuel.root.shear_n - expect).abs() < 1e-6 * expect.abs(),
        "{} {expect}",
        fuel.root.shear_n
    );
}

#[test]
fn lengthwise_items_smooth_the_fuselage_without_opening_the_free_body() {
    let c = contract(EXAMPLE);
    let v = vn::compute(&c).unwrap();
    assert_eq!(v.diagrams.len(), conditions(&c).len());
    let w = wing::compute(&c, &v).unwrap();
    let f = fuselage::compute(&c, &w, None).unwrap();
    assert!(!f.cases.is_empty());
    for k in &f.cases {
        assert!(
            k.components
                .iter()
                .filter(|c| c.name == "fuselage structure")
                .count()
                <= 1,
            "segments are reported as one component"
        );
    }
    // Emergency landing lists each cabin item once, at its full mass.
    assert!(f.crash_items.iter().all(|i| i.mass_kg >= 45.0));
}

#[test]
fn validation_names_the_bad_field() {
    let mut c = contract(EXAMPLE);
    c.mass.loadings[0].fill[0].item = "nobody".into();
    c.mass.items[1].position_m[0] = -1.0;
    let aft = c.mass.envelope.as_ref().unwrap().aft.clone();
    c.mass.envelope.as_mut().unwrap().forward = aft
        .into_iter()
        .map(|mut p| {
            p.pct_mac = Some(60.0);
            p
        })
        .collect();
    let issues = validate(&c);
    let has = |p: &str| {
        issues
            .iter()
            .any(|i| i.severity == Severity::Error && i.path.starts_with(p))
    };
    assert!(has("mass.loadings[0].fill[0].item"));
    assert!(has("mass.items[1].lengthwise"));
    assert!(has("mass.envelope"));
}

#[test]
fn contracts_without_the_new_fields_keep_their_conditions() {
    let c = contract(PLAIN);
    let names: Vec<_> = conditions(&c).into_iter().map(|k| k.name).collect();
    assert_eq!(
        names,
        [
            "full load",
            "no fuel",
            "no payload",
            "no fuel and no payload"
        ]
    );
}

#[test]
fn ground_loads_use_the_heaviest_condition_whatever_is_listed_first() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/light_twin_gear_far23.toml"
    );
    let text = std::fs::read_to_string(path).unwrap();
    let mut c = Contract::from_toml_str(&text).unwrap();
    let carried: Vec<_> = c
        .mass
        .items
        .iter()
        .filter(|i| i.variable)
        .map(|i| alder_core::contract::Fill {
            item: i.name.clone(),
            fraction: None,
            mass_kg: None,
        })
        .collect();
    c.mass.loadings = vec![
        alder_core::contract::Loading {
            name: "empty".into(),
            fill: vec![],
        },
        alder_core::contract::Loading {
            name: "everything".into(),
            fill: carried,
        },
    ];
    c.mass.derived_conditions = false;
    assert_eq!(conditions(&c)[0].name, "empty");
    let heaviest = conditions(&c)[1].mass_kg;
    let g = alder_core::ground::compute(&c, None).unwrap();
    assert!(
        (g.weight_n - heaviest * 9.80665).abs() < 1.0,
        "{}",
        g.weight_n
    );
}
