//! Wing box margins: textbook plate buckling values and hand-calculated section stresses.
use alder_core::contract::{
    validate, BoxJoint, Contract, JointElement, JointKind, Severity, Stiffener, StiffenerForm,
    WingBoxSection,
};
use alder_core::wing::{self, Resultant};
use alder_core::wingbox::*;
use alder_core::{vn, wingbox};
use std::f64::consts::PI;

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
        end_fixity: None,
        joints: Vec::new(),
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
        radius_of_gyration_m: None,
        cladding_fraction: None,
        cladding_stress_ratio: None,
    }
}

#[test]
fn gerard_crippling_matches_hand_values() {
    // E = 72.4 GPa, Fcy = 480 MPa, so sqrt(E/Fcy) = 12.281 and (E/Fcy)^(1/3) = 5.327.
    let (e, f) = (72.4e9, 480e6);
    // Multicorner (eq. 75): c = 4, t = 1 mm, A = 200 mm2: x = 4 x 1e-6 / 2e-4 x 12.281 = 0.24562,
    // x^0.85 = 0.30320, formed beta_c = 1.1 (table 15), Fcc = 1.1 x 0.30320 x 480 MPa = 160.1 MPa.
    let (c4, capped) = crippling_stress(&stringer(4, StiffenerForm::Formed, 1e-3, 2e-4), e, f);
    assert!(!capped);
    assert!((c4 - 160.1e6).abs() < 0.3e6, "{c4}");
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
    // Upper cap stress 100 MPa limit, 150 MPa ultimate against Fcc = 160.1 MPa.
    let k = find(&v, "upper stiffener", "crippling");
    assert_eq!(k.mode, "compression");
    assert!((k.applied_pa - 150e6).abs() < 1.0);
    assert!((k.margin - (k.allowable_pa / 150e6 - 1.0)).abs() < 1e-9);
    assert!((k.allowable_pa - 160.1e6).abs() < 0.3e6);
    assert!(v.iter().all(|c| c.element != "lower stiffener"));
}

#[test]
fn column_stress_matches_hand_values() {
    // E = 72.4 GPa, L = 0.4 m, rho = 8 mm: L/rho = 50, Euler = pi^2 E / 2500 = 285.82 MPa.
    // Above half of a 300 MPa cut-off: 300 (1 - 300 / (4 x 285.82)) = 221.28 MPa (Johnson).
    let f = column_stress(72.4e9, 300e6, 0.4, 0.008, 1.0);
    assert!((f - 221.28e6).abs() < 0.05e6, "{f}");
    // Johnson's parabola written with the slenderness (NASA TM X-73306 Fig. C1.3.2-3) is the same.
    let fig = 300e6 * (1.0 - 300e6 * 50.0f64.powi(2) / (4.0 * PI * PI * 72.4e9));
    assert!((f - fig).abs() < 1.0);
    // A long column stays on Euler; fixed ends (c = 4) halve the effective length.
    let long = column_stress(72.4e9, 300e6, 0.8, 0.008, 1.0);
    assert!((long - PI * PI * 72.4e9 / 1e4).abs() < 1.0);
    assert!((column_stress(72.4e9, 300e6, 0.8, 0.008, 4.0) - f).abs() < 1.0);
}

#[test]
fn column_check_uses_the_crippling_cutoff() {
    let (cap, skin, web) = (mat("c"), mat("s"), mat("w"));
    let mut sec = section();
    let mut st = stringer(4, StiffenerForm::Formed, 1e-3, 2e-4);
    st.radius_of_gyration_m = Some(0.008);
    sec.upper_stiffener = Some(st);
    let lim = bending_only(20e3);
    let v = check_section(&sec, &cap, &skin, &web, &lim, 1.5);
    let cr = find(&v, "upper stiffener", "crippling").allowable_pa;
    let k = find(&v, "upper stiffener", "column buckling");
    let want = column_stress(cap.e, cr.min(cap.fcy), 0.4, 0.008, 1.0);
    assert!((k.allowable_pa - want).abs() < 1.0);
    assert!(k.allowable_pa < cr);
    assert!((k.margin - (want / 150e6 - 1.0)).abs() < 1e-9);
}

fn bending_only(m: f64) -> Resultant {
    Resultant {
        shear_n: 0.0,
        mx_nm: m,
        my_nm: 0.0,
        bending_nm: m,
        torsion_nm: 0.0,
    }
}

fn joint(name: &str, element: JointElement, kind: JointKind) -> BoxJoint {
    BoxJoint {
        name: name.into(),
        element,
        kind,
        fastener_diameter_m: 4e-3,
        hole_diameter_m: None,
        pitch_m: Some(20e-3),
        rows: None,
        fasteners: None,
        edge_distance_m: 8e-3,
        sheet_thickness_m: None,
        fastener_shear_n: 3000.0,
        shear_planes: None,
        bearing_ultimate_pa: 800e6,
        bearing_yield_pa: Some(600e6),
        fitting_factor: None,
        allowable_source: "test".into(),
    }
}

