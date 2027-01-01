//! Discrete gust of 14 CFR 25.341(a) on a rigid airplane (heave only).
//!
//! Source: 14 CFR Part 25, 1 Jan 2017 edition, printed p. 428 (govinfo PDF p. 45), read from the
//! rendered page: the 1-cosine shape `U = Uds/2 [1 - cos(pi s/H)]` for `0 <= s <= 2H` (a)(2), a
//! sufficient number of gradient distances `H` from 30 to 350 ft (a)(3), the design gust velocity
//! `Uds = Uref Fg (H/350)^(1/6)` (a)(4), Uref (a)(5) (this is `vn25::uref_fps`) and the flight
//! profile alleviation factor `Fg = 0.5 (Fgz + Fgm)` (a)(6) with `Fgz = 1 - Zmo/250000`,
//! `Fgm = sqrt(R2 tan(pi R1/4))`, `R1` = maximum landing weight / maximum take-off weight, `R2` =
//! maximum zero fuel weight / maximum take-off weight, `Zmo` the maximum operating altitude in ft.
//! `Fg` increases linearly from its sea level value to 1.0 at `Zmo`.
//!
//! What is computed. The airplane is one rigid body free to heave (plunge) at constant speed `V`.
//! The gust gives an angle of attack `(U - w)/V`, `w` being the airplane's upward velocity, and the
//! lift increment is `q S a (U - w)/V` with the whole-airplane lift-curve slope `a`. So
//! `dw/dt = k (U - w)` with `k = rho V S a / (2 m)` and the load factor increment is
//! `dn = k (U - w)/g`. With `tau = (pi V/H) t`, `q = k H/(pi V) = rho S a H/(2 pi m)` and zero initial
//! heave velocity the solution is
//!
//! `dn(tau) = (k Uds / 2g) (q sin tau - cos tau + exp(-q tau)) / (q^2 + 1)`,
//!
//! and the peak over `0 <= tau <= 2 pi` is `dn = dn_QS r(q)`, where `dn_QS = rho0 V_EAS a Uds /
//! (2 W/S)` is the quasi-static value and `r(q)` the largest value of
//! `(q sin tau - cos tau + exp(-q tau)) / (2 (q^2 + 1))`. `r -> 1` for a heavy airplane or a short
//! gradient (q -> 0) and `r < 1` otherwise: this is the alleviation that the Part 23 `Kg` formula
//! stands for. The gradient distance that gives the largest `dn` is found by scanning 30 to 350 ft.
//!
//! What is NOT computed: structural flexibility and elastic modes (25.341(a)(1) requires "all
//! significant structural degrees of freedom including rigid body motions"), unsteady
//! aerodynamics (lift lag, downwash at the tail, pitching motion), tail loads, continuous
//! turbulence (25.341(b)), lateral gusts and stability augmentation (25.341(a)(7)). The result is
//! therefore a rigid-body heave check, not a 25.341 means of compliance, and every result says so.

use crate::atmosphere::isa;
use crate::contract::{Contract, Issue, SurfaceKind};
use crate::flight_effects::{load_altitudes_m, slope_note, tail_ratio_at, wing_slope_ratio};
use crate::gustdyn::{self, DynInputs, ModeData, Planform};
use crate::loading::conditions;
use crate::units::*;
use crate::vn::{err, warn, PointKind};
use crate::vn25::uref_fps;

pub const CLAUSE_SET: &str = "14 CFR 25.341(a) (14 CFR edition of 1 Jan 2017): 1-cosine discrete gust on a rigid airplane in heave; flexibility not modelled, not a full 25.341 compliance method";
/// The same, for a run that also has the modal response of the [[flexible]] modes.
pub const CLAUSE_SET_MODES: &str = "14 CFR 25.341(a) (14 CFR edition of 1 Jan 2017): 1-cosine discrete gust, rigid-heave closed form and modal strip model with the [[flexible]] modes; not a full 25.341 compliance method";

/// Gradient distance limits (ft), 25.341(a)(3).
pub const H_MIN_FT: f64 = 30.0;
pub const H_MAX_FT: f64 = 350.0;

/// `Fgz = 1 - Zmo/250000`, Zmo in ft, 25.341(a)(6).
pub fn fgz(zmo_ft: f64) -> f64 {
    1.0 - zmo_ft / 250_000.0
}

/// `Fgm = sqrt(R2 tan(pi R1 / 4))`, 25.341(a)(6).
pub fn fgm(r1: f64, r2: f64) -> f64 {
    (r2 * (std::f64::consts::PI * r1 / 4.0).tan()).sqrt()
}

/// Flight profile alleviation factor at sea level, `0.5 (Fgz + Fgm)`, 25.341(a)(6).
pub fn fg_sea_level(zmo_ft: f64, r1: f64, r2: f64) -> f64 {
    0.5 * (fgz(zmo_ft) + fgm(r1, r2))
}

/// `Fg` at altitude: linear from the sea level value to 1.0 at Zmo (25.341(a)(6)); 1.0 above Zmo.
pub fn fg_at(fg0: f64, alt_ft: f64, zmo_ft: f64) -> f64 {
    if zmo_ft <= 0.0 {
        return 1.0;
    }
    let f = (alt_ft / zmo_ft).clamp(0.0, 1.0);
    fg0 + (1.0 - fg0) * f
}

/// Design gust velocity (ft/s EAS), 25.341(a)(4): `Uref Fg (H/350)^(1/6)`.
pub fn uds_fps(uref: f64, fg: f64, h_ft: f64) -> f64 {
    uref * fg * (h_ft / 350.0).powf(1.0 / 6.0)
}

/// Heave response shape `(q sin tau - cos tau + exp(-q tau)) / (2 (q^2 + 1))`; the load factor
/// increment is this times the quasi-static value `k Uds / g`.
fn shape(q: f64, tau: f64) -> f64 {
    (q * tau.sin() - tau.cos() + (-q * tau).exp()) / (2.0 * (q * q + 1.0))
}

/// Peak of the response shape over the gust, `0 <= tau <= 2 pi`: `(r, tau at the peak)`.
pub fn plunge_ratio(q: f64) -> (f64, f64) {
    let n = 2000;
    let two_pi = 2.0 * std::f64::consts::PI;
    let step = two_pi / n as f64;
    let (mut best_i, mut best) = (0, f64::MIN);
    for i in 0..=n {
        let v = shape(q, i as f64 * step);
        if v > best {
            best = v;
            best_i = i;
        }
    }
    // Golden-section refinement inside the bracketing samples.
    let mut lo = ((best_i as f64 - 1.0) * step).max(0.0);
    let mut hi = ((best_i as f64 + 1.0) * step).min(two_pi);
    let phi = (5f64.sqrt() - 1.0) / 2.0;
    for _ in 0..60 {
        let a = hi - phi * (hi - lo);
        let b = lo + phi * (hi - lo);
        if shape(q, a) < shape(q, b) {
            lo = a;
        } else {
            hi = b;
        }
    }
    let tau = 0.5 * (lo + hi);
    let r = shape(q, tau);
    if r >= best {
        (r, tau)
    } else {
        (best, best_i as f64 * step)
    }
}

/// Airplane and flight condition for one gust evaluation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GustCase {
    pub mass_kg: f64,
    pub wing_area_m2: f64,
    /// Whole-airplane lift-curve slope (per rad).
    pub a_per_rad: f64,
    pub v_eas_ms: f64,
    pub altitude_m: f64,
    /// Reference gust velocity for the speed (ft/s EAS), halved at VD by the caller.
    pub uref_fps: f64,
    pub fg: f64,
}

/// Response to the gust of one gradient distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GustResponse {
    pub h_ft: f64,
    pub uds_fps: f64,
    /// `q = rho S a H / (2 pi m)`.
    pub q: f64,
    /// Peak response over the quasi-static value.
    pub ratio: f64,
    /// Quasi-static increment `rho0 V a Uds / (2 W/S)`.
    pub dn_quasi_static: f64,
    /// Peak load factor increment of the heave response.
    pub dn: f64,
}

/// Peak heave response to the 1-cosine gust of gradient distance `h_ft`.
pub fn response_at_gradient(c: &GustCase, h_ft: f64) -> GustResponse {
    let rho = isa(c.altitude_m).density_kgm3;
    let uds = uds_fps(c.uref_fps, c.fg, h_ft);
    let q = rho * c.wing_area_m2 * c.a_per_rad * ft_to_m(h_ft)
        / (2.0 * std::f64::consts::PI * c.mass_kg);
    let (ratio, _) = plunge_ratio(q);
    let ws_pa = c.mass_kg * G0 / c.wing_area_m2;
    let dn_qs = crate::atmosphere::RHO0 * c.v_eas_ms * c.a_per_rad * ft_to_m(uds) / (2.0 * ws_pa);
    GustResponse {
        h_ft,
        uds_fps: uds,
        q,
        ratio,
        dn_quasi_static: dn_qs,
        dn: dn_qs * ratio,
    }
}

/// Critical gradient distance: the largest increment over `H` from 30 to 350 ft (1 ft steps, then
/// refined between the neighbouring samples).
pub fn critical_gradient(c: &GustCase) -> GustResponse {
    let mut best = response_at_gradient(c, H_MIN_FT);
    for i in 1..=(H_MAX_FT - H_MIN_FT) as usize {
        let r = response_at_gradient(c, H_MIN_FT + i as f64);
        if r.dn > best.dn {
            best = r;
        }
    }
    let mut lo = (best.h_ft - 1.0).max(H_MIN_FT);
    let mut hi = (best.h_ft + 1.0).min(H_MAX_FT);
    let phi = (5f64.sqrt() - 1.0) / 2.0;
    for _ in 0..40 {
        let a = hi - phi * (hi - lo);
        let b = lo + phi * (hi - lo);
        if response_at_gradient(c, a).dn < response_at_gradient(c, b).dn {
            lo = a;
        } else {
            hi = b;
        }
    }
    let r = response_at_gradient(c, 0.5 * (lo + hi));
    if r.dn >= best.dn {
        r
    } else {
        best
    }
}

