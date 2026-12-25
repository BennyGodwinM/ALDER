//! Simplified design load criteria of Appendix A to Part 23 (A23.1 to A23.11): load factors, minimum
//! design speeds, symmetrical and unsymmetrical flight conditions, supplementary engine-mount
//! conditions and the total tail surface loads. `alder controls` gives the loadings of the movable
//! pieces; this module gives the rest.
//!
//! Every value was read from the printed pages of the 1 Jan 2017 edition of 14 CFR (govinfo PDF pp.
//! 164-174, printed pp. 340-350), rendered as images. Figures A1 and A2 (gust load factors n3 and n4)
//! are graphs without equations: [`FIGURE_A1`] and [`FIGURE_A2`] are **digitised** from the page
//! images at 300 dpi (read to about 0.01 in n/n1), not regulation text.
//!
//! Where the print is ambiguous, the reading used is stated in the result:
//! * Figure A3 prints the VD relief as "1.4 sqrt(n1)/3.8 VC min"; it is read as
//!   `1.4 sqrt(n1/3.8) VC min` (the literal form would put VD below VC).
//! * A23.9(c)(3) says "75 percent of the positive maneuvering wing loading"; the wing loading is
//!   taken with the 1.05 factor of A23.7(e)(1).
//!
//! 23.301(d): when Appendix A is used, the whole appendix replaces 23.321 to 23.459.
//!
//! CS-23 Amendment 4 Appendix A (PDF pp. 140-149, AMC A23.1 p. 198) was compared page by page. It
//! differs in Figures A1 and A2, which are another drawing ([`FIGURE_A1_CS23`], [`FIGURE_A2_CS23`]),
//! in A23.9(d)(2), which has two engine torque conditions, and in the aspect ratio of the vertical
//! tail (AMC A23.1: `h^2 / 2S`). The weight limit is printed as 2,722 kg.

use crate::atmosphere::RHO0;
use crate::contract::{
    Category, CertBasis, Contract, ControlKind, Issue, PropulsorKind, Severity, Surface,
    SurfaceKind,
};
use crate::controls::average_loading_psf;
use crate::loading::{conditions, full_load_first, Condition};
use crate::units::*;

const KG_PER_LB: f64 = 0.453_592_37;

/// Positions `n1 W/S` (lb/ft2) at which Figures A1 and A2 were read.
pub const FIGURE_X: [f64; 21] = [
    5.6, 7.5, 12.5, 17.5, 22.5, 27.5, 32.5, 37.5, 42.5, 47.5, 52.5, 57.5, 62.5, 67.5, 72.5, 77.5,
    82.5, 87.5, 92.5, 97.5, 102.5,
];

/// Figure A1, `n3 / n1`, **digitised**: one row per [`FIGURE_X`] position, one column per
/// `K = VC selected / VC min` = 1.0, 1.1, 1.2, 1.3, 1.4, 1.5. A curve ends where it meets 1.0.
pub const FIGURE_A1: [[f64; 6]; 21] = [
    [1.311, 1.426, 1.548, 1.646, 1.759, 1.864],
    [1.250, 1.349, 1.462, 1.560, 1.656, 1.765],
    [1.131, 1.211, 1.299, 1.386, 1.489, 1.567],
    [1.055, 1.131, 1.212, 1.292, 1.370, 1.458],
    [1.000, 1.085, 1.156, 1.241, 1.298, 1.383],
    [1.000, 1.051, 1.119, 1.193, 1.248, 1.334],
    [1.000, 1.024, 1.082, 1.156, 1.210, 1.292],
    [1.000, 1.000, 1.055, 1.127, 1.179, 1.257],
    [1.000, 1.000, 1.033, 1.103, 1.154, 1.230],
    [1.000, 1.000, 1.012, 1.082, 1.131, 1.205],
    [1.000, 1.000, 1.000, 1.062, 1.110, 1.185],
    [1.000, 1.000, 1.000, 1.043, 1.090, 1.163],
    [1.000, 1.000, 1.000, 1.026, 1.073, 1.138],
    [1.000, 1.000, 1.000, 1.000, 1.055, 1.123],
    [1.000, 1.000, 1.000, 1.000, 1.038, 1.102],
    [1.000, 1.000, 1.000, 1.000, 1.024, 1.084],
    [1.000, 1.000, 1.000, 1.000, 1.000, 1.069],
    [1.000, 1.000, 1.000, 1.000, 1.000, 1.053],
    [1.000, 1.000, 1.000, 1.000, 1.000, 1.038],
    [1.000, 1.000, 1.000, 1.000, 1.000, 1.025],
    [1.000, 1.000, 1.000, 1.000, 1.000, 1.009],
];

/// Figure A2, the magnitude of `n4 / n1` (the chart is negative), **digitised**, laid out as
/// [`FIGURE_A1`]. A curve ends where it meets 0.5 (`n4 = n2`).
pub const FIGURE_A2: [[f64; 6]; 21] = [
    [0.787, 0.882, 0.992, 1.087, 1.213, 1.321],
    [0.721, 0.812, 0.912, 1.001, 1.115, 1.209],
    [0.615, 0.695, 0.777, 0.869, 0.943, 1.028],
    [0.540, 0.623, 0.695, 0.773, 0.844, 0.924],
    [0.500, 0.565, 0.632, 0.707, 0.776, 0.854],
    [0.500, 0.526, 0.598, 0.664, 0.726, 0.800],
    [0.500, 0.500, 0.562, 0.627, 0.688, 0.754],
    [0.500, 0.500, 0.533, 0.596, 0.657, 0.720],
    [0.500, 0.500, 0.505, 0.569, 0.629, 0.694],
    [0.500, 0.500, 0.500, 0.547, 0.610, 0.669],
    [0.500, 0.500, 0.500, 0.527, 0.590, 0.649],
    [0.500, 0.500, 0.500, 0.505, 0.573, 0.628],
    [0.500, 0.500, 0.500, 0.500, 0.556, 0.610],
    [0.500, 0.500, 0.500, 0.500, 0.542, 0.592],
    [0.500, 0.500, 0.500, 0.500, 0.525, 0.573],
    [0.500, 0.500, 0.500, 0.500, 0.507, 0.557],
    [0.500, 0.500, 0.500, 0.500, 0.500, 0.541],
    [0.500, 0.500, 0.500, 0.500, 0.500, 0.525],
    [0.500, 0.500, 0.500, 0.500, 0.500, 0.507],
    [0.500, 0.500, 0.500, 0.500, 0.500, 0.500],
    [0.500, 0.500, 0.500, 0.500, 0.500, 0.500],
];

