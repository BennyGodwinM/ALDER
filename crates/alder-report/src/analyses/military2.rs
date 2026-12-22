//! Adapters for the further MIL-A-8861B(AS) and MIL-A-8863C(AS) commands: deck reactions, skis,
//! barricade, drop test, retraction, hook, tail bumper, design CG, general flight clauses, gust,
//! emergency hoisting and multivariate landing conditions.

use super::military::{issue_notes, military};
use crate::num;
use crate::results::Analysis;
use alder_core::milspec_barricade::{StrapLoads, STRAP_SPACING_M};
use alder_core::milspec_bumper::{Bumper, Outcome, Rotation};
use alder_core::milspec_cg::CgLimits;
use alder_core::milspec_deck::{Allowable, N_PER_LBF};
use alder_core::milspec_drop::DropTest;
use alder_core::milspec_flight::{SideForce, TailRow};
use alder_core::milspec_gust::Row as GustRow;
use alder_core::milspec_hook::{StopLoad, NOT_COMPUTABLE};
use alder_core::milspec_landing::SKEW_NOTE;
use alder_core::milspec_multivariate::{Case, Envelope};
use alder_core::milspec_retract::Retraction;
use alder_core::milspec_ski::SkiShape;

/// Flags of these commands, and the unit of each value, for [`super::flag_inputs`].
pub(super) const FLAGS: &[(&str, &str)] = &[
    ("--area", ""),
    ("--rated-load-n", "N"),
    ("--tire-pa", "Pa"),
    ("--rated-tire-pa", "Pa"),
    ("--dual-spacing-m", "m"),
    ("--load-n", "N"),
    ("--vertical-n", "N"),
    ("--drag-n", "N"),
    ("--side-n", "N"),
    ("--length-m", "m"),
    ("--width-m", "m"),
    ("--pivot-m", "m"),
    ("--treadwise-ratio", "to 1"),
    ("--sweep-deg", "deg"),
    ("--span-m", "m"),
    ("--inboard-m", "m"),
    ("--straps-per-side", ""),
    ("--three-point-deg", "deg"),
    ("--alpha-tail-down-deg", "deg"),
    ("--cl-max-pa", ""),
    ("--cl-alpha-pa", "per rad"),
    ("--alpha0-pa-deg", "deg"),
    ("--reduced-sigma", ""),
    ("--cda-m2", "m2"),
    ("--limit-speed-ms", "m/s"),
    ("--gear-mass-kg", "kg"),
    ("--n-max", ""),
    ("--n-min", ""),
    ("--accel-rad-s2", "rad/s2"),
    ("--cg-radius-m", "m"),
    ("--pivot-inertia-kgm2", "kg.m2"),
    ("--rate-rad-s", "rad/s"),
    ("--wheel-inertia-kgm2", "kg.m2"),
    ("--rolling-radius-m", "m"),
    ("--vs-ms", "m/s"),
    ("--wheels", ""),
    ("--brake-torque-nm", "N.m"),
    ("--inertia-kgm2", "kg.m2"),
    ("--up-deg", "deg"),
    ("--down-deg", "deg"),
    ("--drive-torque-nm", "N.m"),
    ("--stop-travel-deg", "deg"),
    ("--stop-efficiency", ""),
    ("--stop-arm-m", "m"),
    ("--cl0", ""),
    ("--cm0", ""),
    ("--cl-max", ""),
    ("--takeoff-speed-ms", "m/s"),
    ("--speed-step-ms", "m/s"),
    ("--thrust-arm-m", "m"),
    ("--stroke-m", "m"),
    ("--efficiency", ""),
    ("--cg-fwd-m", "m"),
    ("--cg-aft-m", "m"),
    ("--mac-m", "m"),
    ("--stores", ""),
    ("--relief-pa", "Pa"),
    ("--valve-tol-pa", "Pa"),
    ("--tab-area-m2", "m2"),
    ("--tab-cn-delta", "per rad"),
    ("--tab-deflection-deg", "deg"),
    ("--sideslip-deg", "deg"),
    ("--speed-ms", "m/s"),
    ("--fig1-a-m", "m"),
    ("--fig1-b-m", "m"),
    ("--fig1-c-m", "m"),
    ("--htail-dihedral-deg", "deg"),
    ("--dsf-n", "N"),
    ("--dsf-x-m", "m"),
    ("--altitude-m", "m"),
    ("--mcrit", ""),
    ("--htail-slope", "per rad"),
    ("--vtail-slope", "per rad"),
    ("--downwash", ""),
    ("--low-altitude", ""),
    ("--n-labs", ""),
    ("--vad-ms", "m/s"),
    ("--extended-slope", "per rad"),
    ("--hoist-m", "m"),
    ("--azimuth-step-deg", "deg"),
    ("--pitch-deg", "deg"),
    ("--lift-ratio", ""),
    ("--orders", ""),
];

