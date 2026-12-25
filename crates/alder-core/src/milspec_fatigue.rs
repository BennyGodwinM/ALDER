//! MIL-A-8866C(AS) fatigue usage spectra (Navy version): the repeated-load counts of 3.7 and the exceedance-to-spectrum step of 3.5.
//!
//! Everything below was read from the page images (printed pp. 2 to 8).
//!
//! * Table I, distribution of sinking speeds per 1000 landings. Column 1 (carrier, FCLP and non-flared field landings)
//!   gives a frequency for `Vv`, and for each of `Vv +- k sigma`, k = 0.31, 0.62, ... 3.10; each `+-` row's frequency applies
//!   to EACH side (122 + 2 x 439 = 1000). Column 2 (flared field landings) gives frequencies at 10 to 1 ft/s (they sum to 1000).
//!   The rows marked with an asterisk (122, 116 and, in column 2, the 4 ft/s row) carry drift-landing loads (note 2: side load
//!   0.4 of the maximum vertical on the main gear, 0.2 on the nose gear, with the maximum vertical load). `sigma` is the one of
//!   MIL-A-8863, given by `milspec_landing`, or your own.
//! * Table II, vertical load factor from runway roughness: applications per 1000 runway landings at `1 +- 0.05` to `1 +- 0.75`.
//!   The table does not say whether the count is per sign, so ALDER reports it as the number of cycles of that amplitude.
//! * 3.7.3 per taxi run: 2 hard braking (0.8 friction), 5 medium braking (half), 5 turns at 0.4 W side load (alternately in
//!   and out), 1 pivot at half limit torque per three runs. 3.7.1 per catapult take-off: two buffing cycles (0 to 80 % of the
//!   release load), the tensioning load and the release load (spotting eccentricity HALF that of MIL-L-22589), half the take-offs
//!   off-centre right and half left, and 10 % at
//!   the upper 90-90 tow force of MIL-STD-2066. 3.7.2.2 arrestments: the horizontal hook force is the limit load for 90 % and
//!   the upper 90-90 force for 10 %,
//!   side force 0.6 W for 90 % and 1.0 W for 10 %. 3.7.4.1 sudden extension cycles = touch-and-go landings + catapult take-offs.
//!   3.7.4.2 gear extension/retraction cycles = ground-air-ground cycles. 3.8 pressurization: 20,000 cycles for land-based
//!   large transports, cargo, AEW and similar, otherwise twice the number of landings.
//! * 3.3.2: the spectra must run 4 service lives by analysis and 2 by test.
//!
//! 3.5 leaves the maneuver exceedances to the contracting activity: you give an exceedance table (load factor, exceedances per
//! 1000 flight hours) and `exceedance_to_bands` turns it into occurrences per band (differences of the exceedance counts) with each
//! band loaded at its UPPER edge (conservative), and `flight_sequence` deals those occurrences at random into flights
//! (3.3.1: "ordering ... random, consistent with flight-by-flight operation") with a seed you choose. The band rule and the
//! random dealing are ALDER choices, and the result is a usage spectrum, not a fatigue life. 3.6 asks for at least 4 % of life at
//! `V_H` at sea level: `gust_check` compares your fraction.

use crate::milspec_landing::{sink_speed, LandingType};

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub clause: String,
    pub event: String,
    pub level: String,
    pub cycles: f64,
    pub note: String,
}

#[derive(Clone, Debug, Default)]
pub struct Usage {
    /// Landings per service life (all kinds).
    pub landings: f64,
    pub flared: bool,
    /// Mean and sigma of the sinking speed (ft/s) for the non-flared column.
    pub vv_fps: Option<f64>,
    pub sigma_fps: Option<f64>,
    pub taxi_runs: f64,
    pub catapults: f64,
    pub arrestments: f64,
    pub touch_and_go: f64,
    pub ground_air_ground: f64,
    pub large_transport: bool,
}

const CARRIER_Z: [f64; 11] = [
    0.0, 0.31, 0.62, 0.93, 1.24, 1.55, 1.86, 2.17, 2.48, 2.79, 3.10,
];
const CARRIER_F: [f64; 11] = [
    122.0, 116.0, 101.0, 80.0, 58.0, 38.0, 23.0, 13.0, 5.0, 3.0, 2.0,
];
const FLARED_FPS: [f64; 10] = [10.0, 9.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0];
const FLARED_F: [f64; 10] = [0.5, 1.5, 7.0, 22.0, 66.0, 153.0, 252.0, 271.0, 170.0, 57.0];
const TABLE2: [(f64, f64); 8] = [
    (0.05, 300_000.0),
    (0.15, 165_000.0),
    (0.25, 27_000.0),
    (0.35, 2_000.0),
    (0.45, 90.0),
    (0.55, 4.0),
    (0.65, 0.15),
    (0.75, 0.005),
];

