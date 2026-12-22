//! `alder mil-exposure`, `mil-sonic`, `mil-divergence` and `mil-stores`: MIL-A-8870C(AS), Navy version.

use crate::usage_error;
use alder_core::milspec_divergence as dv;
use alder_core::milspec_flutter::OUTSIDE;
use alder_core::milspec_stores as st;
use alder_core::milspec_vibro as vb;

/// The first argument is the input file; every other one is a flag with a value.
fn flags<'a>(args: &'a [String], known: &[&str]) -> Vec<(&'a str, &'a str)> {
    args.chunks(2)
        .map(|c| match c {
            [f, v] if known.contains(&f.as_str()) => (f.as_str(), v.as_str()),
            [f] if known.contains(&f.as_str()) => usage_error(&format!("{f} needs a value")),
            _ => usage_error(&format!("unknown argument '{}'", c[0])),
        })
        .collect()
}

fn number<T: std::str::FromStr>(flag: &str, value: &str) -> T {
    value
        .parse()
        .unwrap_or_else(|_| usage_error(&format!("{flag} needs a number, not '{value}'")))
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map_err(|e| format!("could not read '{path}': {e}. Check the path."))
}

fn input_path<'a>(args: &'a [String], command: &str) -> &'a str {
    match args.first() {
        Some(p) if !p.starts_with("--") => p,
        _ => usage_error(&format!("{command} needs an input file")),
    }
}

/// The flags of a flags-only run, for the report's record of inputs.
fn pairs(args: &[String]) -> Vec<(String, String)> {
    args.chunks(2)
        .filter_map(|c| Some((c.first()?.clone(), c.get(1)?.clone())))
        .collect()
}

fn fail(e: &str) -> i32 {
    crate::collect::message(e);
    error_line!("Error: {e}");
    1
}

pub fn exposure_cmd(args: &[String]) -> i32 {
    let (mut hours, mut cats, mut jbd, mut flight) = (None, None, None, vec![]);
    for (f, v) in flags(
        args,
        &["--flight-hours", "--catapults", "--jbd", "--condition"],
    ) {
        match f {
            "--flight-hours" => hours = Some(number::<f64>(f, v)),
            "--catapults" => cats = Some(number::<u32>(f, v)),
            "--jbd" => jbd = Some(number::<u32>(f, v)),
            _ => flight.push(vb::parse_condition(v).unwrap_or_else(|e| usage_error(&e))),
        }
    }
    let (Some(flight_hours), Some(catapult_launches)) = (hours, cats) else {
        usage_error("mil-exposure needs --flight-hours and --catapults (0 if not shipboard)")
    };
    let service = vb::Service {
        flight_hours,
        catapult_launches,
        jbd_exposures: jbd,
    };
    let e = match vb::exposure(service, &flight) {
        Ok(e) => e,
        Err(e) => return fail(&e),
    };
    if crate::collect::active() {
        let warning = vb::flight_time_warning(service, &e);
        let mut a = alder_report::analyses::mil_exposure(&e, flight.len(), warning.as_deref());
        a.inputs = pairs(args);
        crate::collect::push(a);
        return 0;
    }
    println!("MIL-A-8870C(AS) 3.1.2.1 vibroacoustic exposure time (Navy version); 3.1.2.2b scatter factor 2 for demonstration");
    println!("\n  condition       clause     service h   demonstrate h   basis");
    for x in &e {
        println!(
            "  {:<14}  {:<9}{:>11.2}{:>16.2}   {}",
            x.name,
            x.clause,
            x.hours,
            x.demonstration_hours(),
            x.basis
        );
    }
    if flight.is_empty() {
        eprintln!("warning: {}", vb::NO_FLIGHT_WARNING);
    }
    if let Some(w) = vb::flight_time_warning(service, &e) {
        eprintln!("warning: {w}");
    }
    eprintln!("note: {}", vb::EXPOSURE_NOTE);
    0
}

