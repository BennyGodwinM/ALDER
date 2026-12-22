//! `alder mil-hoist`: MIL-A-8863C(AS) 3.13.3.2 emergency hoisting.

use crate::{load_contract, print_issues, usage_error, validate};
use alder_core::milspec_hoist as h;
use std::fmt::Write;

fn number(flag: &str, v: &str) -> f64 {
    v.trim()
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .unwrap_or_else(|| usage_error(&format!("{flag} needs a number, not '{v}'")))
}

pub fn run(args: &[String]) -> i32 {
    let mut inp = h::Input {
        hoist_m: None,
        azimuth_step_deg: 15.0,
    };
    let (mut path, mut csv) = (None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if !a.starts_with("--") {
            if path.replace(a.as_str()).is_some() {
                usage_error(&format!("unknown argument '{a}'"));
            }
            continue;
        }
        let v = it
            .next()
            .unwrap_or_else(|| usage_error(&format!("{a} needs a value")));
        match a.as_str() {
            "--hoist-m" => {
                let p: Vec<f64> = v.split(',').map(|x| number(a, x)).collect();
                inp.hoist_m = Some(
                    p.try_into()
                        .unwrap_or_else(|_| usage_error("--hoist-m needs x,y,z in metres")),
                );
            }
            "--azimuth-step-deg" => inp.azimuth_step_deg = number(a, v),
            "--csv" => csv = Some(v.clone()),
            _ => usage_error(&format!("unknown argument '{a}'")),
        }
    }
    let Some(path) = path else {
        usage_error("mil-hoist needs a contract file")
    };
    let contract = match load_contract(path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}");
            return 1;
        }
    };
    if print_issues(&validate(&contract)) > 0 {
        return 1;
    }
    let r = match h::compute(&contract, &inp) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    println!("MIL-A-8863C(AS) 3.13.3.2 emergency hoisting, limit loads (Navy version): wheels on a {:.0} degree plane, vertical load factor {:.1}, vertical cable", h::PLANE_DEG, h::LOAD_FACTOR);
    println!("\nLargest load per wheel over every azimuth, loading and cable tension (body axes):");
    println!("  leg           component      load N   azimuth deg   cable N  loading");
    let legs: Vec<&str> = r.rows.first().map_or(Vec::new(), |x| {
        x.wheels.iter().map(|w| w.leg.as_str()).collect()
    });
    type Pick = fn(&h::WheelForce) -> f64;
    let picks: [(&str, Pick); 4] = [
        ("reaction", |w| w.reaction_n),
        ("forward", |w| w.forward_n),
        ("lateral", |w| w.lateral_n),
        ("vertical", |w| w.vertical_n),
    ];
    for (i, leg) in legs.iter().enumerate() {
        for (name, f) in picks {
            let best = r
                .rows
                .iter()
                .max_by(|a, b| f(&a.wheels[i]).abs().total_cmp(&f(&b.wheels[i]).abs()))
                .expect("rows are not empty when there are legs");
            println!(
                "  {:<13} {:<10}{:>10.0} {:>13.1} {:>9.0}  {}",
                leg,
                name,
                f(&best.wheels[i]),
                best.azimuth_deg,
                best.cable_n,
                best.condition
            );
        }
    }
    if let Some(best) = r.rows.iter().max_by(|a, b| a.cable_n.total_cmp(&b.cable_n)) {
        println!(
            "\nLargest cable load with all wheels on the plane: {:.0} N at azimuth {:.1} deg ({})",
            best.cable_n, best.azimuth_deg, best.condition
        );
    }
    for group in r.tipping.chunk_by(|a, b| a.0 == b.0) {
        let az: Vec<String> = group.iter().map(|x| format!("{:.1}", x.1)).collect();
        println!(
            "no equilibrium on all wheels ({}), azimuth deg: {}",
            group[0].0,
            az.join(" ")
        );
    }
    if let Some(out) = csv {
        let mut t = String::from(
            "condition,azimuth_deg,point,load_n,forward_n,lateral_n,vertical_n,cable_n\n",
        );
        for x in &r.rows {
            let name = x.condition.replace('"', "\"\"");
            let mut row = |point: &str, l: f64, f: f64, s: f64, v: f64| {
                let _ = writeln!(
                    t,
                    "\"{name}\",{},{point},{l:.1},{f:.1},{s:.1},{v:.1},{:.1}",
                    x.azimuth_deg, x.cable_n
                );
            };
            for w in &x.wheels {
                row(&w.leg, w.reaction_n, w.forward_n, w.lateral_n, w.vertical_n);
            }
            row(
                "cable",
                x.cable_n,
                x.cable_forward_n,
                x.cable_lateral_n,
                x.cable_vertical_n,
            );
        }
        if let Err(e) = std::fs::write(&out, t) {
            eprintln!("Error: could not write '{out}': {e}. Check the folder exists.");
            return 1;
        }
        println!("all rows written to {out}");
    }
    for a in &r.assumptions {
        eprintln!("note: {a}");
    }
    if r.rows.is_empty() {
        eprintln!("Error: the airplane cannot rest on all its wheels at any azimuth. Check the gear positions, the CG and --hoist-m.");
        return 1;
    }
    0
}