/// One governing result: condition, speed point and the altitude that gave the largest increment.
#[derive(Clone, Debug, PartialEq)]
pub struct GustRow {
    pub condition: String,
    pub mass_kg: f64,
    /// "B", "C" or "D" (the speed points of the V-n diagram).
    pub label: String,
    pub v_eas_ms: f64,
    pub altitude_m: f64,
    pub uref_fps: f64,
    pub fg: f64,
    pub response: GustResponse,
    /// Up-gust load factor `1 + dn`, and the down-gust `1 - dn`.
    pub n_up: f64,
    pub n_down: f64,
    /// Load factor of the same point in the preliminary quasi-static estimate of `alder vn`
    /// (Fg = 1, Part 23 `Kg`), for comparison.
    pub n_up_preliminary: f64,
}

/// One load quantity of the dynamic (flexible) analysis at one speed point: the governing altitude and
/// the critical gradient distance, for the flexible model and for the same model without its elastic modes.
#[derive(Clone, Debug, PartialEq)]
pub struct DynChannel {
    pub altitude_m: f64,
    pub uref_fps: f64,
    pub fg: f64,
    pub flexible: gustdyn::ChannelResult,
    pub rigid: gustdyn::ChannelResult,
}

/// Dynamic gust results at one speed point of one condition.
#[derive(Clone, Debug, PartialEq)]
pub struct DynRow {
    pub condition: String,
    pub mass_kg: f64,
    /// "B", "C" or "D".
    pub label: String,
    pub v_eas_ms: f64,
    /// `flexible[].source` of the modes used.
    pub source: String,
    pub channels: Vec<DynChannel>,
}

/// The steady 1 g loads in level flight with a speed-control device extended (`P_1g` of 25.341(b)(1)),
/// one wing: the loads the gust increments are added to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trim1g {
    pub root_shear_n: f64,
    /// About the fore-and-aft axis, as the increments are (not across a swept elastic axis).
    pub root_bending_nm: f64,
    pub root_torsion_nm: f64,
    /// Balancing tail load, N, up.
    pub tail_load_n: f64,
}

impl Trim1g {
    /// The 1 g value of a model output, `None` when this trim does not give it. Lateral and pitch
    /// quantities are zero in steady symmetric level flight.
    pub fn of(&self, quantity: &str) -> Option<f64> {
        match quantity {
            "n_cg" => Some(1.0),
            "root_shear" | "wing_root_shear" => Some(self.root_shear_n),
            "root_bending" | "wing_root_bending" => Some(self.root_bending_nm),
            "root_torsion" | "wing_root_torsion" => Some(self.root_torsion_nm),
            "tail_load" => Some(self.tail_load_n),
            "pitch_accel" | "n_y" | "yaw_accel" | "roll_accel" | "fin_shear" | "fin_bending"
            | "fin_torque" => Some(0.0),
            _ => None,
        }
    }

    /// Add the 1 g value and the two limit totals of one channel to its JSON object `j`.
    pub(crate) fn add_totals(
        &self,
        j: &mut serde_json::Value,
        quantity: &str,
        unit: &str,
        increment: f64,
    ) {
        use serde_json::json;
        let Some(p) = self.of(quantity) else { return };
        let (up, down) = (p + increment, p - increment);
        j["one_g"] = json!(p);
        j["limit_positive"] = json!(up);
        j["limit_negative"] = json!(down);
        // Read back for the ultimate loads of 25.303.
        let name = format!("{quantity} with speed device");
        j["total_loads"] = json!([
            {"quantity": name, "unit": unit, "limit": up},
            {"quantity": name, "unit": unit, "limit": down},
        ]);
    }

    pub(crate) fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "root_shear_n": self.root_shear_n, "root_bending_nm": self.root_bending_nm,
            "root_torsion_nm": self.root_torsion_nm, "tail_load_n": self.tail_load_n,
        })
    }
}

/// Dynamic gust results with a speed-control device extended (25.373(a)).
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceRow {
    pub device: String,
    /// Increments over 1 g, as the clean rows. Point "DD" is the device's maximum speed.
    pub row: DynRow,
    pub one_g: Trim1g,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GustResult {
    pub clause_set: String,
    /// Modal strip-model results (empty when the contract has no `[[flexible]]`).
    pub dynamic: Vec<DynRow>,
    /// Dynamic cases, kept only for `alder turbulence` (see [`compute_with_cases`]).
    pub(crate) cases: Vec<DynCase>,
    /// Dynamic rows with each speed-control device of `[high_lift]` extended (25.373(a)).
    pub devices: Vec<DeviceRow>,
    /// Dynamic cases of the devices, kept like `cases`.
    pub(crate) device_cases: Vec<DeviceCases>,
    /// `Fg` at sea level; 1.0 when the data for it are missing.
    pub fg_sea_level: f64,
    pub zmo_m: f64,
    pub rows: Vec<GustRow>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

/// Heaviest `mass.conditions` entry whose name contains "landing" (kg), if any.
fn landing_condition_mass(c: &Contract) -> Option<f64> {
    c.mass
        .conditions
        .iter()
        .filter(|k| k.name.to_lowercase().contains("landing"))
        .map(|k| k.mass_kg)
        .fold(None, |a: Option<f64>, m| Some(a.map_or(m, |x| x.max(m))))
}

/// Critical damping ratio assumed when a mode has none: AC 25.341-1 (12/12/14) 7.3 accepts 0.03 structural
/// damping, i.e. 1.5 percent equivalent critical viscous damping.
pub const DEFAULT_DAMPING: f64 = 0.015;

/// Modes for `condition`: the entry named for it, else the one without a condition.
fn modes_for<'a>(c: &'a Contract, condition: &str) -> Option<&'a crate::contract::FlexibleModel> {
    use crate::contract::ModeSymmetry;
    let sym = |m: &&crate::contract::FlexibleModel| m.symmetry == ModeSymmetry::Symmetric;
    c.flexible
        .iter()
        .filter(sym)
        .find(|m| m.condition.as_deref() == Some(condition))
        .or_else(|| {
            c.flexible
                .iter()
                .filter(sym)
                .find(|m| m.condition.is_none())
        })
}

/// Mass of the spanwise-distributed wing items at each strip, one wing (kg).
pub(crate) fn wing_mass_per_strip(
    c: &Contract,
    items: &[(usize, f64)],
    wing: &crate::contract::Surface,
    pf: &Planform,
) -> Option<Vec<f64>> {
    let eta = pf.eta();
    let mut out = vec![0.0; gustdyn::STRIPS];
    let mut any = false;
    for &(i, mass) in items {
        let it = &c.mass.items[i];
        let Some(sp) = &it.spanwise else { continue };
        if sp.surface != wing.name {
            continue;
        }
        let ks: Vec<usize> = (0..eta.len())
            .filter(|&k| eta[k] >= sp.eta_start && eta[k] <= sp.eta_end)
            .collect();
        if ks.is_empty() {
            continue;
        }
        let tot: f64 = ks.iter().map(|&k| pf.chord(eta[k])).sum();
        for &k in &ks {
            out[k] += 0.5 * mass * pf.chord(eta[k]) / tot;
        }
        any = true;
    }
    any.then_some(out)
}

/// True when any wing mode of `[[flexible]]` carries twist: the dynamic analyses then take the wing
/// torsion into account and give the wing root torque.
pub(crate) fn has_wing_twist(c: &Contract) -> bool {
    c.flexible
        .iter()
        .any(|f| f.modes.iter().any(|m| !m.twist_rad_per_m.is_empty()))
}

/// Elastic axis of the wing as a fraction of chord when `elastic_axis_frac` is not given.
pub(crate) const DEFAULT_WING_EA: f64 = 0.40;

/// Aerodynamic centre of the wing (fraction of chord) at the Mach number of `v_eas_ms` and `h_m`.
pub(crate) fn wing_ac_frac_at(c: &Contract, v_eas_ms: f64, h_m: f64) -> f64 {
    match (
        &c.compressibility,
        crate::flight_effects::slope_mach(c, v_eas_ms, h_m),
    ) {
        (Some(k), Some(m)) if !k.ac_frac.is_empty() => {
            crate::flight_effects::interp(&k.mach, &k.ac_frac, m)
        }
        _ => 0.25,
    }
}

/// Names of the `spanwise` wing items of a condition without a pitch radius of gyration: with any of them the
/// wing root torque of the dynamic analyses cannot be given.
fn without_gyradius(
    c: &Contract,
    items: &[(usize, f64)],
    wing: &crate::contract::Surface,
) -> Vec<String> {
    items
        .iter()
        .map(|&(i, _)| &c.mass.items[i])
        .filter(|it| {
            it.spanwise.as_ref().is_some_and(|s| {
                s.surface == wing.name && s.pitch_radius_of_gyration_frac.is_none()
            })
        })
        .map(|it| it.name.clone())
        .collect()
}

/// The point masses of the right wing: mass items off the centreline and inside the span that are not spread,
/// as `alder loads` takes them.
fn wing_points(
    c: &Contract,
    items: &[(usize, f64)],
    wing: &crate::contract::Surface,
    pf: &Planform,
    x_cg_m: f64,
) -> Vec<gustdyn::PointMass> {
    let semi = 0.5 * wing.span_m;
    items
        .iter()
        .filter_map(|&(i, mass)| {
            let it = &c.mass.items[i];
            let y = it.position_m[1];
            if it.spanwise.is_some() || it.lengthwise.is_some() || !(y > 1e-9 && y <= semi) {
                return None;
            }
            let z_wing = wing.root_le_m[2] + y * wing.dihedral_deg.to_radians().tan();
            Some(gustdyn::PointMass {
                mass_kg: mass,
                eta: y / semi,
                aft_of_ea_m: aft_of_elastic_axis(wing, pf, it.position_m),
                above_ea_m: it.position_m[2] - z_wing,
                arm_m: it.position_m[0] - x_cg_m,
                pitch_inertia_kgm2: it.inertia_kgm2.map_or(0.0, |v| v[1]),
            })
        })
        .collect()
}

