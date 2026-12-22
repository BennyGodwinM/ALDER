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
    /// Elevator (or stabilator) and short-period data for the MIL-A-8861B(AS) 3.2.2 accelerated pitch
    /// manoeuvres (`alder pitch --mil-class`); without it they are not computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch_control: Option<PitchControl>,
    /// Movable control surfaces (ailerons, elevators, rudders, flaps, tabs) for the hinge moments and
    /// control-system loads of `alder controls` (14 CFR 23.391-23.415 and 25.391-25.415).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub control_surfaces: Vec<ControlSurface>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aero: Option<Aero>,
    pub mass: Mass,
    #[serde(default)]
    pub propulsion: Vec<Propulsor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gear: Option<Gear>,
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
}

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
    /// Dynamic pressure at the vertical tail over the free-stream value. Absent: 1.0.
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
}

/// A named load value in any unit.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct NamedLoad {
    pub name: String,
    pub limit: f64,
    pub unit: String,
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
    /// Design cruise altitude (m).
    pub design_altitude_m: f64,
    /// Maximum operating altitude (m); 25.365(d) uses 1.67 instead of 1.33 above 45,000 ft. When
    /// absent ALDER uses the design cruise altitude and says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_operating_altitude_m: Option<f64>,
}

/// Rudder and vertical-tail data for the yaw manoeuvre of 14 CFR 25.351. Every value is the
/// designer's: ALDER does not estimate the control system.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Rudder {
    /// Rudder deflection at the control stops (degrees, positive magnitude).
    pub max_deflection_deg: f64,
    /// Deflection reached with the limit pilot force of 300 lb at VA (25.351(a)(2)); at most the stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deflection_va_deg: Option<f64>,
    /// Deflection reached with the limit pilot force of 200 lb at VC (and VD); at most the stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deflection_vc_deg: Option<f64>,
    /// Vertical-tail side-force coefficient per radian of rudder deflection (on the vertical-tail area).
    pub cl_delta_per_rad: f64,
    /// Vertical-tail lift-curve slope per radian; when absent the Helmbold estimate is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cl_alpha_per_rad: Option<f64>,
    /// Static equilibrium sideslip angle per unit rudder deflection (rad/rad) with the rudder held,
    /// from the yaw moment balance (from wind-tunnel or CFD data, or the designer's estimate).
    pub sideslip_per_deflection: f64,
    /// Dutch-roll damping ratio for the overswing factor 1 + exp(-pi z / sqrt(1 - z^2)); absent means
    /// an undamped response (factor 2, conservative).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yaw_damping_ratio: Option<f64>,
}

/// Pitch-control and static/dynamic stability derivatives of the whole airplane for the short-period model of
/// the accelerated pitch manoeuvres (MIL-A-8861B(AS) 3.2.2). All values are the designer's (wind tunnel, CFD,
/// flight data or handbook estimate): ALDER does not estimate them, and the result is labelled an estimate.
/// Sign convention: `cm_delta_per_rad` is positive for the deflection that pitches the nose up (positive load factor).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PitchControl {
    /// Elevator or stabilator travel to the stop, degrees (positive magnitude, same up and down).
    pub max_deflection_deg: f64,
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

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Propulsor {
    pub name: String,
    pub kind: PropulsorKind,
    pub position_m: [f64; 3],
    pub mass_kg: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_w: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thrust_n: Option<f64>,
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
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Gear {
    pub kind: GearType,
    #[serde(default)]
    pub legs: Vec<GearLeg>,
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
}
