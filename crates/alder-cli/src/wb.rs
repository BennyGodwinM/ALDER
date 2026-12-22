//! `alder wb` (detailed weight and balance) and `alder import mass`.

use crate::{load_contract, print_issues, usage_error};
use alder_core::contract::validate;
use alder_core::massprops;
use std::path::Path;

fn write(path: &Path, text: &str) -> bool {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        if let Err(e) = std::fs::create_dir_all(dir) {
            error_line!(
                "Error: cannot create '{}': {e}. Choose a writable folder.",
                dir.display()
            );
            return false;
        }
    }
    match std::fs::write(path, text) {
        Ok(()) => {
            println!("wrote {}", path.display());
            true
        }
        Err(e) => {
            error_line!(
                "Error: cannot write '{}': {e}. Choose a writable path.",
                path.display()
            );
            false
        }
    }
}

pub fn run(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("wb needs a contract file")
    };
    let (mut json, mut csv, mut svg) = (None, None, None);
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        let value = |v: Option<&String>| {
            v.cloned()
                .unwrap_or_else(|| usage_error(&format!("{a} needs a path")))
        };
        match a.as_str() {
            "--json" => json = Some(value(it.next())),
            "--csv" => csv = Some(value(it.next())),
            "--svg" => svg = Some(value(it.next())),
            other => usage_error(&format!("unknown argument '{other}'")),
        }
    }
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
    let w = match massprops::compute(&contract) {
        Ok(w) => w,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    print_issues(&w.issues);

    println!("\nLoading conditions (inertia about the CG, kg m2)");
    if let Some((le, mac)) = w.mac {
        println!("Wing MAC {mac:.3} m, leading edge at x = {le:.3} m");
    }
    let wide = w
        .rows
        .iter()
        .map(|r| r.name.len())
        .max()
        .unwrap_or(9)
        .max(9);
    println!(
        "  {:<wide$} {:<14} {:>9} {:>8} {:>7} {:>9} {:>9} {:>9} {:>8}  envelope",
        "condition", "source", "mass kg", "x cg m", "%MAC", "Ixx", "Iyy", "Izz", "Ixz"
    );
    for r in &w.rows {
        let envelope = match r.burn_status {
            Some(s) if s != r.status => {
                format!("{}; fuel burn goes {}", r.status.label(), s.label())
            }
            _ => r.status.label().to_string(),
        };
        println!(
            "  {:<wide$} {:<14} {:>9.1} {:>8.3} {:>7} {:>9.0} {:>9.0} {:>9.0} {:>8.0}  {envelope}",
            r.name,
            r.source.label(),
            r.mass_kg,
            r.cg_m[0],
            r.pct_mac
                .map(|p| format!("{p:.1}"))
                .unwrap_or_else(|| "-".into()),
            r.inertia_kgm2[0],
            r.inertia_kgm2[1],
            r.inertia_kgm2[2],
            r.inertia_kgm2[3],
        );
    }
    println!("\nCritical mass cases");
    for k in &w.critical {
        println!(
            "  {:<28} {:>12.*} {:<6} {}",
            k.what,
            if k.unit == "m" { 3 } else { 0 },
            k.value,
            k.unit,
            k.condition
        );
    }
    if !w.unreached.is_empty() {
        println!("\nEnvelope limits the items cannot reach");
        for (name, limit, got) in &w.unreached {
            println!("  {name:<wide$} limit x {limit:.3} m, nearest loading x {got:.3} m");
        }
    }
    for a in &w.assumptions {
        println!("\nAssumption: {a}");
    }
    let mut ok = true;
    if let Some(p) = json {
        ok &= write(Path::new(&p), &massprops::to_json(&w));
    }
    if let Some(d) = csv {
        for (name, text) in massprops::to_csv(&w) {
            ok &= write(&Path::new(&d).join(name), &text);
        }
    }
    if let Some(d) = svg {
        ok &= write(
            &Path::new(&d).join("wb_envelope.svg"),
            &massprops::envelope_svg(&w),
        );
    }
    i32::from(!ok)
}

pub fn import_mass(args: &[String]) -> i32 {
    let (mut file, mut into, mut out, mut append) = (None, None, None, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--into" => into = it.next().cloned(),
            "-o" | "--out" => out = it.next().cloned(),
            "--append" => append = true,
            x if x.starts_with('-') => usage_error(&format!("unknown argument '{x}'")),
            _ => file = Some(a.clone()),
        }
    }
    let (Some(file), Some(into), Some(out)) = (file, into, out) else {
        usage_error("import mass needs <items.csv> --into <contract.toml> -o <out.toml>")
    };
    let run = || -> Result<(), String> {
        let text = std::fs::read_to_string(&file)
            .map_err(|e| format!("cannot read '{file}': {e}. Check the path and permissions."))?;
        let items = alder_core::import::mass::parse(&text).map_err(|e| format!("'{file}': {e}"))?;
        let mut c = load_contract(&into)?;
        let n = items.len();
        if !append {
            c.mass.items.clear();
        }
        c.mass.items.extend(items);
        std::fs::write(&out, c.to_toml_string())
            .map_err(|e| format!("cannot write '{out}': {e}. Choose a writable path."))?;
        let total: f64 = c.mass.items.iter().map(|i| i.mass_kg).sum();
        println!(
            "wrote {out}: {n} items read, {} in the contract, {total:.1} kg. Run `alder validate {out}`.",
            c.mass.items.len()
        );
        Ok(())
    };
    match run() {
        Ok(()) => 0,
        Err(e) => {
            error_line!("Error: {e}");
            1
        }
    }
}
