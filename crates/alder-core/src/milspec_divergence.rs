//! MIL-A-8870C(AS) (Navy version): static torsional divergence ESTIMATE of a cantilever wing by strip theory.
//!
//! Read from the page images (printed pp. 3, 18, 19 and 43): 3.1.1a (equivalent-airspeed margin of at least 15 percent over
//! VL/ML), 4.2.1.2 (divergence analyses of wings, stabilizers, fins and other surfaces, with and without stores near the tip,
//! with compressibility corrections where applicable) and 6.5.13 (definition). The specification gives no method.
//!
//! ALDER's choice: `(GJ θ')' + q c e a θ = 0`, `θ(0) = 0`, `GJ θ'(L) = 0`, with `e` the distance of the aerodynamic centre
//! AHEAD of the elastic axis. `y`, chord and `e` are measured along and normal to the elastic axis. Between stations
//! chord, `e` and `GJ^(1/4)` are linear: exact for a straight taper of similar sections (`GJ` as chord^4), and never
//! above a straight line in `GJ`, which would overstate the divergence speed between sparse stations. Linear finite elements
//! (tridiagonal stiffness, lumped aerodynamic moment); the lowest positive dynamic pressure is found by bisection on the number
//! of negative pivots of `K - q A` (Sturm count). Aft sweep gets no credit: it lowers the dynamic pressure normal to the axis
//! and adds bending wash-out, both of which raise the divergence speed. Forward sweep is refused.

use crate::atmosphere::RHO0;
use serde::Deserialize;

