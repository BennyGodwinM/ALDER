//! MIL-A-8867C(AS) ground tests (10 June 1987) with Amendment 1 (25 March 1993), Navy version.
//!
//! Everything below was read from the page images (printed pp. 7 to 31 and the two amendment pages). What the module
//! does with the specification:
//!
//! * 3.4.1 Tables I to IX: the static test matrix for the features you declare, with the magnitude of load of each test.
//! * 3.3.4.4: load increments (not above 20 % of limit load up to limit, 10 % from limit to ultimate).
//! * 3.3.6.6 and 3.3.4.5.1 (Figure 2): pass or fail of the results you give.
//! * 3.4.3, 3.6.2, 3.7.1.12: cabin and control-system proof and pressure test levels.
//! * 3.5 Table X, 3.3.4.7: drop test matrix, sinking-speed steps, wheel pre-rotation speed.
//! * 3.7.1, 3.7.1.6.1, 3.7.1.11, 3.7.1.14 (Table XI): fatigue test lives, inspections and repeated-landing programme.
//! * 3.3.1: order of the tests and the latest completion date before a release.
//!
//! The amendment deletes 3.8 and 3.9 (now MIL-A-8870C 4.3) and adds 3.7.1.6.1. The specification prints no loads: every
//! load, pressure, speed, life and test result is yours. The ultimate factor is "usually 1.5" (6.5.4) and can be changed.
//! Landing conditions have no limit-and-ultimate pair (6.5.3): "max design" loads are applied as given.
//!
//! **ALDER readings**, also printed with the result:
//! * Table IVc says "Table IVa, b, or c" and IVd says "IVa, b, or d" (printing errors): each of IVa to IVd is taken to
//!   failure only if it is the most critical of the four.
//! * "More critical" is decided by your margins of safety (6.5.1: the condition most likely to fail).
//! * The split into flight and other-than-flight tests (3.3.1b) is ALDER's; `flight` in a `[[static]]` entry overrides it.
//! * The 3.7.1.14.2 text does not repeat the scatter factor; the 2 of 3.7.1 is applied to every aircraft.

use serde::{Deserialize, Serialize};

use crate::milspec_fatigue::sinking_speed_levels;
use crate::milspec_landing::{sink_speed, LandingType};
use crate::units::G0;

/// Cabin proof pressure over the maximum operating pressure (3.4.3.2).
pub const CABIN_PROOF_FACTOR: f64 = 1.33;
/// Cabin static test pressure over the maximum relief valve pressure (3.6.2).
pub const CABIN_STATIC_FACTOR: f64 = 2.0;
/// Scatter factor to demonstrate, and to terminate the test (3.7.1).
pub const SCATTER_DEMONSTRATE: f64 = 2.0;
pub const SCATTER_TERMINATE: f64 = 4.0;
/// Longest general and major inspection intervals, test hours (3.7.1).
pub const GENERAL_INSPECTION_H: f64 = 250.0;
pub const MAJOR_INSPECTION_H: f64 = 1000.0;
/// Integral fuel tank leakage qualification, hours of the fatigue spectrum, no scatter factor (3.7.1.11.1).
pub const TANK_LEAKAGE_H: f64 = 2000.0;
/// Metal permanent set at or below this percentage of limit load is a failure (3.3.6.6b).
pub const YIELD_PCT: f64 = 115.0;
/// Percentage of design limit load of the composite strain check (3.3.4.5.1, Figure 2).
pub const COMPOSITE_PCT: f64 = 150.0;
/// Days before a release by which its tests are complete (3.3.1).
pub const DAYS_BEFORE_RELEASE: i64 = 30;
/// Sinking-speed step above 80 % of the maximum design sinking speed, ft/s (3.3.4.7).
pub const SINK_STEP_FPS: f64 = 0.5;
/// Table XI: pitch, roll in degrees, and occurrences out of 10 landings.
pub const TABLE_XI: [(&str, f64, u32); 4] = [
    ("tail low", 0.0, 3),
    ("tail low", 3.0, 4),
    ("mean", 0.0, 1),
    ("mean", 3.0, 2),
];
const KN: f64 = 1852.0 / 3600.0;

/// An aircraft feature that brings tests with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Feature {
    Catapult,
    ArrestingHook,
    Barricade,
    Stores,
    BombDisplacingGear,
    InflightRefueling,
    VariableSweep,
    WingFold,
    Flaps,
    Ailerons,
    AileronTabs,
    WingDevices,
    HorizontalTail,
    ElevatorTabs,
    VerticalTail,
    RudderTabs,
    Canard,
    TailFold,
    FuselageSpeedBrake,
    FuselageFuelTanks,
    IntegralFuelTanks,
    RetractableGear,
    AuxiliarySystems,
    Inlets,
    TailBumper,
    BalanceWeights,
    PressurizedCabin,
    CompositeStructure,
}