#[test]
fn web_joint_matches_hand_calculation() {
    let (cap, skin, web) = (mat("c"), mat("s"), mat("w"));
    let mut sec = section();
    sec.joints = vec![joint("rear", JointElement::RearWeb, JointKind::Attachment)];
    // V = 10 kN shared equally by two 2 mm webs, h = 0.2 m: q_v = 25 kN/m; T = 1 kN m,
    // A = 0.1 m2: q_t = 5 kN/m. Per 20 mm pitch: P = 600 N, with 1.15 and 1.5: 1035 N.
    let lim = Resultant {
        shear_n: 10e3,
        mx_nm: 0.0,
        my_nm: 0.0,
        bending_nm: 0.0,
        torsion_nm: 1e3,
    };
    let v = check_section(&sec, &cap, &skin, &web, &lim, 1.5);
    let k = find(&v, "joint rear", "fastener shear");
    assert!(
        (k.margin - (3000.0 / 1035.0 - 1.0)).abs() < 1e-9,
        "{}",
        k.margin
    );
    let b = find(&v, "joint rear", "bearing");
    assert!((b.applied_pa - 1035.0 / (4e-3 * 2e-3)).abs() < 1.0);
    let y = find(&v, "joint rear", "bearing yield at limit");
    assert!((y.applied_pa - 690.0 / 8e-6).abs() < 1.0);
    let so = find(&v, "joint rear", "shear-out");
    assert!((so.applied_pa - 1035.0 / (2.0 * 2e-3 * 6e-3)).abs() < 1.0);
    // Net shear: 30 kN/m x 1.5 x 1.15 x 20 / (16 x 2 mm).
    let ns = find(&v, "joint rear", "net section shear");
    assert!((ns.applied_pa - 30e3 * 1.725 * 20e-3 / (16e-3 * 2e-3)).abs() < 1.0);
    assert!(!v.iter().any(|k| k.check == "net section tension"));
}

#[test]
fn skin_and_cap_splices_carry_the_direct_stress() {
    let (cap, skin, web) = (mat("c"), mat("s"), mat("w"));
    let mut sec = section();
    let mut cs = joint("cap", JointElement::LowerCap, JointKind::Splice);
    cs.pitch_m = None;
    cs.fasteners = Some(10);
    cs.rows = Some(2);
    cs.sheet_thickness_m = Some(5e-3);
    let mut ss = joint("skin", JointElement::LowerSkin, JointKind::Splice);
    ss.rows = Some(2);
    ss.fitting_factor = Some(1.0);
    sec.joints = vec![cs, ss];
    // M = 20 kN m, h = 0.2 m, A = 1000 mm2: 100 MPa tension in the lower cap and skin.
    let v = check_section(&sec, &cap, &skin, &web, &bending_only(20e3), 1.5);
    // Cap: 100 kN over 10 fasteners = 10 kN each, x 1.725 = 17.25 kN.
    let k = find(&v, "joint cap", "fastener shear");
    assert!((k.margin - (3000.0 / 17250.0 - 1.0)).abs() < 1e-9);
    // Net section: 100 MPa x 1000 / (1000 - 2 x 4 x 5) x 1.725.
    let n = find(&v, "joint cap", "net section tension");
    assert!((n.applied_pa - 100e6 * 1000.0 / 960.0 * 1.725).abs() < 1.0);
    // Skin: 100 MPa x 2 mm = 200 kN/m, x 20 mm / 2 rows = 2 kN per fastener, x 1.5 = 3 kN.
    let s = find(&v, "joint skin", "fastener shear");
    assert!(s.margin.abs() < 1e-9, "{}", s.margin);
    let t = find(&v, "joint skin", "net section tension");
    assert!((t.applied_pa - 150e6 * 20.0 / 16.0).abs() < 1.0);
}

#[test]
fn joint_contract_errors_and_warnings() {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    let b = c.wing_box.as_mut().unwrap();
    let mut j = joint("a", JointElement::UpperCap, JointKind::Attachment);
    j.fitting_factor = Some(0.9);
    j.edge_distance_m = 5e-3;
    b.sections[0].joints = vec![j];
    let out = validate(&c);
    for want in [
        ".kind",
        ".fasteners",
        ".sheet_thickness_m",
        ".fitting_factor",
    ] {
        assert!(
            out.iter()
                .any(|i| i.severity == Severity::Error && i.path.ends_with(want)),
            "{want}: {out:?}"
        );
    }
    assert!(out
        .iter()
        .any(|i| i.severity == Severity::Warning && i.path.ends_with(".edge_distance_m")));
}

