//! Horizontal and vertical tail loads, 14 CFR Part 23 (legacy detailed text, Amdt 23-48).
//!
//! Every formula was read from the printed pages of the 1 Jan 2017 edition of 14 CFR (govinfo
//! PDF, pp. 226-229), not from OCR text:
//! * 23.421 balancing load, no pitching acceleration (moment balance about the CG).
//! * 23.423(b) checked manoeuvre above VA: nose-up `n = 1.0`, angular acceleration
//!   `+39 nm/V (nm - 1.5)` rad/s2; nose-down `n = nm`, `-39 nm/V (nm - 1.5)`; V in knots; the total is
//!   the balancing load at V and n plus the increment `Iyy * accel / arm`.
//! * 23.425(d) gust: `dL = Kg Ude V a_ht S_ht (1 - de/da) / 498` (lb, kt, ft/s, ft2).
//! * 23.427(b) unsymmetrical loading: 100 % of the load on one side, `100 - 10 (n - 1)` percent
//!   (at most 80) on the other.
//! * 23.443(c) vertical gust: `L = Kgt Ude V a_vt S_vt / 498`, `Kgt = 0.88 mu/(5.3 + mu)`,
//!   `mu = 2W/(rho c a g S) (K/l)^2`.
//!
//! * 23.423(a) abrupt pitch control at VA: time history in [`crate::pitch`], with `[pitch_control]`.
//! * 23.421(b), 23.425(a)(2), (c) with 23.345(a) (printed pp. 220-221): flaps fully extended at VF, balancing
//!   loads at n = 1 and 2.0, and gusts of 25 ft/s added to the 1 g balancing load, with `aero.cm_ac_flaps`.
//!
//! * 23.441 yawing manoeuvres, 23.443(b) commuter gusts and 23.445(b) outboard fins: [`crate::yaw`].
//!
//! Not modelled: 23.445(a), (c), (d) (induced loads and end-plate effects of outboard fins).
//! Estimates that are not in the regulation are listed in `assumptions` and as warnings.

use crate::atmosphere::isa;
use crate::contract::{Contract, Issue, Severity, Surface, SurfaceKind};
use crate::loading::{conditions, Condition};
use crate::units::*;
use crate::vn::{gust_altitudes, gust_divisor, gust_load_factor_us, gust_velocity_fps, VnResult};
use crate::wing::{balancing_tail_load, WingLoads};
use std::f64::consts::PI;

