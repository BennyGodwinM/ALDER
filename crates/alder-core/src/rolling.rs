//! Unsymmetrical wing loads from rolling conditions, 14 CFR 23.349(a).
//!
//! Read from the printed page of the 1 Jan 2017 edition (govinfo PDF p. 45, printed p. 221): the
//! symmetric flight conditions of 23.333(d) are modified by assuming that 100 percent of the
//! semispan wing airload acts on one side of the plane of symmetry and 75 percent on the other
//! (normal, utility and commuter categories, condition A); for the acrobatic category 100 percent
//! and 60 percent in conditions A and F.
//!
//! The airload scaled is the wing aerodynamic lift and section pitching moment; inertia relief is
//! left at 100 percent on both sides. Each side's root load is reported, and the difference between
//! the two roots is the rolling moment and shear that the fuselage and centre section must react
//! (the "unbalanced moments reacted in a rational or conservative manner" of 23.347(a)).
//!
//! 23.349(b) (same page): the effect of aileron displacement on wing torsion may be accounted for by adding
//! `dCm = -0.01 delta` (delta = down aileron deflection in degrees) to the basic airfoil moment coefficient over
//! the aileron portion of the span, in the critical condition of 23.333(d), with a load factor of at least
//! two thirds of the positive manoeuvring factor. ALDER adds the increment to the down-going side at the
//! points A and C+ of the full-load V-n diagram when the aileron span range and `delta` are given; the aileron
//! deflection and speeds of 23.455 are inputs (23.455 was not read for this module).
//!
//! Part 25 rolling manoeuvres, 25.349(a) (PDF p. 48, printed p. 431): conditions for steady rolling
//! velocities, with an airplane load factor of zero and of two-thirds of the positive manoeuvring factor;
//! at VA a sudden aileron deflection to the stop, at VC the deflection that gives a roll rate not less than
//! that of the VA case, at VD the deflection that gives not less than one third of it. See [`manoeuvres`].
//!
//! 25.349(a)(1) also asks for maximum angular acceleration (zero roll velocity allowed): see
//! [`roll_accelerations`]. The unbalanced moments of the unsymmetrical cases are reacted by the roll
//! inertia of the principal masses (23.347(a), 25.349).
//!
//! Not modelled: the rolling accelerations of the acrobatic category beyond the 60 % rule, the
//! flick (snap roll) loads of 23.347(b) and wing torsional flexibility.

use crate::contract::{Category, CertBasis, Contract, Issue, Severity};
use crate::milspec::MilClass;
use crate::wing::{Resultant, WingLoads};

#[derive(Clone, Debug, PartialEq)]
pub struct RollingCase {
    pub label: String,
    pub clause: String,
    pub n: f64,
    pub v_eas_ms: f64,
    /// Fraction of the airload on the lightly loaded side.
    pub other_side_fraction: f64,
    /// Root loads of the side with 100 % airload.
    pub loaded_side: Resultant,
    /// Root loads of the side with the reduced airload.
    pub other_side: Resultant,
    /// Net rolling moment (N m, about x) and vertical shear (N) transferred to the fuselage.
    pub net_rolling_moment_nm: f64,
    pub net_shear_n: f64,
    /// Roll acceleration that reacts the unbalanced moment, rad/s2 (23.347(a), 25.349): positive
    /// with the loaded side accelerating up. `None` without roll inertia.
    pub roll_accel_rad_s2: Option<f64>,
    /// Root shear and Mx of the loaded and other side with the inertia of the wing-carried
    /// masses under that acceleration.
    pub balanced_loaded_side: Option<(f64, f64)>,
    pub balanced_other_side: Option<(f64, f64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RollingLoads {
    pub cases: Vec<RollingCase>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn add(a: &Resultant, b: &Resultant, fa: f64, fb: f64) -> Resultant {
    Resultant {
        shear_n: fa * a.shear_n + fb * b.shear_n,
        mx_nm: fa * a.mx_nm + fb * b.mx_nm,
        my_nm: fa * a.my_nm + fb * b.my_nm,
        bending_nm: fa * a.bending_nm + fb * b.bending_nm,
        torsion_nm: fa * a.torsion_nm + fb * b.torsion_nm,
    }
}

/// The V-n point of a wing case, without the altitude and thrust suffixes ("C+@20000ft+thrust").
fn v_n_point(id: &str) -> &str {
    let id = id.strip_suffix("+thrust").unwrap_or(id);
    id.split('@').next().unwrap_or(id)
}

pub fn compute(c: &Contract, wing: &WingLoads) -> Result<RollingLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c, wing))
}