fn special(id: &str, applies_to: &str, value: f64) -> alder_core::contract::SpecialFactor {
    alder_core::contract::SpecialFactor {
        id: id.into(),
        applies_to: applies_to.into(),
        value,
        source: "test".into(),
    }
}

fn run_box(f: Vec<alder_core::contract::SpecialFactor>) -> BoxResult {
    let mut c = Contract::from_toml_str(EXAMPLE).unwrap();
    c.special_factors = f;
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    wingbox::compute(&c, &w).unwrap()
}

/// Every check as (name, is a joint, is a bearing check, margin + 1, applied stress).
fn reserves(r: &BoxResult) -> Vec<(String, bool, bool, f64, f64)> {
    r.sections
        .iter()
        .flat_map(|s| {
            s.checks.iter().map(|k| {
                let joint = k.element.starts_with("joint ");
                (
                    format!("{} {} {}", s.eta, k.element, k.check),
                    joint,
                    joint && k.check.starts_with("bearing"),
                    k.margin + 1.0,
                    k.applied_pa,
                )
            })
        })
        .collect()
}

#[test]
fn plugin_special_factors_raise_only_their_checks_and_never_multiply() {
    let base = reserves(&run_box(Vec::new()));
    let ratios = |f| {
        let r = reserves(&run_box(f));
        assert_eq!(r.len(), base.len());
        base.iter()
            .zip(r)
            .filter(|(b, _)| b.3.is_finite())
            .map(|(b, a)| {
                assert_eq!(b.0, a.0);
                assert!((a.4 / b.4 - b.3 / a.3).abs() < 1e-9, "{}", a.0);
                (b.1, b.2, b.3 / a.3)
            })
            .collect::<Vec<_>>()
    };
    let near = |x: f64, y: f64| (x - y).abs() < 1e-9;
    // Fitting factor 1.38 replaces the built-in 1.15 on joint checks only: a ratio of 1.2.
    let r = ratios(vec![special("fitting", "fittings", 1.38)]);
    assert!(r.iter().any(|x| x.0) && r.iter().any(|x| !x.0));
    assert!(r.iter().all(|x| near(x.2, if x.0 { 1.2 } else { 1.0 })));
    // With a bearing factor too, bearing checks take the highest (2.3 / 1.15), not the product.
    let r = ratios(vec![
        special("fitting", "joints", 1.38),
        special("bearing", "bearings", 2.3),
    ]);
    assert!(r.iter().any(|x| x.1));
    assert!(r.iter().all(|x| near(
        x.2,
        if x.1 {
            2.0
        } else if x.0 {
            1.2
        } else {
            1.0
        }
    )));
    // A company factor on everything, and one below the built-in fitting factor.
    let r = ratios(vec![special("company", "all", 1.1)]);
    assert!(r.iter().all(|x| near(x.2, if x.0 { 1.0 } else { 1.1 })));
    let r = ratios(vec![special("casting", "castings", 2.0)]);
    assert!(r.iter().all(|x| near(x.2, 1.0)));
    let out = run_box(vec![special("fitting", "fittings", 1.38)]);
    assert!(out.assumptions.iter().any(|a| a.contains("fitting 1.38")));
}

/// NACA TN 3784 equation (66), printed p. 35, by hand: alclad 2024 (f = 0.10) with s_cl / s_cr = 1/2
/// gives (1 + 0.15) / 1.3 = 0.884615; without the ratio 1 / 1.3. E carries the factor, so a multicorner
/// allowable scales by eta^(0.5 x 0.85) and a two-corner one by eta^(0.75 / 3).
#[test]
fn cladding_lowers_the_crippling_stress_by_equation_66() {
    use alder_core::wingbox::{cladding_factor, crippling_stress};
    let (e, fcy) = (72.0e9, 300.0e6);
    for (corners, power) in [(3, 0.425), (2, 0.25)] {
        let bare = stringer(corners, StiffenerForm::Formed, 1.0e-3, 1.5e-4);
        let mut clad = bare.clone();
        clad.cladding_fraction = Some(0.10);
        clad.cladding_stress_ratio = Some(0.5);
        assert!((cladding_factor(&clad) - 1.15 / 1.3).abs() < 1e-12);
        let (f0, cut0) = crippling_stress(&bare, e, fcy);
        let (f1, cut1) = crippling_stress(&clad, e, fcy);
        assert!(!cut0 && !cut1, "{corners}: below the cutoff");
        assert!((f1 / f0 - (1.15_f64 / 1.3).powf(power)).abs() < 1e-12);
        clad.cladding_stress_ratio = None;
        assert!((cladding_factor(&clad) - 1.0 / 1.3).abs() < 1e-12);
    }
}
