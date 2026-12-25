//! High-lift and speed-control devices: 14 CFR 23.345, 23.373, 25.335(e)-(f), 25.345, 25.373 and 25.457
//! from the designer's flap-setting and device data (`[high_lift]`).
//!
//! Read from the rendered printed pages of the 1 Jan 2017 edition: Part 23 pp. 219-223, Part 25
//! pp. 427, 430-431, 434, 437.
//!
//! EASA: CS 23.345 and 23.373 (CS-23 Amendment 4, PDF pp. 34 and 37, AMC 23.345(d) p. 177) and
//! CS 25.335(e)-(f), 25.345, 25.373 and 25.457 (CS-25 Amendment 28, pp. 200-202, 227-228, 241 and
//! 248) state the same numbers and conditions. CS-23 takes the SI gust formula of 23.341
//! ([`gust_divisor`]).
//!
//! What is computed. For every flap position and every speed-control device setting: the design
//! speed checks, the symmetric manoeuvre and gust points, and for each point and loading condition
//! the balancing tail load and the wing root loads (and the fuselage maxima when the contract has a
//! fuselage). For the flaps also the normal force on one flap, with its hinge moment, actuator force
//! and support reactions, in the conditions of 25.345(a)-(b), 23.345(a) and (d) and, for Part 25,
//! between adjacent positions (25.457).
//!
//! Approximations, all of them stated in the result:
//! * The lift increment of a flap or device (`delta_cl q S`) is spread over its span in proportion to
//!   the local chord; the rest of the wing lift keeps the clean distribution (Schrenk, Weissinger
//!   with `aero.span_loading`, or `aero.sectional`). This is an engineering approximation, not part of the regulation.
//! * The pitching-moment coefficient given for the position is applied over the whole span in
//!   proportion to chord squared.
//! * The 25.345(a)(2) gust is the 1-cosine gust of `Uds` = 25 ft/s and `H` = 12.5 mean chords on a
//!   rigid airplane free to heave, with indicial (Wagner and Kuessner, Jones' approximations) lift.
//!   Pitch and elastic modes are not included.
//! * The flap mechanism is solved by statics: the flap normal force at the spanwise centroid of the
//!   flap on two supports, the hinge moment reacted by one actuator. Flap weight and chordwise forces
//!   are not included.

use crate::atmosphere::{isa, RHO0};
use crate::contract::{
    Contract, FlapPhase, FlapSetting, Issue, PropulsorKind, SectionalDistribution, Severity,
    SurfaceKind,
};
use crate::flaps::ASSUMED_PROP_EFFICIENCY;
use crate::gustdyn::{self, DynInputs, Planform};
use crate::loading::{conditions, Condition};
use crate::tail::TailCase;
use crate::units::*;
use crate::vn::{
    err, gust_altitudes, gust_divisor, gust_load_factor, lerp, warn, PointKind, VnDiagram, VnPoint,
    VnResult,
};
use std::f64::consts::PI;

/// Flap gust velocity (ft/s EAS), 23.345(a)(2) and 25.345(a)(2); also the head-on gust of 23.345(d)(1)
/// and 25.345(b)(2).
pub const FLAP_GUST_FPS: f64 = 25.0;
/// Gradient distance of the 25.345(a)(2) gust in mean geometric chords.
pub const FLAP_GUST_CHORDS: f64 = 12.5;

/// One airplane condition with a flap position or a speed-control device.
#[derive(Clone, Debug, PartialEq)]
pub struct AirplaneCase {
    /// Name of the flap setting or speed device.
    pub item: String,
    pub condition: String,
    pub mass_kg: f64,
    pub point: String,
    pub clause: String,
    pub v_eas_ms: f64,
    pub n: f64,
    /// Balancing tail load, N, up.
    pub tail_load_n: f64,
    pub wing_lift_n: f64,
    /// Limit loads at the right wing root.
    pub root_shear_n: f64,
    pub root_bending_nm: f64,
    pub root_torsion_nm: f64,
    /// The root moment about the fore-and-aft axis, the one the dynamic gust increments are
    /// (`root_bending_nm` is taken across the elastic axis).
    pub root_mx_nm: f64,
    /// Largest fuselage shear and bending of the case (with their signs), when there is a fuselage.
    pub fuselage_shear_n: Option<f64>,
    pub fuselage_bending_nm: Option<f64>,
}

/// Load on one flap (one side).
#[derive(Clone, Debug, PartialEq)]
pub struct FlapLoad {
    pub item: String,
    pub case: String,
    pub clause: String,
    /// Free-stream speed, m/s EAS.
    pub v_eas_ms: f64,
    pub q_pa: f64,
    pub cn: f64,
    pub normal_force_n: f64,
    /// Aerodynamic moment about the hinge axis, N m, positive tending to retract the flap.
    pub hinge_moment_nm: Option<f64>,
    pub actuator_n: Option<f64>,
    pub support_inboard_n: Option<f64>,
    pub support_outboard_n: Option<f64>,
}

/// A design speed requirement and the speed given.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeedCheck {
    pub item: String,
    pub clause: String,
    pub requirement: String,
    pub required_eas_ms: f64,
    pub design_eas_ms: f64,
    pub passes: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HighLiftResult {
    pub part: &'static str,
    pub speed_checks: Vec<SpeedCheck>,
    pub cases: Vec<AirplaneCase>,
    pub flap_loads: Vec<FlapLoad>,
    /// Fin side loads of the yawing manoeuvres and lateral gusts with a speed-control device extended
    /// (23.373(a), 25.373(a)), toward +y.
    pub fin_cases: Vec<TailCase>,
    pub not_computed: Vec<String>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

struct Ctx<'a> {
    c: &'a Contract,
    conds: Vec<Condition>,
    /// Total wing area (m2) and span of the first wing (m).
    area: f64,
    span: f64,
    taper: f64,
    wing_name: String,
    part25: bool,
}

fn interp(x: &[f64], y: &[f64], at: f64) -> f64 {
    let pts: Vec<(f64, f64)> = x.iter().copied().zip(y.iter().copied()).collect();
    lerp(&pts, at)
}

fn integral(x: &[f64], f: &[f64]) -> f64 {
    x.windows(2)
        .zip(f.windows(2))
        .map(|(x, f)| 0.5 * (f[0] + f[1]) * (x[1] - x[0]))
        .sum()
}

/// Spanwise lift shape of the wing with a flap or device: `(L - dL)` in the clean distribution and
/// `dL` over `eta0..eta1` in proportion to chord. Returns `(eta, shape)`; the integral of the shape
/// over `eta` is `l_w`.
pub fn lift_shape(
    c: &Contract,
    l_w: f64,
    d_l: f64,
    eta0: f64,
    eta1: f64,
) -> Option<(Vec<f64>, Vec<f64>)> {
    lift_shape_at(c, l_w, d_l, eta0, eta1, 0.0, 0.0)
}