fn compute_rules(c: &Contract, wing: &WingLoads) -> Result<RollingLoads, Vec<Issue>> {
    let part25 = c.aircraft.cert_basis.is_part25();
    if !part25 && !c.aircraft.cert_basis.is_part23() {
        return Err(vec![Issue {
            severity: Severity::Error,
            path: "aircraft.cert_basis".into(),
            message: "rolling conditions are implemented for far23 and far25 only".into(),
            action: "Use cert_basis = \"far23\", \"cs23\", \"far25\" or \"cs25\".".into(),
        }]);
    }
    let aerobatic = !part25 && c.aircraft.category == Category::GaAerobatic;
    let frac = if part25 {
        0.80
    } else if aerobatic {
        0.60
    } else {
        0.75
    };
    let mut cases = Vec::new();
    let conds = crate::loading::conditions(c);
    for k in &wing.cases {
        // Part 25: the unsymmetrical gust of 25.349(b) acts on the gust points of the V-n diagram.
        let point = v_n_point(&k.point);
        let wanted = if part25 {
            ["B+", "B-", "C+", "C-", "D+", "D-"].contains(&point)
        } else {
            point == "A" || (aerobatic && point == "F")
        };
        if !wanted {
            continue;
        }
        let aero: Vec<&crate::wing::Component> = k
            .components
            .iter()
            .filter(|c| {
                c.name.starts_with("wing aerodynamic") || c.name.starts_with("wing section")
            })
            .collect();
        let zero = Resultant {
            shear_n: 0.0,
            mx_nm: 0.0,
            my_nm: 0.0,
            bending_nm: 0.0,
            torsion_nm: 0.0,
        };
        let aero_root = aero
            .iter()
            .fold(zero, |acc, c| add(&acc, &c.root, 1.0, 1.0));
        // Other side: the same root with the airload part scaled.
        let other = add(&k.root, &aero_root, 1.0, frac - 1.0);
        let sign = |r: &Resultant| r.mx_nm;
        let net = sign(&k.root) - sign(&other);
        let inertia = conds
            .iter()
            .find(|x| x.name == k.condition)
            .and_then(|x| roll_inertia(c, x))
            .filter(|i| i.ixx_kgm2 > 0.0);
        let p_dot = inertia.as_ref().map(|i| net / i.ixx_kgm2);
        let balanced_loaded_side = inertia.as_ref().zip(p_dot).map(|(i, a)| {
            (
                k.root.shear_n - a * i.right.first,
                k.root.mx_nm - a * i.right.second,
            )
        });
        let balanced_other_side = inertia.as_ref().zip(p_dot).map(|(i, a)| {
            (
                other.shear_n + a * i.left.first,
                other.mx_nm + a * i.left.second,
            )
        });
        cases.push(RollingCase {
            label: k.label.clone(),
            clause: if part25 {
                format!("25.349(b), {}", k.clause)
            } else {
                format!("23.349(a)({}), {}", if aerobatic { 1 } else { 2 }, k.clause)
            },
            n: k.n,
            v_eas_ms: k.v_eas_ms,
            other_side_fraction: frac,
            loaded_side: k.root.clone(),
            other_side: other.clone(),
            net_rolling_moment_nm: net,
            net_shear_n: k.root.shear_n - other.shear_n,
            roll_accel_rad_s2: p_dot,
            balanced_loaded_side,
            balanced_other_side,
        });
    }
    if cases.is_empty() {
        return Err(vec![Issue {
            severity: Severity::Error,
            path: "wing".into(),
            message: "no condition A (Part 23) or gust (Part 25) case found".into(),
            action:
                "Check that the V-n diagram has a governing point A, or gust points for Part 25."
                    .into(),
        }]);
    }
    let efcs = crate::basis::cs25_warning(
        c,
        "rolling",
        "for electronic flight controls CS 25.349(a) adds conditions (load factor anywhere from 0 to 2/3, sudden return to neutral) that are not computed",
        "Analyse them with the control laws.",
    );
    let inertia_issues = roll_inertia_warnings(c);
    let mut result = RollingLoads {
        cases,
        assumptions: vec![
            format!(
                "Airload on the lightly loaded side is {:.0}% of the loaded side ({}).",
                frac * 100.0,
                if part25 { "25.349(b), printed p. 431" } else { "23.349(a)" }
            ),
            "Only the wing aerodynamic lift and section moment are scaled; inertia relief stays at 100% on both sides.".into(),
            "The rolling moment and shear are the difference of the two root resultants, reacted by the fuselage and centre section.".into(),
            format!("23.347(a) / 25.349: the unbalanced moment is also reacted by the roll inertia of the principal masses (acceleration = moment / Ixx, Ixx {}; rigid airframe, roll about the airplane centreline); the balanced root loads add the inertia of the wing-carried masses.", if c.directional.as_ref().and_then(|d| d.ixx_kgm2).is_some() { "from [directional] ixx_kgm2" } else { "summed from the mass items" }),
        ],
        issues: if part25 {
            vec![
                Issue {
                    severity: Severity::Warning,
                    path: "rolling".into(),
                    message: "25.349(b) is applied to the preliminary rigid gust points, which are not a 25.341 means of compliance".into(),
                    action: "Redo with the dynamic gust loads once the 25.341 analysis exists.".into(),
                },
                Issue {
                    severity: Severity::Warning,
                    path: "rolling".into(),
                    message: if c.aileron.is_some() {
                        "25.349(a) rolling and roll-acceleration loads are a strip-theory estimate without wing torsional flexibility".into()
                    } else {
                        "25.349(a) rolling manoeuvres are not computed: no [aileron] data".into()
                    },
                    action: if c.aileron.is_some() {
                        "Use your aeroelastic rolling analysis for compliance; the tables are printed after the cases.".into()
                    } else {
                        "Add [aileron] (span, stop deflection, Cl_delta, Cl_p) to compute the steady-roll cases of 25.349(a).".into()
                    },
                },
            ]
        } else {
            vec![Issue {
                severity: Severity::Warning,
                path: "rolling".into(),
                message: "the aileron torsion increment of 23.349(b) is only added when --aileron is given".into(),
                action: "Give the aileron span and the 23.455 deflection with --aileron eta0:eta1:deg.".into(),
            }]
        },
    };
    if c.aircraft.category == Category::GaAerobatic {
        result.issues.extend(crate::basis::cs23_warning(
            c,
            "rolling",
            "AMC 23.347(b): the snap (flick) roll distribution at VA, one wing at CL max and the other unloaded with the tail load split 1 +/- 0.5, is not computed",
            "Add it for an aeroplane approved for flick manoeuvres.",
        ));
    }
    result.issues.extend(efcs);
    result.issues.extend(inertia_issues);
    result.issues.extend(crate::basis::cs_not_compared(
        c,
        "rolling",
        "The roll-inertia balance and the 25.349(a)(1) angular accelerations",
    ));
    Ok(result)
}

/// The warnings for a roll inertia too small for the masses; it divides the roll accelerations.
pub fn roll_inertia_warnings(c: &Contract) -> Vec<Issue> {
    let mut issues = Vec::new();
    for cond in crate::loading::conditions(c) {
        if let Some(i) = roll_inertia(c, &cond) {
            crate::engine_failure::small_inertia_warning(
                c,
                &cond,
                "ixx_kgm2",
                i.ixx_kgm2,
                &mut issues,
            );
        }
    }
    issues
}

/// Spanwise mass moments of one half of the wing: `sum m |y|` (kg m) and `sum m y^2` (kg m2).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SideMoments {
    pub first: f64,
    pub second: f64,
}

/// Roll inertia of one loading condition about the airplane centreline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RollInertia {
    pub ixx_kgm2: f64,
    pub right: SideMoments,
    pub left: SideMoments,
}

/// Roll inertia from the mass items (point masses, `spanwise` items in proportion to the local
/// chord, own inertia where given), or `[directional] ixx_kgm2` for the total. `None` without a wing.
pub fn roll_inertia(c: &Contract, cond: &crate::loading::Condition) -> Option<RollInertia> {
    let ws = c
        .surfaces
        .iter()
        .find(|s| s.kind == crate::contract::SurfaceKind::Wing)?;
    let semi = 0.5 * ws.span_m;
    let cr = 2.0 * ws.area_m2 / (ws.span_m * (1.0 + ws.taper));
    let chord = |y: f64| cr * (1.0 - (1.0 - ws.taper) * y / semi);
    let (mut ixx, mut right, mut left) = (0.0, SideMoments::default(), SideMoments::default());
    for &(i, mass) in &cond.items {
        let it = &c.mass.items[i];
        let dz = it.position_m[2] - cond.cg_m[2];
        ixx += mass * dz * dz + it.inertia_kgm2.map_or(0.0, |v| v[0]) * cond.fraction(c, i);
        match &it.spanwise {
            Some(sw) if sw.surface == ws.name => {
                let (y0, y1) = (sw.eta_start * semi, sw.eta_end * semi);
                let m = 2000;
                let (mut w, mut f, mut g) = (0.0, 0.0, 0.0);
                for k in 0..m {
                    let y = y0 + (y1 - y0) * (k as f64 + 0.5) / m as f64;
                    w += chord(y);
                    f += chord(y) * y;
                    g += chord(y) * y * y;
                }
                if w > 0.0 {
                    ixx += mass * g / w;
                    for side in [&mut right, &mut left] {
                        side.first += 0.5 * mass * f / w;
                        side.second += 0.5 * mass * g / w;
                    }
                }
            }
            other => {
                let y = it.position_m[1];
                ixx += mass * y * y;
                if other.is_none() && y.abs() > 1e-9 && y.abs() <= semi {
                    let side = if y > 0.0 { &mut right } else { &mut left };
                    side.first += mass * y.abs();
                    side.second += mass * y * y;
                }
            }
        }
    }
    let ixx_kgm2 = c
        .directional
        .as_ref()
        .and_then(|d| d.ixx_kgm2)
        .unwrap_or(ixx);
    Some(RollInertia {
        ixx_kgm2,
        right,
        left,
    })
}

