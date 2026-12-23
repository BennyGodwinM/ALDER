use alder_core::contract::Contract;
use alder_core::flaps::compute;

fn with_flaps() -> Contract {
    let s = include_str!("../../../examples/light_twin_far23.toml")
        .replace("va_eas_ms = 69.0", "va_eas_ms = 69.0\nvf_eas_ms = 60.0")
        .replace("cl_max_neg = 1.0", "cl_max_neg = 1.0\ncl_max_landing = 2.2");
    Contract::from_toml_str(&s).unwrap()
}

#[test]
fn flap_points_follow_23_345() {
    let r = compute(&with_flaps()).unwrap();
    let d = &r.diagrams[0];
    // VSF = sqrt(2 (W/S) / (rho0 CLmax_landing)), W/S = 2000 g / 17.
    let vsf = (2.0 * 2000.0 * 9.80665 / 17.0 / (1.225 * 2.2_f64)).sqrt();
    assert!((d.vsf_eas_ms - vsf).abs() < 1e-9);
    let fa = d.points.iter().find(|p| p.label == "FA").unwrap();
    assert!((fa.v_eas_ms - vsf * 2.0_f64.sqrt()).abs() < 1e-9 && fa.n == 2.0);
    // Gust is symmetric about 1 g.
    let up = d.points.iter().find(|p| p.label == "FG+").unwrap().n;
    let dn = d.points.iter().find(|p| p.label == "FG-").unwrap().n;
    assert!((up + dn - 2.0).abs() < 1e-12 && up > 1.0);
    // VF minimum is the larger of 1.4 VS and 1.8 VSF.
    let vs = d.vs_eas_ms;
    assert!(r.vf_min_eas_ms >= (1.4 * vs).max(1.8 * vsf) - 1e-9);
}

#[test]
fn vf_below_minimum_is_an_error() {
    let mut c = with_flaps();
    c.speeds.vf_eas_ms = Some(40.0);
    let r = compute(&c).unwrap();
    assert!(r.issues.iter().any(
        |i| i.path == "speeds.vf_eas_ms" && i.severity == alder_core::contract::Severity::Error
    ));
}

#[test]
fn missing_inputs_are_refused_with_an_action() {
    let c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    let e = compute(&c).unwrap_err();
    assert!(e
        .iter()
        .any(|i| i.path == "speeds.vf_eas_ms" && !i.action.is_empty()));
}

#[test]
fn part_25_flaps_give_2g_gust_points_and_the_1_5g_case() {
    let c = alder_core::contract::Contract::from_toml_str(include_str!(
        "../../../examples/transport_far25.toml"
    ))
    .unwrap();
    let r = alder_core::flaps::compute(&c).unwrap();
    let d = &r.diagrams[0];
    let ff = d.points.iter().find(|p| p.label == "FF").unwrap();
    assert!((ff.n - 2.0).abs() < 1e-12 && ff.clause.starts_with("25.345"));
    let f15 = d.points.iter().find(|p| p.label == "F1.5").unwrap();
    assert!((f15.n - 1.5).abs() < 1e-12 && (f15.v_eas_ms - ff.v_eas_ms).abs() < 1e-12);
    let gp = d.points.iter().find(|p| p.label == "FG+").unwrap();
    let gm = d.points.iter().find(|p| p.label == "FG-").unwrap();
    assert!((gp.n + gm.n - 2.0).abs() < 1e-9);
}

#[test]
fn part25_vf_minimum_25_335e() {
    use alder_core::contract::Severity;
    let s = include_str!("../../../examples/transport_far25.toml")
        .replace("cl_max_neg = 0.9", "cl_max_neg = 0.9\ncl_max_takeoff = 1.9");
    let mut c = Contract::from_toml_str(&s).unwrap();
    c.aircraft.max_landing_mass_kg = None;
    c.speeds.vf_eas_ms = Some(40.0);
    let r = compute(&c).unwrap();
    assert!(r.issues.iter().any(|i| i.path == "speeds.vf_eas_ms"
        && i.severity == Severity::Error
        && i.message.contains("25.335(e)(3)(i)")));
    assert!(r.issues.iter().any(|i| i.path == "speeds.vf_eas_ms"
        && i.severity == Severity::Warning
        && i.message.contains("25.335(e)(3)(iii)")));
    c.speeds.vf_eas_ms = Some(300.0);
    let r = compute(&c).unwrap();
    assert!(!r.issues.iter().any(|i| i.path == "speeds.vf_eas_ms"));
}

