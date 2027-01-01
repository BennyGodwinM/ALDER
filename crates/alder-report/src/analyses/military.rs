//! MIL specification and JSSG-2006 commands.

use super::warnings;
use crate::num;
use crate::results::{Analysis, AnalysisGroup};
use alder_core::contract::{Issue, Severity};
use alder_core::ground::GroundCase;
use alder_core::milspec_check::Check;
use alder_core::milspec_fatigue::{self as fatigue, Band, Row};
use alder_core::milspec_field::MilField;
use alder_core::milspec_flutter::{BalanceLoads, Point, Result as FlutterRow};
use alder_core::milspec_gear::MilGear;
use alder_core::milspec_ground::{HandlingLoad, MilGround};
use alder_core::milspec_landing::SinkSpeed;
use alder_core::milspec_oei::OeiResult;
use alder_core::milspec_pitch::PitchResult;
use alder_core::milspec_spin::SpinResult;
use alder_core::milspec_supp::{Barricade, FreeFlight, Servicing};
use alder_core::tail::TailCase;

/// Command-line flags of the military commands and the unit of each value.
const FLAGS: &[(&str, &str)] = &[
    ("--mil-class", ""),
    ("--mil-basic-kg", "kg"),
    ("--engines", ""),
    ("--landing-kg", "kg"),
    ("--n-ground", ""),
    ("--steering-torque-nm", "N.m"),
    ("--hook-n", "N"),
    ("--carrier", ""),
    ("--thrust-n", "N"),
    ("--holdback-deg", "deg"),
    ("--tow-n", "N"),
    ("--hook-z-m", "m"),
    ("--bumper-x-m", "m"),
    ("--bumper-z-m", "m"),
    ("--bumper-skid", ""),
    ("--thrust-cold-n", "N"),
    ("--type", ""),
    ("--max-speed-ms", "m/s"),
    ("--tire-k-npm", "N/m"),
    ("--strut-k-npm", "N/m"),
    ("--strut-c-nspm", "N.s/m"),
    ("--stroke-time-s", "s"),
    ("--skew-deg", "deg"),
    ("--strut-pa", "Pa"),
    ("--oil", "(your volume unit)"),
    ("--tire-pa", "Pa"),
    ("--vpa-kn", "kn"),
    ("--barricade-drag-n", "N"),
    ("--bumper-landing-n", "N"),
    ("--seat-g", "g"),
    ("--landings", "per service life"),
    ("--kind", ""),
    ("--vv-fps", "ft/s"),
    ("--sigma-fps", "ft/s"),
    ("--taxi-runs", "per service life"),
    ("--catapults", "per service life"),
    ("--arrestments", "per service life"),
    ("--touch-and-go", "per service life"),
    ("--gag-cycles", "per service life"),
    ("--transport", ""),
    ("--life-hours", "flight hours"),
    ("--exceedance", ""),
    ("--flight-hours", "flight hours"),
    ("--seed", ""),
    ("--vh-fraction", "of life"),
    ("--aeroacoustic-pa", "Pa"),
    ("--vibro-hours", "h"),
    ("--mass-kg", "kg"),
    ("--mode-hz", "Hz"),
    ("--vl", "m/s"),
    ("--vflutter", "m/s"),
    ("--g", "(damping coefficient)"),
    ("--gain-db", "dB"),
    ("--phase-deg", "deg"),
    ("--surface", ""),
    ("--freeplay-deg", "deg"),
    ("--service-life", "h"),
    ("--analysis-life", "h"),
    ("--test-life", "h"),
];

/// The values the user gave on the command line, as (flag, value and unit). A flag without a value
/// reads "given"; a file is shown by its name only.
pub fn flag_inputs(args: &[String]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate() {
        let Some((flag, unit)) = FLAGS
            .iter()
            .chain(super::military2::FLAGS)
            .find(|(f, _)| f == a)
        else {
            continue;
        };
        let value = match args.get(i + 1).filter(|v| !v.starts_with("--")) {
            Some(v) if matches!(*flag, "--exceedance" | "--stores") => std::path::Path::new(v)
                .file_name()
                .map_or_else(|| v.clone(), |n| n.to_string_lossy().into_owned()),
            Some(v) => format!("{v} {unit}").trim_end().to_string(),
            None => "given".into(),
        };
        out.push(((*flag).to_string(), value));
    }
    out
}

/// [`warnings`], with errors named as errors and a warning repeated per loading condition given once.
pub(super) fn issue_notes(issues: &[Issue]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (n, i) in warnings(issues).into_iter().zip(issues) {
        let n = if i.severity == Severity::Error {
            n.replacen("Warning:", "Error:", 1)
        } else {
            n
        };
        if !out.contains(&n) {
            out.push(n);
        }
    }
    out
}

pub(super) fn military(title: &str, basis: &str, verification: &str) -> Analysis {
    let mut a = Analysis::new(AnalysisGroup::Military, title, basis);
    a.verification = verification.into();
    a
}

fn newtons(x: Option<f64>) -> String {
    x.map_or_else(|| "-".into(), |v| num(v, 0))
}

fn basic_weight_note(basic_kg: Option<f64>) -> String {
    match basic_kg {
        Some(m) => format!("Basic flight design gross weight {} kg: above it the Table I load factors are reduced to keep n.W constant.", num(m, 0)),
        None => "No --mil-basic-kg given: the Table I load factors apply at every loading condition (the constant n.W rule is not used).".into(),
    }
}

/// `alder yaw`.
pub fn yaw(cases: &[TailCase], assumptions: &[String], issues: &[Issue]) -> Analysis {
    let mut a = military(
        "Sideslip and rudder kick",
        "MIL-A-8861B(AS) 3.3.3 (Navy version)",
        "clause text read from images of printed pages 16 and 17 of the Navy text; the loads reuse ALDER's 25.351 rudder model with your [rudder] data, not a time history, and are not recorded as checked against an independent tool or test",
    );
    a.estimated = true;
    a.notes = issue_notes(issues);
    let surface = cases.first().map_or("", |k| k.surface.as_str());
    a.table(
        &format!("limit side force on '{surface}', n = 1 (ESTIMATE; positive toward +y)"),
        &[
            "Loading condition / case",
            "V m/s EAS",
            "Side force N",
            "Clause",
        ],
        cases
            .iter()
            .map(|k| {
                vec![
                    k.label.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.total_n, 0),
                    k.clause.clone(),
                ]
            })
            .collect(),
    );
    a.assumptions = assumptions.to_vec();
    a.limitations = vec![
        "3.3.3.2: VA stands in for the take-off and landing speeds, which the contract does not hold.".into(),
        "Engine-out (3.3.3.5) and engine failure (3.3.3.6) are not in this analysis (alder oei).".into(),
    ];
    a
}

