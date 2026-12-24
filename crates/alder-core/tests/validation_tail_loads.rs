//! Validation of the manoeuvring and balancing horizontal-tail load against flight measurements.
//! Summary and limits: `docs/src/validation/tail_loads.md`.
//!
//! Matheny, *Comparison between calculated and measured loads on wing and horizontal tail in pull-up maneuvers*,
//! NACA ARR L5H11 (Wartime Report L-193), 1945, NTRS 19930092473: Table I (aerodynamic parameters), Table II
//! (weights and geometry), Table III (how the tail load was measured and its accuracy), Figure 1 (airspeed and
//! elevator time histories) and Figures 2 to 4, 6, 8 and 9 (measured load factor and tail load increments).
//!
//! All numbers were read from the page images. The time histories are **digitised**: about 0.02 s, 0.1 g,
//! 100 lb (15 lb for the BT-9B) and 0.1 degree of elevator.

use alder_core::contract::{Contract, SurfaceKind};
use alder_core::milspec_pitch::{tail_load_increment_n, Airframe, Sample, ShortPeriod, STEP_S};
use alder_core::wing::balancing_tail_load;

const FT: f64 = 0.3048;
const LB: f64 = 4.448_221_615_260_5;
const PSF: f64 = LB / (FT * FT);
const SLUG_FT2: f64 = LB * FT;
const LB_MASS: f64 = 0.453_592_37;
/// Sea-level density, slug/ft3.
const RHO0: f64 = 0.002378;

struct Flight {
    name: &'static str,
    /// Table I: airplane lift slope, tail lift slope, downwash slope, tail efficiency, damping factor,
    /// elevator lift per radian, tail-off dCm/dalpha about the CG, tail moment per radian of elevator.
    a: f64,
    a_t: f64,
    deda: f64,
    eta: f64,
    k: f64,
    a_d: f64,
    cm_wb: f64,
    cm_td: f64,
    /// Table I: equivalent airspeed (mph) and density (slug/ft3).
    v_mph: f64,
    rho: f64,
    /// Table II: wing and tail area (ft2), wing and tail span (ft), weight (lb), tail length from the CG (ft),
    /// pitch inertia (slug ft2), CG (percent MAC).
    s: f64,
    st: f64,
    b: f64,
    bt: f64,
    w: f64,
    xt: f64,
    iy: f64,
    cg: f64,
    /// Figure 1: time (s), elevator from trim (deg, trailing edge up positive).
    elevator: &'static [(f64, f64)],
    /// Measured load factor increment, g.
    dn: &'static [(f64, f64)],
    /// Measured tail air load increment, lb, up positive.
    tail: &'static [(f64, f64)],
    /// Table III: stated accuracy of the tail load, lb.
    accuracy: f64,
}

#[rustfmt::skip]
const SB2C_6: Flight = Flight {
    name: "SB2C-1 dive 6",
    a: 4.50, a_t: 2.98, deda: 0.54, eta: 1.00, k: 1.1, a_d: 1.49, cm_wb: 0.480, cm_td: 0.55,
    v_mph: 320.0, rho: 0.001974,
    s: 423.0, st: 107.4, b: 50.0, bt: 19.04, w: 11_983.0, xt: 17.7, iy: 15_690.0, cg: 27.5,
    elevator: &[(1.0, 0.0), (1.2, 0.71), (1.4, 1.25), (1.6, 1.70), (1.8, 2.11), (2.0, 2.50), (2.2, 2.90),
        (2.4, 3.30), (2.5, 3.30), (2.6, 3.12), (2.7, 2.65), (2.8, 1.86), (3.0, 1.20), (3.2, 0.88), (3.4, 0.69),
        (3.6, 0.52), (3.8, 0.30), (4.0, 0.05)],
    dn: &[(1.25, 0.23), (1.5, 0.75), (2.0, 2.60), (2.25, 3.67), (2.5, 4.50), (2.7, 4.83), (3.0, 3.80),
        (3.25, 2.55), (3.5, 1.84)],
    tail: &[(1.75, 870.0), (2.0, 1400.0), (2.25, 1960.0), (2.5, 2700.0), (2.7, 3360.0), (2.8, 3250.0),
        (2.9, 2880.0), (3.0, 2460.0), (3.25, 1700.0), (3.5, 1270.0)],
    accuracy: 50.0,
};

