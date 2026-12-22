//! MIL-A-8861B(AS) 3.4 spins: inertia loads on the mass items from the Table II spin parameters.
//!
//! Source: printed page 19 of the Navy text (Table II read from the page image). Applies to classes VA, VF, VO, VT and VU.
//! The clause wants net loads, "airloads and inertia values", for every critical combination of the Table II parameters,
//! or limits from spin data approved by the acquiring activity. ALDER has no spin aerodynamics: **only the inertia values are
//! computed here, the airloads stay input-driven** (your spin-tunnel, CFD or flight-test data, or the approved spin-parameter
//! data of the clause), and the output says so.
//!
//! For each Table II row (steep rows 1-4 with both signs of the pitching velocity, flat rows 5-8) and each mass item at `d`
//! from the CG, the attachment load is `m (n g z + w x (w x d))` in the ALDER frame (x aft, y right, z up), with
//! `w = (-p, q, -r)` from the body-axis roll `p`, pitch `q` and yaw `r` velocities of the table (steady spin, so no angular
//! acceleration). `n` is `n_z/2` (erect steep, `n_z` the positive limit factor), -2.5 (inverted steep) or +-1.0 (flat).
//! Yaw velocity: 5.0 rad/s (fuselage-mounted engines, VA, VF, VT), 3.5 (wing-mounted engines) or 2.0 (VU, VO), carrying the sign of
//! the spin direction (right +, left -): ALDER's reading, because the table prints the magnitude once. Releasable stores may be jettisoned
//! after the first turn (3.4): not applied.

use crate::contract::{Contract, Issue, Severity};
use crate::milspec::MilClass;

const G: f64 = 9.80665;

