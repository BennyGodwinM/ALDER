//! Adapters from ALDER load engines to the report's result records.

use crate::results::*;
use alder_core::contract::Contract;
use alder_core::manifest::ResultRecord;
use alder_core::milspec::{self, MilClass};
use alder_core::vn::{PointKind, VnResult};
use alder_core::vn_user::UserLimits;
use alder_core::wing::WingLoads;
use alder_core::wingbox::BoxResult;

/// State the limit load factors of a `cert_basis = "none"` run. `mil` is the class and the basic
/// flight design gross weight when MIL-A-8861B(AS) Table I was chosen; otherwise `lim` holds the
/// user's own values.
pub fn limits_used(
    c: &Contract,
    lim: &UserLimits,
    mil: Option<(MilClass, Option<f64>)>,
) -> LimitsUsed {
    if let Some((class, basic_kg)) = mil {
        let t = class.table_i();
        let basic = match basic_kg {
            Some(w) => format!("{w} kg"),
            None => format!("{:.0} kg (taken as MTOW)", c.aircraft.mtow_kg),
        };
        let vg = if c.speeds.vg_eas_ms.is_some() {
            "66 ft/s at VG, "
        } else {
            ""
        };
        return LimitsUsed {
            label: format!("{} Table I limits, class {}", milspec::SOURCE, class.name()),
            statement: format!(
                "Limit load factors are from {} 3.1.1 Table I for airplane class {}: n+ = {:.1}, n- = {:.1} up to VH (taken as VC) and {:.1} at VL (taken as VD), at or below the basic flight design gross weight of {basic}. Above that weight the constant n.W rule applies. Gust velocities (3.5.1): {vg}50 ft/s at VH and 25 ft/s at VL.",
                milspec::SOURCE,
                class.name(),
                t.n_max_basic,
                t.n_min_vh_basic,
                t.n_min_vl,
            ),
        };
    }
    let gust = match (lim.ude_vc_fps, lim.ude_vd_fps) {
        (Some(c), Some(d)) => {
            format!("Derived gust velocities: {c} ft/s at VC and {d} ft/s at VD.")
        }
        (Some(c), None) => format!("Derived gust velocity: {c} ft/s at VC; none at VD."),
        (None, Some(d)) => format!("Derived gust velocity: {d} ft/s at VD; none at VC."),
        (None, None) => "No gust velocities were given, so there are no gust lines.".into(),
    };
    LimitsUsed {
        label: "user-defined limits".into(),
        statement: format!(
            "Limit load factors were entered by the user and are not taken from a regulation: n+ = {}, n- = {}, n at VD on the negative side = {}. {gust}",
            lim.n_pos, lim.n_neg, lim.n_vd_neg
        ),
    }
}

const VN_FORMULA_NOTE: &str =
    "as implemented in alder-core::vn; the page check against the printed regulation is recorded in that module's documentation, not repeated by the report";

