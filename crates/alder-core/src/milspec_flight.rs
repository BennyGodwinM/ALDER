//! General flight clauses of MIL-A-8861B(AS) (Navy version): 3.1.7 pressurization, 3.1.12 tab
//! loads, 3.1.13 unsymmetrical horizontal tail loads and 3.3.3.8 direct side force control.
//! Text, formula and Figure 1 read from the page images (printed pp. 6, 8, 9).

use crate::contract::{Contract, Issue, Severity, SurfaceKind};
use crate::loading::conditions;
use crate::units::G0;
use crate::vn::VnResult;
use crate::wing::{balancing_tail_load, WingLoads};

/// 3.3.3.8: the side load factor not exceeded.
pub const NY_MAX: f64 = 3.0;

/// 3.1.7 limit pressure differentials: (what it is combined with, factor on the maximum
/// attainable pressure). The maximum attainable is the safety valve setting plus its tolerance.
pub fn pressurization(relief_pa: f64, tolerance_pa: f64) -> [(&'static str, f64); 3] {
    let max = relief_pa + tolerance_pa;
    [
        ("3.1.7a, with 1 g flight loads", 1.33 * max),
        (
            "3.1.7b, with flight loads (also zero differential with flight loads)",
            max,
        ),
        (
            "3.1.7c, with ground pressurization test equipment loads",
            1.33 * max,
        ),
    ]
}

/// 3.1.13 factor `x` for a V-n point: 0.5 at point A and the stall points, else 0.15.
pub fn unsymmetry_x(point: &str) -> f64 {
    if point == "A" || point == "G" {
        0.5
    } else {
        0.15
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TailRow {
    pub condition: String,
    pub point: String,
    pub v_eas_ms: f64,
    pub n: f64,
    pub x: f64,
    /// Balancing load on the whole tail, N, up positive; half of it on each side when symmetrical.
    pub total_n: f64,
    pub heavy_side_n: f64,
    pub light_side_n: f64,
}

/// 3.1.13 symmetrical flight and gust points: the balancing tail load split `(1 + x)` and `(1 - x)`.
pub fn unsymmetrical_tail(c: &Contract, vn: &VnResult, wing: &WingLoads) -> Vec<TailRow> {
    let conds = conditions(c);
    let mut rows = Vec::new();
    for d in &vn.diagrams {
        let Some(k) = conds.iter().find(|k| k.name == d.condition) else {
            continue;
        };
        for p in &d.points {
            let Some(total) =
                balancing_tail_load(c, wing.cm_ac, k.cg_m[0], k.mass_kg, p.n, p.v_eas_ms)
            else {
                continue;
            };
            let x = unsymmetry_x(&p.label);
            rows.push(TailRow {
                condition: d.condition.clone(),
                point: p.label.clone(),
                v_eas_ms: p.v_eas_ms,
                n: p.n,
                x,
                total_n: total,
                heavy_side_n: 0.5 * total * (1.0 + x),
                light_side_n: 0.5 * total * (1.0 - x),
            });
        }
    }
    rows
}

/// Figure 1 dimensions, m: `a` vertical tail height above the horizontal tail, `b` vertical tail
/// leading edge to horizontal tail leading edge at the plane of symmetry, `c` vertical tail chord
/// there.
#[derive(Clone, Copy, Debug)]
pub struct Figure1 {
    pub a_m: f64,
    pub b_m: f64,
    pub c_m: f64,
}

/// 3.1.13 rolling moment (N m) of the horizontal tail in sideslip, for the `+3B/C` and `-3B/C`
/// readings of the printed `12 A / bH +- 3 B / C - 0.4 gamma - 9`. `q_pa` dynamic pressure,
/// `area_m2`, `span_m` of the horizontal tail, sideslip and dihedral in degrees.
pub fn sideslip_rolling_moment(
    q_pa: f64,
    area_m2: f64,
    span_m: f64,
    beta_deg: f64,
    dihedral_deg: f64,
    f: Figure1,
) -> [f64; 2] {
    const PA_PER_PSF: f64 = 47.880_258_980_336;
    const M_PER_FT: f64 = 0.3048;
    const NM_PER_FTLB: f64 = 1.355_817_948_331_4;
    let base =
        q_pa / PA_PER_PSF * (area_m2 / (M_PER_FT * M_PER_FT)) * (span_m / M_PER_FT) * beta_deg
            / 2400.0;
    [1.0, -1.0].map(|s| {
        let bracket = 12.0 * f.a_m / span_m + s * 3.0 * f.b_m / f.c_m - 0.4 * dihedral_deg - 9.0;
        base * bracket * NM_PER_FTLB
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct SideForce {
    pub condition: String,
    /// Control force after limiting to `NY_MAX`, N.
    pub force_n: f64,
    pub limited: bool,
    /// At application, before the airplane yaws.
    pub ny_abrupt: f64,
    pub yaw_accel_rad_s2: f64,
    /// With the fin balancing the yawing moment.
    pub fin_n: f64,
    pub ny_balanced: f64,
}

/// 3.3.3.8: abrupt maximum direct side force `force_n` (toward +y) at `x_m`, per loading condition.
pub fn direct_side_force(c: &Contract, force_n: f64, x_m: f64) -> Result<Vec<SideForce>, Issue> {
    let fin = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Vtail)
        .ok_or_else(|| Issue {
            severity: Severity::Error,
            path: "surfaces".into(),
            message: "no vertical tail".into(),
            action: "Add it to [[surfaces]] with kind \"vtail\".".into(),
        })?;
    let x_fin = crate::tail::x_ac_vertical(fin).0;
    Ok(conditions(c)
        .iter()
        .map(|k| {
            let w = k.mass_kg * G0;
            let izz = c
                .directional
                .as_ref()
                .and_then(|d| d.izz_kgm2)
                .unwrap_or_else(|| crate::tail::inertias(c, k).1);
            let arm = k.cg_m[0] - x_m;
            let fin_arm = x_fin - k.cg_m[0];
            // The fin load that balances the control's yawing moment adds to the side force.
            let fin_per_n = if fin_arm > 0.0 { arm / fin_arm } else { 0.0 };
            let ny_per_n = (1.0_f64.max((1.0 + fin_per_n).abs())) / w;
            let f = force_n.min(NY_MAX / ny_per_n);
            SideForce {
                condition: k.name.clone(),
                force_n: f,
                limited: f < force_n,
                ny_abrupt: f / w,
                yaw_accel_rad_s2: f * arm / izz,
                fin_n: f * fin_per_n,
                ny_balanced: f * (1.0 + fin_per_n) / w,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressures() {
        let p = pressurization(50_000.0, 2_000.0);
        assert!((p[0].1 - 1.33 * 52_000.0).abs() < 1e-9 && p[1].1 == 52_000.0);
    }

    #[test]
    fn x_factor() {
        assert_eq!((unsymmetry_x("A"), unsymmetry_x("G")), (0.5, 0.5));
        assert_eq!(unsymmetry_x("D"), 0.15);
    }

    #[test]
    fn rolling_moment_by_hand() {
        // q 100 psf, S 50 ft2, b 12 ft, beta 10 deg, no dihedral, A = b, B = 0: bracket 3.
        let ft = 0.3048;
        let m = sideslip_rolling_moment(
            100.0 * 47.880_258_980_336,
            50.0 * ft * ft,
            12.0 * ft,
            10.0,
            0.0,
            Figure1 {
                a_m: 12.0 * ft,
                b_m: 0.0,
                c_m: 1.0,
            },
        );
        let want = 100.0 * 50.0 * 12.0 * 10.0 / 2400.0 * 3.0 * 1.355_817_948_331_4;
        assert!((m[0] - want).abs() < 1e-6 && (m[1] - want).abs() < 1e-6);
    }

    #[test]
    fn side_force_yaw_acceleration_takes_a_given_izz() {
        let mut c: Contract = toml::from_str(include_str!(
            "../../../examples/transport_far25_lateral.toml"
        ))
        .unwrap();
        c.directional.as_mut().unwrap().izz_kgm2 = Some(500_000.0);
        let r = direct_side_force(&c, 1000.0, 0.0).unwrap();
        let cg_x = conditions(&c)[0].cg_m[0];
        assert!((r[0].yaw_accel_rad_s2 - 1000.0 * cg_x / 500_000.0).abs() < 1e-12);
    }

    #[test]
    fn side_force_is_capped_at_ny_three() {
        let c: Contract =
            toml::from_str(include_str!("../../../examples/light_twin_gear_far23.toml")).unwrap();
        let r = direct_side_force(&c, 1e9, 0.0).unwrap();
        for s in r {
            assert!(s.limited);
            assert!(s.ny_abrupt <= NY_MAX + 1e-9 && s.ny_balanced.abs() <= NY_MAX + 1e-9);
        }
    }
}
