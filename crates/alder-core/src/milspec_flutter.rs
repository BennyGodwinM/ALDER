//! MIL-A-8870C(AS) (Navy version): the flutter margin envelope, balance-weight design loads and vibroacoustic factors.
//!
//! Read from the page images (printed pp. 3 to 9): 3.1.1 and Figure 1 (equivalent-airspeed margin of at least 15 percent at every
//! point of the VL/ML envelope, both at constant Mach number and, separately, at constant altitude), 3.1.1b and Figure 2
//! (damping coefficient `g` of at least 0.03 for any critical mode up to VL/ML), 3.1.2.2 (factor of safety 1.5 on aeroacoustic
//! pressure; scatter factor 2 on the vibroacoustic life exposure), 3.2.1.1.1.2 (balance-weight natural frequency at least twice the
//! highest flutter-mode frequency it must act on) and 3.2.1.1.1.3 (limit 100 g and repeated 60 g for 500 kilocycles normal to the
//! control surface plane; limit 50 g and repeated 30 g for 500 kilocycles in the other two directions).
//!
//! ALDER does not compute flutter. `envelope` computes the REQUIRED boundary from the limit envelope you give (altitude and Mach
//! of each VL/ML point) and, where you supply flutter results from your own analysis, the margin and pass/fail at each point.
//! Constant Mach: the same Mach number with 1.15 times the limit equivalent airspeed. Constant altitude: the same altitude, which
//! scales Mach number and equivalent airspeed together, so both are 1.15 times the limit values (the line from the origin in
//! Figure 1). Standard atmosphere, equivalent airspeed `Ve = M a sqrt(rho / rho0)` (incompressible definition).

use crate::atmosphere::{isa, RHO0};

/// Printed with every envelope result.
pub const NOTE: &str = "equivalent airspeed uses the standard atmosphere, Ve = M a sqrt(rho/rho0). ALDER does not compute flutter; the flutter columns are your own results.";

pub const MARGIN: f64 = 0.15;
pub const MIN_DAMPING: f64 = 0.03;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Point {
    pub label: String,
    pub altitude_m: f64,
    pub mach: f64,
    /// Your flutter equivalent airspeed (m/s) at this Mach number.
    pub flutter_eas_const_mach: Option<f64>,
    /// Your flutter Mach number at this altitude.
    pub flutter_mach_const_alt: Option<f64>,
    /// Lowest total damping g of the critical modes up to the required speed.
    pub damping_g: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Result {
    pub label: String,
    pub vl_eas_mps: f64,
    pub req_eas_const_mach_mps: f64,
    pub req_mach_const_alt: f64,
    pub req_eas_const_alt_mps: f64,
    pub margin_const_mach: Option<f64>,
    pub margin_const_alt: Option<f64>,
    pub damping_ok: Option<bool>,
    pub pass: Option<bool>,
}

pub fn eas(altitude_m: f64, mach: f64) -> f64 {
    let a = isa(altitude_m);
    mach * a.speed_of_sound_ms * (a.density_kgm3 / RHO0).sqrt()
}

pub fn envelope(points: &[Point]) -> std::result::Result<Vec<Result>, String> {
    if points.is_empty() {
        return Err(
            "the envelope has no points. Give the altitude and Mach number of each VL/ML point."
                .into(),
        );
    }
    let mut out = vec![];
    for p in points {
        if p.mach <= 0.0 || p.mach > 10.0 || p.altitude_m < 0.0 {
            return Err(format!("point '{}': the Mach number must be above 0 and at most 10, and the altitude 0 or more. Check the envelope file.", p.label));
        }
        let vl = eas(p.altitude_m, p.mach);
        let mc = p.flutter_eas_const_mach.map(|v| v / vl - 1.0);
        let ma = p.flutter_mach_const_alt.map(|m| m / p.mach - 1.0);
        let dok = p.damping_g.map(|g| g >= MIN_DAMPING);
        let mut parts = vec![];
        if let Some(m) = mc {
            parts.push(m >= MARGIN - 1e-12);
        }
        if let Some(m) = ma {
            parts.push(m >= MARGIN - 1e-12);
        }
        if let Some(d) = dok {
            parts.push(d);
        }
        out.push(Result {
            label: p.label.clone(),
            vl_eas_mps: vl,
            req_eas_const_mach_mps: (1.0 + MARGIN) * vl,
            req_mach_const_alt: (1.0 + MARGIN) * p.mach,
            req_eas_const_alt_mps: (1.0 + MARGIN) * vl,
            margin_const_mach: mc,
            margin_const_alt: ma,
            damping_ok: dok,
            pass: if parts.is_empty() {
                None
            } else {
                Some(parts.iter().all(|x| *x))
            },
        });
    }
    Ok(out)
}

/// Parse `label, altitude_m, mach [, flutter_eas_mps, flutter_mach, damping_g]`; blank or `-` cells are skipped.
pub fn parse_points(text: &str) -> std::result::Result<Vec<Point>, String> {
    let mut v = vec![];
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let c: Vec<&str> = line.split(',').map(str::trim).collect();
        if c.first().is_some_and(|x| x.eq_ignore_ascii_case("label")) {
            continue;
        }
        if c.len() < 3 {
            return Err(format!("line {}: needs label, altitude_m, mach (then optional flutter_eas_mps, flutter_mach, damping_g).", i + 1));
        }
        let num = |k: usize| -> std::result::Result<Option<f64>, String> {
            match c.get(k) {
                None => Ok(None),
                Some(s) if s.is_empty() || *s == "-" => Ok(None),
                Some(s) => s
                    .parse::<f64>()
                    .ok()
                    .filter(|x| crate::input::unusable(*x).is_none())
                    .map(Some)
                    .ok_or_else(|| format!("line {}: '{s}' is not a number.", i + 1)),
            }
        };
        for (k, name) in [(3, "flutter_eas_mps"), (4, "flutter_mach")] {
            if num(k)?.is_some_and(|x| x <= 0.0) {
                return Err(format!("line {}: {name} must be above 0.", i + 1));
            }
        }
        v.push(Point {
            label: c[0].to_string(),
            altitude_m: num(1)?.ok_or(format!("line {}: altitude_m is missing.", i + 1))?,
            mach: num(2)?.ok_or(format!("line {}: mach is missing.", i + 1))?,
            flutter_eas_const_mach: num(3)?,
            flutter_mach_const_alt: num(4)?,
            damping_g: num(5)?,
        });
    }
    Ok(v)
}

