//! MIL-A-8870C(AS) (Navy version): vibroacoustic exposure time (3.1.2.1) and a single-mode sonic fatigue ESTIMATE.
//!
//! Read from the page images (printed pp. 4, 21, 22 and 44):
//! - 3.1.2.1: cumulative exposure consistent with the planned service life and utilization spectra of MIL-A-8866 and the mission
//!   profiles for all speeds up to VL/ML; in addition 30 s at maximum power in launch position on the shipboard catapult, 30 s
//!   behind a raised jet blast deflector (JBD) when in position for the next launch, 15 min per 50 flight hours of ground runs
//!   at maximum power and 15 min per 50 flight hours of hush house operations at maximum power.
//! - 3.1.2.2: factor of safety 1.5 on aeroacoustic pressures; scatter factor 2 on the service life exposure.
//! - 4.2.2.4 and 4.2.2.4.1: sonic fatigue analyses with that factor of safety; life predictions use the time exposure with a
//!   scatter factor of 2, random-amplitude S-N data in preference to converted constant-amplitude data, and notches. The methods
//!   are guidance in AFFDL TR-74-112.
//! - 4.2.2.6d: with fewer than three data samples, a minimum margin of 3.5 dB on the environment.
//! - 6.5.33: sound pressure level re 2e-5 N/m^2.
//!
//! The specification prescribes the factors and times, not a response method. ALDER's choice (an ESTIMATE, not AFFDL TR-74-112):
//! Miles' single-mode response `stress_rms = K sqrt((pi/2) fn Q W(fn)) * s0`, narrow-band Gaussian response with Rayleigh
//! distributed peaks at `fn` cycles per second, Miner's sum with `N = C / S^b` (S in MPa).

use serde::Deserialize;

pub const PRESSURE_FACTOR: f64 = 1.5;
pub const SCATTER_FACTOR: f64 = 2.0;
/// 6.5.33 reference pressure, Pa.
pub const P_REF: f64 = 2.0e-5;
/// 4.2.2.6d margin when there are fewer than three data samples.
pub const FEW_SAMPLES_DB: f64 = 3.5;

/// The four specific conditions of 3.1.2.1, in clause order.
pub const PRESCRIBED: [&str; 4] = ["catapult", "jbd", "ground-run", "hush-house"];

/// Warning when no flight condition is given to `alder mil-exposure`.
pub const NO_FLIGHT_WARNING: &str = "no flight conditions given. 3.1.2.1 also needs the exposure of the service usage and mission profiles up to VL/ML: add --condition <name>=<hours>.";
/// ALDER's choices in the exposure times.
pub const EXPOSURE_NOTE: &str = "ground-run and hush-house time is pro rata of flight hours; without --jbd one wait behind the JBD is counted per catapult launch (both ALDER choices). The times of different conditions are not added, their noise levels differ.";
/// Heading of every sonic fatigue result, after the panel name.
pub const SONIC_METHOD: &str = "(MIL-A-8870C(AS) 4.2.2.4, Navy version). Miles single-mode response and Rayleigh-peak Miner sum are ALDER's method, not prescribed by the specification (it refers to AFFDL TR-74-112).";
/// What the sonic fatigue estimate leaves out.
pub const SONIC_NOTE: &str = "one mode, linear response, flat spectrum near fn. Not included: other modes, mean stress, temperature, in-plane loads and combined environments (4.2.2.4.1d), nonlinear panel stiffening. Levels and S-N data are yours; qualify by test (4.3.7).";

