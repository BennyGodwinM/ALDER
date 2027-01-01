//! Contract types. Unknown fields are rejected so a typo never silently drops data.
//! Every type derives `JsonSchema` so `alder schema` stays in step with the code.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    /// Must equal [`super::SCHEMA_VERSION`] in major version.
    pub schema_version: String,
    pub aircraft: Aircraft,
    #[serde(default)]
    pub frame: Frame,
    #[serde(default)]
    pub surfaces: Vec<Surface>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuselage: Option<Fuselage>,
    pub speeds: Speeds,
    /// Rudder data for 25.351; without it the yaw manoeuvre is reported as not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rudder: Option<Rudder>,
    /// Aileron data for the 25.349(a) rolling manoeuvres; without it they are reported as not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aileron: Option<Aileron>,
    /// Unsymmetrical empennage loads from slipstream, interference and buffet (23.427(a),
    /// 25.427(a) and (d)); without them that part is reported as not computed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub empennage_loads: Vec<EmpennageLoad>,
    /// Elevator (or stabilator) and short-period data for the MIL-A-8861B(AS) 3.2.2 accelerated pitch
    /// manoeuvres (`alder pitch --mil-class`); without it they are not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_control: Option<PitchControl>,
    /// Movable control surfaces (ailerons, elevators, rudders, flaps, tabs) for the hinge moments and
    /// control-system loads of `alder controls` (14 CFR 23.391-23.415 and 25.391-25.415).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub control_surfaces: Vec<ControlSurface>,
    /// Primary control systems (one per aileron, elevator or rudder circuit) for the pilot-effort limit,
    /// system loads, dual controls and ground-gust locks of 14 CFR 23.395-23.399 and 25.395-25.415.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub control_systems: Vec<ControlSystem>,
    /// Secondary controls (flap, tab, spoiler, brake levers) for 14 CFR 23.405 and 25.405.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secondary_controls: Vec<SecondaryControl>,
    /// Loads of special devices (slots, spoilers) from test data (14 CFR 23.459, 25.459).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub special_devices: Vec<SpecialDeviceLoad>,
    /// Flap positions and speed-control devices for the high-lift and drag-device conditions
    /// (14 CFR 23.345, 23.373, 25.335(e)(f), 25.345, 25.373, 25.457); without it `alder highlift`
    /// does not compute them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high_lift: Option<HighLift>,
    /// Manoeuvring load factors below those of 23.337 / 25.337, justified by design features that make it
    /// impossible to exceed them in flight (23.337(c), 25.337(d)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lower_load_factors: Option<LowerLoadFactors>,
    /// Structural reserve fuel condition (14 CFR 23.343(c), 25.343).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structural_reserve_fuel: Option<ReserveFuel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aero: Option<Aero>,
    /// Aerodynamic data against Mach number, for the compressibility effects of 23.321(c) and 25.321(b).
    /// Without it the flight loads are computed with the `[aero]` values at every speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compressibility: Option<Compressibility>,
    /// Wing bending and torsion stiffness, for the redistribution of loads by deflection
    /// (23.301(c), 25.301(c)). Without it the wing is rigid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wing_stiffness: Option<WingStiffness>,
    /// Limit loads with the systems fully operative, from your analysis of the airplane with its
    /// systems (25.302(b)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub system_operative_loads: Vec<NamedLoad>,
    pub mass: Mass,
    #[serde(default)]
    pub propulsion: Vec<Propulsor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gear: Option<Gear>,
    /// Hull or float geometry for the seaplane water loads of 14 CFR 23.521-23.537 and
    /// 25.521-25.537 (`alder water`). Absent: a landplane, no water loads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water: Option<Water>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structure: Option<Structure>,
    /// Cabin pressure data beyond `fuselage.delta_p_pa`, for 23.365 / 25.365 and the residual-strength
    /// pressure cases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cabin_pressure: Option<CabinPressure>,
    /// Flags and geometry for the emergency-landing conditions of 23.561, 23.562(d) and 25.561.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emergency_landing: Option<EmergencyLanding>,
    /// Geometry of a rear lift truss (23.369).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rear_lift_truss: Option<RearLiftTruss>,
    /// Rational aerodynamic data for a canard or tandem wing airplane (23.302, 23.341(b), 23.423),
    /// for `alder special`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forward_surface: Option<ForwardSurface>,
    /// Designer's flick (snap roll) manoeuvre loads for acrobatic category airplanes (23.347(b)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flick_manoeuvres: Vec<FlickManoeuvre>,
    /// Damage-tolerance inputs for the residual-strength load sets of 23.571-23.573 and 25.571.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damage_tolerance: Option<DamageTolerance>,
    /// System failure conditions of 25.302(c), from the system safety assessment.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failure_conditions: Vec<FailureCondition>,
    /// Designer-supplied angular-velocity conditions for the gyroscopic loads of 23.371 and 25.371
    /// (yaw, roll, gust and landing combinations). The regulations print no velocities for them, so
    /// they come from the designer's manoeuvre simulation. Each applies to every rotating engine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub angular_conditions: Vec<AngularCondition>,
    /// Two-spar wing box definition for the preliminary section stress and margin check (`alder box`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wing_box: Option<WingBox>,
    /// Tail boxes for the preliminary margin check.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tail_boxes: Vec<TailBox>,
    /// Stiffened fuselage shell for the preliminary margin check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuselage_box: Option<FuselageBox>,
    /// Plugins used by this project, pinned by version (and optionally content hash).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<PluginRef>,
    /// Structural modes for the dynamic gust analysis of 25.341; without them `alder gust` treats the
    /// airplane as rigid. One entry per loading condition (or one without `condition` for all).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flexible: Vec<FlexibleModel>,
    /// Data for the lateral (directional) gust analysis of `alder gust --lateral`: yaw inertia and the
    /// aerodynamic factors of the vertical tail and body that the planform data do not give.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directional: Option<Directional>,
    /// Pitch and horizontal tail data for the vertical gust analysis. Its presence (an empty table is enough)
    /// adds the rigid pitch degree of freedom and the horizontal tail to the dynamic model of `alder gust` and
    /// `alder turbulence`; without it the model is heave and the wing only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longitudinal: Option<Longitudinal>,
    /// One entry per producing tool or hand-edited file.
    #[serde(default)]
    pub provenance: Vec<Provenance>,
    /// Special factors from the project's plugin, set at run time by the plugin layer. Never read
    /// from or written to a contract file.
    #[serde(skip)]
    pub special_factors: Vec<SpecialFactor>,
}

/// A special factor of 14 CFR 23.619 / 25.619 declared by a plugin. It raises the margin checks it
/// applies to; it never changes loads.
#[derive(Clone, Debug, PartialEq)]
pub struct SpecialFactor {
    pub id: String,
    /// `all`, `fittings`, `joints`, `attachments` or `bearings`.
    pub applies_to: String,
    pub value: f64,
    /// Plugin, version and clause, for the output.
    pub source: String,
}

/// The `applies_to` classes the wing box check can place; others are recorded only.
pub const SPECIAL_FACTOR_CLASSES: [&str; 5] =
    ["all", "fittings", "joints", "attachments", "bearings"];

/// Longitudinal data for the pitch and tail coupling of the vertical gust analysis. Every field is optional; a
/// missing one is replaced by the stated default and the result says so.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Longitudinal {
    /// Pitch moment of inertia about the CG (kg m2) for every loading condition. Absent: summed from the mass
    /// items (point masses plus any own inertia), which under-estimates it unless the items carry their own inertia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iyy_kgm2: Option<f64>,
    /// Dynamic pressure at the horizontal tail over the free-stream value. Absent: 1.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub htail_dynamic_pressure_ratio: Option<f64>,
    /// Downwash gradient `d(epsilon)/d(alpha)` at the horizontal tail. Absent: `2 a / (pi AR)` of the wing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downwash_gradient: Option<f64>,
    /// Horizontal tail lift-curve slope per radian. Absent: the Helmbold estimate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub htail_lift_slope_per_rad: Option<f64>,
    /// Normal-force slope of the fuselage (and nacelles and other bodies not in the wing or tail lift) per radian of
    /// body angle of attack, as `dCN/dalpha` based on the wing area. Positive. It is destabilising when its centre
    /// is ahead of the CG. Give it with `fuselage_ac_x_m`; absent: the fuselage adds no pitch moment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuselage_normal_force_slope_per_rad: Option<f64>,
    /// Streamwise position (m, x aft, same axes as the mass items) of the centre of the fuselage normal force.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuselage_ac_x_m: Option<f64>,
}

/// Directional (lateral) data for the lateral gust analysis of 25.341. Every field is optional; a missing
/// one is replaced by the stated default and the result says so.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Directional {
    /// Yaw moment of inertia about the CG (kg m2) for every loading condition. Absent: ALDER sums the
    /// mass items (point masses plus any own inertia), which under-estimates it unless the items carry
    /// their own inertia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub izz_kgm2: Option<f64>,
    /// Roll moment of inertia about the CG (kg m2) for every loading condition. Absent: summed from the mass
    /// items as for `izz_kgm2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ixx_kgm2: Option<f64>,
    /// Effective dihedral angle of the wing for the lateral gust (degrees): the angle that gives the wing
    /// pair the rolling moment of the sideslip (dihedral, sweep and wing-body effects together). Absent: the wing
    /// `dihedral_deg`, which leaves out the sweep and wing-body effects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wing_effective_dihedral_deg: Option<f64>,
    /// Dynamic pressure at the vertical tail over the free-stream value. Absent: 1.0. The lateral gust
    /// uses it as given; the yaw manoeuvres use it only when above 1 (propeller slipstream).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fin_dynamic_pressure_ratio: Option<f64>,
    /// Sidewash factor `1 - d(sigma)/d(beta)` that reduces the sideslip the vertical tail sees (fuselage and
    /// wing sidewash). Absent: 1.0 (no reduction, conservative for the tail load).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fin_sidewash_factor: Option<f64>,
    /// Side-force slope of the airplane without its vertical tail (fuselage, nacelles, wing), `dCY/dbeta`
    /// magnitude per radian on the wing reference area. Absent: no side force from the body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_side_force_per_rad: Option<f64>,
    /// Destabilising yaw-moment slope of the airplane without its vertical tail, `dCn/dbeta` per radian on the
    /// wing reference area and span (positive = destabilising). Together with the side-force slope it fixes
    /// where the body force acts. Absent: the body force acts at the CG.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_cn_beta_per_rad: Option<f64>,
}

/// One gyroscopic condition: the airframe angular velocities and load factor of a manoeuvre, for the
/// gyroscopic moment `H x w` on each engine mount.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AngularCondition {
    /// Label shown in the loads table, e.g. "rudder kick at VA".
    pub name: String,
    /// Regulation paragraph this condition stands for, e.g. "25.351" or "25.473".
    pub clause: String,
    /// Peak pitch velocity, rad/s, nose-up positive (magnitude is used when the rotation sense is unknown).
    #[serde(default)]
    pub pitch_rate_rad_s: f64,
    /// Peak yaw velocity, rad/s, nose-right positive.
    #[serde(default)]
    pub yaw_rate_rad_s: f64,
    /// Normal load factor at the engine CG in the same instant (inertia on the engine mass).
    pub load_factor: f64,
}

