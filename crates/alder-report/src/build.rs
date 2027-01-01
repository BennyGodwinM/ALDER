//! Builds the report document from the contract, the run manifest and (optionally) load results.
//! Sections whose results do not exist yet are marked `Pending`; nothing is invented. The
//! equations, assumptions and limitations state only what the run's methods reported plus the
//! fixed statements about this report itself.

use crate::model::*;
use crate::results::*;
use alder_core::contract::{validate, Basis, CertBasis, Contract, Severity, SurfaceKind};
use alder_core::manifest::RunManifest;
use serde::Serialize;

pub struct Input<'a> {
    pub contract: &'a Contract,
    pub manifest: &'a RunManifest,
    pub results: Option<&'a LoadsResults>,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub title: Option<String>,
    pub author: Option<String>,
    /// Report date as text. The report never reads the clock, so identical input gives an
    /// identical report.
    pub date: Option<String>,
    pub revision: String,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            title: None,
            author: None,
            date: None,
            revision: "A".into(),
        }
    }
}

// Section numbers (single source for cross-references in the text).
const S_INTRO: usize = 1;
const S_EQ: usize = 2;
const S_ASSUME: usize = 3;
const S_INPUT: usize = 4;
const S_CERT: usize = 5;
const S_CASES: usize = 6;
const S_VN: usize = 7;
const S_COMP: usize = 8;
const S_CRIT: usize = 9;
const S_BOX: usize = 10;
const S_GUST: usize = 11;
const S_LOADS: usize = 12;
const S_MIL: usize = 13;
const S_FEA: usize = 14;
const S_TRACE: usize = 15;
const S_OPEN: usize = 16;

/// Four significant figures, for plugin values of any magnitude.
fn sig(x: f64) -> String {
    if x == 0.0 || !x.is_finite() {
        return num(x, 0);
    }
    let dp = (3 - x.abs().log10().floor() as i32).clamp(0, 9) as usize;
    num(x, dp)
}

fn tag<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(other) => other.to_string(),
        Err(_) => String::new(),
    }
}

/// Fixed-decimal number as the report prints it (no negative zero, `n/a` when not finite).
pub fn num(x: f64, dp: usize) -> String {
    if !x.is_finite() {
        return "n/a".into();
    }
    let s = format!("{x:.dp$}");
    if s.trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.')
    {
        s.trim_start_matches('-').to_string()
    } else {
        s
    }
}

fn opt(x: Option<f64>, dp: usize) -> String {
    x.map(|v| num(v, dp)).unwrap_or_else(|| "-".into())
}

fn v3(p: [f64; 3]) -> String {
    format!("[{}, {}, {}]", num(p[0], 3), num(p[1], 3), num(p[2], 3))
}

fn s(x: &str) -> String {
    x.to_string()
}

struct B(Vec<Block>);

impl B {
    fn h2(&mut self, n: usize, t: &str) {
        self.0.push(Block::Heading {
            level: 2,
            text: format!("{n} {t}"),
        });
    }
    fn h3(&mut self, t: &str) {
        self.0.push(Block::Heading {
            level: 3,
            text: s(t),
        });
    }
    fn p(&mut self, t: impl Into<String>) {
        self.0.push(Block::Para { text: t.into() });
    }
    fn bullets(&mut self, items: Vec<String>) {
        self.0.push(Block::Bullets { items });
    }
    fn pending(&mut self, t: impl Into<String>) {
        self.0.push(Block::Pending { text: t.into() });
    }
    fn table(&mut self, id: &str, caption: &str, head: &[&str], rows: Vec<Vec<String>>) {
        self.0.push(Block::Table {
            id: s(id),
            caption: s(caption),
            head: head.iter().map(|h| s(h)).collect(),
            rows,
        });
    }
}

/// One section of further analyses: a subsection per analysis, tables numbered through the section.
fn analysis_section(b: &mut B, n: usize, list: &[&Analysis]) {
    let mut table = 0;
    for (i, a) in list.iter().enumerate() {
        b.h3(&format!("{n}.{} {}", i + 1, a.title));
        b.p(format!(
            "Basis: {}. Command: alder {}.{}",
            a.basis,
            a.command,
            if a.estimated {
                " ESTIMATE: the method is ALDER's estimate, not a printed method."
            } else {
                ""
            }
        ));
        if !a.verification.is_empty() {
            b.p(format!(
                "Verification: {}.",
                a.verification.trim_end_matches('.')
            ));
        }
        if !a.inputs.is_empty() {
            b.p("Inputs given outside the contract:");
            b.bullets(a.inputs.iter().map(|(k, v)| format!("{k}: {v}")).collect());
        }
        for note in &a.notes {
            b.p(note.clone());
        }
        if let Some(why) = &a.not_computed {
            b.pending(format!("Not computed. {why}"));
        }
        for t in &a.tables {
            table += 1;
            let head: Vec<&str> = t.head.iter().map(String::as_str).collect();
            b.table(
                &format!("T{n}-{table}"),
                &format!("{}: {}", a.title, t.caption),
                &head,
                t.rows.clone(),
            );
        }
        if !a.assumptions.is_empty() {
            b.p("Assumptions:");
            b.bullets(a.assumptions.clone());
        }
        if !a.limitations.is_empty() {
            b.p("Not modelled and limitations:");
            b.bullets(a.limitations.clone());
        }
    }
}

