//! Tail boxes of `alder box`: the box checks of [`crate::wingbox`] on the horizontal and vertical
//! tail, loaded by the cases of [`crate::tail`].
//!
//! The tail loads give each surface's total force, not its spread along the span, so ALDER spreads
//! it with Schrenk's approximation (the mean of the chord and elliptic distributions, O. Schrenk,
//! NACA TM 948, 1940, as the wing loads do). The torque about the elastic axis depends on where the
//! force acts along the chord, which the tail cases do not give either: each case is run at every
//! `cp_chord_fracs` entry (default 0.25 and 0.50 of the chord, **estimated**: the aerodynamic centre
//! and an aft position for control-surface loads). The surface's own weight is ignored (no inertia
//! relief).

use crate::contract::{Contract, Issue, Severity, Surface, SurfaceKind, TailBox};
use crate::tail::TailLoads;
use crate::wing::Resultant;
use crate::wingbox::{evaluate, issue, BoxInput, BoxResult};
use std::f64::consts::PI;

/// Chordwise positions of the tail force tried when the contract gives none (estimated).
pub const DEFAULT_CP_FRACS: [f64; 2] = [0.25, 0.5];
/// Elastic axis used when the surface gives none, fraction of chord (estimated).
pub const DEFAULT_EA_FRAC: f64 = 0.4;
const N: usize = 400;

/// Length from the root to the tip that one box runs along: half the span for the horizontal tail,
/// the whole height for the fin.
pub fn box_span(s: &Surface) -> f64 {
    if s.kind == SurfaceKind::Vtail {
        s.span_m
    } else {
        0.5 * s.span_m
    }
}

/// Resultant at span fraction `eta` of a force `f` on one side (horizontal tail) or on the fin,
/// spread by Schrenk's approximation and acting at `cp` of the local chord, with moments about the
/// swept elastic axis `ea` in the same convention as the wing loads.
pub fn station_load(s: &Surface, f: f64, cp: f64, ea: f64, eta: f64) -> Resultant {
    let span = box_span(s);
    let cr = 2.0 * s.area_m2 / (s.span_m * (1.0 + s.taper));
    let chord = |y: f64| cr * (1.0 - (1.0 - s.taper) * y / span);
    let side_area = 0.5 * cr * (1.0 + s.taper) * span;
    let tan_le = s.sweep_le_deg.to_radians().tan();
    let x_at = |y: f64, frac: f64| y * tan_le + frac * chord(y);
    let w = |y: f64| {
        0.5 * (chord(y) / side_area
            + 4.0 / (PI * span) * (1.0 - (y / span).powi(2)).max(0.0).sqrt())
    };
    let y0 = eta.clamp(0.0, 1.0) * span;
    let (mut v, mut mx, mut my) = (0.0, 0.0, 0.0);
    // Midpoint rule from the station to the tip.
    let dy = (span - y0) / N as f64;
    for k in 0..N {
        let y = y0 + (k as f64 + 0.5) * dy;
        let df = f * w(y) * dy;
        v += df;
        mx += df * (y - y0);
        my -= df * (x_at(y, cp) - x_at(y0, ea));
    }
    // Unit vector along the elastic axis.
    let slope = (x_at(span, ea) - x_at(0.0, ea)) / span;
    let norm = slope.hypot(1.0);
    let (tx, ty) = (slope / norm, 1.0 / norm);
    Resultant {
        shear_n: v,
        mx_nm: mx,
        my_nm: my,
        bending_nm: mx * ty - my * tx,
        torsion_nm: mx * tx + my * ty,
    }
}

/// The force one box carries in a tail case: the more heavily loaded side of the horizontal tail
/// (23.427, 25.427; half of a symmetric load), or the whole fin load.
fn box_force(kind: SurfaceKind, total: f64, side_loaded: f64) -> f64 {
    if kind == SurfaceKind::Vtail {
        total
    } else {
        let half = 0.5 * total.abs();
        half.max(side_loaded.abs()).copysign(total)
    }
}

/// Margins of one tail box from the tail cases.
pub fn compute(
    c: &Contract,
    b: &TailBox,
    tail: &TailLoads,
    ultimate_factor: f64,
) -> Result<BoxResult, Vec<Issue>> {
    let path = "tail_boxes";
    let Some(s) = c
        .surfaces
        .iter()
        .find(|s| s.name == b.surface && matches!(s.kind, SurfaceKind::Htail | SurfaceKind::Vtail))
    else {
        return Err(vec![issue(
            Severity::Error,
            path,
            format!(
                "'{}' is not a horizontal or vertical tail surface",
                b.surface
            ),
            "Name an htail or vtail from [[surfaces]].",
        )]);
    };
    let cases: Vec<_> = tail.cases.iter().filter(|k| k.surface == s.name).collect();
    if cases.is_empty() {
        return Err(vec![issue(
            Severity::Error,
            path,
            format!("no tail load cases for '{}'", s.name),
            "Check `alder tail`: the fin needs the data for its gust or manoeuvre cases.",
        )]);
    }
    let ea = s.elastic_axis_frac.unwrap_or(DEFAULT_EA_FRAC);
    let fracs: Vec<f64> = b
        .cp_chord_fracs
        .clone()
        .unwrap_or_else(|| DEFAULT_CP_FRACS.to_vec());
    let mut assumptions = vec![
        "Tail force spread along the span by Schrenk's approximation (NACA TM 948); the surface's own inertia relief is ignored.".to_string(),
        format!(
            "Each tail case is run with the force at {} of the local chord{}.",
            fracs.iter().map(|f| format!("{f:.2}")).collect::<Vec<_>>().join(" and "),
            if b.cp_chord_fracs.is_none() { " (estimated: aerodynamic centre and an aft position for control-surface loads)" } else { "" }
        ),
    ];
    if s.elastic_axis_frac.is_none() {
        assumptions.push(format!(
            "Elastic axis at {DEFAULT_EA_FRAC} of the chord (estimated); give surfaces.elastic_axis_frac."
        ));
    }
    if s.kind == SurfaceKind::Vtail {
        assumptions.push("On the fin, 'upper' means the right-hand (+y) side and 'lower' the left. Loads that a high-mounted horizontal tail puts into the fin (T-tail) are not included.".to_string());
    } else {
        assumptions.push(
            "The box carries the more heavily loaded side (half of a symmetric load).".to_string(),
        );
    }
    let box_path = format!("{path}[{}]", s.name);
    evaluate(
        c,
        BoxInput {
            surface: &s.name,
            path: &box_path,
            materials: [&b.cap_material, &b.skin_material, &b.web_material],
            sections: &b.sections,
            span_m: box_span(s),
            ultimate_factor,
            assumptions,
        },
        |eta| {
            let mut out = Vec::with_capacity(cases.len() * fracs.len());
            for k in &cases {
                let f = box_force(s.kind, k.total_n, k.side_loaded_n);
                for &cp in &fracs {
                    out.push((
                        format!("{} (force at {cp:.2}c)", k.label),
                        station_load(s, f, cp, ea, eta),
                    ));
                }
            }
            out
        },
    )
}

/// Every tail box of the contract, or the issues of the first one that cannot be computed.
pub fn compute_all(
    c: &Contract,
    tail: &TailLoads,
    ultimate_factor: f64,
) -> Result<Vec<BoxResult>, Vec<Issue>> {
    c.tail_boxes
        .iter()
        .map(|b| compute(c, b, tail, ultimate_factor))
        .collect()
}