#[rustfmt::skip]
const SB2C_10: Flight = Flight {
    name: "SB2C-1 dive 10",
    a: 4.50, a_t: 2.98, deda: 0.54, eta: 1.00, k: 1.1, a_d: 1.49, cm_wb: 0.456, cm_td: 0.55,
    v_mph: 400.0, rho: 0.001860,
    s: 423.0, st: 107.4, b: 50.0, bt: 19.04, w: 11_755.0, xt: 17.7, iy: 15_420.0, cg: 26.9,
    elevator: &[(1.0, 0.0), (1.2, 0.23), (1.4, 0.45), (1.6, 0.70), (1.8, 0.95), (2.0, 1.42), (2.1, 1.82),
        (2.2, 2.24), (2.3, 2.27), (2.4, 2.12), (2.5, 1.80), (2.6, 1.32), (2.8, 0.43), (3.0, 0.17), (3.4, 0.0)],
    dn: &[(1.5, 0.71), (2.0, 2.75), (2.25, 3.97), (2.5, 5.30), (2.6, 5.82), (2.7, 5.10), (2.9, 2.92),
        (3.25, 1.55)],
    tail: &[(1.5, 340.0), (1.75, 580.0), (2.0, 1215.0), (2.25, 1850.0), (2.5, 3000.0), (2.6, 3720.0),
        (2.7, 3600.0), (2.9, 2780.0), (3.25, 1280.0)],
    accuracy: 50.0,
};

#[rustfmt::skip]
const SB2C_11: Flight = Flight {
    name: "SB2C-1 dive 11",
    a: 4.50, a_t: 2.98, deda: 0.54, eta: 1.00, k: 1.1, a_d: 1.49, cm_wb: 0.468, cm_td: 0.55,
    v_mph: 324.0, rho: 0.001950,
    s: 423.0, st: 107.4, b: 50.0, bt: 19.04, w: 11_910.0, xt: 17.7, iy: 15_620.0, cg: 27.2,
    elevator: &[(1.0, 0.0), (1.2, 0.17), (1.4, 0.45), (1.6, 0.72), (1.8, 0.84), (2.0, 0.88), (2.4, 0.88),
        (2.6, 0.79), (2.7, 0.66), (2.8, 0.12), (2.9, -0.86), (3.0, -1.05), (3.1, -1.14), (3.2, -0.95),
        (3.4, -0.61), (3.6, -0.11), (3.8, 0.0)],
    dn: &[(1.5, 0.25), (2.0, 1.10), (2.3, 1.54), (2.6, 1.69), (2.75, 1.65), (3.25, -0.78), (3.6, -1.14)],
    tail: &[(1.75, 345.0), (2.0, 615.0), (2.3, 855.0), (2.7, 1230.0), (3.0, 1420.0), (3.1, 1150.0),
        (3.55, -1000.0)],
    accuracy: 50.0,
};

#[rustfmt::skip]
const P40K: Flight = Flight {
    name: "P-40K",
    a: 5.16, a_t: 3.04, deda: 0.70, eta: 1.02, k: 1.1, a_d: 1.85, cm_wb: 0.446, cm_td: 0.50,
    v_mph: 384.0, rho: 0.001988,
    s: 236.0, st: 48.6, b: 37.29, bt: 12.8, w: 8_140.0, xt: 16.15, iy: 8_790.0, cg: 30.6,
    elevator: &[(1.2, 0.0), (1.3, 0.30), (1.4, 0.71), (1.5, 1.15), (1.6, 1.60), (1.7, 1.80), (1.8, 1.86),
        (1.9, 1.88), (2.0, 1.85), (2.1, 1.81), (2.2, 1.79), (2.3, 1.72), (2.4, 1.55), (2.45, 1.40),
        (2.575, -1.04), (2.6, -1.91), (2.7, -2.60), (2.8, -2.49), (2.9, -2.21), (3.0, -1.95), (3.1, -1.73),
        (3.2, -1.53), (3.3, -1.38)],
    dn: &[(1.6, 0.71), (1.8, 1.87), (2.0, 3.00), (2.3, 4.00), (2.65, 4.57)],
    tail: &[(1.45, -170.0), (1.6, -30.0), (1.8, 535.0), (2.0, 1130.0), (2.3, 1560.0), (2.4, 1750.0),
        (2.55, 2390.0), (2.63, 2580.0), (2.7, 2425.0)],
    accuracy: 50.0,
};

