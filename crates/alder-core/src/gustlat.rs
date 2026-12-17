//! Lateral discrete gust of 14 CFR 25.341(a) on the vertical tail (and the body), by dynamic analysis.
//!
//! 25.341(a) (printed p. 428, 1 Jan 2017 edition) assumes "symmetrical vertical and lateral gusts in
//! level flight" with the same 1-cosine shape, gradient distances (30 to 350 ft), design velocity
//! `Uds = Uref Fg (H/350)^(1/6)` and reference velocities as the vertical gust; AC 25.341-1 (12/12/14)
//! para 6.2.1 to 6.2.3 and 7.6.1 describe the lateral analysis as a separate, antisymmetric one.
//!
//! Model: the rigid airplane with two degrees of freedom, sway `y` (mass `m`) and yaw `psi` (inertia
//! `Izz`), flying at constant speed. A strip of the vertical tail at distance `l` ahead of the CG sees the
//! lateral relative flow `W = U - y' - l psi' + V psi` (gust velocity `U` toward +y, nose right = `psi > 0`),
//! so the fin side force per unit span is `kappa c W` with `kappa = rho V a_v eta_v s / 2`, the fin
//! lift-curve slope `a_v` (Helmbold or the rudder's `cl_alpha_per_rad`), the dynamic pressure ratio `eta_v`
//! and the sidewash factor `s`. Optionally the body (fuselage, nacelles, wing) adds a side force slope at
//! the point where its yaw-moment slope puts it. The lift lag of the fin follows the same indicial
//! functions as the wing (`gustdyn`, AC 25.341-1 para 7.4.2), and the gust reaches the fin later than
//! the nose or the body by the travel time `(x_fin - x_ref)/V`: the gust input of each surface is the
//! gust delayed by the distance of its aerodynamic centre behind the most forward one (AC 25.341-1 para 7.4.3). The
//! loads are the increments of the fin over level flight (the lateral 1 g load is zero): the net side force (shear)
//! and the bending moment at the fin root, with the inertia relief of the fin mass items that have a
//! `spanwise` range along the fin, and the aerodynamic torque about the elastic axis, plus the
//! lateral load factor at the CG.
//!
//! NOT modelled: roll and the roll-yaw coupling (Dutch roll with the fin above the roll axis), fuselage
//! and fin flexibility, rudder deflection and stability augmentation, three-dimensional unsteady aerodynamics,
//! the tail's sidewash lag, the fin torque due to the apparent mass and the centre of pressure shift of unsteady
//! lift, and the combined vertical and lateral (round-the-clock) gust. The result is a preliminary
//! dynamic analysis, not a means of compliance with 25.341(a).

use crate::atmosphere::isa;
use crate::contract::{Contract, Issue, SurfaceKind};
use crate::gust25::{fg_at, flight_profile, uds_fps};
use crate::gustdyn::{
    self, GenCoord, GenGroup, GenInputs, GenOutKind, GenOutput, GenStrip, Model, KUESSNER, WAGNER,
};
use crate::loading::{conditions, Condition};
use crate::tail::{helmbold_slope, inertias};
use crate::units::*;
use crate::vn::{err, warn, PointKind};
use crate::vn25::uref_fps;

pub const CLAUSE_SET: &str = "14 CFR 25.341(a) lateral discrete gust (14 CFR edition of 1 Jan 2017): 1-cosine gust on a rigid airplane in sway and yaw with the vertical tail loaded by indicial unsteady lift; preliminary, not a 25.341 compliance method";

/// Strips along the height of the vertical tail.
pub const FIN_STRIPS: usize = 10;

/// Elastic axis position (fraction of chord) assumed when the surface does not give one.
pub const DEFAULT_ELASTIC_AXIS: f64 = 0.40;

