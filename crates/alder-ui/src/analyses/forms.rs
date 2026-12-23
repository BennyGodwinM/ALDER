//! The form of every command the Analyses screen runs: which flags it takes and how they are
//! typed. The server builds the command line from this list only, so a page cannot pass any other
//! flag (none of these writes a file). A test in `alder-cli` checks the list against the commands
//! the report knows and against the usage text.

#[derive(Clone, Copy)]
pub enum Kind {
    Number,
    Text,
    /// A flag with no value.
    Switch,
    Choice(&'static [(&'static str, &'static str)]),
    /// A flag given once per line.
    List,
    /// A file the command reads, sent as text. `positional`: given without a flag.
    File {
        positional: bool,
        accept: &'static str,
        example: Option<(&'static str, &'static str)>,
    },
}

pub struct Field {
    /// The flag without `--`, or the name of a positional file.
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    pub required: bool,
    /// Placeholder text.
    pub hint: &'static str,
}

pub struct Tool {
    pub command: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub basis: &'static str,
    /// Whether the command reads the open project.
    pub project: bool,
    pub fields: &'static [Field],
}

const fn field(key: &'static str, label: &'static str, kind: Kind) -> Field {
    Field {
        key,
        label,
        kind,
        required: false,
        hint: "optional",
    }
}
const fn num(key: &'static str, label: &'static str) -> Field {
    field(key, label, Kind::Number)
}
const fn text(key: &'static str, label: &'static str, hint: &'static str) -> Field {
    Field {
        hint,
        ..field(key, label, Kind::Text)
    }
}
const fn switch(key: &'static str, label: &'static str) -> Field {
    field(key, label, Kind::Switch)
}
const fn choice(
    key: &'static str,
    label: &'static str,
    options: &'static [(&'static str, &'static str)],
) -> Field {
    field(key, label, Kind::Choice(options))
}
const fn list(key: &'static str, label: &'static str, hint: &'static str) -> Field {
    Field {
        hint,
        ..field(key, label, Kind::List)
    }
}
const fn file(
    key: &'static str,
    label: &'static str,
    positional: bool,
    accept: &'static str,
    example: Option<(&'static str, &'static str)>,
) -> Field {
    field(
        key,
        label,
        Kind::File {
            positional,
            accept,
            example,
        },
    )
}
const fn required(mut f: Field) -> Field {
    f.required = true;
    f.hint = "required";
    f
}

macro_rules! example {
    ($path:literal) => {
        Some(($path, include_str!(concat!("../../../../examples/", $path))))
    };
}

const CSV: &str = ".csv,.txt,text/csv";
const TOML: &str = ".toml,text/plain";

const CLASSES: &[(&str, &str)] = &[
    ("VF", "VF / VA: fighter, attack"),
    ("VT", "VT: trainer"),
    ("VO", "VO: observation"),
    ("VU", "VU: utility"),
    ("VS", "VS: antisubmarine"),
    ("VP", "VW / VR / VP: patrol"),
];
const LANDING: &[(&str, &str)] = &[
    ("cb-a", "cb-a: carrier, 3.11.2(a)"),
    ("cb-bc", "cb-bc: carrier, 3.11.2(b)(c)"),
    ("cb-d", "cb-d: carrier, 3.11.2(d)"),
    ("flared", "flared field landing"),
    ("lbt", "lbt: land-based trainer"),
    ("stol", "stol"),
];
const SURFACES: &[(&str, &str)] = &[
    ("te-outboard", "Trailing edge, outboard"),
    ("te-mid", "Trailing edge, mid span"),
    ("te-inboard", "Trailing edge, inboard"),
    ("all-movable", "All-movable surface"),
    ("tab-short", "Tab, short span"),
    ("tab-long", "Tab, long span"),
    ("le-flap", "Leading edge flap"),
    ("wing-fold", "Wing fold"),
];

const MIL_CLASS: Field = choice("mil-class", "Airplane class (Table I)", CLASSES);
const MIL_CLASS_REQUIRED: Field = required(MIL_CLASS);
const MIL_BASIC: Field = num("mil-basic-kg", "Basic flight design gross weight, kg");
const CYLINDERS: Field = num("cylinders", "Engine cylinders (reciprocating)");

const FLIGHT: &str = "Flight loads";
const OTHER: &str = "Ground, water and cabin";
const MIL_AIR: &str = "MIL flight and gust";
const MIL_GROUND: &str = "MIL ground and carrier";
const MIL_LIFE: &str = "MIL fatigue, flutter and test";
const RECORDS: &str = "Records";

macro_rules! tool {
    ($command:literal, $name:literal, $group:expr, $basis:literal, $project:literal, [$($f:expr),* $(,)?]) => {
        Tool { command: $command, name: $name, group: $group, basis: $basis, project: $project, fields: &[$($f),*] }
    };
}

pub const TOOLS: &[Tool] = &[
    tool!(
        "tail",
        "Tail loads",
        FLIGHT,
        "14 CFR Part 23 or 25 tail conditions",
        true,
        []
    ),
    tool!(
        "flaps",
        "Flaps extended",
        FLIGHT,
        "14 CFR 23.345 or 25.345",
        true,
        []
    ),
    tool!(
        "highlift",
        "High lift and speed brakes",
        FLIGHT,
        "14 CFR 23.345, 23.373, 25.345, 25.373, 25.457",
        true,
        []
    ),
    tool!(
        "controls",
        "Control surfaces",
        FLIGHT,
        "14 CFR 23.391 to 23.415 or 25.391 to 25.415",
        true,
        []
    ),
    tool!(
        "roll",
        "Rolling",
        FLIGHT,
        "14 CFR 23.349 or 25.349; with a class, MIL-A-8861B(AS) 3.3.1",
        true,
        [
            MIL_CLASS,
            text("aileron", "Aileron override eta0:eta1:deg", "0.6:0.95:25"),
        ]
    ),
    tool!(
        "yaw",
        "Yaw and rudder",
        FLIGHT,
        "14 CFR 25.351, 25.353 and 23.367 or 25.367; with a class, MIL-A-8861B(AS) 3.3.3",
        true,
        [MIL_CLASS]
    ),
    tool!(
        "pitch",
        "Pitch manoeuvres",
        FLIGHT,
        "14 CFR 23.423 or 25.331(c); with a class, MIL-A-8861B(AS) 3.2.2",
        true,
        [
            MIL_CLASS,
            MIL_BASIC,
            num("cm-alpha-dot", "Cm alpha-dot, per rad (MIL)"),
        ]
    ),
    tool!(
        "engine",
        "Engine mount",
        FLIGHT,
        "14 CFR 23.361 to 23.371 or 25.361 to 25.371",
        true,
        [CYLINDERS]
    ),
    tool!(
        "gust",
        "Discrete gust",
        FLIGHT,
        "14 CFR 25.341(a)",
        true,
        [
            switch("quasi-steady", "Quasi-steady"),
            switch("correlated", "Correlated loads"),
            switch("lateral", "Lateral gust"),
            switch("multi-axis", "25.341(c) multi-axis (with lateral)"),
            switch("round-clock", "Round-the-clock (with lateral)"),
            switch(
                "nacelle",
                "25.341(c) nacelle loads, six directions (on its own)"
            ),
        ]
    ),
    tool!(
        "turbulence",
        "Continuous turbulence",
        FLIGHT,
        "14 CFR 25.341(b)",
        true,
        [
            switch("discrete", "Discrete gust too"),
            switch("correlated", "Correlated loads"),
            switch("lateral", "Lateral turbulence"),
            switch("quasi-steady", "Quasi-steady"),
        ]
    ),
    tool!(
        "fuel",
        "Zero and reserve fuel",
        FLIGHT,
        "14 CFR 23.343(c), 25.343(b)(1)",
        true,
        []
    ),
    tool!(
        "special",
        "Canard and tandem wing",
        FLIGHT,
        "14 CFR 23.302, 23.341(b), 23.347(b), 23.423",
        true,
        []
    ),
    tool!(
        "appendix-a",
        "Appendix A simplified",
        FLIGHT,
        "14 CFR Part 23 Appendix A",
        true,
        [CYLINDERS]
    ),
    tool!(
        "ground",
        "Ground loads",
        OTHER,
        "14 CFR 23.471 to 23.511 or 25.471 to 25.519",
        true,
        [num("n-inertia", "Inertia load factor override"),]
    ),
    tool!(
        "water",
        "Water loads",
        OTHER,
        "14 CFR 23.521 to 23.537 or 25.521 to 25.537",
        true,
        []
    ),
    tool!(
        "fuselage",
        "Fuselage and cabin",
        OTHER,
        "14 CFR 23.365 and 23.561 or 25.365 and 25.561",
        true,
        []
    ),
    tool!("truss", "Rear lift truss", OTHER, "14 CFR 23.369", true, []),
    tool!(
        "residual",
        "Residual strength",
        OTHER,
        "14 CFR 23.571 to 23.573, 25.571 and 25.302",
        true,
        []
    ),
    tool!(
        "mil-general",
        "Design weights (8860B)",
        MIL_AIR,
        "MIL-A-8860B(AS)",
        false,
        [required(file(
            "input",
            "Input file (TOML)",
            true,
            TOML,
            example!("mil/general_SYNTHETIC.toml")
        )),]
    ),
    tool!(
        "mil-gust",
        "Gust formulas",
        MIL_AIR,
        "MIL-A-8861B(AS) 3.5.1 and 3.5.2.2",
        true,
        [
            MIL_CLASS_REQUIRED,
            list("altitude-m", "Altitudes, m (one per line)", "0"),
            num("mcrit", "Critical Mach number"),
            num("htail-slope", "H-tail lift slope, per rad"),
            num("vtail-slope", "V-tail lift slope, per rad"),
            num("downwash", "Downwash de/da"),
            switch("low-altitude", "Low-altitude mission"),
            num("n-labs", "Low-altitude load factor n"),
            num("vad-ms", "Air delivery speed, m/s"),
            num("extended-slope", "Extended-surface lift slope"),
        ]
    ),
    tool!(
        "mil-flight",
        "Flight conditions",
        MIL_AIR,
        "MIL-A-8861B(AS) 3.1.7, 3.1.12, 3.1.13, 3.3.3.8",
        true,
        [
            MIL_CLASS,
            num("relief-pa", "Relief valve pressure, Pa"),
            num("valve-tol-pa", "Valve tolerance, Pa"),
            num("tab-area-m2", "Tab area, m2"),
            num("tab-cn-delta", "Tab Cn delta, per rad"),
            num("tab-deflection-deg", "Tab deflection, deg"),
            num("sideslip-deg", "Sideslip, deg"),
            num("speed-ms", "Speed, m/s"),
            num("fig1-a-m", "Figure 1 A, m"),
            num("fig1-b-m", "Figure 1 B, m"),
            num("fig1-c-m", "Figure 1 C, m"),
            num("htail-dihedral-deg", "H-tail dihedral, deg"),
            num("dsf-n", "Direct side force, N"),
            num("dsf-x-m", "Side force station x, m"),
        ]
    ),
    tool!(
        "mil-cg",
        "Design CG limits",
        MIL_AIR,
        "MIL-A-8861B(AS) 3.1.2 and MIL-A-8863C(AS) 3.2",
        true,
        [
            num("cg-fwd-m", "Forward CG, m"),
            num("cg-aft-m", "Aft CG, m"),
            num("mac-m", "Mean aerodynamic chord, m"),
            file(
                "stores",
                "Stores (TOML)",
                false,
                TOML,
                example!("mil/stores_SYNTHETIC.toml")
            ),
        ]
    ),
    tool!(
        "mil-translate",
        "Vertical translation",
        MIL_AIR,
        "MIL-A-8861B(AS) 3.2.2.2",
        true,
        [
            MIL_CLASS_REQUIRED,
            MIL_BASIC,
            num("dlc-dcl", "Upward DLC dCL"),
            num("dlc-dcl-down", "Downward DLC dCL (negative)"),
            num("dlc-x-m", "DLC station x, m"),
            num("tvc-n", "Upward TVC thrust, N"),
            num("tvc-down-n", "Downward TVC thrust, N"),
            num("tvc-x-m", "TVC station x, m"),
            num("ramp-s", "Application time, s"),
        ]
    ),
    tool!(
        "oei",
        "Engine-out fin loads",
        MIL_AIR,
        "MIL-A-8861B(AS) 3.3.3.5 and 3.3.3.6",
        true,
        [MIL_CLASS_REQUIRED, MIL_BASIC]
    ),
    tool!(
        "spin",
        "Spin inertia loads",
        MIL_AIR,
        "MIL-A-8861B(AS) 3.4",
        true,
        [
            MIL_CLASS_REQUIRED,
            choice(
                "engines",
                "Engine location",
                &[("wing", "Wing"), ("fuselage", "Fuselage")]
            ),
        ]
    ),
    tool!(
        "mil-misc",
        "Miscellaneous loads (8865B)",
        MIL_AIR,
        "MIL-A-8865B(AS)",
        false,
        [required(file(
            "input",
            "Input file (TOML)",
            true,
            TOML,
            example!("mil/misc_loads_SYNTHETIC.toml")
        )),]
    ),
    tool!(
        "mil-ground",
        "Ground handling",
        MIL_GROUND,
        "MIL-A-8863C(AS) 3.12 and 3.13",
        true,
        [
            num("landing-kg", "Landing design mass, kg"),
            list(
                "jack-point",
                "Jack points (one per line: name=static N)",
                "nose=12000"
            ),
        ]
    ),
    tool!(
        "mil-gear",
        "Gear and carrier",
        MIL_GROUND,
        "MIL-A-8863C(AS)",
        true,
        [
            num("n-ground", "Ground load factor n"),
            num("steering-torque-nm", "Steering torque, N m"),
            num("hook-n", "Arresting hook force, N"),
            switch("carrier", "Carrier based"),
            num("thrust-n", "Thrust, N"),
            num("holdback-deg", "Holdback angle, deg"),
            num("tow-n", "Tow force, N"),
            num("primary-mission-kg", "Primary mission mass, kg"),
            num("hook-radius-m", "Hook radius, m"),
            num("hook-z-m", "Hook height z, m"),
            num("bumper-x-m", "Tail bumper x (aft), m"),
            num("bumper-z-m", "Tail bumper z (up), m"),
            switch("bumper-skid", "Bumper is a skid or pad"),
            num("thrust-cold-n", "Thrust per engine at -60 F, N"),
        ]
    ),
    tool!(
        "mil-field",
        "Field roughness",
        MIL_GROUND,
        "MIL-A-8863C(AS) 3.9, 3.10.2, 3.11.3.7, 3.11.3.8",
        true,
        [
            choice(
                "type",
                "Airplane type (3.9)",
                &[
                    ("cb", "cb"),
                    ("lb", "lb"),
                    ("lbt", "lbt"),
                    ("stol", "stol"),
                    ("ski", "ski")
                ]
            ),
            num("max-speed-ms", "Maximum ground speed, m/s"),
            num("tire-k-npm", "Tire stiffness, N/m"),
            num("strut-k-npm", "Strut stiffness, N/m"),
            num("strut-c-nspm", "Strut damping, N s/m"),
            num("stroke-time-s", "Compression stroke time, s"),
            list("skew-deg", "Skew angles, deg (one per line)", "45"),
        ]
    ),
    tool!(
        "mil-landing",
        "Design sinking speed",
        MIL_GROUND,
        "MIL-A-8863C(AS) Table I",
        false,
        [
            required(choice("type", "Landing type", LANDING)),
            required(num("vpa-kn", "Power approach speed VPA, kn")),
        ]
    ),
    tool!(
        "mil-multivariate",
        "Landing impact conditions",
        MIL_GROUND,
        "MIL-A-8863C(AS) 3.11.3.1",
        false,
        [
            required(choice("type", "Landing type", LANDING)),
            required(num("vpa-kn", "Power approach speed VPA, kn")),
            required(list(
                "pitch-deg",
                "Pitch angle(s), deg (one or two, one per line)",
                ""
            )),
            num("lift-ratio", "Lift ratio"),
            switch("reduced-sigma", "Reduced sigma"),
            text("orders", "Orders", "1,2,8"),
        ]
    ),
    tool!(
        "mil-drop",
        "Drop test conditions",
        MIL_GROUND,
        "MIL-A-8863C(AS) 3.11.3.2",
        true,
        [
            required(choice("type", "Landing type", LANDING)),
            required(num("vpa-kn", "Power approach speed VPA, kn")),
            num("alpha-tail-down-deg", "Tail-down angle, deg"),
            num("cl-max-pa", "CL max, power approach"),
            num("cl-alpha-pa", "CL alpha, per rad"),
            num("alpha0-pa-deg", "Zero-lift angle, deg"),
            num("three-point-deg", "Three-point angle, deg"),
            num("landing-kg", "Landing mass, kg"),
            switch("reduced-sigma", "Reduced sigma"),
        ]
    ),
    tool!(
        "mil-supplement",
        "Supplementary conditions",
        MIL_GROUND,
        "MIL-A-8863C(AS) 3.8, 3.11.3, 3.14",
        false,
        [
            num("strut-pa", "Strut pressure, extended, Pa"),
            num("oil", "Oil volume, any unit"),
            num("tire-pa", "Tire pressure, Pa"),
            num("vpa-kn", "Power approach speed VPA, kn"),
            num("barricade-drag-n", "Barricade drag, N"),
            num("bumper-landing-n", "Tail bumper vertical load, N"),
            switch("bumper-skid", "Bumper is a skid or pad"),
            num("seat-g", "Seat peak vertical load factor, g"),
        ]
    ),
    tool!(
        "mil-bumper",
        "Over-rotation on take-off",
        MIL_GROUND,
        "MIL-A-8863C(AS) 3.14.5.2",
        true,
        [
            required(num("cl0", "CL at zero pitch")),
            required(num("takeoff-speed-ms", "Take-off speed, m/s")),
            required(num("bumper-x-m", "Tail bumper x (aft), m")),
            required(num("bumper-z-m", "Tail bumper z (up), m")),
            switch("bumper-skid", "Bumper is a skid or pad"),
            num("stroke-m", "Bumper stroke, m"),
            num("efficiency", "Bumper efficiency"),
            num("cm0", "Cm0"),
            num("cl-max", "CL max"),
            num("speed-step-ms", "Speed step, m/s"),
            num("thrust-n", "Thrust, N"),
            num("thrust-arm-m", "Thrust arm, m"),
        ]
    ),
    tool!(
        "mil-hoist",
        "Emergency hoisting",
        MIL_GROUND,
        "MIL-A-8863C(AS) 3.13.3.2",
        true,
        [
            text("hoist-m", "Hoist point x,y,z, m", "from the project"),
            num("azimuth-step-deg", "Azimuth step, deg"),
        ]
    ),
    tool!(
        "mil-deck",
        "Deck reactions",
        MIL_GROUND,
        "MIL-A-8863C(AS) Figures 2 to 7",
        false,
        [
            required(choice(
                "area",
                "Deck area",
                &[
                    ("catapult", "Catapult"),
                    ("carrier", "Carrier"),
                    ("amphibious", "Amphibious")
                ]
            )),
            required(num("rated-load-n", "Rated tire load, N")),
            required(num("tire-pa", "Tire pressure, Pa")),
            required(num("rated-tire-pa", "Rated tire pressure, Pa")),
            num("dual-spacing-m", "Dual wheel spacing, m"),
            list(
                "load-n",
                "Loads to check, N (one per line, name=value)",
                "main=90000"
            ),
        ]
    ),
    tool!(
        "mil-ski",
        "Ski load distribution",
        MIL_GROUND,
        "MIL-A-8863C(AS) 3.14.4",
        false,
        [
            required(num("length-m", "Ski length, m")),
            required(num("width-m", "Ski width, m")),
            num("vertical-n", "Vertical load, N"),
            num("drag-n", "Drag load, N"),
            num("side-n", "Side load, N"),
            num("pivot-m", "Pivot station x, m"),
            choice(
                "treadwise-ratio",
                "Treadwise ratio",
                &[("2", "2"), ("3", "3")]
            ),
        ]
    ),
    tool!(
        "mil-barricade",
        "Barricade straps",
        MIL_GROUND,
        "MIL-A-8863C(AS) 3.11.3.10, Figure 9",
        false,
        [
            required(num("drag-n", "Barricade drag, N")),
            required(num("sweep-deg", "Leading-edge sweep, deg")),
            required(num("span-m", "Span, m")),
            required(num("inboard-m", "Inboard strap station y, m")),
            num("straps-per-side", "Straps per side"),
        ]
    ),
    tool!(
        "mil-retract",
        "Gear retraction",
        MIL_GROUND,
        "MIL-A-8863C(AS) 3.14.1.2 and 3.14.1.3",
        false,
        [
            num("cda-m2", "Gear drag area CdA, m2"),
            num("limit-speed-ms", "Gear limit speed, m/s"),
            num("gear-mass-kg", "Gear mass, kg"),
            num("n-max", "Maximum load factor"),
            num("n-min", "Minimum load factor"),
            num("accel-rad-s2", "Retraction acceleration, rad/s2"),
            num("cg-radius-m", "Gear CG radius, m"),
            num("pivot-inertia-kgm2", "Inertia about pivot, kg m2"),
            num("vs-ms", "Stall speed, m/s"),
            num("rolling-radius-m", "Rolling radius, m"),
            num("wheel-inertia-kgm2", "Wheel inertia, kg m2"),
            num("rate-rad-s", "Retraction rate, rad/s"),
            num("brake-torque-nm", "Brake torque, N m"),
            num("wheels", "Wheels per leg"),
            num("mode-hz", "Leg mode frequency, Hz"),
        ]
    ),
    tool!(
        "mil-hook",
        "Arresting hook extension",
        MIL_GROUND,
        "MIL-A-8863C(AS) 3.14.2",
        false,
        [
            required(num("inertia-kgm2", "Hook inertia about pivot, kg m2")),
            required(num("mass-kg", "Hook mass, kg")),
            required(num("cg-radius-m", "CG radius, m")),
            required(num("up-deg", "Up angle, deg")),
            required(num("down-deg", "Down angle, deg")),
            required(num("drive-torque-nm", "Drive torque, N m")),
            required(num("stop-travel-deg", "Stop travel, deg")),
            required(num("stop-efficiency", "Stop efficiency")),
            num("stop-arm-m", "Stop arm, m"),
        ]
    ),
    tool!(
        "mil-spectrum",
        "Fatigue usage spectrum",
        MIL_LIFE,
        "MIL-A-8866C(AS)",
        false,
        [
            required(num("landings", "Landings per service life")),
            choice(
                "kind",
                "Landing kind",
                &[("non-flared", "Non-flared"), ("flared", "Flared")]
            ),
            num("vv-fps", "Mean sinking speed, ft/s"),
            num("sigma-fps", "Sinking speed sigma, ft/s"),
            choice("type", "Landing type (sinking speed from Table I)", LANDING),
            num("vpa-kn", "Power approach speed VPA, kn"),
            num("taxi-runs", "Taxi runs"),
            num("catapults", "Catapult take-offs"),
            num("arrestments", "Arrestments"),
            num("touch-and-go", "Touch-and-go landings"),
            num("gag-cycles", "Ground-air-ground cycles"),
            switch("transport", "Large transport (3.8 pressurization)"),
            file(
                "exceedance",
                "Maneuver exceedance table (CSV)",
                false,
                CSV,
                example!("mil/maneuver_exceedance_SYNTHETIC.csv")
            ),
            num("life-hours", "Service life, flight hours"),
            num("flight-hours", "Mean flight length, hours"),
            num("seed", "Random seed"),
            num("vh-fraction", "Fraction of life at VH (0 to 1)"),
        ]
    ),
    tool!(
        "mil-crack",
        "Crack growth",
        MIL_LIFE,
        "MIL-A-8866C(AS) 3.4",
        false,
        [
            required(file(
                "case",
                "Crack case (TOML)",
                true,
                TOML,
                example!("mil/crack_case_SYNTHETIC.toml")
            )),
            file(
                "spectrum",
                "Stress spectrum (CSV)",
                true,
                CSV,
                example!("mil/crack_spectrum_SYNTHETIC.csv")
            ),
            file(
                "sequence",
                "Maneuver sequence instead (CSV)",
                false,
                CSV,
                example!("mil/crack_sequence_SYNTHETIC.csv")
            ),
            num("stress-per-g-mpa", "Stress per g, MPa (with a sequence)"),
            num("stress-per-g-ksi", "or in ksi"),
            num("ground-stress-mpa", "Ground stress, MPa"),
            num("ground-stress-ksi", "or in ksi"),
            num("max-lifetimes", "Lifetimes to run"),
        ]
    ),
    tool!(
        "mil-flutter",
        "Flutter margin boundary",
        MIL_LIFE,
        "MIL-A-8870C(AS) 3.1",
        false,
        [
            required(file(
                "envelope",
                "Envelope (CSV)",
                true,
                CSV,
                example!("mil/flutter_envelope_SYNTHETIC.csv")
            )),
            num("aeroacoustic-pa", "Aeroacoustic pressure, Pa"),
            num("vibro-hours", "Vibroacoustic exposure, h"),
        ]
    ),
    tool!(
        "mil-balance",
        "Balance weights",
        MIL_LIFE,
        "MIL-A-8870C(AS) 3.2.1.1.1",
        false,
        [
            required(num("mass-kg", "Balance-weight mass, kg")),
            num("mode-hz", "Highest flutter-mode frequency, Hz"),
        ]
    ),
    tool!(
        "mil-divergence",
        "Torsional divergence",
        MIL_LIFE,
        "MIL-A-8870C(AS) 3.1.1a and 4.2.1.2",
        false,
        [required(file(
            "wing",
            "Wing (TOML)",
            true,
            TOML,
            example!("mil/divergence_wing_SYNTHETIC.toml")
        )),]
    ),
    tool!(
        "mil-stores",
        "Store carriage",
        MIL_LIFE,
        "MIL-A-8870C(AS) 3.2.1.2",
        false,
        [
            required(file(
                "stores",
                "Stores (TOML)",
                true,
                TOML,
                example!("mil/stores_SYNTHETIC.toml")
            )),
            file(
                "results",
                "Your flutter results (CSV)",
                false,
                CSV,
                example!("mil/stores_results_SYNTHETIC.csv")
            ),
            num("max", "Most configurations to list"),
        ]
    ),
    tool!(
        "mil-exposure",
        "Vibroacoustic exposure",
        MIL_LIFE,
        "MIL-A-8870C(AS) 3.1.2.1",
        false,
        [
            required(num("flight-hours", "Service life, flight hours")),
            required(num("catapults", "Catapult launches")),
            num("jbd", "Waits behind a raised JBD"),
            list(
                "condition",
                "Flight conditions (one per line: name=hours)",
                "low level=600"
            ),
        ]
    ),
    tool!(
        "mil-sonic",
        "Sonic fatigue",
        MIL_LIFE,
        "MIL-A-8870C(AS) 4.2.2.4",
        false,
        [required(file(
            "panel",
            "Panel (TOML)",
            true,
            TOML,
            example!("mil/sonic_panel_SYNTHETIC.toml")
        )),]
    ),
    tool!(
        "mil-test",
        "Ground test programme",
        MIL_LIFE,
        "MIL-A-8867C(AS)",
        false,
        [required(file(
            "program",
            "Programme file (TOML)",
            true,
            TOML,
            example!("mil/ground_tests_SYNTHETIC.toml")
        )),]
    ),
    tool!(
        "mil-check",
        "Flutter and fatigue checks",
        RECORDS,
        "MIL-A-8870C(AS) and MIL-A-8866C(AS)",
        false,
        [
            num("vl", "Limit speed VL, m/s EAS"),
            num("vflutter", "Flutter speed, m/s EAS"),
            num("g", "Damping coefficient g"),
            num("gain-db", "Gain margin, dB"),
            num("phase-deg", "Phase margin, deg"),
            choice("surface", "Control surface (freeplay)", SURFACES),
            num("freeplay-deg", "Total freeplay, deg"),
            num("service-life", "Service life, h"),
            num("analysis-life", "Analysis life, h"),
            num("test-life", "Full-scale test life, h"),
        ]
    ),
    tool!(
        "jssg",
        "JSSG-2006 record",
        RECORDS,
        "JSSG-2006",
        false,
        [required(file(
            "program",
            "Programme file (TOML)",
            true,
            TOML,
            example!("jssg/program_SYNTHETIC.toml")
        )),]
    ),
];