#[rustfmt::skip]
const XP51_10: Flight = Flight {
    name: "XP-51 flight 10",
    a: 5.38, a_t: 3.44, deda: 0.56, eta: 0.83, k: 1.1, a_d: 1.82, cm_wb: 0.289, cm_td: 0.50,
    v_mph: 316.0, rho: 0.001259,
    s: 233.2, st: 41.96, b: 37.03, bt: 13.18, w: 7_575.0, xt: 15.95, iy: 6_870.0, cg: 26.3,
    elevator: &[(0.0, 0.0), (0.1, -0.15), (0.3, -0.28), (0.5, 0.0), (0.6, 0.66), (0.7, 2.29), (0.8, 4.24),
        (0.9, 4.72), (0.98, 4.60), (1.05, 3.40), (1.1, 2.62), (1.15, 1.52), (1.2, 0.0), (1.25, -2.30),
        (1.3, -2.54), (1.35, -3.10), (1.4, -3.16), (1.45, -2.57), (1.5, -1.40), (1.55, 0.0), (1.65, 0.67),
        (1.75, 0.30), (1.9, 0.87), (2.0, 0.50), (2.1, 0.0)],
    dn: &[(0.7, 0.29), (0.9, 2.09), (1.0, 3.60), (1.1, 4.92), (1.2, 6.07), (1.25, 6.13), (1.4, 4.91),
        (1.6, 2.18), (1.9, 0.94)],
    tail: &[(0.6, -310.0), (0.7, -385.0), (0.8, -245.0), (0.9, 240.0), (1.0, 960.0), (1.1, 1850.0),
        (1.2, 2630.0), (1.25, 2680.0), (1.3, 2470.0), (1.4, 1680.0), (1.6, 380.0), (1.9, -360.0)],
    accuracy: 150.0,
};

#[rustfmt::skip]
const BT9B: Flight = Flight {
    name: "BT-9B",
    a: 4.67, a_t: 2.83, deda: 0.42, eta: 0.81, k: 1.25, a_d: 1.56, cm_wb: 0.176, cm_td: 0.59,
    v_mph: 146.0, rho: 0.001988,
    s: 248.0, st: 49.0, b: 42.0, bt: 13.0, w: 4_667.0, xt: 15.24, iy: 4_987.0, cg: 21.3,
    elevator: &[(0.5, 0.0), (1.65, 12.74), (3.45, 13.55), (3.6, 0.0)],
    dn: &[(1.0, 0.30), (1.25, 0.90), (1.5, 1.55), (1.75, 2.22), (2.2, 2.74), (2.5, 2.61), (3.0, 2.20)],
    tail: &[(0.75, -74.0), (0.9, -84.0), (1.25, 7.0), (1.5, 190.0), (1.75, 335.0), (2.0, 490.0), (2.25, 558.0),
        (2.5, 533.0), (2.75, 493.0), (3.0, 463.0)],
    accuracy: 50.0,
};

const FLIGHTS: [&Flight; 6] = [&SB2C_6, &SB2C_10, &SB2C_11, &P40K, &XP51_10, &BT9B];

impl Flight {
    /// The report's reference chord, S/b (its moment coefficient is moment * b / (q S^2)), ft.
    fn chord(&self) -> f64 {
        self.s / self.b
    }
    fn q_psf(&self) -> f64 {
        let v = self.v_mph * 5280.0 / 3600.0;
        0.5 * RHO0 * v * v
    }
    /// Tail-off lift slope.
    fn a_wb(&self) -> f64 {
        self.a - self.eta * self.a_t * self.st / self.s * (1.0 - self.deda)
    }
    /// CG behind the wing-body aerodynamic centre that the wind-tunnel dCm/dalpha implies, ft.
    fn cg_aft_ac_ft(&self) -> f64 {
        self.chord() * self.cm_wb / self.a_wb()
    }