/// [`lift_shape`] at a Mach number and dynamic pressure, which only Weissinger's method uses: the
/// clean distribution is then its additional load at `mach` plus `q` times the twist's zero-lift load.
fn lift_shape_at(
    c: &Contract,
    l_w: f64,
    d_l: f64,
    eta0: f64,
    eta1: f64,
    mach: f64,
    q: f64,
) -> Option<(Vec<f64>, Vec<f64>)> {
    let wing = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing)?;
    let pf = Planform {
        area_m2: wing.area_m2,
        span_m: wing.span_m,
        taper: wing.taper,
    };
    let eta = crate::wing::eta_nodes();
    let chord: Vec<f64> = eta.iter().map(|&e| pf.chord(e)).collect();
    let user = c
        .aero
        .as_ref()
        .and_then(|a| a.sectional.iter().find(|d| d.surface == wing.name));
    let semi = wing.span_m / 2.0;
    let weissinger = crate::wing::uses_weissinger(c, wing);
    let mut clean: Vec<f64> = match user {
        Some(d) => eta
            .iter()
            .map(|&e| interp(&d.eta, &d.cl_c_over_cref, e))
            .collect(),
        None if weissinger => {
            let y: Vec<f64> = eta.iter().map(|e| e * semi).collect();
            let pf = crate::wing::Planform::new(wing, 0.40);
            crate::wing::lift_density(c, wing, &pf, &y, mach)
        }
        None => eta
            .iter()
            .zip(&chord)
            .map(|(&e, &ch)| {
                0.5 * (ch / (wing.area_m2 / 2.0)
                    + 4.0 / (PI * semi) * (1.0 - e * e).max(0.0).sqrt())
            })
            .collect(),
    };
    let mut part: Vec<f64> = eta
        .iter()
        .zip(&chord)
        .map(|(&e, &ch)| if e >= eta0 && e <= eta1 { ch } else { 0.0 })
        .collect();
    let (ac, ap) = (integral(&eta, &clean), integral(&eta, &part));
    if ac == 0.0 || ap <= 0.0 {
        return None;
    }
    // The shape is only scaled by the wing module, so a vanishing total needs a small floor.
    let l_w = if l_w.abs() < 1e-3 { 1e-3 } else { l_w };
    for (cl, p) in clean.iter_mut().zip(part.iter_mut()) {
        *cl = (l_w - d_l) * *cl / ac + d_l * *p / ap;
    }
    // The shape is over eta: lift per unit eta is lift per unit span times the semi-span, both wings.
    if let Some(t) = crate::wing::twist_load(c, wing, mach, 0.25) {
        for (cl, b) in clean.iter_mut().zip(&t.density) {
            *cl += 2.0 * semi * q * b;
        }
    }
    Some((eta, clean))
}

struct Point {
    label: String,
    clause: String,
    v: f64,
    n: f64,
}

/// Flap or device state of a set of points.
struct Config {
    item: String,
    cm_ac: f64,
    delta_cl: f64,
    eta0: f64,
    eta1: f64,
}

/// The fuselage moment with flaps or a device out, whose cm_ac is a wing-body value.
fn flap_body_note(c: &Contract) -> String {
    match crate::wing::body_moment(c) {
        Some((_, k)) => format!("Fuselage pitching moment: each position's cm_ac is taken as the wing-body value at zero lift, so aero.body_cm0 is not added again; aero.body_dcm_dcl {k} moves the aerodynamic centre forward as with flaps up. If your cm_ac was measured at the lift of the condition, that change is counted twice."),
        None => "Fuselage pitching moment: only what is in each position's (wing-body) cm_ac; the forward movement of the aerodynamic centre with lift is NOT included (give aero.body_cm0 and aero.body_dcm_dcl).".into(),
    }
}

/// Wing (and fuselage) loads of one point of one loading condition.
fn airplane_case(cx: &Ctx, k: usize, cfg: &Config, p: &Point) -> Result<AirplaneCase, Vec<Issue>> {
    let cond = &cx.conds[k];
    let mut c2 = cx.c.clone();
    for s in c2.surfaces.iter_mut() {
        if s.kind == SurfaceKind::Wing {
            s.cm_ac = Some(cfg.cm_ac);
        }
    }
    // `[compressibility]` is clean-wing data: its CL max must not limit the load factor, nor its cm_ac
    // replace the position's moment.
    c2.compressibility = None;
    // The position's cm_ac is the wing-body value: only the change with lift of the fuselage is added.
    if let Some(a) = c2.aero.as_mut() {
        a.body_cm0 = a.body_cm0.map(|_| 0.0);
    }
    let l_t =
        crate::wing::balancing_tail_load(&c2, cfg.cm_ac, cond.cg_m[0], cond.mass_kg, p.n, p.v)
            .unwrap_or(0.0);
    let l_w = p.n * cond.mass_kg * G0 - l_t;
    let q = 0.5 * RHO0 * p.v * p.v;
    let mach = crate::flight_effects::slope_mach(cx.c, p.v, 0.0).unwrap_or(0.0);
    let twist_cm =
        cx.c.surfaces
            .iter()
            .find(|s| s.kind == SurfaceKind::Wing)
            .and_then(|w| crate::wing::twist_load(cx.c, w, mach, 0.25))
            .map_or(0.0, |t| t.cm);
    let Some((eta, shape)) = lift_shape_at(
        cx.c,
        l_w,
        q * cx.area * cfg.delta_cl,
        cfg.eta0,
        cfg.eta1,
        mach,
        q,
    ) else {
        return Err(vec![err(
            "high_lift",
            format!("'{}': the span range holds no wing station", cfg.item),
            "Widen eta_start..eta_end.",
        )]);
    };
    if let Some(a) = c2.aero.as_mut() {
        a.sectional.retain(|d| d.surface != cx.wing_name);
        a.sectional.push(SectionalDistribution {
            surface: cx.wing_name.clone(),
            source: format!("flap/device shape of '{}'", cfg.item),
            at_cl: 1.0,
            eta,
            cl_c_over_cref: shape,
            cm_c4: Vec::new(),
        });
    }
    let diagrams = cx
        .conds
        .iter()
        .take(k + 1)
        .enumerate()
        .map(|(i, cd)| VnDiagram {
            condition: cd.name.clone(),
            mass_kg: cd.mass_kg,
            wing_loading_pa: cd.mass_kg * G0 / cx.area,
            vs1_eas_ms: 0.0,
            vs_neg_eas_ms: 0.0,
            points: if i == k {
                vec![VnPoint {
                    label: format!("{} {}", cfg.item, p.label),
                    kind: PointKind::Maneuver,
                    v_eas_ms: p.v,
                    n: p.n,
                    clause: p.clause.clone(),
                    description: String::new(),
                    governs: true,
                    altitude_m: 0.0,
                }]
            } else {
                Vec::new()
            },
            envelope: Vec::new(),
            maneuver_upper: Vec::new(),
            maneuver_lower: Vec::new(),
            gust_upper: Vec::new(),
            gust_lower: Vec::new(),
        })
        .collect();
    let vn = VnResult {
        clause_set: String::new(),
        category: cx.c.aircraft.category,
        part: if cx.part25 { "25" } else { "23" },
        n_pos: 0.0,
        n_neg: 0.0,
        n_at_vd_neg: 0.0,
        vc_min_eas_ms: 0.0,
        vd_min_eas_ms: 0.0,
        diagrams,
        assumptions: Vec::new(),
        issues: Vec::new(),
    };
    let wing = crate::wing::compute_shaped(&c2, &vn, twist_cm, cx.c)?;
    let w = &wing.cases[0];
    let fus = c2
        .fuselage
        .as_ref()
        .and_then(|_| crate::fuselage::compute(&c2, &wing, None).ok())
        .and_then(|f| f.cases.into_iter().find(|fc| fc.label == w.label));
    Ok(AirplaneCase {
        item: cfg.item.clone(),
        condition: cond.name.clone(),
        mass_kg: cond.mass_kg,
        point: p.label.clone(),
        clause: p.clause.clone(),
        v_eas_ms: p.v,
        n: p.n,
        tail_load_n: w.tail_load_n,
        wing_lift_n: w.wing_lift_n,
        root_shear_n: w.root.shear_n,
        root_bending_nm: w.root.bending_nm,
        root_torsion_nm: w.root.torsion_nm,
        root_mx_nm: w.root.mx_nm,
        fuselage_shear_n: fus.as_ref().map(|f| f.max_shear_n),
        fuselage_bending_nm: fus.as_ref().map(|f| f.max_bending_nm),
    })
}

