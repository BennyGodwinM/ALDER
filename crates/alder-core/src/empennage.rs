//! Combined, induced and unsymmetrical empennage loads: 14 CFR 23.427(a), (c), 23.445(a), (c), (d),
//! 25.427(a), (c), (d) and 25.445(a). Read from the rendered printed pages of the 1 Jan 2017 edition:
//! Part 23 pp. 227 and 229, Part 25 p. 437.
//!
//! All rows are limit loads and ESTIMATES. Horizontal-tail loads are per half, normal to the surface
//! (positive up), vertical-tail and fin loads are side forces toward +y, rolling moments are positive
//! with the right half up.
//!
//! * **23.427(c) / 25.427(c)** (horizontal tail with more than 10 degrees of dihedral, or
//!   `supported_by_vertical_tail`): the 25.341(a) reference gust (far25) or the 23.333(c) gust (far23)
//!   turned to any orientation `th` at right angles to the flight path (0 = up). Each half takes
//!   `(dH/2)(cos th cos G - sin th sin G / k)` (left half: `+ sin th sin G / k`), with `G` the dihedral,
//!   `dH` the flat-tail vertical gust load of 23.425(d) and `k` its downwash factor (no downwash on the
//!   lateral part); the fin takes its own gust load times `sin th`. The 1 g balancing load is added.
//!   The 10 degrees of 25.427(c) is also used for the "appreciable dihedral" of 23.427(c).
//! * **23.445(a), (d) / 25.445(a)**: outboard fins (`fin_above_m2`, `fin_below_m2`) with
//!   `[surfaces.fin_interference]`: the induced load and the moment of the fin side force on the
//!   horizontal surface, with the 1 g and with the largest horizontal loads.
//! * **25.427(a), (d) / 23.427(a)**: the designer's `[[empennage_loads]]`.
//! * **23.427(a)**: the rolling moment of every unsymmetrical horizontal case, carried into the
//!   fuselage (`alder fuselage`).

use crate::atmosphere::isa;
use crate::contract::{Contract, Issue, Severity, Surface, SurfaceKind};
use crate::tail::{TailCase, TailLoads};
use crate::units::*;
use crate::vn::{gust_altitudes, gust_divisor, gust_load_factor_us, gust_velocity_fps};
use crate::wing::{balancing_tail_load, WingLoads};

/// One combined, induced or unsymmetrical empennage condition, limit.
#[derive(Clone, Debug, PartialEq)]
pub struct EmpennageCase {
    pub label: String,
    pub condition: String,
    pub clause: String,
    pub v_eas_ms: f64,
    /// Load on the left and right halves of the horizontal tail, N, normal to the surface.
    pub left_n: f64,
    pub right_n: f64,
    /// Side force of the vertical tail or of the outboard fins, N.
    pub fin_n: f64,
    /// Rolling moment of the horizontal tail carried into its support, N m.
    pub rolling_moment_nm: f64,
}

crate::cite_fields! {
    EmpennageCase { label, clause }
}

/// Dihedral above which 25.427(c) applies, degrees.
pub const DIHEDRAL_LIMIT_DEG: f64 = 10.0;

fn issue(path: &str, message: impl Into<String>, action: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: message.into(),
        action: action.into(),
    }
}

/// Spanwise position of the mean aerodynamic chord of one half of a surface, m.
pub(crate) fn y_mac(s: &Surface) -> f64 {
    s.span_m / 6.0 * (1.0 + 2.0 * s.taper) / (1.0 + s.taper)
}

/// Rolling moment about the airplane centreline of loads normal to the two halves.
fn roll(s: &Surface, left_n: f64, right_n: f64) -> f64 {
    (right_n - left_n) * s.dihedral_deg.to_radians().cos() * y_mac(s)
}

