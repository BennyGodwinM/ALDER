//! MIL-A-8861B(AS) 3.3.1 (printed p. 15): rolling acceleration and check of the roll, against hand
//! calculations. Rectangular wing b = 20 m, c = 1.5 m, S = 30 m^2, aileron 0.6..1.0 of the
//! semi-span, Cl_delta = 0.16/rad, Cl_p = -0.5, 20 deg stop, 15 deg at VA = 110 m/s, VF = 95 m/s.
//!
//! By hand, per wing, with q the dynamic pressure and d the aileron deflection (rad):
//! * section lift slope `a_d = Cl_delta S b / (2 int c y dy) = 96 / 96 = 1`;
//! * aileron lift `q a_d d c (10 - 6) = 6 q d`, its moment `0.5 q S b Cl_delta d = 48 q d`;
//! * damping lift of the steady roll held by `d_p`: `kappa = 48 d_p / 500`, lift
//!   `kappa q int c y dy = 7.2 q d_p`, moment `48 q d_p`;
//! * bending at the aileron's inboard station (y = 6): aileron `12 q d`, damping `9.984 q d_p`.
use alder_core::contract::{Aileron, CertBasis, Contract, SurfaceKind};
use alder_core::milspec::{self, MilClass};
use alder_core::rolling::{
    mil_manoeuvres, mil_roll_transients, roll_inertia, MilRoll, MilRollTransient,
};
use alder_core::wing::WingLoads;

const RHO0: f64 = 1.225;

fn contract(pods: &[(f64, f64)]) -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml")).unwrap();
    c.aircraft.cert_basis = CertBasis::None;
    c.aircraft.cert_amendment = None;
    for s in c.surfaces.iter_mut() {
        if s.kind == SurfaceKind::Wing {
            s.taper = 1.0;
            s.sweep_le_deg = 0.0;
            s.span_m = 20.0;
            s.area_m2 = 30.0;
        }
    }
    c.aileron = Some(Aileron {
        section_cm_delta_per_rad: Some(-0.5),
        eta_start: 0.6,
        eta_end: 1.0,
        max_deflection_deg: 20.0,
        max_deflection_va_deg: Some(15.0),
        cl_delta_per_rad: 0.16,
        cl_p: -0.5,
    });
    for &(y, kg) in pods {
        let mut pod = c.mass.items[0].clone();
        pod.name = format!("pod {y}");
        pod.spanwise = None;
        pod.mass_kg = kg;
        pod.position_m = [8.0, y, 0.0];
        c.mass.items.push(pod);
    }
    c
}

fn wing(c: &Contract) -> WingLoads {
    let vn = milspec::vn(c, MilClass::Vf, &milspec::limits(MilClass::Vf), None).unwrap();
    alder_core::wing::compute(c, &vn).unwrap()
}

fn find<'a>(t: &'a [MilRollTransient], speed: &str, what: &str) -> &'a MilRollTransient {
    t.iter()
        .find(|k| {
            k.label.contains(&format!("/ {speed}, n = 1 "))
                && k.label.contains(&format!(", {what}"))
        })
        .unwrap_or_else(|| panic!("{speed} {what}"))
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "{a} != {b}");
}