/// Stalling speed (m/s EAS) at `mass_kg` with `cl_max` on `area_m2`.
pub fn stall_speed(mass_kg: f64, area_m2: f64, cl_max: f64) -> f64 {
    (2.0 * mass_kg * G0 / (RHO0 * area_m2 * cl_max)).sqrt()
}

/// Load-factor increment of the 25.345(a)(2) gust at flap speed `v` (sea level): 1-cosine,
/// `Uds` = 25 ft/s, `H` = 12.5 mean geometric chords, rigid heave with indicial lift.
pub fn flap_gust_increment(
    mass_kg: f64,
    area_m2: f64,
    span_m: f64,
    taper: f64,
    a_per_rad: f64,
    v: f64,
) -> f64 {
    let model = gustdyn::build(&DynInputs {
        pitch: None,
        mass_kg,
        planform: Planform {
            area_m2,
            span_m,
            taper,
        },
        a_per_rad,
        rho_kgm3: isa(0.0).density_kgm3,
        v_tas_ms: v,
        wing_mass_per_strip_kg: None,
        modes: Vec::new(),
        unsteady: true,
        strip_x_m: None,
        downwash_lag: false,
        nacelle: None,
        torsion: None,
    });
    let h_ft = m_to_ft(FLAP_GUST_CHORDS * area_m2 / span_m);
    let peaks = gustdyn::respond(&model, ft_to_m(FLAP_GUST_FPS), v, h_ft);
    let i = model
        .outputs
        .iter()
        .position(|o| o.name == "n_cg")
        .expect("the model has a CG load factor output");
    peaks.max[i].max(-peaks.min[i])
}

fn check(
    out: &mut HighLiftResult,
    item: &str,
    clause: &str,
    requirement: String,
    required: f64,
    design: f64,
    severity: Severity,
) {
    let passes = design + 1e-9 >= required;
    out.speed_checks.push(SpeedCheck {
        item: item.into(),
        clause: clause.into(),
        requirement: requirement.clone(),
        required_eas_ms: required,
        design_eas_ms: design,
        passes,
    });
    if !passes {
        out.issues.push(Issue {
            severity,
            path: format!("high_lift: {item}"),
            message: format!(
                "design speed {design:.1} m/s is below {required:.1} m/s ({requirement}; {clause})"
            ),
            action: "Raise the design speed of this position, or correct its data.".into(),
        });
    }
}

fn speed_checks(cx: &Ctx, out: &mut HighLiftResult) {
    let c = cx.c;
    let h = c.high_lift.as_ref().expect("checked");
    let mtow = c.aircraft.mtow_kg;
    let (landing, landing_known) = match c.aircraft.max_landing_mass_kg {
        Some(m) => (m, true),
        None => (mtow, false),
    };
    for f in &h.flap_settings {
        let vf = f.v_design_eas_ms;
        if cx.part25 {
            match f.v_operating_eas_ms {
                Some(v) => check(
                    out,
                    &f.name,
                    "25.335(e)(1)",
                    "not below the recommended operating speed; the margin must be sufficient".into(),
                    v,
                    vf,
                    Severity::Error,
                ),
                None => out.not_computed.push(format!(
                    "25.335(e)(1) '{}': margin over the recommended operating speed (give v_operating_eas_ms)",
                    f.name
                )),
            }
            let (factor, mass, what, known) = match f.phase {
                FlapPhase::Takeoff => (1.6, mtow, "1.6 VS1 at maximum take-off weight", true),
                FlapPhase::Approach => (
                    1.8,
                    landing,
                    "1.8 VS1 at maximum landing weight",
                    landing_known,
                ),
                FlapPhase::Landing => (
                    1.8,
                    landing,
                    "1.8 VS0 at maximum landing weight",
                    landing_known,
                ),
                FlapPhase::EnRoute => continue,
            };
            let need = factor * stall_speed(mass, cx.area, f.cl_max);
            // 25.335(e)(2) lets the speeds of an automatic device be used; an assumed landing weight
            // only over-states the speed: both make a shortfall a warning.
            let sev = if f.automatic || !known {
                Severity::Warning
            } else {
                Severity::Error
            };
            let clause = "25.335(e)(3)";
            check(out, &f.name, clause, what.into(), need, vf, sev);
            if f.automatic && vf + 1e-9 < need {
                out.issues.push(warn(
                    "high_lift",
                    format!("'{}': automatic device; 25.335(e)(2) allows the programmed speed, confirm that it governs", f.name),
                    "Document the device schedule.",
                ));
            }
            if !known && f.phase != FlapPhase::Takeoff {
                out.issues.push(warn(
                    "aircraft.max_landing_mass_kg",
                    "missing; the 25.335(e)(3) approach and landing checks use the take-off weight",
                    "Give the maximum landing weight.",
                ));
            }
        } else if f.phase == FlapPhase::Landing {
            let Some(aero) = &c.aero else { continue };
            if f.automatic {
                out.not_computed.push(format!(
                    "23.345(b) minimum VF of '{}': replaced by the automatic device schedule (23.345(b)(3))",
                    f.name
                ));
                continue;
            }
            let need = (1.4 * stall_speed(mtow, cx.area, aero.cl_max_clean))
                .max(1.8 * stall_speed(mtow, cx.area, f.cl_max));
            check(
                out,
                &f.name,
                "23.345(b)",
                "1.4 VS or 1.8 VSF at the design weight".into(),
                need,
                vf,
                Severity::Error,
            );
        }
    }
    let vd = c.speeds.vd_eas_ms;
    for d in &h.speed_devices {
        let (margin, dd) = if cx.part25 {
            ("25.335(f)", "25.335(f)")
        } else {
            ("23.373(a)", "23.373(a)")
        };
        match d.v_operating_eas_ms {
            Some(v) => check(
                out,
                &d.name,
                margin,
                "not below the operating speed; the margin must be sufficient".into(),
                v,
                d.v_design_eas_ms,
                Severity::Error,
            ),
            None => out.not_computed.push(format!(
                "{margin} '{}': margin over the operating speed (give v_operating_eas_ms)",
                d.name
            )),
        }
        if cx.part25 && d.high_speed_descent {
            check(
                out,
                &d.name,
                dd,
                "VDD not below VD for a device used in high speed descents".into(),
                vd,
                d.v_design_eas_ms,
                Severity::Error,
            );
        }
    }
    if cx.part25 {
        out.issues.dedup();
    }
}

