//! Engine mount loads, 14 CFR Part 23 (legacy detailed text, Amdt 23-48).
//!
//! Read from the printed pages of the 1 Jan 2017 edition (govinfo PDF, pp. 222-223):
//! * 23.361(a)(1): takeoff torque with 75 % of the limit loads of flight condition A (23.333(d)).
//! * 23.361(a)(2): maximum continuous torque with 100 % of the condition A limit loads.
//! * 23.361(a)(3): turbopropeller installations, takeoff torque times a propeller-control factor
//!   (1.6 in the absence of a rational analysis) with 1 g level flight loads.
//! * 23.361(c): the limit torque is the mean torque times 1.25 (turbopropeller), 1.33 (five or more
//!   cylinders) or 2, 3, 4 (four, three, two cylinders).
//! * 23.363: side load factor of at least 1.33, or one third of the condition A load factor, whichever is larger,
//!   independent of other flight conditions.
//!
//! * 23.371(a): gyroscopic, inertial and aerodynamic loads at maximum continuous rpm, under either
//!   (1) the conditions of 23.351 and 23.423 or (2) all possible combinations of a yaw velocity of
//!   2.5 rad/s, a pitch velocity of 1.0 rad/s, a normal load factor of 2.5 and maximum continuous thrust
//!   (printed p. 223). The gyroscopic moment is the cross product of the angular velocity of the
//!   airframe and the propeller angular momentum (polar inertia times angular speed): a pitch rate
//!   gives a yawing moment and a yaw rate a pitching moment, each of size `Ip * omega * rate`.
//!   Needs the contract 0.7 fields `prop_polar_inertia_kgm2`, `max_continuous_rpm` (and `rotation_sense`
//!   for the sign).
//!
//! Part 25 (1 Jan 2017 edition, Amdt 25-141, printed pp. 432-434; page images read for this module):
//! * 25.361(a)(1)(i), (ii): limit engine torque with 75 % (takeoff) or 100 % (maximum continuous) of the
//!   condition A limit loads; (a)(2)(i) turboprop = mean torque x 1.25; (a)(2)(ii) other turbine engines =
//!   the maximum accelerating torque (contract `max_accelerating_torque_nm`).
//! * 25.361(a)(3): 1 g level flight loads with the limit torque of (i) sudden maximum engine deceleration
//!   (`sudden_stop_torque_nm`) and (ii) the maximum acceleration of the engine (`max_accelerating_torque_nm`).
//!   (The printed 1 Jan 2017 text has no (b) or (c) for engines: 25.361(b) is the auxiliary power unit.)
//! * 25.362: ultimate loading condition of 1 g flight loads with the transient dynamic loads of a blade,
//!   shaft, bearing or support failure or a bird strike (`engine_failure_torque_nm`, from dynamic analysis),
//!   multiplied by 1.0 on engine mounts and pylons and 1.25 on adjacent supporting airframe structure.
//! * 25.371: loads, including gyroscopic loads, from the conditions of 25.331, 25.341, 25.349, 25.351,
//!   25.473, 25.479 and 25.481 with the engine at the maximum rotating speed appropriate to the condition;
//!   the 25.331(c)(1) pitch manoeuvre is carried to point A2 of 25.333(b). The section prints no angular
//!   velocity, so only the pitch manoeuvre rate is estimated (see `gyro_cases`).
//!
//! Not modelled: the propeller aerodynamic loads and maximum continuous thrust of 23.371, the
//! aerobatic combined-rate and commuter gust additions of 23.371(b), (c), turbine malfunction
//! torques (23.361(b)), engine failure (23.367), pressurised cabin and rear lift truss. Condition A is the governing point A of the full-load V-n diagram;
//! the contract carries only one power rating, so it is used for both torque conditions (conservative).

use crate::contract::{
    AngularCondition, Category, Contract, Issue, Propulsor, PropulsorKind, RotationSense, Severity,
};
use crate::units::G0;
use crate::vn::VnResult;
use std::f64::consts::PI;