/// Loads normal to the left and right halves from a gust turned `theta` from vertical.
/// `dh_n` is the flat-tail total load of the vertical gust with downwash factor `k_dw`.
pub fn rotated_gust_halves(dh_n: f64, k_dw: f64, dihedral_rad: f64, theta_rad: f64) -> (f64, f64) {
    let up = theta_rad.cos() * dihedral_rad.cos();
    let side = theta_rad.sin() * dihedral_rad.sin() / k_dw;
    (0.5 * dh_n * (up + side), 0.5 * dh_n * (up - side))
}

/// Add the empennage conditions to the tail loads.
pub(crate) fn add(c: &Contract, wing: &WingLoads, t: &mut TailLoads, gust: f64) {
    let part25 = c.aircraft.cert_basis.is_part25();
    let Some(ht) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail) else {
        return;
    };
    let vt = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail);
    let conds = crate::loading::conditions(c);
    let mut rows = Vec::new();
    let mut issues = Vec::new();
    let mut notes = Vec::new();
    issues.extend(crate::basis::cs_not_compared(
        c,
        "tail",
        "The combined, fin-interference, pitch-rate and pitching-inertia conditions",
    ));

    combined(
        c,
        wing,
        ht,
        vt,
        &conds,
        gust,
        &mut rows,
        &mut issues,
        &mut notes,
    );
    fin_influence(
        c,
        wing,
        ht,
        vt,
        &conds,
        &t.cases,
        &mut rows,
        &mut issues,
        &mut notes,
    );

    // 23.427(a), 25.427(a), (d): the designer's asymmetric loads.
    let sec = if part25 { "25.427" } else { "23.427" };
    if c.empennage_loads.is_empty() {
        issues.push(issue(
            "empennage_loads",
            if part25 {
                "25.427(a) slipstream and interference and 25.427(d) buffet asymmetry not computed: no [[empennage_loads]]".to_string()
            } else {
                "23.427(a) yawing and slipstream asymmetry beyond the 23.427(b) split not computed: no [[empennage_loads]]".to_string()
            },
            "Give them from your slipstream, wind-tunnel or buffet data.",
        ));
    }
    for l in c.empennage_loads.iter().filter(|l| l.surface == ht.name) {
        use crate::contract::EmpennageLoadSource as S;
        let (source, clause) = match l.source {
            S::Slipstream => ("slipstream", format!("{sec}(a)")),
            S::Interference => ("interference", format!("{sec}(a)")),
            S::Buffet => (
                "buffet",
                if part25 {
                    "25.427(d)".to_string()
                } else {
                    "23.427(a)".to_string()
                },
            ),
        };
        for cond in &conds {
            let symmetric = t.cases.iter().filter(|k| {
                k.surface == ht.name
                    && k.condition == cond.name
                    && !k.clause.starts_with("25.427")
                    && !k.is_fin_side_load()
            });
            let up = symmetric
                .clone()
                .max_by(|a, b| a.total_n.total_cmp(&b.total_n));
            let down = symmetric.min_by(|a, b| a.total_n.total_cmp(&b.total_n));
            for (tag, base) in [("largest up", up), ("largest down", down)] {
                let Some(base) = base else { continue };
                let (left, right) = (
                    0.5 * base.total_n + l.left_n,
                    0.5 * base.total_n + l.right_n,
                );
                rows.push(EmpennageCase {
                    label: format!(
                        "{} / {source} '{}' with the {tag} tail load",
                        cond.name, l.name
                    ),
                    condition: cond.name.clone(),
                    clause: clause.clone(),
                    v_eas_ms: base.v_eas_ms,
                    left_n: left,
                    right_n: right,
                    fin_n: 0.0,
                    rolling_moment_nm: roll(ht, left, right),
                });
            }
        }
    }

    // 23.427(a): unsymmetrical horizontal-tail loads carried into the fuselage.
    for cond in &conds {
        let worst = t
            .cases
            .iter()
            .filter(|k| k.surface == ht.name && k.condition == cond.name)
            .max_by(|a, b| {
                (a.side_loaded_n - a.side_opposite_n)
                    .abs()
                    .total_cmp(&(b.side_loaded_n - b.side_opposite_n).abs())
            });
        let Some(k) = worst.filter(|k| (k.side_loaded_n - k.side_opposite_n).abs() > 0.0) else {
            continue;
        };
        rows.push(EmpennageCase {
            label: format!("{} / largest unsymmetrical split ({})", cond.name, k.label),
            condition: cond.name.clone(),
            clause: if part25 {
                "25.427(b)".into()
            } else {
                "23.427(a), (b)".into()
            },
            v_eas_ms: k.v_eas_ms,
            left_n: k.side_opposite_n,
            right_n: k.side_loaded_n,
            fin_n: 0.0,
            rolling_moment_nm: roll(ht, k.side_opposite_n, k.side_loaded_n),
        });
    }

    if !rows.is_empty() {
        notes.push(format!("Combined and unsymmetrical empennage rows: limit, per half normal to the surface; rolling moment = difference of the halves at the half's mean-chord station ({:.2} m from the centreline), taken into the fuselage by `alder fuselage`; mirror rows (left and right exchanged) apply equally.", y_mac(ht)));
    }
    t.empennage = rows;
    t.issues.extend(issues);
    t.assumptions.extend(notes);
}

