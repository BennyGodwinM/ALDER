//! MIL-A-8863C(AS) 3.11.3.10 barricade engagement: wing leading-edge strap loads of Figure 9, Navy version.
//!
//! Clause text and Figures 8 and 9 were read from the page images (printed pp. 21, 23, 24). Figure 9 shows equal-labelled
//! loads `Ps` normal to the leading edge at a 4 ft engaging strap spacing, measured along the leading edge. The figure
//! gives no magnitudes: the drag component comes from the detail specification.
//!
//! ALDER assumptions (not in the specification): every strap carries the same `Ps`; the whole ultimate drag force is
//! reacted by the wing leading-edge straps (none by fuselage, nose, gear or tails); the straps lie in the wing plane
//! (no dihedral or vertical component); the first strap bears at the inboard station you give; symmetrical, centred
//! engagement. The yaw moment of an off-centre engagement is in [`crate::milspec_supp::barricade`].

/// Figure 9: engaging strap spacing, 4 ft.
pub const STRAP_SPACING_M: f64 = 4.0 * 0.3048;

#[derive(Clone, Copy, Debug)]
pub struct Input {
    /// Ultimate drag force of the detail specification, N.
    pub drag_n: f64,
    /// Leading-edge sweep, degrees.
    pub sweep_le_deg: f64,
    pub span_m: f64,
    /// Spanwise station of the first (innermost) strap, m, normally the fuselage side.
    pub inboard_m: f64,
    /// Straps per wing when you assume bunching or cut straps; `None` takes the number at 4 ft spacing.
    pub straps_per_side: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StrapLoads {
    pub straps_per_side: u32,
    /// Strap spanwise stations (right wing; the left mirrors it), empty when the number was given.
    pub stations_m: Vec<f64>,
    /// Load on each strap, normal to the leading edge.
    pub ps_n: f64,
    /// Aft and inboard components of one strap load.
    pub aft_n: f64,
    pub inboard_n: f64,
}

pub fn strap_loads(i: &Input) -> Result<StrapLoads, String> {
    if !(i.drag_n.is_finite() && i.drag_n > 0.0) {
        return Err("the ultimate drag force must be positive".into());
    }
    if !(i.sweep_le_deg.is_finite() && i.sweep_le_deg.abs() < 80.0) {
        return Err("the leading-edge sweep must be between -80 and 80 degrees".into());
    }
    // the strap list grows with the span, so a span in mm must not be accepted
    if !(i.span_m > 0.0 && i.span_m <= 200.0) {
        return Err("the span must be above 0 and at most 200 m".into());
    }
    if !(i.inboard_m.is_finite() && i.inboard_m >= 0.0 && i.inboard_m < 0.5 * i.span_m) {
        return Err("the first strap station must be between 0 and the semi-span".into());
    }
    let cos = i.sweep_le_deg.to_radians().cos();
    let sin = i.sweep_le_deg.to_radians().sin();
    let along = (0.5 * i.span_m - i.inboard_m) / cos;
    let fit = (along / STRAP_SPACING_M + 1e-9).floor() as u32 + 1;
    let (n, stations) = match i.straps_per_side {
        Some(0) => return Err("at least one strap per side".into()),
        Some(n) => (n, Vec::new()),
        None => (
            fit,
            (0..fit)
                .map(|k| i.inboard_m + f64::from(k) * STRAP_SPACING_M * cos)
                .collect(),
        ),
    };
    let ps = i.drag_n / (2.0 * f64::from(n) * cos);
    Ok(StrapLoads {
        straps_per_side: n,
        stations_m: stations,
        ps_n: ps,
        aft_n: ps * cos,
        inboard_n: ps * sin,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_sharing_recovers_the_drag() {
        // Span 12 m, first strap at 1 m, 45 degrees: along-edge length 5 / cos 45 = 7.07 m, 6 straps.
        let r = strap_loads(&Input {
            drag_n: 600_000.0,
            sweep_le_deg: 45.0,
            span_m: 12.0,
            inboard_m: 1.0,
            straps_per_side: None,
        })
        .unwrap();
        assert_eq!(r.straps_per_side, 6);
        assert!((r.aft_n - 50_000.0).abs() < 1e-6);
        assert!((r.ps_n - 50_000.0 * 2.0_f64.sqrt()).abs() < 1e-6);
        assert!((r.inboard_n - 50_000.0).abs() < 1e-6);
        assert!((r.stations_m[1] - (1.0 + STRAP_SPACING_M / 2.0_f64.sqrt())).abs() < 1e-9);
        assert!(*r.stations_m.last().unwrap() <= 6.0);
        assert!((2.0 * f64::from(r.straps_per_side) * r.aft_n - 600_000.0).abs() < 1e-6);
    }

    #[test]
    fn bunching_and_bad_input() {
        let mut i = Input {
            drag_n: 1000.0,
            sweep_le_deg: 0.0,
            span_m: 10.0,
            inboard_m: 0.0,
            straps_per_side: Some(2),
        };
        let r = strap_loads(&i).unwrap();
        assert_eq!(r.ps_n, 250.0);
        assert!(r.stations_m.is_empty());
        i.inboard_m = 6.0;
        assert!(strap_loads(&i).is_err());
    }
}