#[derive(Clone, Debug, PartialEq)]
pub struct EngineCase {
    pub engine: String,
    pub label: String,
    pub clause: String,
    /// Limit torque about the propeller axis, N m (0 for the side load case).
    pub torque_nm: f64,
    /// Vertical inertia load at the engine CG, N (up positive).
    pub vertical_n: f64,
    /// Lateral inertia load at the engine CG, N.
    pub side_n: f64,
}

/// One gyroscopic condition of 23.371 for one engine, limit loads on the engine mount.
#[derive(Clone, Debug, PartialEq)]
pub struct GyroCase {
    pub engine: String,
    pub label: String,
    pub clause: String,
    /// Nose-up pitch velocity, rad/s (the magnitude is used; the largest load takes either sign).
    pub pitch_rate_rad_s: f64,
    /// Yaw velocity magnitude, rad/s.
    pub yaw_rate_rad_s: f64,
    /// Normal load factor applied to the engine mass.
    pub load_factor: f64,
    /// Vertical inertia load at the engine CG, N (n times the engine weight).
    pub vertical_n: f64,
    /// Propeller angular momentum `Ip * omega`, kg m2/s.
    pub angular_momentum_nms: f64,
    /// Magnitude of the pitching moment caused by the yaw velocity, N m.
    pub pitching_moment_nm: f64,
    /// Magnitude of the yawing moment caused by the pitch velocity, N m.
    pub yawing_moment_nm: f64,
    /// Square root of the sum of the squares of the two moments, N m.
    pub resultant_nm: f64,
    /// Signed moment on the mount about the body y axis (right; positive nose-up) for a nose-right yaw
    /// velocity; `None` without `rotation_sense`. A nose-left yaw velocity reverses it.
    pub pitching_moment_signed_nm: Option<f64>,
    /// Signed moment on the mount about the body z axis (up; positive nose-left) for a nose-up pitch
    /// velocity; `None` without `rotation_sense`. A nose-down pitch velocity reverses it.
    pub yawing_moment_signed_nm: Option<f64>,
}

/// Gyroscopic moments on the engine mount for a propeller of polar inertia `ip` (kg m2) turning at
/// `rpm`, with a pitch rate `q` (nose-up positive) and a yaw rate `r` (nose-right positive), both in
/// rad/s. Body axes x aft, y right, z up. Returns (moment about y, moment about z) in N m, the
/// moment the propeller exerts on the mount: `-(w x H)` with `H = s * Ip * Omega` along the x axis,
/// `s = -1` for clockwise seen from behind (the angular momentum vector points forward) and `+1`
/// for counterclockwise.
pub fn gyro_signed_moments(ip: f64, rpm: f64, sense: RotationSense, q: f64, r: f64) -> (f64, f64) {
    let hx = match sense {
        RotationSense::Clockwise => -1.0,
        RotationSense::Counterclockwise => 1.0,
    } * ip
        * (2.0 * PI * rpm / 60.0);
    // w = (0, q, -r); w x H = (0, w_z Hx, -w_y Hx); the mount feels the reaction.
    // `+ 0.0` turns a negative zero into zero.
    (r * hx + 0.0, q * hx + 0.0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineLoads {
    pub n_a: f64,
    pub cases: Vec<EngineCase>,
    pub gyro: Vec<GyroCase>,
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

/// Torque multiplier of 23.361(c) for a piston engine with `cylinders` cylinders.
pub fn piston_factor(cylinders: u32) -> f64 {
    match cylinders {
        0..=2 => 4.0,
        3 => 3.0,
        4 => 2.0,
        _ => 1.33,
    }
}

pub fn compute(
    c: &Contract,
    vn: &VnResult,
    cylinders: Option<u32>,
) -> Result<EngineLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, vn, cylinders))
}

