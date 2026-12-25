//! Compressibility (23.321(c), 25.321(b)), thrust balance (25.321(d)) and aeroelastic redistribution
//! (23.301(c), 25.301(c)) of the balanced flight loads. The data are synthetic.

use alder_core::contract::{Compressibility, Contract, WingStiffness};
use alder_core::wing::{WingCase, WingLoads};

const G0: f64 = 9.806_65;

fn base() -> Contract {
    Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml")).unwrap()
}

fn run(c: &Contract) -> WingLoads {
    let vn = alder_core::vn::compute(c).unwrap();
    alder_core::wing::compute(c, &vn).unwrap()
}

fn case<'a>(w: &'a WingLoads, point: &str) -> &'a WingCase {
    w.cases.iter().find(|k| k.point == point).unwrap()
}

/// Constant data equal to `[aero]`, so that only the Mach numbers and the altitudes change anything.
fn constant_table(c: &Contract) -> Compressibility {
    let a = c.aero.as_ref().unwrap();
    Compressibility {
        mach: vec![0.0, 0.9],
        cl_alpha_per_rad: vec![a.cl_alpha_per_rad; 2],
        cl_max_clean: vec![a.cl_max_clean; 2],
        cl_max_neg: vec![a.cl_max_neg.unwrap(); 2],
        cm_ac: Vec::new(),
        ac_frac: Vec::new(),
        tail_cl_alpha_ratio: Vec::new(),
    }
}

/// Distance from the wing to the tail aerodynamic centre of the example, by hand: wing root chord
/// 2 x 17/(12 x 1.5) = 1.88889, MAC 1.46914 at y 2.66667, x = 2.66667 tan 2 + 0.36728 = 0.46041; tail
/// root chord 1.125, MAC 0.91875 at y 0.91667, x = 5.6 + 0.91667 tan 5 + 0.22969 = 5.90989.
const ARM_M: f64 = 5.909_886 - 0.460_405;

#[test]
fn thrust_below_the_cg_raises_the_balancing_tail_load_by_t_h_over_l() {
    let rigid = run(&base());
    let mut c = base();
    for p in &mut c.propulsion {
        p.max_continuous_thrust_n = Some(3000.0);
    }
    let w = run(&c);
    assert_eq!(w.cases.len(), 2 * rigid.cases.len());
    let (off, on) = (case(&w, "D"), case(&w, "D+thrust"));
    assert_eq!(off.tail_load_n, case(&rigid, "D").tail_load_n);
    assert_eq!(off.thrust_n, 0.0);
    assert_eq!(on.thrust_n, 6000.0);
    // Thrust line at z = 0, CG at z = 0.1575: nose-up 6000 x 0.1575 = 945 N m, over the 5.449 m arm.
    let d_tail = on.tail_load_n - off.tail_load_n;
    assert!((d_tail - 945.0 / ARM_M).abs() < 0.01, "{d_tail}");
    // Vertical equilibrium holds with the thrust.
    assert!((on.wing_lift_n + on.tail_load_n - on.n * on.mass_kg * G0).abs() < 1e-6);
    // Both engines are wing-mounted at wing height, so their thrust does not twist the wing and the
    // fuselage takes the whole moment.
    assert!((on.fuselage_couple_nm - 945.0).abs() < 1e-9);
}

#[test]
fn a_low_thrust_line_twists_the_wing_and_adds_no_fuselage_moment_beyond_the_offset() {
    let mut c = base();
    for p in &mut c.propulsion {
        p.max_continuous_thrust_n = Some(3000.0);
        p.position_m[2] = -0.3;
    }
    let w = run(&c);
    let (off, on) = (case(&w, "D"), case(&w, "D+thrust"));
    // 3000 N, 0.3 m below the wing: 900 N m nose-up on each wing root.
    let twist = on
        .components
        .iter()
        .find(|k| k.name.starts_with("thrust"))
        .unwrap();
    assert!(
        (twist.root.my_nm - 900.0).abs() < 1e-9,
        "{}",
        twist.root.my_nm
    );
    // M_e = 6000 x (0.1575 + 0.3) = 2745 N m, of which the wing roots carry 1800.
    assert!((on.fuselage_couple_nm - 945.0).abs() < 1e-9);
    assert!((on.tail_load_n - off.tail_load_n - 2745.0 / ARM_M).abs() < 0.01);
}

#[test]
fn the_fuselage_free_body_closes_with_thrust_drag_and_body_moments() {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/light_twin_gear_far23.toml"))
            .unwrap();
    for p in &mut c.propulsion {
        p.max_continuous_thrust_n = Some(3000.0);
    }
    let a = c.aero.as_mut().unwrap();
    (a.cd0, a.k1) = (Some(0.03), Some(0.05));
    c.wing_stiffness = Some(WingStiffness {
        eta: vec![0.0, 1.0],
        ei_nm2: vec![4.0e6, 1.0e6],
        gj_nm2: vec![3.0e6, 8.0e5],
    });
    let w = run(&c);
    let f = alder_core::fuselage::compute(&c, &w, None).unwrap();
    for k in f.cases.iter().filter(|k| k.plane == "vertical") {
        assert!(
            k.closure_force.abs() < 0.02 && k.closure_moment.abs() < 0.02,
            "{}: {} {}",
            k.label,
            k.closure_force,
            k.closure_moment
        );
    }
}