/// A plugin pinned by this project. `cert_basis = "plugin"` takes its limits from the plugin's
/// envelope.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PluginRef {
    /// Reverse-DNS plugin id, e.g. `com.example.str-001`.
    pub id: String,
    /// Exact plugin version.
    pub version: String,
    /// Content hash (hex SHA-256 as printed by `alder plugin validate`); when present it must match.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// Id of the plugin envelope to use for the V-n diagram.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope: Option<String>,
    /// Overrides of the plugin's parameters (in each parameter's own unit), within its range.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub params: std::collections::BTreeMap<String, f64>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    #[default]
    GaNormal,
    GaUtility,
    GaAerobatic,
    Commuter,
    Transport,
    Fighter,
    Uav,
    Evtol,
    Other,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CertBasis {
    Far23,
    Cs23,
    AstmF3116,
    Far25,
    Cs25,
    /// No regulation: user-defined load factors and speeds.
    #[default]
    None,
    /// Requirements from a company plugin named in `[[plugins]]` (see the plugin design docs).
    Plugin,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Aircraft {
    pub name: String,
    #[serde(default)]
    pub category: Category,
    #[serde(default)]
    pub cert_basis: CertBasis,
    /// Amendment or revision of the basis, e.g. "Amdt 23-64" or "CS-23 Amdt 5". Required for any basis but `none`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cert_amendment: Option<String>,
    /// AVIDES layout kind (conventional, canard, tandem_wing, ...), kept as text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lift_system: Option<String>,
    pub mtow_kg: f64,
    /// Maximum landing weight as a mass (kg). 14 CFR 25.341(a)(6) needs it for the flight profile
    /// alleviation factor (R1 = maximum landing weight / maximum take-off weight). When absent
    /// `alder gust` takes the heaviest `mass.conditions` entry whose name contains "landing", else
    /// uses Fg = 1 and says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_landing_mass_kg: Option<f64>,
    /// Design ramp weight (maximum weight for ground handling), 25.489. Default: each loading
    /// condition's mass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_ramp_mass_kg: Option<f64>,
    /// Maximum zero fuel weight as a mass (kg), for R2 of 14 CFR 25.341(a)(6). When absent
    /// `alder gust` uses Fg = 1 and says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_zero_fuel_mass_kg: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Wing root leading edge (AVIDES convention for its beam model).
    #[default]
    WingRootLeadingEdge,
    Nose,
    Datum,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    #[serde(default)]
    pub origin: Origin,
    /// Fixed by the contract: "x_aft_y_right_z_up". Present so a file states it explicitly.
    #[serde(default = "default_axes")]
    pub axes: String,
}

impl Default for Frame {
    fn default() -> Self {
        Frame {
            origin: Origin::default(),
            axes: default_axes(),
        }
    }
}

pub fn default_axes() -> String {
    "x_aft_y_right_z_up".to_string()
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    Wing,
    Htail,
    Vtail,
    Canard,
    Strut,
    Boom,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Surface {
    pub name: String,
    pub kind: SurfaceKind,
    /// Reference (planform) area of the whole surface, both sides (m2).
    pub area_m2: f64,
    /// Full span, tip to tip (m). For a vertical surface, the height.
    pub span_m: f64,
    pub taper: f64,
    pub sweep_le_deg: f64,
    #[serde(default)]
    pub dihedral_deg: f64,
    #[serde(default)]
    pub incidence_deg: f64,
    /// Wing only: aerodynamic twist of the tip relative to the root, degrees, linear along the span,
    /// negative = washout. Used only with `aero.span_loading = "weissinger"`; absent means none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip_twist_deg: Option<f64>,
    /// Root leading-edge position in the contract frame (m).
    pub root_le_m: [f64; 3],
    /// Chordwise position of the structural (elastic) axis as a fraction of local chord.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elastic_axis_frac: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub airfoil: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thickness_ratio: Option<f64>,
    /// Section pitching-moment coefficient about the quarter chord (negative = nose down). When
    /// absent ALDER estimates it from a NACA 4-digit `airfoil` name by thin-airfoil theory and
    /// flags the result as estimated; absent and not a 4-digit name means zero, with a warning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cm_ac: Option<f64>,
    /// Horizontal tail only: planform area of outboard fins (end plates) above the horizontal surface,
    /// both sides together (m2). Used for the unsymmetrical fin loading of 25.445(b).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fin_above_m2: Option<f64>,
    /// As `fin_above_m2`, for fins below the horizontal surface (m2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fin_below_m2: Option<f64>,
    /// Horizontal tail only: it is carried by the vertical tail (T-tail or cruciform), so the
    /// combined surface loads of 23.427(c) and 25.427(c) apply whatever its dihedral.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supported_by_vertical_tail: Option<bool>,
    /// Horizontal tail only: aerodynamic influence of outboard fins (23.445(a), (c), (d),
    /// 25.445(a)), from your aerodynamic data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fin_interference: Option<FinInterference>,
}

/// Influence of the outboard fins on the horizontal tail that carries them.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FinInterference {
    /// Height of the side-force centre of the fins above the horizontal surface, m (negative below).
    pub force_height_m: f64,
    /// Horizontal load induced on each half of the horizontal surface per unit of total fin side
    /// force (antisymmetric: up on one side, down on the other). Zero if negligible.
    pub induced_load_ratio: f64,
    /// End-plate factor on the fin loading of 23.445(b) / 25.445(b) (23.445(c)), at least 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endplate_factor: Option<f64>,
}

/// An unsymmetrical empennage load of yours from slipstream, aerodynamic interference or buffet
/// (23.427(a), 25.427(a) and (d)).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EmpennageLoad {
    pub name: String,
    pub source: EmpennageLoadSource,
    /// Name of a horizontal tail surface.
    pub surface: String,
    /// Limit load on the left half, N, up.
    pub left_n: f64,
    /// Limit load on the right half, N, up.
    pub right_n: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EmpennageLoadSource {
    Slipstream,
    Interference,
    Buffet,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Fuselage {
    pub length_m: f64,
    pub max_width_m: f64,
    pub max_height_m: f64,
    pub pressurised: bool,
    /// Cabin pressure differential at limit (Pa), required when `pressurised`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_p_pa: Option<f64>,
    /// Stations along the fuselage: x (m) with section width and height (m).
    #[serde(default)]
    pub stations: Vec<FuselageStation>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FuselageStation {
    pub x_m: f64,
    pub width_m: f64,
    pub height_m: f64,
}

/// Cabin pressure data (23.365, 25.365, 23.571-23.573, 25.571).
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CabinPressure {
    /// Normal operating differential pressure (Pa). Absent: `fuselage.delta_p_pa` (the relief setting,
    /// which is higher, so conservative).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operating_delta_p_pa: Option<f64>,
    /// Largest differential allowed during landing (Pa), when landings are made pressurised
    /// (23.365(c), 25.365(c)). Zero says landings are unpressurised.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub landing_delta_p_pa: Option<f64>,
    /// External aerodynamic pressure distribution along the fuselage (23.365(b), 25.365(b)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub external: Vec<ExternalPressure>,
    /// Floors, bulkheads and partitions loaded by a sudden release of pressure (23.365(e), 25.365(e), (g)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub partitions: Vec<Partition>,
}

/// External skin pressure at one station, relative to ambient static pressure (negative is suction), Pa.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ExternalPressure {
    pub x_m: f64,
    /// Most negative (suction) value in the flight conditions.
    pub min_pa: f64,
    /// Most positive value in the flight conditions.
    pub max_pa: f64,
    /// Value in 1 g level flight; absent, `min_pa` is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_g_pa: Option<f64>,
}

/// A floor, bulkhead or partition between pressurised compartments.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Partition {
    pub name: String,
    pub area_m2: f64,
    /// Peak differential across it from your decompression (venting) analysis, Pa. Absent: the whole
    /// cabin differential, with no venting relief (upper bound).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta_p_pa: Option<f64>,
}

/// Emergency-landing data (23.561, 23.562(d), 25.561).
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EmergencyLanding {
    /// Certification to the emergency exit provisions of 23.807(d)(4) is requested: 6.0 g down on occupants.
    #[serde(default)]
    pub exits_23_807_d4: bool,
    /// The multiengine airplane complies with 23.67(a)(1), so 23.562(d) does not apply to it.
    #[serde(default)]
    pub complies_23_67_a1: bool,
    /// Point that touches the ground with the nose wheel strut failed (contract frame, m), for the
    /// turnover analysis of 23.561(d)(1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turnover_contact_m: Option<[f64; 3]>,
    /// Names of `[[propulsion]]` entries mounted on or in the fuselage (engines on the centreline and APUs
    /// are taken as such without being listed).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fuselage_engines: Vec<String>,
    /// Names of engines mounted inside the fuselage aft of the cabin (23.561(e)(1)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub engines_aft_of_cabin: Vec<String>,
    /// Names of mass items subject to wear through frequent removal (25.561(c)(2): local attachments x 1.33).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frequently_removed: Vec<String>,
}

/// Rear lift truss geometry (23.369).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct RearLiftTruss {
    /// Front and rear spar positions as fractions of the local chord.
    pub front_spar_frac: f64,
    pub rear_spar_frac: f64,
    /// Spanwise station of the strut's attachment to the rear spar (m from the centreline).
    pub attach_y_m: f64,
    /// Lower (fuselage) end of the strut, contract frame (m).
    pub strut_lower_m: [f64; 3],
}

/// Inputs to the residual-strength load sets.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DamageTolerance {
    /// The dynamic effects of the failure under static load are already accounted for, so the 1.15 of
    /// 23.571(b) and 23.572(a)(2) is not applied.
    #[serde(default)]
    pub failure_dynamics_considered: bool,
    /// Manoeuvre limits expected on the flight after discrete-source damage (25.571(e)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discrete_source: Option<DiscreteSource>,
}

/// Loads reasonably expected after discrete-source damage, after the pilot's corrective action.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DiscreteSource {
    pub n_pos: f64,
    pub n_neg: f64,
}

/// One system failure condition of 25.302(c).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FailureCondition {
    pub name: String,
    /// Probability of occurrence Pj, per flight hour.
    pub probability_per_fh: f64,
    /// Average time Tj spent in the failure condition, hours (for Qj = Tj Pj).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_in_condition_h: Option<f64>,
    /// The condition results from a single failure.
    #[serde(default)]
    pub single_failure: bool,
    /// Shown to be extremely improbable.
    #[serde(default)]
    pub extremely_improbable: bool,
    /// Limit loads at the time of occurrence (25.302(c)(1)), from your failure simulation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub occurrence_loads: Vec<NamedLoad>,
    /// Limit loads for continuation of the flight (25.302(c)(2)(i)), from your analysis.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub continuation_loads: Vec<NamedLoad>,
    /// Dispatch with this failure as a known condition (25.302(e)): the combined probability Qj of
    /// being dispatched in it and then having the subsequent failure, with any flight or operating
    /// limitation taken into account. It replaces Tj Pj; `probability_per_fh` is then the rate of the
    /// subsequent failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qj_dispatch: Option<f64>,
    /// Factor of safety left between the airplane strength and the subpart C loads while in this
    /// condition, from your analysis; below 1.25 it must be indicated to the flight crew (25.302(d)(2)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength_ratio: Option<f64>,
}

/// Aerodynamic data at a list of Mach numbers, interpolated linearly between them.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Compressibility {
    /// Mach numbers, ascending.
    pub mach: Vec<f64>,
    /// Whole-airplane lift-curve slope per radian at each Mach number.
    pub cl_alpha_per_rad: Vec<f64>,
    /// Largest positive lift coefficient (flaps up) at each Mach number.
    pub cl_max_clean: Vec<f64>,
    /// Largest negative lift coefficient (a positive number). Absent: `aero.cl_max_neg`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cl_max_neg: Vec<f64>,
    /// Wing section pitching-moment coefficient about the aerodynamic centre. Absent: the wing `cm_ac`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cm_ac: Vec<f64>,
    /// Wing aerodynamic centre as a fraction of the chord. Absent: 0.25 at every Mach number.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ac_frac: Vec<f64>,
    /// Tail lift-curve slope at each Mach number divided by its low-speed value. Absent: the tail
    /// gust and sideslip loads are not Mach-corrected.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tail_cl_alpha_ratio: Vec<f64>,
}

/// Bending and torsion stiffness of the wing along the semi-span, about the elastic axis.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WingStiffness {
    /// Span stations as a fraction of the semi-span, ascending, from 0 to 1.
    pub eta: Vec<f64>,
    /// Bending stiffness EI at each station, N m2.
    pub ei_nm2: Vec<f64>,
    /// Torsional stiffness GJ at each station, N m2.
    pub gj_nm2: Vec<f64>,
}

/// A named load value in any unit.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NamedLoad {
    pub name: String,
    pub limit: f64,
    pub unit: String,
}

