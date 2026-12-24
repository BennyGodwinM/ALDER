//! Canard and tandem wing loads (23.302, 23.341(b), 23.423) and the flick manoeuvre (23.347(b)),
//! checked against the equilibrium equations and hand values.

use alder_core::contract::{
    validate, Category, Contract, FlickManoeuvre, ForwardSurface, Severity, SurfaceKind,
    SurfacePitchControl,
};
use alder_core::loading::conditions;
use alder_core::special::compute;
use alder_core::{tail, vn};

const G: f64 = 9.80665;

/// SYNTHETIC: the example twin with its horizontal tail replaced by a canard and the wing moved aft.
fn canard() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    c.control_surfaces.retain(|s| s.parent != "htail");
    for s in &mut c.surfaces {
        match s.name.as_str() {
            "wing" => s.root_le_m = [1.0, 0.0, 0.0],
            "htail" => {
                s.name = "canard".into();
                s.kind = SurfaceKind::Canard;
                s.area_m2 = 3.0;
                s.span_m = 4.0;
                s.taper = 0.8;
                s.sweep_le_deg = 0.0;
                s.root_le_m = [-2.5, 0.0, 0.0];
                s.cm_ac = Some(0.0);
            }
            _ => {}
        }
    }
    c.surfaces[0].cm_ac = Some(-0.05);
    c.forward_surface = Some(ForwardSurface {
        surface: "canard".into(),
        lift_slope_per_rad: 4.0,
        aft_lift_slope_per_rad: 5.0,
        downwash_gradient_aft: 0.3,
        upwash_gradient_forward: None,
        pitch_control: Some(SurfacePitchControl {
            surface: "canard".into(),
            cl_delta_per_rad: 2.0,
            nose_up_deg: 20.0,
            nose_down_deg: 10.0,
        }),
        data_source: "SYNTHETIC".into(),
        flight_test_validated: false,
    });
    c
}

/// Mean-chord quarter-point x of a surface.
fn x_ac(c: &Contract, name: &str) -> (f64, f64) {
    let s = c.surfaces.iter().find(|s| s.name == name).unwrap();
    let l = s.taper;
    let cr = 2.0 * s.area_m2 / (s.span_m * (1.0 + l));
    let mac = 2.0 / 3.0 * cr * (1.0 + l + l * l) / (1.0 + l);
    let y = s.span_m / 6.0 * (1.0 + 2.0 * l) / (1.0 + l);
    (
        s.root_le_m[0] + y * s.sweep_le_deg.to_radians().tan() + 0.25 * mac,
        mac,
    )
}

#[test]
fn the_contract_is_valid_and_bad_names_are_refused() {
    let c = canard();
    assert!(!validate(&c).iter().any(|i| i.severity == Severity::Error));
    let mut c = canard();
    c.forward_surface.as_mut().unwrap().surface = "vtail".into();
    assert!(validate(&c)
        .iter()
        .any(|i| i.path == "forward_surface.surface"));
    let mut c = canard();
    c.forward_surface.as_mut().unwrap().data_source = " ".into();
    assert!(validate(&c)
        .iter()
        .any(|i| i.path == "forward_surface.data_source"));
}