#[derive(Clone, Debug, PartialEq)]
pub struct BalanceLoads {
    pub normal_limit_n: f64,
    pub normal_repeated_n: f64,
    pub inplane_limit_n: f64,
    pub inplane_repeated_n: f64,
    pub repeated_cycles: f64,
    /// Minimum balance-weight natural frequency, Hz, if a flutter-mode frequency was given.
    pub min_weight_hz: Option<f64>,
}

/// 3.2.1.1.1.2 and 3.2.1.1.1.3 for a balance weight of `mass_kg`.
pub fn balance_weight(
    mass_kg: f64,
    flutter_mode_hz: Option<f64>,
) -> std::result::Result<BalanceLoads, String> {
    if mass_kg <= 0.0 {
        return Err("the balance-weight mass must be above 0 kg.".into());
    }
    let g = crate::units::G0;
    Ok(BalanceLoads {
        normal_limit_n: 100.0 * g * mass_kg,
        normal_repeated_n: 60.0 * g * mass_kg,
        inplane_limit_n: 50.0 * g * mass_kg,
        inplane_repeated_n: 30.0 * g * mass_kg,
        repeated_cycles: 500_000.0,
        min_weight_hz: flutter_mode_hz.map(|f| 2.0 * f),
    })
}

/// 3.1.2.2: design pressure (factor 1.5) and the exposure to demonstrate (scatter factor 2).
pub fn vibroacoustic(pressure_pa: f64, exposure_hours: f64) -> (f64, f64) {
    (1.5 * pressure_pa, 2.0 * exposure_hours)
}
/// What no `mil-*` flutter or vibration command does, and why.
pub const OUTSIDE: &str = "outside ALDER (it is a workflow tool, not a solver): the flutter solution itself (needs unsteady compressible aerodynamics and measured or computed modes), transonic aeroelasticity (3.2.1.5, needs transonic CFD or wind tunnel), panel flutter (3.2.1.4, needs local supersonic flow and panel in-plane stress; see AFFDL TR-67-140), whirl flutter (3.2.1.7, needs rotor and mount dynamics) and aeroservoelastic analysis (3.1.1.1, needs the flight control laws; alder mil-check compares margins you computed).";