/// `alder pitch`.
pub fn pitch(r: &PitchResult, basic_kg: Option<f64>) -> Analysis {
    let mut a = military(
        "Accelerated pitch",
        "MIL-A-8861B(AS) 3.2.2 (Navy version)",
        "control shapes read from the page image of Figure 3 (printed p. 12) and t1 digitised from Table I; the load factors come from ALDER's linear short-period model with your [pitch_control] derivatives and are not compared with flight-dynamics or test data",
    );
    a.estimated = true;
    a.notes = issue_notes(&r.issues);
    a.notes.push(basic_weight_note(basic_kg));
    a.table(
        "control movements and response (ESTIMATE)",
        &[
            "Loading condition",
            "Clause",
            "Shape",
            "V m/s EAS",
            "n target",
            "n peak",
            "Defl. deg / hold s",
            "q' rad/s2",
            "Tail inertia N",
            "Tail up N",
            "Tail down N",
            "Reached",
        ],
        r.cases
            .iter()
            .map(|k| {
                vec![
                    k.condition.clone(),
                    k.clause.clone(),
                    k.shape.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.n_target, 2),
                    num(k.n_peak, 2),
                    format!("{} / {}", num(k.delta_deg, 2), num(k.hold_s, 2)),
                    num(k.pitch_accel_rad_s2, 2),
                    newtons(k.tail_inertia_n),
                    newtons(k.tail_total_n.map(|x| x.0)),
                    newtons(k.tail_total_n.map(|x| x.1)),
                    k.reached.label().into(),
                ]
            })
            .collect(),
    );
    a.table(
        "recovery, abrupt opposite stop (ESTIMATE)",
        &[
            "Loading condition",
            "Clause",
            "V m/s EAS",
            "n target",
            "Reversal s",
            "Opposite defl. deg",
            "n at far end",
            "q' rad/s2",
            "Tail inertia N",
            "Tail up N",
            "Tail down N",
        ],
        r.recoveries
            .iter()
            .map(|k| {
                vec![
                    k.condition.clone(),
                    k.clause.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.n_target, 2),
                    num(k.reversal_s, 2),
                    num(k.recovery_delta_deg, 2),
                    num(k.n_recovery, 2),
                    num(k.pitch_accel_rad_s2, 2),
                    newtons(k.tail_inertia_n),
                    newtons(k.tail_total_n.map(|x| x.0)),
                    newtons(k.tail_total_n.map(|x| x.1)),
                ]
            })
            .collect(),
    );
    a.table(
        "speed Ve at which point A is attained (ESTIMATE)",
        &[
            "Loading condition",
            "n limit",
            "(a) formula m/s EAS",
            "(b) pull-out m/s EAS",
            "Contract VA m/s EAS",
            "Clause",
        ],
        r.entry_speeds
            .iter()
            .map(|k| {
                vec![
                    k.condition.clone(),
                    num(k.n_limit, 2),
                    num(k.v_a_ms, 1),
                    if k.v_b_ms.is_nan() {
                        "not reached".into()
                    } else {
                        num(k.v_b_ms, 1)
                    },
                    num(k.contract_va_ms, 1),
                    "MIL-A-8861B(AS) 3.2.2.1".into(),
                ]
            })
            .collect(),
    );
    if r.entry_speeds.is_empty() {
        a.notes.push(
            "3.2.2.1 speed of point A not computed: add [aero] (cl_max_clean) to the contract."
                .into(),
        );
    } else {
        a.notes
            .push("3.2.2.1 says Ve is either speed; compare your VA with both.".into());
    }
    a.assumptions = r.assumptions.clone();
    a.limitations = vec!["3.2.2.2 vertical translation (DLC or thrust vectoring) is not part of this analysis: add alder mil-translate to the analyses file.".into()];
    a
}

/// `alder oei`.
pub fn oei(r: &OeiResult, basic_kg: Option<f64>) -> Analysis {
    let mut a = military(
        "Engine-out fin loads",
        "MIL-A-8861B(AS) 3.3.3.5 and 3.3.3.6 (Navy version)",
        "clause text read from printed page 17 of the Navy text; the loads are ALDER's model from your [rudder] data and the propulsion positions and thrust, not compared with an independent tool or test",
    );
    a.estimated = true;
    a.notes = issue_notes(&r.issues);
    a.notes.push(basic_weight_note(basic_kg));
    a.table(
        "vertical-tail limit loads (ESTIMATE)",
        &[
            "Loading condition",
            "Failed engine",
            "Case",
            "V m/s EAS",
            "n",
            "Yaw moment N.m",
            "Fin force N",
            "Clause",
        ],
        r.cases
            .iter()
            .map(|k| {
                vec![
                    k.condition.clone(),
                    k.engine.clone(),
                    k.label.clone(),
                    num(k.v_eas_ms, 1),
                    num(k.n, 2),
                    num(k.yaw_moment_nm, 0),
                    num(k.fin_force_n, 0),
                    k.clause.clone(),
                ]
            })
            .collect(),
    );
    if r.cases.is_empty() {
        a.not_computed = Some("No engine-out case could be computed: see the warnings.".into());
    }
    a.assumptions = r.assumptions.clone();
    a.limitations = vec!["Automatic feathering, reverse thrust, the rolling moment from the lost thrust and wing flow, and the inertia reaction are not modelled.".into()];
    a
}

