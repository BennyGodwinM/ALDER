//! Every numeric flag is checked once, before a command reads it, for the command line,
//! `--analyses` files and the interfaces (see [`alder_core::input::flag`]).

use alder_core::input::flag as check_value;

/// Flags whose value is not a number; their text may well read as one (`--author Nan`).
const TEXT: &[&str] = &[
    "-o",
    "--analyses",
    "--author",
    "--avides-version",
    "--category",
    "--cert-amendment",
    "--cert-basis",
    "--csv",
    "--date",
    "--exceedance",
    "--into",
    "--json",
    "--key",
    "--manifest",
    "--nodes",
    "--out",
    "--project",
    "--results",
    "--sequence",
    "--sequence-csv",
    "--signer",
    "--solution",
    "--stores",
    "--supplement",
    "--surface",
    "--svg",
    "--title",
    "--vn",
];

/// The flags that are given once per item. Every other flag given twice would drop a value.
const REPEATABLE: [(&str, &str); 6] = [
    ("mil-deck", "--load-n"),
    ("mil-exposure", "--condition"),
    ("mil-field", "--skew-deg"),
    ("mil-ground", "--jack-point"),
    ("mil-gust", "--altitude-m"),
    ("mil-multivariate", "--pitch-deg"),
];

/// Refuse a flag of `command` that is given more than once and is not one of [`REPEATABLE`].
pub(crate) fn repeated(command: &str, args: &[String]) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for a in args {
        let flag = match a.as_str() {
            "-o" => "--out",
            f if f.starts_with("--") => f,
            _ => continue,
        };
        if seen.contains(&flag) && !REPEATABLE.contains(&(command, flag)) {
            return Err(format!("{flag} is given more than once"));
        }
        seen.push(flag);
    }
    Ok(())
}

/// Check the value after every flag in `args`. Values written as `a:b:c`, `x,y,z` or `name=value`
/// are checked number by number.
pub(crate) fn check(args: &[String]) -> Result<(), String> {
    for pair in args.windows(2) {
        let (flag, value) = (pair[0].as_str(), pair[1].as_str());
        if !flag.starts_with('-') || TEXT.contains(&flag) || value.starts_with("--") {
            continue;
        }
        match flag {
            "--aileron" | "--hoist-m" | "--orders" | "--pitch-deg" => {
                for part in value.split([':', ',']) {
                    check_value(flag, part)?;
                }
            }
            "--load-n" | "--jack-point" | "--condition" => {
                let number = value.rsplit('=').next().unwrap_or(value);
                if number.trim().parse::<f64>().is_ok() {
                    check_value(flag, number)?;
                }
            }
            _ => check_value(flag, value)?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(flag: &str, value: &str) -> Result<(), String> {
        check(&[flag.to_string(), value.to_string()])
    }

    #[test]
    fn rejects_values_that_cannot_be_physical() {
        for (flag, value) in [
            ("--n-inertia", "nan"),
            ("--n-inertia", "-1"),
            ("--vh-fraction", "1e30"),
            ("--flight-hours", "abc"),
            ("--n-pos", "inf"),
            ("--span-m", "1e30"),
            ("--azimuth-step-deg", "1e-30"),
            ("--tire-k-npm", "1e30"),
            ("--unknown-flag", "-inf"),
            ("--aileron", "0.6:0.9:nan"),
            ("--hoist-m", "8,inf,1"),
            ("--load-n", "main=nan"),
            ("--cylinders", "0"),
        ] {
            let e = run(flag, value).unwrap_err();
            assert!(e.starts_with(flag), "{e}");
        }
    }

    #[test]
    fn accepts_ordinary_values_and_text() {
        for (flag, value) in [
            ("--n-neg", "-3"),
            ("--author", "nan"),
            ("--title", "1e30"),
            ("--hoist-m", "8,0,1"),
            ("--load-n", "main=800000"),
            ("--mil-class", "VS"),
            ("--type", "cb-a"),
            ("--condition", "high-speed-cruise=600"),
            ("--hook-z-m", "-0.5"),
            ("--seed", "12345678901234567890"),
            ("--tvc-down-n", "-20000"),
        ] {
            run(flag, value).unwrap();
        }
    }
}