#[test]
fn initiation_and_check_match_the_hand_calculation() {
    let c = contract(&[(4.0, 500.0), (-4.0, 500.0)]);
    let w = wing(&c);
    let opt = MilRoll::for_class(MilClass::Vf);
    let t = mil_roll_transients(&c, &w, opt).unwrap();
    let m = mil_manoeuvres(&c, &w, opt).unwrap();
    // three instants per (speed, load factor): the steady roll and these two
    assert_eq!(t.len(), 2 * m.len());
    let cond = &alder_core::loading::conditions(&c)[0];
    let i = roll_inertia(&c, cond).unwrap();
    close(i.right.first, 500.0 * 4.0);
    close(i.right.second, 500.0 * 16.0);
    let steady = m
        .iter()
        .find(|k| k.label.starts_with(&format!("{} / VD, n = 1 ", cond.name)))
        .unwrap();
    let (v, ss, sm) = (steady.v_eas_ms, steady.sym_shear_n, steady.sym_mx_nm);
    let q = 0.5 * RHO0 * v * v;
    let d = 15f64.to_radians();

    let a = find(&t, "VD", "initiation");
    let p_dot = 2.0 * 48.0 * q * d / i.ixx_kgm2;
    close(a.roll_rate_rad_s, 0.0);
    close(a.aileron_deg, 15.0);
    close(a.roll_accel_rad_s2.unwrap(), p_dot);
    close(a.root_shear_increment_n, 6.0 * q * d);
    close(a.root_mx_increment_nm, 48.0 * q * d);
    close(a.bending_airload_at_aileron_nm, 12.0 * q * d);
    close(a.down_aileron_wing.0, ss + 6.0 * q * d - p_dot * 2000.0);
    close(a.down_aileron_wing.1, sm + 48.0 * q * d - p_dot * 8000.0);
    close(a.other_wing.0, ss - 6.0 * q * d + p_dot * 2000.0);
    close(a.other_wing.1, sm - 48.0 * q * d + p_dot * 8000.0);
    close(a.torsion_increment_nm.unwrap(), q * d * 9.0 * (0.15 - 0.5));

    // Check: roll rate still that of 15 deg, control 15 deg the other way.
    let k = find(&t, "VD", "check");
    let p_dot = 2.0 * 96.0 * q * d / i.ixx_kgm2;
    close(k.roll_rate_rad_s, steady.roll_rate_rad_s);
    close(k.roll_accel_rad_s2.unwrap(), p_dot);
    close(k.root_shear_increment_n, 13.2 * q * d);
    close(k.root_mx_increment_nm, 96.0 * q * d);
    close(k.bending_airload_at_aileron_nm, 21.984 * q * d);
    close(k.down_aileron_wing.0, ss + 13.2 * q * d - p_dot * 2000.0);
    close(k.down_aileron_wing.1, sm + 96.0 * q * d - p_dot * 8000.0);
    close(k.other_wing.1, sm - 96.0 * q * d + p_dot * 8000.0);
    close(
        k.torsion_increment_nm.unwrap(),
        q * d * (9.0 * (0.15 - 0.5) + 1.62),
    );
    // The steady bending at that station is the difference, 12 - 9.984, not the sum.
    close(steady.bending_increment_at_aileron_nm, 2.016 * q * d);
}

#[test]
fn below_va_the_stop_is_used() {
    let c = contract(&[]);
    let w = wing(&c);
    let opt = MilRoll::for_class(MilClass::Vf);
    let t = mil_roll_transients(&c, &w, opt).unwrap();
    let k = find(&t, "VF", "check");
    assert_eq!(k.clause, "MIL-A-8861B(AS) 3.3.2");
    close(k.aileron_deg, 20.0);
    let q = 0.5 * RHO0 * 95.0 * 95.0;
    close(k.root_mx_increment_nm, 96.0 * q * 20f64.to_radians());
    close(find(&t, "VC", "check").aileron_deg, 15.0);
}

#[test]
fn check_uses_full_control_when_the_roll_rate_is_capped() {
    // Cl_delta ten times larger: the steady roll is held at 270 deg/s with less than full control.
    let mut c = contract(&[]);
    c.aileron.as_mut().unwrap().cl_delta_per_rad = 1.6;
    let w = wing(&c);
    let opt = MilRoll::for_class(MilClass::Vf);
    let t = mil_roll_transients(&c, &w, opt).unwrap();
    let k = find(&t, "VD", "check");
    let v = k.v_eas_ms;
    let q = 0.5 * RHO0 * v * v;
    let p = 270f64.to_radians();
    close(k.roll_rate_rad_s, p);
    let d = 15f64.to_radians();
    // deflection that holds 270 deg/s: p b / 2V = Cl_delta d_p / |Cl_p|
    let d_p = p * 20.0 / (2.0 * v) * 0.5 / 1.6;
    assert!(d_p < d);
    close(k.root_mx_increment_nm, 480.0 * q * (d + d_p));
}

#[test]
fn unequal_wings_are_checked_with_the_aileron_down_on_each_side() {
    let opt = MilRoll::for_class(MilClass::Vf);
    let run = |y: f64| {
        let c = contract(&[(y, 400.0)]);
        mil_roll_transients(&c, &wing(&c), opt).unwrap()
    };
    let (r, l) = (run(4.0), run(-4.0));
    let sym = {
        let c = contract(&[]);
        mil_roll_transients(&c, &wing(&c), opt).unwrap()
    };
    assert_eq!(r.len(), 2 * sym.len());
    // mirroring the airplane changes no extreme
    let extreme = |t: &[MilRollTransient]| {
        t.iter()
            .flat_map(|k| [k.down_aileron_wing.1, k.other_wing.1])
            .fold((0.0f64, 0.0f64), |(lo, hi), x| (lo.min(x), hi.max(x)))
    };
    let (a, b) = (extreme(&r), extreme(&l));
    close(a.0, b.0);
    close(a.1, b.1);
}

#[test]
fn no_vf_is_said() {
    let mut c = contract(&[]);
    c.speeds.vf_eas_ms = None;
    assert!(alder_core::rolling::mil_roll_notes(&c)
        .iter()
        .any(|n| n.contains("3.3.2 landing-approach roll not computed")));
}