    /// The report's data as ALDER derivatives (NACA Report 759, equations 4 to 8, which L5H11 uses): the pitch
    /// rate part of the tail damping goes with sqrt(eta), the downwash-lag part with eta.
    fn airframe(&self) -> Airframe {
        let ratio = self.st / self.s;
        let arm = self.xt / self.chord();
        let tail = self.eta * self.a_t * ratio;
        let damping = -2.0 * self.a_t * ratio * arm * arm;
        Airframe {
            area_m2: self.s * FT * FT,
            chord_m: self.chord() * FT,
            mass_kg: self.w * LB_MASS,
            iyy_kgm2: self.iy * SLUG_FT2,
            cl_alpha: self.a,
            cl_delta: -self.a_d * self.eta * ratio,
            cm_alpha: self.cm_wb - tail * arm * (1.0 - self.deda),
            cm_q: damping * self.eta.sqrt() * self.k,
            cm_alpha_dot: damping * self.eta * self.deda,
            cm_delta: self.eta
                * ratio
                * (self.a_d * arm + self.cm_td * (self.st / self.bt) / self.chord()),
        }
    }

    fn response(&self) -> Vec<Sample> {
        let d = |t: f64| interp(self.elevator, t).to_radians();
        let end = self
            .dn
            .iter()
            .chain(self.tail)
            .fold(0.0_f64, |m, p| m.max(p.0));
        self.model().response(&d, end + 0.1)
    }

    fn v_true_fps(&self) -> f64 {
        self.v_mph * 5280.0 / 3600.0 * (RHO0 / self.rho).sqrt()
    }

    fn model(&self) -> ShortPeriod {
        ShortPeriod::new(&self.airframe(), self.q_psf() * PSF, self.v_true_fps() * FT)
    }

    /// CG behind the wing aerodynamic centre that ALDER takes (25 percent of the reference chord), ft.
    fn cg_aft_quarter_ft(&self) -> f64 {
        (self.cg - 25.0) / 100.0 * self.chord()
    }

    /// ALDER's tail load increment, lb, with the CG `aft_ft` behind the wing(-body) aerodynamic centre.
    fn tail_load(&self, x: &Sample, aft_ft: f64) -> f64 {
        tail_load_increment_n(
            x.dn,
            x.qdot_rad_s2,
            self.w * LB,
            self.iy * SLUG_FT2,
            aft_ft * FT,
            (self.xt + aft_ft) * FT,
        ) / LB
    }
}

/// Linear in the table, held at its ends.
fn interp(table: &[(f64, f64)], t: f64) -> f64 {
    let k = table
        .partition_point(|p| p.0 <= t)
        .clamp(1, table.len() - 1);
    let ((t0, a), (t1, b)) = (table[k - 1], table[k]);
    a + (b - a) * ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
}

fn largest(v: impl Iterator<Item = f64>) -> f64 {
    v.fold(f64::MIN, f64::max)
}

fn pct(value: f64, reference: f64) -> f64 {
    100.0 * (value - reference) / reference
}

/// The report's equation 11a: `alpha'' + K1 alpha' + K2 alpha = K3 delta` (delta trailing edge down).
fn equation_11a(f: &Flight) -> (f64, f64, f64) {
    let v = f.v_true_fps();
    let m = f.w / 32.174;
    let ky2 = f.iy / m;
    let xt = -f.xt;
    let head = f.rho * v / (2.0 * m);
    let tail = f.a_t * f.st * xt * xt / ky2 * f.eta;
    let k1 = head * (tail * (f.k / f.eta.sqrt() + f.deda) + f.a * f.s);
    // dCm/dalpha is referred to S/b, so S^2/b is the area times the reference chord.
    let k2 = -head
        * v
        * (f.cm_wb * f.s * f.s / (ky2 * f.b)
            + f.a_t * f.eta * f.st * xt / ky2
                * ((1.0 - f.deda) - f.a * f.k / f.eta.sqrt() * f.rho * f.s * xt / (2.0 * m)));
    let k3 = head
        * v
        * (f.a_d * f.eta * f.st * xt / ky2
            - f.cm_td * f.eta * f.st * f.st / (f.bt * ky2)
            - f.a_t * f.a_d * f.k * f.eta * f.eta / f.eta.sqrt() * f.rho * xt * xt * f.st * f.st
                / (2.0 * m * ky2));
    (k1, k2, k3)
}

