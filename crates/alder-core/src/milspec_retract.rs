//! MIL-A-8863C(AS) 3.14.1.2 extension and retraction loads and 3.14.1.3 braking wheels in the air, Navy version,
//! per landing gear leg (text read from the page image, printed p. 28).
//!
//! Every value is your program's data: the gear drag area, limit speed, take-off and landing load factors, moving mass,
//! actuation acceleration at maximum power, retraction rate, wheel inertia, rolling radius, stalling speed and brake
//! torque. The loads of 3.14.1.2 act separately and simultaneously "with the landing gear in all positions"; ALDER gives
//! their magnitudes and does not resolve them through the retraction geometry. Speeds are equivalent airspeeds taken at
//! sea-level density, and the wheel peripheral speed is taken equal to it.

use crate::units::G0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub gear_cda_m2: Option<f64>,
    pub limit_speed_ms: Option<f64>,
    pub gear_mass_kg: Option<f64>,
    pub n_max: Option<f64>,
    pub n_min: Option<f64>,
    /// Angular acceleration of the moving parts at maximum actuator power, rad/s2.
    pub accel_rad_s2: Option<f64>,
    /// Distance from the retraction pivot to the CG of the moving parts, m.
    pub cg_radius_m: Option<f64>,
    /// Inertia of the moving parts about the retraction pivot, kg m2.
    pub pivot_inertia_kgm2: Option<f64>,
    /// Maximum retraction or extension rate, rad/s.
    pub rate_rad_s: Option<f64>,
    /// Polar inertia of one wheel with tire and rotating brake parts, kg m2.
    pub wheel_inertia_kgm2: Option<f64>,
    pub rolling_radius_m: Option<f64>,
    /// Stalling speed in the take-off configuration, m/s EAS.
    pub vs_to_ms: Option<f64>,
    pub wheels: Option<u32>,
    /// Maximum static brake torque per wheel, N m.
    pub brake_torque_nm: Option<f64>,
    /// Natural frequency of the gear in the direction the brake torque twists or bends it, Hz.
    pub mode_hz: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Load {
    pub clause: &'static str,
    pub label: String,
    pub value: f64,
    pub unit: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Retraction {
    pub loads: Vec<Load>,
    /// Cases left out, each naming the missing inputs.
    pub not_computed: Vec<String>,
    pub assumptions: Vec<String>,
}

fn load(clause: &'static str, label: &str, value: f64, unit: &'static str) -> Load {
    Load {
        clause,
        label: label.into(),
        value,
        unit,
    }
}

/// Dynamic amplification of an undamped single mode under a constant torque held for `t_s` and then removed.
pub fn pulse_amplification(t_s: f64, mode_hz: f64) -> f64 {
    let x = t_s * mode_hz;
    if x >= 0.5 {
        2.0
    } else {
        2.0 * (std::f64::consts::PI * x).sin()
    }
}

pub fn compute(i: &Input) -> Result<Retraction, String> {
    let positive = [
        (i.gear_cda_m2, "--cda-m2"),
        (i.limit_speed_ms, "--limit-speed-ms"),
        (i.gear_mass_kg, "--gear-mass-kg"),
        (i.accel_rad_s2, "--accel-rad-s2"),
        (i.cg_radius_m, "--cg-radius-m"),
        (i.pivot_inertia_kgm2, "--pivot-inertia-kgm2"),
        (i.rate_rad_s, "--rate-rad-s"),
        (i.wheel_inertia_kgm2, "--wheel-inertia-kgm2"),
        (i.rolling_radius_m, "--rolling-radius-m"),
        (i.vs_to_ms, "--vs-ms"),
        (i.brake_torque_nm, "--brake-torque-nm"),
        (i.mode_hz, "--mode-hz"),
    ];
    for (v, name) in positive {
        if v.is_some_and(|x| !(x.is_finite() && x > 0.0)) {
            return Err(format!("{name} must be a positive number"));
        }
    }
    if i.wheels == Some(0) {
        return Err("--wheels must be at least 1".into());
    }
    let wheels = f64::from(i.wheels.unwrap_or(1));
    let mut loads = Vec::new();
    let mut not_computed = Vec::new();
    let missing = |items: &[(bool, &str)]| -> String {
        items
            .iter()
            .filter(|(present, _)| !present)
            .map(|(_, n)| *n)
            .collect::<Vec<_>>()
            .join(", ")
    };
    match (i.gear_cda_m2, i.limit_speed_ms) {
        (Some(cda), Some(v)) => loads.push(load(
            "3.14.1.2a",
            "aerodynamic drag on the gear at the limit speed",
            0.5 * crate::atmosphere::RHO0 * v * v * cda,
            "N",
        )),
        _ => not_computed.push(format!(
            "3.14.1.2a aerodynamic loads: needs {}",
            missing(&[
                (i.gear_cda_m2.is_some(), "--cda-m2"),
                (i.limit_speed_ms.is_some(), "--limit-speed-ms")
            ])
        )),
    }
    match (i.gear_mass_kg, i.n_max, i.n_min) {
        (Some(m), Some(hi), Some(lo)) => {
            if !(hi.is_finite() && lo.is_finite() && lo <= hi) {
                return Err("--n-min must not exceed --n-max".into());
            }
            loads.push(load(
                "3.14.1.2b",
                "inertia at the maximum limit load factor (down positive)",
                hi * m * G0,
                "N",
            ));
            loads.push(load(
                "3.14.1.2b",
                "inertia at the minimum limit load factor (down positive)",
                lo * m * G0,
                "N",
            ));
        }
        _ => not_computed.push(format!(
            "3.14.1.2b inertia loads: needs {}",
            missing(&[
                (i.gear_mass_kg.is_some(), "--gear-mass-kg"),
                (i.n_max.is_some(), "--n-max"),
                (i.n_min.is_some(), "--n-min")
            ])
        )),
    }
    match (i.gear_mass_kg, i.accel_rad_s2, i.cg_radius_m) {
        (Some(m), Some(a), Some(r)) => {
            loads.push(load(
                "3.14.1.2c",
                "tangential inertia force at the moving-parts CG",
                m * a * r,
                "N",
            ));
            // Without the inertia about the pivot, the point-mass value is a lower bound.
            let (jp, tag) = match i.pivot_inertia_kgm2 {
                Some(j) => (j, "torque about the retraction pivot"),
                None => (
                    m * r * r,
                    "torque about the pivot, point mass at the CG (low: give --pivot-inertia-kgm2)",
                ),
            };
            loads.push(load("3.14.1.2c", tag, jp * a, "N m"));
        }
        _ => not_computed.push(format!(
            "3.14.1.2c actuation acceleration: needs {}",
            missing(&[
                (i.gear_mass_kg.is_some(), "--gear-mass-kg"),
                (i.accel_rad_s2.is_some(), "--accel-rad-s2"),
                (i.cg_radius_m.is_some(), "--cg-radius-m")
            ])
        )),
    }
    let spin = match (i.vs_to_ms, i.rolling_radius_m) {
        (Some(vs), Some(r)) => Some(1.3 * vs / r),
        _ => None,
    };
    match (spin, i.wheel_inertia_kgm2, i.rate_rad_s) {
        (Some(w), Some(j), Some(rate)) => {
            loads.push(load("3.14.1.2d", "wheel spin at 1.3 Vs", w, "rad/s"));
            loads.push(load(
                "3.14.1.2d",
                "gyroscopic moment on the leg, all wheels",
                wheels * j * w * rate,
                "N m",
            ));
        }
        _ => not_computed.push(format!(
            "3.14.1.2d gyroscopic loads: needs {}",
            missing(&[
                (i.vs_to_ms.is_some(), "--vs-ms"),
                (i.rolling_radius_m.is_some(), "--rolling-radius-m"),
                (i.wheel_inertia_kgm2.is_some(), "--wheel-inertia-kgm2"),
                (i.rate_rad_s.is_some(), "--rate-rad-s")
            ])
        )),
    }
    match (spin, i.wheel_inertia_kgm2, i.brake_torque_nm) {
        (Some(w), Some(j), Some(t)) => {
            let stop = j * w / t;
            loads.push(load(
                "3.14.1.3",
                "brake torque reaction on the leg, all wheels (static)",
                wheels * t,
                "N m",
            ));
            loads.push(load("3.14.1.3", "wheel stopping time", stop, "s"));
            loads.push(load(
                "3.14.1.3",
                "kinetic energy absorbed per brake",
                0.5 * j * w * w,
                "J",
            ));
            match i.mode_hz {
                Some(f) => loads.push(load(
                    "3.14.1.3",
                    "torque reaction with the step response of one undamped mode (ESTIMATE)",
                    wheels * t * pulse_amplification(stop, f),
                    "N m",
                )),
                None => not_computed.push("3.14.1.3 dynamic response: the torque is applied instantaneously, so the static reaction is not the peak (an undamped mode can reach twice it); give --mode-hz for a one-mode estimate or run a dynamic analysis".into()),
            }
        }
        _ => not_computed.push(format!(
            "3.14.1.3 braking wheels in air: needs {}",
            missing(&[
                (i.vs_to_ms.is_some(), "--vs-ms"),
                (i.rolling_radius_m.is_some(), "--rolling-radius-m"),
                (i.wheel_inertia_kgm2.is_some(), "--wheel-inertia-kgm2"),
                (i.brake_torque_nm.is_some(), "--brake-torque-nm")
            ])
        )),
    }
    if loads.is_empty() {
        return Err(format!("nothing to compute. {}", not_computed.join("; ")));
    }
    Ok(Retraction {
        loads,
        not_computed,
        assumptions: vec![
            "3.14.1.2: magnitudes for one leg; the loads act separately and simultaneously in all gear positions, and their directions through the retraction geometry are yours to apply.".into(),
            "Gyroscopic moment I x spin x rate assumes the wheel axle is normal to the retraction axis (the largest value).".into(),
            "3.14.1.3: constant maximum static brake torque on a rigid wheel; speeds are EAS at sea level.".into(),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(r: &Retraction, label: &str) -> f64 {
        r.loads
            .iter()
            .find(|l| l.label.contains(label))
            .unwrap()
            .value
    }

    #[test]
    fn hand_values() {
        let r = compute(&Input {
            gear_cda_m2: Some(0.5),
            limit_speed_ms: Some(100.0),
            gear_mass_kg: Some(200.0),
            n_max: Some(2.0),
            n_min: Some(0.0),
            accel_rad_s2: Some(3.0),
            cg_radius_m: Some(0.8),
            pivot_inertia_kgm2: None,
            rate_rad_s: Some(0.4),
            wheel_inertia_kgm2: Some(2.0),
            rolling_radius_m: Some(0.4),
            vs_to_ms: Some(40.0),
            wheels: Some(2),
            brake_torque_nm: Some(5200.0),
            mode_hz: Some(20.0),
        })
        .unwrap();
        assert!((value(&r, "drag") - 3062.5).abs() < 1e-9);
        assert!((value(&r, "maximum limit") - 400.0 * G0).abs() < 1e-9);
        assert!((value(&r, "tangential") - 480.0).abs() < 1e-9);
        assert!((value(&r, "point mass") - 384.0).abs() < 1e-9);
        // spin 1.3 * 40 / 0.4 = 130 rad/s; gyro 2 wheels * 2 * 130 * 0.4 = 208; stop time 2 * 130 / 5200 = 0.05 s.
        assert!((value(&r, "gyroscopic") - 208.0).abs() < 1e-9);
        assert!((value(&r, "stopping time") - 0.05).abs() < 1e-12);
        assert!((value(&r, "kinetic") - 16_900.0).abs() < 1e-9);
        // 0.05 s is one period of 20 Hz: amplification 2.
        assert!((value(&r, "step response") - 20_800.0).abs() < 1e-9);
        assert!(r.not_computed.is_empty());
    }

    #[test]
    fn missing_inputs_are_named() {
        let e = compute(&Input::default()).unwrap_err();
        assert!(e.contains("--cda-m2") && e.contains("--brake-torque-nm"));
        let r = compute(&Input {
            gear_cda_m2: Some(1.0),
            limit_speed_ms: Some(10.0),
            ..Input::default()
        })
        .unwrap();
        assert!(r.not_computed.iter().any(|s| s.contains("--gear-mass-kg")));
        assert!((pulse_amplification(0.0125, 20.0) - 2.0_f64.sqrt()).abs() < 1e-12);
    }
}
