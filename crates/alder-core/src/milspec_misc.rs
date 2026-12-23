//! MIL-A-8865B(AS) miscellaneous loads (20 May 1987, Navy version).
//!
//! Every number is read from the page images (printed pp. 2 to 10). The inputs are SI; the specification is in US
//! units, so each value is converted once from the printed figure. 3.1: the loads of 3.2, 3.3 and 3.4 are ultimate,
//! all others are limit (3.8.2 states its own loads as ultimate).
//!
//! Where the clause gives no method (refuelling probe impact and gust, parachute drag) the result is an **ESTIMATE**
//! from the user's data and is labelled as one.

use serde::{Deserialize, Serialize};

/// Newtons per pound force.
pub const LBF: f64 = 4.448_221_615_260_5;
const LB: f64 = 0.453_592_37;
const FT: f64 = 0.3048;
const IN: f64 = 0.0254;
const KT: f64 = 1852.0 / 3600.0;
const PSF: f64 = LBF / (FT * FT);
const PSI: f64 = LBF / (IN * IN);
const G: f64 = 9.806_65;
const RHO0: f64 = crate::atmosphere::RHO0;

/// Table I column: which row of seat load factors applies.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SeatRow {
    /// All carrier-based airplanes, and land-based airplanes not listed below.
    CarrierOrCombat,
    /// Land-based VR, VP, VE, VS, VU, VA or VT.
    LandSupport,
    /// Land-based VC.
    LandCargo,
}

