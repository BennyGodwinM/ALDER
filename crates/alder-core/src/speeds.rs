//! Design speed checks of 14 CFR 23.335 and 25.335(a)-(c), and the lower manoeuvring load factors of
//! 23.337(c) / 25.337(d). Read from the rendered printed pages of the 1 Jan 2017 edition (Part 23
//! p. 219, Part 25 pp. 426-428).
//!
//! The upset manoeuvre of 23.335(b)(4)(i) / 25.335(b)(1) and the atmospheric margin of 25.335(b)(2) are
//! not computed: the speed increase is your value (`speeds.upset_speed_increase_ms`).

use crate::contract::{Category, Contract, Issue};
use crate::units::G0;
use crate::vn::{err, warn};

/// Minimum Mach margin between MC and MD: 23.335(b)(4)(ii)-(iii); 0.07 for commuter and transport
/// airplanes (25.335(b)(2)), 0.05 for the other categories.
pub const MACH_MARGIN_HIGH: f64 = 0.07;
/// The smallest margin of 25.335(b)(2), and of 23.335(b)(4) for normal, utility and acrobatic.
pub const MACH_MARGIN_LOW: f64 = 0.05;

/// The manoeuvring load factors `(n_pos, n_neg)` after `[lower_load_factors]` (23.337(c), 25.337(d));
/// `n_neg` is negative. Only values smaller in magnitude than the regulation's are taken.
pub fn lower_factors(c: &Contract, n_pos: f64, n_neg: f64, issues: &mut Vec<Issue>) -> (f64, f64) {
    let Some(l) = &c.lower_load_factors else {
        return (n_pos, n_neg);
    };
    let pos = l.n_pos.min(n_pos);
    let neg = l.n_neg.map_or(n_neg, |x| x.max(n_neg));
    if pos < n_pos || neg > n_neg {
        issues.push(warn(
            "lower_load_factors",
            format!(
                "manoeuvring load factors {pos:.2} / {neg:.2} instead of {n_pos:.2} / {n_neg:.2} (23.337(c), 25.337(d)): {}",
                l.justification
            ),
            "Show that the design feature makes it impossible to exceed these values in flight.",
        ));
    }
    (pos, neg)
}

/// VA of 23.335(c) / 25.335(c): not less than `VS1 sqrt(n)` at the design weight, and need not exceed VC.
/// Checks the declared `speeds.va_eas_ms`.
pub fn check_va(c: &Contract, vs1: f64, n: f64, part: &str, issues: &mut Vec<Issue>) {
    let Some(va) = c.speeds.va_eas_ms else {
        return;
    };
    let need = (vs1 * n.sqrt()).min(c.speeds.vc_eas_ms);
    if va + 1e-9 < need {
        issues.push(err(
            "speeds.va_eas_ms",
            format!(
                "VA {va:.1} m/s is below {need:.1} m/s (VS sqrt(n) at the design weight, not above VC; {part}.335(c))"
            ),
            "Raise VA, or remove it so ALDER uses the computed point A.",
        ));
    }
}

/// True when the margin of 23.335(b)(4) is shown, so that (b)(1) and (2) need not be met.
pub fn part23_margin_shown(c: &Contract, issues: &mut Vec<Issue>) -> bool {
    let s = &c.speeds;
    let (Some(mc), Some(md), Some(upset)) = (s.mc, s.md, s.upset_speed_increase_ms) else {
        return false;
    };
    let need = if c.aircraft.category == Category::Commuter {
        MACH_MARGIN_HIGH
    } else {
        MACH_MARGIN_LOW
    };
    let shown = md - mc + 1e-9 >= need && s.vd_eas_ms - s.vc_eas_ms + 1e-9 >= upset;
    if shown {
        issues.push(warn(
            "speeds.vd_eas_ms",
            format!(
                "23.335(b)(4) margin shown (VD - VC >= {upset:.1} m/s, MD - MC = {:.3}): 23.335(b)(1)-(2) need not be met",
                md - mc
            ),
            "Keep the upset analysis with the loads report.",
        ));
    } else {
        issues.push(err(
            "speeds.md",
            format!(
                "the 23.335(b)(4) margin is not met: VD - VC = {:.1} m/s against an upset increase of {upset:.1} m/s, MD - MC = {:.3} against {need}",
                s.vd_eas_ms - s.vc_eas_ms,
                md - mc
            ),
            "Raise VD / MD, or meet 23.335(b)(1)-(2) and remove the upset value.",
        ));
    }
    shown
}

/// The VC and VD checks of 25.335(a)(3) and (b) (VC against VB is done with the gust points).
pub fn part25_dive_margin(c: &Contract, issues: &mut Vec<Issue>) {
    let s = &c.speeds;
    let (vc, vd) = (s.vc_eas_ms, s.vd_eas_ms);
    match (vc <= 0.8 * vd + 1e-9, s.upset_speed_increase_ms) {
        (true, _) => {}
        (false, Some(u)) if vd - vc + 1e-9 >= u => issues.push(warn(
            "speeds.vd_eas_ms",
            format!(
                "VC > 0.8 VD: the margin {:.1} m/s covers your upset increase of {u:.1} m/s (25.335(b)(1)); the atmospheric margin of (b)(2) is yours to show",
                vd - vc
            ),
            "Show the 25.335(b)(2) margin.",
        )),
        (false, Some(u)) => issues.push(err(
            "speeds.vd_eas_ms",
            format!(
                "VC is above 0.8 VD and VD - VC = {:.1} m/s is less than the upset increase of {u:.1} m/s (25.335(b)(1))",
                vd - vc
            ),
            "Raise VD or lower VC.",
        )),
        (false, None) => issues.push(warn(
            "speeds.vd_eas_ms",
            format!(
                "VC {vc:.1} m/s is above 0.8 VD = {:.1} m/s: the speed margin of 25.335(b)(1)-(2) is not shown",
                0.8 * vd
            ),
            "Give speeds.upset_speed_increase_ms from the upset analysis, or raise VD.",
        )),
    }
    if let (Some(mc), Some(md)) = (s.mc, s.md) {
        let m = md - mc;
        if m + 1e-9 < MACH_MARGIN_LOW {
            issues.push(err(
                "speeds.md",
                format!("MD - MC = {m:.3} is below the {MACH_MARGIN_LOW} that 25.335(b)(2) never allows to go under"),
                "Raise MD or lower MC.",
            ));
        } else if m + 1e-9 < MACH_MARGIN_HIGH {
            issues.push(warn(
                "speeds.md",
                format!("MD - MC = {m:.3} is below 0.07: 25.335(b)(2) needs a rational analysis for a lower margin"),
                "Document the analysis, including the effects of automatic systems.",
            ));
        }
    }
}

/// Stalling speed with flaps retracted at `mass_kg` (m/s EAS).
pub fn stall_speed_clean(mass_kg: f64, area_m2: f64, cl_max: f64) -> f64 {
    (2.0 * mass_kg * G0 / (crate::atmosphere::RHO0 * area_m2 * cl_max)).sqrt()
}
