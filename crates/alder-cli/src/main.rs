//! `alder` command line. Exit codes: 0 success, 1 operational failure or invalid contract,
//! 2 invalid invocation. stdout carries parseable output; diagnostics go to stderr.

use alder_core::contract::{validate, Contract, Severity, SCHEMA_VERSION};
use alder_core::manifest::RunManifest;

const USAGE: &str =
    "Usage:\n  alder --version\n  alder new <contract.toml>   write a commented starter file\n  alder schema   print the JSON Schema of the contract\n  alder validate <contract.toml|.json> [--manifest <out.json>]";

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
        Some("schema") => println!("{}", alder_core::contract::Contract::json_schema_string()),
        Some("new") => {
            let Some(path) = args.get(1) else {
                usage_error("new needs an output path")
            };
            if std::path::Path::new(path).exists() {
                eprintln!(
                    "Error: '{path}' already exists. Choose a new path or delete the file first."
                );
                std::process::exit(1);
            }
            if let Err(e) = std::fs::write(path, alder_core::contract::TEMPLATE) {
                eprintln!("Error: cannot write '{path}': {e}. Choose a writable path.");
                std::process::exit(1);
            }
            println!("Wrote {path}. Edit it, then run: alder validate {path}");
        }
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