fn compute_rules(
    c: &Contract,
    vn: &VnResult,
    cylinders: Option<u32>,
) -> Result<EngineLoads, Vec<Issue>> {
    let part25 = c.aircraft.cert_basis.is_part25();
    if !part25 && !c.aircraft.cert_basis.is_part23() {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "engine mount loads are implemented for far23 and far25 only",
            "Use cert_basis = \"far23\", \"cs23\", \"far25\" or \"cs25\".",
        )]);
    }
    let n_a = vn
        .diagrams
        .first()
        .and_then(|d| d.points.iter().find(|p| p.label == "A"))
        .map(|p| p.n)
        .unwrap_or(vn.n_pos);
    let mut issues = vec![if part25 {
        issue(
            Severity::Warning,
            "propulsion",
            "Part 25: the 25.362 transient loads other than torque and the 25.371 gyroscopic loads of the yaw, roll, gust and landing conditions (25.341, 25.349, 25.351, 25.473, 25.479, 25.481: no angular velocities are printed, so give them in [[angular_conditions]]) are not modelled; a steady roll about the spin axis gives no gyroscopic moment",
            "Take the transient loads of 25.362 and the angular velocities from your dynamic analysis; gyroscopic moment = H x angular velocity, H is in the gyroscopic table.",
        )
    } else {
        issue(
            Severity::Warning,
            "propulsion",
            "turbine malfunction torque (23.361(b)) and engine failure (23.367) are not modelled",
            "These need engine data the contract does not carry yet.",
        )
    }];
    if !part25 {
        let extra = match c.aircraft.category {
            Category::GaAerobatic => {
                "; the aerobatic row of 23.371(b) uses the (a)(2) rates at the limit load factor (see the warning)"
            }
            Category::Commuter => {
                "; the commuter gust case of 23.371(c) is the vertical inertia at the gust load factor only (no gust rotation rates)"
            }
            _ => "",
        };
        issues.push(issue(
            Severity::Warning,
            "propulsion",
            format!("23.371 gyroscopic moments only: the propeller aerodynamic loads and the maximum continuous thrust of 23.371(a) are not modelled{extra}"),
            "Add the propeller normal force and thrust loads from the propeller manufacturer to the engine mount design.",
        ));
    }
    // Speed of condition A (sea level, so TAS = EAS) for the pull-up pitch rate of 23.371(a)(1).
    let v_a = vn
        .diagrams
        .first()
        .and_then(|d| d.points.iter().find(|p| p.label == "A"))
        .map(|p| p.v_eas_ms);
    let mut gyro = Vec::new();
    let mut cases = Vec::new();
    // 25.363(a): the lateral factor is at least the largest obtained in the yawing conditions of 25.351.
    let n_yaw = if part25 {
        crate::tail25::yaw_lateral_factor(c)
    } else {
        None
    };
    if part25 && n_yaw.is_none() && c.rudder.is_none() {
        issues.push(issue(
            Severity::Warning,
            "rudder",
            "25.363(a): no [rudder] data, so the lateral factor of the 25.351 yaw conditions is not included; the side load is only the 1.33 or nA/3 minimum",
            "Add [rudder] to include the yaw-condition lateral factor.",
        ));
    }
    let gc = GyroCtx {
        part25,
        n_a,
        v_a,
        n_aerobatic: (c.aircraft.category == Category::GaAerobatic).then_some(vn.n_pos),
        user: &c.angular_conditions,
    };
    // 23.371(c): commuter category, the engine mount must also meet the gust conditions of 23.341.
    let n_gust = if !part25 && c.aircraft.category == Category::Commuter {
        vn.diagrams
            .iter()
            .flat_map(|d| d.points.iter())
            .filter(|p| p.kind == crate::vn::PointKind::Gust && p.n > 0.0)
            .map(|p| p.n)
            .fold(None, |m: Option<f64>, n| Some(m.map_or(n, |m| m.max(n))))
    } else {
        None
    };
    for e in &c.propulsion {
        let m = e.mass_kg;
        let w = m * G0;
        // 23.363 / 25.363: side load factor of at least 1.33 or one third of the condition A load factor;
        // Part 25 also takes the largest lateral factor of the yaw conditions of 25.351.
        let n_min = (n_a / 3.0).max(1.33);
        let (n_side, yaw_governs) = match n_yaw {
            Some(ny) if ny > n_min => (ny, true),
            _ => (n_min, false),
        };
        cases.push(EngineCase {
            engine: e.name.clone(),
            label: match (part25, yaw_governs) {
                (false, _) => "side load".into(),
                (true, true) => format!("side load, yaw condition factor {n_side:.2}"),
                (true, false) if n_yaw.is_some() => format!(
                    "side load, minimum governs (yaw {:.2})",
                    n_yaw.unwrap_or(0.0)
                ),
                (true, false) => "side load (lower bound)".into(),
            },
            clause: if part25 { "25.363(a)" } else { "23.363" }.into(),
            torque_nm: 0.0,
            vertical_n: 0.0,
            side_n: n_side * w,
        });
        if let Some(ng) = n_gust {
            cases.push(EngineCase {
                engine: e.name.clone(),
                label: format!("commuter gust load factor n = {ng:.2}"),
                clause: "23.371(c), 23.341".into(),
                torque_nm: 0.0,
                vertical_n: ng * w,
                side_n: 0.0,
            });
        }
        if (!part25 && e.kind.drives_propeller()) || (part25 && gyro_applies25(e)) {
            gyro_cases(e, &gc, &mut gyro, &mut issues);
        }
        if part25 && e.kind.is_turbine() {
            turbine_cases25(e, n_a, &mut cases, &mut issues);
        }
        let torque_factor = match e.kind {
            PropulsorKind::Turboprop => Some(1.25),
            PropulsorKind::Piston if part25 => {
                issues.push(issue(
                    Severity::Warning,
                    "propulsion",
                    format!("no torque case for piston engine '{}': 25.361 gives no piston torque factor", e.name),
                    "Use far23 for piston installations, or supply the limit torque from the engine manufacturer.",
                ));
                None
            }
            // Maximum accelerating torque cases are added by `turbine_cases25`.
            PropulsorKind::Turbofan | PropulsorKind::Turbojet | PropulsorKind::Apu if part25 => {
                None
            }
            PropulsorKind::Piston => {
                let cyl = cylinders.unwrap_or_else(|| {
                    issues.push(issue(
                        Severity::Warning,
                        "propulsion.cylinders",
                        format!(
                            "cylinder count of '{}' not given; 4 cylinders (factor 2) assumed",
                            e.name
                        ),
                        "Pass --cylinders <n> (23.361(c)(2), (3)).",
                    ));
                    4
                });
                Some(piston_factor(cyl))
            }
            _ => None,
        };
        let (Some(f), Some(p), Some(rpm)) = (torque_factor, e.power_w, e.rpm) else {
            if part25 && e.kind.is_turbine() && e.kind != PropulsorKind::Turboprop {
                continue;
            }
            issues.push(issue(
                Severity::Warning,
                "propulsion",
                format!(
                    "no torque case for '{}': needs a piston or turboprop kind with power_w and rpm",
                    e.name
                ),
                "Add power_w and rpm to the propulsor.",
            ));
            continue;
        };
        let mean = p / (2.0 * PI * rpm / 60.0);
        let limit = mean * f;
        cases.push(EngineCase {
            engine: e.name.clone(),
            label: "takeoff torque with 75% of condition A".into(),
            clause: if part25 {
                "25.361(a)(1)(i), (a)(2)(i)"
            } else {
                "23.361(a)(1), (c)"
            }
            .into(),
            torque_nm: limit,
            vertical_n: 0.75 * n_a * w,
            side_n: 0.0,
        });
        cases.push(EngineCase {
            engine: e.name.clone(),
            label: "maximum continuous torque with condition A".into(),
            clause: if part25 {
                "25.361(a)(1)(ii), (a)(2)(i)"
            } else {
                "23.361(a)(2), (c)"
            }
            .into(),
            torque_nm: limit,
            vertical_n: n_a * w,
            side_n: 0.0,
        });
        if e.kind == PropulsorKind::Turboprop {
            cases.push(EngineCase {
                engine: e.name.clone(),
                label: "takeoff torque with propeller control factor, 1 g".into(),
                clause: if part25 {
                    "25.361(a)(1)(iii)"
                } else {
                    "23.361(a)(3)"
                }
                .into(),
                torque_nm: if part25 { limit * 1.6 } else { mean * 1.6 },
                vertical_n: w,
                side_n: 0.0,
            });
        }
    }
    if cases.is_empty() {
        let mut errs = issues;
        errs.push(if c.propulsion.is_empty() {
            issue(
                Severity::Error,
                "propulsion",
                "no engines",
                "Add [[propulsion]] entries.",
            )
        } else {
            issue(
                Severity::Error,
                "propulsion",
                "no engine mount case could be computed for the engines given",
                "See the warnings above for what each engine needs.",
            )
        });
        return Err(errs);
    }
    Ok(EngineLoads {
        n_a,
        cases,
        gyro,
        assumptions: vec![
            "Mean torque = power / angular speed from power_w and rpm; the contract has one power rating, used for takeoff and maximum continuous (conservative).".to_string(),
            "Engine inertia loads act at the engine CG with the engine mass from the contract.".to_string(),
            "Loads are limit loads.".to_string(),
            "Gyroscopic moment = polar inertia x angular speed at maximum continuous rpm x pitch or yaw rate; the moment on the mount is that of the propeller reacting the airframe rotation. Pitch rate nose-up positive, yaw rate nose-right positive, body axes x aft, y right, z up.".to_string(),
        ],
        issues,
    })
}

