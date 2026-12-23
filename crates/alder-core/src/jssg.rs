//! JSSG-2006 (Aircraft Structures, 1998): the program-specific blanks of the structures section, as a record plus the few
//! computations the clause guidance supports.
//!
//! JSSG-2006 is a template. Its requirement text (read from the page images, printed pp. 6 to 30 and Appendix A pp. 126
//! to 131) leaves the values blank for the procuring activity, so ALDER holds no JSSG numbers. This module takes the
//! values *you* were given for the blanks, labels each one `user-supplied`, lists the blanks you left empty as
//! `unfilled`, and computes:
//!
//! * 3.2.5 design weights (operating weight plus the stated increment) and 3.2.9.1 to 3.2.9.5 load factors, with the
//!   Appendix A guidance check that the normal-weight and maximum-weight `n * W` products are about equal (the guidance
//!   says "if practical", so a mismatch is a note, not an error), and the 3.2.9.5 post-failure limit as a load factor.
//! * 3.2.10.3 landing touchdown attitudes: the roll, yaw, pitch and sink-speed extremes you gave, combined on an ellipsoid.
//!   The clause says the combinations are "based on a joint probability within an ellipsoid"; it prints no combination
//!   rule. ALDER lists the six axis extremes and the eight corner points at `1/sqrt(3)` of each axis, which lie on the same
//!   ellipsoid. That choice is an ALDER assumption. Each point is paired with the mean sink speed and with the design
//!   (mean plus) sink speed, as the guidance asks for sink speeds associated with the attitudes to be combined.
//! * The Appendix A guidance for the yaw angle (the angle that keeps the flight path on the runway centreline in the
//!   maximum crosswind, wings level, no flare): `asin(V_crosswind / V_approach)`. This is an ESTIMATE from the velocity
//!   triangle; your yaw angle is warned about if smaller. The roll-angle guidance needs aerodynamics ALDER does not have.
//!
//! Not computed: every other blank (flight and ground maneuvers 3.4.1 and 3.4.2, turbulence, system failures 3.2.22,
//! pressurization): they hold program text, and the values go to the matching ALDER command through its own inputs.

use crate::contract::{Issue, Severity};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// Program name, copied to the record.
    #[serde(default)]
    pub program: String,
    #[serde(default)]
    pub weights: Weights,
    #[serde(default)]
    pub load_factors: LoadFactors,
    #[serde(default)]
    pub landing: Landing,
}

