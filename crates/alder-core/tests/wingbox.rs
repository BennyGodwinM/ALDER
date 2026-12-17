//! Wing box margins: textbook plate buckling values and hand-calculated section stresses.
use alder_core::contract::{
    validate, Contract, Severity, Stiffener, StiffenerForm, WingBoxSection,
};
use alder_core::wing::{self, Resultant};
use alder_core::wingbox::*;
use alder_core::{vn, wingbox};

const EXAMPLE: &str = include_str!("../../../examples/light_twin_wing_box.toml");

fn mat(name: &str) -> Allowables {
    Allowables {
        name: name.into(),
        e: 72.4e9,
        nu: 0.33,
        ftu: 540e6,
        fty: 470e6,
        fcy: 480e6,
        fsu: 285e6,
        fsy: 199.2e6,
    }
}

#[test]
fn plate_buckling_matches_hand_values() {
    // Long plate, simply supported: k = 4. 4 pi^2 E / (12 (1 - nu^2)) (t/b)^2, t = 1 mm, b = 100 mm.
    // 4 x 9.8696 x 72.4e9 / 10.6932 x 1e-4 = 26.73 MPa.
    let k = k_compression(10.0, 0.1);
    assert!((k - 4.0).abs() < 1e-9, "{k}");
    let s = plate_elastic(k, 72.4e9, 0.33, 1e-3, 0.1);
    assert!((s - 26.73e6).abs() < 0.01e6, "{s}");
    // Square plate: k = 4 as well (m = 1); a/b = 0.5 needs m = 1: (0.5 + 2)^2 = 6.25.
    assert!((k_compression(0.1, 0.1) - 4.0).abs() < 1e-9);
    assert!((k_compression(0.05, 0.1) - 6.25).abs() < 1e-9);
    // Shear: 5.34 for a long plate, 9.34 for a square one, 4 + 5.34 = 9.34 symmetric in the sides.
    assert!((k_shear(1e6, 0.1) - 5.34).abs() < 1e-6);
    assert!((k_shear(0.1, 0.1) - 9.34).abs() < 1e-9);
    assert!((k_shear(0.1, 0.2) - k_shear(0.2, 0.1)).abs() < 1e-12);
}

#[test]
fn johnson_euler_cutoff() {
    assert_eq!(johnson_euler(100e6, 400e6), 100e6);
    // At the elastic stress equal to the yield: F (1 - 1/4) = 0.75 F, and it is continuous at F/2.
    assert!((johnson_euler(400e6, 400e6) - 300e6).abs() < 1.0);
    assert!((johnson_euler(200e6, 400e6) - 200e6).abs() < 1.0);
    assert!(johnson_euler(1e15, 400e6) < 400e6);
}

fn section() -> WingBoxSection {
    WingBoxSection {
        eta: 0.0,
        depth_m: 0.2,
        width_m: 0.5,
        upper_cap_area_m2: 1e-3,
        lower_cap_area_m2: 1e-3,
        upper_skin_thickness_m: 2e-3,
        lower_skin_thickness_m: 2e-3,
        front_web_thickness_m: 2e-3,
        rear_web_thickness_m: 2e-3,
        panel_width_m: Some(0.1),
        rib_pitch_m: Some(0.4),
        upper_stiffener: None,
        lower_stiffener: None,
    }
}

fn find<'a>(v: &'a [BoxCheck], e: &str, c: &str) -> &'a BoxCheck {
    v.iter().find(|k| k.element == e && k.check == c).unwrap()
}

#[test]
fn section_stresses_match_hand_calculation() {
    let (cap, skin, web) = (mat("cap"), mat("skin"), mat("web"));
    // Limit loads: V = 10 kN, bending 20 kN m (tip up), torque 1 kN m, ultimate factor 1.5.
    let lim = Resultant {
        shear_n: 10e3,
        mx_nm: 20e3,
        my_nm: 0.0,
        bending_nm: 20e3,
        torsion_nm: 1e3,
    };
    let v = check_section(&section(), &cap, &skin, &web, &lim, 1.5);
    // Cap stress M/(A h) = 20e3 / (1e-3 x 0.2) = 100 MPa at limit, 150 MPa ultimate; the upper cap is in compression.
    let uc = find(&v, "upper cap", "ultimate strength");
    assert_eq!(uc.mode, "compression");
    assert!((uc.applied_pa - 150e6).abs() < 1.0);
    assert!((uc.margin - (480e6 / 150e6 - 1.0)).abs() < 1e-9);
    let lc = find(&v, "lower cap", "ultimate strength");
    assert_eq!(lc.mode, "tension");
    assert!((lc.margin - (540e6 / 150e6 - 1.0)).abs() < 1e-9);
    assert!((find(&v, "lower cap", "yield at limit").margin - (470e6 / 100e6 - 1.0)).abs() < 1e-9);
    // Webs: V_i = 5 kN, tau_V = 5e3 / (0.2 x 2e-3) = 12.5 MPa; q_T = 1e3 / (2 x 0.5 x 0.2) = 5 kN/m,
    // tau_T = 2.5 MPa; limit 15 MPa, ultimate 22.5 MPa.
    let w = find(&v, "front web", "shear strength");
    assert!((w.applied_pa - 22.5e6).abs() < 1.0);
    assert!((w.margin - (285e6 / 22.5e6 - 1.0)).abs() < 1e-9);
    // Skin shear from torsion alone: 5 kN/m / 2 mm = 2.5 MPa limit, 3.75 MPa ultimate.
    assert!((find(&v, "upper skin", "shear strength").applied_pa - 3.75e6).abs() < 1.0);
    // Skin buckling: a = 0.4, b = 0.1: k = 4; sigma_E = 4 pi^2 E / (12 (1 - nu^2)) (0.002 / 0.1)^2 = 107.0 MPa;
    // above half of 480 MPa? No (240), so it stays elastic. Applied 150 MPa ultimate: MS = 107.0/150 - 1 on compression buckling.
    let sb = find(&v, "upper skin", "compression buckling");
    assert!(
        (sb.allowable_pa - 106.9e6).abs() < 0.2e6,
        "{}",
        sb.allowable_pa
    );
    assert!(sb.margin < 0.0);
    // The lower skin is in tension: no compression buckling check.
    assert!(v
        .iter()
        .all(|k| !(k.element == "lower skin" && k.check == "compression buckling")));
}

