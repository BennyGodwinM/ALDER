//! `alder mil-crack`: MIL-A-8866C(AS) 3.4 damage tolerance, crack growth in metals.

use crate::usage_error;
use alder_core::milspec_crack::{self as m, IN, KSI};

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read '{path}': {e}. Check the path and permissions."))
}

fn len(a: f64) -> String {
    format!("{:.3} mm ({:.4} in)", a * 1e3, a / IN)
}

pub fn run(args: &[String]) -> i32 {
    let mut files = Vec::new();
    let (mut sequence, mut csv, mut per_g, mut ground) = (None, None, None, None);
    let mut max_lives = m::DEFAULT_MAX_LIFETIMES;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            files.push(a.as_str());
            continue;
        }
        let v = it
            .next()
            .unwrap_or_else(|| usage_error(&format!("{a} needs a value")));
        let num = || {
            v.parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
                .unwrap_or_else(|| usage_error(&format!("{a} needs a number")))
        };
        match a.as_str() {
            "--sequence" => sequence = Some(v.as_str()),
            "--csv" => csv = Some(v.as_str()),
            "--stress-per-g-mpa" => per_g = Some(num()),
            "--stress-per-g-ksi" => per_g = Some(num() * KSI),
            "--ground-stress-mpa" => ground = Some(num()),
            "--ground-stress-ksi" => ground = Some(num() * KSI),
            "--max-lifetimes" => {
                max_lives = v
                    .parse()
                    .ok()
                    .filter(|n| (1..=m::MAX_LIFETIMES_LIMIT).contains(n))
                    .unwrap_or_else(|| {
                        usage_error("--max-lifetimes needs a whole number from 1 to 10000")
                    })
            }
            _ => usage_error(&format!("unknown argument '{a}'")),
        }
    }
    for (mpa, ksi) in [
        ("--stress-per-g-mpa", "--stress-per-g-ksi"),
        ("--ground-stress-mpa", "--ground-stress-ksi"),
    ] {
        if args.iter().any(|a| a == mpa) && args.iter().any(|a| a == ksi) {
            usage_error(&format!("give {mpa} or {ksi}, not both"));
        }
    }
    let spectrum = match files.as_slice() {
        [_] if m::loading_ok(false, sequence.is_some(), per_g, ground) => None,
        [_, s] if m::loading_ok(true, sequence.is_some(), per_g, ground) => Some(*s),
        _ => usage_error(m::LOADING_NEEDS),
    };
    let load = || -> Result<(m::Case, Vec<m::Block>), String> {
        let case = m::parse_case(&read(files[0])?)?;
        let blocks = match (spectrum, sequence) {
            (Some(s), _) => m::parse_spectrum(&read(s)?)?,
            (None, Some(s)) => m::sequence_spectrum(&read(s)?, per_g.unwrap_or(0.0), ground)?,
            (None, None) => return Err("no spectrum.".into()),
        };
        Ok((case, blocks))
    };
    let result = load().and_then(|(c, b)| m::analyse(&c, &b, max_lives).map(|o| (c, o)));
    let (case, o) = match result {
        Ok(x) => x,
        Err(e) => {
            crate::collect::message(&e);
            error_line!("Error: {e}");
            return 1;
        }
    };
    if crate::collect::active() {
        let mut a =
            alder_report::analyses::mil_crack(&case, &o, sequence.is_some(), ground.is_some());
        if let Some(s) = per_g {
            a.inputs
                .push(("--stress-per-g".into(), format!("{s:.3} MPa")));
        }
        if let Some(s) = ground {
            a.inputs
                .push(("--ground-stress".into(), format!("{s:.3} MPa")));
        }
        a.inputs
            .push(("--max-lifetimes".into(), max_lives.to_string()));
        // a failed criterion is still a result
        crate::collect::push(a);
        return 0;
    }

    println!("MIL-A-8866C(AS) 3.4 damage tolerance, metals: linear elastic crack growth (ESTIMATE from your data)");
    println!("\nData used (3.4.2.1):");
    for d in &case.data {
        println!("  {d}");
    }
    println!("  {}", case.kind_text());
    if let Some(t) = case.thickness_m {
        println!("  thickness {}", len(t));
    }
    println!(
        "  residual strength stress {:.1} MPa ({:.2} ksi)",
        case.residual_mpa,
        case.residual_mpa / KSI
    );
    println!(
        "  one lifetime: {:.0} cycles of the spectrum",
        o.cycles_per_lifetime
    );

    println!(
        "\nInitial flaw a = {}, surface length {}",
        len(case.a0_m),
        len(case.surface_length_m(case.a0_m))
    );
    match (o.critical_a_m, o.critical_length_m) {
        (Some(a), Some(l)) => println!(
            "Critical size at the residual strength stress a = {}, surface length {}",
            len(a),
            len(l)
        ),
        _ => println!("No critical size at the residual strength stress up to the thickness"),
    }
    let life = o.life_text();
    println!("Life: {life}; {:.0} cycles run", o.cycles);
    println!("Onset of rapid propagation: {}", o.mode);

    println!("\n  lifetimes        a mm    surface length mm   K at residual stress MPa*sqrt(m)");
    for p in o.summary_points() {
        println!(
            "  {:>9.3} {:>11.3} {:>20.3} {:>34.2}",
            p.lifetimes,
            p.a_m * 1e3,
            p.surface_length_m * 1e3,
            p.kmax_residual
        );
    }
    if let Some(out) = csv {
        if let Err(e) = std::fs::write(out, m::history_csv(&o)) {
            error_line!("Error: could not write '{out}': {e}. Check the folder exists.");
            return 1;
        }
        println!("\nInspection data (size against life) written to {out}");
    }

    println!(
        "\n3.4.2.1 flaw does not reach critical size within one lifetime: {}",
        o.criterion(o.growth_ok)
    );
    println!(
        "3.4.2.1 flaw at failure not smaller than 0.25 in surface length (ALDER's reading): {}",
        o.criterion(o.length_ok)
    );
    println!("Result: {}", if o.pass { "PASS" } else { "FAIL" });
    for w in &o.warnings {
        eprintln!("warning: {w}");
    }
    if sequence.is_some() {
        eprintln!("note: {}", m::SEQUENCE_NOTE);
        if ground.is_none() {
            eprintln!("warning: {}", m::NO_GROUND_WARNING);
        }
    }
    eprintln!("note: {}", m::METHOD_NOTE);
    i32::from(!o.pass)
}
