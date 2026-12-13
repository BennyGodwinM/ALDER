//! `alder` command line. Exit codes: 0 success, 1 operational failure, 2 invalid invocation.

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
        None | Some("--help") | Some("-h") => {
            println!(
                "alder v{}\n\nUsage: alder --version | --check-update [target]",
                alder_core::VERSION
            )
        }
        Some(other) => {
            eprintln!("Error: unknown argument '{other}'. Run 'alder --help' for usage.");
            std::process::exit(2);
        }
    }
}

fn fmt(v: &alder_core::update::Version) -> String {
    let base = format!("{}.{}.{}", v.major, v.minor, v.patch);
    match &v.pre {
        Some(p) => format!("{base}-{p}"),
        None => base,
    }
}
