//! MIL-A-8863C(AS) field roughness: 3.9 (Figure 1), 3.10.2 field take-off, 3.11.3.7 obstructions, 3.11.3.8 roll-out.
//!
//! Figure 1 (printed p. 6, read from the page image) bounds the bump height `H` of a one-minus-cosine contour
//! `z = H/2 (1 - cos(2 pi x / L))` by wavelength `L`, per field class, with `L` in feet and `H` in inches:
//! `H1 = 0.01765 L + 32.35` (150 <= L <= 1000), `H2 = 0.2067 L + 4` (0 <= L <= 150), `H3 = 0.0480 L + 2`, `H4 = 0.01 L`.
//! Paved runways lie below `H4`, semi-prepared fields between `H4` and `H3`, unprepared fields between `H3` and the upper
//! boundary (`H2` then `H1`). 3.9 assigns the classes to airplane types (CB, LB, LBT, STOL, SKI).
//!
//! The specification does not say how a contour turns into gear loads. ALDER offers a **user-driven estimate**, labelled as such:
//! one linear quarter-car per leg (sprung share of the static load, the leg's unsprung mass, and **your** tire stiffness, strut
//! stiffness and damping), driven by the contour at each speed, over wavelengths from 2 to 1000 ft. No rigid-body pitch, heave or roll coupling and no bottoming
//! stops. Without those inputs only the geometry tables are produced.
//!
//! 3.11.3.7.2 steps and holes (2 in on semi-prepared, 4 in on unprepared fields) and 3.11.3.7.3 carrier deck obstructions (1-5/8 in
//! cable, 1-1/4 in cover plate) are run as ideal steps of that height (the 1/2 inch edge radius is neglected, conservative).
//! 3.11.3.8 skew: path at an angle psi from the normal to the crest lines (psi = 0 crosses the crests squarely). The printed text says
//! "angles up to 45 degrees ... between the path of the airplane and the lateral axis of the contour"; ALDER reads the 45 degrees as
//! the skew from the square crossing, which is an assumption.

use crate::contract::{Contract, GearLeg, GearType, Issue, Severity};
use crate::loading::full_load_first;
use crate::units::G0;

const FT: f64 = 0.3048;
const IN: f64 = 0.0254;

/// Shortest and longest wavelength of the continuous undulations swept, ft. Figure 1 draws the bounds from 0; ALDER stops at the
/// 2 ft that 3.11.3.7.1 prints as the shortest (single) contour, and at the end of Figure 1.
pub const WAVELENGTH_MIN_FT: f64 = 2.0;
pub const WAVELENGTH_MAX_FT: f64 = 1000.0;
/// Number of wavelengths in equal ratios (6.5 %) between them, so that a wheel resonance is not stepped over.
const WAVELENGTHS: usize = 100;
/// Round wavelengths swept as well, ft; 150 ft is the corner between H2 and H1 of Figure 1.
const ROUND_FT: [f64; 9] = [20.0, 40.0, 70.0, 100.0, 150.0, 250.0, 400.0, 700.0, 1000.0];

