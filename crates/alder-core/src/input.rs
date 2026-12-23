//! Checks on input files before they are parsed: size, encoding, and numbers that no input of
//! ALDER can mean (`nan`, `inf`, magnitudes beyond [`LIMIT`]). TOML accepts such numbers, and a
//! comparison with NaN is false, so a range check written as `x <= 0.0` lets one through.

/// Largest text input read, bytes. A full aircraft contract is well under 1 MB.
pub const MAX_BYTES: u64 = 50_000_000;

/// The text of an input file: UTF-8, with a byte-order mark removed. Bytes in another encoding are
/// an error, not replaced, so no name or unit is silently changed.
pub fn text(bytes: &[u8]) -> Result<&str, String> {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    std::str::from_utf8(bytes).map_err(|e| {
        let line = bytes[..e.valid_up_to()]
            .iter()
            .filter(|&&b| b == b'\n')
            .count()
            + 1;
        format!("the file is not UTF-8 text (first bad byte on line {line}). Save it as UTF-8.")
    })
}

/// Read a file for [`text`], refusing one larger than [`MAX_BYTES`] instead of filling memory.
pub fn read(path: impl AsRef<std::path::Path>) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(std::io::Error::other(format!(
            "the file is larger than {} MB; it is not an ALDER input",
            MAX_BYTES / 1_000_000
        )));
    }
    Ok(bytes)
}

/// Largest magnitude accepted for any input number. Far above every physical value ALDER reads
/// (stiffness in N m2 and fatigue cycles stay below it).
pub const LIMIT: f64 = 1e15;

/// Why `x` cannot be an input, if it cannot.
pub fn unusable(x: f64) -> Option<String> {
    if !x.is_finite() {
        Some(format!("{x} is not a finite number"))
    } else if x.abs() > LIMIT {
        Some(format!("{x:e} is too large to be a physical value"))
    } else {
        None
    }
}

/// Call `f(path, value)` for every float in a TOML tree, with paths like `surfaces[0].area_m2`.
pub fn walk(v: &toml::Value, path: &str, f: &mut dyn FnMut(&str, f64)) {
    match v {
        toml::Value::Float(x) => f(path, *x),
        toml::Value::Array(a) => {
            for (i, v) in a.iter().enumerate() {
                walk(v, &format!("{path}[{i}]"), f);
            }
        }
        toml::Value::Table(t) => {
            for (k, v) in t {
                let sep = if path.is_empty() { "" } else { "." };
                walk(v, &format!("{path}{sep}{k}"), f);
            }
        }
        _ => {}
    }
}

/// Check every number of a TOML input file. The error names the first bad field and the fix.
/// Text that does not parse is left to the reader that follows, which explains it better.
pub fn check_toml(text: &str) -> Result<(), String> {
    let Ok(table) = text.parse::<toml::Table>() else {
        return Ok(());
    };
    let mut bad = None;
    walk(&toml::Value::Table(table), "", &mut |path, x| {
        if bad.is_none() {
            bad = unusable(x).map(|why| format!("{path}: {why}. Give a finite number."));
        }
    });
    bad.map_or(Ok(()), Err)
}

#[derive(Clone, Copy)]
enum Rule {
    /// Above zero, at most this.
    Pos(f64),
    /// Zero or more, at most this.
    Zero(f64),
    /// Within these limits.
    In(f64, f64),
    /// A whole number within these limits.
    Count(u64, u64),
}
use Rule::{Count, In, Pos, Zero};

const KG: f64 = 2e6;
/// Wheel and strut stiffness above this has no meaning and makes the time step useless.
const STIFFNESS: f64 = 1e9;