/// Said when the landing type is flared.
pub const FLARED_TYPE_NOTE: &str = "landing type flared: the Table I column for flared field landings is used (10 to 1 ft/s); Vv, sigma and V_PA do not enter.";

fn row(clause: &str, event: &str, level: String, cycles: f64, note: &str) -> Row {
    Row {
        clause: clause.into(),
        event: event.into(),
        level,
        cycles,
        note: note.into(),
    }
}

/// The Table I sinking speeds as `(ft/s, landings per 1000)`, fastest first. `vv_fps` and `sigma_fps` are used by the
/// non-flared column only. A negative `Vv - k sigma` is counted as zero sink, as in [`ground_spectrum`].
pub fn sinking_speed_levels(flared: bool, vv_fps: f64, sigma_fps: f64) -> Vec<(f64, f64)> {
    if flared {
        return FLARED_FPS.iter().copied().zip(FLARED_F).collect();
    }
    let mut levels: Vec<(f64, f64)> = CARRIER_Z
        .iter()
        .zip(CARRIER_F)
        .flat_map(|(k, f)| {
            let signs: &[f64] = if *k == 0.0 { &[0.0] } else { &[1.0, -1.0] };
            signs
                .iter()
                .map(move |s| ((vv_fps + s * k * sigma_fps).max(0.0), f))
        })
        .collect();
    levels.sort_by(|a, b| b.0.total_cmp(&a.0));
    levels
}