/// ALDER's short-period model, fed the converted data, is the report's equation of motion.
#[test]
fn short_period_is_the_reports_equation_of_motion() {
    for f in FLIGHTS {
        let (k1, k2, k3) = equation_11a(f);
        let m = f.model();
        let (wn, zeta) = m.frequency_damping();
        // Steady angle of attack per radian: nose-up (ALDER) is trailing edge up (report).
        let alpha = m.steady_per_delta().1;
        println!(
            "{}: K1 {k1:.3} / {:.3}, K2 {k2:.3} / {:.3}, alpha per delta {:.3} / {alpha:.3}",
            f.name,
            2.0 * zeta * wn,
            wn * wn,
            -k3 / k2,
        );
        assert!(pct(2.0 * zeta * wn, k1).abs() < 0.5, "{} K1", f.name);
        assert!(pct(wn * wn, k2).abs() < 0.5, "{} K2", f.name);
        assert!(pct(alpha, -k3 / k2).abs() < 0.5, "{} K3", f.name);
    }
}

/// A contract with a straight wing and tail of the flight's areas whose wing aerodynamic centre (ALDER takes the
/// quarter chord) is `aft_ft` ahead of the CG and whose tail quarter chord is `xt` behind it. Returns the CG station.
fn contract(f: &Flight, aft_ft: f64) -> (Contract, f64) {
    let mut c = Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml"))
        .expect("example");
    let cg = 10.0;
    let set = |s: &mut alder_core::contract::Surface, area: f64, span: f64, x_ac: f64| {
        s.area_m2 = area * FT * FT;
        s.span_m = span * FT;
        s.taper = 1.0;
        s.sweep_le_deg = 0.0;
        s.root_le_m[0] = (x_ac - 0.25 * area / span) * FT;
    };
    for s in &mut c.surfaces {
        match s.kind {
            SurfaceKind::Wing => set(s, f.s, f.b, cg - aft_ft),
            SurfaceKind::Htail => set(s, f.st, f.bt, cg + f.xt),
            _ => {}
        }
    }
    (c, cg * FT)
}

/// ALDER's balancing tail load increment, lb, for the load factor increment `dn`.
fn balancing_lb(f: &Flight, aft_ft: f64, dn: f64) -> f64 {
    let (c, cg) = contract(f, aft_ft);
    let load = |n: f64| {
        balancing_tail_load(&c, 0.0, cg, f.w * LB_MASS, n, f.v_mph * 0.447_04)
            .expect("wing and tail")
    };
    (load(dn) - load(0.0)) / LB
}

/// The balancing load ALDER computes at the measured peak load factor, against the tail load measured at that
/// instant. No elevator history and no dynamics enter. The measurement also holds the pitch-inertia load, which at
/// a load-factor peak acts upward, so the balancing part alone should come out somewhat below it.
#[test]
fn balancing_tail_load_at_the_measured_peak_load_factor() {
    // (flight, difference in percent with the wind-tunnel moment, with the wing aerodynamic centre at 25 percent)
    let expected = [
        (&SB2C_6, -9.8, -79.7),
        (&SB2C_10, -8.3, -83.4),
        (&SB2C_11, -9.4, -81.6),
        (&P40K, -50.1, -68.5),
        (&XP51_10, -62.5, -91.2),
        (&BT9B, -64.2, -134.2),
    ];
    for (f, tunnel_pct, quarter_pct) in expected {
        let (t, dn) =
            f.dn.iter()
                .copied()
                .fold((0.0, f64::MIN), |m, p| if p.1 > m.1 { p } else { m });
        let measured = interp(f.tail, t);
        let tunnel = balancing_lb(f, f.cg_aft_ac_ft(), dn);
        let quarter = balancing_lb(f, f.cg_aft_quarter_ft(), dn);
        println!(
            "{}: t {t} dn {dn} measured {measured:.0} +/- {} lb, tunnel moment {tunnel:.0} ({:+.1}%), 25% chord {quarter:.0} ({:+.1}%)",
            f.name,
            f.accuracy,
            pct(tunnel, measured),
            pct(quarter, measured),
        );
        assert!(
            (pct(tunnel, measured) - tunnel_pct).abs() < 2.0,
            "{}",
            f.name
        );
        assert!(
            (pct(quarter, measured) - quarter_pct).abs() < 2.0,
            "{}",
            f.name
        );
    }
}

