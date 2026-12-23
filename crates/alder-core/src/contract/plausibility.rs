//! Checks against values that cannot be physical: not a number, infinite, absurdly large,
//! the wrong sign, or so far out of scale that the unit must be wrong. They run after the rules of
//! [`super::validate`] and never change a result for a contract that passes them.

use super::types::*;
use super::validate::{Issue, Severity};
use crate::input;

fn issue(path: String, message: String, action: String) -> Issue {
    Issue {
        severity: Severity::Error,
        path,
        message,
        action,
    }
}

struct P(Vec<Issue>);

impl P {
    /// `x` must lie in `lo..=hi`; `lo_open` excludes `lo` itself. A value that is not finite is
    /// left to the whole-file check.
    fn range(&mut self, path: String, x: f64, lo: f64, hi: f64, lo_open: bool, fix: &str) {
        if x.is_finite() && (x < lo || x > hi || (lo_open && x == lo)) {
            let from = if lo_open { "above " } else { "" };
            self.0.push(issue(
                path,
                format!("{x} is outside {from}{lo} to {hi}"),
                fix.to_string(),
            ));
        }
    }
    fn opt(&mut self, path: String, x: Option<f64>, lo: f64, hi: f64, lo_open: bool, fix: &str) {
        if let Some(x) = x {
            self.range(path, x, lo, hi, lo_open, fix);
        }
    }
    fn positive(&mut self, path: String, x: Option<f64>, hi: f64, fix: &str) {
        self.opt(path, x, 0.0, hi, true, fix);
    }
    fn count(&mut self, path: String, n: u32, hi: u32) {
        if n > hi {
            self.0.push(issue(
                path,
                format!("{n} is more than {hi}"),
                "Check the count; a value this large is not physical.".into(),
            ));
        }
    }
}

/// Largest distance from the frame origin accepted for a point, m. Positions in millimetres or
/// inches of any airframe larger than a model exceed it.
const POSITION_LIMIT_M: f64 = 1000.0;