/// The forward lifting surface of a canard or tandem wing airplane and its mutual interference with
/// the aft wing. Every value is the designer's (wind tunnel, CFD, flight test or analysis).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ForwardSurface {
    /// Name in `[[surfaces]]` of the forward surface: a `canard`, or the forward `wing` of a tandem pair.
    pub surface: String,
    /// Lift-curve slope of the forward surface per radian, on its own area, out of the aft surface's influence.
    pub lift_slope_per_rad: f64,
    /// Lift-curve slope of the aft wing per radian, on its own area, out of the forward surface's influence.
    pub aft_lift_slope_per_rad: f64,
    /// Downwash gradient d(epsilon)/d(alpha) at the aft wing from the forward surface (0 to 1).
    pub downwash_gradient_aft: f64,
    /// Upwash gradient at the forward surface from the aft wing (0 or more). Absent: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upwash_gradient_forward: Option<f64>,
    /// Pitch control for the manoeuvres of 23.423, on either surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_control: Option<SurfacePitchControl>,
    /// Where the data come from. 23.301(b): methods for canard and tandem loads must be validated by
    /// flight test unless shown to be reliable or conservative.
    pub data_source: String,
    /// The load methods have been validated by flight-test measurement (23.301(b)).
    #[serde(default)]
    pub flight_test_validated: bool,
}

/// The pitch control of a canard or tandem airplane (23.423).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SurfacePitchControl {
    /// Name in `[[surfaces]]` of the surface that carries the control (the forward surface or the aft wing).
    pub surface: String,
    /// Lift coefficient per radian of control deflection, on that surface's area.
    pub cl_delta_per_rad: f64,
    /// Deflection at VA that raises the nose, up to the stop or the pilot-effort limit (degrees, positive).
    pub nose_up_deg: f64,
    /// Deflection at VA that lowers the nose (degrees, positive).
    pub nose_down_deg: f64,
}

/// Loads of one flick (snap roll) manoeuvre, from flight test or analysis (23.347(b)).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FlickManoeuvre {
    pub name: String,
    /// Speed at entry (m/s EAS).
    pub v_eas_ms: f64,
    /// Load factor during the manoeuvre.
    pub n: f64,
    /// Airload on the left and right semi-wing (N, up positive).
    pub wing_left_n: f64,
    pub wing_right_n: f64,
    /// Airload on the left and right half of the horizontal tail (N, up positive).
    pub htail_left_n: f64,
    pub htail_right_n: f64,
    /// Flight-test report or analysis the values come from.
    pub source: String,
}

/// Equivalent airspeeds in m/s. Optional speeds are those a basis does not always define.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Speeds {
    pub vs1_eas_ms: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vs0_eas_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub va_eas_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vb_eas_ms: Option<f64>,
    pub vc_eas_ms: f64,
    pub vd_eas_ms: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vf_eas_ms: Option<f64>,
    /// Gust limit speed, the maximum authorized speed for continued operation in turbulent air
    /// (JSSG-2006 3.2.7.9; MIL-A-8861B(AS) 3.5.1a "VG", 66 ft/s). Only the military preset uses
    /// it; when absent that gust is not drawn and the result says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vg_eas_ms: Option<f64>,
    /// Minimum control speed VMC, for the rudder reversals of 25.353.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vmc_eas_ms: Option<f64>,
    /// Maximum speed in level flight with maximum continuous power (VH). Only used for the relief
    /// "VC min need not exceed 0.9 VH" of Figure A3 of Appendix A to Part 23.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vh_eas_ms: Option<f64>,
    /// Design cruise altitude (m).
    pub design_altitude_m: f64,
    /// Mach number of the design cruising speed, MC, at altitudes where compressibility limits it
    /// (23.335(a)(4), 25.335(a)(3)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mc: Option<f64>,
    /// Mach number of the design dive speed, MD (23.335(b)(4), 25.335(b)(2)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub md: Option<f64>,
    /// Speed increase (EAS, m/s) of the upset manoeuvre of 25.335(b)(1) / 23.335(b)(4)(i) from VC, from your
    /// analysis or flight test.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upset_speed_increase_ms: Option<f64>,
    /// Maximum operating altitude (m); 25.365(d) uses 1.67 instead of 1.33 above 45,000 ft. When
    /// absent ALDER uses the design cruise altitude and says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_operating_altitude_m: Option<f64>,
}

/// Rudder and vertical-tail data for the yaw manoeuvres of 14 CFR 23.441, 25.351 and 25.353. Every value is the
/// designer's: ALDER does not estimate the control system.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Rudder {
    /// Rudder deflection at the control stops (degrees, positive magnitude).
    pub max_deflection_deg: f64,
    /// Deflection reached with the limit pilot force at VA: 300 lb for far25 (25.351(a)(2)), 200 lb for far23
    /// (23.441(a)(1), (b)(1)); at most the stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deflection_va_deg: Option<f64>,
    /// Deflection reached with the limit pilot force at VC (and VD): 200 lb for far25, 133 lb for far23
    /// commuter airplanes (23.441(b)(1)); at most the stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deflection_vc_deg: Option<f64>,
    /// Vertical-tail side-force coefficient per radian of rudder deflection (on the vertical-tail area).
    pub cl_delta_per_rad: f64,
    /// Vertical-tail lift-curve slope per radian; when absent the Helmbold estimate is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cl_alpha_per_rad: Option<f64>,
    /// Also give the fin load with the rudder returned to neutral at the overswing sideslip (23.441,
    /// 25.351). No rule asks for it; pilots have done it in flight (NACA Report 885).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub return_at_overswing: bool,
    /// Static equilibrium sideslip angle per unit rudder deflection (rad/rad) with the rudder held,
    /// from the yaw moment balance (from wind-tunnel or CFD data, or the designer's estimate).
    pub sideslip_per_deflection: f64,
    /// Dutch-roll damping ratio for the overswing factor 1 + exp(-pi z / sqrt(1 - z^2)); absent means
    /// an undamped response (factor 2, conservative).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yaw_damping_ratio: Option<f64>,
    /// The rudder surface is powered: 14 CFR 25.353 then applies. Absent: not stated, and 14 CFR 25.353
    /// is not computed. CS 25.353 applies whether or not the rudder is powered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub powered: Option<bool>,
    /// Deflection reached with 200 lb at VA and VMC (25.353); at most the stop. Absent: the stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deflection_200lb_va_deg: Option<f64>,
    /// 23.441(c): largest yaw angle that cannot be exceeded in steady slips, uncoordinated rolls from steep
    /// banks or an engine failure with delayed action, when you have justified one below the 15 degrees of
    /// 23.441(a)(3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_attainable_yaw_deg: Option<f64>,
    /// Fuselage (and nacelle) side-force coefficient per radian of sideslip, on the wing area,
    /// positive. It gives the body side force of the 25.351 conditions; absent: not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuselage_cy_beta_per_rad: Option<f64>,
}

/// Pitch-control and static/dynamic stability derivatives of the whole airplane for the short-period model of
/// the pitch manoeuvres of 14 CFR 23.423(a) and 25.331(c) and MIL-A-8861B(AS) 3.2.2. All values are the designer's (wind tunnel, CFD,
/// flight data or handbook estimate): ALDER does not estimate them, and the result is labelled an estimate.
/// Sign convention: `cm_delta_per_rad` is positive for the deflection that pitches the nose up (positive load factor).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PitchControl {
    /// Elevator or stabilator travel to the stop, degrees (positive magnitude). The nose-up travel; also the
    /// nose-down travel unless `max_deflection_nose_down_deg` is given (the MIL cases use this value both ways).
    pub max_deflection_deg: f64,
    /// Nose-down travel to the stop when it differs, degrees (positive magnitude). Civil cases only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_deflection_nose_down_deg: Option<f64>,
    /// Deflection the limit pilot effort reaches at VA (23.397(b), 25.397(b)), degrees; at most the stop.
    /// Applied to both directions of the civil cases. Absent: the stops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deflection_va_deg: Option<f64>,
    /// As `deflection_va_deg`, at VC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deflection_vc_deg: Option<f64>,
    /// As `deflection_va_deg`, at VD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deflection_vd_deg: Option<f64>,
    /// Fastest rate the pilot can move the surface through the control system, degrees per second
    /// (25.331(a)(1)), used for the sudden movements of 23.423(a) and 25.331(c)(1). Absent: instantaneous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rate_deg_s: Option<f64>,
    /// Pitching-moment coefficient per radian of deflection (about the CG, reference area and mean chord of the wing).
    pub cm_delta_per_rad: f64,
    /// Pitching-moment coefficient per radian of angle of attack about the CG; negative (statically stable).
    pub cm_alpha_per_rad: f64,
    /// Pitch damping `Cm_q` per radian of `q c / (2 V)`; negative.
    pub cm_q_per_rad: f64,
    /// Airplane lift-curve slope per radian. Absent: the Helmbold estimate of the wing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cl_alpha_per_rad: Option<f64>,
    /// Lift coefficient per radian of deflection. Absent: zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cl_delta_per_rad: Option<f64>,
    /// Out-of-trim conditions of 25.255(a) for the pitch manoeuvres (25.331(a)(2), Part 25 only). Absent:
    /// the manoeuvres start in trim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mistrim: Option<Mistrim>,
    /// A system that moves the pitch control, such as a stick pusher (25.331(c)(2)(iv), Part 25 only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system_input: Option<PitchSystemInput>,
}

/// The degree of out-of-trim of 25.255(a), applied in both directions: the greater of the trim movement in
/// three seconds (limited by the trim stops) and the mistrim the autopilot can sustain. Angles are those of
/// the trim surface (usually the stabiliser).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Mistrim {
    /// Trim system rate with no aerodynamic load, degrees per second (25.255(a)(1)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim_rate_deg_s: Option<f64>,
    /// For an airplane without power-operated trim: the equivalent degree of trim, degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equivalent_trim_deg: Option<f64>,
    /// Largest mistrim the autopilot can sustain in level flight at high speed cruise, degrees
    /// (25.255(a)(2)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autopilot_mistrim_deg: Option<f64>,
    /// Trim travel left in the nose-up direction from the trimmed position, degrees. Absent: not limiting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub travel_nose_up_deg: Option<f64>,
    /// As `travel_nose_up_deg`, nose-down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub travel_nose_down_deg: Option<f64>,
    /// Pitch control deflection with the same pitching moment as one degree of trim, degrees per degree.
    pub control_per_trim_deg: f64,
}

/// A system input added to the pilot's pitch control: it moves the control nose-down from the instant the
/// airplane reaches the activation condition. Give exactly one of `activation_n` and `activation_cl`.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PitchSystemInput {
    /// What the system is, for the output (for example "stick pusher").
    pub name: String,
    /// Load factor at which it acts; 1 or less: it acts from the start of the manoeuvre, at 1 g.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_n: Option<f64>,
    /// Lift coefficient (as of an angle-of-attack sensor) at which it acts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_cl: Option<f64>,
    /// Nose-down control deflection it adds, degrees (positive magnitude).
    pub deflection_deg: f64,
    /// Rate at which it moves the control, degrees per second. Absent: instantaneous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_deg_s: Option<f64>,
    /// Time it holds the full deflection before moving back at the same rate, s. Absent: held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_s: Option<f64>,
}

/// Thrust decay and drag build-up after a failure of this engine (23.367, 25.367(a)(3): from
/// test or other data of the engine-propeller combination).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EngineFailure {
    /// Time over which the thrust decays to zero and the drag builds up after a fuel flow
    /// interruption, s.
    pub thrust_decay_s: f64,
    /// Drag of the failed engine and propeller, N, with a single malfunction of the propeller drag
    /// limiting system for a turbopropeller (the limit condition).
    pub windmill_drag_n: f64,
    /// Time of the thrust loss after a disconnection of the compressor from the turbine or a loss
    /// of turbine blades, s. Absent: instantaneous.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disconnect_decay_s: Option<f64>,
    /// Drag after that disconnection or blade loss, N (the ultimate condition). Absent: the
    /// ultimate condition is not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disconnect_drag_n: Option<f64>,
}