/// A row of text cells followed by its clause.
fn cited(cells: &[&str], clause: &str) -> Vec<String> {
    cells
        .iter()
        .chain([&clause])
        .map(|c| (*c).to_string())
        .collect()
}

/// `alder mil-deck`. `loads` holds each gear load you gave: (name, N, within the allowable).
pub fn mil_deck(r: &Allowable, loads: &[(String, f64, bool)], notes: &[String]) -> Analysis {
    let mut a = military(
        "Allowable deck reactions",
        "MIL-A-8863C(AS) 3.10.1.1 and 3.11.3.6 (Navy version)",
        "DIGITISED from the nomograms and curves of the figures, read from the page images; the tire data and gear loads are yours and ALDER does not compute the gear loads",
    );
    a.notes = notes.to_vec();
    let clause = format!("{}, {}", r.area.clause(), r.area.figures());
    let force = |n: f64| format!("{} kips = {} N", num(n / N_PER_LBF / 1000.0, 1), num(n, 0));
    let mut rows = vec![
        cited(&["K", &num(r.k, 3)], &clause),
        cited(&["C = K P/p", &num(r.c, 1)], &clause),
        cited(&["single wheel", &force(r.single_n)], &clause),
    ];
    if let Some((spacing_in, ke)) = r.dual {
        rows.push(cited(
            &[
                &format!("dual wheels at {} in: Ke", num(spacing_in, 1)),
                &num(ke, 3),
            ],
            &clause,
        ));
    }
    rows.push(cited(
        &["allowable per gear unit", &force(r.allowable_n)],
        &clause,
    ));
    a.table(
        "allowable deck reaction per landing gear unit (DIGITISED from the figures)",
        &["Quantity", "Value", "Clause"],
        rows,
    );
    a.table(
        "your gear loads against the allowable",
        &[
            "Gear load",
            "Your load N",
            "Allowable N",
            "Result",
            "Clause",
        ],
        loads
            .iter()
            .map(|(name, load, ok)| {
                cited(
                    &[
                        name,
                        &num(*load, 0),
                        &num(r.allowable_n, 0),
                        if *ok { "PASS" } else { "FAIL" },
                    ],
                    &clause,
                )
            })
            .collect(),
    );
    a
}

/// One load component of `alder mil-ski`.
pub struct SkiLoad {
    /// "vertical", "drag" or "side".
    pub name: &'static str,
    pub load_n: f64,
    /// Name of the moment about the pivot; empty when there is none.
    pub axis: &'static str,
    pub shapes: Vec<SkiShape>,
    /// What the treadwise ratio gives for this component: (quantity, value).
    pub treadwise: (String, String),
}