/// CS-23 Figure A1, `n3 / n1`, **digitised** from the 640 x 365 pixel chart in CS-23 Amendment 4
/// (read to about 0.01), laid out as [`FIGURE_A1`]. It differs from the 14 CFR drawing by up to
/// 0.05. The chart has one grid column too many between 60 and 80 on the `n1 W/S` axis; the reading
/// there takes the grid lines as counted from the left, which gives the larger load factor.
pub const FIGURE_A1_CS23: [[f64; 6]; 21] = [
    [1.334, 1.422, 1.548, 1.631, 1.734, 1.834],
    [1.275, 1.359, 1.472, 1.550, 1.619, 1.716],
    [1.156, 1.231, 1.319, 1.419, 1.481, 1.556],
    [1.069, 1.150, 1.231, 1.325, 1.387, 1.462],
    [1.012, 1.087, 1.163, 1.254, 1.325, 1.394],
    [1.000, 1.050, 1.113, 1.200, 1.281, 1.350],
    [1.000, 1.019, 1.069, 1.156, 1.250, 1.312],
    [1.000, 1.000, 1.044, 1.131, 1.219, 1.275],
    [1.000, 1.000, 1.025, 1.106, 1.188, 1.244],
    [1.000, 1.000, 1.012, 1.081, 1.156, 1.219],
    [1.000, 1.000, 1.000, 1.062, 1.137, 1.194],
    [1.000, 1.000, 1.000, 1.044, 1.113, 1.169],
    [1.000, 1.000, 1.000, 1.031, 1.094, 1.144],
    [1.000, 1.000, 1.000, 1.019, 1.069, 1.128],
    [1.000, 1.000, 1.000, 1.000, 1.050, 1.106],
    [1.000, 1.000, 1.000, 1.000, 1.038, 1.094],
    [1.000, 1.000, 1.000, 1.000, 1.000, 1.062],
    [1.000, 1.000, 1.000, 1.000, 1.000, 1.044],
    [1.000, 1.000, 1.000, 1.000, 1.000, 1.038],
    [1.000, 1.000, 1.000, 1.000, 1.000, 1.025],
    [1.000, 1.000, 1.000, 1.000, 1.000, 1.006],
];

/// CS-23 Figure A2, the magnitude of `n4 / n1`, **digitised** as [`FIGURE_A1_CS23`]. It differs from
/// the 14 CFR drawing by up to 0.06, mostly towards larger values.
pub const FIGURE_A2_CS23: [[f64; 6]; 21] = [
    [0.793, 0.912, 1.027, 1.125, 1.204, 1.310],
    [0.734, 0.850, 0.953, 1.044, 1.109, 1.212],
    [0.619, 0.725, 0.825, 0.912, 0.975, 1.069],
    [0.544, 0.631, 0.731, 0.825, 0.890, 0.981],
    [0.500, 0.569, 0.662, 0.750, 0.819, 0.912],
    [0.500, 0.525, 0.606, 0.694, 0.769, 0.856],
    [0.500, 0.500, 0.556, 0.650, 0.725, 0.806],
    [0.500, 0.500, 0.525, 0.613, 0.688, 0.762],
    [0.500, 0.500, 0.500, 0.581, 0.656, 0.731],
    [0.500, 0.500, 0.500, 0.556, 0.629, 0.694],
    [0.500, 0.500, 0.500, 0.537, 0.600, 0.662],
    [0.500, 0.500, 0.500, 0.519, 0.581, 0.637],
    [0.500, 0.500, 0.500, 0.500, 0.556, 0.619],
    [0.500, 0.500, 0.500, 0.500, 0.544, 0.594],
    [0.500, 0.500, 0.500, 0.500, 0.531, 0.581],
    [0.500, 0.500, 0.500, 0.500, 0.512, 0.562],
    [0.500, 0.500, 0.500, 0.500, 0.500, 0.531],
    [0.500, 0.500, 0.500, 0.500, 0.500, 0.519],
    [0.500, 0.500, 0.500, 0.500, 0.500, 0.500],
    [0.500, 0.500, 0.500, 0.500, 0.500, 0.500],
    [0.500, 0.500, 0.500, 0.500, 0.500, 0.500],
];

/// Linear interpolation in `x` and `K`. `None` outside the chart (`x < 5`, `K` outside 1.0..1.5);
/// between 5 and the first reading the first reading is used, beyond the last the last.
fn chart(table: &[[f64; 6]; 21], x: f64, k: f64) -> Option<f64> {
    if x < 5.0 || !(1.0 - 1e-9..=1.5 + 1e-9).contains(&k) {
        return None;
    }
    let j = (((k - 1.0) / 0.1).floor().max(0.0) as usize).min(4);
    let fk = ((k - 1.0) / 0.1 - j as f64).clamp(0.0, 1.0);
    let at = |i: usize| table[i][j] * (1.0 - fk) + table[i][j + 1] * fk;
    let xc = x.clamp(FIGURE_X[0], FIGURE_X[20]);
    let i = (1..21).find(|&i| xc <= FIGURE_X[i]).unwrap_or(20);
    let f = (xc - FIGURE_X[i - 1]) / (FIGURE_X[i] - FIGURE_X[i - 1]);
    Some(at(i - 1) * (1.0 - f) + at(i) * f)
}

/// `n3 / n1` of Figure A1 (digitised).
pub fn figure_a1(x: f64, k: f64) -> Option<f64> {
    chart(&FIGURE_A1, x, k)
}

/// Magnitude of `n4 / n1` of Figure A2 (digitised).
pub fn figure_a2(x: f64, k: f64) -> Option<f64> {
    chart(&FIGURE_A2, x, k)
}

