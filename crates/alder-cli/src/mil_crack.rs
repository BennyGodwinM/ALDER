//! `alder mil-crack`: MIL-A-8866C(AS) 3.4 damage tolerance, crack growth in metals.

use crate::usage_error;
use alder_core::milspec_crack as m;

const IN: f64 = 0.0254;
const KSI: f64 = 6.894_757_293_168;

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
                    .filter(|n| (1..=10_000).contains(n))
                    .unwrap_or_else(|| {
                        usage_error("--max-lifetimes needs a whole number from 1 to 10000")
                    })
            }
            _ => usage_error(&format!("unknown argument '{a}'")),
        }
    }
    let spectrum = match (files.as_slice(), sequence) {
        ([_, s], None) if per_g.is_none() && ground.is_none() => Some(*s),
        ([_], Some(_)) if per_g.is_some_and(|x| x > 0.0) => None,
        _ => usage_error(
            "mil-crack needs a case file and a spectrum CSV, or a case file with --sequence <csv> and --stress-per-g-mpa or --stress-per-g-ksi above zero",
        ),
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
            eprintln!("Error: {e}");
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
    let kind = match case.kind {
        m::CrackType::Surface => format!("surface flaw, a/c = {} held constant", case.a_over_c),
        m::CrackType::Through => "through crack, two tips (surface length 2a)".into(),
        m::CrackType::Edge => "through crack, one tip (surface length a)".into(),
    };
    println!("  {kind}");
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
    let life = match o.end {
        m::End::Critical => format!("critical after {:.3} lifetimes", o.lifetimes),
        m::End::SpectrumFracture => format!(
            "fracture under a spectrum stress after {:.3} lifetimes",
            o.lifetimes
        ),
        m::End::Breakthrough => format!(
            "through the thickness after {:.3} lifetimes (growth as a through crack is not modelled)",
            o.lifetimes
        ),
        m::End::Survived => format!("more than {:.0} lifetimes (not critical)", o.lifetimes),
        m::End::NoGrowth => "no growth: no cycle exceeds the threshold in tension".into(),
    };
    println!("Life: {life}; {:.0} cycles run", o.cycles);
    println!("Onset of rapid propagation: {}", o.mode);

    println!("\n  lifetimes        a mm    surface length mm   K at residual stress MPa*sqrt(m)");
    let mut last = usize::MAX;
    let end = o.history.last().map_or(0.0, |p| p.lifetimes);
    for target in [0.0, 0.25, 0.5, 0.75, 0.9, 1.0] {
        let t = target * end;
        let i = o
            .history
            .iter()
            .position(|p| p.lifetimes >= t - 1e-12)
            .unwrap_or(o.history.len() - 1);
        if i != last {
            let p = &o.history[i];
            println!(
                "  {:>9.3} {:>11.3} {:>20.3} {:>34.2}",
                p.lifetimes,
                p.a_m * 1e3,
                p.surface_length_m * 1e3,
                p.kmax_residual
            );
            last = i;
        }
    }
    if let Some(out) = csv {
        if let Err(e) = std::fs::write(out, m::history_csv(&o)) {
            eprintln!("Error: could not write '{out}': {e}. Check the folder exists.");
            return 1;
        }
        println!("\nInspection data (size against life) written to {out}");
    }

    let ok = |b: bool| if b { "PASS" } else { "FAIL" };
    // A breakthrough ends the model, so a criterion it cannot settle is not a demonstrated failure.
    let criterion = |b: bool| {
        if !b && o.end == m::End::Breakthrough {
            "NOT SHOWN"
        } else {
            ok(b)
        }
    };
    println!(
        "\n3.4.2.1 flaw does not reach critical size within one lifetime: {}",
        criterion(o.growth_ok)
    );
    println!(
        "3.4.2.1 flaw at failure not smaller than 0.25 in surface length (ALDER's reading): {}",
        criterion(o.length_ok)
    );
    println!("Result: {}", ok(o.pass));
    for w in &o.warnings {
        eprintln!("warning: {w}");
    }
    if sequence.is_some() {
        eprintln!("note: stresses are your stress per g times the load factors of the maneuver sequence (ALDER assumption: one cycle from 1 g per event). The sequence holds maneuvers only: gust, landing and ground loads are missing, so add them in a spectrum CSV for the full usage.");
        if ground.is_none() {
            eprintln!("warning: no ground-air-ground cycle: give --ground-stress-mpa or --ground-stress-ksi.");
        }
    }
    eprintln!("note: no load-interaction (retardation) model, no sustained-load or environmental growth, no net-section check. beta must include the flaw shape and free-surface factors; ALDER does not derive it from a/c. 3.4.2.2 (composites) is shown by test and is not computed.");
    i32::from(!o.pass)
}
