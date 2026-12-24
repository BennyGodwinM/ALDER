//! Effects on the balanced flight loads beyond the rigid, incompressible airplane, each from data the
//! designer gives:
//!
//! * compressibility, 23.321(c) and 25.321(b): `[compressibility]`, aerodynamic data against Mach number;
//! * thrust, drag and body moments, 25.321(d): `max_continuous_thrust_n` on the engines;
//! * redistribution by deflection, 23.301(c) and 25.301(c): `[wing_stiffness]` (used in [`crate::wing`]).
//!
//! Read from the page images of the 1 Jan 2017 edition (Part 23 printed pp. 216-217, Part 25 printed
//! pp. 422-423). The regulations state what must be taken into account and print no method: the methods
//! here are ALDER's and every result says what they are.

use crate::atmosphere::{isa, A0, RHO0};
use crate::contract::{Compressibility, Contract, Issue, Severity, SurfaceKind};
use crate::units::*;
use crate::vn::{gust_load_factor_us, gust_velocity_fps, PointKind, VnPoint};

/// Sea-level standard pressure, Pa.
const P0: f64 = 101_325.0;
/// Altitudes closer than this are one case, m.
const SAME_ALTITUDE_M: f64 = 100.0;

/// One flight point to be balanced.
#[derive(Clone, Debug, PartialEq)]
pub struct FlightPoint {
    /// Point id, unique within its V-n diagram ("A", "A@20000ft").
    pub id: String,
    pub clause: String,
    pub v_eas_ms: f64,
    pub n: f64,
    pub altitude_m: f64,
    /// Mach number, when compressibility data are given.
    pub mach: Option<f64>,
    /// Wing section pitching-moment coefficient.
    pub cm_ac: f64,
    /// Wing aerodynamic centre, fraction of chord.
    pub ac_frac: f64,
    /// Lift-curve slope per radian.
    pub cl_alpha: f64,
}

/// Linear interpolation, held at the end values outside the table.
pub(crate) fn interp(x: &[f64], y: &[f64], at: f64) -> f64 {
    if at <= x[0] {
        return y[0];
    }
    for i in 1..x.len() {
        if at <= x[i] {
            let t = (at - x[i - 1]) / (x[i] - x[i - 1]);
            return y[i - 1] + t * (y[i] - y[i - 1]);
        }
    }
    y[y.len() - 1]
}

fn delta(h_m: f64) -> f64 {
    isa(h_m).pressure_pa / P0
}

/// Mach number of an equivalent airspeed at a pressure altitude.
pub fn mach_of(v_eas_ms: f64, h_m: f64) -> f64 {
    v_eas_ms / (A0 * delta(h_m).sqrt())
}

/// Altitude at which the speed `v_eas_ms` reaches Mach `m`, when it lies between sea level and `top_m`.
fn crossover_m(v_eas_ms: f64, m: f64, top_m: f64) -> Option<f64> {
    if !(mach_of(v_eas_ms, 0.0) < m && mach_of(v_eas_ms, top_m) > m) {
        return None;
    }
    let (mut lo, mut hi) = (0.0, top_m);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if mach_of(v_eas_ms, mid) < m {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(0.5 * (lo + hi))
}

/// The altitudes of the compressibility cases: sea level, the design altitude, the highest altitude of
/// the contract and the altitudes at which VC reaches MC and VD reaches MD.
pub fn altitudes_m(c: &Contract) -> Vec<f64> {
    let sp = &c.speeds;
    let top = sp
        .max_operating_altitude_m
        .map_or(sp.design_altitude_m, |z| z.max(sp.design_altitude_m));
    let mut out = vec![0.0, sp.design_altitude_m, top];
    out.extend(
        sp.mc
            .and_then(|m| crossover_m(sp.vc_eas_ms, m, top))
            .into_iter()
            .chain(sp.md.and_then(|m| crossover_m(sp.vd_eas_ms, m, top))),
    );
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| (*a - *b).abs() < SAME_ALTITUDE_M);
    out
}

/// What the points of one diagram need beside themselves.
pub(crate) struct Airplane<'a> {
    pub c: &'a Contract,
    /// "23", "25" or "user".
    pub part: &'static str,
    /// Limit manoeuvring load factors.
    pub n_pos: f64,
    pub wing_area_m2: f64,
    pub cbar_m: f64,
    pub mass_kg: f64,
    /// Wing section moment of the contract.
    pub cm_ac: f64,
}