/// `alder mil-ski`.
pub fn mil_ski(
    length_m: f64,
    width_m: f64,
    pivot_m: f64,
    loads: &[SkiLoad],
    notes: &[String],
) -> Analysis {
    let mut a = military(
        "Ski load distribution",
        "MIL-A-8863C(AS) 3.14.4 (Navy version)",
        "Figures 11 and 12 read from the page images (printed pp. 29 and 31); the figure shapes are taken as drawn and the total loads are yours",
    );
    a.notes.push(format!(
        "Ski length {length_m} m, width {width_m} m; x from the left end of Figure 11, moments about x = {pivot_m} m."
    ));
    a.assumptions = notes.to_vec();
    let clause = "3.14.4, Figure 11";
    for l in loads {
        let what = format!("{} load {} N", l.name, num(l.load_n, 0));
        a.table(
            &format!("{what}: line load N/m along the ski"),
            &[
                "Shape",
                "Description",
                "x=0",
                "X/4",
                "X/2",
                "3X/4",
                "X",
                "Clause",
            ],
            l.shapes
                .iter()
                .map(|s| {
                    let mut row = vec![format!("{:?}", s.shape), s.shape.description().into()];
                    row.extend(s.line_n_m.iter().map(|v| num(*v, 0)));
                    row.push(clause.into());
                    row
                })
                .collect(),
        );
        let moment = if l.axis.is_empty() {
            "Moment N.m".to_string()
        } else {
            format!("{} moment N.m", l.axis)
        };
        a.table(
            &format!("{what}: peak pressure and resultant"),
            &["Shape", "Peak Pa", "Resultant x m", &moment, "Clause"],
            l.shapes
                .iter()
                .map(|s| {
                    let m = if l.axis.is_empty() {
                        "-".into()
                    } else {
                        num(s.moment_nm, 0)
                    };
                    cited(
                        &[
                            &format!("{:?}", s.shape),
                            &num(s.peak_pa, 0),
                            &num(s.x_resultant_m, 3),
                            &m,
                        ],
                        clause,
                    )
                })
                .collect(),
        );
    }
    a.table(
        "treadwise distribution",
        &["Load", "Quantity", "Value", "Clause"],
        loads
            .iter()
            .map(|l| {
                cited(
                    &[l.name, &l.treadwise.0, &l.treadwise.1],
                    "3.14.4(b), Figure 12",
                )
            })
            .collect(),
    );
    a
}

/// `alder mil-barricade`.
pub fn mil_barricade(r: &StrapLoads, notes: &[String]) -> Analysis {
    let mut a = military(
        "Barricade strap loads",
        "MIL-A-8863C(AS) 3.11.3.10, Figure 9 (Navy version)",
        "clause text and Figures 8 and 9 read from the page images (printed pp. 21, 23 and 24); the drag force is yours and the equal sharing between straps is ALDER's assumption",
    );
    a.assumptions = notes.to_vec();
    let clause = "3.11.3.10, Figure 9";
    a.table(
        "wing leading-edge strap loads, ULTIMATE",
        &["Quantity", "Value", "Unit", "Clause"],
        vec![
            cited(
                &["straps per wing", &r.straps_per_side.to_string(), "-"],
                clause,
            ),
            cited(
                &["strap spacing (4 ft)", &num(STRAP_SPACING_M, 4), "m"],
                clause,
            ),
            cited(
                &["Ps on each strap, normal to LE", &num(r.ps_n, 0), "N"],
                clause,
            ),
            cited(&["aft component per strap", &num(r.aft_n, 0), "N"], clause),
            cited(
                &["inboard component per strap", &num(r.inboard_n, 0), "N"],
                clause,
            ),
        ],
    );
    a.table(
        "strap stations, mirrored on the other wing",
        &["Strap", "y m", "Clause"],
        r.stations_m
            .iter()
            .enumerate()
            .map(|(i, y)| cited(&[&(i + 1).to_string(), &num(*y, 3)], clause))
            .collect(),
    );
    if r.stations_m.is_empty() {
        a.notes
            .push("Strap stations not listed: the bunched position is your assumption.".into());
    }
    a
}