/// Wing torsion increment (N m, about the elastic axis, nose-up positive) of the wing with the
/// down-going aileron deflected `d` rad at `v` m/s EAS: the aileron lift acting at the quarter
/// chord plus the section moment `section_cm_delta_per_rad`, less, for a steady roll, the offset of
/// the roll-damping lift. `None` without that coefficient.
fn aileron_torsion(c: &Contract, wing: &WingLoads, v: f64, d: f64, damped: bool) -> Option<f64> {
    let a = c.aileron.as_ref()?;
    let cm_d = a.section_cm_delta_per_rad?;
    let ws = c
        .surfaces
        .iter()
        .find(|s| s.kind == crate::contract::SurfaceKind::Wing)?;
    let semi = 0.5 * ws.span_m;
    let cr = 2.0 * ws.area_m2 / (ws.span_m * (1.0 + ws.taper));
    let chord = |y: f64| cr * (1.0 - (1.0 - ws.taper) * y / semi);
    let integ = |f: &dyn Fn(f64) -> f64, y0: f64, y1: f64| -> f64 {
        let m = 2000;
        (0..m)
            .map(|k| f(y0 + (y1 - y0) * (k as f64 + 0.5) / m as f64))
            .sum::<f64>()
            * (y1 - y0)
            / m as f64
    };
    let (ya, yb) = (a.eta_start * semi, a.eta_end * semi);
    let q = 0.5 * crate::atmosphere::RHO0 * v * v;
    let a_d =
        a.cl_delta_per_rad * ws.area_m2 * ws.span_m / (2.0 * integ(&|y| chord(y) * y, ya, yb));
    let offset = ws.elastic_axis_frac.unwrap_or(0.40) - 0.25;
    let c2 = integ(&|y| chord(y).powi(2), ya, yb);
    let mut t = q * d * c2 * (a_d * offset + cm_d);
    if damped {
        let kappa = 0.5 * a.cl_delta_per_rad * ws.area_m2 * ws.span_m * d
            / integ(&|y| chord(y) * y * y, 0.0, semi);
        t -= kappa * q * offset * integ(&|y| chord(y).powi(2) * y, 0.0, semi);
    }
    let n = wing.y_m.len() - 1;
    let slope = (wing.x_ea_m[n] - wing.x_ea_m[0]) / (wing.y_m[n] - wing.y_m[0]);
    Some(t / (1.0 + slope * slope).sqrt())
}

/// One 25.349(a)(1) maximum-angular-acceleration condition (zero rolling velocity).
#[derive(Clone, Debug, PartialEq)]
pub struct RollAccelCase {
    pub label: String,
    /// `25.349(a)(1), (a)(2)` and so on: the speed and deflection clause.
    pub clause: String,
    pub v_eas_ms: f64,
    pub n: f64,
    pub aileron_deg: f64,
    pub roll_accel_rad_s2: f64,
    /// Aileron rolling moment of the two wings, N m.
    pub rolling_moment_nm: f64,
    /// Root shear (N) and Mx (N m) of the wing with the down-going aileron, airload and inertia.
    pub down_aileron_wing: (f64, f64),
    pub other_wing: (f64, f64),
    /// Root torsion increment of the down-aileron wing (the other wing takes the opposite), N m.
    pub torsion_increment_nm: Option<f64>,
    /// Vertical load-factor increment of each engine and off-centre mass item, `(name, y m, dn)`,
    /// up on the down-going aileron's side.
    pub outboard_dn: Vec<(String, f64, f64)>,
}

/// The largest vertical load-factor increment of each engine and off-centre mass over the
/// 25.349(a)(1) cases, `(name, y m, |dn|)`, as `alder roll` lists it.
pub fn worst_outboard(cases: &[RollAccelCase]) -> Vec<(&str, f64, f64)> {
    worst_dn(cases.iter().flat_map(|k| &k.outboard_dn))
}

/// [`worst_outboard`] for the cases of [`mil_roll_transients`].
pub fn worst_outboard_mil(cases: &[MilRollTransient]) -> Vec<(&str, f64, f64)> {
    worst_dn(cases.iter().flat_map(|k| &k.outboard_dn))
}

fn worst_dn<'a>(all: impl Iterator<Item = &'a (String, f64, f64)>) -> Vec<(&'a str, f64, f64)> {
    let mut worst: Vec<(&str, f64, f64)> = Vec::new();
    for (name, y, dn) in all {
        match worst.iter_mut().find(|x| x.0 == name) {
            Some(x) if dn.abs() > x.2 => x.2 = dn.abs(),
            Some(_) => {}
            None => worst.push((name, *y, dn.abs())),
        }
    }
    worst
}

/// Vertical load-factor increment of each engine and off-centre mass item under `p_dot`.
fn outboard_dn(
    c: &Contract,
    cond: &crate::loading::Condition,
    p_dot: f64,
) -> Vec<(String, f64, f64)> {
    let mut outboard: Vec<(String, f64, f64)> = c
        .propulsion
        .iter()
        .map(|p| (p.name.clone(), p.position_m[1]))
        .chain(cond.items.iter().filter_map(|&(k, _)| {
            let it = &c.mass.items[k];
            it.spanwise
                .is_none()
                .then(|| (it.name.clone(), it.position_m[1]))
        }))
        .filter(|(_, y)| y.abs() > 1e-9)
        .map(|(name, y)| (name, y, p_dot * y / crate::units::G0))
        .collect();
    outboard.dedup();
    outboard
}

/// 25.349(a)(1): the sudden aileron deflections of (a)(2) to (a)(4) with the roll rate still zero,
/// the unbalanced rolling moment reacted by the roll inertia of the principal masses (25.349).
/// The aileron loads are those of the steady-roll strip model of [`manoeuvres`] without damping.
pub fn roll_accelerations(
    c: &Contract,
    wing: &WingLoads,
) -> Result<Vec<RollAccelCase>, Vec<Issue>> {
    crate::basis::finish_part(c, roll_acceleration_rules(c, wing))
}

