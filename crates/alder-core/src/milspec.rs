//! MIL-A-8861B(AS) symmetric flight limits (preset for the user-defined V-n envelope).
//!
//! Source: MIL-A-8861B(AS), 7 February 1986 (Navy version, Distribution A), clause 3.1.1 Table I
//! and clause 3.5.1. Table I values were read from the page image, not from OCR text. This is the
//! **Navy (AS) version**: the USAF MIL-A-8861 text is not
//! held yet. Add them as further `MilSource` variants when supplied.
//!
//! Speed mapping (assumption, stated in every result): Table I `VH` (maximum level-flight speed)
//! is taken as the contract's VC and `VL` (limit speed) as VD. The negative limit factor holds to
//! VC and runs linearly to its value at VD, which is the shape `vn_user` draws.
//! Weights: the limits are those of the basic flight design gross weight (clause 3.1.1). Above
//! it the constant n.W rule applies per loading condition ([`limits_at_mass`]); the basic weight
//! defaults to MTOW (rule inactive) and is set with `--mil-basic-kg`.

use crate::vn_user::UserLimits;

pub const SOURCE: &str = "MIL-A-8861B(AS) (Navy version)";
pub const CLAUSE_SET: &str = "MIL-A-8861B(AS) 3.1.1 Table I, 3.5.1 (Navy version)";

/// Class of airplane (Table I column 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MilClass {
    /// Attack and fighter (VA, VF).
    Vf,
    /// Trainer (VT).
    Vt,
    /// Observation (VO).
    Vo,
    /// Utility (VU).
    Vu,
    /// Antisubmarine (VS).
    Vs,
    /// Weather, reconnaissance, patrol (VW, VR, VP).
    Vp,
}

/// One row of Table I.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableIRow {
    /// Max positive, basic flight design gross weight (col. 2).
    pub n_max_basic: f64,
    /// Min at VH, basic weight (col. 3).
    pub n_min_vh_basic: f64,
    /// Min at VL, all gross weights (col. 4).
    pub n_min_vl: f64,
    /// Max positive at maximum design gross weight (col. 5).
    pub n_max_mdgw: f64,
    /// Min at VH, maximum design gross weight (col. 6).
    pub n_min_vh_mdgw: f64,
    /// Time for abrupt control displacement, s (col. 8).
    pub t1_s: f64,
}

impl MilClass {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "vf" | "va" => Some(Self::Vf),
            "vt" => Some(Self::Vt),
            "vo" => Some(Self::Vo),
            "vu" => Some(Self::Vu),
            "vs" => Some(Self::Vs),
            "vw" | "vr" | "vp" => Some(Self::Vp),
            _ => None,
        }
    }
    /// Classes VA, VF and VT: they also get the reversed-rudder case (3.3.3.4) and the roll at n = -1 (3.3.1.1).
    pub fn is_fighter_or_trainer(self) -> bool {
        matches!(self, Self::Vf | Self::Vt)
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Vf => "VF/VA",
            Self::Vt => "VT",
            Self::Vo => "VO",
            Self::Vu => "VU",
            Self::Vs => "VS",
            Self::Vp => "VW/VR/VP",
        }
    }
    /// MIL-A-8861B(AS) Table I (digitised from the page image).
    pub fn table_i(self) -> TableIRow {
        let r = |a, b, c, d, e, t| TableIRow {
            n_max_basic: a,
            n_min_vh_basic: b,
            n_min_vl: c,
            n_max_mdgw: d,
            n_min_vh_mdgw: e,
            t1_s: t,
        };
        match self {
            Self::Vf => r(7.5, -3.0, -1.0, 5.5, -2.0, 0.2),
            Self::Vt => r(7.5, -3.0, -1.0, 4.0, -2.0, 0.2),
            Self::Vo => r(6.0, -3.0, 0.0, 3.0, -1.0, 0.3),
            Self::Vu => r(4.0, -2.0, 0.0, 2.5, -1.0, 0.3),
            Self::Vs => r(3.5, -1.0, 0.0, 2.5, 0.0, 0.4),
            Self::Vp => r(3.0, -1.0, 0.0, 2.5, 0.0, 0.4),
        }
    }
}

/// Limits at the basic flight design gross weight, with the 3.5.1 gust velocities
/// (50 ft/s at VH, 25 ft/s at VL).
pub fn limits(class: MilClass) -> UserLimits {
    let t = class.table_i();
    UserLimits {
        n_pos: t.n_max_basic,
        n_neg: t.n_min_vh_basic,
        n_vd_neg: t.n_min_vl,
        ude_vc_fps: Some(50.0),
        ude_vd_fps: Some(25.0),
        ude_vg_fps: Some(66.0),
    }
}