/// `n3 / n1` of CS-23 Figure A1 (digitised).
pub fn figure_a1_cs23(x: f64, k: f64) -> Option<f64> {
    chart(&FIGURE_A1_CS23, x, k)
}

/// Magnitude of `n4 / n1` of CS-23 Figure A2 (digitised).
pub fn figure_a2_cs23(x: f64, k: f64) -> Option<f64> {
    chart(&FIGURE_A2_CS23, x, k)
}

/// Positive manoeuvring factor `n1` of Table 1.
pub fn n1(cat: Category) -> f64 {
    match cat {
        Category::GaUtility => 4.4,
        Category::GaAerobatic => 6.0,
        _ => 3.8,
    }
}

/// Minimum design speeds of Figure A3, m/s EAS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinSpeeds {
    pub va_ms: f64,
    pub vc_ms: f64,
    pub vd_ms: f64,
    pub vf_ms: f64,
}

/// Figure A3 (A23.7(e)(2)) with `x = n1 W/S` in lb/ft2 and speeds in knots: VA min = 15 sqrt(x) (need
/// not exceed the VC used), VC min = 17 sqrt(x) (need not exceed 0.9 VH), VD min = 24 sqrt(x) (need not
/// exceed 1.4 sqrt(n1/3.8) VC min), VF min = 11 sqrt(x).
pub fn min_speeds(n1: f64, x: f64, vc_used_ms: f64, vh_ms: Option<f64>) -> MinSpeeds {
    let r = x.sqrt() * MS_PER_KT;
    let vc = vh_ms.map_or(17.0 * r, |vh| (17.0 * r).min(0.9 * vh));
    MinSpeeds {
        va_ms: (15.0 * r).min(vc_used_ms),
        vc_ms: vc,
        vd_ms: (24.0 * r).min(1.4 * (n1 / 3.8).sqrt() * vc),
        vf_ms: 11.0 * r,
    }
}

/// Mean aerodynamic chord and the streamwise position of its quarter point.
fn mac_ac(s: &Surface) -> (f64, f64) {
    let (x, mac) = crate::tail::x_ac_horizontal(s);
    (mac, x)
}

/// Applicability of Appendix A (A23.1, printed p. 340): maximum weight 6,000 lb or less, a single
/// non-turbine engine, a main wing nearer the CG than the empennage, wing quarter-chord sweep at most 15
/// degrees, trailing-edge controls, wing aspect ratio at most 7, horizontal tail aspect ratio at most 4,
/// horizontal tail volume coefficient at least 0.34, vertical tail aspect ratio at most 2 and area at
/// most 10 percent of the wing, and none of the configurations of A23.1(b). Returns the reasons it does
/// not apply (empty when it does). Symmetrical tail airfoils (A23.1(a)(10)), delta planforms, slats, wing
/// tip devices, T, V and cruciform tails are not visible in the contract and are not checked.
pub fn misfits(c: &Contract) -> Vec<String> {
    let mut why = Vec::new();
    // CS-23 A23.1 prints the limit as 2,722 kg (6,000 lb).
    let cs23 = c.aircraft.cert_basis == CertBasis::Cs23;
    let too_heavy = if cs23 {
        c.aircraft.mtow_kg > 2722.0
    } else {
        c.aircraft.mtow_kg / KG_PER_LB > 6000.0
    };
    if too_heavy {
        why.push(if cs23 {
            format!(
                "maximum weight {:.0} kg exceeds 2,722 kg",
                c.aircraft.mtow_kg
            )
        } else {
            format!(
                "maximum weight {:.0} lb exceeds 6,000 lb",
                c.aircraft.mtow_kg / KG_PER_LB
            )
        });
    }
    if c.propulsion.len() != 1
        || !matches!(
            c.propulsion[0].kind,
            PropulsorKind::Piston | PropulsorKind::Electric
        )
    {
        why.push("not a single engine excluding turbine powerplants".to_string());
    }
    if c.surfaces.iter().any(|s| s.kind == SurfaceKind::Canard) {
        why.push("canard arrangement (A23.1(b)(1))".to_string());
    }
    if c.surfaces
        .iter()
        .filter(|s| s.kind == SurfaceKind::Wing)
        .count()
        > 1
    {
        why.push("more than one wing: tandem or biplane (A23.1(b)(1), (2))".to_string());
    }
    if let Some(layout) = &c.aircraft.layout {
        let l = format!("_{}_", layout.to_ascii_lowercase().replace(['-', ' '], "_"));
        let words = [
            "canard",
            "tandem",
            "tailless",
            "biplane",
            "t_tail",
            "v_tail",
            "cruciform",
            "delta",
        ];
        if words.iter().any(|w| l.contains(&format!("_{w}_"))) {
            why.push(format!(
                "aircraft.layout '{layout}' is excluded by A23.1(b)"
            ));
        }
    }
    if c.surfaces
        .iter()
        .any(|s| s.fin_above_m2.is_some() || s.fin_below_m2.is_some())
    {
        why.push("outboard fins (A23.1(b)(5))".to_string());
    }
    if !c.control_surfaces.is_empty()
        && !c
            .control_surfaces
            .iter()
            .any(|s| matches!(s.kind, ControlKind::Aileron | ControlKind::Flap))
    {
        why.push("no aileron or flap on the wing (A23.1(a)(4))".to_string());
    }
    let wing = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing);
    let htail = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail);
    let vtail = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail);
    match wing {
        None => why.push("no wing".to_string()),
        Some(w) => {
            let ar = w.span_m * w.span_m / w.area_m2;
            if ar > 7.0 {
                why.push(format!("wing aspect ratio {ar:.2} exceeds 7"));
            }
            let l = w.taper;
            let tan_c4 =
                w.sweep_le_deg.to_radians().tan() - 4.0 / ar * 0.25 * (1.0 - l) / (1.0 + l);
            if tan_c4.atan().to_degrees().abs() > 15.0 {
                why.push(format!(
                    "wing quarter-chord sweep {:.1} degrees exceeds 15",
                    tan_c4.atan().to_degrees()
                ));
            }
        }
    }
    match htail {
        None => why.push("no horizontal tail".to_string()),
        Some(h) => {
            let ar = h.span_m * h.span_m / h.area_m2;
            if ar > 4.0 {
                why.push(format!("horizontal tail aspect ratio {ar:.2} exceeds 4"));
            }
        }
    }
    if let (Some(w), Some(h)) = (wing, htail) {
        let (mac, x_w) = mac_ac(w);
        let (_, x_h) = mac_ac(h);
        let vh = h.area_m2 * (x_h - x_w) / (w.area_m2 * mac);
        if vh < 0.34 {
            why.push(format!(
                "horizontal tail volume coefficient {vh:.2} is below 0.34 (arm between the mean-chord quarter points)"
            ));
        }
        if let Some(full) = full_load_first(c).first() {
            if (x_w - full.cg_m[0]).abs() >= (x_h - full.cg_m[0]).abs() {
                why.push(
                    "the wing is not nearer the CG than the horizontal tail (A23.1(a)(2))"
                        .to_string(),
                );
            }
        }
    }
    match (vtail, wing) {
        (Some(v), Some(w)) => {
            // AMC A23.1 of CS-23 halves the aspect ratio of the fin (h^2 / 2S).
            let ar = v.span_m * v.span_m / v.area_m2 / if cs23 { 2.0 } else { 1.0 };
            if ar > 2.0 {
                why.push(format!("vertical tail aspect ratio {ar:.2} exceeds 2"));
            }
            if v.area_m2 > 0.1 * w.area_m2 {
                why.push(format!(
                    "vertical tail area is {:.1} percent of the wing area (limit 10)",
                    100.0 * v.area_m2 / w.area_m2
                ));
            }
        }
        (None, _) => why.push("no vertical tail".to_string()),
        _ => {}
    }
    if !matches!(
        c.aircraft.category,
        Category::GaNormal | Category::GaUtility | Category::GaAerobatic
    ) {
        why.push(
            "category is not normal, utility or acrobatic (Table 1 has no other column)"
                .to_string(),
        );
    }
    why
}