/// `alder spin`. `wing_mounted` sets the Table II yaw velocity; `engines_given` says whether
/// `--engines` set it or ALDER read it from the propulsion positions.
pub fn spin(
    r: &SpinResult,
    wing_mounted: bool,
    engines_given: bool,
    basic_kg: Option<f64>,
) -> Analysis {
    let mut a = military(
        "Spin inertia loads",
        "MIL-A-8861B(AS) 3.4, Table II (Navy version)",
        "Table II read from the page image (printed p. 19); inertia values only, the spin airloads are not computed; the sign of the yaw velocity is ALDER's reading",
    );
    a.notes = issue_notes(&r.issues);
    a.notes.push(
        "INERTIA VALUES ONLY: these are not net loads. Add the spin airloads from your own data."
            .into(),
    );
    a.notes.push(format!(
        "Engines taken as {} mounted ({}).",
        if wing_mounted { "wing" } else { "fuselage" },
        if engines_given {
            "--engines"
        } else {
            "from the propulsion positions and fuselage width"
        }
    ));
    a.notes.push(basic_weight_note(basic_kg));
    a.table(
        "Table II spin parameters used (digitised from the page image)",
        &[
            "Row",
            "Spin type",
            "Roll rad/s",
            "Pitch rad/s",
            "Yaw rad/s",
            "n",
            "Clause",
        ],
        r.rows
            .iter()
            .map(|k| {
                vec![
                    k.no.to_string(),
                    k.kind.into(),
                    num(k.roll, 1),
                    num(k.pitch, 1),
                    num(k.yaw, 1),
                    num(k.n, 2),
                    "3.4, Table II".into(),
                ]
            })
            .collect(),
    );
    a.table(
        "attachment inertia load per mass item, governing row (x aft, y right, z up)",
        &[
            "Loading condition / item",
            "Mass kg",
            "Row",
            "q rad/s",
            "Fx N",
            "Fy N",
            "Fz N",
            "Resultant N",
            "Clause",
        ],
        r.loads
            .iter()
            .map(|k| {
                vec![
                    format!("{} / {}", k.condition, k.item),
                    num(k.mass_kg, 1),
                    k.row.to_string(),
                    num(k.pitch_rad_s, 1),
                    num(k.force_n[0], 0),
                    num(k.force_n[1], 0),
                    num(k.force_n[2], 0),
                    num(k.resultant_n, 0),
                    "3.4".into(),
                ]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a
}

fn leg_table(a: &mut Analysis, caption: &str, cases: &[GroundCase]) {
    a.table(
        caption,
        &[
            "Case",
            "Leg",
            "Vertical N",
            "Drag N (aft)",
            "Side N",
            "Clause",
        ],
        cases
            .iter()
            .flat_map(|k| {
                k.legs.iter().map(move |l| {
                    vec![
                        k.label.clone(),
                        l.leg.clone(),
                        num(l.vertical_n, 0),
                        num(l.drag_n, 0),
                        num(l.side_n, 0),
                        k.clause.clone(),
                    ]
                })
            })
            .collect(),
    );
}

fn handling_table(a: &mut Analysis, caption: &str, handling: &[HandlingLoad]) {
    a.table(
        caption,
        &[
            "Case",
            "Point",
            "Forward N",
            "Lateral N",
            "Vertical N",
            "Clause",
            "Note",
        ],
        handling
            .iter()
            .map(|h| {
                vec![
                    h.label.clone(),
                    h.point.clone(),
                    num(h.forward_n, 0),
                    num(h.lateral_n, 0),
                    num(h.vertical_n, 0),
                    h.clause.clone(),
                    h.note.clone(),
                ]
            })
            .collect(),
    );
}

/// `alder mil-ground`.
pub fn mil_ground(r: &MilGround) -> Analysis {
    let mut a = military(
        "Ground maneuvering and handling",
        "MIL-A-8863C(AS) 3.12 and 3.13 (Navy version)",
        "clause text, Tables II and III and Figure 10 read from the page images (printed pp. 21 to 27); Figure 10 and the table values are digitised; the loads are not recorded as checked against an independent tool",
    );
    a.notes = issue_notes(&r.issues);
    a.notes.push(format!(
        "Limit loads. Maximum design weight {} N, landing design weight {} N.",
        num(r.weight_max_n, 0),
        num(r.weight_landing_n, 0)
    ));
    leg_table(&mut a, "ground maneuvering, limit leg loads", &r.cases);
    handling_table(
        &mut a,
        "towing, jacking and hoisting, limit loads",
        &r.handling,
    );
    a.assumptions = r.assumptions.clone();
    a
}

/// `alder mil-gear`.
pub fn mil_gear(r: &MilGear) -> Analysis {
    let mut a = military(
        "Supplemental gear, arresting and catapult loads",
        "MIL-A-8863C(AS) 3.10 to 3.14 (Navy version)",
        "clause text, Figure 3 and the formulas read from the page images (printed pp. 5, 9, 16, 17, 21, 22, 28, 29); drop-test, hook, thrust and tow values are yours and are not checked; the loads are not recorded as checked against an independent tool",
    );
    a.notes = issue_notes(&r.issues);
    a.notes.push("Limit loads.".into());
    leg_table(&mut a, "supplemental gear cases, limit leg loads", &r.cases);
    handling_table(&mut a, "handling and arresting cases", &r.handling);
    a.table(
        "single-wheel loads (dual-wheel units)",
        &["Case", "Leg", "Wheel vertical N", "Clause"],
        r.wheels
            .iter()
            .map(|w| {
                vec![
                    w.case.clone(),
                    w.leg.clone(),
                    num(w.wheel_vertical_n, 0),
                    w.clause.clone(),
                ]
            })
            .collect(),
    );
    a.table(
        "catapult quantities",
        &["Quantity", "Value", "Unit", "Clause"],
        r.catapult
            .iter()
            .map(|(label, v, unit)| {
                // the engine's label ends with its clause number
                let (item, clause) = label.rsplit_once(", ").unwrap_or((label, ""));
                let dp = if unit == "N" { 0 } else { 2 };
                vec![item.into(), num(*v, dp), unit.clone(), clause.into()]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a
}

/// `alder mil-field`.
pub fn mil_field(r: &MilField) -> Analysis {
    let mut a = military(
        "Field roughness",
        "MIL-A-8863C(AS) 3.9, 3.10.2, 3.11.3.7 and 3.11.3.8 (Navy version)",
        "Figure 1 read from the page image (printed p. 6); the gear response is ALDER's quarter-car estimate with your stiffness values, a method the specification does not print, and is not compared with test",
    );
    a.estimated = !r.responses.is_empty();
    a.notes = issue_notes(&r.issues);
    a.table(
        "bump height bounds from Figure 1 (digitised)",
        &[
            "Field class",
            "Wavelength m",
            "Height from m",
            "Height to m",
            "Clause",
        ],
        r.roughness
            .iter()
            .map(|x| {
                vec![
                    x.class.name().into(),
                    num(x.wavelength_m, 1),
                    num(x.height_lo_m, 4),
                    num(x.height_hi_m, 4),
                    "3.9, Figure 1".into(),
                ]
            })
            .collect(),
    );
    let or_dash = |v: f64| {
        if v.is_finite() {
            num(v, 1)
        } else {
            "-".into()
        }
    };
    a.table(
        "quarter-car worst response; H / skew angle (ESTIMATE)",
        &[
            "Clause",
            "Case",
            "Leg",
            "V m/s / L m",
            "H m / deg",
            "Static N",
            "Peak N",
            "Peak / static",
            "Stroke m (static + beyond)",
            "Note",
        ],
        r.responses
            .iter()
            .map(|x| {
                let mut note = Vec::new();
                if x.liftoff {
                    note.push("tire lifts off");
                }
                if x.over_stroke {
                    note.push("exceeds stroke");
                }
                vec![
                    x.clause.clone(),
                    x.case.clone(),
                    x.leg.clone(),
                    format!("{} / {}", or_dash(x.speed_ms), or_dash(x.wavelength_m)),
                    format!("{} / {}", num(x.height_m, 3), num(x.skew_deg, 0)),
                    num(x.static_n, 0),
                    num(x.peak_tire_n, 0),
                    num(x.peak_tire_n / x.static_n, 2),
                    format!(
                        "{} + {}",
                        num(x.static_stroke_m, 3),
                        num(x.peak_stroke_m, 3)
                    ),
                    note.join("; "),
                ]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a
}

/// What `alder mil-supplement` computed; a case whose flags were not given is absent.
#[derive(Default)]
pub struct MilSupplement {
    pub servicing: Vec<Servicing>,
    pub free_flight: Option<FreeFlight>,
    /// Your drag (N) and the loads at each offset.
    pub barricade: Option<(f64, Vec<Barricade>)>,
    /// Vertical, drag and side load, N.
    pub bumper: Option<(f64, f64, f64)>,
    /// Your seat load factor and the margin to 20.
    pub seat: Option<(f64, f64)>,
    /// The notes the command prints for the cases run.
    pub notes: Vec<String>,
}

/// `alder mil-supplement`.
pub fn mil_supplement(r: &MilSupplement) -> Analysis {
    let mut a = military(
        "Supplemental conditions",
        "MIL-A-8863C(AS) 3.8, 3.11.3.3, 3.11.3.10, 3.14.5.1 and 3.14.6 (Navy version)",
        "text and the pitching-velocity formula (Table I note (c), printed p. 15) read from the page images; the servicing, drag, bumper load and seat load factor values are yours and are not checked",
    );
    a.table(
        "servicing variations of your recommended values",
        &["Combination", "Strut Pa", "Oil volume", "Tire Pa", "Clause"],
        r.servicing
            .iter()
            .map(|s| {
                vec![
                    s.label.clone(),
                    num(s.strut_pressure_pa, 0),
                    num(s.oil_volume, 4),
                    num(s.tire_pressure_pa, 0),
                    "3.8".into(),
                ]
            })
            .collect(),
    );
    if !r.servicing.is_empty() {
        a.notes.push(
            "3.8: attainability of the +15 % oil volume and temperature effects are not checked."
                .into(),
        );
    }
    if let Some(f) = &r.free_flight {
        a.table(
            "free-flight engagement, type (a) carrier landing: speeds",
            &["Quantity", "Value", "Clause"],
            [
                ("Mean sinking speed ft/s", num(f.mean_sink_fps, 2)),
                ("Sinking speed sigma ft/s", num(f.sigma_fps, 2)),
                ("Mean touchdown speed V_TD kn", num(f.touchdown_kn, 1)),
                ("Mean engaging speed V_E kn", num(f.engaging_kn, 1)),
            ]
            .into_iter()
            .map(|(q, v)| vec![q.into(), v, "3.11.3.3".into()])
            .collect(),
        );
        a.table(
            "free-flight engagement: pitching velocity",
            &[
                "Lift / weight",
                "Touchdown speed kn",
                "Pitching velocity rad/s",
                "Obstruction run-over",
                "Clause",
            ],
            f.cases
                .iter()
                .map(|c| {
                    vec![
                        num(c.lift_over_weight, 1),
                        num(c.touchdown_kn, 1),
                        format!("{:+.4}", c.pitch_rate_rad_s),
                        if c.obstruction_applies {
                            "applies"
                        } else {
                            "need not apply"
                        }
                        .into(),
                        "3.11.3.3".into(),
                    ]
                })
                .collect(),
        );
        a.notes.extend(f.notes.iter().cloned());
    }
    if let Some((drag, rows)) = &r.barricade {
        a.table(
            &format!(
                "barricade engagement, your drag {} N in the plane of the straps",
                num(*drag, 0)
            ),
            &["Offset m", "Yaw moment N.m", "Clause"],
            rows.iter()
                .map(|b| {
                    vec![
                        format!("{:+.3}", b.offset_m),
                        num(b.yaw_moment_nm, 0),
                        "3.11.3.10".into(),
                    ]
                })
                .collect(),
        );
    }
    if let Some((v, d, s)) = r.bumper {
        a.table(
            "tail bumper landing",
            &["Vertical N", "Drag N", "Side N", "Clause"],
            vec![vec![num(v, 0), num(d, 0), num(s, 0), "3.14.5.1".into()]],
        );
    }
    if let Some((g, margin)) = r.seat {
        a.table(
            "occupant peak vertical load factor",
            &["Your value", "Limit", "Margin", "Result", "Clause"],
            vec![vec![
                num(g, 1),
                "20".into(),
                num(margin, 1),
                if margin >= 0.0 { "OK" } else { "EXCEEDS" }.into(),
                "3.14.6".into(),
            ]],
        );
    }
    a.limitations = r.notes.clone();
    a
}

/// `alder mil-landing`. `touchdown_kn` is 1.05 V_PA and `design_mps` the design sinking speed in m/s.
pub fn mil_landing(
    landing_type: &str,
    touchdown_kn: f64,
    s: &SinkSpeed,
    design_mps: f64,
) -> Analysis {
    let mut a = military(
        "Design sinking speed",
        "MIL-A-8863C(AS) Table I, 3.11.3.1 (Navy version)",
        "Table I digitised from the page image (printed p. 14); for a non-zero skewness the factor K is the Wilson-Hilferty approximation of the Pearson Type III quantile, an estimate and not a table value",
    );
    a.estimated = s.skew != 0.0;
    a.table(
        &format!("sinking speed statistics, landing type {landing_type} (digitised Table I)"),
        &["Quantity", "Value", "Clause"],
        [
            ("Mean touchdown speed 1.05 V_PA kn", num(touchdown_kn, 1)),
            ("Mean sinking speed ft/s", num(s.mean_fps, 2)),
            ("Sigma ft/s", num(s.sigma_fps, 2)),
            ("Skewness", num(s.skew, 2)),
            ("P0, probability of exceedance", format!("{:e}", s.p0)),
            ("K", num(s.k, 3)),
            (
                "Design (extreme) sinking speed, mean + K sigma, ft/s",
                num(s.design_fps, 2),
            ),
            ("Design (extreme) sinking speed m/s", num(design_mps, 2)),
        ]
        .into_iter()
        .map(|(q, v)| vec![q.into(), v, "3.11.3.1, Table I".into()])
        .collect(),
    );
    a.limitations = vec!["The joint multivariate envelope, drop-test geometry and arresting cases are not computed; use this speed in your own drop-test value for alder ground --n-inertia.".into()];
    a
}

/// What `alder mil-spectrum` computed.
pub struct MilSpectrum<'a> {
    pub rows: &'a [Row],
    pub notes: &'a [String],
    pub bands: &'a [Band],
    pub life_hours: Option<f64>,
    /// The flight-by-flight dealing, summarised: flights, seed, events, most events in one flight.
    pub sequence: Option<(usize, u64, usize, usize)>,
    /// The 3.6 check: passed, and the engine's sentence.
    pub gust: Option<(bool, String)>,
}

/// `alder mil-spectrum`.
pub fn mil_spectrum(r: &MilSpectrum) -> Analysis {
    let mut a = military(
        "Fatigue usage spectrum",
        "MIL-A-8866C(AS) (Navy version)",
        "Tables I and II and the 3.7 counts read from the page images (printed pp. 2 to 8), so the table values are digitised; the maneuver band rule and the random flight dealing are ALDER choices; this is a usage spectrum, not a fatigue life",
    );
    a.notes = r.notes.to_vec();
    a.notes.push(
        "Cycles are per service life; the analysis runs 4 lives and the test 2 lives (3.3.2)."
            .into(),
    );
    if !r.bands.is_empty() {
        a.notes.push(
            "3.5: each maneuver band is loaded at its upper edge, an ALDER choice (conservative)."
                .into(),
        );
    }
    a.table(
        "ground and pressurization repeated loads",
        &[
            "Clause",
            "Event",
            "Level",
            "Cycles / life",
            "x4 (analysis)",
            "x2 (test)",
            "Note",
        ],
        r.rows
            .iter()
            .map(|x| {
                let (analysis, test) = fatigue::scatter_lives(x.cycles);
                vec![
                    x.clause.clone(),
                    x.event.clone(),
                    x.level.clone(),
                    num(x.cycles, 2),
                    num(analysis, 2),
                    num(test, 2),
                    x.note.clone(),
                ]
            })
            .collect(),
    );
    a.table(
        &format!(
            "maneuver spectrum from your table, {} flight hours per life",
            r.life_hours.map_or_else(|| "-".into(), |h| num(h, 0))
        ),
        &[
            "nz from",
            "nz to (load level)",
            "Occurrences / life",
            "Clause",
        ],
        r.bands
            .iter()
            .map(|b| {
                vec![
                    num(b.lower, 2),
                    num(b.upper, 2),
                    num(b.occurrences, 2),
                    "3.5".into(),
                ]
            })
            .collect(),
    );
    if r.bands.is_empty() {
        a.notes.push(
            "No maneuver spectrum: give --exceedance and --life-hours for the 3.5 step.".into(),
        );
    }
    if let Some((flights, seed, events, most)) = r.sequence {
        a.notes.push(format!(
            "Flight-by-flight dealing (3.3.1, summarised, not listed): {events} maneuver events dealt at random with seed {seed} into {flights} flights, at most {most} in one flight. For the full sequence run alder mil-spectrum with --sequence-csv."
        ));
    }
    if let Some((ok, msg)) = &r.gust {
        a.table(
            "gust usage check",
            &["Check", "Result", "Clause"],
            vec![vec![
                msg.clone(),
                if *ok { "PASS" } else { "FAIL" }.into(),
                "3.6".into(),
            ]],
        );
    }
    a
}

/// `alder mil-flutter`. `vibro` is (design aeroacoustic pressure Pa, exposure hours to demonstrate).
pub fn mil_flutter(points: &[Point], rows: &[FlutterRow], vibro: Option<(f64, f64)>) -> Analysis {
    let mut a = military(
        "Flutter margin envelope",
        "MIL-A-8870C(AS) 3.1 (Navy version)",
        "3.1.1, 3.1.2.2 and Figures 1 and 2 read from the page images (printed pp. 3 to 9); ALDER does not compute flutter: the flutter speeds, Mach numbers and damping are yours and are not checked",
    );
    let failed = rows.iter().filter(|r| r.pass == Some(false)).count();
    let no_data = rows.iter().filter(|r| r.pass.is_none()).count();
    a.notes.push(format!(
        "Required: 15 % equivalent-airspeed margin, damping g >= 0.03. {} points: {failed} FAIL, {no_data} without flutter data.",
        rows.len()
    ));
    a.notes
        .push("Equivalent airspeed uses the standard atmosphere, Ve = M a sqrt(rho/rho0).".into());
    let or_dash = |v: Option<f64>, dp: usize| v.map_or_else(|| "-".into(), |x| num(x, dp));
    a.table(
        "your envelope points and flutter results, as read from the file",
        &[
            "Point",
            "Altitude m",
            "VL/ML Mach",
            "Flutter Ve m/s at this Mach",
            "Flutter Mach at this altitude",
            "Damping g",
        ],
        points
            .iter()
            .map(|p| {
                vec![
                    p.label.clone(),
                    num(p.altitude_m, 0),
                    num(p.mach, 3),
                    or_dash(p.flutter_eas_const_mach, 1),
                    or_dash(p.flutter_mach_const_alt, 3),
                    or_dash(p.damping_g, 3),
                ]
            })
            .collect(),
    );
    let pc = |v: Option<f64>| v.map_or_else(|| "-".into(), |x| format!("{:.1} %", x * 100.0));
    a.table(
        "required boundary and margins (Ve in m/s; @M constant Mach, @alt constant altitude)",
        &[
            "Point",
            "VL Ve",
            "Req Ve @M",
            "Req M @alt",
            "Req Ve @alt",
            "Margin @M",
            "Margin @alt",
            "Damping",
            "Result",
            "Clause",
        ],
        rows.iter()
            .map(|r| {
                vec![
                    r.label.clone(),
                    num(r.vl_eas_mps, 1),
                    num(r.req_eas_const_mach_mps, 1),
                    num(r.req_mach_const_alt, 3),
                    num(r.req_eas_const_alt_mps, 1),
                    pc(r.margin_const_mach),
                    pc(r.margin_const_alt),
                    r.damping_ok
                        .map_or("-", |ok| if ok { "ok" } else { "LOW" })
                        .into(),
                    match r.pass {
                        Some(true) => "PASS",
                        Some(false) => "FAIL",
                        None => "no flutter data",
                    }
                    .into(),
                    "3.1.1".into(),
                ]
            })
            .collect(),
    );
    if let Some((pressure, hours)) = vibro {
        a.table(
            "vibroacoustic factors",
            &["Quantity", "Value", "Clause"],
            vec![
                vec![
                    "Design aeroacoustic pressure Pa (factor 1.5)".into(),
                    num(pressure, 1),
                    "3.1.2.2".into(),
                ],
                vec![
                    "Vibroacoustic fatigue exposure to demonstrate h (scatter factor 2)".into(),
                    num(hours, 1),
                    "3.1.2.2".into(),
                ],
            ],
        );
    }
    a
}

/// `alder mil-balance`.
pub fn mil_balance(mass_kg: f64, b: &BalanceLoads) -> Analysis {
    let mut a = military(
        "Balance-weight design loads",
        "MIL-A-8870C(AS) 3.2.1.1.1 (Navy version)",
        "3.2.1.1.1.2 and 3.2.1.1.1.3 read from the page images (printed pp. 3 to 9)",
    );
    let cycles = num(b.repeated_cycles, 0);
    let row = |dir: &str, kind: &str, g: &str, n: f64, c: &str| {
        vec![
            dir.to_string(),
            kind.to_string(),
            g.to_string(),
            num(n, 0),
            c.to_string(),
            "3.2.1.1.1.3".to_string(),
        ]
    };
    let normal = "normal to the control surface plane";
    let other = "each of the other two directions";
    a.table(
        &format!("attachment design loads, balance weight {mass_kg} kg"),
        &["Direction", "Load", "Factor", "Force N", "Cycles", "Clause"],
        vec![
            row(normal, "limit", "100 g", b.normal_limit_n, "-"),
            row(normal, "repeated", "60 g", b.normal_repeated_n, &cycles),
            row(other, "limit", "50 g", b.inplane_limit_n, "-"),
            row(other, "repeated", "30 g", b.inplane_repeated_n, &cycles),
        ],
    );
    a.table(
        "installed balance-weight natural frequency (twice the flutter mode)",
        &["Minimum frequency Hz", "Clause"],
        b.min_weight_hz
            .map(|h| vec![num(h, 1), "3.2.1.1.1.2".into()])
            .into_iter()
            .collect(),
    );
    if b.min_weight_hz.is_none() {
        a.notes.push(
            "No --mode-hz given: the 3.2.1.1.1.2 minimum natural frequency is not computed.".into(),
        );
    }
    a
}

/// `alder mil-check`.
pub fn mil_check(checks: &[Check]) -> Analysis {
    let mut a = military(
        "Flutter, freeplay and fatigue checks",
        "MIL-A-8870C(AS) and MIL-A-8866C(AS) (Navy versions)",
        "limits read from the page images (8870C printed pp. 3 and 9; 8866C printed p. 3); the values checked are yours: ALDER computed none of them and has not verified them",
    );
    let failed = checks.iter().filter(|c| !c.pass).count();
    a.notes.push(format!(
        "{failed} of {} checks FAIL. ALDER only compares what you supply with the Navy (AS) version limits; check the limits against your program specification.",
        checks.len()
    ));
    a.table(
        "your values against the specification limits",
        &["Item", "Your value", "Limit", "Result", "Clause"],
        checks
            .iter()
            .map(|c| {
                vec![
                    c.item.clone(),
                    c.value.clone(),
                    c.limit.clone(),
                    if c.pass { "PASS" } else { "FAIL" }.into(),
                    c.clause.into(),
                ]
            })
            .collect(),
    );
    a
}

/// `alder jssg`.
pub fn jssg(r: &alder_core::jssg::Report) -> Analysis {
    let mut a = Analysis::new(
        AnalysisGroup::Military,
        "JSSG-2006 program record",
        "JSSG-2006 (30 October 1998), 3.2",
    );
    a.verification = "cited pages read as images; the blanks are the program's own values, which ALDER cannot check".into();
    a.notes = warnings(&r.issues);
    if !r.program.is_empty() {
        a.notes.push(format!("Program: {}.", r.program));
    }
    a.table(
        "program values and computed quantities",
        &["Clause", "Item", "Value", "Source"],
        r.entries
            .iter()
            .map(|e| {
                vec![
                    e.clause.clone(),
                    e.item.clone(),
                    e.value.clone(),
                    e.source.clone(),
                ]
            })
            .collect(),
    );
    a.table(
        "blanks not filled",
        &["Blank"],
        r.unfilled.iter().map(|u| vec![u.clone()]).collect(),
    );
    a.table(
        "3.2.10.3 landing attitude combinations",
        &[
            "Point",
            "Roll deg",
            "Yaw deg",
            "Pitch deg",
            "Sink m/s",
            "Sink",
            "Clause",
        ],
        r.landing_points
            .iter()
            .map(|p| {
                vec![
                    p.label.clone(),
                    num(p.roll_deg, 2),
                    num(p.yaw_deg, 2),
                    num(p.pitch_deg, 2),
                    num(p.sink_mps, 2),
                    p.sink_kind.clone(),
                    "3.2.10.3".into(),
                ]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a
}

/// `alder mil-translate`.
pub fn mil_translate(r: &alder_core::milspec_translate::TranslationResult) -> Analysis {
    let mut a = Analysis::new(
        AnalysisGroup::Military,
        "Vertical translation manoeuvre",
        "MIL-A-8861B(AS) 3.2.2.2 (Navy version)",
    );
    a.estimated = true;
    a.verification = "3.2.2.2 read from the page image (printed p. 14); the clause gives no method, the model is ALDER's and is not compared with an independent tool".into();
    a.notes = warnings(&r.issues);
    let clause = "3.2.2.2";
    a.table(
        "control forces and balancing tail load (ESTIMATE)",
        &[
            "Condition",
            "Speed",
            "V m/s EAS",
            "Control",
            "DLC N",
            "TVC N",
            "Tail N",
            "Moment N.m",
            "Clause",
        ],
        r.cases
            .iter()
            .map(|k| {
                vec![
                    k.condition.clone(),
                    k.speed.to_string(),
                    num(k.v_eas_ms, 1),
                    k.control.clone(),
                    num(k.dlc_force_n, 0),
                    num(k.tvc_force_n, 0),
                    k.tail_load_n.map_or_else(|| "-".into(), |t| num(t, 0)),
                    num(k.moment_nm, 0),
                    clause.into(),
                ]
            })
            .collect(),
    );
    a.table(
        "load factors (ESTIMATE)",
        &[
            "Condition",
            "Speed",
            "Control",
            "dn instant",
            "dn ramp",
            "n peak",
            "n design",
            "Note",
            "Clause",
        ],
        r.cases
            .iter()
            .map(|k| {
                let mut note = Vec::new();
                if k.capped {
                    note.push("capped at design n");
                }
                if k.beyond_lift {
                    note.push("lift beyond K CNmax");
                }
                vec![
                    k.condition.clone(),
                    k.speed.to_string(),
                    k.control.clone(),
                    num(k.dn_instant, 3),
                    num(k.dn_ramp, 3),
                    num(k.n_peak, 2),
                    num(k.n_design, 2),
                    note.join(", "),
                    clause.into(),
                ]
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a
}

/// `alder mil-crack`.
pub fn mil_crack(
    case: &alder_core::milspec_crack::Case,
    o: &alder_core::milspec_crack::Outcome,
    from_sequence: bool,
    ground_cycle: bool,
) -> Analysis {
    use alder_core::milspec_crack::{CrackType, End};
    let mut a = Analysis::new(
        AnalysisGroup::Military,
        "Damage tolerance crack growth",
        "MIL-A-8866C(AS) 3.4 (Navy version)",
    );
    a.estimated = true;
    a.verification = "3.4.1 and 3.4.2.1 read from the page images (printed pp. 4 and 5); the growth model is textbook linear elastic fracture mechanics on your data and is not compared with an independent tool or test".into();
    a.notes = o.warnings.iter().map(|w| format!("Warning: {w}")).collect();
    let mm = |x: f64| num(x * 1e3, 3);
    let kind = match case.kind {
        CrackType::Surface => format!("surface flaw, a/c = {} held constant", case.a_over_c),
        CrackType::Through => "through crack, two tips (surface length 2a)".into(),
        CrackType::Edge => "through crack, one tip (surface length a)".into(),
    };
    let mut data: Vec<Vec<String>> = case
        .data
        .iter()
        .map(|d| vec![d.clone(), "3.4.2.1".into()])
        .collect();
    data.push(vec![kind, "3.4.2.1".into()]);
    if let Some(t) = case.thickness_m {
        data.push(vec![format!("thickness {} mm", mm(t)), "3.4.2.1".into()]);
    }
    data.push(vec![
        format!("residual strength stress {} MPa", num(case.residual_mpa, 1)),
        "3.4.2.1".into(),
    ]);
    data.push(vec![
        format!(
            "one lifetime: {} cycles of the spectrum",
            num(o.cycles_per_lifetime, 0)
        ),
        "3.4.2.1".into(),
    ]);
    a.table("data used (yours)", &["Data", "Clause"], data);
    let life = match o.end {
        End::Critical => format!("critical after {} lifetimes", num(o.lifetimes, 3)),
        End::SpectrumFracture => format!(
            "fracture under a spectrum stress after {} lifetimes",
            num(o.lifetimes, 3)
        ),
        End::Breakthrough => format!(
            "through the thickness after {} lifetimes (growth as a through crack is not modelled)",
            num(o.lifetimes, 3)
        ),
        End::Survived => format!("more than {} lifetimes (not critical)", num(o.lifetimes, 0)),
        End::NoGrowth => "no growth: no cycle exceeds the threshold in tension".into(),
    };
    let size = |x: Option<f64>| {
        x.map_or_else(
            || "none up to the thickness".into(),
            |v| format!("{} mm", mm(v)),
        )
    };
    // a breakthrough ends the model, so a criterion it cannot settle is not a demonstrated failure
    let criterion = |b: bool| {
        if b {
            "PASS"
        } else if o.end == End::Breakthrough {
            "NOT SHOWN"
        } else {
            "FAIL"
        }
    };
    let row = |k: &str, v: String| vec![k.to_string(), v, "3.4.2.1".to_string()];
    a.table(
        "result (ESTIMATE from your data)",
        &["Item", "Value", "Clause"],
        vec![
            row("initial flaw a", format!("{} mm", mm(case.a0_m))),
            row(
                "initial surface length",
                format!("{} mm", mm(case.surface_length_m(case.a0_m))),
            ),
            row(
                "critical a at the residual strength stress",
                size(o.critical_a_m),
            ),
            row("critical surface length", size(o.critical_length_m)),
            row("life", life),
            row("cycles run", num(o.cycles, 0)),
            row("onset of rapid propagation", o.mode.clone()),
            row(
                "flaw does not reach critical size within one lifetime",
                criterion(o.growth_ok).into(),
            ),
            row(
                "flaw at failure not smaller than 0.25 in surface length (ALDER's reading)",
                criterion(o.length_ok).into(),
            ),
            row("overall", if o.pass { "PASS" } else { "FAIL" }.into()),
        ],
    );
    let end = o.history.last().map_or(0.0, |p| p.lifetimes);
    let mut picked: Vec<usize> = [0.0, 0.25, 0.5, 0.75, 0.9, 1.0]
        .iter()
        .filter(|_| !o.history.is_empty())
        .map(|f| {
            o.history
                .iter()
                .position(|p| p.lifetimes >= f * end - 1e-12)
                .unwrap_or(o.history.len() - 1)
        })
        .collect();
    picked.dedup();
    a.table(
        "crack size against life",
        &[
            "Lifetimes",
            "a mm",
            "Surface length mm",
            "K at residual stress MPa.m^0.5",
        ],
        picked
            .into_iter()
            .map(|i| {
                let p = &o.history[i];
                vec![
                    num(p.lifetimes, 3),
                    mm(p.a_m),
                    mm(p.surface_length_m),
                    num(p.kmax_residual, 2),
                ]
            })
            .collect(),
    );
    if from_sequence {
        a.notes.push("Stresses are your stress per g times the load factors of the manoeuvre sequence (ALDER assumption: one cycle from 1 g per event). The sequence holds manoeuvres only: gust, landing and ground loads are missing.".into());
        if !ground_cycle {
            a.notes
                .push("Warning: no ground-air-ground cycle was given.".into());
        }
    }
    a.limitations = vec![
        "No load-interaction (retardation) model, no sustained-load or environmental growth, no net-section check. beta must include the flaw shape and free-surface factors.".into(),
        "3.4.2.2 (composites) is shown by test and is not computed.".into(),
    ];
    a
}

/// Why the flutter and vibration commands stop where they do.
const OUTSIDE_8870: &str = "Not computed, because ALDER is not a solver: the flutter solution itself, transonic aeroelasticity (3.2.1.5), panel flutter (3.2.1.4), whirl flutter (3.2.1.7) and aeroservoelastic analysis (3.1.1.1).";

/// `alder mil-exposure`.
pub fn mil_exposure(
    e: &[alder_core::milspec_vibro::Exposure],
    flight_conditions: usize,
    warning: Option<&str>,
) -> Analysis {
    let mut a = Analysis::new(
        AnalysisGroup::Military,
        "Vibroacoustic exposure time",
        "MIL-A-8870C(AS) 3.1.2.1 and 3.1.2.2b (Navy version)",
    );
    a.verification = "3.1.2.1 and 3.1.2.2 read from the page images; ground-run and hush-house time pro rata of flight hours, and one JBD wait per catapult launch when none is given, are ALDER choices".into();
    if flight_conditions == 0 {
        a.notes.push("Warning: no flight conditions given. 3.1.2.1 also needs the exposure of the service usage and mission profiles up to VL/ML.".into());
    }
    if let Some(w) = warning {
        a.notes.push(format!("Warning: {w}"));
    }
    a.table(
        "service-life exposure (not added: the noise levels differ)",
        &["Condition", "Clause", "Service h", "Demonstrate h", "Basis"],
        e.iter()
            .map(|x| {
                vec![
                    x.name.clone(),
                    x.clause.to_string(),
                    num(x.hours, 2),
                    num(x.demonstration_hours(), 2),
                    x.basis.clone(),
                ]
            })
            .collect(),
    );
    a
}

/// `alder mil-sonic`.
pub fn mil_sonic(
    input: &alder_core::milspec_vibro::SonicInput,
    r: &alder_core::milspec_vibro::SonicResult,
) -> Analysis {
    use alder_core::milspec_vibro as vb;
    let mut a = Analysis::new(
        AnalysisGroup::Military,
        "Sonic fatigue",
        "MIL-A-8870C(AS) 4.2.2.4 (Navy version)",
    );
    a.estimated = true;
    a.verification = "factors and times read from the page images (printed pp. 4, 21, 22 and 44); the Miles single-mode response and Rayleigh-peak Miner sum are ALDER's method, not prescribed by the specification and not compared with test".into();
    a.notes = r
        .warnings
        .iter()
        .map(|w| format!("Warning: {w}"))
        .chain(r.missing.iter().map(|m| format!("NOT ASSESSED: {m}")))
        .collect();
    a.notes.push(format!(
        "Panel '{}' (yours): fn = {} Hz, damping ratio {}, pressure factor {} (3.1.2.2a), scatter factor {} on exposure (3.1.2.2b).",
        input.panel.name,
        input.panel.natural_frequency_hz,
        num(r.damping_ratio, 4),
        vb::PRESSURE_FACTOR,
        vb::SCATTER_FACTOR
    ));
    a.table(
        "damage by condition (ESTIMATE)",
        &[
            "Condition",
            "Clause",
            "Service h",
            "PSD Pa^2/Hz",
            "RMS MPa",
            "Cycles",
            "Damage (1 life)",
            "Note",
        ],
        r.conditions
            .iter()
            .map(|c| {
                vec![
                    c.name.clone(),
                    c.clause.to_string(),
                    num(c.hours, 2),
                    format!("{:.4e}", c.psd_pa2_hz),
                    num(c.stress_rms_mpa, 3),
                    format!("{:.3e}", c.cycles),
                    format!("{:.4e}", c.damage_one_life),
                    if c.few_samples_margin {
                        "+3.5 dB (4.2.2.6d)".into()
                    } else {
                        String::new()
                    },
                ]
            })
            .collect(),
    );
    a.table(
        "result",
        &["Item", "Value", "Clause"],
        vec![vec![
            "Miner damage with scatter factor 2 (limit 1)".into(),
            format!(
                "{:.4e}: {}",
                r.damage_with_scatter,
                match r.pass() {
                    Some(true) => "PASS (ESTIMATE)",
                    Some(false) => "FAIL (ESTIMATE)",
                    None => "INCOMPLETE",
                }
            ),
            "4.2.2.4".into(),
        ]],
    );
    a.limitations = vec!["One mode, linear response, flat spectrum near fn. Not included: other modes, mean stress, temperature, in-plane loads and combined environments (4.2.2.4.1d), nonlinear panel stiffening. Levels and S-N data are yours; qualify by test (4.3.7).".into()];
    a
}

/// `alder mil-divergence`.
pub fn mil_divergence(
    input: &alder_core::milspec_divergence::WingInput,
    r: &alder_core::milspec_divergence::DivergenceResult,
) -> Analysis {
    let mut a = Analysis::new(
        AnalysisGroup::Military,
        "Torsional divergence",
        "MIL-A-8870C(AS) 3.1.1a and 4.2.1.2 (Navy version)",
    );
    a.estimated = true;
    a.verification = "3.1.1a, 4.2.1.2 and 6.5.13 read from the page images (printed pp. 3, 18, 19 and 43); the specification gives no method, the strip-theory solution is ALDER's and is not compared with test".into();
    let row = |k: &str, v: String| vec![k.to_string(), v, "3.1.1a".to_string()];
    let mut rows = vec![row(
        "lift-curve slope used",
        format!("{} /rad", num(r.lift_slope_used, 3)),
    )];
    match (r.q_pa, r.eas_mps, r.margin) {
        (Some(q), Some(v), Some(m)) => {
            rows.push(row(
                "divergence dynamic pressure",
                format!("{} Pa", num(q, 0)),
            ));
            rows.push(row("divergence speed", format!("{} m/s EAS", num(v, 1))));
            rows.push(row(
                "required speed (1.15 x VL)",
                format!("{} m/s EAS", num(r.required_eas_mps, 1)),
            ));
            rows.push(row("margin over VL", format!("{} %", num(100.0 * m, 1))));
        }
        _ => rows.push(row(
            "divergence",
            "none: the aerodynamic centre is nowhere ahead of the elastic axis".into(),
        )),
    }
    rows.push(row(
        "result",
        if r.pass {
            "PASS (ESTIMATE)"
        } else {
            "FAIL (ESTIMATE)"
        }
        .into(),
    ));
    a.table(
        &format!(
            "surface '{}', VL {} m/s EAS (yours)",
            input.name,
            num(input.limit_speed_eas_mps, 1)
        ),
        &["Item", "Value", "Clause"],
        rows,
    );
    a.limitations = vec![
        "Rigid root, torsion only, no tip loss, no stores or pylons (4.2.1.2a and b), no heating (4.2.1.2f), no credit for aft sweep. Each surface, leading edge and door named in 4.2.1.2 needs its own run or analysis.".into(),
        OUTSIDE_8870.into(),
    ];
    a
}

/// `alder mil-stores`. A long configuration list is summarised: failures and gaps are listed first,
/// up to 200 rows.
pub fn mil_stores(
    vl_eas_mps: f64,
    e: &alder_core::milspec_stores::Enumeration,
    status: &[alder_core::milspec_stores::Status],
) -> Analysis {
    use alder_core::milspec_stores::{Status, MARGIN, MIN_DAMPING};
    const SHOWN: usize = 200;
    let mut a = Analysis::new(
        AnalysisGroup::Military,
        "Store carriage configurations",
        "MIL-A-8870C(AS) 3.2.1.2 (Navy version)",
    );
    a.verification = "configurations follow 3.2.1.2 from your stores file; the flutter speeds and damping are yours and are not checked".into();
    let word = |s: &Status| match s {
        Status::Pass => "PASS",
        Status::Fail => "FAIL",
        Status::Incomplete => "INCOMPLETE",
        Status::Untested => "UNTESTED",
    };
    let count = |w: &str| status.iter().filter(|s| word(s) == w).count();
    a.notes.push(format!(
        "VL with stores {} m/s EAS, required flutter speed {} m/s (15 %), damping g >= {}.",
        num(vl_eas_mps, 1),
        num((1.0 + MARGIN) * vl_eas_mps, 1),
        MIN_DAMPING
    ));
    a.notes.push(format!(
        "{} configurations: {} pass, {} fail, {} incomplete (speed or damping missing), {} untested.",
        e.configurations.len(),
        count("PASS"),
        count("FAIL"),
        count("INCOMPLETE"),
        count("UNTESTED")
    ));
    let mut order: Vec<usize> = (0..e.configurations.len().min(status.len())).collect();
    order.sort_by_key(|&i| match status[i] {
        Status::Fail => 0,
        Status::Incomplete => 1,
        Status::Untested => 2,
        Status::Pass => 3,
    });
    if order.len() > SHOWN {
        a.notes.push(format!(
            "The first {SHOWN} are listed, failures and gaps first; run alder mil-stores for all of them."
        ));
        order.truncate(SHOWN);
    }
    a.table(
        "configurations",
        &[
            "Config",
            "Status",
            "Mass kg",
            "Lateral moment kg.m",
            "Tags",
            "Loading",
            "Clause",
        ],
        order
            .into_iter()
            .map(|i| {
                let c = &e.configurations[i];
                vec![
                    c.id.clone(),
                    word(&status[i]).into(),
                    num(c.mass_kg, 1),
                    num(c.lateral_moment_kgm, 1),
                    c.tags.join(" "),
                    c.description.clone(),
                    "3.2.1.2".into(),
                ]
            })
            .collect(),
    );
    a.limitations = e
        .not_covered
        .iter()
        .map(|m| format!("Not covered: {m}"))
        .collect();
    a.limitations.push("Only the equivalent-airspeed ratio is checked: check constant Mach and altitude with mil-flutter. Failure of pylon, rack and store supports (3.2.1.3c), external fuel sequencing (3.2.1.2.1) and mass-property variations (4.2.1.1.1.1) are not checked.".into());
    a.limitations.push(OUTSIDE_8870.into());
    a
}

/// `alder mil-misc`.
pub fn mil_misc(o: &alder_core::milspec_misc::Output) -> Analysis {
    use alder_core::milspec_misc::{Level, Unit, LBF};
    let mut a = military(
        "Miscellaneous loads",
        "MIL-A-8865B(AS) (Navy version)",
        "values and factors read from the page images; not compared with another tool or a test",
    );
    a.estimated = o.rows.iter().any(|r| r.case.starts_with("ESTIMATE"))
        || o.rows.iter().any(|r| r.clause.starts_with("3.10"));
    a.assumptions = o.assumptions.clone();
    let rows = o
        .rows
        .iter()
        .map(|r| {
            let (si, us) = match r.unit {
                Unit::Newton => (
                    format!("{} N", num(r.value, 0)),
                    format!("{} lb", num(r.value / LBF, 0)),
                ),
                Unit::NewtonMetre => (
                    format!("{} N m", num(r.value, 1)),
                    format!("{} ft-lb", num(r.value / (LBF * 0.3048), 1)),
                ),
                Unit::Pascal => (
                    format!("{} Pa", num(r.value, 0)),
                    format!("{} psf", num(r.value / (LBF / (0.3048 * 0.3048)), 1)),
                ),
                Unit::Joule => (
                    format!("{} J", num(r.value, 0)),
                    format!("{} ft-lb", num(r.value / (LBF * 0.3048), 0)),
                ),
            };
            vec![
                r.clause.into(),
                match r.level {
                    Level::Limit => "limit".into(),
                    Level::Ultimate => "ultimate".into(),
                },
                r.item.clone(),
                r.case.clone(),
                si,
                us,
            ]
        })
        .collect();
    a.table(
        "loads by clause",
        &["Clause", "Level", "Item", "Case", "Load", "Load (US)"],
        rows,
    );
    a
}

/// `alder mil-general`.
pub fn mil_general(o: &alder_core::milspec_general::Output) -> Analysis {
    let mut a = military(
        "Design gross weights and general strength rules",
        "MIL-A-8860B(AS) (Navy version)",
        "definitions read from the page images; the weight items and margins are yours",
    );
    a.assumptions = o.assumptions.clone();
    a.notes.push(format!(
        "Ultimate load = {} x limit load (3.1.3), except where a specific ultimate load is given.",
        o.ultimate_factor
    ));
    if let Some((v, why)) = o.limit_speed_eas_ms {
        a.notes.push(format!(
            "6.3.3.8 landing and takeoff limit speed: {} m/s EAS, {why}.",
            num(v, 1)
        ));
    }
    a.table(
        "design gross weights (6.3.2)",
        &["Clause", "Weight", "kg", "lb", "Used for"],
        o.weights
            .iter()
            .map(|w| {
                vec![
                    w.clause.into(),
                    w.name.into(),
                    num(w.kg, 0),
                    num(w.kg / 0.453_592_37, 0),
                    w.used_for.into(),
                ]
            })
            .collect(),
    );
    if !o.checks.is_empty() {
        a.table(
            "strength checks",
            &["Clause", "Item", "Check", "Result"],
            o.checks
                .iter()
                .map(|c| {
                    vec![
                        c.clause.into(),
                        c.item.clone(),
                        c.detail.clone(),
                        if c.pass { "PASS" } else { "FAIL" }.into(),
                    ]
                })
                .collect(),
        );
    }
    a
}

/// `alder mil-test`.
pub fn mil_test(r: &alder_core::milspec_test::Report) -> Analysis {
    use alder_core::milspec_test::Verdict;
    let mut a = military(
        "Ground test programme",
        "MIL-A-8867C(AS) with Amendment 1 (Navy version)",
        "tables and factors read from the page images; the programme inputs and test results are yours, and ALDER ran no test",
    );
    a.assumptions = r.assumptions.clone();
    a.limitations = r.not_computed.clone();
    a.notes.push(format!(
        "{}. Test articles (3.3): {}. Ultimate = {} x limit.",
        r.program,
        r.test_articles.join(", "),
        r.ultimate_factor
    ));
    a.table(
        "static test matrix, 3.4.1 Tables I to IX",
        &[
            "Test",
            "Phase",
            "Magnitude",
            "% of limit",
            "Component",
            "Condition",
        ],
        r.matrix
            .iter()
            .map(|x| {
                vec![
                    x.test.clone(),
                    x.phase.to_string(),
                    x.magnitude.words().into(),
                    num(x.pct_limit, 0),
                    x.component.clone(),
                    if x.special.is_empty() {
                        x.condition.clone()
                    } else {
                        format!("{} [{}]", x.condition, x.special)
                    },
                ]
            })
            .collect(),
    );
    if !r.omitted.is_empty() {
        a.table(
            "tests not applicable (feature not declared)",
            &["Test"],
            r.omitted.iter().map(|o| vec![o.clone()]).collect(),
        );
    }
    if !r.schedules.is_empty() {
        a.table(
            "3.3.4.4 load steps (up to 20 % of limit to limit load, 10 % to ultimate)",
            &[
                "Test",
                "Item",
                "Limit (or max design) load",
                "Test load",
                "Unit",
                "Steps, % of limit = load",
            ],
            r.schedules
                .iter()
                .map(|x| {
                    let steps = x
                        .steps
                        .iter()
                        .map(|p| format!("{:.0}%={:.1}", p.pct_limit, p.load))
                        .collect::<Vec<_>>()
                        .join("  ");
                    vec![
                        x.test.clone(),
                        x.label.clone(),
                        x.limit_load.to_string(),
                        num(x.test_load, 1),
                        x.unit.to_string(),
                        steps,
                    ]
                })
                .collect(),
        );
    }
    if !r.levels.is_empty() {
        a.table(
            "proof, pressure and other test levels",
            &["Clause", "Item", "Value", "Unit", "Basis"],
            r.levels
                .iter()
                .map(|l| {
                    vec![
                        l.clause.to_string(),
                        l.item.to_string(),
                        num(l.value, 3),
                        l.unit.to_string(),
                        l.basis.to_string(),
                    ]
                })
                .collect(),
        );
    }
    if let Some(d) = &r.drop {
        a.table(
            "drop tests, 3.5 Table X",
            &["Test", "Condition", "Weight", "Attitude", "Sinking speed"],
            d.rows
                .iter()
                .map(|x| {
                    vec![
                        x.test.clone(),
                        x.condition.clone(),
                        x.weight.clone(),
                        x.attitude.clone(),
                        x.sink.clone(),
                    ]
                })
                .collect(),
        );
        a.notes.push(format!(
            "Drop tests: {} kg, maximum design sinking speed {} ft/s ({}).",
            num(d.weight_kg, 0),
            num(d.design_sink_fps, 2),
            d.sink_source
        ));
        a.notes.extend(d.repeats.iter().cloned());
        let steps: Vec<String> = d.sink_steps_fps.iter().map(|v| num(*v, 2)).collect();
        a.notes.push(format!(
            "3.3.4.7 sinking speeds from 80 % of maximum design, steps not above 0.5 ft/s: {} ft/s.",
            steps.join(", ")
        ));
        for (v, main, nose) in &d.wheel_rpm {
            let f = |x: &Option<f64>| x.map_or_else(|| "-".into(), |x| num(x, 0));
            a.notes.push(format!(
                "3.5 touchdown {v} kn: pre-rotation main {} rpm, nose {} rpm (static rolling radius).",
                f(main),
                f(nose)
            ));
        }
    }
    if let Some(p) = &r.landing {
        a.notes.push(format!(
            "{}: scatter factor {}, {} repeated drops, {} fixture landings, {} gear retraction cycles.",
            p.clause, p.scatter_factor, p.drops, p.fixture, p.retraction_cycles
        ));
        let split = |x: &[u64; 4]| format!("{}/{}/{}/{}", x[0], x[1], x[2], x[3]);
        a.table(
            "repeated landings, 3.7.1.14 (attitudes of Table XI: tail low 0 deg / tail low 3 deg / mean 0 deg / mean 3 deg)",
            &[
                "Sinking speed ft/s",
                "Per life",
                "Required",
                "Drops",
                "From 3.5",
                "Fixture",
                "Drops by attitude",
                "Fixture by attitude",
            ],
            p.rows
                .iter()
                .map(|x| {
                    vec![
                        num(x.sink_fps, 2),
                        num(x.per_life, 1),
                        x.required.to_string(),
                        x.drops.to_string(),
                        x.credited.to_string(),
                        x.fixture.to_string(),
                        split(&x.drop_attitudes),
                        split(&x.fixture_attitudes),
                    ]
                })
                .collect(),
        );
    }
    if let Some(t) = &r.fatigue {
        a.notes.push(format!(
            "3.7.1 fatigue test: {} test hours to demonstrate, {} to terminate.",
            num(t.hours_demonstrate, 0),
            num(t.hours_terminate, 0)
        ));
        a.notes.push(format!(
            "Inspections (general, major): {}, {} to demonstrate; {}, {} to terminate.",
            t.inspections_demonstrate.0,
            t.inspections_demonstrate.1,
            t.inspections_terminate.0,
            t.inspections_terminate.1
        ));
        a.notes.extend(t.gear_sequence.iter().cloned());
        if let Some(c) = t.rig_capacity_n {
            a.notes.push(format!(
                "3.7.1.1 rig capability for maximum wing deflection: at least {} N (150 % of limit).",
                num(c, 0)
            ));
        }
    }
    if !r.releases.is_empty() {
        a.table(
            "3.3.1 tests to the required loads and sinking speeds complete 30 days before release",
            &["Item", "Release", "Complete by"],
            r.releases
                .iter()
                .map(|x| {
                    vec![
                        x.name.clone(),
                        x.release.clone(),
                        x.tests_complete_by.clone(),
                    ]
                })
                .collect(),
        );
    }
    if !r.checks.is_empty() {
        a.table(
            "checks of your results",
            &["Clause", "Item", "Result", "Detail"],
            r.checks
                .iter()
                .map(|c| {
                    let v = match c.verdict {
                        Verdict::Pass => "PASS",
                        Verdict::Fail => "FAIL",
                        Verdict::Incomplete => "INCOMPLETE",
                    };
                    vec![c.clause.clone(), c.item.clone(), v.into(), c.detail.clone()]
                })
                .collect(),
        );
    }
    a
}
