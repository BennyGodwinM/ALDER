//! `alder` command line. Exit codes: 0 success, 1 operational failure or invalid contract,
//! 2 invalid invocation. stdout carries parseable output; diagnostics go to stderr.

use alder_core::contract::{validate, Contract, Severity, SCHEMA_VERSION};
use alder_core::manifest::RunManifest;

const USAGE: &str = "Usage:\n  alder --version\n  alder validate <contract.toml|.json> [--manifest <out.json>]\n  alder report <contract.toml|.json> --out <dir> [--results <results.json>] [--format md,html,pdf,xlsx,csv,json|all]\n               [--author <text>] [--date <text>] [--title <text>]";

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

fn report_cmd(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        usage_error("report needs a contract file")
    };
    let (mut out, mut results, mut formats) = (None, None, String::from("all"));
    let mut opts = alder_report::Options::default();
    let mut i = 1;
    while i < args.len() {
        let val = |i: usize| -> &String {
            args.get(i + 1)
                .unwrap_or_else(|| usage_error(&format!("{} needs a value", args[i])))
        };
        match args[i].as_str() {
            "--out" => out = Some(val(i).clone()),
            "--results" => results = Some(val(i).clone()),
            "--format" => formats = val(i).clone(),
            "--author" => opts.author = Some(val(i).clone()),
            "--date" => opts.date = Some(val(i).clone()),
            "--title" => opts.title = Some(val(i).clone()),
            other => usage_error(&format!("unknown argument '{other}'")),
        }
        i += 2;
    }
    let Some(out) = out else {
        usage_error("report needs --out <dir>")
    };
    let fmts: Vec<alder_report::Format> = if formats == "all" {
        alder_report::Format::ALL.to_vec()
    } else {
        formats
            .split(',')
            .map(|f| {
                alder_report::Format::parse(f)
                    .unwrap_or_else(|| usage_error(&format!("unknown format '{f}'")))
            })
            .collect()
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
            eprintln!("Error: {e}. Fix the file and run 'alder report' again.");
            return 1;
        }
    };
    let loads = match results {
        None => None,
        Some(rp) => match std::fs::read_to_string(&rp)
            .map_err(|e| format!("cannot read '{rp}': {e}"))
            .and_then(|s| {
                serde_json::from_str::<alder_report::LoadsResults>(&s)
                    .map_err(|e| format!("'{rp}' is not a valid results file: {e}"))
            }) {
            Ok(r) => Some(r),
            Err(e) => {
                eprintln!("Error: {e}.");
                return 1;
            }
        },
    };
    let manifest = RunManifest::new(&bytes, SCHEMA_VERSION);
    let report = alder_report::build(
        &alder_report::Input {
            contract: &contract,
            manifest: &manifest,
            results: loads.as_ref(),
        },
        &opts,
    );
    match alder_report::write_all(&report, std::path::Path::new(&out), &fmts) {
        Ok(files) => {
            for f in files {
                println!("{}", f.display());
            }
            0
        }
        Err(e) => {
            eprintln!("Error: {e}. Choose a writable output folder.");
            1
        }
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
        Some("validate") => std::process::exit(validate_cmd(&args[1..])),
        Some("report") => std::process::exit(report_cmd(&args[1..])),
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