/// Manoeuvre and gust points of one flap position at one loading condition.
fn flap_points(cx: &Ctx, f: &FlapSetting, k: usize, heaviest: usize) -> Vec<Point> {
    let c = cx.c;
    let cond = &cx.conds[k];
    let aero = c.aero.as_ref().expect("checked");
    let a = f.cl_alpha_per_rad.unwrap_or(aero.cl_alpha_per_rad);
    let vs = stall_speed(cond.mass_kg, cx.area, f.cl_max);
    let vf = f.v_design_eas_ms;
    let en_route = f.phase == FlapPhase::EnRoute;
    let (n_man, man_clause, gust_clause) = match (cx.part25, en_route) {
        (true, true) => (
            crate::speeds::lower_factors(
                c,
                crate::vn25::n_limit_positive(c.aircraft.mtow_kg),
                -1.0,
                &mut Vec::new(),
            )
            .0,
            "25.345(c)(1), 25.337(b)",
            "25.345(c)(2), 25.341(a) (preliminary rigid estimate)",
        ),
        (true, false) => (2.0, "25.345(a)(1)", "25.345(a)(2)"),
        (false, _) => (2.0, "23.345(a)(1)", "23.345(a)(2), 23.341(c)"),
    };
    let point = |label: &str, clause: &str, v: f64, n: f64| Point {
        label: label.into(),
        clause: clause.into(),
        v,
        n,
    };
    let mut out = Vec::new();
    let va = vs * n_man.sqrt();
    if va < vf {
        out.push(point("FA", man_clause, va, n_man));
    }
    out.push(point("FF", man_clause, vf, n_man.min((vf / vs).powi(2))));
    let ng = if cx.part25 && !en_route {
        let a = a * crate::flight_effects::wing_slope_ratio(c, vf, 0.0);
        1.0 + flap_gust_increment(cond.mass_kg, cx.area, cx.span, cx.taper, a, vf)
    } else {
        let ws_psf = cond.mass_kg * G0 / cx.area / PA_PER_PSF;
        let cbar = m_to_ft(cx.area / cx.span);
        let alts = if en_route {
            gust_altitudes(&c.speeds)
        } else {
            vec![0.0]
        };
        alts.iter()
            .map(|&h| {
                let ude = if en_route && cx.part25 {
                    crate::vn25::uref_fps(m_to_ft(h))
                } else {
                    FLAP_GUST_FPS
                };
                let rho = isa(h).density_kgm3 / KGM3_PER_SLUGFT3;
                let a = a * crate::flight_effects::wing_slope_ratio(c, vf, h);
                let div = gust_divisor(c.aircraft.cert_basis);
                gust_load_factor(div, ws_psf, rho, cbar, a, ms_to_kt(vf), ude).0
            })
            .fold(1.0, f64::max)
    };
    out.push(point("FG+", gust_clause, vf, ng));
    out.push(point("FG-", gust_clause, vf, 2.0 - ng));
    if cx.part25 && !en_route {
        out.push(point(
            "FH",
            "25.345(b)(2) (head-on gust, n = 1.0)",
            vf + ft_to_m(FLAP_GUST_FPS),
            1.0,
        ));
    }
    if cx.part25 && f.phase == FlapPhase::Landing && k == heaviest {
        out.push(point(
            "F1.5",
            "25.345(d)",
            vf,
            1.5_f64.min((vf / vs).powi(2)),
        ));
    }
    out
}

/// Actuator-disc slipstream dynamic pressure (Pa) at flight speed `v` and shaft power `power_w`.
fn slipstream_q(v: f64, power_w: f64, diameter_m: f64) -> f64 {
    let rho = isa(0.0).density_kgm3;
    let thrust = ASSUMED_PROP_EFFICIENCY * power_w / v;
    let disc = PI * diameter_m * diameter_m / 4.0;
    0.5 * rho * (v * v + 2.0 * thrust / (rho * disc))
}

/// Extra flap force on the right-hand flap from the propeller slipstreams, N per unit `cn`:
/// `sum (q_slip - q) A_washed`. `None` when no engine gives the data.
fn washed(cx: &Ctx, v: f64, power_factor: f64, flap_area: f64) -> Option<f64> {
    let q = 0.5 * RHO0 * v * v;
    let mut area_left = flap_area;
    let mut sum = None;
    for e in &cx.c.propulsion {
        if !matches!(
            e.kind,
            PropulsorKind::Piston | PropulsorKind::Turboprop | PropulsorKind::Electric
        ) {
            continue;
        }
        let (Some(pw), Some(d), Some(a)) =
            (e.power_w, e.prop_diameter_m, e.flap_area_in_slipstream_m2)
        else {
            continue;
        };
        // Right-hand flap: engines on the right, half of a centreline engine's washed area.
        let a = if e.position_m[1] > 0.01 {
            a
        } else if e.position_m[1] < -0.01 {
            continue;
        } else {
            a / 2.0
        };
        let a = a.min(area_left);
        area_left -= a;
        *sum.get_or_insert(0.0) += (slipstream_q(v, power_factor * pw, d) - q) * a;
    }
    sum
}

fn flap_cn(c: &Contract, f: &FlapSetting) -> Option<f64> {
    f.cn_flap.or_else(|| {
        (f.phase == FlapPhase::Landing)
            .then(|| c.aero.as_ref().and_then(|a| a.cn_flap))
            .flatten()
    })
}