fn rule(flag: &str) -> Option<Rule> {
    Some(match flag {
        "--mil-basic-kg"
        | "--landing-kg"
        | "--primary-mission-kg"
        | "--mass-kg"
        | "--gear-mass-kg" => Pos(KG),
        "--n-pos" => In(0.0, 100.0),
        "--n-neg" | "--n-vd-neg" => In(-100.0, 100.0),
        "--ude-vc" | "--ude-vd" => Zero(1000.0),
        "--n-ground" | "--n-inertia" | "--n-labs" | "--seat-g" | "--lift-ratio" => Pos(100.0),
        "--max-speed-ms" | "--takeoff-speed-ms" | "--limit-speed-ms" | "--speed-ms" | "--vs-ms"
        | "--vad-ms" | "--vl" | "--vflutter" => Pos(1500.0),
        "--speed-step-ms" => In(0.1, 1500.0),
        "--vpa-kn" => Pos(1000.0),
        "--vv-fps" => Pos(100.0),
        "--sigma-fps" => Zero(100.0),
        "--tire-k-npm" | "--strut-k-npm" => Pos(STIFFNESS),
        "--strut-c-nspm" => Zero(STIFFNESS),
        "--stroke-time-s" | "--ramp-s" => Pos(1000.0),
        "--skew-deg" => In(-90.0, 90.0),
        "--hook-n" | "--thrust-n" | "--thrust-cold-n" | "--tow-n" | "--brake-torque-nm"
        | "--drive-torque-nm" | "--barricade-drag-n" | "--bumper-landing-n" | "--vertical-n"
        | "--rated-load-n" => Zero(1e9),
        // signed: the sign gives the direction
        "--steering-torque-nm"
        | "--drag-n"
        | "--side-n"
        | "--tvc-n"
        | "--tvc-down-n"
        | "--dsf-n" => In(-1e9, 1e9),
        "--holdback-deg" => In(0.0, 89.0),
        "--sweep-deg" => In(-80.0, 80.0),
        "--hook-radius-m" | "--length-m" | "--width-m" | "--span-m" | "--mac-m" | "--stroke-m"
        | "--cg-radius-m" | "--rolling-radius-m" | "--stop-arm-m" => Pos(200.0),
        "--inboard-m" | "--dual-spacing-m" => Zero(200.0),
        "--strut-pa" | "--tire-pa" | "--rated-tire-pa" => Pos(1e9),
        "--relief-pa" | "--valve-tol-pa" | "--aeroacoustic-pa" => Zero(1e9),
        "--oil" => Pos(1000.0),
        "--flight-hours" => Zero(1e7),
        "--life-hours" | "--vibro-hours" | "--service-life" | "--analysis-life" | "--test-life" => {
            Pos(1e7)
        }
        "--vh-fraction" => In(0.0, 1.0),
        "--efficiency" | "--stop-efficiency" => In(0.0, 1.0),
        "--landings" | "--taxi-runs" | "--catapults" | "--arrestments" | "--touch-and-go"
        | "--gag-cycles" | "--jbd" => Zero(1e8),
        "--mode-hz" => Pos(10_000.0),
        "--mcrit" => In(0.0, 1.5),
        "--altitude-m" => In(-500.0, 30_000.0),
        "--htail-slope" | "--vtail-slope" | "--extended-slope" | "--cl-alpha-pa" => Pos(20.0),
        "--downwash" => In(0.0, 0.99),
        "--cl-max" | "--cl-max-pa" => Pos(10.0),
        "--dlc-dcl" | "--dlc-dcl-down" => In(-10.0, 10.0),
        "--tab-area-m2" | "--cda-m2" => Zero(5000.0),
        "--inertia-kgm2" | "--pivot-inertia-kgm2" | "--wheel-inertia-kgm2" => Pos(1e9),
        "--azimuth-step-deg" => In(0.1, 360.0),
        "--fig1-a-m" | "--fig1-b-m" => In(-200.0, 200.0),
        "--fig1-c-m" => Pos(200.0),
        "--stress-per-g-mpa" | "--stress-per-g-ksi" => Pos(1e5),
        "--cylinders" => Count(1, 100),
        "--segments" => Count(1, 1000),
        "--first-node-id" | "--first-set-id" => Count(1, 90_000_000),
        "--straps-per-side" => Count(1, 1000),
        "--wheels" => Count(1, 64),
        "--seed" => Count(0, u64::MAX),
        "--max-lifetimes" => Count(1, 1_000_000),
        _ => return None,
    })
}

/// Check the value of one numeric command flag. `f64::from_str` accepts `nan`, `inf` and `1e30`,
/// and a range check written as `v <= 0.0` lets NaN through.
pub fn flag(flag: &str, value: &str) -> Result<(), String> {
    let known = rule(flag);
    let Ok(x) = value.trim().parse::<f64>() else {
        // words are for the command to judge, unless the flag is known to take a number
        return if known.is_some() && !value.starts_with("--") {
            Err(format!("{flag} needs a number, got '{value}'"))
        } else {
            Ok(())
        };
    };
    // a whole number such as a random seed may be large, and is checked as text below
    if !matches!(known, Some(Count(..))) {
        if let Some(why) = unusable(x) {
            return Err(format!("{flag}: {why}. Give a finite number."));
        }
    }
    let Some(rule) = known else {
        return Ok(());
    };
    let (ok, need) = match rule {
        Pos(hi) => (x > 0.0 && x <= hi, format!("above 0 and at most {hi}")),
        Zero(hi) => (x >= 0.0 && x <= hi, format!("from 0 to {hi}")),
        In(lo, hi) => (x >= lo && x <= hi, format!("from {lo} to {hi}")),
        Count(lo, hi) => (
            value
                .trim()
                .parse::<u64>()
                .is_ok_and(|n| n >= lo && n <= hi),
            format!("a whole number from {lo} to {hi}"),
        ),
    };
    if ok {
        Ok(())
    } else {
        Err(format!("{flag} must be {need}, got {value}"))
    }
}
