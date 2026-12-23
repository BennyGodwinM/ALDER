//! MIL-A-8866C(AS) 3.4 damage tolerance: linear-elastic crack growth in metals (Navy version).
//!
//! Read from the page images (printed pp. 4 and 5). 3.4.1 asks for linear elastic fracture mechanics, crack-like defects in
//! the most unfavorable place and the growth behaviour under the service environment. 3.4.2.1 (metals): growth under
//! sustained and repeated loads shall not let initial flaws reach critical size at the residual strength requirement load
//! within one lifetime of expected service usage; "the initial flaw size shall be .010 inches minimum in metals, and at
//! failure not smaller than 0.25 inches (surface length)"; critical sizes use critical fracture toughness values on a valid
//! statistical basis (ASTM E399-83); the analysis shall identify plane strain, plane stress or mixed mode at the onset of
//! rapid propagation and include all the data it used.
//!
//! **ALDER's reading of the flaw size sentence.** Two floors: the assumed initial flaw is at least 0.010 in, and the flaw
//! at failure (the critical flaw at the residual strength stress) must be at least 0.25 in long on the surface, so a design
//! whose critical surface length is smaller does not pass. The sentence does not say which dimension the 0.010 in is;
//! ALDER applies it to the growth dimension `a` (the depth of a surface flaw, the half length of a through crack), which is
//! the larger flaw of the two possible readings.
//!
//! Model (textbook LEFM, all data the user's): `K = beta(a) sigma sqrt(pi a)`, with `beta` a constant or a table in `a`.
//! Growth laws:
//!
//! ```text
//! Paris   da/dN = C dK^m
//! Walker  da/dN = C (dK / (1 - R)^(1 - gamma))^m
//! Forman  da/dN = C dK^m / ((1 - R) Kc - dK)
//! ```
//!
//! For `R < 0` the compressive part of the cycle is ignored (`dK = Kmax`, `R = 0`, as ASTM E647). No growth when
//! `dK <= dK_th`. Cycles are applied in the order given, with no load-interaction (retardation or acceleration) model.
//! Each block is integrated in cycles with fourth-order Runge-Kutta, the step limited to 0.2 percent crack growth.
//! Sustained-load (time dependent) growth and the chemical and thermal environment are not modelled: give data that
//! represent the environment.
//!
//! 3.4.2.2 (composites) is demonstrated by test and is not computed.

use serde::Deserialize;

/// Metres per inch.
pub const IN: f64 = 0.0254;
/// MPa per ksi.
pub const KSI: f64 = 6.894_757_293_168;
/// Initial flaw floor (3.4.2.1), m.
pub const A0_MIN_M: f64 = 0.010 * IN;
/// Floor of the surface length at failure (3.4.2.1), m.
pub const LENGTH_AT_FAILURE_MIN_M: f64 = 0.25 * IN;
/// Largest crack growth per integration step, as a fraction of the crack size.
const STEP: f64 = 0.002;
/// Spacing of the history points, as a ratio of crack size.
const RECORD: f64 = 1.05;
pub const DEFAULT_MAX_LIFETIMES: u32 = 20;
/// Largest `--max-lifetimes`.
pub const MAX_LIFETIMES_LIMIT: u32 = 10_000;

/// What `alder mil-crack` takes, for the message when [`loading_ok`] is false.
pub const LOADING_NEEDS: &str = "mil-crack needs a case file and a spectrum CSV, or a case file with --sequence <csv> and --stress-per-g-mpa or --stress-per-g-ksi above zero";
/// Said with every result from a maneuver sequence.
pub const SEQUENCE_NOTE: &str = "stresses are your stress per g times the load factors of the maneuver sequence (ALDER assumption: one cycle from 1 g per event). The sequence holds maneuvers only: gust, landing and ground loads are missing, so add them in a spectrum CSV for the full usage.";
/// Warning for a sequence without a ground stress.
pub const NO_GROUND_WARNING: &str =
    "no ground-air-ground cycle: give --ground-stress-mpa or --ground-stress-ksi.";
/// What the growth model leaves out.
pub const METHOD_NOTE: &str = "no load-interaction (retardation) model, no sustained-load or environmental growth, no net-section check. beta must include the flaw shape and free-surface factors; ALDER does not derive it from a/c. 3.4.2.2 (composites) is shown by test and is not computed.";