/// What a movable surface does. It selects the ground-gust hinge-moment factor of 14 CFR 23.415 and
/// 25.415 and the average surface loading of Appendix A of Part 23.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ControlKind {
    Aileron,
    Elevator,
    Rudder,
    Flap,
    Tab,
}

/// One movable control surface (or a set of identical pieces, such as a left and a right aileron).
/// Areas and chords are those aft of the hinge line, which is what 23.415 and 25.415 use.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ControlSurface {
    pub name: String,
    pub kind: ControlKind,
    /// Name of the fixed surface in `[[surfaces]]` the control is hinged to.
    pub parent: String,
    /// Area of ONE piece aft of its hinge line (m2).
    pub area_m2: f64,
    /// Mean chord of one piece aft of its hinge line (m).
    pub mean_chord_m: f64,
    /// Identical pieces sharing these values, for example 2 for a left and a right aileron. Default 1.
    #[serde(default = "one_piece", skip_serializing_if = "is_one_piece")]
    pub count: u32,
    /// Mass of ONE piece (kg), for the inertia loads parallel to the hinge line (23.393, 25.393).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass_kg: Option<f64>,
    /// Normal-force coefficient, based on the area of the piece, for the flap and tab loadings of
    /// Appendix A of Part 23 (Figure A6). Absent means the value the figure is drawn for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cn: Option<f64>,
    /// Hinge-moment and normal-force derivatives for the flight-condition loads of 23.391 and 25.391.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hinge: Option<HingeData>,
    /// Flight conditions for which you give the surface's local angle of attack and deflection.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<SurfaceCondition>,
    /// Tab data (kind = "tab") for the tab loads of 23.409 and 25.409.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<TabData>,
}

/// Hinge-moment and normal-force data of one piece. Coefficients are referred to the area and mean
/// chord of the piece AFT of the hinge line: `H = (Ch0 + Ch_a a + Ch_d d) q S c`,
/// `N = (Cn0 + Cn_a a + Cn_d d) q S`. Angles in radians. `d` and `H` are positive trailing edge down
/// (to one side for a rudder); `a` is positive when it loads the surface in the same direction as `d`.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HingeData {
    #[serde(default)]
    pub ch0: f64,
    pub ch_alpha_per_rad: f64,
    pub ch_delta_per_rad: f64,
    #[serde(default)]
    pub cn0: f64,
    /// With `cn_delta_per_rad`, gives the surface normal force; without both only the hinge moment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cn_alpha_per_rad: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cn_delta_per_rad: Option<f64>,
    /// Effect of the trim tab on this surface (23.407, 25.407).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim_tab: Option<TrimTabEffect>,
}

/// Effect of a trim tab on the surface that carries it, per radian of tab deflection, on the same
/// reference area and chord as the surface.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TrimTabEffect {
    pub ch_delta_per_rad: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cn_delta_per_rad: Option<f64>,
    /// Largest "out of trim" tab deflection for the condition (degrees, positive magnitude).
    pub max_deflection_deg: f64,
}

/// One flight condition of a control surface (from your trim and manoeuvre analysis).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SurfaceCondition {
    /// Surfaces of the same control that act together use the same name; their hinge moments add.
    pub name: String,
    pub v_eas_ms: f64,
    /// Local angle of attack of the fixed surface (degrees).
    pub alpha_deg: f64,
    /// Control deflection (degrees).
    pub delta_deg: f64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TabFunction {
    Trim,
    Balance,
    Servo,
}

/// Data of a tab (a `[[control_surfaces]]` entry of kind "tab"); area and chord are the tab's own.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TabData {
    pub function: TabFunction,
    /// Tab normal-force coefficient per radian of tab deflection (on the tab area).
    pub cn_delta_per_rad: f64,
    #[serde(default)]
    pub cn0: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ch_delta_per_rad: Option<f64>,
    /// Trim tab: largest deflection (degrees, magnitude).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_deflection_deg: Option<f64>,
    /// Trim tab: speed at which that deflection is reached; absent means VD.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_eas_ms: Option<f64>,
    /// Balance or servo tab: name of the primary surface that drives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<String>,
    /// Balance or servo tab: tab degrees per degree of primary deflection (signed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deflection_ratio: Option<f64>,
    /// Balance or servo tab: trim setting added to the geared deflection, for example the trim tab
    /// opposing a servo tab (25.409(c)) (degrees, magnitude).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim_offset_deg: Option<f64>,
}

/// Which pilot control works a primary control system; it selects the force of 23.397(b) / 25.397(c).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PilotControl {
    Stick,
    Wheel,
    Pedals,
}

/// One primary control system.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ControlSystem {
    pub name: String,
    /// `aileron`, `elevator` or `rudder`: the system drives every surface of that kind.
    pub kind: ControlKind,
    pub pilot_control: PilotControl,
    /// Total surface hinge moment (N m) held by one newton of pilot force at the grip or pedal (for a
    /// wheel, per newton of the couple force, so it includes the wheel diameter). Absent for a system
    /// whose surfaces the pilot does not hold by force (fully powered, irreversible).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gearing_m: Option<f64>,
    /// Surface hinge moment with boost divided by that without (at least 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boost_ratio: Option<f64>,
    /// Largest total hinge moment the automatic pilot alone can produce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autopilot_hinge_moment_nm: Option<f64>,
    /// Largest total hinge moment the power actuators can produce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_hinge_moment_nm: Option<f64>,
    /// Two sets of pilot controls (23.399, 25.399).
    #[serde(default)]
    pub dual: bool,
    /// Part 25 only: hinge-moment data are reliable, so the pilot-effort limit on the surface load may
    /// use two-thirds of the maximum aileron and elevator forces (25.397(b)).
    #[serde(default)]
    pub reliable_hinge_data: bool,
    /// Part 23 only: factor on computed hinge moments, 1.0 to 1.25 (23.395(b), lower than 1.25 only
    /// with accurate flight-test data). Absent: 1.25.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hinge_moment_factor: Option<f64>,
    /// Moment arm of the surface horn (m), for the horn force.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horn_arm_m: Option<f64>,
    /// A gust lock is fitted (25.415(f), (g)).
    #[serde(default)]
    pub gust_lock: bool,
    /// Part 25 only: dynamic factor of 25.415(e) from a rational analysis (1.2 to 1.6). Absent: 1.6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gust_dynamic_factor: Option<f64>,
    /// Part 25 only: factor (at least 1) on the ground-gust load for impact with the stops (25.415(f)),
    /// from your analysis of the system flexibility.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_impact_factor: Option<f64>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SecondaryDevice {
    /// Crank, wheel or lever.
    Lever,
    Twist,
    PushPull,
}

/// A secondary control (23.405, 25.405).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SecondaryControl {
    pub name: String,
    pub device: SecondaryDevice,
    /// Crank, wheel or lever radius (m), for the 25.405 formula.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_m: Option<f64>,
    /// The force a pilot is likely to apply (N). Needed for Part 23 and for a Part 25 push-pull.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub force_n: Option<f64>,
    /// The torque a pilot is likely to apply to a twist control (N m).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub torque_nm: Option<f64>,
}

/// Flap positions, flap geometry and speed-control devices.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HighLift {
    /// One entry per flap position used in flight, in order of increasing deflection. With an automatic
    /// flap load limiter, give each position with the highest speed the mechanism allows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flap_settings: Vec<FlapSetting>,
    /// Geometry of the flap, and of its mechanism, on one side (needed for the flap loads).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flap: Option<FlapGeometry>,
    /// Speed-control devices for en route use (spoilers, speed brakes, drag flaps), one entry per setting
    /// (23.373, 25.373). With an automatic or load-limiting device, give each position with the highest
    /// speed the mechanism allows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub speed_devices: Vec<SpeedDevice>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FlapPhase {
    Takeoff,
    Approach,
    Landing,
    EnRoute,
}

/// One flap position. Coefficients are for the whole airplane (or wing-body), flaps in this position.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FlapSetting {
    pub name: String,
    pub phase: FlapPhase,
    /// Design flap speed VF for this position, EAS (m/s).
    pub v_design_eas_ms: f64,
    /// Operating speed recommended for the position, EAS (m/s), for the margin of 25.335(e)(1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_operating_eas_ms: Option<f64>,
    /// The design speed is the highest the automatic flap positioning or load-limiting device allows in
    /// this position (23.345(b)(3), 25.335(e)(2)).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automatic: bool,
    /// Maximum lift coefficient with the flaps in this position.
    pub cl_max: f64,
    /// Lift coefficient increment of the flaps at the same incidence, on the wing area (>= 0).
    pub delta_cl: f64,
    /// Wing-body pitching-moment coefficient about the wing aerodynamic centre in this position (negative
    /// = nose down).
    pub cm_ac: f64,
    /// Lift-curve slope in this position, per radian; absent: `aero.cl_alpha_per_rad`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cl_alpha_per_rad: Option<f64>,
    /// Largest flap normal-force coefficient (on flap area) of this position in the flight conditions;
    /// for the landing position `aero.cn_flap` is used when this is absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cn_flap: Option<f64>,
    /// Centre of pressure of the flap normal force, as a fraction of the flap chord aft of the flap
    /// leading edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cp_chord_frac: Option<f64>,
}

/// The flap on one side of the airplane, and the statics of its mechanism.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FlapGeometry {
    /// Inboard end of the flap as a fraction of the wing semi-span.
    pub eta_start: f64,
    /// Outboard end of the flap as a fraction of the wing semi-span.
    pub eta_end: f64,
    /// Flap area of one side (m2).
    pub area_m2: f64,
    /// Mean flap chord (m).
    pub chord_m: f64,
    /// Hinge (or track pivot) axis as a fraction of the flap chord aft of the flap leading edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hinge_chord_frac: Option<f64>,
    /// Effective moment arm of the actuator or control rod about the hinge axis (m).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actuator_arm_m: Option<f64>,
    /// Span positions of the two flap supports, as fractions of the wing semi-span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_eta: Option<[f64; 2]>,
}

/// One setting of a speed-control device used en route.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SpeedDevice {
    pub name: String,
    /// Design speed for this setting (placard speed; VDD of 25.335(f)), EAS (m/s).
    pub v_design_eas_ms: f64,
    /// Speed recommended for operating the device, EAS (m/s).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_operating_eas_ms: Option<f64>,
    /// The device is used in high speed descents: VDD may not be less than VD (25.335(f)).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub high_speed_descent: bool,
    /// Lift coefficient change at the same incidence, on the wing area (negative for a spoiler).
    pub delta_cl: f64,
    /// Wing-body pitching-moment coefficient about the wing aerodynamic centre with the device extended.
    pub cm_ac: f64,
    /// Whole-airplane lift-curve slope with the device extended, per radian, for the dynamic gust and
    /// continuous turbulence analyses (25.373(a)); absent: `aero.cl_alpha_per_rad`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cl_alpha_per_rad: Option<f64>,
    /// Downwash gradient `d(epsilon)/d(alpha)` at the horizontal tail with the device extended, for the
    /// pitch and tail model of those analyses; absent: `longitudinal.downwash_gradient` or its default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downwash_gradient: Option<f64>,
    /// Inboard end of the device as a fraction of the wing semi-span.
    pub eta_start: f64,
    /// Outboard end of the device as a fraction of the wing semi-span.
    pub eta_end: f64,
    /// Directional data with the device extended, for the yawing manoeuvres and lateral gusts of 23.373(a)
    /// and 25.373(a). Each value absent: the clean value of `[rudder]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directional: Option<DeviceDirectional>,
}

/// Fin and rudder values that change with a speed-control device extended.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DeviceDirectional {
    /// As `rudder.cl_delta_per_rad`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rudder_cl_delta_per_rad: Option<f64>,
    /// As `rudder.cl_alpha_per_rad` (the yawing manoeuvres and the dynamic lateral gust and turbulence;
    /// the rigid lateral gust formula keeps its own fin slope).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fin_cl_alpha_per_rad: Option<f64>,
    /// As `rudder.sideslip_per_deflection`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sideslip_per_deflection: Option<f64>,
    /// As `rudder.yaw_damping_ratio`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yaw_damping_ratio: Option<f64>,
}