#[test]
fn negative_bending_puts_the_lower_skin_in_compression() {
    let (cap, skin, web) = (mat("c"), mat("s"), mat("w"));
    let lim = Resultant {
        shear_n: 0.0,
        mx_nm: -10e3,
        my_nm: 0.0,
        bending_nm: -10e3,
        torsion_nm: 0.0,
    };
    let v = check_section(&section(), &cap, &skin, &web, &lim, 1.5);
    assert_eq!(
        find(&v, "lower cap", "ultimate strength").mode,
        "compression"
    );
    assert_eq!(find(&v, "upper cap", "ultimate strength").mode, "tension");
    assert!(v
        .iter()
        .any(|k| k.element == "lower skin" && k.check == "compression buckling"));
    // No shear and no torque: webs and skin shear are not loaded.
    assert!(find(&v, "front web", "shear strength").margin.is_infinite());
}

fn run(c: &Contract) -> wingbox::BoxResult {
    let v = vn::compute(c).unwrap();
    let w = wing::compute(c, &v).unwrap();
    wingbox::compute(c, &w).unwrap()
}

#[test]
fn example_contract_validates_and_every_section_has_a_governing_case() {
    let c = Contract::from_toml_str(EXAMPLE).unwrap();
    assert!(validate(&c).iter().all(|i| i.severity != Severity::Error));
    let r = run(&c);
    assert_eq!(r.sections.len(), 4);
    assert_eq!(r.sections[2].eta, 0.5);
    assert!((r.sections[2].y_m - 3.0).abs() < 1e-9);
    assert!(r.critical_check().is_some());
    for s in &r.sections {
        assert!(s.min_margin.is_finite());
        assert!(s.checks.iter().all(|k| k.method.len() > 5));
        assert!(s.checks.iter().any(|k| !k.case.is_empty()));
    }
    // Default allowables that were estimated are flagged.
    assert!(r.issues.iter().any(|i| i.message.contains("estimated")));
}

#[test]
fn root_cap_stress_equals_hand_value_from_the_wing_loads() {
    let c = Contract::from_toml_str(EXAMPLE).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let r = wingbox::compute(&c, &w).unwrap();
    let k = find(&r.sections[0].checks, "upper cap", "ultimate strength");
    let sec = &c.wing_box.as_ref().unwrap().sections[0];
    let case = w.cases.iter().find(|x| x.label == k.case).unwrap();
    let hand =
        (case.root.bending_nm / (sec.upper_cap_area_m2 * sec.depth_m) * w.ultimate_factor).abs();
    assert!(
        (k.applied_pa - hand).abs() < 1e-6 * hand,
        "{} vs {}",
        k.applied_pa,
        hand
    );
    // And it is the largest over the cases.
    let max = w
        .cases
        .iter()
        .map(|x| (x.root.bending_nm / (sec.upper_cap_area_m2 * sec.depth_m)).abs())
        .fold(0.0_f64, f64::max)
        * w.ultimate_factor;
    assert!(k.applied_pa >= 0.0 && (k.applied_pa - max).abs() < 1e-6 * max || k.mode == "tension");
}

#[test]
fn undersized_caps_give_negative_margins_and_a_warning() {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    for s in c.wing_box.as_mut().unwrap().sections.iter_mut() {
        s.upper_cap_area_m2 *= 0.1;
        s.lower_cap_area_m2 *= 0.1;
    }
    let r = run(&c);
    let (_, k) = r.critical_check().unwrap();
    assert!(k.margin < 0.0);
    assert!(r
        .issues
        .iter()
        .any(|i| i.message.contains("negative margin")));
    let json = wingbox::to_json(&r);
    assert!(json.contains("preliminary sizing"));
}