/// Either a spectrum (and no stress per g or ground stress), or a sequence with a stress per g above zero.
pub fn loading_ok(
    spectrum: bool,
    sequence: bool,
    stress_per_g_mpa: Option<f64>,
    ground_mpa: Option<f64>,
) -> bool {
    match (spectrum, sequence) {
        (true, false) => stress_per_g_mpa.is_none() && ground_mpa.is_none(),
        (false, true) => stress_per_g_mpa.is_some_and(|x| x > 0.0),
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Law {
    Paris,
    Walker,
    Forman,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CrackType {
    /// Part-through surface flaw: `a` is the depth, surface length `2c = 2 a / (a/c)`, `a/c` held constant.
    Surface,
    /// Through crack with two tips: `a` is the half length, surface length `2a`.
    Through,
    /// Through crack with one tip (edge or one side of a hole): surface length `a`.
    Edge,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMaterial {
    name: String,
    source: String,
    k_unit: String,
    growth_unit: String,
    law: Law,
    c: f64,
    m: f64,
    gamma: Option<f64>,
    forman_kc: Option<f64>,
    threshold_dk: Option<f64>,
    /// Stress ratio at which `threshold_dk` was measured; 0 when not given.
    threshold_r: Option<f64>,
    toughness_kc: f64,
    yield_mpa: Option<f64>,
    yield_ksi: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTable {
    a_mm: Option<Vec<f64>>,
    a_in: Option<Vec<f64>>,
    beta: Vec<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCrack {
    #[serde(rename = "type")]
    kind: CrackType,
    a_over_c: Option<f64>,
    initial_flaw_mm: Option<f64>,
    initial_flaw_in: Option<f64>,
    thickness_mm: Option<f64>,
    thickness_in: Option<f64>,
    residual_stress_mpa: Option<f64>,
    residual_stress_ksi: Option<f64>,
    beta: Option<f64>,
    beta_table: Option<RawTable>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCase {
    material: RawMaterial,
    crack: RawCrack,
}

#[derive(Clone, Debug)]
enum Beta {
    Constant(f64),
    /// `(a in m, beta)`, ascending in `a`.
    Table(Vec<(f64, f64)>),
}

impl Beta {
    fn at(&self, a: f64) -> f64 {
        match self {
            Beta::Constant(b) => *b,
            Beta::Table(t) => {
                let i = t.partition_point(|p| p.0 < a).clamp(1, t.len() - 1);
                let (a0, b0) = t[i - 1];
                let (a1, b1) = t[i];
                b0 + (b1 - b0) * ((a - a0) / (a1 - a0)).clamp(0.0, 1.0)
            }
        }
    }
}

/// A validated crack case. Stresses in MPa, lengths in m, `K` in MPa sqrt(m); the law constants stay in the user's units.
#[derive(Clone, Debug)]
pub struct Case {
    pub material: String,
    pub source: String,
    pub law: Law,
    pub kind: CrackType,
    pub a_over_c: f64,
    pub a0_m: f64,
    pub thickness_m: Option<f64>,
    pub residual_mpa: f64,
    pub yield_mpa: f64,
    pub toughness: f64,
    pub threshold: f64,
    /// Stress ratio of the measured threshold.
    pub threshold_r: f64,
    /// The data as given, for the record the clause asks for.
    pub data: Vec<String>,
    c: f64,
    m: f64,
    gamma: f64,
    /// `Kc` of the Forman law, MPa sqrt(m).
    forman_kc: f64,
    /// MPa sqrt(m) per unit of the material's `K`.
    k_unit: f64,
    /// m per unit of the material's `da/dN`.
    growth_unit: f64,
    beta: Beta,
}

impl Case {
    fn k(&self, a: f64, stress: f64) -> f64 {
        self.beta.at(a) * stress * (std::f64::consts::PI * a).sqrt()
    }

    /// Surface length of a crack of size `a` (m).
    pub fn surface_length_m(&self, a: f64) -> f64 {
        match self.kind {
            CrackType::Surface => 2.0 * a / self.a_over_c,
            CrackType::Through => 2.0 * a,
            CrackType::Edge => a,
        }
    }

    /// The crack as the listing names it.
    pub fn kind_text(&self) -> String {
        match self.kind {
            CrackType::Surface => format!("surface flaw, a/c = {} held constant", self.a_over_c),
            CrackType::Through => "through crack, two tips (surface length 2a)".into(),
            CrackType::Edge => "through crack, one tip (surface length a)".into(),
        }
    }

    /// `da/dN` in m per cycle at crack size `a`; `None` when the Forman denominator is exhausted (instability).
    fn rate(&self, a: f64, min: f64, max: f64) -> Option<f64> {
        if max <= 0.0 {
            return Some(0.0);
        }
        let min = min.max(0.0);
        let kmax = self.k(a, max);
        let r = min / max;
        let dk = kmax * (1.0 - r);
        // DOT/FAA/CT-93/69 equation (3-10): a threshold not measured at R is estimated as (1 - R) times
        // the R = 0 value. It only lowers the given value (never raises it below `threshold_r`).
        let threshold = self.threshold * ((1.0 - r) / (1.0 - self.threshold_r)).min(1.0);
        if dk <= threshold || dk <= 0.0 {
            return Some(0.0);
        }
        let u = dk / self.k_unit;
        let g = match self.law {
            Law::Paris => self.c * u.powf(self.m),
            Law::Walker => self.c * (u / (1.0 - r).powf(1.0 - self.gamma)).powf(self.m),
            Law::Forman => {
                let den = (1.0 - r) * self.forman_kc - dk;
                if den <= 0.0 {
                    return None;
                }
                self.c * u.powf(self.m) / (den / self.k_unit)
            }
        };
        Some(g * self.growth_unit)
    }
}

fn one_of(
    name: &str,
    si: Option<f64>,
    si_unit: &str,
    us: Option<f64>,
    us_unit: &str,
    scale: (f64, f64),
) -> Result<Option<f64>, String> {
    let v = match (si, us) {
        (Some(_), Some(_)) => {
            return Err(format!(
                "give {name}_{si_unit} or {name}_{us_unit}, not both."
            ))
        }
        (Some(x), None) => Some(x * scale.0),
        (None, Some(x)) => Some(x * scale.1),
        (None, None) => None,
    };
    match v {
        Some(x) if !(x.is_finite() && x > 0.0) => {
            Err(format!("{name} must be a number above zero."))
        }
        _ => Ok(v),
    }
}

fn positive(name: &str, x: f64) -> Result<f64, String> {
    if x.is_finite() && x > 0.0 {
        Ok(x)
    } else {
        Err(format!("{name} must be a number above zero."))
    }
}

/// Parse and check the case file (TOML with `[material]` and `[crack]`).
pub fn parse_case(text: &str) -> Result<Case, String> {
    crate::input::check_toml(text)?;
    let raw: RawCase =
        toml::from_str(text).map_err(|e| format!("cannot read the case file: {e}"))?;
    let (m, k) = (raw.material, raw.crack);
    let (k_unit, growth_unit) = match (m.k_unit.as_str(), m.growth_unit.as_str()) {
        ("MPa*sqrt(m)", "m/cycle") => (1.0, 1.0),
        ("MPa*sqrt(m)", "mm/cycle") => (1.0, 1e-3),
        ("ksi*sqrt(in)", "in/cycle") => (KSI * IN.sqrt(), IN),
        (ku, gu) => {
            return Err(format!(
                "material units '{ku}' with '{gu}' are not accepted. Use k_unit = \"MPa*sqrt(m)\" with growth_unit = \"m/cycle\" or \"mm/cycle\", or k_unit = \"ksi*sqrt(in)\" with growth_unit = \"in/cycle\"."
            ))
        }
    };
    if m.source.trim().is_empty() {
        return Err("material.source is empty. State where the data come from (3.4.2.1 asks for all data used).".into());
    }
    positive("material.c", m.c)?;
    positive("material.m", m.m)?;
    if m.m > 20.0 {
        return Err(format!(
            "material.m = {} is not a plausible Paris exponent (metals are about 2 to 10). Check the value.",
            m.m
        ));
    }
    let gamma = match (m.law, m.gamma) {
        (Law::Walker, Some(g)) if (0.0..=1.0).contains(&g) => g,
        (Law::Walker, _) => return Err("the Walker law needs material.gamma from 0 to 1.".into()),
        (_, Some(_)) => return Err("material.gamma is only used by the Walker law.".into()),
        _ => 1.0,
    };
    let toughness = positive("material.toughness_kc", m.toughness_kc)? * k_unit;
    let forman_kc = match (m.law, m.forman_kc) {
        (Law::Forman, Some(x)) => positive("material.forman_kc", x)? * k_unit,
        (_, Some(_)) => return Err("material.forman_kc is only used by the Forman law.".into()),
        _ => toughness,
    };
    let threshold = match m.threshold_dk {
        Some(x) if x.is_finite() && x >= 0.0 => x * k_unit,
        Some(_) => return Err("material.threshold_dk cannot be negative.".into()),
        None => 0.0,
    };
    let threshold_r = match m.threshold_r {
        Some(_) if m.threshold_dk.is_none() => {
            return Err("material.threshold_r needs material.threshold_dk.".into())
        }
        Some(x) if (0.0..1.0).contains(&x) => x,
        Some(_) => return Err("material.threshold_r must be from 0 up to 1.".into()),
        None => 0.0,
    };
    let yield_mpa = one_of("yield", m.yield_mpa, "mpa", m.yield_ksi, "ksi", (1.0, KSI))?
        .ok_or("give material.yield_mpa or material.yield_ksi.")?;
    let residual_mpa = one_of(
        "residual_stress",
        k.residual_stress_mpa,
        "mpa",
        k.residual_stress_ksi,
        "ksi",
        (1.0, KSI),
    )?
    .ok_or("give crack.residual_stress_mpa or crack.residual_stress_ksi (the stress at the residual strength load).")?;
    if residual_mpa >= yield_mpa {
        return Err("the residual strength stress is not below the yield stress: linear elastic fracture mechanics (3.4.1) does not apply.".into());
    }
    let a0_m = one_of(
        "initial_flaw",
        k.initial_flaw_mm,
        "mm",
        k.initial_flaw_in,
        "in",
        (1e-3, IN),
    )?
    .unwrap_or(A0_MIN_M);
    if a0_m < A0_MIN_M * (1.0 - 1e-9) {
        return Err(format!(
            "the initial flaw {:.4} in is below the 0.010 in minimum of 3.4.2.1.",
            a0_m / IN
        ));
    }
    let thickness_m = one_of(
        "thickness",
        k.thickness_mm,
        "mm",
        k.thickness_in,
        "in",
        (1e-3, IN),
    )?;
    let a_over_c = match (k.kind, k.a_over_c) {
        (CrackType::Surface, Some(x)) if x > 0.0 && x <= 2.0 => x,
        (CrackType::Surface, _) => {
            return Err("a surface flaw needs crack.a_over_c above 0 and not above 2.".into())
        }
        (_, Some(_)) => return Err("crack.a_over_c is only used by a surface flaw.".into()),
        _ => 1.0,
    };
    if k.kind == CrackType::Surface && thickness_m.is_some_and(|t| a0_m >= t) {
        return Err(
            "the initial flaw depth is not less than the thickness. Use a through crack.".into(),
        );
    }
    let beta = match (k.beta, k.beta_table) {
        (Some(b), None) => Beta::Constant(positive("crack.beta", b)?),
        (None, Some(t)) => {
            let (a, scale) = match (t.a_mm, t.a_in) {
                (Some(a), None) => (a, 1e-3),
                (None, Some(a)) => (a, IN),
                _ => return Err("crack.beta_table needs exactly one of a_mm or a_in.".into()),
            };
            if a.len() != t.beta.len() || a.len() < 2 {
                return Err("crack.beta_table needs the same number of sizes and beta values, at least two.".into());
            }
            if a.windows(2).any(|w| w[1] <= w[0]) || a.iter().any(|x| !(x.is_finite() && *x >= 0.0))
            {
                return Err("crack.beta_table sizes must rise.".into());
            }
            if t.beta.iter().any(|b| !(b.is_finite() && *b > 0.0)) {
                return Err("crack.beta_table beta values must be above zero.".into());
            }
            let v: Vec<(f64, f64)> = a.iter().map(|x| x * scale).zip(t.beta).collect();
            if v[0].0 > a0_m * (1.0 + 1e-9) {
                return Err("crack.beta_table starts above the initial flaw size. ALDER does not extrapolate: extend the table.".into());
            }
            Beta::Table(v)
        }
        _ => {
            return Err(
                "give crack.beta (a constant) or [crack.beta_table], one of the two.".into(),
            )
        }
    };
    let mut data = vec![
        format!("material: {} (source: {})", m.name, m.source),
        format!(
            "{} law: C = {:e}, m = {}{}; K in {}, da/dN in {}",
            match m.law {
                Law::Paris => "Paris",
                Law::Walker => "Walker",
                Law::Forman => "Forman",
            },
            m.c,
            m.m,
            match m.law {
                Law::Walker => format!(", gamma = {gamma}"),
                Law::Forman => format!(
                    ", Kc(Forman) = {:.3}{}",
                    forman_kc / k_unit,
                    if m.forman_kc.is_none() {
                        " (not given: the fracture toughness)"
                    } else {
                        ""
                    }
                ),
                Law::Paris => String::new(),
            },
            m.k_unit,
            m.growth_unit
        ),
        format!(
            "toughness Kc = {} {}; threshold {}; yield {:.1} MPa",
            m.toughness_kc,
            m.k_unit,
            m.threshold_dk
                .map(|x| format!(
                    "dK_th = {x} {} at R = {threshold_r}, times (1 - R)/(1 - {threshold_r}) above it (DOT/FAA/CT-93/69 eq. 3-10)",
                    m.k_unit
                ))
                .unwrap_or_else(|| "not given (every tensile cycle grows the crack)".into()),
            yield_mpa
        ),
    ];
    data.push(match &beta {
        Beta::Constant(b) => format!("geometry factor beta = {b} (constant)"),
        Beta::Table(t) => format!(
            "geometry factor beta(a) table, a in mm: {}",
            t.iter()
                .map(|(a, b)| format!("({:.3}, {b})", a * 1e3))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    });
    Ok(Case {
        material: m.name,
        source: m.source,
        law: m.law,
        kind: k.kind,
        a_over_c,
        a0_m,
        thickness_m,
        residual_mpa,
        yield_mpa,
        toughness,
        threshold,
        threshold_r,
        data,
        c: m.c,
        m: m.m,
        gamma,
        forman_kc,
        k_unit,
        growth_unit,
        beta,
    })
}

/// One row of the stress spectrum (MPa).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub min_mpa: f64,
    pub max_mpa: f64,
    pub cycles: f64,
}

fn data_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
}

/// Parse one lifetime of stresses. The header states the unit: `min_mpa,max_mpa,cycles` or `min_ksi,max_ksi,cycles`.
pub fn parse_spectrum(text: &str) -> Result<Vec<Block>, String> {
    let mut lines = data_lines(text);
    let header: String = lines
        .next()
        .map(|(_, l)| l.to_ascii_lowercase().replace([' ', '\t'], ""))
        .unwrap_or_default();
    let scale = match header.as_str() {
        "min_mpa,max_mpa,cycles" => 1.0,
        "min_ksi,max_ksi,cycles" => KSI,
        _ => {
            return Err("the spectrum needs the header 'min_mpa,max_mpa,cycles' or 'min_ksi,max_ksi,cycles' (the header states the stress unit).".into())
        }
    };
    let mut out = vec![];
    for (i, l) in lines {
        let v: Vec<f64> = l
            .split(',')
            .filter_map(|x| x.trim().parse::<f64>().ok().filter(|x| x.is_finite()))
            .collect();
        if v.len() != 3 || l.split(',').count() != 3 {
            return Err(format!(
                "spectrum line {i} needs three numbers: min stress, max stress, cycles."
            ));
        }
        if v[0] > v[1] || v[2] < 0.0 {
            return Err(format!(
                "spectrum line {i}: the minimum stress must not be above the maximum, and cycles cannot be negative."
            ));
        }
        out.push(Block {
            min_mpa: v[0] * scale,
            max_mpa: v[1] * scale,
            cycles: v[2],
        });
    }
    if out.iter().map(|b| b.cycles).sum::<f64>() <= 0.0 {
        return Err("the spectrum has no cycles.".into());
    }
    Ok(out)
}

/// Stress spectrum of one lifetime from an `alder mil-spectrum` maneuver sequence (`flight,event,nz`), with stress
/// proportional to load factor. ALDER's assumption: each event is one cycle between the 1 g stress and the stress at `nz`,
/// and with `ground_mpa` each flight adds one ground-air-ground cycle from the ground stress to the flight's peak.
pub fn sequence_spectrum(
    text: &str,
    stress_per_g_mpa: f64,
    ground_mpa: Option<f64>,
) -> Result<Vec<Block>, String> {
    let mut lines = data_lines(text);
    if lines.next().map(|(_, l)| l) != Some("flight,event,nz") {
        return Err("the sequence needs the header 'flight,event,nz' written by alder mil-spectrum --sequence-csv.".into());
    }
    let one_g = stress_per_g_mpa;
    let mut flights: Vec<(u64, Vec<f64>)> = vec![];
    for (i, l) in lines {
        let p: Vec<&str> = l.split(',').map(str::trim).collect();
        let row = (p.len() == 3)
            .then(|| Some((p[0].parse::<u64>().ok()?, p[2].parse::<f64>().ok()?)))
            .flatten()
            .filter(|(_, n)| n.is_finite());
        let Some((flight, nz)) = row else {
            return Err(format!("sequence line {i} needs flight, event and nz."));
        };
        match flights.last_mut() {
            Some((f, v)) if *f == flight => v.push(nz * stress_per_g_mpa),
            _ => flights.push((flight, vec![nz * stress_per_g_mpa])),
        }
    }
    let Some(&(last, _)) = flights.last() else {
        return Err("the sequence has no events.".into());
    };
    let mut out = vec![];
    let mut push = |a: f64, b: f64| {
        out.push(Block {
            min_mpa: a.min(b),
            max_mpa: a.max(b),
            cycles: 1.0,
        })
    };
    let mut it = flights.into_iter().peekable();
    for n in 1..=last {
        let events = it
            .next_if(|(f, _)| *f == n)
            .map(|x| x.1)
            .unwrap_or_default();
        if let Some(g) = ground_mpa {
            push(g, events.iter().copied().fold(one_g, f64::max));
        }
        for s in events {
            push(one_g, s);
        }
    }
    if it.next().is_some() {
        return Err("the flight numbers in the sequence must rise.".into());
    }
    Ok(out)
}

/// How the growth ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// Reached the critical size at the residual strength stress.
    Critical,
    /// Fractured under a spectrum stress before the residual strength critical size.
    SpectrumFracture,
    /// A surface flaw grew through the thickness; what follows is not modelled.
    Breakthrough,
    /// Still growing after the last lifetime run.
    Survived,
    /// No cycle grows the crack.
    NoGrowth,
}

/// One point of the size against life history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub lifetimes: f64,
    pub cycles: f64,
    pub a_m: f64,
    pub surface_length_m: f64,
    pub kmax_residual: f64,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub end: End,
    /// Lifetimes and cycles at the end (for `Survived` and `NoGrowth`, the amount run).
    pub lifetimes: f64,
    pub cycles: f64,
    pub cycles_per_lifetime: f64,
    /// Critical size at the residual strength stress; `None` when it lies beyond the thickness.
    pub critical_a_m: Option<f64>,
    pub critical_length_m: Option<f64>,
    /// The flaw does not reach critical size within one lifetime.
    pub growth_ok: bool,
    /// The flaw at failure is not smaller than 0.25 in on the surface.
    pub length_ok: bool,
    pub pass: bool,
    pub history: Vec<Point>,
    /// Plane strain, plane stress or mixed mode (textbook thickness indicator).
    pub mode: String,
    pub warnings: Vec<String>,
}

impl Outcome {
    /// How long the flaw lasts, in words.
    pub fn life_text(&self) -> String {
        match self.end {
            End::Critical => format!("critical after {:.3} lifetimes", self.lifetimes),
            End::SpectrumFracture => format!(
                "fracture under a spectrum stress after {:.3} lifetimes",
                self.lifetimes
            ),
            End::Breakthrough => format!(
                "through the thickness after {:.3} lifetimes (growth as a through crack is not modelled)",
                self.lifetimes
            ),
            End::Survived => format!("more than {:.0} lifetimes (not critical)", self.lifetimes),
            End::NoGrowth => "no growth: no cycle exceeds the threshold in tension".into(),
        }
    }

    /// PASS, FAIL or NOT SHOWN for `growth_ok` or `length_ok`: a breakthrough ends the model, so a criterion it
    /// cannot settle is not a demonstrated failure.
    pub fn criterion(&self, ok: bool) -> &'static str {
        match (ok, self.end) {
            (true, _) => "PASS",
            (false, End::Breakthrough) => "NOT SHOWN",
            (false, _) => "FAIL",
        }
    }

    /// The listed points of the history: at 0, 25, 50, 75, 90 and 100 % of the life run.
    pub fn summary_points(&self) -> Vec<Point> {
        let end = self.history.last().map_or(0.0, |p| p.lifetimes);
        let mut rows: Vec<usize> = [0.0, 0.25, 0.5, 0.75, 0.9, 1.0]
            .iter()
            .map(|target| {
                self.history
                    .iter()
                    .position(|p| p.lifetimes >= target * end - 1e-12)
                    .unwrap_or(self.history.len() - 1)
            })
            .collect();
        rows.dedup();
        rows.into_iter().map(|i| self.history[i]).collect()
    }
}

/// Smallest size in `[a0, end]` at which `K(a)` at `stress` reaches the toughness.
fn critical_size(c: &Case, stress: f64, end: f64) -> Option<f64> {
    let f = |a: f64| c.k(a, stress) - c.toughness;
    if f(c.a0_m) >= 0.0 {
        return Some(c.a0_m);
    }
    let mut lo = c.a0_m;
    while lo < end {
        let hi = (lo * 1.001).min(end);
        if f(hi) >= 0.0 {
            let (mut l, mut h) = (lo, hi);
            for _ in 0..60 {
                let mid = 0.5 * (l + h);
                if f(mid) >= 0.0 {
                    h = mid;
                } else {
                    l = mid;
                }
            }
            return Some(h);
        }
        lo = hi;
    }
    None
}

fn point(c: &Case, lifetimes: f64, cycles: f64, a: f64) -> Point {
    Point {
        lifetimes,
        cycles,
        a_m: a,
        surface_length_m: c.surface_length_m(a),
        kmax_residual: c.k(a, c.residual_mpa),
    }
}

/// Grow the initial flaw through repeats of the lifetime spectrum, up to `max_lifetimes`.
pub fn analyse(c: &Case, blocks: &[Block], max_lifetimes: u32) -> Result<Outcome, String> {
    let per_life: f64 = blocks.iter().map(|b| b.cycles).sum();
    if per_life <= 0.0 || max_lifetimes == 0 {
        return Err("the spectrum needs cycles and at least one lifetime to run.".into());
    }
    let thickness = c.thickness_m.filter(|_| c.kind == CrackType::Surface);
    let table_end = match &c.beta {
        Beta::Table(t) => t.last().map(|p| p.0),
        Beta::Constant(_) => None,
    };
    let analytic = match c.beta {
        Beta::Constant(b) => {
            Some((c.toughness / (b * c.residual_mpa)).powi(2) / std::f64::consts::PI)
        }
        Beta::Table(_) => None,
    };
    let limit = [thickness, table_end]
        .into_iter()
        .flatten()
        .fold(f64::MAX, f64::min);
    let critical = match analytic {
        Some(a) => Some(a.max(c.a0_m)).filter(|a| *a <= limit),
        None => critical_size(c, c.residual_mpa, limit),
    };
    if critical.is_none() && table_end.is_some_and(|e| thickness.is_none_or(|t| e < t)) {
        return Err(format!(
            "the beta table ends at a = {:.3} mm before the critical size. ALDER does not extrapolate: extend the table.",
            table_end.unwrap_or(0.0) * 1e3
        ));
    }
    // Where growth stops: the critical size, or else the thickness.
    let (stop, stop_end) = match (critical, thickness) {
        (Some(a), _) => (a, End::Critical),
        (None, Some(t)) => (t, End::Breakthrough),
        (None, None) => return Err("no critical size was found.".into()),
    };

    let mut a = c.a0_m;
    let mut history = vec![point(c, 0.0, 0.0, a)];
    let mut recorded = a;
    let mut cycles = 0.0;
    let mut end = (a >= stop).then_some(stop_end);
    let mut lifetimes = 0.0;
    let mut pass = 0;
    let mut long_seen = c.surface_length_m(a) >= LENGTH_AT_FAILURE_MIN_M;
    while end.is_none() && pass < max_lifetimes {
        let start = a;
        let mut in_life = 0.0;
        'blocks: for b in blocks {
            let mut left = b.cycles;
            while left > 0.0 {
                if b.max_mpa > 0.0 && c.k(a, b.max_mpa) >= c.toughness {
                    end = Some(End::SpectrumFracture);
                    break 'blocks;
                }
                let Some(r0) = c.rate(a, b.min_mpa, b.max_mpa) else {
                    end = Some(End::SpectrumFracture);
                    break 'blocks;
                };
                if r0 <= 0.0 {
                    in_life += left;
                    cycles += left;
                    break;
                }
                let mut h = (STEP * a / r0).min(left);
                let k2 = c.rate(a + 0.5 * h * r0, b.min_mpa, b.max_mpa);
                let k3 = k2.and_then(|k| c.rate(a + 0.5 * h * k, b.min_mpa, b.max_mpa));
                let k4 = k3.and_then(|k| c.rate(a + h * k, b.min_mpa, b.max_mpa));
                let (Some(k2), Some(k3), Some(k4)) = (k2, k3, k4) else {
                    end = Some(End::SpectrumFracture);
                    break 'blocks;
                };
                let mut next = a + h / 6.0 * (r0 + 2.0 * k2 + 2.0 * k3 + k4);
                if next >= stop {
                    h *= (stop - a) / (next - a);
                    next = stop;
                    end = Some(stop_end);
                }
                a = next;
                left -= h;
                in_life += h;
                cycles += h;
                let now_long = c.surface_length_m(a) >= LENGTH_AT_FAILURE_MIN_M;
                if a >= recorded * RECORD || (now_long && !long_seen) {
                    recorded = a;
                    long_seen = now_long;
                    history.push(point(c, pass as f64 + in_life / per_life, cycles, a));
                }
                if end.is_some() {
                    break 'blocks;
                }
            }
        }
        lifetimes = pass as f64 + (in_life / per_life).min(1.0);
        pass += 1;
        if end.is_none() {
            lifetimes = pass as f64;
            history.push(point(c, lifetimes, cycles, a));
            if a <= start {
                end = Some(End::NoGrowth);
            }
        }
    }
    let end = end.unwrap_or(End::Survived);
    if history
        .last()
        .is_none_or(|p| p.a_m != a || p.lifetimes != lifetimes)
    {
        history.push(point(c, lifetimes, cycles, a));
    }

    // Failure below the residual strength critical size can only come from a spectrum stress.
    let failure_a = match end {
        End::SpectrumFracture => Some(a),
        _ => critical,
    };
    let growth_ok = match end {
        End::Survived | End::NoGrowth => true,
        End::Critical | End::SpectrumFracture | End::Breakthrough => {
            cycles > per_life * (1.0 + 1e-9)
        }
    };
    let length_ok = match failure_a {
        Some(f) => c.surface_length_m(f) >= LENGTH_AT_FAILURE_MIN_M,
        // Not critical up to the thickness: enough when the surface length there is already 0.25 in.
        None => thickness.is_some_and(|t| c.surface_length_m(t) >= LENGTH_AT_FAILURE_MIN_M),
    };

    let mut warnings = vec![];
    let peak = blocks
        .iter()
        .filter(|b| b.cycles > 0.0)
        .map(|b| b.max_mpa)
        .fold(0.0, f64::max);
    if peak > c.residual_mpa {
        warnings.push(format!(
            "the spectrum peak {peak:.1} MPa is above the residual strength stress {:.1} MPa: check the residual strength load.",
            c.residual_mpa
        ));
    }
    if peak >= c.yield_mpa {
        warnings.push("a spectrum stress reaches yield: linear elastic fracture mechanics does not apply to it.".into());
    } else if c.residual_mpa > 0.8 * c.yield_mpa {
        warnings.push("the residual strength stress is above 0.8 of yield: check net-section yielding (not computed, there is no section width).".into());
    }
    let q = (c.toughness / c.yield_mpa).powi(2);
    let mode = match c.thickness_m {
        None => "not identified: give crack.thickness_mm or thickness_in".into(),
        Some(b) => {
            let (kind, note) = if b >= 2.5 * q {
                ("plane strain", "B >= 2.5 (Kc/Fty)^2, ASTM E399 size rule")
            } else if b <= q / std::f64::consts::PI {
                (
                    "plane stress",
                    "B <= (Kc/Fty)^2 / pi, plastic zone as large as the thickness",
                )
            } else {
                ("mixed mode", "between the two rules")
            };
            if kind != "plane strain" {
                warnings.push("not plane strain by thickness: the toughness must be valid for this thickness (3.4.2.1, sheet thickness effect).".into());
            }
            format!("{kind} ({note}; textbook indicator)")
        }
    };
    Ok(Outcome {
        end,
        lifetimes,
        cycles,
        cycles_per_lifetime: per_life,
        critical_a_m: critical,
        critical_length_m: critical.map(|a| c.surface_length_m(a)),
        growth_ok,
        length_ok,
        pass: growth_ok && length_ok,
        history,
        mode,
        warnings,
    })
}

/// The history as CSV (size against life), for inspection planning.
pub fn history_csv(o: &Outcome) -> String {
    let mut s = String::from(
        "lifetimes,cycles,a_mm,a_in,surface_length_mm,surface_length_in,k_at_residual_stress_mpa_sqrt_m\n",
    );
    for p in &o.history {
        s.push_str(&format!(
            "{:.5},{:.1},{:.5},{:.6},{:.5},{:.6},{:.3}\n",
            p.lifetimes,
            p.cycles,
            p.a_m * 1e3,
            p.a_m / IN,
            p.surface_length_m * 1e3,
            p.surface_length_m / IN,
            p.kmax_residual
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    // All material numbers here are SYNTHETIC.
    fn case(law: &str, extra: &str, crack: &str) -> Case {
        parse_case(&format!(
            "[material]\nname=\"SYNTHETIC\"\nsource=\"test\"\nk_unit=\"MPa*sqrt(m)\"\ngrowth_unit=\"m/cycle\"\nlaw=\"{law}\"\nc=1.0e-11\nm=3.0\n{extra}\ntoughness_kc=40.0\nyield_mpa=450.0\n[crack]\ntype=\"through\"\nresidual_stress_mpa=200.0\n{crack}\n"
        ))
        .unwrap()
    }

    fn block(min: f64, max: f64, cycles: f64) -> Block {
        Block {
            min_mpa: min,
            max_mpa: max,
            cycles,
        }
    }

    /// Cycles from `a0` to `a1` under constant amplitude with constant beta (Paris, m != 2).
    fn paris_cycles(c: f64, m: f64, beta: f64, ds: f64, a0: f64, a1: f64) -> f64 {
        let p = 1.0 - 0.5 * m;
        (a1.powf(p) - a0.powf(p)) / (c * (beta * ds * PI.sqrt()).powf(m) * p)
    }

    #[test]
    fn paris_matches_the_closed_form() {
        for (blocks, cycles) in [(1, 2000.0), (50, 40.0), (1, 1.0e9)] {
            let c = case("paris", "", "beta=1.12");
            let spec = vec![block(20.0, 120.0, cycles); blocks];
            let o = analyse(&c, &spec, 2_000).unwrap();
            let ac = (40.0f64 / (1.12 * 200.0)).powi(2) / PI;
            let n = paris_cycles(1.0e-11, 3.0, 1.12, 100.0, c.a0_m, ac);
            assert_eq!(o.end, End::Critical);
            assert!((o.critical_a_m.unwrap() / ac - 1.0).abs() < 1e-12);
            assert!((o.cycles / n - 1.0).abs() < 1e-5, "{} vs {n}", o.cycles);
            assert!((o.lifetimes - n / o.cycles_per_lifetime).abs() < 1e-3 * o.lifetimes);
            // Intermediate points lie on the same curve.
            for p in &o.history[1..] {
                let want = paris_cycles(1.0e-11, 3.0, 1.12, 100.0, c.a0_m, p.a_m);
                assert!((p.cycles / want - 1.0).abs() < 1e-5, "{p:?} {want}");
            }
        }
    }

    #[test]
    fn a_table_of_constant_beta_is_the_constant_and_a_rising_one_is_shorter() {
        let spec = [block(0.0, 100.0, 500.0)];
        let a = analyse(&case("paris", "", "beta=1.12"), &spec, 100_000).unwrap();
        let t = case(
            "paris",
            "",
            "[crack.beta_table]\na_mm=[0.2,5.0,100.0]\nbeta=[1.12,1.12,1.12]",
        );
        let b = analyse(&t, &spec, 100_000).unwrap();
        assert!((a.cycles / b.cycles - 1.0).abs() < 1e-6);
        let r = case(
            "paris",
            "",
            "[crack.beta_table]\na_mm=[0.2,100.0]\nbeta=[1.12,2.0]",
        );
        assert!(analyse(&r, &spec, 100_000).unwrap().cycles < a.cycles);
    }

    #[test]
    fn walker_and_forman() {
        let spec = [block(50.0, 100.0, 1000.0)];
        let p = analyse(&case("paris", "", "beta=1.0"), &spec, 100_000).unwrap();
        // gamma = 1 is Paris.
        let w1 = analyse(&case("walker", "gamma=1.0", "beta=1.0"), &spec, 100_000).unwrap();
        assert!((p.cycles / w1.cycles - 1.0).abs() < 1e-9);
        // gamma = 0.5 at R = 0.5 scales the rate by 2^(0.5 m).
        let w = analyse(&case("walker", "gamma=0.5", "beta=1.0"), &spec, 100_000).unwrap();
        assert!((p.cycles / w.cycles - 2.0f64.powf(1.5)).abs() < 1e-3);
        // Forman against a fine midpoint quadrature of dN = da / (da/dN).
        let c = case("forman", "", "beta=1.0");
        let c = Case { c: 1.0e-9, ..c };
        let o = analyse(&c, &spec, 100_000).unwrap();
        let ac = (40.0f64 / 200.0).powi(2) / PI;
        let (n, mut sum) = (200_000, 0.0);
        let ratio = (ac / c.a0_m).powf(1.0 / n as f64);
        let mut a = c.a0_m;
        for _ in 0..n {
            let da = a * (ratio - 1.0);
            sum += da / c.rate(a + 0.5 * da, 50.0, 100.0).unwrap();
            a += da;
        }
        assert!((o.cycles / sum - 1.0).abs() < 1e-4, "{} {sum}", o.cycles);
    }

    #[test]
    fn units_in_ksi_and_inches_give_the_same_life() {
        let si = case("paris", "threshold_dk=2.0", "beta=1.12");
        let k = KSI * IN.sqrt();
        let us = parse_case(&format!(
            "[material]\nname=\"s\"\nsource=\"t\"\nk_unit=\"ksi*sqrt(in)\"\ngrowth_unit=\"in/cycle\"\nlaw=\"paris\"\nc={:e}\nm=3.0\nthreshold_dk={}\ntoughness_kc={}\nyield_ksi={}\n[crack]\ntype=\"through\"\nresidual_stress_ksi={}\nbeta=1.12\n",
            1.0e-11 * k.powi(3) / IN,
            2.0 / k,
            40.0 / k,
            450.0 / KSI,
            200.0 / KSI
        ))
        .unwrap();
        let spec = [block(0.0, 120.0, 1000.0)];
        let a = analyse(&si, &spec, 100_000).unwrap();
        let b = analyse(&us, &spec, 100_000).unwrap();
        assert!((a.cycles / b.cycles - 1.0).abs() < 1e-9);
        let t = parse_spectrum("min_ksi,max_ksi,cycles\n0,10,5\n").unwrap();
        assert!((t[0].max_mpa - 10.0 * KSI).abs() < 1e-12);
        assert!(parse_spectrum("min,max,cycles\n0,10,5\n").is_err());
    }

    #[test]
    fn threshold_compression_and_spectrum_fracture() {
        let c = case("paris", "threshold_dk=50.0", "beta=1.0");
        let o = analyse(&c, &[block(0.0, 100.0, 10.0)], 5).unwrap();
        assert_eq!(o.end, End::NoGrowth);
        assert!(o.growth_ok);
        let c = case("paris", "", "beta=1.0");
        let o = analyse(&c, &[block(-100.0, 0.0, 10.0)], 5).unwrap();
        assert_eq!(o.end, End::NoGrowth);
        // A negative minimum is the same as zero.
        let a = analyse(&c, &[block(-80.0, 100.0, 1000.0)], 10_000).unwrap();
        let b = analyse(&c, &[block(0.0, 100.0, 1000.0)], 10_000).unwrap();
        assert!((a.cycles - b.cycles).abs() < 1e-6);
        // A peak that fractures the crack before the residual strength critical size.
        let o = analyse(&c, &[block(0.0, 1500.0, 1.0)], 5).unwrap();
        assert_eq!(o.end, End::SpectrumFracture);
        assert!(!o.pass && !o.warnings.is_empty());
    }

    #[test]
    fn pass_needs_one_lifetime_and_a_quarter_inch() {
        let c = case("paris", "", "beta=1.0");
        // Critical half length 12.7 mm: surface length above 0.25 in.
        let short = analyse(&c, &[block(0.0, 100.0, 100.0)], 5).unwrap();
        assert!(short.growth_ok && short.length_ok && short.pass);
        let long = analyse(&c, &[block(0.0, 190.0, 1.0e8)], 5).unwrap();
        assert!(!long.growth_ok && long.length_ok && !long.pass);
        // A brittle case: critical half length below 0.125 in.
        let b = Case {
            toughness: 12.0,
            ..c
        };
        let o = analyse(&b, &[block(0.0, 10.0, 1.0)], 2).unwrap();
        assert!(o.growth_ok && !o.length_ok && !o.pass);
    }

    #[test]
    fn surface_flaw_breakthrough() {
        let make = |t: f64| {
            parse_case(&format!(
                "[material]\nname=\"s\"\nsource=\"t\"\nk_unit=\"MPa*sqrt(m)\"\ngrowth_unit=\"m/cycle\"\nlaw=\"paris\"\nc=1e-11\nm=3.0\ntoughness_kc=40.0\nyield_mpa=450.0\n[crack]\ntype=\"surface\"\na_over_c=1.0\nthickness_mm={t}\nresidual_stress_mpa=200.0\nbeta=0.7\n"
            ))
            .unwrap()
        };
        let o = analyse(&make(4.0), &[block(0.0, 150.0, 1.0e8)], 5).unwrap();
        assert_eq!(o.end, End::Breakthrough);
        assert!(!o.growth_ok && o.length_ok && !o.pass);
        assert!(o.critical_a_m.is_none() && o.mode.contains("mixed"));
        // Too thin to show 0.25 in of surface length.
        let o = analyse(&make(2.0), &[block(0.0, 150.0, 1.0)], 2).unwrap();
        assert!(!o.length_ok);
    }

    #[test]
    fn input_rules() {
        let base = "[material]\nname=\"s\"\nsource=\"t\"\nk_unit=\"MPa*sqrt(m)\"\ngrowth_unit=\"m/cycle\"\nlaw=\"paris\"\nc=1e-11\nm=3.0\ntoughness_kc=40.0\nyield_mpa=450.0\n[crack]\ntype=\"edge\"\nresidual_stress_mpa=200.0\nbeta=1.0\n";
        assert!(parse_case(base).is_ok());
        for bad in [
            base.replace("beta=1.0", "beta=1.0\ninitial_flaw_in=0.009"),
            base.replace("growth_unit=\"m/cycle\"", "growth_unit=\"in/cycle\""),
            base.replace("source=\"t\"", "source=\" \""),
            base.replace("=200.0", "=500.0"),
            base.replace(
                "beta=1.0",
                "[crack.beta_table]\na_mm=[1.0,2.0]\nbeta=[1.0,1.0]",
            ),
        ] {
            assert!(parse_case(&bad).is_err(), "{bad}");
        }
        // A table that ends before the critical size is refused, not extrapolated.
        let short = parse_case(&base.replace(
            "beta=1.0",
            "[crack.beta_table]\na_mm=[0.2,2.0]\nbeta=[1.0,1.0]",
        ))
        .unwrap();
        assert!(analyse(&short, &[block(0.0, 100.0, 1.0)], 1).is_err());
    }

    #[test]
    fn sequence_becomes_cycles_in_order() {
        let s = sequence_spectrum("flight,event,nz\n1,1,3\n3,1,-1\n", 50.0, Some(-20.0)).unwrap();
        let v: Vec<(f64, f64)> = s.iter().map(|b| (b.min_mpa, b.max_mpa)).collect();
        assert_eq!(
            v,
            vec![
                (-20.0, 150.0),
                (50.0, 150.0),
                (-20.0, 50.0),
                (-20.0, 50.0),
                (-50.0, 50.0)
            ]
        );
    }
}