fn flap_load(
    cx: &Ctx,
    item: &str,
    case: &str,
    clause: &str,
    v: f64,
    cn: f64,
    extra: f64,
) -> FlapLoad {
    let h = cx.c.high_lift.as_ref().expect("checked");
    let g = h.flap.as_ref().expect("checked");
    let q = 0.5 * RHO0 * v * v;
    let force = cn * (q * g.area_m2 + extra);
    let cp = h
        .flap_settings
        .iter()
        .filter(|f| item.split(" to ").any(|n| n == f.name))
        .filter_map(|f| f.cp_chord_frac)
        .reduce(f64::max);
    let hinge = cp
        .zip(g.hinge_chord_frac)
        .map(|(cp, hinge)| force * (cp - hinge) * g.chord_m);
    let supports = g.support_eta.map(|[a, b]| {
        let pf = Planform {
            area_m2: cx.area,
            span_m: cx.span,
            taper: cx.taper,
        };
        // Spanwise centroid of the flap area, taken proportional to the local wing chord.
        let n = 100;
        let (mut m0, mut m1) = (0.0, 0.0);
        for i in 0..n {
            let e = g.eta_start + (g.eta_end - g.eta_start) * (i as f64 + 0.5) / n as f64;
            m0 += pf.chord(e);
            m1 += pf.chord(e) * e;
        }
        let eta_f = m1 / m0;
        let inboard = force * (b - eta_f) / (b - a);
        (inboard, force - inboard)
    });
    FlapLoad {
        item: item.into(),
        case: case.into(),
        clause: clause.into(),
        v_eas_ms: v,
        q_pa: q,
        cn,
        normal_force_n: force,
        hinge_moment_nm: hinge,
        actuator_n: hinge.zip(g.actuator_arm_m).map(|(m, arm)| m / arm),
        support_inboard_n: supports.map(|s| s.0),
        support_outboard_n: supports.map(|s| s.1),
    }
}

fn flap_loads(cx: &Ctx, heaviest: usize, out: &mut HighLiftResult) {
    let c = cx.c;
    let h = c.high_lift.as_ref().expect("checked");
    let (part, sect) = if cx.part25 {
        ("25", "25.457")
    } else {
        ("23", "23.345(d)")
    };
    if h.flap_settings.is_empty() {
        return;
    }
    let Some(g) = &h.flap else {
        out.not_computed.push(format!(
            "{sect} flap, mechanism and support loads: give high_lift.flap"
        ));
        return;
    };
    let mass = cx.conds[heaviest].mass_kg;
    let head_on = ft_to_m(FLAP_GUST_FPS);
    for f in &h.flap_settings {
        let Some(cn) = flap_cn(c, f) else {
            out.not_computed.push(format!(
                "{sect} flap loads of '{}': give cn_flap for the position",
                f.name
            ));
            continue;
        };
        let vf = f.v_design_eas_ms;
        let a_clause = format!("{part}.345(a), {sect}");
        out.flap_loads.push(flap_load(
            cx,
            &f.name,
            "design flap speed",
            &a_clause,
            vf,
            cn,
            0.0,
        ));
        if f.cp_chord_frac.is_none() || g.hinge_chord_frac.is_none() {
            out.not_computed.push(format!(
                "{sect} hinge moment of '{}': give cp_chord_frac and flap.hinge_chord_frac",
                f.name
            ));
        }
        let slip = |case: &str,
                    clause: &str,
                    v: f64,
                    power_factor: f64,
                    out: &mut HighLiftResult| {
            match washed(cx, v, power_factor, g.area_m2) {
                Some(extra) => out
                    .flap_loads
                    .push(flap_load(cx, &f.name, case, clause, v, cn, extra)),
                None => out.not_computed.push(format!(
                    "{clause} '{}', {case}: give power_w, prop_diameter_m and flap_area_in_slipstream_m2 of the propellers that wash the flap (none means no slipstream on the flap)",
                    f.name
                )),
            }
        };
        if cx.part25 {
            if f.phase == FlapPhase::EnRoute {
                continue;
            }
            out.flap_loads.push(flap_load(
                cx,
                &f.name,
                "head-on gust 25 ft/s",
                "25.345(b)(2), 25.457",
                vf + head_on,
                cn,
                0.0,
            ));
            slip(
                "slipstream, maximum continuous power at VF",
                "25.345(b)(1)",
                vf,
                1.0,
                out,
            );
            slip(
                "slipstream, take-off power at 1.4 VS",
                "25.345(b)(1)",
                1.4 * stall_speed(mass, cx.area, f.cl_max),
                1.0,
                out,
            );
        } else if f.phase == FlapPhase::Landing {
            // Fully extended flaps: 23.345(d).
            out.flap_loads.push(flap_load(
                cx,
                &f.name,
                "head-on gust 25 ft/s",
                "23.345(d)(1)",
                vf + head_on,
                cn,
                washed(cx, vf + head_on, 0.75, g.area_m2).unwrap_or(0.0),
            ));
            slip(
                "slipstream, maximum take-off power",
                "23.345(d)(2)",
                vf,
                1.0,
                out,
            );
        }
    }
    if cx.part25 {
        for w in h.flap_settings.windows(2) {
            let (Some(a), Some(b)) = (flap_cn(c, &w[0]), flap_cn(c, &w[1])) else {
                continue;
            };
            out.flap_loads.push(flap_load(
                cx,
                &format!("{} to {}", w[0].name, w[1].name),
                "transition (larger CN at the higher design speed)",
                "25.457",
                w[0].v_design_eas_ms.max(w[1].v_design_eas_ms),
                a.max(b),
                0.0,
            ));
        }
    }
}