#[derive(Clone, Debug, PartialEq)]
pub struct TailCase {
    pub label: String,
    pub surface: String,
    pub condition: String,
    pub clause: String,
    pub v_eas_ms: f64,
    pub n: f64,
    /// Balancing (steady) part of the load, N, up (horizontal) or toward +y (vertical).
    pub balancing_n: f64,
    /// Manoeuvre or gust increment, N.
    pub increment_n: f64,
    pub total_n: f64,
    /// Load on the more heavily loaded side and the opposite side (23.427), horizontal only.
    pub side_loaded_n: f64,
    pub side_opposite_n: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TailLoads {
    pub cases: Vec<TailCase>,
    /// Combined, induced and unsymmetrical loads of 23.427, 23.445, 25.427 and 25.445
    /// ([`crate::empennage`]).
    pub empennage: Vec<crate::empennage::EmpennageCase>,
    /// Pitch rates of the pull-up and steady-turn manoeuvres, 25.337(a) ([`crate::pitch::rates`]).
    pub pitch_rates: Vec<crate::pitch::PitchRate>,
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

impl TailCase {
    /// The outboard-fin loading of 23.445(b) / 25.445(b): a side force listed with the horizontal
    /// surface that carries the fins, not a vertical load on it.
    pub fn is_fin_side_load(&self) -> bool {
        self.label.contains("outboard fins")
    }
}

/// Helmbold lift-curve slope per radian of a surface with the given aspect ratio and half-chord sweep.
pub fn helmbold_slope(ar: f64) -> f64 {
    2.0 * PI * ar / (2.0 + (4.0 + ar * ar).sqrt())
}

/// 23.331(c): the sidewash factor on the sideslip angle at the fin (`directional.fin_sidewash_factor`, the
/// same as the lateral gust of 25.341 uses); 1 when not given.
pub(crate) fn sidewash(c: &Contract) -> f64 {
    c.directional
        .as_ref()
        .and_then(|d| d.fin_sidewash_factor)
        .unwrap_or(1.0)
}

/// Factor on the fin loads of the yaw manoeuvres for a slipstream: `directional.fin_dynamic_pressure_ratio`
/// when above 1, so that a ratio below 1 never lowers them.
pub(crate) fn slipstream(c: &Contract) -> f64 {
    c.directional
        .as_ref()
        .and_then(|d| d.fin_dynamic_pressure_ratio)
        .unwrap_or(1.0)
        .max(1.0)
}

/// The assumption line for [`slipstream`], when it applies.
pub(crate) fn slipstream_note(c: &Contract) -> Option<String> {
    let s = slipstream(c);
    (s != 1.0).then(|| format!("Slipstream: the fin loads of the yaw manoeuvres are multiplied by directional.fin_dynamic_pressure_ratio {s} (applied at every speed and power setting; a ratio below 1 is not used)."))
}

/// The assumption line for [`sidewash`], when a factor other than 1 applies.
pub(crate) fn sidewash_note(c: &Contract) -> Option<String> {
    let s = sidewash(c);
    (s != 1.0).then(|| format!("23.331(c): sidewash factor {s} on the fin's sideslip angle (directional.fin_sidewash_factor)."))
}

/// Pitch (Iyy) and yaw (Izz) inertia about the CG of a condition, kg m2, from the mass items
/// (own inertia where given, otherwise point masses, which under-estimates).
pub fn inertias(c: &Contract, cond: &Condition) -> (f64, f64) {
    let (mut iyy, mut izz) = (0.0, 0.0);
    for &(i, mass) in &cond.items {
        let it = &c.mass.items[i];
        let d = [
            it.position_m[0] - cond.cg_m[0],
            it.position_m[1] - cond.cg_m[1],
            it.position_m[2] - cond.cg_m[2],
        ];
        iyy += mass * (d[0] * d[0] + d[2] * d[2]);
        izz += mass * (d[0] * d[0] + d[1] * d[1]);
        if let Some(own) = it.inertia_kgm2 {
            iyy += own[1] * cond.fraction(c, i);
            izz += own[2] * cond.fraction(c, i);
        }
    }
    (iyy, izz)
}

pub(crate) fn x_ac_horizontal(s: &Surface) -> (f64, f64) {
    let l = s.taper;
    let cr = 2.0 * s.area_m2 / (s.span_m * (1.0 + l));
    let mac = 2.0 / 3.0 * cr * (1.0 + l + l * l) / (1.0 + l);
    let y_mac = s.span_m / 6.0 * (1.0 + 2.0 * l) / (1.0 + l);
    (
        s.root_le_m[0] + y_mac * s.sweep_le_deg.to_radians().tan() + 0.25 * mac,
        mac,
    )
}

pub(crate) fn x_ac_vertical(s: &Surface) -> (f64, f64) {
    let l = s.taper;
    let cr = 2.0 * s.area_m2 / (s.span_m * (1.0 + l));
    let mac = 2.0 / 3.0 * cr * (1.0 + l + l * l) / (1.0 + l);
    let z_mac = s.span_m / 3.0 * (1.0 + 2.0 * l) / (1.0 + l);
    (
        s.root_le_m[0] + z_mac * s.sweep_le_deg.to_radians().tan() + 0.25 * mac,
        mac,
    )
}

/// The altitude (m) among `altitudes_m` with the largest `factor(density slug/ft3) * Ude(altitude ft)`
/// (the only altitude-dependent terms of the tail gust formulas), with that factor and Ude.
fn critical_gust(
    altitudes_m: &[f64],
    factor: impl Fn(f64) -> f64,
    ude_fps: impl Fn(f64) -> f64,
) -> (f64, f64, f64) {
    let mut best = (0.0, 0.0, 0.0);
    for &h in altitudes_m {
        let k = factor(isa(h).density_kgm3 / KGM3_PER_SLUGFT3);
        let u = ude_fps(m_to_ft(h));
        if k * u > best.1 * best.2 {
            best = (h, k, u);
        }
    }
    best
}

/// Vertical-tail lateral gust cases, `L = Kgt Ude V a S / 498` (23.443(c)), at VC and VD with the gust
/// velocities `ude_fps(altitude ft) -> (VC, VD)` in ft/s EAS and the clause text, each at its critical
/// altitude. Part 25 uses it as a preliminary rigid estimate.
#[allow(clippy::too_many_arguments)]
pub(crate) fn vertical_gust_cases(
    c: &Contract,
    vt: &Surface,
    conds: &[Condition],
    vc_ms: f64,
    vd_ms: f64,
    ude_fps: &dyn Fn(f64) -> (f64, f64),
    clause: &str,
    cases: &mut Vec<TailCase>,
    issues: &mut Vec<Issue>,
) {
    let (x_v, _) = x_ac_vertical(vt);
    let (_, mac_v) = x_ac_vertical(vt);
    let ar_v = vt.span_m * vt.span_m / vt.area_m2;
    // a_vt of 23.443(c): your fin slope where given.
    let a_v = c
        .rudder
        .as_ref()
        .and_then(|r| r.cl_alpha_per_rad)
        .unwrap_or_else(|| helmbold_slope(ar_v));
    let alts = gust_altitudes(&c.speeds);
    for cond in conds {
        let l_vt = x_v - cond.cg_m[0];
        if l_vt <= 0.0 {
            issues.push(issue(
                Severity::Error,
                "surfaces.vtail",
                format!("fin is not aft of the CG in '{}'", cond.name),
                "Check the fin position and the mass CG.",
            ));
            continue;
        }
        // K of the rule is the yaw radius of gyration: your Izz where given, as the other yaw analyses.
        let izz = c
            .directional
            .as_ref()
            .and_then(|d| d.izz_kgm2)
            .unwrap_or_else(|| inertias(c, cond).1);
        let k_gyr = (izz / cond.mass_kg).sqrt();
        let w_lb = cond.mass_kg * G0 / 4.448_221_615_260_5;
        let s_ft2 = vt.area_m2 / (M_PER_FT * M_PER_FT);
        let kgt = |rho: f64| {
            let mu = 2.0 * w_lb / (rho * m_to_ft(mac_v) * G0_FTS2 * a_v * s_ft2)
                * (k_gyr / l_vt).powi(2);
            0.88 * mu / (5.3 + mu)
        };
        for (vname, v) in [("VC", vc_ms), ("VD", vd_ms)] {
            let (h, k, ude) = critical_gust(&alts, kgt, |ft| {
                let u = ude_fps(ft);
                if vname == "VC" {
                    u.0
                } else {
                    u.1
                }
            });
            let l_lb = k * ude * ms_to_kt(v) * a_v * s_ft2 / gust_divisor(c.aircraft.cert_basis);
            let l_n = l_lb * 4.448_221_615_260_5;
            for (sgn, tag) in [(1.0, "right"), (-1.0, "left")] {
                cases.push(TailCase {
                    label: format!("{} / {tag} lateral gust {vname}", cond.name),
                    surface: vt.name.clone(),
                    condition: cond.name.clone(),
                    clause: format!("{clause}; gust at {:.0} ft", m_to_ft(h)),
                    v_eas_ms: v,
                    n: 1.0,
                    balancing_n: 0.0,
                    increment_n: sgn * l_n,
                    total_n: sgn * l_n,
                    side_loaded_n: 0.0,
                    side_opposite_n: 0.0,
                });
            }
        }
    }
}

pub fn compute(c: &Contract, vn: &VnResult, wing: &WingLoads) -> Result<TailLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, vn, wing, 1.0))
}

