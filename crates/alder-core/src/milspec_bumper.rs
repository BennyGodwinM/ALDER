//! MIL-A-8863C(AS) 3.14.5.2 tail bumper loads from over-rotation on take-off, Navy version (text read from the page
//! image, printed p. 30). **ESTIMATE.**
//!
//! The clause asks for the motion with full aft stick applied instantaneously, at all ground speeds up to take-off and
//! all weights from minimum flying to maximum design, with attitudes and pitch rates up to bumper contact, except that
//! the attitude of 0.9 CL max need not be exceeded. ALDER integrates one rigid-body degree of freedom about the main
//! wheel contact point `O`:
//!
//! ```text
//! (Iyy + m r^2) theta'' = q S c Cm + (q S CL - m g) a(theta) - T d
//! CL = CL0 + CLa alpha + CLd delta          Cm = Cm0 + Cma alpha + Cmd delta + Cmq theta' c / (2 V)
//! alpha = theta - a(theta) theta' / V       a(theta): distance of the CG ahead of O
//! ```
//!
//! then sizes the bumper load from the energy, `F = (0.5 I_O theta'^2 + M s / l) / (eta s)` with `M` the moment still
//! acting at contact, `l` the bumper's distance aft of `O`, `s` its stroke and `eta` its efficiency. The assumptions
//! are listed in the result.

use crate::contract::{Contract, GearType, Issue, Severity, SurfaceKind};
use crate::loading::conditions;
use crate::milspec_drop::ground_attitude_rad;
use crate::units::G0;

const DT_S: f64 = 0.001;
const T_MAX_S: f64 = 60.0;