fn device_cases(cx: &Ctx, out: &mut HighLiftResult) -> Result<(), Vec<Issue>> {
    let c = cx.c;
    let h = c.high_lift.as_ref().expect("checked");
    if h.speed_devices.is_empty() {
        return Ok(());
    }
    let part = if cx.part25 { "25" } else { "23" };
    let vn = match crate::vn::compute(c) {
        Ok(v) => v,
        Err(e) => {
            out.not_computed.push(format!(
                "{part}.373 device cases: the clean V-n diagram cannot be computed ({})",
                e.iter()
                    .map(|i| format!("{}: {}", i.path, i.message))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
            return Ok(());
        }
    };
    let (vc, vd) = (c.speeds.vc_eas_ms, c.speeds.vd_eas_ms);
    let man = if cx.part25 {
        "25.373(a), 25.333(b), 25.337"
    } else {
        "23.373(a), 23.333(b), 23.337"
    };
    let gust = if cx.part25 {
        "25.373(a), 25.341(a) (preliminary rigid estimate)"
    } else {
        "23.373(a), 23.333(c), 23.341"
    };
    for d in &h.speed_devices {
        let top = d.v_design_eas_ms.min(vd);
        if d.v_design_eas_ms > vd + 1e-9 {
            out.issues.push(warn(
                "high_lift.speed_devices",
                format!(
                    "'{}': design speed above VD; cases are taken up to VD",
                    d.name
                ),
                "Check the device design speed.",
            ));
        }
        let cfg = Config {
            item: d.name.clone(),
            cm_ac: d.cm_ac,
            delta_cl: d.delta_cl,
            eta0: d.eta_start,
            eta1: d.eta_end,
        };
        for (k, dg) in vn.diagrams.iter().enumerate() {
            let (n1, n_neg) = (vn.n_pos, vn.n_neg);
            let va = (dg.vs1_eas_ms * n1.sqrt()).min(top);
            let vg = (dg.vs_neg_eas_ms * (-n_neg).sqrt()).min(top);
            let point = |label: &str, clause: &str, v: f64, n: f64| Point {
                label: label.into(),
                clause: clause.into(),
                v,
                n,
            };
            let mut points = vec![point("A", man, va, n1.min((va / dg.vs1_eas_ms).powi(2)))];
            if top > va + 1e-9 {
                points.push(point("D", man, top, n1));
            }
            points.push(point(
                "G",
                man,
                vg,
                n_neg.max(-(vg / dg.vs_neg_eas_ms).powi(2)),
            ));
            if top > vg + 1e-9 {
                points.push(point("E", man, top, lerp(&dg.maneuver_lower, top)));
            }
            if vc < top - 1e-9 {
                points.push(point("C+", gust, vc, lerp(&dg.gust_upper, vc)));
                points.push(point("C-", gust, vc, lerp(&dg.gust_lower, vc)));
            }
            points.push(point("VDD+", gust, top, lerp(&dg.gust_upper, top)));
            points.push(point("VDD-", gust, top, lerp(&dg.gust_lower, top)));
            for p in &points {
                out.cases.push(airplane_case(cx, k, &cfg, p)?);
            }
        }
    }
    device_fin_cases(cx, &vn, out);
    if cx.part25 {
        out.assumptions.push(
            "25.373(a): the dynamic gust and continuous turbulence loads of 25.341 with each device extended (vertical and lateral) are computed by `alder gust` and `alder turbulence` (each also with `--lateral`); the gust points here are the rigid preliminary estimate.".to_string(),
        );
    }
    Ok(())
}

/// 23.373(a) / 25.373(a): the yawing manoeuvres (23.441 or 25.351) and lateral gusts (the rigid formula of
/// 23.443(c)) with each device extended, at speeds up to its design speed.
fn device_fin_cases(cx: &Ctx, vn: &crate::vn::VnResult, out: &mut HighLiftResult) {
    let c = cx.c;
    let h = c.high_lift.as_ref().expect("checked");
    let part = if cx.part25 { "25" } else { "23" };
    let Some(vt) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail) else {
        out.not_computed.push(format!(
            "{part}.373(a) yawing manoeuvres and lateral gusts with a device extended: no vertical tail in [[surfaces]]"
        ));
        return;
    };
    let (vc0, vd0) = (c.speeds.vc_eas_ms, c.speeds.vd_eas_ms);
    if c.rudder.is_none() {
        out.not_computed.push(format!(
            "{part}.373(a) yawing manoeuvres with a device extended: give [rudder]"
        ));
    } else if c.speeds.va_eas_ms.is_none() {
        out.not_computed.push(format!(
            "{part}.373(a) yawing manoeuvres with a device extended: give speeds.va_eas_ms"
        ));
    }
    for d in &h.speed_devices {
        let top = d.v_design_eas_ms.min(vd0);
        // The same airplane with the speeds cut at the device speed and the device's directional data.
        let mut m = c.clone();
        m.speeds.vc_eas_ms = vc0.min(top);
        m.speeds.vd_eas_ms = top;
        m.speeds.va_eas_ms = c.speeds.va_eas_ms.map(|v| v.min(top));
        let dir = d.directional.unwrap_or_default();
        if let (Some(r), Some(va0)) = (m.rudder.as_mut(), c.speeds.va_eas_ms) {
            let stop = r.max_deflection_deg;
            let at_va = r.deflection_va_deg.unwrap_or(stop).min(stop);
            // Below VA the same pilot force moves the rudder further (hinge moment ~ q d); between VA and VC
            // the deflection of VA is kept (conservative).
            let low = (at_va * (va0 / va0.min(top)).powi(2)).min(stop);
            r.deflection_va_deg = Some(low);
            if top < vc0 {
                r.deflection_vc_deg = Some(low);
            }
            r.cl_delta_per_rad = dir.rudder_cl_delta_per_rad.unwrap_or(r.cl_delta_per_rad);
            r.cl_alpha_per_rad = dir.fin_cl_alpha_per_rad.or(r.cl_alpha_per_rad);
            r.sideslip_per_deflection = dir
                .sideslip_per_deflection
                .unwrap_or(r.sideslip_per_deflection);
            r.yaw_damping_ratio = dir.yaw_damping_ratio.or(r.yaw_damping_ratio);
        }
        let mut cases: Vec<TailCase> = Vec::new();
        let mut issues = Vec::new();
        let mut notes = Vec::new();
        if let (Some(r), Some(_)) = (m.rudder.as_ref(), m.speeds.va_eas_ms) {
            if cx.part25 {
                crate::tail25::yaw_manoeuvre(&m, vt, r, &mut cases, &mut issues, &mut notes);
                // With the VC and VD speeds both at the device speed the two sets are the same.
                if m.speeds.vc_eas_ms >= m.speeds.vd_eas_ms {
                    cases.retain(|k| !k.label.contains("/ yaw VD "));
                }
            } else {
                crate::yaw::manoeuvres_23_441(&m, vt, &mut cases, &mut issues, &mut notes);
            }
        }
        // Lateral gusts: the VC gust up to VC, and at a higher device speed the velocity interpolated
        // between the VC and VD gusts.
        let f = if top > vc0 && vd0 > vc0 {
            (top - vc0) / (vd0 - vc0)
        } else {
            0.0
        };
        let clause = if cx.part25 {
            "25.341(a)(5) Uref, rigid 23.443(c) formula"
        } else {
            "23.443(a), (c)"
        };
        let mut gusts = Vec::new();
        crate::tail::vertical_gust_cases(
            &m,
            vt,
            &cx.conds,
            m.speeds.vc_eas_ms,
            top,
            &|ft| {
                let (at_vc, at_vd) = if cx.part25 {
                    let u = crate::vn25::uref_fps(ft);
                    (u, 0.5 * u)
                } else {
                    (
                        crate::vn::gust_velocity_fps(50.0, 25.0, ft),
                        crate::vn::gust_velocity_fps(25.0, 12.5, ft),
                    )
                };
                (at_vc, at_vc + (at_vd - at_vc) * f)
            },
            clause,
            &mut gusts,
            &mut issues,
        );
        if top <= vc0 {
            gusts.retain(|k| !k.label.ends_with("gust VD"));
        }
        for k in &mut gusts {
            k.label = k
                .label
                .replace("gust VD", "gust at the device speed")
                .replace(
                    "gust VC",
                    if top < vc0 {
                        "gust at the device speed"
                    } else {
                        "gust VC"
                    },
                );
        }
        cases.append(&mut gusts);
        if !cx.part25 {
            // 23.443(b) commuter gust at VB, when VB is within the device range.
            let mut b = Vec::new();
            crate::yaw::commuter_gusts(c, vt, vn, &cx.conds, 1.0, &mut b, &mut Vec::new());
            cases.extend(
                b.into_iter()
                    .filter(|k| k.label.ends_with("gust VB") && k.v_eas_ms <= top),
            );
        }
        for mut k in cases {
            k.label = format!("{}: {}", d.name, k.label);
            k.clause = format!("{part}.373(a), {}", k.clause);
            out.fin_cases.push(k);
        }
        for i in issues {
            if !out.issues.contains(&i) {
                out.issues.push(i);
            }
        }
        let given = [
            ("rudder effectiveness", dir.rudder_cl_delta_per_rad),
            ("fin slope", dir.fin_cl_alpha_per_rad),
            ("sideslip per deflection", dir.sideslip_per_deflection),
            ("yaw damping", dir.yaw_damping_ratio),
        ]
        .iter()
        .filter_map(|(n, x)| x.map(|x| format!("{n} {x}")))
        .collect::<Vec<_>>();
        out.assumptions.push(format!(
            "{part}.373(a) '{}', fin: yawing manoeuvres and lateral gusts up to {top:.1} m/s EAS (the device speed, at most VD); {}. The rudder deflection below VA grows as (VA/V)^2 up to the stop, and between VA and VC the VA value is used (conservative).",
            d.name,
            if given.is_empty() {
                "no [..directional] data for the device: it is taken not to change the fin, rudder or yaw stability".to_string()
            } else {
                format!("device values: {}", given.join(", "))
            }
        ));
        out.assumptions.extend(
            notes
                .into_iter()
                .map(|n| format!("'{}' extended: {n}", d.name)),
        );
    }
}

/// The 1 g level flight loads at `v_eas_ms` with a speed-control device extended, loading condition `k`
/// (the steady load `P_1g` of 25.341 for the device cases of 25.373(a)).
pub(crate) fn level_flight_trim(
    c: &Contract,
    device: &crate::contract::SpeedDevice,
    k: usize,
    v_eas_ms: f64,
) -> Result<AirplaneCase, Vec<Issue>> {
    let wings: Vec<_> = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .collect();
    let Some(wing) = wings.first() else {
        return Err(vec![err(
            "surfaces",
            "no wing",
            "Add the wing to [[surfaces]].",
        )]);
    };
    let cx = Ctx {
        c,
        area: wings.iter().map(|w| w.area_m2).sum(),
        span: wing.span_m,
        taper: wing.taper,
        wing_name: wing.name.clone(),
        conds: conditions(c),
        part25: true,
    };
    let cfg = Config {
        item: device.name.clone(),
        cm_ac: device.cm_ac,
        delta_cl: device.delta_cl,
        eta0: device.eta_start,
        eta1: device.eta_end,
    };
    let p = Point {
        label: "1g".into(),
        clause: "25.341(b)(1)".into(),
        v: v_eas_ms,
        n: 1.0,
    };
    airplane_case(&cx, k, &cfg, &p)
}

/// Compute the high-lift and speed-control device conditions.
pub fn compute(c: &Contract) -> Result<HighLiftResult, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c))
}