#[test]
fn compressibility_cases_follow_mach_and_altitude() {
    let mut c = base();
    c.speeds.mc = Some(0.30);
    c.speeds.md = Some(0.40);
    c.speeds.max_operating_altitude_m = Some(6000.0);
    c.compressibility = Some(constant_table(&c));
    let rigid = run(&base());
    let w = run(&c);
    // Sea level with constant data: the manoeuvre point at VD is the incompressible one.
    let d = case(&w, "D");
    assert_eq!(d.mach, Some(125.0 / 340.294));
    assert!((d.root.bending_nm - case(&rigid, "D").root.bending_nm).abs() < 1e-6);
    // At 6000 m, p/p0 = 0.46564: MD 0.40 allows 0.40 x 340.294 x sqrt(0.46564) = 92.88 m/s EAS.
    let high = case(&w, "D@19685ft");
    assert!((high.v_eas_ms - 92.88).abs() < 0.01, "{}", high.v_eas_ms);
    assert!((high.mach.unwrap() - 0.40).abs() < 1e-9);
    // VD reaches MD 0.40 where p/p0 = (125/136.118)^2 = 0.84333, about 4,650 ft.
    assert!(w
        .cases
        .iter()
        .any(|k| k.point.starts_with("D@46") && (k.v_eas_ms - 125.0).abs() < 1e-6));
    // Every case id is unique.
    let mut ids: Vec<&str> = w.cases.iter().map(|k| k.label.as_str()).collect();
    ids.sort_unstable();
    let n = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), n);
}

#[test]
fn section_moment_and_cl_max_at_mach_change_the_loads() {
    let mut c = base();
    let mut k = constant_table(&c);
    k.cm_ac = vec![-0.10; 2];
    c.compressibility = Some(k);
    let mut given = base();
    given.surfaces[0].cm_ac = Some(-0.10);
    let (w, g) = (run(&c), run(&given));
    assert!((case(&w, "D").tail_load_n - case(&g, "D").tail_load_n).abs() < 1e-9);
    // A lower CL max moves point A up the speed axis at the same load factor: V ~ 1 / sqrt(CL max).
    let mut k = constant_table(&c);
    k.cl_max_clean = vec![1.2; 2];
    c.compressibility = Some(k);
    let w = run(&c);
    let a = case(&w, "A");
    let a0 = case(&run(&base()), "A").clone();
    assert!((a.v_eas_ms - a0.v_eas_ms * (1.5_f64 / 1.2).sqrt()).abs() < 1e-6);
    assert!((a.n - a0.n).abs() < 1e-9);
}

#[test]
fn a_stiff_wing_is_the_rigid_wing_and_a_swept_flexible_one_washes_out() {
    let mut c = base();
    c.surfaces[0].sweep_le_deg = 25.0;
    let rigid = run(&c);
    let stiffness = |k: f64| {
        Some(WingStiffness {
            eta: vec![0.0, 1.0],
            ei_nm2: vec![2.0e6 * k, 5.0e5 * k],
            gj_nm2: vec![2.0e6 * k, 5.0e5 * k],
        })
    };
    c.wing_stiffness = stiffness(1e9);
    let stiff = run(&c);
    let (r, s) = (case(&rigid, "D"), case(&stiff, "D"));
    assert!((s.root.bending_nm / r.root.bending_nm - 1.0).abs() < 1e-6);
    // Bending an aft-swept wing up reduces the incidence outboard: the root bending moment falls, and
    // the lift still balances the weight.
    c.wing_stiffness = stiffness(1.0);
    let soft = run(&c);
    let s = case(&soft, "D");
    assert!(s.tip_incidence_change_deg < 0.0);
    assert!(
        s.root.bending_nm < 0.99 * r.root.bending_nm,
        "{}",
        s.root.bending_nm
    );
    assert!((s.wing_lift_n + s.tail_load_n - s.n * s.mass_kg * G0).abs() < 1e-6);
    // The redistribution carries no net force.
    let extra = s
        .components
        .iter()
        .find(|k| k.name.starts_with("aeroelastic"))
        .unwrap();
    assert!(extra.root.shear_n.abs() < 1e-6);
    // Twice as stiff, about half the change (first order).
    c.wing_stiffness = stiffness(20.0);
    let a = r.root.bending_nm - case(&run(&c), "D").root.bending_nm;
    c.wing_stiffness = stiffness(40.0);
    let b = r.root.bending_nm - case(&run(&c), "D").root.bending_nm;
    assert!((a / b - 2.0).abs() < 0.15, "{a} {b}");
}