/// The log-spaced wavelengths (every `stride`-th of them) and the round ones, ascending.
fn sweep_wavelengths_ft(stride: usize) -> Vec<f64> {
    let ratio = WAVELENGTH_MAX_FT / WAVELENGTH_MIN_FT;
    let mut out: Vec<f64> = (0..WAVELENGTHS - 1)
        .step_by(stride)
        .map(|i| WAVELENGTH_MIN_FT * ratio.powf(i as f64 / (WAVELENGTHS - 1) as f64))
        .chain(ROUND_FT)
        .collect();
    out.sort_by(f64::total_cmp);
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldClass {
    Paved,
    SemiPrepared,
    Unprepared,
}

impl FieldClass {
    pub fn name(self) -> &'static str {
        match self {
            FieldClass::Paved => "paved runway",
            FieldClass::SemiPrepared => "semi-prepared field",
            FieldClass::Unprepared => "unprepared field",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AirplaneType {
    Cb,
    Lb,
    Lbt,
    Stol,
    Ski,
}

impl AirplaneType {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "cb" => Self::Cb,
            "lb" => Self::Lb,
            "lbt" => Self::Lbt,
            "stol" => Self::Stol,
            "ski" => Self::Ski,
            _ => return None,
        })
    }

    /// 3.9 a to d: classes required of each airplane type.
    pub fn classes(self) -> Vec<FieldClass> {
        match self {
            Self::Cb => vec![FieldClass::Paved, FieldClass::SemiPrepared],
            Self::Lb | Self::Lbt => vec![FieldClass::Paved],
            Self::Stol => vec![
                FieldClass::Paved,
                FieldClass::SemiPrepared,
                FieldClass::Unprepared,
            ],
            Self::Ski => vec![FieldClass::SemiPrepared],
        }
    }
}

/// Figure 1 bump height bounds in inches `(lower, upper)` at wavelength `l_ft` (feet, 0 to 1000).
pub fn height_bounds_in(class: FieldClass, l_ft: f64) -> (f64, f64) {
    let h1 = 0.01765 * l_ft + 32.35;
    let h2 = 0.2067 * l_ft + 4.0;
    let h3 = 0.0480 * l_ft + 2.0;
    let h4 = 0.01 * l_ft;
    match class {
        FieldClass::Paved => (0.0, h4),
        FieldClass::SemiPrepared => (h4, h3),
        FieldClass::Unprepared => (h3, if l_ft <= 150.0 { h2 } else { h1 }),
    }
}

#[derive(Clone, Debug, Default)]
pub struct FieldInput {
    pub airplane_type: Option<AirplaneType>,
    /// Highest ground speed swept, m/s (take-off or landing roll-out).
    pub max_speed_ms: Option<f64>,
    pub tire_k_npm: Option<f64>,
    pub strut_k_npm: Option<f64>,
    pub strut_c_nspm: Option<f64>,
    /// Compression stroking time, s: the longest single contour of 3.11.3.7.1 is speed times this.
    pub stroke_time_s: Option<f64>,
    /// Skew angles for 3.11.3.8; default 0 and 45 degrees.
    pub skews_deg: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoughnessRow {
    pub class: FieldClass,
    pub wavelength_m: f64,
    pub height_lo_m: f64,
    pub height_hi_m: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    pub clause: String,
    pub case: String,
    pub leg: String,
    pub speed_ms: f64,
    pub wavelength_m: f64,
    pub height_m: f64,
    pub skew_deg: f64,
    pub static_n: f64,
    pub peak_tire_n: f64,
    /// Strut compression already used in the static position, from full extension.
    pub static_stroke_m: f64,
    /// Largest strut compression beyond the static position over all runs of this clause, case, leg and skew angle; it need not
    /// come from the speed and wavelength of the peak tire force.
    pub peak_stroke_m: f64,
    /// Lift-off in the run of the peak tire force.
    pub liftoff: bool,
    /// `static_stroke_m + peak_stroke_m` is more than the leg's stroke.
    pub over_stroke: bool,
}

impl Response {
    /// Peak tire force over the static load.
    pub fn ratio(&self) -> f64 {
        self.peak_tire_n / self.static_n
    }