/// [`compute`] with every gust velocity multiplied by `gust` (the zero-wing-fuel cases of 23.343(c)(1) and
/// 25.343(b)(1)); the load factors are those of `vn`.
pub(crate) fn compute_reduced(
    c: &Contract,
    vn: &VnResult,
    wing: &WingLoads,
    gust: f64,
) -> Result<TailLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, vn, wing, gust))
}

fn compute_rules(
    c: &Contract,
    vn: &VnResult,
    wing: &WingLoads,
    gust: f64,
) -> Result<TailLoads, Vec<Issue>> {
    if c.aircraft.cert_basis.is_part25() {
        let mut t = crate::tail25::compute_reduced(c, vn, wing, gust)?;
        correct_for_mach(c, &mut t.cases);
        crate::empennage::add(c, wing, &mut t, gust);
        t.pitch_rates = crate::pitch::rates(c, vn);
        return Ok(t);
    }
    if !c.aircraft.cert_basis.is_part23() {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "tail loads are implemented for far23 and far25 only",
            "Use cert_basis = \"far23\", \"cs23\", \"far25\" or \"cs25\".",
        )]);
    }
    let t_tail = crate::basis::cs23_warning(
        c,
        "tail",
        "for a T-tail, the induced rolling moment of AMC 23.441 and 23.443 (0.3 Sh rho0/2 beta V^2 bh, and its gust form) is not computed",
        "Add it to the fin and tailplane attachment loads of a T-tail.",
    );
    let mut issues = Vec::new();
    issues.extend(t_tail);
    let mut assumptions = vec![
        "Loads are limit loads. Horizontal loads are positive up, vertical loads toward +y.".to_string(),
        crate::wing::body_moment_note(c),
        "Tail lift-curve slopes use the Helmbold formula from the aspect ratio (estimated, 23.425(d) and 23.443(c) 'a').".to_string(),
        "Downwash factor 1 - de/da with de/da = 2 a_wing / (pi AR_wing) (estimated).".to_string(),
        "Pitch inertia, and yaw inertia where [directional] izz_kgm2 is not given, come from the mass items about the CG, point masses unless an item gives its own inertia (an under-estimate otherwise).".to_string(),
        "Tail gusts use Ude of 23.333(c) (commuter VB 66 ft/s; VC 50 ft/s, VD 25 ft/s, reducing above 20,000 ft) at the critical altitude between sea level and the highest contract altitude (the alleviation factor grows with altitude). This includes the 25 ft/s flaps-extended gusts of 23.425(a)(2) (the wing flap envelope of `alder flaps` is at sea level).".to_string(),
    ];
    let wing_s = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .ok_or_else(|| {
            vec![issue(
                Severity::Error,
                "surfaces",
                "no wing",
                "Add the wing to [[surfaces]].",
            )]
        })?;
    let aero = c.aero.as_ref().ok_or_else(|| {
        vec![issue(
            Severity::Error,
            "aero",
            "missing",
            "Add [aero] with cl_alpha_per_rad.",
        )]
    })?;
    let a_w = aero.cl_alpha_per_rad;
    let ar_w = wing_s.span_m * wing_s.span_m / wing_s.area_m2;
    // 23.331(c): the wing's downwash on the tail, the designer's gradient where given.
    let de = c.longitudinal.as_ref().and_then(|l| l.downwash_gradient);
    if let Some(de) = de {
        assumptions.push(format!("23.331(c): downwash gradient {de} at the tail from [longitudinal] (mutual influence of the surfaces)."));
    }
    let one_minus_de = (1.0 - de.unwrap_or(2.0 * a_w / (PI * ar_w))).max(0.1);
    let cbar_w = wing_s.area_m2 / wing_s.span_m;
    let conds: Vec<Condition> = conditions(c);
    let htail = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail);
    let vtail = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail);
    let sp = &c.speeds;
    let alts = gust_altitudes(sp);
    let nm = vn.n_pos;
    let va = sp.va_eas_ms.unwrap_or_else(|| {
        vn.diagrams
            .first()
            .and_then(|d| d.points.iter().find(|p| p.label == "A"))
            .map_or(sp.vc_eas_ms * 0.7, |p| p.v_eas_ms)
    });
    let mut cases = Vec::new();

    let pitch = crate::pitch::for_tail(c, vn, wing, &mut issues, &mut assumptions);
    let governing = pitch
        .as_ref()
        .map(crate::pitch::governing)
        .unwrap_or_default();

    let corrected = c.compressibility.is_some()
        || c.wing_stiffness.is_some()
        || crate::flight_effects::thrust_balance(c);
    if let Some(ht) = htail {
        let (x_t, _) = x_ac_horizontal(ht);
        let ar_t = ht.span_m * ht.span_m / ht.area_m2;
        let a_t = helmbold_slope(ar_t);
        for cond in &conds {
            let arm = x_t - cond.cg_m[0];
            if arm <= 0.0 {
                issues.push(issue(
                    Severity::Error,
                    "surfaces.htail",
                    format!("tail is not aft of the CG in '{}'", cond.name),
                    "Check the tail position and the mass CG.",
                ));
                continue;
            }
            let (iyy, _) = inertias(c, cond);
            let bal = |n: f64, v: f64| {
                balancing_tail_load(c, wing.cm_ac, cond.cg_m[0], cond.mass_kg, n, v).unwrap_or(0.0)
            };
            let mut push = |label: &str, clause: &str, v: f64, n: f64, b: f64, inc: f64| {
                let total = b + inc;
                let pct = (100.0 - 10.0 * (nm - 1.0)).min(80.0) / 100.0;
                cases.push(TailCase {
                    label: format!("{} / {}", cond.name, label),
                    surface: ht.name.clone(),
                    condition: cond.name.clone(),
                    clause: format!("{clause}; unsymmetrical 23.427(b)"),
                    v_eas_ms: v,
                    n,
                    balancing_n: b,
                    increment_n: inc,
                    total_n: total,
                    side_loaded_n: total / 2.0,
                    side_opposite_n: total / 2.0 * pct,
                });
            };
            // 23.421: balancing loads at every V-n point of this condition, inside the envelope too (23.333(a)).
            if let Some(d) = vn.diagrams.iter().find(|d| d.condition == cond.name) {
                for p in &d.points {
                    push(
                        &format!("balancing {}", p.label),
                        "23.421",
                        p.v_eas_ms,
                        p.n,
                        bal(p.n, p.v_eas_ms),
                        0.0,
                    );
                }
            }
            // Flaps extended: 23.421(b) balancing to n = 2.0 (23.345(a)(1)) and 23.425(a)(2) gusts at VF.
            if let (Some(vf), Some(cm_f)) = (sp.vf_eas_ms, aero.cm_ac_flaps) {
                let flap_bal = |n: f64| {
                    crate::wing::wing_body_tail_load(c, cm_f, cond.cg_m[0], cond.mass_kg, n, vf)
                        .unwrap_or(0.0)
                };
                for n in [1.0, 2.0] {
                    push(
                        &format!("flaps balancing VF n={n:.0}"),
                        "23.421(b), 23.345(a)(1)",
                        vf,
                        n,
                        flap_bal(n),
                        0.0,
                    );
                }
                let w_psf = cond.mass_kg * G0 / wing_s.area_m2 / PA_PER_PSF;
                let (h, kg, ude) = critical_gust(
                    &alts,
                    |rho| {
                        gust_load_factor_us(w_psf, rho, m_to_ft(cbar_w), a_w, ms_to_kt(vf), 1.0).1
                    },
                    |_| 25.0 * gust,
                );
                let dl = kg
                    * ude
                    * ms_to_kt(vf)
                    * a_t
                    * (ht.area_m2 / (M_PER_FT * M_PER_FT))
                    * one_minus_de
                    / gust_divisor(c.aircraft.cert_basis)
                    * 4.448_221_615_260_5;
                let clause = format!(
                    "23.425(a)(2), (c), 23.345(a)(2), gust at {:.0} ft",
                    m_to_ft(h)
                );
                for (sgn, tag) in [(1.0, "up"), (-1.0, "down")] {
                    push(
                        &format!("flaps {tag}-gust VF"),
                        &clause,
                        vf,
                        1.0,
                        flap_bal(1.0),
                        sgn * dl,
                    );
                }
            }
            // Balancing loads of the wing cases that carry compressibility, deflection or thrust effects
            // (23.301(c), 23.321(c), 23.421(a)); the rows above are rigid, incompressible and thrust-free.
            if corrected {
                for k in wing.cases.iter().filter(|k| k.condition == cond.name) {
                    push(
                        &format!("balancing {} (wing case)", k.point),
                        &k.clause,
                        k.v_eas_ms,
                        k.n,
                        k.tail_load_n,
                        0.0,
                    );
                }
            }
            // 23.423(b): checked manoeuvre at VA, VC and VD.
            for (vname, v) in [("VA", va), ("VC", sp.vc_eas_ms), ("VD", sp.vd_eas_ms)] {
                let vk = ms_to_kt(v);
                let acc = 39.0 * nm / vk * (nm - 1.5);
                push(
                    &format!("nose-up pitch {vname}"),
                    "23.423(b)",
                    v,
                    1.0,
                    bal(1.0, v),
                    -iyy * acc / arm,
                );
                push(
                    &format!("nose-down pitch {vname}"),
                    "23.423(b)",
                    v,
                    nm,
                    bal(nm, v),
                    iyy * acc / arm,
                );
            }
            // 23.423(a): largest up and down tail load of the abrupt manoeuvre histories.
            for (m, s, tag) in governing.iter().filter(|g| g.0.condition == cond.name) {
                push(
                    &crate::pitch::case_label(m, s, tag),
                    &m.clause,
                    m.v_eas_ms,
                    s.n,
                    s.balancing_n,
                    s.inertial_n,
                );
            }
            // 23.425: gust at VC and VD, added to the 1 g balancing load, at the critical altitude.
            let w_psf = cond.mass_kg * G0 / wing_s.area_m2 / PA_PER_PSF;
            // 23.425(a)(1) takes the gust velocities of 23.333(c): for commuters also 66 ft/s at VB.
            let vb = vn
                .diagrams
                .iter()
                .find(|d| d.condition == cond.name)
                .and_then(|d| d.points.iter().find(|p| p.label == "B+"))
                .map(|p| ("VB", p.v_eas_ms, 66.0, 38.0));
            for (vname, v, base, at_50k) in vb.into_iter().chain([
                ("VC", sp.vc_eas_ms, 50.0, 25.0),
                ("VD", sp.vd_eas_ms, 25.0, 12.5),
            ]) {
                let (h, kg, ude) = critical_gust(
                    &alts,
                    |rho| gust_load_factor_us(w_psf, rho, m_to_ft(cbar_w), a_w, ms_to_kt(v), 1.0).1,
                    |ft| gust * gust_velocity_fps(base, at_50k, ft),
                );
                let dl_lb = kg
                    * ude
                    * ms_to_kt(v)
                    * a_t
                    * (ht.area_m2 / (M_PER_FT * M_PER_FT))
                    * one_minus_de
                    / gust_divisor(c.aircraft.cert_basis);
                let dl = dl_lb * 4.448_221_615_260_5;
                let clause = format!("23.425(a), (d), gust at {:.0} ft", m_to_ft(h));
                for (sgn, tag) in [(1.0, "up"), (-1.0, "down")] {
                    push(
                        &format!("{tag}-gust {vname}"),
                        &clause,
                        v,
                        1.0,
                        bal(1.0, v),
                        sgn * dl,
                    );
                }
            }
        }
    } else {
        issues.push(issue(
            Severity::Warning,
            "surfaces",
            "no horizontal tail; horizontal tail loads skipped",
            "Add a surface of kind \"htail\".",
        ));
    }

    if htail.is_some() && (sp.vf_eas_ms.is_some() != aero.cm_ac_flaps.is_some()) {
        issues.push(issue(
            Severity::Warning,
            "aero.cm_ac_flaps",
            "23.421(b) and 23.425(a)(2) flaps-extended tail loads not computed: both speeds.vf_eas_ms and aero.cm_ac_flaps are needed",
            "Give VF and the pitching-moment coefficient with flaps fully extended.",
        ));
    }
    if let Some(vt) = vtail {
        vertical_gust_cases(
            c,
            vt,
            &conds,
            sp.vc_eas_ms,
            sp.vd_eas_ms,
            &|ft| {
                (
                    gust * gust_velocity_fps(50.0, 25.0, ft),
                    gust * gust_velocity_fps(25.0, 12.5, ft),
                )
            },
            "23.443(a), (c)",
            &mut cases,
            &mut issues,
        );
        crate::yaw::commuter_gusts(c, vt, vn, &conds, gust, &mut cases, &mut issues);
        crate::yaw::manoeuvres_23_441(c, vt, &mut cases, &mut issues, &mut assumptions);
        crate::yaw::outboard_fins(c, "23.445(b)", &mut cases, &mut issues, &mut assumptions);
        assumptions.push("Vertical gust: K is the yaw radius of gyration from [directional] izz_kgm2 where given, else the mass items, l_vt the CG to fin quarter-chord distance; fin slope uses AR = height^2/area (no fuselage end-plate effect).".to_string());
    } else {
        issues.push(issue(
            Severity::Warning,
            "surfaces",
            "no vertical tail; vertical tail loads skipped",
            "Add a surface of kind \"vtail\".",
        ));
    }
    if cases.is_empty() {
        issues.push(issue(
            Severity::Error,
            "surfaces",
            "no tail cases could be computed",
            "Add a horizontal or vertical tail aft of the CG.",
        ));
        return Err(issues);
    }
    assumptions.push(
        "23.427(b) split: the heavier side carries total/2, the other side that times (100 - 10(n-1))% limited to 80%.".to_string(),
    );
    correct_for_mach(c, &mut cases);
    let mut t = TailLoads {
        cases,
        empennage: Vec::new(),
        pitch_rates: crate::pitch::rates(c, vn),
        assumptions,
        issues,
    };
    crate::empennage::add(c, wing, &mut t, gust);
    Ok(t)
}

