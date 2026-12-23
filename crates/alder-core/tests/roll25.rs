//! 14 CFR 25.349(a) steady-roll cases against hand calculations (rectangular wing b = 20 m, c = 1.5 m,
//! S = 30 m^2, aileron 0.6..1.0 of the semi-span, Cl_delta = 0.16/rad, Cl_p = -0.5).
use alder_core::contract::{Aileron, Contract, SurfaceKind};
use alder_core::rolling::{manoeuvres, RollManoeuvre};

fn setup() -> (Contract, alder_core::wing::WingLoads) {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    for s in c.surfaces.iter_mut() {
        if s.kind == SurfaceKind::Wing {
            s.taper = 1.0;
            s.sweep_le_deg = 0.0;
            s.span_m = 20.0;
            s.area_m2 = 30.0;
        }
    }
    c.aileron = Some(Aileron {
        section_cm_delta_per_rad: None,
        eta_start: 0.6,
        eta_end: 1.0,
        max_deflection_deg: 20.0,
        max_deflection_va_deg: Some(15.0),
        cl_delta_per_rad: 0.16,
        cl_p: -0.5,
    });
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    (c, w)
}

fn find<'a>(m: &'a [RollManoeuvre], speed: &str, n_zero: bool) -> &'a RollManoeuvre {
    m.iter()
        .find(|k| k.speed_name == speed && (k.n == 0.0) == n_zero)
        .unwrap()
}

#[test]
fn roll_rates_at_va_vc_vd_follow_the_rule() {
    let (c, w) = setup();
    let m = manoeuvres(&c, &w).unwrap();
    let a = find(&m, "VA", true);
    // pb/2V = Cl_delta d / |Cl_p| = 0.16 * 15 deg / 0.5.
    let helix = 0.16 * 15f64.to_radians() / 0.5;
    assert!((a.helix - helix).abs() < 1e-12);
    assert!((a.roll_rate_rad_s - helix * 2.0 * a.v_eas_ms / 20.0).abs() < 1e-12);
    assert_eq!(a.clause, "25.349(a)(2)");
    // VC: the same rate (25.349(a)(3)); VD: one third (25.349(a)(4)).
    let (vc, vd) = (find(&m, "VC", true), find(&m, "VD", true));
    assert!((vc.roll_rate_rad_s - a.roll_rate_rad_s).abs() < 1e-12);
    assert!((vd.roll_rate_rad_s - a.roll_rate_rad_s / 3.0).abs() < 1e-12);
    assert_eq!(
        (vc.clause.as_str(), vd.clause.as_str()),
        ("25.349(a)(3)", "25.349(a)(4)")
    );
    // Deflections: d_C = d_A VA / VC, d_D = d_A VA / (3 VD).
    assert!((vc.aileron_deg - 15.0 * a.v_eas_ms / vc.v_eas_ms).abs() < 1e-9);
    assert!((vd.aileron_deg - 15.0 * a.v_eas_ms / (3.0 * vd.v_eas_ms)).abs() < 1e-9);
}

#[test]
fn load_factors_are_zero_and_two_thirds_of_the_positive_factor() {
    let (c, w) = setup();
    let m = manoeuvres(&c, &w).unwrap();
    let n1 = w.cases.iter().find(|k| k.point == "A").unwrap().n;
    let ns: Vec<f64> = m
        .iter()
        .filter(|k| k.speed_name == "VA")
        .map(|k| k.n)
        .collect();
    assert!(ns.contains(&0.0));
    assert!(ns.iter().any(|n| (n - 2.0 / 3.0 * n1).abs() < 1e-12));
    // Symmetric root shear is zero at n = 0 only to the extent the lift is zero: lift and inertia scale with n.
    assert!(
        find(&m, "VA", true).sym_shear_n.abs() < 1e-6 * find(&m, "VA", false).sym_shear_n.abs()
    );
}

#[test]
fn increments_match_the_hand_calculation() {
    let (c, w) = setup();
    let m = manoeuvres(&c, &w).unwrap();
    let k = find(&m, "VA", true);
    let q = 0.5 * alder_core::atmosphere::RHO0 * k.v_eas_ms * k.v_eas_ms;
    let d = k.aileron_deg.to_radians();
    // a_d = Cl_d S b / (2 int c y dy) = 0.16 * 600 / (2 * 48) = 1.0; aileron lift = q a_d d c (10 - 6) = 6 q d.
    assert!((k.aileron_lift_n - 6.0 * q * d).abs() < 1e-6 * k.aileron_lift_n);
    // kappa = (S b Cl_d d / 2) / int c y^2 dy = 48 d / 500; damping lift = kappa q int c y dy = 7.2 q d.
    assert!((k.damping_lift_n - 7.2 * q * d).abs() < 1e-6 * k.damping_lift_n);
    assert!((k.root_shear_increment_n + 1.2 * q * d).abs() < 1e-6 * q * d);
    // Steady roll is moment-balanced: no root bending increment.
    assert!(k.root_mx_increment_nm.abs() < 1e-6 * q * d);
    // Bending at y = 6 m: 12 - 0.144 * 69.333 = 2.016 q d.
    assert!((k.bending_increment_at_aileron_nm - 2.016 * q * d).abs() < 1e-5 * q * d);
    // Wings carry the symmetric part plus and minus the increment.
    assert!((k.down_aileron_wing.0 - (k.sym_shear_n + k.root_shear_increment_n)).abs() < 1e-9);
    assert!((k.other_wing.0 - (k.sym_shear_n - k.root_shear_increment_n)).abs() < 1e-9);
}

