//! Load results the report consumes. These are the *report-side* records: the M1 load engine
//! fills them (or `alder report --results results.json` reads them). A report built without them
//! states plainly that the results are not computed. All values are SI, **limit** loads, in the
//! contract frame (x aft, y right, z up) unless the contract says otherwise.

use alder_core::basis::Cite;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LoadsResults {
    /// Where the limit load factors came from, when the contract names no certification basis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<LimitsUsed>,
    #[serde(default)]
    pub cases: Vec<LoadCase>,
    /// One V-n diagram per loading condition.
    #[serde(default)]
    pub vn: Vec<VnDiagram>,
    #[serde(default)]
    pub components: Vec<ComponentLoads>,
    /// Wing root load by contributor (aerodynamic and inertia components), per case.
    #[serde(default)]
    pub root_breakdown: Vec<RootBreakdown>,
    #[serde(default)]
    pub fea_exports: Vec<FeaExport>,
    /// Preliminary wing box margins of safety (`alder box`), if the contract defines a box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wing_box: Option<BoxMargins>,
    /// Margins of the tail boxes (`[[tail_boxes]]`), one per surface.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tail_boxes: Vec<BoxMargins>,
    /// Margins of the fuselage stations (`[fuselage_box]`); `eta` is the fraction of the length and
    /// `y_m` the station x.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuselage_box: Option<BoxMargins>,
    /// Dynamic gust response of the modal strip model (`alder gust`), if the contract has `[[flexible]]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gust_dynamic: Option<GustDynamic>,
    /// Further load analyses of the run (Sections 12 and 13): one per `alder` load command.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub analyses: Vec<Analysis>,
    /// Which load commands are in this report and why the others are not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub coverage: Vec<Coverage>,
    /// The methods the load engine used, with their governing equations, assumptions and
    /// limitations. The report states only what is listed here, never more.
    #[serde(default)]
    pub methods: Vec<Method>,
}

/// The limit load factors of a `cert_basis = "none"` run. They are not in the contract, so the
/// report has to state them.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LimitsUsed {
    /// Short name, e.g. "user-defined limits".
    pub label: String,
    /// The source and the values, as full sentences.
    pub statement: String,
}

/// One governing equation. `verified_against` names the source page it was checked against
/// (document, amendment or edition, page, and who checked); `None` means it was not checked
/// and the report says so.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Equation {
    pub id: String,
    pub name: String,
    /// Plain-text form, e.g. `n_gust = 1 + K_g U_de V a / (498 W/S)`.
    pub expression: String,
    /// (symbol, meaning and unit)
    #[serde(default)]
    pub symbols: Vec<(String, String)>,
    /// Regulation paragraph with amendment, or textbook edition and page.
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_against: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Method {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub equations: Vec<Equation>,
    #[serde(default)]
    pub assumptions: Vec<String>,
    #[serde(default)]
    pub limitations: Vec<String>,
}