/// Uref or Ude (ft/s) of a gust point at an altitude; only its ratio between altitudes matters here.
fn gust_speed_fps(part: &str, label: &str, h_m: f64) -> f64 {
    let ft = m_to_ft(h_m);
    if part == "25" {
        return crate::vn25::uref_fps(ft);
    }
    let (base, at_50k) = match label.chars().next() {
        Some('B') => (66.0, 38.0),
        Some('D') => (25.0, 12.5),
        _ => (50.0, 25.0),
    };
    gust_velocity_fps(base, at_50k, ft)
}

impl Airplane<'_> {
    /// Gust load factor increment per unit of the terms that do not change with altitude or Mach.
    fn gust_factor(&self, label: &str, h_m: f64, v: f64, a: f64) -> f64 {
        let ws_psf = self.mass_kg * G0 / self.wing_area_m2 / PA_PER_PSF;
        let rho = isa(h_m).density_kgm3 / KGM3_PER_SLUGFT3;
        let (_, kg, _) = gust_load_factor_us(ws_psf, rho, m_to_ft(self.cbar_m), a, 1.0, 1.0);
        kg * a * gust_speed_fps(self.part, label, h_m) * v
    }

    fn stall_n(&self, v: f64, cl_max: f64) -> f64 {
        RHO0 * v * v * cl_max / (2.0 * self.mass_kg * G0 / self.wing_area_m2)
    }

    /// Speed (limited by MC or MD) and load factor of the point `p` at altitude `h`.
    fn at_altitude(&self, k: &Compressibility, p: &VnPoint, h: f64) -> (f64, f64) {
        let sp = &self.c.speeds;
        let aero = self.c.aero.as_ref().expect("the V-n needs [aero]");
        let dive = p.label.starts_with('D') || p.label == "E";
        let limit = if dive { sp.md } else { sp.mc };
        let v_max = limit.map_or(f64::INFINITY, |m| m * A0 * delta(h).sqrt());
        let v = p.v_eas_ms.min(v_max);
        if p.kind == PointKind::Gust {
            let base = self.gust_factor(&p.label, p.altitude_m, p.v_eas_ms, aero.cl_alpha_per_rad);
            let a = interp(&k.mach, &k.cl_alpha_per_rad, mach_of(v, h));
            let ratio = self.gust_factor(&p.label, h, v, a) / base;
            return (v, 1.0 + (p.n - 1.0) * ratio);
        }
        let cl_max = |m: f64| {
            if p.n >= 0.0 {
                interp(&k.mach, &k.cl_max_clean, m)
            } else if k.cl_max_neg.is_empty() {
                aero.cl_max_neg.unwrap_or(aero.cl_max_clean)
            } else {
                interp(&k.mach, &k.cl_max_neg, m)
            }
        };
        let target = if p.label == "C-man" {
            self.n_pos
        } else {
            p.n.abs()
        };
        // The stall-line corners move along the stall line with CL max.
        let v = if p.label == "A" || p.label == "G" {
            let ws = self.mass_kg * G0 / self.wing_area_m2;
            let mut va = p.v_eas_ms;
            for _ in 0..60 {
                let next = (2.0 * ws * target / (RHO0 * cl_max(mach_of(va, h)))).sqrt();
                va = 0.5 * (va + next);
            }
            va.min(v_max).min(sp.vd_eas_ms)
        } else {
            v
        };
        let n = target.min(self.stall_n(v, cl_max(mach_of(v, h))));
        (v, n.copysign(p.n))
    }

    /// The cases of one diagram: the points themselves, or with compressibility data each point at
    /// every altitude of [`altitudes_m`] and at its own gust altitude.
    pub(crate) fn points(&self, points: &[VnPoint]) -> Vec<FlightPoint> {
        let c = self.c;
        let a0 = c.aero.as_ref().map_or(0.0, |a| a.cl_alpha_per_rad);
        let Some(k) = &c.compressibility else {
            return points
                .iter()
                .map(|p| FlightPoint {
                    id: p.label.clone(),
                    clause: p.clause.clone(),
                    v_eas_ms: p.v_eas_ms,
                    n: p.n,
                    altitude_m: p.altitude_m,
                    mach: None,
                    cm_ac: self.cm_ac,
                    ac_frac: 0.25,
                    cl_alpha: a0,
                })
                .collect();
        };
        let rule = if self.part == "25" {
            "25.321(b)"
        } else {
            "23.321(c)"
        };
        let mut out = Vec::new();
        for p in points {
            let mut hs = altitudes_m(c);
            if p.altitude_m > 0.0
                && hs
                    .iter()
                    .all(|h| (h - p.altitude_m).abs() >= SAME_ALTITUDE_M)
            {
                hs.push(p.altitude_m);
                hs.sort_by(f64::total_cmp);
            }
            for h in hs {
                let (v, n) = self.at_altitude(k, p, h);
                let m = mach_of(v, h);
                let id = if h == 0.0 {
                    p.label.clone()
                } else {
                    format!("{}@{:.0}ft", p.label, m_to_ft(h))
                };
                out.push(FlightPoint {
                    id,
                    clause: format!("{}; {rule} M {m:.2} at {:.0} ft", p.clause, m_to_ft(h)),
                    v_eas_ms: v,
                    n,
                    altitude_m: h,
                    mach: Some(m),
                    cm_ac: if k.cm_ac.is_empty() {
                        self.cm_ac
                    } else {
                        interp(&k.mach, &k.cm_ac, m)
                    },
                    ac_frac: if k.ac_frac.is_empty() {
                        0.25
                    } else {
                        interp(&k.mach, &k.ac_frac, m)
                    },
                    cl_alpha: interp(&k.mach, &k.cl_alpha_per_rad, m),
                });
            }
        }
        out
    }
}