/// 23.427(c) and 25.427(c).
#[allow(clippy::too_many_arguments)]
fn combined(
    c: &Contract,
    wing: &WingLoads,
    ht: &Surface,
    vt: Option<&Surface>,
    conds: &[crate::loading::Condition],
    gust: f64,
    rows: &mut Vec<EmpennageCase>,
    issues: &mut Vec<Issue>,
    notes: &mut Vec<String>,
) {
    let part25 = c.aircraft.cert_basis.is_part25();
    let clause = if part25 { "25.427(c)" } else { "23.427(c)" };
    let supported = ht.supported_by_vertical_tail == Some(true);
    if !(supported || ht.dihedral_deg.abs() > DIHEDRAL_LIMIT_DEG) {
        return;
    }
    let (Some(wing_s), Some(vt), Some(aero)) = (
        c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing),
        vt,
        c.aero.as_ref(),
    ) else {
        issues.push(issue(
            "surfaces",
            format!("{clause} not computed: it needs a wing, a vertical tail and [aero]"),
            "Add them.",
        ));
        return;
    };
    let ar_w = wing_s.span_m * wing_s.span_m / wing_s.area_m2;
    let a_w = aero.cl_alpha_per_rad;
    let de = c
        .longitudinal
        .as_ref()
        .and_then(|l| l.downwash_gradient)
        .unwrap_or(2.0 * a_w / (std::f64::consts::PI * ar_w));
    let k_dw = (1.0 - de).max(0.1);
    let a_t = crate::tail::helmbold_slope(ht.span_m * ht.span_m / ht.area_m2);
    let cbar = wing_s.area_m2 / wing_s.span_m;
    let alts = crate::flight_effects::load_altitudes_m(c, gust_altitudes(&c.speeds));
    let ude = |name: &str, ft: f64| -> f64 {
        gust * if part25 {
            let u = crate::vn25::uref_fps(ft);
            if name == "VC" {
                u
            } else {
                0.5 * u
            }
        } else if name == "VC" {
            gust_velocity_fps(50.0, 25.0, ft)
        } else {
            gust_velocity_fps(25.0, 12.5, ft)
        }
    };
    // Vertical-tail gust loads, by the same formula as the tail cases.
    let mut fin = Vec::new();
    crate::tail::vertical_gust_cases(
        c,
        vt,
        conds,
        c.speeds.vc_eas_ms,
        c.speeds.vd_eas_ms,
        &|ft| (ude("VC", ft), ude("VD", ft)),
        clause,
        &mut fin,
        &mut Vec::new(),
    );
    let gamma = ht.dihedral_deg.to_radians();
    for cond in conds {
        let w_psf = cond.mass_kg * G0 / wing_s.area_m2 / PA_PER_PSF;
        for (vname, v) in [("VC", c.speeds.vc_eas_ms), ("VD", c.speeds.vd_eas_ms)] {
            // The largest dH over the altitudes.
            let mut dh = 0.0f64;
            for &h in &alts {
                let rho = isa(h).density_kgm3 / KGM3_PER_SLUGFT3;
                // Slopes at the Mach number; the downwash stays at its low-speed (larger tail load) value.
                let aw = a_w * crate::flight_effects::wing_slope_ratio(c, v, h);
                let kg = gust_load_factor_us(w_psf, rho, m_to_ft(cbar), aw, ms_to_kt(v), 1.0).1;
                let l = kg
                    * ude(vname, m_to_ft(h))
                    * ms_to_kt(v)
                    * a_t
                    * crate::flight_effects::tail_ratio_at(c, v, h)
                    * (ht.area_m2 / (M_PER_FT * M_PER_FT))
                    * k_dw
                    / gust_divisor(c.aircraft.cert_basis)
                    * 4.448_221_615_260_5;
                dh = dh.max(l);
            }
            let bal = balancing_tail_load(c, wing.cm_ac, cond.cg_m[0], cond.mass_kg, 1.0, v)
                .unwrap_or(0.0);
            let l_fin = fin
                .iter()
                .filter(|k| k.condition == cond.name && k.label.ends_with(vname) && k.total_n > 0.0)
                .map(|k| k.total_n)
                .fold(0.0, f64::max)
                * crate::flight_effects::tail_slope_ratio(c, v).unwrap_or(1.0);
            for th in [0.0f64, 45.0, 90.0, 135.0, 180.0] {
                let (gl, gr) = rotated_gust_halves(dh, k_dw, gamma, th.to_radians());
                let share = 0.5 * bal / gamma.cos().max(0.1);
                let (left, right) = (share + gl, share + gr);
                rows.push(EmpennageCase {
                    label: format!("{} / gust {vname} at {th:.0} deg from vertical", cond.name),
                    condition: cond.name.clone(),
                    clause: clause.into(),
                    v_eas_ms: v,
                    left_n: left,
                    right_n: right,
                    fin_n: l_fin * th.to_radians().sin(),
                    rolling_moment_nm: roll(ht, left, right),
                });
            }
        }
    }
    notes.push(format!(
        "{clause}: the gust of {} turned to 0, 45, 90, 135 and 180 degrees from vertical (the other side mirrors; horizontal loads vary as cos and sin of the angle and the fin load as its sine, so any other angle is a combination of the 0 and 90 degree rows), with dihedral {:.1} degrees{}; downwash gradient {de:.3}. Sideslip-induced interference between fin and tail on a flat T-tail is not modelled (use [[empennage_loads]]){}.",
        if part25 { "25.341(a)(5) (Uref at VC, Uref/2 at VD, preliminary rigid quasi-static)" } else { "23.333(c)" },
        ht.dihedral_deg,
        if supported { ", supported by the vertical tail" } else { "" },
        if part25 { "" } else { "; yawing manoeuvres put no load on a flat horizontal tail here, and the dihedral loads they cause are not modelled" }
    ));
    notes.push(crate::flight_effects::slope_note(
        c,
        &format!("the {clause} gust (the downwash stays at its low-speed value)"),
    ));
}