/// One load case, e.g. "positive manoeuvre at VA".
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LoadCase {
    /// Stable id, matches `ComponentLoads::case_id` and the manifest result id.
    pub id: String,
    pub name: String,
    /// Regulation paragraph with amendment, or the formula source.
    pub clause: String,
    pub eas_ms: f64,
    pub load_factor_n: f64,
    pub mass_kg: f64,
    #[serde(default)]
    pub condition: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct VnCurve {
    pub name: String,
    pub clause: String,
    /// (EAS m/s, load factor n)
    pub points: Vec<(f64, f64)>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct VnCorner {
    pub label: String,
    pub eas_ms: f64,
    pub n: f64,
    pub clause: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct VnDiagram {
    /// Loading condition name; empty if there is one diagram.
    #[serde(default)]
    pub condition: String,
    pub curves: Vec<VnCurve>,
    #[serde(default)]
    pub corners: Vec<VnCorner>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Station {
    /// Semi-span fraction, 0 at the root.
    pub eta: f64,
    pub y_m: f64,
    pub shear_n: f64,
    pub bending_nm: f64,
    pub torque_nm: f64,
}

/// Shear, bending moment and torque along one component for one load case.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ComponentLoads {
    /// Contract surface name, or another primary-structure component name.
    pub component: String,
    pub case_id: String,
    /// Case name and clause, for a component whose cases are not in `cases` (the fuselage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub case_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clause: Option<String>,
    pub stations: Vec<Station>,
}

/// One contributor's share of the root load of one component for one case.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RootBreakdown {
    pub component: String,
    pub case_id: String,
    pub contributor: String,
    pub shear_n: f64,
    pub bending_nm: f64,
    pub torque_nm: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FeaExport {
    /// "nastran_bdf", "optistruct_fem", "calculix_inp", "abaqus_inp", "ansys" or "csv".
    pub format: String,
    pub file: String,
    pub sha256: String,
}

/// One margin of safety check of the wing box at one section: the governing case over all cases.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BoxCheckRecord {
    pub element: String,
    pub check: String,
    pub mode: String,
    pub applied_pa: f64,
    pub allowable_pa: f64,
    /// `None` when nothing loads the element (infinite margin).
    pub margin: Option<f64>,
    pub case: String,
    pub method: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BoxSectionRecord {
    pub eta: f64,
    pub y_m: f64,
    pub checks: Vec<BoxCheckRecord>,
}

/// Wing box margins of safety. PRELIMINARY SIZING: the report says so wherever it prints them.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BoxMargins {
    pub surface: String,
    pub ultimate_factor: f64,
    pub sections: Vec<BoxSectionRecord>,
    #[serde(default)]
    pub assumptions: Vec<String>,
    /// Warnings of the run (estimated allowables, negative margins).
    #[serde(default)]
    pub warnings: Vec<String>,
}

impl LoadsResults {
    pub fn is_empty(&self) -> bool {
        self.cases.is_empty()
            && self.vn.is_empty()
            && self.components.is_empty()
            && self.fea_exports.is_empty()
            && self.methods.is_empty()
            && self.wing_box.is_none()
            && self.tail_boxes.is_empty()
            && self.fuselage_box.is_none()
            && self.gust_dynamic.is_none()
            && self.analyses.is_empty()
    }
}

/// Which part of the report an analysis belongs to.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisGroup {
    /// Part 23 / Part 25 load analyses (Section 12).
    #[default]
    Load,
    /// MIL specification and JSSG-2006 analyses (Section 13).
    Military,
}

/// One table of an analysis. A column headed exactly `Clause` carries the citation of each row.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AnalysisTable {
    pub caption: String,
    pub head: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// The result of one `alder` load command, as the report presents it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Analysis {
    /// Stable id, the command name (`controls`), numbered when it appears more than once.
    pub id: String,
    pub group: AnalysisGroup,
    pub title: String,
    /// The command line that gives the same numbers, without the contract path.
    pub command: String,
    /// The regulation or specification paragraphs the analysis follows.
    pub basis: String,
    /// True when the method is an ALDER estimate rather than a printed method.
    #[serde(default)]
    pub estimated: bool,
    /// What was and was not verified.
    #[serde(default)]
    pub verification: String,
    /// Statements printed before the tables, including warnings of the run.
    #[serde(default)]
    pub notes: Vec<String>,
    /// Inputs that are not in the contract: (name, value), with SHA-256 for files.
    #[serde(default)]
    pub inputs: Vec<(String, String)>,
    #[serde(default)]
    pub tables: Vec<AnalysisTable>,
    #[serde(default)]
    pub assumptions: Vec<String>,
    #[serde(default)]
    pub limitations: Vec<String>,
    /// Why there is no result. The report then says so and gives no numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_computed: Option<String>,
}