/// True when a Part 25 engine has something that turns: a propeller or an engine rotor.
fn gyro_applies25(e: &Propulsor) -> bool {
    e.kind.drives_propeller() || e.kind.is_turbine()
}

/// Angular momentum `H` (kg m2/s) of the rotating parts of one engine at maximum rotating speed, with
/// the names of the contract fields that are missing. Part 23: propeller only. Part 25: propeller (if
/// both fields are given) plus engine rotor (if both are given), assumed to turn the same way.
fn angular_momentum(e: &Propulsor, part25: bool) -> (Option<f64>, Vec<&'static str>) {
    let mut missing = Vec::new();
    let mut h = None;
    let mut add = |x: f64| h = Some(h.unwrap_or(0.0) + x);
    if e.kind.drives_propeller() {
        match (e.prop_polar_inertia_kgm2, e.max_continuous_rpm) {
            (Some(ip), Some(rpm)) => add(ip * 2.0 * PI * rpm / 60.0),
            (a, b) => {
                if a.is_none() {
                    missing.push("prop_polar_inertia_kgm2");
                }
                if b.is_none() {
                    missing.push("max_continuous_rpm");
                }
            }
        }
    }
    if part25 {
        match (e.rotor_polar_inertia_kgm2, e.max_rotor_rpm) {
            (Some(ir), Some(rpm)) => {
                add(ir * 2.0 * PI * rpm / 60.0);
            }
            (a, b) => {
                // The rotor term is optional for an engine that drives a propeller.
                if !e.kind.drives_propeller() {
                    if a.is_none() {
                        missing.push("rotor_polar_inertia_kgm2");
                    }
                    if b.is_none() {
                        missing.push("max_rotor_rpm");
                    }
                }
            }
        }
    }
    (h, missing)
}