#[test]
fn a_wing_past_divergence_is_an_error() {
    let mut c = base();
    c.surfaces[0].sweep_le_deg = 0.0;
    c.wing_stiffness = Some(WingStiffness {
        eta: vec![0.0, 1.0],
        ei_nm2: vec![1.0e8; 2],
        gj_nm2: vec![5.0e3; 2],
    });
    let vn = alder_core::vn::compute(&c).unwrap();
    let e = alder_core::wing::compute(&c, &vn).unwrap_err();
    assert!(e[0].message.contains("divergence"), "{e:?}");
}

#[test]
fn part_23_tail_loads_include_the_wing_case_balancing_loads() {
    let mut c = base();
    for p in &mut c.propulsion {
        p.max_continuous_thrust_n = Some(3000.0);
    }
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let t = alder_core::tail::compute(&c, &vn, &w).unwrap();
    let k = t
        .cases
        .iter()
        .find(|k| k.label.ends_with("balancing D+thrust (wing case)"))
        .unwrap();
    assert_eq!(k.total_n, case(&w, "D+thrust").tail_load_n);
}

/// 25.321(b): a tail slope ratio scales the gust increments and leaves the balancing loads and the
/// prescribed-acceleration manoeuvres alone.
#[test]
fn tail_slope_ratio_scales_the_tail_gust_increments_only() {
    let tail = |ratio: Vec<f64>| {
        let mut c = base();
        let mut k = constant_table(&c);
        k.tail_cl_alpha_ratio = ratio;
        c.compressibility = Some(k);
        let vn = alder_core::vn::compute(&c).unwrap();
        let w = alder_core::wing::compute(&c, &vn).unwrap();
        alder_core::tail::compute(&c, &vn, &w).unwrap()
    };
    let (plain, scaled) = (tail(Vec::new()), tail(vec![1.2; 2]));
    assert_eq!(plain.cases.len(), scaled.cases.len());
    let (mut gusts, mut others) = (0, 0);
    for (a, b) in plain.cases.iter().zip(&scaled.cases) {
        assert_eq!(a.label, b.label);
        assert!((b.balancing_n - a.balancing_n).abs() < 1e-9);
        if a.clause.contains("23.423") {
            assert!((b.increment_n - a.increment_n).abs() < 1e-9);
            others += 1;
        } else if a.clause.contains("gust") && a.increment_n != 0.0 {
            assert!(
                (b.increment_n - 1.2 * a.increment_n).abs() < 1e-6,
                "{}",
                a.label
            );
            assert!((b.total_n - (b.balancing_n + b.increment_n)).abs() < 1e-6);
            gusts += 1;
        }
    }
    assert!(gusts > 0 && others > 0);
}

/// 25.343(b)(1)(ii): the gust and turbulence increments of the zero-wing-fuel airplane at 85 %.
#[test]
fn zero_wing_fuel_gust_and_turbulence_at_85_percent() {
    use alder_core::contract::{MassGroup, ReserveFuel, Spanwise};
    let mut c = Contract::from_toml_str(include_str!(
        "../../../examples/transport_far25_flexible.toml"
    ))
    .unwrap();
    // A rigid airplane keeps the debug-build run short; the flexible rows are the same calls.
    c.flexible.clear();
    let i = c
        .mass
        .items
        .iter()
        .position(|it| it.group == MassGroup::Fuel)
        .unwrap();
    c.mass.items[i].spanwise = Some(Spanwise {
        surface: c.surfaces[0].name.clone(),
        eta_start: 0.1,
        eta_end: 0.6,
        pitch_radius_of_gyration_frac: None,
    });
    c.mass.items[i].position_m[1] = 0.0;
    let mut reserve = c.mass.items[i].clone();
    reserve.name = "reserve fuel".into();
    reserve.mass_kg = 500.0;
    reserve.variable = false;
    c.mass.items.push(reserve);
    c.structural_reserve_fuel = Some(ReserveFuel {
        items: vec!["reserve fuel".into()],
        minutes: 45.0,
    });
    let r = alder_core::fuel::compute(&c).unwrap();
    let mut dry = c.clone();
    dry.structural_reserve_fuel = None;
    for i in alder_core::fuel::wing_fuel_items(&c) {
        dry.mass.items[i].mass_kg = 0.0;
    }
    let turb = alder_core::turbulence::compute(&dry, false, true).unwrap();
    let want = turb.rows[0].channels[0].limit_increment;
    let got = r
        .increments
        .iter()
        .find(|k| k.method == "25.341(b) continuous turbulence")
        .unwrap();
    assert!((got.increment - 0.85 * want).abs() < 1e-9 * want.abs());
    let gust = alder_core::gust25::compute(&dry).unwrap();
    let got = r
        .increments
        .iter()
        .find(|k| k.method == "25.341(a) rigid")
        .unwrap();
    assert!((got.increment - 0.85 * gust.rows[0].response.dn).abs() < 1e-12);
}