/// Geometry and aerodynamics of the vertical tail and body for one loading condition.
#[derive(Clone, Debug, PartialEq)]
pub struct LatAirplane {
    pub mass_kg: f64,
    pub izz_kgm2: f64,
    /// CG position along x (m).
    pub x_cg_m: f64,
    pub fin: FinData,
    /// Side force slope (per rad, on `body_ref_m2`) and the distance ahead of the CG where it acts (m).
    pub body: Option<(f64, f64, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FinData {
    pub area_m2: f64,
    pub height_m: f64,
    pub taper: f64,
    pub sweep_le_rad: f64,
    pub root_le_x_m: f64,
    /// Effective lift-curve slope (with the dynamic pressure ratio and sidewash factor) per radian.
    pub a_per_rad: f64,
    pub elastic_axis_frac: f64,
    /// Fin mass at each strip (kg), `None` without a fin mass item.
    pub mass_per_strip_kg: Option<Vec<f64>>,
}

impl FinData {
    fn root_chord(&self) -> f64 {
        2.0 * self.area_m2 / (self.height_m * (1.0 + self.taper))
    }
    fn chord(&self, eta: f64) -> f64 {
        self.root_chord() * (1.0 - (1.0 - self.taper) * eta)
    }
    /// x of the aerodynamic centre (quarter chord) of the whole fin (m).
    pub fn x_ac(&self) -> f64 {
        let l = self.taper;
        let cr = self.root_chord();
        let mac = 2.0 / 3.0 * cr * (1.0 + l + l * l) / (1.0 + l);
        let s_mac = self.height_m / 3.0 * (1.0 + 2.0 * l) / (1.0 + l);
        self.root_le_x_m + s_mac * self.sweep_le_rad.tan() + 0.25 * mac
    }
}

/// Build the lateral model of an airplane at a flight condition. `unsteady` selects the indicial lift lag and
/// the gust arrival delay; without it the lift is quasi-steady and the gust acts everywhere at once.
pub fn build_model(ap: &LatAirplane, rho: f64, v_tas: f64, unsteady: bool) -> Model {
    let f = &ap.fin;
    let n = FIN_STRIPS;
    let w = f.height_m / n as f64;
    let eta: Vec<f64> = (0..n).map(|k| (k as f64 + 0.5) / n as f64).collect();
    let chord: Vec<f64> = eta.iter().map(|&e| f.chord(e)).collect();
    let s_pos: Vec<f64> = eta.iter().map(|&e| e * f.height_m).collect();
    let x_ac: Vec<f64> = (0..n)
        .map(|k| f.root_le_x_m + s_pos[k] * f.sweep_le_rad.tan() + 0.25 * chord[k])
        .collect();
    let x_ea: Vec<f64> = (0..n)
        .map(|k| f.root_le_x_m + s_pos[k] * f.sweep_le_rad.tan() + f.elastic_axis_frac * chord[k])
        .collect();
    let fin_strips: Vec<GenStrip> = (0..n)
        .map(|k| GenStrip {
            width_m: w,
            chord_m: chord[k],
            // sway, yaw (distance ahead of the CG); the yaw angle lowers the flow angle by psi
            shape: vec![1.0, ap.x_cg_m - x_ac[k]],
            angle: vec![0.0, -1.0],
            mass_kg: f.mass_per_strip_kg.as_ref().map_or(0.0, |m| m[k]),
        })
        .collect();
    let mut groups = vec![GenGroup {
        a_per_rad: f.a_per_rad,
        gust_gain: 1.0,
        delay_s: 0.0,
        unsteady,
        strips: fin_strips,
    }];
    if let Some((cy, ref_m2, ahead_m)) = ap.body {
        groups.push(GenGroup {
            a_per_rad: cy,
            gust_gain: 1.0,
            delay_s: 0.0,
            unsteady: false,
            strips: vec![GenStrip {
                width_m: 1.0,
                chord_m: ref_m2,
                shape: vec![1.0, ahead_m],
                angle: vec![0.0, -1.0],
                mass_kg: 0.0,
            }],
        });
    }
    if unsteady {
        // The gust reaches each surface after it has passed the most forward one.
        let x_fin = f.x_ac();
        let x_body = ap.x_cg_m - ap.body.map_or(0.0, |b| b.2);
        let x_ref = if ap.body.is_some() {
            x_fin.min(x_body)
        } else {
            x_fin
        };
        groups[0].delay_s = (x_fin - x_ref) / v_tas;
        if ap.body.is_some() {
            groups[1].delay_s = (x_body - x_ref) / v_tas;
        }
    }
    let zero = vec![0.0; n];
    let z_root: Vec<f64> = s_pos.clone();
    let torque: Vec<f64> = (0..n).map(|k| x_ac[k] - x_ea[k]).collect();
    let outputs = vec![
        GenOutput {
            name: "n_y",
            unit: "g",
            kind: GenOutKind::CoordAcc {
                coord: 0,
                scale: 1.0 / G0,
            },
        },
        GenOutput {
            name: "yaw_accel",
            unit: "rad/s2",
            kind: GenOutKind::CoordAcc {
                coord: 1,
                scale: 1.0,
            },
        },
        GenOutput {
            name: "fin_shear",
            unit: "N",
            kind: GenOutKind::Strips {
                group: 0,
                lift_w: vec![1.0; n],
                mass_w: vec![1.0; n],
            },
        },
        GenOutput {
            name: "fin_bending",
            unit: "N m",
            kind: GenOutKind::Strips {
                group: 0,
                lift_w: z_root.clone(),
                mass_w: z_root,
            },
        },
        GenOutput {
            name: "fin_torque",
            unit: "N m",
            kind: GenOutKind::Strips {
                group: 0,
                lift_w: torque,
                mass_w: zero,
            },
        },
    ];
    gustdyn::build_general(&GenInputs {
        rho_kgm3: rho,
        v_tas_ms: v_tas,
        coords: vec![
            GenCoord {
                mass: ap.mass_kg,
                freq_hz: 0.0,
                zeta: 0.0,
            },
            GenCoord {
                mass: ap.izz_kgm2,
                freq_hz: 0.0,
                zeta: 0.0,
            },
        ],
        groups,
        outputs,
    })
}

/// One load quantity of the lateral gust at one speed point: the governing altitude and the critical
/// gradient distance, with the unsteady model and, for comparison, quasi-steady lift with the gust everywhere at once.
#[derive(Clone, Debug, PartialEq)]
pub struct LatChannel {
    pub altitude_m: f64,
    pub uref_fps: f64,
    pub fg: f64,
    pub result: gustdyn::ChannelResult,
    pub quasi_steady: gustdyn::ChannelResult,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LatRow {
    pub condition: String,
    pub mass_kg: f64,
    pub izz_kgm2: f64,
    /// "B", "C" or "D".
    pub label: String,
    pub v_eas_ms: f64,
    pub channels: Vec<LatChannel>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LatResult {
    pub clause_set: String,
    pub fg_sea_level: f64,
    pub zmo_m: f64,
    pub unsteady: bool,
    pub rows: Vec<LatRow>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

/// Mass of the items spread along the fin at each strip (kg), `None` when no item has a `spanwise` range on it.
fn fin_mass_per_strip(
    c: &Contract,
    cond: &Condition,
    fin: &crate::contract::Surface,
    fd: &FinData,
) -> Option<Vec<f64>> {
    let n = FIN_STRIPS;
    let eta: Vec<f64> = (0..n).map(|k| (k as f64 + 0.5) / n as f64).collect();
    let mut out = vec![0.0; n];
    let mut any = false;
    for &i in &cond.item_indices {
        let it = &c.mass.items[i];
        let Some(sp) = &it.spanwise else { continue };
        if sp.surface != fin.name {
            continue;
        }
        let ks: Vec<usize> = (0..n)
            .filter(|&k| eta[k] >= sp.eta_start && eta[k] <= sp.eta_end)
            .collect();
        if ks.is_empty() {
            continue;
        }
        let tot: f64 = ks.iter().map(|&k| fd.chord(eta[k])).sum();
        for &k in &ks {
            out[k] += it.mass_kg * fd.chord(eta[k]) / tot;
        }
        any = true;
    }
    any.then_some(out)
}

pub fn compute(c: &Contract) -> Result<LatResult, Vec<Issue>> {
    compute_with(c, true)
}

/// As [`compute`] with quasi-steady lift and no gust delay as the primary result.
pub fn compute_quasi_steady(c: &Contract) -> Result<LatResult, Vec<Issue>> {
    compute_with(c, false)
}

fn compute_with(c: &Contract, unsteady: bool) -> Result<LatResult, Vec<Issue>> {
    let vn = crate::vn25::compute(c)?;
    let Some(fin) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail) else {
        return Err(vec![err(
            "surfaces",
            "no vertical tail; the lateral gust loads act on it",
            "Add the vertical tail ([[surfaces]] with kind = \"vtail\").",
        )]);
    };
    let wings: Vec<&crate::contract::Surface> = c
        .surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .collect();
    let s_ref: f64 = wings.iter().map(|s| s.area_m2).sum();
    let mut issues = vec![warn(
        "gust",
        "the lateral gust analysis is a rigid sway and yaw model with a vertical tail loaded by two-dimensional indicial lift; roll coupling, fuselage and fin flexibility, three-dimensional unsteady aerodynamics and the round-the-clock gust are not modelled, so it is not a 25.341(a) means of compliance",
        "Run the full dynamic analysis of 25.341 with the flexible model before certification; use these values to size and to check that model.",
    )];
    let mut assumptions = vec![
        "Lateral gust: 25.341(a) vertical and lateral gusts have the same 1-cosine shape, gradient distances H from 30 to 350 ft, Uds = Uref Fg (H/350)^(1/6), Uref (0.5 Uref at VD) and Fg as the vertical gust; read from printed p. 428.".to_string(),
    ];
    let (zmo_m, zmo_ft, fg0) = flight_profile(c, &mut issues, &mut assumptions);
    let dir = c.directional.clone().unwrap_or_default();
    let a_fin = c
        .rudder
        .as_ref()
        .and_then(|r| r.cl_alpha_per_rad)
        .unwrap_or_else(|| helmbold_slope(fin.span_m * fin.span_m / fin.area_m2));
    let eta_v = dir.fin_dynamic_pressure_ratio.unwrap_or(1.0);
    let sidewash = dir.fin_sidewash_factor.unwrap_or(1.0);
    if dir.fin_dynamic_pressure_ratio.is_none() {
        assumptions.push("Vertical tail dynamic pressure ratio 1.0 (directional.fin_dynamic_pressure_ratio not given).".into());
    }
    if dir.fin_sidewash_factor.is_none() {
        assumptions.push("Sidewash factor 1.0 (directional.fin_sidewash_factor not given): no reduction of the flow angle at the fin, which is conservative for the fin load.".into());
    }
    if c.rudder.as_ref().and_then(|r| r.cl_alpha_per_rad).is_none() {
        assumptions.push(format!(
            "Fin lift-curve slope {a_fin:.3} per rad by the Helmbold formula for the fin aspect ratio (rudder.cl_alpha_per_rad not given)."
        ));
    }
    let ea = match fin.elastic_axis_frac {
        Some(x) => x,
        None => {
            assumptions.push(format!(
                "Fin elastic axis at {DEFAULT_ELASTIC_AXIS:.2} of chord (surface.elastic_axis_frac not given; estimated) for the torque."
            ));
            DEFAULT_ELASTIC_AXIS
        }
    };
    let mut fd = FinData {
        area_m2: fin.area_m2,
        height_m: fin.span_m,
        taper: fin.taper,
        sweep_le_rad: fin.sweep_le_deg.to_radians(),
        root_le_x_m: fin.root_le_m[0],
        a_per_rad: a_fin * eta_v * sidewash,
        elastic_axis_frac: ea,
        mass_per_strip_kg: None,
    };
    let b_wing = wings
        .iter()
        .map(|s| s.span_m)
        .fold(0.0_f64, f64::max)
        .max(1e-9);
    let mut alts = vec![0.0, c.speeds.design_altitude_m, zmo_m];
    alts.dedup_by(|x, y| (*x - *y).abs() < 1.0);
    let conds = conditions(c);
    let mut rows = Vec::new();
    let mut warned_mass = false;
    let mut warned_izz = false;
    let mut errors = Vec::new();
    for (diag, cond) in vn.diagrams.iter().zip(conds.iter()) {
        let x_cg = cond.cg_m[0];
        if fd.x_ac() <= x_cg {
            errors.push(err(
                "surfaces",
                format!(
                    "the vertical tail aerodynamic centre (x = {:.2} m) is not aft of the CG ({:.2} m) in '{}'",
                    fd.x_ac(),
                    x_cg,
                    cond.name
                ),
                "Check the vertical tail position and the mass CG; x points aft.",
            ));
            continue;
        }
        let izz = match dir.izz_kgm2 {
            Some(x) => x,
            None => {
                if !warned_izz {
                    warned_izz = true;
                    issues.push(warn(
                        "directional.izz_kgm2",
                        "not given: the yaw inertia is summed from the mass items (point masses plus any own inertia), which under-estimates it unless the items carry their own inertia and so over-states the yaw response",
                        "Give directional.izz_kgm2 from the mass properties model.",
                    ));
                }
                inertias(c, cond).1
            }
        };
        fd.mass_per_strip_kg = fin_mass_per_strip(c, cond, fin, &fd);
        if fd.mass_per_strip_kg.is_none() && !warned_mass {
            warned_mass = true;
            issues.push(warn(
                "mass.items",
                "no mass item is spread along the vertical tail (`spanwise` with the fin's surface name): the fin shear and bending moment have no inertia relief",
                "Give the fin structure a `spanwise` range on the vertical tail.",
            ));
        }
        let body = match (dir.body_side_force_per_rad, dir.body_cn_beta_per_rad) {
            (Some(cy), Some(cn)) if cy > 0.0 => Some((cy, s_ref, (cn * b_wing / cy).max(0.0))),
            (Some(cy), None) => Some((cy, s_ref, 0.0)),
            _ => None,
        };
        let ap = LatAirplane {
            mass_kg: cond.mass_kg,
            izz_kgm2: izz,
            x_cg_m: x_cg,
            fin: fd.clone(),
            body,
        };
        let find = |prefix: &str| {
            diag.points
                .iter()
                .find(|p| p.label == prefix && p.kind == PointKind::Gust)
        };
        for (label, prefix, scale) in [("B", "B+", 1.0), ("C", "C+", 1.0), ("D", "D+", 0.5)] {
            let Some(p) = find(prefix) else { continue };
            let mut best: Vec<Option<LatChannel>> = Vec::new();
            for &h in &alts {
                let iso = isa(h);
                let sigma = iso.density_kgm3 / crate::atmosphere::RHO0;
                let v_tas = p.v_eas_ms / sigma.sqrt();
                let uref = uref_fps(m_to_ft(h)) * scale;
                let fg = fg_at(fg0, m_to_ft(h), zmo_ft);
                let tune = |m: &Model| gustdyn::tune(m, v_tas, uref, fg, sigma, uds_fps);
                let main = tune(&build_model(&ap, iso.density_kgm3, v_tas, unsteady));
                let simple = tune(&build_model(&ap, iso.density_kgm3, v_tas, false));
                if best.is_empty() {
                    best = vec![None; main.len()];
                }
                for (i, (m, s)) in main.into_iter().zip(simple).enumerate() {
                    if best[i].as_ref().is_none_or(|b| m.peak() > b.result.peak()) {
                        best[i] = Some(LatChannel {
                            altitude_m: h,
                            uref_fps: uref,
                            fg,
                            result: m,
                            quasi_steady: s,
                        });
                    }
                }
            }
            rows.push(LatRow {
                condition: cond.name.clone(),
                mass_kg: cond.mass_kg,
                izz_kgm2: izz,
                label: label.into(),
                v_eas_ms: p.v_eas_ms,
                channels: best.into_iter().flatten().collect(),
            });
        }
    }
    if rows.is_empty() {
        return Err(errors);
    }
    issues.extend(errors);
    assumptions.push("Gradient distance scanned from 30 to 350 ft for each load quantity (5 ft steps, then 1 ft around the maximum); evaluated at sea level, the design altitude and Zmo. The gust is lateral, the response is the increment over level flight (no steady lateral load); the opposite gust gives the mirror image.".into());
    assumptions.push(format!(
        "Model: sway and yaw of the rigid airplane (Ixz and roll neglected), the vertical tail in {FIN_STRIPS} strips over its height with the whole-fin lift-curve slope spread in proportion to chord, constant speed. Unsteady lift (default) is the indicial Wagner and Kuessner lag of AC 25.341-1 para 7.4.2 as Jones' approximations ({:.3}/{:.4} and {:.3}/{:.4}, {:.2}/{:.2} and {:.2}/{:.2}) with the lag rates at the fin semi mean aerodynamic chord and the apparent mass, and the gust arrives at the fin after it passes the most forward lifting surface (AC 25.341-1 para 7.4.3).",
        WAGNER[0].0, WAGNER[0].1, WAGNER[1].0, WAGNER[1].1, KUESSNER[0].0, KUESSNER[0].1, KUESSNER[1].0, KUESSNER[1].1
    ));
    assumptions.push("Fin loads: net side force and bending moment about the fin root of the lift and the inertia of the `spanwise` fin items; torque is the aerodynamic side force of each strip about the elastic axis, summed (no sweep coupling and no apparent-mass or centre-of-pressure shift of unsteady lift). The yaw inertia and the fin and body aerodynamic factors come from `directional` where given.".into());
    assumptions.push("NOT modelled: roll and the roll-yaw coupling, fuselage and fin flexibility, rudder motion and stability augmentation (25.341(a)(7)), three-dimensional unsteady aerodynamics, sidewash lag, the round-the-clock and multi-axis gust (25.341(c)). 25.341 requires all significant degrees of freedom, so this is a preliminary analysis, not a means of compliance.".into());
    Ok(LatResult {
        clause_set: CLAUSE_SET.to_string(),
        fg_sea_level: fg0,
        zmo_m,
        unsteady,
        rows,
        assumptions,
        issues,
    })
}

pub fn to_json(r: &LatResult) -> String {
    use crate::contract::Severity;
    use serde_json::json;
    let v = json!({
        "clause_set": r.clause_set, "fg_sea_level": r.fg_sea_level, "zmo_m": r.zmo_m,
        "unsteady": r.unsteady,
        "assumptions": r.assumptions,
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "rows": r.rows.iter().map(|d| json!({
            "condition": d.condition, "mass_kg": d.mass_kg, "izz_kgm2": d.izz_kgm2,
            "point": d.label, "v_eas_ms": d.v_eas_ms,
            "clause": "25.341(a), lateral gust",
            "channels": d.channels.iter().map(|ch| json!({
                "quantity": ch.result.name, "unit": ch.result.unit,
                "altitude_m": ch.altitude_m, "uref_fps": ch.uref_fps, "fg": ch.fg,
                "critical_h_ft": ch.result.h_ft, "uds_fps": ch.result.uds_fps,
                "increment_max": ch.result.max, "increment_min": ch.result.min,
                "limit_increment": ch.result.peak(),
                "quasi_steady_critical_h_ft": ch.quasi_steady.h_ft,
                "quasi_steady_limit_increment": ch.quasi_steady.peak(),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gust25::{response_at_gradient, GustCase};
    use std::f64::consts::PI;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b} (tol {tol})");
    }

    fn airplane(x_root: f64, taper: f64, sweep_deg: f64) -> LatAirplane {
        LatAirplane {
            mass_kg: 20_000.0,
            izz_kgm2: 400_000.0,
            x_cg_m: 11.0,
            fin: FinData {
                area_m2: 20.0,
                height_m: 5.0,
                taper,
                sweep_le_rad: sweep_deg.to_radians(),
                root_le_x_m: x_root,
                a_per_rad: 3.2,
                elastic_axis_frac: 0.4,
                mass_per_strip_kg: None,
            },
            body: None,
        }
    }

    fn out(m: &Model, name: &str) -> usize {
        m.outputs.iter().position(|o| o.name == name).unwrap()
    }

    #[test]
    fn fin_at_the_cg_reduces_to_the_closed_form_heave_response() {
        // Rectangular fin of chord 4 m whose quarter chord is at the CG: no yaw coupling, so sway obeys
        // the heave equation of gust25 with the fin area and lift-curve slope.
        let ap = airplane(11.0 - 0.25 * 4.0, 1.0, 0.0);
        let model = build_model(&ap, 1.225, 150.0, false);
        let iso = isa(0.0);
        let gc = GustCase {
            mass_kg: ap.mass_kg,
            wing_area_m2: 20.0,
            a_per_rad: 3.2,
            v_eas_ms: 150.0,
            altitude_m: 0.0,
            uref_fps: 56.0,
            fg: 1.0,
        };
        assert!((iso.density_kgm3 - 1.225).abs() < 1e-3);
        for h in [30.0, 80.0, 200.0, 350.0] {
            let r = response_at_gradient(&gc, h);
            let pk = gustdyn::respond(&model, ft_to_m(r.uds_fps), 150.0, h);
            close(pk.max[out(&model, "n_y")], r.dn, 2e-3 * r.dn);
        }
    }

    #[test]
    fn sway_and_yaw_agree_with_a_direct_rk4_integration() {
        // Independent check: the 2-DOF equations integrated by hand for a rectangular fin 8 m behind the CG.
        let ap = airplane(19.0 - 0.25 * 4.0, 1.0, 0.0);
        let (rho, v, h_ft, uds) = (1.225, 150.0, 90.0, 9.0);
        let model = build_model(&ap, rho, v, false);
        let pk = gustdyn::respond(&model, uds, v, h_ft);
        let h = ft_to_m(h_ft);
        let kt = 0.5 * rho * v * ap.fin.a_per_rad * ap.fin.area_m2;
        let l = ap.x_cg_m - 19.0; // distance ahead of the CG, negative
        let f = |t: f64, x: [f64; 4]| -> ([f64; 4], f64) {
            let u = gustdyn::gust_u(uds, v, h, t);
            let force = kt * (u - x[1] - l * x[3] + v * x[2]);
            (
                [x[1], force / ap.mass_kg, x[3], force * l / ap.izz_kgm2],
                force,
            )
        };
        let t_end = 2.0 * h / v + 6.0;
        let n = 60_000;
        let dt = t_end / n as f64;
        let (mut x, mut best_n, mut best_f, mut worst_f) = ([0.0; 4], 0.0f64, 0.0f64, 0.0f64);
        for i in 0..n {
            let t = i as f64 * dt;
            let k1 = f(t, x).0;
            let xs = |k: &[f64; 4], s: f64| {
                let mut y = x;
                for j in 0..4 {
                    y[j] += s * k[j];
                }
                y
            };
            let k2 = f(t + dt / 2.0, xs(&k1, dt / 2.0)).0;
            let k3 = f(t + dt / 2.0, xs(&k2, dt / 2.0)).0;
            let k4 = f(t + dt, xs(&k3, dt)).0;
            for j in 0..4 {
                x[j] += dt / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
            }
            let (d, force) = f(t + dt, x);
            best_n = best_n.max(d[1] / G0);
            best_f = best_f.max(force);
            worst_f = worst_f.min(force);
        }
        close(pk.max[out(&model, "n_y")], best_n, 3e-3 * best_n);
        close(pk.max[out(&model, "fin_shear")], best_f, 3e-3 * best_f);
        close(
            pk.min[out(&model, "fin_shear")],
            worst_f,
            3e-3 * worst_f.abs(),
        );
    }

    #[test]
    fn fin_bending_is_the_shear_times_the_centroid_height_for_a_rectangular_fin() {
        // Uniform chord: the load is uniform in height, so the bending moment is shear x height/2.
        let ap = airplane(19.0 - 0.25 * 4.0, 1.0, 0.0);
        let model = build_model(&ap, 1.225, 150.0, false);
        let pk = gustdyn::respond(&model, 9.0, 150.0, 90.0);
        let (s, m) = (out(&model, "fin_shear"), out(&model, "fin_bending"));
        close(pk.max[m], pk.max[s] * 2.5, 1e-6 * pk.max[m].abs());
    }

    #[test]
    fn a_gust_delay_changes_the_phase_and_not_the_gain_or_the_peak() {
        let ap = airplane(19.0 - 0.25 * 4.0, 1.0, 0.0);
        let build = |delay: f64| {
            let mut m = build_model(&ap, 1.225, 150.0, false);
            // Same model, the single gust input delayed.
            m.set_delay_for_test(0, delay);
            m
        };
        let (m0, m1) = (build(0.0), build(0.07));
        let p0 = gustdyn::respond(&m0, 9.0, 150.0, 60.0);
        let p1 = gustdyn::respond(&m1, 9.0, 150.0, 60.0);
        close(p0.max[0], p1.max[0], 1e-3 * p0.max[0]); // sampled peaks differ by the time grid
        let w = 12.0;
        let (r0, r1) = (gustdyn::response(&m0, w)[0], gustdyn::response(&m1, w)[0]);
        close(r0.0.hypot(r0.1), r1.0.hypot(r1.1), 1e-9);
        let dphi = (r1.1.atan2(r1.0) - r0.1.atan2(r0.0)).rem_euclid(2.0 * PI);
        close(dphi, (2.0 * PI - w * 0.07).rem_euclid(2.0 * PI), 1e-9);
    }

    #[test]
    fn unsteady_lift_and_gust_delay_do_not_raise_the_fin_load_above_quasi_steady_much() {
        // Sanity bound: the quasi-steady, simultaneous-gust model is the conservative one for the fin load
        // of an airplane this heavy (the lag lowers the response), within the apparent-mass allowance.
        let ap = airplane(19.0 - 0.25 * 4.0, 1.0, 0.0);
        let qs = build_model(&ap, 1.225, 150.0, false);
        let us = build_model(&ap, 1.225, 150.0, true);
        let a = gustdyn::respond(&qs, 9.0, 150.0, 60.0);
        let b = gustdyn::respond(&us, 9.0, 150.0, 60.0);
        let s = out(&qs, "fin_shear");
        assert!(b.max[s] > 0.3 * a.max[s] && b.max[s] < 1.1 * a.max[s]);
    }
}
