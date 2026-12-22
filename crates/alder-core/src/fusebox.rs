//! Fuselage section margins of `alder box`: a thin elliptical skin with evenly spaced stringers,
//! loaded by the cases of [`crate::fuselage`] at the stations of `[fuselage_box]`.
//!
//! **Preliminary sizing, not substantiation.** The stringers are smeared into the skin,
//! `t_e = t + n A_s / P` (P the perimeter). Bending about either axis gives `M c / I` with
//! `I = ∮ z^2 t_e ds`; the vertical and lateral cases are separate, as in the fuselage loads. The
//! shear flow of a force is `V Q / I` (largest at the neutral axis) plus `T / (2 A)` from torsion,
//! added in magnitude. With a pressurised cabin every flight case is run without pressure and with
//! the maximum relief valve setting (14 CFR 23.365(a), 25.365(a)): end stress `p A / (P t_e)` and hoop
//! stress `p R / t` with R the larger half-dimension, and the pressure alone at 1.33 or 1.67 times the
//! setting (23.365(d), 25.365(d)) is checked for hoop and end stress. Skin panels and stringers use
//! the same formulas as the wing box, with flat panels of one stringer pitch by one frame pitch:
//! curvature is not credited, which is on the safe side for buckling.
//!
//! Not modelled: cut-outs, frames and bulkheads, floors, local loads, post-buckled skin, fatigue.

use crate::contract::{Contract, FuselageBox, FuselageBoxStation, Issue, Severity};
use crate::fuselage::{section_at, FuselageLoads};
use crate::wingbox::{
    allowables, apply_special, column_stress, crippling_stress, finish, issue, johnson_euler,
    k_compression, k_shear, margin, plate_elastic, reduce, special_note, Allowables, BoxCheck,
    BoxResult, SectionMargins,
};
use std::f64::consts::PI;

const N: usize = 720;

/// Geometry of one station's smeared thin-walled section.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// Half width and half height, m.
    pub a: f64,
    pub b: f64,
    pub perimeter: f64,
    /// Smeared thickness, m.
    pub te: f64,
    /// Second moments about the horizontal (vertical loads) and vertical (lateral loads) axes, m4.
    pub iy: f64,
    pub iz: f64,
    /// First moments of the quarter section for the largest shear flows, m3.
    pub qy: f64,
    pub qz: f64,
}

impl Ring {
    pub fn new(width: f64, height: f64, t_skin: f64, stringers: u32, a_s: f64) -> Ring {
        let (a, b) = (0.5 * width, 0.5 * height);
        let dth = 2.0 * PI / N as f64;
        let ds = |th: f64| (a * th.sin()).hypot(b * th.cos()) * dth;
        let mid = |k: usize| (k as f64 + 0.5) * dth;
        let perimeter: f64 = (0..N).map(|k| ds(mid(k))).sum();
        let te = t_skin + f64::from(stringers) * a_s / perimeter;
        let (mut iy, mut iz, mut qy, mut qz) = (0.0, 0.0, 0.0, 0.0);
        for k in 0..N {
            let th = mid(k);
            let (y, z) = (a * th.cos(), b * th.sin());
            iy += z * z * te * ds(th);
            iz += y * y * te * ds(th);
            if k < N / 4 {
                qy += z * te * ds(th);
                qz += y * te * ds(th);
            }
        }
        Ring {
            a,
            b,
            perimeter,
            te,
            iy,
            iz,
            qy,
            qz,
        }
    }
}

/// Limit load state at one station.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub case: String,
    /// True for the lateral (fin load) cases.
    pub lateral: bool,
    pub bending_nm: f64,
    pub shear_n: f64,
    pub torsion_nm: f64,
    /// Axial compression from the emergency landing, N.
    pub compression_n: f64,
    /// Cabin pressure acting with the case, Pa (0 without).
    pub pressure_pa: f64,
}

struct Mats {
    skin: Allowables,
    stringer: Allowables,
}