/// The 3.7 and 3.8 ground and pressurization repeated-load counts per service life.
pub fn ground_spectrum(u: &Usage) -> Result<(Vec<Row>, Vec<String>), String> {
    let mut rows = vec![];
    let mut notes = vec![];
    if u.landings < 0.0 || u.taxi_runs < 0.0 || u.catapults < 0.0 || u.arrestments < 0.0 {
        return Err(
            "counts cannot be negative. Enter the number of events per service life.".into(),
        );
    }
    let per = u.landings / 1000.0;
    if u.landings > 0.0 {
        if u.flared {
            for (v, f) in FLARED_FPS.iter().zip(FLARED_F) {
                let drift = if *v == 4.0 {
                    " (drift landing: side 0.4 main / 0.2 nose of max vertical)"
                } else {
                    ""
                };
                rows.push(row(
                    "3.7.2.1 Table I",
                    "landing, flared field",
                    format!("{v} ft/s"),
                    f * per,
                    drift.trim(),
                ));
            }
        } else {
            let (vv, sg) = match (u.vv_fps, u.sigma_fps) {
                (Some(v), Some(s)) if v > 0.0 && s > 0.0 => (v, s),
                _ => return Err("non-flared landings need the mean sinking speed and sigma (ft/s). Give --vv-fps and --sigma-fps, or --type and --vpa-kn for the MIL-A-8863C values.".into()),
            };
            for (k, f) in CARRIER_Z.iter().zip(CARRIER_F) {
                let drift = if *k <= 0.31 { "drift landing" } else { "" };
                if *k == 0.0 {
                    rows.push(row(
                        "3.7.2.1 Table I",
                        "landing, non-flared",
                        format!("{vv:.2} ft/s (Vv)"),
                        f * per,
                        drift,
                    ));
                } else {
                    for sign in [1.0, -1.0] {
                        let v = vv + sign * k * sg;
                        let mut note = drift.to_string();
                        if v < 0.0 {
                            if !note.is_empty() {
                                note.push_str("; ");
                            }
                            note.push_str("negative sinking speed: a gentle (rising) touchdown, ALDER counts it as zero sink");
                        }
                        rows.push(row(
                            "3.7.2.1 Table I",
                            "landing, non-flared",
                            format!(
                                "{:.2} ft/s (Vv {} {k} sigma)",
                                v.max(0.0),
                                if sign > 0.0 { "+" } else { "-" }
                            ),
                            f * per,
                            &note,
                        ));
                    }
                }
            }
        }
        notes.push("Table I frequencies of the +- rows apply to each side, so the rows sum to 1000 landings.".into());
        for (a, n) in TABLE2 {
            rows.push(row(
                "3.7.3 Table II",
                "runway roughness vertical response",
                format!("nz = 1 +- {a}"),
                n * per,
                "cycles of that amplitude",
            ));
        }
        notes.push("Table II does not say if each count is per sign; ALDER reports it as the number of cycles at that amplitude.".into());
    }
    if u.taxi_runs > 0.0 {
        let r = u.taxi_runs;
        rows.push(row("3.7.3", "hard braking", "mu = 0.8".into(), 2.0 * r, ""));
        rows.push(row(
            "3.7.3",
            "medium braking",
            "half of maximum".into(),
            5.0 * r,
            "",
        ));
        rows.push(row(
            "3.7.3",
            "turning",
            "side load 0.4 W, inboard and outboard alternately".into(),
            5.0 * r,
            "",
        ));
        rows.push(row(
            "3.7.3",
            "pivoting",
            "1/2 limit torque".into(),
            r / 3.0,
            "once per three taxi runs",
        ));
    }
    if u.catapults > 0.0 {
        let c = u.catapults;
        rows.push(row(
            "3.7.1a",
            "catapult buffing",
            "0 to 80 % of release load".into(),
            2.0 * c,
            "two cycles per take-off",
        ));
        rows.push(row(
            "3.7.1b",
            "catapult tensioning",
            "MIL-A-8863 tensioning load".into(),
            c,
            "",
        ));
        rows.push(row(
            "3.7.1c",
            "catapult release, off-centre right",
            "release load, off-centre by half the MIL-L-22589 spotting eccentricity".into(),
            c / 2.0,
            "half right, half left",
        ));
        rows.push(row(
            "3.7.1c",
            "catapult release, off-centre left",
            "release load, off-centre by half the MIL-L-22589 spotting eccentricity".into(),
            c / 2.0,
            "",
        ));
        rows.push(row(
            "3.7.1d",
            "catapult tow force at the MIL-A-8863 maximum",
            "maximum catapult tow force".into(),
            0.9 * c,
            "90 % of take-offs",
        ));
        rows.push(row(
            "3.7.1d",
            "catapult tow force at the upper 90-90 envelope",
            "MIL-STD-2066 upper 90-90".into(),
            0.1 * c,
            "10 % of take-offs",
        ));
    }
    if u.arrestments > 0.0 {
        let a = u.arrestments;
        rows.push(row(
            "3.7.2.2",
            "arrestment, horizontal hook force at limit load, side 0.6 W",
            "W = carrier loading design gross weight".into(),
            0.9 * a,
            "90 %",
        ));
        rows.push(row(
            "3.7.2.2",
            "arrestment, horizontal hook force at upper 90-90, side 1.0 W",
            "MIL-STD-2066 upper 90-90".into(),
            0.1 * a,
            "10 %",
        ));
        rows.push(row(
            "3.7.2.1",
            "arrested landing as a free-flight engagement (nose gear)",
            "at each sinking speed of Table I".into(),
            0.1 * a,
            "one tenth of the arrested landings, counted within them, not added; drop it only if analysis shows free-flight engagement cannot occur",
        ));
        notes.push("3.7.2.2: the hook force is applied 0, P, 0.5P, P, 0.5P, P, 0 in sequence (printed sequence).".into());
    }
    if u.touch_and_go + u.catapults > 0.0 {
        rows.push(row(
            "3.7.4.1",
            "sudden gear extension",
            "MIL-A-8863 conditions".into(),
            u.touch_and_go + u.catapults,
            "touch-and-go landings plus catapult take-offs",
        ));
    }
    if u.ground_air_ground > 0.0 {
        rows.push(row(
            "3.7.4.2",
            "gear extension, braking wheels in air, retraction, extension",
            "MIL-A-8863 conditions".into(),
            u.ground_air_ground,
            "ground-air-ground cycles",
        ));
    }
    if u.landings > 0.0 || u.large_transport {
        let n = if u.large_transport {
            20_000.0
        } else {
            2.0 * u.landings
        };
        rows.push(row(
            "3.8",
            "cabin pressurization",
            "maximum relief valve value, with the flight loads".into(),
            n,
            if u.large_transport {
                "land-based large transport, cargo, AEW: 20,000 cycles"
            } else {
                "twice the number of landings"
            },
        ));
    }
    Ok((rows, notes))
}

/// 3.3.2: cycles to run at 4 service lives (analysis) and 2 (test).
pub fn scatter_lives(cycles: f64) -> (f64, f64) {
    (4.0 * cycles, 2.0 * cycles)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub lower: f64,
    pub upper: f64,
    /// Occurrences in the band per service life.
    pub occurrences: f64,
}