fn roll_acceleration_rules(
    c: &Contract,
    wing: &WingLoads,
) -> Result<Vec<RollAccelCase>, Vec<Issue>> {
    let steady = manoeuvres_rules(c, wing)?;
    let (Some(a), Some(ws)) = (
        c.aileron.as_ref(),
        c.surfaces
            .iter()
            .find(|s| s.kind == crate::contract::SurfaceKind::Wing),
    ) else {
        return Ok(Vec::new());
    };
    let conds = crate::loading::conditions(c);
    let mut out = Vec::new();
    for m in &steady {
        let Some(cond) = conds
            .iter()
            .find(|x| m.label.starts_with(&format!("{} / ", x.name)))
        else {
            continue;
        };
        let Some(i) = roll_inertia(c, cond).filter(|i| i.ixx_kgm2 > 0.0) else {
            continue;
        };
        let q = 0.5 * crate::atmosphere::RHO0 * m.v_eas_ms * m.v_eas_ms;
        let d = m.aileron_deg.to_radians();
        let half = 0.5 * q * ws.area_m2 * ws.span_m * a.cl_delta_per_rad * d;
        let p_dot = 2.0 * half / i.ixx_kgm2;
        let lift = m.aileron_lift_n;
        out.push(RollAccelCase {
            label: format!("{} (angular acceleration)", m.label),
            clause: format!("25.349(a)(1), {}", &m.clause["25.349".len()..]),
            v_eas_ms: m.v_eas_ms,
            n: m.n,
            aileron_deg: m.aileron_deg,
            roll_accel_rad_s2: p_dot,
            rolling_moment_nm: 2.0 * half,
            down_aileron_wing: (
                m.sym_shear_n + lift - p_dot * i.right.first,
                m.sym_mx_nm + half - p_dot * i.right.second,
            ),
            other_wing: (
                m.sym_shear_n - lift + p_dot * i.left.first,
                m.sym_mx_nm - half + p_dot * i.left.second,
            ),
            torsion_increment_nm: aileron_torsion(c, wing, m.v_eas_ms, d, false),
            outboard_dn: outboard_dn(c, cond, p_dot),
        });
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq)]
pub struct AileronCase {
    pub label: String,
    pub clause: String,
    pub n: f64,
    pub v_eas_ms: f64,
    pub delta_cm: f64,
    /// Torsion increment at the wing root about the elastic axis, N m (nose-down negative).
    pub torsion_increment_nm: f64,
    /// Root torsion of the symmetric case plus the increment, N m.
    pub root_torsion_nm: f64,
}

/// 23.349(b) torsion increment of the down-going aileron's wing. `eta0..eta1` is the aileron span as
/// fractions of the semi-span and `delta_deg` the down deflection.
pub fn aileron_increment(
    c: &Contract,
    wing: &WingLoads,
    eta0: f64,
    eta1: f64,
    delta_deg: f64,
) -> Result<Vec<AileronCase>, Vec<Issue>> {
    crate::basis::finish_part(c, aileron_increment_rules(c, wing, eta0, eta1, delta_deg))
}

fn aileron_increment_rules(
    c: &Contract,
    wing: &WingLoads,
    eta0: f64,
    eta1: f64,
    delta_deg: f64,
) -> Result<Vec<AileronCase>, Vec<Issue>> {
    use crate::atmosphere::RHO0;
    let bad = |m: &str| {
        vec![Issue {
            severity: Severity::Error,
            path: "aileron".into(),
            message: m.into(),
            action: "Give --aileron <eta_start>:<eta_end>:<delta_deg> with 0 <= eta_start < eta_end <= 1 and delta > 0.".into(),
        }]
    };
    if !(0.0..1.0).contains(&eta0) || !(eta0 < eta1 && eta1 <= 1.0) || delta_deg <= 0.0 {
        return Err(bad("invalid aileron range or deflection"));
    }
    let Some(ws) = c
        .surfaces
        .iter()
        .find(|s| s.kind == crate::contract::SurfaceKind::Wing)
    else {
        return Err(bad("no wing"));
    };
    let semi = 0.5 * ws.span_m;
    let cr = 2.0 * ws.area_m2 / (ws.span_m * (1.0 + ws.taper));
    let chord = |y: f64| cr * (1.0 - (1.0 - ws.taper) * y / semi);
    // Integral of c^2 dy over the aileron span (trapezoid rule on 400 intervals).
    let m = 400;
    let (y0, y1) = (eta0 * semi, eta1 * semi);
    let int: f64 = (0..m)
        .map(|k| {
            let (a, b) = (
                y0 + (y1 - y0) * k as f64 / m as f64,
                y0 + (y1 - y0) * (k + 1) as f64 / m as f64,
            );
            0.5 * (chord(a).powi(2) + chord(b).powi(2)) * (b - a)
        })
        .sum();
    let n_last = wing.y_m.len() - 1;
    let slope = (wing.x_ea_m[n_last] - wing.x_ea_m[0]) / (wing.y_m[n_last] - wing.y_m[0]);
    let ty = 1.0 / (1.0 + slope * slope).sqrt();
    let dcm = -0.01 * delta_deg;
    let mut out = Vec::new();
    for k in &wing.cases {
        if !matches!(v_n_point(&k.point), "A" | "C+") {
            continue;
        }
        let q = 0.5 * RHO0 * k.v_eas_ms * k.v_eas_ms;
        let dt = dcm * q * int * ty;
        out.push(AileronCase {
            label: k.label.clone(),
            clause: "23.349(b)".into(),
            n: k.n,
            v_eas_ms: k.v_eas_ms,
            delta_cm: dcm,
            torsion_increment_nm: dt,
            root_torsion_nm: k.root.torsion_nm + dt,
        });
        // 23.349(b): also with the least load factor the clause names, two thirds of the positive
        // manoeuvring factor (the lift and inertia torsion scale with n, the section moment does not).
        let Some(n_a) = wing
            .cases
            .iter()
            .filter(|x| v_n_point(&x.point) == "A" && x.condition == k.condition)
            .map(|x| x.n)
            .max_by(f64::total_cmp)
        else {
            continue;
        };
        let n23 = 2.0 / 3.0 * n_a;
        if n23 >= k.n {
            continue;
        }
        let torsion: f64 = k
            .components
            .iter()
            .map(|x| {
                let f = if x.name.starts_with("wing section") {
                    1.0
                } else {
                    n23 / k.n
                };
                f * x.root.torsion_nm
            })
            .sum();
        out.push(AileronCase {
            label: format!("{} at n = 2/3 n_pos", k.label),
            clause: "23.349(b)".into(),
            n: n23,
            v_eas_ms: k.v_eas_ms,
            delta_cm: dcm,
            torsion_increment_nm: dt,
            root_torsion_nm: torsion + dt,
        });
    }
    if out.is_empty() {
        return Err(bad("no point A or C+ case found"));
    }
    Ok(out)
}

/// One steady-roll case of 25.349(a).
#[derive(Clone, Debug, PartialEq)]
pub struct RollManoeuvre {
    pub label: String,
    /// `25.349(a)(2)`, `(3)` or `(4)`.
    pub clause: String,
    /// `VA`, `VC` or `VD`.
    pub speed_name: String,
    pub v_eas_ms: f64,
    /// Load factor: 0 or two-thirds of the positive manoeuvring factor.
    pub n: f64,
    pub aileron_deg: f64,
    /// Steady roll rate, rad/s.
    pub roll_rate_rad_s: f64,
    /// Helix angle p b / 2V.
    pub helix: f64,
    /// Aileron lift on one wing (N, up on the down-going aileron's wing) and roll-damping lift on that wing (N, down).
    pub aileron_lift_n: f64,
    pub damping_lift_n: f64,
    /// Root shear increment on the wing with the down-going aileron (N); the other wing has the opposite sign.
    pub root_shear_increment_n: f64,
    /// Root bending increment: zero, because the steady roll is moment-balanced (N m).
    pub root_mx_increment_nm: f64,
    /// Bending increment at the aileron's inboard station (N m, tip-up positive on the down-going aileron's wing).
    pub bending_increment_at_aileron_nm: f64,
    /// Root shear and Mx of the symmetric part at this n and V (right wing).
    pub sym_shear_n: f64,
    pub sym_mx_nm: f64,
    /// Totals at the root: wing with the down-going aileron and the opposite wing.
    pub down_aileron_wing: (f64, f64),
    pub other_wing: (f64, f64),
    /// Root torsion increment of the down-aileron wing (the other wing takes the opposite), N m;
    /// needs `aileron.section_cm_delta_per_rad`.
    pub torsion_increment_nm: Option<f64>,
}