pub(super) fn check(c: &Contract, found: &[Issue]) -> Vec<Issue> {
    let mut p = P(Vec::new());

    const KG: &str = "Give the mass in kg.";
    p.range(
        "aircraft.mtow_kg".into(),
        c.aircraft.mtow_kg,
        0.0,
        2e6,
        false,
        KG,
    );
    if !c.mass.items.is_empty() && c.mass.items.iter().all(|m| m.mass_kg == 0.0) {
        p.0.push(issue(
            "mass.items".into(),
            "every item has zero mass".into(),
            "Give the item masses in kg; loads cannot be computed without them.".into(),
        ));
    }

    for (i, s) in c.surfaces.iter().enumerate() {
        let q = format!("surfaces[{i}]");
        p.range(
            format!("{q}.span_m"),
            s.span_m,
            0.0,
            200.0,
            false,
            "Give the span in m, not mm or ft.",
        );
        p.range(
            format!("{q}.area_m2"),
            s.area_m2,
            0.0,
            5000.0,
            false,
            "Give the area in m2.",
        );
        if s.span_m > 0.0 && s.span_m <= 200.0 && s.area_m2 > 0.0 && s.area_m2 <= 5000.0 {
            let ar = s.span_m * s.span_m / s.area_m2;
            if !(0.1..=100.0).contains(&ar) {
                p.0.push(issue(
                    format!("{q}.area_m2"),
                    format!("with span_m it gives an aspect ratio of {ar:.3}, outside 0.1 to 100"),
                    "Check that span_m is in m and area_m2 in m2.".into(),
                ));
            }
        }
        p.range(
            format!("{q}.dihedral_deg"),
            s.dihedral_deg,
            -90.0,
            90.0,
            false,
            "Give the dihedral in degrees.",
        );
        p.range(
            format!("{q}.incidence_deg"),
            s.incidence_deg,
            -45.0,
            45.0,
            false,
            "Give the incidence in degrees.",
        );
        p.positive(
            format!("{q}.thickness_ratio"),
            s.thickness_ratio,
            0.5,
            "Give thickness over chord as a fraction, e.g. 0.12, not percent.",
        );
        for (f, x) in [
            ("fin_above_m2", s.fin_above_m2),
            ("fin_below_m2", s.fin_below_m2),
        ] {
            p.opt(
                format!("{q}.{f}"),
                x,
                0.0,
                5000.0,
                false,
                "Give the area in m2.",
            );
        }
    }

    if let Some(f) = &c.fuselage {
        for (field, x, hi) in [
            ("length_m", f.length_m, 200.0),
            ("max_width_m", f.max_width_m, 30.0),
            ("max_height_m", f.max_height_m, 30.0),
        ] {
            p.range(
                format!("fuselage.{field}"),
                x,
                0.0,
                hi,
                false,
                "Give the size in m, not mm.",
            );
        }
        for (k, s) in f.stations.iter().enumerate() {
            for (field, x) in [("width_m", s.width_m), ("height_m", s.height_m)] {
                p.range(
                    format!("fuselage.stations[{k}].{field}"),
                    x,
                    0.0,
                    30.0,
                    false,
                    "Give the section size in m, zero or more.",
                );
            }
        }
    }

    let s = &c.speeds;
    const MS: &str = "Give the equivalent airspeed in m/s.";
    for (f, x) in [
        ("vs0_eas_ms", s.vs0_eas_ms),
        ("vb_eas_ms", s.vb_eas_ms),
        ("vf_eas_ms", s.vf_eas_ms),
        ("vg_eas_ms", s.vg_eas_ms),
        ("vd_eas_ms", Some(s.vd_eas_ms)),
    ] {
        p.positive(format!("speeds.{f}"), x, 1500.0, MS);
    }

    if let Some(a) = &c.aero {
        p.positive(
            "aero.cl_max_neg".into(),
            a.cl_max_neg,
            10.0,
            "Give the size of the negative maximum lift coefficient as a positive number, e.g. 1.0.",
        );
        for (f, x) in [
            ("cl_max_clean", Some(a.cl_max_clean)),
            ("cl_max_takeoff", a.cl_max_takeoff),
            ("cl_max_landing", a.cl_max_landing),
        ] {
            p.positive(
                format!("aero.{f}"),
                x,
                10.0,
                "Give the maximum lift coefficient, typically 1 to 3.",
            );
        }
        for (f, x) in [("cd0", a.cd0), ("k1", a.k1)] {
            p.opt(
                format!("aero.{f}"),
                x,
                0.0,
                10.0,
                false,
                "Give the drag polar coefficient, zero or more.",
            );
        }
        p.opt(
            "aero.cm0".into(),
            a.cm0,
            -2.0,
            2.0,
            false,
            "Give the zero-lift pitching-moment coefficient.",
        );
    }
    p.opt(
        "directional.wing_effective_dihedral_deg".into(),
        c.directional
            .as_ref()
            .and_then(|d| d.wing_effective_dihedral_deg),
        -45.0,
        45.0,
        false,
        "Give the effective dihedral in degrees.",
    );

    for (i, e) in c.propulsion.iter().enumerate() {
        let q = format!("propulsion[{i}]");
        p.positive(
            format!("{q}.power_w"),
            e.power_w,
            1e9,
            "Give the shaft power in W.",
        );
        p.opt(
            format!("{q}.thrust_n"),
            e.thrust_n,
            0.0,
            1e8,
            false,
            "Give the thrust in N, zero or more.",
        );
        p.positive(
            format!("{q}.prop_diameter_m"),
            e.prop_diameter_m,
            30.0,
            "Give the propeller diameter in m.",
        );
        p.opt(
            format!("{q}.flap_area_in_slipstream_m2"),
            e.flap_area_in_slipstream_m2,
            0.0,
            5000.0,
            false,
            "Give the area in m2.",
        );
        if let Some(n) = e.propeller_blades {
            p.count(format!("{q}.propeller_blades"), n, 100);
        }
    }
    if let Some(g) = &c.gear {
        for (i, l) in g.legs.iter().enumerate() {
            let q = format!("gear.legs[{i}]");
            p.range(
                format!("{q}.stroke_m"),
                l.stroke_m,
                0.0,
                10.0,
                true,
                "Give the shock absorber stroke in m.",
            );
            p.positive(
                format!("{q}.unsprung_mass_kg"),
                l.unsprung_mass_kg,
                c.aircraft.mtow_kg,
                "Give the unsprung mass of the leg in kg, or leave it out.",
            );
            if let Some(n) = l.wheels {
                p.count(format!("{q}.wheels"), n, 64);
            }
        }
    }
    if let Some(st) = &c.structure {
        for (i, m) in st.materials.iter().enumerate() {
            let q = format!("structure.materials[{i}]");
            p.opt(
                format!("{q}.poisson"),
                Some(m.poisson),
                0.0,
                0.5,
                false,
                "Give Poisson's ratio, about 0.3 for metals.",
            );
            p.positive(
                format!("{q}.density_kgm3"),
                Some(m.density_kgm3),
                30_000.0,
                "Give the density in kg/m3.",
            );
        }
    }
    for (i, s) in c.control_surfaces.iter().enumerate() {
        p.count(format!("control_surfaces[{i}].count"), s.count, 100);
    }
    if let Some(b) = &c.fuselage_box {
        for (i, s) in b.stations.iter().enumerate() {
            let q = format!("fuselage_box.stations[{i}]");
            p.count(format!("{q}.stringers"), s.stringers, 10_000);
        }
    }

    if let Some(e) = &c.mass.envelope {
        for (side, points) in [("forward", &e.forward), ("aft", &e.aft)] {
            for (k, q) in points.iter().enumerate() {
                p.positive(
                    format!("mass.envelope.{side}[{k}].mass_kg"),
                    Some(q.mass_kg),
                    2e6,
                    KG,
                );
            }
        }
    }

    // Every number in the file.
    if let Ok(v) = toml::Value::try_from(c) {
        input::walk(&v, "", &mut |path, x| {
            let key = path.rsplit('.').next().unwrap_or(path);
            let key = key.split('[').next().unwrap_or(key);
            let point = matches!(key, "position_m" | "root_le_m" | "cg_m" | "x_m");
            if let Some(why) = input::unusable(x) {
                p.0.push(issue(
                    path.to_string(),
                    why,
                    format!("Give {path} as a finite number in the unit of its name."),
                ));
            } else if point && x.abs() > POSITION_LIMIT_M {
                p.0.push(issue(
                    path.to_string(),
                    format!("{x} m is more than {POSITION_LIMIT_M} m from the frame origin"),
                    "Give positions in metres, not mm or inches.".into(),
                ));
            }
        });
    }

    // One error per field: the rule that already names it says more.
    p.0.retain(|i| !found.iter().any(|f| f.path == i.path));
    p.0
}