/// What the CS text and its AMC add to the conditions of the US rule.
fn cs_notes(c: &Contract, part25: bool, out: &mut HighLiftResult) {
    let h = c.high_lift.as_ref().expect("checked");
    if part25 {
        out.assumptions.push("AMC 25.333(b): VS0 and VS1 of 25.335(e) are 1 g stalling speeds; they are computed from each position's cl_max, so give the 1 g value.".into());
        if h.flap_settings
            .iter()
            .any(|f| f.phase == FlapPhase::EnRoute)
        {
            out.assumptions.push("AMC 25.345(c): the 25.341(a) gusts of an en-route position belong to the speeds VFC and VFD. One flap design speed is given and Uref is applied there in full: give VFD as v_design_eas_ms, which also covers VFC.".into());
            out.not_computed.push("CS 25.353 rudder control reversal with the en-route flap positions extended (`alder yaw` computes the clean airplane).".into());
        }
        return;
    }
    if h.flap_settings
        .iter()
        .any(|f| f.phase == FlapPhase::Landing)
    {
        out.assumptions.push("AMC 23.345(d): the slipstream effect may be limited to the flap area behind the propeller disc; give that area as flap_area_in_slipstream_m2.".into());
    }
    let fin = c.surfaces.iter().any(|s| s.kind == SurfaceKind::Vtail);
    if !h.speed_devices.is_empty() && fin {
        out.issues.extend(crate::basis::cs23_warning(
            c,
            "high_lift.speed_devices",
            "for a T-tail, the induced rolling moment of AMC 23.441 and 23.443 is not computed for the fin cases with a device extended",
            "Add it to the fin and tailplane attachment loads of a T-tail.",
        ));
    }
}