#[test]
fn slipstream_23_345d_follows_momentum_theory() {
    let s = include_str!("../../../examples/light_twin_far23.toml")
        .replace(
            "power_w = 190000.0",
            "power_w = 190000.0\nprop_diameter_m = 1.9",
        )
        .replace("va_eas_ms = 69.0", "va_eas_ms = 69.0\nvf_eas_ms = 60.0")
        .replace("cl_max_neg = 1.0", "cl_max_neg = 1.0\ncl_max_landing = 2.2");
    let r = compute(&Contract::from_toml_str(&s).unwrap()).unwrap();
    assert_eq!(r.slipstream.len(), 4); // two engines x two cases
    let p = r
        .slipstream
        .iter()
        .find(|p| p.clause == "23.345(d)(2)")
        .unwrap();
    let rho = alder_core::atmosphere::RHO0;
    let area = std::f64::consts::PI * 1.9 * 1.9 / 4.0;
    let t = 0.8 * 190_000.0 / 60.0;
    let vs = (60.0_f64 * 60.0 + 2.0 * t / (rho * area)).sqrt();
    assert!((p.thrust_n - t).abs() < 1e-6, "T {} {}", p.thrust_n, t);
    assert!((p.v_slip_ms - vs).abs() < 1e-6, "V {} {}", p.v_slip_ms, vs);
    let g = r
        .slipstream
        .iter()
        .find(|p| p.clause == "23.345(d)(1)")
        .unwrap();
    assert!(
        (g.v_flight_ms - (60.0 + 25.0 * 0.3048)).abs() < 1e-9
            && (g.power_w - 0.75 * 190_000.0).abs() < 1e-6
    );
    // Without propeller diameters there is a warning and no points.
    let r0 = compute(&with_flaps()).unwrap();
    assert!(r0.slipstream.is_empty() && r0.issues.iter().any(|i| i.path == "propulsion"));
}

#[test]
fn local_flap_force_needs_area_and_cn() {
    let s = include_str!("../../../examples/light_twin_far23.toml")
        .replace(
            "power_w = 190000.0",
            "power_w = 190000.0\nprop_diameter_m = 1.9\nflap_area_in_slipstream_m2 = 0.9",
        )
        .replace("va_eas_ms = 69.0", "va_eas_ms = 69.0\nvf_eas_ms = 60.0")
        .replace(
            "cl_max_neg = 1.0",
            "cl_max_neg = 1.0\ncl_max_landing = 2.2\ncn_flap = 1.1",
        );
    let r = compute(&Contract::from_toml_str(&s).unwrap()).unwrap();
    let p = &r.slipstream[0];
    assert!((p.flap_force_n.unwrap() - p.q_slip_pa * 0.9 * 1.1).abs() < 1e-6);
}

/// Part 25 example with an extra declared condition at a given mass (cg copied from the heaviest one).
fn far25_with_landing(mass_kg: f64, vf: f64) -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    c.speeds.vf_eas_ms = Some(vf);
    // The weight comes from the condition: aircraft.max_landing_mass_kg would take precedence.
    c.aircraft.max_landing_mass_kg = None;
    c.mass
        .conditions
        .push(alder_core::contract::LoadingCondition {
            name: "Maximum landing".into(),
            mass_kg,
            cg_m: [0.0, 0.0, 0.0],
            inertia_kgm2: None,
        });
    c
}

#[test]
fn part25_vf_uses_the_landing_weight_when_the_contract_has_one() {
    use alder_core::contract::Severity;
    // Hand check: S = 55 m2, CLmax landing 2.4, rho0 = 1.225. At 16000 kg W/S = 16000 g / 55 = 2853.3 Pa,
    // VS0 = sqrt(2 * 2853.3 / (1.225 * 2.4)) = 44.06 m/s, 1.8 VS0 = 79.3 m/s.
    // At the 20000 kg heaviest condition 1.8 VS0 = 88.7 m/s.
    let hit = |r: &alder_core::flaps::FlapResult, sev: Severity| {
        r.issues
            .iter()
            .any(|i| i.path == "speeds.vf_eas_ms" && i.severity == sev)
    };
    // VF 85 m/s: passes at landing weight (79.3), would fail at the heaviest condition (88.7).
    let r = compute(&far25_with_landing(16000.0, 85.0)).unwrap();
    assert!(!hit(&r, Severity::Error) && !hit(&r, Severity::Warning));
    // VF 75 m/s: below 79.3, an error that names the landing weight and the clause, 1.8 VS0 = 79.3.
    let r = compute(&far25_with_landing(16000.0, 75.0)).unwrap();
    let e = r
        .issues
        .iter()
        .find(|i| i.path == "speeds.vf_eas_ms" && i.severity == Severity::Error)
        .expect("error");
    assert!(e.message.contains("25.335(e)(3)(iii)") && e.message.contains("16000 kg"));
    assert!(e.message.contains("79.3"), "{}", e.message);
    // The same 85 m/s without any landing weight is only a warning (heaviest condition, 88.7).
    let mut c = far25_with_landing(16000.0, 85.0);
    c.mass.conditions.pop();
    let r = compute(&c).unwrap();
    assert!(hit(&r, Severity::Warning) && !hit(&r, Severity::Error));
    let w = r
        .issues
        .iter()
        .find(|i| i.path == "speeds.vf_eas_ms")
        .unwrap();
    assert!(w.message.contains("88.7") && w.action.contains("landing"));
}

