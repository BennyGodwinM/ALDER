//! MIL-A-8863C(AS) 3.11.3.2 three-point and tail-down drop test conditions, Navy version.
//!
//! Clause text and Table I with its notes were read from the page images (printed pp. 13 to 15): wing lift equal to the
//! weight, sinking speed equal to the maximum value, touchdown speeds all those of Table I, roll 0 and 2 degrees; pitch
//! for simultaneous contact of all wheels (struts fully extended, tires undeflected) and for 90 percent of CL max in
//! level flight on the trimmed lift curve of the power approach configuration.
//!
//! With lift equal to the weight the energy to absorb is the kinetic energy of the sinking speed alone. ALDER shares it
//! by the static longitudinal position of the legs (three-point) or gives it all to the mains (tail-down), neglecting the
//! pitch coupling and the roll asymmetry: a test-matrix aid, not a drop-test or dynamic landing analysis.

use crate::contract::{Contract, GearType, Issue, Severity};
use crate::loading::full_load_first;
use crate::milspec_landing::{normal_deviate, sink_speed, LandingType};
use crate::units::G0;

/// Where the tail-down pitch attitude comes from.
#[derive(Clone, Copy, Debug)]
pub enum TailDown {
    /// Read from your trimmed power-approach lift curve: the angle of attack at 0.9 CL max, degrees.
    Attitude(f64),
    /// A linear trimmed lift curve: `theta = alpha0 + 0.9 CLmax / CL_alpha`.
    Curve {
        cl_max: f64,
        cl_alpha_per_rad: f64,
        alpha0_deg: f64,
    },
}