/// Axis, axis sweep, the chordwise moments of the `spanwise` wing mass and the point masses of the wing (their
/// distance behind the CG is from `x_cg_m`). The aerodynamic centre is 0.25;
/// set it with [`wing_ac_frac_at`] for each speed and altitude.
pub(crate) fn torsion_geometry(
    c: &Contract,
    items: &[(usize, f64)],
    wing: &crate::contract::Surface,
    pf: &Planform,
    x_cg_m: f64,
) -> gustdyn::TorsionGeometry {
    let ea = wing.elastic_axis_frac.unwrap_or(DEFAULT_WING_EA);
    let semi = 0.5 * wing.span_m;
    let tan_le = wing.sweep_le_deg.to_radians().tan();
    let dx = semi * tan_le + ea * (pf.chord(1.0) - pf.chord(0.0));
    let eta = pf.eta();
    let (mut first, mut second) = (vec![0.0; gustdyn::STRIPS], vec![0.0; gustdyn::STRIPS]);
    let mut own = vec![0.0; gustdyn::STRIPS];
    let mut any = false;
    for &(i, mass) in items {
        let it = &c.mass.items[i];
        let Some(sp) = &it.spanwise else { continue };
        if sp.surface != wing.name {
            continue;
        }
        let gyradius = sp.pitch_radius_of_gyration_frac.unwrap_or(0.0);
        let ks: Vec<usize> = (0..eta.len())
            .filter(|&k| eta[k] >= sp.eta_start && eta[k] <= sp.eta_end)
            .collect();
        let tot: f64 = ks.iter().map(|&k| pf.chord(eta[k])).sum();
        // A line of constant chord fraction, moved fore or aft so that the item's centre of gravity is
        // at its x, as in the wing loads.
        let x_le = |e: f64| wing.root_le_m[0] + e * semi * tan_le;
        let mid = 0.5 * (sp.eta_start + sp.eta_end);
        let frac = (it.position_m[0] - x_le(mid)) / pf.chord(mid);
        let mean: f64 = ks
            .iter()
            .map(|&k| pf.chord(eta[k]) * (x_le(eta[k]) + frac * pf.chord(eta[k])))
            .sum::<f64>()
            / tot;
        let shift = it.position_m[0] - mean;
        for &k in &ks {
            let m = 0.5 * mass * pf.chord(eta[k]) / tot;
            let d = (frac - ea) * pf.chord(eta[k]) + shift;
            first[k] += m * d;
            second[k] += m * d * d;
            own[k] += m * (gyradius * pf.chord(eta[k])).powi(2);
            any = true;
        }
    }
    gustdyn::TorsionGeometry {
        ea_frac: ea,
        ac_frac: 0.25,
        cos_sweep_ea: 1.0 / (dx / semi).hypot(1.0),
        mass_moments: any.then_some((first, second)),
        own_inertia: (any && without_gyradius(c, items, wing).is_empty()).then_some(own),
        points: wing_points(c, items, wing, pf, x_cg_m),
    }
}

/// How far the pitch inertia of the wing mass items in a mode may exceed the whole generalised mass of the mode
/// before the two are taken to contradict each other (the items are spread in proportion to chord, which is
/// only roughly the real distribution).
const INERTIA_EXCESS: f64 = 1.5;

/// The first twisting mode whose generalised mass is too small for the wing mass the contract gives: a mode's
/// generalised mass holds the pitch inertia of both wings times the twist squared, so it cannot be much less
/// than that. Returns its name and the ratio.
fn inconsistent_mode<'a>(
    t: &gustdyn::TorsionGeometry,
    modes: &'a [ModeData],
) -> Option<(&'a str, f64)> {
    let (_, second) = t.mass_moments.as_ref()?;
    let own = t.own_inertia.as_ref()?;
    modes.iter().find_map(|m| {
        if m.twist.is_empty() {
            return None;
        }
        let strips: f64 = (0..m.twist.len())
            .map(|k| (second[k] + own[k]) * m.twist[k].powi(2))
            .sum();
        let points: f64 = t
            .points
            .iter()
            .map(|p| {
                let k = ((p.eta * m.twist.len() as f64) as usize).min(m.twist.len() - 1);
                let about_ea = p.pitch_inertia_kgm2
                    + p.mass_kg * (p.aft_of_ea_m.powi(2) + p.above_ea_m.powi(2));
                about_ea * m.twist[k].powi(2)
            })
            .sum();
        let ratio = 2.0 * (strips + points) / m.generalised_mass_kg;
        (ratio > INERTIA_EXCESS).then_some((m.name.as_str(), ratio))
    })
}

/// Drops the torque when the mass data and a mode contradict each other (see [`inconsistent_mode`]).
pub(crate) fn check_mode_inertia(
    t: &mut gustdyn::TorsionGeometry,
    modes: &[ModeData],
    issues: &mut Vec<Issue>,
) {
    let Some((name, ratio)) = inconsistent_mode(t, modes) else {
        return;
    };
    let w = warn(
        "flexible",
        format!(
            "the wing root torque is not computed: in mode '{name}' the pitch inertia of the wing mass items is {ratio:.1} times the mode's generalised mass, so the modes and the mass items do not describe the same wing"
        ),
        "Check generalised_mass_kg (both wings), the scaling of phi and twist_rad_per_m, and spanwise.pitch_radius_of_gyration_frac.",
    );
    if !issues.contains(&w) {
        issues.push(w);
    }
    t.own_inertia = None;
}

/// Distance of a wing engine behind the elastic axis at its span station (m).
pub(crate) fn aft_of_elastic_axis(
    wing: &crate::contract::Surface,
    pf: &Planform,
    position_m: [f64; 3],
) -> f64 {
    let y = position_m[1].abs().min(0.5 * wing.span_m);
    let ea = wing.elastic_axis_frac.unwrap_or(DEFAULT_WING_EA);
    let x_ea = wing.root_le_m[0]
        + y * wing.sweep_le_deg.to_radians().tan()
        + ea * pf.chord(y / (0.5 * wing.span_m));
    position_m[0] - x_ea
}

/// Mode data at `n` strips; the twist only when the mode gives one.
pub(crate) fn mode_data(m: &crate::contract::ElasticMode, n: usize) -> ModeData {
    ModeData {
        name: m.name.clone(),
        frequency_hz: m.frequency_hz,
        damping_ratio: m.damping_ratio.unwrap_or(DEFAULT_DAMPING),
        generalised_mass_kg: m.generalised_mass_kg,
        phi: gustdyn::shape_at(&m.eta, &m.phi, n),
        twist: if m.twist_rad_per_m.is_empty() {
            Vec::new()
        } else {
            gustdyn::shape_at(&m.eta, &m.twist_rad_per_m, n)
        },
    }
}

/// The error for a flight condition at which the twisting wing has no stable response.
pub(crate) fn unstable_issue(condition: &str, v_eas_ms: f64, altitude_m: f64) -> Issue {
    err(
        "flexible",
        format!(
            "'{condition}' at {v_eas_ms:.1} m/s EAS, {altitude_m:.0} m: the model with the mode twist is unstable (torsional divergence or flutter), so no dynamic gust loads are given at this speed"
        ),
        "Check the sign and size of twist_rad_per_m, the generalised masses, elastic_axis_frac and the modes against your divergence and flutter analysis (25.629). This strip model is not a flutter analysis.",
    )
}

/// One altitude of a [`DynCase`]: the flight condition and the model inputs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DynAlt {
    pub altitude_m: f64,
    /// Reference gust velocity of the speed point (ft/s EAS), halved at VD (25.341(a)(5)).
    pub uref_fps: f64,
    pub fg: f64,
    /// Density ratio.
    pub sigma: f64,
    pub v_tas_ms: f64,
    /// With the elastic modes (when the contract has any for the condition).
    pub inputs: DynInputs,
}

/// A loading condition at one speed point with the dynamic model at every altitude.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DynCase {
    pub condition: String,
    pub mass_kg: f64,
    /// "B", "C", "D", or "CD" (halfway between VC and VD, turbulence only).
    pub label: String,
    pub v_eas_ms: f64,
    /// Factor on the reference gust velocity and turbulence intensity: 1 from VB to VC, 0.5 at VD,
    /// linear between (25.341(a)(5), (b)(3)).
    pub speed_factor: f64,
    pub source: String,
    pub altitudes: Vec<DynAlt>,
}

/// The dynamic cases of one speed-control device and the 1 g loads that go with each.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DeviceCases {
    pub device: String,
    pub cases: Vec<(DynCase, Trim1g)>,
}

/// Everything that fixes the dynamic cases besides the contract.
pub(crate) struct DynSetup<'a> {
    pub vn: &'a crate::vn::VnResult,
    pub conds: &'a [crate::loading::Condition],
    pub alts: &'a [f64],
    pub fg0: f64,
    pub zmo_ft: f64,
    /// Add the point halfway between VC and VD.
    pub mid_cd: bool,
    /// Analyse a rigid airplane when the contract has no modes for a condition.
    pub rigid_if_no_modes: bool,
    /// Indicial lift growth and apparent mass (see `gustdyn`), else quasi-steady lift.
    pub unsteady: bool,
    /// A speed-control device extended: its speeds and aerodynamic data replace the clean ones.
    pub device: Option<&'a crate::contract::SpeedDevice>,
}

/// Speed factor of 25.341(a)(5) and (b)(3): 1 up to VC, 0.5 at VD, linear between.
pub(crate) fn speed_factor_at(v: f64, vc: f64, vd: f64) -> f64 {
    if v <= vc || vd <= vc {
        1.0
    } else {
        1.0 - 0.5 * ((v - vc) / (vd - vc)).min(1.0)
    }
}

/// Analysis speeds of one loading condition: `(label, V EAS, speed factor)`. Clean: VB, VC, VD (and
/// "CD" halfway between VC and VD when `mid`). With a device whose maximum speed is `top` (25.373(a):
/// each setting and the maximum speed associated with it): VB and VC where below it, then "DD" at the
/// device speed, no higher than VD (and "CDD" halfway between VC and it).
pub(crate) fn speed_points(
    diag: &crate::vn::VnDiagram,
    top: Option<f64>,
    mid: bool,
) -> Vec<(&'static str, f64, f64)> {
    let find = |prefix: &str| {
        diag.points
            .iter()
            .find(|p| p.label == prefix && p.kind == PointKind::Gust)
            .map(|p| p.v_eas_ms)
    };
    let (vb, vc, vd) = (find("B+"), find("C+"), find("D+"));
    let mut points = Vec::new();
    let Some(top) = top else {
        for (label, v, scale) in [("B", vb, 1.0), ("C", vc, 1.0), ("D", vd, 0.5)] {
            if let Some(v) = v {
                points.push((label, v, scale));
            }
        }
        if let (true, Some(c), Some(d)) = (mid, vc, vd) {
            points.push(("CD", 0.5 * (c + d), 0.75));
        }
        return points;
    };
    let (Some(vc), Some(vd)) = (vc, vd) else {
        return points;
    };
    let top = top.min(vd);
    if let Some(vb) = vb.filter(|&v| v < top - 1e-9) {
        points.push(("B", vb, 1.0));
    }
    if vc < top - 1e-9 {
        points.push(("C", vc, 1.0));
        if mid {
            let v = 0.5 * (vc + top);
            points.push(("CDD", v, speed_factor_at(v, vc, vd)));
        }
    }
    points.push(("DD", top, speed_factor_at(top, vc, vd)));
    points
}