/// Turn exceedances per 1000 flight hours at ascending load factors into occurrences per band for `life_hours`.
/// Each band is loaded at its upper edge by the caller; the last point's exceedances all occur at its own level.
pub fn exceedance_to_bands(points: &[(f64, f64)], life_hours: f64) -> Result<Vec<Band>, String> {
    if points.len() < 2 || life_hours <= 0.0 {
        return Err(
            "give at least two exceedance points and a service life above zero hours.".into(),
        );
    }
    let mut p = points.to_vec();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    for w in p.windows(2) {
        if w[1].1 > w[0].1 {
            return Err(format!(
                "exceedances must fall as the load factor rises, but {} per 1000 h at nz {} is above {} at nz {}. Check the table.",
                w[1].1, w[1].0, w[0].1, w[0].0
            ));
        }
        if w[1].0 <= w[0].0 {
            return Err(format!(
                "the load factor {} is repeated. Give each level once.",
                w[0].0
            ));
        }
    }
    if p.iter().any(|x| x.1 < 0.0) {
        return Err("exceedance counts cannot be negative.".into());
    }
    let s = life_hours / 1000.0;
    let mut bands = vec![];
    for w in p.windows(2) {
        bands.push(Band {
            lower: w[0].0,
            upper: w[1].0,
            occurrences: (w[0].1 - w[1].1) * s,
        });
    }
    let last = p[p.len() - 1];
    bands.push(Band {
        lower: last.0,
        upper: last.0,
        occurrences: last.1 * s,
    });
    Ok(bands)
}