impl TailDown {
    pub fn pitch_deg(self) -> f64 {
        match self {
            Self::Attitude(d) => d,
            Self::Curve {
                cl_max,
                cl_alpha_per_rad,
                alpha0_deg,
            } => alpha0_deg + (0.9 * cl_max / cl_alpha_per_rad).to_degrees(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Input {
    pub landing: LandingType,
    /// Power approach speed V_PA, knots.
    pub vpa_kn: f64,
    pub landing_kg: Option<f64>,
    /// Overrides the pitch from the gear geometry, degrees.
    pub three_point_deg: Option<f64>,
    pub tail_down: Option<TailDown>,
    /// Table I note (b): flared field landing at maximum landing design weight, sigma values reduced by 50 percent.
    pub reduced_sigma: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DropCase {
    pub attitude: &'static str,
    pub pitch_deg: f64,
    pub roll_deg: f64,
    pub touchdown_kn: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LegEnergy {
    pub leg: String,
    pub three_point_j: f64,
    pub tail_down_j: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DropTest {
    pub mass_kg: f64,
    pub sink_fps: f64,
    /// Touchdown speeds of Table I: extreme minimum, mean, extreme maximum, knots.
    pub touchdown_kn: [f64; 3],
    pub three_point_deg: f64,
    pub tail_down_deg: Option<f64>,
    pub cases: Vec<DropCase>,
    pub energy: Vec<LegEnergy>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn issue(sev: Severity, path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: sev,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

/// Ground pitch attitude (rad, nose up) with the nose or tail contact point `aux` and the main contact point `main`
/// (contract axes x aft, z up) both on the deck.
pub fn ground_attitude_rad(aux: [f64; 3], main_x: f64, main_z: f64) -> f64 {
    // Adding 0.0 turns a level attitude's -0 into 0.
    ((aux[2] - main_z) / (aux[0] - main_x)).atan() + 0.0
}

pub fn compute(c: &Contract, inp: &Input) -> Result<DropTest, Vec<Issue>> {
    let fail = |path: &str, msg: &str, act: &str| vec![issue(Severity::Error, path, msg, act)];
    let Some(gear) = &c.gear else {
        return Err(fail(
            "gear",
            "missing: 3.11.3.2 needs the landing gear positions",
            "Add [gear] with kind and [[gear.legs]].",
        ));
    };
    let Some(cond) = full_load_first(c).into_iter().next() else {
        return Err(fail("mass", "no mass items", "Add [[mass.items]]."));
    };
    if !(inp.vpa_kn.is_finite() && inp.vpa_kn > 0.0) {
        return Err(fail(
            "--vpa-kn",
            "the power approach speed must be positive",
            "Give V_PA in knots.",
        ));
    }
    let cgx = cond.cg_m[0];
    let (aux, mains): (Vec<_>, Vec<_>) = match gear.kind {
        GearType::Tricycle => gear.legs.iter().partition(|l| l.position_m[0] < cgx),
        GearType::Taildragger => gear.legs.iter().partition(|l| l.position_m[0] > cgx),
        _ => (Vec::new(), Vec::new()),
    };
    if mains.is_empty() || aux.len() != 1 {
        return Err(fail(
            "gear",
            "expected a tricycle or taildragger gear with the main legs and exactly one nose or tail leg",
            "Give gear.kind and each leg a position.",
        ));
    }
    let f = aux[0];
    let nm = mains.len() as f64;
    let xm = mains.iter().map(|l| l.position_m[0]).sum::<f64>() / nm;
    let zm = mains.iter().map(|l| l.position_m[2]).sum::<f64>() / nm;
    let mut issues = Vec::new();
    let mass = match inp.landing_kg.or(c.aircraft.max_landing_mass_kg) {
        Some(m) => m,
        None => {
            issues.push(issue(
                Severity::Warning,
                "aircraft.max_landing_mass_kg",
                "no landing design weight: the full-load mass is used",
                "Set aircraft.max_landing_mass_kg or pass --landing-kg.",
            ));
            cond.mass_kg
        }
    };
    if inp.reduced_sigma && inp.landing != LandingType::Flared {
        return Err(fail(
            "--reduced-sigma",
            "Table I note (b) applies to flared field landings only",
            "Use --type flared or drop the flag.",
        ));
    }
    let v_td = 1.05 * inp.vpa_kn;
    let s = sink_speed(inp.landing, v_td);
    let factor = if inp.reduced_sigma { 0.5 } else { 1.0 };
    let sink_fps = s.mean_fps + s.k * s.sigma_fps * factor;
    let sigma_v = if inp.landing == LandingType::CbA {
        4.0
    } else {
        5.0
    } * factor;
    let k = normal_deviate(s.p0);
    let touchdown = [v_td - k * sigma_v, v_td, v_td + k * sigma_v];
    let three_point_deg = inp
        .three_point_deg
        .unwrap_or_else(|| ground_attitude_rad(f.position_m, xm, zm).to_degrees());
    let tail_down_deg = inp.tail_down.map(TailDown::pitch_deg);
    match tail_down_deg {
        None => issues.push(issue(
            Severity::Warning,
            "--alpha-tail-down-deg",
            "tail-down conditions not listed: they need the pitch attitude at 0.9 CL max of the trimmed power-approach lift curve",
            "Pass --alpha-tail-down-deg, or --cl-max-pa with --cl-alpha-pa and --alpha0-pa-deg.",
        )),
        Some(t) if !t.is_finite() || t.abs() >= 90.0 => {
            return Err(fail(
                "--alpha-tail-down-deg",
                "the tail-down attitude is not a usable angle",
                "Check the lift-curve inputs.",
            ))
        }
        Some(t) if t <= three_point_deg && gear.kind == GearType::Tricycle => issues.push(issue(
            Severity::Warning,
            "tail-down attitude",
            format!("{t:.1} deg is not above the three-point attitude {three_point_deg:.1} deg, so the nose gear would not be clear"),
            "Check the lift curve, the zero-lift angle and the gear positions.",
        )),
        _ => {}
    }
    let mut cases = Vec::new();
    for (name, pitch) in [
        ("three-point", Some(three_point_deg)),
        ("tail-down", tail_down_deg),
    ] {
        let Some(pitch_deg) = pitch else { continue };
        for roll_deg in [0.0, 2.0] {
            for touchdown_kn in touchdown {
                cases.push(DropCase {
                    attitude: name,
                    pitch_deg,
                    roll_deg,
                    touchdown_kn,
                });
            }
        }
    }
    let v = sink_fps * 0.3048;
    let e = 0.5 * mass * v * v;
    let base = (f.position_m[0] - xm).abs();
    let vf = (xm - cgx).abs() / base;
    let vr = (f.position_m[0] - cgx).abs() / base;
    let energy = gear
        .legs
        .iter()
        .map(|l| {
            let main = mains.iter().any(|m| m.name == l.name);
            LegEnergy {
                leg: l.name.clone(),
                three_point_j: if main { e * vr / nm } else { e * vf },
                tail_down_j: if main { e / nm } else { 0.0 },
            }
        })
        .collect();
    let mut assumptions = vec![
        format!("3.11.3.2: wing lift equals the weight ({:.0} N), so the energy is 0.5 m Vv^2 of the landing design mass {mass:.0} kg; full-load CG; potential energy over the stroke cancels against the lift.", mass * G0),
        "Three-point energy is shared by the static longitudinal position of the legs, tail-down energy goes to the mains only; pitch coupling (effective mass) and the roll asymmetry at 2 degrees are not computed.".into(),
        "Three-point pitch from the [gear] contact points, taken as struts fully extended and tires undeflected (override with --three-point-deg). Roll 2 degrees is listed to one side; mirror it.".into(),
        "Touchdown speeds are the mean 1.05 V_PA and the two extremes at the Table I probability P0 (each side); the clause asks for all speeds between them.".into(),
        "Pitch attitude is the angle of attack in level flight; a linear lift curve is your approximation of the trimmed curve near 0.9 CL max.".into(),
    ];
    if s.skew != 0.0 {
        assumptions.push(
            "Flared sinking speed: Pearson III by the Wilson-Hilferty approximation, an estimate."
                .into(),
        );
    }
    Ok(DropTest {
        mass_kg: mass,
        sink_fps,
        touchdown_kn: touchdown,
        three_point_deg,
        tail_down_deg,
        cases,
        energy,
        assumptions,
        issues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attitudes() {
        // Nose contact 8 m ahead of the mains and 0.4 m lower: nose up atan(0.05).
        let t = ground_attitude_rad([0.0, 0.0, -2.4], 8.0, -2.0);
        assert!((t - 0.05_f64.atan()).abs() < 1e-12);
        // Tail wheel 5 m aft and 1 m higher: nose up atan(0.2).
        let t = ground_attitude_rad([6.0, 0.0, -1.0], 1.0, -2.0);
        assert!((t - 0.2_f64.atan()).abs() < 1e-12);
        let c = TailDown::Curve {
            cl_max: 2.0,
            cl_alpha_per_rad: 5.0,
            alpha0_deg: -3.0,
        };
        assert!((c.pitch_deg() - (-3.0 + 0.36_f64.to_degrees())).abs() < 1e-9);
    }

    #[test]
    fn matrix_and_energy() {
        let c = Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml"))
            .unwrap();
        let inp = Input {
            landing: LandingType::Lbt,
            vpa_kn: 100.0,
            landing_kg: Some(10_000.0),
            three_point_deg: None,
            tail_down: Some(TailDown::Attitude(10.0)),
            reduced_sigma: false,
        };
        let d = compute(&c, &inp).unwrap();
        assert_eq!(d.cases.len(), 12);
        // LBT: 8.5 + 3.0902 * 2.8 = 17.153 ft/s = 5.228 m/s; E = 0.5 * 10000 * 5.228^2.
        assert!((d.sink_fps - 17.153).abs() < 0.001);
        let e = 0.5 * 10_000.0 * (d.sink_fps * 0.3048).powi(2);
        for total in [
            d.energy.iter().map(|x| x.three_point_j).sum::<f64>(),
            d.energy.iter().map(|x| x.tail_down_j).sum::<f64>(),
        ] {
            assert!((total - e).abs() < 1e-6 * e);
        }
        assert!((d.touchdown_kn[2] - (105.0 + 3.0902 * 5.0)).abs() < 0.01);
        let no_td = compute(
            &c,
            &Input {
                tail_down: None,
                ..inp
            },
        )
        .unwrap();
        assert_eq!(no_td.cases.len(), 6);
        assert!(no_td
            .issues
            .iter()
            .any(|i| i.path == "--alpha-tail-down-deg"));
    }
}
