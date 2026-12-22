//! `alder mil-general`: MIL-A-8860B(AS) design gross weights, limit speed and general strength rules.

use crate::mil8865::{args, read, write_json};
use alder_core::milspec_general as m;

const LB: f64 = 0.453_592_37;
const KT: f64 = 1852.0 / 3600.0;

pub fn run(a: &[String]) -> i32 {
    let (path, json) = args(a, "mil-general");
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
        // a failed check is still a result
        crate::collect::push(alder_report::analyses::mil_general(&out));
        return 0;
    }
    println!("MIL-A-8860B(AS) general requirements");
    println!(
        "\nUltimate load = {} x limit load (3.1.3), except where a specific ultimate load is given.",
        out.ultimate_factor
    );
    println!(
        "\n  clause    design weight                                      kg         lb  used for"
    );
    for w in &out.weights {
        println!(
            "  {:<9} {:<46} {:>8.0} {:>10.0}  {}",
            w.clause,
            w.name,
            w.kg,
            w.kg / LB,
            w.used_for
        );
    }
    if let Some((v, why)) = out.limit_speed_eas_ms {
        println!(
            "\n6.3.3.8 landing and takeoff limit speed: {v:.1} m/s EAS ({:.1} kt), {why}",
            v / KT
        );
    }
    if !out.checks.is_empty() {
        println!("\nChecks:");
        for c in &out.checks {
            println!(
                "  {:<8} {:<20} {}  [{}]",
                c.clause,
                c.item,
                c.detail,
                if c.pass { "ok" } else { "FAIL" }
            );
        }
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
    i32::from(!out.all_pass())
}