fn checks(st: &FuselageBoxStation, r: &Ring, m: &Mats, s: &State, ult: f64) -> Vec<BoxCheck> {
    let mut out = Vec::new();
    let mut push =
        |element: &str, check: &str, mode: &str, applied: f64, allow: f64, f: f64, method: &str| {
            out.push(BoxCheck {
                element: element.to_string(),
                check: check.to_string(),
                mode: mode.to_string(),
                applied_pa: applied.abs(),
                allowable_pa: allow,
                margin: f,
                case: s.case.clone(),
                method: method.to_string(),
            })
        };
    let (c, i, q_stat) = if s.lateral {
        (r.a, r.iz, r.qz)
    } else {
        (r.b, r.iy, r.qy)
    };
    let sig_b = s.bending_nm.abs() * c / i;
    let area = PI * r.a * r.b;
    let sig_end = s.pressure_pa * area / (r.perimeter * r.te);
    let sig_ax = s.compression_n / (r.perimeter * r.te);
    let tension = sig_b + sig_end - sig_ax;
    let compression = (sig_b + sig_ax - sig_end).max(0.0);
    let q = s.shear_n.abs() * q_stat / i + s.torsion_nm.abs() / (2.0 * area);
    let t = st.skin_thickness_m;
    let pitch = r.perimeter / f64::from(st.stringers);
    let frame = st.frame_pitch_m;
    let str_ = &st.stringer;

    if tension > 0.0 {
        for (el, al) in [("skin", &m.skin), ("stringer", &m.stringer)] {
            push(
                el,
                "tension ultimate",
                "tension",
                tension * ult,
                al.ftu,
                margin(al.ftu, tension * ult),
                "sigma = M c / I plus the pressure end stress; against Ftu",
            );
            push(
                el,
                "tension yield at limit",
                "tension",
                tension,
                al.fty,
                margin(al.fty, tension),
                "the same at limit load against the yield strength",
            );
        }
    }
    if s.pressure_pa > 0.0 {
        let hoop = s.pressure_pa * r.a.max(r.b) / t;
        push(
            "skin",
            "hoop tension",
            "tension",
            hoop * ult,
            m.skin.ftu,
            margin(m.skin.ftu, hoop * ult),
            "sigma = p R / t with R the larger half-dimension; against Ftu",
        );
    }
    let sc = compression * ult;
    let tau = q * ult / t;
    let k_c = k_compression(frame, pitch);
    let s_cr = johnson_euler(
        plate_elastic(k_c, m.skin.e, m.skin.nu, t, pitch),
        m.skin.fcy,
    );
    let k_s = k_shear(frame, pitch);
    let t_cr = johnson_euler(
        plate_elastic(k_s, m.skin.e, m.skin.nu, t, pitch.min(frame)),
        m.skin.fsy,
    );
    push(
        "skin",
        "shear strength",
        "shear",
        tau,
        m.skin.fsu,
        margin(m.skin.fsu, tau),
        "tau = (V Q / I + T / (2 A)) / t; against Fsu",
    );
    push("skin", "shear buckling", "shear", tau, t_cr, margin(t_cr, tau), "flat simply supported panel (stringer pitch by frame pitch), ks = 5.34 + 4 (b/a)^2, Johnson-Euler cutoff; curvature not credited");
    if sc > 0.0 {
        push("skin", "compression buckling", "compression", sc, s_cr, margin(s_cr, sc), "flat simply supported panel, k = min_m (m b/a + a/(m b))^2, Johnson-Euler cutoff; curvature not credited");
        let (rc, rs) = (sc / s_cr, tau / t_cr);
        let f = 2.0 / (rc + (rc * rc + 4.0 * rs * rs).sqrt()) - 1.0;
        push(
            "skin",
            "compression + shear interaction",
            "compression",
            sc,
            s_cr,
            f,
            "R_c + R_s^2 = 1 (NACA TN 3781 eq. 55)",
        );
        push(
            "stringer",
            "compression ultimate",
            "compression",
            sc,
            m.stringer.fcy,
            margin(m.stringer.fcy, sc),
            "stringer at the skin stress, against Fcy",
        );
        let (f_cc, _) = crippling_stress(str_, m.stringer.e, m.stringer.fcy);
        push(
            "stringer",
            "crippling",
            "compression",
            sc,
            f_cc,
            margin(f_cc, sc),
            "Gerard crippling (NACA TN 3784), capped at 0.75 F_cy",
        );
        if let Some(rho) = str_.radius_of_gyration_m {
            let f_col = column_stress(
                m.stringer.e,
                f_cc.min(m.stringer.fcy),
                frame,
                rho,
                st.end_fixity.unwrap_or(1.0),
            );
            push("stringer", "column buckling", "compression", sc, f_col, margin(f_col, sc), "column between frames, Euler with Johnson's 2.0 parabola (NASA TM X-73306, Fig. C1.3.2-3)");
        }
    }
    out
}

/// Width and height of a station: given on the station, or interpolated from `fuselage.stations`.
pub fn size_at(c: &Contract, st: &FuselageBoxStation) -> Option<(f64, f64)> {
    if let (Some(w), Some(h)) = (st.width_m, st.height_m) {
        return Some((w, h));
    }
    let f = c.fuselage.as_ref()?;
    let v = &f.stations;
    let k = v
        .windows(2)
        .find(|p| p[0].x_m <= st.x_m && st.x_m <= p[1].x_m)?;
    let u = if k[1].x_m > k[0].x_m {
        (st.x_m - k[0].x_m) / (k[1].x_m - k[0].x_m)
    } else {
        0.0
    };
    let l = |p: f64, q: f64| p + u * (q - p);
    Some((
        st.width_m.unwrap_or_else(|| l(k[0].width_m, k[1].width_m)),
        st.height_m
            .unwrap_or_else(|| l(k[0].height_m, k[1].height_m)),
    ))
}