/// A MIL class on a `cert_basis = "none"` project: `alder roll --mil-class` then runs only the
/// MIL-A-8861B(AS) 3.3.1 cases, not the unsymmetrical cases of [`compute`].
pub fn mil_only(c: &Contract, class: Option<MilClass>) -> bool {
    class.is_some() && c.aircraft.cert_basis == CertBasis::None
}

/// The steady-roll cases `alder roll` adds: 25.349(a) for far25, MIL-A-8861B(AS) 3.3.1 when
/// [`mil_only`]. `None` when neither applies or there is no `[aileron]`.
pub fn steady_roll_cases(
    c: &Contract,
    wing: &WingLoads,
    class: Option<MilClass>,
) -> Option<Result<Vec<RollManoeuvre>, Vec<Issue>>> {
    c.aileron.as_ref()?;
    if c.aircraft.cert_basis.is_part25() {
        Some(manoeuvres(c, wing))
    } else if mil_only(c, class) {
        class.map(|k| mil_manoeuvres(c, wing, MilRoll::for_class(k)))
    } else {
        None
    }
}

/// 25.349(a) steady rolling manoeuvres of a Part 25 contract with `[aileron]` data, at VA, VC and VD,
/// with load factors 0 and 2/3 of the positive manoeuvring factor.
///
/// Roll rate: moment balance `Cl_delta d + Cl_p (p b / 2V) = 0`, so `p = (2V/b) Cl_delta d / |Cl_p|`.
/// VA: `d` is the stop (or the pilot-limited deflection). VC: the same roll rate (the rule says not less),
/// so `d_C = d_A VA / VC`. VD: one third of that rate, `d_D = d_A VA / (3 VD)`.
///
/// Loads (strip theory, ALDER's reading; the rule states no distribution): the aileron section lift is
/// `q a_d d c(y)` on the aileron span, with `a_d` fixed by the contract's `Cl_delta`
/// (`a_d = Cl_delta S b / (2 int c y dy)`); the roll-damping lift is `-kappa q c(y) y` over the whole
/// semi-span, with `kappa` set so that the two rolling moments cancel (steady roll). The symmetric part at
/// `n` and `V` is the wing's point A case scaled linearly: lift and inertia terms with `n / n_A`, the
/// section pitching moment with `(V / V_A)^2` (the tail-load share of the balance is not re-solved).
/// Every altitude and thrust variant of point A gives its own set of cases, labelled `[A+thrust]`
/// and so on (25.321(b), (d)).
pub fn manoeuvres(c: &Contract, wing: &WingLoads) -> Result<Vec<RollManoeuvre>, Vec<Issue>> {
    crate::basis::finish_part(c, manoeuvres_rules(c, wing))
}

fn manoeuvres_rules(c: &Contract, wing: &WingLoads) -> Result<Vec<RollManoeuvre>, Vec<Issue>> {
    steady_rolls(c, wing, None).map(|x| x.0)
}

/// Options of the MIL-A-8861B(AS) 3.3.1 rolling cases (`cert_basis = "none"`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MilRoll {
    /// Roll-rate cap (rad/s): 270 deg/s, 3.3.1. The aileron is lessened to hold it.
    pub max_roll_rate_rad_s: f64,
    /// Also load factor -1.0 (3.3.1.1: classes VF, VA and VT roll through 180 degrees from level flight).
    pub include_neg_one: bool,
}

impl MilRoll {
    /// What `alder roll --mil-class` uses: the 270 deg/s cap, and n = -1.0 for classes VF, VA and VT.
    pub fn for_class(class: MilClass) -> Self {
        Self {
            max_roll_rate_rad_s: 270.0_f64.to_radians(),
            include_neg_one: class.is_fighter_or_trainer(),
        }
    }
}

/// MIL-A-8861B(AS) 3.3.1 rolling cases with the same steady-roll strip model as [`manoeuvres`]:
/// at the speed of point A, VC and VD (the limit speed), full lateral control (the `[aileron]` stop, or its
/// pilot-limited value `max_deflection_va_deg` when given, from `speeds.va_eas_ms` up; the stop below it), roll rate capped at 270 deg/s,
/// load factors 0.8 and 1.0 times the positive limit factor (3.3.1.1), 1.0 (3.3.1.2) and, for classes
/// VF, VA and VT, -1.0. The directional control is assumed to hold zero sideslip (3.3.1b), so no yawing effects
/// are added. With `speeds.vf_eas_ms` the 3.3.2 landing-approach roll (VF, n = 1.0, same lateral control, 90 degrees of bank
/// at most) is added; the flap-extended airloads and wing are not modelled, so it uses the clean wing's strips and the
/// point A symmetric loads scaled to VF (ESTIMATE, stated in the output). These are the steady rolls only: the rolling
/// acceleration and the check of the roll are in [`mil_roll_transients`].
pub fn mil_manoeuvres(
    c: &Contract,
    wing: &WingLoads,
    opt: MilRoll,
) -> Result<Vec<RollManoeuvre>, Vec<Issue>> {
    steady_rolls(c, wing, Some(opt)).map(|x| x.0)
}

/// One rolling-acceleration or check case of MIL-A-8861B(AS) 3.3.1 (and 3.3.2 at VF).
#[derive(Clone, Debug, PartialEq)]
pub struct MilRollTransient {
    pub label: String,
    pub clause: String,
    pub v_eas_ms: f64,
    pub n: f64,
    /// Lateral-control deflection applied (magnitude); in the check it opposes the roll.
    pub aileron_deg: f64,
    /// Roll rate at the instant: zero at initiation, the held rate in the check, rad/s.
    pub roll_rate_rad_s: f64,
    /// Magnitude of the roll acceleration, rad/s2; `None` without roll inertia (no inertia relief then).
    pub roll_accel_rad_s2: Option<f64>,
    /// Airload increment at the root of each wing (N, N m), without inertia relief: up on the wing
    /// whose aileron is down at this instant, down on the other.
    pub root_shear_increment_n: f64,
    pub root_mx_increment_nm: f64,
    /// Airload bending increment at the aileron's inboard station, without inertia relief, N m.
    pub bending_airload_at_aileron_nm: f64,
    /// Root shear and Mx (symmetric part, airload increment and inertia) of the wing whose aileron is
    /// down at this instant, and of the other.
    pub down_aileron_wing: (f64, f64),
    pub other_wing: (f64, f64),
    /// Root torsion increment of the down-aileron wing (the other takes the opposite), N m.
    pub torsion_increment_nm: Option<f64>,
    /// As [`RollAccelCase::outboard_dn`].
    pub outboard_dn: Vec<(String, f64, f64)>,
}