/// One flight condition of Figure A4 (or a flaps-down condition of Table 1).
#[derive(Clone, Debug, PartialEq)]
pub struct FlightCondition {
    pub label: &'static str,
    pub clause: String,
    pub v_eas_ms: f64,
    pub n: f64,
    /// Wing aerodynamic load normal to the relative wind, N, positive up (A23.7(e)(1)).
    pub wing_airload_n: f64,
    /// Components of the wing load normal to and along the zero-lift line, N (estimate, needs
    /// `aero.cl_alpha_per_rad`). Chordwise is positive forward.
    pub normal_n: Option<f64>,
    pub chordwise_n: Option<f64>,
}

/// Load factors and conditions at one weight.
#[derive(Clone, Debug, PartialEq)]
pub struct WeightCase {
    pub name: String,
    pub mass_kg: f64,
    /// `n1 W/S`, lb/ft2.
    pub n1_ws_psf: f64,
    pub min_speeds: MinSpeeds,
    /// `VC selected / VC min`, at least 1.
    pub k: f64,
    /// Gust load factors of Figures A1 and A2 (digitised); `None` outside the charts.
    pub n3: Option<f64>,
    pub n4: Option<f64>,
}

/// A23.9(c)(2): 100 percent of the condition A wing load on one side, less on the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unsymmetrical {
    pub other_fraction: f64,
    pub loaded_side_n: f64,
    pub other_side_n: f64,
    /// Rolling moment of the difference about the plane of symmetry, taken at the planform's mean
    /// chord station (estimate), N m.
    pub rolling_moment_nm: f64,
}

/// A23.9(c)(3), (4): 75 percent of the positive manoeuvring wing load on both sides with the wing
/// torsion from aileron displacement.
#[derive(Clone, Debug, PartialEq)]
pub struct AileronTorsion {
    pub per_side_n: f64,
    pub delta_p_deg: f64,
    pub delta_a_deg: f64,
    pub delta_b_deg: f64,
    pub k: f64,
    /// "VC" or "VD".
    pub critical_speed: &'static str,
    pub v_eas_ms: f64,
    /// Up and down aileron deflection (degrees) used.
    pub delta_deg: f64,
    pub cm_basic: f64,
    /// Wing torsion of one semi-wing about the aerodynamic centre, N m (negative nose down).
    pub torsion_up_side_nm: f64,
    pub torsion_down_side_nm: f64,
}

/// Total load on a tail surface (A23.11(c)(1), Table 2 and Figure A5).
#[derive(Clone, Debug, PartialEq)]
pub struct TailSurfaceLoad {
    pub surface: String,
    pub vertical: bool,
    /// Average surface loading, Pa, with the Table 2 speed factor.
    pub w_pa: f64,
    /// Load on the whole surface, N (up and down, or right and left).
    pub load_n: f64,
    /// Horizontal tail only: unsymmetrical loading, one side and the other (N).
    pub unsymmetrical_n: Option<[f64; 2]>,
}

/// Chordwise pressure of Figure A7 on a stabilizer-and-elevator or fin-and-rudder section, Pa. All
/// values are positive in the direction of `w`.
#[derive(Clone, Debug, PartialEq)]
pub struct ChordwiseLoad {
    pub surface: String,
    /// Control chord over total chord.
    pub e: f64,
    /// Centre of pressure aft of the leading edge over the chord.
    pub d: f64,
    pub p1_pa: f64,
    pub p2_pa: f64,
}

/// A23.11(c)(1)(iv): the load over the leading 10 percent of the chord raised by 50 percent with the
/// total kept, applied to the most severe case (centre of pressure at the leading edge end).
#[derive(Clone, Debug, PartialEq)]
pub struct LeadingEdgeLoad {
    pub surface: String,
    /// Pressure at the leading edge and at 10 percent chord, after the increase, Pa.
    pub p_le_pa: f64,
    pub p_10_pa: f64,
    /// Factor on the Figure A7 pressures aft of 10 percent chord.
    pub aft_factor: f64,
}