    /// Lift-off and stroke flags as text.
    pub fn note(&self) -> String {
        let mut note = String::new();
        if self.liftoff {
            note.push_str("tire lifts off; ");
        }
        if self.over_stroke {
            note.push_str("exceeds stroke");
        }
        note
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MilField {
    pub roughness: Vec<RoughnessRow>,
    pub responses: Vec<Response>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn warn(path: &str, msg: impl Into<String>, act: impl Into<String>) -> Issue {
    Issue {
        severity: Severity::Warning,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

/// Quarter-car parameters of one leg.
#[derive(Clone, Copy, Debug)]
pub struct QuarterCar {
    pub ms: f64,
    pub mu: f64,
    pub kt: f64,
    pub ks: f64,
    pub cs: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peak {
    pub tire_n: f64,
    pub stroke_m: f64,
    pub liftoff: bool,
}

impl QuarterCar {
    fn f_max(&self) -> f64 {
        ((self.kt + self.ks) / self.mu).sqrt() / (2.0 * std::f64::consts::PI)
    }

    /// Peak tire force and strut compression for a road input `road(t)` (m, up positive) over `duration` seconds.
    /// Deflections are measured from static equilibrium; the tire cannot pull (force floors at zero).
    pub fn simulate(&self, road: &dyn Fn(f64) -> f64, duration: f64) -> Peak {
        self.simulate_step(road, duration, f64::INFINITY)
    }

    /// [`Self::simulate`] with a time step no longer than `max_dt` seconds.
    fn simulate_step(&self, road: &dyn Fn(f64) -> f64, duration: f64, max_dt: f64) -> Peak {
        crate::cancel::checkpoint();
        let dt = (1.0 / (40.0 * self.f_max())).min(2e-3).min(max_dt);
        let g = G0;
        let d0 = (self.ms + self.mu) * g / self.kt;
        let force = |zs: f64, zu: f64, vs: f64, vu: f64, t: f64| {
            let c = zu - zs;
            let fs = self.ms * g + self.ks * c + self.cs * (vu - vs);
            let delta = d0 + road(t) - zu;
            let ft = (self.kt * delta).max(0.0);
            (fs, ft)
        };
        // state: zs, zu, vs, vu
        let deriv = |s: [f64; 4], t: f64| -> [f64; 4] {
            let (fs, ft) = force(s[0], s[1], s[2], s[3], t);
            [
                s[2],
                s[3],
                (fs - self.ms * g) / self.ms,
                (ft - fs - self.mu * g) / self.mu,
            ]
        };
        let mut s = [0.0_f64; 4];
        let mut t = 0.0;
        let mut peak = Peak {
            tire_n: (self.ms + self.mu) * g,
            stroke_m: 0.0,
            liftoff: false,
        };
        while t < duration {
            let k1 = deriv(s, t);
            let k2 = deriv(add(s, k1, dt / 2.0), t + dt / 2.0);
            let k3 = deriv(add(s, k2, dt / 2.0), t + dt / 2.0);
            let k4 = deriv(add(s, k3, dt), t + dt);
            for i in 0..4 {
                s[i] += dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
            }
            t += dt;
            let (_, ft) = force(s[0], s[1], s[2], s[3], t);
            peak.tire_n = peak.tire_n.max(ft);
            peak.stroke_m = peak.stroke_m.max(s[1] - s[0]);
            if ft <= 0.0 {
                peak.liftoff = true;
            }
        }
        peak
    }
}

fn add(s: [f64; 4], k: [f64; 4], h: f64) -> [f64; 4] {
    [
        s[0] + h * k[0],
        s[1] + h * k[1],
        s[2] + h * k[2],
        s[3] + h * k[3],
    ]
}

/// One-minus-cosine contour of height `h` and wavelength `l` at contour coordinate `xi` (continuous undulation).
fn cosine(h: f64, l: f64, xi: f64) -> f64 {
    0.5 * h * (1.0 - (2.0 * std::f64::consts::PI * xi / l).cos())
}

/// A single contour: one cycle on `0 <= xi <= l`, zero elsewhere.
fn single(h: f64, l: f64, xi: f64) -> f64 {
    if (0.0..=l).contains(&xi) {
        cosine(h, l, xi)
    } else {
        0.0
    }
}

/// Lengths (m) of the 3.11.3.7.1 single contours when the airplane travels `max_m` during the compression stroke:
/// the printed minimum 2 ft, 5 and 10 ft, the longer wavelengths of `lengths_ft` and the printed maximum `max_m`
/// (capped at the 1,000 ft of Figure 1). Empty when `max_m` is below 2 ft.
fn single_lengths_m(max_m: f64, lengths_ft: &[f64]) -> Vec<f64> {
    let max_ft = (max_m / FT).min(1000.0);
    if max_ft < 2.0 {
        return Vec::new();
    }
    let mut out: Vec<f64> = [2.0, 5.0, 10.0]
        .iter()
        .chain(lengths_ft)
        .filter(|&&l| l < max_ft)
        .map(|l| l * FT)
        .collect();
    out.push(max_ft * FT);
    out
}

struct Share {
    leg: GearLeg,
    static_n: f64,
}

/// Strut compression in the static position, from full extension: the leg's `static_deflection_m` less the tire's, else the
/// linear strut spring `ks` without preload carrying the sprung weight `ms`.
pub(crate) fn static_stroke_m(
    leg: &GearLeg,
    static_n: f64,
    ms: f64,
    kt: f64,
    ks: f64,
) -> (f64, bool) {
    match leg.static_deflection_m.map(|d| d - static_n / kt) {
        Some(x) if x > 0.0 => (x, true),
        _ => (ms * G0 / ks, false),
    }
}

fn shares(c: &Contract) -> Result<Vec<Share>, Vec<Issue>> {
    let base = crate::milspec_ground::compute(c, None)?;
    let _ = base;
    let gear = c.gear.as_ref().expect("checked by milspec_ground");
    let cond = full_load_first(c).into_iter().next().expect("checked");
    let cgx = cond.cg_m[0];
    let w = cond.mass_kg * G0;
    let (aux, mains): (Vec<_>, Vec<_>) = match gear.kind {
        GearType::Tricycle => gear.legs.iter().partition(|l| l.position_m[0] < cgx),
        GearType::Taildragger => gear.legs.iter().partition(|l| l.position_m[0] > cgx),
        _ => (Vec::new(), gear.legs.iter().collect()),
    };
    let nm = mains.len() as f64;
    let xm = mains.iter().map(|l| l.position_m[0]).sum::<f64>() / nm;
    let (vr, vf) = match aux.first() {
        Some(f) => {
            let d = (f.position_m[0] - xm).abs();
            ((f.position_m[0] - cgx).abs() / d, (xm - cgx).abs() / d)
        }
        None => (1.0, 0.0),
    };
    let mut out = Vec::new();
    for m in &mains {
        out.push(Share {
            leg: (*m).clone(),
            static_n: w * vr / nm,
        });
    }
    for a in &aux {
        out.push(Share {
            leg: (*a).clone(),
            static_n: w * vf,
        });
    }
    Ok(out)
}

pub fn compute(c: &Contract, inp: &FieldInput) -> Result<MilField, Vec<Issue>> {
    let mut issues = Vec::new();
    let mut assumptions = vec![
        "Navy (AS) version of MIL-A-8863C. Figure 1 read from the page image (printed p. 6)."
            .to_string(),
    ];
    let classes = match inp.airplane_type {
        Some(t) => t.classes(),
        None => {
            issues.push(warn(
                "--type",
                "no airplane type given: all three field classes of Figure 1 are listed",
                "Pass --type cb|lb|lbt|stol|ski to apply the 3.9 assignment.",
            ));
            vec![
                FieldClass::Paved,
                FieldClass::SemiPrepared,
                FieldClass::Unprepared,
            ]
        }
    };
    let mut roughness = Vec::new();
    for &class in &classes {
        for l_ft in [
            10.0, 25.0, 50.0, 75.0, 100.0, 150.0, 200.0, 300.0, 400.0, 500.0, 600.0, 800.0, 1000.0,
        ] {
            let (lo, hi) = height_bounds_in(class, l_ft);
            roughness.push(RoughnessRow {
                class,
                wavelength_m: l_ft * FT,
                height_lo_m: lo * IN,
                height_hi_m: hi * IN,
            });
        }
    }
    let mut responses = Vec::new();
    let have = (inp.tire_k_npm, inp.strut_k_npm, inp.max_speed_ms);
    if let (Some(kt), Some(ks), Some(vmax)) = have {
        let sh = shares(c)?;
        let cs_given = inp.strut_c_nspm;
        if cs_given.is_none() {
            assumptions.push("No --strut-c-nspm: the strut is undamped, which overstates the response near resonance.".into());
        }
        if inp.stroke_time_s.is_none() {
            assumptions
                .push("3.11.3.7.1 single contours need --stroke-time-s; not computed.".into());
        }
        let skews = if inp.skews_deg.is_empty() {
            vec![0.0, 45.0]
        } else {
            inp.skews_deg.clone()
        };
        let speeds: Vec<f64> = (1..=8).map(|i| vmax * i as f64 / 8.0).collect();
        let lengths_ft = sweep_wavelengths_ft(1);
        // Single contours pass once and have no sharp resonance: every third wavelength is enough.
        let single_ft = sweep_wavelengths_ft(3);
        // Legs with the same data (the two mains) have the same responses.
        let mut done: Vec<([f64; 5], Vec<Response>)> = Vec::new();
        for s in &sh {
            let mu = s.leg.unsprung_mass_kg.unwrap_or_else(|| {
                issues.push(warn(
                    &format!("gear.legs.{}.unsprung_mass_kg", s.leg.name),
                    "no unsprung mass: 3 % of the static leg mass is used",
                    "Give the leg's unsprung mass in the contract.",
                ));
                0.03 * s.static_n / G0
            });
            let ms = (s.static_n / G0 - mu).max(0.1 * mu);
            let qc = QuarterCar {
                ms,
                mu,
                kt,
                ks,
                cs: cs_given.unwrap_or(0.0),
            };
            // A stiffness or mass with the wrong unit gives a time step the simulation cannot run.
            if !(qc.ms > 0.0 && qc.mu > 0.0 && qc.ks > 0.0 && qc.kt > 0.0 && qc.f_max() <= 1000.0) {
                return Err(vec![Issue {
                    severity: Severity::Error,
                    path: format!("gear.legs.{}", s.leg.name),
                    message: format!(
                        "tire and strut stiffness over the unsprung mass {:.3} kg give no usable wheel frequency (limit 1000 Hz)",
                        qc.mu
                    ),
                    action: "Give --tire-k-npm and --strut-k-npm in N/m and unsprung_mass_kg in kg."
                        .into(),
                }]);
            }
            let stroke = s.leg.stroke_m;
            let (static_stroke, from_leg) = static_stroke_m(&s.leg, s.static_n, qc.ms, kt, ks);
            if s.leg.static_deflection_m.is_some() && !from_leg {
                issues.push(warn(
                    &format!("gear.legs.{}.static_deflection_m", s.leg.name),
                    "not above the tire's static deflection (static load over --tire-k-npm): the static strut compression is taken from --strut-k-npm",
                    "Check static_deflection_m (shock absorber plus tire) and --tire-k-npm.",
                ));
            }
            if static_stroke >= stroke {
                issues.push(warn(
                    &format!("gear.legs.{}.stroke_m", s.leg.name),
                    format!(
                        "the static position already uses {static_stroke:.3} m of the {stroke:.3} m stroke, so every response is marked \"exceeds stroke\""
                    ),
                    "Give the leg's static_deflection_m, or check --strut-k-npm (a linear spring from full extension, without preload).",
                ));
            }
            let key = [qc.ms, qc.mu, s.static_n, stroke, static_stroke];
            if let Some((_, same)) = done.iter().find(|(k, _)| *k == key) {
                responses.extend(same.iter().map(|r| Response {
                    leg: s.leg.name.clone(),
                    ..r.clone()
                }));
                continue;
            }
            let mut worst: std::collections::BTreeMap<(String, i64), Response> = Default::default();
            let mut record = |clause: &str, case: &str, key: i64, mut r: Response| {
                let k = (format!("{clause}|{case}"), key);
                if let Some(w) = worst.get_mut(&k) {
                    let most = r.peak_stroke_m.max(w.peak_stroke_m);
                    if r.peak_tire_n <= w.peak_tire_n {
                        r = w.clone();
                    }
                    r.peak_stroke_m = most;
                }
                r.over_stroke = static_stroke + r.peak_stroke_m > stroke;
                worst.insert(k, r);
            };
            for &class in &classes {
                for &l_ft in &lengths_ft {
                    let (_, hi_in) = height_bounds_in(class, l_ft);
                    let (l, h) = (l_ft * FT, hi_in * IN);
                    for &v in &speeds {
                        for &psi_deg in &skews {
                            let psi = psi_deg.to_radians();
                            // The run starts at rest where the contour leaves the level ground. The legs are independent,
                            // so where each one sits on the airplane only delays its response and does not enter.
                            let road = |t: f64| cosine(h, l, v * t * psi.cos());
                            let dur = (4.0 * l / (v * psi.cos())).min(30.0);
                            // At least 50 steps across a wavelength: short ones pass in milliseconds.
                            let p = qc.simulate_step(&road, dur, l / (v * psi.cos()) / 50.0);
                            let r = Response {
                                clause: "3.9, 3.10.2, 3.11.3.8".into(),
                                case: format!("continuous undulations, {}", class.name()),
                                leg: s.leg.name.clone(),
                                speed_ms: v,
                                wavelength_m: l,
                                height_m: h,
                                skew_deg: psi_deg,
                                static_n: s.static_n,
                                peak_tire_n: p.tire_n,
                                static_stroke_m: static_stroke,
                                peak_stroke_m: p.stroke_m,
                                liftoff: p.liftoff,
                                over_stroke: false,
                            };
                            record(
                                &r.clause.clone(),
                                &r.case.clone(),
                                (psi_deg * 10.0) as i64,
                                r,
                            );
                        }
                    }
                }
            }
            // 3.11.3.7.1 single contour: 2 ft up to speed x stroking time, within the Figure 1 wavelengths.
            if let Some(ts) = inp.stroke_time_s {
                for &class in &classes {
                    for &v in &speeds {
                        for l in single_lengths_m(v * ts, &single_ft) {
                            let (_, hi_in) = height_bounds_in(class, l / FT);
                            let h = hi_in * IN;
                            let road = |t: f64| single(h, l, v * t);
                            // A short contour passes in milliseconds: keep at least 50 steps across it.
                            let p = qc.simulate_step(&road, l / v + 1.0, l / v / 50.0);
                            let r = Response {
                                clause: "3.11.3.7.1".into(),
                                case: format!("single contour, {}", class.name()),
                                leg: s.leg.name.clone(),
                                speed_ms: v,
                                wavelength_m: l,
                                height_m: h,
                                skew_deg: 0.0,
                                static_n: s.static_n,
                                peak_tire_n: p.tire_n,
                                static_stroke_m: static_stroke,
                                peak_stroke_m: p.stroke_m,
                                liftoff: p.liftoff,
                                over_stroke: false,
                            };
                            record(&r.clause.clone(), &r.case.clone(), 0, r);
                        }
                    }
                }
            }
            // Steps, holes and deck obstructions: ideal steps.
            let mut obst: Vec<(&str, String, f64, bool)> = Vec::new();
            for &class in &classes {
                let h = match class {
                    FieldClass::SemiPrepared => Some(2.0 * IN),
                    FieldClass::Unprepared => Some(4.0 * IN),
                    FieldClass::Paved => None,
                };
                if let Some(h) = h {
                    obst.push(("3.11.3.7.2", format!("step up, {}", class.name()), h, true));
                    obst.push(("3.11.3.7.2", format!("hole, {}", class.name()), h, false));
                }
            }
            if inp
                .airplane_type
                .is_none_or(|t| matches!(t, AirplaneType::Cb | AirplaneType::Stol))
            {
                obst.push((
                    "3.11.3.7.3",
                    "arresting cable, 1-5/8 in".into(),
                    1.625 * IN,
                    true,
                ));
                obst.push((
                    "3.11.3.7.3",
                    "guide light cover plate, 1-1/4 in".into(),
                    1.25 * IN,
                    true,
                ));
            }
            for (clause, case, h, up) in obst {
                let sign = if up { 1.0 } else { -1.0 };
                let road = move |_t: f64| sign * h;
                let p = qc.simulate(&road, 2.0);
                let r = Response {
                    clause: clause.into(),
                    case: case.clone(),
                    leg: s.leg.name.clone(),
                    speed_ms: f64::NAN,
                    wavelength_m: f64::INFINITY,
                    height_m: h,
                    skew_deg: 0.0,
                    static_n: s.static_n,
                    peak_tire_n: p.tire_n,
                    static_stroke_m: static_stroke,
                    peak_stroke_m: p.stroke_m,
                    liftoff: p.liftoff,
                    over_stroke: false,
                };
                record(clause, &case, 0, r);
            }
            let rows: Vec<Response> = worst.into_values().collect();
            responses.extend(rows.iter().cloned());
            done.push((key, rows));
        }
        assumptions.push("Per-leg linear quarter-car (static share, leg unsprung mass, your tire and strut stiffness): no pitch, heave or roll coupling, no bottoming stops. It is an estimate, not a method printed in the specification. Steps, holes and obstructions are ideal instantaneous steps held for 2 s (speed does not enter): the tire sees kt x height at once, with no enveloping of the edge, so these values are conservative.".into());
        assumptions.push("The worst response is listed over wavelengths of Figure 1 from 2 to 1000 ft, at most 6.5 % apart (single contours of 3.11.3.7.1, which pass once: 2 ft up to speed times stroking time, about 21 % apart), at the upper height bound of each class, 8 speeds up to --max-speed-ms and the skew angles. 3.9 asks for all combinations of heights and lengths: only the upper height is run. Figure 1 goes down to 0 ft; 2 ft is ALDER's floor, and for a light leg the shortest wavelengths can govern (the tire is a point contact, which overstates them).".into());
        assumptions.push("Each continuous run is 4 wavelengths long (at most 30 s). The specification gives no number: a longer traverse at one speed can build up a higher peak (up to about a third higher in ALDER's examples, unprepared fields).".into());
        if cs_given.is_none_or(|c| c <= 0.0) {
            assumptions.push("Undamped resonances are sharper than the sweep: a denser one can find peaks some 15 % higher. Give --strut-c-nspm.".into());
        }
        assumptions.push("\"Exceeds stroke\": the static strut compression from full extension (the leg's static_deflection_m less static load over --tire-k-npm; without it the sprung weight over --strut-k-npm, a linear spring without preload) plus the largest compression beyond the static position, against stroke_m.".into());
    } else {
        issues.push(warn(
            "--tire-k-npm",
            "no gear response computed: it needs a tire stiffness, strut stiffness and maximum speed",
            "Pass --tire-k-npm, --strut-k-npm (N/m) and --max-speed-ms, and if known --strut-c-nspm and --stroke-time-s.",
        ));
    }
    assumptions.push("Soil bearing strength (CBR 2 to 10 unprepared, 10 to infinity semi-prepared) changes the rolling resistance and tire sinkage; ALDER does not model it. The obstruction CBR is infinite (3.11.3.7).".into());
    Ok(MilField {
        roughness,
        responses,
        assumptions,
        issues,
    })
}
