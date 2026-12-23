//! The Mach correction of the gust, turbulence and pitch manoeuvre analyses (ALDER issue 291). With a
//! `[compressibility]` table that multiplies the slopes by a constant, every result must equal that of the
//! same airplane with the low-speed slopes multiplied by the same numbers; the interpolation in Mach and
//! the limit at MC and MD are checked by hand. These are hand and consistency checks, not comparisons with
//! test data. The data are synthetic.

use alder_core::contract::{Compressibility, Contract, PitchControl};
use alder_core::{gust25, gustlat, pitch, turbulence, vn, wing};

/// Wing and tail slope factors of the constant tables.
const RW: f64 = 1.25;
const RT: f64 = 1.2;

fn load(text: &str) -> Contract {
    let mut c = Contract::from_toml_str(text).unwrap();
    // one loading condition keeps the run short
    for it in c.mass.items.iter_mut() {
        it.variable = false;
    }
    // VB given, so that the speeds do not depend on the slope.
    c.speeds.vb_eas_ms = Some(120.0);
    c.speeds.mc = None;
    c.speeds.md = None;
    // No altitude beyond those already analysed.
    c.speeds.max_operating_altitude_m = Some(c.speeds.design_altitude_m);
    c
}

fn table(c: &Contract, mach: [f64; 2], wing: [f64; 2], tail: [f64; 2]) -> Compressibility {
    let a = c.aero.as_ref().unwrap();
    Compressibility {
        mach: mach.to_vec(),
        cl_alpha_per_rad: wing.iter().map(|r| r * a.cl_alpha_per_rad).collect(),
        cl_max_clean: vec![a.cl_max_clean; 2],
        cl_max_neg: Vec::new(),
        cm_ac: Vec::new(),
        ac_frac: Vec::new(),
        tail_cl_alpha_ratio: tail.to_vec(),
    }
}

fn constant(c: &Contract) -> Compressibility {
    table(c, [0.0, 0.9], [RW; 2], [RT; 2])
}

fn close(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{what}: {a} {b}");
}

/// The pitch example with the tail slope given, as is and with the two factors put into the slopes.
fn pitch_pair() -> (Contract, Contract) {
    let mut c = load(include_str!("../../../examples/transport_far25_pitch.toml"));
    let lg = c.longitudinal.as_mut().unwrap();
    lg.htail_lift_slope_per_rad = Some(4.0);
    lg.downwash_gradient = None;
    let mut comp = c.clone();
    comp.compressibility = Some(constant(&c));
    let mut slopes = c;
    slopes.aero.as_mut().unwrap().cl_alpha_per_rad *= RW;
    slopes
        .longitudinal
        .as_mut()
        .unwrap()
        .htail_lift_slope_per_rad = Some(4.0 * RT);
    (comp, slopes)
}

#[test]
fn dynamic_gust_and_turbulence_use_the_slopes_at_mach_number() {
    let (comp, slopes) = pitch_pair();
    let (a, b) = (
        gust25::compute(&comp).unwrap(),
        gust25::compute(&slopes).unwrap(),
    );
    assert_eq!(a.rows.len(), b.rows.len());
    for (x, y) in a.rows.iter().zip(&b.rows) {
        close(x.response.dn, y.response.dn, "closed form");
    }
    assert_eq!(a.dynamic.len(), b.dynamic.len());
    for (x, y) in a.dynamic.iter().zip(&b.dynamic) {
        assert_eq!(x.channels.len(), y.channels.len());
        for (p, q) in x.channels.iter().zip(&y.channels) {
            close(p.flexible.peak(), q.flexible.peak(), p.flexible.name);
        }
    }
    let t = turbulence::compute(&comp, false, false).unwrap();
    let u = turbulence::compute(&slopes, false, false).unwrap();
    for (x, y) in t.rows.iter().zip(&u.rows) {
        for (p, q) in x.channels.iter().zip(&y.channels) {
            close(p.limit_increment, q.limit_increment, p.name);
        }
    }
    assert!(t
        .assumptions
        .iter()
        .any(|s| s.starts_with("Mach correction")));
}

#[test]
fn lateral_gust_uses_the_fin_and_wing_slopes_at_mach_number() {
    let mut c = load(include_str!(
        "../../../examples/transport_far25_lateral.toml"
    ));
    c.rudder.as_mut().unwrap().cl_alpha_per_rad = Some(3.0);
    let mut comp = c.clone();
    comp.compressibility = Some(constant(&c));
    let mut slopes = c.clone();
    slopes.aero.as_mut().unwrap().cl_alpha_per_rad *= RW;
    slopes.rudder.as_mut().unwrap().cl_alpha_per_rad = Some(3.0 * RT);
    let (a, b) = (
        gustlat::compute(&comp).unwrap(),
        gustlat::compute(&slopes).unwrap(),
    );
    assert_eq!(a.rows.len(), b.rows.len());
    for (x, y) in a.rows.iter().zip(&b.rows) {
        for (p, q) in x.channels.iter().zip(&y.channels) {
            close(p.result.peak(), q.result.peak(), p.result.name);
        }
    }
    let low = gustlat::compute(&c).unwrap();
    let fin = |r: &gustlat::LatResult| {
        r.rows
            .iter()
            .flat_map(|x| &x.channels)
            .filter(|ch| ch.result.name == "fin_shear")
            .map(|ch| ch.result.peak())
            .fold(0.0, f64::max)
    };
    assert!(fin(&a) > 1.05 * fin(&low), "{} {}", fin(&a), fin(&low));
}