pub fn sonic_cmd(args: &[String]) -> i32 {
    let path = input_path(args, "mil-sonic");
    flags(&args[1..], &[]);
    let (input, r) = match read(path)
        .and_then(|t| vb::parse_sonic(&t))
        .and_then(|i| vb::sonic(&i).map(|r| (i, r)))
    {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    if crate::collect::active() {
        crate::collect::push(alder_report::analyses::mil_sonic(&input, &r));
        return 0;
    }
    println!(
        "ESTIMATE: sonic fatigue of panel '{}' {}",
        input.panel.name,
        vb::SONIC_METHOD
    );
    println!(
        "fn = {} Hz, damping ratio = {:.4}, pressure factor {} (3.1.2.2a), scatter factor {} on exposure (3.1.2.2b)",
        input.panel.natural_frequency_hz,
        r.damping_ratio,
        vb::PRESSURE_FACTOR,
        vb::SCATTER_FACTOR
    );
    println!("\n  condition       clause     service h   PSD Pa^2/Hz   rms stress MPa      cycles   damage (1 life)");
    for c in &r.conditions {
        println!(
            "  {:<14}  {:<9}{:>11.2}{:>14.4e}{:>17.3}{:>12.3e}{:>18.4e}{}",
            c.name,
            c.clause,
            c.hours,
            c.psd_pa2_hz,
            c.stress_rms_mpa,
            c.cycles,
            c.damage_one_life,
            if c.few_samples_margin {
                "   (+3.5 dB, 4.2.2.6d: fewer than 3 samples)"
            } else {
                ""
            }
        );
    }
    println!(
        "\nMiner damage with scatter factor 2: {:.4e} (limit 1)",
        r.damage_with_scatter
    );
    for m in &r.missing {
        println!("NOT ASSESSED: {m}");
    }
    println!(
        "result: {}",
        match r.pass() {
            Some(true) => "PASS (ESTIMATE)",
            Some(false) => "FAIL (ESTIMATE)",
            None => "INCOMPLETE",
        }
    );
    for w in &r.warnings {
        eprintln!("warning: {w}");
    }
    eprintln!("note: {}", vb::SONIC_NOTE);
    i32::from(r.pass() != Some(true))
}

pub fn divergence_cmd(args: &[String]) -> i32 {
    let path = input_path(args, "mil-divergence");
    flags(&args[1..], &[]);
    let (input, r) = match read(path)
        .and_then(|t| dv::parse(&t))
        .and_then(|i| dv::divergence(&i).map(|r| (i, r)))
    {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    if crate::collect::active() {
        crate::collect::push(alder_report::analyses::mil_divergence(&input, &r));
        return 0;
    }
    println!("ESTIMATE: torsional divergence of '{}' by strip theory (MIL-A-8870C(AS) 3.1.1a and 4.2.1.2, Navy version; method is ALDER's choice)", input.name);
    println!(
        "lift-curve slope used {:.3} /rad{}",
        r.lift_slope_used,
        input.limit_mach.map_or(String::new(), |m| format!(
            " (Prandtl-Glauert at Mach {:.3} = 1.15 ML)",
            1.15 * m
        ))
    );
    match (r.q_pa, r.eas_mps, r.margin) {
        (Some(q), Some(v), Some(m)) => {
            println!("divergence dynamic pressure {q:.0} Pa, equivalent airspeed {v:.1} m/s");
            println!(
                "required {:.1} m/s (1.15 x VL {:.1}); margin over VL {:.1} %",
                r.required_eas_mps,
                input.limit_speed_eas_mps,
                100.0 * m
            );
        }
        _ => println!(
            "no torsional divergence: the aerodynamic centre is nowhere ahead of the elastic axis"
        ),
    }
    println!(
        "result: {}",
        if r.pass {
            "PASS (ESTIMATE)"
        } else {
            "FAIL (ESTIMATE)"
        }
    );
    eprintln!("note: {}", dv::NOTE);
    eprintln!("note: {OUTSIDE}");
    i32::from(!r.pass)
}

pub fn stores_cmd(args: &[String]) -> i32 {
    let path = input_path(args, "mil-stores");
    let (mut results, mut limit) = (None, st::DEFAULT_LIMIT);
    for (f, v) in flags(&args[1..], &["--results", "--max"]) {
        if f == "--results" {
            results = Some(v);
        } else {
            limit = number(f, v);
            if limit == 0 || limit > st::HARD_LIMIT {
                usage_error(&format!("--max must be 1 to {}", st::HARD_LIMIT));
            }
        }
    }
    let run = || {
        let input = st::parse(&read(path)?)?;
        let e = st::enumerate(&input, limit)?;
        let r = match results {
            Some(p) => st::parse_results(&read(p)?)?,
            None => Default::default(),
        };
        let s = st::check(&e.configurations, &r, input.limit_speed_with_stores_eas_mps)?;
        Ok::<_, String>((input, e, s))
    };
    let (input, e, status) = match run() {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    let v = input.limit_speed_with_stores_eas_mps;
    if crate::collect::active() {
        crate::collect::push(alder_report::analyses::mil_stores(v, &e, &status));
        return 0;
    }
    println!("MIL-A-8870C(AS) 3.2.1.2 store carriage configurations (Navy version): VL with stores {v:.1} m/s EAS, required flutter speed {:.1} m/s (15 %), damping g >= {}", (1.0 + st::MARGIN) * v, st::MIN_DAMPING);
    print!("\n{}", st::listing_csv(&e.configurations, &status));
    let mut n = [0usize; 4];
    for s in &status {
        n[match s {
            st::Status::Pass => 0,
            st::Status::Fail => 1,
            st::Status::Incomplete => 2,
            st::Status::Untested => 3,
        }] += 1;
    }
    println!(
        "\n{} configurations: {} pass, {} fail, {} incomplete (speed or damping missing), {} untested",
        e.configurations.len(),
        n[0],
        n[1],
        n[2],
        n[3]
    );
    for m in &e.not_covered {
        println!("not covered: {m}");
    }
    eprintln!("note: {}", st::NOTE);
    eprintln!("note: {OUTSIDE}");
    i32::from(n[1] > 0)
}
