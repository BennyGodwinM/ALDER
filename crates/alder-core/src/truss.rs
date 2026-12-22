//! Rear lift truss, reversed airflow: 14 CFR 23.369 (1 Jan 2017 edition, printed p. 223, PDF p. 47,
//! read from the page image).
//!
//! (a) design speed `V = 8.7 sqrt(W/S) + 8.7` knots, `W/S` the wing loading at design maximum takeoff
//! weight (taken in lb/ft2, the units of Part 23); (b) `CL = -0.8` with a chordwise distribution
//! triangular between a peak at the trailing edge and zero at the leading edge.
//!
//! ALDER applies that section load strip by strip over the whole wing (running load `0.8 q c(y)`,
//! centre of pressure at 2/3 chord), air load only. With `[rear_lift_truss]` it also shares the load
//! between the two spars by the lever rule and takes the rear-spar root moment into the strut, the rear
//! spar pinned at the root and on the fuselage centreline (both assumptions of this module).

use crate::contract::{Contract, Issue, Severity, SurfaceKind};

/// CL of 23.369(b).
pub const CL_REVERSED: f64 = -0.8;
const KT: f64 = 0.514_444_444_444;
const LB: f64 = 0.453_592_37;
const FT: f64 = 0.3048;
const RHO0: f64 = 1.225;

