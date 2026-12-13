//! `alder` command line. Exit codes: 0 success, 1 operational failure, 2 invalid invocation.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") | Some("-V") => println!("alder v{}", alder_core::VERSION),
        None | Some("--help") | Some("-h") => {
            println!("alder v{}\n\nUsage: alder --version", alder_core::VERSION)
        }
        Some(other) => {
            eprintln!("Error: unknown argument '{other}'. Run 'alder --help' for usage.");
            std::process::exit(2);
        }
    }
}
