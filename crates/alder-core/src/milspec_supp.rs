//! MIL-A-8863C(AS) supplemental cases that need no airplane geometry: 3.8 servicing variations, 3.11.3.3 free-flight
//! engagement conditions, 3.11.3.10 barricade engagement, 3.14.5.1 tail bumper landing load and 3.14.6 occupant load factor.
//!
//! Text and the pitching-velocity formula (Table I note (c), printed p. 15) were read from the page images.
//! `theta_dot_p = g / (1.69 V_TD) (L/W - 1)` with `V_TD` in knots (1.69 ft/s per knot) and `g = 32.2 ft/s^2`.
//!
//! ALDER does not know the barricade drag or the arresting forces (MIL-STD-2066, detail specification): those are inputs.
//! The Figure 9 strap loads are in [`crate::milspec_barricade`].

use crate::milspec_landing::{sink_speed, LandingType};

const FT: f64 = 0.3048;

/// One combination of the 3.8 servicing variations.
#[derive(Clone, Debug, PartialEq)]
pub struct Servicing {
    pub strut_pressure_pa: f64,
    pub oil_volume: f64,
    pub tire_pressure_pa: f64,
    pub label: String,
}

/// 3.8: every combination of +-15 % strut pressure (fully extended), +-15 % oil volume and +-20 % tire pressure.
pub fn servicing_matrix(strut_pa: f64, oil: f64, tire_pa: f64) -> Vec<Servicing> {
    let mut out = Vec::new();
    for sp in [-0.15, 0.15] {
        for so in [-0.15, 0.15] {
            for st in [-0.20, 0.20] {
                out.push(Servicing {
                    strut_pressure_pa: strut_pa * (1.0 + sp),
                    oil_volume: oil * (1.0 + so),
                    tire_pressure_pa: tire_pa * (1.0 + st),
                    label: format!(
                        "strut {:+.0} %, oil {:+.0} %, tire {:+.0} %",
                        sp * 100.0,
                        so * 100.0,
                        st * 100.0
                    ),
                });
            }
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Engagement {
    pub lift_over_weight: f64,
    pub touchdown_kn: f64,
    pub pitch_rate_rad_s: f64,
    pub obstruction_applies: bool,
}

/// Pitching velocity of Table I note (c), rad/s, nose up positive.
pub fn pitch_rate(v_td_kn: f64, l_over_w: f64) -> f64 {
    32.2 / (1.69 * v_td_kn) * (l_over_w - 1.0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct FreeFlight {
    pub mean_sink_fps: f64,
    pub sigma_fps: f64,
    pub touchdown_kn: f64,
    pub engaging_kn: f64,
    pub cases: Vec<Engagement>,
    pub notes: Vec<String>,
}

/// 3.11.3.3 for carrier landings of type (a): sinking speeds up to the mean, engaging speeds per 3.11.3.3(b), lift 1.0 W and 1.3 W.
pub fn free_flight(vpa_kn: f64) -> FreeFlight {
    let v_td = 1.05 * vpa_kn;
    let s = sink_speed(LandingType::CbA, v_td);
    let cases = [1.0, 1.3]
        .iter()
        .map(|&lw| Engagement {
            lift_over_weight: lw,
            touchdown_kn: v_td,
            pitch_rate_rad_s: pitch_rate(v_td, lw),
            obstruction_applies: lw < 1.2,
        })
        .collect();
    FreeFlight {
        mean_sink_fps: s.mean_fps,
        sigma_fps: s.sigma_fps,
        touchdown_kn: v_td,
        engaging_kn: v_td - 20.0,
        cases,
        notes: vec![
            "3.11.3.3(a): all sinking speeds of 3.11.3.1 below the mean, i.e. from 0 up to the mean value listed (type (a) landings).".into(),
            "3.11.3.3(b): for touchdown speeds below V_TD the engaging speeds are all values up to V_E = V_TD - 20 kn (the mean engaging speed of Table I); for touchdown speeds above V_TD, all values above V_E.".into(),
            "3.11.3.3(c): wing lift 1.0 W and, alternately, 1.3 W; at 1.3 W the obstruction run-over cases (3.11.3.7) need not apply.".into(),
            "Pitching velocity from Table I note (c) at the mean touchdown speed 1.05 V_PA; the pitch attitude (3.11.2, Table I note (a)) and the arresting forces (MIL-STD-2066) are not computed.".into(),
        ],
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Barricade {
    pub offset_m: f64,
    pub drag_n: f64,
    pub yaw_moment_nm: f64,
}

/// 3.11.3.10: the resultant acts in the plane of the straps with the drag component of your detail specification, on the
/// centreline and at off-centre distances up to 10 ft. The yaw moment is the drag times the offset from the centreline.
pub fn barricade(drag_n: f64) -> Vec<Barricade> {
    [0.0, 5.0 * FT, 10.0 * FT]
        .iter()
        .flat_map(|&e| {
            [e, -e]
                .into_iter()
                .take(if e == 0.0 { 1 } else { 2 })
                .map(move |o| Barricade {
                    offset_m: o,
                    drag_n,
                    yaw_moment_nm: drag_n * o,
                })
        })
        .collect()
}

/// 3.14.5.1 tail bumper landing: the vertical ground load of the 3.11 conditions with drag (0.4 for a skid or pad) and the 0.2 side load.
pub fn bumper_landing(vertical_n: f64, skid: bool) -> (f64, f64, f64) {
    (
        vertical_n,
        if skid { 0.4 * vertical_n } else { 0.0 },
        0.2 * vertical_n,
    )
}

/// 3.14.6: peak vertical seat load factor must not exceed 20. Returns the margin `20 - n`.
pub fn occupant_margin(n_seat: f64) -> f64 {
    20.0 - n_seat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servicing_has_eight_combinations() {
        let m = servicing_matrix(1000.0, 10.0, 500.0);
        assert_eq!(m.len(), 8);
        assert!(m.iter().any(|s| (s.strut_pressure_pa - 850.0).abs() < 1e-9
            && (s.tire_pressure_pa - 600.0).abs() < 1e-9));
    }

    #[test]
    fn pitch_rate_follows_note_c() {
        // 130 kn, L/W 1.3: 32.2 / (1.69 * 130) * 0.3
        assert!((pitch_rate(130.0, 1.3) - 32.2 / 219.7 * 0.3).abs() < 1e-12);
        assert_eq!(pitch_rate(130.0, 1.0), 0.0);
    }

    #[test]
    fn free_flight_uses_ve_and_both_lifts() {
        let f = free_flight(120.0);
        assert!((f.touchdown_kn - 126.0).abs() < 1e-9);
        assert!((f.engaging_kn - 106.0).abs() < 1e-9);
        assert_eq!(f.cases.len(), 2);
        assert!(f.cases[0].obstruction_applies && !f.cases[1].obstruction_applies);
    }

    #[test]
    fn barricade_offsets_are_symmetric_up_to_ten_feet() {
        let b = barricade(1.0e6);
        assert_eq!(b.len(), 5);
        assert!((b.iter().map(|x| x.offset_m).fold(0.0, f64::max) - 3.048).abs() < 1e-9);
        assert!(b.iter().map(|x| x.yaw_moment_nm).sum::<f64>().abs() < 1e-6);
    }

    #[test]
    fn bumper_and_occupant() {
        assert_eq!(bumper_landing(1000.0, true), (1000.0, 400.0, 200.0));
        assert_eq!(bumper_landing(1000.0, false).1, 0.0);
        assert_eq!(occupant_margin(18.0), 2.0);
    }
}
