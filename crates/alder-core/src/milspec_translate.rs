//! MIL-A-8861B(AS) 3.2.2.2 vertical translation manoeuvre (Navy version): direct lift control (DLC) and vertical thrust
//! vectoring (TVC).
//!
//! Read from the page image (printed p. 14): for airplanes with DLC and/or vertical TVC, "strength shall be provided in
//! the airframe for an abrupt application of the applicable control, at load factor up to design, within 0.5 seconds at
//! all speeds up to VH". The clause gives no method.
//!
//! **ESTIMATE.** ALDER's model, all data the user's:
//!
//! ```text
//! F_c   = qbar S dCL (DLC)  and/or  T (TVC vertical thrust)
//! F_t   = F_c (x_cg - x_c) / (x_t - x_cg)          tail load that holds the pitch attitude
//! dn    = (F_c + F_t) / W                          instantaneous, an upper bound
//! m w'  = (F_c + F_t) min(t / t_r, 1) - k w,  k = qbar S CL_alpha / V
//! dn_pk = dn (tau / t_r) (1 - exp(-t_r / tau)),  tau = m / k
//! ```
//!
//! The airplane starts in 1 g level flight, is free to heave only (pitch attitude held by the tail), and the control
//! ramps in over `t_r`. The load factor is capped at the design limit factor of the loading condition.

use crate::contract::{Contract, Issue, Severity, SurfaceKind};
use crate::loading::Condition;

const G: f64 = 9.80665;
/// Longest application time the clause allows, s.
pub const T_APPLY_MAX_S: f64 = 0.5;

