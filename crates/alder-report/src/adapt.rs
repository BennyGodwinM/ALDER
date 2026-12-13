//! Adapters from ALDER load engines to the report's result records.

use crate::results::*;
use alder_core::manifest::ResultRecord;
use alder_core::vn::{PointKind, VnResult};
use alder_core::wing::WingLoads;

const VN_FORMULA_NOTE: &str =
    "as implemented in alder-core::vn; the page check against the printed regulation is recorded in that module's documentation, not repeated by the report";

/// Convert the M1 V-n result (`alder vn`) to report records: one diagram per loading condition,
/// the governing points as load cases, and the method with its equations, assumptions and the
/// engine's own warnings as limitations.
pub fn from_vn(r: &VnResult) -> LoadsResults {
    let mut out = LoadsResults::default();
    for d in &r.diagrams {
        let part = r.part;
        let mut curves = vec![VnCurve {
            name: "combined envelope".into(),
            clause: format!("14 CFR Part {part}, V-n envelope"),
            points: d.envelope.clone(),
        }];
        for (name, pts, what) in [
            ("manoeuvre upper", &d.maneuver_upper, "manoeuvre envelope"),
            ("manoeuvre lower", &d.maneuver_lower, "manoeuvre envelope"),
            ("gust upper", &d.gust_upper, "gust lines"),
            ("gust lower", &d.gust_lower, "gust lines"),
        ] {
            if !pts.is_empty() {
                curves.push(VnCurve {
                    name: name.into(),
                    clause: format!("14 CFR Part {part}, {what}"),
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
        equations: vn_equations(r.part),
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

const WING_NOTE: &str =
    "as implemented in alder-core::wing; the report did not check it against the source page";

fn case_id(condition: &str, point: &str) -> String {
    format!("vn.{}.{}", condition.replace(' ', "-"), point)
}

/// Add the wing spanwise loads (`alder loads`) to `out`. The load cases are the governing V-n
/// points already present (same ids), so only the distributions, the root breakdown and the method
/// are added.
pub fn add_wing(out: &mut LoadsResults, w: &WingLoads) {
    for c in &w.cases {
        let id = case_id(&c.condition, &c.point);
        out.components.push(ComponentLoads {
            component: w.surface.clone(),
            case_id: id.clone(),
            stations: c
                .stations
                .iter()
                .enumerate()
                .map(|(i, s)| Station {
                    eta: w.eta[i],
                    y_m: w.y_m[i],
                    shear_n: s.shear_n,
                    bending_nm: s.bending_nm,
                    torque_nm: s.torsion_nm,
                })
                .collect(),
        });
        for k in &c.components {
            out.root_breakdown.push(RootBreakdown {
                component: w.surface.clone(),
                case_id: id.clone(),
                contributor: k.name.clone(),
                shear_n: k.root.shear_n,
                bending_nm: k.root.bending_nm,
                torque_nm: k.root.torsion_nm,
            });
        }
    }
    let mut limitations = vec![format!(
        "Section moment coefficient about the quarter chord: {} ({}).",
        w.cm_ac, w.cm_ac_basis
    )];
    for i in &w.issues {
        limitations.push(format!("{}: {}. {}", i.path, i.message, i.action));
    }
    out.methods.push(Method {
        id: "wing".into(),
        name: format!("Wing spanwise loads, quasi-static ({})", w.surface),
        equations: vec![
            Equation {
                id: "E-W1".into(),
                name: "Schrenk spanwise lift distribution".into(),
                expression: "l(y) = (L / S) (c(y) + c_ell(y)) / 2; c_ell(y) = (4 S / (pi b)) sqrt(1 - (2y/b)^2)".into(),
                symbols: vec![
                    ("l".into(), "lift per unit span (N/m)".into()),
                    ("L".into(), "wing lift (N)".into()),
                    ("S".into(), "wing area (m2)".into()),
                    ("b".into(), "span (m)".into()),
                    ("c(y)".into(), "local chord (m)".into()),
                ],
                source: format!("O. Schrenk, NACA TM 948 (1940), {WING_NOTE}"),
                verified_against: None,
            },
            Equation {
                id: "E-W2".into(),
                name: "Inertia relief".into(),
                expression: "w_i = - n g m_i for each wing-carried mass item".into(),
                symbols: vec![("n".into(), "load factor".into()), ("m_i".into(), "mass of item i (kg)".into())],
                source: format!("statics (definition), {WING_NOTE}"),
                verified_against: None,
            },
            Equation {
                id: "E-W3".into(),
                name: "Shear, bending moment and torsion as resultants outboard of a station".into(),
                expression: "V(y) = sum of outboard vertical loads; M(y) = sum of outboard moments about the elastic axis at y".into(),
                symbols: vec![("V".into(), "shear (N)".into()), ("M".into(), "moment (N.m)".into())],
                source: "statics (definition)".into(),
                verified_against: Some("definition".into()),
            },
        ],
        assumptions: w.assumptions.clone(),
        limitations,
    });
}

/// Manifest records for the wing results: one per case root load.
pub fn wing_manifest_records(w: &WingLoads, uses_estimated_inputs: bool) -> Vec<ResultRecord> {
    w.cases
        .iter()
        .map(|c| ResultRecord {
            id: format!("{}.root", case_id(&c.condition, &c.point)),
            source: format!(
                "{}; Schrenk (NACA TM 948, 1940) spanwise lift; statics",
                c.clause
            ),
            uses_estimated_inputs,
            verification: "computed by alder loads; not compared with an independent tool".into(),
        })
        .collect()
}

/// Fill in the recorded page check (`alder_core::verification`) for each equation whose source
/// names a regulation section that was checked against the printed page.
fn with_page_checks(eqs: Vec<Equation>) -> Vec<Equation> {
    eqs.into_iter()
        .map(|mut e| {
            if e.verified_against.is_none() {
                e.verified_against = alder_core::verification::describe(&e.source);
            }
            e
        })
        .collect()
}

fn vn_equations(part: &str) -> Vec<Equation> {
    with_page_checks(vn_equations_unchecked(part))
}

fn vn_equations_unchecked(part: &str) -> Vec<Equation> {
    let sym = |a: &str, b: &str| (a.to_string(), b.to_string());
    if part == "25" {
        return vec![
            Equation {
                id: "E-VN1".into(),
                name: "Limit manoeuvring load factor".into(),
                expression: "n1 = clamp(2.1 + 24000 / (W + 10000), 2.5, 3.8)".into(),
                symbols: vec![sym("W", "maximum take-off weight (lbf)"), sym("n1", "positive limit load factor")],
                source: format!("14 CFR 25.337(b), {VN_FORMULA_NOTE}"),
                verified_against: None,
            },
            Equation {
                id: "E-VN3".into(),
                name: "Preliminary rigid gust load factor (not a 25.341 means of compliance)".into(),
                expression: "n = 1 + Kg Uds V a / (498 W/S), Uds = Uref (Fg = 1); Kg = 0.88 mu / (5.3 + mu); mu = 2 (W/S) / (rho c a g)".into(),
                symbols: vec![
                    sym("W/S", "wing loading (lbf/ft2)"),
                    sym("V", "equivalent airspeed (kt)"),
                    sym("Uref", "reference gust velocity, 25.341(a)(5) (ft/s)"),
                    sym("a", "lift-curve slope (per rad)"),
                ],
                source: format!("Part 23 form with the Part 25 reference gust velocity; not 25.341 compliance, {VN_FORMULA_NOTE}"),
                verified_against: None,
            },
        ];
    }
    if part != "23" {
        return Vec::new();
    }
    vec![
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
    ]
}