/// The largest tail lift-curve slope ratio at this equivalent airspeed over the altitudes of the
/// flight cases; `None` without `compressibility.tail_cl_alpha_ratio`.
pub fn tail_slope_ratio(c: &Contract, v_eas_ms: f64) -> Option<f64> {
    let k = c
        .compressibility
        .as_ref()
        .filter(|k| !k.tail_cl_alpha_ratio.is_empty())?;
    altitudes_m(c)
        .into_iter()
        .map(|h| interp(&k.mach, &k.tail_cl_alpha_ratio, mach_of(v_eas_ms, h)))
        .reduce(f64::max)
}

/// Report line for the fin forces of `alder yaw` under 23.321(c) / 25.321(b); `None` without
/// `[compressibility]`.
pub(crate) fn fin_note(c: &Contract) -> Option<String> {
    let rule = if c.aircraft.cert_basis.is_part25() {
        "25.321(b)"
    } else {
        "23.321(c)"
    };
    c.compressibility.as_ref().map(|k| {
        if k.tail_cl_alpha_ratio.is_empty() {
            format!("{rule}: the fin slopes are not Mach-corrected (give compressibility.tail_cl_alpha_ratio).")
        } else {
            format!("{rule}: the fin and rudder slopes are multiplied by your tail_cl_alpha_ratio at the Mach number of each speed, the largest over the flight altitudes.")
        }
    })
}

/// The Mach number at which lift-curve slopes are taken for a load computed at `v_eas_ms` and altitude
/// `h_m`: that of the speed and altitude, but no higher than MC (MD above VC). `None` without
/// `[compressibility]`. The load itself keeps its speed, so a speed above MC at altitude errs high.
pub(crate) fn slope_mach(c: &Contract, v_eas_ms: f64, h_m: f64) -> Option<f64> {
    c.compressibility.as_ref()?;
    let sp = &c.speeds;
    let limit = if v_eas_ms > sp.vc_eas_ms + 1e-9 {
        sp.md
    } else {
        sp.mc
    };
    let m = mach_of(v_eas_ms, h_m);
    Some(limit.map_or(m, |l| m.min(l)))
}

/// Whole-airplane (wing) lift-curve slope at [`slope_mach`] over `aero.cl_alpha_per_rad`; 1 without
/// `[compressibility]`. Multiply any low-speed wing slope or derivative by it.
pub(crate) fn wing_slope_ratio(c: &Contract, v_eas_ms: f64, h_m: f64) -> f64 {
    match (&c.compressibility, &c.aero, slope_mach(c, v_eas_ms, h_m)) {
        (Some(k), Some(a), Some(m)) => interp(&k.mach, &k.cl_alpha_per_rad, m) / a.cl_alpha_per_rad,
        _ => 1.0,
    }
}

