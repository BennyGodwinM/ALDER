//! `alder mil-multivariate`: MIL-A-8863C(AS) 3.11.3.1 multivariate landing impact conditions.

use crate::usage_error;
use alder_core::milspec_landing::LandingType;
use alder_core::milspec_multivariate as m;
use std::fmt::Write;

fn number(flag: &str, v: &str) -> f64 {
    v.parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .unwrap_or_else(|| usage_error(&format!("{flag} needs a number, not '{v}'")))
}

pub fn run(args: &[String]) -> i32 {
    let mut inp = m::Input {
        landing: LandingType::Flared,
        vpa_kn: 0.0,
        pitch_deg: Vec::new(),
        lift_ratio: 1.1,
        reduced_sigma: false,
        orders: Vec::new(),
    };
    let (mut landing, mut csv) = (None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--reduced-sigma" {
            inp.reduced_sigma = true;
            continue;
        }
        let v = it
            .next()
            .unwrap_or_else(|| usage_error(&format!("{a} needs a value")));
        match a.as_str() {
            "--type" => landing = LandingType::parse(v),
            "--vpa-kn" => inp.vpa_kn = number(a, v),
            "--pitch-deg" => inp.pitch_deg.push(number(a, v)),
            "--lift-ratio" => inp.lift_ratio = number(a, v),
            "--orders" => {
                inp.orders = v
                    .split(',')
                    .map(|k| {
                        k.trim().parse().unwrap_or_else(|_| {
                            usage_error(&format!("--orders needs a list like 1,2,7, not '{v}'"))
                        })
                    })
                    .collect();
            }
            "--csv" => csv = Some(v.clone()),
            _ => usage_error(&format!("unknown argument '{a}'")),
        }
    }
    inp.landing = landing
        .unwrap_or_else(|| usage_error("--type needs cb-a, cb-bc, cb-d, flared, lbt or stol"));
    if inp.vpa_kn <= 0.0 {
        usage_error("--vpa-kn needs the power approach speed in knots");
    }
    if inp.pitch_deg.is_empty() {
        usage_error("--pitch-deg needs the mean pitch angle (trimmed power approach, lift 1.1 W); repeat it for the VPA and VTD values of Table I note (a)");
    }
    let e = match m::generate(&inp) {
        Ok(e) => e,
        Err(e) => {
            crate::collect::message(&e);
            error_line!("Error: {e}");
            return 1;
        }
    };

    let notes = [
        "a sample of the constant-PT surface (equal P on the variables off their means); the clause asks for all values on it, with intermediate combinations where they can govern.",
        "roll angle and off-centre distance are given to one side; apply the mirror image too. Roll is positive in the sense of the 2 degree mean.",
        "not computed: the dynamic analysis of each case, the 3.7 arresting forces between their upper and lower boundaries, and the hook-to-deck contact distances of Table I note (d).",
    ]
    .map(String::from);
    if crate::collect::active() {
        let a = alder_report::analyses::mil_multivariate(&inp.pitch_deg, &e, &notes);
        crate::collect::push(crate::with_inputs(a, args));
        return 0;
    }

    let mut table = String::from("case,pitch_mean,order");
    for v in &e.variables {
        let _ = write!(table, ",{}", v.name);
    }
    table.push_str(",pitch_rate_deg_s,clipped\n");
    for (i, c) in e.cases.iter().enumerate() {
        let _ = write!(table, "{},{},{}", i + 1, c.pitch_index + 1, c.order);
        for x in &c.values {
            let _ = write!(table, ",{x:.3}");
        }
        let _ = writeln!(
            table,
            ",{:.4},{}",
            c.pitch_rate_deg_s,
            if c.clipped { "yes" } else { "no" }
        );
    }

    println!("MIL-A-8863C(AS) 3.11.3.1 multivariate landing impact conditions (Navy version), Table I: P0 {:e}, PT {:e}", e.p0, e.pt);
    println!("\nvariable,mean,sigma,skew,extreme_min,extreme_max");
    for v in &e.variables {
        println!(
            "{},{:.3},{:.3},{},{:.3},{:.3}",
            v.name, v.mean, v.sigma, v.skew, v.min, v.max
        );
    }
    println!("\n{} cases", e.cases.len());
    match csv {
        Some(path) => {
            if let Err(err) = std::fs::write(&path, table) {
                error_line!("Error: could not write '{path}': {err}. Check the folder exists.");
                return 1;
            }
            println!("written to {path}");
        }
        None => print!("\n{table}"),
    }
    for n in &notes {
        eprintln!("note: {n}");
    }
    0
}
