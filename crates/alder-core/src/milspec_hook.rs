//! MIL-A-8863C(AS) 3.14.2 arresting hook dynamic loads, Navy version (text read from the page image, printed p. 29).
//!
//! Computed: the stop load of the sudden extension from full up to full down as the airplane passes over the deck edge,
//! by an energy balance on the hook as a rigid body about its pivot, with your inertia, mass, travel, drive torque and
//! stop travel. The print numbers this paragraph 3.14.2.1, the same as the impact paragraph before it.
//!
//! **Not computable here:** 3.14.2.1 hook impact and bounce, and the 3.14.2.3 shock-absorber axial force. They follow
//! from the dynamics of the hook against the deck and the deck obstructions with the damper characteristics of
//! MIL-A-18717, which this specification only references and ALDER does not hold, together with the hook point and deck
//! contact behaviour, the airplane motion of 3.11.3.1 and 3.11.3.3, and the arresting forces.

use crate::units::G0;

/// Why the other hook loads are not produced; printed by the command.
pub const NOT_COMPUTABLE: &str = "3.14.2.1 hook impact and bounce and the 3.14.2.3 shock-absorber axial force are not computed: they need the MIL-A-18717 damper characteristics (not held by ALDER), a hook-to-deck and obstruction contact model and the arresting forces. Take them from your hook dynamic analysis or drop tests.";

#[derive(Clone, Copy, Debug)]
pub struct Input {
    /// Hook inertia about its pivot, kg m2.
    pub inertia_kgm2: f64,
    pub mass_kg: f64,
    /// Pivot to hook CG, m.
    pub cg_radius_m: f64,
    /// Hook angle below horizontal at full up and at full extension, degrees.
    pub up_deg: f64,
    pub down_deg: f64,
    /// Mean net torque driving the hook down (actuator or spring less damping), N m.
    pub drive_torque_nm: f64,
    /// Rotation over which the stop absorbs the motion, degrees.
    pub stop_travel_deg: f64,
    /// Stop efficiency: mean over peak torque, 0 to 1.
    pub stop_efficiency: f64,
    /// Perpendicular distance from the pivot to the stop, m.
    pub stop_arm_m: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StopLoad {
    pub energy_j: f64,
    pub speed_rad_s: f64,
    pub peak_torque_nm: f64,
    pub peak_force_n: Option<f64>,
}

pub fn sudden_extension(i: &Input) -> Result<StopLoad, String> {
    for (v, name) in [
        (i.inertia_kgm2, "--inertia-kgm2"),
        (i.mass_kg, "--mass-kg"),
        (i.cg_radius_m, "--cg-radius-m"),
        (i.stop_travel_deg, "--stop-travel-deg"),
        (i.stop_efficiency, "--stop-efficiency"),
    ] {
        if !(v.is_finite() && v > 0.0) {
            return Err(format!("{name} must be a positive number"));
        }
    }
    if i.stop_efficiency > 1.0 {
        return Err("--stop-efficiency must not exceed 1".into());
    }
    if i.stop_arm_m.is_some_and(|a| !(a.is_finite() && a > 0.0)) {
        return Err("--stop-arm-m must be a positive number".into());
    }
    if !(i.up_deg.is_finite() && i.down_deg.is_finite() && i.down_deg > i.up_deg) {
        return Err("--down-deg (below horizontal) must exceed --up-deg".into());
    }
    if !i.drive_torque_nm.is_finite() {
        return Err("--drive-torque-nm must be a number".into());
    }
    let (a, b) = (i.up_deg.to_radians(), i.down_deg.to_radians());
    let weight_arm = i.mass_kg * G0 * i.cg_radius_m;
    let energy = i.drive_torque_nm * (b - a) + weight_arm * (b.sin() - a.sin());
    if energy <= 0.0 {
        return Err("the hook does not reach full extension: gravity plus drive torque do no net work over the travel".into());
    }
    let travel = i.stop_travel_deg.to_radians();
    // Gravity and the drive keep working while the stop deflects.
    let total = energy + (i.drive_torque_nm + weight_arm * b.cos()).max(0.0) * travel;
    let torque = total / (i.stop_efficiency * travel);
    Ok(StopLoad {
        energy_j: energy,
        speed_rad_s: (2.0 * energy / i.inertia_kgm2).sqrt(),
        peak_torque_nm: torque,
        peak_force_n: i.stop_arm_m.map(|r| torque / r),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_energy_balance() {
        // 50 kg, CG 1 m, from horizontal to 90 deg down: gravity work m g r = 490.33 J; drive 100 N m * pi/2.
        let i = Input {
            inertia_kgm2: 80.0,
            mass_kg: 50.0,
            cg_radius_m: 1.0,
            up_deg: 0.0,
            down_deg: 90.0,
            drive_torque_nm: 100.0,
            stop_travel_deg: 5.0,
            stop_efficiency: 0.5,
            stop_arm_m: Some(0.2),
        };
        let r = sudden_extension(&i).unwrap();
        let e = 50.0 * G0 + 100.0 * std::f64::consts::FRAC_PI_2;
        assert!((r.energy_j - e).abs() < 1e-9);
        assert!((r.speed_rad_s - (2.0 * e / 80.0).sqrt()).abs() < 1e-12);
        let d = 5.0_f64.to_radians();
        // cos 90 = 0, so only the drive torque adds over the stop travel.
        let t = (e + 100.0 * d) / (0.5 * d);
        assert!((r.peak_torque_nm - t).abs() < 1e-6);
        assert!((r.peak_force_n.unwrap() - t / 0.2).abs() < 1e-6);
        assert!(sudden_extension(&Input { down_deg: 0.0, ..i }).is_err());
    }
}