/// Positive and negative limit factor (at VH) at gross weight `w` (clause 3.1.1): up to the basic
/// flight design gross weight `w_basic` the basic values hold; above it n.W is constant, but not
/// below the maximum-design-gross-weight value of Table I.
pub fn n_at_weight(class: MilClass, w_basic: f64, w: f64) -> (f64, f64) {
    let t = class.table_i();
    if w <= w_basic {
        return (t.n_max_basic, t.n_min_vh_basic);
    }
    let k = w_basic / w;
    (
        (t.n_max_basic * k).max(t.n_max_mdgw),
        (t.n_min_vh_basic * k).min(t.n_min_vh_mdgw),
    )
}

/// Limits for a condition of mass `mass_kg`, with the constant n.W rule above `basic_kg`
/// (clause 3.1.1). The gust velocities and the VL value are unchanged.
pub fn limits_at_mass(class: MilClass, basic_kg: f64, mass_kg: f64) -> UserLimits {
    let (p, n) = n_at_weight(class, basic_kg, mass_kg);
    UserLimits {
        n_pos: p,
        n_neg: n,
        ..limits(class)
    }
}

/// Figure 2 (and 3.2.2.1) buffet factor `K` on the maximum normal force coefficient, sea level:
/// 1.25 up to M 0.6, 1.625 - 0.625 M to M 1.0, then 1.0.
pub fn figure2_k(v_eas_ms: f64) -> f64 {
    let mach = v_eas_ms / SEA_LEVEL_SOUND_MS;
    (1.625 - 0.625 * mach).clamp(1.0, 1.25)
}

const SEA_LEVEL_SOUND_MS: f64 = 340.294;

/// Speed where the positive stall line `K(V) (V / vs1)^2` reaches load factor `n`.
pub fn corner_speed(vs1: f64, n: f64, k: &dyn Fn(f64) -> f64) -> f64 {
    let v0 = vs1 * n.sqrt();
    (0..60).fold(v0, |v, _| v0 / k(v).sqrt())
}

/// `(n_pos, n_neg)` of a loading condition by its mass, as `alder pitch`, `oei` and `spin` use it.
/// Without a basic flight design gross weight the constant n.W rule is inactive.
pub fn load_factors(class: MilClass, basic_kg: Option<f64>) -> impl Fn(f64) -> (f64, f64) {
    let basic = basic_kg.unwrap_or(f64::MAX);
    move |m| {
        let l = limits_at_mass(class, basic, m);
        (l.n_pos, l.n_neg)
    }
}

/// V-n of a `cert_basis = "none"` project under the class limits, labelled MIL-A-8861B(AS). `lim` gives the
/// envelope (normally [`limits`]); the basic flight design gross weight defaults to MTOW.
pub fn vn(
    c: &crate::contract::Contract,
    class: MilClass,
    lim: &UserLimits,
    basic_kg: Option<f64>,
) -> Result<crate::vn::VnResult, Vec<crate::contract::Issue>> {
    let basic = basic_kg.unwrap_or(c.aircraft.mtow_kg);
    let mut r =
        crate::vn_user::compute_with_k(c, lim, &|m| limits_at_mass(class, basic, m), &figure2_k)?;
    label(
        &mut r,
        class,
        basic,
        c.speeds.vg_eas_ms.is_some(),
        c.speeds.vf_eas_ms,
    );
    Ok(r)
}