impl SeatRow {
    /// `(pilot and flight deck, other crew, passengers and troops)` longitudinal ultimate factors, Table I.
    pub fn factors(self) -> (f64, f64) {
        match self {
            SeatRow::CarrierOrCombat => (40.0, 40.0),
            SeatRow::LandSupport => (20.0, 20.0),
            SeatRow::LandCargo => (20.0, 10.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Station {
    /// Pilot and other flight deck crew (the higher Table I column); the default.
    #[default]
    FlightDeck,
    /// Non-flight-deck crew, passengers and troops.
    Cabin,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrashItem {
    pub name: String,
    /// Mass with occupant or contents; for a fuel tank the dry mass.
    pub mass_kg: f64,
    #[serde(default)]
    pub station: Station,
    /// Total internal fuel capacity, for a fuel tank: half of it is added (3.2).
    #[serde(default)]
    pub internal_fuel_kg: Option<f64>,
    /// Ultimate longitudinal factor from the applicable seat specification, which replaces Table I (3.2.1).
    #[serde(default)]
    pub seat_spec_longitudinal: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AtoUnit {
    pub name: String,
    /// Rated thrust at 60 deg F.
    pub rated_thrust_n: f64,
    /// Weight of the fully loaded unit.
    pub unit_mass_kg: f64,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Half {
    Lower,
    Upper,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DitchCover {
    pub name: String,
    /// Station aft of the most forward point of the airplane structure.
    pub x_m: f64,
    pub area_m2: f64,
    pub half: Half,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ditching {
    /// Overall length of the airplane.
    pub length_m: f64,
    #[serde(default)]
    pub covers: Vec<DitchCover>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum FloorUse {
    Personnel,
    LowDensityCargo,
    Cargo,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Floor {
    pub name: String,
    #[serde(rename = "use")]
    pub usage: FloorUse,
    pub area_m2: f64,
    /// Weight-and-balance limit of the area, if any (3.5).
    #[serde(default)]
    pub max_load_kg: Option<f64>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Cockpit {
    Stick,
    Wheel,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum OperatedBy {
    /// Crank wheel or lever worked by push or pull.
    CrankOrLever,
    /// Small wheel or knob worked only by twisting.
    TwistKnob,
    /// Small wheel or knob worked only by push or pull.
    PushPullKnob,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperatingControl {
    /// Flap, tab, stabilizer, spoiler, gear, hook or wing fold.
    pub name: String,
    pub kind: OperatedBy,
    /// Radius of the crank, wheel or lever; needed for `crank-or-lever`.
    #[serde(default)]
    pub radius_m: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PilotControls {
    #[serde(default)]
    pub lateral: Option<Cockpit>,
    #[serde(default)]
    pub longitudinal: Option<Cockpit>,
    #[serde(default)]
    pub rudder_pedals: bool,
    #[serde(default)]
    pub brake_pedals: bool,
    #[serde(default)]
    pub dual: bool,
    #[serde(default)]
    pub duplicate: bool,
    #[serde(default)]
    pub powered: bool,
    #[serde(default)]
    pub operating: Vec<OperatingControl>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Surface {
    Aileron,
    Elevator,
    Rudder,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindSurface {
    pub name: String,
    pub surface: Surface,
    /// Area aft of the hinge line of one surface.
    pub area_m2: f64,
    /// Average chord aft of the hinge line.
    pub mean_chord_m: f64,
    /// Optional `[[span station m, chord aft of hinge m], ...]` of one surface, for the exact load on a tapered one.
    #[serde(default)]
    pub chord_stations_m: Option<Vec<[f64; 2]>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Probe {
    /// Mast stiffness at the probe tip, for the impact estimate.
    #[serde(default)]
    pub tip_stiffness_n_per_m: Option<f64>,
    /// Probe and mast normal-force slope times reference area (m2 per radian), for the gust estimate.
    #[serde(default)]
    pub gust_slope_area_m2: Option<f64>,
    /// Flight speed (EAS) of the gust estimate.
    #[serde(default)]
    pub speed_eas_ms: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refuelling {
    /// Receiver with a probe (3.8.1.1 to 3.8.1.3).
    #[serde(default)]
    pub probe: Option<Probe>,
    /// Tanker trailing a drogue (3.8.1.4).
    #[serde(default)]
    pub tanker: bool,
    /// Receiver with a flying-boom slipway and receptacle (3.8.2).
    #[serde(default)]
    pub boom_receptacle: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parachute {
    /// Drag coefficient times area of the deployed chute.
    pub cd_area_m2: f64,
    /// Limit speed in the landing configuration, V_LF (EAS), for deployment in flight.
    #[serde(default)]
    pub v_lf_eas_ms: Option<f64>,
    /// Stalling speed in the landing configuration, V_SF (EAS), for deployment after touchdown (1.3 V_SF).
    #[serde(default)]
    pub v_sf_eas_ms: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    /// Table I row; needed for crash items.
    #[serde(default)]
    pub seat_row: Option<SeatRow>,
    /// Maximum symmetrical flight limit load factor, for floors (3.5).
    #[serde(default)]
    pub n_z: Option<f64>,
    #[serde(default)]
    pub crash_items: Vec<CrashItem>,
    /// Litter installations (3.2.2), by name.
    #[serde(default)]
    pub litters: Vec<String>,
    #[serde(default)]
    pub assisted_takeoff: Vec<AtoUnit>,
    #[serde(default)]
    pub ditching: Option<Ditching>,
    #[serde(default)]
    pub floors: Vec<Floor>,
    #[serde(default)]
    pub pilot_controls: Option<PilotControls>,
    #[serde(default)]
    pub tail_to_wind: Vec<WindSurface>,
    #[serde(default)]
    pub refuelling: Option<Refuelling>,
    /// External stores (3.9), by name.
    #[serde(default)]
    pub external_stores: Vec<String>,
    #[serde(default)]
    pub parachute: Option<Parachute>,
}

/// Limit or ultimate, as the specification states it.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Limit,
    Ultimate,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Unit {
    /// Force, N.
    Newton,
    /// Moment, N m.
    NewtonMetre,
    /// Pressure, Pa.
    Pascal,
    /// Energy, J.
    Joule,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Row {
    pub clause: &'static str,
    pub item: String,
    pub case: String,
    pub value: f64,
    pub unit: Unit,
    pub level: Level,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Output {
    pub rows: Vec<Row>,
    pub assumptions: Vec<String>,
}

impl Output {
    fn push(
        &mut self,
        clause: &'static str,
        item: &str,
        case: impl Into<String>,
        value: f64,
        unit: Unit,
        level: Level,
    ) {
        self.rows.push(Row {
            clause,
            item: item.into(),
            case: case.into(),
            value,
            unit,
            level,
        });
    }

    fn note(&mut self, s: &str) {
        self.assumptions.push(s.into());
    }
}

/// Parse the TOML input.
pub fn parse(text: &str) -> Result<Input, String> {
    crate::input::check_toml(text)?;
    toml::from_str(text).map_err(|e| format!("could not read the MIL-A-8865B input file: {e}"))
}

fn positive(what: &str, v: f64) -> Result<f64, String> {
    if v.is_finite() && v > 0.0 {
        Ok(v)
    } else {
        Err(format!("{what} must be above zero"))
    }
}

/// Table II: `(area letter, from, to (fraction of length), lower half psi, upper half psi)`.
const DITCH: [(&str, f64, f64, f64, f64); 5] = [
    ("a", 0.00, 0.05, 12.0, 12.0),
    ("b", 0.05, 0.10, 12.0, 6.0),
    ("c", 0.10, 0.25, 8.0, 0.0),
    ("d", 0.25, 0.60, 6.0, 0.0),
    ("e", 0.60, 0.80, 4.0, 0.0),
];

/// Table III crank, wheel or lever force: `(1 + R) / 3 x 50` lb with R in inches, kept within 50 to 150 lb.
pub fn crank_force_n(radius_m: f64) -> f64 {
    ((1.0 + radius_m / IN) / 3.0 * 50.0).clamp(50.0, 150.0) * LBF
}

/// 3.7 hinge moment `H = 16.5 c S` (ft-lb, c in ft, S in ft2), returned in N m.
pub fn wind_hinge_moment_nm(mean_chord_m: f64, area_m2: f64) -> f64 {
    16.5 * (mean_chord_m / FT) * (area_m2 / (FT * FT)) * LBF * FT
}

/// Total load on a surface whose pressure rises linearly from zero at the hinge to a trailing-edge value proportional
/// to the local chord, for hinge moment `h_nm`. With `p_TE = k c`: `P = k/2 ∫c² dy`, `H = k/3 ∫c³ dy`.
/// Without chord stations the chord is constant and `P = 3 H / (2 c)`.
pub fn wind_load_n(h_nm: f64, mean_chord_m: f64, stations: Option<&[[f64; 2]]>) -> f64 {
    let Some(st) = stations else {
        return 1.5 * h_nm / mean_chord_m;
    };
    let (mut i2, mut i3) = (0.0, 0.0);
    for w in st.windows(2) {
        let (dy, a, b) = (w[1][0] - w[0][0], w[0][1], w[1][1]);
        // Exact integrals of a linear chord.
        i2 += dy * (a * a + a * b + b * b) / 3.0;
        i3 += dy * (a * a * a + a * a * b + a * b * b + b * b * b) / 4.0;
    }
    1.5 * h_nm * i2 / i3
}

fn crash(i: &Input, o: &mut Output) -> Result<(), String> {
    if i.crash_items.is_empty() {
        return Ok(());
    }
    let row = i.seat_row.ok_or(
        "crash items need seat_row: \"carrier-or-combat\", \"land-support\" or \"land-cargo\"",
    )?;
    let (deck, cabin) = row.factors();
    for c in &i.crash_items {
        let mut mass = positive(&format!("crash item '{}' mass_kg", c.name), c.mass_kg)?;
        if let Some(f) = c.internal_fuel_kg {
            mass += 0.5 * positive(&format!("crash item '{}' internal_fuel_kg", c.name), f)?;
        }
        let n = match c.seat_spec_longitudinal {
            Some(n) => positive(
                &format!("crash item '{}' seat_spec_longitudinal", c.name),
                n,
            )?,
            None => match c.station {
                Station::FlightDeck => deck,
                Station::Cabin => cabin,
            },
        };
        let w = mass * G;
        let f = n * w;
        o.push(
            "3.2.1",
            &c.name,
            format!("forward {n} g"),
            f,
            Unit::Newton,
            Level::Ultimate,
        );
        let a = 20.0_f64.to_radians();
        o.push(
            "3.2.1",
            &c.name,
            format!("{n} g at 20 deg azimuth: forward part"),
            f * a.cos(),
            Unit::Newton,
            Level::Ultimate,
        );
        o.push(
            "3.2.1",
            &c.name,
            format!("{n} g at 20 deg azimuth: side part (either side)"),
            f * a.sin(),
            Unit::Newton,
            Level::Ultimate,
        );
        o.push(
            "3.2.1",
            &c.name,
            format!("down {} g", 0.5 * n),
            0.5 * f,
            Unit::Newton,
            Level::Ultimate,
        );
    }
    o.note("3.2: Table I is applied to seats and to the other listed items alike; the higher flight deck column unless station = \"cabin\". The vertical factor is half the longitudinal one and the two act separately. Items whose failure could not injure anyone or block escape may be neglected.");
    if i.crash_items.iter().any(|c| c.internal_fuel_kg.is_some()) {
        o.note("3.2: a fuel tank carries its dry mass plus half of the total internal fuel.");
    }
    Ok(())
}

fn litters(i: &Input, o: &mut Output) {
    let w = 250.0 * LBF;
    for name in &i.litters {
        for (case, n) in [
            ("forward", 8.0),
            ("to the right", 1.5),
            ("to the left", 1.5),
            ("down", 4.5),
            ("up", 2.0),
        ] {
            o.push(
                "3.2.2",
                name,
                format!("{case} {n} g on a 250 lb litter"),
                n * w,
                Unit::Newton,
                Level::Ultimate,
            );
        }
    }
}

fn ato(i: &Input, o: &mut Output) -> Result<(), String> {
    for u in &i.assisted_takeoff {
        let t = positive(
            &format!("unit '{}' rated_thrust_n", u.name),
            u.rated_thrust_n,
        )?;
        let w = positive(&format!("unit '{}' unit_mass_kg", u.name), u.unit_mass_kg)? * G;
        o.push(
            "3.3",
            &u.name,
            "forward 2.5 x rated thrust (60 F)",
            2.5 * t,
            Unit::Newton,
            Level::Ultimate,
        );
        for (case, n) in [
            ("inertia down 3.0 W", 3.0),
            ("inertia up 1.5 W", 1.5),
            ("inertia right or left 1.5 W", 1.5),
        ] {
            o.push("3.3", &u.name, case, n * w, Unit::Newton, Level::Ultimate);
        }
    }
    if !i.assisted_takeoff.is_empty() {
        o.note("3.3: an airplane loading condition. The 2.5 x thrust acts alone and in combination with all critical combinations of the listed inertia loads at the unit attachments.");
    }
    Ok(())
}

fn ditching(i: &Input, o: &mut Output) -> Result<(), String> {
    let Some(d) = &i.ditching else {
        return Ok(());
    };
    let l = positive("ditching.length_m", d.length_m)?;
    for (area, from, to, lower, upper) in DITCH {
        for (half, psi) in [("lower", lower), ("upper", upper)] {
            o.push(
                "3.4.1",
                &format!("area {area} ({:.2} to {:.2} m)", from * l, to * l),
                format!("{half} half"),
                psi * PSI,
                Unit::Pascal,
                Level::Ultimate,
            );
        }
    }
    // Load of every cover in each area; a cover on a boundary takes the more forward (higher pressure) area.
    let mut by_area = [0.0_f64; 5];
    for c in &d.covers {
        let a = positive(&format!("cover '{}' area_m2", c.name), c.area_m2)?;
        if !(c.x_m.is_finite() && c.x_m >= 0.0 && c.x_m <= l) {
            return Err(format!("cover '{}' x_m must lie within the length", c.name));
        }
        let frac = c.x_m / l;
        match DITCH.iter().position(|r| frac <= r.2 + 1e-12) {
            Some(k) => {
                let psi = match c.half {
                    Half::Lower => DITCH[k].3,
                    Half::Upper => DITCH[k].4,
                };
                let load = psi * PSI * a;
                by_area[k] += load;
                o.push(
                    "3.4.1",
                    &c.name,
                    format!("area {}, {psi} psi", DITCH[k].0),
                    load,
                    Unit::Newton,
                    Level::Ultimate,
                );
            }
            None => o.push(
                "3.4.1",
                &c.name,
                "aft of 80 %: no pressure specified",
                0.0,
                Unit::Newton,
                Level::Ultimate,
            ),
        }
    }
    if !d.covers.is_empty() {
        for k in 0..4 {
            let load = by_area[k] + by_area[k + 1];
            if load > 0.0 {
                o.push(
                    "3.4.1",
                    "carry-through",
                    format!("areas {} and {} together", DITCH[k].0, DITCH[k + 1].0),
                    load,
                    Unit::Newton,
                    Level::Ultimate,
                );
            }
        }
        o.note("3.4.1: the listed covers are taken to be loaded over their whole area by the pressure at their station; a cover spanning two areas should be split into two entries.");
    }
    o.note("3.4: the aim is no failure that would sink the airplane quickly, injure the crew or block escape; local failures short of complete rupture need not be prevented.");
    Ok(())
}

fn floors(i: &Input, o: &mut Output) -> Result<(), String> {
    if i.floors.is_empty() {
        return Ok(());
    }
    let n = positive("n_z", i.n_z.unwrap_or(f64::NAN)).map_err(|_| {
        "floors need n_z, the maximum symmetrical flight limit load factor".to_string()
    })?;
    for f in &i.floors {
        let a = positive(&format!("floor '{}' area_m2", f.name), f.area_m2)?;
        let psf = match f.usage {
            FloorUse::Personnel => 75.0,
            FloorUse::LowDensityCargo => 100.0,
            FloorUse::Cargo => 300.0,
        };
        let p = psf * n * PSF;
        o.push(
            "3.5",
            &f.name,
            format!("{psf} n_z psf floor pressure, n_z = {n}"),
            p,
            Unit::Pascal,
            Level::Limit,
        );
        let mut total = p * a;
        let mut case = "total over the area".to_string();
        if let Some(m) = f.max_load_kg {
            let cap = positive(&format!("floor '{}' max_load_kg", f.name), m)? * G * n;
            if cap < total {
                total = cap;
                case = "total, limited by the weight and balance load x n_z".into();
            }
        }
        o.push("3.5", &f.name, case, total, Unit::Newton, Level::Limit);
    }
    o.note("3.5: cargo floor panels of conventional construction must also take 1,000 trips of an 8 in diameter, 2.5 in wide steel wheel under 1,000 lb without undue wear or fatigue failure (a test, not a computed load).");
    Ok(())
}

fn pilot(i: &Input, o: &mut Output) -> Result<(), String> {
    let Some(c) = &i.pilot_controls else {
        return Ok(());
    };
    let factor = if c.dual { 0.75 } else { 1.0 };
    let station = if c.dual { ", 75 % at each station" } else { "" };
    let add = |o: &mut Output, item: &str, case: &str, lb: f64| {
        o.push(
            "3.6",
            item,
            format!("{case}{station}"),
            factor * lb * LBF,
            Unit::Newton,
            Level::Limit,
        );
    };
    match c.lateral {
        Some(Cockpit::Stick) => add(
            o,
            "lateral stick",
            "1 force, at grip top, normal to grip-pivot line",
            100.0,
        ),
        Some(Cockpit::Wheel) => {
            add(
                o,
                "lateral wheel",
                "couple: each of 2 opposite tangent forces",
                80.0,
            );
            add(o, "lateral wheel", "1 tangent force on the rim", 100.0);
        }
        None => {}
    }
    match c.longitudinal {
        Some(Cockpit::Stick) => add(
            o,
            "longitudinal stick",
            "1 force, at grip top, normal to grip-pivot line",
            200.0,
        ),
        Some(Cockpit::Wheel) => {
            add(
                o,
                "longitudinal wheel",
                "each of 2 forces normal to the wheel plane, same direction",
                100.0,
            );
            add(
                o,
                "longitudinal wheel",
                "1 force normal to the wheel plane",
                100.0,
            );
        }
        None => {}
    }
    if c.rudder_pedals {
        add(o, "rudder pedals", "1 pedal", 300.0);
        add(o, "rudder pedals", "each of both pedals together", 300.0);
    }
    if c.brake_pedals {
        add(o, "brake pedals", "1 pedal", 300.0);
        add(o, "brake pedals", "each of both pedals together", 300.0);
    }
    for op in &c.operating {
        match op.kind {
            OperatedBy::CrankOrLever => {
                let r = op
                    .radius_m
                    .ok_or_else(|| format!("control '{}' needs radius_m", op.name))?;
                let r = positive(&format!("control '{}' radius_m", op.name), r)?;
                o.push(
                    "3.6",
                    &op.name,
                    "push or pull, within 20 deg of the control plane",
                    crank_force_n(r),
                    Unit::Newton,
                    Level::Limit,
                );
            }
            OperatedBy::TwistKnob => o.push(
                "3.6",
                &op.name,
                "torque, twisting only (133 in-lb)",
                133.0 * LBF * IN,
                Unit::NewtonMetre,
                Level::Limit,
            ),
            OperatedBy::PushPullKnob => o.push(
                "3.6",
                &op.name,
                "push or pull (100 lb)",
                100.0 * LBF,
                Unit::Newton,
                Level::Limit,
            ),
        }
    }
    o.note("3.6.4: react these loads by the stops only, the locks only, any pilot-load reaction fittings, the locked irreversible mechanism (all surface positions), and the surface horn attachments only (any cockpit control position), each separately.");
    if c.duplicate {
        o.note("3.6.2: duplicate control systems each take 100 % of the loads with the other system disconnected.");
    }
    if c.powered {
        o.note(
            "3.6.3: powered controls are checked with the power system operative and inoperative.",
        );
    }
    Ok(())
}

/// Table IV conditions for each surface: `(number, direction, position, reaction)`.
fn table_iv(s: Surface) -> &'static [(u8, &'static str, &'static str, &'static str)] {
    match s {
        Surface::Aileron => &[
            (
                1,
                "down on each aileron",
                "neutral, unlocked",
                "control stick or wheel grip",
            ),
            (
                2,
                "down on one aileron, up on the other",
                "against stops",
                "stops",
            ),
            (7, "down on one aileron, up on the other", "locked", "locks"),
        ],
        Surface::Elevator => &[
            (3, "down", "against stops", "stops"),
            (4, "up", "against stops", "stops"),
            (8, "up", "locked", "locks"),
            (9, "down", "locked", "locks"),
        ],
        Surface::Rudder => &[
            (5, "right", "against stops", "stops"),
            (6, "left", "against stops", "stops"),
            (10, "right", "locked", "locks"),
            (11, "left", "locked", "locks"),
        ],
    }
}

fn tail_wind(i: &Input, o: &mut Output) -> Result<(), String> {
    for s in &i.tail_to_wind {
        let a = positive(&format!("surface '{}' area_m2", s.name), s.area_m2)?;
        let c = positive(
            &format!("surface '{}' mean_chord_m", s.name),
            s.mean_chord_m,
        )?;
        if let Some(st) = &s.chord_stations_m {
            if st.len() < 2
                || st.windows(2).any(|w| w[1][0] <= w[0][0])
                || st
                    .iter()
                    .any(|p| !(p[0].is_finite() && p[1].is_finite() && p[1] > 0.0))
            {
                return Err(format!(
                    "surface '{}' chord_stations_m needs two or more stations in increasing order with chords above zero",
                    s.name
                ));
            }
        }
        let h = wind_hinge_moment_nm(c, a);
        let p = wind_load_n(h, c, s.chord_stations_m.as_deref());
        o.push(
            "3.7",
            &s.name,
            "hinge moment H = 16.5 c S",
            h,
            Unit::NewtonMetre,
            Level::Limit,
        );
        o.push(
            "3.7",
            &s.name,
            "surface load for the triangular distribution",
            p,
            Unit::Newton,
            Level::Limit,
        );
        for (no, dir, pos, react) in table_iv(s.surface) {
            o.push(
                "3.7 Table IV",
                &s.name,
                format!("condition {no}: {dir}; surface {pos}; reacted at the {react}"),
                p,
                Unit::Newton,
                Level::Limit,
            );
        }
    }
    if !i.tail_to_wind.is_empty() {
        o.note("3.7: a 70 knot tail wind. The 16.5 c S form is the alternative to an approved rational analysis: the load rises linearly from zero at the hinge to a trailing-edge value proportional to the local chord aft of the hinge. Without chord_stations_m the chord is taken as constant at the mean chord.");
    }
    Ok(())
}

fn refuelling(i: &Input, o: &mut Output) -> Result<(), String> {
    let Some(r) = &i.refuelling else {
        return Ok(());
    };
    if let Some(p) = &r.probe {
        // 3.8.1.1: 10 knot closure, 100 lb effective weight at the probe tip.
        let (v, m) = (10.0 * KT, 100.0 * LB);
        o.push(
            "3.8.1.1",
            "probe",
            "impact kinetic energy, 10 knot closure, 100 lb at the tip",
            0.5 * m * v * v,
            Unit::Joule,
            Level::Limit,
        );
        if let Some(k) = p.tip_stiffness_n_per_m {
            let k = positive("refuelling.probe.tip_stiffness_n_per_m", k)?;
            o.push(
                "3.8.1.1",
                "probe",
                "ESTIMATE peak impact force, linear spring",
                v * (k * m).sqrt(),
                Unit::Newton,
                Level::Limit,
            );
            o.note("3.8.1.1 ESTIMATE: an undamped linear spring of the given tip stiffness stops the 100 lb effective mass; the dynamic response of the mast is not modelled.");
        }
        if let (Some(sa), Some(v)) = (p.gust_slope_area_m2, p.speed_eas_ms) {
            let sa = positive("refuelling.probe.gust_slope_area_m2", sa)?;
            let v = positive("refuelling.probe.speed_eas_ms", v)?;
            let u = 30.0 * FT;
            o.push(
                "3.8.1.2",
                "probe",
                "ESTIMATE 30 ft/s EAS gust, any direction normal to the flight path",
                0.5 * RHO0 * v * u * sa,
                Unit::Newton,
                Level::Limit,
            );
            o.note("3.8.1.2 ESTIMATE: quasi-steady side force 0.5 rho0 V U (slope x area) with the angle U/V; the clause also asks for the dynamic loads on the mast, which are not modelled.");
        }
        for (case, lb) in [
            ("tension (alone)", 1000.0),
            ("radial (alone)", 1000.0),
            ("tension with radial: each component", 1000.0),
            ("compression", 2000.0),
        ] {
            o.push(
                "3.8.1.3",
                "probe",
                case,
                lb * LBF,
                Unit::Newton,
                Level::Limit,
            );
        }
        o.note("3.8.1.3: design limit loads for the probe other than the drogue impact loads.");
    }
    if r.tanker {
        let t = 2770.0 * LBF;
        let half = 80.0_f64.to_radians();
        o.push(
            "3.8.1.4",
            "tanker",
            "hose load, anywhere in a 160 deg cone about the trail axis",
            t,
            Unit::Newton,
            Level::Limit,
        );
        o.push(
            "3.8.1.4",
            "tanker",
            "largest part across the trail axis (80 deg off axis)",
            t * half.sin(),
            Unit::Newton,
            Level::Limit,
        );
        o.note("3.8.1.4: the 160 deg cone is read as its full angle, so the load can lie up to 80 deg from the trail axis.");
    }
    if r.boom_receptacle {
        for (case, lb) in [
            ("slipway and doors: lateral, at least", 2000.0),
            ("slipway and doors: vertical, at least", 5000.0),
        ] {
            o.push(
                "3.8.2.1",
                "slipway",
                case,
                lb * LBF,
                Unit::Newton,
                Level::Ultimate,
            );
        }
        let cos = |d: f64| d.to_radians().cos();
        for d in [0.0, 30.0] {
            o.push(
                "3.8.2.2a",
                "receptacle",
                format!("emergency disconnect tension 2 x 7000/cos A, A = {d} deg"),
                2.0 * 7000.0 / cos(d) * LBF,
                Unit::Newton,
                Level::Ultimate,
            );
        }
        for d in [0.0, 17.0] {
            o.push(
                "3.8.2.2b",
                "receptacle",
                format!("transfer, tension or compression 3 x 3000/cos B, B = {d} deg"),
                3.0 * 3000.0 / cos(d) * LBF,
                Unit::Newton,
                Level::Ultimate,
            );
        }
        o.push(
            "3.8.2.2b",
            "receptacle",
            "fuel pressure with the transfer load, 125 psi x 3",
            375.0 * PSI,
            Unit::Pascal,
            Level::Ultimate,
        );
        o.push(
            "3.8.2.2c",
            "receptacle",
            "contact, compression at C from 0 to 17 deg",
            20000.0 * LBF,
            Unit::Newton,
            Level::Ultimate,
        );
        o.note("3.8.2.1: the slipway and its doors also take the air and other normal loads, open and closed, on top of the nozzle impact; those come from your analysis. The receptacle factors (2 x, 3 x) are part of the printed ultimate loads.");
    }
    Ok(())
}

fn parachute(i: &Input, o: &mut Output) -> Result<(), String> {
    let Some(p) = &i.parachute else {
        return Ok(());
    };
    let cda = positive("parachute.cd_area_m2", p.cd_area_m2)?;
    let mut speeds = Vec::new();
    if let Some(v) = p.v_lf_eas_ms {
        speeds.push((
            "in flight, V_LF",
            positive("parachute.v_lf_eas_ms", v)?,
            false,
        ));
    }
    if let Some(v) = p.v_sf_eas_ms {
        speeds.push((
            "after touchdown, 1.3 V_SF",
            1.3 * positive("parachute.v_sf_eas_ms", v)?,
            true,
        ));
    }
    if speeds.is_empty() {
        return Err("the parachute needs v_lf_eas_ms and/or v_sf_eas_ms".into());
    }
    let u = 2.0 * FT;
    for (label, v, ground) in speeds {
        let drag = 0.5 * RHO0 * v * v * cda;
        let item = format!("parachute, {label}");
        o.push(
            "3.10.1",
            &item,
            "steady drag along the flight path",
            drag,
            Unit::Newton,
            Level::Limit,
        );
        let a = 15.0_f64.to_radians();
        o.push(
            "3.10.1",
            &item,
            "steady drag at 15 deg: part along the path",
            drag * a.cos(),
            Unit::Newton,
            Level::Limit,
        );
        o.push(
            "3.10.1",
            &item,
            "steady drag at 15 deg: part across the path",
            drag * a.sin(),
            Unit::Newton,
            Level::Limit,
        );
        o.push(
            "3.10.2",
            &item,
            "shock load 1.1 x steady, along the path",
            1.1 * drag,
            Unit::Newton,
            Level::Limit,
        );
        let dir = if ground {
            "lateral only"
        } else {
            "any direction normal to the path"
        };
        // The chute aligns with the resultant wind of the flight speed and the normal gust.
        let total = 0.5 * RHO0 * (v * v + u * u) * cda;
        o.push(
            "3.10.3",
            &item,
            format!(
                "drag with a 2 ft/s EAS gust ({dir}), at {:.2} deg to the path",
                (u / v).atan().to_degrees()
            ),
            total,
            Unit::Newton,
            Level::Limit,
        );
    }
    o.note("3.10 ESTIMATE: drag = 0.5 rho0 V^2 Cd S (EAS). The 3.10.3 gust is 2 ft/s EAS as printed on page 10, which is unusually small; check the value your program uses. After touchdown take all attitudes up to the largest that clears the tail.");
    Ok(())
}

/// Compute every section of the input that is present.
pub fn compute(i: &Input) -> Result<Output, String> {
    let mut o = Output::default();
    crash(i, &mut o)?;
    litters(i, &mut o);
    ato(i, &mut o)?;
    ditching(i, &mut o)?;
    floors(i, &mut o)?;
    pilot(i, &mut o)?;
    tail_wind(i, &mut o)?;
    refuelling(i, &mut o)?;
    for s in &i.external_stores {
        o.push(
            "3.9",
            s,
            "1.5 g on a 180 lb man standing on or holding the store, wings folded",
            1.5 * 180.0 * LBF,
            Unit::Newton,
            Level::Limit,
        );
    }
    parachute(i, &mut o)?;
    if o.rows.is_empty() {
        return Err("the input has no items: add crash_items, floors, pilot_controls, tail_to_wind or another section".into());
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<Row> {
        compute(&parse(text).unwrap()).unwrap().rows
    }

    fn find<'a>(r: &'a [Row], clause: &str, item: &str, case: &str) -> &'a Row {
        r.iter()
            .find(|r| r.clause == clause && r.item == item && r.case.starts_with(case))
            .unwrap_or_else(|| panic!("no row {clause} {item} {case}"))
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "{a} != {b}");
    }

    #[test]
    fn table_i_factors_and_half_vertical() {
        let r = rows(
            "seat_row = \"land-cargo\"\n[[crash_items]]\nname=\"troop\"\nmass_kg=100\nstation=\"cabin\"\n[[crash_items]]\nname=\"pilot\"\nmass_kg=100\n",
        );
        close(
            find(&r, "3.2.1", "troop", "forward").value,
            10.0 * 100.0 * G,
        );
        close(
            find(&r, "3.2.1", "pilot", "forward").value,
            20.0 * 100.0 * G,
        );
        close(find(&r, "3.2.1", "pilot", "down").value, 10.0 * 100.0 * G);
    }

    #[test]
    fn fuel_tank_takes_half_the_internal_fuel() {
        let r = rows(
            "seat_row = \"carrier-or-combat\"\n[[crash_items]]\nname=\"tank\"\nmass_kg=50\ninternal_fuel_kg=200\n",
        );
        close(find(&r, "3.2.1", "tank", "forward").value, 40.0 * 150.0 * G);
    }

    #[test]
    fn crank_force_limits() {
        // R = 2 in: (1 + 2) / 3 x 50 = 50 lb; R = 8 in: 150 lb; R = 20 in: capped at 150 lb.
        close(crank_force_n(2.0 * IN), 50.0 * LBF);
        close(crank_force_n(8.0 * IN), 150.0 * LBF);
        close(crank_force_n(20.0 * IN), 150.0 * LBF);
        close(crank_force_n(0.5 * IN), 50.0 * LBF);
    }

    #[test]
    fn tail_wind_hinge_moment_and_load() {
        // c = 1 ft, S = 10 ft2: H = 165 ft-lb; constant chord P = 1.5 H / c = 247.5 lb.
        let h = wind_hinge_moment_nm(FT, 10.0 * FT * FT);
        close(h, 165.0 * LBF * FT);
        close(wind_load_n(h, FT, None), 247.5 * LBF);
        // Constant chord stations give the same result as the mean chord.
        close(
            wind_load_n(h, FT, Some(&[[0.0, FT], [3.0, FT]])),
            247.5 * LBF,
        );
    }

    #[test]
    fn floor_pressure_and_weight_limit() {
        let r = rows(
            "n_z = 3\n[[floors]]\nname=\"deck\"\nuse=\"cargo\"\narea_m2=2\n[[floors]]\nname=\"seats\"\nuse=\"personnel\"\narea_m2=2\nmax_load_kg=50\n",
        );
        close(find(&r, "3.5", "deck", "300").value, 900.0 * PSF);
        close(find(&r, "3.5", "seats", "total").value, 50.0 * G * 3.0);
    }

    #[test]
    fn ditching_areas_and_pairs() {
        let r = rows(
            "[ditching]\nlength_m = 20\n[[ditching.covers]]\nname=\"door\"\nx_m=1.5\narea_m2=1\nhalf=\"upper\"\n[[ditching.covers]]\nname=\"well\"\nx_m=4\narea_m2=1\nhalf=\"lower\"\n",
        );
        // 1.5 / 20 = 7.5 % is area b (upper 6 psi); 20 % is area c (lower 8 psi).
        close(find(&r, "3.4.1", "door", "area b").value, 6.0 * PSI);
        close(find(&r, "3.4.1", "well", "area c").value, 8.0 * PSI);
        close(
            find(&r, "3.4.1", "carry-through", "areas b and c").value,
            14.0 * PSI,
        );
    }

    #[test]
    fn dual_controls_and_receptacle() {
        let r = rows(
            "[pilot_controls]\nlongitudinal=\"stick\"\ndual=true\n[refuelling]\nboom_receptacle=true\n",
        );
        close(
            find(&r, "3.6", "longitudinal stick", "1 force").value,
            150.0 * LBF,
        );
        close(
            find(
                &r,
                "3.8.2.2a",
                "receptacle",
                "emergency disconnect tension 2 x 7000/cos A, A = 0",
            )
            .value,
            14000.0 * LBF,
        );
        assert!(r
            .iter()
            .filter(|r| r.clause.starts_with("3.8.2"))
            .all(|r| r.level == Level::Ultimate));
    }

    #[test]
    fn bad_input_is_refused() {
        assert!(compute(&Input::default()).is_err());
        assert!(compute(&parse("[[crash_items]]\nname=\"a\"\nmass_kg=1\n").unwrap()).is_err());
        assert!(parse("bogus = 1\n").is_err());
    }
}