#[test]
fn balance_gust_and_manoeuvre_loads_satisfy_the_equilibrium() {
    let c = canard();
    let v = vn::compute(&c).unwrap();
    let r = compute(&c, Some(&v)).unwrap();
    let f = r.forward.as_ref().unwrap();
    let (xf, cf) = x_ac(&c, "canard");
    let (xa, ca) = x_ac(&c, "wing");
    let conds = conditions(&c);
    let cond = |n: &str| conds.iter().find(|x| x.name == n).unwrap();
    // Lift sums to n W and the moments about the CG, with M0 of the sections, vanish.
    for p in &f.balance {
        let w = cond(&p.condition).mass_kg * G;
        let x = cond(&p.condition).cg_m[0];
        assert!((p.forward_n + p.aft_n - p.n * w).abs() < 1e-6);
        let m0 = 0.5 * 1.225 * p.v_eas_ms.powi(2) * (-0.05 * 17.0 * ca + 0.0 * 3.0 * cf);
        let m = p.forward_n * (x - xf) + p.aft_n * (x - xa) + m0;
        assert!(m.abs() < 1e-3, "{} {m}", p.case);
    }
    // Gust: increments split as a_f (1) S_f and a_a (1 - 0.3) S_a, referenced to the wing.
    let up = &f.gusts[0];
    let down = &f.gusts[1];
    let w = cond(&up.pair.condition).mass_kg * G;
    let dlf = (up.pair.forward_n - down.pair.forward_n) / 2.0;
    let dla = (up.pair.aft_n - down.pair.aft_n) / 2.0;
    assert!((dlf / dla - (4.0 * 3.0) / (5.0 * 0.7 * 17.0)).abs() < 1e-9);
    let n_used = up.n_rational.max(up.n_formula_c);
    assert!((up.pair.n - n_used).abs() < 1e-12);
    assert!((dlf + dla - (n_used - 1.0) * w).abs() < 1e-6);
    // The rational slope (4 x 3 + 3.5 x 17) / 17 = 4.206 is below the 5.0 of 23.341(c), so (c) governs.
    assert!(up.n_formula_c > up.n_rational);
    let (iyy, _) = tail::inertias(&c, cond(&up.pair.condition));
    let x = cond(&up.pair.condition).cg_m[0];
    assert!((up.pair.pitch_accel - (dlf * (x - xf) + dla * (x - xa)) / iyy).abs() < 1e-9);
    assert!((up.pitch_accel_forward_alone - dlf * (x - xf) / iyy).abs() < 1e-9);
    // 23.423(b): +39 nm (nm - 1.5) / V at n = 1, lift and moment both satisfied.
    let p = f
        .manoeuvres
        .iter()
        .find(|p| p.case == "checked manoeuvre, nose-up pitching")
        .unwrap();
    let kt = p.v_eas_ms / (1852.0 / 3600.0);
    assert!((p.pitch_accel - 39.0 * v.n_pos * (v.n_pos - 1.5) / kt).abs() < 1e-9);
    let k = cond(&p.condition);
    assert!((p.forward_n + p.aft_n - k.mass_kg * G).abs() < 1e-6);
    let m0 = 0.5 * 1.225 * p.v_eas_ms.powi(2) * (-0.05 * 17.0 * ca);
    let (iyy, _) = tail::inertias(&c, k);
    let m = p.forward_n * (k.cg_m[0] - xf) + p.aft_n * (k.cg_m[0] - xa) + m0;
    assert!((m - iyy * p.pitch_accel).abs() < 1e-3);
    // 23.423(a): nose-up raises the canard load by Cl_delta delta q S; nose-down by half as much.
    let up = f
        .manoeuvres
        .iter()
        .find(|p| p.case == "sudden nose-up control at VA")
        .unwrap();
    let base = f
        .balance
        .iter()
        .find(|b| b.condition == up.condition && b.case == "balance at A")
        .unwrap();
    let inc = 2.0 * 20f64.to_radians() * 0.5 * 1.225 * up.v_eas_ms.powi(2) * 3.0;
    let q_n1 = 0.5 * 1.225 * up.v_eas_ms.powi(2) * (-0.05 * 17.0 * ca);
    let k = cond(&up.condition);
    let one_g = (k.mass_kg * G * (xa - k.cg_m[0]) - q_n1) / (xa - xf);
    assert!((up.forward_n - (one_g + inc)).abs() < 1e-6, "{base:?}");
    // Unsymmetrical: 75 percent on the other half (normal category) at condition A.
    let u = &f.unsymmetrical[0];
    assert!((u.other_side_n - 0.75 * u.loaded_side_n).abs() < 1e-9);
    assert!(r
        .issues
        .iter()
        .any(|i| i.path == "forward_surface.flight_test_validated"));
    assert!(f.max_up_n > 0.0);
}

#[test]
fn tandem_uses_both_wings_and_missing_data_is_reported() {
    let mut c = canard();
    c.surfaces
        .iter_mut()
        .find(|s| s.name == "canard")
        .unwrap()
        .kind = SurfaceKind::Wing;
    let v = vn::compute(&c).unwrap();
    let r = compute(&c, Some(&v)).unwrap();
    assert!(r.assumptions[0].contains("reference area 20.00 m2"));
    let mut c = canard();
    c.forward_surface = None;
    let r = compute(&c, None).unwrap();
    assert!(r.forward.is_none());
    assert!(r
        .not_computed
        .iter()
        .any(|n| n.contains("[forward_surface]")));
}

/// `aero.body_cm0` and `body_dcm_dcl` are referred to the aft wing of a canard airplane: the balance moves its
/// aerodynamic centre forward and adds the couple.
#[test]
fn canard_balance_takes_the_fuselage_moment() {
    let plain = canard();
    let mut c = canard();
    let a = c.aero.as_mut().unwrap();
    a.body_cm0 = Some(-0.04);
    a.body_dcm_dcl = Some(0.1);
    let forward = |c: &Contract| {
        let v = vn::compute(c).unwrap();
        compute(c, Some(&v)).unwrap()
    };
    let (p, b) = (forward(&plain), forward(&c));
    let (p0, b0) = (
        &p.forward.as_ref().unwrap().balance[0],
        &b.forward.as_ref().unwrap().balance[0],
    );
    assert!(b0.forward_n != p0.forward_n);
    assert!((b0.forward_n + b0.aft_n - p0.forward_n - p0.aft_n).abs() < 1e-6);
    assert!(b
        .assumptions
        .iter()
        .any(|s| s.contains("referred to the aft wing")));
    assert!(p.assumptions.iter().any(|s| s.contains("NOT included")));
}

#[test]
fn flick_manoeuvre_loads_are_summed_and_balanced() {
    let mut c = canard();
    c.forward_surface = None;
    c.aircraft.category = Category::GaAerobatic;
    let r = compute(&c, None).unwrap();
    assert!(r.not_computed.iter().any(|n| n.contains("flick")));
    c.flick_manoeuvres = vec![FlickManoeuvre {
        name: "flick right".into(),
        v_eas_ms: 60.0,
        n: 4.0,
        wing_left_n: 50_000.0,
        wing_right_n: 30_000.0,
        htail_left_n: 1_000.0,
        htail_right_n: -500.0,
        source: "SYNTHETIC".into(),
    }];
    let r = compute(&c, None).unwrap();
    let k = &r.flick[0];
    // Wing mean-chord station 12/6 x 2/1.5 = 2.667 m; no htail in this canard fixture.
    let yw = 12.0 / 6.0 * 2.0 / 1.5;
    assert!((k.rolling_moment_nm + 20_000.0 * yw).abs() < 1e-6);
    assert_eq!(k.wing_total_n, 80_000.0);
    assert!((k.unbalanced_force_n - (80_500.0 - 4.0 * 2000.0 * G)).abs() < 1e-6);
    assert!(k.roll_accel < 0.0);
}