/// Load factors lower than the regulation minima, 23.337(c) / 25.337(d).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LowerLoadFactors {
    /// Positive limit manoeuvring load factor.
    pub n_pos: f64,
    /// Negative limit manoeuvring load factor (a negative number); absent: the regulation value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n_neg: Option<f64>,
    /// The design feature that makes it impossible to exceed these values in flight.
    pub justification: String,
}

/// Structural reserve fuel: the minimum fuel of the flight load conditions (23.343(c), 25.343(a), (b)).
/// The reserve itself is the mass of the named fuel items, which must not be `variable`.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ReserveFuel {
    /// Names of the `[[mass.items]]` that hold the reserve fuel.
    pub items: Vec<String>,
    /// Flying time at maximum continuous power that the reserve stands for (minutes), at most 45.
    pub minutes: f64,
}

/// A load of a special aerodynamic device taken from test data (23.459, 25.459).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SpecialDeviceLoad {
    pub name: String,
    pub condition: String,
    pub force_n: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hinge_moment_nm: Option<f64>,
    /// Test report or other source of the numbers.
    pub source: String,
}

fn one_piece() -> u32 {
    1
}

fn is_one_piece(n: &u32) -> bool {
    *n == 1
}

/// Aileron and roll data for the rolling manoeuvres of 14 CFR 25.349(a). Every value is the
/// designer's: ALDER does not estimate aileron effectiveness or roll damping.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Aileron {
    /// Inboard end of the aileron as a fraction of the wing semi-span.
    pub eta_start: f64,
    /// Outboard end of the aileron as a fraction of the wing semi-span.
    pub eta_end: f64,
    /// Aileron deflection at the control stops (degrees, positive magnitude, each aileron).
    pub max_deflection_deg: f64,
    /// Deflection reachable at VA with the pilot force limit (degrees); at most the stop. When absent
    /// the stop is used ("except as the deflections may be limited by pilot effort", 25.349(a)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_deflection_va_deg: Option<f64>,
    /// Rolling-moment coefficient per radian of aileron deflection (both ailerons together, on wing
    /// area times span), positive magnitude, including the wing's torsional flexibility (25.349(a)).
    pub cl_delta_per_rad: f64,
    /// Roll-damping derivative: rolling-moment coefficient per unit `p b / 2V` (negative).
    pub cl_p: f64,
    /// Section pitching-moment coefficient about the quarter chord per radian of aileron deflection,
    /// on the local wing chord, over the aileron span; negative for the down-going aileron (nose
    /// down). Used for the wing torsion of the 25.349(a) conditions; absent: torsion not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_cm_delta_per_rad: Option<f64>,
}

/// Method of the wing's spanwise lift distribution.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SpanLoading {
    /// Schrenk's approximation (NACA TM 948): no sweep, no twist.
    Schrenk,
    /// Weissinger's L-method (NACA Report 921): sweep, aspect ratio, taper, linear twist and, with
    /// `[compressibility]`, the Prandtl-Glauert effect of Mach number on the load shape.
    Weissinger,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Aero {
    pub cl_max_clean: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cl_max_neg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cl_max_takeoff: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cl_max_landing: Option<f64>,
    /// Flap normal-force coefficient (based on flap area) with the flaps fully extended, for the local
    /// flap load of 23.345(d).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cn_flap: Option<f64>,
    /// Whole-aircraft lift-curve slope per radian.
    pub cl_alpha_per_rad: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cm0: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cm_alpha_per_rad: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cd0: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub k1: Option<f64>,
    /// Sectional distributions per surface (from StokesFOAM, AVL or VSPAERO).
    #[serde(default)]
    pub sectional: Vec<SectionalDistribution>,
    /// How the wing lift is spread along the span when `sectional` holds nothing for the wing:
    /// `schrenk` (default) or `weissinger` (lifting-surface theory with sweep and
    /// `surfaces.tip_twist_deg`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span_loading: Option<SpanLoading>,
    /// Wing-body pitching-moment coefficient about the wing aerodynamic centre with the flaps fully extended
    /// (negative = nose down), for the flaps-extended balancing and gust tail loads (23.421(b), 23.425(a)(2)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cm_ac_flaps: Option<f64>,
    /// Zero-lift pitching-moment coefficient of the fuselage, with the nacelles and other bodies and their
    /// interference with the wing: the wing-body (tail off) value less the wing-alone value, about the wing
    /// aerodynamic centre, on the wing reference area and mean aerodynamic chord, nose up positive. Give it
    /// with `body_dcm_dcl`. Absent: the pitch balance has no fuselage moment. Do not give it if
    /// `surfaces.cm_ac` of the wing is already a wing-body value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_cm0: Option<f64>,
    /// Change of the fuselage pitching moment with the wing-body lift coefficient, `dCm/dCL` on the same
    /// references: positive = nose up with more lift (destabilising, the usual sign). It is the distance, in
    /// mean aerodynamic chords, by which the fuselage moves the aerodynamic centre forward of the wing's.
    /// Give it with `body_cm0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_dcm_dcl: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SectionalDistribution {
    pub surface: String,
    /// Source tool and case id, so the result traces back to a run.
    pub source: String,
    /// Reference CL the sectional values were computed at.
    pub at_cl: f64,
    /// Span stations as fraction of semi-span, 0 at root, 1 at tip; strictly increasing.
    pub eta: Vec<f64>,
    /// Section lift coefficient times local chord over reference chord (cl c / c_ref).
    pub cl_c_over_cref: Vec<f64>,
    #[serde(default)]
    pub cm_c4: Vec<f64>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MassGroup {
    Structure,
    Propulsion,
    Systems,
    Equipment,
    Fuel,
    Payload,
    Crew,
    Passengers,
    Baggage,
    Other,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MassItem {
    pub name: String,
    pub group: MassGroup,
    pub mass_kg: f64,
    pub position_m: [f64; 3],
    /// Own inertia about its centre (kg m2): [Ixx, Iyy, Izz, Ixz]. Absent means a point mass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inertia_kgm2: Option<[f64; 4]>,
    /// Variable items (fuel, payload) take part in loading conditions.
    #[serde(default)]
    pub variable: bool,
    /// The item is spread along a lifting surface (wing structure, wing fuel) instead of acting at
    /// a point. `position_m` stays its overall centre of gravity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spanwise: Option<Spanwise>,
    /// The item is spread along the fuselage (structure, systems, a cargo floor) instead of acting at a
    /// point. `position_m` stays its centre of gravity and `y` must be 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lengthwise: Option<Lengthwise>,
    /// Order in which variable fuel items burn (lowest first; equal numbers burn together in
    /// proportion). Fuel without it burns last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burn_order: Option<u32>,
}

/// A mass spread along the fuselage between two stations, with a density that varies linearly so that
/// its centre of gravity is the item's `position_m` x. The x must lie in the middle third of the range.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Lengthwise {
    pub x_start_m: f64,
    pub x_end_m: f64,
}

/// A declared loading case (fuel, payload, stores). Items that are not `variable` are always present;
/// a variable item is present only if listed.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Loading {
    pub name: String,
    #[serde(default)]
    pub fill: Vec<Fill>,
}

/// How much of one variable mass item a loading carries: `fraction` of the item's mass, or `mass_kg`.
/// Neither means the whole item.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Fill {
    /// Name of the entry in `[[mass.items]]`.
    pub item: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fraction: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mass_kg: Option<f64>,
}

/// One point of a forward or aft centre-of-gravity limit. Give exactly one of `x_m` (contract axes)
/// and `pct_mac` (percent of the wing mean aerodynamic chord aft of its leading edge).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CgLimit {
    pub mass_kg: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pct_mac: Option<f64>,
}

/// Weight and centre-of-gravity envelope (14 CFR 23.23, 23.25, 25.23 to 25.27). The limits vary linearly
/// with mass between the points and are constant beyond the first and last one.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    /// Minimum flying mass (kg).
    pub min_mass_kg: f64,
    /// Maximum mass of the envelope (kg). Absent: `aircraft.mtow_kg`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_mass_kg: Option<f64>,
    /// Forward limit points, by increasing mass.
    pub forward: Vec<CgLimit>,
    /// Aft limit points, by increasing mass.
    pub aft: Vec<CgLimit>,
    /// Whether ALDER adds loading conditions at the forward and aft limits to the load cases. Default true.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub cases: bool,
    /// Lowest and highest CG height (contract z, m) to be certified, 25.471(b).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_m: Option<[f64; 2]>,
    /// Leftmost and rightmost lateral CG position (contract y, m) to be certified, 25.471(b).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lateral_m: Option<[f64; 2]>,
    /// The lateral displacement comes only from random passenger, cargo or fuel disposition and loading
    /// instructions keep it within `lateral_m` (25.471(b)(1)-(2)): it may then be neglected where it raises
    /// no main gear load above 103 %.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lateral_random_loading: Option<bool>,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn yes() -> bool {
    true
}

fn is_yes(b: &bool) -> bool {
    *b
}

/// A mass spread along one surface in proportion to local chord, over a span fraction range.
/// `mass_kg` is the total for both sides; each semi-span carries half.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Spanwise {
    pub surface: String,
    /// Span fractions, 0 at the root and 1 at the tip; `eta_start < eta_end`.
    pub eta_start: f64,
    pub eta_end: f64,
    /// Wing items only: the item's own radius of gyration in pitch, about its centre of gravity at each
    /// section, as a fraction of the local chord. Used by the wing root torque of the dynamic gust analyses
    /// with mode twist (`flexible[].modes[].twist_rad_per_m`); the torque is not computed while a wing item
    /// lacks it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_radius_of_gyration_frac: Option<f64>,
}

