//! `alder mil-test`: MIL-A-8867C(AS) with Amendment 1, ground tests.

use crate::usage_error;
use alder_core::milspec_test as m;

pub fn run(args: &[String]) -> i32 {
    let (mut path, mut json, mut csv) = (None, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut out = |slot: &mut Option<String>| {
            *slot = Some(
                it.next()
                    .unwrap_or_else(|| usage_error(&format!("{a} needs an output path")))
                    .clone(),
            );
        };
        match a.as_str() {
            "--json" => out(&mut json),
            "--csv" => out(&mut csv),
            x if !x.starts_with("--") && path.is_none() => path = Some(x),
            _ => usage_error(&format!("unknown argument '{a}'")),
        }
    }
    let Some(path) = path else {
        usage_error("mil-test needs a test programme file (TOML)")
    };
    let report = std::fs::read_to_string(path)
        .map_err(|e| format!("could not read '{path}': {e}. Check the path."))
        .and_then(|t| m::parse(&t))
        .and_then(|i| m::compute(&i));
    let r = match report {
        Ok(r) => r,
        Err(e) => {
            crate::collect::message(&e);
            error_line!("Error: {e}");
            return 1;
        }
    };
    if crate::collect::active() {
        // a failed check is still a result
        crate::collect::push(alder_report::analyses::mil_test(&r));
        return 0;
    }
    print(&r);
    let text = serde_json::to_string_pretty(&r).map_err(|e| e.to_string());
    for (out, data) in [(json, text), (csv, Ok(r.matrix_csv()))] {
        let Some(out) = out else { continue };
        if let Err(e) = data.and_then(|d| std::fs::write(&out, d).map_err(|e| e.to_string())) {
            error_line!("Error: could not write '{out}': {e}. Check the folder exists.");
            return 1;
        }
    }
    i32::from(r.failed())
}

fn print(r: &m::Report) {
    println!(
        "{} ground tests, Navy version: {}",
        r.specification, r.program
    );
    println!("Test articles (3.3): {}", r.test_articles.join(", "));
    println!(
        "\n3.4.1 static test matrix, Tables I to IX (percent of limit load; a failing test must reach at least this, ultimate = {} x limit)",
        r.ultimate_factor
    );
    println!("  test     phase  magnitude        % limit  component / condition");
    for x in &r.matrix {
        println!(
            "  {:<8} {:>5}  {:<15}{:>9.0}  {}: {}{}",
            x.test,
            x.phase,
            x.magnitude.words(),
            x.pct_limit,
            x.component,
            x.condition,
            if x.special.is_empty() {
                String::new()
            } else {
                format!(" [{}]", x.special)
            }
        );
    }
    if !r.omitted.is_empty() {
        println!("\n  not applicable (feature not declared):");
        for o in &r.omitted {
            println!("    {o}");
        }
    }
    if !r.schedules.is_empty() {
        println!("\n3.3.4.4 load steps (up to 20 % of limit to limit load, 10 % to ultimate; 115 % and 150 % are check points; no increment is printed beyond ultimate)");
        for s in &r.schedules {
            println!(
                "  {} {}: limit (or max design) load {} {}, test load {:.1} {}",
                s.test, s.label, s.limit_load, s.unit, s.test_load, s.unit
            );
            let steps: Vec<String> = s
                .steps
                .iter()
                .map(|p| format!("{:.0}%={:.1}", p.pct_limit, p.load))
                .collect();
            println!("    {}", steps.join("  "));
        }
    }
    if !r.levels.is_empty() {
        println!("\nProof, pressure and other test levels");
        for l in &r.levels {
            println!(
                "  {:<19} {:<52}{:>12.3} {:<8} {}",
                l.clause, l.item, l.value, l.unit, l.basis
            );
        }
    }
    if let Some(d) = &r.drop {
        println!(
            "\n3.5 Table X drop tests: {} kg, maximum design sinking speed {:.2} ft/s ({})",
            d.weight_kg, d.design_sink_fps, d.sink_source
        );
        println!("  test  condition               weight distribution        attitude                                 sinking speed");
        for x in &d.rows {
            println!(
                "  {:<5} {:<23} {:<26} {:<40} {}",
                x.test, x.condition, x.weight, x.attitude, x.sink
            );
        }
        for x in &d.repeats {
            println!("  {x}");
        }
        let steps: Vec<String> = d.sink_steps_fps.iter().map(|v| format!("{v:.2}")).collect();
        println!(
            "  3.3.4.7 sinking speeds from 80 % of maximum design, steps not above 0.5 ft/s: {}",
            steps.join(" ")
        );
        for (v, main, nose) in &d.wheel_rpm {
            let f = |x: &Option<f64>| x.map_or_else(|| "-".into(), |x| format!("{x:.0}"));
            println!(
                "  3.5 touchdown {v} kn: pre-rotation main {} rpm, nose {} rpm (static rolling radius)",
                f(main),
                f(nose)
            );
        }
    }
    if let Some(p) = &r.landing {
        println!(
            "\n{} repeated landings, scatter factor {}: {} drops, {} fixture landings, {} gear retraction cycles (after each 100 drops)",
            p.clause, p.scatter_factor, p.drops, p.fixture, p.retraction_cycles
        );
        println!("  Table XI split: tail low 0 deg / tail low 3 deg / mean 0 deg / mean 3 deg");
        println!("  sink ft/s  per life  required  drops  from 3.5  fixture   drops by attitude     fixture by attitude");
        let f = |a: &[u64; 4]| format!("{}/{}/{}/{}", a[0], a[1], a[2], a[3]);
        for x in &p.rows {
            println!(
                "  {:>9.2}{:>10.1}{:>10}{:>7}{:>10}{:>9}   {:<21} {}",
                x.sink_fps,
                x.per_life,
                x.required,
                x.drops,
                x.credited,
                x.fixture,
                f(&x.drop_attitudes),
                f(&x.fixture_attitudes)
            );
        }
    }
    if let Some(t) = &r.fatigue {
        println!("\n3.7.1 fatigue test (scatter factor 2 to demonstrate, then to major non-repairable failure or 4)");
        for (name, hours, n) in [
            (
                "demonstrate",
                t.hours_demonstrate,
                t.inspections_demonstrate,
            ),
            ("terminate", t.hours_terminate, t.inspections_terminate),
        ] {
            println!(
                "  {name}: {hours:.0} test hours, {} general inspections, {} major inspections",
                n.0, n.1
            );
        }
        for g in &t.gear_sequence {
            println!("  {g}");
        }
        if let Some(c) = t.rig_capacity_n {
            println!("  3.7.1.1 rig capability for maximum wing deflection: at least {c:.0} N (150 % of limit)");
        }
    }
    if !r.releases.is_empty() {
        println!("\n3.3.1 tests to the required loads and sinking speeds complete 30 days before release");
        for x in &r.releases {
            println!(
                "  {:<40} release {}  complete by {}",
                x.name, x.release, x.tests_complete_by
            );
        }
    }
    if !r.checks.is_empty() {
        println!("\nChecks of your results");
        for c in &r.checks {
            let v = match c.verdict {
                m::Verdict::Pass => "PASS",
                m::Verdict::Fail => "FAIL",
                m::Verdict::Incomplete => "INCOMPLETE",
            };
            println!("  {v:<11}{:<19} {}: {}", c.clause, c.item, c.detail);
        }
    }
    println!();
    for a in &r.assumptions {
        println!("Assumption: {a}");
    }
    println!("\nNot computed:");
    for n in &r.not_computed {
        println!("  {n}");
    }
}