/// Rigid pitch and the horizontal tail for one loading condition from `[longitudinal]`, or `None` (with a
/// reason in `issues`) when the data do not allow it.
#[allow(clippy::too_many_arguments)]
fn pitch_tail(
    c: &Contract,
    lg: &crate::contract::Longitudinal,
    cond: &crate::loading::Condition,
    wing: &crate::contract::Surface,
    a_wing: f64,
    tail_ratio: f64,
    issues: &mut Vec<Issue>,
    warned_iyy: &mut bool,
) -> Option<gustdyn::PitchTail> {
    use crate::tail::{helmbold_slope, inertias, x_ac_horizontal};
    let ht = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail)?;
    let x_cg = cond.cg_m[0];
    let ar_w = wing.span_m * wing.span_m / wing.area_m2;
    let e = lg
        .downwash_gradient
        .unwrap_or_else(|| (2.0 * a_wing / (std::f64::consts::PI * ar_w)).min(0.9));
    let a_t = lg
        .htail_lift_slope_per_rad
        .unwrap_or_else(|| helmbold_slope(ht.span_m * ht.span_m / ht.area_m2))
        * lg.htail_dynamic_pressure_ratio.unwrap_or(1.0)
        * tail_ratio;
    let x_t = x_ac_horizontal(ht).0;
    let x_w = x_ac_horizontal(wing).0;
    if x_t <= x_cg {
        issues.push(err(
            "surfaces",
            format!(
                "the horizontal tail is not aft of the CG in '{}'; its pitch and tail coupling is skipped",
                cond.name
            ),
            "Check the horizontal tail position and the mass CG; x points aft.",
        ));
        return None;
    }
    // Neutral point of the wing, tail and fuselage normal force: the model needs positive static stability.
    let k_t = a_t * (1.0 - e) * ht.area_m2 / (a_wing * wing.area_m2);
    let body = match (lg.fuselage_normal_force_slope_per_rad, lg.fuselage_ac_x_m) {
        (Some(cn), Some(x)) => Some((cn, x)),
        _ => None,
    };
    let k_b = body.map_or(0.0, |(cn, _)| cn / a_wing);
    let x_b = body.map_or(0.0, |(_, x)| x);
    let x_np = (x_w + k_t * x_t + k_b * x_b) / (1.0 + k_t + k_b);
    if x_cg >= x_np {
        issues.push(err(
            "longitudinal",
            format!(
                "in '{}' the CG (x = {x_cg:.2} m) is at or behind the neutral point of the wing and tail (x = {x_np:.2} m): the airplane is statically unstable in this model and the pitch dynamics would diverge; the pitch and tail coupling is skipped",
                cond.name
            ),
            "Check the CG and the tail size, or give the horizontal tail lift-curve slope and downwash gradient.",
        ));
        return None;
    }
    let iyy = match lg.iyy_kgm2 {
        Some(x) => x,
        None => {
            if !*warned_iyy {
                *warned_iyy = true;
                issues.push(warn(
                    "longitudinal.iyy_kgm2",
                    "not given: the pitch inertia is summed from the mass items (point masses plus any own inertia), which under-estimates it unless the items carry their own inertia",
                    "Give longitudinal.iyy_kgm2 from the mass properties model.",
                ));
            }
            inertias(c, cond).0
        }
    };
    let pf = Planform {
        area_m2: wing.area_m2,
        span_m: wing.span_m,
        taper: wing.taper,
    };
    let wing_arm: Vec<f64> = pf
        .eta()
        .iter()
        .map(|&eta| {
            wing.root_le_m[0]
                + eta * 0.5 * wing.span_m * wing.sweep_le_deg.to_radians().tan()
                + 0.25 * pf.chord(eta)
                - x_cg
        })
        .collect();
    Some(gustdyn::PitchTail {
        iyy_kgm2: iyy,
        wing_arm_m: wing_arm,
        wing_ac_arm_m: x_w - x_cg,
        tail: Planform {
            area_m2: ht.area_m2,
            span_m: ht.span_m,
            taper: ht.taper,
        },
        tail_root_le_arm_m: ht.root_le_m[0] - x_cg,
        tail_sweep_le_rad: ht.sweep_le_deg.to_radians(),
        tail_a_per_rad: a_t,
        downwash_gradient: e,
        body: body.map(|(cn, x)| gustdyn::BodyForce {
            slope_per_rad: cn,
            area_m2: wing.area_m2,
            arm_m: x - x_cg,
        }),
    })
}

/// What keeps the wing root torque from being given, or out of it.
pub(crate) fn torque_data_issues(
    c: &Contract,
    items: &[(usize, f64)],
    wing: &crate::contract::Surface,
    t: &gustdyn::TorsionGeometry,
    issues: &mut Vec<Issue>,
) {
    let mut add = |w: Issue| {
        if !issues.contains(&w) {
            issues.push(w);
        }
    };
    // every item off the centreline is taken as wing-mounted, as in `alder loads`; one that is far from
    // the wing (a rear fuselage engine) would dominate the torque
    let pf = Planform {
        area_m2: wing.area_m2,
        span_m: wing.span_m,
        taper: wing.taper,
    };
    let semi = 0.5 * wing.span_m;
    let far: Vec<&str> = items
        .iter()
        .map(|&(i, _)| &c.mass.items[i])
        .filter(|it| {
            let y = it.position_m[1];
            it.spanwise.is_none()
                && it.lengthwise.is_none()
                && y > 1e-9
                && y <= semi
                && aft_of_elastic_axis(wing, &pf, it.position_m).abs() > pf.chord(y / semi)
        })
        .map(|it| it.name.as_str())
        .collect();
    if !far.is_empty() {
        add(warn(
            "mass.items",
            format!(
                "the wing root torque takes {} as mounted on the wing, although further than the local chord from its elastic axis",
                far.join(", ")
            ),
            "If an item is carried by the fuselage, put it on the centreline (y = 0) with its whole mass; otherwise check its position_m and the wing geometry.",
        ));
    }
    let missing = without_gyradius(c, items, wing);
    if t.mass_moments.is_none() {
        add(warn(
            "mass.items",
            "no mass item is spread along the wing (`spanwise`): the wing root torque is not computed",
            "Give the wing structure and wing fuel a `spanwise` range with pitch_radius_of_gyration_frac.",
        ));
    } else if !missing.is_empty() {
        add(warn(
            "mass.items",
            format!(
                "the wing root torque is not computed: no pitch_radius_of_gyration_frac in the `spanwise` range of {}. The pitch inertia of the wing sections is a large part of the torque when the wing twists",
                missing.join(", ")
            ),
            "Give spanwise.pitch_radius_of_gyration_frac (radius of gyration about the item's centre of gravity over the local chord) from the mass properties model.",
        ));
    } else if wing_engine(c).is_some() && t.points.is_empty() {
        add(warn(
            "mass.items",
            "the contract has wing engines but no mass item off the centreline on the right wing: the wing root torque leaves out their inertia",
            "Give each wing engine as a mass item at its position.",
        ));
    }
}