/// A named loading condition: a total, a CG and inertias (or the items that make it).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LoadingCondition {
    pub name: String,
    pub mass_kg: f64,
    pub cg_m: [f64; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inertia_kgm2: Option<[f64; 4]>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Mass {
    pub items: Vec<MassItem>,
    #[serde(default)]
    pub conditions: Vec<LoadingCondition>,
    /// Declared loading cases; each becomes a loading condition of the load cases.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loadings: Vec<Loading>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope: Option<Envelope>,
    /// Whether the combinations built by switching variable groups off stay in the load cases when
    /// loadings or envelope limit cases exist. Default true.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub derived_conditions: bool,
    /// Intermediate fuel states added to the derived conditions, evenly spaced between empty and full
    /// variable fuel: 1 adds half fuel, 3 adds 25, 50 and 75 % (23.343(a), 25.343(a): each fuel load
    /// from zero to maximum). Default 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fuel_steps: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PropulsorKind {
    Piston,
    Turboprop,
    Turbofan,
    Turbojet,
    Electric,
    Rotor,
    /// Auxiliary power unit: 25.361(b) torque, 25.363 side load and 25.371 gyroscopic loads.
    Apu,
}

/// One natural mode of a nacelle on its flexible mount, with the wing fitting held fixed (from a pylon
/// finite element model or a rig test).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MountMode {
    /// Label, for example "pylon side bending".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Natural frequency (Hz) with the wing fitting held fixed.
    pub frequency_hz: f64,
    /// Fraction of critical damping, above 0 and below 1.
    pub damping_ratio: f64,
    /// Motion of the nacelle centre of gravity relative to the wing in this mode:
    /// `[dx, dy, dz, rx, ry, rz]`, translations in m and rotations in rad about the body axes
    /// (x aft, y right, z up), for the engine where it is (`position_m`). Only the ratios matter.
    pub shape: [f64; 6],
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Propulsor {
    /// Engine-failure data for the unsymmetrical loads of 23.367 and 25.367.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_failure: Option<EngineFailure>,
    pub name: String,
    pub kind: PropulsorKind,
    pub position_m: [f64; 3],
    pub mass_kg: f64,
    /// Moments of inertia `[Ixx, Iyy, Izz]` (kg m2) of the engine, propeller and nacelle (`mass_kg`)
    /// about their own centre of gravity (`position_m`), body axes; the moments of the 25.341(c)
    /// nacelle loads need them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inertia_kgm2: Option<[f64; 3]>,
    /// Natural modes of the nacelle on its pylon or mount with the wing fitting held fixed, for
    /// `alder gust --nacelle`; empty: nacelle and pylon are rigid. The `[[flexible]]` modes and the
    /// airplane masses and inertias must then be those with the nacelle rigidly attached.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mount_modes: Vec<MountMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_w: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thrust_n: Option<f64>,
    /// Maximum continuous thrust of this engine (N). Giving it on any engine turns on the force and
    /// moment balance of 25.321(d): every wing flight case is run with no thrust and with maximum
    /// continuous thrust, with the thrust line through `position_m`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_continuous_thrust_n: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prop_diameter_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpm: Option<f64>,
    /// Flap area washed by this propeller's slipstream (m2); with `aero.cn_flap` it gives the local
    /// flap load of 23.345(d).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flap_area_in_slipstream_m2: Option<f64>,
    /// Polar moment of inertia (kg m2) of the propeller, with any other part that turns at propeller
    /// speed (refer geared parts to propeller speed); the gyroscopic loads of 23.371 need it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prop_polar_inertia_kgm2: Option<f64>,
    /// Number of propeller blades. AMC 23.371 (CS-23) doubles the gyroscopic couple of a
    /// two-bladed propeller; absent is taken as two under CS-23.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub propeller_blades: Option<u32>,
    /// Maximum continuous propeller speed (rpm), the speed 23.371(a) prescribes for the gyroscopic loads.
    /// `rpm` stays the speed at the power rating used for the torque cases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_continuous_rpm: Option<f64>,
    /// Sense of propeller rotation seen from behind (the pilot's view); it fixes the sign of the
    /// gyroscopic moments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation_sense: Option<RotationSense>,
    /// Maximum accelerating torque of the engine (N m about its rotor axis, the engine
    /// manufacturer's value). 25.361(a)(2)(ii) takes it as the limit torque of a turbine engine other
    /// than a turboprop; 25.361(a)(3)(ii) uses it for the maximum acceleration of the engine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_accelerating_torque_nm: Option<f64>,
    /// Limit torque (N m) from a sudden maximum engine deceleration due to malfunction or abnormal
    /// condition, for example compressor or turbine seizure (25.361(a)(3)(i)); the engine manufacturer's value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sudden_stop_torque_nm: Option<f64>,
    /// Ultimate torque (N m) of the most critical transient dynamic load from a blade, shaft, bearing or
    /// bearing-support failure or a bird strike, as determined by dynamic analysis (25.362(a)). It is
    /// combined with 1 g flight loads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_failure_torque_nm: Option<f64>,
    /// Polar moment of inertia (kg m2) of the engine's rotating assemblies (fan, compressor, turbine),
    /// each referred to `max_rotor_rpm`; with it the gyroscopic loads of 25.371 are computed. For a
    /// propeller engine the propeller goes in `prop_polar_inertia_kgm2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotor_polar_inertia_kgm2: Option<f64>,
    /// Maximum rotating speed (rpm) of the rotor in `rotor_polar_inertia_kgm2`, the speed 25.371
    /// prescribes (maximum rotating speed appropriate to the condition).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rotor_rpm: Option<f64>,
    /// Factor on the mean torque (`power_w` and `rpm`) that gives the limit torque of 23.361(a) for an
    /// engine whose factor 23.361(c) does not print (electric motors). The designer's value; ALDER has no default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit_torque_factor: Option<f64>,
    /// Largest in-plane (normal) force of the propeller, N, with the engine at maximum continuous rpm, for the
    /// aerodynamic loads of 23.371(a) (from the propeller manufacturer or a propeller analysis).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prop_normal_force_n: Option<f64>,
    /// Most critical transient dynamic loads of 25.362(a) from the dynamic analysis of blade, shaft, bearing
    /// or support failure and bird strike, all six components at the engine CG.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failure_loads: Vec<TransientLoad>,
}

/// One ultimate transient load set of 14 CFR 25.362(a) at the engine CG, without the 1 g flight load.
/// Body axes x aft, y right, z up.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TransientLoad {
    pub name: String,
    /// Force on the mount [x, y, z], N.
    pub force_n: [f64; 3],
    /// Moment on the mount [x, y, z] about the engine CG, N m.
    pub moment_nm: [f64; 3],
}

/// Direction a propeller turns as seen from behind the airplane looking forward (the pilot's view).
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RotationSense {
    Clockwise,
    Counterclockwise,
}

impl PropulsorKind {
    /// True for kinds that drive a propeller (the gyroscopic loads of 23.371 apply to them).
    pub fn drives_propeller(self) -> bool {
        matches!(self, Self::Piston | Self::Turboprop | Self::Electric)
    }

    /// True for gas-turbine engines (the Part 25 turbine torque and failure cases apply to them).
    pub fn is_turbine(self) -> bool {
        matches!(
            self,
            Self::Turboprop | Self::Turbofan | Self::Turbojet | Self::Apu
        )
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GearType {
    Tricycle,
    Taildragger,
    Bicycle,
    Skid,
    Retractable,
    None,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GearLeg {
    pub name: String,
    pub position_m: [f64; 3],
    pub stroke_m: f64,
    /// Unsprung mass of this leg (wheels, brakes, axle, lower leg), kg; 25.487 rebound loads need it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsprung_mass_kg: Option<f64>,
    /// Number of wheels on this leg (default 1). Units with two or more wheels get the deflated-tire
    /// conditions of 25.511(d) and (f); two deflated tires need four or more wheels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheels: Option<u32>,
    /// Height of the wheel axle above the ground contact point `position_m` in the static attitude (m).
    /// 14 CFR 25.479(d)(3) and 25.481(a)(3) take the vertical and drag loads of the landing cases as
    /// acting at the axle; without it they act at the ground contact point and the result says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axle_height_m: Option<f64>,
    /// Limit brake torque of the braked wheels of this leg together (N m). With `axle_height_m` (the
    /// rolling radius) it caps the braking drag of 23.493(c).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_brake_torque_nm: Option<f64>,
    /// Tail wheel on a swivel: distance the wheel trails behind the swivel axis (m), for the 90 degree
    /// position of 23.497(b)(1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub swivel_trail_m: Option<f64>,
    /// Tail wheel with a lock, steering device or shimmy damper: the trailing position of 23.497(b)(2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail_wheel_lock: Option<bool>,
    /// Full steering torque of a power-steered nose wheel (N m), 23.499(d).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steering_torque_nm: Option<f64>,
    /// Largest torque a torque limiter in the steering allows (N m), 23.499(d).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steering_torque_limit_nm: Option<f64>,
    /// Nose wheel linked mechanically to the rudder pedals: steering torque per unit pedal force
    /// (N m per N, that is a length in m), 23.499(e).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pedal_steering_ratio_m: Option<f64>,
    /// Structure that carries this leg's loads in the airframe distribution of the ground cases.
    /// Default: the wing when the leg is outboard of half the fuselage width, else the fuselage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attach: Option<GearAttach>,
    /// Nominal maximum static brake torque of the braked wheels of this leg together (N m). With
    /// `axle_height_m` it limits the 25.507(a) reversed-braking load to the load developed by 1.2 times it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub static_brake_torque_nm: Option<f64>,
    /// Shock absorber plus tyre deflection in the static attitude of `position_m` (m), for 25.479(d)(2)(ii).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub static_deflection_m: Option<f64>,
    /// Shock absorber plus tyre deflection at the maximum ground reaction of 25.473(a)(2) (m), for
    /// 25.479(d)(2)(ii): the lateral drift case is taken at 75 % of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_reaction_deflection_m: Option<f64>,
    /// Wheel, tire and strut data for the gear dynamic loads (spin-up and spring-back, rough-ground
    /// roll, wheel-to-wheel distribution).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamics: Option<LegDynamics>,
    /// Only for a unit with more than one shock strut, 25.511(c)(2): the fraction of the unit load still
    /// carried by each deflated tire, from your rational distribution that accounts for the difference in
    /// strut extensions. Below 1 over the number of wheels. Absent: the reactions go to the inflated tires.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multi_strut_deflated_share: Option<f64>,
}

/// Designer data of one leg for the gear dynamic loads. Each group of values is independent: a load
/// whose values are missing is reported as not computed.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LegDynamics {
    /// Polar mass moment of inertia of the rolling assembly of one wheel (wheel, tire, rotating brake
    /// parts), kg m2. `Iw` of 14 CFR 23 Appendix D.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel_inertia_kgm2: Option<f64>,
    /// Effective rolling radius of the tire under impact (m), `re` of Appendix D. Absent:
    /// `axle_height_m`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rolling_radius_m: Option<f64>,
    /// Peripheral speed of the tire at touchdown (m/s), only if there is a positive means of
    /// pre-rotation (`Vc` of Appendix D). Absent: 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prerotation_speed_ms: Option<f64>,
    /// Time from ground contact to the maximum vertical load on the wheel (s), `ts` of Appendix D.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_to_peak_load_s: Option<f64>,
    /// Fore-and-aft natural frequency of the gear (Hz). Only used by ALDER's extra spring-back case,
    /// with the vertical load half a period after spin-up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fore_aft_frequency_hz: Option<f64>,
    /// Vertical stiffness of all the tires of the leg together (N/m), for the rough-ground roll of
    /// 25.491.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tire_stiffness_npm: Option<f64>,
    /// Vertical stiffness of the shock strut at its static position (N/m), for 25.491.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strut_stiffness_npm: Option<f64>,
    /// Damping of the shock strut (N s/m), for 25.491. Absent: undamped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strut_damping_nspm: Option<f64>,
    /// Most unfavourable combination of tire diameter differences from manufacturing tolerance, tire
    /// growth and tire wear (m), 25.511(b)(2). 0 is allowed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tire_diameter_differential_m: Option<f64>,
    /// Lateral distance between the two wheels of an axle (m), for the runway crown of 25.511(b)(4);
    /// 0 for wheels in tandem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wheel_spacing_m: Option<f64>,
    /// Truck-type units (four or more wheels): the largest fraction of the unit load on one axle pair
    /// (fore or aft) during the landing impact, from your analysis or test of the truck seesaw motion,
    /// 25.511(b)(1). Above 0, at most 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truck_pair_fraction: Option<f64>,
    /// Angle between the axle and the ground due to the airplane attitude (degrees), 25.511(b)(5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attitude_axle_tilt_deg: Option<f64>,
    /// Angle of the axle due to structural deflection of gear and attachment under load (degrees),
    /// 25.511(b)(6), from your analysis or test. Added adversely to the attitude tilt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structural_axle_tilt_deg: Option<f64>,
    /// Shock strut static load-stroke curve of the whole leg for the dynamic landing of 25.473(c): points
    /// [compression from fully extended m, force N], compression increasing from 0. The force at 0 is the
    /// preload.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub strut_curve_m_n: Vec<[f64; 2]>,
    /// Load-deflection curve of all the tires of the leg: points [deflection m, force N] from [0, 0].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tire_curve_m_n: Vec<[f64; 2]>,
    /// Velocity-squared (orifice) damping of the strut (N s2/m2), added to `strut_damping_nspm` in the
    /// dynamic landing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strut_damping_quadratic_ns2pm2: Option<f64>,
    /// Tire hysteresis in the dynamic landing (NACA Report 1154, figure 3): load-deflection curve of all
    /// the tires of the leg on rebound, points [deflection m, force N] from zero deflection, never above
    /// `tire_curve_m_n`. Needs `tire_unload_exponent`. Absent: the tire unloads along `tire_curve_m_n`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tire_unload_curve_m_n: Vec<[f64; 2]>,
    /// Exponent r of the first part of the rebound, F = F_turn (z / z_turn)^r from the largest deflection
    /// z_turn until it meets `tire_unload_curve_m_n` (NACA Report 1154 prints 9.70 for its tire). 1 to 30.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tire_unload_exponent: Option<f64>,
    /// Angle between the shock strut axis and the vertical (degrees, 0 to below 45), for the dynamic
    /// landing: `strut_curve_m_n` and the damping then act along the axis (NACA Report 1154, equations 6
    /// and 7). Absent: vertical.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strut_inclination_deg: Option<f64>,
    /// Bearing friction of the shock strut in the dynamic landing (NACA Report 1154, equation 4). It has
    /// no effect on a vertical strut, because the simulated motion has no drag load. Absent: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strut_friction: Option<StrutFriction>,
}

/// Friction of the two bearings of a telescoping shock strut, NACA Report 1154, equation 4: the axial
/// friction is `|F_N| ((mu1 + mu2) (l2 - s) / (l1 + s) + mu2)`, with `F_N` the force normal to the strut at
/// the axle and `s` the stroke, opposing the stroking.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StrutFriction {
    /// Friction coefficient mu1 of the upper bearing (attached to the inner cylinder), 0 to below 1.
    pub upper_coefficient: f64,
    /// Friction coefficient mu2 of the lower bearing (attached to the outer cylinder), 0 to below 1.
    pub lower_coefficient: f64,
    /// Axial distance l1 between the two bearings with the strut fully extended (m).
    pub bearing_spacing_m: f64,
    /// Axial distance l2 from the axle to the lower bearing with the strut fully extended (m); not less
    /// than the leg's `stroke_m`.
    pub axle_to_lower_bearing_m: f64,
}

/// A mode of the airframe for the transient response to the rate of load application, 25.305(c) and
/// 25.473(c)(4).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StructuralMode {
    pub name: String,
    /// Natural frequency (Hz), from analysis or ground vibration test.
    pub frequency_hz: f64,
    /// Damping ratio (fraction of critical, 0 to below 1).
    pub damping_ratio: f64,
}

