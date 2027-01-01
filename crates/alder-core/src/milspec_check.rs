//! Record-and-check items from MIL-A-8870C(AS) and MIL-A-8866C(AS) (Navy versions).
//!
//! ALDER does not compute flutter or fatigue. These functions compare numbers the user obtained
//! elsewhere with the specification limits, and say which clause each limit comes from. Values
//! were read from the page images (8870C printed pp. 3 and 9; 8866C printed p. 3).

/// One checked item.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub item: String,
    pub clause: &'static str,
    pub value: String,
    pub limit: String,
    pub pass: bool,
}

fn chk(item: &str, clause: &'static str, value: String, limit: String, pass: bool) -> Check {
    Check {
        item: item.into(),
        clause,
        value,
        limit,
        pass,
    }
}

/// 3.1.1a: equivalent-airspeed margin of at least 15 percent over the limit speed VL.
pub fn airspeed_margin(v_flutter: f64, v_limit: f64) -> Check {
    let m = v_flutter / v_limit - 1.0;
    chk(
        "flutter/divergence airspeed margin",
        "MIL-A-8870C(AS) 3.1.1a",
        format!("{:.1} %", 100.0 * m),
        ">= 15 %".into(),
        m >= 0.15 - 1e-9,
    )
}

/// 3.1.1b: damping coefficient g of at least 0.03 for any critical flutter mode.
pub fn damping(g: f64) -> Check {
    chk(
        "critical-mode damping coefficient g",
        "MIL-A-8870C(AS) 3.1.1b",
        format!("{g:.3}"),
        ">= 0.03".into(),
        g >= 0.03,
    )
}

/// 3.1.1.1: gain margin at least 6 dB and, separately, phase margin at least 60 degrees.
pub fn servo_margins(gain_db: f64, phase_deg: f64) -> [Check; 2] {
    [
        chk(
            "aeroservoelastic gain margin",
            "MIL-A-8870C(AS) 3.1.1.1a",
            format!("{gain_db:.1} dB"),
            ">= 6 dB".into(),
            gain_db >= 6.0,
        ),
        chk(
            "aeroservoelastic phase margin",
            "MIL-A-8870C(AS) 3.1.1.1b",
            format!("{phase_deg:.0} deg"),
            ">= 60 deg".into(),
            phase_deg >= 60.0,
        ),
    ]
}

/// Surface kinds of 3.2.1.1.4 (freeplay).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freeplay {
    TeOutboard75,
    TeMid,
    TeInboard50,
    AllMovable,
    TabShort,
    TabLong,
    LeFlap,
    WingFold,
}

impl Freeplay {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "te-outboard" => Self::TeOutboard75,
            "te-mid" => Self::TeMid,
            "te-inboard" => Self::TeInboard50,
            "all-movable" => Self::AllMovable,
            "tab-short" => Self::TabShort,
            "tab-long" => Self::TabLong,
            "le-flap" => Self::LeFlap,
            "wing-fold" => Self::WingFold,
            _ => return None,
        })
    }
    /// (limit in degrees, clause letter).
    pub fn limit(self) -> (f64, &'static str) {
        match self {
            Self::TeOutboard75 => (0.13, "MIL-A-8870C(AS) 3.2.1.1.4a"),
            Self::TeMid => (0.57, "MIL-A-8870C(AS) 3.2.1.1.4b"),
            Self::TeInboard50 => (1.15, "MIL-A-8870C(AS) 3.2.1.1.4c"),
            Self::AllMovable => (0.034, "MIL-A-8870C(AS) 3.2.1.1.4d"),
            Self::TabShort => (1.15, "MIL-A-8870C(AS) 3.2.1.1.4e"),
            Self::TabLong => (0.57, "MIL-A-8870C(AS) 3.2.1.1.4f"),
            Self::LeFlap => (0.25, "MIL-A-8870C(AS) 3.2.1.1.4g"),
            Self::WingFold => (0.25, "MIL-A-8870C(AS) 3.2.1.1.4h"),
        }
    }
}

pub fn freeplay(kind: Freeplay, total_deg: f64) -> Check {
    let (lim, clause) = kind.limit();
    chk(
        "total freeplay",
        clause,
        format!("{total_deg} deg"),
        format!("<= {lim} deg"),
        total_deg <= lim,
    )
}