/// Build the dynamic cases (one per condition and speed point).
pub(crate) fn dyn_cases(c: &Contract, st: &DynSetup, issues: &mut Vec<Issue>) -> Vec<DynCase> {
    let mut out = Vec::new();
    let aero = c.aero.as_ref().expect("vn25 checked aero");
    let a_wing = st
        .device
        .and_then(|d| d.cl_alpha_per_rad)
        .unwrap_or(aero.cl_alpha_per_rad);
    let longitudinal = c.longitudinal.as_ref().map(|lg| {
        let mut lg = lg.clone();
        if let Some(e) = st.device.and_then(|d| d.downwash_gradient) {
            lg.downwash_gradient = Some(e);
        }
        lg
    });
    let mut warned_mass = false;
    let mut warned_iyy = false;
    for (diag, cond) in st.vn.diagrams.iter().zip(st.conds.iter()) {
        let fm = modes_for(c, &cond.name);
        if fm.is_none() && !st.rigid_if_no_modes {
            issues.push(warn(
                "flexible",
                format!(
                    "no modes for condition '{}'; its dynamic gust analysis is skipped",
                    cond.name
                ),
                "Add a [[flexible]] entry with condition = \"<name>\", or one without `condition` to use for every condition.",
            ));
            continue;
        }
        let wing = match fm.and_then(|f| f.surface.as_ref()) {
            Some(n) => c.surfaces.iter().find(|s| &s.name == n),
            None => c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing),
        }
        .expect("a wing exists (validated for modes, required by the Part 25 V-n)");
        let pf = Planform {
            area_m2: wing.area_m2,
            span_m: wing.span_m,
            taper: wing.taper,
        };
        let wm = wing_mass_per_strip(c, &cond.items, wing, &pf);
        if wm.is_none() && !warned_mass {
            warned_mass = true;
            issues.push(warn(
                "mass.items",
                "no mass item is spread along the wing (`spanwise`): the dynamic root shear and bending moment are not computed, only the load factor at the CG",
                "Give the wing structure and wing fuel a `spanwise` range so their inertia relief is included.",
            ));
        }
        let modes: Vec<ModeData> = fm
            .map(|f| {
                f.modes
                    .iter()
                    .map(|m| mode_data(m, gustdyn::STRIPS))
                    .collect()
            })
            .unwrap_or_default();
        let mut torsion =
            has_wing_twist(c).then(|| torsion_geometry(c, &cond.items, wing, &pf, cond.cg_m[0]));
        if let Some(t) = &mut torsion {
            torque_data_issues(c, &cond.items, wing, t, issues);
            check_mode_inertia(t, &modes, issues);
        }
        let twisting = modes.iter().any(|m| m.twist.iter().any(|x| *x != 0.0));
        let source = fm
            .map(|f| f.source.clone())
            .unwrap_or_else(|| "none (rigid airplane)".to_string());
        let points = speed_points(diag, st.device.map(|d| d.v_design_eas_ms), st.mid_cd);
        // Lift slopes, and so the pitch and tail model, change with the Mach number of each speed and
        // altitude. The coupling is used at all of them or, if the airplane is unstable at any, at none.
        let pitch_at: Option<Vec<Vec<gustdyn::PitchTail>>> = longitudinal.as_ref().and_then(|lg| {
            points
                .iter()
                .map(|&(_, v_eas, _)| {
                    st.alts
                        .iter()
                        .map(|&h| {
                            pitch_tail(
                                c,
                                lg,
                                cond,
                                wing,
                                a_wing * wing_slope_ratio(c, v_eas, h),
                                tail_ratio_at(c, v_eas, h),
                                issues,
                                &mut warned_iyy,
                            )
                        })
                        .collect()
                })
                .collect()
        });
        // The arms are the same at every speed and altitude.
        let pitch = pitch_at.as_ref().and_then(|p| p.first()?.first());
        // streamwise position of each wing strip quarter chord; the model shifts it to the leading edge for the gust arrival
        let strip_x: Vec<f64> = match pitch {
            Some(pt) => pt.wing_arm_m.clone(),
            None => pf
                .eta()
                .iter()
                .map(|&eta| {
                    eta * 0.5 * wing.span_m * wing.sweep_le_deg.to_radians().tan()
                        + 0.25 * pf.chord(eta)
                })
                .collect(),
        };
        let nacelle = wing_engine(c).map(|e| gustdyn::Nacelle {
            mass_kg: e.mass_kg,
            eta: (e.position_m[1].abs() / (0.5 * wing.span_m)).min(1.0),
            arm_m: e.position_m[0] - cond.cg_m[0],
            aft_of_ea_m: aft_of_elastic_axis(wing, &pf, e.position_m),
        });
        // with twist an engine swings on its arm from the elastic axis, so a slip in either x shows up large
        if let Some(n) = nacelle.as_ref().filter(|_| twisting) {
            if n.aft_of_ea_m.abs() > pf.chord(n.eta) {
                let w = warn(
                    "propulsion",
                    format!(
                        "the outermost wing engine is {:.1} m from the wing elastic axis, more than the {:.1} m chord there; with mode twist its nacelle load depends strongly on this arm",
                        n.aft_of_ea_m.abs(),
                        pf.chord(n.eta)
                    ),
                    "Check propulsion.position_m, the wing root_le_m, sweep and elastic_axis_frac.",
                );
                if !issues.contains(&w) {
                    issues.push(w);
                }
            }
        }
        for (i, &(label, v_eas, scale)) in points.iter().enumerate() {
            let altitudes: Vec<DynAlt> = st
                .alts
                .iter()
                .enumerate()
                .map(|(j, &h)| {
                    let iso = isa(h);
                    let sigma = iso.density_kgm3 / crate::atmosphere::RHO0;
                    let v_tas = v_eas / sigma.sqrt();
                    DynAlt {
                        altitude_m: h,
                        uref_fps: uref_fps(m_to_ft(h)) * scale,
                        fg: fg_at(st.fg0, m_to_ft(h), st.zmo_ft),
                        sigma,
                        v_tas_ms: v_tas,
                        inputs: DynInputs {
                            pitch: pitch_at.as_ref().map(|p| p[i][j].clone()),
                            mass_kg: cond.mass_kg,
                            planform: pf.clone(),
                            a_per_rad: a_wing * wing_slope_ratio(c, v_eas, h),
                            rho_kgm3: iso.density_kgm3,
                            v_tas_ms: v_tas,
                            wing_mass_per_strip_kg: wm.clone(),
                            modes: modes.clone(),
                            unsteady: st.unsteady,
                            strip_x_m: Some(strip_x.clone()),
                            downwash_lag: true,
                            nacelle: nacelle.clone(),
                            torsion: torsion.clone().map(|t| gustdyn::TorsionGeometry {
                                ac_frac: wing_ac_frac_at(c, v_eas, h),
                                ..t
                            }),
                        },
                    }
                })
                .collect();
            // Only twist gives the wing a static aerodynamic stiffness that can make it diverge or flutter.
            if twisting {
                let bad = altitudes.iter().find(|a| {
                    let rigid = DynInputs {
                        modes: Vec::new(),
                        ..a.inputs.clone()
                    };
                    gustdyn::unstable(&gustdyn::build(&a.inputs), &gustdyn::build(&rigid))
                });
                if let Some(a) = bad {
                    issues.push(unstable_issue(&cond.name, v_eas, a.altitude_m));
                    continue;
                }
            }
            out.push(DynCase {
                condition: cond.name.clone(),
                mass_kg: cond.mass_kg,
                label: label.into(),
                v_eas_ms: v_eas,
                speed_factor: scale,
                source: source.clone(),
                altitudes,
            });
        }
    }
    out
}

/// The wing-mounted engine (more than 1 m off the centreline) farthest from it, for the nacelle loads of
/// 25.341(c). The other engines are taken to respond less; the output names that one.
pub(crate) fn wing_engine(c: &Contract) -> Option<&crate::contract::Propulsor> {
    crate::gustnacelle::wing_engines(c)
        .into_iter()
        .max_by(|a, b| a.position_m[1].abs().total_cmp(&b.position_m[1].abs()))
}

/// What the wing torsion of the dynamic analyses assumes.
pub(crate) const TORSION_NOTE: &str = "Wing torsion (modes with `twist_rad_per_m`): the elastic axis is the line at `surfaces[].elastic_axis_frac` of the chord (default 0.40, estimated), where `phi` is the displacement, and each streamwise section rotates about it by the mode twist (nose up positive). The aerodynamic centre is at 0.25 chord (or `compressibility.ac_frac` at the Mach number of each speed and altitude): the circulatory and gust lift act there, the downwash of the twist is taken at 0.75 chord with the same indicial lag, and the apparent mass, its inertia and the lift pi rho b^2 V theta' of thin airfoil theory are added (the last also in quasi-steady runs; rigid heave and pitch keep their quarter-chord treatment). `root_torsion` is the increment of the torque of one wing about the elastic axis at the root, nose up positive, resolved along that axis (as in `alder loads`): the air loads, the inertia of the `spanwise` wing items at the chord position of their centre of gravity with their pitch inertia (`spanwise.pitch_radius_of_gyration_frac`; no torque is given while one lacks it), and the point masses that the mass items put on the right wing (inertia Iyy when given). Root shear and bending do not include point masses, the torque does. `root_bending` stays the moment about the fore-and-aft axis; with the axis swept by L, the bending moment across it is root_bending / cos L - root_torsion tan L. The twist does not change the downwash at the tail. Speeds at which the model diverges or flutters are reported as errors and have no loads; this is not a flutter or divergence clearance (25.629). Verified against closed forms and the Goland wing, not against flight or wind-tunnel gust data.";

/// Notes shared by the dynamic analyses.
pub(crate) fn dynamic_notes(c: &Contract, unsteady: bool, assumptions: &mut Vec<String>) {
    if unsteady {
        assumptions.push("Dynamic analysis: modal strip model (rigid heave plus the symmetric elastic modes of `[[flexible]]`), 40 strips, gust applied simultaneously along the span in a quasi-steady run; in this unsteady run the wing is split into 4 spanwise groups of 10 strips when sweep or taper make the gust reach the strip leading edges more than 2 ms apart, each group meeting the gust after the most forward leading edge has met it (gust penetration delay, AC 25.341-1 para 7.4.3). The passage of the gust across each chord is the Kuessner function, which starts at the leading edge. Constant speed. Unsteady aerodynamics by indicial functions (AC 25.341-1 para 7.4.2): the plunge velocity builds lift with the Wagner function and the gust with the Kuessner function, both as R. T. Jones' two-exponential approximations in semichords travelled, with the lag rates taken at the semi mean aerodynamic chord of the wing, or of each spanwise group when the wing is split, and the apparent mass pi rho b^2 per unit span. These are two-dimensional functions scaled to the whole-airplane lift-curve slope (no aspect ratio, sweep or Mach number effect on the lag) and stand in for the three-dimensional unsteady panel method the AC prefers. Root shear and bending are increments of one wing over the 1 g trim, with the inertia of the `spanwise` wing items.".into());
        if c.longitudinal.is_some() {
            assumptions.push("Pitch and tail (`[longitudinal]`): rigid pitch about the CG (inertia from `longitudinal.iyy_kgm2` or the mass items) and the horizontal tail in 10 strips with the same indicial lift; the pitch angle and rate act on the wing and tail strips at their distance from the CG, the tail meets the gust after the most forward wing strip (a swept wing's strips are delayed too; AC 25.341-1 para 7.4.3) and sees the wing's downwash as the fraction `d(epsilon)/d(alpha)` (default `2a/(pi AR)` of the wing, flagged) of the wing's heave and pitch angle of attack, delayed by the time to fly from the wing to the tail aerodynamic centre (lag in downwash, second order Pade delay). A fuselage normal force is added (quasi-steady) when `longitudinal` gives its slope and position; otherwise the fuselage adds no moment. The airplane must be statically stable on these; an unstable condition is skipped with an error. Extra outputs: pitch acceleration, the net tail load and the bending moment at one tail root. Dynamic analysis NOT modelled: three-dimensional unsteady aerodynamics, the growth of the wing's lift before it makes downwash, fuselage flexibility, tail flexibility, antisymmetric modes, stability augmentation, point masses on the wing. 25.341 requires all significant degrees of freedom, so this is not a compliance method.".into());
        } else {
            assumptions.push("Dynamic analysis NOT modelled: three-dimensional unsteady aerodynamics, gust penetration delay to the tail (no tail without `[longitudinal]`), rigid pitch, tail, fuselage flexibility, antisymmetric modes, stability augmentation, point masses on the wing (add `[longitudinal]` for pitch and the horizontal tail). 25.341 requires all significant degrees of freedom, so this is a wing-only analysis, not a compliance method.".into());
        }
    } else {
        assumptions.push("Dynamic analysis (quasi-steady): modal strip model (rigid heave plus the symmetric elastic modes of `[[flexible]]`), 40 strips, quasi-steady strip lift with the whole-airplane lift-curve slope spread in proportion to chord, gust applied simultaneously along the span, constant speed. Root shear and bending are increments of one wing over the 1 g trim, with the inertia of the `spanwise` wing items.".into());
        assumptions.push(format!("Dynamic analysis NOT modelled (quasi-steady run): unsteady aerodynamics (lift lag), gust penetration delay along the wing and to the tail, {}fuselage flexibility, antisymmetric modes, stability augmentation, point masses on the wing. 25.341(a)(1) and (b) require unsteady aerodynamics and all significant degrees of freedom, so this is not a compliance method.", if c.longitudinal.is_some() { "(rigid pitch and the horizontal tail of `[longitudinal]` are included, with a quasi-steady downwash,) " } else { "rigid pitch, tail, " }));
    }
    if has_wing_twist(c) {
        assumptions.push(TORSION_NOTE.into());
    }
    if c.longitudinal.is_some() && crate::wing::body_moment(c).is_some() {
        assumptions.push("aero.body_cm0 and body_dcm_dcl are NOT part of the dynamic pitch model, whose only fuselage moment is the longitudinal normal force; they are in the 1 g balancing tail load.".into());
    }
    if c.flexible
        .iter()
        .any(|m| m.modes.iter().any(|k| k.damping_ratio.is_none()))
    {
        assumptions.push("Mode damping not given for some modes: 0.015 of critical assumed (AC 25.341-1 para 7.3: structural damping 0.03, i.e. 1.5 percent equivalent viscous; estimated).".into());
    }
}