/// Tail and fin lift-curve slope ratio (`compressibility.tail_cl_alpha_ratio`) at [`slope_mach`]; 1
/// without the data.
pub(crate) fn tail_ratio_at(c: &Contract, v_eas_ms: f64, h_m: f64) -> f64 {
    match (&c.compressibility, slope_mach(c, v_eas_ms, h_m)) {
        (Some(k), Some(m)) if !k.tail_cl_alpha_ratio.is_empty() => {
            interp(&k.mach, &k.tail_cl_alpha_ratio, m)
        }
        _ => 1.0,
    }
}

/// Wing section moment, aerodynamic-centre shift (fraction of chord, aft positive, from the quarter
/// chord), CL max and negative CL max at [`slope_mach`]; the given or `[aero]` values without data.
pub(crate) struct Section {
    pub cm_ac: f64,
    pub ac_shift: f64,
    pub cl_max: Option<f64>,
    pub cl_max_neg: Option<f64>,
}

pub(crate) fn section_at(c: &Contract, v_eas_ms: f64, h_m: f64, cm_ac: f64) -> Section {
    let mut out = Section {
        cm_ac,
        ac_shift: 0.0,
        cl_max: c.aero.as_ref().map(|a| a.cl_max_clean),
        cl_max_neg: c.aero.as_ref().and_then(|a| a.cl_max_neg),
    };
    let (Some(k), Some(m)) = (&c.compressibility, slope_mach(c, v_eas_ms, h_m)) else {
        return out;
    };
    if !k.cm_ac.is_empty() {
        out.cm_ac = interp(&k.mach, &k.cm_ac, m);
    }
    if !k.ac_frac.is_empty() {
        out.ac_shift = interp(&k.mach, &k.ac_frac, m) - 0.25;
    }
    out.cl_max = Some(interp(&k.mach, &k.cl_max_clean, m));
    if !k.cl_max_neg.is_empty() {
        out.cl_max_neg = Some(interp(&k.mach, &k.cl_max_neg, m));
    }
    out
}

/// Altitudes of a gust or manoeuvre analysis: `base`, plus with `[compressibility]` those of
/// [`altitudes_m`], among them the altitudes where VC reaches MC and VD reaches MD (the largest slope at
/// each speed).
pub(crate) fn load_altitudes_m(c: &Contract, mut base: Vec<f64>) -> Vec<f64> {
    if c.compressibility.is_some() {
        base.extend(altitudes_m(c));
        base.sort_by(f64::total_cmp);
        base.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    }
    base
}

/// The sentence a gust or manoeuvre analysis adds about its Mach correction.
pub fn slope_note(c: &Contract, what: &str) -> String {
    match &c.compressibility {
        Some(k) => format!(
            "Mach correction of {what}: lift-curve slopes are taken at the Mach number of each speed and altitude, no higher than MC (MD above VC), from your [compressibility] data (wing and whole-airplane slopes times cl_alpha_per_rad(M) / aero.cl_alpha_per_rad; {}). The loads keep their speed even where it exceeds MC at altitude, which errs high. The altitudes include those where VC reaches MC and VD reaches MD. The indicial lift functions are not changed with Mach.",
            if k.tail_cl_alpha_ratio.is_empty() {
                "tail and fin slopes are NOT corrected: give compressibility.tail_cl_alpha_ratio"
            } else {
                "tail and fin slopes times your tail_cl_alpha_ratio"
            }
        ),
        None => format!("No Mach correction of {what}: give [compressibility] if the airplane flies fast enough for it to matter."),
    }
}

/// True when the thrust balance of 25.321(d) is asked for.
pub fn thrust_balance(c: &Contract) -> bool {
    c.propulsion
        .iter()
        .any(|p| p.max_continuous_thrust_n.is_some())
}

/// Total maximum continuous thrust, N.
pub fn max_continuous_thrust_n(c: &Contract) -> f64 {
    c.propulsion
        .iter()
        .filter_map(|p| p.max_continuous_thrust_n)
        .sum()
}