/// The fuselage-moment input as a user gives it: the wing stays at its quarter chord and `aero.body_dcm_dcl` is
/// the wind-tunnel forward movement of the aerodynamic centre, in chords. The balancing load is then the "tunnel
/// moment" one. `body_cm0` cancels in an increment from 1 g and is zero here.
#[test]
fn the_body_input_reproduces_the_tunnel_moment() {
    // (flight, aero.body_dcm_dcl, difference from the measured balancing-instant tail load, percent)
    let expected = [
        (&SB2C_6, 0.0906, -9.8),
        (&SB2C_10, 0.0908, -8.3),
        (&SB2C_11, 0.0907, -9.4),
        (&P40K, 0.0338, -50.1),
        (&XP51_10, 0.0431, -62.5),
        (&BT9B, 0.0769, -64.2),
    ];
    for (f, dcm_dcl, difference) in expected {
        let k = (f.cg_aft_ac_ft() - f.cg_aft_quarter_ft()) / f.chord();
        println!("{}: body_dcm_dcl {k:.4}", f.name);
        assert!((k - dcm_dcl).abs() < 5e-4, "{}: {k}", f.name);
        let (mut c, cg) = contract(f, f.cg_aft_quarter_ft());
        let a = c.aero.as_mut().expect("example");
        a.body_cm0 = Some(0.0);
        a.body_dcm_dcl = Some(k);
        let (t, dn) =
            f.dn.iter()
                .copied()
                .fold((0.0, f64::MIN), |m, p| if p.1 > m.1 { p } else { m });
        let load = |n: f64| {
            balancing_tail_load(&c, 0.0, cg, f.w * LB_MASS, n, f.v_mph * 0.447_04)
                .expect("wing and tail")
        };
        let lb = (load(dn) - load(0.0)) / LB;
        assert!(
            (lb - balancing_lb(f, f.cg_aft_ac_ft(), dn)).abs() < 0.1,
            "{}",
            f.name
        );
        let measured = interp(f.tail, t);
        assert!((pct(lb, measured) - difference).abs() < 2.0, "{}", f.name);
    }
}

struct Peaks {
    /// Largest load factor increment.
    dn: f64,
    /// Largest up tail load increment, lb: wind-tunnel moment, wing aerodynamic centre at 25 percent chord.
    up: f64,
    up_quarter: f64,
    /// Root-mean-square differences over the measured points: load factor (g), tail load (lb).
    rms_dn: f64,
    rms_tail: f64,
}

fn peaks(f: &Flight) -> Peaks {
    let r = f.response();
    let at = |t: f64| r[(t / STEP_S).round() as usize];
    let tunnel = f.cg_aft_ac_ft();
    let end = f.tail.iter().fold(0.0_f64, |m, p| m.max(p.0));
    let window = &r[..(end / STEP_S) as usize];
    let rms = |points: &[(f64, f64)], model: &dyn Fn(&Sample) -> f64| {
        let sum: f64 = points.iter().map(|p| (model(&at(p.0)) - p.1).powi(2)).sum();
        (sum / points.len() as f64).sqrt()
    };
    Peaks {
        dn: largest(window.iter().map(|x| x.dn)),
        up: largest(window.iter().map(|x| f.tail_load(x, tunnel))),
        up_quarter: largest(window.iter().map(|x| f.tail_load(x, f.cg_aft_quarter_ft()))),
        rms_dn: rms(f.dn, &|x| x.dn),
        rms_tail: rms(f.tail, &|x| f.tail_load(x, tunnel)),
    }
}