/// Tables, negative margins, warnings and assumptions of box number `n` (0 is the wing).
fn box_margin_tables(b: &mut B, bx: &BoxMargins, n: usize) {
    b.p(format!(
                "Margin of safety MS = allowable / applied - 1 (equation E-B9); negative fails. Strength and buckling use ultimate loads (limit x {}), yield uses limit loads. Each margin is the smallest over all load cases and names the case. Equations E-B1 to E-B11 are listed with their verification status in Section {S_EQ}.",
                num(bx.ultimate_factor, 2)
            ));
    let mpa = |x: f64| num(x / 1e6, 1);
    let ms = |m: Option<f64>| match m {
        Some(v) => format!("{v:+.2}"),
        None => s("not loaded"),
    };
    let lowest = |sec: &BoxSectionRecord| {
        sec.checks
            .iter()
            .filter(|k| k.margin.is_some())
            .min_by(|x, y| {
                x.margin
                    .partial_cmp(&y.margin)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .cloned()
    };
    b.table(
        &format!("T10-{}", 2 * n + 1),
        &format!(
            "Lowest margin of safety at each section of the {} box (preliminary sizing)",
            bx.surface
        ),
        &[
            "Station eta",
            "y (m)",
            "Lowest MS",
            "Element",
            "Check",
            "Governing case",
        ],
        bx.sections
            .iter()
            .map(|sec| match lowest(sec) {
                Some(k) => vec![
                    num(sec.eta, 3),
                    num(sec.y_m, 2),
                    ms(k.margin),
                    k.element,
                    k.check,
                    k.case,
                ],
                None => vec![
                    num(sec.eta, 3),
                    num(sec.y_m, 2),
                    s("not loaded"),
                    s("-"),
                    s("-"),
                    s("-"),
                ],
            })
            .collect(),
    );
    b.table(
                &format!("T10-{}", 2 * n + 2),
                &format!(
                    "All margin checks of the {} box (stresses in MPa; applied is ultimate for strength and buckling, limit for yield)",
                    bx.surface
                ),
                &[
                    "Station eta",
                    "Element",
                    "Check",
                    "Mode",
                    "Applied",
                    "Allowable",
                    "MS",
                    "Governing case",
                ],
                bx.sections
                    .iter()
                    .flat_map(|sec| {
                        sec.checks.iter().map(move |k| {
                            vec![
                                num(sec.eta, 3),
                                k.element.clone(),
                                k.check.clone(),
                                k.mode.clone(),
                                mpa(k.applied_pa),
                                mpa(k.allowable_pa),
                                ms(k.margin),
                                k.case.clone(),
                            ]
                        })
                    })
                    .collect(),
            );
    let neg: Vec<String> = bx
        .sections
        .iter()
        .flat_map(|sec| {
            sec.checks
                .iter()
                .filter(|k| k.margin.is_some_and(|m| m < 0.0))
                .map(move |k| {
                    format!(
                        "eta {}: {} {} MS {:+.2} ({})",
                        num(sec.eta, 3),
                        k.element,
                        k.check,
                        k.margin.unwrap_or(0.0),
                        k.case
                    )
                })
        })
        .collect();
    if neg.is_empty() {
        b.p("No check has a negative margin at the stations given.");
    } else {
        b.p("Negative margins (warnings: the box as defined does not pass these preliminary checks):");
        b.bullets(neg);
    }
    if !bx.warnings.is_empty() {
        b.p("Warnings of the run (estimated allowables and similar):");
        b.bullets(bx.warnings.clone());
    }
    b.p("Assumptions and limitations of the box method:");
    b.bullets(bx.assumptions.clone());
}

fn basis_of(c: &Contract, name: &str) -> String {
    c.provenance
        .iter()
        .find(|p| p.covers == "all" || p.covers == name)
        .map(|p| tag(&p.basis))
        .unwrap_or_else(|| "unspecified".into())
}

fn kn(x: f64) -> String {
    num(x / 1000.0, 2)
}

type Getter = fn(&Station) -> f64;

/// The component name `add_fuselage` gives the fuselage loads.
const FUSELAGE: &str = "fuselage";

/// The station with the largest magnitude of one quantity.
fn largest(stations: &[Station], get: Getter) -> Option<&Station> {
    stations
        .iter()
        .reduce(|a, b| if get(b).abs() > get(a).abs() { b } else { a })
}

/// More cases than this and the figures show the envelope instead of one curve per case.
const MAX_CASE_CURVES: usize = 6;
/// Station tables show at most this many rows.
const MAX_STATION_ROWS: usize = 21;

/// Indices of the stations to tabulate: all if few, else evenly spaced including first and last.
fn decimate(n: usize) -> Vec<usize> {
    if n <= MAX_STATION_ROWS {
        return (0..n).collect();
    }
    (0..MAX_STATION_ROWS)
        .map(|k| (k * (n - 1) + (MAX_STATION_ROWS - 1) / 2) / (MAX_STATION_ROWS - 1))
        .collect()
}

/// Maximum and minimum over cases at each station (stations are assumed common to all cases).
fn envelope_series(comps: &[&ComponentLoads], get: Getter) -> Vec<Series> {
    let n = comps.iter().map(|k| k.stations.len()).min().unwrap_or(0);
    let pick = |hi: bool| -> Vec<(f64, f64)> {
        (0..n)
            .map(|i| {
                let vals = comps.iter().map(|k| get(&k.stations[i]));
                let v = if hi {
                    vals.fold(f64::NEG_INFINITY, f64::max)
                } else {
                    vals.fold(f64::INFINITY, f64::min)
                };
                (comps[0].stations[i].eta, v)
            })
            .collect()
    };
    vec![
        Series {
            name: "envelope maximum".into(),
            points: pick(true),
        },
        Series {
            name: "envelope minimum".into(),
            points: pick(false),
        },
    ]
}

const QUANTITIES: [(&str, &str, Getter); 3] = [
    ("Shear", "kN", |s| s.shear_n / 1000.0),
    ("Bending moment", "kN.m", |s| s.bending_nm / 1000.0),
    ("Torque", "kN.m", |s| s.torque_nm / 1000.0),
];

/// Peak absolute value of one quantity over all stations of one component, over all cases.
struct Peak {
    component: String,
    quantity: &'static str,
    unit: &'static str,
    eta: f64,
    limit: f64,
    case_id: String,
}

fn peaks(r: &LoadsResults) -> Vec<Peak> {
    let mut names: Vec<&str> = Vec::new();
    for c in &r.components {
        if !names.contains(&c.component.as_str()) {
            names.push(&c.component);
        }
    }
    let mut out = Vec::new();
    for name in names {
        for (q, unit, get) in QUANTITIES {
            let mut best: Option<Peak> = None;
            for c in r.components.iter().filter(|c| c.component == name) {
                for st in &c.stations {
                    let v = get(st);
                    if best.as_ref().is_none_or(|b| v.abs() > b.limit.abs()) {
                        best = Some(Peak {
                            component: s(name),
                            quantity: q,
                            unit,
                            eta: st.eta,
                            limit: v,
                            case_id: c.case_id.clone(),
                        });
                    }
                }
            }
            out.extend(best);
        }
    }
    out
}

fn cap(t: &str) -> String {
    let mut ch = t.chars();
    match ch.next() {
        Some(f) => f.to_uppercase().collect::<String>() + ch.as_str(),
        None => String::new(),
    }
}

pub fn build(inp: &Input, o: &Options) -> Report {
    let c = inp.contract;
    let m = inp.manifest;
    let empty = LoadsResults::default();
    let res = inp.results.unwrap_or(&empty);
    let have = !res.cases.is_empty() || !res.vn.is_empty() || !res.components.is_empty();
    let issues = validate(c);
    let errors = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .count();
    let hash8: String = m.inputs_sha256.chars().take(8).collect();
    let report_no = format!("ALDER-TR-{hash8}");
    let basis = tag(&c.aircraft.cert_basis);
    let amend = match (c.aircraft.cert_basis, c.plugins.first()) {
        (CertBasis::Plugin, Some(p)) => format!("{} {}", p.id, p.version),
        _ => c.aircraft.cert_amendment.clone().unwrap_or_default(),
    };
    let factor = c
        .structure
        .as_ref()
        .map(|s| s.ultimate_factor)
        .unwrap_or(1.5);
    let estimated: Vec<String> = c
        .provenance
        .iter()
        .filter(|p| matches!(p.basis, Basis::Estimated | Basis::Digitised))
        .map(|p| format!("{} ({})", p.covers, tag(&p.basis)))
        .collect();
    let prov_summary = if c.provenance.is_empty() {
        "no provenance recorded".to_string()
    } else if estimated.len() == c.provenance.len() {
        "all provenance entries are estimated or digitised".to_string()
    } else {
        format!(
            "{} of {} provenance entries are estimated or digitised",
            estimated.len(),
            c.provenance.len()
        )
    };

    // What the design loads are "under": the certification basis, or the limits that replace it.
    let chosen = res.limits.as_ref();
    let under = match chosen {
        Some(l) => l.label.clone(),
        None => format!("{basis} {amend}").trim().to_string(),
    };
    let no_limits = c.aircraft.cert_basis == CertBasis::None && chosen.is_none() && !have;

    let title = o.title.clone().unwrap_or_else(|| {
        format!(
            "Structural Loads Analysis of the {}",
            c.aircraft.name.trim()
        )
    });
    let subtitle = format!(
        "{} | {} category | MTOW {} kg",
        match chosen {
            Some(_) => cap(&under),
            None => format!("{basis} {amend}"),
        },
        tag(&c.aircraft.category),
        num(c.aircraft.mtow_kg, 0)
    );
    let abstract_text = if have {
        format!(
            "This report presents the design loads for the {} under {}: the V-n envelope and the shear, bending moment and torque along each primary-structure component for each load case, with the critical cases tabulated. It states the governing equations, the assumptions and the limitations of the methods used. Every result cites its regulation paragraph or formula source. {}.",
            c.aircraft.name, under, cap(&prov_summary)
        )
    } else {
        format!(
            "This report documents the inputs, certification basis, governing equations, assumptions and limitations for the {} ({}). Load results have not been computed in this run, so the load sections state that and contain no numbers. {}.",
            c.aircraft.name, under, cap(&prov_summary)
        )
    };
    let cover = Cover {
        report_no: report_no.clone(),
        revision: o.revision.clone(),
        title,
        subtitle,
        fields: vec![
            (
                s("Prepared by"),
                o.author
                    .clone()
                    .unwrap_or_else(|| "[author: to be filled]".into()),
            ),
            (
                s("Date"),
                o.date
                    .clone()
                    .unwrap_or_else(|| "[date: to be filled]".into()),
            ),
            (s("Inputs SHA-256"), m.inputs_sha256.clone()),
            (
                s("ALDER version"),
                format!(
                    "{} (supports contract schema {})",
                    m.alder_version, m.schema_version
                ),
            ),
            (s("Provenance"), prov_summary.clone()),
        ],
        abstract_text,
        subject_terms: if have {
            "V-n diagram, limit loads, ultimate loads, shear, bending moment, torque, primary structure, governing equations, assumptions".into()
        } else {
            "input data, certification basis, design speeds, governing equations, assumptions, traceability".into()
        },
    };

    let mut b = B(Vec::new());

    // ---------------------------------------------------------------- 1 Introduction
    b.h2(S_INTRO, "Introduction");
    b.h3("Background");
    b.p(format!(
        "Structural design starts from loads. For {} {} the design loads are the limit loads the structure must carry without permanent deformation and the ultimate loads (limit multiplied by the factor of safety) it must carry without failure. They set the sizing of the primary structure, and they are the input to finite-element models. A loads number that cannot be traced to its inputs, its method and its regulation paragraph cannot be reviewed, so this report ties every result to those three things.",
        if basis == "none" { s("the selected basis") } else { basis.clone() },
        amend
    ));
    b.h3("Purpose");
    b.p(format!(
        "This report documents one ALDER run for the {}: what went in, which equations and assumptions were used, which load cases were examined, what the loads are along each primary-structure component, which cases are critical, and how the run can be reproduced.",
        c.aircraft.name
    ));
    b.h3("Scope");
    b.bullets(vec![
        "Primary structure only. Secondary structure is outside this report.".into(),
        format!(
            "Frame: origin {}, axes {} (x aft, y right, z up unless stated). Units are SI; tables show kN and kN.m for loads.",
            tag(&c.frame.origin),
            c.frame.axes
        ),
        format!(
            "Loads are limit loads. Ultimate = limit x {} (the ultimate factor from the input).",
            num(factor, 2)
        ),
        "Values whose basis is estimated or digitised are labelled as such. They are not measured or computed values.".into(),
    ]);
    b.h3("How this report is organised");
    b.p(format!(
        "Section {S_EQ} gives the governing equations and Section {S_ASSUME} the assumptions and limitations. Sections {S_INPUT} and {S_CERT} give the input data, certification basis and design speeds. Sections {S_CASES} to {S_CRIT} give the load cases, the V-n diagram, the component loads and the critical cases. Section {S_BOX} gives the preliminary wing box margins of safety. Section {S_GUST} gives the dynamic gust response where the contract has flexible modes. Section {S_LOADS} gives the other Part 23 and Part 25 load analyses of the run and Section {S_MIL} the military specification and JSSG-2006 analyses. Section {S_FEA} lists finite-element load files, Section {S_TRACE} the traceability record, and Section {S_OPEN} the open items. Appendix A lists the complete input."
    ));
    b.p("The report is generated by ALDER (Airframe Loads, Design Envelopes and Reporting) from a data contract and a run manifest. It is deterministic: identical inputs give an identical report, and it contains no timestamp.");

    // ---------------------------------------------------------------- 2 Equations
    b.h2(S_EQ, "Governing equations and methods");
    b.p("Each equation is listed with its source and its verification status. Verified means the equation was checked against the cited source page and the check is named. Not verified means no such check is recorded; it does not mean the equation is wrong.");
    b.h3("Equations used by this report");
    b.table(
        "T2-1",
        "Equations the report itself applies",
        &["Id", "Equation", "Symbols", "Source", "Verification"],
        vec![
            vec![
                s("R-1"),
                s("W/S = m g0 / S"),
                s("m: MTOW (kg); g0 = 9.80665 m/s2; S: wing area (m2); W/S: wing loading (N/m2)"),
                s("definition; g0 is standard gravity (exact by definition)"),
                s("definition, no source page needed"),
            ],
            vec![
                s("R-2"),
                s("L_ult = f x L_lim"),
                s("L_lim: limit load; f: ultimate factor (input); L_ult: ultimate load"),
                s("definition of ultimate load; f is an input"),
                s("definition, no source page needed"),
            ],
            vec![
                s("R-3"),
                s("peak(q) = q at argmax |q(case, station)|"),
                s("q: shear, bending moment or torque; maximum over the supplied cases and stations"),
                s("definition of the critical-case table"),
                s("definition, no source page needed"),
            ],
            vec![
                s("R-4"),
                s("kN = N / 1000; kN.m = N.m / 1000"),
                s("unit conversion for display only"),
                s("definition"),
                s("definition, no source page needed"),
            ],
        ],
    );
    b.h3("Equations used by the load methods");
    if res.methods.is_empty() {
        b.pending("None reported. The load engine reported no methods in this run, so no load equations are listed. The report does not state equations that the run did not report.");
    } else {
        let mut rows = Vec::new();
        for mt in &res.methods {
            for e in &mt.equations {
                rows.push(vec![
                    e.id.clone(),
                    e.name.clone(),
                    e.expression.clone(),
                    if e.symbols.is_empty() {
                        s("-")
                    } else {
                        e.symbols
                            .iter()
                            .map(|(a, d)| format!("{a}: {d}"))
                            .collect::<Vec<_>>()
                            .join("; ")
                    },
                    e.source.clone(),
                    match &e.verified_against {
                        Some(v) => format!("verified against {v}"),
                        None => s("NOT verified against the source page"),
                    },
                ]);
            }
        }
        b.table(
            "T2-2",
            "Equations of the load methods",
            &[
                "Id",
                "Name",
                "Expression",
                "Symbols",
                "Source",
                "Verification",
            ],
            rows,
        );
        b.table(
            "T2-3",
            "Methods used in this run",
            &["Method", "Name", "Equations", "Assumptions", "Limitations"],
            res.methods
                .iter()
                .map(|mt| {
                    vec![
                        mt.id.clone(),
                        mt.name.clone(),
                        mt.equations.len().to_string(),
                        mt.assumptions.len().to_string(),
                        mt.limitations.len().to_string(),
                    ]
                })
                .collect(),
        );
    }

    // ---------------------------------------------------------------- 3 Assumptions and limitations
    b.h2(S_ASSUME, "Assumptions and limitations");
    b.h3("Assumptions of this report");
    let mut a_items = vec![
        "A1. Inputs are taken as given. Validation (Section 5) checks form, units and consistency rules; it does not check that the inputs describe a real or buildable aircraft.".to_string(),
        "A2. Loads are limit loads. Ultimate loads are limit loads times the ultimate factor input; no other factor (fitting, casting, special factors) is applied.".to_string(),
        format!("A3. The frame is {} with axes {}. Load signs follow that frame.", tag(&c.frame.origin), c.frame.axes),
        "A4. Standard gravity g0 = 9.80665 m/s2 is used to convert mass to weight.".to_string(),
        "A5. Masses and centres of gravity come from the loading conditions in the input; the item sum is shown for comparison only.".to_string(),
        "A6. Load distributions are taken exactly as supplied at the listed stations. The report does not interpolate between stations.".to_string(),
    ];
    for mt in &res.methods {
        for (i, a) in mt.assumptions.iter().enumerate() {
            a_items.push(format!("M-{}.A{}. {} ({})", mt.id, i + 1, a, mt.name));
        }
    }
    b.bullets(a_items);
    b.h3("Limitations");
    let mut l_items = vec![
        "L1. Primary structure only. Secondary structure, systems, installations and attachments are not covered.".to_string(),
        "L2. Only the load cases listed in the load-case table are covered. This is not a complete certification load set unless that table is.".to_string(),
        format!("L3. No damage-tolerance (crack growth), flutter, static aeroelastic or thermal analysis is made. Fatigue usage spectra and flutter-margin checks appear only where Section {S_MIL} lists them. Loads are not strengths: the only margins of safety are the preliminary wing box margins of Section {S_BOX}."),
        "L4. Peak values in the critical-case table are the largest at the supplied stations, so a true peak between stations can be missed.".to_string(),
        "L5. The report is not a certification document and has no regulatory authority approval.".to_string(),
    ];
    for mt in &res.methods {
        for (i, a) in mt.limitations.iter().enumerate() {
            l_items.push(format!("M-{}.L{}. {} ({})", mt.id, i + 1, a, mt.name));
        }
    }
    b.bullets(l_items);
    b.h3("Applicability to this aircraft");
    let mut ap = Vec::new();
    if let Some(l) = chosen {
        ap.push(format!(
            "No civil certification basis is selected. {} Civil paragraphs named in method assumptions say which rule a method follows; they are not a certification basis.",
            l.statement
        ));
    } else if basis == "none" {
        ap.push("No certification basis is selected, so the cited sources are formula sources, not regulation paragraphs.".to_string());
    } else {
        ap.push(format!(
            "The certification basis is {} {}. The cited paragraphs apply only to that amendment level.",
            basis, amend
        ));
    }
    if !estimated.is_empty() {
        ap.push(format!(
            "Inputs with an estimated or digitised basis ({}) carry their uncertainty into every result computed from them.",
            estimated.join(", ")
        ));
    }
    if c.aero.as_ref().is_none_or(|a| a.sectional.is_empty()) {
        ap.push("No sectional aerodynamic distribution is in the input, so spanwise load shape is not taken from an aerodynamic tool.".to_string());
    }
    if c.mass.conditions.is_empty() {
        ap.push("No loading conditions are in the input, so case masses and centres of gravity are not defined.".to_string());
    }
    if c.surfaces.is_empty() {
        ap.push(
            "No lifting surfaces are in the input, so no component loads can be reported."
                .to_string(),
        );
    }
    b.bullets(ap);

    // ---------------------------------------------------------------- 4 Input data
    b.h2(S_INPUT, "Aircraft description and input data");
    let a = &c.aircraft;
    b.table(
        "T4-1",
        "Aircraft",
        &["Item", "Value"],
        vec![
            vec![s("Name"), a.name.clone()],
            vec![s("Category"), tag(&a.category)],
            vec![
                s("Certification basis"),
                format!("{basis} {amend}").trim().to_string(),
            ],
            vec![s("Layout"), a.layout.clone().unwrap_or_else(|| "-".into())],
            vec![
                s("Lift system"),
                a.lift_system.clone().unwrap_or_else(|| "-".into()),
            ],
            vec![s("MTOW (kg)"), num(a.mtow_kg, 1)],
        ],
    );
    if !c.surfaces.is_empty() {
        let rows = c
            .surfaces
            .iter()
            .map(|x| {
                vec![
                    x.name.clone(),
                    tag(&x.kind),
                    num(x.area_m2, 2),
                    num(x.span_m, 2),
                    num(x.taper, 2),
                    num(x.sweep_le_deg, 1),
                    num(x.dihedral_deg, 1),
                    v3(x.root_le_m),
                    basis_of(c, &x.name),
                ]
            })
            .collect();
        b.table(
            "T4-2",
            "Lifting surfaces",
            &[
                "Surface",
                "Kind",
                "Area m2",
                "Span m",
                "Taper",
                "Sweep LE deg",
                "Dihedral deg",
                "Root LE (x,y,z) m",
                "Basis",
            ],
            rows,
        );
        if let Some(w) = c
            .surfaces
            .iter()
            .find(|x| x.area_m2 > 0.0 && matches!(x.kind, SurfaceKind::Wing))
        {
            b.p(format!(
                "Wing loading at MTOW (R-1): {} N/m2 for '{}'.",
                num(a.mtow_kg * 9.80665 / w.area_m2, 1),
                w.name
            ));
        }
    }
    if let Some(f) = &c.fuselage {
        b.table(
            "T4-3",
            "Fuselage",
            &["Item", "Value"],
            vec![
                vec![s("Length (m)"), num(f.length_m, 2)],
                vec![s("Max width (m)"), num(f.max_width_m, 2)],
                vec![s("Max height (m)"), num(f.max_height_m, 2)],
                vec![s("Pressurised"), f.pressurised.to_string()],
                vec![s("Cabin differential (Pa)"), opt(f.delta_p_pa, 0)],
                vec![s("Stations"), f.stations.len().to_string()],
            ],
        );
    }
    let total: f64 = c.mass.items.iter().map(|i| i.mass_kg).sum();
    let mut groups: Vec<(String, f64)> = Vec::new();
    for i in &c.mass.items {
        let g = tag(&i.group);
        match groups.iter_mut().find(|(n, _)| *n == g) {
            Some(e) => e.1 += i.mass_kg,
            None => groups.push((g, i.mass_kg)),
        }
    }
    let mut rows: Vec<Vec<String>> = groups
        .iter()
        .map(|(g, kg)| {
            vec![
                g.clone(),
                num(*kg, 1),
                if total > 0.0 {
                    format!("{} %", num(100.0 * kg / total, 1))
                } else {
                    s("-")
                },
            ]
        })
        .collect();
    rows.push(vec![s("Sum of items"), num(total, 1), s("")]);
    b.table(
        "T4-4",
        "Mass by group (item sum)",
        &["Group", "Mass kg", "Share"],
        rows,
    );
    if (total - a.mtow_kg).abs() > 0.005 * a.mtow_kg.max(1.0) {
        b.p(format!(
            "Note: the item sum ({} kg) differs from MTOW ({} kg) by more than 0.5 %. The loading conditions, not the item sum, set the case masses (assumption A5).",
            num(total, 1),
            num(a.mtow_kg, 1)
        ));
    }
    if !c.mass.conditions.is_empty() {
        b.table(
            "T4-5",
            "Loading conditions",
            &["Condition", "Mass kg", "CG (x,y,z) m"],
            c.mass
                .conditions
                .iter()
                .map(|l| vec![l.name.clone(), num(l.mass_kg, 1), v3(l.cg_m)])
                .collect(),
        );
    }
    if !c.propulsion.is_empty() {
        b.table(
            "T4-6",
            "Propulsion",
            &[
                "Name",
                "Kind",
                "Position m",
                "Mass kg",
                "Power kW",
                "Thrust kN",
            ],
            c.propulsion
                .iter()
                .map(|p| {
                    vec![
                        p.name.clone(),
                        tag(&p.kind),
                        v3(p.position_m),
                        num(p.mass_kg, 1),
                        p.power_w
                            .map(|w| num(w / 1000.0, 1))
                            .unwrap_or_else(|| s("-")),
                        p.thrust_n
                            .map(|t| num(t / 1000.0, 2))
                            .unwrap_or_else(|| s("-")),
                    ]
                })
                .collect(),
        );
    }
    if let Some(g) = &c.gear {
        b.table(
            "T4-7",
            "Landing gear",
            &["Leg", "Type", "Position m", "Stroke m"],
            g.legs
                .iter()
                .map(|l| {
                    vec![
                        l.name.clone(),
                        tag(&g.kind),
                        v3(l.position_m),
                        num(l.stroke_m, 3),
                    ]
                })
                .collect(),
        );
    }
    if let Some(st) = &c.structure {
        if !st.materials.is_empty() {
            b.table(
                "T4-8",
                "Materials",
                &[
                    "Material",
                    "E GPa",
                    "Poisson",
                    "Density kg/m3",
                    "Yield MPa",
                    "Ultimate MPa",
                    "Allowable source",
                ],
                st.materials
                    .iter()
                    .map(|x| {
                        vec![
                            x.name.clone(),
                            num(x.youngs_modulus_pa / 1e9, 1),
                            num(x.poisson, 2),
                            num(x.density_kgm3, 0),
                            num(x.yield_pa / 1e6, 0),
                            num(x.ultimate_pa / 1e6, 0),
                            x.allowable_source.clone(),
                        ]
                    })
                    .collect(),
            );
        }
    }

    // `alder wb` refuses a contract with validation errors, so the report derives nothing from one
    if errors == 0 {
        b.0.extend(crate::wb::blocks(c));
    }

    // ---------------------------------------------------------------- 5 Cert basis and speeds
    b.h2(S_CERT, "Certification basis and design speeds");
    b.p(format!(
        "Certification basis: {} {}. Category: {}.",
        basis,
        amend,
        tag(&a.category)
    ));
    if let Some(l) = chosen {
        b.p(l.statement.clone());
    }
    let sp = &c.speeds;
    let mut srows = vec![vec![s("VS1"), num(sp.vs1_eas_ms, 1), s("input")]];
    for (n_, v) in [
        ("VS0", sp.vs0_eas_ms),
        ("VA", sp.va_eas_ms),
        ("VB", sp.vb_eas_ms),
    ] {
        if let Some(v) = v {
            srows.push(vec![s(n_), num(v, 1), s("input")]);
        }
    }
    srows.push(vec![s("VC"), num(sp.vc_eas_ms, 1), s("input")]);
    srows.push(vec![s("VD"), num(sp.vd_eas_ms, 1), s("input")]);
    if let Some(v) = sp.vf_eas_ms {
        srows.push(vec![s("VF"), num(v, 1), s("input")]);
    }
    b.table(
        "T5-1",
        "Design speeds (EAS)",
        &["Speed", "EAS m/s", "Source"],
        srows,
    );
    b.p(format!(
        "Design altitude: {} m.",
        num(sp.design_altitude_m, 0)
    ));
    b.h3("Input validation");
    if issues.is_empty() {
        b.p("The contract passed validation with no errors and no warnings.");
    } else {
        b.p(format!(
            "Validation found {} error(s) and {} warning(s).",
            errors,
            issues.len() - errors
        ));
        b.table(
            "T5-2",
            "Validation findings",
            &["Severity", "Field", "Finding", "Action"],
            issues
                .iter()
                .map(|i| {
                    vec![
                        if i.severity == Severity::Error {
                            s("error")
                        } else {
                            s("warning")
                        },
                        i.path.clone(),
                        i.message.clone(),
                        i.action.clone(),
                    ]
                })
                .collect(),
        );
    }

    // ---------------------------------------------------------------- 6 Load cases
    b.h2(S_CASES, "Load cases and clause citations");
    let why_none = "Not computed. cert_basis is \"none\", so no regulation supplies the limit load factors, and none were chosen. Give --n-pos and --n-neg, or --mil-class, to `alder report` (in the app, choose them on the Load cases screen).";
    if res.cases.is_empty() && no_limits {
        b.pending(why_none);
    } else if res.cases.is_empty() {
        b.pending("Not computed. No load cases are in the results of this run. This section lists each case with its regulation paragraph once the load engine has produced them.");
    } else {
        b.table(
            "T6-1",
            "Load cases",
            &[
                "Id",
                "Case",
                "Condition",
                "EAS m/s",
                "n",
                "Mass kg",
                "Clause",
            ],
            res.cases
                .iter()
                .map(|k| {
                    vec![
                        k.id.clone(),
                        k.name.clone(),
                        k.condition.clone(),
                        num(k.eas_ms, 1),
                        num(k.load_factor_n, 2),
                        num(k.mass_kg, 0),
                        k.clause.clone(),
                    ]
                })
                .collect(),
        );
    }

    // ---------------------------------------------------------------- 7 V-n
    b.h2(S_VN, "V-n diagram");
    if res.vn.is_empty() && no_limits {
        b.pending(why_none);
    } else if res.vn.is_empty() {
        b.pending("Not computed. The V-n envelope is not in the results of this run.");
    }
    for (k, vn) in res.vn.iter().enumerate() {
        let k = k + 1;
        let cond = if vn.condition.is_empty() {
            String::new()
        } else {
            format!(", loading condition '{}'", vn.condition)
        };
        if !vn.condition.is_empty() {
            b.h3(&format!("Loading condition: {}", vn.condition));
        }
        b.0.push(Block::Figure {
            id: format!("F7-{k}"),
            caption: format!("V-n diagram{cond} (limit load factor against equivalent airspeed)"),
            chart: Chart {
                x_label: "EAS (m/s)".into(),
                y_label: "n".into(),
                series: vn
                    .curves
                    .iter()
                    .map(|c| Series {
                        name: c.name.clone(),
                        points: c.points.clone(),
                    })
                    .collect(),
                markers: vn
                    .corners
                    .iter()
                    .map(|c| Marker {
                        label: c.label.clone(),
                        x: c.eas_ms,
                        y: c.n,
                    })
                    .collect(),
            },
        });
        if !vn.corners.is_empty() {
            b.table(
                &format!("T7-{k}a"),
                &format!("V-n points{cond}"),
                &["Point", "EAS m/s", "n", "Clause"],
                vn.corners
                    .iter()
                    .map(|c| {
                        vec![
                            c.label.clone(),
                            num(c.eas_ms, 1),
                            num(c.n, 2),
                            c.clause.clone(),
                        ]
                    })
                    .collect(),
            );
        }
        b.table(
            &format!("T7-{k}b"),
            &format!("V-n curves and their clauses{cond}"),
            &["Curve", "Clause", "Points"],
            vn.curves
                .iter()
                .map(|c| vec![c.name.clone(), c.clause.clone(), c.points.len().to_string()])
                .collect(),
        );
    }

    // ---------------------------------------------------------------- 8 Component loads
    b.h2(S_COMP, "Component loads: shear, bending moment and torque");
    if res.components.is_empty() {
        b.pending(
            "Not computed. No per-component load distributions are in the results of this run.",
        );
    } else {
        let mut names: Vec<&str> = Vec::new();
        for k in &res.components {
            if !names.contains(&k.component.as_str()) {
                names.push(&k.component);
            }
        }
        for (ci, name) in names.iter().enumerate() {
            b.h3(name);
            let comps: Vec<&ComponentLoads> = res
                .components
                .iter()
                .filter(|k| k.component == *name)
                .collect();
            let many = comps.len() > MAX_CASE_CURVES;
            // The fuselage's stations run from the nose, where every load is zero: it has no root.
            let fus = *name == FUSELAGE;
            let (along, x_label, x_head, y_head) = if fus {
                (
                    "length",
                    "fraction of the fuselage length from the nose, x/L",
                    "x/L",
                    "x m",
                )
            } else {
                ("span", "semi-span fraction eta", "eta", "y m")
            };
            for (qi, (q, unit, get)) in QUANTITIES.into_iter().enumerate() {
                let (series, how) = if many {
                    (envelope_series(&comps, get), "envelope over all cases")
                } else {
                    (
                        comps
                            .iter()
                            .map(|k| Series {
                                name: k.case_id.clone(),
                                points: k.stations.iter().map(|st| (st.eta, get(st))).collect(),
                            })
                            .collect(),
                        "one curve per case",
                    )
                };
                b.0.push(Block::Figure {
                    id: format!("F8-{}", ci * 3 + qi + 1),
                    caption: format!("{name}: {q} (limit) along the {along}, {how}"),
                    chart: Chart {
                        x_label: x_label.into(),
                        y_label: format!("{q} ({unit})"),
                        series,
                        markers: Vec::new(),
                    },
                });
            }
            let head5 = [x_head, y_head, "Shear kN", "Bending kN.m", "Torque kN.m"];
            let row5 = |st: &Station| {
                vec![
                    num(st.eta, 3),
                    num(st.y_m, 3),
                    kn(st.shear_n),
                    kn(st.bending_nm),
                    kn(st.torque_nm),
                ]
            };
            if many {
                b.p(format!(
                    "There are {} cases, so the figures show the envelope. The table below gives the {} of every case; the complete distributions of every case are in alder_report_results.json.",
                    comps.len(),
                    if fus {
                        "largest loads along the length, with the station where each acts,"
                    } else {
                        "root load"
                    }
                ));
                if fus {
                    b.table(
                        &format!("T8-{}-peak", ci + 1),
                        &format!("{name}: largest loads along the length by case (limit)"),
                        &[
                            "Case",
                            "Case name",
                            "Clause",
                            "Shear kN",
                            "at x m",
                            "Bending kN.m",
                            "at x m",
                            "Torque kN.m",
                            "at x m",
                        ],
                        comps
                            .iter()
                            .map(|k| {
                                let mut row = vec![
                                    k.case_id.clone(),
                                    k.case_name.clone().unwrap_or_default(),
                                    k.clause.clone().unwrap_or_default(),
                                ];
                                for (_, _, get) in QUANTITIES {
                                    match largest(&k.stations, get).filter(|st| get(st) != 0.0) {
                                        // the getters already give kN and kN.m
                                        Some(st) => row.extend([num(get(st), 2), num(st.y_m, 2)]),
                                        // no load at any station: no station to name
                                        None => row.extend([num(0.0, 2), s("-")]),
                                    }
                                }
                                row
                            })
                            .collect(),
                    );
                }
                if !fus {
                    b.table(
                        &format!("T8-{}-root", ci + 1),
                        &format!("{name}: root load by case (limit)"),
                        &[
                            "Case",
                            "Case name",
                            "Clause",
                            "Shear kN",
                            "Bending kN.m",
                            "Torque kN.m",
                        ],
                        comps
                            .iter()
                            .filter_map(|k| {
                                let st = k.stations.first()?;
                                let case = res.cases.iter().find(|c| c.id == k.case_id);
                                Some(vec![
                                    k.case_id.clone(),
                                    case.map(|c| c.name.clone()).unwrap_or_default(),
                                    case.map(|c| c.clause.clone()).unwrap_or_default(),
                                    kn(st.shear_n),
                                    kn(st.bending_nm),
                                    kn(st.torque_nm),
                                ])
                            })
                            .collect(),
                    );
                }
                let rows = decimate(comps[0].stations.len())
                    .into_iter()
                    .map(|i| {
                        let st = &comps[0].stations[i];
                        let mut row = vec![num(st.eta, 3), num(st.y_m, 3)];
                        for (_, _, get) in QUANTITIES {
                            let env = envelope_series(&comps, get);
                            row.push(format!(
                                "{} / {}",
                                num(env[0].points[i].1, 2),
                                num(env[1].points[i].1, 2)
                            ));
                        }
                        row
                    })
                    .collect();
                b.table(
                    &format!("T8-{}-env", ci + 1),
                    &format!("{name}: envelope along the {along}, maximum / minimum (limit)"),
                    &head5,
                    rows,
                );
            } else {
                for k in &comps {
                    b.table(
                        &format!("T8-{}-{}", ci + 1, k.case_id),
                        &format!("{name}, case {}: limit loads by station", k.case_id),
                        &head5,
                        decimate(k.stations.len())
                            .into_iter()
                            .map(|i| row5(&k.stations[i]))
                            .collect(),
                    );
                }
            }
            // With many cases the table lists the critical ones; the results file has them all.
            let crit: Vec<String> = peaks(res)
                .into_iter()
                .filter(|p| p.component == *name)
                .map(|p| p.case_id)
                .collect();
            let bd: Vec<&RootBreakdown> = res
                .root_breakdown
                .iter()
                .filter(|x| x.component == *name && (!many || crit.contains(&x.case_id)))
                .collect();
            if !bd.is_empty() {
                b.table(
                    &format!("T8-{}-parts", ci + 1),
                    &format!(
                        "{name}: {} by contributor, {} (limit; the contributors sum to {})",
                        if fus {
                            "load at the section of largest bending"
                        } else {
                            "root load"
                        },
                        if many { "critical cases" } else { "per case" },
                        if fus {
                            "that section's load"
                        } else {
                            "the root load"
                        }
                    ),
                    &[
                        "Case",
                        "Contributor",
                        "Shear kN",
                        "Bending kN.m",
                        "Torque kN.m",
                    ],
                    bd.iter()
                        .map(|x| {
                            vec![
                                x.case_id.clone(),
                                x.contributor.clone(),
                                kn(x.shear_n),
                                kn(x.bending_nm),
                                kn(x.torque_nm),
                            ]
                        })
                        .collect(),
                );
            }
        }
    }

    // ---------------------------------------------------------------- 9 Critical cases
    b.h2(S_CRIT, "Critical-case tables");
    if res.components.is_empty() {
        b.pending(format!("Not computed. Critical cases are derived (R-3) from the component load distributions in Section {S_COMP}."));
    } else {
        let pk = peaks(res);
        b.table(
            "T9-1",
            "Critical case per component and quantity (largest magnitude over all cases and stations)",
            &[
                "Component",
                "Quantity",
                if res.components.iter().any(|k| k.component == FUSELAGE) {
                    "Station eta (fuselage x/L)"
                } else {
                    "Station eta"
                },
                "Limit",
                "Ultimate",
                "Unit",
                "Case",
                "Clause",
            ],
            pk.iter()
                .map(|p| {
                    let case = res.cases.iter().find(|k| k.id == p.case_id);
                    let own = res
                        .components
                        .iter()
                        .find(|k| k.component == p.component && k.case_id == p.case_id);
                    vec![
                        p.component.clone(),
                        s(p.quantity),
                        num(p.eta, 3),
                        num(p.limit, 2),
                        num(p.limit * factor, 2),
                        s(p.unit),
                        case.map(|k| (&k.id, &k.name))
                            .or_else(|| own.and_then(|k| Some((&k.case_id, k.case_name.as_ref()?))))
                            .map(|(id, name)| format!("{id} ({name})"))
                            .unwrap_or_else(|| p.case_id.clone()),
                        case.map(|k| k.clause.clone())
                            .or_else(|| own.and_then(|k| k.clause.clone()))
                            .unwrap_or_else(|| s("not given")),
                    ]
                })
                .collect(),
        );
    }

    // ---------------------------------------------------------------- 10 Box margins
    b.h2(S_BOX, "Wing box margins of safety (preliminary sizing)");
    match &res.wing_box {
        None => b.pending(
            "Not computed. The contract has no [wing_box] section (or the wing loads were not computed), so no margins of safety are given. Add [wing_box] and run `alder box` or `alder report` again.",
        ),
        Some(bx) => {
            b.p(format!(
                "PRELIMINARY SIZING, not a stress substantiation. This section turns the critical-case shear, bending moment and torque of Section {S_COMP} into stresses and margins of safety for the idealised two-spar box the contract defines on the {}, with the allowables the contract gives. It is an aid for early sizing and for finding which case and element govern. It is not the stress report, the finite element model or test evidence.",
                bx.surface
            ));
            box_margin_tables(&mut b, bx, 0);
        }
    }
    for (n, bx) in res.tail_boxes.iter().enumerate() {
        b.p(format!(
            "PRELIMINARY SIZING of the {} box, from the tail load cases, with the tail force spread by Schrenk's approximation. It is not a stress substantiation.",
            bx.surface
        ));
        box_margin_tables(&mut b, bx, n + 1);
    }
    if let Some(bx) = &res.fuselage_box {
        b.p("PRELIMINARY SIZING of the fuselage stations (thin elliptical shell with smeared stringers, loads of the fuselage module; in the tables eta is the fraction of the fuselage length and y the station x). It is not a stress substantiation.");
        box_margin_tables(&mut b, bx, res.tail_boxes.len() + 1);
    }

    // ---------------------------------------------------------------- 11 Dynamic gust
    b.h2(S_GUST, "Dynamic gust response (25.341(a))");
    match &res.gust_dynamic {
        None => b.pending(
            "Not computed. The contract has no [[flexible]] modes (or cert_basis is not far25 or cs25), so no dynamic gust response is given. Add [[flexible]] and run `alder gust` or `alder report` again.",
        ),
        Some(g) => {
            b.p(format!(
                "{}. Increments over 1 g from the modal strip model with indicial lift, scanned over the gradient distances of 25.341(a)(3); the down gust is the mirror image. The flexible column includes the elastic modes, the rigid column is the same model without them. This is not a compliance method and the result is not independently verified.",
                g.clause_set
            ));
            b.table(
                "T11-1",
                "Critical dynamic gust response by condition and speed point",
                &[
                    "Condition",
                    "Mass (kg)",
                    "Point",
                    "V_EAS (m/s)",
                    "Quantity",
                    "Altitude (m)",
                    "H (ft)",
                    "Uds (ft/s)",
                    "Flexible",
                    "Rigid",
                    "Ratio",
                ],
                g.rows
                    .iter()
                    .flat_map(|d| {
                        d.channels.iter().map(move |c| {
                            vec![
                                d.condition.clone(),
                                num(d.mass_kg, 0),
                                d.label.clone(),
                                num(d.v_eas_ms, 1),
                                format!("{} ({})", c.quantity, c.unit),
                                num(c.altitude_m, 0),
                                num(c.h_ft, 1),
                                num(c.uds_fps, 2),
                                format!("{:.4e}", c.flexible_peak),
                                format!("{:.4e}", c.rigid_peak),
                                if c.rigid_peak.abs() > 0.0 {
                                    num(c.flexible_peak / c.rigid_peak, 3)
                                } else {
                                    s("-")
                                },
                            ]
                        })
                    })
                    .collect(),
            );
            if g.rows.iter().any(|d| d.channels.iter().any(|c| !c.correlated.is_empty())) {
                b.p("Time-correlated loads (AC 25.341-1 para 6.3.2.3): every quantity at the instant the governing one peaks, at that quantity's critical gradient distance (up gust, increments over 1 g; the down gust changes every sign).");
                b.table(
                    "T11-C1",
                    "Time-correlated dynamic gust loads",
                    &["Condition", "Point", "Governing quantity", "H (ft)", "Quantities at that instant"],
                    g.rows
                        .iter()
                        .flat_map(|d| {
                            d.channels.iter().map(move |c| {
                                vec![
                                    d.condition.clone(),
                                    d.label.clone(),
                                    format!("{} ({})", c.quantity, c.unit),
                                    num(c.h_ft, 1),
                                    c.correlated
                                        .iter()
                                        .map(|(n, v)| format!("{n} {v:.4e}"))
                                        .collect::<Vec<_>>()
                                        .join("; "),
                                ]
                            })
                        })
                        .collect(),
                );
            }
            b.p("Assumptions and limitations of the dynamic model:");
            b.bullets(g.assumptions.clone());
        }
    }

    // ---------------------------------------------------------------- 12 and 13 Further analyses
    let load: Vec<&Analysis> = res
        .analyses
        .iter()
        .filter(|a| a.group == AnalysisGroup::Load)
        .collect();
    let mil: Vec<&Analysis> = res
        .analyses
        .iter()
        .filter(|a| a.group == AnalysisGroup::Military)
        .collect();
    b.h2(S_LOADS, "Other load analyses");
    b.p(format!(
        "Results of the other alder load commands, with limit loads unless a table says otherwise. These cases are not part of the critical-case tables of Section {S_CRIT}, the wing box margins of Section {S_BOX} or the finite-element files of Section {S_FEA}."
    ));
    if !res.coverage.is_empty() {
        b.table(
            "T12-0",
            "Load commands covered by this report",
            &["Command", "In this report"],
            res.coverage
                .iter()
                .map(|x| vec![format!("alder {}", x.command), x.status.clone()])
                .collect(),
        );
    }
    if load.is_empty() {
        b.p(if res.coverage.is_empty() {
            "The other load analyses are not part of this report. A report made with the alder report command line runs them."
        } else {
            "No other load analysis was run for this report."
        });
    }
    analysis_section(&mut b, S_LOADS, &load);
    b.h2(S_MIL, "Military specification and JSSG-2006 analyses");
    if mil.is_empty() {
        b.p("None were requested. List them in an analyses file and pass it with --analyses.");
    } else {
        b.p("These follow the specification editions named in each subsection, which are not civil certification requirements. Check the limits against the program specification.");
    }
    analysis_section(&mut b, S_MIL, &mil);

    // ---------------------------------------------------------------- 14 FEA
    b.h2(S_FEA, "FEA export references");
    if res.fea_exports.is_empty() {
        b.p("No finite-element load files were written in this run. Planned export order: Nastran BDF (MYSTRAN-compatible), CalculiX .inp, Abaqus, ANSYS.");
    } else {
        b.table(
            "T14-1",
            "Finite-element load files written by this run",
            &["Format", "File", "SHA-256"],
            res.fea_exports
                .iter()
                .map(|f| vec![f.format.clone(), f.file.clone(), f.sha256.clone()])
                .collect(),
        );
    }

    // ---------------------------------------------------------------- 15 Traceability
    b.h2(S_TRACE, "Traceability and verification");
    b.table(
        "T15-1",
        "Run identity",
        &["Item", "Value"],
        vec![
            vec![s("Inputs SHA-256"), m.inputs_sha256.clone()],
            vec![s("ALDER version"), m.alder_version.clone()],
            vec![
                s("Contract schema supported by ALDER"),
                m.schema_version.clone(),
            ],
            vec![s("Report number"), report_no.clone()],
        ]
        .into_iter()
        .chain(
            m.extra_inputs
                .iter()
                .map(|x| vec![format!("SHA-256 of {}", x.name), x.sha256.clone()]),
        )
        .collect(),
    );
    if m.tools.is_empty() {
        b.p("Tools: no external solver or tool was used in this run.");
    } else {
        b.table(
            "T15-2",
            "Tools",
            &["Tool", "Version"],
            m.tools
                .iter()
                .map(|t| vec![t.name.clone(), t.version.clone()])
                .collect(),
        );
    }
    if !m.plugins.is_empty() {
        b.table(
            "T15-2a",
            "Plugins used",
            &[
                "Plugin",
                "Version",
                "Standard",
                "Source documents",
                "SHA-256",
                "Trust",
                "Licence",
            ],
            m.plugins
                .iter()
                .map(|p| {
                    vec![
                        p.id.clone(),
                        p.version.clone(),
                        p.standard.clone(),
                        p.source_documents.join("; "),
                        p.sha256.clone(),
                        p.trust.clone(),
                        p.license.clone(),
                    ]
                })
                .collect(),
        );
        let factors: Vec<Vec<String>> = m
            .plugins
            .iter()
            .flat_map(|p| {
                p.factors.iter().map(move |f| {
                    vec![
                        p.id.clone(),
                        f.id.clone(),
                        num(f.value, 3),
                        f.applies_to.clone(),
                        format!("{}: {}", f.clause, f.cite),
                        f.status.clone(),
                    ]
                })
            })
            .collect();
        if !factors.is_empty() {
            b.table(
                "T15-2b",
                "Plugin factors (declared by the plugin author, not verified by ALDER)",
                &[
                    "Plugin",
                    "Factor",
                    "Value",
                    "Applies to",
                    "Clause",
                    "Use in this run",
                ],
                factors,
            );
        }
        let checks: Vec<Vec<String>> = m
            .plugins
            .iter()
            .flat_map(|p| {
                p.checks.iter().map(move |c| {
                    vec![
                        p.id.clone(),
                        c.id.clone(),
                        c.clause.clone(),
                        c.result.clone(),
                    ]
                })
            })
            .collect();
        if !checks.is_empty() {
            b.table(
                "T15-2c",
                "Plugin checks (conditions declared by the plugin author)",
                &["Plugin", "Check", "Clause", "Result"],
                checks,
            );
        }
        let compute: Vec<Vec<String>> = m
            .plugins
            .iter()
            .flat_map(|p| {
                p.compute.iter().map(move |c| {
                    let list = |v: &[(String, f64, String)]| {
                        v.iter()
                            .map(|(n, x, u)| format!("{n} = {} {u}", sig(*x)).trim().to_string())
                            .collect::<Vec<_>>()
                            .join("; ")
                    };
                    vec![
                        p.id.clone(),
                        c.id.clone(),
                        c.module.clone(),
                        format!("{}: {}", c.clause, c.cite),
                        list(&c.inputs),
                        list(&c.outputs),
                    ]
                })
            })
            .collect();
        if !compute.is_empty() {
            b.table(
                "T15-2d",
                "Plugin compute modules run (WebAssembly; outputs are declared by the plugin author, not verified by ALDER)",
                &["Plugin", "Module id", "File", "Clause", "Inputs (SI)", "Outputs"],
                compute,
            );
        }
        b.p("Requirements, limit load factors and gust velocities taken from plugins are declared by the plugin author. They have not been verified by ALDER, and results that use them are not a regulatory compliance result. The plugin hash identifies the exact content that produced them.");
    }
    if m.results.is_empty() {
        b.p("The manifest holds no result records: this run computed no results.");
    } else {
        b.table(
            "T15-3",
            "Result records (one per result, with its source)",
            &["Result id", "Source", "Estimated inputs", "Verification"],
            m.results
                .iter()
                .map(|r| {
                    vec![
                        r.id.clone(),
                        r.source.clone(),
                        if r.uses_estimated_inputs {
                            s("yes")
                        } else {
                            s("no")
                        },
                        if r.verification.is_empty() {
                            s("not stated")
                        } else {
                            r.verification.clone()
                        },
                    ]
                })
                .collect(),
        );
    }
    if !c.provenance.is_empty() {
        b.table(
            "T15-4",
            "Input provenance",
            &["Covers", "Tool", "Version", "Basis", "Source SHA-256"],
            c.provenance
                .iter()
                .map(|p| {
                    vec![
                        p.covers.clone(),
                        p.tool.clone(),
                        p.tool_version.clone(),
                        tag(&p.basis),
                        p.source_file_sha256.clone().unwrap_or_else(|| s("-")),
                    ]
                })
                .collect(),
        );
    }

    // ---------------------------------------------------------------- 16 Open items
    b.h2(S_OPEN, "Open items");
    let mut open = Vec::new();
    if !estimated.is_empty() {
        open.push(format!(
            "Estimated or digitised inputs: {}.",
            estimated.join(", ")
        ));
    }
    if !have {
        open.push(format!(
            "Load results are not computed; Sections {S_CASES} to {S_CRIT} are empty."
        ));
    }
    if res.methods.is_empty() {
        open.push(
            "No load-method equations were reported, so none are listed or verified.".to_string(),
        );
    }
    let unverified: Vec<String> = res
        .methods
        .iter()
        .flat_map(|mt| mt.equations.iter())
        .filter(|e| e.verified_against.is_none())
        .map(|e| e.id.clone())
        .collect();
    if !unverified.is_empty() {
        open.push(format!(
            "Equations not verified against their source page: {}.",
            unverified.join(", ")
        ));
    }
    if errors > 0 {
        open.push(format!(
            "The contract has {errors} validation error(s); results from it are not valid."
        ));
    }
    let failed: Vec<&str> = res
        .analyses
        .iter()
        .filter(|a| a.not_computed.is_some())
        .map(|a| a.title.as_str())
        .collect();
    if !failed.is_empty() {
        open.push(format!(
            "Requested analyses that were not computed: {}.",
            failed.join(", ")
        ));
    }
    let estimates: Vec<&str> = res
        .analyses
        .iter()
        .filter(|a| a.estimated && a.not_computed.is_none())
        .map(|a| a.title.as_str())
        .collect();
    if !estimates.is_empty() {
        open.push(format!(
            "Analyses whose method is an ALDER estimate and needs confirming: {}.",
            estimates.join(", ")
        ));
    }
    open.push(format!(
        "Limitations L1 to L5 in Section {S_ASSUME} remain in force."
    ));
    open.push(format!(
        "A result is independently verified only where the verification column of Section {S_TRACE} says so."
    ));
    open.push("[Reviewer sign-off: to be filled]".into());
    b.bullets(open);

    // ---------------------------------------------------------------- Appendices
    b.0.push(Block::Heading {
        level: 2,
        text: "Appendix A Complete input listing".into(),
    });
    b.p("The contract exactly as parsed (TOML form). The inputs hash above is of the original file bytes.");
    b.0.push(Block::Code {
        text: c.to_toml_string(),
    });
    b.0.push(Block::Heading {
        level: 2,
        text: "Appendix B Sources".into(),
    });
    let mut srcs: Vec<String> = Vec::new();
    let all_src = m
        .results
        .iter()
        .map(|r| r.source.clone())
        .chain(res.cases.iter().map(|k| k.clause.clone()))
        .chain(res.analyses.iter().map(|a| a.basis.clone()))
        .chain(
            res.methods
                .iter()
                .flat_map(|mt| mt.equations.iter().map(|e| e.source.clone())),
        );
    for x in all_src {
        if !srcs.contains(&x) {
            srcs.push(x);
        }
    }
    if srcs.is_empty() {
        b.p("No result sources: no results were computed.");
    } else {
        b.bullets(srcs);
    }
    b.0.push(Block::Heading {
        level: 2,
        text: "Appendix C Nomenclature".into(),
    });
    b.table(
        "TC-1",
        "Symbols",
        &["Symbol", "Meaning", "Unit"],
        vec![
            vec![s("n"), s("load factor (limit unless stated)"), s("-")],
            vec![s("EAS"), s("equivalent airspeed"), s("m/s")],
            vec![
                s("VS1, VS0, VA, VB, VC, VD, VF"),
                s("design speeds as defined by the certification basis"),
                s("m/s"),
            ],
            vec![s("eta"), s("semi-span fraction, 0 at the root"), s("-")],
            vec![s("MTOW"), s("maximum take-off weight (mass)"), s("kg")],
            vec![s("f"), s("ultimate factor"), s("-")],
        ],
    );

    let mut report = Report {
        cover,
        blocks: b.0,
        footer: format!("ALDER {} | {}", m.alder_version, report_no),
    };
    if c.aircraft.cert_basis.is_easa() {
        cite_report(&mut report);
    }
    report
}

/// Rewrite the report's own 14 CFR wording as CS citations. The input listing and numeric cells
/// are left as they are.
fn cite_report(r: &mut Report) {
    use crate::model::Block;
    use alder_core::basis::Cite;
    let cover = &mut r.cover;
    cover.title.cite();
    cover.subtitle.cite();
    cover.abstract_text.cite();
    cover.subject_terms.cite();
    cover.fields.iter_mut().for_each(|f| f.1.cite());
    for b in &mut r.blocks {
        match b {
            Block::Heading { text, .. } | Block::Para { text } | Block::Pending { text } => {
                text.cite()
            }
            Block::Bullets { items } => items.cite(),
            Block::Table {
                caption,
                head,
                rows,
                ..
            } => {
                caption.cite();
                head.cite();
                // A section number in a clause column ("23.397") also reads as a number.
                let clause: Vec<bool> = head.iter().map(|h| h.contains("Clause")).collect();
                for row in rows {
                    for (i, x) in row.iter_mut().enumerate() {
                        if clause.get(i) == Some(&true) || x.trim().parse::<f64>().is_err() {
                            x.cite();
                        }
                    }
                }
            }
            Block::Figure { caption, chart, .. } => {
                caption.cite();
                chart.series.iter_mut().for_each(|s| s.name.cite());
            }
            Block::Code { .. } => {}
        }
    }
}