/// Convert the M1 V-n result (`alder vn`) to report records: one diagram per loading condition,
/// the governing points as load cases, and the method with its equations, assumptions and the
/// engine's own warnings as limitations.
pub fn from_vn(r: &VnResult) -> LoadsResults {
    let mut out = LoadsResults::default();
    for d in &r.diagrams {
        let part = r.part;
        // The result's citations are already CS ones on a CS basis.
        let cs = r.clause_set.starts_with("CS");
        let cite = |s: String| {
            if cs {
                alder_core::basis::cs_text(&s)
            } else {
                s
            }
        };
        // A user, MIL or plugin envelope is no 14 CFR part: cite what it follows.
        let source = |what: &str| {
            if part == "user" {
                r.clause_set.clone()
            } else {
                cite(format!("14 CFR Part {part}, {what}"))
            }
        };
        let mut curves = vec![VnCurve {
            name: "combined envelope".into(),
            clause: source("V-n envelope"),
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
                    clause: source(what),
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
    let mut limitations = vec![if r.clause_set.starts_with("plugin ") {
        format!(
            "Limits and speeds follow {}, as declared by its author. ALDER applies them in the user-defined envelope shape and has not verified them against the source document.",
            r.clause_set
        )
    } else if r.clause_set.starts_with("MIL-") {
        format!(
            "Limits follow {}. No civil certification basis is applied; confirm the airplane specification and the means of compliance.",
            r.clause_set
        )
    } else if r.part == "user" {
        "The limit load factors and gust velocities are the user's own; no regulation is applied or cited.".to_string()
    } else {
        format!(
            "Formulas follow {}. Later amendments may reference consensus standards instead; confirm the means of compliance.",
            r.clause_set
        )
    }];
    for i in &r.issues {
        limitations.push(format!("{}: {}. {}", i.path, i.message, i.action));
    }
    out.methods.push(Method {
        id: "vn".into(),
        name: "V-n manoeuvre and gust envelope (alder vn)".into(),
        equations: if r.part == "user" && !r.clause_set.starts_with("plugin ") {
            user_vn_equations(r.clause_set.starts_with("MIL-"))
        } else {
            vn_equations(r.part, r.clause_set.starts_with("CS"))
        },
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

fn case_id(condition: &str, point: &str) -> String {
    format!("vn.{}.{}", condition.replace(' ', "-"), point)
}

fn wing_stations(w: &WingLoads, s: &[alder_core::wing::Resultant]) -> Vec<Station> {
    s.iter()
        .enumerate()
        .map(|(i, s)| Station {
            eta: w.eta[i],
            y_m: w.y_m[i],
            shear_n: s.shear_n,
            bending_nm: s.bending_nm,
            torque_nm: s.torsion_nm,
        })
        .collect()
}

/// Add the wing spanwise loads (`alder loads`) to `out`. The governing V-n points are already load
/// cases (same ids); a case is added for every other point the wing loads are computed for.
pub fn add_wing(out: &mut LoadsResults, w: &WingLoads) {
    for c in &w.cases {
        let id = case_id(&c.condition, &c.point);
        if !out.cases.iter().any(|k| k.id == id) {
            out.cases.push(LoadCase {
                id: id.clone(),
                name: c.label.clone(),
                clause: c.clause.clone(),
                eas_ms: c.v_eas_ms,
                load_factor_n: c.n,
                mass_kg: c.mass_kg,
                condition: c.condition.clone(),
            });
        }
        out.components.push(ComponentLoads {
            component: w.surface.clone(),
            case_id: id.clone(),
            case_name: None,
            clause: None,
            stations: wing_stations(w, &c.stations),
        });
        // Unpaired point masses: the left wing gets its own section, so it reaches the peaks.
        for (_, stations) in c.sides().skip(1) {
            out.components.push(ComponentLoads {
                component: format!("{} (left wing)", w.surface),
                case_id: id.clone(),
                case_name: None,
                clause: None,
                stations: wing_stations(w, stations),
            });
        }
        for (i, parts) in c.side_components().enumerate() {
            for k in parts {
                out.root_breakdown.push(RootBreakdown {
                    component: if i == 0 {
                        w.surface.clone()
                    } else {
                        format!("{} (left wing)", w.surface)
                    },
                    case_id: id.clone(),
                    contributor: k.name.clone(),
                    shear_n: k.root.shear_n,
                    bending_nm: k.root.bending_nm,
                    torque_nm: k.root.torsion_nm,
                });
            }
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
            span_load_equation(w.weissinger),
            Equation {
                id: "E-W2".into(),
                name: "Inertia relief".into(),
                expression: "w_i = - n g m_i for each wing-carried mass item".into(),
                symbols: vec![("n".into(), "load factor".into()), ("m_i".into(), "mass of item i (kg)".into())],
                source: "14 CFR 23.301(b) and 25.301(b): loads in equilibrium with inertia forces, considering each item of mass; statics".into(),
                verified_against: Some("14 CFR (2017) 23.301(b) printed p. 216 and 25.301(b) printed p. 422 (govinfo PDF); checked against the rendered printed page on 2026-12-23 by an ALDER development session".into()),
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

/// Equation E-W1: the method that spreads the wing lift along the span.
fn span_load_equation(weissinger: bool) -> Equation {
    if weissinger {
        return Equation {
            id: "E-W1".into(),
            name: "Weissinger spanwise lift distribution".into(),
            expression: "no flow through the wing at 3/4 chord from a lifting line at 1/4 chord and its trailing vortices: sum_j A_kj G_j = alpha_k; l(y) = rho V Gamma(y); Mach number by the Prandtl-Glauert stretch x/beta".into(),
            symbols: vec![
                ("l".into(), "lift per unit span (N/m)".into()),
                ("Gamma".into(), "circulation (m2/s), G = Gamma / V".into()),
                ("A_kj".into(), "upwash at control point k of horseshoe vortex j of unit circulation".into()),
                ("alpha_k".into(), "incidence at control point k: the wing's angle plus the linear twist".into()),
                ("beta".into(), "sqrt(1 - M^2)".into()),
            ],
            source: "J. Weissinger, NACA TM 1120 (1947); J. DeYoung and C. W. Harper, NACA Report 921 (1948)".into(),
            verified_against: Some("results compared with NACA Report 921 and the wind-tunnel pressure measurements of NACA TN 1476, not with a formula on a page: see the validation page on wing loads".into()),
        };
    }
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
        source: "O. Schrenk, NACA TM 948 (1940), untwisted wing".into(),
        verified_against: Some("O. Schrenk, NACA TM 948 (1940), printed pp. 2-3 (PDF pp. 6-7); checked against the rendered printed page on 2026-12-23 by an ALDER development session. It is an approximation: see the validation page on wing loads".into()),
    }
}

/// Manifest records for the wing results: one per case root load.
pub fn wing_manifest_records(w: &WingLoads, uses_estimated_inputs: bool) -> Vec<ResultRecord> {
    w.cases
        .iter()
        .map(|c| ResultRecord {
            id: format!("{}.root", case_id(&c.condition, &c.point)),
            source: format!(
                "{}; {} spanwise lift; statics",
                c.clause,
                if w.weissinger {
                    "Weissinger (NACA Report 921, 1948)"
                } else {
                    "Schrenk (NACA TM 948, 1940)"
                }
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

/// The equations of the envelope drawn from chosen limits (`alder_core::vn_user`), with the
/// MIL-A-8861B(AS) additions of `alder_core::milspec`. None is recorded as page-checked.
fn user_vn_equations(mil: bool) -> Vec<Equation> {
    let sym = |a: &str, b: &str| (a.to_string(), b.to_string());
    let note = "as implemented in alder-core; no page check is recorded";
    let k = if mil {
        "buffet factor of MIL-A-8861B(AS) Figure 2, positive side only"
    } else {
        "1 (no buffet factor)"
    };
    let mut v = vec![
        Equation {
            id: "E-VN1".into(),
            name: "Stall lines and limit load factors".into(),
            expression: "n = min(K rho0 V^2 CNmax / (2 W/S), n+); lower side n = max(-rho0 V^2 CNmin / (2 W/S), nL), nL = n- up to VC, then linear to n at VD".into(),
            symbols: vec![
                sym("V", "equivalent airspeed (m/s)"),
                sym("W/S", "wing loading (Pa)"),
                sym("K", k),
                sym("CNmax, CNmin", "maximum positive and negative (magnitude) normal force coefficient, taken as CL max"),
            ],
            source: format!("Stall-line statics, {note}"),
            verified_against: None,
        },
        Equation {
            id: "E-VN2".into(),
            name: "Rigid quasi-static gust load factor".into(),
            expression: "n = 1 +/- Kg Ude V a / (498 W/S); Kg = 0.88 mu / (5.3 + mu); mu = 2 (W/S) / (rho c a g)".into(),
            symbols: vec![
                sym("W/S", "wing loading (lbf/ft2)"),
                sym("V", "equivalent airspeed (kt)"),
                sym("Ude", "derived gust velocity (ft/s)"),
                sym("a", "lift-curve slope (per rad)"),
                sym("rho", "sea-level air density (slug/ft3)"),
                sym("c", "mean geometric chord (ft)"),
            ],
            source: format!(
                "{}, {note}",
                if mil {
                    "MIL-A-8861B(AS) 3.5.1 gust velocities with the subsonic alleviation factor of Figure 4"
                } else {
                    "Gust formula with the alleviation factor, no regulation applied"
                }
            ),
            verified_against: None,
        },
    ];
    if mil {
        v.push(Equation {
            id: "E-VN3".into(),
            name: "Constant n.W above the basic flight design gross weight".into(),
            expression: "n+ = max(n+b Wb / W, n+m); n- = min(n-b Wb / W, n-m)".into(),
            symbols: vec![
                sym("Wb", "basic flight design gross weight"),
                sym("W", "gross weight of the loading condition, above Wb"),
                sym("n+b, n-b", "Table I factors at the basic weight"),
                sym("n+m, n-m", "Table I factors at maximum design gross weight"),
            ],
            source: format!("MIL-A-8861B(AS) 3.1.1 Table I, {note}"),
            verified_against: None,
        });
    }
    v
}

fn vn_equations(part: &str, cs: bool) -> Vec<Equation> {
    let mut eqs = vn_equations_unchecked(part);
    if cs {
        for e in &mut eqs {
            e.source = alder_core::basis::cs_text(&e.source);
        }
    }
    with_page_checks(eqs)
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

fn slug(label: &str) -> String {
    // '+' stays, as in the V-n case ids: without it the B+ and B- gust cases share one id.
    label
        .chars()
        .map(|c| match c {
            '+' => c,
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        })
        .collect()
}

/// Id of a fuselage case in the report results.
pub fn fuselage_case_id(label: &str) -> String {
    format!("fuselage.{}", slug(label))
}

/// Add the fuselage loads (`alder fuselage`): shear, bending and torque by station for every case
/// (the station axis is the fuselage x position, `eta` the fraction of the length from the nose),
/// the contributors at the section of largest bending, and the method with its page checks.
pub fn add_fuselage(out: &mut LoadsResults, f: &alder_core::fuselage::FuselageLoads) {
    let len = (f.x_tail_m - f.x_nose_m).max(1e-9);
    // The report tables need every case on the same stations: use the union of all cases' stations
    // and interpolate linearly (the sections lie just past each load, so the diagrams are piecewise linear).
    let mut grid: Vec<f64> = f
        .cases
        .iter()
        .flat_map(|k| k.sections.iter().map(|s| s.x_m))
        .collect();
    grid.sort_by(|a, b| a.total_cmp(b));
    // The sections sit 1e-9 m either side of each load: a wider tolerance drops one side of a step
    // and the interpolation then draws it as a ramp to the next station.
    grid.dedup_by(|a, b| (*a - *b).abs() < 1e-11);
    let at = |secs: &[alder_core::fuselage::Section], x: f64| -> (f64, f64, f64) {
        let i = secs.partition_point(|s| s.x_m <= x);
        if i == 0 {
            let s = secs[0];
            return (s.shear_n, s.bending_nm, s.torsion_nm);
        }
        if i == secs.len() {
            let s = secs[i - 1];
            return (s.shear_n, s.bending_nm, s.torsion_nm);
        }
        let (a, b) = (secs[i - 1], secs[i]);
        let t = (x - a.x_m) / (b.x_m - a.x_m).max(1e-12);
        let l = |u: f64, v: f64| u + t * (v - u);
        (
            l(a.shear_n, b.shear_n),
            l(a.bending_nm, b.bending_nm),
            l(a.torsion_nm, b.torsion_nm),
        )
    };
    for k in f.cases.iter().filter(|k| !k.sections.is_empty()) {
        let id = fuselage_case_id(&k.label);
        out.components.push(ComponentLoads {
            component: "fuselage".into(),
            case_id: id.clone(),
            case_name: Some(k.label.clone()),
            clause: Some(k.clause.clone()),
            stations: grid
                .iter()
                .map(|&x| {
                    let (v, m, t) = at(&k.sections, x);
                    Station {
                        eta: (x - f.x_nose_m) / len,
                        y_m: x,
                        shear_n: v,
                        bending_nm: m,
                        torque_nm: t,
                    }
                })
                .collect(),
        });
        for c in &k.components {
            out.root_breakdown.push(RootBreakdown {
                component: "fuselage".into(),
                case_id: id.clone(),
                contributor: c.name.clone(),
                shear_n: c.shear_n,
                bending_nm: c.bending_nm,
                torque_nm: c.torsion_nm,
            });
        }
    }
    let mut equations = vec![Equation {
        id: "E-F1".into(),
        name: "Shear and bending moment as resultants forward of a station".into(),
        expression: "V(x) = sum of loads forward of x; M(x) = sum of their moments about x (vertical and lateral free bodies in equilibrium)".into(),
        symbols: vec![("V".into(), "shear (N)".into()), ("M".into(), "moment (N.m)".into())],
        source: "statics (definition)".into(),
        verified_against: Some("definition".into()),
    }];
    if f.pressure_delta_p_pa.is_some() {
        let clause = if f.pressure_clause.starts_with("CS ") {
            f.pressure_clause.clone()
        } else {
            format!("14 CFR {}", f.pressure_clause)
        };
        equations.push(Equation {
            id: "E-F2".into(),
            name: "Pressure differential load".into(),
            expression: format!(
                "axial N = {} dp A; hoop q = {} dp r",
                f.pressure_factor, f.pressure_factor
            ),
            symbols: vec![
                ("dp".into(), "maximum relief valve setting (Pa)".into()),
                ("A".into(), "cross-section area (m2)".into()),
                ("r".into(), "larger half-dimension (m)".into()),
            ],
            verified_against: alder_core::verification::describe(&clause),
            source: clause,
        });
    }
    if !f.crash_items.is_empty() {
        let part25 = f.crash_items.iter().any(|i| i.clause.contains("25."));
        let cs = f.crash_items.iter().any(|i| i.clause.starts_with("CS "));
        let clause = match (part25, cs) {
            (true, false) => "14 CFR 25.561(b)(3)",
            (false, false) => "14 CFR 23.561(b)",
            (true, true) => "CS 25.561(b)(3)",
            (false, true) => "CS 23.561(b)",
        };
        equations.push(Equation {
            id: "E-F3".into(),
            name: "Emergency landing inertia loads".into(),
            expression: "F = n_dir m g for each occupant or cabin item, n_dir the ultimate factor of the clause for each direction".into(),
            symbols: vec![("m".into(), "item mass (kg)".into())],
            verified_against: alder_core::verification::describe(clause),
            source: clause.into(),
        });
    }
    let limitations = f
        .issues
        .iter()
        .map(|i| format!("{}: {}. {}", i.path, i.message, i.action))
        .collect();
    out.methods.push(Method {
        id: "fuselage".into(),
        name: "Fuselage loads, quasi-static free bodies".into(),
        equations,
        assumptions: f.assumptions.clone(),
        limitations,
    });
}

/// Manifest records for the fuselage results: one per case.
pub fn fuselage_manifest_records(
    f: &alder_core::fuselage::FuselageLoads,
    uses_estimated_inputs: bool,
) -> Vec<ResultRecord> {
    f.cases
        .iter()
        .map(|k| ResultRecord {
            id: format!("{}.peak", fuselage_case_id(&k.label)),
            source: format!("{}; statics", k.clause),
            uses_estimated_inputs,
            verification: "computed by alder fuselage; free body closes within the reported force and moment closure; not compared with an independent tool".into(),
        })
        .collect()
}

const BOX_NOTE: &str = "alder box, preliminary sizing";
const ASM1: &str = "NASA TM X-73305, Astronautic Structures Manual, volume I";
const ASM2: &str = "NASA TM X-73306, Astronautic Structures Manual, volume II";
const TN3781: &str =
    "NACA TN 3781 (Gerard and Becker, Handbook of Structural Stability Part I, 1957)";
const TN3784: &str = "NACA TN 3784 (Gerard, Handbook of Structural Stability Part IV, 1957)";
const TN2661: &str =
    "NACA TN 2661 (Kuhn, Peterson and Levin, A Summary of Diagonal Tension Part I, 1952)";

/// Equations of the wing box margins with their verification status. An equation is marked verified
/// only where a printed source page was read and compared; what that page does not cover is said in
/// the same text.
fn box_equations() -> Vec<Equation> {
    let sym = |a: &str, b: &str| (a.to_string(), b.to_string());
    vec![
        Equation {
            id: "E-B1".into(),
            name: "Cap stress from bending (two lumped caps)".into(),
            expression: "sigma_u = M / (A_u h); sigma_l = M / (A_l h)".into(),
            symbols: vec![sym("M", "bending moment (N.m)"), sym("A", "cap area (m2)"), sym("h", "distance between cap centroids (m)")],
            source: format!("{TN2661} equations (1) and (4); Megson, Aircraft Structures for Engineering Students; Niu, Airframe Stress Analysis and Sizing; {BOX_NOTE}"),
            verified_against: Some(format!("{TN2661}, equations (1) and (4), printed pp. 5 and 6, read from the page images: sigma = M / (h_e A_F) for a beam whose flanges carry the bending (checked by ALDER, 2026-12-23)")),
        },
        Equation {
            id: "E-B2".into(),
            name: "Torsion shear flow of the closed cell (Bredt-Batho)".into(),
            expression: "q = T / (2 b h)".into(),
            symbols: vec![sym("T", "torque (N.m)"), sym("b", "width between webs (m)"), sym("h", "depth (m)")],
            source: format!("{ASM2}, section B8.3.0; Megson, chapter on torsion of closed sections; {BOX_NOTE}"),
            verified_against: Some(format!("{ASM2}, section B8.3.0, pages 6 and 13 (q = M_t / (2 A)) and Example Problem 1, pages 20 and 21, read from the page images (checked by ALDER, 2026-12-23)")),
        },
        Equation {
            id: "E-B3".into(),
            name: "Web shear stress".into(),
            expression: "tau_i = V_i / (h t_i) + q / t_i, V_i = V t_i / (t_f + t_r)".into(),
            symbols: vec![sym("V", "shear force (N)"), sym("t", "web thickness (m)"), sym("q", "torsion shear flow (N/m)")],
            source: format!("{TN2661} equation (5) (Megson; Niu); shear shared by thickness and flows added in magnitude, which is conservative; {BOX_NOTE}"),
            verified_against: Some(format!("{TN2661}, equation (5), printed p. 6, and Example 1, printed p. 57, read from the page images: q = S / h_e and tau = P / (h_e t). Sharing the shear between two webs by thickness and adding the torsion flow in magnitude are ALDER's assumptions, not on those pages (checked by ALDER, 2026-12-23)")),
        },
        Equation {
            id: "E-B4".into(),
            name: "Compression buckling of a simply supported plate".into(),
            expression: "sigma_cr = k pi^2 E / (12 (1 - nu^2)) (t / b)^2, k = min over m of (m b / a + a / (m b))^2".into(),
            symbols: vec![sym("a", "panel length along the load (m)"), sym("b", "panel width (m)"), sym("t", "thickness (m)"), sym("E, nu", "modulus (Pa) and Poisson ratio")],
            source: format!("Timoshenko and Gere, Theory of Elastic Stability; {TN3781} Fig. 14; {BOX_NOTE}"),
            verified_against: Some(format!("{TN3781}, Fig. 14 curve C (printed p. 80), read from the page image: k = 4 for long plates with cusps at a/b = 1.41 and 2.45, as the formula gives. The closed form was compared with the curve, not derived from the page (checked by ALDER, 2026-12-17)")),
        },
        Equation {
            id: "E-B5".into(),
            name: "Shear buckling of a simply supported plate".into(),
            expression: "tau_cr = ks pi^2 E / (12 (1 - nu^2)) (t / b)^2, ks = 5.34 + 4 (b/a)^2 (b the shorter side)".into(),
            symbols: vec![sym("ks", "shear buckling coefficient"), sym("a, b", "long and short side (m)")],
            source: format!("Timoshenko and Gere; Bruhn, Analysis and Design of Flight Vehicle Structures; {TN3781} Fig. 23; {BOX_NOTE}"),
            verified_against: Some(format!("{TN3781}, Fig. 23 (printed p. 89), read from the page image: ks = 5.35 for a long plate with simply supported edges (ALDER uses 5.34, 0.2 % lower) and ks / ks_inf about 1.74 at b/a = 1 (closed form 9.34 / 5.34 = 1.75). The closed form itself is not printed on that page (checked by ALDER, 2026-12-17)")),
        },
        Equation {
            id: "E-B6".into(),
            name: "Compression and shear interaction".into(),
            expression: "R_c + R_s^2 = 1".into(),
            symbols: vec![sym("R_c", "compressive stress over its buckling stress"), sym("R_s", "shear stress over its buckling stress")],
            source: format!("Stowell and Schwartz, reported in {TN3781} eq. (55); Peery; Bruhn; {BOX_NOTE}"),
            verified_against: Some(format!("{TN3781}, equation (55), printed p. 38, read from the page image. The page states it for long panels with equal edge restraint; ALDER applies it to finite panels (checked by ALDER, 2026-12-17)")),
        },
        Equation {
            id: "E-B7".into(),
            name: "Johnson-Euler plasticity cutoff".into(),
            expression: "F_cr = sigma_E up to F/2, then F (1 - F / (4 sigma_E))".into(),
            symbols: vec![sym("sigma_E", "elastic buckling stress (Pa)"), sym("F", "reference yield strength (Pa)")],
            source: format!("{ASM2}, Fig. C1.3.2-3 (Johnson 2.0 parabola); Bruhn; Niu; Peery; {BOX_NOTE}"),
            verified_against: Some(format!("{ASM2}, Fig. C1.3.2-3, section C1 page 20, read from the page image. The figure gives it for columns; ALDER also applies it to plate buckling, which the figure does not cover (checked by ALDER, 2026-12-22)")),
        },
        Equation {
            id: "E-B8".into(),
            name: "Stringer crippling (Gerard)".into(),
            expression: "F_cc / F_cy = beta [ (g t^2 / A) (eta E / F_cy)^p ]^m, held at 0.75 F_cy; eta = (1 + 3 (s_cl / s_cr) f) / (1 + 3 f)".into(),
            symbols: vec![
                sym("beta, m, p, g", "1 corner: 0.57 (extruded) or 0.59 (formed), 0.85, 1/2, 2; 2 corners: 3.6 or 3.3, 0.75, 1/3, 1; 3 or more: 1.2 or 1.1, 0.85, 1/2, number of corners"),
                sym("t, A", "stringer thickness (m) and cross-section area (m2)"),
                sym("eta, f, s_cl/s_cr", "cladding factor of equation (66): cladding_fraction f (0 for bare material, eta = 1) and cladding_stress_ratio (0 unless given)"),
            ],
            source: format!("{TN3784} equations (61), (75), (A6), tables 13 to 15; Needham 1954 as reported there; {BOX_NOTE}"),
            verified_against: Some(format!("{TN3784}, printed pp. 41, 42, 45 to 47, 59 and 60 (equations (61), (75), (A4) to (A8), tables 13 to 15), read from the page images. The lowest listed beta is used; the 0.75 cap stands in for the buckling-stress branch, which ALDER does not compute. Needham's own paper was not available (checked by ALDER, 2026-12-17; table 15 and equation (66), printed p. 35, on 2026-12-23)")),
        },
        Equation {
            id: "E-B9".into(),
            name: "Margin of safety".into(),
            expression: "MS = allowable / applied - 1".into(),
            symbols: vec![sym("MS", "margin of safety; negative fails")],
            source: "definition".into(),
            verified_against: Some("definition".into()),
        },
        Equation {
            id: "E-B10".into(),
            name: "Stringer column between ribs".into(),
            expression: "F_c = c pi^2 E / (L/rho)^2, and below F'/2 slenderness F' [1 - F' (L/rho)^2 / (4 c pi^2 E)]".into(),
            symbols: vec![
                sym("c", "end fixity coefficient (1 = pin ended)"),
                sym("L, rho", "rib pitch and radius of gyration (m)"),
                sym("F'", "lower of the crippling and compressive yield stresses (Pa)"),
            ],
            source: format!("{ASM2}, section C1.3, Fig. C1.3.2-3; {BOX_NOTE}"),
            verified_against: Some(format!("{ASM2}, Fig. C1.3.2-3, section C1 page 20, read from the page image; torsional instability is not covered (checked by ALDER, 2026-12-22)")),
        },
        Equation {
            id: "E-B11".into(),
            name: "Fastened joint stresses".into(),
            expression: "tau = P / (planes pi d^2 / 4), f_br = P / (d t), net tension over the area less the holes; P includes the fitting factor 1.15".into(),
            symbols: vec![sym("P", "load per fastener, equal sharing (N)"), sym("d, t", "fastener diameter and sheet thickness (m)")],
            source: format!("{ASM1}, section B1.1.1; 14 CFR 23.625(a), 25.625(a); {BOX_NOTE}"),
            verified_against: Some(format!("{ASM1}, section B1.1.1, pages 1 and 2; 14 CFR (2017) 23.625 p. 245 and 25.625 p. 455, read from the page images (checked by ALDER, 2026-12-22). The shear-out form P / (2 t (e - d/2)) is not in those pages and is not verified")),
        },
    ]
}

/// Add the wing box margins to the report results.
pub fn add_wing_box(out: &mut LoadsResults, b: &BoxResult) {
    out.wing_box = Some(box_margins(b));
    add_box_method(out, b);
}

/// Add the margins of one tail box to the report results.
pub fn add_tail_box(out: &mut LoadsResults, b: &BoxResult) {
    out.tail_boxes.push(box_margins(b));
    add_box_method(out, b);
}

/// Add the fuselage station margins to the report results.
pub fn add_fuselage_box(out: &mut LoadsResults, b: &BoxResult) {
    out.fuselage_box = Some(box_margins(b));
    add_box_method(out, b);
}

fn box_margins(b: &BoxResult) -> BoxMargins {
    BoxMargins {
        surface: b.surface.clone(),
        ultimate_factor: b.ultimate_factor,
        sections: b
            .sections
            .iter()
            .map(|s| BoxSectionRecord {
                eta: s.eta,
                y_m: s.y_m,
                checks: s
                    .checks
                    .iter()
                    .map(|k| BoxCheckRecord {
                        element: k.element.clone(),
                        check: k.check.clone(),
                        mode: k.mode.clone(),
                        applied_pa: k.applied_pa,
                        allowable_pa: k.allowable_pa,
                        margin: k.margin.is_finite().then_some(k.margin),
                        case: k.case.clone(),
                        method: k.method.clone(),
                    })
                    .collect(),
            })
            .collect(),
        assumptions: b.assumptions.clone(),
        warnings: b
            .issues
            .iter()
            .map(|i| format!("{}: {}. {}", i.path, i.message, i.action))
            .collect(),
    }
}

/// The box method, listed once however many boxes there are.
fn add_box_method(out: &mut LoadsResults, b: &BoxResult) {
    if out.methods.iter().any(|m| m.id == "wing_box") {
        return;
    }
    out.methods.push(Method {
        id: "wing_box".into(),
        name: format!("Box margins of safety, preliminary sizing ({})", b.surface),
        equations: box_equations(),
        assumptions: b.assumptions.clone(),
        limitations: vec![
            "Preliminary sizing, not a stress substantiation: it does not replace the finite element model, the stress report or test evidence.".into(),
            "Allowables are the user's; each must have a source in the contract.".into(),
        ],
    });
}

/// Manifest record for the wing box margins.
pub fn wing_box_manifest_records(uses_estimated_inputs: bool) -> Vec<ResultRecord> {
    vec![ResultRecord {
        id: "wing_box.margins".into(),
        source: format!("thin-walled beam and plate theory, Gerard crippling ({TN3784}); {BOX_NOTE}"),
        uses_estimated_inputs,
        verification: "computed by alder box; hand-calculated in tests; formulas E-B1 to E-B8, E-B10 and E-B11 compared with NACA TN 2661, 3781 and 3784 and NASA TM X-73305 and 73306 pages; E-B9 is a definition; the joint shear-out form is unverified".into(),
    }]
}

/// Add the dynamic gust response (modal strip model) to the report results.
pub fn add_gust_dynamic(out: &mut LoadsResults, g: &alder_core::gust25::GustResult) {
    // speed points left out because the twisting wing is unstable there
    let missing: Vec<String> = g
        .issues
        .iter()
        .filter(|i| i.path == "flexible" && i.severity == alder_core::contract::Severity::Error)
        .map(|i| format!("NOT COMPUTED: {}", i.message))
        .collect();
    if g.dynamic.is_empty() && missing.is_empty() {
        return;
    }
    out.gust_dynamic = Some(GustDynamic {
        clause_set: g.clause_set.clone(),
        rows: g
            .dynamic
            .iter()
            .map(|d| GustDynRow {
                condition: d.condition.clone(),
                mass_kg: d.mass_kg,
                label: d.label.clone(),
                v_eas_ms: d.v_eas_ms,
                source: d.source.clone(),
                channels: d
                    .channels
                    .iter()
                    .map(|c| GustDynChannel {
                        quantity: c.flexible.name.to_string(),
                        unit: c.flexible.unit.to_string(),
                        altitude_m: c.altitude_m,
                        h_ft: c.flexible.h_ft,
                        uds_fps: c.flexible.uds_fps,
                        flexible_peak: c.flexible.peak(),
                        rigid_peak: c.rigid.peak(),
                        correlated: c
                            .flexible
                            .correlated
                            .iter()
                            .map(|(n, v)| (n.to_string(), *v))
                            .collect(),
                    })
                    .collect(),
            })
            .collect(),
        assumptions: {
            let mut a = missing;
            a.extend(g.assumptions.iter().cloned());
            if !g.devices.is_empty() {
                a.push("The loads with speed-control devices extended (25.373(a)) are not in the tables of this section; they are in the gust and turbulence analyses of this report, or run `alder gust`.".into());
            }
            a
        },
    });
}

/// Manifest record for the dynamic gust response.
pub fn gust_dynamic_manifest_records(uses_estimated_inputs: bool) -> Vec<ResultRecord> {
    vec![ResultRecord {
        id: "gust.dynamic".into(),
        source: "14 CFR 25.341(a) and AC 25.341-1 (12/12/14), modal strip model with indicial lift"
            .into(),
        uses_estimated_inputs,
        verification: "computed by alder gust; not independently verified; not a compliance method"
            .into(),
    }]
}

/// Manifest records of the analyses of Sections 12 and 13.
pub fn analysis_manifest_records(
    analyses: &[crate::results::Analysis],
    estimated_inputs: bool,
) -> Vec<ResultRecord> {
    analyses
        .iter()
        .filter(|a| a.not_computed.is_none())
        .map(|a| {
            let clauses = a.clauses();
            ResultRecord {
                id: format!("analysis.{}", a.id),
                source: if clauses.is_empty() {
                    a.basis.clone()
                } else {
                    format!("{} [{}]", a.basis, clauses.join(", "))
                },
                uses_estimated_inputs: estimated_inputs || a.estimated,
                verification: format!("computed by alder {}; {}", a.command, a.verification)
                    .trim_end_matches("; ")
                    .to_string(),
            }
        })
        .collect()
}