#[derive(Clone, Debug, PartialEq)]
pub struct SpinRow {
    pub no: u8,
    pub kind: &'static str,
    pub roll: f64,
    pub pitch: f64,
    pub yaw: f64,
    pub n: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpinItemLoad {
    pub condition: String,
    pub item: String,
    pub mass_kg: f64,
    /// Governing row number and the attachment load components (N) in the ALDER frame and its resultant.
    pub row: u8,
    pub pitch_rad_s: f64,
    pub force_n: [f64; 3],
    pub resultant_n: f64,
}

pub struct SpinResult {
    pub rows: Vec<SpinRow>,
    pub loads: Vec<SpinItemLoad>,
    pub assumptions: Vec<String>,
    pub issues: Vec<Issue>,
}

/// Table II rows for a class and engine mounting, with `n_z` the positive limit load factor.
pub fn rows(class: MilClass, wing_mounted: bool, n_z: f64) -> Vec<SpinRow> {
    let yaw = match class {
        MilClass::Vu | MilClass::Vo => 2.0,
        _ if wing_mounted => 3.5,
        _ => 5.0,
    };
    let mut v = Vec::new();
    // (no, kind, roll, pitch magnitude, spin direction sign, n)
    let steep = [
        (1, "steep, right, erect", 3.5, 1.5, 1.0, 0.5 * n_z),
        (2, "steep, right, inverted", -3.5, 1.0, 1.0, -2.5),
        (3, "steep, left, erect", -3.5, 1.5, -1.0, 0.5 * n_z),
        (4, "steep, left, inverted", 3.5, 1.0, -1.0, -2.5),
    ];
    for (no, kind, roll, q, dir, n) in steep {
        for sgn in [1.0, -1.0] {
            v.push(SpinRow {
                no,
                kind,
                roll,
                pitch: sgn * q,
                yaw: dir * yaw,
                n,
            });
        }
    }
    let flat = [
        (5, "flat, right, erect", 1.5, 1.0, 1.0),
        (6, "flat, right, inverted", -1.5, 1.0, -1.0),
        (7, "flat, left, erect", -1.5, -1.0, 1.0),
        (8, "flat, left, inverted", 1.5, -1.0, -1.0),
    ];
    for (no, kind, roll, dir, n) in flat {
        v.push(SpinRow {
            no,
            kind,
            roll,
            pitch: 0.0,
            yaw: dir * yaw,
            n,
        });
    }
    v
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Engine mounting when none is stated: wing-mounted unless every engine sits within half the fuselage
/// width of the centreline (2 m width when there is no `[fuselage]`).
pub fn wing_mounted(c: &Contract) -> bool {
    let w = c.fuselage.as_ref().map(|f| f.max_width_m).unwrap_or(2.0);
    c.propulsion.iter().any(|p| p.position_m[1].abs() > 0.5 * w)
}

pub fn compute(
    c: &Contract,
    class: MilClass,
    wing_mounted: bool,
    limits: &dyn Fn(f64) -> (f64, f64),
) -> Result<SpinResult, Vec<Issue>> {
    if matches!(class, MilClass::Vs | MilClass::Vp) {
        return Err(vec![Issue {
            severity: Severity::Error,
            path: "--mil-class".into(),
            message: "MIL-A-8861B 3.4 spins apply to classes VA, VF, VO, VT and VU only".into(),
            action: "Use --mil-class VF, VT, VO or VU.".into(),
        }]);
    }
    let mut loads = Vec::new();
    let mut table = Vec::new();
    for cond in crate::loading::conditions(c) {
        let (n_z, _) = limits(cond.mass_kg);
        let rs = rows(class, wing_mounted, n_z);
        if table.is_empty() {
            table = rs.clone();
        }
        for &i in &cond.item_indices {
            let it = &c.mass.items[i];
            let d = [
                it.position_m[0] - cond.cg_m[0],
                it.position_m[1] - cond.cg_m[1],
                it.position_m[2] - cond.cg_m[2],
            ];
            let mut best: Option<SpinItemLoad> = None;
            for r in &rs {
                let w = [-r.roll, r.pitch, -r.yaw];
                let a = cross(w, cross(w, d));
                let f = [
                    it.mass_kg * a[0],
                    it.mass_kg * a[1],
                    it.mass_kg * (r.n * G + a[2]),
                ];
                let res = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt();
                if best.as_ref().is_none_or(|b| res > b.resultant_n) {
                    best = Some(SpinItemLoad {
                        condition: cond.name.clone(),
                        item: it.name.clone(),
                        mass_kg: it.mass_kg,
                        row: r.no,
                        pitch_rad_s: r.pitch,
                        force_n: f,
                        resultant_n: res,
                    });
                }
            }
            loads.extend(best);
        }
    }
    let assumptions = vec![format!(
        "MIL-A-8861B(AS) 3.4 (Table II, printed p. 19): INERTIA VALUES ONLY. The airloads of the spin are not computed (no spin aerodynamics): use your spin data or the spin-parameter data approved by the acquiring activity, and add them to these attachment loads. Steady spin (no angular acceleration); attachment load = m (n g z + w x (w x d)) per mass item in the frame x aft, y right, z up; yaw velocity {} rad/s ({}), sign = spin direction (an assumption: the table prints the magnitude once); each item shows its governing row. Jettison of releasable stores after the first turn is not applied. Point masses: the items' own inertia does not enter the steady-spin load.",
        table.first().map(|r| r.yaw.abs()).unwrap_or(0.0),
        if matches!(class, MilClass::Vu | MilClass::Vo) { "VU/VO" } else if wing_mounted { "wing-mounted engines" } else { "fuselage-mounted engines" }
    )];
    Ok(SpinResult {
        rows: table,
        loads,
        assumptions,
        issues: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centripetal_acceleration_of_a_point_on_the_yaw_axis_offset() {
        // Pure yaw r = 2 rad/s (body), item 3 m aft... item at d = (0, 3, 0): a = w x (w x d), w = (0,0,-2)
        // -> a = -w^2 d_perp = (0, -12, 0).
        let w = [0.0, 0.0, -2.0];
        let a = cross(w, cross(w, [0.0, 3.0, 0.0]));
        assert!((a[1] + 12.0).abs() < 1e-12 && a[0].abs() < 1e-12 && a[2].abs() < 1e-12);
    }

    #[test]
    fn table_ii_has_twelve_rows_with_both_pitch_signs() {
        let r = rows(MilClass::Vf, false, 6.0);
        assert_eq!(r.len(), 12);
        assert_eq!(r[0].n, 3.0);
        assert!(r.iter().filter(|x| x.no <= 4).all(|x| x.pitch != 0.0));
        assert!(r.iter().all(|x| x.yaw.abs() == 5.0));
    }
}