impl Feature {
    fn key(self) -> String {
        serde_json::to_string(&self)
            .unwrap_or_default()
            .trim_matches('"')
            .to_string()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Magnitude {
    Failing,
    DesignUltimate,
    Ultimate,
    MaxDesign,
    Limit,
}

impl Magnitude {
    pub fn words(self) -> &'static str {
        match self {
            Self::Failing => "failing",
            Self::DesignUltimate => "design ultimate",
            Self::Ultimate => "ultimate",
            Self::MaxDesign => "max design",
            Self::Limit => "limit",
        }
    }
}

struct Def {
    id: &'static str,
    component: &'static str,
    condition: &'static str,
    magnitude: Magnitude,
    special: &'static str,
    needs: Option<Feature>,
    flight: bool,
}

macro_rules! def {
    ($id:literal, $comp:literal, $cond:literal, $mag:ident, $flight:literal, $needs:expr, $special:literal) => {
        Def {
            id: $id,
            component: $comp,
            condition: $cond,
            magnitude: Magnitude::$mag,
            special: $special,
            needs: $needs,
            flight: $flight,
        }
    };
}

use Feature as F;

/// Tables I to IX (printed pp. 16 to 25). `VIII.a` is split into the two conditions it names.
#[rustfmt::skip]
const TABLES: &[Def] = &[
    def!("I.a", "Airplane", "catapult release", Failing, false, Some(F::Catapult), "simulate transient loading and off-center effects"),
    def!("I.b", "Airplane", "catapult run", Failing, false, Some(F::Catapult), "simulate transient loading and off-center effects"),
    def!("I.c", "Catapult launch bar", "maximum tow load", Failing, false, Some(F::Catapult), "include side load and bending"),
    def!("I.d", "Airplane", "arresting, maximum drag and maximum side load", Failing, false, Some(F::ArrestingHook), ""),
    def!("I.e", "Airplane", "arresting, 2.0 W drag load and maximum side load", DesignUltimate, false, Some(F::ArrestingHook), ""),
    def!("I.f", "Arresting hook", "maximum drag load", Failing, false, Some(F::ArrestingHook), "include side load and bending; fail each component"),
    def!("I.g", "Buffing", "maximum side load", Ultimate, false, Some(F::Catapult), ""),
    def!("II.a", "Wing", "most critical for wing bending", Failing, true, None, ""),
    def!("II.b", "Wing", "second most critical", DesignUltimate, true, None, ""),
    def!("II.c", "Wing", "critical condition with stores", DesignUltimate, true, Some(F::Stores), ""),
    def!("II.d", "Wing", "rolling pull-out, more critical of basic and high-drag configuration", DesignUltimate, true, None, ""),
    def!("II.e", "Wing", "negative angle of attack", DesignUltimate, true, None, ""),
    def!("II.f", "Wing", "gust", Failing, true, None, "design ultimate only if the wing is more critical for II.a"),
    def!("II.g", "Center box (variable sweep)", "most generally critical combined bending and torsion", Failing, true, Some(F::VariableSweep), ""),
    def!("II.h", "Outer panel (variable sweep)", "maximum bending moment at pivot", Failing, true, Some(F::VariableSweep), ""),
    def!("II.i", "Flap and supporting structure", "critical", Failing, true, Some(F::Flaps), ""),
    def!("II.j", "Aileron and supporting structure", "critical", Failing, true, Some(F::Ailerons), ""),
    def!("II.k", "Aileron tab and supporting structure", "critical", Failing, true, Some(F::AileronTabs), "test each type of tab"),
    def!("II.l", "Wing folding or sweeping mechanism and support", "critical", DesignUltimate, false, Some(F::WingFold), ""),
    def!("II.m", "Slat, spoiler, speed brake, leading edge droop and support", "critical", Failing, true, Some(F::WingDevices), "test each type"),
    def!("II.n", "Barricade engagement", "critical", DesignUltimate, false, Some(F::Barricade), ""),
    def!("III.a", "Horizontal tail", "critical stabilizer bending", Failing, true, Some(F::HorizontalTail), "stabilizer failing; also unit, one-piece and all-movable tails"),
    def!("III.b", "Horizontal tail", "critical stabilizer torsion", DesignUltimate, true, Some(F::HorizontalTail), "also unit, one-piece and all-movable tails"),
    def!("III.c", "Horizontal tail", "critical loading", Failing, true, Some(F::HorizontalTail), "elevator failing"),
    def!("III.d", "Elevator tab and supporting structure", "critical", Failing, true, Some(F::ElevatorTabs), "test each type of tab"),
    def!("III.e", "Vertical tail", "critical fin bending", Failing, true, Some(F::VerticalTail), "fin failing; also unit, one-piece and all-movable tails"),
    def!("III.f", "Vertical tail", "critical fin torsion", DesignUltimate, true, Some(F::VerticalTail), "also unit, one-piece and all-movable tails"),
    def!("III.g", "Vertical tail", "critical rudder loading", Failing, true, Some(F::VerticalTail), "rudder failing"),
    def!("III.h", "Rudder tab and supporting structure", "critical", Failing, true, Some(F::RudderTabs), "test each type of tab"),
    def!("III.i", "Canard", "critical", Failing, true, Some(F::Canard), ""),
    def!("III.j", "Canard", "second most critical", DesignUltimate, true, Some(F::Canard), ""),
    def!("III.k", "Tail folding mechanism and support", "critical", DesignUltimate, false, Some(F::TailFold), ""),
    def!("IV.a", "Fuselage", "maximum vertical bending including torsion", Failing, true, None, "fuselage failing"),
    def!("IV.b", "Fuselage", "maximum lateral bending including torsion", Failing, true, None, "fuselage failing"),
    def!("IV.c", "Fuselage", "maximum torsion", Failing, true, None, "fuselage failing"),
    def!("IV.d", "Fuselage", "maximum total tail load", Failing, true, None, "fuselage failing"),
    def!("IV.e", "Fuselage", "flight condition critical in way of and forward of the wing", Failing, true, None, "fuselage failing"),
    def!("IV.f", "Fuselage-mounted speed brake and support", "critical", Failing, true, Some(F::FuselageSpeedBrake), "test each type"),
    def!("IV.g", "Fuselage fuel tanks", "critical", Ultimate, false, Some(F::FuselageFuelTanks), ""),
    def!("V.a", "Main gear and carry-through", "side drift landing, inboard and outboard", MaxDesign, false, None, "max design side loads with max design vertical load"),
    def!("V.b", "Auxiliary gear and carry-through", "critical side load", MaxDesign, false, None, "turning, steering, pivoting, drift"),
    def!("V.c", "Main gear and carry-through", "critical ground towing", DesignUltimate, false, None, ""),
    def!("V.d", "Auxiliary gear and carry-through", "critical ground towing", DesignUltimate, false, None, ""),
    def!("V.e", "Main gear retracting mechanism", "critical, including braking", DesignUltimate, false, Some(F::RetractableGear), "gear in the most critical position of retraction and of extension"),
    def!("V.f", "Auxiliary gear retracting mechanism", "critical", DesignUltimate, false, Some(F::RetractableGear), "gear in the most critical position of retraction and of extension"),
    def!("V.g", "Main and nose gear", "sudden extension from most critical compressed position and servicing", Failing, false, None, "maximum inner to outer cylinder clearance of production tolerances"),
    def!("VI.a", "Longitudinal control system", "critical", Failing, false, None, "each type; with an irreversible mechanism, each side of and including it"),
    def!("VI.b", "Lateral control system", "critical", Failing, false, None, "each type; with an irreversible mechanism, each side of and including it"),
    def!("VI.c", "Directional control system", "critical", Failing, false, None, "each type; with an irreversible mechanism, each side of and including it"),
    def!("VI.d", "Tab, slat, spoiler, speed brake, hook, wing fold, droop controls", "critical", Failing, false, Some(F::AuxiliarySystems), ""),
    def!("VI.e", "Flap control system", "critical", Failing, false, Some(F::Flaps), ""),
    def!("VI.f", "Operational", "all controls and control systems", Ultimate, false, None, "demonstrate operation under ultimate load"),
    def!("VII.a", "Engine installation", "critical symmetrical positive flight", Failing, true, None, "mount failing"),
    def!("VII.b", "Engine installation", "more critical of spin or symmetrical flight", DesignUltimate, true, None, ""),
    def!("VII.c", "Engine installation", "critical nonflight", DesignUltimate, false, None, ""),
    def!("VII.d", "Engine installation", "fail safe", Limit, false, None, "no catastrophic failure with each member failed separately"),
    def!("VII.e", "Ducts, ramps, inlets", "critical", Failing, true, Some(F::Inlets), ""),
    def!("VIII.a1", "Armament and auxiliary tank supports", "more critical of the two most critical", Failing, true, Some(F::Stores), "typical bomb, missile, rocket and tank supports, with critical combinations"),
    def!("VIII.a2", "Armament and auxiliary tank supports", "less critical of the two most critical", DesignUltimate, true, Some(F::Stores), "typical bomb, missile, rocket and tank supports, with critical combinations"),
    def!("VIII.b", "Bomb displacing gear", "critical", DesignUltimate, true, Some(F::BombDisplacingGear), ""),
    def!("VIII.c", "Seat supporting structure", "critical", Failing, false, None, "test each typical seat support"),
    def!("VIII.d", "In-flight fueling installation", "critical", DesignUltimate, true, Some(F::InflightRefueling), ""),
    def!("IX.a", "Cockpit enclosure", "critical symmetrical", Failing, true, None, "simulate temperature gradients"),
    def!("IX.b", "Cockpit enclosure", "critical unsymmetrical", Failing, true, None, "simulate temperature gradients"),
    def!("IX.c", "Hoisting sling", "critical", Failing, false, None, ""),
    def!("IX.d", "Doors and removable sections", "critical flight", DesignUltimate, true, None, "each external door; also with the critical 10 % of fasteners removed"),
    def!("IX.e", "Main ribs, bulkheads, frames", "critical", Failing, false, None, "those whose ultimate strength no other test shows"),
    def!("IX.f", "Fittings", "critical", Failing, false, None, "principal fittings whose ultimate strength no other test shows"),
    def!("IX.g", "Miscellaneous assemblies", "critical", Failing, false, None, "those with allowables not known and not calculable"),
    def!("IX.h", "Elements", "-", Failing, false, None, "those with allowable stresses not known and not calculable"),
    def!("IX.i", "Balance weight installations", "critical", Failing, false, Some(F::BalanceWeights), "static and repeated-load failing strength"),
    def!("IX.j", "Tie-down and carry-through", "critical", Failing, false, None, "to MIL-T-81259"),
    def!("IX.k", "Hoisting points and carry-through", "critical", Failing, false, None, ""),
    def!("IX.l", "Windshield", "bird strike", MaxDesign, false, None, ""),
];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub name: String,
    /// VF, VA, VT, VO, VU, VS, VC, VE, ...
    pub type_class: String,
    pub carrier_based: bool,
    #[serde(default)]
    pub trainer: bool,
    #[serde(default = "usual_factor")]
    pub ultimate_factor: f64,
    #[serde(default)]
    pub features: Vec<Feature>,
}