/// The longitudinal loads of one flight state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Longitudinal {
    /// Nose-up moment about the CG of thrust, drag and the body normal force, N m.
    pub moment_nm: f64,
    /// Drag, N.
    pub drag_n: f64,
    /// Forward acceleration `(T - D) / m`, m/s2.
    pub accel_ms2: f64,
}

/// Thrust, drag and body moment at load factor `n` and speed `v_eas_ms`; all zero without
/// [`thrust_balance`]. `wing_z_m` is the height of the wing, `x_ac_m` its aerodynamic centre.
#[allow(clippy::too_many_arguments)]
pub(crate) fn longitudinal(
    c: &Contract,
    cg: [f64; 3],
    mass_kg: f64,
    n: f64,
    v_eas_ms: f64,
    thrust_on: bool,
    wing_z_m: f64,
    x_ac_m: f64,
) -> Longitudinal {
    if !thrust_balance(c) {
        return Longitudinal::default();
    }
    let s_m2: f64 = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .map(|s| s.area_m2)
        .sum();
    let q_s = 0.5 * RHO0 * v_eas_ms * v_eas_ms * s_m2;
    let weight = mass_kg * G0;
    let mut out = Longitudinal::default();
    let mut thrust = 0.0;
    if thrust_on {
        for p in &c.propulsion {
            if let Some(t) = p.max_continuous_thrust_n {
                thrust += t;
                out.moment_nm += t * (cg[2] - p.position_m[2]);
            }
        }
    }
    if let (Some(a), true) = (&c.aero, q_s > 0.0) {
        if let (Some(cd0), Some(k1)) = (a.cd0, a.k1) {
            let cl = n * weight / q_s;
            out.drag_n = q_s * (cd0 + k1 * cl * cl);
            out.moment_nm += (wing_z_m - cg[2]) * out.drag_n;
        }
        // aero.body_cm0 and body_dcm_dcl, when given, are the whole fuselage moment of the balance.
        if let Some(lg) = c
            .longitudinal
            .as_ref()
            .filter(|_| crate::wing::body_moment(c).is_none())
        {
            if let (Some(cn_a), Some(x_b)) =
                (lg.fuselage_normal_force_slope_per_rad, lg.fuselage_ac_x_m)
            {
                // N = q S cn_a alpha with alpha = CL / a.
                let normal = cn_a / a.cl_alpha_per_rad * n * weight;
                out.moment_nm -= (x_b - x_ac_m) * normal;
            }
        }
    }
    out.accel_ms2 = (thrust - out.drag_n) / mass_kg;
    out
}

fn warning(path: &str, msg: impl Into<String>, act: &str) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

