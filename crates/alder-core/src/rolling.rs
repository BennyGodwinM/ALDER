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
//! Not modelled: the aileron-deflection conditions and the moment coefficient increment of
//! 23.349(b), and the rolling accelerations of the acrobatic category beyond the 60 % rule.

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
    if c.aircraft.cert_basis != CertBasis::Far23 {
        return Err(vec![Issue {
            severity: Severity::Error,
            path: "aircraft.cert_basis".into(),
            message: "rolling conditions are implemented for far23 only".into(),
            action: "Use cert_basis = \"far23\".".into(),
        }]);
    }
    let aerobatic = c.aircraft.category == Category::GaAerobatic;
    let frac = if aerobatic { 0.60 } else { 0.75 };
    let mut cases = Vec::new();
    for k in &wing.cases {
        let wanted = k.point == "A" || (aerobatic && k.point == "F");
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
            clause: format!("23.349(a)({}), {}", if aerobatic { 1 } else { 2 }, k.clause),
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
            message: "no condition A case found".into(),
            action: "Check that the V-n diagram has a governing point A.".into(),
        }]);
    }
    Ok(RollingLoads {
        cases,
        assumptions: vec![
            format!("Airload on the lightly loaded side is {:.0}% of the loaded side (23.349(a)).", frac * 100.0),
            "Only the wing aerodynamic lift and section moment are scaled; inertia relief stays at 100% on both sides.".into(),
            "The rolling moment and shear are the difference of the two root resultants, reacted by the fuselage and centre section.".into(),
        ],
        issues: vec![Issue {
            severity: Severity::Warning,
            path: "rolling".into(),
            message: "aileron deflection conditions and the moment increment of 23.349(b) are not modelled".into(),
            action: "Add them before relying on aileron and wing torsion loads.".into(),
        }],
    })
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