#[derive(Clone, Debug, PartialEq)]
pub struct StrutLoads {
    /// Rear-spar share of the air load (lever rule between the front and rear spar chord fractions).
    pub rear_spar_share: f64,
    /// Vertical force of the strut on the rear spar at the attachment, N, up positive.
    pub vertical_n: f64,
    /// Axial force in the strut, N: positive in tension, negative in compression.
    pub axial_n: f64,
    /// Strut angle from the horizontal in the y-z plane, degrees.
    pub angle_deg: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrussLoads {
    pub wing_loading_lb_ft2: f64,
    pub v_kt: f64,
    pub v_eas_ms: f64,
    pub q_pa: f64,
    /// Total air load on both wings, N, negative (down).
    pub total_n: f64,
    /// One wing: root shear (N, up positive) and root bending moment (N m, positive tip-up).
    pub root_shear_n: f64,
    pub root_bending_nm: f64,
    /// Torque of one wing about its elastic axis, N m, nose-up positive.
    pub root_torsion_nm: f64,
    pub strut: Option<StrutLoads>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

fn issue(sev: Severity, path: &str, msg: &str, act: &str) -> Issue {
    Issue {
        severity: sev,
        path: path.into(),
        message: msg.into(),
        action: act.into(),
    }
}

/// True when the contract describes a rear lift truss (a strut surface or `[rear_lift_truss]`).
pub fn applies(c: &Contract) -> bool {
    c.rear_lift_truss.is_some() || c.surfaces.iter().any(|s| s.kind == SurfaceKind::Strut)
}

pub fn compute(c: &Contract) -> Result<TrussLoads, Vec<Issue>> {
    crate::basis::finish(c, compute_rules(c))
}

fn compute_rules(c: &Contract) -> Result<TrussLoads, Vec<Issue>> {
    let err = |path: &str, m: &str, a: &str| Err(vec![issue(Severity::Error, path, m, a)]);
    if !c.aircraft.cert_basis.is_part23() {
        return err(
            "aircraft.cert_basis",
            "23.369 is a Part 23 condition",
            "Use cert_basis = \"far23\" or \"cs23\".",
        );
    }
    if !applies(c) {
        return err(
            "rear_lift_truss",
            "no rear lift truss in the contract (no strut surface and no [rear_lift_truss])",
            "Add [rear_lift_truss] if the wing is braced by a rear lift truss.",
        );
    }
    let Some(w) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing) else {
        return err("surfaces", "no wing", "Add the wing to [[surfaces]].");
    };
    let ws = (c.aircraft.mtow_kg / LB) / (w.area_m2 / (FT * FT));
    let v_kt = 8.7 * ws.sqrt() + 8.7;
    let v = v_kt * KT;
    let q = 0.5 * RHO0 * v * v;
    let total = CL_REVERSED * q * w.area_m2;
    // Semi-span strip integrals of the trapezoidal wing: area, its moment and c^2.
    let semi = 0.5 * w.span_m;
    let cr = 2.0 * w.area_m2 / (w.span_m * (1.0 + w.taper));
    let half_area = cr * semi * (1.0 + w.taper) / 2.0;
    let area_moment = cr * semi * semi * (1.0 + 2.0 * w.taper) / 6.0;
    let c2 = cr * cr * semi * (1.0 + w.taper + w.taper * w.taper) / 3.0;
    let ea = w.elastic_axis_frac.unwrap_or(0.40);
    let shear = CL_REVERSED * q * half_area;
    let bending = CL_REVERSED * q * area_moment;
    // Nose-up moment of an up force acting ahead of the axis; here the force acts at 2/3 chord.
    let torsion = CL_REVERSED * q * (ea - 2.0 / 3.0) * c2;
    let mut issues = Vec::new();
    let mut assumptions = vec![
        "23.369(b): CL = -0.8 on every strip, chordwise triangle with the peak at the trailing edge (centre of pressure at 2/3 chord); no section data, no inertia relief.".to_string(),
        "W is the maximum takeoff weight and W/S is in lb/ft2; V is taken as an equivalent airspeed at sea level.".to_string(),
    ];
    if w.elastic_axis_frac.is_none() {
        assumptions.push("Elastic axis at 0.40 chord (not given).".into());
    }
    let strut = c.rear_lift_truss.as_ref().map(|t| {
        let share = (2.0 / 3.0 - t.front_spar_frac) / (t.rear_spar_frac - t.front_spar_frac);
        let zu = w.root_le_m[2] + t.attach_y_m * w.dihedral_deg.to_radians().tan();
        let dy = t.attach_y_m - t.strut_lower_m[1].abs();
        let dz = zu - t.strut_lower_m[2];
        let angle = dz.atan2(dy);
        // Moment about the root pin: share x air-load moment + strut vertical force x attach_y = 0.
        let vertical = -share * bending / t.attach_y_m;
        // A lift strut runs down and in from the wing, so an up force on the wing is strut compression.
        let axial = -vertical / angle.sin();
        assumptions.push("Strut: rear spar pinned at the fuselage centreline, strut force by moments about that pin with the rear-spar share of the load (lever rule between the spars); strut inclination from the y-z geometry (fore-and-aft slope ignored).".into());
        StrutLoads {
            rear_spar_share: share,
            vertical_n: vertical,
            axial_n: axial,
            angle_deg: angle.to_degrees(),
        }
    });
    if strut.is_none() {
        issues.push(issue(
            Severity::Warning,
            "rear_lift_truss",
            "23.369: air load only; no strut force (the truss geometry is not given)",
            "Add [rear_lift_truss] with the spar positions, attach_y_m and strut_lower_m.",
        ));
    }
    Ok(TrussLoads {
        wing_loading_lb_ft2: ws,
        v_kt,
        v_eas_ms: v,
        q_pa: q,
        total_n: total,
        root_shear_n: shear,
        root_bending_nm: bending,
        root_torsion_nm: torsion,
        strut,
        assumptions,
        issues,
    })
}

pub fn to_json(t: &TrussLoads) -> String {
    use serde_json::json;
    let v = json!({
        "clause": "23.369", "wing_loading_lb_ft2": t.wing_loading_lb_ft2, "v_kt": t.v_kt,
        "v_eas_ms": t.v_eas_ms, "q_pa": t.q_pa, "cl": CL_REVERSED, "total_n": t.total_n,
        "root_shear_n": t.root_shear_n, "root_bending_nm": t.root_bending_nm,
        "root_torsion_nm": t.root_torsion_nm,
        "strut": t.strut.as_ref().map(|s| json!({
            "rear_spar_share": s.rear_spar_share, "vertical_n": s.vertical_n,
            "axial_n": s.axial_n, "angle_deg": s.angle_deg})),
        "assumptions": t.assumptions,
        "issues": t.issues.iter().map(|i| json!({
            "path": i.path, "message": i.message, "action": i.action})).collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&v).expect("json")
}

crate::cite_fields! {
    TrussLoads { assumptions, issues }
}
crate::cs_result!(TrussLoads);