#[test]
fn loads_scale_with_dynamic_pressure_times_deflection() {
    let (c, w) = setup();
    let m = manoeuvres(&c, &w).unwrap();
    // VC: d_C = d_A VA / VC, so the aileron lift scales as V_C^2 d_C = V_C VA d_A.
    let (a, vc) = (find(&m, "VA", true), find(&m, "VC", true));
    let ratio = vc.aileron_lift_n / a.aileron_lift_n;
    assert!((ratio - vc.v_eas_ms / a.v_eas_ms).abs() < 1e-9);
}

#[test]
fn needs_aileron_data_and_part_25() {
    let (mut c, w) = setup();
    c.aileron = None;
    assert!(manoeuvres(&c, &w).is_err());
    let (mut c, w) = setup();
    c.aircraft.cert_basis = alder_core::contract::CertBasis::Far23;
    assert!(manoeuvres(&c, &w).is_err());
}

#[test]
fn contract_validation_rejects_a_positive_cl_p_and_bad_span() {
    let (mut c, _) = setup();
    c.aileron.as_mut().unwrap().cl_p = 0.5;
    c.aileron.as_mut().unwrap().eta_start = 0.9;
    c.aileron.as_mut().unwrap().eta_end = 0.5;
    let issues = alder_core::contract::validate(&c);
    assert!(issues.iter().any(|i| i.path == "aileron.cl_p"));
    assert!(issues.iter().any(|i| i.path == "aileron.eta_start"));
}

#[test]
fn clause_is_registered_as_page_checked() {
    let v = alder_core::verification::lookup("25.349(a)(2)").unwrap();
    assert!(v.pages.contains("431") && v.document.contains("Part 25"));
}

#[test]
fn steady_rolls_start_from_every_thrust_and_altitude_variant_of_point_a() {
    // 25.321(b) and (d): critical altitudes and thrust from zero to maximum continuous. A thrust line
    // above the CG raises the wing lift, so the sea-level zero-thrust point A is not the largest.
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    for p in c.propulsion.iter_mut() {
        p.max_continuous_thrust_n = Some(60_000.0);
        p.position_m[2] += 2.5;
    }
    let a = c.aero.clone().unwrap();
    c.speeds.max_operating_altitude_m = Some(7000.0);
    c.compressibility = Some(alder_core::contract::Compressibility {
        mach: vec![0.0, 0.9],
        cl_alpha_per_rad: vec![a.cl_alpha_per_rad, 1.4 * a.cl_alpha_per_rad],
        cl_max_clean: vec![a.cl_max_clean; 2],
        cl_max_neg: vec![a.cl_max_neg.unwrap(); 2],
        cm_ac: Vec::new(),
        ac_frac: Vec::new(),
        tail_cl_alpha_ratio: Vec::new(),
    });
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let m = manoeuvres(&c, &w).unwrap();
    let a_cases: Vec<_> = w
        .cases
        .iter()
        .filter(|k| k.point.starts_with('A'))
        .collect();
    assert!(a_cases.iter().any(|k| k.point == "A+thrust"));
    assert!(a_cases.iter().any(|k| k.point.contains('@')));
    for k in &a_cases {
        // At VA the symmetric part is two thirds of this wing case's root Mx.
        let want: f64 = k
            .components
            .iter()
            .map(|x| {
                let f = if x.name.starts_with("wing section") {
                    1.0
                } else {
                    2.0 / 3.0
                };
                f * x.root.mx_nm
            })
            .sum();
        let start = format!("{} / VA, ", k.condition);
        assert!(
            m.iter().any(|x| x.label.starts_with(&start)
                && x.n != 0.0
                && (x.sym_mx_nm - want).abs() < 1e-6 * want.abs()),
            "{} {}",
            k.condition,
            k.point
        );
    }
    // Each variant is a case of its own, with a distinct label.
    let mut labels: Vec<&str> = m.iter().map(|x| x.label.as_str()).collect();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(labels.len(), m.len());
    let acc = alder_core::rolling::roll_accelerations(&c, &w).unwrap();
    assert_eq!(acc.len(), m.len());
}
