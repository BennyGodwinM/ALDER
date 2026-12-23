use alder_core::contract::{Category, Contract};
use alder_core::{rolling, vn, wing};

fn run(cat: Category) -> rolling::RollingLoads {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    c.aircraft.category = cat;
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    rolling::compute(&c, &w).unwrap()
}

#[test]
fn other_side_carries_75_percent_of_the_airload_and_all_the_inertia() {
    let r = run(Category::GaNormal);
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap();
    c.aircraft.category = Category::GaNormal;
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    for k in &r.cases {
        let src = w.cases.iter().find(|x| x.label == k.label).unwrap();
        let aero: f64 = src
            .components
            .iter()
            .filter(|c| {
                c.name.starts_with("wing aerodynamic") || c.name.starts_with("wing section")
            })
            .map(|c| c.root.mx_nm)
            .sum();
        assert!((k.other_side.mx_nm - (src.root.mx_nm - 0.25 * aero)).abs() < 1e-6);
        assert!((k.net_rolling_moment_nm - 0.25 * aero).abs() < 1e-6);
        assert!(k.net_rolling_moment_nm > 0.0);
        assert!(k.clause.contains("23.349(a)(2)"));
    }
}

#[test]
fn aerobatic_uses_60_percent_in_a_and_f() {
    let r = run(Category::GaAerobatic);
    assert!(r.cases.iter().all(|k| k.other_side_fraction == 0.60));
    assert!(r.cases.iter().any(|k| k.label.ends_with("/ F")));
    assert!(r.cases.iter().any(|k| k.label.ends_with("/ A")));
}

#[test]
fn part25_unsymmetrical_gust_uses_100_and_80_percent_on_gust_points() {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    c.aircraft.cert_basis = alder_core::contract::CertBasis::Far25;
    let v = vn::compute(&c).unwrap();
    let w = wing::compute(&c, &v).unwrap();
    let r = rolling::compute(&c, &w).unwrap();
    assert!(!r.cases.is_empty());
    for k in &r.cases {
        assert_eq!(k.other_side_fraction, 0.80);
        assert!(k.clause.starts_with("25.349(b)"));
        assert!(!k.label.ends_with("/ A"));
        let src = w.cases.iter().find(|x| x.label == k.label).unwrap();
        let aero: f64 = src
            .components
            .iter()
            .filter(|c| {
                c.name.starts_with("wing aerodynamic") || c.name.starts_with("wing section")
            })
            .map(|c| c.root.mx_nm)
            .sum();
        assert!((k.net_rolling_moment_nm - 0.2 * aero).abs() < 1e-6);
    }
}

#[test]
fn unsymmetrical_cases_cover_every_altitude_and_thrust_wing_case() {
    // With compressibility data the wing cases are computed at altitudes ("C+@20000ft") and with a
    // thrust balance twice ("A+thrust"); 23.349(a) and 25.349(b) apply to all of them.
    let base = |k: &wing::WingCase| {
        let p = k.point.strip_suffix("+thrust").unwrap_or(&k.point);
        p.split('@').next().unwrap().to_string()
    };
    for (toml, points) in [
        (
            include_str!("../../../examples/light_twin_far23.toml"),
            &["A"][..],
        ),
        (
            include_str!("../../../examples/transport_far25.toml"),
            &["B+", "B-", "C+", "C-", "D+", "D-"][..],
        ),
    ] {
        let mut c = Contract::from_toml_str(toml).unwrap();
        let a = c.aero.as_ref().unwrap();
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
        let v = vn::compute(&c).unwrap();
        let w = wing::compute(&c, &v).unwrap();
        let r = rolling::compute(&c, &w).unwrap();
        let wanted: Vec<_> = w
            .cases
            .iter()
            .filter(|k| points.contains(&base(k).as_str()))
            .collect();
        assert!(wanted.iter().any(|k| k.point.contains('@')));
        for k in &wanted {
            assert!(r.cases.iter().any(|x| x.label == k.label), "{}", k.label);
        }
        assert_eq!(r.cases.len(), wanted.len());
        let aileron = rolling::aileron_increment(&c, &w, 0.6, 0.95, 15.0).unwrap();
        assert!(aileron.iter().any(|x| x.label.contains('@')));
    }
}