/// A23.9(d)(2), (3): supplementary engine-mount conditions.
#[derive(Clone, Debug, PartialEq)]
pub struct EngineSupplement {
    pub engine: String,
    /// Vertical load on the mount at n1, N (with the torque).
    pub vertical_n: f64,
    pub torque_factor: Option<f64>,
    /// Limit torque, N m (METO power and speed).
    pub torque_nm: Option<f64>,
    pub side_factor: f64,
    pub side_n: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppendixALoads {
    pub n1: f64,
    pub n2: f64,
    /// Flaps-down factors of Table 1 (`0.5 n1` and zero).
    pub n_flap: [f64; 2],
    /// Wing `CNA` used for conditions A and G.
    pub cna: [f64; 2],
    pub weights: Vec<WeightCase>,
    pub conditions: Vec<FlightCondition>,
    pub unsymmetrical: Unsymmetrical,
    pub aileron: Option<AileronTorsion>,
    /// Factor of the Table 2 note on the tail loadings.
    pub speed_factor: f64,
    pub tail: Vec<TailSurfaceLoad>,
    pub chordwise: Vec<ChordwiseLoad>,
    pub leading_edge: Vec<LeadingEdgeLoad>,
    /// A23.9(c)(1): the vertical surface load the aft fuselage-to-wing attachment takes, N.
    pub aft_attachment_side_n: Option<f64>,
    pub engines: Vec<EngineSupplement>,
    pub assumptions: Vec<String>,
    pub not_computed: Vec<String>,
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

fn weight_case(
    c: &Contract,
    name: String,
    cond_mass: f64,
    s_m2: f64,
    n1: f64,
    issues: &mut Vec<Issue>,
) -> WeightCase {
    let x = n1 * cond_mass * G0 / s_m2 / PA_PER_PSF;
    let m = min_speeds(n1, x, c.speeds.vc_eas_ms, c.speeds.vh_eas_ms);
    let k = (c.speeds.vc_eas_ms / m.vc_ms).max(1.0);
    let cs23 = c.aircraft.cert_basis == CertBasis::Cs23;
    let (r3, r4) = if cs23 {
        (figure_a1_cs23(x, k), figure_a2_cs23(x, k))
    } else {
        (figure_a1(x, k), figure_a2(x, k))
    };
    let n3 = r3.map(|r| r * n1);
    let n4 = r4.map(|r| -r * n1);
    // The two drawings of the charts differ; say so where the other one asks for more.
    if cs23 {
        for (figure, what, sign, here, us) in [
            ("A1", "n3", 1.0, r3, figure_a1(x, k)),
            ("A2", "n4", -1.0, r4, figure_a2(x, k)),
        ] {
            if let (Some(here), Some(us)) = (here, us) {
                if us > here + 0.01 {
                    issues.push(issue(
                        Severity::Warning,
                        "aircraft.cert_basis",
                        format!(
                            "{name}: CS-23 Figure {figure} gives {what} = {:.2}; the drawing of the US rule gives {:.2}. The CS-23 value is used",
                            sign * here * n1,
                            sign * us * n1
                        ),
                        "Take the larger one if the airplane is also certified to the US rule.",
                    ));
                }
            }
        }
    }
    if n3.is_none() || n4.is_none() {
        issues.push(issue(
            Severity::Error,
            "speeds.vc_eas_ms",
            format!("{name}: n1 W/S = {x:.1} lb/ft2 and K = VC/VC min = {k:.2} are outside Figures A1 and A2 (n1 W/S from 5, K from 1.0 to 1.5); n3 and n4 are not computed"),
            "Reduce VC toward VC min, or use the rational gust loads of `alder vn` instead of Appendix A.",
        ));
    }
    WeightCase {
        name,
        mass_kg: cond_mass,
        n1_ws_psf: x,
        min_speeds: m,
        k,
        n3,
        n4,
    }
}

/// Compute the Appendix A loads. `cylinders` sets the piston torque factor of A23.9(d)(2).
pub fn compute(c: &Contract, cylinders: Option<u32>) -> Result<AppendixALoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, cylinders))
}