/// `alder mil-drop`.
pub fn mil_drop(r: &DropTest) -> Analysis {
    let mut a = military(
        "Drop test conditions",
        "MIL-A-8863C(AS) 3.11.3.2 (Navy version)",
        "clause text and Table I read from the page images; the leg energies are ALDER's estimate (0.5 m Vv^2 shared statically) and are not compared with test",
    );
    a.estimated = true;
    a.notes = issue_notes(&r.issues);
    a.notes.push(format!(
        "Lift = weight, landing mass {} kg; maximum sinking speed {} ft/s ({} m/s); touchdown speed {} to {} kn (mean {}).",
        num(r.mass_kg, 0),
        num(r.sink_fps, 2),
        num(r.sink_fps * 0.3048, 2),
        num(r.touchdown_kn[0], 1),
        num(r.touchdown_kn[2], 1),
        num(r.touchdown_kn[1], 1)
    ));
    let clause = "3.11.3.2";
    a.table(
        "drop test condition matrix",
        &[
            "No.",
            "Attitude",
            "Pitch deg",
            "Roll deg",
            "Touchdown kn",
            "Clause",
        ],
        r.cases
            .iter()
            .enumerate()
            .map(|(i, k)| {
                cited(
                    &[
                        &(i + 1).to_string(),
                        k.attitude,
                        &num(k.pitch_deg, 2),
                        &num(k.roll_deg, 1),
                        &num(k.touchdown_kn, 1),
                    ],
                    clause,
                )
            })
            .collect(),
    );
    a.table(
        "energy to absorb per leg (ESTIMATE)",
        &["Leg", "Three-point J", "Tail-down J", "Clause"],
        r.energy
            .iter()
            .map(|e| {
                let tail_down = if r.tail_down_deg.is_some() {
                    num(e.tail_down_j, 0)
                } else {
                    "-".into()
                };
                cited(&[&e.leg, &num(e.three_point_j, 0), &tail_down], clause)
            })
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a
}

/// `alder mil-retract`.
pub fn mil_retract(r: &Retraction) -> Analysis {
    let mut a = military(
        "Retraction and braking in air",
        "MIL-A-8863C(AS) 3.14.1.2 and 3.14.1.3 (Navy version)",
        "clause text read from the page images; the gear, actuator, wheel and brake data are yours and are not checked",
    );
    a.table(
        "loads on one gear leg",
        &["Load", "Value", "Unit", "Clause"],
        r.loads
            .iter()
            .map(|l| cited(&[&l.label, &num(l.value, 3), l.unit], l.clause))
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a.limitations = r
        .not_computed
        .iter()
        .map(|n| format!("Not computed: {n}"))
        .collect();
    a
}

/// `alder mil-hook`.
pub fn mil_hook(r: &StopLoad, notes: &[String]) -> Analysis {
    let mut a = military(
        "Arresting hook sudden extension",
        "MIL-A-8863C(AS) 3.14.2 (Navy version)",
        "clause text read from the page images; the stop load is ALDER's energy-balance estimate from your hook data and is not compared with test",
    );
    a.estimated = true;
    let clause = "3.14.2";
    let force = r.peak_force_n.map_or_else(
        || "not computed: needs --stop-arm-m".into(),
        |n| format!("{} N", num(n, 0)),
    );
    a.table(
        "stop load (ESTIMATE)",
        &["Quantity", "Value", "Clause"],
        vec![
            cited(
                &[
                    "energy at full extension",
                    &format!("{} J", num(r.energy_j, 0)),
                ],
                clause,
            ),
            cited(
                &[
                    "hook angular speed",
                    &format!("{} rad/s", num(r.speed_rad_s, 2)),
                ],
                clause,
            ),
            cited(
                &[
                    "peak stop torque about the pivot",
                    &format!("{} N.m", num(r.peak_torque_nm, 0)),
                ],
                clause,
            ),
            cited(&["peak stop force", &force], clause),
        ],
    );
    a.assumptions = notes.to_vec();
    a.limitations = vec![NOT_COMPUTABLE.into()];
    a
}

/// `alder mil-bumper`.
pub fn mil_bumper(r: &Bumper) -> Analysis {
    let mut a = military(
        "Tail bumper over-rotation",
        "MIL-A-8863C(AS) 3.14.5.2 (Navy version)",
        "clause text read from the page images; the rotation and bumper load are ALDER's one-degree-of-freedom estimate with your derivatives and are not compared with test",
    );
    a.estimated = true;
    a.notes = issue_notes(&r.issues);
    a.notes.push(format!(
        "Pitch attitude: static {} deg, bumper contact {} deg, 0.9 CL max {} deg.",
        num(r.ground_deg, 2),
        num(r.contact_deg, 2),
        num(r.limit_deg, 2)
    ));
    let clause = "3.14.5.2";
    let outcome = |x: &Rotation| match x.outcome {
        Outcome::NoRotation => "no rotation",
        Outcome::Returns => "falls back",
        Outcome::AttitudeLimit => "0.9 CLmax first",
        Outcome::Contact => "CONTACT",
    };
    a.table(
        "rotation per loading and speed (ESTIMATE)",
        &[
            "Loading",
            "Mass kg",
            "V m/s",
            "Outcome",
            "Pitch deg",
            "Rate rad/s",
            "Time s",
            "Note",
            "Clause",
        ],
        r.runs
            .iter()
            .map(|x| {
                cited(
                    &[
                        &x.condition,
                        &num(x.mass_kg, 0),
                        &num(x.speed_ms, 1),
                        outcome(x),
                        &num(x.pitch_deg, 2),
                        &num(x.rate_rad_s, 3),
                        &num(x.time_s, 2),
                        if x.liftoff { "lift-off" } else { "" },
                    ],
                    clause,
                )
            })
            .collect(),
    );
    a.table(
        "bumper loads at contact (ESTIMATE)",
        &[
            "Loading",
            "V m/s",
            "Vertical N",
            "Drag N",
            "Side N",
            "Clause",
        ],
        r.runs
            .iter()
            .filter_map(|x| {
                let [v, d, s] = x.load_n?;
                Some(cited(
                    &[
                        &x.condition,
                        &num(x.speed_ms, 1),
                        &num(v, 0),
                        &num(d, 0),
                        &num(s, 0),
                    ],
                    clause,
                ))
            })
            .collect(),
    );
    if !r.runs.iter().any(|x| x.outcome == Outcome::Contact) {
        a.notes
            .push("No bumper contact in the speeds and loadings run.".into());
    }
    a.assumptions = r.assumptions.clone();
    a
}

/// `alder mil-cg`.
pub fn mil_cg(r: &CgLimits, notes: &[String]) -> Analysis {
    let mut a = military(
        "Design centre of gravity positions",
        "MIL-A-8861B(AS) 3.1.2 and MIL-A-8863C(AS) 3.2 (Navy versions)",
        "3.1.2 and 3.2 read from the page images (printed pp. 4 and 3); the actual CG positions and store masses are yours",
    );
    a.notes.push(format!(
        "x in the contract frame (aft positive). MAC {} m; actual CG {} to {} m.",
        num(r.mac_m, 4),
        num(r.actual_fwd_m, 4),
        num(r.actual_aft_m, 4)
    ));
    a.table(
        "design CG limits",
        &["Tolerance m", "Design forward m", "Design aft m", "Clause"],
        r.limits
            .iter()
            .map(|l| {
                cited(
                    &[
                        &num(l.tolerance_m, 4),
                        &num(l.design_fwd_m, 4),
                        &num(l.design_aft_m, 4),
                    ],
                    l.clause,
                )
            })
            .collect(),
    );
    a.table(
        "ballast support structure, further tolerance on each end (1.0 % MAC)",
        &["Further tolerance m", "Clause"],
        vec![cited(&[&num(r.ballast_m, 4)], "8861B 3.1.2.1")],
    );
    if let Some(s) = &r.asymmetry {
        let clause = "8863C 3.2b";
        a.table(
            "asymmetric stores, rolling moment at 1 g (one side)",
            &["Quantity", "Moment N.m", "Clause"],
            vec![
                cited(
                    &[
                        &format!("largest single station ({}), before the 1.2", s.station),
                        &num(s.single_station_nm, 0),
                    ],
                    clause,
                ),
                cited(&["one side fully loaded", &num(s.one_side_nm, 0)], clause),
                cited(
                    &[
                        "required: lesser of 1.2 x single and one side",
                        &num(s.required_nm, 0),
                    ],
                    clause,
                ),
            ],
        );
    } else {
        a.notes.push(
            "8863C 3.2b asymmetric stores not computed: give --stores with the stations.".into(),
        );
    }
    a.assumptions = notes.to_vec();
    a
}

/// What `alder mil-flight` computed; a clause whose flags were not given is absent.
#[derive(Default)]
pub struct MilFlight {
    /// (clause and what it is combined with, Pa).
    pub pressure: Vec<(&'static str, f64)>,
    /// VL in m/s EAS and the load per tab in N.
    pub tab: Option<(f64, f64)>,
    pub tail: Vec<TailRow>,
    /// Sideslip in degrees, speed in m/s EAS and the two readings of the rolling moment in N.m.
    pub sideslip: Option<(f64, f64, [f64; 2])>,
    pub side_force: Vec<SideForce>,
    pub notes: Vec<String>,
}

/// `alder mil-flight`.
pub fn mil_flight(r: &MilFlight) -> Analysis {
    let mut a = military(
        "General flight clauses",
        "MIL-A-8861B(AS) 3.1.7, 3.1.12, 3.1.13 and 3.3.3.8 (Navy version)",
        "text, formula and Figure 1 read from the page images (printed pp. 6, 8 and 9); the tab, balancing and side force loads are estimates from your data and ALDER's models",
    );
    a.estimated = r.tab.is_some() || !r.tail.is_empty() || !r.side_force.is_empty();
    a.notes = r.notes.clone();
    a.table(
        "limit pressure differential",
        &["Combined with", "Differential Pa", "Clause"],
        r.pressure
            .iter()
            .map(|(what, p)| {
                // the engine's label starts with its clause number
                let (clause, with) = what.split_once(", ").unwrap_or(("3.1.7", what));
                cited(&[with, &num(*p, 0)], clause)
            })
            .collect(),
    );
    a.table(
        "tab load at VL, surfaces neutral (ESTIMATE from your CN-delta)",
        &["VL m/s EAS", "Load per tab N, +-", "Clause"],
        r.tab
            .iter()
            .map(|(vl, load)| cited(&[&num(*vl, 1), &num(*load, 0)], "3.1.12"))
            .collect(),
    );
    a.table(
        "unsymmetrical horizontal tail, (1 + x) and (1 - x), mirror too (ESTIMATE)",
        &[
            "Loading condition",
            "Point",
            "V m/s EAS",
            "n",
            "x",
            "Total N",
            "Heavy side N",
            "Light side N",
            "Clause",
        ],
        r.tail
            .iter()
            .map(|k| {
                cited(
                    &[
                        &k.condition,
                        &k.point,
                        &num(k.v_eas_ms, 1),
                        &num(k.n, 2),
                        &num(k.x, 2),
                        &num(k.total_n, 0),
                        &num(k.heavy_side_n, 0),
                        &num(k.light_side_n, 0),
                    ],
                    "3.1.13",
                )
            })
            .collect(),
    );
    a.table(
        "horizontal tail rolling moment in sideslip; take the larger magnitude",
        &[
            "Sideslip deg",
            "V m/s EAS",
            "+3B/C N.m",
            "-3B/C N.m",
            "Clause",
        ],
        r.sideslip
            .iter()
            .map(|(beta, v, m)| {
                cited(
                    &[&num(*beta, 1), &num(*v, 1), &num(m[0], 0), &num(m[1], 0)],
                    "3.1.13",
                )
            })
            .collect(),
    );
    a.table(
        "direct side force control, abrupt, at all speeds to VH (ESTIMATE)",
        &[
            "Loading condition",
            "Force N",
            "Limited",
            "ny at application",
            "Yaw accel rad/s2",
            "Balancing fin N",
            "ny balanced",
            "Clause",
        ],
        r.side_force
            .iter()
            .map(|s| {
                cited(
                    &[
                        &s.condition,
                        &num(s.force_n, 0),
                        if s.limited { "yes" } else { "no" },
                        &num(s.ny_abrupt, 2),
                        &num(s.yaw_accel_rad_s2, 3),
                        &num(s.fin_n, 0),
                        &num(s.ny_balanced, 2),
                    ],
                    "3.3.3.8",
                )
            })
            .collect(),
    );
    if a.tables.is_empty() {
        a.not_computed = Some("No clause was computed: give the pressurization, tab, sideslip or side force flags, or --mil-class for the 3.1.13 V-n points.".into());
    }
    a
}

/// `alder mil-gust`. `envelope` holds (altitude m, Yd/A ft/s TAS, scale L ft) per altitude.
pub fn mil_gust(
    class: &str,
    rows: &[GustRow],
    envelope: &[(f64, f64, f64)],
    notes: &[String],
) -> Analysis {
    let mut a = military(
        "Gust loads",
        "MIL-A-8861B(AS) 3.5 (Navy version)",
        "3.5.1 formulas, Figure 4 and the 3.5.2.2 gust velocities read from the page images (printed pp. 19 to 25); tail lift slopes and downwash are estimates unless you give them",
    );
    a.notes.push(format!(
        "Limit loads, class {class}. Tail gust loads act either way and add to the 1 g balancing load."
    ));
    let opt = |x: Option<f64>| x.map_or_else(|| "-".into(), |x| num(x, 0));
    a.table(
        "3.5.1 discrete gust, load factors",
        &[
            "Loading condition",
            "Speed",
            "Altitude m",
            "V m/s EAS",
            "Ude ft/s",
            "Mach",
            "Kw",
            "n up",
            "n down",
            "Clause",
        ],
        rows.iter()
            .map(|r| {
                cited(
                    &[
                        &r.condition,
                        r.speed,
                        &num(r.altitude_m, 0),
                        &num(r.v_eas_ms, 1),
                        &num(r.ude_fps, 1),
                        &num(r.mach, 3),
                        &num(r.kw, 3),
                        &num(r.n_up, 2),
                        &num(r.n_down, 2),
                    ],
                    r.clause,
                )
            })
            .collect(),
    );
    a.table(
        "3.5.1 discrete gust, tail loads (lift slopes and downwash ESTIMATED unless you gave them)",
        &[
            "Loading condition",
            "Speed",
            "Altitude m",
            "Htail balance N",
            "Htail gust N",
            "Vtail gust N",
            "Clause",
        ],
        rows.iter()
            .filter(|r| r.htail_gust_n.is_some() || r.vtail_gust_n.is_some())
            .map(|r| {
                cited(
                    &[
                        &r.condition,
                        r.speed,
                        &num(r.altitude_m, 0),
                        &opt(r.htail_balance_n),
                        &opt(r.htail_gust_n),
                        &opt(r.vtail_gust_n),
                    ],
                    r.clause,
                )
            })
            .collect(),
    );
    a.table(
        "design envelope at VH: limit increment = (Yd/A) x A, A from your dynamic analysis",
        &["Altitude m", "Yd/A ft/s TAS", "Scale L ft", "Clause"],
        envelope
            .iter()
            .map(|(h, yd, l)| cited(&[&num(*h, 0), &num(*yd, 1), &num(*l, 0)], "3.5.2.2"))
            .collect(),
    );
    a.limitations = notes.to_vec();
    a
}

/// What `alder mil-hoist` prints: the largest values over the computed rows.
pub struct MilHoist {
    /// (leg, component, load N, azimuth deg, cable N, loading condition).
    pub largest: Vec<(String, &'static str, f64, f64, f64, String)>,
    /// Largest cable load: (N, azimuth deg, loading condition).
    pub cable: Option<(f64, f64, String)>,
    /// (loading condition, azimuths where the airplane cannot rest on all wheels).
    pub tipping: Vec<(String, String)>,
    pub assumptions: Vec<String>,
}

/// `alder mil-hoist`.
pub fn mil_hoist(r: &MilHoist) -> Analysis {
    let mut a = military(
        "Emergency hoisting",
        "MIL-A-8863C(AS) 3.13.3.2 (Navy version)",
        "conditions read from the page image (printed p. 25); the split of the friction between the locked wheels is indeterminate and ALDER's estimate",
    );
    a.estimated = true;
    a.notes.push("Limit loads: wheels on a 45 degree plane at every azimuth, vertical load factor 2.0, vertical cable.".into());
    let clause = "3.13.3.2";
    a.table(
        "largest load per wheel over every azimuth, loading and cable tension (body axes)",
        &[
            "Leg",
            "Component",
            "Load N",
            "Azimuth deg",
            "Cable N",
            "Loading condition",
            "Clause",
        ],
        r.largest
            .iter()
            .map(|(leg, what, load, az, cable, condition)| {
                cited(
                    &[
                        leg,
                        what,
                        &num(*load, 0),
                        &num(*az, 1),
                        &num(*cable, 0),
                        condition,
                    ],
                    clause,
                )
            })
            .collect(),
    );
    a.table(
        "largest cable load with all wheels on the plane",
        &["Cable N", "Azimuth deg", "Loading condition", "Clause"],
        r.cable
            .iter()
            .map(|(n, az, condition)| cited(&[&num(*n, 0), &num(*az, 1), condition], clause))
            .collect(),
    );
    a.table(
        "no equilibrium on all wheels",
        &["Loading condition", "Azimuths deg", "Clause"],
        r.tipping
            .iter()
            .map(|(condition, az)| cited(&[condition, az], clause))
            .collect(),
    );
    a.assumptions = r.assumptions.clone();
    a
}

/// The most multivariate cases the report lists; a longer set is summarised.
const CASES_SHOWN: usize = 200;

/// `alder mil-multivariate`. `pitch_means` are your mean pitch angles in degrees.
pub fn mil_multivariate(pitch_means: &[f64], e: &Envelope, notes: &[String]) -> Analysis {
    let mut a = military(
        "Multivariate landing impact conditions",
        "MIL-A-8863C(AS) 3.11.3.1, Table I (Navy version)",
        "clause text and Table I read from the page images (printed pp. 11 to 15); the cases are ALDER's sample of the constant-PT surface, and the dynamic analysis of each case is yours",
    );
    a.notes.push(format!(
        "Table I: P0 {:e}, PT {:e}. {} cases, a sample of the constant-PT surface.",
        e.p0,
        e.pt,
        e.cases.len()
    ));
    if e.variables.iter().any(|v| v.skew != 0.0) {
        a.notes.push(format!("Skewed sinking speed: {SKEW_NOTE}."));
    }
    let clause = "3.11.3.1";
    a.table(
        "variables, means for the first pitch angle",
        &[
            "Variable",
            "Mean",
            "Sigma",
            "Skew",
            "Extreme min",
            "Extreme max",
            "Clause",
        ],
        e.variables
            .iter()
            .map(|v| {
                cited(
                    &[
                        v.name,
                        &num(v.mean, 3),
                        &num(v.sigma, 3),
                        &v.skew.to_string(),
                        &num(v.min, 3),
                        &num(v.max, 3),
                    ],
                    clause,
                )
            })
            .collect(),
    );
    a.table(
        "cases by pitch mean and number of variables off their means",
        &["Mean pitch deg", "Variables off mean", "Cases", "Clause"],
        e.cases
            .chunk_by(|x, y| (x.pitch_index, x.order) == (y.pitch_index, y.order))
            .map(|g| {
                cited(
                    &[
                        &num(pitch_means[g[0].pitch_index], 2),
                        &g[0].order.to_string(),
                        &g.len().to_string(),
                    ],
                    clause,
                )
            })
            .collect(),
    );
    if e.cases.len() > CASES_SHOWN {
        a.notes.push(format!(
            "The {} cases are summarised, not listed (more than {CASES_SHOWN}); run alder mil-multivariate with --csv for all of them, or give fewer --orders.",
            e.cases.len()
        ));
    } else {
        // at most eight variables: the speeds in one table, the attitudes in another
        let split = 3.min(e.variables.len());
        let cases = |a: &mut Analysis, caption: &str, range: std::ops::Range<usize>, rate: bool| {
            let mut head = vec!["Case"];
            head.extend(e.variables[range.clone()].iter().map(|v| v.name));
            if rate {
                head.extend(["pitch_rate_deg_s", "clipped"]);
            }
            head.push("Clause");
            let row = |(i, c): (usize, &Case)| {
                let mut row = vec![(i + 1).to_string()];
                row.extend(c.values[range.clone()].iter().map(|x| num(*x, 3)));
                if rate {
                    row.push(num(c.pitch_rate_deg_s, 4));
                    row.push(if c.clipped { "yes" } else { "no" }.into());
                }
                row.push(clause.into());
                row
            };
            a.table(
                caption,
                &head,
                e.cases.iter().enumerate().map(row).collect(),
            );
        };
        cases(&mut a, "cases: speeds", 0..split, false);
        cases(&mut a, "cases: attitudes", split..e.variables.len(), true);
    }
    a.assumptions = notes.to_vec();
    a
}