/// What is particular to the runs with a speed-control device extended.
pub(crate) fn device_notes(c: &Contract, assumptions: &mut Vec<String>) {
    let devices: Vec<&crate::contract::SpeedDevice> =
        c.high_lift.iter().flat_map(|h| &h.speed_devices).collect();
    assumptions.push("Speed-control devices (25.373(a), printed p. 434): each setting of `high_lift.speed_devices` is analysed at VB and VC where below its design speed and at that speed, no higher than VD (point DD). The gust velocity and turbulence intensity are those up to VC and fall linearly to half at VD; the rule states this for turbulence (25.341(b)(3)(iii)), and between VC and VD for the discrete gust it is ALDER's assumption. The 1 g loads are those in level flight with the device's `delta_cl` spread over its span and its `cm_ac` (as in `alder highlift`); they include every mass item, while the gust increments carry only the inertia of the model's `spanwise` items. The structural modes are those of the clean airplane. The device changes the increments only through its lift-curve slope and downwash gradient (and the fin slope for lateral loads); spoiler or brake buffet and unsteady separated flow are NOT modelled. Automatic or load-limiting devices (25.373(b)): give each position with the highest speed the mechanism allows.".into());
    let clean: Vec<&str> = devices
        .iter()
        .filter(|d| d.cl_alpha_per_rad.is_none())
        .map(|d| d.name.as_str())
        .collect();
    if !clean.is_empty() {
        assumptions.push(format!(
            "No `cl_alpha_per_rad` for {}: the clean lift-curve slope is used with the device extended (a spoiler usually lowers it; a drag flap may not).",
            clean.join(", ")
        ));
    }
}

/// Tuned discrete gust rows of the device cases.
pub(crate) fn device_rows(devices: &[DeviceCases]) -> Vec<DeviceRow> {
    let mut out = Vec::new();
    for d in devices {
        // "CDD" is for turbulence only.
        for (case, one_g) in d.cases.iter().filter(|(k, _)| k.label != "CDD") {
            out.push(DeviceRow {
                device: d.device.clone(),
                row: tuned_row(case),
                one_g: *one_g,
            });
        }
    }
    out
}

/// Dynamic gust rows of already built cases (for `alder turbulence`).
pub(crate) fn dynamic_rows_for(c: &Contract, cases: &[DynCase]) -> Vec<DynRow> {
    dynamic_rows(
        c,
        cases,
        cases
            .first()
            .is_some_and(|k| k.altitudes[0].inputs.unsteady),
        &mut Vec::new(),
    )
}

/// Dynamic gust rows for every condition and speed point when the contract has `[[flexible]]`.
fn dynamic_rows(
    c: &Contract,
    cases: &[DynCase],
    unsteady: bool,
    assumptions: &mut Vec<String>,
) -> Vec<DynRow> {
    let rows: Vec<DynRow> = cases
        .iter()
        .filter(|k| k.label != "CD")
        .map(tuned_row)
        .collect();
    if !rows.is_empty() {
        assumptions.push("Gradient distance scanned from 30 to 350 ft for each load quantity (5 ft steps, then 1 ft around the maximum); evaluated at sea level, the design altitude and Zmo.".into());
        dynamic_notes(c, unsteady, assumptions);
    }
    rows
}

/// The governing altitude and tuned gradient of every quantity of one case.
fn tuned_row(case: &DynCase) -> DynRow {
    let mut best: Vec<Option<DynChannel>> = Vec::new();
    for alt in &case.altitudes {
        let flex = gustdyn::tune(
            &gustdyn::build(&alt.inputs),
            alt.v_tas_ms,
            alt.uref_fps,
            alt.fg,
            alt.sigma,
            uds_fps,
        );
        let rigid_in = DynInputs {
            modes: Vec::new(),
            ..alt.inputs.clone()
        };
        let rigid = gustdyn::tune(
            &gustdyn::build(&rigid_in),
            alt.v_tas_ms,
            alt.uref_fps,
            alt.fg,
            alt.sigma,
            uds_fps,
        );
        if best.is_empty() {
            best = vec![None; flex.len()];
        }
        for (i, (f, r)) in flex.into_iter().zip(rigid).enumerate() {
            if best[i]
                .as_ref()
                .is_none_or(|b| f.peak() > b.flexible.peak())
            {
                best[i] = Some(DynChannel {
                    altitude_m: alt.altitude_m,
                    uref_fps: alt.uref_fps,
                    fg: alt.fg,
                    flexible: f,
                    rigid: r,
                });
            }
        }
    }
    DynRow {
        condition: case.condition.clone(),
        mass_kg: case.mass_kg,
        label: case.label.clone(),
        v_eas_ms: case.v_eas_ms,
        source: case.source.clone(),
        channels: best.into_iter().flatten().collect(),
    }
}

/// Maximum operating altitude (m, ft) and the sea-level flight profile alleviation factor `Fg` of
/// 25.341(a)(6); `Fg = 1` (conservative) when the landing or zero fuel mass is missing.
pub(crate) fn flight_profile(
    c: &Contract,
    issues: &mut Vec<Issue>,
    assumptions: &mut Vec<String>,
) -> (f64, f64, f64) {
    // Zmo, R1, R2 for Fg.
    let zmo_m = match c.speeds.max_operating_altitude_m {
        Some(h) => h,
        None => {
            issues.push(warn(
                "speeds.max_operating_altitude_m",
                "missing; the design cruise altitude stands in for Zmo in Fg (25.341(a)(6))",
                "Give the maximum operating altitude of 25.1527.",
            ));
            c.speeds.design_altitude_m
        }
    };
    let zmo_ft = m_to_ft(zmo_m.max(0.0));
    let mtow = c.aircraft.mtow_kg;
    let mlw = c
        .aircraft
        .max_landing_mass_kg
        .or_else(|| landing_condition_mass(c));
    if c.aircraft.max_landing_mass_kg.is_none() && mlw.is_some() {
        assumptions.push("Maximum landing weight taken from the heaviest mass.conditions entry whose name contains \"landing\" (set aircraft.max_landing_mass_kg).".into());
    }
    let mzfw = c.aircraft.max_zero_fuel_mass_kg;
    let fg0 = match (mlw, mzfw) {
        (Some(l), Some(z)) => {
            let (r1, r2) = (l / mtow, z / mtow);
            let f = fg_sea_level(zmo_ft, r1, r2);
            assumptions.push(format!(
                "Fg = 0.5 (Fgz + Fgm) = {f:.4} at sea level (Zmo {zmo_ft:.0} ft, R1 = {r1:.4}, R2 = {r2:.4}), rising linearly to 1.0 at Zmo."
            ));
            f
        }
        _ => {
            let mut missing = Vec::new();
            if mlw.is_none() {
                missing.push("aircraft.max_landing_mass_kg");
            }
            if mzfw.is_none() {
                missing.push("aircraft.max_zero_fuel_mass_kg");
            }
            issues.push(warn(
                &missing.join(", "),
                "missing; Fg of 25.341(a)(6) cannot be computed, so Fg = 1.0 is used (it is an upper bound: Fgz, R1 and R2 do not exceed 1, so the result is conservative)",
                "Give the maximum landing mass and the maximum zero fuel mass (contract 0.8).",
            ));
            assumptions.push(
                "Fg = 1.0 (maximum landing and zero fuel weights not given); conservative.".into(),
            );
            1.0
        }
    };
    (zmo_m, zmo_ft, fg0)
}

pub fn compute(c: &Contract) -> Result<GustResult, Vec<Issue>> {
    // A report asks for the same contract three times (its dynamic gust section, `alder gust` and
    // the residual-strength loads), each tens of seconds with [[flexible]] modes. The key is every
    // field of the contract, so any change computes again.
    let key = format!("{c:?}");
    let known = RECENT.with_borrow(|r| r.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()));
    if let Some(v) = known {
        return v;
    }
    let v = crate::basis::finish(c, compute_rules(c));
    RECENT.with_borrow_mut(|r| {
        r.truncate(2);
        r.insert(0, (key, v.clone()));
    });
    v
}

type Computed = Result<GustResult, Vec<Issue>>;