#[derive(Clone, Copy, Debug)]
pub struct Input {
    /// Lift coefficient at zero pitch attitude (contract fuselage reference), take-off configuration.
    pub cl0: f64,
    /// Zero-lift-angle pitching moment about the CG; default `aero.cm0`.
    pub cm0: Option<f64>,
    /// Take-off CL max; default `aero.cl_max_takeoff`.
    pub cl_max: Option<f64>,
    pub takeoff_speed_ms: f64,
    pub speed_step_ms: f64,
    pub thrust_n: f64,
    /// Height of the thrust line above the CG, m (positive pushes the nose down).
    pub thrust_arm_m: f64,
    /// Bumper contact point, contract axes (x aft, z up), m.
    pub bumper_m: [f64; 2],
    pub skid: bool,
    pub stroke_m: Option<f64>,
    pub efficiency: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The full aft stick does not lift the nose at this speed.
    NoRotation,
    /// The nose rises but stops before the bumper or the attitude limit.
    Returns,
    /// 0.9 CL max attitude reached before the bumper: no bumper load required.
    AttitudeLimit,
    Contact,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rotation {
    pub condition: String,
    pub mass_kg: f64,
    pub speed_ms: f64,
    pub outcome: Outcome,
    pub time_s: f64,
    pub pitch_deg: f64,
    pub rate_rad_s: f64,
    /// The main wheels would have left the ground (lift above weight) before the end of the motion.
    pub liftoff: bool,
    /// Bumper vertical, drag and side load, N, when contact occurs and stroke and efficiency are given.
    pub load_n: Option<[f64; 3]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bumper {
    pub ground_deg: f64,
    pub contact_deg: f64,
    pub limit_deg: f64,
    pub runs: Vec<Rotation>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

/// Where the integration ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    pub reached: bool,
    pub time_s: f64,
    pub theta: f64,
    pub rate: f64,
    /// False when `check` returned false at some step before the end.
    pub check_held: bool,
}

/// Classical Runge-Kutta integration of `theta'' = acc(theta, theta')` from rest at `theta0` until `theta` reaches
/// `theta_stop`, the rate returns to zero, or the time limit. `check` is evaluated at every step.
pub fn integrate(
    acc: impl Fn(f64, f64) -> f64,
    check: impl Fn(f64, f64) -> bool,
    theta0: f64,
    theta_stop: f64,
    dt: f64,
    t_max: f64,
) -> End {
    let (mut t, mut th, mut w) = (0.0, theta0, 0.0);
    let mut held = check(th, w);
    while t < t_max {
        let (k1t, k1w) = (w, acc(th, w));
        let (k2t, k2w) = (
            w + 0.5 * dt * k1w,
            acc(th + 0.5 * dt * k1t, w + 0.5 * dt * k1w),
        );
        let (k3t, k3w) = (
            w + 0.5 * dt * k2w,
            acc(th + 0.5 * dt * k2t, w + 0.5 * dt * k2w),
        );
        let (k4t, k4w) = (w + dt * k3w, acc(th + dt * k3t, w + dt * k3w));
        let th1 = th + dt / 6.0 * (k1t + 2.0 * k2t + 2.0 * k3t + k4t);
        let w1 = w + dt / 6.0 * (k1w + 2.0 * k2w + 2.0 * k3w + k4w);
        held &= check(th1, w1);
        if th1 >= theta_stop {
            let f = (theta_stop - th) / (th1 - th);
            return End {
                reached: true,
                time_s: t + f * dt,
                theta: theta_stop,
                rate: w + f * (w1 - w),
                check_held: held,
            };
        }
        t += dt;
        th = th1;
        w = w1;
        if w <= 0.0 {
            break;
        }
    }
    End {
        reached: false,
        time_s: t,
        theta: th,
        rate: w,
        check_held: held,
    }
}

/// One airplane state about the main wheel contact.
#[derive(Clone, Copy, Debug)]
pub struct Airframe {
    pub mass_kg: f64,
    pub iyy_kgm2: f64,
    pub area_m2: f64,
    pub chord_m: f64,
    pub cl0: f64,
    pub cla: f64,
    pub cld: f64,
    pub cm0: f64,
    pub cma: f64,
    pub cmd: f64,
    pub cmq: f64,
    pub delta_rad: f64,
    /// Nose-down moment of the thrust, N m.
    pub thrust_moment_nm: f64,
    /// CG position relative to the main contact point, x aft and z up, m.
    pub cg_dx_m: f64,
    pub cg_dz_m: f64,
}

impl Airframe {
    fn inertia_o(&self) -> f64 {
        self.iyy_kgm2 + self.mass_kg * (self.cg_dx_m.powi(2) + self.cg_dz_m.powi(2))
    }

    /// Horizontal distance of the CG ahead of the contact point at attitude `th`.
    pub fn arm_m(&self, th: f64) -> f64 {
        -(self.cg_dx_m * th.cos() + self.cg_dz_m * th.sin())
    }

    fn height_m(&self, th: f64) -> f64 {
        self.cg_dz_m * th.cos() - self.cg_dx_m * th.sin()
    }

    /// Lift (N) and nose-up moment about the contact point (N m) at attitude `th`, rate `w`, speed `v` > 0.
    pub fn lift_and_moment(&self, v: f64, th: f64, w: f64) -> (f64, f64) {
        let a = self.arm_m(th);
        let q = 0.5 * crate::atmosphere::RHO0 * v * v;
        let alpha = th - a * w / v;
        let lift = q * self.area_m2 * (self.cl0 + self.cla * alpha + self.cld * self.delta_rad);
        let cm = self.cm0
            + self.cma * alpha
            + self.cmd * self.delta_rad
            + self.cmq * w * self.chord_m / (2.0 * v);
        let m = q * self.area_m2 * self.chord_m * cm + (lift - self.mass_kg * G0) * a
            - self.thrust_moment_nm;
        (lift, m)
    }

    fn accel(&self, v: f64, th: f64, w: f64) -> f64 {
        self.lift_and_moment(v, th, w).1 / self.inertia_o()
    }

    /// Main wheel reaction, N.
    fn reaction(&self, v: f64, th: f64, w: f64) -> f64 {
        let zdd = self.arm_m(th) * self.accel(v, th, w) - self.height_m(th) * w * w;
        self.mass_kg * (G0 + zdd) - self.lift_and_moment(v, th, w).0
    }

    /// Rotation at speed `v` from rest at `theta0` until `theta_stop`.
    pub fn rotate(&self, v: f64, theta0: f64, theta_stop: f64) -> End {
        integrate(
            |th, w| self.accel(v, th, w),
            |th, w| self.reaction(v, th, w) >= 0.0,
            theta0,
            theta_stop,
            DT_S,
            T_MAX_S,
        )
    }
}

fn issue(sev: Severity, path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: sev,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

pub fn compute(c: &Contract, inp: &Input) -> Result<Bumper, Vec<Issue>> {
    let fail = |path: &str, msg: &str, act: &str| vec![issue(Severity::Error, path, msg, act)];
    let Some(pc) = &c.pitch_control else {
        return Err(fail(
            "pitch_control",
            "3.14.5.2 needs the pitch control and stability derivatives",
            "Add [pitch_control] (stop deflection, Cm_delta, Cm_alpha, Cm_q) from your data.",
        ));
    };
    let Some(wing) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing) else {
        return Err(fail("surfaces", "no wing", "Add the wing to [[surfaces]]."));
    };
    let gear = match &c.gear {
        Some(g) if g.kind == GearType::Tricycle => g,
        _ => {
            return Err(fail(
                "gear",
                "3.14.5.2 over-rotation needs a tricycle gear",
                "Add [gear] with kind = \"tricycle\" and the legs.",
            ))
        }
    };
    let Some(cm0) = inp.cm0.or(c.aero.as_ref().and_then(|a| a.cm0)) else {
        return Err(fail(
            "--cm0",
            "no zero-angle pitching moment coefficient (take-off configuration)",
            "Pass --cm0 or set aero.cm0.",
        ));
    };
    let Some(cl_max) = inp
        .cl_max
        .or(c.aero.as_ref().and_then(|a| a.cl_max_takeoff))
    else {
        return Err(fail(
            "--cl-max",
            "no take-off CL max, needed for the 0.9 CL max attitude",
            "Pass --cl-max or set aero.cl_max_takeoff.",
        ));
    };
    let Some(cla) = pc
        .cl_alpha_per_rad
        .or(c.aero.as_ref().map(|a| a.cl_alpha_per_rad))
    else {
        return Err(fail(
            "pitch_control.cl_alpha_per_rad",
            "no lift-curve slope",
            "Set pitch_control.cl_alpha_per_rad or [aero].",
        ));
    };
    let finite = [
        inp.cl0,
        cm0,
        inp.thrust_n,
        inp.thrust_arm_m,
        inp.bumper_m[0],
        inp.bumper_m[1],
    ];
    if finite.iter().any(|x| !x.is_finite())
        || !(cl_max > 0.0 && cla > 0.0)
        || !(inp.takeoff_speed_ms > 0.0 && inp.takeoff_speed_ms < 500.0)
        || !(inp.speed_step_ms >= 0.5 && inp.speed_step_ms.is_finite())
    {
        return Err(fail(
            "inputs",
            "coefficients must be finite, speeds positive (take-off below 500 m/s, step at least 0.5 m/s)",
            "Check the values passed.",
        ));
    }
    if inp.stroke_m.is_some_and(|s| !(s > 0.0 && s.is_finite()))
        || inp.efficiency.is_some_and(|e| !(e > 0.0 && e <= 1.0))
    {
        return Err(fail(
            "--stroke-m / --efficiency",
            "the bumper stroke must be positive and the efficiency between 0 and 1",
            "Check the bumper data.",
        ));
    }
    let all = conditions(c);
    if all.is_empty() {
        return Err(fail("mass", "no mass items", "Add [[mass.items]]."));
    }
    let cgx0 = all[0].cg_m[0];
    let (aux, mains): (Vec<_>, Vec<_>) = gear.legs.iter().partition(|l| l.position_m[0] < cgx0);
    if aux.len() != 1 || mains.is_empty() {
        return Err(fail(
            "gear.legs",
            "expected the main legs and exactly one nose leg forward of the CG",
            "Give each leg a position.",
        ));
    }
    let nm = mains.len() as f64;
    let xm = mains.iter().map(|l| l.position_m[0]).sum::<f64>() / nm;
    let zm = mains.iter().map(|l| l.position_m[2]).sum::<f64>() / nm;
    let theta0 = ground_attitude_rad(aux[0].position_m, xm, zm);
    let (bx, bz) = (inp.bumper_m[0] - xm, inp.bumper_m[1] - zm);
    let contact = bz.atan2(bx);
    if bx <= 0.0 || contact <= theta0 {
        return Err(fail(
            "--bumper-x-m / --bumper-z-m",
            "the bumper must be aft of the main wheels and clear of the ground in the static attitude",
            "Check the bumper position and the gear positions.",
        ));
    }
    let limit = (0.9 * cl_max - inp.cl0) / cla;
    let mut issues = Vec::new();
    if inp.stroke_m.is_none() || inp.efficiency.is_none() {
        issues.push(issue(
            Severity::Warning,
            "--stroke-m / --efficiency",
            "bumper loads not computed: only contact and pitch rate are listed",
            "Pass the bumper stroke and efficiency (mean over peak load).",
        ));
    }
    if c.longitudinal.as_ref().and_then(|l| l.iyy_kgm2).is_none() {
        issues.push(issue(
            Severity::Warning,
            "longitudinal.iyy_kgm2",
            "not given: the pitch inertia is summed from the mass items, which under-estimates it unless they carry their own",
            "Give longitudinal.iyy_kgm2.",
        ));
    } else if all.len() > 1 {
        issues.push(issue(
            Severity::Warning,
            "longitudinal.iyy_kgm2",
            "one pitch inertia is used for every weight",
            "Run a contract per weight when the inertia changes much.",
        ));
    }
    let mut speeds = Vec::new();
    let mut k = 1.0;
    while k * inp.speed_step_ms < inp.takeoff_speed_ms - 1e-9 {
        speeds.push(k * inp.speed_step_ms);
        k += 1.0;
    }
    speeds.push(inp.takeoff_speed_ms);
    let delta = pc.max_deflection_deg.to_radians();
    let stop = contact.min(limit);
    let mut runs = Vec::new();
    for cond in &all {
        let air = Airframe {
            mass_kg: cond.mass_kg,
            iyy_kgm2: c
                .longitudinal
                .as_ref()
                .and_then(|l| l.iyy_kgm2)
                .unwrap_or_else(|| crate::tail::inertias(c, cond).0),
            area_m2: wing.area_m2,
            chord_m: wing.area_m2 / wing.span_m,
            cl0: inp.cl0,
            cla,
            cld: pc.cl_delta_per_rad.unwrap_or(0.0),
            cm0,
            cma: pc.cm_alpha_per_rad,
            cmd: pc.cm_delta_per_rad,
            cmq: pc.cm_q_per_rad,
            delta_rad: delta,
            thrust_moment_nm: inp.thrust_n * inp.thrust_arm_m,
            cg_dx_m: cond.cg_m[0] - xm,
            cg_dz_m: cond.cg_m[2] - zm,
        };
        if air.arm_m(theta0) <= 0.0 {
            return Err(fail(
                "mass",
                &format!(
                    "loading '{}': the CG is not ahead of the main wheels",
                    cond.name
                ),
                "Check the CG and gear positions.",
            ));
        }
        for &v in &speeds {
            let mut run = Rotation {
                condition: cond.name.clone(),
                mass_kg: cond.mass_kg,
                speed_ms: v,
                outcome: Outcome::NoRotation,
                time_s: 0.0,
                pitch_deg: theta0.to_degrees(),
                rate_rad_s: 0.0,
                liftoff: air.reaction(v, theta0, 0.0) < 0.0,
                load_n: None,
            };
            if stop <= theta0 {
                run.outcome = Outcome::AttitudeLimit;
            } else if air.lift_and_moment(v, theta0, 0.0).1 > 0.0 {
                let end = air.rotate(v, theta0, stop);
                run.time_s = end.time_s;
                run.pitch_deg = end.theta.to_degrees();
                run.rate_rad_s = end.rate;
                run.liftoff = !end.check_held;
                run.outcome = match (end.reached, contact <= limit) {
                    (false, _) => Outcome::Returns,
                    (true, false) => Outcome::AttitudeLimit,
                    (true, true) => Outcome::Contact,
                };
                if run.outcome == Outcome::Contact {
                    if let (Some(s), Some(eta)) = (inp.stroke_m, inp.efficiency) {
                        let moment = air.lift_and_moment(v, contact, end.rate).1.max(0.0);
                        let lever = bx * contact.cos() + bz * contact.sin();
                        let energy =
                            0.5 * air.inertia_o() * end.rate * end.rate + moment * s / lever;
                        let f = energy / (eta * s);
                        let drag = if inp.skid { 0.4 * f } else { 0.0 };
                        run.load_n = Some([f, drag, 0.2 * f]);
                    }
                }
            }
            runs.push(run);
        }
    }
    let assumptions = vec![
        "3.14.5.2 ESTIMATE: one rigid-body pitch degree of freedom about the main wheel contact point; constant ground speed, zero wind, sea-level density (ground speed = airspeed); full aft stick (the [pitch_control] stop deflection) applied instantaneously.".into(),
        "Loading conditions of the contract are the list of weights: add [[mass.conditions]] down to the minimum flying weight. One set of derivatives (Cm_alpha about the CG) serves every CG.".into(),
        "Aerodynamics are linear (CL0 and alpha measured from the contract fuselage reference), with no ground effect, downwash lag or stall; the 0.9 CL max attitude is (0.9 CLmax - CL0) / CL_alpha.".into(),
        "Main gear struts and tires rigid at the contract contact points, no rolling friction or longitudinal acceleration; thrust acts as a couple T x arm about the CG.".into(),
        "A run marked lift-off needed more lift than weight before the motion ended: the pivot on the ground no longer holds there, so treat its values with caution.".into(),
        "Bumper load: rotational energy plus the work of the remaining moment over the stroke, divided by efficiency x stroke; side 0.2 and, for a skid or pad, drag 0.4 times the vertical (3.14.5). Take-off only: 3.14.5.1 landing is separate (alder mil-supplement).".into(),
    ];
    Ok(Bumper {
        ground_deg: theta0.to_degrees(),
        contact_deg: contact.to_degrees(),
        limit_deg: limit.to_degrees(),
        runs,
        assumptions,
        issues,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs().max(1e-12), "{a} vs {b}");
    }

    #[test]
    fn integrator_against_constant_and_linear_acceleration() {
        // theta'' = 2: theta = t^2, so theta = 0.25 at t = 0.5 with rate 1.
        let e = integrate(|_, _| 2.0, |_, _| true, 0.0, 0.25, 1e-3, 10.0);
        assert!(e.reached);
        close(e.time_s, 0.5, 1e-6);
        close(e.rate, 1.0, 1e-6);
        // theta'' = c - k theta: theta = c/k (1 - cos(sqrt(k) t)), rate^2 = 2 c theta - k theta^2.
        let (c, k, th) = (3.0_f64, 4.0_f64, 1.0_f64);
        let e = integrate(|x, _| c - k * x, |_, _| true, 0.0, th, 1e-3, 10.0);
        close(e.time_s, (1.0 - k * th / c).acos() / k.sqrt(), 1e-5);
        close(e.rate, (2.0 * c * th - k * th * th).sqrt(), 1e-5);
        // A stop it never reaches: the rate returns to zero at theta = 2 c / k.
        let e = integrate(|x, _| c - k * x, |_, _| true, 0.0, 2.0, 1e-3, 10.0);
        assert!(!e.reached);
        close(e.theta, 2.0 * c / k, 1e-3);
    }

    #[test]
    fn rotation_matches_the_energy_integral() {
        // No alpha or rate terms: moment = M0 + (L - W) a(theta), an exact integral.
        let air = Airframe {
            mass_kg: 1000.0,
            iyy_kgm2: 2000.0,
            area_m2: 20.0,
            chord_m: 2.0,
            cl0: 0.2,
            cla: 0.0,
            cld: 0.0,
            cm0: 0.0,
            cma: 0.0,
            cmd: 0.5,
            cmq: 0.0,
            delta_rad: 0.4,
            thrust_moment_nm: 100.0,
            cg_dx_m: -0.3,
            cg_dz_m: 1.0,
        };
        let (v, t0, t1): (f64, f64, f64) = (40.0, 0.0, 0.2);
        let q = 0.5 * 1.225 * v * v;
        let lift = q * 20.0 * 0.2;
        let m0 = q * 20.0 * 2.0 * 0.5 * 0.4 - 100.0;
        // integral of a = -(dx sin - dz cos) between t0 and t1.
        let int_a = -((-0.3) * t1.sin() - t1.cos() + 1.0);
        let work = m0 * (t1 - t0) + (lift - 1000.0 * G0) * int_a;
        let io = 2000.0 + 1000.0 * (0.09 + 1.0);
        let e = air.rotate(v, t0, t1);
        assert!(e.reached && e.check_held);
        close(e.rate, (2.0 * work / io).sqrt(), 1e-6);
    }

    #[test]
    fn contact_load_from_energy() {
        let c =
            Contract::from_toml_str(include_str!("../../../examples/transport_far25_pitch.toml"))
                .unwrap();
        let mut c = c;
        // Main wheels moved to 0.8 m aft of the CG so that the elevator can rotate the airplane.
        let cg = crate::loading::conditions(&c)[0].cg_m[0];
        for l in c.gear.as_mut().unwrap().legs.iter_mut() {
            if l.position_m[0] > cg {
                l.position_m[0] = cg + 0.8;
            }
        }
        c.pitch_control = Some(crate::contract::PitchControl {
            max_deflection_deg: 25.0,
            max_deflection_nose_down_deg: None,
            deflection_va_deg: None,
            deflection_vc_deg: None,
            deflection_vd_deg: None,
            max_rate_deg_s: None,
            cm_delta_per_rad: 1.6,
            cm_alpha_per_rad: -0.9,
            cm_q_per_rad: -20.0,
            cl_alpha_per_rad: Some(5.2),
            cl_delta_per_rad: None,
            mistrim: None,
            system_input: None,
        });
        let inp = Input {
            cl0: 0.5,
            cm0: Some(0.0),
            cl_max: Some(2.0),
            takeoff_speed_ms: 90.0,
            speed_step_ms: 10.0,
            thrust_n: 0.0,
            thrust_arm_m: 0.0,
            bumper_m: [15.0, -1.6],
            skid: true,
            stroke_m: Some(0.2),
            efficiency: Some(0.5),
        };
        let r = compute(&c, &inp).unwrap();
        assert!(r.contact_deg > r.ground_deg);
        assert!(r.runs.iter().any(|x| x.outcome == Outcome::NoRotation));
        let hit = r
            .runs
            .iter()
            .find(|x| x.outcome == Outcome::Contact)
            .unwrap();
        let [f, d, s] = hit.load_n.unwrap();
        assert!(f > 0.0);
        close(d, 0.4 * f, 1e-12);
        close(s, 0.2 * f, 1e-12);
        // Without bumper data: contact listed, no load.
        let r = compute(
            &c,
            &Input {
                stroke_m: None,
                ..inp
            },
        )
        .unwrap();
        assert!(r.runs.iter().all(|x| x.load_n.is_none()));
        assert!(r.issues.iter().any(|i| i.path.contains("--stroke-m")));
    }
}