/// 3.2.5 design weights in kg: the operating weight and the increments the program states (each `operating + increment`).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Weights {
    pub operating_kg: Option<f64>,
    /// 3.2.5.4 basic flight design gross weight (kg, total).
    pub basic_flight_kg: Option<f64>,
    /// 3.2.5.5 maximum flight weight (kg, total).
    pub max_flight_kg: Option<f64>,
    /// 3.2.5.10 gear jacking increment over operating weight (kg).
    pub gear_jacking_increment_kg: Option<f64>,
    /// 3.2.5.11 airframe jacking increment (kg).
    pub airframe_jacking_increment_kg: Option<f64>,
    /// 3.2.5.12 hoisting increment (kg).
    pub hoisting_increment_kg: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    pub max: f64,
    pub min: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LoadFactors {
    /// 3.2.9.1 at the basic flight design gross weight.
    pub basic: Option<Pair>,
    /// 3.2.9.2 at the maximum flight weight.
    pub max_weight: Option<Pair>,
    /// 3.2.9.3 take-off, approach and landing.
    pub takeoff_landing: Option<Pair>,
    /// 3.2.9.4 high-drag configuration.
    pub high_drag: Option<Pair>,
    /// 3.2.9.5 fraction of structural design limit loads allowed after a detectable failure (0 to 1).
    pub post_failure_fraction: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Landing {
    /// 3.2.10.3 a: roll extremes, degrees (both given as positive magnitudes).
    pub roll_plus_deg: Option<f64>,
    pub roll_minus_deg: Option<f64>,
    pub yaw_plus_deg: Option<f64>,
    pub yaw_minus_deg: Option<f64>,
    /// 3.2.10.3 c: mean pitch attitude and the excursions from it, degrees.
    pub pitch_mean_deg: Option<f64>,
    pub pitch_plus_deg: Option<f64>,
    pub pitch_minus_deg: Option<f64>,
    /// 3.2.10.3 d: mean sink speed and the excursions from it, m/s.
    pub sink_mean_mps: Option<f64>,
    pub sink_plus_mps: Option<f64>,
    pub sink_minus_mps: Option<f64>,
    /// Maximum crosswind component and approach speed (m/s) for the yaw guidance check.
    pub crosswind_mps: Option<f64>,
    pub approach_mps: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub clause: String,
    pub item: String,
    pub value: String,
    /// `user-supplied`, `computed` or `estimated`.
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LandingPoint {
    pub label: String,
    pub roll_deg: f64,
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub sink_mps: f64,
    pub sink_kind: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub program: String,
    pub entries: Vec<Entry>,
    pub unfilled: Vec<String>,
    pub landing_points: Vec<LandingPoint>,
    #[serde(skip)]
    pub issues: Vec<Issue>,
    /// The issues as text, for the JSON record.
    pub messages: Vec<String>,
    pub assumptions: Vec<String>,
}

fn issue(sev: Severity, path: &str, msg: String, act: &str) -> Issue {
    Issue {
        severity: sev,
        path: path.into(),
        message: msg,
        action: act.into(),
    }
}

/// Parse a program specification file (TOML).
pub fn parse(text: &str) -> Result<Spec, String> {
    crate::input::check_toml(text)?;
    let spec: Spec = toml::from_str(text)
        .map_err(|e| format!("could not read the JSSG-2006 program file: {e}"))?;
    let w = &spec.weights;
    for (name, x) in [
        ("operating_kg", w.operating_kg),
        ("basic_flight_kg", w.basic_flight_kg),
        ("max_flight_kg", w.max_flight_kg),
    ] {
        if x.is_some_and(|x| x <= 0.0) {
            return Err(format!(
                "weights.{name} must be above 0 kg. Give the weight, or leave it out."
            ));
        }
    }
    for (name, x) in [
        ("gear_jacking_increment_kg", w.gear_jacking_increment_kg),
        (
            "airframe_jacking_increment_kg",
            w.airframe_jacking_increment_kg,
        ),
        ("hoisting_increment_kg", w.hoisting_increment_kg),
    ] {
        if x.is_some_and(|x| x < 0.0) {
            return Err(format!(
                "weights.{name} cannot be negative. Give the increment over the operating weight in kg."
            ));
        }
    }
    Ok(spec)
}

struct Rec {
    entries: Vec<Entry>,
    unfilled: Vec<String>,
    issues: Vec<Issue>,
}

impl Rec {
    fn put(&mut self, clause: &str, item: &str, value: String, source: &str) {
        self.entries.push(Entry {
            clause: clause.into(),
            item: item.into(),
            value,
            source: source.into(),
        });
    }
    fn opt(&mut self, clause: &str, item: &str, v: Option<f64>, unit: &str) {
        match v {
            Some(x) => self.put(clause, item, format!("{x} {unit}"), "user-supplied"),
            None => self.unfilled.push(format!("{clause} {item}")),
        }
    }
    fn pair(&mut self, clause: &str, item: &str, p: &Option<Pair>) {
        match p {
            Some(p) => {
                self.put(
                    clause,
                    item,
                    format!("max {} g, min {} g", p.max, p.min),
                    "user-supplied",
                );
                if p.max <= 0.0 || p.min >= p.max {
                    self.issues.push(issue(
                        Severity::Error,
                        &format!("load_factors/{clause}"),
                        format!("{item}: the maximum load factor {} must be above the minimum {} and above zero", p.max, p.min),
                        "Enter the maximum and minimum limit load factors as printed in the program specification.",
                    ));
                }
            }
            None => self.unfilled.push(format!("{clause} {item}")),
        }
    }
}

/// Record the filled blanks and compute what the clause guidance supports.
pub fn compute(spec: &Spec) -> Report {
    let mut r = Rec {
        entries: vec![],
        unfilled: vec![],
        issues: vec![],
    };
    let mut assumptions = vec![];
    let w = &spec.weights;
    r.opt("3.2.5", "operating weight", w.operating_kg, "kg");
    r.opt(
        "3.2.5.4",
        "basic flight design gross weight",
        w.basic_flight_kg,
        "kg",
    );
    r.opt("3.2.5.5", "maximum flight weight", w.max_flight_kg, "kg");
    for (clause, item, inc) in [
        (
            "3.2.5.10",
            "maximum landing gear jacking weight",
            w.gear_jacking_increment_kg,
        ),
        (
            "3.2.5.11",
            "maximum airframe jacking weight",
            w.airframe_jacking_increment_kg,
        ),
        ("3.2.5.12", "hoisting weight", w.hoisting_increment_kg),
    ] {
        match (w.operating_kg, inc) {
            (Some(o), Some(i)) => {
                r.put(
                    clause,
                    &format!("{item} (operating weight plus increment {i} kg)"),
                    format!("{} kg", o + i),
                    "computed",
                );
            }
            (None, Some(_)) => r.issues.push(issue(
                Severity::Error,
                &format!("weights/{clause}"),
                format!("{item}: an increment needs the operating weight"),
                "Add weights.operating_kg.",
            )),
            _ => r.unfilled.push(format!("{clause} {item}")),
        }
    }
    if let (Some(b), Some(m)) = (w.basic_flight_kg, w.max_flight_kg) {
        if m < b {
            r.issues.push(issue(
                Severity::Error,
                "weights/3.2.5.5",
                format!("the maximum flight weight {m} kg is below the basic flight design gross weight {b} kg"),
                "Check both weights against the program specification.",
            ));
        }
    }

    let lf = &spec.load_factors;
    r.pair("3.2.9.1", "basic flight weight load factors", &lf.basic);
    r.pair(
        "3.2.9.2",
        "maximum flight weight load factors",
        &lf.max_weight,
    );
    r.pair(
        "3.2.9.3",
        "take-off, approach and landing load factors",
        &lf.takeoff_landing,
    );
    r.pair("3.2.9.4", "high-drag load factors", &lf.high_drag);
    if let (Some(a), Some(b), Some(wb), Some(wm)) = (
        &lf.basic,
        &lf.max_weight,
        w.basic_flight_kg,
        w.max_flight_kg,
    ) {
        let (pb, pm) = (a.max * wb, b.max * wm);
        r.put(
            "3.2.9.2",
            "n*W at basic and maximum weight (guidance: about equal if practical)",
            format!("{pb:.1} kg and {pm:.1} kg"),
            "computed",
        );
        if (pb - pm).abs() > 0.05 * pb.max(pm) {
            r.issues.push(issue(
                Severity::Warning,
                "load_factors/3.2.9.2",
                format!("the products n*W differ by more than 5 % ({pb:.0} and {pm:.0} kg); Appendix A guidance for 3.2.9 asks for about equal products"),
                "Confirm the two load factors are as the program specification states; JSSG-2006 asks for equal products only 'if practical'.",
            ));
        }
    }
    match lf.post_failure_fraction {
        Some(f) if (0.0..=1.0).contains(&f) && f > 0.0 => {
            r.put(
                "3.2.9.5",
                "load after a detectable failure",
                format!("{:.0} % of design limit loads", f * 100.0),
                "user-supplied",
            );
            if let Some(a) = &lf.basic {
                r.put(
                    "3.2.9.5",
                    "positive load factor after failure at basic weight, if the loads scale with n",
                    format!("{:.2} g", 1.0 + f * (a.max - 1.0)),
                    "estimated",
                );
                assumptions.push("3.2.9.5: the post-failure load factor assumes loads scale linearly with (n - 1) about 1 g; the clause limits loads, not load factor, so check the load distribution.".into());
            }
        }
        Some(f) => r.issues.push(issue(
            Severity::Error,
            "load_factors/3.2.9.5",
            format!("the post-failure fraction {f} must be above 0 and at most 1"),
            "Enter the fraction of design limit loads as a number such as 0.8.",
        )),
        None => r.unfilled.push("3.2.9.5 post-failure fraction".into()),
    }

    let l = &spec.landing;
    r.opt("3.2.10.3a", "roll angle, plus", l.roll_plus_deg, "deg");
    r.opt("3.2.10.3a", "roll angle, minus", l.roll_minus_deg, "deg");
    r.opt("3.2.10.3b", "yaw angle, plus", l.yaw_plus_deg, "deg");
    r.opt("3.2.10.3b", "yaw angle, minus", l.yaw_minus_deg, "deg");
    r.opt("3.2.10.3c", "pitch attitude mean", l.pitch_mean_deg, "deg");
    r.opt(
        "3.2.10.3c",
        "pitch attitude, mean plus",
        l.pitch_plus_deg,
        "deg",
    );
    r.opt(
        "3.2.10.3c",
        "pitch attitude, mean minus",
        l.pitch_minus_deg,
        "deg",
    );
    r.opt("3.2.10.3d", "sink speed mean", l.sink_mean_mps, "m/s");
    r.opt("3.2.10.3d", "sink speed, mean plus", l.sink_plus_mps, "m/s");
    r.opt(
        "3.2.10.3d",
        "sink speed, mean minus",
        l.sink_minus_mps,
        "m/s",
    );

    let mut points = vec![];
    if let (
        Some(rp),
        Some(rm),
        Some(yp),
        Some(ym),
        Some(pm),
        Some(pp),
        Some(pn),
        Some(sm),
        Some(sp),
    ) = (
        l.roll_plus_deg,
        l.roll_minus_deg,
        l.yaw_plus_deg,
        l.yaw_minus_deg,
        l.pitch_mean_deg,
        l.pitch_plus_deg,
        l.pitch_minus_deg,
        l.sink_mean_mps,
        l.sink_plus_mps,
    ) {
        for (n, v) in [
            ("roll plus", rp),
            ("roll minus", rm),
            ("yaw plus", yp),
            ("yaw minus", ym),
            ("pitch plus", pp),
            ("pitch minus", pn),
            ("sink plus", sp),
        ] {
            if v < 0.0 {
                r.issues.push(issue(
                    Severity::Error,
                    "landing",
                    format!("{n} is {v}: extremes are entered as positive magnitudes"),
                    "Enter the plus and minus extremes as positive numbers; the sign is the name of the field.",
                ));
            }
        }
        let k = 1.0 / 3f64.sqrt();
        let mut add = |label: String, fr: f64, fy: f64, fp: f64| {
            // fr, fy, fp in [-1, 1]: fraction of each axis extreme (positive picks the plus side).
            let pick = |f: f64, plus: f64, minus: f64| if f >= 0.0 { f * plus } else { f * minus };
            let roll = pick(fr, rp, rm);
            let yaw = pick(fy, yp, ym);
            let pitch = pm + pick(fp, pp, pn);
            for (kind, s) in [("mean", sm), ("design (mean plus)", sm + sp)] {
                points.push(LandingPoint {
                    label: label.clone(),
                    roll_deg: roll,
                    yaw_deg: yaw,
                    pitch_deg: pitch,
                    sink_mps: s,
                    sink_kind: kind.into(),
                });
            }
        };
        for (n, fr, fy, fp) in [
            ("roll +", 1.0, 0.0, 0.0),
            ("roll -", -1.0, 0.0, 0.0),
            ("yaw +", 0.0, 1.0, 0.0),
            ("yaw -", 0.0, -1.0, 0.0),
            ("pitch +", 0.0, 0.0, 1.0),
            ("pitch -", 0.0, 0.0, -1.0),
        ] {
            add(format!("axis extreme: {n}"), fr, fy, fp);
        }
        for sr in [1.0, -1.0] {
            for sy in [1.0, -1.0] {
                for sp_ in [1.0, -1.0] {
                    let s = |x: f64| if x > 0.0 { "+" } else { "-" };
                    add(
                        format!(
                            "ellipsoid corner: roll {} yaw {} pitch {}",
                            s(sr),
                            s(sy),
                            s(sp_)
                        ),
                        sr * k,
                        sy * k,
                        sp_ * k,
                    );
                }
            }
        }
        assumptions.push("3.2.10.3: the clause prints no rule for combining roll, yaw, pitch and sink speed beyond 'a joint probability within an ellipsoid'. ALDER lists the six axis extremes and the eight corners at 1/sqrt(3) of each axis (all on the same ellipsoid); that choice is an ALDER assumption. Use your program's own combinations if it states them.".into());
        assumptions.push("3.2.10.3: each attitude point is paired with the mean sink speed and the design (mean plus) sink speed. The mean-minus sink speed is recorded only; the guidance asks for sink speeds associated with the attitudes to be combined but gives no pairing.".into());
    } else {
        r.unfilled.push("3.2.10.3 landing attitude combinations (need every roll, yaw, pitch and sink value above except mean minus)".into());
    }

    if let (Some(vc), Some(va)) = (l.crosswind_mps, l.approach_mps) {
        if vc >= 0.0 && va > vc {
            let y = (vc / va).asin().to_degrees();
            r.put(
                "A.3.2.10.3",
                "yaw angle that holds the flight path on the runway centreline in the maximum crosswind (guidance minimum)",
                format!("{y:.2} deg"),
                "estimated",
            );
            assumptions.push("A.3.2.10.3: the crosswind yaw angle is asin(Vcrosswind / Vapproach), wings level, no flare or ground effect, taking the approach speed as the airspeed.".into());
            for (name, v) in [("plus", l.yaw_plus_deg), ("minus", l.yaw_minus_deg)] {
                if let Some(v) = v {
                    if v + 1e-9 < y {
                        r.issues.push(issue(
                            Severity::Warning,
                            "landing/3.2.10.3b",
                            format!("the yaw angle ({name}) {v} deg is below the {y:.2} deg the Appendix A guidance gives for this crosswind and approach speed"),
                            "Check the yaw extreme against the program specification; the guidance says it should be no less than the crosswind angle.",
                        ));
                    }
                }
            }
        } else {
            r.issues.push(issue(
                Severity::Error,
                "landing",
                "the approach speed must be above the crosswind component".into(),
                "Enter landing.approach_mps and landing.crosswind_mps in m/s.",
            ));
        }
    }
    assumptions.push(
        "Weights are masses in kg and load factors are in g; no force is computed here.".into(),
    );
    let messages = r
        .issues
        .iter()
        .map(|i| format!("{:?}: {} ({}). {}", i.severity, i.message, i.path, i.action))
        .collect();
    Report {
        messages,
        program: spec.program.clone(),
        entries: r.entries,
        unfilled: r.unfilled,
        landing_points: points,
        issues: r.issues,
        assumptions,
    }
}