/// The measured elevator through ALDER's short-period model and `tail_load_increment_n`, against the measured
/// load factor and tail load. The tolerances are the agreement obtained.
#[test]
fn pull_ups_from_the_measured_elevator() {
    // (flight, peak dn, peak up tail load, peak up with the 25 percent wing aerodynamic centre: percent)
    let expected = [
        (&SB2C_6, -0.2, 9.0, -59.1),
        (&SB2C_10, -15.4, -6.8, -68.7),
        (&SB2C_11, -18.3, -0.5, -34.5),
        (&P40K, 81.9, 46.8, 15.9),
        (&XP51_10, -14.6, -12.0, -35.3),
        (&BT9B, 13.9, -52.0, -100.0),
    ];
    for (f, dn_pct, up_pct, quarter_pct) in expected {
        let p = peaks(f);
        let dn = largest(f.dn.iter().map(|x| x.1));
        let up = largest(f.tail.iter().map(|x| x.1));
        println!(
            "{}: dn {:.2} / {dn} ({:+.1}%), tail {:.0} / {up} ({:+.1}%), 25% chord {:.0} ({:+.1}%), rms {:.2} g {:.0} lb",
            f.name,
            p.dn,
            pct(p.dn, dn),
            p.up,
            pct(p.up, up),
            p.up_quarter,
            pct(p.up_quarter, up),
            p.rms_dn,
            p.rms_tail,
        );
        assert!((pct(p.dn, dn) - dn_pct).abs() < 2.0, "{} dn", f.name);
        assert!((pct(p.up, up) - up_pct).abs() < 2.0, "{} up", f.name);
        assert!(
            (pct(p.up_quarter, up) - quarter_pct).abs() < 2.0,
            "{} 25%",
            f.name
        );
    }
}

/// `tail_load_increment_n` (moment equilibrium) against the report's equations 13 and 14 (tail angle of attack),
/// both along ALDER's motion. They differ by the elevator's own section moment, which ALDER's equilibrium leaves
/// out, and by the fuselage share of the damping (`K` - 1) and the elevator-lift share of the flight path, which
/// the two treat differently.
#[test]
fn moment_equilibrium_against_the_reports_tail_angle_of_attack() {
    for f in FLIGHTS {
        let r = f.response();
        let v = f.v_true_fps();
        let m = f.w / 32.174;
        let end = f.tail.iter().fold(0.0_f64, |e, p| e.max(p.0));
        let (mut worst, mut peak) = (0.0_f64, 0.0_f64);
        for k in 1..(end / STEP_S) as usize {
            let alpha_dot = (r[k + 1].alpha_rad - r[k - 1].alpha_rad) / (2.0 * STEP_S);
            let delta = -interp(f.elevator, k as f64 * STEP_S).to_radians();
            let alpha_t = r[k].alpha_rad
                * (1.0 - f.deda + f.a * f.rho * f.s * f.xt / (2.0 * m * f.eta.sqrt()))
                + alpha_dot * f.xt / v * (f.deda + 1.0 / f.eta.sqrt())
                + f.a_d / f.a_t * delta;
            let eq13 = f.a_t * alpha_t * f.eta * f.q_psf() * f.st;
            // Elevator section moment over the arm between the aerodynamic centres, nose up positive.
            let camber = -f.cm_td * delta * f.eta * f.q_psf() * f.st * (f.st / f.bt)
                / (f.xt + f.cg_aft_ac_ft());
            let ours = f.tail_load(&r[k], f.cg_aft_ac_ft()) + camber;
            worst = worst.max((ours - eq13).abs());
            peak = peak.max(eq13.abs());
        }
        println!("{}: worst {worst:.0} lb of a peak {peak:.0} lb", f.name);
        assert!(worst < 45.0, "{}: {worst} of {peak}", f.name);
    }
}