/// Relabel a user-defined V-n result as MIL-A-8861B(AS) and add the assumptions.
pub fn label(
    r: &mut crate::vn::VnResult,
    class: MilClass,
    basic_kg: f64,
    vg_given: bool,
    vlf_eas_ms: Option<f64>,
) {
    r.clause_set = format!("{CLAUSE_SET}, class {}", class.name());
    for d in &mut r.diagrams {
        for p in &mut d.points {
            // the envelope builder words its points for limits the user typed
            p.description = p
                .description
                .replace("the user positive", "the positive")
                .replace("the user negative", "the negative")
                .replace("User-defined up-gust", "Up-gust")
                .replace("User-defined down-gust", "Down-gust");
            p.clause = if matches!(p.kind, crate::vn::PointKind::Gust) {
                format!("{SOURCE} 3.5.1")
            } else {
                format!("{SOURCE} 3.1.1 Table I")
            };
        }
    }
    if let Some(v) = vlf_eas_ms {
        // 3.2.3: pull-outs at VLF with take-off / approach devices extended, load factors 0 to 2.0.
        for d in &mut r.diagrams {
            d.points.push(crate::vn::VnPoint {
                label: "LF".into(),
                kind: crate::vn::PointKind::Maneuver,
                v_eas_ms: v,
                n: 2.0,
                clause: format!("{SOURCE} 3.2.3"),
                description: "Take-off and landing approach pull-out at VLF (speeds.vf_eas_ms), load factor 2.0".into(),
                governs: false,
                altitude_m: 0.0,
            });
        }
        r.assumptions.push("3.2.3 pull-out point LF (n = 2.0 at VLF = speeds.vf_eas_ms) is listed for the record. The flap-extended airloads are not modelled, so it is not among the critical-case wing loads; the maximum landing design weight (approach) and the maximum take-off design weight (take-off) are not selected separately.".into());
    } else {
        r.assumptions.push(
            "3.2.3 pull-outs at VLF are not listed because speeds.vf_eas_ms is not set.".into(),
        );
    }
    r.assumptions
        .retain(|a| !a.starts_with("Limit load factors, VC"));
    r.assumptions.extend([
        format!("Basic flight design gross weight is {basic_kg:.0} kg. Limit load factors are Table I of {SOURCE} for class {} at or below it; above the basic weight the constant n.W rule (3.1.1) applies per loading condition, with a floor at the maximum-design-gross-weight values.", class.name()),
        "Table I speeds are mapped to the contract: VH (max level-flight speed) = VC, VL (limit speed) = VD.".into(),
        if vg_given {
            "Gust velocities 66 ft/s at VG (speeds.vg_eas_ms), 50 ft/s at VH and 25 ft/s at VL (3.5.1 a, b, c). The 50 ft/s landing-approach gust (3.5.1 d) is not drawn; check it separately.".into()
        } else {
            "Gust velocities 50 ft/s at VH and 25 ft/s at VL (3.5.1 b, c). The 66 ft/s gust at VG (3.5.1 a) is NOT drawn because speeds.vg_eas_ms is not set; set it. The 50 ft/s landing-approach gust (3.5.1 d) is not drawn either.".into()
        },
        "Gust factor Kw = 0.88 mu/(5.3 + mu) (Figure 4, subsonic). The supersonic Kw is higher and is not applied here: above the critical Mach number use alder mil-gust.".into(),
        "Positive stall line n = K rho0 Ve^2 CNmax / (2 W/S) with the Figure 2 buffet factor K (1.25 to M 0.6, 1.0 from M 1.0, sea-level Mach), CNmax = aero.cl_max_clean; no K on the negative side. If your buffet data give K above 1.25 (3.2.2.1), raise CNmax in proportion.".into(),
        "Source is the Navy (AS) version; the USAF MIL-A-8861 text is not applied (MIL-A-8860B and 8865B have their own commands, mil-general and mil-misc).".into(),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_rows() {
        let f = MilClass::Vf.table_i();
        assert_eq!(
            (f.n_max_basic, f.n_min_vh_basic, f.n_min_vl),
            (7.5, -3.0, -1.0)
        );
        let p = MilClass::parse("VR").unwrap().table_i();
        assert_eq!((p.n_max_basic, p.n_max_mdgw, p.t1_s), (3.0, 2.5, 0.4));
        assert!(MilClass::parse("xx").is_none());
    }

    #[test]
    fn figure2_buffet_factor() {
        assert_eq!(figure2_k(100.0), 1.25);
        assert_eq!(figure2_k(400.0), 1.0);
        assert!((figure2_k(0.8 * 340.294) - 1.125).abs() < 1e-12);
        // At the corner the stall line reaches n exactly.
        let v = corner_speed(80.0, 7.5, &figure2_k);
        assert!((figure2_k(v) * (v / 80.0).powi(2) - 7.5).abs() < 1e-9);
        assert_eq!(corner_speed(40.0, 4.0, &|_| 1.0), 80.0);
    }

    #[test]
    fn constant_nw_above_basic() {
        // Class VF at 1.2 x basic weight: 7.5 / 1.2 = 6.25 (above 5.5 floor).
        let (p, n) = n_at_weight(MilClass::Vf, 10_000.0, 12_000.0);
        assert!((p - 6.25).abs() < 1e-12 && (n + 2.5).abs() < 1e-12);
        // At twice the weight the floor of Table I governs.
        let (p, n) = n_at_weight(MilClass::Vf, 10_000.0, 20_000.0);
        assert_eq!((p, n), (5.5, -2.0));
        assert_eq!(n_at_weight(MilClass::Vf, 10_000.0, 9_000.0), (7.5, -3.0));
    }

    #[test]
    fn limits_carry_gust() {
        let l = limits(MilClass::Vo);
        assert_eq!((l.n_pos, l.n_neg, l.n_vd_neg), (6.0, -3.0, 0.0));
        assert_eq!((l.ude_vc_fps, l.ude_vd_fps), (Some(50.0), Some(25.0)));
        assert_eq!(l.ude_vg_fps, Some(66.0));
    }
}