fn control() -> PitchControl {
    PitchControl {
        max_deflection_deg: 25.0,
        max_deflection_nose_down_deg: Some(15.0),
        deflection_va_deg: None,
        deflection_vc_deg: None,
        deflection_vd_deg: None,
        max_rate_deg_s: None,
        cm_delta_per_rad: 1.5,
        cm_alpha_per_rad: -1.2,
        cm_q_per_rad: -20.0,
        cl_alpha_per_rad: Some(5.5),
        cl_delta_per_rad: Some(-0.3),
        mistrim: None,
        system_input: None,
    }
}

fn manoeuvres(c: &Contract) -> pitch::PitchLoads {
    let v = vn::compute(c).unwrap();
    let w = wing::compute(c, &v).unwrap();
    pitch::compute(c, &v, &w).unwrap()
}

#[test]
fn pitch_manoeuvres_scale_the_derivatives_with_mach_number() {
    let mut c = load(include_str!("../../../examples/transport_far25_pitch.toml"));
    c.pitch_control = Some(control());
    c.speeds.va_eas_ms = Some(110.0);
    let mut comp = c.clone();
    comp.compressibility = Some(constant(&c));
    let mut scaled = c;
    let p = scaled.pitch_control.as_mut().unwrap();
    p.cl_alpha_per_rad = Some(5.5 * RW);
    p.cm_alpha_per_rad = -1.2 * RW;
    p.cl_delta_per_rad = Some(-0.3 * RT);
    p.cm_delta_per_rad = 1.5 * RT;
    p.cm_q_per_rad = -20.0 * RT;
    let (a, b) = (manoeuvres(&comp), manoeuvres(&scaled));
    assert_eq!(a.manoeuvres.len(), b.manoeuvres.len());
    for (x, y) in a.manoeuvres.iter().zip(&b.manoeuvres) {
        close(x.max_up.tail_load_n, y.max_up.tail_load_n, &x.clause);
        close(x.max_down.tail_load_n, y.max_down.tail_load_n, &x.clause);
        close(
            x.pitch_accel_max_rad_s2,
            y.pitch_accel_max_rad_s2,
            &x.clause,
        );
    }
}

/// `M = V_EAS / (a0 sqrt(p/p0))`, sea-level speed of sound 340.294 m/s, standard troposphere.
fn mach(v: f64, h_m: f64) -> f64 {
    let t = 1.0 - 2.25577e-5 * h_m;
    v / (340.294 * t.powf(5.25588).sqrt())
}

#[test]
fn the_slope_is_interpolated_at_the_mach_number_and_held_at_mc_and_md() {
    let mut c = load(include_str!("../../../examples/transport_far25.toml"));
    c.compressibility = Some(table(&c, [0.0, 0.8], [1.0, 1.5], [1.0, 1.0]));
    let a0 = c.aero.as_ref().unwrap().cl_alpha_per_rad;
    let s: f64 = c.surfaces[0].area_m2;
    // Slope behind a closed-form row: q = rho S a H / (2 pi m).
    let slope = |c: &Contract, label: &str| {
        let r = gust25::compute(c).unwrap();
        let row = r.rows.into_iter().find(|x| x.label == label).unwrap();
        let rho = alder_core::atmosphere::isa(row.altitude_m).density_kgm3;
        let h_m = row.response.h_ft * 0.3048;
        let a = row.response.q * 2.0 * std::f64::consts::PI * row.mass_kg / (rho * s * h_m);
        (a, row.v_eas_ms, row.altitude_m)
    };
    for label in ["C", "D"] {
        let (a, v, h) = slope(&c, label);
        let want = a0 * (1.0 + 0.5 * mach(v, h).min(0.8) / 0.8);
        assert!((a - want).abs() < 1e-3 * want, "{label}: {a} {want}");
    }
    // Above MC (MD for point D) the slope stays at MC (MD).
    c.speeds.mc = Some(0.3);
    c.speeds.md = Some(0.4);
    let (a, v, h) = slope(&c, "C");
    assert!(mach(v, h) > 0.3);
    close(a, a0 * (1.0 + 0.5 * 0.3 / 0.8), "C at MC");
    let (a, v, h) = slope(&c, "D");
    assert!(mach(v, h) > 0.4);
    close(a, a0 * 1.25, "D at MD");
}