/// One `<name>=<service-life hours>` flight condition.
pub fn parse_condition(v: &str) -> Result<(String, f64), String> {
    let (name, hours) = v
        .rsplit_once('=')
        .filter(|(name, _)| !name.is_empty())
        .ok_or("--condition needs <name>=<service-life hours>")?;
    let hours = hours
        .parse()
        .map_err(|_| format!("--condition needs a number, not '{hours}'"))?;
    Ok((name.to_string(), hours))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Service {
    pub flight_hours: f64,
    pub catapult_launches: u32,
    /// Waits behind a raised JBD; `None` takes one per catapult launch (ALDER assumption).
    pub jbd_exposures: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Exposure {
    pub name: String,
    pub clause: &'static str,
    pub basis: String,
    /// Service-life exposure, hours (no scatter factor).
    pub hours: f64,
}

impl Exposure {
    pub fn demonstration_hours(&self) -> f64 {
        SCATTER_FACTOR * self.hours
    }
}

/// Cumulative exposure per condition. `flight` holds the user's flight conditions (name, service-life hours) per the
/// MIL-A-8866 usage. Ground and hush-house time is pro rata of flight hours (not rounded up to whole 50 h blocks).
pub fn exposure(service: Service, flight: &[(String, f64)]) -> Result<Vec<Exposure>, String> {
    if !(service.flight_hours > 0.0 && service.flight_hours.is_finite()) {
        return Err("the service life flight hours must be above 0.".into());
    }
    let jbd = service.jbd_exposures.unwrap_or(service.catapult_launches);
    let run_hours = service.flight_hours / 50.0 * 0.25;
    let mut out = vec![
        Exposure {
            name: "catapult".into(),
            clause: "3.1.2.1a",
            basis: format!("30 s x {} catapult launches", service.catapult_launches),
            hours: 30.0 * f64::from(service.catapult_launches) / 3600.0,
        },
        Exposure {
            name: "jbd".into(),
            clause: "3.1.2.1b",
            basis: format!("30 s x {jbd} waits behind a raised JBD"),
            hours: 30.0 * f64::from(jbd) / 3600.0,
        },
        Exposure {
            name: "ground-run".into(),
            clause: "3.1.2.1c",
            basis: format!("15 min per 50 FH x {} FH", service.flight_hours),
            hours: run_hours,
        },
        Exposure {
            name: "hush-house".into(),
            clause: "3.1.2.1d",
            basis: format!("15 min per 50 FH x {} FH", service.flight_hours),
            hours: run_hours,
        },
    ];
    for (name, hours) in flight {
        if out.iter().any(|e| e.name == *name) {
            return Err(format!(
                "condition '{name}' is listed twice or repeats a prescribed condition of 3.1.2.1. Give each flight condition a new name."
            ));
        }
        if !(*hours >= 0.0 && hours.is_finite()) {
            return Err(format!(
                "condition '{name}': the service-life hours must be 0 or more."
            ));
        }
        out.push(Exposure {
            name: name.clone(),
            clause: "3.1.2.1",
            basis: "user flight condition (MIL-A-8866 usage)".into(),
            hours: *hours,
        });
    }
    Ok(out)
}

/// Warning when the flight conditions add up to more than the flight hours.
pub fn flight_time_warning(service: Service, exposures: &[Exposure]) -> Option<String> {
    let sum: f64 = exposures
        .iter()
        .filter(|e| !PRESCRIBED.contains(&e.name.as_str()))
        .map(|e| e.hours)
        .sum();
    (sum > service.flight_hours * (1.0 + 1e-9)).then(|| {
        format!(
            "the flight conditions add up to {sum:.0} h, more than the {:.0} flight hours of the service life. Check that the overlap is intended.",
            service.flight_hours
        )
    })
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub name: String,
    pub natural_frequency_hz: f64,
    /// Give exactly one of `damping_ratio` (zeta), `q` or `g` (6.5.12; zeta = g/2 = 1/(2Q)).
    #[serde(default)]
    pub damping_ratio: Option<f64>,
    #[serde(default)]
    pub q: Option<f64>,
    #[serde(default)]
    pub g: Option<f64>,
    /// Static stress per unit uniform pressure on the panel (Pa of stress per Pa of pressure).
    pub stress_per_pressure: f64,
    /// Stress concentration factor on the response (4.2.2.4.1c).
    #[serde(default = "one")]
    pub kt: f64,
}

fn one() -> f64 {
    1.0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SnStress {
    /// Constant-amplitude data, S is the stress amplitude: integrated over the Rayleigh peaks.
    #[default]
    Peak,
    /// Random-amplitude data, S is the RMS stress (preferred by 4.2.2.4.1b): no Rayleigh integral.
    Rms,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnCurve {
    pub c: f64,
    pub b: f64,
    #[serde(default)]
    pub stress: SnStress,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    /// One of `catapult`, `jbd`, `ground-run`, `hush-house`, or your own flight condition.
    pub name: String,
    /// Service-life hours, only for your own conditions.
    #[serde(default)]
    pub hours: Option<f64>,
    /// Pressure spectrum level (1 Hz band) at the natural frequency, dB re 2e-5 Pa.
    #[serde(default)]
    pub spectrum_level_db: Option<f64>,
    /// One-sided pressure PSD at the natural frequency, Pa^2/Hz.
    #[serde(default)]
    pub psd_pa2_hz: Option<f64>,
    /// Number of measured data samples behind the level; below 3 adds 3.5 dB (4.2.2.6d).
    #[serde(default)]
    pub data_samples: Option<u32>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SonicInput {
    pub flight_hours: f64,
    /// Required: 0 for an airplane that is never catapulted.
    pub catapult_launches: u32,
    #[serde(default)]
    pub jbd_exposures: Option<u32>,
    pub panel: Panel,
    pub sn: SnCurve,
    #[serde(default)]
    pub condition: Vec<Condition>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConditionDamage {
    pub name: String,
    pub clause: &'static str,
    pub hours: f64,
    /// PSD before the 1.5 factor, including any 4.2.2.6d margin.
    pub psd_pa2_hz: f64,
    pub few_samples_margin: bool,
    /// RMS stress with the 1.5 pressure factor and Kt, MPa.
    pub stress_rms_mpa: f64,
    pub cycles: f64,
    /// Miner damage for one service life of exposure.
    pub damage_one_life: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SonicResult {
    pub damping_ratio: f64,
    pub conditions: Vec<ConditionDamage>,
    /// Miner damage with the scatter factor 2 on exposure; must not exceed 1.
    pub damage_with_scatter: f64,
    /// Why the set of conditions does not cover 3.1.2.1 (not a pass).
    pub missing: Vec<String>,
    pub warnings: Vec<String>,
}

impl SonicResult {
    /// `Some(false)` if the damage exceeds 1; `None` if it does not but conditions are missing.
    pub fn pass(&self) -> Option<bool> {
        if self.damage_with_scatter > 1.0 {
            Some(false)
        } else if self.missing.is_empty() {
            Some(true)
        } else {
            None
        }
    }
}

/// Gamma function for x >= 0.5 (Lanczos, g = 7).
pub fn gamma(x: f64) -> f64 {
    #[allow(clippy::excessive_precision)]
    const P: [f64; 9] = [
        0.999_999_999_999_809_93,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_13,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_571_6e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let x = x - 1.0;
    let t = x + 7.5;
    let s: f64 = P[0] + (1..9).map(|i| P[i] / (x + i as f64)).sum::<f64>();
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * s
}

/// Miles: RMS response to a flat one-sided PSD `w` (per Hz) of a single mode, per unit static response.
pub fn miles_rms(fn_hz: f64, zeta: f64, w: f64) -> f64 {
    let q = 1.0 / (2.0 * zeta);
    (std::f64::consts::FRAC_PI_2 * fn_hz * q * w).sqrt()
}

/// Miner damage of `cycles` narrow-band cycles at RMS stress `rms` on `N = C / S^b`.
pub fn damage(cycles: f64, rms: f64, sn: &SnCurve) -> f64 {
    let e_sb = match sn.stress {
        SnStress::Peak => (std::f64::consts::SQRT_2 * rms).powf(sn.b) * gamma(1.0 + sn.b / 2.0),
        SnStress::Rms => rms.powf(sn.b),
    };
    cycles * e_sb / sn.c
}

pub fn parse_sonic(text: &str) -> Result<SonicInput, String> {
    crate::input::check_toml(text)?;
    toml::from_str(text).map_err(|e| format!("the panel file is not valid: {e}"))
}

pub fn sonic(input: &SonicInput) -> Result<SonicResult, String> {
    let p = &input.panel;
    let positive = |v: f64, what: &str| {
        if v > 0.0 && v.is_finite() {
            Ok(v)
        } else {
            Err(format!("{what} must be above 0."))
        }
    };
    positive(p.natural_frequency_hz, "panel.natural_frequency_hz")?;
    positive(p.stress_per_pressure, "panel.stress_per_pressure")?;
    positive(input.sn.c, "sn.c")?;
    positive(input.sn.b, "sn.b")?;
    if !(p.kt >= 1.0 && p.kt.is_finite()) {
        return Err("panel.kt must be 1 or more.".into());
    }
    let zeta = match (p.damping_ratio, p.q, p.g) {
        (Some(z), None, None) => z,
        (None, Some(q), None) => 1.0 / (2.0 * positive(q, "panel.q")?),
        (None, None, Some(g)) => g / 2.0,
        _ => return Err("give exactly one of panel.damping_ratio, panel.q or panel.g.".into()),
    };
    if !(zeta > 0.0 && zeta < 1.0) {
        return Err("the damping ratio must be above 0 and below 1.".into());
    }

    let mut flight = vec![];
    for c in &input.condition {
        let prescribed = PRESCRIBED.contains(&c.name.as_str());
        match (prescribed, c.hours) {
            (true, Some(_)) => {
                return Err(format!(
                    "condition '{}': its time is set by 3.1.2.1, remove 'hours'.",
                    c.name
                ))
            }
            (false, None) => {
                return Err(format!(
                    "condition '{}': needs 'hours' (prescribed condition names are {}).",
                    c.name,
                    PRESCRIBED.join(", ")
                ))
            }
            (false, Some(h)) => flight.push((c.name.clone(), h)),
            (true, None) => {}
        }
    }
    let service = Service {
        flight_hours: input.flight_hours,
        catapult_launches: input.catapult_launches,
        jbd_exposures: input.jbd_exposures,
    };
    let exposures = exposure(service, &flight)?;

    let mut conditions = vec![];
    let mut missing = vec![];
    for e in &exposures {
        let mut given = input.condition.iter().filter(|c| c.name == e.name);
        let first = given.next();
        if given.next().is_some() {
            return Err(format!("condition '{}' is listed twice.", e.name));
        }
        let Some(c) = first else {
            if e.hours > 0.0 {
                missing.push(format!(
                    "no pressure level for '{}' ({}, {:.1} h)",
                    e.name, e.clause, e.hours
                ));
            }
            continue;
        };
        let raw = match (c.spectrum_level_db, c.psd_pa2_hz) {
            (Some(db), None) if db.is_finite() => P_REF * P_REF * 10f64.powf(db / 10.0),
            (None, Some(w)) if w >= 0.0 && w.is_finite() => w,
            _ => {
                return Err(format!(
                "condition '{}': give exactly one of spectrum_level_db or psd_pa2_hz (0 or more).",
                c.name
            ))
            }
        };
        let few = c.data_samples.is_some_and(|n| n < 3);
        let psd = if few {
            raw * 10f64.powf(FEW_SAMPLES_DB / 10.0)
        } else {
            raw
        };
        let design_psd = psd * PRESSURE_FACTOR * PRESSURE_FACTOR;
        let rms_mpa =
            p.kt * miles_rms(p.natural_frequency_hz, zeta, design_psd) * p.stress_per_pressure
                / 1e6;
        let cycles = p.natural_frequency_hz * e.hours * 3600.0;
        conditions.push(ConditionDamage {
            name: e.name.clone(),
            clause: e.clause,
            hours: e.hours,
            psd_pa2_hz: psd,
            few_samples_margin: few,
            stress_rms_mpa: rms_mpa,
            cycles,
            damage_one_life: damage(cycles, rms_mpa, &input.sn),
        });
    }
    if !exposures
        .iter()
        .any(|e| !PRESCRIBED.contains(&e.name.as_str()) && e.hours > 0.0)
    {
        missing.push("no flight condition (3.1.2.1: exposure of the service usage and mission profiles up to VL/ML)".into());
    }
    let total: f64 = conditions.iter().map(|c| c.damage_one_life).sum();
    Ok(SonicResult {
        damping_ratio: zeta,
        conditions,
        damage_with_scatter: SCATTER_FACTOR * total,
        missing,
        warnings: flight_time_warning(service, &exposures)
            .into_iter()
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs(), "{a} != {b}");
    }

    #[test]
    fn exposure_times_by_hand() {
        let s = Service {
            flight_hours: 6000.0,
            catapult_launches: 1200,
            jbd_exposures: None,
        };
        let e = exposure(s, &[("low level".into(), 300.0)]).unwrap();
        // 1200 x 30 s = 10 h; 6000 / 50 x 15 min = 30 h.
        assert_eq!(
            e.iter().map(|x| x.hours).collect::<Vec<_>>(),
            [10.0, 10.0, 30.0, 30.0, 300.0]
        );
        assert_eq!(e[2].demonstration_hours(), 60.0);
        assert!(exposure(s, &[("jbd".into(), 1.0)]).is_err());
        assert!(flight_time_warning(s, &e).is_none());
    }

    #[test]
    fn gamma_values() {
        close(gamma(1.0), 1.0, 1e-12);
        close(gamma(3.0), 2.0, 1e-12);
        close(gamma(2.5), 1.329_340_388_179_137, 1e-12);
    }

    #[test]
    fn miles_by_hand() {
        // fn 200 Hz, Q 25, W 4 Pa^2/Hz: sqrt(pi/2 * 200 * 25 * 4) = sqrt(31415.93) = 177.245 Pa.
        close(miles_rms(200.0, 0.02, 4.0), 177.245_385, 1e-8);
    }

    const PANEL: &str = r#"
flight_hours = 5000
catapult_launches = 0
[panel]
name = "p"
natural_frequency_hz = 200
q = 25
stress_per_pressure = 1000
[sn]
c = 1.0e12
b = 4
[[condition]]
name = "ground-run"
psd_pa2_hz = 100
[[condition]]
name = "hush-house"
psd_pa2_hz = 100
[[condition]]
name = "cruise"
hours = 100
psd_pa2_hz = 0
"#;

    #[test]
    fn damage_by_hand() {
        let r = sonic(&parse_sonic(PANEL).unwrap()).unwrap();
        // design PSD 225, rms pressure sqrt(pi/2*200*25*225) = 1329.34 Pa, stress 1.32934 MPa.
        let rms = 1.329_340_388;
        close(r.conditions[0].stress_rms_mpa, rms, 1e-9);
        // ground run 25 h at 200 Hz = 1.8e7 cycles; E[S^4] = (sqrt2 rms)^4 * Gamma(3) = 8 rms^4.
        let d = 1.8e7 * 8.0 * rms.powi(4) / 1.0e12;
        close(r.conditions[0].damage_one_life, d, 1e-9);
        close(r.damage_with_scatter, 2.0 * 2.0 * d, 1e-9);
        assert!(r.missing.is_empty());
        assert_eq!(r.pass(), Some(true));
        // The launch count is never assumed to be zero.
        assert!(parse_sonic(&PANEL.replace("catapult_launches = 0", "")).is_err());
    }

    #[test]
    fn rms_curve_db_input_and_few_samples() {
        let mut i = parse_sonic(PANEL).unwrap();
        i.sn.stress = SnStress::Rms;
        // 100 Pa^2/Hz is 10 log10(100 / 4e-10) = 113.979 dB.
        i.condition[0].psd_pa2_hz = None;
        i.condition[0].spectrum_level_db = Some(10.0 * (100.0f64 / 4.0e-10).log10());
        i.condition[0].data_samples = Some(2);
        let r = sonic(&i).unwrap();
        let c = &r.conditions[0];
        assert!(c.few_samples_margin);
        close(c.psd_pa2_hz, 100.0 * 10f64.powf(0.35), 1e-9);
        close(
            c.damage_one_life,
            1.8e7 * c.stress_rms_mpa.powi(4) / 1.0e12,
            1e-12,
        );
        close(c.stress_rms_mpa, 1.329_340_388 * 10f64.powf(0.175), 1e-9);
    }

    #[test]
    fn missing_conditions_are_not_a_pass_and_bad_input_is_refused() {
        let mut i = parse_sonic(PANEL).unwrap();
        i.condition.remove(1);
        let r = sonic(&i).unwrap();
        assert_eq!(r.pass(), None);
        assert!(r.missing[0].contains("hush-house"));
        i.catapult_launches = 100;
        assert_eq!(sonic(&i).unwrap().missing.len(), 3);
        i.panel.damping_ratio = Some(0.02);
        assert!(sonic(&i).is_err());
        i.panel.damping_ratio = None;
        i.condition[0].hours = Some(1.0);
        assert!(sonic(&i).is_err());
        i.condition[0].hours = None;
        i.sn.c = 1.0;
        assert_eq!(sonic(&i).unwrap().pass(), Some(false));
    }
}
