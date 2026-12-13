//! `alder` command line. Exit codes: 0 success, 1 operational failure or invalid contract,
//! 2 invalid invocation. stdout carries parseable output; diagnostics go to stderr.

use alder_core::contract::{validate, Contract, Severity, SCHEMA_VERSION};
use alder_core::manifest::RunManifest;

const USAGE: &str =
    "Usage:\n  alder --version\n  alder validate <contract.toml|.json> [--manifest <out.json>]\n  alder vn <contract.toml|.json> [--svg <dir>] [--json <out.json>]";

fn usage_error(msg: &str) -> ! {
    eprintln!("Error: {msg}\n{USAGE}");
    std::process::exit(2);
}

fn validate_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("validate needs a contract file")
    };
    let manifest_out = match args.get(1).map(String::as_str) {
        Some("--manifest") => Some(
            args.get(2)
                .unwrap_or_else(|| usage_error("--manifest needs a path")),
        ),
        Some(other) => usage_error(&format!("unknown argument '{other}'")),
        None => None,
    };
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Error: cannot read '{path}': {e}. Check the path and permissions.");
            return 1;
        }
    };
    let text = String::from_utf8_lossy(&bytes);
    let parsed = if path.ends_with(".json") {
        Contract::from_json_str(&text)
    } else {
        Contract::from_toml_str(&text)
    };
    let contract = match parsed {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}. Fix the file and run 'alder validate' again.");
            return 1;
        }
    };
    let issues = validate(&contract);
    let errors = issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .count();
    for i in &issues {
        let tag = if i.severity == Severity::Error {
            "error"
        } else {
            "warning"
        };
        println!("{tag}: {}: {} -> {}", i.path, i.message, i.action);
    }
    println!("{} error(s), {} warning(s)", errors, issues.len() - errors);
    if errors == 0 {
        if let Some(out) = manifest_out {
            let m = RunManifest::new(&bytes, SCHEMA_VERSION);
            if let Err(e) = std::fs::write(out, m.to_json_string()) {
                eprintln!("Error: cannot write '{out}': {e}. Choose a writable path.");
                return 1;
            }
        }
        0
    } else {
        1
    }
}

fn load_contract(path: &str) -> Result<Contract, String> {
    let bytes = std::fs::read(path)
        .map_err(|e| format!("cannot read '{path}': {e}. Check the path and permissions."))?;
    let text = String::from_utf8_lossy(&bytes);
    let parsed = if path.ends_with(".json") {
        Contract::from_json_str(&text)
    } else {
        Contract::from_toml_str(&text)
    };
    parsed.map_err(|e| format!("{e}. Fix the file and run 'alder validate' again."))
}

fn print_issues(issues: &[alder_core::contract::Issue]) -> usize {
    let mut errors = 0;
    for i in issues {
        let tag = if i.severity == Severity::Error {
            errors += 1;
            "error"
        } else {
            "warning"
        };
        println!("{tag}: {}: {} -> {}", i.path, i.message, i.action);
    }
    errors
}

fn vn_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("vn needs a contract file")
    };
    let mut svg_dir = None;
    let mut json_out = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--svg" => {
                svg_dir = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--svg needs a directory"))
                        .clone(),
                )
            }
            "--json" => {
                json_out = Some(
                    args.get(i + 1)
                        .unwrap_or_else(|| usage_error("--json needs a path"))
                        .clone(),
                )
            }
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
    }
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
    let result = match alder_core::vn::compute(&contract) {
        Ok(r) => r,
        Err(issues) => {
            print_issues(&issues);
            return 1;
        }
    };
    let errors = print_issues(&result.issues);
    println!(
        "V-n per {} ({}): n+ = {:.3} (23.337(a)), n- = {:.3} (23.337(b)), n at VD negative side = {:.1} (23.333(b)(3))",
        result.clause_set, contract.aircraft.name, result.n_pos, result.n_neg, result.n_at_vd_neg
    );
    println!(
        "Minimum VC {:.1} m/s (23.335(a)), minimum VD {:.1} m/s (23.335(b))",
        result.vc_min_eas_ms, result.vd_min_eas_ms
    );
    for d in &result.diagrams {
        println!(
            "\n[{}] {:.0} kg, Vs1 {:.1} m/s",
            d.condition, d.mass_kg, d.vs1_eas_ms
        );
        println!("  label  V_EAS m/s       n  governs  clause");
        for p in &d.points {
            println!(
                "  {:<5} {:>8.1} {:>7.3}  {:<7}  {}",
                p.label,
                p.v_eas_ms,
                p.n,
                if p.governs { "yes" } else { "no" },
                p.clause
            );
        }
    }
    if let Some(dir) = svg_dir {
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("Error: cannot create '{dir}': {e}. Choose a writable directory.");
            return 1;
        }
        for (k, d) in result.diagrams.iter().enumerate() {
            let file = format!("{dir}/vn-{}-{}.svg", k + 1, d.condition.replace(' ', "-"));
            let svg =
                alder_core::plot::vn_svg(d, &format!("V-n diagram: {}", contract.aircraft.name));
            if let Err(e) = std::fs::write(&file, svg) {
                eprintln!("Error: cannot write '{file}': {e}.");
                return 1;
            }
            println!("wrote {file}");
        }
    }
    if let Some(out) = json_out {
        if let Err(e) = std::fs::write(&out, alder_core::vn::to_json(&result)) {
            eprintln!("Error: cannot write '{out}': {e}. Choose a writable path.");
            return 1;
        }
        println!("wrote {out}");
    }
    i32::from(errors > 0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") | Some("-V") => println!("alder v{}", alder_core::VERSION),
        Some("--check-update") => {
            // Reads the GitHub latest-release JSON from stdin; the network fetch belongs to the shell.
            // Usage: curl -s <LATEST_RELEASE_URL> | alder --check-update <target>
            let target = args
                .get(1)
                .map(String::as_str)
                .unwrap_or(env!("ALDER_TARGET"));
            let mut body = String::new();
            if std::io::Read::read_to_string(&mut std::io::stdin(), &mut body).is_err() {
                eprintln!("Error: could not read release JSON from stdin.");
                std::process::exit(1);
            }
            match alder_core::update::check(alder_core::VERSION, &body, target) {
                Ok(Some(u)) => println!(
                    "Update available: v{}\n{}\n{}",
                    fmt(&u.version),
                    u.page_url,
                    u.notes
                ),
                Ok(None) => println!("alder v{} is up to date", alder_core::VERSION),
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                }
            }
        }
        None | Some("--help") | Some("-h") => println!("alder v{}\n\n{USAGE}", alder_core::VERSION),
        Some("vn") => std::process::exit(vn_cmd(&args[1..])),
        Some("validate") => std::process::exit(validate_cmd(&args[1..])),
        Some(other) => usage_error(&format!("unknown argument '{other}'")),
    }
}

fn fmt(v: &alder_core::update::Version) -> String {
    let base = format!("{}.{}.{}", v.major, v.minor, v.patch);
    match &v.pre {
        Some(p) => format!("{base}-{p}"),
        None => base,
    }
}