impl Analysis {
    pub fn new(group: AnalysisGroup, title: &str, basis: &str) -> Analysis {
        Analysis {
            group,
            title: title.into(),
            basis: basis.into(),
            ..Analysis::default()
        }
    }
    /// Add a table; an empty one is left out.
    pub fn table(&mut self, caption: &str, head: &[&str], rows: Vec<Vec<String>>) {
        if !rows.is_empty() {
            self.tables.push(AnalysisTable {
                caption: caption.into(),
                head: head.iter().map(|h| (*h).to_string()).collect(),
                rows,
            });
        }
    }
    /// The distinct entries of the `Clause` columns, in order of appearance.
    pub fn clauses(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for t in &self.tables {
            let Some(i) = t.head.iter().position(|h| h == "Clause") else {
                continue;
            };
            for c in t.rows.iter().filter_map(|r| r.get(i)) {
                if !c.is_empty() && !out.contains(c) {
                    out.push(c.clone());
                }
            }
        }
        out
    }
}

/// One load command and whether this report holds its result.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    pub command: String,
    pub status: String,
}

/// Dynamic gust response at the speed points of 25.341(a), flexible and rigid.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GustDynamic {
    pub clause_set: String,
    #[serde(default)]
    pub rows: Vec<GustDynRow>,
    #[serde(default)]
    pub assumptions: Vec<String>,
}

/// One speed point of one condition.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GustDynRow {
    pub condition: String,
    pub mass_kg: f64,
    /// "B", "C" or "D".
    pub label: String,
    pub v_eas_ms: f64,
    /// Where the modes came from (`flexible[].source`).
    pub source: String,
    pub channels: Vec<GustDynChannel>,
}

/// Critical response of one quantity. Increments over 1 g; the down gust is the mirror image.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GustDynChannel {
    pub quantity: String,
    pub unit: String,
    pub altitude_m: f64,
    pub h_ft: f64,
    pub uds_fps: f64,
    pub flexible_peak: f64,
    pub rigid_peak: f64,
    /// Every quantity of the model at the instant this one peaks (up gust): (name, value). AC 25.341-1 para 6.3.2.3.
    #[serde(default)]
    pub correlated: Vec<(String, f64)>,
}

/// CS citations for every text an analysis carries. User inputs and numeric cells are left alone.
impl Cite for Analysis {
    fn cite(&mut self) {
        self.title.cite();
        self.basis.cite();
        self.verification.cite();
        self.notes.cite();
        self.assumptions.cite();
        self.limitations.cite();
        self.not_computed.cite();
        for t in &mut self.tables {
            t.caption.cite();
            t.head.cite();
            // A section number in a clause column ("23.397") also reads as a number.
            let clause: Vec<bool> = t.head.iter().map(|h| h.contains("Clause")).collect();
            for row in &mut t.rows {
                for (i, x) in row.iter_mut().enumerate() {
                    if clause.get(i) == Some(&true) || x.trim().parse::<f64>().is_err() {
                        x.cite();
                    }
                }
            }
        }
    }
}

impl Cite for BoxMargins {
    fn cite(&mut self) {
        self.assumptions.cite();
        self.warnings.cite();
        for c in self.sections.iter_mut().flat_map(|s| &mut s.checks) {
            c.method.cite();
        }
    }
}

/// CS citations for the results file of a project on an EASA basis.
impl Cite for LoadsResults {
    fn cite(&mut self) {
        for c in &mut self.cases {
            c.name.cite();
            c.clause.cite();
        }
        for d in &mut self.vn {
            for c in &mut d.curves {
                c.clause.cite();
            }
            for c in &mut d.corners {
                c.clause.cite();
            }
        }
        self.wing_box.cite();
        self.tail_boxes.cite();
        self.fuselage_box.cite();
        if let Some(g) = &mut self.gust_dynamic {
            g.clause_set.cite();
            g.assumptions.cite();
        }
        self.analyses.cite();
        for m in &mut self.methods {
            m.name.cite();
            m.assumptions.cite();
            m.limitations.cite();
            for e in &mut m.equations {
                e.name.cite();
                e.source.cite();
                e.verified_against.cite();
            }
        }
    }
}