fn compute_rules(c: &Contract) -> Result<HighLiftResult, Vec<Issue>> {
    let part25 = c.aircraft.cert_basis.is_part25();
    if !c.aircraft.cert_basis.is_part23() && !part25 {
        return Err(vec![err(
            "aircraft.cert_basis",
            "high-lift and speed-control conditions are implemented for far23, cs23, far25 and cs25 only",
            "Use cert_basis = \"far23\", \"cs23\", \"far25\" or \"cs25\".",
        )]);
    }
    let Some(h) = &c.high_lift else {
        return Err(vec![err(
            "high_lift",
            "missing: the flap-position and speed-device conditions are not computed",
            "Add [[high_lift.flap_settings]] and/or [[high_lift.speed_devices]] (see `alder new`).",
        )]);
    };
    let mut errs = Vec::new();
    let wings: Vec<_> = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .collect();
    if wings.is_empty() {
        errs.push(err("surfaces", "no wing", "Add the wing to [[surfaces]]."));
    }
    if c.aero.is_none() {
        errs.push(err(
            "aero",
            "missing",
            "Add [aero] with cl_max_clean and cl_alpha_per_rad.",
        ));
    }
    if h.flap_settings.is_empty() && h.speed_devices.is_empty() {
        errs.push(err(
            "high_lift",
            "has no flap setting and no speed device",
            "Add at least one.",
        ));
    }
    let conds = conditions(c);
    if conds.is_empty() {
        errs.push(err("mass.items", "no loading condition", "Add mass items."));
    }
    if !errs.is_empty() {
        return Err(errs);
    }
    let cx = Ctx {
        c,
        area: wings.iter().map(|w| w.area_m2).sum(),
        span: wings[0].span_m,
        taper: wings[0].taper,
        wing_name: wings[0].name.clone(),
        conds,
        part25,
    };
    let heaviest = (0..cx.conds.len())
        .max_by(|&a, &b| cx.conds[a].mass_kg.total_cmp(&cx.conds[b].mass_kg))
        .expect("not empty");
    let mut out = HighLiftResult {
        part: if part25 { "25" } else { "23" },
        speed_checks: Vec::new(),
        cases: Vec::new(),
        flap_loads: Vec::new(),
        fin_cases: Vec::new(),
        not_computed: Vec::new(),
        assumptions: vec![
            "Limit loads. Flap manoeuvre and gust points at sea level (en route: the critical altitude).".into(),
            "The flap or device lift increment (delta_cl q S) is spread over its span in proportion to chord; the rest of the wing lift keeps the clean distribution (engineering approximation). The position's cm_ac is applied over the whole span.".into(),
            "Balancing tail load from moment balance about the CG with the position's cm_ac; drag, thrust, slipstream on the wing and pitching acceleration are not included in the airplane loads (23.345(c) permits this for Part 23).".into(),
            flap_body_note(c),
            "Flap loads are for one side, at the given CN: flap weight and chordwise forces are not included; supports and actuator by statics.".into(),
            format!("Slipstream on the flap: actuator-disc momentum theory, propeller efficiency {ASSUMED_PROP_EFFICIENCY} (assumed); the contract's one power rating stands for maximum continuous and take-off power."),
        ],
        issues: Vec::new(),
    };
    if wings
        .first()
        .is_some_and(|w| crate::wing::uses_weissinger(c, w))
    {
        out.assumptions.push("The clean distribution is Weissinger's (aero.span_loading) with the incompressible or Mach-stretched additional load at the flap speed, plus the zero-lift load of the clean wing's twist, whose couple is in the balancing tail load; the deflected flap's own effect on that shape is not computed.".into());
    }
    if part25 {
        out.assumptions.push(format!(
            "25.345(a)(2) gust: 1-cosine, Uds = {FLAP_GUST_FPS} ft/s, H = {FLAP_GUST_CHORDS} mean chords, rigid airplane in heave with indicial (Wagner, Kuessner; Jones' approximations) lift; no pitch or elastic modes. Lift slope: the position's cl_alpha_per_rad, else the clean one."
        ));
    }
    speed_checks(&cx, &mut out);
    for f in &h.flap_settings {
        if f.phase == FlapPhase::EnRoute && !part25 {
            out.not_computed.push(format!(
                "'{}': 23.345 covers take-off, approach and landing positions; en route high-lift positions are not computed for Part 23",
                f.name
            ));
            continue;
        }
        let (eta0, eta1) = match &h.flap {
            Some(g) => (g.eta_start, g.eta_end),
            None => {
                out.not_computed.push(format!(
                    "'{}' airplane loads: give high_lift.flap (the flap span)",
                    f.name
                ));
                continue;
            }
        };
        let cfg = Config {
            item: f.name.clone(),
            cm_ac: f.cm_ac,
            delta_cl: f.delta_cl,
            eta0,
            eta1,
        };
        for k in 0..cx.conds.len() {
            for p in flap_points(&cx, f, k, heaviest) {
                out.cases.push(airplane_case(&cx, k, &cfg, &p)?);
            }
        }
        if part25 && f.phase == FlapPhase::EnRoute {
            out.not_computed.push(format!(
                "25.345(c)(2) continuous turbulence of 25.341(b) with '{}'",
                f.name
            ));
        }
    }
    flap_loads(&cx, heaviest, &mut out);
    device_cases(&cx, &mut out)?;
    if c.aircraft.cert_basis.is_easa() {
        cs_notes(c, part25, &mut out);
    }
    if out.cases.iter().any(|k| !k.root_bending_nm.is_finite()) {
        return Err(vec![err(
            "high_lift",
            "a load is not a finite number",
            "Check the flap and device data.",
        )]);
    }
    Ok(out)
}

/// The case with the largest magnitude of `f` for one item.
pub fn governing<'a>(
    r: &'a HighLiftResult,
    item: &str,
    f: impl Fn(&AirplaneCase) -> f64,
) -> Option<&'a AirplaneCase> {
    r.cases
        .iter()
        .filter(|k| k.item == item)
        .max_by(|a, b| f(a).abs().total_cmp(&f(b).abs()))
}

crate::cite_fields! {
    AirplaneCase { point, clause }
    FlapLoad { case, clause }
    SpeedCheck { clause, requirement }
    HighLiftResult { speed_checks, cases, flap_loads, fin_cases, not_computed, assumptions, issues }
}
crate::cs_result!(HighLiftResult);

pub fn to_json(r: &HighLiftResult) -> String {
    use serde_json::json;
    let v = json!({
        "part": r.part,
        "speed_checks": r.speed_checks.iter().map(|s| json!({"item": s.item, "clause": s.clause,
            "requirement": s.requirement, "required_eas_ms": s.required_eas_ms,
            "design_eas_ms": s.design_eas_ms, "passes": s.passes})).collect::<Vec<_>>(),
        "cases": r.cases.iter().map(|k| json!({"item": k.item, "condition": k.condition,
            "mass_kg": k.mass_kg, "point": k.point, "clause": k.clause, "v_eas_ms": k.v_eas_ms,
            "n": k.n, "tail_load_n": k.tail_load_n, "wing_lift_n": k.wing_lift_n,
            "root_shear_n": k.root_shear_n, "root_bending_nm": k.root_bending_nm,
            "root_torsion_nm": k.root_torsion_nm, "fuselage_shear_n": k.fuselage_shear_n,
            "fuselage_bending_nm": k.fuselage_bending_nm})).collect::<Vec<_>>(),
        "flap_loads": r.flap_loads.iter().map(|k| json!({"item": k.item, "case": k.case,
            "clause": k.clause, "v_eas_ms": k.v_eas_ms, "q_pa": k.q_pa, "cn": k.cn,
            "normal_force_n": k.normal_force_n, "hinge_moment_nm": k.hinge_moment_nm,
            "actuator_n": k.actuator_n, "support_inboard_n": k.support_inboard_n,
            "support_outboard_n": k.support_outboard_n})).collect::<Vec<_>>(),
        "fin_cases": r.fin_cases.iter().map(|k| json!({"label": k.label, "condition": k.condition,
            "clause": k.clause, "v_eas_ms": k.v_eas_ms, "fin_force_n": k.total_n})).collect::<Vec<_>>(),
        "not_computed": r.not_computed,
        "assumptions": r.assumptions,
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}