pub const MARGIN: f64 = 0.15;
/// Prandtl-Glauert is not used at or above this Mach number.
pub const MAX_PG_MACH: f64 = 0.8;
/// What the strip estimate leaves out.
pub const NOTE: &str = "rigid root, torsion only, no tip loss (use a lift slope that reflects finite span), no stores or pylons (4.2.1.2a and b), no heating (4.2.1.2f), no credit for aft sweep. Surfaces, leading edges and doors named in 4.2.1.2 each need their own run or analysis.";
const ELEMENTS: usize = 2000;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Station {
    pub y_m: f64,
    pub chord_m: f64,
    /// Aerodynamic centre ahead of the elastic axis, m (negative: behind).
    pub e_m: f64,
    pub gj_nm2: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WingInput {
    pub name: String,
    /// Positive aft. Negative (forward) sweep is refused.
    #[serde(default)]
    pub sweep_deg: f64,
    /// Section lift-curve slope per radian (incompressible if `limit_mach` is given).
    pub lift_slope_per_rad: f64,
    /// Limit speed VL, equivalent airspeed, m/s.
    pub limit_speed_eas_mps: f64,
    /// ML: applies Prandtl-Glauert at 1.15 ML to the lift-curve slope.
    #[serde(default)]
    pub limit_mach: Option<f64>,
    pub station: Vec<Station>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DivergenceResult {
    /// `None`: the aerodynamic moment never twists the wing nose-up, so there is no torsional divergence.
    pub q_pa: Option<f64>,
    pub eas_mps: Option<f64>,
    pub required_eas_mps: f64,
    /// V_D / V_L - 1.
    pub margin: Option<f64>,
    pub lift_slope_used: f64,
    pub pass: bool,
}

pub fn parse(text: &str) -> Result<WingInput, String> {
    crate::input::check_toml(text)?;
    toml::from_str(text).map_err(|e| format!("the wing file is not valid: {e}"))
}

pub fn divergence(w: &WingInput) -> Result<DivergenceResult, String> {
    if w.sweep_deg < 0.0 {
        return Err(format!(
            "'{}' has {} degrees of forward sweep. Forward sweep makes bending add nose-up incidence (wash-in), which lowers the divergence speed sharply; a torsion-only strip estimate would be unconservative. Use a coupled bending-torsion aeroelastic analysis.",
            w.name, -w.sweep_deg
        ));
    }
    if w.sweep_deg >= 75.0 || !w.sweep_deg.is_finite() {
        return Err("sweep_deg must be from 0 to below 75 (aft).".into());
    }
    if !(w.lift_slope_per_rad > 0.0 && w.lift_slope_per_rad.is_finite()) {
        return Err("lift_slope_per_rad must be above 0.".into());
    }
    if !(w.limit_speed_eas_mps > 0.0 && w.limit_speed_eas_mps.is_finite()) {
        return Err("limit_speed_eas_mps must be above 0.".into());
    }
    let s = &w.station;
    if s.len() < 2 || s[0].y_m != 0.0 {
        return Err("give at least two stations, the first at the clamped root y_m = 0 and the last at the tip.".into());
    }
    for (i, p) in s.iter().enumerate() {
        let ok = p.chord_m > 0.0 && p.gj_nm2 > 0.0 && p.e_m.is_finite() && p.y_m.is_finite();
        if !ok
            || !p.chord_m.is_finite()
            || !p.gj_nm2.is_finite()
            || (i > 0 && p.y_m <= s[i - 1].y_m)
        {
            return Err(format!(
                "station {}: y_m must increase, chord_m and gj_nm2 must be above 0.",
                i + 1
            ));
        }
    }
    let lift_slope = match w.limit_mach {
        None => w.lift_slope_per_rad,
        Some(m) => {
            // Highest Mach of the 1.15 margin; q_D falls with Mach, so this covers the constant-Mach case too.
            let m = (1.0 + MARGIN) * m;
            if !(m > 0.0 && m < MAX_PG_MACH) {
                return Err(format!(
                    "1.15 ML = {m:.2}: the Prandtl-Glauert correction is not used at Mach {MAX_PG_MACH} and above (transonic and supersonic aerodynamics are outside ALDER). Give the lift-curve slope from your aerodynamics at that Mach number and remove limit_mach."
                ));
            }
            w.lift_slope_per_rad / (1.0 - m * m).sqrt()
        }
    };
    let q = lowest_q(s, lift_slope);
    let eas = q.map(|q| (2.0 * q / RHO0).sqrt());
    let required = (1.0 + MARGIN) * w.limit_speed_eas_mps;
    Ok(DivergenceResult {
        q_pa: q,
        eas_mps: eas,
        required_eas_mps: required,
        margin: eas.map(|v| v / w.limit_speed_eas_mps - 1.0),
        lift_slope_used: lift_slope,
        pass: eas.is_none_or(|v| v >= required - 1e-9),
    })
}

/// Lowest positive eigenvalue q of `K θ = q A θ`, or `None` if `A` has no positive entry.
fn lowest_q(s: &[Station], a0: f64) -> Option<f64> {
    let span = s[s.len() - 1].y_m;
    // Per free node: diagonal of K, coupling to the previous node, aerodynamic weight A.
    let (mut k, mut off, mut a) = (vec![0.0], vec![0.0], vec![0.0]);
    for pair in s.windows(2) {
        let (p, r) = (pair[0], pair[1]);
        let n = ((ELEMENTS as f64 * (r.y_m - p.y_m) / span).ceil() as usize).max(8);
        let h = (r.y_m - p.y_m) / n as f64;
        let moment =
            |t: f64| (p.chord_m + t * (r.chord_m - p.chord_m)) * (p.e_m + t * (r.e_m - p.e_m)) * a0;
        for j in 0..n {
            let t = |i: usize| i as f64 / n as f64;
            let (g0, g1) = (p.gj_nm2.sqrt().sqrt(), r.gj_nm2.sqrt().sqrt());
            let ke = (g0 + (j as f64 + 0.5) / n as f64 * (g1 - g0)).powi(4) / h;
            let last = k.len() - 1;
            k[last] += ke;
            a[last] += 0.5 * h * moment(t(j));
            off.push(-ke);
            k.push(ke);
            a.push(0.5 * h * moment(t(j + 1)));
        }
    }
    // Drop the clamped root node.
    let (k, off, a) = (&k[1..], &off[1..], &a[1..]);
    if !a.iter().any(|x| *x > 0.0) {
        return None;
    }
    let negative_pivots = |q: f64| {
        let mut count = 0;
        let mut d = 1.0;
        for i in 0..k.len() {
            let coupling = if i == 0 { 0.0 } else { off[i] * off[i] / d };
            d = k[i] - q * a[i] - coupling;
            if d == 0.0 {
                d = -f64::MIN_POSITIVE;
            }
            if d < 0.0 {
                count += 1;
            }
        }
        count
    };
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    while negative_pivots(hi) == 0 {
        lo = hi;
        hi *= 2.0;
        if !hi.is_finite() {
            return None;
        }
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if negative_pivots(mid) == 0 {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo <= 1e-12 * hi {
            break;
        }
    }
    Some(0.5 * (lo + hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uniform(e_m: f64) -> WingInput {
        let st = |y_m| Station {
            y_m,
            chord_m: 2.0,
            e_m,
            gj_nm2: 1.0e6,
        };
        WingInput {
            name: "uniform".into(),
            sweep_deg: 0.0,
            lift_slope_per_rad: 5.5,
            limit_speed_eas_mps: 100.0,
            limit_mach: None,
            station: vec![st(0.0), st(6.0)],
        }
    }

    fn closed_form(e: f64) -> f64 {
        (std::f64::consts::PI / (2.0 * 6.0)).powi(2) * 1.0e6 / (e * 2.0 * 5.5)
    }

    #[test]
    fn uniform_wing_matches_closed_form() {
        let r = divergence(&uniform(0.2)).unwrap();
        let q = r.q_pa.unwrap();
        assert!((q / closed_form(0.2) - 1.0).abs() < 1e-6, "{q}");
        let v = (2.0 * q / 1.225).sqrt();
        assert!((r.eas_mps.unwrap() - v).abs() < 1e-9);
        assert!((r.required_eas_mps - 115.0).abs() < 1e-9);
        assert_eq!(r.pass, v >= 115.0);
        // Intermediate stations on the same uniform wing change nothing.
        let mut w = uniform(0.2);
        w.station.insert(
            1,
            Station {
                y_m: 1.7,
                ..w.station[0]
            },
        );
        assert!((divergence(&w).unwrap().q_pa.unwrap() / q - 1.0).abs() < 1e-6);
    }

    #[test]
    fn no_divergence_with_the_aerodynamic_centre_behind_the_axis() {
        let r = divergence(&uniform(-0.2)).unwrap();
        assert_eq!(r.q_pa, None);
        assert!(r.pass);
        assert_eq!(divergence(&uniform(0.0)).unwrap().q_pa, None);
    }

    #[test]
    fn mixed_offset_takes_the_lowest_positive_root() {
        // e negative inboard, positive outboard: a positive root exists and is above the all-positive one.
        let mut w = uniform(0.2);
        w.station[0].e_m = -0.1;
        let q = divergence(&w).unwrap().q_pa.unwrap();
        assert!(q > closed_form(0.2), "{q}");
    }

    #[test]
    fn mach_correction_and_refusals() {
        let mut w = uniform(0.2);
        w.limit_mach = Some(0.5);
        let r = divergence(&w).unwrap();
        let pg = 1.0 / (1.0f64 - 0.575 * 0.575).sqrt();
        assert!((r.lift_slope_used - 5.5 * pg).abs() < 1e-12);
        assert!((r.q_pa.unwrap() / (closed_form(0.2) / pg) - 1.0).abs() < 1e-6);
        w.limit_mach = Some(0.8);
        assert!(divergence(&w).unwrap_err().contains("outside ALDER"));
        w.limit_mach = None;
        w.sweep_deg = -10.0;
        assert!(divergence(&w).unwrap_err().contains("forward sweep"));
        w.sweep_deg = 30.0;
        assert!((divergence(&w).unwrap().q_pa.unwrap() / closed_form(0.2) - 1.0).abs() < 1e-6);
        w.station[0].y_m = 1.0;
        assert!(divergence(&w).is_err());
    }
}
