//! International Standard Atmosphere (ISO 2533:1975 / ICAO Doc 7488), geopotential altitude to
//! 32 km: troposphere, isothermal layer to 20 km, then +1 K/km to 32 km. Dry air.

const R: f64 = 287.052_87; // J/(kg K), specific gas constant for dry air
const GAMMA: f64 = 1.4;
const G0: f64 = 9.806_65;
const T0: f64 = 288.15;
const P0: f64 = 101_325.0;

/// Sea-level standard density (kg/m3).
pub const RHO0: f64 = 1.225;
/// Sea-level standard speed of sound (m/s).
pub const A0: f64 = 340.294;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Isa {
    pub temperature_k: f64,
    pub pressure_pa: f64,
    pub density_kgm3: f64,
    pub speed_of_sound_ms: f64,
}

/// Standard atmosphere at geopotential altitude `h_m` (clamped to 0..=32000 m).
pub fn isa(h_m: f64) -> Isa {
    let h = h_m.clamp(0.0, 32_000.0);
    // Layers: (base altitude, base temperature, lapse rate K/m).
    let (h1, t1, p1) = {
        let t11 = T0 - 0.0065 * 11_000.0;
        let p11 = P0 * (t11 / T0).powf(G0 / (R * 0.0065));
        (11_000.0, t11, p11)
    };
    let (t, p) = if h <= h1 {
        let t = T0 - 0.0065 * h;
        (t, P0 * (t / T0).powf(G0 / (R * 0.0065)))
    } else if h <= 20_000.0 {
        (t1, p1 * (-G0 * (h - h1) / (R * t1)).exp())
    } else {
        let p20 = p1 * (-G0 * (20_000.0 - h1) / (R * t1)).exp();
        let t = t1 + 0.001 * (h - 20_000.0);
        (t, p20 * (t / t1).powf(-G0 / (R * 0.001)))
    };
    Isa {
        temperature_k: t,
        pressure_pa: p,
        density_kgm3: p / (R * t),
        speed_of_sound_ms: (GAMMA * R * t).sqrt(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Reference values: ICAO Doc 7488 / ISO 2533 standard atmosphere table.
    fn close(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs(), "{a} vs {b}");
    }

    #[test]
    fn sea_level() {
        let s = isa(0.0);
        close(s.density_kgm3, 1.225, 1e-4);
        close(s.pressure_pa, 101_325.0, 1e-9);
        close(s.speed_of_sound_ms, 340.294, 1e-4);
    }

    #[test]
    fn three_km() {
        let s = isa(3000.0);
        close(s.temperature_k, 268.65, 1e-6);
        close(s.pressure_pa, 70_121.0, 2e-4);
        close(s.density_kgm3, 0.909_25, 3e-4);
    }

    #[test]
    fn tropopause_and_stratosphere() {
        let s = isa(11_000.0);
        close(s.temperature_k, 216.65, 1e-6);
        close(s.pressure_pa, 22_632.0, 2e-4);
        close(s.density_kgm3, 0.363_92, 3e-4);
        close(isa(20_000.0).pressure_pa, 5_474.9, 3e-4);
        close(isa(32_000.0).pressure_pa, 868.02, 3e-4);
    }
}