fn usual_factor() -> f64 {
    1.5
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StaticEntry {
    pub test: String,
    #[serde(default)]
    pub label: String,
    /// Design limit load (or the max design load of a landing condition), in `unit`.
    pub limit_load: Option<f64>,
    #[serde(default)]
    pub unit: String,
    pub factor: Option<f64>,
    pub margin_of_safety: Option<f64>,
    pub flight: Option<bool>,
    /// Highest load sustained, or the load at failure, percent of limit load.
    pub achieved_pct_limit: Option<f64>,
    /// First load with yield or permanent set of metal structure, percent of limit load.
    pub permanent_set_pct_limit: Option<f64>,
    /// 3.3.6.3 test-correction factor.
    pub correction_factor: Option<f64>,
    /// 3.3.4.5.1b environmental and statistical knock-down factor.
    pub knockdown: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Composite {
    pub name: String,
    pub rt_failure_strain: f64,
    pub env_allowable_strain: f64,
    pub strain_at_150_pct: f64,
    pub predicted_failure_pct_limit: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proof {
    pub name: String,
    pub pilot_effort_n: Option<f64>,
    pub hinge_moment_nm: Option<f64>,
    pub surface_limit_load_n: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pressurization {
    pub max_operating_kpa: f64,
    pub max_relief_valve_kpa: f64,
    /// 3.7.1.12: maximum cabin pressure with tolerance and relief valve malfunction.
    pub max_repeated_kpa: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropInput {
    pub design_sink_fps: Option<f64>,
    /// With `vpa_kn`, the MIL-A-8863C Table I design sinking speed, if `design_sink_fps` is not given.
    pub landing_type: Option<String>,
    pub vpa_kn: Option<f64>,
    /// Carrier-landing (carrier-based) or landplane landing design gross weight, kg.
    pub design_weight_kg: f64,
    #[serde(default)]
    pub touchdown_speeds_kn: Vec<f64>,
    pub main_rolling_radius_m: Option<f64>,
    pub nose_rolling_radius_m: Option<f64>,
    pub tail_down_pitch_deg: Option<f64>,
    /// 3.5.2: longest interval between the successive strut recovery drops, minutes.
    pub recovery_drop_interval_min: Option<f64>,
    /// 3.5.2: time to service a dry deflated strut, minutes.
    pub strut_servicing_min: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credit {
    pub sink_fps: f64,
    pub count: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepeatedLanding {
    /// MIL-A-8866C Table I column: flared field landings, or carrier, FCLP and non-flared.
    #[serde(default)]
    pub flared: bool,
    pub vv_fps: Option<f64>,
    pub sigma_fps: Option<f64>,
    pub landing_type: Option<String>,
    pub vpa_kn: Option<f64>,
    pub landings_per_life: f64,
    /// Repeated drops; the required minimum if absent.
    pub drops: Option<u64>,
    pub scatter_factor: Option<f64>,
    /// 3.7.1.14.1 alternative: drop the whole spectrum, no fixture test.
    #[serde(default)]
    pub drop_all: bool,
    /// Drops of 3.5 on the same gear and carry-through.
    #[serde(default)]
    pub credit: Vec<Credit>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FatigueResult {
    pub lives_completed: Option<f64>,
    /// Life at which the first crack, delamination or similar defect was found.
    pub first_defect_life: Option<f64>,
    pub major_failure_life: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fatigue {
    pub life_hours: f64,
    pub catapults_per_life: Option<f64>,
    pub general_inspection_h: Option<f64>,
    pub major_inspection_h: Option<f64>,
    /// Design limit load of the maximum wing deflection condition, N, for the rig capability.
    pub max_wing_deflection_limit_load_n: Option<f64>,
    #[serde(default)]
    pub airframe: FatigueResult,
    pub empennage_dynamic: Option<FatigueResult>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TankLeakage {
    pub hours_completed: f64,
    pub disqualifying_leakage: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub name: String,
    /// `YYYY-MM-DD`.
    pub date: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub program: Program,
    #[serde(default, rename = "static")]
    pub statics: Vec<StaticEntry>,
    #[serde(default)]
    pub composite: Vec<Composite>,
    #[serde(default)]
    pub proof: Vec<Proof>,
    pub pressurization: Option<Pressurization>,
    pub drop: Option<DropInput>,
    pub repeated_landing: Option<RepeatedLanding>,
    pub fatigue: Option<Fatigue>,
    pub tank_leakage: Option<TankLeakage>,
    #[serde(default)]
    pub release: Vec<Release>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Verdict {
    Pass,
    Fail,
    Incomplete,
}

#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub clause: String,
    pub item: String,
    pub verdict: Verdict,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct MatrixRow {
    pub test: String,
    pub component: String,
    pub condition: String,
    pub magnitude: Magnitude,
    /// Test load as a percentage of limit (or max design) load; for a failing test the least it must reach.
    pub pct_limit: f64,
    /// 3.3.1 order: 2 flight ultimate, 3 other than flight, 4 failing.
    pub phase: u8,
    pub special: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub pct_limit: f64,
    pub load: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Schedule {
    pub test: String,
    pub label: String,
    pub unit: String,
    pub limit_load: f64,
    pub test_load: f64,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Level {
    pub clause: String,
    pub item: String,
    pub value: f64,
    pub unit: String,
    pub basis: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DropRow {
    pub test: String,
    pub condition: String,
    pub weight: String,
    pub attitude: String,
    pub sink: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct DropPlan {
    pub weight_kg: f64,
    pub design_sink_fps: f64,
    pub sink_source: String,
    pub rows: Vec<DropRow>,
    /// From 80 % to 100 % of the design sinking speed.
    pub sink_steps_fps: Vec<f64>,
    /// `(touchdown speed kn, main wheel rpm, nose wheel rpm)`.
    pub wheel_rpm: Vec<(f64, Option<f64>, Option<f64>)>,
    /// Repeat runs of 3.5.1 and 3.5.2 that the table rows do not show.
    pub repeats: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct LandingRow {
    pub sink_fps: f64,
    pub per_life: f64,
    pub required: u64,
    pub drops: u64,
    pub credited: u64,
    pub fixture: u64,
    /// Table XI split of `drops` and of `fixture`.
    pub drop_attitudes: [u64; 4],
    pub fixture_attitudes: [u64; 4],
}

#[derive(Clone, Debug, Serialize)]
pub struct LandingPlan {
    pub clause: String,
    pub scatter_factor: f64,
    pub rows: Vec<LandingRow>,
    pub drops: u64,
    pub fixture: u64,
    /// Gear retraction and extension cycles (after each 100 drops).
    pub retraction_cycles: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct FatiguePlan {
    pub hours_demonstrate: f64,
    pub hours_terminate: f64,
    /// `(general, major)` inspections up to each.
    pub inspections_demonstrate: (u64, u64),
    pub inspections_terminate: (u64, u64),
    pub gear_sequence: Vec<String>,
    pub rig_capacity_n: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReleaseDate {
    pub name: String,
    pub release: String,
    pub tests_complete_by: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub specification: String,
    pub program: String,
    pub ultimate_factor: f64,
    pub test_articles: Vec<String>,
    pub matrix: Vec<MatrixRow>,
    pub omitted: Vec<String>,
    pub schedules: Vec<Schedule>,
    pub levels: Vec<Level>,
    pub drop: Option<DropPlan>,
    pub landing: Option<LandingPlan>,
    pub fatigue: Option<FatiguePlan>,
    pub releases: Vec<ReleaseDate>,
    pub checks: Vec<Check>,
    pub assumptions: Vec<String>,
    pub not_computed: Vec<String>,
}

impl Report {
    pub fn failed(&self) -> bool {
        self.checks.iter().any(|c| c.verdict == Verdict::Fail)
    }

    pub fn matrix_csv(&self) -> String {
        let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let mut out =
            String::from("test,phase,component,condition,magnitude,min_pct_limit,special\n");
        for r in &self.matrix {
            out.push_str(&format!(
                "{},{},{},{},{},{},{}\n",
                r.test,
                r.phase,
                q(&r.component),
                q(&r.condition),
                r.magnitude.words(),
                r.pct_limit,
                q(&r.special)
            ));
        }
        out
    }
}

pub fn parse(text: &str) -> Result<Input, String> {
    crate::input::check_toml(text)?;
    toml::from_str(text).map_err(|e| format!("the test programme file is not valid: {e}"))
}

fn positive(name: &str, v: f64) -> Result<f64, String> {
    if v.is_finite() && v > 0.0 {
        Ok(v)
    } else {
        Err(format!(
            "{name} must be a number above zero. Correct the input file."
        ))
    }
}

fn optional(name: &str, v: Option<f64>) -> Result<Option<f64>, String> {
    v.map(|x| positive(name, x)).transpose()
}

fn check(clause: &str, item: impl Into<String>, verdict: Verdict, detail: String) -> Check {
    Check {
        clause: clause.into(),
        item: item.into(),
        verdict,
        detail,
    }
}

fn level(clause: &str, item: impl Into<String>, value: f64, unit: &str, basis: &str) -> Level {
    Level {
        clause: clause.into(),
        item: item.into(),
        value,
        unit: unit.into(),
        basis: basis.into(),
    }
}

fn verdict(ok: bool) -> Verdict {
    if ok {
        Verdict::Pass
    } else {
        Verdict::Fail
    }
}

/// Margin of safety given for a test, the smallest of its entries.
fn margin(statics: &[StaticEntry], id: &str) -> Option<f64> {
    statics
        .iter()
        .filter(|s| s.test == id)
        .filter_map(|s| s.margin_of_safety)
        .min_by(f64::total_cmp)
}

fn matrix(inp: &Input) -> (Vec<MatrixRow>, Vec<String>, Vec<String>) {
    let p = &inp.program;
    let (mut rows, mut omitted, mut notes) = (vec![], vec![], vec![]);
    for d in TABLES {
        if let Some(f) = d.needs {
            if !p.features.contains(&f) {
                omitted.push(format!("{} ({}): no '{}'", d.id, d.component, f.key()));
                continue;
            }
        }
        rows.push(MatrixRow {
            test: d.id.into(),
            component: d.component.into(),
            condition: d.condition.into(),
            magnitude: d.magnitude,
            pct_limit: 0.0,
            phase: 0,
            special: d.special.into(),
        });
    }
    // Failing only for the most critical of a group.
    for group in [&["IV.a", "IV.b", "IV.c", "IV.d"][..], &["IX.a", "IX.b"][..]] {
        let margins: Vec<_> = group
            .iter()
            .filter_map(|id| margin(&inp.statics, id).map(|m| (*id, m)))
            .collect();
        let table = group[0].split('.').next().unwrap_or_default();
        let names = format!("{}-{}", group[0], group[group.len() - 1]);
        if margins.len() == group.len() {
            // The tables drop a test to design ultimate only if another is *more* critical, so
            // tests that tie for the smallest margin all stay failing.
            if let Some(&(most, lowest)) = margins.iter().min_by(|a, b| a.1.total_cmp(&b.1)) {
                for &(id, _) in margins.iter().filter(|x| x.1 > lowest) {
                    if let Some(r) = rows.iter_mut().find(|r| r.test == id) {
                        r.magnitude = Magnitude::DesignUltimate;
                        r.special =
                            format!("design ultimate only: {most} is more critical (your margins)");
                    }
                }
            }
        } else {
            notes.push(format!("Table {table}: only the most critical of {names} is taken to failure. Give margin_of_safety for all of them to decide; until then each is listed as failing."));
        }
    }
    match (margin(&inp.statics, "II.a"), margin(&inp.statics, "II.f")) {
        (Some(a), Some(gust)) => {
            if a < gust {
                if let Some(r) = rows.iter_mut().find(|r| r.test == "II.f") {
                    r.magnitude = Magnitude::DesignUltimate;
                    r.special =
                        "design ultimate only: the wing is more critical for II.a (your margins)"
                            .into();
                }
            }
        }
        _ => notes.push("II.f: give margin_of_safety for II.a and II.f to decide whether the gust test goes to failure; until then it is listed as failing.".into()),
    }
    for r in &mut rows {
        let flight = inp
            .statics
            .iter()
            .filter(|s| s.test == r.test)
            .find_map(|s| s.flight)
            .unwrap_or_else(|| TABLES.iter().any(|d| d.id == r.test && d.flight));
        r.phase = match r.magnitude {
            Magnitude::Failing => 4,
            Magnitude::DesignUltimate | Magnitude::Ultimate if flight => 2,
            _ => 3,
        };
        r.pct_limit = match r.magnitude {
            Magnitude::MaxDesign | Magnitude::Limit => 100.0,
            _ => 100.0 * p.ultimate_factor,
        };
    }
    (rows, omitted, notes)
}

/// 3.3.4.4 load steps in percent of limit load, up to `top`, with the 115 % and 150 % check points.
pub fn load_steps(top: f64) -> Vec<f64> {
    let mut steps: Vec<f64> = (0..=5).map(|i| 20.0 * f64::from(i)).collect();
    let mut p = 110.0;
    while p < top - 1e-9 {
        steps.push(p);
        p += 10.0;
    }
    steps.extend([YIELD_PCT, COMPOSITE_PCT, top]);
    steps.retain(|s| *s <= top + 1e-9);
    steps.sort_by(f64::total_cmp);
    steps.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    steps
}

fn statics(
    inp: &Input,
    rows: &[MatrixRow],
    schedules: &mut Vec<Schedule>,
    checks: &mut Vec<Check>,
) -> Result<(), String> {
    for s in &inp.statics {
        let Some(row) = rows.iter().find(|r| r.test == s.test) else {
            return Err(format!(
                "[[static]] test '{}' is not in your matrix. Use an id such as II.a, or add the feature it needs to program.features.",
                s.test
            ));
        };
        let factor = optional("factor", s.factor)?;
        let top = match (row.magnitude, factor) {
            (Magnitude::MaxDesign | Magnitude::Limit, None) => 100.0,
            (Magnitude::MaxDesign | Magnitude::Limit, Some(_)) => {
                return Err(format!(
                    "{}: the magnitude is {}, so no factor applies. Remove `factor`.",
                    s.test,
                    row.magnitude.words()
                ));
            }
            (_, f) => 100.0 * f.unwrap_or(inp.program.ultimate_factor),
        };
        if !(100.0..=1000.0).contains(&top) {
            return Err(format!(
                "{}: factor must be between 1 and 10. Correct it.",
                s.test
            ));
        }
        if let Some(limit) = s.limit_load {
            if !(limit.is_finite() && limit != 0.0) {
                return Err(format!(
                    "{}: limit_load must be a number other than zero.",
                    s.test
                ));
            }
            schedules.push(Schedule {
                test: s.test.clone(),
                label: s.label.clone(),
                unit: s.unit.clone(),
                limit_load: limit,
                test_load: limit * top / 100.0,
                steps: load_steps(top)
                    .into_iter()
                    .map(|pct| Step {
                        pct_limit: pct,
                        load: limit * pct / 100.0,
                    })
                    .collect(),
            });
        }
        let item = if s.label.is_empty() {
            s.test.clone()
        } else {
            format!("{} {}", s.test, s.label)
        };
        let correction = optional("correction_factor", s.correction_factor)?.unwrap_or(1.0);
        let knockdown = optional("knockdown", s.knockdown)?.unwrap_or(1.0);
        if let Some(a) = optional("achieved_pct_limit", s.achieved_pct_limit)? {
            let corrected = a * correction * knockdown;
            checks.push(check(
                "3.3.6.6a",
                item.clone(),
                verdict(corrected >= top - 1e-9),
                format!("sustained {a} % limit, {corrected:.1} % after correction {correction} and knock-down {knockdown}; needs {top:.0} %"),
            ));
        }
        if let Some(set) = optional("permanent_set_pct_limit", s.permanent_set_pct_limit)? {
            checks.push(check(
                "3.3.6.6b",
                item,
                verdict(set > YIELD_PCT),
                format!("metal permanent set first at {set} % limit; a failure at or below {YIELD_PCT} %"),
            ));
        }
    }
    Ok(())
}

fn composites(inp: &Input, levels: &mut Vec<Level>, checks: &mut Vec<Check>) -> Result<(), String> {
    if !inp.composite.is_empty() && !inp.program.features.contains(&F::CompositeStructure) {
        return Err("[[composite]] entries need 'composite-structure' in program.features.".into());
    }
    for c in &inp.composite {
        let rt = positive("rt_failure_strain", c.rt_failure_strain)?;
        let env = positive("env_allowable_strain", c.env_allowable_strain)?;
        let strain = positive("strain_at_150_pct", c.strain_at_150_pct)?;
        let predicted = positive("predicted_failure_pct_limit", c.predicted_failure_pct_limit)?;
        let required = COMPOSITE_PCT * rt / env;
        levels.push(level(
            "3.3.4.5.1 Figure 2",
            format!("{}: required failure load P_FR", c.name),
            required,
            "% limit",
            "150 % x RT failure strain / environmental allowable strain",
        ));
        levels.push(level(
            "3.3.4.5.1 Figure 2",
            format!("{}: environmental compensation dP", c.name),
            required - COMPOSITE_PCT,
            "% limit",
            "P_FR - 150 %",
        ));
        checks.push(check(
            "3.3.4.5.1 Figure 2",
            format!("{}: strain at 150 % limit", c.name),
            verdict(strain <= env),
            format!("measured {strain}, allowable for the worst environment {env}"),
        ));
        checks.push(check(
            "3.3.4.5.1 Figure 2",
            format!("{}: predicted failure load", c.name),
            verdict(predicted >= required - 1e-9),
            format!("P_FP {predicted} % limit, required {required:.1} %"),
        ));
    }
    Ok(())
}

fn pressures_and_proof(
    inp: &Input,
    levels: &mut Vec<Level>,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    for p in &inp.proof {
        if let Some(v) = optional("pilot_effort_n", p.pilot_effort_n)? {
            levels.push(level("3.4.3.1", format!("{}: pilot effort", p.name), v, "N", "design limit pilot effort, to the surface attach points, blocked at intermediate points and at the surface; first flight article"));
        }
        if let Some(v) = optional("hinge_moment_nm", p.hinge_moment_nm)? {
            levels.push(level(
                "3.4.3.1",
                format!("{}: hinge moment", p.name),
                v,
                "N m",
                "design limit hinge moment held through full travel; first flight article",
            ));
        }
        if let Some(v) = optional("surface_limit_load_n", p.surface_limit_load_n)? {
            levels.push(level(
                "3.4.3.1",
                format!("{}: surface proof load", p.name),
                v,
                "N",
                "design limit load (not ultimate); flight article, static article or jig",
            ));
        }
    }
    if inp.proof.is_empty() {
        notes.push("3.4.3.1: no [[proof]] entries; each major control subsystem and primary surface is proof tested to design limit before first flight.".into());
    }
    let fitted = inp.program.features.contains(&F::PressurizedCabin);
    match &inp.pressurization {
        Some(_) if !fitted => {
            return Err("[pressurization] needs 'pressurized-cabin' in program.features.".into());
        }
        Some(c) => {
            let op = positive("max_operating_kpa", c.max_operating_kpa)?;
            let relief = positive("max_relief_valve_kpa", c.max_relief_valve_kpa)?;
            let repeated = positive("max_repeated_kpa", c.max_repeated_kpa)?;
            if relief < op || repeated < op {
                return Err("the relief valve and repeated-test pressures cannot be below the maximum operating pressure. Check [pressurization].".into());
            }
            levels.push(level("3.4.3.2", "cabin proof pressure", CABIN_PROOF_FACTOR * op, "kPa", "1.33 x maximum operating pressure; each flight article before pressurized flight"));
            levels.push(level("3.6.2", "cabin static test pressure", CABIN_STATIC_FACTOR * relief, "kPa", "2.0 x maximum relief valve pressure; static article"));
            levels.push(level("3.7.1.12", "cabin repeated test pressure", repeated, "kPa", "your maximum with tolerance and relief valve malfunction; each major section to failure, with critical flight and landing loads"));
        }
        None if fitted => notes.push("pressurized cabin without [pressurization]: the 3.4.3.2, 3.6.2 and 3.7.1.12 pressures are not computed.".into()),
        None => {}
    }
    Ok(())
}

fn landing_type(s: &str) -> Result<LandingType, String> {
    LandingType::parse(s)
        .ok_or_else(|| "landing_type must be cb-a, cb-bc, cb-d, flared, lbt or stol.".into())
}

fn drop_plan(
    inp: &Input,
    d: &DropInput,
    levels: &mut Vec<Level>,
    checks: &mut Vec<Check>,
) -> Result<DropPlan, String> {
    let weight = positive("design_weight_kg", d.design_weight_kg)?;
    let (sink, source) = match (
        optional("design_sink_fps", d.design_sink_fps)?,
        &d.landing_type,
        d.vpa_kn,
    ) {
        (Some(v), _, _) => (v, "your value".to_string()),
        (None, Some(t), Some(vpa)) => {
            let s = sink_speed(landing_type(t)?, 1.05 * positive("vpa_kn", vpa)?);
            (
                s.design_fps,
                format!(
                    "MIL-A-8863C Table I, {t}, V_PA {vpa} kn{}",
                    if s.skew != 0.0 {
                        " (Pearson III estimate)"
                    } else {
                        ""
                    }
                ),
            )
        }
        _ => return Err("[drop] needs design_sink_fps, or landing_type with vpa_kn.".into()),
    };
    if sink > 100.0 {
        return Err("the design sinking speed is above 100 ft/s. Give it in ft/s.".into());
    }
    let weight_name = if inp.program.carrier_based {
        "carrier-landing design gross weight"
    } else {
        "landplane landing design gross weight"
    };
    let mlg = "critical for main gear";
    let nlg = "critical for nose gear";
    let tail = d.tail_down_pitch_deg.map_or_else(
        || "pitch at 0.9 CLmax".to_string(),
        |a| format!("pitch {a} deg (0.9 CLmax)"),
    );
    let max = "maximum design";
    let row = |test: &str, condition: &str, weight: &str, attitude: String, sink: &str| DropRow {
        test: test.into(),
        condition: condition.into(),
        weight: weight.into(),
        attitude,
        sink: sink.into(),
    };
    let has = |f| inp.program.features.contains(&f);
    let mut rows = vec![
        row("X.a", "tail down", mlg, format!("{tail}, roll 0 deg"), max),
        row("X.b", "tail down", mlg, format!("{tail}, roll 2 deg"), max),
        row(
            "X.c",
            "multivariate",
            mlg,
            "roll and pitch survey".into(),
            "most critical of the multivariate envelope",
        ),
        row(
            "X.d",
            "multivariate",
            nlg,
            "roll and pitch survey".into(),
            "most critical of the multivariate envelope",
        ),
        row("X.e", "three point", nlg, "roll 0 deg".into(), max),
        row("X.f", "three point", nlg, "roll 2 deg".into(), max),
    ];
    if has(F::TailBumper) {
        let w = "critical for tail bumper";
        rows.push(row(
            "X.g",
            "tail bumper",
            w,
            "maximum tail down, roll 0 deg".into(),
            max,
        ));
        rows.push(row(
            "X.h",
            "tail bumper",
            w,
            "maximum tail down, roll 2 deg".into(),
            max,
        ));
    }
    if has(F::ArrestingHook) {
        let s = "maximum nose gear value from the design conditions";
        rows.push(row(
            "X.i",
            "free flight engagement",
            nlg,
            "pitch for 1.0 W at wire pick-up".into(),
            s,
        ));
        rows.push(row(
            "X.j",
            "free flight engagement",
            nlg,
            "pitch for 1.3 W at wire pick-up".into(),
            s,
        ));
    }
    let fail = "increase weight and sinking speed to failure (increments approved by NAVAIR)";
    rows.push(row(
        "X.k",
        "failing, main gear",
        mlg,
        "most critical of X.a-c".into(),
        fail,
    ));
    rows.push(row(
        "X.l",
        "failing, nose gear",
        nlg,
        "most critical of X.d-f".into(),
        fail,
    ));
    if has(F::TailBumper) {
        rows.push(row(
            "X.m",
            "failing, tail bumper",
            "critical for tail bumper",
            "most critical".into(),
            fail,
        ));
    }
    let from = 0.8 * sink;
    let n = ((sink - from) / SINK_STEP_FPS - 1e-9).ceil().max(1.0) as u32;
    let sink_steps_fps = (0..=n)
        .map(|i| from + (sink - from) * f64::from(i) / f64::from(n))
        .collect();
    let main_r = optional("main_rolling_radius_m", d.main_rolling_radius_m)?;
    let nose_r = optional("nose_rolling_radius_m", d.nose_rolling_radius_m)?;
    let mut wheel_rpm = vec![];
    for v in &d.touchdown_speeds_kn {
        let v = positive("touchdown_speeds_kn", *v)?;
        let rpm = |r: f64| v * KN / r * 30.0 / std::f64::consts::PI;
        wheel_rpm.push((v, main_r.map(rpm), nose_r.map(rpm)));
    }
    if inp.program.carrier_based {
        let how = "drops on a moving platform; each gear rolls over it at the critical time";
        levels.push(level("3.5.3", "deck pendant size", 1.375, "in", how));
        levels.push(level(
            "3.5.3",
            "guide light cover plate height",
            1.25,
            "in",
            how,
        ));
    }
    if let Some(t) = optional("recovery_drop_interval_min", d.recovery_drop_interval_min)? {
        checks.push(check(
            "3.5.2",
            "shock strut recovery in successive drops",
            verdict(t <= 5.0),
            format!("drops {t} min apart; not more than 5 min"),
        ));
    }
    if let Some(t) = optional("strut_servicing_min", d.strut_servicing_min)? {
        checks.push(check(
            "3.5.2",
            "servicing a dry deflated strut",
            verdict(t <= 30.0),
            format!("{t} min; not longer than 30 min"),
        ));
    }
    Ok(DropPlan {
        weight_kg: weight,
        design_sink_fps: sink,
        sink_source: format!("{source}; {weight_name}"),
        rows,
        sink_steps_fps,
        wheel_rpm,
        repeats: vec![
            "3.5.1: also run other internal and external loadings that may be critical for other structure; one is the clean airplane with maximum internal fuel".into(),
            "3.5.2: repeat the critical weights and touchdown conditions with the MIL-A-8863 tire, strut pressure and oil variations".into(),
        ],
    })
}

/// Whole numbers in proportion to `weights` that add up to `total` (largest remainder).
fn share(total: u64, weights: &[f64]) -> Vec<u64> {
    let sum: f64 = weights.iter().sum();
    if sum <= 0.0 {
        return vec![0; weights.len()];
    }
    let exact: Vec<f64> = weights.iter().map(|w| total as f64 * w / sum).collect();
    let mut out: Vec<u64> = exact.iter().map(|x| x.floor() as u64).collect();
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|&a, &b| (exact[b] - exact[b].floor()).total_cmp(&(exact[a] - exact[a].floor())));
    let left = total.saturating_sub(out.iter().sum());
    for &i in order.iter().take(left as usize) {
        out[i] += 1;
    }
    out
}

fn attitudes(n: u64) -> [u64; 4] {
    let v = share(n, &TABLE_XI.map(|a| f64::from(a.2)));
    [v[0], v[1], v[2], v[3]]
}

/// A count rounded up, ignoring the floating-point residue of a whole number.
fn up(x: f64) -> u64 {
    (x - 1e-6).ceil().max(0.0) as u64
}

fn landing_plan(
    inp: &Input,
    r: &RepeatedLanding,
    notes: &mut Vec<String>,
) -> Result<LandingPlan, String> {
    let p = &inp.program;
    let landings = positive("landings_per_life", r.landings_per_life)?;
    if landings > 1e7 {
        return Err(
            "landings_per_life is above 10 million. Give the landings of one service life.".into(),
        );
    }
    let sf = r.scatter_factor.unwrap_or(SCATTER_DEMONSTRATE);
    if !(SCATTER_DEMONSTRATE..=10.0).contains(&sf) {
        return Err("scatter_factor must be from 2 (3.7.1) to 10.".into());
    }
    // A flared field landing has its own Table I column, whatever `flared` says.
    let flared_type =
        r.landing_type.as_deref().and_then(LandingType::parse) == Some(LandingType::Flared);
    if flared_type {
        notes.push(crate::milspec_fatigue::FLARED_TYPE_NOTE.into());
    }
    let flared = r.flared || flared_type;
    let (vv, sigma) = if flared {
        (0.0, 0.0)
    } else {
        match (r.vv_fps, r.sigma_fps, &r.landing_type, r.vpa_kn) {
            (Some(v), Some(s), _, _) => (positive("vv_fps", v)?, positive("sigma_fps", s)?),
            (None, None, Some(t), Some(vpa)) => {
                let s = sink_speed(landing_type(t)?, 1.05 * positive("vpa_kn", vpa)?);
                (s.mean_fps, s.sigma_fps)
            }
            _ => return Err("[repeated_landing] non-flared needs vv_fps with sigma_fps, or landing_type with vpa_kn.".into()),
        }
    };
    let levels = sinking_speed_levels(flared, vv, sigma);
    let per_life: Vec<f64> = levels.iter().map(|l| l.1 * landings / 1000.0).collect();
    let mut credited = vec![0_u64; levels.len()];
    for c in &r.credit {
        let v = positive("credit.sink_fps", c.sink_fps)?;
        // The fastest spectrum level that the credited drop covers.
        match levels.iter().position(|l| l.0 <= v + 1e-9) {
            Some(i) => credited[i] += c.count.min(1_000_000),
            None => notes.push(format!(
                "credit at {v} ft/s is below every spectrum level and is not counted."
            )),
        }
    }
    let heavy = p.carrier_based || p.trainer;
    let clause;
    let required: Vec<u64> = per_life.iter().map(|n| up(n * sf)).collect();
    let drops: Vec<u64> = if !heavy {
        if r.drops.is_some() || r.drop_all || !r.credit.is_empty() {
            return Err("3.7.1.14.2: repeated drops and drop credit apply only to carrier-based airplanes and trainers. Remove drops, drop_all and credit.".into());
        }
        clause = "3.7.1.14.2";
        vec![0; levels.len()]
    } else if r.drop_all {
        if p.trainer || !p.carrier_based || r.drops.is_some() {
            return Err("3.7.1.14.1: drop_all is for carrier-based airplanes other than trainers, and takes no `drops`.".into());
        }
        clause = "3.7.1.14.1 (drop-only alternative)";
        required
            .iter()
            .zip(&credited)
            .map(|(n, c)| n.saturating_sub(*c))
            .collect()
    } else {
        clause = "3.7.1.14.1";
        let least = if ["VS", "VC", "VE"]
            .iter()
            .any(|c| p.type_class.eq_ignore_ascii_case(c))
        {
            1500
        } else {
            1000
        };
        let n = r.drops.unwrap_or(least);
        if n < least || n > 10_000_000 {
            return Err(format!(
                "3.7.1.14.1: at least {least} drops for class {}. Raise `drops` or remove it.",
                p.type_class
            ));
        }
        // The most severe 500 landings of one life, fastest first.
        let mut left = 500.0_f64;
        let severe: Vec<f64> = per_life
            .iter()
            .map(|n| {
                let take = n.min(left);
                left -= take;
                take
            })
            .collect();
        if left > 1e-6 {
            notes.push(format!("3.7.1.14.1: the life has only {landings} landings, fewer than 500; all of them set the drop speeds."));
        }
        share(n, &severe)
    };
    let rows: Vec<LandingRow> = levels
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let fixture = required[i].saturating_sub(drops[i] + credited[i]);
            LandingRow {
                sink_fps: l.0,
                per_life: per_life[i],
                required: required[i],
                drops: drops[i],
                credited: credited[i],
                fixture,
                drop_attitudes: attitudes(drops[i]),
                fixture_attitudes: attitudes(fixture),
            }
        })
        .collect();
    let total: u64 = rows.iter().map(|x| x.drops).sum();
    Ok(LandingPlan {
        clause: clause.into(),
        scatter_factor: sf,
        drops: total,
        fixture: rows.iter().map(|x| x.fixture).sum(),
        retraction_cycles: total / 100,
        rows,
    })
}

fn lives(
    clause: &str,
    item: &str,
    r: &FatigueResult,
    checks: &mut Vec<Check>,
) -> Result<(), String> {
    let done = r.lives_completed;
    for (name, v) in [
        ("lives_completed", done),
        ("first_defect_life", r.first_defect_life),
        ("major_failure_life", r.major_failure_life),
    ] {
        if v.is_some_and(|v| !(v.is_finite() && v >= 0.0)) {
            return Err(format!("{name} must be a number of lifetimes, 0 or above."));
        }
    }
    let major = r.major_failure_life;
    let defect = r
        .first_defect_life
        .into_iter()
        .chain(major)
        .min_by(f64::total_cmp);
    let Some(done) = done.or(major) else {
        if defect.is_some() {
            return Err(format!(
                "{item}: give lives_completed with first_defect_life."
            ));
        }
        return Ok(());
    };
    let early = defect.filter(|d| *d <= SCATTER_DEMONSTRATE);
    let (v, detail) = match early {
        Some(d) => (
            Verdict::Fail,
            format!("defect at {d} lifetimes, within the first two: redesign and retest"),
        ),
        None if done >= SCATTER_DEMONSTRATE => (
            Verdict::Pass,
            format!("{done} lifetimes without a defect in the first two"),
        ),
        None => (Verdict::Incomplete, format!("{done} of 2 lifetimes")),
    };
    checks.push(check(
        clause,
        format!("{item}: two-lifetime demonstration"),
        v,
        detail,
    ));
    let ended = done >= SCATTER_TERMINATE || major.is_some();
    checks.push(check(
        clause,
        format!("{item}: test termination"),
        if ended { Verdict::Pass } else { Verdict::Incomplete },
        if ended {
            "four lifetimes or a major non-repairable failure reached".into()
        } else {
            "continue to a major non-repairable failure or four lifetimes (loads may be raised in the fourth)".into()
        },
    ));
    if major.is_some_and(|m| m <= SCATTER_DEMONSTRATE) {
        checks.push(check(
            "3.7.1.15a",
            format!("{item}: teardown inspection"),
            Verdict::Incomplete,
            "due: catastrophic failure within two lifetimes, with fractography".into(),
        ));
    } else if done >= SCATTER_TERMINATE {
        checks.push(check(
            "3.7.1.15b",
            format!("{item}: teardown inspection"),
            Verdict::Incomplete,
            "due: four lifetimes completed, with concurrence of the contracting activity".into(),
        ));
    }
    Ok(())
}

fn fatigue_plan(inp: &Input, f: &Fatigue, checks: &mut Vec<Check>) -> Result<FatiguePlan, String> {
    let life = positive("life_hours", f.life_hours)?;
    if life > 1e6 {
        return Err(
            "life_hours is above 1,000,000. Give the flight hours of one service life.".into(),
        );
    }
    let general =
        optional("general_inspection_h", f.general_inspection_h)?.unwrap_or(GENERAL_INSPECTION_H);
    let major = optional("major_inspection_h", f.major_inspection_h)?.unwrap_or(MAJOR_INSPECTION_H);
    if general > GENERAL_INSPECTION_H || major > MAJOR_INSPECTION_H || general < 1.0 || major < 1.0
    {
        return Err("3.7.1: general inspections at least every 250 h and major ones every 1000 h; give intervals from 1 h up to these.".into());
    }
    let count = |hours: f64| {
        (
            (hours / general + 1e-9) as u64,
            (hours / major + 1e-9) as u64,
        )
    };
    let demonstrate = SCATTER_DEMONSTRATE * life;
    let terminate = SCATTER_TERMINATE * life;
    let mut gear = vec![
        "one main and one nose gear on a test rig, MIL-A-8866 loads flight by flight (3.7.1.7)"
            .to_string(),
    ];
    let catapults = optional("catapults_per_life", f.catapults_per_life)?;
    if inp.program.features.contains(&F::Catapult) {
        gear.push("nose gear: lifetimes 1 and 2 flight by flight".into());
        gear.push(catapults.map_or_else(
            || "nose gear: then two lifetimes of catapult loads (give catapults_per_life for the count)".into(),
            |c| format!("nose gear: then two lifetimes of catapult loads, {:.0} launches", 2.0 * c),
        ));
        gear.push("nose gear: then lifetimes 3 and 4".into());
    }
    if inp.program.features.contains(&F::ArrestingHook) {
        gear.push("after 3.7.1.5 and 3.7.1.7, continue the arresting hook assembly and nose gear to find the life of each major element (3.7.1.8)".into());
    }
    lives("3.7.1", "airframe", &f.airframe, checks)?;
    if let Some(e) = &f.empennage_dynamic {
        lives("3.7.1.6.1", "empennage dynamic", e, checks)?;
    }
    Ok(FatiguePlan {
        hours_demonstrate: demonstrate,
        hours_terminate: terminate,
        inspections_demonstrate: count(demonstrate),
        inspections_terminate: count(terminate),
        gear_sequence: gear,
        rig_capacity_n: optional(
            "max_wing_deflection_limit_load_n",
            f.max_wing_deflection_limit_load_n,
        )?
        .map(|l| 1.5 * l),
    })
}

/// Days since 1970-01-01 of a Gregorian date (H. Hinnant's algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// The date `DAYS_BEFORE_RELEASE` days before `date` (`YYYY-MM-DD`).
pub fn complete_by(date: &str) -> Result<String, String> {
    let bad = || format!("release date '{date}' is not a date. Write YYYY-MM-DD.");
    let parts: Vec<i64> = date
        .split('-')
        .map(|p| p.parse::<i64>().map_err(|_| bad()))
        .collect::<Result<_, _>>()?;
    let [y, m, d] = parts[..] else {
        return Err(bad());
    };
    if !(1900..=2200).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return Err(bad());
    }
    let days = days_from_civil(y, m, d);
    if civil_from_days(days) != (y, m, d) {
        return Err(bad());
    }
    let (y, m, d) = civil_from_days(days - DAYS_BEFORE_RELEASE);
    Ok(format!("{y:04}-{m:02}-{d:02}"))
}

const NOT_COMPUTED: [&str; 10] = [
    "3.1, 3.2.1, 3.2.2, 3.3.2, 3.3.3, 3.3.4.1-3.3.4.3, 3.3.4.8, 3.3.5, 4, 5, 6: procedure, design development and reporting; nothing to compute",
    "3.3.4.5, 3.7.1.4: thermal and moisture environment; needs your profiles and material data",
    "3.3.4.6, 3.3.4.9, 3.3.4.10: pressurization effects, door deflections, movable surfaces (may be run to 1.25 limit load); test observations",
    "3.3.6.1: deformation load (MIL-A-8860B 3.1.4: no harmful deformation from limit loads); test observation",
    "3.3.6.6c-e and g-h: joint separation, delamination, strain redistribution, MIL-A-8866 effects, repairs; test observations",
    "3.4.2, 3.6.1, 3.6.3: overpressure and gust response, fuel tank sealing, wind tunnel tests; no values printed",
    "3.5.2 servicing variations: MIL-A-8863 sets them (see alder mil-supplement)",
    "3.7.1.5, 3.7.1.6, 3.7.1.9, 3.7.1.10, 3.7.1.13: test loads come from the MIL-A-8866 spectra (see alder mil-spectrum) and your approved rational schedule",
    "3.8, 3.9: deleted by Amendment 1, superseded by MIL-A-8870C 4.3",
    "Table X multivariate envelope, failing-drop increments: not printed (MIL-A-8863, NAVAIR approval)",
];

pub fn compute(inp: &Input) -> Result<Report, String> {
    let p = &inp.program;
    if !(1.0..=10.0).contains(&p.ultimate_factor) {
        return Err("ultimate_factor must be between 1 and 10 (usually 1.5, 6.5.4).".into());
    }
    let (matrix, omitted, mut notes) = matrix(inp);
    let (mut schedules, mut checks, mut levels, mut releases) = (vec![], vec![], vec![], vec![]);
    statics(inp, &matrix, &mut schedules, &mut checks)?;
    composites(inp, &mut levels, &mut checks)?;
    pressures_and_proof(inp, &mut levels, &mut notes)?;
    if p.features.contains(&F::ArrestingHook) {
        if let Some(w) = inp
            .drop
            .as_ref()
            .map(|d| d.design_weight_kg)
            .filter(|w| w.is_finite() && *w > 0.0)
        {
            levels.push(level("3.4.1 Table I.e", "arresting drag load 2.0 W", 2.0 * w * G0, "N", "W = [drop] design_weight_kg; test magnitude is design ultimate, the table does not say if 2.0 W already holds the factor, so ALDER does not apply it"));
        }
    }
    let drop = match &inp.drop {
        Some(d) => Some(drop_plan(inp, d, &mut levels, &mut checks)?),
        None => None,
    };
    let landing = match &inp.repeated_landing {
        Some(r) => Some(landing_plan(inp, r, &mut notes)?),
        None => None,
    };
    let fatigue = match &inp.fatigue {
        Some(f) => Some(fatigue_plan(inp, f, &mut checks)?),
        None => None,
    };
    if let Some(t) = &inp.tank_leakage {
        if !p.features.contains(&F::IntegralFuelTanks) {
            return Err("[tank_leakage] needs 'integral-fuel-tanks' in program.features.".into());
        }
        if !(t.hours_completed.is_finite() && t.hours_completed >= 0.0) {
            return Err("tank_leakage.hours_completed must be 0 or above.".into());
        }
        let v = if t.disqualifying_leakage {
            Verdict::Fail
        } else if t.hours_completed >= TANK_LEAKAGE_H {
            Verdict::Pass
        } else {
            Verdict::Incomplete
        };
        checks.push(check("3.7.1.11.1", "integral tank leakage qualification", v, format!("{} of {TANK_LEAKAGE_H} h of the 3.7.1.5 spectrum, no scatter factor; disqualifying leakage or repair: {}", t.hours_completed, if t.disqualifying_leakage { "yes, redesign and repeat" } else { "no" })));
    }
    for r in &inp.release {
        releases.push(ReleaseDate {
            name: r.name.clone(),
            release: r.date.clone(),
            tests_complete_by: complete_by(&r.date)?,
        });
    }
    let mut test_articles: Vec<String> = ["static", "fatigue", "drop"].map(String::from).to_vec();
    if p.features.contains(&F::HorizontalTail) || p.features.contains(&F::VerticalTail) {
        test_articles.push("empennage (dynamic fatigue, 3.7.1.6.1)".into());
    }
    let mut assumptions = vec![
        format!("Ultimate = {} x limit (6.5.4, \"usually 1.5\"); 'max design' landing and bird-strike loads are applied as given, with no factor (6.5.3).", p.ultimate_factor),
        "All loads, speeds, pressures, lives, margins and test results are yours; the specification prints none of them.".into(),
        "Table IVc and IVd print their own letter in the list of more critical tests; ALDER takes each of IVa-d to failure only if it is the most critical of the four.".into(),
        "3.3.1 order: proof tests before first flight; integral tank repeated loads (a); flight design ultimate (b); other design ultimate and max design; failing tests last, after all design ultimate loads and design sinking speeds. Which test is a flight condition is ALDER's split (override with flight = true or false).".into(),
        "The test articles and fixtures (3.3, 3.7.1.1) and the sequence need Government approval.".into(),
    ];
    if inp.repeated_landing.is_some() {
        assumptions.push("3.7.1.14: MIL-A-8866C Table I sinking speeds; drops are spread over the most severe 500 landings of a life in proportion; the scatter factor 2 of 3.7.1 is used (3.7.1.14.2 does not repeat it); 3.5 drop credit goes to the fastest level it covers; Table XI counts are rounded per level.".into());
    }
    assumptions.extend(notes);
    Ok(Report {
        specification: "MIL-A-8867C(AS) with Amendment 1".into(),
        program: p.name.clone(),
        ultimate_factor: p.ultimate_factor,
        test_articles,
        matrix,
        omitted,
        schedules,
        levels,
        drop,
        landing,
        fatigue,
        releases,
        checks,
        assumptions,
        not_computed: NOT_COMPUTED.map(String::from).to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(extra: &str) -> Input {
        parse(&format!(
            "[program]\nname = \"t\"\ntype_class = \"VF\"\ncarrier_based = true\nfeatures = [\"catapult\", \"arresting-hook\", \"horizontal-tail\", \"composite-structure\", \"pressurized-cabin\"]\n{extra}"
        ))
        .unwrap()
    }

    fn row<'a>(r: &'a Report, id: &str) -> &'a MatrixRow {
        r.matrix.iter().find(|x| x.test == id).unwrap()
    }

    #[test]
    fn matrix_follows_features_and_tables() {
        let r = compute(&input("")).unwrap();
        assert_eq!(row(&r, "I.e").magnitude, Magnitude::DesignUltimate);
        assert_eq!(row(&r, "I.a").magnitude, Magnitude::Failing);
        assert_eq!(row(&r, "II.a").pct_limit, 150.0);
        assert_eq!(row(&r, "V.a").magnitude, Magnitude::MaxDesign);
        assert_eq!(row(&r, "V.a").pct_limit, 100.0);
        assert_eq!(row(&r, "II.b").phase, 2);
        assert_eq!(row(&r, "V.c").phase, 3);
        assert_eq!(row(&r, "II.a").phase, 4);
        assert!(!r.matrix.iter().any(|x| x.test == "II.g"));
        assert!(r.omitted.iter().any(|o| o.starts_with("II.g")));
        // Every table is present once in the full list.
        assert_eq!(TABLES.len(), 7 + 14 + 11 + 7 + 7 + 6 + 5 + 5 + 12);
    }

    #[test]
    fn margins_pick_the_failing_test() {
        let m =
            |id: &str, ms: f64| format!("[[static]]\ntest = \"{id}\"\nmargin_of_safety = {ms}\n");
        let text = m("IV.a", 0.2)
            + &m("IV.b", 0.05)
            + &m("IV.c", 0.3)
            + &m("IV.d", 0.4)
            + &m("II.a", 0.1)
            + &m("II.f", 0.2);
        let r = compute(&input(&text)).unwrap();
        assert_eq!(row(&r, "IV.b").magnitude, Magnitude::Failing);
        for id in ["IV.a", "IV.c", "IV.d", "II.f"] {
            assert_eq!(row(&r, id).magnitude, Magnitude::DesignUltimate, "{id}");
        }
        let r = compute(&input(&(m("II.a", 0.3) + &m("II.f", 0.2)))).unwrap();
        assert_eq!(row(&r, "II.f").magnitude, Magnitude::Failing);
    }

    #[test]
    fn equal_margins_are_not_more_critical() {
        let text: String = [
            ("IV.a", 0.05),
            ("IV.b", 0.05),
            ("IV.c", 0.3),
            ("IV.d", 0.4),
            ("IX.a", 0.0),
            ("IX.b", 0.0),
            ("II.a", 0.1),
            ("II.f", 0.1),
        ]
        .iter()
        .map(|(id, ms)| format!("[[static]]\ntest = \"{id}\"\nmargin_of_safety = {ms}\n"))
        .collect();
        let r = compute(&input(&text)).unwrap();
        for id in ["IV.a", "IV.b", "IX.a", "IX.b", "II.f"] {
            assert_eq!(row(&r, id).magnitude, Magnitude::Failing, "{id}");
        }
        for id in ["IV.c", "IV.d"] {
            assert_eq!(row(&r, id).magnitude, Magnitude::DesignUltimate, "{id}");
        }
    }

    #[test]
    fn load_steps_keep_the_increment_limits() {
        let s = load_steps(150.0);
        assert_eq!(
            s,
            [0.0, 20.0, 40.0, 60.0, 80.0, 100.0, 110.0, 115.0, 120.0, 130.0, 140.0, 150.0]
        );
        assert_eq!(load_steps(100.0).last(), Some(&100.0));
        assert_eq!(
            load_steps(125.0),
            [0.0, 20.0, 40.0, 60.0, 80.0, 100.0, 110.0, 115.0, 120.0, 125.0]
        );
    }

    #[test]
    fn static_results_are_judged() {
        let text = "[[static]]\ntest = \"II.b\"\nlimit_load = 200.0\nachieved_pct_limit = 160.0\nknockdown = 0.9\npermanent_set_pct_limit = 115.0\n";
        let r = compute(&input(text)).unwrap();
        assert_eq!(r.schedules[0].test_load, 300.0);
        // 160 x 0.9 = 144 % < 150 %; set at 115 % is "at or below".
        assert_eq!(
            r.checks
                .iter()
                .filter(|c| c.verdict == Verdict::Fail)
                .count(),
            2
        );
        assert!(compute(&input("[[static]]\ntest = \"V.a\"\nfactor = 1.5\n")).is_err());
        assert!(compute(&input("[[static]]\ntest = \"II.g\"\n")).is_err());
    }

    #[test]
    fn composite_figure_2() {
        let text = "[[composite]]\nname = \"skin\"\nrt_failure_strain = 6000.0\nenv_allowable_strain = 4500.0\nstrain_at_150_pct = 4000.0\npredicted_failure_pct_limit = 195.0\n";
        let r = compute(&input(text)).unwrap();
        let p_fr = r.levels.iter().find(|l| l.item.contains("P_FR")).unwrap();
        assert!((p_fr.value - 200.0).abs() < 1e-9);
        assert_eq!(r.checks[0].verdict, Verdict::Pass);
        assert_eq!(r.checks[1].verdict, Verdict::Fail);
    }

    #[test]
    fn cabin_pressures() {
        let text = "[pressurization]\nmax_operating_kpa = 40.0\nmax_relief_valve_kpa = 44.0\nmax_repeated_kpa = 45.0\n";
        let r = compute(&input(text)).unwrap();
        let v: Vec<f64> = r.levels.iter().map(|l| l.value).collect();
        assert!((v[0] - 53.2).abs() < 1e-9 && (v[1] - 88.0).abs() < 1e-9 && v[2] == 45.0);
    }

    const DROP: &str = "[drop]\ndesign_sink_fps = 20.0\ndesign_weight_kg = 1000.0\ntouchdown_speeds_kn = [100.0]\nmain_rolling_radius_m = 0.5\n";

    #[test]
    fn drop_steps_wheel_speed_and_drag() {
        let r = compute(&input(DROP)).unwrap();
        let d = r.drop.unwrap();
        assert_eq!(d.sink_steps_fps.len(), 9);
        assert_eq!((d.sink_steps_fps[0], d.sink_steps_fps[8]), (16.0, 20.0));
        // 100 kn = 51.444 m/s; / 0.5 m = 102.89 rad/s = 982.5 rpm.
        assert!((d.wheel_rpm[0].1.unwrap() - 982.5).abs() < 0.5);
        assert!(d.rows.iter().any(|x| x.test == "X.j"));
        assert!(!d.rows.iter().any(|x| x.test == "X.g"));
        let drag = r
            .levels
            .iter()
            .find(|l| l.clause == "3.4.1 Table I.e")
            .unwrap();
        assert!((drag.value - 19_613.3).abs() < 0.01);
    }

    #[test]
    fn repeated_landings_add_up() {
        let text =
            "[repeated_landing]\nvv_fps = 12.0\nsigma_fps = 3.0\nlandings_per_life = 2000.0\n";
        let p = compute(&input(text)).unwrap().landing.unwrap();
        assert_eq!(p.drops, 1000);
        assert_eq!(p.retraction_cycles, 10);
        // Spectrum x 2 = 4000 landings; drops cover the severe end.
        assert_eq!(p.rows.iter().map(|r| r.required).sum::<u64>(), 4000);
        for r in &p.rows {
            assert_eq!(r.fixture, r.required.saturating_sub(r.drops));
            assert_eq!(r.drop_attitudes.iter().sum::<u64>(), r.drops);
        }
        assert_eq!(p.rows.iter().map(|r| r.drops).sum::<u64>(), 1000);
        // Fastest level: 2 per 1000 landings = 4 per life, 4 of the top 500 -> 8 of 1000 drops.
        assert_eq!(p.rows[0].drops, 8);
        assert!((p.rows[0].sink_fps - 21.3).abs() < 1e-9);
        assert_eq!(attitudes(10), [3, 4, 1, 2]);
        let mut vs = input(text);
        vs.program.type_class = "VS".into();
        assert_eq!(compute(&vs).unwrap().landing.unwrap().drops, 1500);
        let mut land = input(text);
        land.program.carrier_based = false;
        let p = compute(&land).unwrap().landing.unwrap();
        assert_eq!((p.drops, p.fixture), (0, 4000));
    }

    #[test]
    fn a_flared_landing_type_uses_the_flared_column() {
        // 8866C Table I: flared field landings run from 10 ft/s (0.5 per 1000) down to 1 ft/s.
        let text = "[repeated_landing]\nlanding_type = \"flared\"\nlandings_per_life = 2000.0\n";
        let p = compute(&input(text)).unwrap().landing.unwrap();
        assert_eq!(p.rows.len(), 10);
        assert_eq!((p.rows[0].sink_fps, p.rows[0].per_life), (10.0, 1.0));
    }

    #[test]
    fn fatigue_hours_and_verdicts() {
        let text = "[fatigue]\nlife_hours = 6000.0\n[fatigue.airframe]\nlives_completed = 2.5\n";
        let r = compute(&input(text)).unwrap();
        let f = r.fatigue.as_ref().unwrap();
        assert_eq!(
            (f.hours_demonstrate, f.hours_terminate),
            (12_000.0, 24_000.0)
        );
        assert_eq!(f.inspections_demonstrate, (48, 12));
        assert_eq!(r.checks[0].verdict, Verdict::Pass);
        assert_eq!(r.checks[1].verdict, Verdict::Incomplete);
        let text = "[fatigue]\nlife_hours = 6000.0\n[fatigue.airframe]\nlives_completed = 1.6\nfirst_defect_life = 1.5\n";
        let r = compute(&input(text)).unwrap();
        assert!(r.failed());
    }

    #[test]
    fn release_dates() {
        assert_eq!(complete_by("2027-03-15").unwrap(), "2027-02-13");
        assert_eq!(complete_by("2028-03-01").unwrap(), "2028-01-31");
        assert!(complete_by("2027-02-30").is_err());
        assert!(complete_by("soon").is_err());
    }
}