/// 23.445(a), (c), (d) and 25.445(a).
#[allow(clippy::too_many_arguments)]
fn fin_influence(
    c: &Contract,
    wing: &WingLoads,
    ht: &Surface,
    vt: Option<&Surface>,
    conds: &[crate::loading::Condition],
    cases: &[TailCase],
    rows: &mut Vec<EmpennageCase>,
    issues: &mut Vec<Issue>,
    notes: &mut Vec<String>,
) {
    let part25 = c.aircraft.cert_basis.is_part25();
    let clause = if part25 {
        "25.445(a)"
    } else {
        "23.445(a), (d)"
    };
    let area = ht.fin_above_m2.unwrap_or(0.0) + ht.fin_below_m2.unwrap_or(0.0);
    if area <= 0.0 {
        return;
    }
    let Some(fi) = ht.fin_interference else {
        issues.push(issue(
            "surfaces.htail.fin_interference",
            format!("{clause} induced loads and interference of the outboard fins not computed: no fin_interference data"),
            "Give force_height_m and induced_load_ratio (and endplate_factor) from your aerodynamic data.",
        ));
        return;
    };
    let Some(vt) = vt else { return };
    let factor = fi.endplate_factor.unwrap_or(1.0);
    if fi.endplate_factor.is_none() && !part25 {
        issues.push(issue(
            "surfaces.htail.fin_interference.endplate_factor",
            "23.445(c) end-plate effect not applied: no endplate_factor",
            "Give it, or leave it out if your vertical-surface slope already includes it.",
        ));
    }
    let y = y_mac(ht);
    for cond in conds {
        // Critical loading per unit area of the vertical surface, manoeuvre and gust separately.
        for (what, gust) in [("manoeuvre", false), ("gust", true)] {
            let Some(k) = cases
                .iter()
                .filter(|k| {
                    k.surface == vt.name
                        && k.condition == cond.name
                        && k.label.contains("gust") == gust
                })
                .max_by(|a, b| a.total_n.abs().total_cmp(&b.total_n.abs()))
            else {
                continue;
            };
            let p = k.total_n.abs() / vt.area_m2 * factor;
            let f_fins = p * area;
            let induced = fi.induced_load_ratio * f_fins;
            let symmetric = cases.iter().filter(|x| {
                x.surface == ht.name
                    && x.condition == cond.name
                    && !x.clause.starts_with("25.427")
                    && x.total_n != 0.0
                    && !x.is_fin_side_load()
            });
            let bal =
                balancing_tail_load(c, wing.cm_ac, cond.cg_m[0], cond.mass_kg, 1.0, k.v_eas_ms)
                    .unwrap_or(0.0);
            let largest = symmetric
                .max_by(|a, b| a.total_n.abs().total_cmp(&b.total_n.abs()))
                .map_or(bal, |x| x.total_n);
            for (tag, h) in [("1 g", bal), ("largest", largest)] {
                let (left, right) = (0.5 * h - induced, 0.5 * h + induced);
                rows.push(EmpennageCase {
                    label: format!(
                        "{} / fins in {what} ({}) with the {tag} horizontal load",
                        cond.name, k.label
                    ),
                    condition: cond.name.clone(),
                    clause: clause.into(),
                    v_eas_ms: k.v_eas_ms,
                    left_n: left,
                    right_n: right,
                    fin_n: f_fins,
                    rolling_moment_nm: 2.0 * induced * y + f_fins * fi.force_height_m,
                });
            }
        }
    }
    notes.push(format!("{clause}: fin side force = critical vertical-surface loading x fin area x end-plate factor {factor}; induced load {} per unit fin force on each half (antisymmetric), fin force acting {} m above the horizontal surface; its moment and the induced loads are taken in the same sense (conservative). Interference in pitch and roll manoeuvres is not modelled.", fi.induced_load_ratio, fi.force_height_m));
}

pub fn to_json(rows: &[EmpennageCase]) -> serde_json::Value {
    use serde_json::json;
    json!(rows
        .iter()
        .map(|k| json!({
            "label": k.label, "condition": k.condition, "clause": k.clause, "v_eas_ms": k.v_eas_ms,
            "left_n": k.left_n, "right_n": k.right_n, "fin_n": k.fin_n,
            "rolling_moment_nm": k.rolling_moment_nm,
        }))
        .collect::<Vec<_>>())
}