/// The two instants of the MIL-A-8861B(AS) 3.3.1 manoeuvre that the steady roll of [`mil_manoeuvres`]
/// does not bound, for the same speeds and load factors:
/// * initiation: full lateral control at zero roll rate (the maximum rolling acceleration);
/// * check: full lateral control the other way while the airplane still rolls at the held rate, so
///   the aileron and roll-damping airloads add.
///
/// The control is taken as a step (the 0.1 s / 0.3 s of 3.3.1 is not stepped through), which bounds the
/// loads of this rigid strip model. The unbalanced moment is reacted by the roll inertia (ESTIMATE).
pub fn mil_roll_transients(
    c: &Contract,
    wing: &WingLoads,
    opt: MilRoll,
) -> Result<Vec<MilRollTransient>, Vec<Issue>> {
    steady_rolls(c, wing, Some(opt)).map(|x| x.1)
}

/// The readings behind [`mil_manoeuvres`] and [`mil_roll_transients`], for every output of them.
pub fn mil_roll_notes(c: &Contract) -> Vec<String> {
    let mut notes: Vec<String> = [
        "3.3.1 check of the roll: ALDER reads it as full lateral control applied the other way while the airplane still rolls at its steady rate (270 deg/s at most), so the aileron and roll-damping airloads add. The control is taken as a step (the 0.1 s stick / 0.3 s wheel application is not stepped through), which bounds the loads of this model.",
        "3.3.1 initiation: full lateral control at zero roll rate (maximum rolling acceleration).",
        "The contract has no 60 lb control-force deflection for each speed: [aileron] max_deflection_va_deg is used from speeds.va_eas_ms (point A speed when not given) up, the stop (max_deflection_deg) below it and everywhere when it is absent. Automated flight control needs full authority: leave max_deflection_va_deg out.",
        "Rigid wing, no yaw or sideslip coupling, no pitch coupling; combined pitch and roll inputs (3.3.1.3) and demonstration manoeuvres (3.3.1.4) are not computed.",
    ]
    .map(String::from)
    .to_vec();
    if c.speeds.vf_eas_ms.is_none() {
        notes.push("3.3.2 landing-approach roll not computed: give speeds.vf_eas_ms.".into());
    } else {
        notes.push("3.3.2 (VF): the clean wing's strips and point A symmetric loads scaled to VF; flap airloads are not modelled. The check of 3.3.1 is applied to it too.".into());
    }
    notes
}