/// An overhung mass on the wing (tip tank, engine) for the dynamic response of 23.479(d).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct OverhungMass {
    pub name: String,
    /// Mass, with contents (kg).
    pub mass_kg: f64,
    /// Fundamental vertical natural frequency of the mass on the flexible wing (Hz), from analysis or
    /// ground vibration test.
    pub vertical_frequency_hz: f64,
    /// Damping ratio of that mode (fraction of critical, 0 to below 1).
    pub damping_ratio: f64,
}

/// Airplane-level data for the gear dynamic loads.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GearDynamicsData {
    /// Tire-to-ground friction coefficient for spin-up, 25.473(e) (it need not exceed 0.8). Absent: 0.8.
    /// Part 23 fixes 0.8 (23.479(b)) and ignores this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub friction_coefficient: Option<f64>,
    /// Airport pressure altitudes to be approved (m), for the hot-day landing speed VL2 of
    /// 25.479(a)(2). Absent: sea level only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub landing_altitudes_m: Vec<f64>,
    /// Downwind component for which landing approval is requested (m/s), 25.479(a)(3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tailwind_ms: Option<f64>,
    /// Roughest ground reasonably expected, as points [distance along the ground m, height m] with
    /// increasing distance, 25.491.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runway_profile_m: Vec<[f64; 2]>,
    /// Ground speeds at which the profile is run (m/s), 25.491.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roll_speeds_ms: Vec<f64>,
    /// Vertical load factor at the CG measured over the roughest ground (test), 25.491. Ground
    /// reaction over weight, so 1.0 is static.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taxi_load_factor: Option<f64>,
    /// Tip tanks and large overhung masses, 23.479(d).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overhung_masses: Vec<OverhungMass>,
    /// Airframe modes that a fast load can excite, 25.305(c).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub structural_modes: Vec<StructuralMode>,
}

/// Structure a landing gear leg is mounted on.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GearAttach {
    Wing,
    Fuselage,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Gear {
    pub kind: GearType,
    #[serde(default)]
    pub legs: Vec<GearLeg>,
    /// The airplane operates on skis: the 23.505 condition is added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skiplane: Option<bool>,
    /// Where the 23.505 side force acts, near the tail assembly (m). Absent: the horizontal tail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ski_side_force_point_m: Option<[f64; 3]>,
    /// Tail bumper or energy absorber and the design load established for it (23.497(c)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail_bumper: Option<TailBumper>,
    /// Jacking points on primary flight structure, for the level-attitude case of 23.507.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jack_points: Vec<GearPoint>,
    /// Towing fittings that are not on the landing gear, 23.509(b) and 25.509(b).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tow_points: Vec<GearPoint>,
    /// Attitude of the tail-down landing of a nose wheel airplane, degrees nose up: the lesser of the
    /// stalling angle and the largest angle that keeps everything but the main wheels clear of the
    /// ground, 25.481(c). Absent: the loads are resolved as in the level attitude.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail_down_attitude_deg: Option<f64>,
    /// An effective drag of 0.8 of the vertical reaction cannot be attained under any likely loading,
    /// and you have substantiated it (25.493(c)): the braked-roll drag is then limited by
    /// `max_brake_torque_nm` over `axle_height_m`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brake_drag_substantiated: Option<bool>,
    /// Maximum approved jacking weight for jacking by the airframe jack points (kg), 25.519(b)(2).
    /// Default: the design ramp weight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_jacking_mass_kg: Option<f64>,
    /// Tie-down points, ropes and wind force coefficients for the 65 knot wind of 23.415(c) and 25.519(c).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tie_down: Option<TieDown>,
    /// Data for the gear dynamic loads: landing speeds, rough ground, overhung masses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamics: Option<GearDynamicsData>,
}

/// Tie-down of the airplane in wind (14 CFR 23.415(c), 25.519(c)).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TieDown {
    /// Greatest weight declared for tie-down (kg). Default: all loading conditions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_mass_kg: Option<f64>,
    /// Reference area of the wind force coefficients (m2).
    pub reference_area_m2: f64,
    /// Reference length of the wind moment coefficients (m).
    pub reference_length_m: f64,
    /// Point the wind moments are taken about (contract frame, m).
    pub moment_reference_m: [f64; 3],
    /// Wind force and moment coefficients of the whole tied-down airplane, one row per wind azimuth.
    pub wind: Vec<WindCoefficients>,
    /// Tie-down points and the ground anchors of their ropes.
    pub points: Vec<TieDownPoint>,
}

/// Aerodynamic coefficients of the parked airplane at one wind azimuth, in the airplane axes
/// (x aft, y right, z up; moments by the right-hand rule about those axes).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WindCoefficients {
    /// Direction the wind comes from, degrees: 0 from ahead, 90 from the right.
    pub azimuth_deg: f64,
    /// Force coefficients: aft, right, up.
    pub force: [f64; 3],
    /// Moment coefficients about x (right wing up), y (nose up), z (nose left).
    #[serde(default)]
    pub moment: [f64; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TieDownPoint {
    pub name: String,
    /// The tie-down fitting on the airplane (m).
    pub position_m: [f64; 3],
    /// Where its rope is anchored, in the airplane frame with the airplane parked (m).
    pub anchor_m: [f64; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GearPoint {
    pub name: String,
    pub position_m: [f64; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TailBumper {
    pub position_m: [f64; 3],
    /// Designer's limit load on the bumper (N): vertical positive up, drag positive aft, side +y.
    pub vertical_n: f64,
    #[serde(default)]
    pub drag_n: f64,
    #[serde(default)]
    pub side_n: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub name: String,
    pub youngs_modulus_pa: f64,
    pub poisson: f64,
    pub density_kgm3: f64,
    pub yield_pa: f64,
    pub ultimate_pa: f64,
    /// Where the allowables come from (e.g. "MMPDS-2023 Table 3.2.3.0(b1)"). Required: no unsourced allowables.
    pub allowable_source: String,
    /// Compressive yield strength (Pa) for the wing box check. Default: `yield_pa`, which is
    /// unconservative for materials with a lower compressive than tensile yield; give the real value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compressive_yield_pa: Option<f64>,
    /// Ultimate shear strength (Pa) for the wing box check. Default: 0.6 `ultimate_pa` (flagged as an estimate).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shear_ultimate_pa: Option<f64>,
    /// Shear yield strength (Pa) for the wing box check. Default: `yield_pa / sqrt(3)` (von Mises, flagged as an estimate).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shear_yield_pa: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Structure {
    /// Ultimate factor on limit. Default 1.5.
    #[serde(default = "default_factor")]
    pub ultimate_factor: f64,
    #[serde(default)]
    pub materials: Vec<Material>,
}

fn default_factor() -> f64 {
    1.5
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Computed,
    Measured,
    /// Estimated by a method or a person; flagged in every report that uses it.
    Estimated,
    Digitised,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    /// Section or field path this entry covers, e.g. "mass.items" or "aero.sectional".
    pub covers: String,
    pub tool: String,
    pub tool_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_file_sha256: Option<String>,
    pub basis: Basis,
}

/// Free-free symmetric structural modes of the airplane for one loading condition, from a finite
/// element normal-modes run (e.g. Nastran SOL 103). The rigid heave mode is added by ALDER.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FlexibleModel {
    /// Where the modes come from (tool, model name and revision); written into every result.
    pub source: String,
    /// Name of the loading condition the modes were computed for (a `mass.conditions` name or one of
    /// the conditions ALDER builds from `mass.items`). Absent: the modes are used for every condition,
    /// which is only right when the mass distribution does not change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<String>,
    /// Surface the mode shapes are tabulated on; absent means the (first) wing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    /// `symmetric` (default): the vertical-gust modes of the wing. `antisymmetric`: the modes of the lateral
    /// gust analysis (`alder gust --lateral`): wing modes antisymmetric about the plane of symmetry (the shape is
    /// the vertical displacement of the right wing, the left wing moves the opposite way), or, when `surface`
    /// is the vertical tail, its lateral bending modes (the shape is the lateral displacement along the height).
    #[serde(default)]
    pub symmetry: ModeSymmetry,
    pub modes: Vec<ElasticMode>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModeSymmetry {
    #[default]
    Symmetric,
    Antisymmetric,
}

/// One symmetric elastic mode: frequency, damping, generalised mass and the vertical shape along the
/// semi-span of the surface (the same on both sides). The shape is dimensionless (displacement per
/// unit modal coordinate, which is in metres) and the generalised mass is `integral phi^2 dm`, so the
/// two must use the same scaling. Rigid-body content must be removed: `integral phi dm = 0`.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ElasticMode {
    pub name: String,
    pub frequency_hz: f64,
    /// Critical damping ratio; absent means 0.015 (AC 25.341-1 para 7.3: structural damping 0.03), flagged as an estimate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damping_ratio: Option<f64>,
    pub generalised_mass_kg: f64,
    /// Span stations as fraction of semi-span, 0 at root, 1 at tip; strictly increasing.
    pub eta: Vec<f64>,
    /// Dimensionless vertical mode shape at `eta`.
    pub phi: Vec<f64>,
    /// Wing modes only: streamwise twist of the section at each `eta` station, radians per unit modal
    /// coordinate (the same coordinate as `phi`, in metres), nose up positive, about the elastic axis
    /// (`surfaces[].elastic_axis_frac`, default 0.40), where `phi` is the displacement. Absent: the mode
    /// does not twist the wing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub twist_rad_per_m: Vec<f64>,
}

/// Idealised two-spar wing box for the preliminary stress and margin check of `alder box`. Caps
/// carry bending (stringers and effective skin lumped into the cap areas), webs carry shear, and
/// the closed cell carries torsion. Preliminary sizing only: it is not a stress analysis or a
/// substantiation of the structure.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WingBox {
    /// Wing surface the box belongs to. Default: the first wing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    /// `structure.materials` name of the spar caps and stringers.
    pub cap_material: String,
    /// `structure.materials` name of the skins.
    pub skin_material: String,
    /// `structure.materials` name of the spar webs.
    pub web_material: String,
    /// Sections along the semi-span, root first. Each is checked at its own span station.
    pub sections: Vec<WingBoxSection>,
}

/// Idealised two-spar box of a horizontal or vertical tail, checked by `alder box` like the wing box
/// with the loads of `alder tail`. The sections run from the root (`eta` = 0) to the tip.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TailBox {
    /// Name of the htail or vtail surface.
    pub surface: String,
    /// `structure.materials` name of the spar caps and stringers.
    pub cap_material: String,
    /// `structure.materials` name of the skins.
    pub skin_material: String,
    /// `structure.materials` name of the spar webs.
    pub web_material: String,
    /// Chordwise positions of the tail force to try, fractions of the local chord. Default 0.25 and 0.5.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cp_chord_fracs: Option<Vec<f64>>,
    pub sections: Vec<WingBoxSection>,
}

/// Idealised stiffened fuselage shell, checked by `alder box` with the loads of the fuselage module:
/// a thin elliptical skin with evenly spaced stringers. Needs `[fuselage]`.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FuselageBox {
    /// `structure.materials` name of the skin.
    pub skin_material: String,
    /// `structure.materials` name of the stringers.
    pub stringer_material: String,
    /// Stations to check, nose to tail (`x_m` strictly increasing).
    pub stations: Vec<FuselageBoxStation>,
}

/// One checked fuselage station.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FuselageBoxStation {
    /// Fuselage station, m (same x as the mass items).
    pub x_m: f64,
    /// Outer width and height of the section, m. Default: interpolated from `fuselage.stations`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_m: Option<f64>,
    pub skin_thickness_m: f64,
    /// Number of evenly spaced stringers around the section.
    pub stringers: u32,
    /// One stringer: corners, form, area and thickness, with `radius_of_gyration_m` for the column check.
    pub stringer: Stiffener,
    /// Frame spacing, m: skin panel length and stringer column length.
    pub frame_pitch_m: f64,
    /// End fixity coefficient of the stringer column between frames. Default 1 (pin ended).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_fixity: Option<f64>,
}

