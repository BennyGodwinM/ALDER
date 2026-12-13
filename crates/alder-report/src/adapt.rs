//! Adapters from ALDER load engines to the report's result records.

use crate::results::*;
use alder_core::manifest::ResultRecord;
use alder_core::vn::{PointKind, VnResult};

const VN_FORMULA_NOTE: &str =
    "as implemented in alder-core::vn; the page check against the printed regulation is recorded in that module's documentation, not repeated by the report";

/// Convert the M1 V-n result (`alder vn`) to report records: one diagram per loading condition,
/// the governing points as load cases, and the method with its equations, assumptions and the
/// engine's own warnings as limitations.
pub fn from_vn(r: &VnResult) -> LoadsResults {
    let mut out = LoadsResults::default();
    for d in &r.diagrams {
        let mut curves = vec![VnCurve {
            name: "combined envelope".into(),
            clause: "14 CFR 23.333(b), 23.337, 23.341".into(),
            points: d.envelope.clone(),
        }];
        for (name, pts, clause) in [
            (
                "manoeuvre upper",
                &d.maneuver_upper,
                "14 CFR 23.333(b), 23.337(a)",
            ),
            (
                "manoeuvre lower",
                &d.maneuver_lower,
                "14 CFR 23.333(b), 23.337(b)",
            ),
            ("gust upper", &d.gust_upper, "14 CFR 23.333(c), 23.341"),
            ("gust lower", &d.gust_lower, "14 CFR 23.333(c), 23.341"),
        ] {
            if !pts.is_empty() {
                curves.push(VnCurve {
                    name: name.into(),
                    clause: clause.into(),
                    points: pts.clone(),
                });
            }
        }
        out.vn.push(VnDiagram {
            condition: d.condition.clone(),
            curves,
            corners: d
                .points
                .iter()
                .map(|p| VnCorner {
                    label: p.label.clone(),
                    eas_ms: p.v_eas_ms,
                    n: p.n,
                    clause: p.clause.clone(),
                })
                .collect(),
        });
        for p in d.points.iter().filter(|p| p.governs) {
            out.cases.push(LoadCase {
                id: format!("vn.{}.{}", d.condition.replace(' ', "-"), p.label),
                name: format!(
                    "{} ({})",
                    p.description,
                    if p.kind == PointKind::Gust {
                        "gust"
                    } else {
                        "manoeuvre"
                    }
                ),
                clause: p.clause.clone(),
                eas_ms: p.v_eas_ms,
                load_factor_n: p.n,
                mass_kg: d.mass_kg,
                condition: d.condition.clone(),
            });
        }
    }
    let mut limitations = vec![format!(
        "Formulas follow {}. Later amendments may reference consensus standards instead; confirm the means of compliance.",
        r.clause_set
    )];
    for i in &r.issues {
        limitations.push(format!("{}: {}. {}", i.path, i.message, i.action));
    }
    out.methods.push(Method {
        id: "vn".into(),
        name: "V-n manoeuvre and gust envelope (alder vn)".into(),
        equations: vec![
            Equation {
                id: "E-VN1".into(),
                name: "Positive limit manoeuvring load factor, normal and commuter".into(),
                expression: "n1 = min(2.1 + 24000 / (W + 10000), 3.8)".into(),
                symbols: vec![("W".into(), "design maximum take-off weight (lbf)".into()), ("n1".into(), "positive limit load factor".into())],
                source: format!("14 CFR 23.337(a), {VN_FORMULA_NOTE}"),
                verified_against: None,
            },
            Equation {
                id: "E-VN2".into(),
                name: "Negative limit manoeuvring load factor".into(),
                expression: "n- = -0.4 n1 (aerobatic: -0.5 n1)".into(),
                symbols: vec![("n-".into(), "negative limit load factor".into())],
                source: format!("14 CFR 23.337(b), {VN_FORMULA_NOTE}"),
                verified_against: None,
            },
            Equation {
                id: "E-VN3".into(),
                name: "Gust load factor".into(),
                expression: "n = 1 + Kg Ude V a / (498 W/S); Kg = 0.88 mu / (5.3 + mu); mu = 2 (W/S) / (rho c a g)".into(),
                symbols: vec![
                    ("W/S".into(), "wing loading (lbf/ft2)".into()),
                    ("V".into(), "equivalent airspeed (kt)".into()),
                    ("Ude".into(), "derived gust velocity (ft/s)".into()),
                    ("a".into(), "lift-curve slope (per rad)".into()),
                    ("c".into(), "mean geometric chord (ft)".into()),
                    ("rho".into(), "air density (slug/ft3)".into()),
                ],
                source: format!("14 CFR 23.341, {VN_FORMULA_NOTE}"),
                verified_against: None,
            },
        ],
        assumptions: r.assumptions.clone(),
        limitations,
    });
    out
}

/// One manifest record per governing V-n point, so every V-n number has a source on file.
pub fn vn_manifest_records(r: &VnResult, uses_estimated_inputs: bool) -> Vec<ResultRecord> {
    let mut v = Vec::new();
    for d in &r.diagrams {
        for p in d.points.iter().filter(|p| p.governs) {
            v.push(ResultRecord {
                id: format!("vn.{}.{}", d.condition.replace(' ', "-"), p.label),
                source: format!("{} [{}]", p.clause, r.clause_set),
                uses_estimated_inputs,
                verification: "computed by alder vn; not compared with an independent tool".into(),
            });
        }
    }
    v
}

/// Fill `base` from `auto` where `base` has nothing of its own (a results file wins).
pub fn merge_missing(base: &mut LoadsResults, auto: LoadsResults) {
    if base.vn.is_empty() && base.cases.is_empty() {
        base.vn = auto.vn;
        base.cases = auto.cases;
        base.methods.extend(auto.methods);
    }
}