/// MIL-A-8866C(AS) 3.3.2: no defects within 4 service lives by analysis and 2 by full-scale test.
pub fn fatigue_lives(service_life: f64, analysis_life: f64, test_life: f64) -> [Check; 2] {
    [
        chk(
            "fatigue analysis life",
            "MIL-A-8866C(AS) 3.3.2",
            format!("{:.2} service lives", analysis_life / service_life),
            ">= 4 service lives".into(),
            analysis_life >= 4.0 * service_life,
        ),
        chk(
            "full-scale fatigue test life",
            "MIL-A-8866C(AS) 3.3.2",
            format!("{:.2} service lives", test_life / service_life),
            ">= 2 service lives".into(),
            test_life >= 2.0 * service_life,
        ),
    ]
}

/// Printed with every result: the values are the user's own.
pub const NOTE: &str = "ALDER computed none of these values. It only compares what you supply with the Navy (AS) version limits. Check the limits against your program specification.";

/// The numbers to check; each group is checked when it is complete.
#[derive(Clone, Debug, Default)]
pub struct CheckInput {
    pub vl: Option<f64>,
    pub vflutter: Option<f64>,
    pub g: Option<f64>,
    pub gain_db: Option<f64>,
    pub phase_deg: Option<f64>,
    pub surface: Option<Freeplay>,
    pub freeplay_deg: Option<f64>,
    pub service_life: Option<f64>,
    pub analysis_life: Option<f64>,
    pub test_life: Option<f64>,
}

fn pair(a: (&str, Option<f64>), b: (&str, Option<f64>)) -> Result<Option<(f64, f64)>, String> {
    match (a.1, b.1) {
        (Some(x), Some(y)) => Ok(Some((x, y))),
        (None, None) => Ok(None),
        _ => Err(format!("{} and {} go together", a.0, b.0)),
    }
}

/// Run every check the input allows. Errors name the command-line flags.
pub fn run(i: &CheckInput) -> Result<Vec<Check>, String> {
    let mut checks = Vec::new();
    if let Some((vf, vl)) = pair(("--vflutter", i.vflutter), ("--vl", i.vl))? {
        checks.push(airspeed_margin(vf, vl));
    }
    if let Some(g) = i.g {
        checks.push(damping(g));
    }
    if let Some((g, p)) = pair(("--gain-db", i.gain_db), ("--phase-deg", i.phase_deg))? {
        checks.extend(servo_margins(g, p));
    }
    match (i.surface, i.freeplay_deg) {
        (Some(kind), Some(d)) => checks.push(freeplay(kind, d)),
        (Some(_), None) => return Err("--surface needs --freeplay-deg".into()),
        (None, Some(_)) => return Err("--freeplay-deg needs --surface".into()),
        (None, None) => {}
    }
    match (i.service_life, i.analysis_life, i.test_life) {
        (Some(l), Some(a), Some(t)) => {
            if l <= 0.0 {
                return Err("--service-life must be positive".into());
            }
            checks.extend(fatigue_lives(l, a, t));
        }
        (Some(_), _, _) => {
            return Err("--service-life needs --analysis-life and --test-life".into())
        }
        (None, None, None) => {}
        _ => return Err("--analysis-life and --test-life need --service-life".into()),
    }
    if checks.is_empty() {
        return Err("give at least one item to check".into());
    }
    Ok(checks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn margins() {
        assert!(airspeed_margin(115.0, 100.0).pass);
        assert!(!airspeed_margin(114.9, 100.0).pass);
        assert!(damping(0.03).pass && !damping(0.029).pass);
        let [g, p] = servo_margins(6.0, 59.0);
        assert!(g.pass && !p.pass);
    }

    #[test]
    fn freeplay_limits() {
        assert!(freeplay(Freeplay::AllMovable, 0.034).pass);
        assert!(!freeplay(Freeplay::TeOutboard75, 0.14).pass);
        assert!(freeplay(Freeplay::LeFlap, 0.25).pass);
        assert!(Freeplay::parse("nope").is_none());
    }

    #[test]
    fn fatigue() {
        let [a, t] = fatigue_lives(10_000.0, 40_000.0, 19_999.0);
        assert!(a.pass && !t.pass);
    }
}