fn compute_rules(c: &Contract, cylinders: Option<u32>) -> Result<AppendixALoads, Vec<Issue>> {
    if !c.aircraft.cert_basis.is_part23() {
        return Err(vec![issue(
            Severity::Error,
            "aircraft.cert_basis",
            "the simplified criteria of Appendix A are in the normal-category rules (far23, cs23) only; the transport rules (far25, cs25) have no such appendix",
            "Use cert_basis = \"far23\" or \"cs23\".",
        )]);
    }
    let cs23 = c.aircraft.cert_basis == CertBasis::Cs23;
    let why = misfits(c);
    if !why.is_empty() {
        return Err(vec![issue(
            Severity::Error,
            "aircraft",
            format!(
                "Appendix A to Part 23 does not apply (A23.1): {}",
                why.join("; ")
            ),
            "Use the rational loads of `alder vn`, `alder loads` and `alder tail`.",
        )]);
    }
    let wing = c
        .surfaces
        .iter()
        .find(|s| s.kind == SurfaceKind::Wing)
        .expect("checked by misfits");
    let conds: Vec<Condition> = conditions(c);
    if conds.is_empty() {
        return Err(vec![issue(
            Severity::Error,
            "mass.items",
            "no mass",
            "Add [[mass.items]].",
        )]);
    }
    let mut issues = Vec::new();
    let sp = &c.speeds;
    let cat = c.aircraft.category;
    let s_m2 = wing.area_m2;
    let n1 = n1(cat);
    let n2 = -0.5 * n1;
    let w_n = c.aircraft.mtow_kg * G0;
    let acro = cat == Category::GaAerobatic;

    let mut weights = vec![weight_case(
        c,
        "design weight".to_string(),
        c.aircraft.mtow_kg,
        s_m2,
        n1,
        &mut issues,
    )];
    let light = conds
        .iter()
        .min_by(|a, b| a.mass_kg.total_cmp(&b.mass_kg))
        .expect("not empty");
    if light.mass_kg < 0.999 * c.aircraft.mtow_kg {
        weights.push(weight_case(
            c,
            format!("lightest loading '{}'", light.name),
            light.mass_kg,
            s_m2,
            n1,
            &mut issues,
        ));
    }
    let m = weights[0].min_speeds;
    let va_sel = sp.va_eas_ms.unwrap_or(sp.vs1_eas_ms * n1.sqrt());
    let vd = sp.vd_eas_ms;
    for (name, have, min) in [
        ("va_eas_ms", sp.va_eas_ms, m.va_ms),
        ("vc_eas_ms", Some(sp.vc_eas_ms), m.vc_ms),
        ("vd_eas_ms", Some(vd), m.vd_ms),
        ("vf_eas_ms", sp.vf_eas_ms, m.vf_ms),
    ] {
        if let Some(v) = have {
            if v + 1e-6 < min {
                issues.push(issue(
                    Severity::Error,
                    &format!("speeds.{name}"),
                    format!("{v:.1} m/s is below the minimum {min:.1} m/s of Figure A3"),
                    "Raise the design speed (A23.7(e)(2)).",
                ));
            }
        }
    }

    let aero = c.aero.as_ref();
    let cna = [
        aero.map_or(1.35, |a| a.cl_max_clean),
        -aero.and_then(|a| a.cl_max_neg).map_or(1.35, f64::abs),
    ];
    let slope = aero.map(|a| a.cl_alpha_per_rad);
    let ws_pa = w_n / s_m2;
    let cond = |label: &'static str, clause: &'static str, v: f64, n: f64| {
        let l = if n >= 0.0 { 1.05 } else { 1.0 } * n * w_n;
        let q = 0.5 * RHO0 * v * v;
        let alpha = slope.map(|a| l / (q * s_m2) / a);
        FlightCondition {
            label,
            clause: clause.to_string(),
            v_eas_ms: v,
            n,
            wing_airload_n: l,
            normal_n: alpha.map(|al| l * al.cos()),
            chordwise_n: alpha.map(|al| l * al.sin()),
        }
    };
    let stall_speed = |n: f64, cl: f64| (2.0 * n.abs() * ws_pa / (RHO0 * cl.abs())).sqrt();
    let mut list = vec![cond("A", "A23.9(b)(1)(ii)", stall_speed(n1, cna[0]), n1)];
    if let Some(n3) = weights[0].n3 {
        if n3 > n1 + 1e-9 {
            list.push(cond("C", "A23.9(b)(1)(iii), Figure A1", sp.vc_eas_ms, n3));
        }
    }
    list.push(cond("D", "A23.9(b)(1)(i)", vd, n1));
    list.push(cond("E", "A23.9(b)(1)(i)", vd, n2));
    if let Some(n4) = weights[0].n4 {
        if n4 < n2 - 1e-9 {
            list.push(cond("F", "A23.9(b)(1)(iii), Figure A2", sp.vc_eas_ms, n4));
        }
    }
    list.push(cond("G", "A23.9(b)(1)(ii)", stall_speed(n2, cna[1]), n2));
    let n_flap = [0.5 * n1, 0.0];
    let flapped = sp.vf_eas_ms.is_some()
        || c.control_surfaces
            .iter()
            .any(|s| s.kind == ControlKind::Flap);
    let mut not_computed = Vec::new();
    if flapped {
        let vf = sp.vf_eas_ms.unwrap_or(m.vf_ms);
        list.push(cond(
            "flaps down, 0.5 n1",
            "A23.9(b)(2), Table 1",
            vf,
            n_flap[0],
        ));
        list.push(cond(
            "flaps down, zero (flap part of the wing only)",
            "A23.9(b)(2), Table 1",
            vf,
            n_flap[1],
        ));
    } else {
        not_computed.push("A23.9(b)(2) flap conditions: no flap control surface and no speeds.vf_eas_ms, so the airplane is taken to have no flaps.".to_string());
    }

    // A23.9(c)(2).
    let half_a = 0.5 * 1.05 * n1 * w_n;
    let other = if acro { 0.6 } else { 0.7 };
    let y_mac = wing.span_m / 6.0 * (1.0 + 2.0 * wing.taper) / (1.0 + wing.taper);
    let unsymmetrical = Unsymmetrical {
        other_fraction: other,
        loaded_side_n: half_a,
        other_side_n: other * half_a,
        rolling_moment_nm: (1.0 - other) * half_a * y_mac,
    };

    // A23.9(c)(3), (4).
    let cm = wing
        .cm_ac
        .or_else(|| wing.airfoil.as_deref().and_then(crate::wing::naca4_cm_ac));
    let aileron = match (&c.aileron, cm) {
        (Some(a), Some(cm)) => {
            let dp = 2.0 * a.max_deflection_va_deg.unwrap_or(a.max_deflection_deg);
            let va = va_sel.min(sp.vc_eas_ms);
            let da = va / sp.vc_eas_ms * dp;
            let db = 0.5 * va / vd * dp;
            let k = (cm - 0.01 * db / 2.0) * vd * vd
                / ((cm - 0.01 * da / 2.0) * sp.vc_eas_ms * sp.vc_eas_ms);
            let (speed, v, delta) = if k < 1.0 {
                ("VC", sp.vc_eas_ms, da / 2.0)
            } else {
                ("VD", vd, db / 2.0)
            };
            // Integral of the chord squared between two fractions of the semi-span.
            let half = wing.span_m / 2.0;
            let cr = 2.0 * s_m2 / (wing.span_m * (1.0 + wing.taper));
            let c2 = |e0: f64, e1: f64| {
                let f = |e: f64| {
                    let t = 1.0 - (1.0 - wing.taper) * e;
                    cr * cr * t * t
                };
                half * (e1 - e0) / 6.0 * (f(e0) + 4.0 * f(0.5 * (e0 + e1)) + f(e1))
            };
            let q = 0.5 * RHO0 * v * v;
            let basic = q * cm * c2(0.0, 1.0);
            let inc = q * 0.01 * delta * c2(a.eta_start, a.eta_end);
            Some(AileronTorsion {
                per_side_n: 0.75 * half_a,
                delta_p_deg: dp,
                delta_a_deg: da,
                delta_b_deg: db,
                k,
                critical_speed: speed,
                v_eas_ms: v,
                delta_deg: delta,
                cm_basic: cm,
                torsion_up_side_nm: basic + inc,
                torsion_down_side_nm: basic - inc,
            })
        }
        (None, _) => {
            not_computed.push("A23.9(c)(3), (4) aileron torsion: give [aileron] (deflections and span range). The 75 percent wing load on each side still applies.".to_string());
            None
        }
        (_, None) => {
            not_computed.push(
                "A23.9(c)(3), (4) aileron torsion: give the wing cm_ac or a NACA 4-digit airfoil."
                    .to_string(),
            );
            None
        }
    };

    // A23.11(c)(1), Table 2: whole tail surfaces.
    let x = weights[0].n1_ws_psf;
    let speed_factor = (va_sel / m.va_ms)
        .powi(2)
        .max((sp.vc_eas_ms / m.vc_ms).powi(2))
        .max(1.0);
    let mut tail = Vec::new();
    let mut chordwise = Vec::new();
    let mut leading_edge = Vec::new();
    for s in &c.surfaces {
        let vertical = match s.kind {
            SurfaceKind::Htail => false,
            SurfaceKind::Vtail => true,
            _ => continue,
        };
        let (kind, control) = if vertical {
            (ControlKind::Rudder, "rudder")
        } else {
            (ControlKind::Elevator, "elevator")
        };
        let w = average_loading_psf(kind, vertical, x, None) * PA_PER_PSF * speed_factor;
        let load = w * s.area_m2;
        let side = if acro { 0.5 } else { 0.65 };
        tail.push(TailSurfaceLoad {
            surface: s.name.clone(),
            vertical,
            w_pa: w,
            load_n: load,
            unsymmetrical_n: (!vertical).then_some([0.5 * load, side * 0.5 * load]),
        });
        let Some(cs) = c
            .control_surfaces
            .iter()
            .find(|cs| cs.kind == kind && cs.parent == s.name)
        else {
            not_computed.push(format!("A23.11(c)(1) chordwise distribution of '{}': give its {control} in [[control_surfaces]] (the chord ratio E).", s.name));
            continue;
        };
        let e = cs.mean_chord_m / (s.area_m2 / s.span_m);
        if !(e > 0.0 && e < 0.9) {
            issues.push(issue(
                Severity::Error,
                &format!("control_surfaces.{}", cs.name),
                format!("chord ratio E = {e:.2} is outside 0 to 0.9"),
                "Check the mean chord aft of the hinge line and the tail area and span.",
            ));
            continue;
        }
        for d in [0.0, 0.25, 0.5] {
            chordwise.push(ChordwiseLoad {
                surface: s.name.clone(),
                e,
                d,
                p1_pa: 2.0 * w * (2.0 - e - 3.0 * d) / (1.0 - e),
                p2_pa: 2.0 * w * (3.0 * d + e - 1.0),
            });
        }
        // Leading 10 percent: average over unit chord is w.
        let p1 = 2.0 * w * (2.0 - e) / (1.0 - e);
        let p2 = 2.0 * w * (e - 1.0);
        let p10 = p1 + (p2 - p1) * 0.1 / (1.0 - e);
        let front = 0.05 * (p1 + p10);
        leading_edge.push(LeadingEdgeLoad {
            surface: s.name.clone(),
            p_le_pa: 1.5 * p1,
            p_10_pa: 1.5 * p10,
            aft_factor: (w - 1.5 * front) / (w - front),
        });
    }
    let aft_attachment_side_n = tail.iter().find(|t| t.vertical).map(|t| t.load_n);

    // A23.9(d)(2), (3).
    let side_factor = if acro { 2.0 } else { 1.47 };
    let mut engines = Vec::new();
    for e in &c.propulsion {
        let factor = match e.kind {
            PropulsorKind::Piston => {
                if cylinders.is_none() {
                    issues.push(issue(
                        Severity::Warning,
                        "propulsion.cylinders",
                        format!(
                            "cylinder count of '{}' not given; 4 cylinders (factor 2) assumed",
                            e.name
                        ),
                        "Pass --cylinders <n> (A23.9(d)(2)).",
                    ));
                }
                Some(crate::engine::piston_factor(cylinders.unwrap_or(4)))
            }
            _ => e.limit_torque_factor,
        };
        let torque = match (factor, e.power_w, e.rpm) {
            (Some(f), Some(p), Some(rpm)) if rpm > 0.0 => {
                Some(f * p / (rpm * std::f64::consts::PI / 30.0))
            }
            _ => None,
        };
        if torque.is_none() {
            not_computed.push(format!("A23.9(d)(2) torque of '{}': needs power_w and rpm, and for an electric motor limit_torque_factor.", e.name));
        }
        let mount = |engine: String, share: f64| EngineSupplement {
            engine,
            vertical_n: share * n1 * e.mass_kg * G0,
            torque_factor: factor,
            torque_nm: torque,
            side_factor,
            side_n: side_factor * e.mass_kg * G0,
        };
        if cs23 {
            // CS-23 A23.9(d)(2)(i) and (ii).
            engines.push(mount(
                format!("{} (take-off power, 75 % of the n1 loads)", e.name),
                0.75,
            ));
            engines.push(mount(
                format!("{} (maximum continuous power, n1 loads)", e.name),
                1.0,
            ));
        } else {
            engines.push(mount(e.name.clone(), 1.0));
        }
    }

    let mut assumptions = vec![
        "Loads are limit loads and independent of altitude (A23.7(a)); only the design weight is used for the flight conditions.".to_string(),
        "23.301(d): when Appendix A is used, the whole appendix replaces 23.321 to 23.459; do not mix it with the rational cases of the other commands.".to_string(),
        "n3 and n4 are DIGITISED from the graphs of Figures A1 and A2 (read to about 0.01 in n/n1), with K = VC/VC min and VC min at the same weight.".to_string(),
        if cs23 {
            "Figures A1 and A2 are those of CS-23 Amendment 4, a drawing that differs from the US rule's by up to 0.06 in n/n1; between n1 W/S 60 and 80 its grid has one column too many and the reading with the larger load factor is taken. Figure A3 as printed.".to_string()
        } else {
            "Figure A3 VD relief read as 1.4 sqrt(n1/3.8) VC min.".to_string()
        },
        "Wing airload = 1.05 n W for positive conditions and n W for negative ones (A23.7(e)(1)); its spanwise distribution is not set by the appendix.".to_string(),
        "Normal and chordwise components are estimates with the angle of attack CL/cl_alpha measured from zero lift.".to_string(),
        "A23.9(c)(3) takes the 75 percent wing load with the 1.05 factor; both ailerons move by the same angle (no differential), and the torsion is about the aerodynamic centre from the basic cm_ac plus the aileron increment.".to_string(),
        "Tail loadings are multiplied by the Table 2 note factor (higher of the VA and VC ratios squared).".to_string(),
    ];
    if cs23 {
        assumptions.push("A23.9(c)(3) prints \"at VC or VA\" in the CS text; the procedure of A23.9(c)(4), which is followed, gives VC or VD.".to_string());
        assumptions.push("A23.9(d)(2): the contract's one power_w and rpm stand for both take-off and maximum continuous power; give the take-off rating.".to_string());
        assumptions.push("A23.1: the fin aspect ratio is h^2 / 2S (AMC A23.1).".to_string());
        not_computed.push("A23.11(c)(1)(vi): the aileron, flap and trim tab chordwise distributions sketched in Table 2.".to_string());
    }
    assumptions.push(if aero.is_some() {
        format!("Conditions A and G use CNA = CL max of the contract ({:+.2}, {:+.2}; the appendix allows +/-1.35 without better data).", cna[0], cna[1])
    } else {
        "Conditions A and G use CNA = +/-1.35 (no [aero]).".to_string()
    });
    not_computed.extend([
        "A23.5: certification in several categories (n1 W held constant) is not combined; run each category.".to_string(),
        "A23.7(c), (d): the dead-weight supporting structure at the minimum weight and the fuselage over the CG range are yours to substantiate with the factors above.".to_string(),
        "A23.9(d)(1) rear lift truss: `alder truss` gives 23.369, which may replace condition G.".to_string(),
        "A23.11(b) pilot-force cap on surface loads and tab deflections: applied to the movable-surface loadings in `alder controls`, not to the total tail loads here. A23.11(d) outboard fins: the appendix does not apply to them (A23.1(b)(5)); `alder tail` computes 23.445. (e) special devices: `alder controls` (23.459).".to_string(),
        "Movable-surface loadings, hinge moments and control system loads (A23.11(c), A23.13): `alder controls`.".to_string(),
    ]);

    Ok(AppendixALoads {
        n1,
        n2,
        n_flap,
        cna,
        weights,
        conditions: list,
        unsymmetrical,
        aileron,
        speed_factor,
        tail,
        chordwise,
        leading_edge,
        aft_attachment_side_n,
        engines,
        assumptions,
        not_computed,
        issues,
    })
}