#[test]
fn validation_rejects_unknown_materials_and_bad_sections() {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    c.wing_box.as_mut().unwrap().cap_material = "unobtainium".into();
    let e = validate(&c);
    assert!(e
        .iter()
        .any(|i| i.path == "wing_box.cap_material" && i.severity == Severity::Error));
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    c.wing_box.as_mut().unwrap().sections[1].eta = 0.0;
    c.wing_box.as_mut().unwrap().sections[2].depth_m = -1.0;
    let e = validate(&c);
    assert!(e.iter().any(|i| i.path == "wing_box.sections[1].eta"));
    assert!(e.iter().any(|i| i.path == "wing_box.sections[2].depth_m"));
}

#[test]
fn contract_without_a_box_says_how_to_add_one() {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    c.wing_box = None;
    let e = wingbox::compute(&c, &w).unwrap_err();
    assert!(e[0].action.contains("[wing_box]"));
}

fn stringer(corners: u32, form: StiffenerForm, t: f64, a: f64) -> Stiffener {
    Stiffener {
        corners,
        form,
        area_m2: a,
        thickness_m: t,
    }
}

#[test]
fn gerard_crippling_matches_hand_values() {
    // E = 72.4 GPa, Fcy = 480 MPa, so sqrt(E/Fcy) = 12.281 and (E/Fcy)^(1/3) = 5.327.
    let (e, f) = (72.4e9, 480e6);
    // Multicorner (eq. 75): c = 4, t = 1 mm, A = 200 mm2: x = 4 x 1e-6 / 2e-4 x 12.281 = 0.24562,
    // x^0.85 = 0.30320, Fcc = 1.30 x 0.30320 x 480 MPa = 189.2 MPa.
    let (c4, capped) = crippling_stress(&stringer(4, StiffenerForm::Formed, 1e-3, 2e-4), e, f);
    assert!(!capped);
    assert!((c4 - 189.2e6).abs() < 0.3e6, "{c4}");
    // Two corners (eq. 61, extruded beta = 3.6): t = 1.5 mm, A = 150 mm2: x = 1.5e-2 x 5.327.
    let x2: f64 = 2.25e-6 / 1.5e-4 * (e / f).powf(1.0 / 3.0);
    let want2 = 3.6 * x2.powf(0.75) * f;
    let (c2, _) = crippling_stress(&stringer(2, StiffenerForm::Extruded, 1.5e-3, 1.5e-4), e, f);
    assert!((c2 - want2).abs() < 1.0);
    assert!((c2 - 259.6e6).abs() < 0.5e6, "{c2}");
    // One corner, extruded angle (table 13: beta_f = 0.57, m = 0.85, two flanges).
    let (c1, _) = crippling_stress(&stringer(1, StiffenerForm::Extruded, 1e-3, 2e-4), e, f);
    let x1: f64 = 2.0 * 1e-6 / 2e-4 * (e / f).sqrt();
    assert!((c1 - 0.57 * x1.powf(0.85) * f).abs() < 1.0);
    // A thick short stringer exceeds the printed cutoff and is held at 0.75 Fcy.
    let (cap, capped) = crippling_stress(&stringer(4, StiffenerForm::Extruded, 2e-3, 1e-4), e, f);
    assert!(capped);
    assert!((cap - 0.75 * f).abs() < 1.0);
    // More corners, thinner wall or less area all move the stress the right way.
    let thin = crippling_stress(&stringer(4, StiffenerForm::Formed, 0.8e-3, 2e-4), e, f).0;
    assert!(thin < c4);
}

#[test]
fn stiffener_crippling_check_appears_under_compression_only() {
    let (cap, skin, web) = (mat("c"), mat("s"), mat("w"));
    let mut sec = section();
    sec.upper_stiffener = Some(stringer(4, StiffenerForm::Formed, 1e-3, 2e-4));
    sec.lower_stiffener = Some(stringer(4, StiffenerForm::Formed, 1e-3, 2e-4));
    let lim = Resultant {
        shear_n: 0.0,
        mx_nm: 20e3,
        my_nm: 0.0,
        bending_nm: 20e3,
        torsion_nm: 0.0,
    };
    let v = check_section(&sec, &cap, &skin, &web, &lim, 1.5);
    // Upper cap stress 100 MPa limit, 150 MPa ultimate against Fcc = 189.2 MPa.
    let k = find(&v, "upper stiffener", "crippling");
    assert_eq!(k.mode, "compression");
    assert!((k.applied_pa - 150e6).abs() < 1.0);
    assert!((k.margin - (k.allowable_pa / 150e6 - 1.0)).abs() < 1e-9);
    assert!((k.allowable_pa - 189.2e6).abs() < 0.3e6);
    assert!(v.iter().all(|c| c.element != "lower stiffener"));
}