#[test]
fn part25_flaps_list_the_unchecked_parts_of_25_335e() {
    let c = far25_with_landing(16000.0, 95.0);
    let r = compute(&c).unwrap();
    assert!(r.issues.iter().any(|i| i.path == "flaps"
        && i.message.contains("(e)(1)")
        && i.message.contains("(e)(2)")));
}

/// Replace the derived conditions by two loadings, without and with the variable items, light first.
fn light_loading_first(c: &mut Contract) {
    let all = c
        .mass
        .items
        .iter()
        .filter(|i| i.variable)
        .map(|i| alder_core::contract::Fill {
            item: i.name.clone(),
            fraction: None,
            mass_kg: None,
        })
        .collect::<Vec<_>>();
    assert!(!all.is_empty());
    c.mass.derived_conditions = false;
    c.mass.loadings = vec![
        alder_core::contract::Loading {
            name: "light".into(),
            fill: Vec::new(),
        },
        alder_core::contract::Loading {
            name: "heavy".into(),
            fill: all,
        },
    ];
}

#[test]
fn design_weight_checks_use_the_heaviest_loading_whatever_its_place() {
    // 25.345(d) is at maximum take-off weight, 23.345(b) and 25.335(e)(3) at the design weights,
    // not at whichever loading happens to be listed first.
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    light_loading_first(&mut c);
    let r = compute(&c).unwrap();
    let with_1_5g: Vec<&str> = r
        .diagrams
        .iter()
        .filter(|d| d.points.iter().any(|p| p.label == "F1.5"))
        .map(|d| d.condition.as_str())
        .collect();
    assert_eq!(with_1_5g, ["heavy"]);

    // Part 23: a VF between 1.4 VS / 1.8 VSF of the two weights is an error at the design weight.
    let mut c = with_flaps();
    light_loading_first(&mut c);
    let need = |d: &alder_core::flaps::FlapDiagram| (1.4 * d.vs_eas_ms).max(1.8 * d.vsf_eas_ms);
    let r = compute(&c).unwrap();
    let light = r.diagrams.iter().find(|d| d.condition == "light").unwrap();
    let heavy = r.diagrams.iter().find(|d| d.condition == "heavy").unwrap();
    c.speeds.vf_eas_ms = Some(0.5 * (need(light) + need(heavy)));
    let r = compute(&c).unwrap();
    assert!(r.issues.iter().any(
        |i| i.path == "speeds.vf_eas_ms" && i.severity == alder_core::contract::Severity::Error
    ));
}

#[test]
fn part_25_landing_flap_speed_is_checked_at_max_landing_mass() {
    // 25.335(e)(3)(iii): 1.8 VS0 at maximum landing weight, which aircraft.max_landing_mass_kg gives.
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    let area = c.surfaces[0].area_m2;
    let cl = c.aero.as_ref().unwrap().cl_max_landing.unwrap();
    let vs0 = |m: f64| (2.0 * m * 9.80665 / area / (1.225 * cl)).sqrt();
    let mlw = c.aircraft.max_landing_mass_kg.unwrap();
    c.speeds.vf_eas_ms = Some(1.8 * vs0(mlw) - 1.0);
    let r = compute(&c).unwrap();
    assert!(r.issues.iter().any(|i| i.path == "speeds.vf_eas_ms"
        && i.severity == alder_core::contract::Severity::Error
        && i.message.contains("25.335(e)(3)(iii)")));
}