fn steady_rolls(
    c: &Contract,
    wing: &WingLoads,
    mil: Option<MilRoll>,
) -> Result<(Vec<RollManoeuvre>, Vec<MilRollTransient>), Vec<Issue>> {
    use crate::atmosphere::RHO0;
    let err = |path: &str, m: &str, a: &str| {
        vec![Issue {
            severity: Severity::Error,
            path: path.into(),
            message: m.into(),
            action: a.into(),
        }]
    };
    if mil.is_none() && !c.aircraft.cert_basis.is_part25() {
        return Err(err(
            "aircraft.cert_basis",
            "the steady-roll cases are implemented for 25.349(a) (far25)",
            "Use cert_basis = \"far25\" or \"cs25\".",
        ));
    }
    let Some(a) = &c.aileron else {
        return Err(err(
            "aileron",
            "no [aileron] data",
            "Add [aileron] (span, stop deflection, Cl_delta, Cl_p) to compute 25.349(a).",
        ));
    };
    let Some(ws) = c
        .surfaces
        .iter()
        .find(|s| s.kind == crate::contract::SurfaceKind::Wing)
    else {
        return Err(err("surfaces", "no wing", "Add the wing to [[surfaces]]."));
    };
    let semi = 0.5 * ws.span_m;
    let cr = 2.0 * ws.area_m2 / (ws.span_m * (1.0 + ws.taper));
    let chord = |y: f64| cr * (1.0 - (1.0 - ws.taper) * y / semi);
    // Trapezoid integral of f over [y0, y1] on 2000 intervals (exact for the linear chord and low powers of y).
    let integ = |f: &dyn Fn(f64) -> f64, y0: f64, y1: f64| -> f64 {
        let m = 2000;
        (0..m)
            .map(|k| {
                let (p, q) = (
                    y0 + (y1 - y0) * k as f64 / m as f64,
                    y0 + (y1 - y0) * (k + 1) as f64 / m as f64,
                );
                0.5 * (f(p) + f(q)) * (q - p)
            })
            .sum()
    };
    let (ya, yb) = (a.eta_start * semi, a.eta_end * semi);
    let ic_y = integ(&|y| chord(y) * y, ya, yb);
    let ic = integ(&|y| chord(y), ya, yb);
    let icy_all = integ(&|y| chord(y) * y, 0.0, semi);
    let icy2_all = integ(&|y| chord(y) * y * y, 0.0, semi);
    let a_d = a.cl_delta_per_rad * ws.area_m2 * ws.span_m / (2.0 * ic_y);
    let d_stop = a
        .max_deflection_va_deg
        .unwrap_or(a.max_deflection_deg)
        .to_radians();
    let d_max = a.max_deflection_deg.to_radians();
    let conds = crate::loading::conditions(c);
    let mut out = Vec::new();
    let mut transients = Vec::new();
    // 25.321(b) and (d): for Part 25 every altitude and thrust variant of point A ("A@20000ft",
    // "A+thrust"), since the thrust line and Mach number change the balancing wing lift.
    let is_a = |point: &str| {
        if mil.is_some() {
            point == "A"
        } else {
            v_n_point(point) == "A"
        }
    };
    for k in wing.cases.iter().filter(|k| is_a(&k.point)) {
        let variant = match k.point.as_str() {
            "A" => String::new(),
            p => format!(" [{p}]"),
        };
        let va = k.v_eas_ms;
        let n1 = k.n;
        let p_a = 2.0 * va / ws.span_m * a.cl_delta_per_rad * d_stop / a.cl_p.abs();
        let sym_of = |comps: &[crate::wing::Component], n: f64, v: f64| -> (f64, f64) {
            let (mut sh, mut mx) = (0.0, 0.0);
            for comp in comps {
                let f = if comp.name.starts_with("wing section") {
                    (v / va).powi(2)
                } else {
                    n / n1
                };
                sh += f * comp.root.shear_n;
                mx += f * comp.root.mx_nm;
            }
            (sh, mx)
        };
        let sym = |n: f64, v: f64| sym_of(&k.components, n, v);
        // Lateral control reachable at `v`: the pilot-limited value, given at the contract's VA, holds
        // from that speed up (MIL only: 25.349(a) names its own deflections).
        let d_va = c.speeds.va_eas_ms.unwrap_or(va);
        let d_at = |v: f64| if v < d_va { d_max } else { d_stop };
        let speeds: Vec<(&str, &str, f64, f64, f64)> = if let Some(m) = mil {
            let mut sp = vec![
                ("VA", va),
                ("VC", c.speeds.vc_eas_ms),
                ("VD", c.speeds.vd_eas_ms),
            ];
            // 3.3.2: landing-approach configuration at VF, load factor 1.0, same lateral control.
            if let Some(vf) = c.speeds.vf_eas_ms {
                sp.push(("VF", vf));
            }
            sp.into_iter()
                .map(|(name, v)| {
                    let clause = if name == "VF" {
                        "MIL-A-8861B(AS) 3.3.2"
                    } else {
                        "MIL-A-8861B(AS) 3.3.1"
                    };
                    let p_full = 2.0 * v / ws.span_m * a.cl_delta_per_rad * d_at(v) / a.cl_p.abs();
                    let p = p_full.min(m.max_roll_rate_rad_s);
                    let d = p * ws.span_m / (2.0 * v) * a.cl_p.abs() / a.cl_delta_per_rad;
                    (name, clause, v, d, p)
                })
                .collect()
        } else {
            vec![
                ("VA", "25.349(a)(2)", va, d_stop, p_a),
                ("VC", "25.349(a)(3)", c.speeds.vc_eas_ms, 0.0, p_a),
                ("VD", "25.349(a)(4)", c.speeds.vd_eas_ms, 0.0, p_a / 3.0),
            ]
        };
        for (name, clause, v, d_given, p) in speeds {
            let d = if name == "VA" || mil.is_some() {
                d_given
            } else {
                p * ws.span_m / (2.0 * v) * a.cl_p.abs() / a.cl_delta_per_rad
            };
            let helix = p * ws.span_m / (2.0 * v);
            let q = 0.5 * RHO0 * v * v;
            let l_a = q * a_d * d * ic;
            let kappa = 0.5 * a.cl_delta_per_rad * ws.area_m2 * ws.span_m * d / icy2_all;
            let l_d = kappa * q * icy_all;
            let m_a = q * a_d * d * ic_y;
            let m_d = kappa * q * icy2_all;
            // Bending at the aileron's inboard station: integral of the net lift outboard of it times its arm.
            let net = |y: f64| {
                let ail = if y >= ya && y <= yb {
                    q * a_d * d * chord(y)
                } else {
                    0.0
                };
                ail - kappa * q * chord(y) * y
            };
            let bend = integ(&|y| net(y) * (y - ya), ya, semi);
            let n_list: Vec<(f64, &str)> = if mil.is_some() && name == "VF" {
                vec![(1.0, "n = 1 (3.3.2)")]
            } else if let Some(m) = mil {
                let mut l = vec![
                    (0.8 * n1, "n = 0.8 n_pos (3.3.1.1)"),
                    // 3.3.1.1 asks for 1.0 to 0.8 n_pos; the roll at full n_pos is kept as a bound.
                    (n1, "n = n_pos (beyond 3.3.1.1, conservative)"),
                    // 3.3.1.2 (level roll) applies to VA, VF and VT; for others 1.0 is the 3.3.1.1 end.
                    (
                        1.0,
                        if m.include_neg_one {
                            "n = 1 (3.3.1.2)"
                        } else {
                            "n = 1 (3.3.1.1)"
                        },
                    ),
                ];
                if m.include_neg_one {
                    l.push((-1.0, "n = -1 (3.3.1.1)"));
                }
                l
            } else {
                vec![(0.0, "n = 0"), (2.0 / 3.0 * n1, "n = 2/3 n_pos")]
            };
            for &(nf, nlab) in &n_list {
                let (ss, sm) = sym(nf, v);
                let dsh = l_a - l_d;
                out.push(RollManoeuvre {
                    label: format!("{} / {name}, {nlab}{variant}", k.condition),
                    clause: clause.into(),
                    speed_name: name.into(),
                    v_eas_ms: v,
                    n: nf,
                    aileron_deg: d.to_degrees(),
                    roll_rate_rad_s: p,
                    helix,
                    aileron_lift_n: l_a,
                    damping_lift_n: l_d,
                    root_shear_increment_n: dsh,
                    root_mx_increment_nm: m_a - m_d,
                    bending_increment_at_aileron_nm: bend,
                    sym_shear_n: ss,
                    sym_mx_nm: sm,
                    down_aileron_wing: (ss + dsh, sm + (m_a - m_d)),
                    other_wing: (ss - dsh, sm - (m_a - m_d)),
                    torsion_increment_nm: aileron_torsion(c, wing, v, d, true),
                });
            }
            if mil.is_none() {
                continue;
            }
            // Initiation and check of the roll, with the full lateral control at this speed.
            let d_full = d_at(v);
            let ail = |y: f64| q * a_d * d_full * chord(y);
            let (l_full, m_full) = (q * a_d * d_full * ic, q * a_d * d_full * ic_y);
            let bend_full = integ(&|y| ail(y) * (y - ya), ya, yb);
            let bend_damp = integ(&|y| kappa * q * chord(y) * y * (y - ya), ya, semi);
            let t_full = aileron_torsion(c, wing, v, d_full, false);
            // Damping part of the torsion: the steady value less the undamped one at the held deflection.
            let t_damp = aileron_torsion(c, wing, v, d, true)
                .zip(aileron_torsion(c, wing, v, d, false))
                .map(|(s, u)| s - u);
            let instants = [
                (
                    "initiation, full control",
                    0.0,
                    l_full,
                    m_full,
                    bend_full,
                    t_full,
                ),
                (
                    "check, full opposite control",
                    p,
                    l_full + l_d,
                    m_full + m_d,
                    bend_full + bend_damp,
                    t_full.zip(t_damp).map(|(f, t)| f - t),
                ),
            ];
            let cond = conds.iter().find(|x| x.name == k.condition);
            let inertia = cond
                .and_then(|x| roll_inertia(c, x))
                .filter(|i| i.ixx_kgm2 > 0.0);
            let (right, left) = inertia
                .as_ref()
                .map_or_else(Default::default, |i| (i.right, i.left));
            // Each side in turn as the down-aileron wing when the wings carry different masses.
            let mut sides = vec![("", &k.components, right, left)];
            if k.components_left != k.components {
                sides.push((" (left wing aileron down)", &k.components_left, left, right));
            }
            for (nf, nlab) in &n_list {
                for (side, comps, down_m, other_m) in &sides {
                    // The other wing's symmetric loads are those of its own side.
                    let other_comps = if side.is_empty() {
                        &k.components_left
                    } else {
                        &k.components
                    };
                    let (ss, sm) = sym_of(comps, *nf, v);
                    let (os, om) = sym_of(other_comps, *nf, v);
                    for &(what, rate, dsh, dmx, bend, torsion) in &instants {
                        let p_dot = inertia.as_ref().map(|i| 2.0 * dmx / i.ixx_kgm2);
                        let pd = p_dot.unwrap_or(0.0);
                        transients.push(MilRollTransient {
                            label: format!(
                                "{} / {name}, {nlab}{variant}, {what}{side}",
                                k.condition
                            ),
                            clause: clause.into(),
                            v_eas_ms: v,
                            n: *nf,
                            aileron_deg: d_full.to_degrees(),
                            roll_rate_rad_s: rate,
                            roll_accel_rad_s2: p_dot,
                            root_shear_increment_n: dsh,
                            root_mx_increment_nm: dmx,
                            bending_airload_at_aileron_nm: bend,
                            down_aileron_wing: (
                                ss + dsh - pd * down_m.first,
                                sm + dmx - pd * down_m.second,
                            ),
                            other_wing: (
                                os - dsh + pd * other_m.first,
                                om - dmx + pd * other_m.second,
                            ),
                            torsion_increment_nm: torsion,
                            outboard_dn: cond.map_or_else(Vec::new, |x| outboard_dn(c, x, pd)),
                        });
                    }
                }
            }
        }
    }
    if out.is_empty() {
        return Err(err(
            "wing",
            "no point A case found",
            "Check that the V-n diagram has a governing point A.",
        ));
    }
    Ok((out, transients))
}