/// Assumptions and data warnings for the effects a contract asks for, and the statement of the ones
/// it does not.
pub(crate) fn notes(
    c: &Contract,
    part: &str,
    highest_mach: Option<f64>,
    assumptions: &mut Vec<String>,
    issues: &mut Vec<Issue>,
) {
    let part25 = part == "25";
    let (mach_rule, flex_rule) = if part25 {
        ("25.321(b)", "25.301(c)")
    } else {
        ("23.321(c)", "23.301(c)")
    };
    match &c.compressibility {
        Some(k) => {
            let wing = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing);
            let shape = if wing.is_some_and(|w| crate::wing::uses_weissinger(c, w)) {
                "The spanwise lift shape (Weissinger) takes the Prandtl-Glauert stretch at M."
            } else {
                "Not Mach-corrected: the spanwise lift shape."
            };
            assumptions.push(format!("{mach_rule}: every V-n point is evaluated at sea level, the design and highest altitudes, the altitudes at which VC reaches MC and VD reaches MD, and its own gust altitude, with your [compressibility] data interpolated at the Mach number (standard atmosphere, M = V_EAS / (a0 sqrt(p/p0))). Speeds are limited by MC (MD for points D and E). Manoeuvre load factors are limited by CL max(M), with points A and G moved along that stall line; gust increments are rescaled by Kg a Ude V of 23.341(c) with a(M) (also for the preliminary Part 25 gust points). The wing section moment and aerodynamic centre take your values at M. {shape} Other load commands state their own Mach correction."));
            assumptions.push(if k.tail_cl_alpha_ratio.is_empty() {
                format!("{mach_rule}: tail surface slopes are not Mach-corrected (give compressibility.tail_cl_alpha_ratio).")
            } else {
                format!("{mach_rule}: the tail gust, sideslip and rudder loads of `alder tail` and the fin forces of the rudder reversal and engine-failure cases of `alder yaw` are multiplied by your tail_cl_alpha_ratio at the Mach number of the case speed, the largest over the flight altitudes.")
            });
            if c.speeds.mc.is_none() || c.speeds.md.is_none() {
                issues.push(warning(
                    "speeds.mc",
                    "speeds.mc and speeds.md are not both given: speeds are not limited by Mach number at altitude",
                    "Give MC and MD.",
                ));
            }
            if let (Some(m), Some(&top)) = (highest_mach, k.mach.last()) {
                if m > top + 1e-9 {
                    issues.push(warning(
                        "compressibility.mach",
                        format!("the cases reach M {m:.2}, above the last Mach number of the data ({top:.2}); its values are held"),
                        "Extend the data to MD.",
                    ));
                }
            }
        }
        None => assumptions.push(format!("{mach_rule}: no compressibility (Mach) correction; the [aero] values are used at every speed and altitude. Give [compressibility] if the effect is significant.")),
    }
    if c.wing_stiffness.is_some() {
        assumptions.push(format!("{flex_rule}: static aeroelastic redistribution of the wing airload from your [wing_stiffness] EI and GJ (ALDER's strip method, not a method of the regulation): clamped at the centreline, streamwise incidence change = twist cos(sweep) - bending slope sin(sweep) of the elastic axis, added lift q c a times that change with the whole-airplane slope a, iterated to equilibrium with the total wing lift held and the balancing tail load following the moved centre of lift. The right wing's deflection is applied to both. Not included: deflection of fuselage and tail, camber bending, dihedral change, and the effect on the gust load factors (see `alder gust` for the dynamic response)."));
    } else {
        assumptions.push(format!("{flex_rule}: the wing is rigid; loads are not redistributed by deflection. Give [wing_stiffness] if deflections change the distribution significantly."));
    }
    if thrust_balance(c) {
        assumptions.push(format!("{}: every case is balanced with no thrust and with maximum continuous thrust ({:.0} N; loads are linear in thrust, so the two ends bound the range), the thrust lines horizontal through the engine positions. Drag q S (cd0 + k1 CL^2) at wing height ({}) and the fuselage normal force of [longitudinal] ({}) are in the moment balance. Wing-mounted thrust twists the wing about its elastic axis and the fore-and-aft inertia of off-centre wing masses is included; nacelle aerodynamics enter only through your fuselage normal force (give it for fuselage and nacelles together) and wing moment coefficient; in-plane (chordwise) wing loads, propeller forces and slipstream are not computed.",
            if part25 { "25.321(d)" } else { "23.321, 23.331(a)" },
            max_continuous_thrust_n(c),
            if c.aero.as_ref().is_some_and(|a| a.cd0.is_some() && a.k1.is_some()) { "taken" } else { "not given: aero.cd0 and k1" },
            if crate::wing::body_moment(c).is_some() { "not taken, aero.body_cm0 and body_dcm_dcl are" } else if c.longitudinal.as_ref().is_some_and(|l| l.fuselage_normal_force_slope_per_rad.is_some() && l.fuselage_ac_x_m.is_some()) { "taken" } else { "not given" },
        ));
    } else {
        assumptions.push("Thrust, drag and body moments are neglected in the moment balance (25.321(d)); give max_continuous_thrust_n on the engines to include them.".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mach_at_altitude() {
        // Sea level: M = V / 340.294. At 11,000 m, p/p0 = 22632.1/101325 = 0.22336, sqrt = 0.47261.
        assert!((mach_of(170.147, 0.0) - 0.5).abs() < 1e-9);
        let m = mach_of(100.0, 11_000.0);
        assert!((m - 100.0 / (340.294 * 0.47261)).abs() < 1e-4, "{m}");
        let h = crossover_m(100.0, 0.5, 15_000.0).unwrap();
        assert!((mach_of(100.0, h) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn interpolation_holds_the_ends() {
        let (x, y) = ([0.2, 0.6], [1.0, 3.0]);
        assert_eq!(interp(&x, &y, 0.0), 1.0);
        assert!((interp(&x, &y, 0.3) - 1.5).abs() < 1e-12);
        assert_eq!(interp(&x, &y, 0.9), 3.0);
    }
}