/// The limit states of a station: every fuselage case (and with cabin pressure), the pressure alone
/// and the emergency-landing compression.
fn states(f: &FuselageLoads, x: f64) -> Vec<State> {
    let dp = f.pressure_delta_p_pa.unwrap_or(0.0);
    let mut out = Vec::new();
    for k in &f.cases {
        // The diagram is stepped: take the larger value on either side of the station.
        let (p, q) = (
            section_at(&k.loads, x - 1e-6),
            section_at(&k.loads, x + 1e-6),
        );
        let big = |a: f64, b: f64| if a.abs() >= b.abs() { a } else { b };
        let mut s = State {
            case: k.label.clone(),
            lateral: k.plane == "lateral",
            bending_nm: big(p.bending_nm, q.bending_nm),
            shear_n: big(p.shear_n, q.shear_n),
            torsion_nm: big(p.torsion_nm, q.torsion_nm),
            compression_n: 0.0,
            pressure_pa: 0.0,
        };
        out.push(s.clone());
        if dp > 0.0 {
            s.case = format!("{} + cabin pressure", k.label);
            s.pressure_pa = dp;
            out.push(s);
        }
    }
    let still = |case: String, compression_n: f64, pressure_pa: f64| State {
        case,
        lateral: false,
        bending_nm: 0.0,
        shear_n: 0.0,
        torsion_nm: 0.0,
        compression_n,
        pressure_pa,
    };
    if dp > 0.0 {
        out.push(still(
            format!(
                "pressure alone, {} x relief ({})",
                f.pressure_factor, f.pressure_clause
            ),
            0.0,
            f.pressure_factor * dp,
        ));
    }
    if let Some(p) = f
        .crash_axial
        .windows(2)
        .find(|p| p[0].0 <= x && x <= p[1].0)
    {
        let n = p[0].1.max(p[1].1);
        if n > 0.0 {
            // Ultimate inertia loads: divide so the ultimate checks see the printed value.
            out.push(still(
                "emergency landing, forward (ultimate)".into(),
                n / f.ultimate_factor,
                0.0,
            ));
        }
    }
    out
}

/// Margins of the fuselage stations of `[fuselage_box]`.
pub fn compute(c: &Contract, b: &FuselageBox, f: &FuselageLoads) -> Result<BoxResult, Vec<Issue>> {
    let path = "fuselage_box";
    let mats = c
        .structure
        .as_ref()
        .map(|s| &s.materials[..])
        .unwrap_or(&[]);
    let find = |n: &str| mats.iter().find(|m| m.name == n);
    let (Some(sm), Some(tm)) = (find(&b.skin_material), find(&b.stringer_material)) else {
        return Err(vec![issue(
            Severity::Error,
            path,
            "a box material is not in [structure].materials",
            "Add the materials with sourced allowables, or fix the names.",
        )]);
    };
    let mut notes = Vec::new();
    let m = Mats {
        skin: allowables(sm, &mut notes),
        stringer: allowables(tm, &mut notes),
    };
    let ult = f.ultimate_factor;
    let mut sections = Vec::new();
    for st in &b.stations {
        let Some((w, h)) = size_at(c, st) else {
            return Err(vec![issue(
                Severity::Error,
                &format!("{path}.stations"),
                format!("no section size at x = {} m", st.x_m),
                "Give width_m and height_m, or fuselage.stations that span this x.",
            )]);
        };
        let ring = Ring::new(w, h, st.skin_thickness_m, st.stringers, st.stringer.area_m2);
        let best = reduce(
            states(f, st.x_m)
                .iter()
                .flat_map(|s| checks(st, &ring, &m, s, ult))
                .map(|mut ck| {
                    apply_special(&mut ck, None, &c.special_factors);
                    ck
                }),
        );
        let len = (f.x_tail_m - f.x_nose_m).max(1e-9);
        sections.push(SectionMargins::new(
            (st.x_m - f.x_nose_m) / len,
            st.x_m,
            best,
        ));
    }
    let mut assumptions = vec![
        "PRELIMINARY SIZING, not a stress analysis: thin elliptical shell with the stringers smeared into the skin thickness, engineer's bending theory and Bredt-Batho torsion.".to_string(),
        "Skin panels are flat plates of one stringer pitch by one frame pitch (curvature not credited, which is conservative for buckling); no post-buckling credit.".to_string(),
        "With cabin pressure every flight case is run without and with the relief valve setting (23.365(a), 25.365(a)); the pressure alone is factored by 23.365(d) or 25.365(d) and then by the ultimate factor. Hoop stress is carried by the skin alone, at the larger half-dimension.".to_string(),
        "The emergency-landing forward axial force of the fuselage loads is applied as a uniform compression.".to_string(),
        "Not modelled: cut-outs and their reinforcement, frames, bulkheads, floors, local loads, fatigue and damage tolerance.".to_string(),
    ];
    assumptions.extend(special_note(c));
    Ok(finish("fuselage", path, ult, sections, assumptions, notes))
}
