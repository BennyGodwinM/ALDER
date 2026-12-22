//! Fastened joints of the preliminary box check: fastener shear, bearing, edge shear-out and net
//! section, from the shear flows and direct stresses of the box section.
//!
//! The load sharing and the stress areas are those of NASA TM X-73305 (Astronautic Structures
//! Manual, volume I), section B1.1.1, read from the page images: fasteners share the load equally,
//! friction and eccentricity are ignored, shear is uniform over the shank, bearing stress acts over
//! diameter times thickness, tension over the net area and compression over the gross area. Edge
//! distance and pitch limits of the same section are checked by the contract validator. The shear-out
//! check `P / (2 t (e - d/2))` is the usual textbook form and is NOT verified against a printed page.
//! The fitting factor is 14 CFR 23.625(a) and 25.625(a) (1.15).

use crate::contract::{BoxJoint, JointElement, JointKind};
use crate::wingbox::{margin, Allowables, BoxCheck};
use std::f64::consts::PI;

/// Default fitting factor of 14 CFR 23.625(a) and 25.625(a).
pub const FITTING_FACTOR: f64 = 1.15;

/// Limit-load state of the section at one joint: the direct stress (positive tension) and the shear
/// flow in the joined element, the element thickness and, for a cap, its area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointLoad {
    pub sigma_pa: f64,
    pub shear_flow_n_per_m: f64,
    pub element_thickness_m: f64,
    pub cap_area_m2: f64,
}

/// Load on the most loaded fastener at limit load (N), before the fitting factor.
pub fn fastener_load(j: &BoxJoint, l: &JointLoad) -> f64 {
    let n_line = match (j.element, j.kind) {
        (JointElement::UpperCap | JointElement::LowerCap, _) => {
            return l.sigma_pa.abs() * l.cap_area_m2 / f64::from(j.fasteners.unwrap_or(1));
        }
        (JointElement::UpperSkin | JointElement::LowerSkin, JointKind::Splice) => {
            (l.sigma_pa * l.element_thickness_m).hypot(l.shear_flow_n_per_m)
        }
        _ => l.shear_flow_n_per_m.abs(),
    };
    n_line * j.pitch_m.unwrap_or(0.0) / f64::from(j.rows.unwrap_or(1))
}

/// Checks of one joint for one limit load state. `ult` is the ultimate factor and `sheet` the
/// material of the joined element. The case name is filled in by the caller.
pub fn check_joint(j: &BoxJoint, l: &JointLoad, sheet: &Allowables, ult: f64) -> Vec<BoxCheck> {
    let element = format!("joint {}", j.name);
    let ff = j.fitting_factor.unwrap_or(FITTING_FACTOR);
    let p_lim = fastener_load(j, l) * ff;
    let p_ult = p_lim * ult;
    let d = j.fastener_diameter_m;
    let hole = j.hole_diameter_m.unwrap_or(d);
    let t = j.sheet_thickness_m.unwrap_or(l.element_thickness_m);
    let planes = f64::from(j.shear_planes.unwrap_or(1));
    let shank = PI * d * d / 4.0;
    let mut out = Vec::new();
    let mut push = |check: &str, mode: &str, applied: f64, allow: f64, method: &str| {
        out.push(BoxCheck {
            element: element.clone(),
            check: check.to_string(),
            mode: mode.to_string(),
            applied_pa: applied.abs(),
            allowable_pa: allow,
            margin: margin(allow, applied),
            case: String::new(),
            method: method.to_string(),
        })
    };
    push(
        "fastener shear",
        "shear",
        p_ult / (planes * shank),
        j.fastener_shear_n / shank,
        "P / (planes x shank area) against the fastener's single-shear allowable; equal load sharing (NASA TM X-73305 B1.1.1); includes the fitting factor",
    );
    push(
        "bearing",
        "bearing",
        p_ult / (d * t),
        j.bearing_ultimate_pa,
        "P / (d t) against the ultimate bearing allowable (NASA TM X-73305 B1.1.1); includes the fitting factor",
    );
    if let Some(fbry) = j.bearing_yield_pa {
        push(
            "bearing yield at limit",
            "bearing",
            p_lim / (d * t),
            fbry,
            "P / (d t) at limit load against the bearing yield allowable; includes the fitting factor",
        );
    }
    push(
        "shear-out",
        "shear",
        p_ult / (2.0 * t * (j.edge_distance_m - 0.5 * hole)),
        sheet.fsu,
        "P / (2 t (e - d/2)) against the sheet Fsu (textbook form, not verified against a printed page)",
    );

    // Net section of the joined member.
    let tension = l.sigma_pa > 0.0;
    match (j.element, j.kind) {
        (JointElement::UpperCap | JointElement::LowerCap, _) => {
            if tension {
                let net = l.cap_area_m2 - f64::from(j.rows.unwrap_or(1)) * hole * t;
                let gross = l.sigma_pa * ult * ff;
                push(
                    "net section tension",
                    "tension",
                    gross * l.cap_area_m2 / net,
                    sheet.ftu,
                    "cap load over the area less the holes in one cross-section (NASA TM X-73305 B1.1.1), against Ftu",
                );
            }
        }
        (element, kind) => {
            let pitch = j.pitch_m.unwrap_or(0.0);
            let ratio = pitch / ((pitch - hole) * t);
            if tension
                && kind == JointKind::Splice
                && matches!(element, JointElement::UpperSkin | JointElement::LowerSkin)
            {
                push(
                    "net section tension",
                    "tension",
                    l.sigma_pa * l.element_thickness_m * ult * ff * ratio,
                    sheet.ftu,
                    "direct load per pitch over (pitch - hole) t at the first row (NASA TM X-73305 B1.1.1), against Ftu",
                );
            }
            push(
                "net section shear",
                "shear",
                l.shear_flow_n_per_m.abs() * ult * ff * ratio,
                sheet.fsu,
                "shear flow times pitch over (pitch - hole) t, against Fsu",
            );
        }
    }
    out
}