/// 23.321(c), 25.321(b): the increments that are proportional to a tail lift-curve slope (gusts,
/// sideslip and rudder deflection) at the Mach number of their speed. Balancing loads and the
/// manoeuvres of a given pitching acceleration do not depend on the slope.
fn correct_for_mach(c: &Contract, cases: &mut [TailCase]) {
    for k in cases {
        let slope = [
            "gust", "23.425", "23.441", "23.443", "23.445", "25.341", "25.351",
        ]
        .iter()
        .any(|s| k.clause.contains(s));
        let Some(r) = crate::flight_effects::tail_slope_ratio(c, k.v_eas_ms).filter(|_| slope)
        else {
            continue;
        };
        let total = k.balancing_n + k.increment_n * r;
        if k.total_n != 0.0 {
            let f = total / k.total_n;
            k.side_loaded_n *= f;
            k.side_opposite_n *= f;
        }
        k.increment_n *= r;
        k.total_n = total;
    }
}

pub fn to_json(t: &TailLoads) -> String {
    use serde_json::json;
    let v = json!({
        "assumptions": t.assumptions,
        "issues": t.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "cases": t.cases.iter().map(|k| json!({
            "label": k.label, "surface": k.surface, "condition": k.condition, "clause": k.clause,
            "v_eas_ms": k.v_eas_ms, "n": k.n, "balancing_n": k.balancing_n,
            "increment_n": k.increment_n, "total_n": k.total_n,
            "side_loaded_n": k.side_loaded_n, "side_opposite_n": k.side_opposite_n,
        })).collect::<Vec<_>>(),
        "empennage": crate::empennage::to_json(&t.empennage),
        "pitch_rates": t.pitch_rates.iter().map(|k| json!({
            "condition": k.condition, "point": k.point, "manoeuvre": k.manoeuvre, "v_eas_ms": k.v_eas_ms,
            "n": k.n, "pitch_rate_rad_s": k.pitch_rate_rad_s, "yaw_rate_rad_s": k.yaw_rate_rad_s,
            "tail_alpha_increment_deg": k.tail_alpha_deg, "elevator_increment_deg": k.elevator_deg,
            "elevator_out_of_trim_deg": k.elevator_mistrim_deg.map(|(u, n)| [u, n]),
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    TailCase { label, condition, clause }
    TailLoads { cases, empennage, assumptions, issues }
}
crate::cs_result!(TailLoads);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helmbold_matches_known_values() {
        // AR 4: 2 pi 4 / (2 + sqrt(20)) = 3.8832 per rad.
        assert!((helmbold_slope(4.0) - 3.8832).abs() < 1e-3);
        // Large AR approaches 2 pi.
        assert!(helmbold_slope(1e6) > 6.2);
    }
}