crate::cite_fields! {
    FlightCondition { clause }
    AppendixALoads { conditions, assumptions, not_computed, issues }
}
crate::cs_result!(AppendixALoads);

pub fn to_json(r: &AppendixALoads) -> String {
    use serde_json::json;
    let u = &r.unsymmetrical;
    let v = json!({
        "n1": r.n1, "n2": r.n2, "n_flap": r.n_flap, "cna": r.cna, "speed_factor": r.speed_factor,
        "digitised": "n3 and n4 from Figures A1 and A2",
        "weights": r.weights.iter().map(|w| json!({
            "name": w.name, "mass_kg": w.mass_kg, "n1_ws_psf": w.n1_ws_psf, "k": w.k,
            "va_min_ms": w.min_speeds.va_ms, "vc_min_ms": w.min_speeds.vc_ms,
            "vd_min_ms": w.min_speeds.vd_ms, "vf_min_ms": w.min_speeds.vf_ms,
            "n3": w.n3, "n4": w.n4})).collect::<Vec<_>>(),
        "conditions": r.conditions.iter().map(|k| json!({
            "label": k.label, "clause": k.clause, "v_eas_ms": k.v_eas_ms, "n": k.n,
            "wing_airload_n": k.wing_airload_n, "normal_n": k.normal_n,
            "chordwise_n": k.chordwise_n})).collect::<Vec<_>>(),
        "unsymmetrical": {
            "other_fraction": u.other_fraction, "loaded_side_n": u.loaded_side_n,
            "other_side_n": u.other_side_n, "rolling_moment_nm": u.rolling_moment_nm},
        "aileron": r.aileron.as_ref().map(|a| json!({
            "per_side_n": a.per_side_n, "delta_p_deg": a.delta_p_deg, "delta_a_deg": a.delta_a_deg,
            "delta_b_deg": a.delta_b_deg, "k": a.k, "critical_speed": a.critical_speed,
            "v_eas_ms": a.v_eas_ms, "delta_deg": a.delta_deg, "cm_basic": a.cm_basic,
            "torsion_up_side_nm": a.torsion_up_side_nm,
            "torsion_down_side_nm": a.torsion_down_side_nm})),
        "tail": r.tail.iter().map(|t| json!({
            "surface": t.surface, "vertical": t.vertical, "w_pa": t.w_pa, "load_n": t.load_n,
            "unsymmetrical_n": t.unsymmetrical_n})).collect::<Vec<_>>(),
        "chordwise": r.chordwise.iter().map(|k| json!({
            "surface": k.surface, "e": k.e, "d": k.d, "p1_pa": k.p1_pa, "p2_pa": k.p2_pa})).collect::<Vec<_>>(),
        "leading_edge": r.leading_edge.iter().map(|k| json!({
            "surface": k.surface, "p_le_pa": k.p_le_pa, "p_10_pa": k.p_10_pa,
            "aft_factor": k.aft_factor})).collect::<Vec<_>>(),
        "aft_attachment_side_n": r.aft_attachment_side_n,
        "engines": r.engines.iter().map(|e| json!({
            "engine": e.engine, "vertical_n": e.vertical_n, "torque_factor": e.torque_factor,
            "torque_nm": e.torque_nm, "side_factor": e.side_factor, "side_n": e.side_n})).collect::<Vec<_>>(),
        "assumptions": r.assumptions,
        "not_computed": r.not_computed,
    });
    serde_json::to_string_pretty(&v).unwrap_or_default()
}
