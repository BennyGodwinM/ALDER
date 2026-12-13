//! Horizontal tail loads, 14 CFR Part 25 (1 Jan 2017 edition, printed page 437, PDF p. 54).
//!
//! * 25.331(a) (25.421 to 25.425 were removed by Amdt 25-86 and are absent from the printed 2017 text): balancing load in the
//!   symmetric manoeuvre and gust conditions, taken from the wing-load cases (moment balance about the CG, no pitching acceleration).
//! * 25.427(b): unsymmetrical loading: 100 % of the maximum loading from the symmetrical manoeuvre
//!   conditions of 25.331 and the vertical gust conditions of 25.341(a) on the surface on one side of the plane of
//!   symmetry and 80 % on the other. ALDER takes the largest upward and the largest downward tail load of each
//!   loading condition.
//!
//! Not modelled: the dynamic pitch-control manoeuvres of 25.331(c) (they need a time history with the elevator
//! and tail effectiveness data), the dynamic gust of 25.341 (the gust points B, C and D come from the preliminary
//! rigid quasi-static estimate, flagged in the wing loads), 25.427(c) dihedral over 10 degrees, 25.427(a)
//! slipstream and interference effects, the yaw manoeuvre of 25.351 (needs rudder data). The vertical-tail lateral gust is the
//! Part 23 formula `L = Kgt Ude V a S / 498` with Ude = Uref (VC) and Uref/2 (VD) of 25.341(a)(5): a preliminary rigid
//! quasi-static estimate that is not the dynamic 25.341 analysis.

use crate::contract::{Contract, Issue, Severity, SurfaceKind};
use crate::tail::{TailCase, TailLoads};
use crate::wing::WingLoads;

pub fn compute(c: &Contract, wing: &WingLoads) -> Result<TailLoads, Vec<Issue>> {
    let Some(ht) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Htail) else {
        return Err(vec![Issue {
            severity: Severity::Error,
            path: "surfaces".into(),
            message: "no horizontal tail".into(),
            action: "Add the horizontal tail to [[surfaces]].".into(),
        }]);
    };
    let mut cases = Vec::new();
    for wc in &wing.cases {
        cases.push(TailCase {
            label: format!("{} balancing", wc.label),
            surface: ht.name.clone(),
            condition: wc.condition.clone(),
            clause: "25.331(a)".into(),
            v_eas_ms: wc.v_eas_ms,
            n: wc.n,
            balancing_n: wc.tail_load_n,
            increment_n: 0.0,
            total_n: wc.tail_load_n,
            side_loaded_n: 0.0,
            side_opposite_n: 0.0,
        });
    }
    let mut conds: Vec<&str> = cases.iter().map(|k| k.condition.as_str()).collect();
    conds.dedup();
    let mut unsym = Vec::new();
    for cond in conds {
        let in_cond: Vec<&TailCase> = cases.iter().filter(|k| k.condition == cond).collect();
        let up = in_cond
            .iter()
            .max_by(|a, b| a.total_n.partial_cmp(&b.total_n).unwrap());
        let down = in_cond
            .iter()
            .min_by(|a, b| a.total_n.partial_cmp(&b.total_n).unwrap());
        for (tag, k) in [("up", up), ("down", down)] {
            if let Some(k) = k {
                if k.total_n == 0.0 {
                    continue;
                }
                let mut u = (*k).clone();
                u.label = format!("{cond} / unsymmetrical, largest {tag} load");
                u.clause = "25.427(b)".into();
                u.side_loaded_n = 0.5 * k.total_n;
                u.side_opposite_n = 0.8 * 0.5 * k.total_n;
                unsym.push(u);
            }
        }
    }
    cases.extend(unsym);
    let mut issues = vec![Issue {
        severity: Severity::Warning,
        path: "tail".into(),
        message: "25.331(c) pitch manoeuvres, the dynamic gust of 25.341, 25.427(a), (c) and the yaw manoeuvre of 25.351 are not modelled".into(),
        action: "Treat the gust-case tail loads as preliminary; use a dynamic analysis for compliance.".into(),
    }];
    if let Some(vt) = c.surfaces.iter().find(|s| s.kind == SurfaceKind::Vtail) {
        let conds = crate::loading::conditions(c);
        let alt_ft = crate::units::m_to_ft(c.speeds.design_altitude_m);
        let uref = crate::vn25::uref_fps(0.0).max(crate::vn25::uref_fps(alt_ft));
        crate::tail::vertical_gust_cases(
            c,
            vt,
            &conds,
            (c.speeds.vc_eas_ms, uref),
            (c.speeds.vd_eas_ms, 0.5 * uref),
            "23.443(c) formula with the 25.341(a)(5) reference gust velocity (preliminary, rigid quasi-static)",
            &mut cases,
            &mut issues,
        );
    }
    Ok(TailLoads {
        cases,
        assumptions: vec![
            "Loads are limit loads, positive up; the unsymmetrical cases give the load on the more heavily loaded side as the full tail load and 80 % on the other (25.427(b): 100 % of the maximum loading on one side).".into(),
            "The balancing loads come from the wing-load cases (no pitching acceleration).".into(),
        ],
        issues,
    })
}