/// The gyroscopic conditions for one engine (23.371(a) for Part 23, 25.371 for Part 25). Without the
/// inertia and rpm nothing is computed and a warning says why.
struct GyroCtx<'a> {
    part25: bool,
    n_a: f64,
    v_a: Option<f64>,
    /// Limit positive load factor of the category, for the aerobatic combined-rate row of 23.371(b).
    n_aerobatic: Option<f64>,
    user: &'a [AngularCondition],
}

fn gyro_cases(e: &Propulsor, gc: &GyroCtx, out: &mut Vec<GyroCase>, issues: &mut Vec<Issue>) {
    let (part25, n_a, v_a) = (gc.part25, gc.n_a, gc.v_a);
    let sec = if part25 { "25.371" } else { "23.371" };
    let (h, missing) = angular_momentum(e, part25);
    let Some(h) = h else {
        issues.push(issue(
            Severity::Warning,
            "propulsion",
            format!(
                "no {sec} gyroscopic case for '{}': needs {}",
                e.name,
                missing.join(" and ")
            ),
            if part25 {
                "Add them to the propulsor (contract 0.8)."
            } else {
                "Add both to the propulsor (contract 0.7)."
            },
        ));
        return;
    };
    if !missing.is_empty() {
        issues.push(issue(
            Severity::Warning,
            "propulsion",
            format!(
                "{sec} gyroscopic case for '{}' is incomplete: {} not given, so that part is not included",
                e.name,
                missing.join(" and ")
            ),
            "Add them to the propulsor (contract 0.8).",
        ));
    }
    let w = e.mass_kg * G0;
    // (label, clause, pitch rate, yaw rate, load factor)
    let mut conds: Vec<(String, String, f64, f64, f64)> = Vec::new();
    if !part25 {
        conds.push((
            "yaw 2.5 rad/s, pitch 1.0 rad/s, n = 2.5".into(),
            "23.371(a)(2)".into(),
            1.0,
            2.5,
            2.5,
        ));
        if let Some(n) = gc.n_aerobatic.filter(|n| *n > 2.5) {
            conds.push((
                format!("yaw 2.5, pitch 1.0 rad/s at limit n = {n:.2} (estimate)"),
                "23.371(b)".into(),
                1.0,
                2.5,
                n,
            ));
            let msg = "23.371(b): aerobatic category. The rule asks for the load factors expected during the combined maximum yaw and pitch velocities, which are the designer's; ALDER pairs the 23.371(a)(2) rates with the limit load factor of the category (conservative if your manoeuvres are slower)";
            if !issues.iter().any(|i| i.message == msg) {
                issues.push(issue(
                    Severity::Warning,
                    "propulsion",
                    msg,
                    "Give the real combined rates and load factor of your aerobatic manoeuvres in [[angular_conditions]].",
                ));
            }
        }
    }
    for u in gc.user {
        conds.push((
            u.name.clone(),
            format!("{} (designer's rates)", u.clause),
            u.pitch_rate_rad_s,
            u.yaw_rate_rad_s,
            u.load_factor,
        ));
    }
    if let Some(v) = v_a.filter(|v| *v > 0.0) {
        if part25 {
            // 25.371 sends the pitch manoeuvre of 25.331(c)(1) to point A2 of 25.333(b); the dynamic
            // manoeuvre rate is not printed. ALDER's reading: steady pull-up rate g (n - 1) / VA, with
            // A2 at ALDER's VA = VS1 sqrt(n1), i.e. at point A (flagged; it is lower than the peak rate
            // of the prescribed control input).
            conds.push((
                "pitch manoeuvre to A2, rate g(n-1)/VA (estimate)".into(),
                "25.371, 25.331(c)(1)".into(),
                G0 * (n_a - 1.0) / v,
                0.0,
                n_a,
            ));
            let msg = "25.371 / 25.331(c)(1): the pitch velocity is the steady pull-up rate g (n - 1) / VA at point A (= A2 here, sea level) and the yaw velocity is taken as zero; 25.371 prints no angular velocities and the 25.331(c)(1) manoeuvre peak rate is higher";
            if !issues.iter().any(|i| i.message == msg) {
                issues.push(issue(
                    Severity::Warning,
                    "propulsion",
                    msg,
                    "Use H x (the pitch, yaw and roll rates of your manoeuvre simulation) for the final gyroscopic loads.",
                ));
            }
        } else {
            // 23.371(a)(1) points to 23.351 and 23.423. 23.423 gives pitch accelerations, not rates, and
            // 23.441(a) lets the yaw velocity be zero, so the rate is ALDER's reading: the steady pull-up
            // rate at condition A, q = g (n - 1) / V (flagged).
            conds.insert(
                0,
                (
                    "pull-up at condition A, rate g(n-1)/VA (estimate)".into(),
                    "23.371(a)(1)".into(),
                    G0 * (n_a - 1.0) / v,
                    0.0,
                    n_a,
                ),
            );
            let msg = "23.371(a)(1): 23.351 and 23.423 do not state angular velocities; the pitch velocity is the steady pull-up rate g (n - 1) / VA at condition A (sea level) and the yaw velocity is taken as zero (23.441(a))";
            if !issues.iter().any(|i| i.message == msg) {
                issues.push(issue(
                    Severity::Warning,
                    "propulsion",
                    msg,
                    "Use the 23.371(a)(2) rows unless the certification basis agrees a rate; they are larger.",
                ));
            }
        }
    }
    for (label, clause, q, r, n) in conds {
        let signed = e
            .rotation_sense
            // H already includes the speed: use a unit angular speed (1 rad/s = 60 / (2 pi) rpm).
            .map(|s| gyro_signed_moments(h, 60.0 / (2.0 * PI), s, q, r));
        out.push(GyroCase {
            engine: e.name.clone(),
            label,
            clause,
            pitch_rate_rad_s: q,
            yaw_rate_rad_s: r,
            load_factor: n,
            vertical_n: n * w,
            angular_momentum_nms: h,
            pitching_moment_nm: h * r,
            yawing_moment_nm: h * q,
            resultant_nm: h * (q * q + r * r).sqrt(),
            pitching_moment_signed_nm: signed.map(|m| m.0),
            yawing_moment_signed_nm: signed.map(|m| m.1),
        });
    }
}