thread_local! {
    /// The last few results of [`compute`] on this thread.
    static RECENT: std::cell::RefCell<Vec<(String, Computed)>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn compute_rules(c: &Contract) -> Result<GustResult, Vec<Issue>> {
    compute_inner(c, false, true)
}

/// As [`compute`] with quasi-steady strip lift instead of the indicial (unsteady) lift growth.
pub fn compute_quasi_steady(c: &Contract) -> Result<GustResult, Vec<Issue>> {
    crate::basis::finish(c, compute_quasi_steady_rules(c))
}

fn compute_quasi_steady_rules(c: &Contract) -> Result<GustResult, Vec<Issue>> {
    compute_inner(c, false, false)
}

/// As [`compute`], but also builds the dynamic cases for a rigid airplane when the contract has no
/// modes and the point halfway between VC and VD (used by the continuous turbulence analysis).
pub(crate) fn compute_with_cases(c: &Contract, unsteady: bool) -> Result<GustResult, Vec<Issue>> {
    compute_inner(c, true, unsteady)
}

fn compute_inner(c: &Contract, keep_cases: bool, unsteady: bool) -> Result<GustResult, Vec<Issue>> {
    // The V-n diagram supplies the speeds (VB, VC, VD) and the preliminary points to compare with.
    let vn = crate::vn25::compute(c)?;
    let aero = c.aero.as_ref().expect("vn25 checked aero");
    let s_m2: f64 = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .map(|s| s.area_m2)
        .sum();
    let mut issues = vec![warn(
        "gust",
        "the closed-form rows are a rigid-body heave response to the 25.341(a) 1-cosine gust; the dynamic rows (when the contract has [[flexible]]) add elastic modes and, by default, two-dimensional indicial unsteady lift, but structural flexibility is only partly modelled (wing only); three-dimensional unsteady aerodynamics, tail and pitch effects and (in this command) continuous turbulence (25.341(b)) are not modelled, so neither is a 25.341 means of compliance",
        "Run the dynamic analysis of 25.341 with the flexible model before certification; use these values to size and to check that model.",
    )];
    let mut assumptions = vec![
        "Gust: 25.341(a)(2) 1-cosine, (a)(3) H from 30 to 350 ft in 1 ft steps, (a)(4) Uds = Uref Fg (H/350)^(1/6), (a)(5) Uref (0.5 Uref at VD), (a)(6) Fg.".to_string(),
        "Response: one rigid heave degree of freedom, dw/dt = k (U - w), k = rho V S a/(2 m), quasi-steady lift with the whole-airplane lift-curve slope, constant speed, no pitch, no lift lag. Not modelled: structural flexibility (25.341(a)(1)), unsteady aerodynamics, tail loads, continuous turbulence (25.341(b)), lateral gusts, system non-linearities (25.341(a)(7)).".to_string(),
        "Evaluated at sea level, the design altitude and the maximum operating altitude; the largest increment governs. The down-gust is the mirror image (1 - dn).".to_string(),
        slope_note(c, "the gust response"),
    ];
    let (zmo_m, zmo_ft, fg0) = flight_profile(c, &mut issues, &mut assumptions);
    let a = aero.cl_alpha_per_rad;
    // AMC 25.341: longer gust gradients when 12.5 mean geometric chords exceed 350 ft.
    let long_chord = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .is_some_and(|w| 12.5 * w.area_m2 / w.span_m > 350.0 * M_PER_FT);
    if long_chord {
        issues.extend(crate::basis::cs25_warning(
            c,
            "surfaces",
            "12.5 mean geometric chords exceed 350 ft: AMC 25.341 asks for longer gust gradient distances to be considered, and ALDER stops at 350 ft",
            "Check gradient distances above 350 ft.",
        ));
    }
    let mut alts = vec![0.0, c.speeds.design_altitude_m, zmo_m];
    alts.dedup_by(|x, y| (*x - *y).abs() < 1.0);
    let alts = load_altitudes_m(c, alts);
    let conds = conditions(c);
    let mut rows = Vec::new();
    for (diag, cond) in vn.diagrams.iter().zip(conds.iter()) {
        for (label, prefix, scale) in [("B", "B+", 1.0), ("C", "C+", 1.0), ("D", "D+", 0.5)] {
            let Some(p) = diag
                .points
                .iter()
                .find(|p| p.label == prefix && p.kind == PointKind::Gust)
            else {
                issues.push(err(
                    "vn",
                    format!("no gust point {prefix} in the V-n diagram"),
                    "Report this as a bug.",
                ));
                continue;
            };
            let mut best: Option<GustRow> = None;
            for &h in &alts {
                let uref = uref_fps(m_to_ft(h)) * scale;
                let fg = fg_at(fg0, m_to_ft(h), zmo_ft);
                let case = GustCase {
                    mass_kg: cond.mass_kg,
                    wing_area_m2: s_m2,
                    a_per_rad: a * wing_slope_ratio(c, p.v_eas_ms, h),
                    v_eas_ms: p.v_eas_ms,
                    altitude_m: h,
                    uref_fps: uref,
                    fg,
                };
                let r = critical_gradient(&case);
                if best.as_ref().is_none_or(|b| r.dn > b.response.dn) {
                    best = Some(GustRow {
                        condition: cond.name.clone(),
                        mass_kg: cond.mass_kg,
                        label: label.into(),
                        v_eas_ms: p.v_eas_ms,
                        altitude_m: h,
                        uref_fps: uref,
                        fg,
                        response: r,
                        n_up: 1.0 + r.dn,
                        n_down: 1.0 - r.dn,
                        n_up_preliminary: p.n,
                    });
                }
            }
            rows.extend(best);
        }
    }
    let has_modes = c
        .flexible
        .iter()
        .any(|m| m.symmetry == crate::contract::ModeSymmetry::Symmetric);
    let cases = if !has_modes && !keep_cases {
        Vec::new()
    } else {
        let st = DynSetup {
            vn: &vn,
            conds: &conds,
            alts: &alts,
            fg0,
            zmo_ft,
            mid_cd: keep_cases,
            rigid_if_no_modes: keep_cases,
            unsteady,
            device: None,
        };
        dyn_cases(c, &st, &mut issues)
    };
    // 25.373(a): the same analysis with every setting of every speed-control device.
    let mut device_cases = Vec::new();
    for device in c.high_lift.iter().flat_map(|h| &h.speed_devices) {
        let st = DynSetup {
            vn: &vn,
            conds: &conds,
            alts: &alts,
            fg0,
            zmo_ft,
            mid_cd: keep_cases,
            rigid_if_no_modes: true,
            unsteady,
            device: Some(device),
        };
        let mut found = Vec::new();
        let cases = dyn_cases(c, &st, &mut found);
        for i in found {
            if !issues.contains(&i) {
                issues.push(i);
            }
        }
        if device.v_design_eas_ms > c.speeds.vd_eas_ms + 1e-9 {
            issues.push(warn(
                "high_lift.speed_devices",
                format!(
                    "'{}': design speed above VD; the gust cases are taken up to VD",
                    device.name
                ),
                "Check the device design speed.",
            ));
        }
        let mut with_trim = Vec::new();
        for case in cases {
            let k = conds
                .iter()
                .position(|x| x.name == case.condition)
                .expect("a condition of this contract");
            let t = crate::highlift::level_flight_trim(c, device, k, case.v_eas_ms)?;
            let trim = Trim1g {
                root_shear_n: t.root_shear_n,
                root_bending_nm: t.root_mx_nm,
                root_torsion_nm: t.root_torsion_nm,
                tail_load_n: t.tail_load_n,
            };
            with_trim.push((case, trim));
        }
        device_cases.push(DeviceCases {
            device: device.name.clone(),
            cases: with_trim,
        });
    }
    // Turbulence tunes its own rows from the cases.
    let devices = if keep_cases {
        Vec::new()
    } else {
        device_rows(&device_cases)
    };
    if !devices.is_empty() {
        device_notes(c, &mut assumptions);
        // Without clean dynamic rows the model's notes are not there yet.
        if !has_modes {
            dynamic_notes(c, unsteady, &mut assumptions);
        }
    }
    let dynamic = if !has_modes {
        Vec::new()
    } else {
        dynamic_rows(c, &cases, unsteady, &mut assumptions)
    };
    // The rigid-heave note then describes the closed-form rows only.
    if !dynamic.is_empty() {
        for a in assumptions
            .iter_mut()
            .filter(|a| a.starts_with("Response: "))
        {
            *a = a
                .replacen("Response: ", "Closed-form (rigid-heave) response: ", 1)
                .replacen("Not modelled:", "Not modelled in it:", 1);
        }
    }
    // the other callers that keep the cases say this themselves
    if !keep_cases && !dynamic.is_empty() {
        issues.extend(crate::gustnacelle::rigid_mount_warning(c));
    }
    Ok(GustResult {
        // With [[flexible]] modes the run also has flexible loads: do not say there are none.
        clause_set: if dynamic.is_empty() {
            CLAUSE_SET
        } else {
            CLAUSE_SET_MODES
        }
        .to_string(),
        dynamic,
        cases,
        devices,
        device_cases,
        fg_sea_level: fg0,
        zmo_m,
        rows,
        assumptions,
        issues,
    })
}

pub fn to_json(r: &GustResult) -> String {
    use crate::contract::Severity;
    use serde_json::json;
    let channel = |ch: &DynChannel| {
        json!({
            "quantity": ch.flexible.name, "unit": ch.flexible.unit,
            "altitude_m": ch.altitude_m, "uref_fps": ch.uref_fps, "fg": ch.fg,
            "critical_h_ft": ch.flexible.h_ft, "uds_fps": ch.flexible.uds_fps,
            "increment_max": ch.flexible.max, "increment_min": ch.flexible.min,
            "limit_increment": ch.flexible.peak(),
            "rigid_critical_h_ft": ch.rigid.h_ft, "rigid_limit_increment": ch.rigid.peak(),
            "flexibility_ratio": ch.flexible.peak() / ch.rigid.peak(),
            "correlated_loads": ch.flexible.correlated.iter().map(|(n, v)| json!({"quantity": n, "value": v})).collect::<Vec<_>>(),
        })
    };
    let v = json!({
        "clause_set": r.clause_set, "fg_sea_level": r.fg_sea_level, "zmo_m": r.zmo_m,
        "assumptions": r.assumptions,
        "dynamic": r.dynamic.iter().map(|d| json!({
            "condition": d.condition, "mass_kg": d.mass_kg, "point": d.label,
            "v_eas_ms": d.v_eas_ms, "modes_source": d.source,
            "clause": "25.341(a)(1)-(4), modal strip model",
            "channels": d.channels.iter().map(channel).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "speed_devices": r.devices.iter().map(|d| json!({
            "speed_device": d.device, "condition": d.row.condition, "mass_kg": d.row.mass_kg,
            "point": d.row.label, "v_eas_ms": d.row.v_eas_ms, "modes_source": d.row.source,
            "clause": "25.373(a), 25.341(a)",
            "one_g": d.one_g.json(),
            "channels": d.row.channels.iter().map(|ch| {
                let mut j = channel(ch);
                d.one_g.add_totals(&mut j, ch.flexible.name, ch.flexible.unit, ch.flexible.peak());
                j
            }).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "rows": r.rows.iter().map(|w| json!({
            "condition": w.condition, "mass_kg": w.mass_kg, "point": w.label,
            "v_eas_ms": w.v_eas_ms, "altitude_m": w.altitude_m, "uref_fps": w.uref_fps,
            "fg": w.fg, "critical_h_ft": w.response.h_ft, "uds_fps": w.response.uds_fps,
            "q": w.response.q, "response_ratio": w.response.ratio,
            "dn_quasi_static": w.response.dn_quasi_static, "dn": w.response.dn,
            "n_up": w.n_up, "n_down": w.n_down, "n_up_preliminary": w.n_up_preliminary,
            "clause": "25.341(a)",
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    DynRow { label, source }
    GustRow { label }
    DeviceRow { row }
    GustResult { clause_set, dynamic, devices, rows, assumptions, issues }
}
crate::cs_result!(GustResult);

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b} (tol {tol})");
    }

    #[test]
    fn torsion_takes_a_spanwise_item_at_its_x_on_a_swept_tapered_wing() {
        let c =
            Contract::from_toml_str(include_str!("../../../examples/transport_far25_pitch.toml"))
                .unwrap();
        let wing = &c.surfaces[0];
        let pf = Planform {
            area_m2: wing.area_m2,
            span_m: wing.span_m,
            taper: wing.taper,
        };
        let (i, item) = c
            .mass
            .items
            .iter()
            .enumerate()
            .find(|(_, it)| it.spanwise.is_some())
            .unwrap();
        let t = torsion_geometry(&c, &[(i, item.mass_kg)], wing, &pf, 0.0);
        let (first, _) = t.mass_moments.unwrap();
        // the strips' mass (one wing) and its moment about the y axis through the root leading edge
        let sp = item.spanwise.as_ref().unwrap();
        let eta: Vec<f64> = pf
            .eta()
            .into_iter()
            .filter(|&e| e >= sp.eta_start && e <= sp.eta_end)
            .collect();
        let tot: f64 = eta.iter().map(|&e| pf.chord(e)).sum();
        let mass = 0.5 * item.mass_kg;
        let at_axis: f64 = eta
            .iter()
            .map(|&e| {
                let x_ea = wing.root_le_m[0]
                    + e * 0.5 * wing.span_m * wing.sweep_le_deg.to_radians().tan()
                    + t.ea_frac * pf.chord(e);
                mass * pf.chord(e) / tot * x_ea
            })
            .sum();
        let x = (at_axis + first.iter().sum::<f64>()) / mass;
        close(x, item.position_m[0], 1e-9);
    }

    #[test]
    fn fg_by_hand_25_341_a_6() {
        // Zmo 41,000 ft, R1 = 17000/20000 = 0.85, R2 = 15000/20000 = 0.75.
        // Fgz = 1 - 41000/250000 = 0.836. Fgm = sqrt(0.75 tan(0.85 pi/4)); 0.85 pi/4 = 0.667588 rad,
        // tan = 0.619091/0.785317 = 0.78833, x 0.75 = 0.59125, sqrt = 0.76893.
        // Fg = 0.5 (0.836 + 0.76893) = 0.80247.
        close(fgz(41_000.0), 0.836, 1e-12);
        close(fgm(0.85, 0.75), 0.76893, 2e-5);
        close(fg_sea_level(41_000.0, 0.85, 0.75), 0.80247, 2e-5);
        // R1 = R2 = 1: tan(pi/4) = 1, Fgm = 1.
        close(fgm(1.0, 1.0), 1.0, 1e-12);
        close(fg_sea_level(0.0, 1.0, 1.0), 1.0, 1e-12);
    }

    #[test]
    fn fg_rises_linearly_to_one_at_zmo() {
        let fg0 = 0.80247;
        close(fg_at(fg0, 0.0, 41_000.0), fg0, 1e-12);
        close(fg_at(fg0, 20_500.0, 41_000.0), 0.5 * (fg0 + 1.0), 1e-12);
        close(fg_at(fg0, 41_000.0, 41_000.0), 1.0, 1e-12);
        close(fg_at(fg0, 50_000.0, 41_000.0), 1.0, 1e-12);
    }

    #[test]
    fn design_gust_velocity_25_341_a_4() {
        // H = 350 ft: factor 1, Uds = Uref Fg = 56 x 0.8 = 44.8 ft/s.
        close(uds_fps(56.0, 0.8, 350.0), 44.8, 1e-12);
        // H = 30 ft: (30/350)^(1/6) = exp(ln(0.0857143)/6) = exp(-2.456736/6) = exp(-0.409456) = 0.66401.
        close(uds_fps(56.0, 1.0, 30.0), 56.0 * 0.66401, 1e-3);
        // H = 175 ft: 0.5^(1/6) = 0.890899.
        close(uds_fps(50.0, 1.0, 175.0), 50.0 * 0.890_899, 1e-3);
    }

    #[test]
    fn plunge_ratio_by_hand() {
        // q = 0: dn/dn_QS = (1 - cos tau)/2, peak 1 at tau = pi.
        let (r, tau) = plunge_ratio(0.0);
        close(r, 1.0, 1e-9);
        close(tau, std::f64::consts::PI, 1e-3);
        // q = 1: shape = (sin tau - cos tau + e^-tau)/4 and the peak solves cos tau + sin tau = e^-tau,
        // tau = 2.285; there sin = 0.7556, cos = -0.6550, e^-tau = 0.10177, so r = 0.7562 / 2 = 0.3781.
        let (r, tau) = plunge_ratio(1.0);
        close(tau, 2.285, 2e-3);
        close(r, 0.3781, 5e-4);
        // Large q (light airplane, long gust): the response follows the gust and the increment is small.
        assert!(plunge_ratio(10.0).0 < 0.06);
    }

    #[test]
    fn heavy_airplane_matches_the_quasi_static_value_at_350_ft() {
        // A very heavy airplane: q ~ 0, so dn = rho0 V a Uds / (2 W/S) with Uds largest at H = 350 ft.
        // m = 1e7 kg, S = 55, a = 5, V = 150 m/s: W/S = 1e7 x 9.80665/55 = 1.78303e6 Pa.
        // Uds = 56 x 1 x 1 = 56 ft/s = 17.0688 m/s. dn = 1.225 x 150 x 5 x 17.0688/(2 x 1.78303e6) = 4.3976e-3 (the response ratio at q = 1.6e-4 is 0.999).
        let case = GustCase {
            mass_kg: 1.0e7,
            wing_area_m2: 55.0,
            a_per_rad: 5.0,
            v_eas_ms: 150.0,
            altitude_m: 0.0,
            uref_fps: 56.0,
            fg: 1.0,
        };
        let r = critical_gradient(&case);
        close(r.h_ft, 350.0, 1e-6);
        close(r.uds_fps, 56.0, 1e-9);
        close(r.dn_quasi_static, 4.3976e-3, 1e-6);
        close(r.dn, 4.3976e-3, 5e-6);
        close(r.ratio, 1.0, 1e-3);
    }

    #[test]
    fn single_gradient_by_hand() {
        // m = 20000 kg, S = 55 m2, a = 5.2, V = 150 m/s EAS, sea level (rho = 1.225), Uref 56, Fg 0.8, H = 100 ft.
        // H = 30.48 m: q = 1.225 x 55 x 5.2 x 30.48/(2 pi x 20000) = 10679.0/125663.7 = 0.084979.
        // Uds = 56 x 0.8 x (100/350)^(1/6) = 44.8 x 0.81163 = 36.358 ft/s = 11.0819 m/s.
        // W/S = 20000 x 9.80665/55 = 3566.07 Pa; dn_QS = 1.225 x 150 x 5.2 x 11.0819/(2 x 3566.07) = 1.4847.
        // r(q): the peak of (q sin t - cos t + e^(-q t))/(2 (q^2+1)) solves q cos t + sin t = q e^(-q t),
        // t = 2.991 rad; there sin = 0.1499, cos = -0.9887, e^(-q t) = 0.77555, so
        // r = (0.01274 + 0.9887 + 0.77555)/(2 x 1.007222) = 0.88213; dn = 1.4847 x 0.88213 = 1.3097.
        let case = GustCase {
            mass_kg: 20_000.0,
            wing_area_m2: 55.0,
            a_per_rad: 5.2,
            v_eas_ms: 150.0,
            altitude_m: 0.0,
            uref_fps: 56.0,
            fg: 0.8,
        };
        let r = response_at_gradient(&case, 100.0);
        close(r.q, 0.084979, 2e-5);
        close(r.uds_fps, 36.358, 2e-3);
        close(r.dn_quasi_static, 1.4847, 2e-3);
        close(r.ratio, 0.88213, 2e-4);
        close(r.dn, 1.3097, 5e-4);
    }

    #[test]
    fn critical_gradient_is_the_maximum_over_the_range() {
        let case = GustCase {
            mass_kg: 8000.0,
            wing_area_m2: 40.0,
            a_per_rad: 5.5,
            v_eas_ms: 140.0,
            altitude_m: 3000.0,
            uref_fps: uref_fps(m_to_ft(3000.0)),
            fg: 0.85,
        };
        let crit = critical_gradient(&case);
        assert!(
            crit.h_ft > H_MIN_FT && crit.h_ft < H_MAX_FT,
            "{}",
            crit.h_ft
        );
        for i in 0..=3200 {
            let h = H_MIN_FT + i as f64 * 0.1;
            assert!(response_at_gradient(&case, h).dn <= crit.dn + 1e-9, "H {h}");
        }
    }
}

#[cfg(test)]
mod recent_tests {
    use crate::contract::Contract;

    #[test]
    fn a_kept_result_is_never_used_for_a_changed_contract() {
        let c = Contract::from_toml_str(include_str!("../../../examples/transport_far25.toml"))
            .unwrap();
        let first = super::compute(&c).unwrap();
        assert_eq!(super::compute(&c).unwrap(), first);
        let mut heavier = c.clone();
        heavier.aircraft.mtow_kg += 500.0;
        let other = super::compute(&heavier).unwrap();
        assert_ne!(other, first);
        assert_eq!(super::compute(&c).unwrap(), first);
    }
}
