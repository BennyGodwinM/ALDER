//! `alder mil-misc`: MIL-A-8865B(AS) miscellaneous loads.

use crate::usage_error;
use alder_core::milspec_misc as m;

const LBF: f64 = m::LBF;
const LBF_FT: f64 = LBF * 0.3048;
const PSF: f64 = LBF / (0.3048 * 0.3048);

fn value(r: &m::Row) -> String {
    match r.unit {
        m::Unit::Newton => format!("{:.0} N ({:.0} lb)", r.value, r.value / LBF),
        m::Unit::NewtonMetre => format!("{:.1} N m ({:.1} ft-lb)", r.value, r.value / LBF_FT),
        m::Unit::Pascal => format!("{:.0} Pa ({:.1} psf)", r.value, r.value / PSF),
        m::Unit::Joule => format!("{:.0} J ({:.0} ft-lb)", r.value, r.value / LBF_FT),
    }
}

/// Positional input file and optional `--json <path>`, shared with `mil-general`.
pub(crate) fn args<'a>(args: &'a [String], command: &str) -> (&'a str, Option<&'a str>) {
    let (mut path, mut json) = (None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--json" {
            json = Some(
                it.next()
                    .unwrap_or_else(|| usage_error("--json needs a path"))
                    .as_str(),
            );
        } else if a.starts_with("--") || path.replace(a.as_str()).is_some() {
            usage_error(&format!("unknown argument '{a}'"));
        }
    }
    let Some(path) = path else {
        usage_error(&format!("{command} needs an input file"))
    };
    (path, json)
}

pub(crate) fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read '{path}': {e}. Check the path and permissions."))
}

pub(crate) fn write_json(path: &str, text: serde_json::Result<String>) -> Result<(), String> {
    let text = text.map_err(|e| e.to_string())?;
    std::fs::write(path, text + "\n").map_err(|e| format!("cannot write '{path}': {e}"))
}

pub fn run(a: &[String]) -> i32 {
    let (path, json) = args(a, "mil-misc");
    let out = match read(path)
        .and_then(|t| m::parse(&t))
        .and_then(|i| m::compute(&i))
    {
        Ok(o) => o,
        Err(e) => {
            crate::collect::message(&e);
            error_line!("Error: {e}");
            return 1;
        }
    };
    if crate::collect::active() {
        crate::collect::push(alder_report::analyses::mil_misc(&out));
        return 0;
    }
    println!("MIL-A-8865B(AS) miscellaneous loads");
    println!("\n  clause        level     item / case                                   load");
    for r in &out.rows {
        let level = match r.level {
            m::Level::Limit => "limit",
            m::Level::Ultimate => "ultimate",
        };
        println!(
            "  {:<13} {:<9} {}: {}  =  {}",
            r.clause,
            level,
            r.item,
            r.case,
            value(r)
        );
    }
    for a in &out.assumptions {
        println!("\nAssumption: {a}");
    }
    if let Some(j) = json {
        if let Err(e) = write_json(j, serde_json::to_string_pretty(&out)) {
            error_line!("Error: {e}");
            return 1;
        }
        eprintln!("JSON written to {j}");
    }
    0
}