/// Part 25 turbine engine cases that need manufacturer torque data: 25.361(a)(1) for turbofans and
/// turbojets (maximum accelerating torque), 25.361(a)(3) and 25.362. Missing data skips the case
/// with a warning (the validator warns too).
fn turbine_cases25(e: &Propulsor, n_a: f64, cases: &mut Vec<EngineCase>, issues: &mut Vec<Issue>) {
    let w = e.mass_kg * G0;
    let mut add = |label: &str, clause: &str, torque: f64, vertical: f64| {
        cases.push(EngineCase {
            engine: e.name.clone(),
            label: label.into(),
            clause: clause.into(),
            torque_nm: torque,
            vertical_n: vertical,
            side_n: 0.0,
        })
    };
    let skip = |issues: &mut Vec<Issue>, what: &str, field: &str| {
        issues.push(issue(
            Severity::Warning,
            "propulsion",
            format!("no {what} case for '{}': {field} not given", e.name),
            format!("Add {field} to the propulsor (contract 0.8), from the engine manufacturer."),
        ));
    };
    if e.kind == PropulsorKind::Apu {
        // 25.361(b): auxiliary power unit mounts and adjacent structure, 1 g with the limit torque of each
        // condition considered separately. 25.361(a)(1) and 25.362 are for engines.
        match e.sudden_stop_torque_nm {
            Some(t) => add("APU sudden maximum deceleration, 1 g", "25.361(b)(1)", t, w),
            None => skip(
                issues,
                "25.361(b)(1) APU sudden deceleration",
                "sudden_stop_torque_nm",
            ),
        }
        match e.max_accelerating_torque_nm {
            Some(t) => add("APU maximum acceleration, 1 g", "25.361(b)(2)", t, w),
            None => skip(
                issues,
                "25.361(b)(2) APU maximum acceleration",
                "max_accelerating_torque_nm",
            ),
        }
        return;
    }
    if e.kind != PropulsorKind::Turboprop {
        if let Some(t) = e.max_accelerating_torque_nm {
            // The contract carries one value; it is used for the takeoff and the maximum continuous case.
            add(
                "maximum accelerating torque with 75% of condition A",
                "25.361(a)(1)(i), (a)(2)(ii)",
                t,
                0.75 * n_a * w,
            );
            add(
                "maximum accelerating torque with condition A",
                "25.361(a)(1)(ii), (a)(2)(ii)",
                t,
                n_a * w,
            );
        } else {
            skip(
                issues,
                "25.361(a)(2)(ii) maximum accelerating torque",
                "max_accelerating_torque_nm",
            );
        }
    }
    match e.sudden_stop_torque_nm {
        Some(t) => add(
            "sudden maximum engine deceleration, 1 g",
            "25.361(a)(3)(i)",
            t,
            w,
        ),
        None => skip(
            issues,
            "25.361(a)(3)(i) sudden stop",
            "sudden_stop_torque_nm",
        ),
    }
    if let Some(t) = e.max_accelerating_torque_nm {
        add(
            "maximum acceleration of the engine, 1 g",
            "25.361(a)(3)(ii)",
            t,
            w,
        );
    }
    match e.engine_failure_torque_nm {
        Some(t) => {
            add(
                "ULTIMATE: engine failure transient on mount and pylon (x1.0), 1 g",
                "25.362(a), (b)(1)",
                t,
                w,
            );
            add(
                "ULTIMATE: engine failure transient on adjacent airframe (x1.25), 1 g",
                "25.362(a), (b)(2)",
                1.25 * t,
                w,
            );
        }
        None => skip(issues, "25.362 engine failure", "engine_failure_torque_nm"),
    }
}

