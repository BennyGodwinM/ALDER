//! Design centre of gravity positions and store asymmetry, Navy versions of MIL-A-8861B(AS) 3.1.2
//! and MIL-A-8863C(AS) 3.2.
//!
//! * 8861B 3.1.2 (p. 4): a tolerance of 1.5 % MAC or 15 % of the distance between the most forward
//!   and most aft actual positions, whichever is greater, moved outward. 3.1.2.1: ballast support
//!   for a further 1.0 % MAC.
//! * 8863C 3.2c (p. 3) prints **15 %** MAC (or 15 % of that distance). This looks like a lost
//!   decimal point against 8861B, but it is what the page says, so both are reported.
//! * 8863C 3.2b: asymmetric store configurations up to the lesser of 1.2 times the largest rolling
//!   moment from loading one station (all others empty) and the largest from loading one side only.

use crate::contract::{Contract, Issue, Severity, SurfaceKind};
use crate::loading::conditions;
use crate::milspec_stores::StoresInput;
use crate::units::G0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Input<'a> {
    /// Actual most forward and most aft CG (contract x, aft positive), if the contract's loading
    /// conditions do not cover them.
    pub cg_fwd_m: Option<f64>,
    pub cg_aft_m: Option<f64>,
    /// Reference mean aerodynamic chord; default from the wing trapezoid.
    pub mac_m: Option<f64>,
    pub stores: Option<&'a StoresInput>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    pub clause: &'static str,
    pub tolerance_m: f64,
    pub design_fwd_m: f64,
    pub design_aft_m: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asymmetry {
    /// Station and loadout with the largest one-side moment, and that moment (1 g), N m.
    pub station: String,
    pub single_station_nm: f64,
    /// Every station on one side at its heaviest, N m.
    pub one_side_nm: f64,
    /// The lesser of 1.2 x single and one side, N m.
    pub required_nm: f64,
}

#[derive(Clone, Debug)]
pub struct CgLimits {
    pub mac_m: f64,
    pub actual_fwd_m: f64,
    pub actual_aft_m: f64,
    pub limits: Vec<Limits>,
    /// 8861B 3.1.2.1 further tolerance for ballast support structure, m.
    pub ballast_m: f64,
    pub asymmetry: Option<Asymmetry>,
}

fn issue(path: &str, msg: impl Into<String>, act: &str) -> Issue {
    Issue {
        severity: Severity::Error,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

fn asymmetry(input: &StoresInput) -> Result<Option<Asymmetry>, String> {
    let (mut best, mut one_side) = ((String::new(), 0.0_f64), 0.0);
    for st in &input.station {
        let mut station_max = 0.0_f64;
        for name in &st.loadouts {
            let l = input
                .loadout
                .iter()
                .find(|l| &l.id == name)
                .ok_or_else(|| format!("station '{}': unknown loadout '{name}'", st.id))?;
            let s = input
                .store
                .iter()
                .find(|s| s.id == l.store)
                .ok_or_else(|| format!("loadout '{name}': unknown store '{}'", l.store))?;
            let moment = (l.rack_mass_kg + f64::from(l.count) * s.mass_kg) * st.y_m.abs() * G0;
            station_max = station_max.max(moment);
            if moment > best.1 {
                best = (format!("{} / {name}", st.id), moment);
            }
        }
        one_side += station_max;
    }
    Ok((best.1 > 0.0).then(|| Asymmetry {
        required_nm: (1.2 * best.1).min(one_side),
        station: best.0,
        single_station_nm: best.1,
        one_side_nm: one_side,
    }))
}

pub fn compute(c: &Contract, inp: &Input) -> Result<CgLimits, Vec<Issue>> {
    let mac = match inp.mac_m {
        Some(m) => m,
        None => {
            let w = c
                .surfaces
                .iter()
                .find(|s| s.kind == SurfaceKind::Wing)
                .ok_or_else(|| {
                    vec![issue(
                        "surfaces",
                        "no surface of kind \"wing\"",
                        "Add the wing or give --mac-m.",
                    )]
                })?;
            let l = w.taper;
            let root = 2.0 * w.area_m2 / (w.span_m * (1.0 + l));
            2.0 / 3.0 * root * (1.0 + l + l * l) / (1.0 + l)
        }
    };
    let xs: Vec<f64> = conditions(c).iter().map(|k| k.cg_m[0]).collect();
    if xs.is_empty() {
        return Err(vec![issue("mass", "no mass items", "Add [[mass.items]].")]);
    }
    let fwd = inp
        .cg_fwd_m
        .unwrap_or_else(|| xs.iter().copied().fold(f64::MAX, f64::min));
    let aft = inp
        .cg_aft_m
        .unwrap_or_else(|| xs.iter().copied().fold(f64::MIN, f64::max));
    if !(mac > 0.0 && aft >= fwd) {
        return Err(vec![issue(
            "--cg-fwd-m",
            format!("need MAC above 0 and the aft CG ({aft:.3} m) at or aft of the forward CG ({fwd:.3} m)"),
            "Check the values (x is positive aft).",
        )]);
    }
    let range = aft - fwd;
    let limits = [
        ("8861B 3.1.2 (1.5 % MAC or 15 % of range)", 0.015),
        ("8863C 3.2c as printed (15 % MAC or 15 % of range)", 0.15),
    ]
    .map(|(clause, f)| {
        let tol = (f * mac).max(0.15 * range);
        Limits {
            clause,
            tolerance_m: tol,
            design_fwd_m: fwd - tol,
            design_aft_m: aft + tol,
        }
    })
    .to_vec();
    let asym = match inp.stores {
        Some(s) => asymmetry(s).map_err(|e| {
            vec![issue(
                "--stores",
                e,
                "Check the station and loadout names in the stores file.",
            )]
        })?,
        None => None,
    };
    Ok(CgLimits {
        mac_m: mac,
        actual_fwd_m: fwd,
        actual_aft_m: aft,
        limits,
        ballast_m: 0.01 * mac,
        asymmetry: asym,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contract() -> Contract {
        toml::from_str(include_str!("../../../examples/light_twin_gear_far23.toml")).unwrap()
    }

    #[test]
    fn tolerance_is_the_greater_of_chord_and_range() {
        let i = Input {
            cg_fwd_m: Some(1.0),
            cg_aft_m: Some(1.5),
            mac_m: Some(2.0),
            stores: None,
        };
        let r = compute(&contract(), &i).unwrap();
        // 8861B: max(0.03, 0.075); 8863C printed: max(0.30, 0.075).
        assert!((r.limits[0].tolerance_m - 0.075).abs() < 1e-12);
        assert!((r.limits[1].tolerance_m - 0.30).abs() < 1e-12);
        assert!((r.limits[0].design_fwd_m - 0.925).abs() < 1e-12);
        assert!((r.ballast_m - 0.02).abs() < 1e-12);
    }

    #[test]
    fn asymmetry_is_the_lesser_moment() {
        let text = r#"
limit_speed_with_stores_eas_mps = 200.0
[[store]]
id = "b"
mass_kg = 100
[[loadout]]
id = "p"
store = "b"
[[station]]
id = "in"
y_m = 2.0
loadouts = ["p"]
[[station]]
id = "out"
y_m = 4.0
loadouts = ["p"]
"#;
        let s = crate::milspec_stores::parse(text).unwrap();
        let a = asymmetry(&s).unwrap().unwrap();
        assert!((a.single_station_nm - 400.0 * G0).abs() < 1e-9);
        assert!((a.one_side_nm - 600.0 * G0).abs() < 1e-9);
        assert!((a.required_nm - 480.0 * G0).abs() < 1e-9);
    }
}
