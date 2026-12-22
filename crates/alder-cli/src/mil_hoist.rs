//! `alder mil-hoist`: MIL-A-8863C(AS) 3.13.3.2 emergency hoisting.

use crate::{load_contract, print_issues, usage_error, validate};
use alder_core::milspec_hoist as h;
use std::fmt::Write;

/// The largest of each wheel load component, the largest cable load and the azimuths without equilibrium.
fn summary(r: &h::Hoisting) -> alder_report::analyses::MilHoist {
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
    let mut largest = Vec::new();
    for (i, leg) in legs.iter().enumerate() {
        for (name, f) in picks {
            let best = r
                .rows
                .iter()
                .max_by(|a, b| f(&a.wheels[i]).abs().total_cmp(&f(&b.wheels[i]).abs()))
                .expect("rows are not empty when there are legs");
            largest.push((
                (*leg).to_string(),
                name,
                f(&best.wheels[i]),
                best.azimuth_deg,
                best.cable_n,
                best.condition.clone(),
            ));
        }
    }
    alder_report::analyses::MilHoist {
        largest,
        cable: r
            .rows
            .iter()
            .max_by(|a, b| a.cable_n.total_cmp(&b.cable_n))
            .map(|x| (x.cable_n, x.azimuth_deg, x.condition.clone())),
        tipping: r
            .tipping
            .chunk_by(|a, b| a.0 == b.0)
            .map(|group| {
                let az: Vec<String> = group.iter().map(|x| format!("{:.1}", x.1)).collect();
                (group[0].0.clone(), az.join(" "))
            })
            .collect(),
        assumptions: r.assumptions.clone(),
    }
}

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
            error_line!("Error: {e}");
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
    let no_rest = "the airplane cannot rest on all its wheels at any azimuth. Check the gear positions, the CG and --hoist-m.";
    let s = summary(&r);
    if crate::collect::active() {
        if r.rows.is_empty() {
            crate::collect::message(no_rest);
            return 1;
        }
        let a = alder_report::analyses::mil_hoist(&s);
        crate::collect::push(crate::with_inputs(a, args));
        return 0;
    }
    println!("MIL-A-8863C(AS) 3.13.3.2 emergency hoisting, limit loads (Navy version): wheels on a {:.0} degree plane, vertical load factor {:.1}, vertical cable", h::PLANE_DEG, h::LOAD_FACTOR);
    println!("\nLargest load per wheel over every azimuth, loading and cable tension (body axes):");
    println!("  leg           component      load N   azimuth deg   cable N  loading");
    for (leg, name, load, azimuth, cable, condition) in &s.largest {
        println!("  {leg:<13} {name:<10}{load:>10.0} {azimuth:>13.1} {cable:>9.0}  {condition}");
    }
    if let Some((cable, azimuth, condition)) = &s.cable {
        println!(
            "\nLargest cable load with all wheels on the plane: {cable:.0} N at azimuth {azimuth:.1} deg ({condition})"
        );
    }
    for (condition, azimuths) in &s.tipping {
        println!("no equilibrium on all wheels ({condition}), azimuth deg: {azimuths}");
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
            error_line!("Error: could not write '{out}': {e}. Check the folder exists.");
            return 1;
        }
        println!("all rows written to {out}");
    }
    for a in &r.assumptions {
        eprintln!("note: {a}");
    }
    if r.rows.is_empty() {
        error_line!("Error: {no_rest}");
        return 1;
    }
    0
}
