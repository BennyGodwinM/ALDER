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
//! Not modelled: the rolling accelerations of the acrobatic category beyond the 60 % rule.

use crate::contract::{Category, CertBasis, Contract, Issue, Severity};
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

pub fn compute(c: &Contract, wing: &WingLoads) -> Result<RollingLoads, Vec<Issue>> {
    let part25 = c.aircraft.cert_basis == CertBasis::Far25;
    if !part25 && c.aircraft.cert_basis != CertBasis::Far23 {
        return Err(vec![Issue {
            severity: Severity::Error,
            path: "aircraft.cert_basis".into(),
            message: "rolling conditions are implemented for far23 and far25 only".into(),
            action: "Use cert_basis = \"far23\" or \"far25\".".into(),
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
    for k in &wing.cases {
        // Part 25: the unsymmetrical gust of 25.349(b) acts on the gust points of the V-n diagram.
        let wanted = if part25 {
            ["B+", "B-", "C+", "C-", "D+", "D-"].contains(&k.point.as_str())
        } else {
            k.point == "A" || (aerobatic && k.point == "F")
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
            net_rolling_moment_nm: sign(&k.root) - sign(&other),
            net_shear_n: k.root.shear_n - other.shear_n,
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
    Ok(RollingLoads {
        cases,
        assumptions: vec![
            format!(
                "Airload on the lightly loaded side is {:.0}% of the loaded side ({}).",
                frac * 100.0,
                if part25 { "25.349(b), printed p. 431" } else { "23.349(a)" }
            ),
            "Only the wing aerodynamic lift and section moment are scaled; inertia relief stays at 100% on both sides.".into(),
            "The rolling moment and shear are the difference of the two root resultants, reacted by the fuselage and centre section.".into(),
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
                    message: "25.349(a) rolling manoeuvres (steady roll rate at VA, VC, VD and the angular acceleration of outboard masses) are not modelled".into(),
                    action: "Provide them from a roll-manoeuvre analysis; they need aileron effectiveness and roll damping.".into(),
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
    })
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
        if !(k.point == "A" || k.point == "C+") {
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
    }
    if out.is_empty() {
        return Err(bad("no point A or C+ case found"));
    }
    Ok(out)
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
        })).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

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