fn next(state: &mut u64) -> u64 {
    // xorshift64*, deterministic for a given seed.
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    state.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// Deal the band occurrences (rounded to whole events) at random into `flights` flights. Returns, for each flight, the load
/// factors (band upper edges) in random order.
pub fn flight_sequence(bands: &[Band], flights: usize, seed: u64) -> Vec<Vec<f64>> {
    let mut out = vec![vec![]; flights];
    if flights == 0 {
        return out;
    }
    let mut st = seed.max(1);
    for b in bands {
        for _ in 0..b.occurrences.round() as u64 {
            out[(next(&mut st) % flights as u64) as usize].push(b.upper);
        }
    }
    for f in &mut out {
        for i in (1..f.len()).rev() {
            let j = (next(&mut st) % (i as u64 + 1)) as usize;
            f.swap(i, j);
        }
    }
    out
}

/// 3.6: at least 4 percent of life at `V_H` at sea level.
pub fn gust_check(fraction_at_vh_sl: f64) -> (bool, String) {
    (
        fraction_at_vh_sl >= 0.04,
        format!(
            "{:.1} % of life at VH at sea level against at least 4 % (3.6)",
            fraction_at_vh_sl * 100.0
        ),
    )
}

/// Everything `alder mil-spectrum` takes; the exceedance table is given as file contents.
#[derive(Clone, Debug, Default)]
pub struct SpectrumInput {
    pub usage: Usage,
    /// Sinking speed from MIL-A-8863C Table I instead of `vv_fps` and `sigma_fps`.
    pub landing_type: Option<LandingType>,
    pub vpa_kn: Option<f64>,
    /// Exceedance CSV text and the name used in its error messages.
    pub exceedance: Option<(String, String)>,
    pub life_hours: Option<f64>,
    /// Also deal the maneuver occurrences into a flight-by-flight sequence.
    pub sequence: bool,
    pub flight_hours: Option<f64>,
    pub seed: Option<f64>,
    pub vh_fraction: Option<f64>,
}

/// Why a spectrum run failed: a missing flag or a bad count (exit code 2) or bad data (exit code 1).
#[derive(Clone, Debug, PartialEq)]
pub enum SpectrumError {
    Input(String),
    /// The usage counts or sinking speeds are not usable.
    Usage(String),
    Data(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sequence {
    pub flights: usize,
    pub seed: u64,
    pub csv: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spectrum {
    pub rows: Vec<Row>,
    pub notes: Vec<String>,
    pub bands: Vec<Band>,
    pub life_hours: Option<f64>,
    pub sequence: Option<Sequence>,
    /// 3.6 check: pass and the text.
    pub gust: Option<(bool, String)>,
}

/// Two numbers per line (load factor, exceedances per 1000 flight hours); `#` comments, blank
/// lines and header lines that start with a letter are skipped.
pub fn parse_exceedance(text: &str, name: &str) -> Result<Vec<(f64, f64)>, String> {
    let mut pts = vec![];
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with('#')
            || line.chars().next().is_some_and(|c| c.is_alphabetic())
        {
            continue;
        }
        let v: Vec<f64> = line
            .split([',', ' ', '\t'])
            .filter(|x| !x.is_empty())
            .map(|x| {
                x.parse()
                    .ok()
                    .filter(|x| crate::input::unusable(*x).is_none())
            })
            .collect::<Option<_>>()
            .unwrap_or_default();
        if v.len() != 2 {
            return Err(format!("line {} of {name} needs two numbers: load factor and exceedances per 1000 flight hours.", i + 1));
        }
        pts.push((v[0], v[1]));
    }
    Ok(pts)
}

/// The flight-by-flight sequence as `flight,event,nz` CSV.
pub fn sequence_csv(seq: &[Vec<f64>]) -> String {
    let mut csv = String::from("flight,event,nz\n");
    for (i, fl) in seq.iter().enumerate() {
        for (j, n) in fl.iter().enumerate() {
            csv.push_str(&format!("{},{},{}\n", i + 1, j + 1, n));
        }
    }
    csv
}

/// The `--json` record.
pub fn spectrum_json(s: &Spectrum) -> String {
    let j = serde_json::json!({
        "rows": s.rows.iter().map(|r| serde_json::json!({"clause": r.clause, "event": r.event, "level": r.level, "cycles_per_life": r.cycles, "note": r.note})).collect::<Vec<_>>(),
        "maneuver_bands": s.bands.iter().map(|b| serde_json::json!({"lower": b.lower, "upper": b.upper, "occurrences_per_life": b.occurrences})).collect::<Vec<_>>(),
        "notes": s.notes,
    });
    serde_json::to_string_pretty(&j).unwrap_or_default()
}

/// Most events a flight sequence may hold, so a mistyped life cannot exhaust memory.
const MAX_EVENTS: f64 = 5e6;

/// Build the spectrum. Messages name the command-line flags.
pub fn spectrum(i: &SpectrumInput) -> Result<Spectrum, SpectrumError> {
    use SpectrumError::{Data, Input, Usage};
    let mut usage = i.usage.clone();
    // A flared field landing has its own Table I column, whatever `flared` says.
    if i.landing_type == Some(LandingType::Flared) {
        usage.flared = true;
    } else if let Some(t) = i.landing_type {
        let vpa = i
            .vpa_kn
            .ok_or_else(|| Input("--type needs --vpa-kn".into()))?;
        let (m, s) = sink_from_type(t, vpa);
        usage.vv_fps = Some(m);
        usage.sigma_fps = Some(s);
    }
    let (rows, mut notes) = ground_spectrum(&usage).map_err(Usage)?;
    if i.landing_type == Some(LandingType::Flared) {
        notes.push(FLARED_TYPE_NOTE.into());
    }
    let mut out = Spectrum {
        rows,
        notes,
        bands: vec![],
        life_hours: None,
        sequence: None,
        gust: i.vh_fraction.map(gust_check),
    };
    if let Some((name, text)) = &i.exceedance {
        let hours = i.life_hours.filter(|h| *h > 0.0).ok_or_else(|| {
            Input("--exceedance needs --life-hours (service life in flight hours)".into())
        })?;
        let pts = parse_exceedance(text, name).map_err(Data)?;
        out.bands = exceedance_to_bands(&pts, hours).map_err(Data)?;
        out.life_hours = Some(hours);
        if i.sequence {
            let fh = i.flight_hours.filter(|h| *h > 0.0).ok_or_else(|| {
                Input("--sequence-csv needs --flight-hours (mean flight length)".into())
            })?;
            let seed = i.seed.map_or(1, |v| v as u64);
            let flights = (hours / fh).round();
            let events: f64 = out.bands.iter().map(|b| b.occurrences.round()).sum();
            if flights > MAX_EVENTS || events > MAX_EVENTS {
                return Err(Data(format!(
                    "the flight sequence would hold {flights} flights and {events} events; the limit is {MAX_EVENTS}. Check --life-hours, --flight-hours and the exceedance table."
                )));
            }
            let flights = flights as usize;
            out.sequence = Some(Sequence {
                flights,
                seed,
                csv: sequence_csv(&flight_sequence(&out.bands, flights, seed)),
            });
        }
    }
    Ok(out)
}

/// Sigma and mean from MIL-A-8863C Table I for a landing type (convenience for the CLI).
pub fn sink_from_type(t: LandingType, vpa_kn: f64) -> (f64, f64) {
    let s = sink_speed(t, 1.05 * vpa_kn);
    (s.mean_fps, s.sigma_fps)
}
