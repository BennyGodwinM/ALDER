//! ALDER technical-report export. One format-neutral document model ([`Report`]) built from the
//! contract, the run manifest and the optional load results, rendered to Markdown, HTML, PDF,
//! XLSX, CSV, JSON and LaTeX. The layout follows the NASA technical-report convention AVIDES uses for its
//! review packages: cover and report documentation page, contents, numbered sections, appendices.
//! Output is deterministic: no clock is read.

mod adapt;
pub mod analyses;
mod build;
mod chart;
mod latex;
mod model;
mod pdf;
mod pdfw;
mod results;
mod text;
mod wb;
mod xlsx;

pub use adapt::{
    add_fuselage, add_fuselage_box, add_gust_dynamic, add_tail_box, add_wing, add_wing_box,
    analysis_manifest_records, from_vn, fuselage_manifest_records, gust_dynamic_manifest_records,
    limits_used, merge_missing, vn_manifest_records, wing_box_manifest_records,
    wing_manifest_records,
};
pub use build::num;
pub use build::{build, Input, Options};
pub use model::*;
pub use results::*;

use std::path::{Path, PathBuf};

/// Output formats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Html,
    Pdf,
    Xlsx,
    Csv,
    Json,
    Latex,
}

impl Format {
    pub const ALL: [Format; 7] = [
        Format::Markdown,
        Format::Html,
        Format::Pdf,
        Format::Xlsx,
        Format::Csv,
        Format::Json,
        Format::Latex,
    ];
    pub fn parse(s: &str) -> Option<Format> {
        match s.trim().to_ascii_lowercase().as_str() {
            "md" | "markdown" => Some(Format::Markdown),
            "html" => Some(Format::Html),
            "pdf" => Some(Format::Pdf),
            "xlsx" => Some(Format::Xlsx),
            "csv" => Some(Format::Csv),
            "json" => Some(Format::Json),
            "tex" | "latex" => Some(Format::Latex),
            _ => None,
        }
    }
}

pub fn markdown(r: &Report) -> String {
    text::markdown(r)
}
pub fn html(r: &Report) -> String {
    text::html(r)
}
/// LaTeX source (`article`); figures are the `figures/*.svg` files of the Markdown export.
pub fn latex(r: &Report) -> String {
    latex::render(r)
}
/// LaTeX-escape one string.
pub fn latex_escape(s: &str) -> String {
    latex::escape(s)
}
pub fn json(r: &Report) -> String {
    text::json(r)
}
pub fn tables_csv(r: &Report) -> String {
    text::tables_csv(r)
}
pub fn pdf(r: &Report) -> Vec<u8> {
    pdf::render(r)
}
pub fn xlsx(r: &Report) -> Result<Vec<u8>, String> {
    xlsx::render(r).map_err(|e| e.to_string())
}
/// SVG of one chart (the Markdown report links these as `figures/<id>.svg`).
pub fn figure_svg(c: &Chart) -> String {
    chart::svg(c)
}

/// Write the chosen formats into `dir` as `alder_report.*`. Markdown also writes `figures/*.svg`.
/// Returns the paths written.
pub fn write_all(r: &Report, dir: &Path, formats: &[Format]) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create '{}': {e}", dir.display()))?;
    let mut out = Vec::new();
    let mut figures_done = false;
    let mut put = |name: &str, bytes: &[u8]| -> Result<(), String> {
        let p = dir.join(name);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create '{}': {e}", parent.display()))?;
        }
        std::fs::write(&p, bytes).map_err(|e| format!("cannot write '{}': {e}", p.display()))?;
        out.push(p);
        Ok(())
    };
    for f in formats {
        match f {
            Format::Markdown | Format::Latex => {
                if *f == Format::Markdown {
                    put("alder_report.md", markdown(r).as_bytes())?;
                } else {
                    put("alder_report.tex", latex(r).as_bytes())?;
                }
                if !figures_done {
                    for (id, _, ch) in r.figures() {
                        put(&format!("figures/{id}.svg"), figure_svg(ch).as_bytes())?;
                    }
                    figures_done = true;
                }
            }
            Format::Html => put("alder_report.html", html(r).as_bytes())?,
            Format::Pdf => put("alder_report.pdf", &pdf(r))?,
            Format::Xlsx => put("alder_report.xlsx", &xlsx(r)?)?,
            Format::Csv => put("alder_report_tables.csv", tables_csv(r).as_bytes())?,
            Format::Json => put("alder_report.json", json(r).as_bytes())?,
        }
    }
    Ok(out)
}