pub fn manoeuvres_json(m: &[RollManoeuvre]) -> serde_json::Value {
    use serde_json::json;
    json!(m.iter().map(|k| json!({
        "label": k.label, "clause": k.clause, "speed": k.speed_name, "v_eas_ms": k.v_eas_ms, "n": k.n,
        "aileron_deg": k.aileron_deg, "roll_rate_rad_s": k.roll_rate_rad_s, "helix_pb_2v": k.helix,
        "aileron_lift_n": k.aileron_lift_n, "damping_lift_n": k.damping_lift_n,
        "root_shear_increment_n": k.root_shear_increment_n, "root_mx_increment_nm": k.root_mx_increment_nm,
        "bending_increment_at_aileron_nm": k.bending_increment_at_aileron_nm,
        "symmetric_root": {"shear_n": k.sym_shear_n, "mx_nm": k.sym_mx_nm},
        "down_aileron_wing_root": {"shear_n": k.down_aileron_wing.0, "mx_nm": k.down_aileron_wing.1},
        "other_wing_root": {"shear_n": k.other_wing.0, "mx_nm": k.other_wing.1},
        "torsion_increment_nm": k.torsion_increment_nm,
        "basis": "estimate: strip-theory distribution, symmetric part scaled linearly from point A",
    })).collect::<Vec<_>>())
}

pub fn roll_accelerations_json(m: &[RollAccelCase]) -> serde_json::Value {
    use serde_json::json;
    json!(m.iter().map(|k| json!({
        "label": k.label, "clause": k.clause, "v_eas_ms": k.v_eas_ms, "n": k.n,
        "aileron_deg": k.aileron_deg, "roll_accel_rad_s2": k.roll_accel_rad_s2,
        "rolling_moment_nm": k.rolling_moment_nm,
        "down_aileron_wing_root": {"shear_n": k.down_aileron_wing.0, "mx_nm": k.down_aileron_wing.1},
        "other_wing_root": {"shear_n": k.other_wing.0, "mx_nm": k.other_wing.1},
        "torsion_increment_nm": k.torsion_increment_nm,
        "outboard_load_factor_increments": k.outboard_dn.iter().map(|(n, y, dn)| json!({"name": n, "y_m": y, "dn": dn})).collect::<Vec<_>>(),
        "basis": "estimate: strip-theory aileron load, zero roll velocity, roll inertia from [directional] ixx_kgm2 where given, else the mass items",
    })).collect::<Vec<_>>())
}

pub fn mil_roll_transients_json(m: &[MilRollTransient]) -> serde_json::Value {
    use serde_json::json;
    json!(m.iter().map(|k| json!({
        "label": k.label, "clause": k.clause, "v_eas_ms": k.v_eas_ms, "n": k.n,
        "aileron_deg": k.aileron_deg, "roll_rate_rad_s": k.roll_rate_rad_s,
        "roll_accel_rad_s2": k.roll_accel_rad_s2,
        "root_shear_increment_n": k.root_shear_increment_n, "root_mx_increment_nm": k.root_mx_increment_nm,
        "bending_airload_at_aileron_nm": k.bending_airload_at_aileron_nm,
        "down_aileron_wing_root": {"shear_n": k.down_aileron_wing.0, "mx_nm": k.down_aileron_wing.1},
        "other_wing_root": {"shear_n": k.other_wing.0, "mx_nm": k.other_wing.1},
        "torsion_increment_nm": k.torsion_increment_nm,
        "outboard_load_factor_increments": k.outboard_dn.iter().map(|(n, y, dn)| json!({"name": n, "y_m": y, "dn": dn})).collect::<Vec<_>>(),
        "basis": "estimate: strip-theory step of the lateral control, rigid wing, roll inertia relief",
    })).collect::<Vec<_>>())
}

pub fn aileron_json(a: &[AileronCase]) -> serde_json::Value {
    use serde_json::json;
    json!(a.iter().map(|k| json!({"label": k.label, "clause": k.clause, "n": k.n, "v_eas_ms": k.v_eas_ms, "delta_cm": k.delta_cm, "torsion_increment_nm": k.torsion_increment_nm, "root_torsion_nm": k.root_torsion_nm})).collect::<Vec<_>>())
}

pub fn to_json(r: &RollingLoads) -> String {
    use serde_json::json;
    let res = |x: &Resultant| {
        json!({"shear_n": x.shear_n, "mx_nm": x.mx_nm, "my_nm": x.my_nm,
               "bending_nm": x.bending_nm, "torsion_nm": x.torsion_nm})
    };
    let v = json!({
        "assumptions": r.assumptions,
        "issues": r.issues.iter().map(|i| json!({
            "severity": if i.severity == Severity::Error {"error"} else {"warning"},
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
        "cases": r.cases.iter().map(|k| json!({
            "label": k.label, "clause": k.clause, "n": k.n, "v_eas_ms": k.v_eas_ms,
            "other_side_fraction": k.other_side_fraction,
            "loaded_side": res(&k.loaded_side), "other_side": res(&k.other_side),
            "net_rolling_moment_nm": k.net_rolling_moment_nm, "net_shear_n": k.net_shear_n,
            "roll_accel_rad_s2": k.roll_accel_rad_s2,
            "balanced_loaded_side": k.balanced_loaded_side.map(|x| json!({"shear_n": x.0, "mx_nm": x.1})),
            "balanced_other_side": k.balanced_other_side.map(|x| json!({"shear_n": x.0, "mx_nm": x.1})),
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    RollingCase { label, clause }
    RollAccelCase { label, clause }
    RollingLoads { cases, assumptions, issues }
    AileronCase { label, clause }
    RollManoeuvre { label, clause }
}
crate::cs_result!(RollingLoads);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn increment_matches_hand_calculation_for_a_rectangular_wing() {
        // dT = -0.01 delta q c^2 (y1 - y0): c = 1.5 m, eta 0.5..1.0 of a 10 m semi-span, delta 10 deg, V 60 m/s.
        let c = Contract::from_toml_str(include_str!("../../../examples/light_twin_far23.toml"))
            .unwrap();
        let mut c = c;
        for s in c.surfaces.iter_mut() {
            if s.kind == crate::contract::SurfaceKind::Wing {
                s.taper = 1.0;
                s.sweep_le_deg = 0.0;
                s.span_m = 20.0;
                s.area_m2 = 30.0;
            }
        }
        let vn = crate::vn::compute(&c).unwrap();
        let w = crate::wing::compute(&c, &vn).unwrap();
        let r = aileron_increment(&c, &w, 0.5, 1.0, 10.0).unwrap();
        let k = &r[0];
        let q = 0.5 * crate::atmosphere::RHO0 * k.v_eas_ms * k.v_eas_ms;
        assert!(
            (k.torsion_increment_nm + 0.1 * q * 1.5 * 1.5 * 5.0).abs()
                < 1e-6 * k.torsion_increment_nm.abs()
        );
        assert!(
            k.root_torsion_nm
                < w.cases
                    .iter()
                    .find(|x| x.label == k.label)
                    .unwrap()
                    .root
                    .torsion_nm
        );
    }
}