/// One wing box section. All dimensions in metres (areas in m2) at span fraction `eta`.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct WingBoxSection {
    /// Span fraction of the semi-span, 0 at the root to 1 at the tip. Strictly increasing along the list.
    pub eta: f64,
    /// Distance between the centroids of the upper and lower cap areas, m.
    pub depth_m: f64,
    /// Distance between the front and rear webs, m.
    pub width_m: f64,
    /// Total upper cap area (both spar caps plus stringers and effective skin), m2.
    pub upper_cap_area_m2: f64,
    /// Total lower cap area, m2.
    pub lower_cap_area_m2: f64,
    pub upper_skin_thickness_m: f64,
    pub lower_skin_thickness_m: f64,
    pub front_web_thickness_m: f64,
    pub rear_web_thickness_m: f64,
    /// Width of the skin panel between stiffeners (or the spars), m, for skin buckling. Default `width_m`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_width_m: Option<f64>,
    /// Rib pitch, m: panel length for skin buckling and web panel length for shear buckling. Default `width_m`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rib_pitch_m: Option<f64>,
    /// Stiffener (stringer) of the upper skin, for the crippling check. Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upper_stiffener: Option<Stiffener>,
    /// Stiffener (stringer) of the lower skin, for the crippling check. Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lower_stiffener: Option<Stiffener>,
    /// End fixity coefficient `c` of the stringer columns between ribs: the effective column length is
    /// `rib_pitch_m / sqrt(c)`. 1 = pin ended (default), 4 = both ends fully fixed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_fixity: Option<f64>,
    /// Fastened joints of this section, checked for fastener shear, bearing, shear-out and net section.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joints: Vec<BoxJoint>,
}

/// Which part of the box a joint fastens.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JointElement {
    UpperSkin,
    LowerSkin,
    FrontWeb,
    RearWeb,
    UpperCap,
    LowerCap,
}

/// Direction of a joint line, which sets the load it carries.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JointKind {
    /// Spanwise fastener line (skin or web to spar cap): carries the shear flow.
    Attachment,
    /// Splice across the load path at this station: a skin splice carries the direct stress and the
    /// shear flow, a web splice the shear flow, a cap splice the axial cap load.
    Splice,
}

/// One fastened joint (riveted or bolted, loaded in shear). Fasteners are taken to share the load
/// equally, with no friction and no eccentricity (NASA TM X-73305, section B1.1.1).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BoxJoint {
    pub name: String,
    pub element: JointElement,
    pub kind: JointKind,
    /// Nominal fastener (shank) diameter, m.
    pub fastener_diameter_m: f64,
    /// Hole diameter, m, for the net section. Default: the fastener diameter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hole_diameter_m: Option<f64>,
    /// Fastener spacing along the joint line, m. Needed for skin and web joints.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_m: Option<f64>,
    /// Number of fastener rows carrying the load (skin and web joints), or the number of fasteners
    /// side by side in one cross-section of a cap splice. Default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<u32>,
    /// Cap splice only: number of fasteners on one side of the splice that share the cap load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fasteners: Option<u32>,
    /// Distance from the fastener centre to the sheet edge, m.
    pub edge_distance_m: f64,
    /// Thickness of the thinnest joined sheet, m. Default: the skin or web thickness. Needed for caps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet_thickness_m: Option<f64>,
    /// Allowable single-shear load of one fastener at ultimate, N.
    pub fastener_shear_n: f64,
    /// Shear planes per fastener (1 = single shear, 2 = double shear). Default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shear_planes: Option<u32>,
    /// Ultimate bearing allowable of the sheet for this edge distance, Pa.
    pub bearing_ultimate_pa: f64,
    /// Bearing yield allowable, Pa, checked at limit load. Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bearing_yield_pa: Option<f64>,
    /// Fitting factor (14 CFR 23.625(a), 25.625(a)). Default 1.15. 1.0 is allowed for joints covered
    /// by comprehensive test data, such as continuous joints in metal plating (23.625(b), 25.625(b)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fitting_factor: Option<f64>,
    /// Where the fastener and bearing allowables come from.
    pub allowable_source: String,
}

/// Manufacturing form of a stiffener, which selects the empirical crippling coefficient.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StiffenerForm {
    Extruded,
    Formed,
}

/// One stringer cross-section for the crippling check of `alder box` (Gerard's generalised crippling
/// formulas, NACA TN 3784). The stringer is made of the box's cap material and is taken to carry the
/// same compressive stress as the cap.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Stiffener {
    /// Number of corners in the cross-section: 1 = angle or similar, 2 = Z, channel or J,
    /// 3 or more = hat, lipped sections and other multicorner shapes.
    pub corners: u32,
    pub form: StiffenerForm,
    /// Cross-section area of ONE stringer (without effective skin), m2.
    pub area_m2: f64,
    /// Thickness of the stringer material, m (constant thickness assumed).
    pub thickness_m: f64,
    /// Radius of gyration of the stringer (alone, or with the effective skin you choose to count)
    /// about its centroidal axis parallel to the skin, m. Switches on the column buckling check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_of_gyration_m: Option<f64>,
    /// Total cladding thickness over total thickness of a clad (alclad) stringer: 0.10 for alclad
    /// 2024-T3 and 0.08 for alclad 7075-T6 (NACA TN 3784, printed p. 35). Lowers the crippling
    /// stress by the cladding factor of equation (66). Absent: bare material.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cladding_fraction: Option<f64>,
    /// Cladding stress over the buckling stress of the section, for equation (66). NACA TN 3784
    /// used 1/2 for alclad 2024-T3 and 1/3 for alclad 7075-T6 test data. Absent: 0, the lowest
    /// (conservative) crippling stress. Needs `cladding_fraction`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cladding_stress_ratio: Option<f64>,
}

/// How the airplane meets the water. A hull and a single main float are treated alike
/// (14 CFR 23.529(b)); a twin float airplane follows 23.525(c) and 23.529(c).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WaterArrangement {
    #[default]
    Hull,
    SingleFloat,
    TwinFloat,
}

/// Designer data for the water loads (contract 0.24). All values are the designer's: ALDER does
/// not estimate hull or float geometry. Positions are in the contract frame.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Water {
    #[serde(default)]
    pub arrangement: WaterArrangement,
    /// The hull, or ONE main float for a twin float airplane.
    pub hull: HullBottom,
    /// Design landing mass on water (kg). Default: `aircraft.max_landing_mass_kg`, else `mtow_kg`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub design_landing_mass_kg: Option<f64>,
    /// Design water take-off mass (kg), the maximum for water taxi and take-off run
    /// (23.523(a)). Default: `mtow_kg` (flagged as assumed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takeoff_mass_kg: Option<f64>,
    /// VS1 (EAS, m/s) at the design water take-off weight with take-off flaps (23.531, 23.533).
    /// Default: `speeds.vs1_eas_ms` (flagged).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vs1_takeoff_eas_ms: Option<f64>,
    /// Radius of gyration of the airplane in pitch (m), for rx of 23.527(b)(7). Default: from
    /// `longitudinal.iyy_kgm2`, else from `mass.items` (flagged).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_radius_of_gyration_m: Option<f64>,
    /// Radius of gyration of the airplane in roll (m), for ry of 23.535(b). Default: from
    /// `directional.ixx_kgm2`; without either the auxiliary float loads are not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roll_radius_of_gyration_m: Option<f64>,
    /// Mass density of the water (kg/m3) for 23.535(b) and (f). Default 1025 (sea water, assumed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub water_density_kgm3: Option<f64>,
    /// Auxiliary (wing tip) float, one of a symmetric pair (23.535).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aux_float: Option<AuxFloat>,
    /// Seawing design loads from test data (23.537). ALDER only records them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seawing_loads: Vec<SeawingLoad>,
}

/// Bottom of a hull or main float: the longitudinal positions of figure 1 of Appendix I to
/// Part 23 (Appendix B to Part 25) and the dead rise along it.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HullBottom {
    /// x of the bow (m); the forebody runs from here to the step.
    pub bow_x_m: f64,
    /// x of the main step (m).
    pub step_x_m: f64,
    /// x of the stern post (m); the afterbody runs from the step to here.
    pub stern_x_m: f64,
    /// Bottom stations, strictly increasing in x. Values are interpolated linearly in x. They
    /// must cover the step and the load points at 1/5 of the forebody and 85 % of the afterbody.
    pub stations: Vec<BottomStation>,
}

/// One bottom station of a hull or main float.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BottomStation {
    pub x_m: f64,
    /// Angle of dead rise beta (deg), figure 1.
    pub deadrise_deg: f64,
    /// Angle of dead rise at the keel beta_k (deg), only for a flared bottom (figure 1). Giving it
    /// marks the station as flared (23.533(b)(2)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keel_deadrise_deg: Option<f64>,
    /// z of the keel (m). Gives the keel line, so loads can be resolved and moments about the CG
    /// include the fore-and-aft component.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keel_z_m: Option<f64>,
    /// Half breadth at the chine (m), measured from the plane of symmetry of the hull or float.
    /// With `chine_z_m` and `keel_z_m` it places the side loads of 23.529(b) and (c).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chine_half_beam_m: Option<f64>,
    /// z of the chine (m).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chine_z_m: Option<f64>,
}

/// One auxiliary float of a symmetric pair (23.535).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AuxFloat {
    /// y of the plane of symmetry of the float (m), figure 1. Either sign.
    pub y_m: f64,
    /// Volume of the float (m3).
    pub volume_m3: f64,
    /// x of the float bow (m).
    pub bow_x_m: f64,
    /// x of the float step (m).
    pub step_x_m: f64,
    /// Dead rise (deg) at 3/4 of the distance from the float bow to its step (beta_s).
    pub deadrise_deg: f64,
    /// The float bottom is flared (chine pressure by 23.533(b)(2)).
    #[serde(default)]
    pub flared: bool,
    /// Angle of the keel line (deg, positive rising aft) at the step loading point, 3/4 of the
    /// way from bow to step. Without it the load direction is only stated in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_keel_angle_deg: Option<f64>,
    /// Angle of the tangent to the keel line (deg, positive rising aft) at the bow loading point,
    /// 1/4 of the way from bow to step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bow_keel_angle_deg: Option<f64>,
    /// K of 23.535(f). Default 0.8; a lower value only if the floats are shown unable to submerge
    /// at 0.8 VS0 in normal operations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submergence_factor: Option<f64>,
}

/// One seawing design load taken from tests (23.537).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SeawingLoad {
    pub name: String,
    /// Test report the load comes from.
    pub source: String,
    /// Limit force (N) in the contract axes.
    pub force_n: [f64; 3],
    /// Point of application (m).
    pub point_m: [f64; 3],
}