/// The user's controls. Positive values push up; the `_down` values are negative.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    pub dlc_dcl_up: Option<f64>,
    pub dlc_dcl_down: Option<f64>,
    /// Station of the DLC lift increment (m, contract x, aft positive).
    pub dlc_x_m: Option<f64>,
    pub tvc_up_n: Option<f64>,
    pub tvc_down_n: Option<f64>,
    pub tvc_x_m: Option<f64>,
    /// Application time, s.
    pub ramp_s: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TranslationCase {
    pub condition: String,
    pub speed: &'static str,
    pub v_eas_ms: f64,
    /// `DLC up`, `TVC down`, `DLC+TVC up`, ...
    pub control: String,
    pub dlc_force_n: f64,
    pub tvc_force_n: f64,
    /// Increment of horizontal tail load that balances the control force about the CG; `None` without a usable tail.
    pub tail_load_n: Option<f64>,
    /// Pitching moment of the control force about the CG, nose up positive (N m).
    pub moment_nm: f64,
    /// Incremental load factor, instantaneous (no heave relief).
    pub dn_instant: f64,
    /// Incremental load factor at the end of the ramp.
    pub dn_ramp: f64,
    /// Design limit load factor in this direction.
    pub n_design: f64,
    /// `1 + dn_ramp`, capped at the design limit factor.
    pub n_peak: f64,
    pub capped: bool,
    /// The wing lift needed lies beyond `K CN_max` (only with `[aero]`).
    pub beyond_lift: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TranslationResult {
    pub cases: Vec<TranslationCase>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn issue(path: &str, message: String, action: &str, severity: Severity) -> Issue {
    Issue {
        severity,
        path: path.into(),
        message,
        action: action.into(),
    }
}

fn check(c: &Controls) -> Result<(), Vec<Issue>> {
    let err = |p: &str, m: &str, a: &str| vec![issue(p, m.into(), a, Severity::Error)];
    let ok = |v: Option<f64>, sign: f64| v.is_none_or(|x| x.is_finite() && x * sign > 0.0);
    if !(ok(c.dlc_dcl_up, 1.0) && ok(c.tvc_up_n, 1.0)) {
        return Err(err(
            "controls",
            "an upward DLC or TVC value must be above zero",
            "Give the downward values with the -down flags.",
        ));
    }
    if !(ok(c.dlc_dcl_down, -1.0) && ok(c.tvc_down_n, -1.0)) {
        return Err(err(
            "controls",
            "a downward DLC or TVC value must be below zero",
            "Give it as a negative number.",
        ));
    }
    let dlc = c.dlc_dcl_up.is_some() || c.dlc_dcl_down.is_some();
    let tvc = c.tvc_up_n.is_some() || c.tvc_down_n.is_some();
    if !dlc && !tvc {
        return Err(err(
            "controls",
            "no DLC or TVC data",
            "Give a DLC lift coefficient increment or a TVC vertical thrust.",
        ));
    }
    if (dlc && !c.dlc_x_m.is_some_and(f64::is_finite))
        || (tvc && !c.tvc_x_m.is_some_and(f64::is_finite))
    {
        return Err(err(
            "controls",
            "each control needs its station",
            "Give the x position of the DLC lift and of the thrust (contract axes).",
        ));
    }
    if !(c.ramp_s > 0.0 && c.ramp_s <= T_APPLY_MAX_S) {
        return Err(err(
            "controls",
            "the application time must be above 0 and not above 0.5 s (3.2.2.2)",
            "Change the ramp time.",
        ));
    }
    Ok(())
}

/// [`compute`] with the MIL-A-8861B(AS) Table I limits of `class`. Above `basic_kg` the constant n.W rule (3.1.1)
/// applies; `None` leaves it inactive. What `alder mil-translate` and the MIL screen run.
pub fn compute_mil(
    c: &Contract,
    ctl: &Controls,
    class: crate::milspec::MilClass,
    basic_kg: Option<f64>,
) -> Result<TranslationResult, Vec<Issue>> {
    let basic = basic_kg.unwrap_or(f64::MAX);
    compute(c, ctl, &|mass| {
        let l = crate::milspec::limits_at_mass(class, basic, mass);
        (l.n_pos, l.n_neg)
    })
}

/// Every control case at VS1, VA and VH (taken as the contract VC) for every loading condition.
/// `limits(mass)` gives `(n_pos, n_neg)`.
pub fn compute(
    c: &Contract,
    ctl: &Controls,
    limits: &dyn Fn(f64) -> (f64, f64),
) -> Result<TranslationResult, Vec<Issue>> {
    check(ctl)?;
    let Some(wing) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing) else {
        return Err(vec![issue(
            "surfaces",
            "no wing".into(),
            "Add the wing to [[surfaces]].",
            Severity::Error,
        )]);
    };
    let mut issues = Vec::new();
    let cla = c
        .pitch_control
        .as_ref()
        .and_then(|p| p.cl_alpha_per_rad)
        .unwrap_or_else(|| {
            issues.push(issue(
                "pitch_control.cl_alpha_per_rad",
                "not given: the Helmbold estimate of the wing is used for the heave damping".into(),
                "Give the airplane lift-curve slope.",
                Severity::Warning,
            ));
            crate::tail::helmbold_slope(wing.span_m * wing.span_m / wing.area_m2)
        });
    let ht = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail);
    let mut speeds = vec![("VS1", c.speeds.vs1_eas_ms)];
    match c.speeds.va_eas_ms {
        Some(v) => speeds.push(("VA", v)),
        None => issues.push(issue(
            "speeds.va_eas_ms",
            "not given: no case at VA".into(),
            "Give VA in [speeds].",
            Severity::Warning,
        )),
    }
    speeds.push(("VH", c.speeds.vc_eas_ms));

    let mut cases = Vec::new();
    let mut no_tail = false;
    for cond in crate::loading::conditions(c) {
        let Condition { mass_kg, cg_m, .. } = cond;
        let w = mass_kg * G;
        let (n_pos, n_neg) = limits(mass_kg);
        let x_cg = cg_m[0];
        let x_t = ht.map(|h| h.root_le_m[0] + 0.25 * (h.area_m2 / h.span_m));
        for &(speed, v) in &speeds {
            let qs = 0.5 * crate::atmosphere::RHO0 * v * v * wing.area_m2;
            let tau = mass_kg / (qs * cla * crate::flight_effects::wing_slope_ratio(c, v, 0.0) / v);
            let relief = tau / ctl.ramp_s * (1.0 - (-ctl.ramp_s / tau).exp());
            for (dir, dcl, thrust, n_design) in [
                ("up", ctl.dlc_dcl_up, ctl.tvc_up_n, n_pos),
                ("down", ctl.dlc_dcl_down, ctl.tvc_down_n, n_neg),
            ] {
                let mut list: Vec<(&str, Option<f64>, Option<f64>)> = Vec::new();
                if dcl.is_some() {
                    list.push(("DLC", dcl, None));
                }
                if thrust.is_some() {
                    list.push(("TVC", None, thrust));
                }
                if dcl.is_some() && thrust.is_some() {
                    list.push(("DLC+TVC", dcl, thrust));
                }
                for (name, dcl, thrust) in list {
                    let f_dlc = dcl.map_or(0.0, |d| qs * d);
                    let f_tvc = thrust.unwrap_or(0.0);
                    let force = f_dlc + f_tvc;
                    // Nose-up moment of an upward force ahead of the CG (x aft).
                    let moment = f_dlc * (x_cg - ctl.dlc_x_m.unwrap_or(x_cg))
                        + f_tvc * (x_cg - ctl.tvc_x_m.unwrap_or(x_cg));
                    let tail = match x_t {
                        Some(x) if x - x_cg > 0.1 => Some(moment / (x - x_cg)),
                        _ => None,
                    };
                    no_tail |= tail.is_none() && moment.abs() > 1.0;
                    let dn_instant = (force + tail.unwrap_or(0.0)) / w;
                    let dn_ramp = dn_instant * relief;
                    let n = 1.0 + dn_ramp;
                    let n_peak = if dir == "up" {
                        n.min(n_design)
                    } else {
                        n.max(n_design)
                    };
                    let beyond_lift = c.aero.as_ref().is_some_and(|a| {
                        let cl = w / qs + dcl.unwrap_or(0.0);
                        // Buffet factor of 3.2.2.1, only to flag lift beyond the wing's reach.
                        let k = crate::milspec::figure2_k(v);
                        cl > k * a.cl_max_clean
                            || cl < -k * a.cl_max_neg.map(f64::abs).unwrap_or(a.cl_max_clean)
                    });
                    cases.push(TranslationCase {
                        condition: cond.name.clone(),
                        speed,
                        v_eas_ms: v,
                        control: format!("{name} {dir}"),
                        dlc_force_n: f_dlc,
                        tvc_force_n: f_tvc,
                        tail_load_n: tail,
                        moment_nm: moment,
                        dn_instant,
                        dn_ramp,
                        n_design,
                        n_peak,
                        capped: n_peak != n,
                        beyond_lift,
                    });
                }
            }
        }
    }
    if no_tail {
        issues.push(issue(
            "surfaces",
            "no horizontal tail aft of the CG: the control force moment is not balanced and the load factor uses the control force alone".into(),
            "Balance the moment with your own pitch control.",
            Severity::Warning,
        ));
    }
    let assumptions = vec![format!(
        "MIL-A-8861B(AS) 3.2.2.2 (ESTIMATE): 1 g level flight at sea-level density with the equivalent speed; VH is taken as the contract VC, and VS1 and VA are also listed; the control ramps in over {} s (the clause: abrupt, within 0.5 s); the airplane heaves only, with CL_alpha {cla:.2} per rad, and the horizontal tail (quarter mean chord) holds the pitch attitude instantly; TVC thrust is the value you give at every speed; the DLC force is qbar S dCL. The load factor is capped at the design limit factor of the loading condition (\"at load factor up to design\" read as the limit on the factor reached); control and tail forces are not reduced when it is capped, so a capped case needs a control authority limiter or your own check. Tail loads are increments to add to the 1 g balancing load. Not modelled: pitch response while the tail catches up, the pitch moment of the heave-induced wing lift, thrust vectoring drag and axial force, control system dynamics, flexibility.",
        ctl.ramp_s
    )];
    Ok(TranslationResult {
        cases,
        assumptions,
        issues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contract() -> Contract {
        let text = include_str!("../../../examples/transport_far25.toml");
        Contract::from_toml_str(text).unwrap()
    }

    fn limits(_: f64) -> (f64, f64) {
        (3.0, -1.0)
    }

    #[test]
    fn force_balance_and_ramp() {
        let c = contract();
        let cond = &crate::loading::conditions(&c)[0];
        let x_cg = cond.cg_m[0];
        let ctl = Controls {
            tvc_up_n: Some(10_000.0),
            tvc_x_m: Some(x_cg - 2.0),
            ramp_s: 0.5,
            ..Default::default()
        };
        let r = compute(&c, &ctl, &limits).unwrap();
        let k = &r.cases[0];
        let h = c
            .surfaces
            .iter()
            .find(|s| s.kind == SurfaceKind::Htail)
            .unwrap();
        let arm = h.root_le_m[0] + 0.25 * h.area_m2 / h.span_m - x_cg;
        // Moments about the CG balance: the force 2 m ahead, the tail load `arm` aft, both upward.
        let tail = k.tail_load_n.unwrap();
        assert!((10_000.0 * 2.0 - tail * arm).abs() < 1e-6 && tail > 0.0);
        assert!((k.dn_instant - (10_000.0 + tail) / (cond.mass_kg * G)).abs() < 1e-12);
        assert!(k.dn_ramp < k.dn_instant && k.dn_ramp > 0.0);
        // The closed form matches a numerical heave integration.
        let v = k.v_eas_ms;
        let wing = c
            .surfaces
            .iter()
            .find(|s| s.kind == SurfaceKind::Wing)
            .unwrap();
        let cla = c
            .pitch_control
            .as_ref()
            .and_then(|p| p.cl_alpha_per_rad)
            .unwrap_or_else(|| {
                crate::tail::helmbold_slope(wing.span_m * wing.span_m / wing.area_m2)
            });
        let damp = 0.5 * crate::atmosphere::RHO0 * v * wing.area_m2 * cla;
        let f = k.dn_instant * cond.mass_kg * G;
        let (mut w, mut peak, dt) = (0.0, 0.0f64, 1e-5);
        for i in 0..200_000 {
            let drive = f * (i as f64 * dt / 0.5).min(1.0);
            let net = drive - damp * w;
            peak = peak.max(net / (cond.mass_kg * G));
            w += net / cond.mass_kg * dt;
        }
        assert!(
            (peak / k.dn_ramp - 1.0).abs() < 1e-3,
            "{peak} {}",
            k.dn_ramp
        );
    }

    #[test]
    fn cap_direction_and_speed_squared() {
        let c = contract();
        let x = crate::loading::conditions(&c)[0].cg_m[0];
        let ctl = Controls {
            dlc_dcl_up: Some(5.0),
            dlc_dcl_down: Some(-0.1),
            dlc_x_m: Some(x),
            ramp_s: 0.2,
            ..Default::default()
        };
        let r = compute(&c, &ctl, &limits).unwrap();
        assert!(r
            .cases
            .iter()
            .any(|k| k.capped && k.n_peak == 3.0 && k.speed == "VH"));
        let down: Vec<_> = r.cases.iter().filter(|k| k.control == "DLC down").collect();
        assert!(down.iter().all(|k| k.dlc_force_n < 0.0 && k.n_peak < 1.0));
        let (a, b) = (down[0], down[1]);
        assert!((b.dlc_force_n / a.dlc_force_n - (b.v_eas_ms / a.v_eas_ms).powi(2)).abs() < 1e-9);
    }

    #[test]
    fn input_rules() {
        let c = contract();
        let bad = [
            Controls {
                ramp_s: 0.5,
                ..Default::default()
            },
            Controls {
                tvc_up_n: Some(1.0),
                ramp_s: 0.5,
                ..Default::default()
            },
            Controls {
                tvc_up_n: Some(1.0),
                tvc_x_m: Some(0.0),
                ramp_s: 0.6,
                ..Default::default()
            },
            Controls {
                tvc_down_n: Some(1.0),
                tvc_x_m: Some(0.0),
                ramp_s: 0.5,
                ..Default::default()
            },
        ];
        for b in bad {
            assert!(compute(&c, &b, &limits).is_err(), "{b:?}");
        }
    }
}