pub fn to_json(e: &EngineLoads) -> String {
    use serde_json::json;
    let v = json!({
        "n_a": e.n_a, "assumptions": e.assumptions,
        "gyro": e.gyro.iter().map(|g| json!({
            "engine": g.engine, "label": g.label, "clause": g.clause,
            "pitch_rate_rad_s": g.pitch_rate_rad_s, "yaw_rate_rad_s": g.yaw_rate_rad_s,
            "load_factor": g.load_factor, "vertical_n": g.vertical_n,
            "angular_momentum_nms": g.angular_momentum_nms,
            "pitching_moment_nm": g.pitching_moment_nm, "yawing_moment_nm": g.yawing_moment_nm,
            "resultant_nm": g.resultant_nm,
            "pitching_moment_signed_nm": g.pitching_moment_signed_nm,
            "yawing_moment_signed_nm": g.yawing_moment_signed_nm})).collect::<Vec<_>>(),
        "issues": e.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "cases": e.cases.iter().map(|k| json!({
            "engine": k.engine, "label": k.label, "clause": k.clause,
            "torque_nm": k.torque_nm, "vertical_n": k.vertical_n, "side_n": k.side_n})).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    EngineCase { label, clause }
    GyroCase { label, clause }
    EngineLoads { cases, gyro, assumptions, issues }
}
crate::cs_result!(EngineLoads);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piston_torque_factors_23_361_c() {
        assert_eq!(piston_factor(6), 1.33);
        assert_eq!(piston_factor(5), 1.33);
        assert_eq!(piston_factor(4), 2.0);
        assert_eq!(piston_factor(3), 3.0);
        assert_eq!(piston_factor(2), 4.0);
    }
}
