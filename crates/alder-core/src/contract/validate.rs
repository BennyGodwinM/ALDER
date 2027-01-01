//! Validator. Every issue names the field path and the next action.

use super::types::*;
use crate::gear_drop::curve_load;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Warning,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    pub path: String,
    pub message: String,
    /// What the user should do next.
    pub action: String,
}

struct V(Vec<Issue>);

impl V {
    fn err(
        &mut self,
        path: impl Into<String>,
        message: impl Into<String>,
        action: impl Into<String>,
    ) {
        self.0.push(Issue {
            severity: Severity::Error,
            path: path.into(),
            message: message.into(),
            action: action.into(),
        });
    }
    fn warn(
        &mut self,
        path: impl Into<String>,
        message: impl Into<String>,
        action: impl Into<String>,
    ) {
        self.0.push(Issue {
            severity: Severity::Warning,
            path: path.into(),
            message: message.into(),
            action: action.into(),
        });
    }
    /// Reject NaN, infinities and non-positive values.
    fn pos(&mut self, path: &str, x: f64, unit: &str) {
        if !(x.is_finite() && x > 0.0) {
            self.err(
                path,
                format!("must be a finite number greater than 0 {unit}, got {x}"),
                format!("Set {path} to a positive value in {unit}."),
            );
        }
    }
    fn finite3(&mut self, path: &str, p: [f64; 3]) {
        if p.iter().any(|v| !v.is_finite()) {
            self.err(
                path,
                "position has a non-finite component",
                format!("Give {path} as three finite numbers [x, y, z] in metres."),
            );
        }
    }
}

fn major(v: &str) -> Option<&str> {
    v.split('.').next()
}

/// Ranges of the cabin pressure, emergency landing, truss and failure-condition inputs.
fn special_checks(c: &Contract, v: &mut V) {
    let non_negative = |path: String, x: f64, v: &mut V| {
        if !(x.is_finite() && x >= 0.0) {
            v.err(
                path,
                "must be zero or positive",
                "Check the value and its unit.",
            );
        }
    };
    if let Some(p) = &c.cabin_pressure {
        for (name, x) in [
            ("operating_delta_p_pa", p.operating_delta_p_pa),
            ("landing_delta_p_pa", p.landing_delta_p_pa),
        ] {
            if let Some(x) = x {
                non_negative(format!("cabin_pressure.{name}"), x, v);
            }
        }
        for (k, e) in p.external.iter().enumerate() {
            let values = [e.x_m, e.min_pa, e.max_pa, e.one_g_pa.unwrap_or(0.0)];
            if values.iter().any(|x| !x.is_finite()) || e.min_pa > e.max_pa {
                v.err(
                    format!("cabin_pressure.external[{k}]"),
                    "needs finite values with min_pa not above max_pa",
                    "Pressures are relative to ambient; suction is negative.",
                );
            }
        }
        for (k, q) in p.partitions.iter().enumerate() {
            v.pos(
                &format!("cabin_pressure.partitions[{k}].area_m2"),
                q.area_m2,
                "m2",
            );
            if let Some(x) = q.delta_p_pa {
                non_negative(format!("cabin_pressure.partitions[{k}].delta_p_pa"), x, v);
            }
        }
    }
    if let Some(e) = &c.emergency_landing {
        if let Some(x) = e.turnover_contact_m {
            v.finite3("emergency_landing.turnover_contact_m", x);
        }
        for (field, names) in [
            ("fuselage_engines", &e.fuselage_engines),
            ("engines_aft_of_cabin", &e.engines_aft_of_cabin),
        ] {
            for n in names {
                if !c.propulsion.iter().any(|p| &p.name == n) {
                    v.err(
                        format!("emergency_landing.{field}"),
                        format!("no [[propulsion]] entry named '{n}'"),
                        "Use the engine names of [[propulsion]].",
                    );
                }
            }
        }
        for n in &e.frequently_removed {
            if !c.mass.items.iter().any(|i| &i.name == n) {
                v.err(
                    "emergency_landing.frequently_removed",
                    format!("no mass item named '{n}'"),
                    "Use the names of [[mass.items]].",
                );
            }
        }
    }
    if let Some(f) = &c.forward_surface {
        let find = |name: &str| c.surfaces.iter().find(|s| s.name == name);
        match find(&f.surface).map(|s| s.kind) {
            Some(SurfaceKind::Canard) => {
                if !c.surfaces.iter().any(|s| s.kind == SurfaceKind::Wing) {
                    v.err(
                        "forward_surface",
                        "a canard needs an aft wing in [[surfaces]]",
                        "Add the wing.",
                    );
                }
            }
            Some(SurfaceKind::Wing) => {
                if c.surfaces
                    .iter()
                    .filter(|s| s.kind == SurfaceKind::Wing)
                    .count()
                    < 2
                {
                    v.err(
                        "forward_surface.surface",
                        "a tandem arrangement needs two wing surfaces",
                        "Add the second wing, or name a canard surface.",
                    );
                }
            }
            _ => v.err(
                "forward_surface.surface",
                format!("'{}' is not a canard or wing surface", f.surface),
                "Name a canard or wing in [[surfaces]].",
            ),
        }
        v.pos(
            "forward_surface.lift_slope_per_rad",
            f.lift_slope_per_rad,
            "per radian",
        );
        v.pos(
            "forward_surface.aft_lift_slope_per_rad",
            f.aft_lift_slope_per_rad,
            "per radian",
        );
        if !(0.0..1.0).contains(&f.downwash_gradient_aft) {
            v.err(
                "forward_surface.downwash_gradient_aft",
                "must be from 0 to below 1",
                "Give d(epsilon)/d(alpha) at the aft wing.",
            );
        }
        if let Some(u) = f.upwash_gradient_forward {
            if !(u.is_finite() && u >= 0.0) {
                v.err(
                    "forward_surface.upwash_gradient_forward",
                    "must be zero or more",
                    "Give the upwash gradient, or leave it out.",
                );
            }
        }
        if f.data_source.trim().is_empty() {
            v.err(
                "forward_surface.data_source",
                "must say where the data come from",
                "Name the wind-tunnel, CFD or flight-test report.",
            );
        }
        if let Some(p) = &f.pitch_control {
            if find(&p.surface).is_none() {
                v.err(
                    "forward_surface.pitch_control.surface",
                    format!("no surface named '{}'", p.surface),
                    "Name the forward surface or the aft wing.",
                );
            }
            v.pos(
                "forward_surface.pitch_control.cl_delta_per_rad",
                p.cl_delta_per_rad,
                "per radian",
            );
            v.pos(
                "forward_surface.pitch_control.nose_up_deg",
                p.nose_up_deg,
                "degrees",
            );
            v.pos(
                "forward_surface.pitch_control.nose_down_deg",
                p.nose_down_deg,
                "degrees",
            );
        }
    }
    for (i, m) in c.flick_manoeuvres.iter().enumerate() {
        let p = format!("flick_manoeuvres[{i}]");
        v.pos(&format!("{p}.v_eas_ms"), m.v_eas_ms, "m/s");
        let loads = [
            m.n,
            m.wing_left_n,
            m.wing_right_n,
            m.htail_left_n,
            m.htail_right_n,
        ];
        if loads.iter().any(|x| !x.is_finite()) {
            v.err(
                p.clone(),
                "has a non-finite load or load factor",
                "Give numbers.",
            );
        }
        if m.source.trim().is_empty() {
            v.err(
                format!("{p}.source"),
                "must say where the loads come from",
                "Name the flight-test report or analysis.",
            );
        }
    }
    if let Some(t) = &c.rear_lift_truss {
        let fr = [t.front_spar_frac, t.rear_spar_frac];
        if !(fr.iter().all(|x| (0.0..=1.0).contains(x)) && t.front_spar_frac < t.rear_spar_frac) {
            v.err(
                "rear_lift_truss",
                "spar fractions must lie between 0 and 1 with the front spar ahead of the rear",
                "Give front_spar_frac and rear_spar_frac as fractions of chord.",
            );
        }
        v.pos("rear_lift_truss.attach_y_m", t.attach_y_m, "m");
        v.finite3("rear_lift_truss.strut_lower_m", t.strut_lower_m);
        if t.attach_y_m <= t.strut_lower_m[1].abs() {
            v.err(
                "rear_lift_truss.attach_y_m",
                "must be outboard of the strut's lower end",
                "Check attach_y_m and strut_lower_m.",
            );
        }
    }
    if let Some(d) = c.damage_tolerance.as_ref().and_then(|d| d.discrete_source) {
        if !(d.n_pos.is_finite() && d.n_neg.is_finite() && d.n_neg <= d.n_pos) {
            v.err(
                "damage_tolerance.discrete_source",
                "needs finite load factors with n_neg not above n_pos",
                "Give the load factors expected after the damage.",
            );
        }
    }
    for (k, f) in c.failure_conditions.iter().enumerate() {
        let p = format!("failure_conditions[{k}]");
        if !(f.probability_per_fh > 0.0 && f.probability_per_fh <= 1.0) {
            v.err(
                format!("{p}.probability_per_fh"),
                "must be above 0 and at most 1",
                "Give Pj per flight hour.",
            );
        }
        if let Some(t) = f.time_in_condition_h {
            v.pos(&format!("{p}.time_in_condition_h"), t, "h");
        }
        for l in f.occurrence_loads.iter().chain(&f.continuation_loads) {
            if !l.limit.is_finite() {
                v.err(p.clone(), "load values must be finite", "Check the loads.");
            }
        }
    }
}

/// Checks of the hinge, tab, control system, secondary control and special device data.
/// Certification bases whose rules prescribe the 1.5 factor of safety (x.303).
fn civil_basis(b: CertBasis) -> bool {
    matches!(
        b,
        CertBasis::Far23
            | CertBasis::Cs23
            | CertBasis::AstmF3116
            | CertBasis::Far25
            | CertBasis::Cs25
    )
}

/// The factor of safety on limit loads (23.303, 25.303): `structure.ultimate_factor`, 1.5 without it,
/// and never below 1.5 for a civil certification basis.
pub fn factor_of_safety(c: &Contract) -> f64 {
    let f = c.structure.as_ref().map_or(1.5, |s| s.ultimate_factor);
    if civil_basis(c.aircraft.cert_basis) {
        f.max(1.5)
    } else {
        f
    }
}

/// Compressibility data, wing stiffness, thrust and the system data of 25.302.
fn validate_flight_effects(c: &Contract, v: &mut V) {
    let ascending =
        |x: &[f64]| x.iter().all(|a| a.is_finite()) && x.windows(2).all(|w| w[1] > w[0]);
    let positive = |x: &[f64]| x.iter().all(|a| a.is_finite() && *a > 0.0);
    if let Some(k) = &c.compressibility {
        let n = k.mach.len();
        if n == 0 || !ascending(&k.mach) || k.mach[0] < 0.0 || k.mach[n - 1] >= 1.0 {
            v.err(
                "compressibility.mach",
                "must be ascending Mach numbers from 0 to below 1",
                "List the Mach numbers of your data in ascending order; the method is subsonic.",
            );
        }
        for (name, x, needed) in [
            ("cl_alpha_per_rad", &k.cl_alpha_per_rad, true),
            ("cl_max_clean", &k.cl_max_clean, true),
            ("cl_max_neg", &k.cl_max_neg, false),
            ("ac_frac", &k.ac_frac, false),
            ("tail_cl_alpha_ratio", &k.tail_cl_alpha_ratio, false),
        ] {
            if (needed || !x.is_empty()) && (x.len() != n || !positive(x)) {
                v.err(
                    format!("compressibility.{name}"),
                    "needs one positive value for each Mach number",
                    "Give as many values as compressibility.mach.",
                );
            }
        }
        if !k.cm_ac.is_empty() && (k.cm_ac.len() != n || k.cm_ac.iter().any(|a| !a.is_finite())) {
            v.err(
                "compressibility.cm_ac",
                "needs one value for each Mach number",
                "Give as many values as compressibility.mach.",
            );
        }
    }
    if let Some(s) = &c.wing_stiffness {
        let n = s.eta.len();
        if n < 2 || !ascending(&s.eta) || s.eta[0].abs() > 1e-9 || (s.eta[n - 1] - 1.0).abs() > 1e-9
        {
            v.err(
                "wing_stiffness.eta",
                "must be ascending span fractions from 0 to 1",
                "Start at the centreline (0) and end at the tip (1).",
            );
        }
        for (name, x) in [("ei_nm2", &s.ei_nm2), ("gj_nm2", &s.gj_nm2)] {
            if x.len() != n || !positive(x) {
                v.err(
                    format!("wing_stiffness.{name}"),
                    "needs one positive value for each station",
                    "Give as many values as wing_stiffness.eta.",
                );
            }
        }
    }
    for (i, p) in c.propulsion.iter().enumerate() {
        if p.max_continuous_thrust_n
            .is_some_and(|t| !(t.is_finite() && t >= 0.0))
        {
            v.err(
                format!("propulsion[{i}].max_continuous_thrust_n"),
                "must be 0 or more",
                "Give the maximum continuous thrust in newton.",
            );
        }
    }
    for (i, l) in c.system_operative_loads.iter().enumerate() {
        if !l.limit.is_finite() {
            v.err(
                format!("system_operative_loads[{i}].limit"),
                "must be a finite number",
                "Give the limit load.",
            );
        }
    }
    for (i, f) in c.failure_conditions.iter().enumerate() {
        if f.qj_dispatch
            .is_some_and(|q| !(q.is_finite() && q > 0.0 && q <= 1.0))
        {
            v.err(
                format!("failure_conditions[{i}].qj_dispatch"),
                "must be a probability above 0 and at most 1",
                "Give the combined probability Qj.",
            );
        }
        if f.strength_ratio
            .is_some_and(|r| !(r.is_finite() && r > 0.0))
        {
            v.err(
                format!("failure_conditions[{i}].strength_ratio"),
                "must be above 0",
                "Give the factor between strength and the subpart C loads.",
            );
        }
    }
}

/// The flap settings, flap geometry, speed-control devices and reserve fuel.
fn validate_high_lift(c: &Contract, v: &mut V) {
    let finite = |v: &mut V, path: String, x: f64| {
        if !x.is_finite() {
            v.err(path, "must be a finite number", "Give a number.");
        }
    };
    let span = |v: &mut V, path: String, a: f64, b: f64| {
        if !(a.is_finite() && b.is_finite() && 0.0 <= a && a < b && b <= 1.0) {
            v.err(
                path,
                format!("eta_start {a} and eta_end {b} must satisfy 0 <= eta_start < eta_end <= 1"),
                "Give the span range as fractions of the wing semi-span.",
            );
        }
    };
    if let Some(h) = &c.high_lift {
        let mut names = std::collections::BTreeSet::new();
        for (i, f) in h.flap_settings.iter().enumerate() {
            let p = format!("high_lift.flap_settings[{i}]");
            if !names.insert(f.name.as_str()) {
                v.err(
                    format!("{p}.name"),
                    format!("'{}' is used twice", f.name),
                    "Give every flap setting and speed device its own name.",
                );
            }
            v.pos(&format!("{p}.v_design_eas_ms"), f.v_design_eas_ms, "m/s");
            v.pos(&format!("{p}.cl_max"), f.cl_max, "(dimensionless)");
            if !(f.delta_cl.is_finite() && f.delta_cl >= 0.0) {
                v.err(
                    format!("{p}.delta_cl"),
                    "must be zero or positive",
                    "Give the lift coefficient increment of the flaps.",
                );
            }
            finite(v, format!("{p}.cm_ac"), f.cm_ac);
            for (name, x, unit) in [
                ("v_operating_eas_ms", f.v_operating_eas_ms, "m/s"),
                ("cl_alpha_per_rad", f.cl_alpha_per_rad, "per rad"),
                ("cn_flap", f.cn_flap, "(dimensionless)"),
            ] {
                if let Some(x) = x {
                    v.pos(&format!("{p}.{name}"), x, unit);
                }
            }
            if f.cp_chord_frac.is_some_and(|x| !(0.0..=1.0).contains(&x)) {
                v.err(
                    format!("{p}.cp_chord_frac"),
                    "must be between 0 and 1",
                    "Give the centre of pressure as a fraction of the flap chord.",
                );
            }
        }
        if let Some(g) = &h.flap {
            span(v, "high_lift.flap".into(), g.eta_start, g.eta_end);
            v.pos("high_lift.flap.area_m2", g.area_m2, "m2");
            v.pos("high_lift.flap.chord_m", g.chord_m, "m");
            if let Some(x) = g.hinge_chord_frac {
                finite(v, "high_lift.flap.hinge_chord_frac".into(), x);
            }
            if let Some(x) = g.actuator_arm_m {
                v.pos("high_lift.flap.actuator_arm_m", x, "m");
            }
            if let Some([a, b]) = g.support_eta {
                if !(a.is_finite() && b.is_finite() && 0.0 <= a && a < b && b <= 1.0) {
                    v.err(
                        "high_lift.flap.support_eta",
                        "must be two increasing span fractions between 0 and 1",
                        "Give the inboard and outboard support positions.",
                    );
                }
            }
        }
        for (i, d) in h.speed_devices.iter().enumerate() {
            let p = format!("high_lift.speed_devices[{i}]");
            if !names.insert(d.name.as_str()) {
                v.err(
                    format!("{p}.name"),
                    format!("'{}' is used twice", d.name),
                    "Give every flap setting and speed device its own name.",
                );
            }
            v.pos(&format!("{p}.v_design_eas_ms"), d.v_design_eas_ms, "m/s");
            if let Some(x) = d.v_operating_eas_ms {
                v.pos(&format!("{p}.v_operating_eas_ms"), x, "m/s");
            }
            finite(v, format!("{p}.delta_cl"), d.delta_cl);
            finite(v, format!("{p}.cm_ac"), d.cm_ac);
            if let Some(x) = d.cl_alpha_per_rad {
                v.pos(&format!("{p}.cl_alpha_per_rad"), x, "per rad");
            }
            if d.downwash_gradient
                .is_some_and(|x| !(0.0..1.0).contains(&x))
            {
                v.err(
                    format!("{p}.downwash_gradient"),
                    "must be from 0 to less than 1",
                    "Give d(epsilon)/d(alpha) at the tail with the device extended.",
                );
            }
            if let Some(dir) = d.directional {
                for (name, x) in [
                    ("rudder_cl_delta_per_rad", dir.rudder_cl_delta_per_rad),
                    ("fin_cl_alpha_per_rad", dir.fin_cl_alpha_per_rad),
                    ("sideslip_per_deflection", dir.sideslip_per_deflection),
                ] {
                    if let Some(x) = x {
                        v.pos(&format!("{p}.directional.{name}"), x, "(positive)");
                    }
                }
                if dir
                    .yaw_damping_ratio
                    .is_some_and(|z| !(0.0..1.0).contains(&z))
                {
                    v.err(
                        format!("{p}.directional.yaw_damping_ratio"),
                        "must be from 0 to less than 1",
                        "Give the Dutch-roll damping ratio with the device extended.",
                    );
                }
            }
            span(v, p, d.eta_start, d.eta_end);
        }
    }
    for (name, x) in [
        ("speeds.mc", c.speeds.mc),
        ("speeds.md", c.speeds.md),
        (
            "speeds.upset_speed_increase_ms",
            c.speeds.upset_speed_increase_ms,
        ),
    ] {
        if let Some(x) = x {
            v.pos(name, x, "(positive)");
        }
    }
    if let (Some(mc), Some(md)) = (c.speeds.mc, c.speeds.md) {
        if md <= mc {
            v.err("speeds.md", "must exceed speeds.mc", "Check MC and MD.");
        }
    }
    if let Some(l) = &c.lower_load_factors {
        v.pos("lower_load_factors.n_pos", l.n_pos, "(load factor)");
        if l.n_neg.is_some_and(|n| !(n.is_finite() && n < 0.0)) {
            v.err(
                "lower_load_factors.n_neg",
                "must be a negative number",
                "Give the negative limit load factor with its sign.",
            );
        }
        if l.justification.trim().is_empty() {
            v.err(
                "lower_load_factors.justification",
                "is empty",
                "Name the design feature that prevents exceeding these values (23.337(c), 25.337(d)).",
            );
        }
    }
    if c.mass.fuel_steps > 9 {
        v.err(
            "mass.fuel_steps",
            "is above 9",
            "Use at most 9 intermediate fuel states.",
        );
    }
    let civil = civil_basis(c.aircraft.cert_basis);
    let variable_fuel = c
        .mass
        .items
        .iter()
        .any(|i| i.variable && i.group == MassGroup::Fuel);
    if civil && variable_fuel && c.mass.fuel_steps == 0 && c.mass.loadings.is_empty() {
        v.warn(
            "mass.fuel_steps",
            "only full and empty fuel are run; each fuel load from zero to maximum must be covered (23.343(a), 25.343(a))",
            "Set mass.fuel_steps (3 gives 25, 50 and 75 %) or declare partial-fuel mass.loadings.",
        );
    }
    if let Some(r) = &c.structural_reserve_fuel {
        if !(r.minutes.is_finite() && r.minutes > 0.0 && r.minutes <= 45.0) {
            v.err(
                "structural_reserve_fuel.minutes",
                "must be greater than 0 and at most 45 (23.343(c), 25.343(a))",
                "A structural reserve fuel may not exceed 45 minutes of fuel.",
            );
        }
        if r.items.is_empty() {
            v.err(
                "structural_reserve_fuel.items",
                "names no mass item",
                "Name the [[mass.items]] that hold the reserve fuel.",
            );
        }
        for name in &r.items {
            match c.mass.items.iter().find(|it| &it.name == name) {
                None => v.err(
                    "structural_reserve_fuel.items",
                    format!("no mass item named '{name}'"),
                    "Use the name of an entry in [[mass.items]].",
                ),
                Some(it) if it.group != MassGroup::Fuel || it.variable => v.err(
                    "structural_reserve_fuel.items",
                    format!("'{name}' must be a fuel item with variable = false"),
                    "Split the fuel into a fixed reserve item and variable usable fuel items.",
                ),
                Some(_) => {}
            }
        }
    }
}

fn validate_controls(c: &Contract, v: &mut V) {
    let finite = |v: &mut V, path: String, x: f64| {
        if !x.is_finite() {
            v.err(path, "must be a finite number", "Give a number.");
        }
    };
    for (i, cs) in c.control_surfaces.iter().enumerate() {
        let p = format!("control_surfaces[{i}]");
        if let Some(h) = &cs.hinge {
            for (n, x) in [
                ("ch0", Some(h.ch0)),
                ("ch_alpha_per_rad", Some(h.ch_alpha_per_rad)),
                ("ch_delta_per_rad", Some(h.ch_delta_per_rad)),
                ("cn0", Some(h.cn0)),
                ("cn_alpha_per_rad", h.cn_alpha_per_rad),
                ("cn_delta_per_rad", h.cn_delta_per_rad),
            ] {
                if let Some(x) = x {
                    finite(v, format!("{p}.hinge.{n}"), x);
                }
            }
            if h.cn_alpha_per_rad.is_some() != h.cn_delta_per_rad.is_some() {
                v.err(
                    format!("{p}.hinge"),
                    "cn_alpha_per_rad and cn_delta_per_rad go together",
                    "Give both for the surface normal force, or neither.",
                );
            }
            if let Some(t) = &h.trim_tab {
                finite(
                    v,
                    format!("{p}.hinge.trim_tab.ch_delta_per_rad"),
                    t.ch_delta_per_rad,
                );
                if let Some(x) = t.cn_delta_per_rad {
                    finite(v, format!("{p}.hinge.trim_tab.cn_delta_per_rad"), x);
                }
                v.pos(
                    &format!("{p}.hinge.trim_tab.max_deflection_deg"),
                    t.max_deflection_deg,
                    "degrees",
                );
            }
        }
        for (k, cd) in cs.conditions.iter().enumerate() {
            let q = format!("{p}.conditions[{k}]");
            v.pos(&format!("{q}.v_eas_ms"), cd.v_eas_ms, "m/s");
            finite(v, format!("{q}.alpha_deg"), cd.alpha_deg);
            finite(v, format!("{q}.delta_deg"), cd.delta_deg);
        }
        if !cs.conditions.is_empty() && cs.hinge.is_none() {
            v.warn(
                format!("{p}.conditions"),
                "conditions are given without [control_surfaces.hinge] data, so no load is computed",
                "Add the hinge-moment derivatives of this surface.",
            );
        }
        let Some(t) = &cs.tab else { continue };
        let q = format!("{p}.tab");
        if cs.kind != ControlKind::Tab {
            v.err(
                q.clone(),
                "tab data belong to a control surface of kind \"tab\"",
                "Set kind = \"tab\" or remove the table.",
            );
        }
        finite(v, format!("{q}.cn_delta_per_rad"), t.cn_delta_per_rad);
        finite(v, format!("{q}.cn0"), t.cn0);
        if let Some(x) = t.ch_delta_per_rad {
            finite(v, format!("{q}.ch_delta_per_rad"), x);
        }
        if let Some(x) = t.v_eas_ms {
            v.pos(&format!("{q}.v_eas_ms"), x, "m/s");
        }
        if let Some(x) = t.trim_offset_deg {
            v.pos(&format!("{q}.trim_offset_deg"), x, "degrees");
        }
        match t.function {
            TabFunction::Trim => match t.max_deflection_deg {
                Some(x) => v.pos(&format!("{q}.max_deflection_deg"), x, "degrees"),
                None => v.err(
                    format!("{q}.max_deflection_deg"),
                    "a trim tab needs its largest deflection",
                    "Give max_deflection_deg.",
                ),
            },
            TabFunction::Balance | TabFunction::Servo => {
                let found = t.primary.as_ref().is_some_and(|n| {
                    c.control_surfaces
                        .iter()
                        .any(|o| &o.name == n && o.kind != ControlKind::Tab)
                });
                if !found {
                    v.err(
                        format!("{q}.primary"),
                        "a balance or servo tab needs the name of its primary control surface",
                        "Give primary = the name of an entry in [[control_surfaces]].",
                    );
                }
                match t.deflection_ratio {
                    Some(x) => finite(v, format!("{q}.deflection_ratio"), x),
                    None => v.err(
                        format!("{q}.deflection_ratio"),
                        "a balance or servo tab needs its gear ratio",
                        "Give tab degrees per degree of primary deflection.",
                    ),
                }
            }
        }
    }
    for (i, s) in c.control_systems.iter().enumerate() {
        let p = format!("control_systems[{i}]");
        let fits = matches!(
            (s.kind, s.pilot_control),
            (
                ControlKind::Aileron | ControlKind::Elevator,
                PilotControl::Stick | PilotControl::Wheel
            ) | (ControlKind::Rudder, PilotControl::Pedals)
        );
        if !fits {
            v.err(
                format!("{p}.pilot_control"),
                "use stick or wheel for aileron and elevator, pedals for rudder",
                "Set kind and pilot_control to one of those pairs.",
            );
        }
        if c.control_systems[..i].iter().any(|o| o.kind == s.kind) {
            v.err(
                format!("{p}.kind"),
                "only one control system per kind",
                "Merge the two entries.",
            );
        }
        if !c.control_surfaces.iter().any(|o| o.kind == s.kind) {
            v.warn(
                format!("{p}.kind"),
                "no control surface of this kind",
                "Add [[control_surfaces]] of the same kind.",
            );
        }
        for (n, x, unit) in [
            ("gearing_m", s.gearing_m, "N m per N"),
            (
                "autopilot_hinge_moment_nm",
                s.autopilot_hinge_moment_nm,
                "N m",
            ),
            ("power_hinge_moment_nm", s.power_hinge_moment_nm, "N m"),
            ("horn_arm_m", s.horn_arm_m, "m"),
        ] {
            if let Some(x) = x {
                v.pos(&format!("{p}.{n}"), x, unit);
            }
        }
        for (n, x, lo, hi) in [
            ("boost_ratio", s.boost_ratio, 1.0, f64::MAX),
            ("hinge_moment_factor", s.hinge_moment_factor, 1.0, 1.25),
            ("gust_dynamic_factor", s.gust_dynamic_factor, 1.2, 1.6),
            ("stop_impact_factor", s.stop_impact_factor, 1.0, f64::MAX),
        ] {
            if let Some(x) = x {
                if !(x.is_finite() && x >= lo && x <= hi) {
                    v.err(
                        format!("{p}.{n}"),
                        format!("{x} is outside the permitted range"),
                        if hi < f64::MAX {
                            format!("Give a value from {lo} to {hi}.")
                        } else {
                            format!("Give a value of at least {lo}.")
                        },
                    );
                }
            }
        }
        let part25 = c.aircraft.cert_basis.is_part25();
        if part25 && s.hinge_moment_factor.is_some_and(|x| x < 1.25) {
            v.err(
                format!("{p}.hinge_moment_factor"),
                "25.395(a) requires 1.25",
                "Remove the field.",
            );
        }
        if !part25
            && (s.reliable_hinge_data
                || s.gust_dynamic_factor.is_some()
                || s.stop_impact_factor.is_some())
        {
            v.warn(
                p.clone(),
                "reliable_hinge_data, gust_dynamic_factor and stop_impact_factor are Part 25 data and are not used",
                "Remove them for a Part 23 airplane.",
            );
        }
    }
    for (i, s) in c.secondary_controls.iter().enumerate() {
        let p = format!("secondary_controls[{i}]");
        for (n, x, unit) in [
            ("radius_m", s.radius_m, "m"),
            ("force_n", s.force_n, "N"),
            ("torque_nm", s.torque_nm, "N m"),
        ] {
            if let Some(x) = x {
                v.pos(&format!("{p}.{n}"), x, unit);
            }
        }
    }
    for (i, d) in c.special_devices.iter().enumerate() {
        let p = format!("special_devices[{i}]");
        finite(v, format!("{p}.force_n"), d.force_n);
        if let Some(x) = d.hinge_moment_nm {
            finite(v, format!("{p}.hinge_moment_nm"), x);
        }
        if d.source.trim().is_empty() {
            v.err(
                format!("{p}.source"),
                "test data need a source",
                "Name the test report the loads come from (23.459, 25.459).",
            );
        }
    }
}

/// Validate a contract. No issue with severity `Error` means the contract can be used.
fn check_water(v: &mut V, c: &Contract, w: &Water) {
    let h = &w.hull;
    if !(h.bow_x_m.is_finite() && h.bow_x_m < h.step_x_m && h.step_x_m < h.stern_x_m)
        || !h.stern_x_m.is_finite()
    {
        v.err(
            "water.hull",
            "needs finite bow_x_m < step_x_m < stern_x_m (x is positive aft)",
            "Give the bow, main step and stern post positions of the hull or main float.",
        );
    }
    if h.stations.is_empty() {
        v.err(
            "water.hull.stations",
            "no bottom stations",
            "Add [[water.hull.stations]] with x_m and deadrise_deg.",
        );
    }
    let mut last = f64::NEG_INFINITY;
    for (i, s) in h.stations.iter().enumerate() {
        let p = format!("water.hull.stations[{i}]");
        if !(s.x_m.is_finite() && s.x_m > last) {
            v.err(
                format!("{p}.x_m"),
                "stations must be finite and strictly increasing in x",
                "Order the stations from bow to stern.",
            );
        }
        last = s.x_m;
        for (name, a) in [
            ("deadrise_deg", Some(s.deadrise_deg)),
            ("keel_deadrise_deg", s.keel_deadrise_deg),
        ] {
            if let Some(a) = a {
                if !(a.is_finite() && a > 0.0 && a < 90.0) {
                    v.err(
                        format!("{p}.{name}"),
                        format!("must be greater than 0 and below 90 deg, got {a}"),
                        "Give the dead rise angle of figure 1 in degrees (the loads are unbounded at 0).",
                    );
                }
            }
        }
        for (name, a) in [("keel_z_m", s.keel_z_m), ("chine_z_m", s.chine_z_m)] {
            if a.is_some_and(|a| !a.is_finite()) {
                v.err(
                    format!("{p}.{name}"),
                    "must be a finite number",
                    "Give z in metres.",
                );
            }
        }
        if let Some(b) = s.chine_half_beam_m {
            v.pos(&format!("{p}.chine_half_beam_m"), b, "m");
        }
    }
    for (name, m) in [
        ("design_landing_mass_kg", w.design_landing_mass_kg),
        ("takeoff_mass_kg", w.takeoff_mass_kg),
    ] {
        if let Some(m) = m {
            v.pos(&format!("water.{name}"), m, "kg");
        }
    }
    let landing = w
        .design_landing_mass_kg
        .or(c.aircraft.max_landing_mass_kg)
        .unwrap_or(c.aircraft.mtow_kg);
    if w.takeoff_mass_kg.is_some_and(|t| t < landing) {
        v.err(
            "water.takeoff_mass_kg",
            "is below the design landing mass on water",
            "The design water take-off mass is the maximum for water taxi and take-off run.",
        );
    }
    for (name, x, unit) in [
        ("vs1_takeoff_eas_ms", w.vs1_takeoff_eas_ms, "m/s"),
        (
            "pitch_radius_of_gyration_m",
            w.pitch_radius_of_gyration_m,
            "m",
        ),
        (
            "roll_radius_of_gyration_m",
            w.roll_radius_of_gyration_m,
            "m",
        ),
        ("water_density_kgm3", w.water_density_kgm3, "kg/m3"),
    ] {
        if let Some(x) = x {
            v.pos(&format!("water.{name}"), x, unit);
        }
    }
    if let Some(f) = &w.aux_float {
        v.pos("water.aux_float.volume_m3", f.volume_m3, "m3");
        if !(f.y_m.is_finite() && f.y_m != 0.0) {
            v.err(
                "water.aux_float.y_m",
                "must be finite and not zero",
                "Give the y position of the float plane of symmetry.",
            );
        }
        if !(f.bow_x_m.is_finite() && f.step_x_m.is_finite() && f.bow_x_m < f.step_x_m) {
            v.err(
                "water.aux_float",
                "needs finite bow_x_m < step_x_m",
                "Give the float bow and step positions (x positive aft).",
            );
        }
        if !(f.deadrise_deg.is_finite() && f.deadrise_deg > 0.0 && f.deadrise_deg < 90.0) {
            v.err(
                "water.aux_float.deadrise_deg",
                "must be greater than 0 and below 90 deg",
                "Give the dead rise at 3/4 of the distance from bow to step.",
            );
        }
        for (name, a) in [
            ("step_keel_angle_deg", f.step_keel_angle_deg),
            ("bow_keel_angle_deg", f.bow_keel_angle_deg),
        ] {
            if a.is_some_and(|a| !(a.is_finite() && a.abs() < 90.0)) {
                v.err(
                    format!("water.aux_float.{name}"),
                    "must be between -90 and 90 deg",
                    "Give the keel angle in degrees.",
                );
            }
        }
        if f.submergence_factor
            .is_some_and(|k| !(k.is_finite() && k > 0.0 && k <= 0.8))
        {
            v.err(
                "water.aux_float.submergence_factor",
                "must be greater than 0 and at most 0.8",
                "Leave it out for K = 0.8 (23.535(f)).",
            );
        }
    }
    for (i, l) in w.seawing_loads.iter().enumerate() {
        let p = format!("water.seawing_loads[{i}]");
        if l.source.trim().is_empty() {
            v.err(
                format!("{p}.source"),
                "is empty",
                "Name the test report (23.537 requires test data).",
            );
        }
        if l.force_n.iter().any(|x| !x.is_finite()) {
            v.err(
                format!("{p}.force_n"),
                "has a non-finite component",
                "Give the force in newtons.",
            );
        }
        v.finite3(&format!("{p}.point_m"), l.point_m);
    }
}

/// `[Ixx, Iyy, Izz]` (kg m2) of the bodies `(mass, position, own inertia)` about their own common CG.
fn cluster_inertia(bodies: &[(f64, [f64; 3], [f64; 3])]) -> [f64; 3] {
    let total: f64 = bodies.iter().map(|b| b.0).sum();
    if total <= 0.0 {
        return [0.0; 3];
    }
    let cg: [f64; 3] =
        std::array::from_fn(|d| bodies.iter().map(|b| b.0 * b.1[d]).sum::<f64>() / total);
    std::array::from_fn(|k| {
        bodies
            .iter()
            .map(|(m, r, own)| {
                let across: f64 = (0..3)
                    .filter(|&d| d != k)
                    .map(|d| (r[d] - cg[d]).powi(2))
                    .sum();
                m * across + own[k]
            })
            .sum()
    })
}

/// Warn when a given airplane inertia cannot belong to the airplane of the masses. Two tests that
/// any set of masses passes: inertia is not below that of a part of the masses about the part's own
/// CG (parallel axis), and no moment of inertia exceeds the sum of the other two. The parts taken are
/// the mass items that are in every loading (not `variable`) and the engines of `[[propulsion]]`,
/// separately, as they may be the same masses.
fn inertia_consistency(c: &Contract, v: &mut V) {
    /// Allowance for rounded data.
    const TOL: f64 = 1.02;
    let given = [
        (
            "directional.ixx_kgm2",
            c.directional.as_ref().and_then(|d| d.ixx_kgm2),
        ),
        (
            "longitudinal.iyy_kgm2",
            c.longitudinal.as_ref().and_then(|l| l.iyy_kgm2),
        ),
        (
            "directional.izz_kgm2",
            c.directional.as_ref().and_then(|d| d.izz_kgm2),
        ),
    ]
    .map(|(path, x)| (path, x.filter(|x| x.is_finite() && *x > 0.0)));
    let usable = |m: f64, r: &[f64; 3]| m.is_finite() && m > 0.0 && r.iter().all(|x| x.is_finite());
    let items: Vec<_> = c
        .mass
        .items
        .iter()
        .filter(|i| !i.variable && usable(i.mass_kg, &i.position_m))
        .map(|i| {
            let own = i.inertia_kgm2.map_or([0.0; 3], |o| [o[0], o[1], o[2]]);
            (i.mass_kg, i.position_m, own)
        })
        .collect();
    let engines: Vec<_> = c
        .propulsion
        .iter()
        .filter(|p| usable(p.mass_kg, &p.position_m))
        .map(|p| (p.mass_kg, p.position_m, p.inertia_kgm2.unwrap_or([0.0; 3])))
        .collect();
    let parts = [
        (
            cluster_inertia(&items),
            "the mass items that are not variable",
        ),
        (
            cluster_inertia(&engines),
            "the engines at their [[propulsion]] positions",
        ),
    ];
    for (k, (path, x)) in given.iter().enumerate() {
        let Some(x) = *x else { continue };
        let (least, what) = if parts[1].0[k] > parts[0].0[k] {
            (parts[1].0[k], parts[1].1)
        } else {
            (parts[0].0[k], parts[0].1)
        };
        if least.is_finite() && x * TOL < least {
            v.warn(
                *path,
                format!(
                    "{x:.0} kg m2 is less than the {least:.0} kg m2 of {what} alone: the inertia and the masses do not describe the same airplane, and results that use both are unreliable"
                ),
                "Give the moment of inertia about the airplane CG with every mass included, and check the mass and position of each engine and item.",
            );
        }
    }
    if let [(_, Some(ix)), (_, Some(iy)), (_, Some(iz))] = given {
        let all = [ix, iy, iz];
        for (k, (path, _)) in given.iter().enumerate() {
            let others = all[(k + 1) % 3] + all[(k + 2) % 3];
            if all[k] > others * TOL {
                v.warn(
                    *path,
                    format!(
                        "{:.0} kg m2 is more than the other two airplane moments of inertia together ({others:.0} kg m2), which no distribution of mass can have",
                        all[k]
                    ),
                    "Check ixx_kgm2, iyy_kgm2 and izz_kgm2 against the mass properties model.",
                );
            }
        }
    }
}

/// The nacelle mount modes: frequency, damping and a usable set of shapes.
fn mount_modes(i: usize, p: &super::Propulsor, v: &mut V) {
    if p.mount_modes.len() > 6 {
        v.err(
            format!("propulsion[{i}].mount_modes"),
            "a rigid nacelle on its mount has at most six modes",
            "Give up to six modes.",
        );
    }
    let inertia = p.inertia_kgm2.unwrap_or([0.0; 3]);
    let mass = [
        p.mass_kg, p.mass_kg, p.mass_kg, inertia[0], inertia[1], inertia[2],
    ];
    let dot = |a: &[f64; 6], b: &[f64; 6]| (0..6).map(|d| mass[d] * a[d] * b[d]).sum::<f64>();
    for (j, m) in p.mount_modes.iter().enumerate() {
        let at = |f: &str| format!("propulsion[{i}].mount_modes[{j}].{f}");
        v.pos(&at("frequency_hz"), m.frequency_hz, "Hz");
        if !(m.damping_ratio > 0.0 && m.damping_ratio < 1.0) {
            v.err(
                at("damping_ratio"),
                "must be above 0 and below 1",
                "Give the fraction of critical damping, for example 0.02.",
            );
        }
        if m.shape.iter().any(|x| !x.is_finite()) || m.shape.iter().all(|x| *x == 0.0) {
            v.err(
                at("shape"),
                "must be six finite numbers, not all zero",
                "Give [dx, dy, dz, rx, ry, rz] of the nacelle centre of gravity, for example [0, 0, 1, 0, 0, 0] for a vertical mode.",
            );
            continue;
        }
        if p.inertia_kgm2.is_none() && m.shape[3..].iter().any(|x| *x != 0.0) {
            v.err(
                at("shape"),
                "has a rotation, but the engine has no inertia_kgm2",
                "Give propulsion.inertia_kgm2 for this engine.",
            );
            continue;
        }
        // modes of one body on a mount are orthogonal with respect to its mass
        for (k, o) in p.mount_modes[..j].iter().enumerate() {
            let cos = dot(&m.shape, &o.shape)
                / (dot(&m.shape, &m.shape) * dot(&o.shape, &o.shape)).sqrt();
            if cos.abs() > 0.05 {
                v.err(
                    at("shape"),
                    format!(
                        "is not orthogonal to mode {k} with respect to the nacelle mass and inertia (cosine {cos:.2})"
                    ),
                    "Give the modes of one rigid body of mass_kg and inertia_kgm2 on its mount, as a finite element or rig test gives them.",
                );
            }
        }
    }
}

/// Ranges of the gear dynamic data (spin-up, rough ground, wheel distribution, overhung masses).
fn validate_gear_dynamics(c: &Contract, v: &mut V) {
    let Some(g) = &c.gear else { return };
    let non_negative = |v: &mut V, path: String, x: Option<f64>| {
        if x.is_some_and(|x| !(x.is_finite() && x >= 0.0)) {
            v.err(
                &path,
                "must be zero or positive",
                "Give a value of 0 or more.",
            );
        }
    };
    for (i, l) in g.legs.iter().enumerate() {
        let Some(d) = &l.dynamics else { continue };
        let at = |f: &str| format!("gear.legs[{i}].dynamics.{f}");
        for (field, x, unit) in [
            ("wheel_inertia_kgm2", d.wheel_inertia_kgm2, "kg m2"),
            ("rolling_radius_m", d.rolling_radius_m, "m"),
            ("time_to_peak_load_s", d.time_to_peak_load_s, "s"),
            ("fore_aft_frequency_hz", d.fore_aft_frequency_hz, "Hz"),
            ("tire_stiffness_npm", d.tire_stiffness_npm, "N/m"),
            ("strut_stiffness_npm", d.strut_stiffness_npm, "N/m"),
        ] {
            if let Some(x) = x {
                v.pos(&at(field), x, unit);
            }
        }
        non_negative(v, at("prerotation_speed_ms"), d.prerotation_speed_ms);
        non_negative(v, at("strut_damping_nspm"), d.strut_damping_nspm);
        non_negative(v, at("wheel_spacing_m"), d.wheel_spacing_m);
        for (field, x) in [
            ("attitude_axle_tilt_deg", d.attitude_axle_tilt_deg),
            ("structural_axle_tilt_deg", d.structural_axle_tilt_deg),
        ] {
            if x.is_some_and(|x| !(x.is_finite() && x.abs() < 45.0)) {
                v.err(
                    at(field),
                    "must be an angle below 45 degrees",
                    "Give the axle angle in degrees.",
                );
            }
        }
        non_negative(
            v,
            at("strut_damping_quadratic_ns2pm2"),
            d.strut_damping_quadratic_ns2pm2,
        );
        for (field, curve) in [
            ("strut_curve_m_n", &d.strut_curve_m_n),
            ("tire_curve_m_n", &d.tire_curve_m_n),
            ("tire_unload_curve_m_n", &d.tire_unload_curve_m_n),
        ] {
            let ok = curve.len() >= 2
                && curve[0][0] == 0.0
                && curve
                    .iter()
                    .all(|p| p[0].is_finite() && p[1].is_finite() && p[1] >= 0.0)
                && curve
                    .windows(2)
                    .all(|w| w[1][0] > w[0][0] && w[1][1] >= w[0][1]);
            if !curve.is_empty() && !ok {
                v.err(
                    at(field),
                    "needs points [m, N] from zero deflection, deflection increasing and force not decreasing",
                    "Give at least two points of the load curve.",
                );
            }
        }
        non_negative(
            v,
            at("tire_diameter_differential_m"),
            d.tire_diameter_differential_m,
        );
        let unload = &d.tire_unload_curve_m_n;
        if unload.is_empty() != d.tire_unload_exponent.is_none() {
            v.err(
                at("tire_unload_exponent"),
                "tire hysteresis needs both tire_unload_curve_m_n and tire_unload_exponent",
                "Give both, or neither.",
            );
        }
        if d.tire_unload_exponent
            .is_some_and(|r| !(1.0..=30.0).contains(&r))
        {
            v.err(
                at("tire_unload_exponent"),
                "must be from 1 to 30",
                "Give the exponent of the first part of the rebound.",
            );
        }
        if !unload.is_empty() {
            let load = &d.tire_curve_m_n;
            if load.len() < 2 {
                v.err(
                    at("tire_unload_curve_m_n"),
                    "needs the loading curve tire_curve_m_n",
                    "Give tire_curve_m_n too.",
                );
            } else if unload.len() >= 2
                && unload.iter().chain(load).any(|p| {
                    let (up, down) = (curve_load(load, p[0]), curve_load(unload, p[0]));
                    down > up * (1.0 + 1e-6) + 1e-6
                })
            {
                v.err(
                    at("tire_unload_curve_m_n"),
                    "is above tire_curve_m_n: the tire would give back more energy than it took",
                    "Give the rebound curve, at or below the loading curve at every deflection.",
                );
            }
        }
        if d.strut_inclination_deg
            .is_some_and(|x| !(0.0..45.0).contains(&x))
        {
            v.err(
                at("strut_inclination_deg"),
                "must be from 0 to below 45 degrees",
                "Give the angle between the strut axis and the vertical.",
            );
        }
        if let Some(f) = &d.strut_friction {
            for (field, mu) in [
                ("upper_coefficient", f.upper_coefficient),
                ("lower_coefficient", f.lower_coefficient),
            ] {
                if !(0.0..1.0).contains(&mu) {
                    v.err(
                        at(&format!("strut_friction.{field}")),
                        "must be from 0 to below 1",
                        "Give the friction coefficient of the bearing.",
                    );
                }
            }
            v.pos(
                &at("strut_friction.bearing_spacing_m"),
                f.bearing_spacing_m,
                "m",
            );
            v.pos(
                &at("strut_friction.axle_to_lower_bearing_m"),
                f.axle_to_lower_bearing_m,
                "m",
            );
            if f.axle_to_lower_bearing_m < l.stroke_m {
                v.err(
                    at("strut_friction.axle_to_lower_bearing_m"),
                    "is less than stroke_m: the axle would pass the lower bearing",
                    "Give the distance from the axle to the lower bearing with the strut extended.",
                );
            }
            let most = (f.upper_coefficient + f.lower_coefficient) * f.axle_to_lower_bearing_m
                / f.bearing_spacing_m
                + f.lower_coefficient;
            if d.strut_inclination_deg
                .is_some_and(|x| x.to_radians().tan() * most >= 1.0)
            {
                v.err(
                    at("strut_friction"),
                    "with this inclination the friction would lock the strut (friction per normal force times tan of the angle is 1 or more)",
                    "Check the coefficients, bearing distances and angle.",
                );
            }
            if d.strut_inclination_deg.unwrap_or(0.0) == 0.0 {
                v.warn(
                    at("strut_friction"),
                    "has no effect on a vertical strut: the simulated landing has no drag load",
                    "Give strut_inclination_deg if the strut is inclined.",
                );
            }
        }
    }
    for (i, l) in g.legs.iter().enumerate() {
        let Some(s) = l.multi_strut_deflated_share else {
            continue;
        };
        let wheels = l.wheels.unwrap_or(1);
        if !(wheels >= 2 && s >= 0.0 && s < 1.0 / f64::from(wheels)) {
            v.err(
                format!("gear.legs[{i}].multi_strut_deflated_share"),
                "needs two or more wheels and a value from 0 to below 1 over the number of wheels",
                "Give the fraction of the unit load on each deflated tire, 25.511(c)(2).",
            );
        }
    }
    let Some(d) = &g.dynamics else { return };
    for (i, m) in d.structural_modes.iter().enumerate() {
        let at = |f: &str| format!("gear.dynamics.structural_modes[{i}].{f}");
        v.pos(&at("frequency_hz"), m.frequency_hz, "Hz");
        if !(m.damping_ratio >= 0.0 && m.damping_ratio < 1.0) {
            v.err(
                at("damping_ratio"),
                "must be 0 or more and below 1",
                "Give the fraction of critical damping, for example 0.02.",
            );
        }
    }
    if d.friction_coefficient
        .is_some_and(|m| !(m > 0.0 && m <= 1.0))
    {
        v.err(
            "gear.dynamics.friction_coefficient",
            "must be above 0 and not above 1",
            "25.473(e): it need not be more than 0.8.",
        );
    }
    for (i, h) in d.landing_altitudes_m.iter().enumerate() {
        if !(-500.0..=6000.0).contains(h) {
            v.err(
                format!("gear.dynamics.landing_altitudes_m[{i}]"),
                "must be an airport altitude between -500 and 6000 m",
                "Give the pressure altitude of the airport in metres.",
            );
        }
    }
    non_negative(v, "gear.dynamics.tailwind_ms".into(), d.tailwind_ms);
    let p = &d.runway_profile_m;
    let profile_ok = p.iter().all(|q| q[0].is_finite() && q[1].is_finite())
        && p.windows(2).all(|w| w[1][0] > w[0][0]);
    if !p.is_empty() && !(p.len() >= 2 && profile_ok) {
        v.err(
            "gear.dynamics.runway_profile_m",
            "needs at least two [distance, height] points with increasing distance",
            "Give the surveyed profile in metres.",
        );
    }
    for (i, s) in d.roll_speeds_ms.iter().enumerate() {
        v.pos(&format!("gear.dynamics.roll_speeds_ms[{i}]"), *s, "m/s");
    }
    if let Some(n) = d.taxi_load_factor {
        if !(n.is_finite() && n >= 1.0) {
            v.err(
                "gear.dynamics.taxi_load_factor",
                "must be 1.0 or more (ground reaction over weight)",
                "Give the total vertical load factor, not the increment.",
            );
        }
    }
    for (i, m) in d.overhung_masses.iter().enumerate() {
        let at = |f: &str| format!("gear.dynamics.overhung_masses[{i}].{f}");
        v.pos(&at("mass_kg"), m.mass_kg, "kg");
        v.pos(&at("vertical_frequency_hz"), m.vertical_frequency_hz, "Hz");
        if !(m.damping_ratio >= 0.0 && m.damping_ratio < 1.0) {
            v.err(
                at("damping_ratio"),
                "must be 0 or more and below 1",
                "Give the fraction of critical damping, for example 0.02.",
            );
        }
    }
}

pub fn validate(c: &Contract) -> Vec<Issue> {
    let mut issues = validate_rules(c);
    if c.aircraft.cert_basis.is_easa() {
        crate::basis::Cite::cite(&mut issues);
    }
    issues
}

fn validate_rules(c: &Contract) -> Vec<Issue> {
    let mut v = V(Vec::new());

    if major(&c.schema_version) != major(super::SCHEMA_VERSION) {
        v.err(
            "schema_version",
            format!(
                "'{}' is not supported; this build reads {}",
                c.schema_version,
                super::SCHEMA_VERSION
            ),
            "Regenerate the file with a matching producer, or upgrade ALDER.",
        );
    }
    if c.frame.axes != default_axes() {
        v.err(
            "frame.axes",
            format!(
                "'{}' is not supported; the contract fixes x aft, y right, z up",
                c.frame.axes
            ),
            "Convert positions to x aft, y right, z up and set axes = \"x_aft_y_right_z_up\".",
        );
    }
    if c.aircraft.name.trim().is_empty() {
        v.err(
            "aircraft.name",
            "is empty",
            "Give the aircraft a name; it is written into every result.",
        );
    }
    v.pos("aircraft.mtow_kg", c.aircraft.mtow_kg, "kg");
    if let Some(w) = &c.water {
        check_water(&mut v, c, w);
    }
    if let Some(x) = c.aircraft.max_ramp_mass_kg {
        if !(x.is_finite() && x >= c.aircraft.mtow_kg) {
            v.err(
                "aircraft.max_ramp_mass_kg",
                format!(
                    "must be at least mtow_kg ({} kg), got {x}",
                    c.aircraft.mtow_kg
                ),
                "Give the design ramp weight in kg, or omit it.",
            );
        }
    }
    for (path, x) in [
        (
            "aircraft.max_landing_mass_kg",
            c.aircraft.max_landing_mass_kg,
        ),
        (
            "aircraft.max_zero_fuel_mass_kg",
            c.aircraft.max_zero_fuel_mass_kg,
        ),
    ] {
        if let Some(x) = x {
            if !(x.is_finite() && x > 0.0 && x <= c.aircraft.mtow_kg) {
                v.err(
                    path,
                    format!(
                        "must be greater than 0 and not above mtow_kg ({} kg), got {x}",
                        c.aircraft.mtow_kg
                    ),
                    format!("Give {path} in kg, at most the maximum take-off mass."),
                );
            }
        }
    }
    if c.aircraft.cert_basis == CertBasis::Plugin && c.plugins.is_empty() {
        v.err(
            "plugins",
            "cert_basis \"plugin\" needs at least one [[plugins]] entry",
            "Add [[plugins]] with the plugin id, version and envelope.",
        );
    }
    let mut seen = std::collections::BTreeSet::new();
    for (k, p) in c.plugins.iter().enumerate() {
        if p.id.trim().is_empty() || p.version.trim().is_empty() {
            v.err(
                format!("plugins[{k}]"),
                "id and version are required",
                "Give the plugin id and its exact version.",
            );
        } else if !seen.insert(p.id.as_str()) {
            v.err(
                format!("plugins[{k}].id"),
                format!("plugin '{}' is listed twice", p.id),
                "List each plugin once.",
            );
        }
    }
    if !matches!(c.aircraft.cert_basis, CertBasis::None | CertBasis::Plugin)
        && c.aircraft
            .cert_amendment
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
    {
        v.err(
            "aircraft.cert_amendment",
            "is required when a certification basis is set",
            "Name the amendment, e.g. \"Amdt 23-64\"; clause numbers differ between amendments.",
        );
    }
    if c.aircraft.cert_basis == CertBasis::Cs23 {
        let a = c.aircraft.cert_amendment.as_deref().unwrap_or("").trim();
        if !a.is_empty() && crate::basis::cs23_route(a).is_none() {
            v.err(
                "aircraft.cert_amendment",
                format!("\"{a}\" is not a CS-23 amendment"),
                "Give the CS-23 amendment: \"Amdt 4\" (prescriptive), \"Amdt 5\" or \"Amdt 6\" (performance based).",
            );
        }
    }

    // Surfaces.
    let mut names = HashSet::new();
    for (i, s) in c.surfaces.iter().enumerate() {
        let p = format!("surfaces[{i}]");
        if !names.insert(s.name.clone()) {
            v.err(
                format!("{p}.name"),
                format!("'{}' is used twice", s.name),
                "Surface names must be unique; results refer to them.",
            );
        }
        v.pos(&format!("{p}.area_m2"), s.area_m2, "m2");
        v.pos(&format!("{p}.span_m"), s.span_m, "m");
        if !(s.taper.is_finite() && s.taper > 0.0 && s.taper <= 1.5) {
            v.err(
                format!("{p}.taper"),
                format!("{} is outside (0, 1.5]", s.taper),
                "Taper is tip chord over root chord.",
            );
        }
        if !(s.sweep_le_deg.is_finite() && s.sweep_le_deg.abs() < 80.0) {
            v.err(
                format!("{p}.sweep_le_deg"),
                format!("{} is outside (-80, 80) degrees", s.sweep_le_deg),
                "Give the leading-edge sweep in degrees.",
            );
        }
        if let Some(t) = s.tip_twist_deg {
            if !(t.is_finite() && t.abs() <= 20.0) {
                v.err(
                    format!("{p}.tip_twist_deg"),
                    format!("{t} is outside -20..20 degrees"),
                    "Give the tip twist relative to the root in degrees; washout is negative.",
                );
            } else if s.kind != SurfaceKind::Wing {
                v.warn(
                    format!("{p}.tip_twist_deg"),
                    "only the wing's span loading uses the twist",
                    "Remove it from this surface.",
                );
            }
        }
        v.finite3(&format!("{p}.root_le_m"), s.root_le_m);
        if let Some(e) = s.elastic_axis_frac {
            if !(0.0..=1.0).contains(&e) {
                v.err(
                    format!("{p}.elastic_axis_frac"),
                    format!("{e} is outside 0..1"),
                    "Give the elastic axis as a fraction of local chord.",
                );
            }
        }
        if let Some(cm) = s.cm_ac {
            if !(cm.is_finite() && cm.abs() <= 0.5) {
                v.err(
                    format!("{p}.cm_ac"),
                    format!("{cm} is not a plausible section pitching-moment coefficient"),
                    "Give cm about the quarter chord, typically -0.1 to 0.1.",
                );
            }
        }
    }
    if !c.surfaces.iter().any(|s| s.kind == SurfaceKind::Wing) {
        v.err(
            "surfaces",
            "no surface of kind \"wing\"",
            "Add the wing; every stage-1 load case needs it.",
        );
    }

    // Fuselage.
    if let Some(f) = &c.fuselage {
        v.pos("fuselage.length_m", f.length_m, "m");
        v.pos("fuselage.max_width_m", f.max_width_m, "m");
        v.pos("fuselage.max_height_m", f.max_height_m, "m");
        if f.pressurised {
            match f.delta_p_pa {
                Some(d) if d.is_finite() && d > 0.0 => {}
                _ => v.err(
                    "fuselage.delta_p_pa",
                    "is required and must be positive when pressurised",
                    "Give the limit cabin differential pressure in Pa.",
                ),
            }
        }
        if f.stations.windows(2).any(|w| w[1].x_m <= w[0].x_m) {
            v.err(
                "fuselage.stations",
                "x_m must be strictly increasing",
                "Sort the stations from nose to tail with no duplicates.",
            );
        }
    }

    // Speeds.
    let s = &c.speeds;
    v.pos("speeds.vs1_eas_ms", s.vs1_eas_ms, "m/s");
    v.pos("speeds.vc_eas_ms", s.vc_eas_ms, "m/s");
    v.pos("speeds.vd_eas_ms", s.vd_eas_ms, "m/s");
    if s.vc_eas_ms <= s.vs1_eas_ms {
        v.err(
            "speeds.vc_eas_ms",
            "must exceed vs1_eas_ms",
            "Check the speeds are equivalent airspeeds in m/s, not knots.",
        );
    }
    if s.vd_eas_ms < s.vc_eas_ms {
        v.err(
            "speeds.vd_eas_ms",
            "must be at least vc_eas_ms",
            "Vd is the design dive speed, normally 1.25 to 1.5 Vc.",
        );
    }
    if let Some(va) = s.va_eas_ms {
        if va < s.vs1_eas_ms || va > s.vd_eas_ms {
            v.err(
                "speeds.va_eas_ms",
                "must lie between vs1 and vd",
                "Check units (m/s) and the value.",
            );
        }
    }
    if let Some(vmc) = s.vmc_eas_ms {
        if !(vmc > 0.0 && vmc < s.vc_eas_ms) {
            v.err(
                "speeds.vmc_eas_ms",
                "must be positive and below vc",
                "Check units (m/s) and the value.",
            );
        }
    }
    if !s.design_altitude_m.is_finite() || !(-500.0..=20_000.0).contains(&s.design_altitude_m) {
        v.err(
            "speeds.design_altitude_m",
            "is outside -500..20000 m",
            "Give the design altitude in metres.",
        );
    }
    if let Some(h) = s.max_operating_altitude_m {
        if !h.is_finite() || !(-500.0..=30_000.0).contains(&h) || h < s.design_altitude_m {
            v.err(
                "speeds.max_operating_altitude_m",
                "is outside -500..30000 m or below the design altitude",
                "Give the maximum operating altitude in metres, at least the design cruise altitude.",
            );
        }
    }
    if let Some(cm) = c.aero.as_ref().and_then(|a| a.cm_ac_flaps) {
        if !(-2.0..=0.5).contains(&cm) {
            v.err(
                "aero.cm_ac_flaps",
                "is outside -2.0..0.5",
                "Give the pitching-moment coefficient with flaps fully extended (usually negative).",
            );
        }
    }
    if let Some(a) = &c.aero {
        for (name, x, typical) in [
            ("body_cm0", a.body_cm0, 0.2),
            ("body_dcm_dcl", a.body_dcm_dcl, 0.4),
        ] {
            let Some(x) = x else { continue };
            let path = format!("aero.{name}");
            if !(x.is_finite() && x.abs() < 1.0) {
                v.err(
                    path,
                    format!("must be a number between -1 and 1, got {x}"),
                    "Give the fuselage pitching-moment data on the wing area and mean aerodynamic chord.",
                );
            } else if x.abs() > typical {
                v.warn(
                    path,
                    format!("{x} is large for a fuselage"),
                    "Check the reference area, chord and moment point: it is the wing-body value less the wing alone, about the wing aerodynamic centre.",
                );
            }
        }
        if a.body_cm0.is_some() != a.body_dcm_dcl.is_some() {
            v.err(
                if a.body_cm0.is_some() { "aero.body_dcm_dcl" } else { "aero.body_cm0" },
                "body_cm0 and body_dcm_dcl must be given together",
                "Give both the zero-lift fuselage pitching moment and its change with lift coefficient (0 is allowed), or neither.",
            );
        }
        if a.body_dcm_dcl.is_some_and(|k| k < 0.0) {
            v.warn(
                "aero.body_dcm_dcl",
                "is negative: a fuselage that moves the aerodynamic centre aft is unusual",
                "Positive means the moment goes nose up as the lift coefficient rises.",
            );
        }
        let normal_force = c
            .longitudinal
            .as_ref()
            .is_some_and(|l| l.fuselage_normal_force_slope_per_rad.is_some());
        if a.body_dcm_dcl.is_some() && normal_force {
            v.warn(
                "aero.body_dcm_dcl",
                "longitudinal.fuselage_normal_force_slope_per_rad is also given: the pitch balance takes aero.body_cm0 and body_dcm_dcl only; the normal force is still used in the gust dynamics",
                "Check that the two describe the same fuselage.",
            );
        }
    }
    if let Some(pc) = &c.pitch_control {
        v.pos(
            "pitch_control.max_deflection_deg",
            pc.max_deflection_deg,
            "degrees",
        );
        v.pos(
            "pitch_control.cm_delta_per_rad",
            pc.cm_delta_per_rad,
            "per radian",
        );
        v.pos(
            "pitch_control.cm_alpha_per_rad",
            -pc.cm_alpha_per_rad,
            "per radian (give a negative value: statically stable)",
        );
        v.pos(
            "pitch_control.cm_q_per_rad",
            -pc.cm_q_per_rad,
            "(give a negative value: damped)",
        );
        for (path, d) in [
            (
                "pitch_control.max_deflection_nose_down_deg",
                pc.max_deflection_nose_down_deg,
            ),
            ("pitch_control.max_rate_deg_s", pc.max_rate_deg_s),
        ] {
            if let Some(d) = d {
                v.pos(path, d, "degrees, or degrees per second");
            }
        }
        for (path, d) in [
            ("pitch_control.deflection_va_deg", pc.deflection_va_deg),
            ("pitch_control.deflection_vc_deg", pc.deflection_vc_deg),
            ("pitch_control.deflection_vd_deg", pc.deflection_vd_deg),
        ] {
            if let Some(d) = d {
                if !(d > 0.0 && d <= pc.max_deflection_deg) {
                    v.err(
                        path,
                        "must be positive and at most the stop deflection",
                        "Give the pilot-effort-limited deflection in degrees, not above pitch_control.max_deflection_deg.",
                    );
                }
            }
        }
    }
    if let Some(m) = c.pitch_control.as_ref().and_then(|p| p.mistrim) {
        v.pos(
            "pitch_control.mistrim.control_per_trim_deg",
            m.control_per_trim_deg,
            "degrees per degree",
        );
        if m.trim_rate_deg_s.is_none()
            && m.equivalent_trim_deg.is_none()
            && m.autopilot_mistrim_deg.is_none()
        {
            v.err(
                "pitch_control.mistrim",
                "no degree of out-of-trim",
                "Give trim_rate_deg_s (or equivalent_trim_deg), autopilot_mistrim_deg, or both (25.255(a)).",
            );
        }
        for (name, x) in [
            ("trim_rate_deg_s", m.trim_rate_deg_s),
            ("equivalent_trim_deg", m.equivalent_trim_deg),
            ("autopilot_mistrim_deg", m.autopilot_mistrim_deg),
        ] {
            if let Some(x) = x {
                v.pos(
                    &format!("pitch_control.mistrim.{name}"),
                    x,
                    "degrees, or degrees per second",
                );
            }
        }
        for (name, x) in [
            ("travel_nose_up_deg", m.travel_nose_up_deg),
            ("travel_nose_down_deg", m.travel_nose_down_deg),
        ] {
            if x.is_some_and(|x| !(x.is_finite() && x >= 0.0)) {
                v.err(
                    format!("pitch_control.mistrim.{name}"),
                    "must be zero or positive",
                    "Give the trim travel left to the stop in degrees.",
                );
            }
        }
    }
    if let Some(s) = c
        .pitch_control
        .as_ref()
        .and_then(|p| p.system_input.as_ref())
    {
        if s.activation_n.is_some() == s.activation_cl.is_some() {
            v.err(
                "pitch_control.system_input",
                "give exactly one of activation_n and activation_cl",
                "State when the system acts, as a load factor or as a lift coefficient.",
            );
        }
        if let Some(x) = s.activation_n {
            if !x.is_finite() {
                v.err(
                    "pitch_control.system_input.activation_n",
                    "must be a number",
                    "Give the load factor at which the system acts.",
                );
            }
        }
        for (name, x) in [
            ("activation_cl", s.activation_cl),
            ("deflection_deg", Some(s.deflection_deg)),
            ("rate_deg_s", s.rate_deg_s),
            ("duration_s", s.duration_s),
        ] {
            if let Some(x) = x {
                v.pos(
                    &format!("pitch_control.system_input.{name}"),
                    x,
                    "(positive)",
                );
            }
        }
    }
    if let Some(r) = &c.rudder {
        v.pos("rudder.max_deflection_deg", r.max_deflection_deg, "degrees");
        v.pos("rudder.cl_delta_per_rad", r.cl_delta_per_rad, "per radian");
        v.pos(
            "rudder.sideslip_per_deflection",
            r.sideslip_per_deflection,
            "rad/rad",
        );
        for (path, d) in [
            ("rudder.deflection_va_deg", r.deflection_va_deg),
            ("rudder.deflection_vc_deg", r.deflection_vc_deg),
            ("rudder.deflection_200lb_va_deg", r.deflection_200lb_va_deg),
        ] {
            if let Some(d) = d {
                if !(d > 0.0 && d <= r.max_deflection_deg) {
                    v.err(
                        path,
                        "must be positive and at most the stop deflection",
                        "Give the pilot-force-limited deflection in degrees, not above rudder.max_deflection_deg.",
                    );
                }
            }
        }
        if let Some(cy) = r.fuselage_cy_beta_per_rad {
            v.pos("rudder.fuselage_cy_beta_per_rad", cy, "per radian");
        }
        if let Some(y) = r.max_attainable_yaw_deg {
            if !(y > 0.0 && y <= 15.0) {
                v.err(
                    "rudder.max_attainable_yaw_deg",
                    "must be positive and at most 15 degrees (23.441(c))",
                    "Give the justified yaw angle in degrees, or leave it out.",
                );
            }
        }
        if let Some(z) = r.yaw_damping_ratio {
            if !(0.0..1.0).contains(&z) {
                v.err(
                    "rudder.yaw_damping_ratio",
                    "must be at least 0 and below 1",
                    "Give the dutch-roll damping ratio, or leave it out for the conservative undamped value.",
                );
            }
        }
    }
    if let Some(a) = &c.aileron {
        if !(a.eta_start.is_finite()
            && a.eta_end.is_finite()
            && 0.0 <= a.eta_start
            && a.eta_start < a.eta_end
            && a.eta_end <= 1.0)
        {
            v.err(
                "aileron.eta_start",
                "the aileron span must satisfy 0 <= eta_start < eta_end <= 1",
                "Give the aileron ends as fractions of the semi-span.",
            );
        }
        v.pos(
            "aileron.max_deflection_deg",
            a.max_deflection_deg,
            "degrees",
        );
        v.pos("aileron.cl_delta_per_rad", a.cl_delta_per_rad, "per radian");
        if a.section_cm_delta_per_rad.is_some_and(|x| !x.is_finite()) {
            v.err(
                "aileron.section_cm_delta_per_rad",
                "must be a number",
                "Give the section Cm per radian of down deflection (negative), or leave it out.",
            );
        }
        if !(a.cl_p.is_finite() && a.cl_p < 0.0) {
            v.err(
                "aileron.cl_p",
                "the roll-damping derivative must be negative",
                "Give Cl_p (per unit pb/2V), a negative number such as -0.5.",
            );
        }
        if let Some(d) = a.max_deflection_va_deg {
            if !(d > 0.0 && d <= a.max_deflection_deg) {
                v.err(
                    "aileron.max_deflection_va_deg",
                    "must be positive and at most the stop deflection",
                    "Give the pilot-force-limited deflection in degrees, not above aileron.max_deflection_deg.",
                );
            }
        }
    }
    for (i, cs) in c.control_surfaces.iter().enumerate() {
        let p = format!("control_surfaces[{i}]");
        v.pos(&format!("{p}.area_m2"), cs.area_m2, "m2");
        v.pos(&format!("{p}.mean_chord_m"), cs.mean_chord_m, "m");
        if cs.count == 0 {
            v.err(
                format!("{p}.count"),
                "must be at least 1",
                "Give the number of identical pieces (2 for a left and a right aileron), or leave it out for 1.",
            );
        }
        if let Some(m) = cs.mass_kg {
            v.pos(&format!("{p}.mass_kg"), m, "kg");
        }
        if let Some(cn) = cs.cn {
            v.pos(&format!("{p}.cn"), cn, "");
        }
        if c.control_surfaces[..i].iter().any(|o| o.name == cs.name) {
            v.err(
                format!("{p}.name"),
                format!("'{}' is used twice", cs.name),
                "Give each control surface its own name.",
            );
        }
        match c.surfaces.iter().find(|x| x.name == cs.parent) {
            None => v.err(
                format!("{p}.parent"),
                format!("no surface named '{}'", cs.parent),
                "Use the name of an entry in [[surfaces]].",
            ),
            Some(par) => {
                let ok = match cs.kind {
                    ControlKind::Elevator => {
                        matches!(par.kind, SurfaceKind::Htail | SurfaceKind::Canard)
                    }
                    ControlKind::Rudder => par.kind == SurfaceKind::Vtail,
                    ControlKind::Aileron | ControlKind::Flap => par.kind == SurfaceKind::Wing,
                    ControlKind::Tab => true,
                };
                if !ok {
                    v.warn(
                        format!("{p}.parent"),
                        format!(
                            "a {:?} is not usually hinged to the {:?} surface '{}'",
                            cs.kind, par.kind, par.name
                        ),
                        "Check the parent name and the kind.",
                    );
                }
                let piece_area = cs.area_m2 * cs.count.max(1) as f64;
                if piece_area.is_finite() && piece_area > par.area_m2 {
                    v.warn(
                        format!("{p}.area_m2"),
                        format!(
                            "the control area {piece_area:.2} m2 exceeds the whole parent surface ({:.2} m2)",
                            par.area_m2
                        ),
                        "Give the area of one piece aft of the hinge line in m2.",
                    );
                }
            }
        }
    }
    if let Some(vh) = s.vh_eas_ms {
        v.pos("speeds.vh_eas_ms", vh, "m/s");
    }
    validate_controls(c, &mut v);
    if s.vs1_eas_ms > 150.0 || s.vd_eas_ms > 500.0 {
        v.warn(
            "speeds",
            "values look like knots, not m/s",
            "Confirm the speeds are in m/s.",
        );
    }

    // Aero.
    if let Some(a) = &c.aero {
        v.pos("aero.cl_max_clean", a.cl_max_clean, "(dimensionless)");
        v.pos("aero.cl_alpha_per_rad", a.cl_alpha_per_rad, "per rad");
        if a.cl_alpha_per_rad > 12.6 {
            v.warn(
                "aero.cl_alpha_per_rad",
                "exceeds the 2 pi (about 6.3) 2-D limit by a wide margin",
                "Check units: this field is per radian.",
            );
        } else if a.cl_alpha_per_rad > 0.0 && a.cl_alpha_per_rad < 0.5 {
            v.warn("aero.cl_alpha_per_rad", "is very low: looks like a value per degree, which would make the gust loads far too small", "Check units: this field is per radian (a value per degree times 57.3).");
        }
        for (i, d) in a.sectional.iter().enumerate() {
            let p = format!("aero.sectional[{i}]");
            if !c.surfaces.iter().any(|s| s.name == d.surface) {
                v.err(
                    format!("{p}.surface"),
                    format!("'{}' is not a surface in this contract", d.surface),
                    "Use the exact surface name.",
                );
            }
            if d.eta.len() != d.cl_c_over_cref.len() || d.eta.len() < 2 {
                v.err(
                    format!("{p}.eta"),
                    "eta and cl_c_over_cref must have the same length, at least 2",
                    "Provide one value per span station.",
                );
            }
            if d.eta.windows(2).any(|w| w[1] <= w[0])
                || d.eta.iter().any(|e| !(0.0..=1.0).contains(e))
            {
                v.err(
                    format!("{p}.eta"),
                    "must be strictly increasing within 0..1",
                    "Stations are fractions of semi-span from root to tip.",
                );
            }
            if !d.cm_c4.is_empty() && d.cm_c4.len() != d.eta.len() {
                v.err(
                    format!("{p}.cm_c4"),
                    "length differs from eta",
                    "Give cm_c4 per station or leave it empty.",
                );
            }
        }
    } else {
        v.warn("aero", "missing", "Needed for the V-n envelope (cl_alpha) and span loading; add it from AVIDES or a tool run.");
    }

    // Mass.
    if c.mass.items.is_empty() {
        v.err(
            "mass.items",
            "no mass items",
            "Add at least the structure, powerplant, payload and fuel items with positions.",
        );
    }
    for (i, m) in c.mass.items.iter().enumerate() {
        let p = format!("mass.items[{i}]");
        if let Some(sw) = &m.spanwise {
            if !c.surfaces.iter().any(|s| s.name == sw.surface) {
                v.err(
                    format!("{p}.spanwise.surface"),
                    format!("no surface named '{}'", sw.surface),
                    "Use the name of an entry in [[surfaces]].",
                );
            }
            if !(0.0 <= sw.eta_start && sw.eta_start < sw.eta_end && sw.eta_end <= 1.0) {
                v.err(
                    format!("{p}.spanwise"),
                    format!(
                        "needs 0 <= eta_start < eta_end <= 1, got {} and {}",
                        sw.eta_start, sw.eta_end
                    ),
                    "Give span fractions with 0 at the root and 1 at the tip.",
                );
            }
            if sw.pitch_radius_of_gyration_frac.is_some()
                && c.surfaces
                    .iter()
                    .any(|s| s.name == sw.surface && s.kind != SurfaceKind::Wing)
            {
                v.warn(
                    format!("{p}.spanwise.pitch_radius_of_gyration_frac"),
                    format!("not used: '{}' is not a wing", sw.surface),
                    "Only the wing root torque uses it; remove it here.",
                );
            }
            if let Some(r) = sw.pitch_radius_of_gyration_frac {
                if !(r > 0.0 && r < 1.0) {
                    v.err(
                        format!("{p}.spanwise.pitch_radius_of_gyration_frac"),
                        format!("{r} is not between 0 and 1"),
                        "Give the radius of gyration in pitch as a fraction of the local chord, about 0.2 to 0.3 for a wing section.",
                    );
                }
            }
        }
        if !(m.mass_kg.is_finite() && m.mass_kg >= 0.0) {
            v.err(
                format!("{p}.mass_kg"),
                format!("{} is not a finite non-negative mass", m.mass_kg),
                "Masses are in kg.",
            );
        }
        v.finite3(&format!("{p}.position_m"), m.position_m);
        if m.name.trim().is_empty() {
            v.err(
                format!("{p}.name"),
                "is empty",
                "Name every item; load cases list them.",
            );
        }
    }
    let total: f64 = c.mass.items.iter().map(|m| m.mass_kg).sum();
    if c.aircraft.mtow_kg > 0.0 && total > 0.0 {
        let r = (total - c.aircraft.mtow_kg) / c.aircraft.mtow_kg;
        if r.abs() > 0.02 {
            v.warn("mass.items", format!("items sum to {total:.1} kg, {:.1}% from mtow_kg", r * 100.0), "Add the missing items or correct MTOW; if variable items are not all included at MTOW this is expected.");
        }
    }
    let mut cond_names = HashSet::new();
    for (i, k) in c.mass.conditions.iter().enumerate() {
        let p = format!("mass.conditions[{i}]");
        if !cond_names.insert(k.name.clone()) {
            v.err(
                format!("{p}.name"),
                format!("'{}' is used twice", k.name),
                "Loading condition names must be unique.",
            );
        }
        v.pos(&format!("{p}.mass_kg"), k.mass_kg, "kg");
        v.finite3(&format!("{p}.cg_m"), k.cg_m);
        if k.mass_kg > c.aircraft.mtow_kg * 1.001 {
            v.err(
                format!("{p}.mass_kg"),
                "exceeds mtow_kg",
                "A loading condition cannot exceed MTOW; raise MTOW or fix the mass.",
            );
        }
    }
    weight_balance(c, &mut v);
    if c.mass.conditions.is_empty() && c.mass.loadings.is_empty() && c.mass.envelope.is_none() {
        v.warn("mass.conditions", "none given", "Stage-1 cases need at least MTOW with forward and aft CG; generate them in ALDER or add them.");
    }

    // Propulsion.
    for (i, a) in c.angular_conditions.iter().enumerate() {
        v.pos(
            &format!("angular_conditions[{i}].load_factor"),
            a.load_factor,
            "g",
        );
        for (f, x) in [
            ("pitch_rate_rad_s", a.pitch_rate_rad_s),
            ("yaw_rate_rad_s", a.yaw_rate_rad_s),
        ] {
            if !x.is_finite() || x.abs() > 20.0 {
                v.err(
                    format!("angular_conditions[{i}].{f}"),
                    format!("{x} rad/s is not a plausible airframe angular velocity"),
                    "Give the rate in rad/s (not deg/s); the largest value accepted is 20 rad/s.",
                );
            }
        }
    }
    for (i, l) in c.gear.iter().flat_map(|g| &g.legs).enumerate() {
        for (field, x, unit) in [
            ("axle_height_m", l.axle_height_m, "m"),
            ("max_brake_torque_nm", l.max_brake_torque_nm, "N m"),
            ("swivel_trail_m", l.swivel_trail_m, "m"),
            ("steering_torque_nm", l.steering_torque_nm, "N m"),
            (
                "steering_torque_limit_nm",
                l.steering_torque_limit_nm,
                "N m",
            ),
            ("pedal_steering_ratio_m", l.pedal_steering_ratio_m, "m"),
            ("static_brake_torque_nm", l.static_brake_torque_nm, "N m"),
            ("static_deflection_m", l.static_deflection_m, "m"),
            (
                "max_reaction_deflection_m",
                l.max_reaction_deflection_m,
                "m",
            ),
        ] {
            if let Some(x) = x {
                v.pos(&format!("gear.legs[{i}].{field}"), x, unit);
            }
        }
    }
    if let Some(g) = &c.gear {
        if let Some(p) = g.ski_side_force_point_m {
            v.finite3("gear.ski_side_force_point_m", p);
        }
        if let Some(b) = &g.tail_bumper {
            v.finite3("gear.tail_bumper.position_m", b.position_m);
            v.finite3("gear.tail_bumper", [b.vertical_n, b.drag_n, b.side_n]);
        }
        if let Some(a) = g.tail_down_attitude_deg {
            if !(0.0..=30.0).contains(&a) {
                v.err(
                    "gear.tail_down_attitude_deg",
                    format!("{a} deg is not a plausible ground attitude"),
                    "Give the lesser of the stalling angle and the ground-clearance angle, 0 to 30 degrees nose up.",
                );
            }
        }
        if let Some(x) = g.max_jacking_mass_kg {
            v.pos("gear.max_jacking_mass_kg", x, "kg");
        }
        if let Some(t) = &g.tie_down {
            v.pos("gear.tie_down.reference_area_m2", t.reference_area_m2, "m2");
            v.pos(
                "gear.tie_down.reference_length_m",
                t.reference_length_m,
                "m",
            );
            if let Some(x) = t.max_mass_kg {
                v.pos("gear.tie_down.max_mass_kg", x, "kg");
            }
            v.finite3("gear.tie_down.moment_reference_m", t.moment_reference_m);
            if t.wind.is_empty() || t.points.is_empty() {
                v.err(
                    "gear.tie_down",
                    "needs at least one wind row and one tie-down point",
                    "Give [[gear.tie_down.wind]] rows and [[gear.tie_down.points]].",
                );
            }
            for (i, w) in t.wind.iter().enumerate() {
                v.finite3(&format!("gear.tie_down.wind[{i}].force"), w.force);
                v.finite3(&format!("gear.tie_down.wind[{i}].moment"), w.moment);
                v.finite3(
                    &format!("gear.tie_down.wind[{i}].azimuth_deg"),
                    [w.azimuth_deg, 0.0, 0.0],
                );
            }
            for (i, p) in t.points.iter().enumerate() {
                v.finite3(
                    &format!("gear.tie_down.points[{i}].position_m"),
                    p.position_m,
                );
                v.finite3(&format!("gear.tie_down.points[{i}].anchor_m"), p.anchor_m);
                if p.anchor_m[2] >= p.position_m[2] {
                    v.err(
                        format!("gear.tie_down.points[{i}].anchor_m"),
                        "the anchor is not below the tie-down point",
                        "Give the ground anchor position in the airplane frame.",
                    );
                }
            }
        }
        for (list, points) in [
            ("jack_points", &g.jack_points),
            ("tow_points", &g.tow_points),
        ] {
            for (i, p) in points.iter().enumerate() {
                v.finite3(&format!("gear.{list}[{i}].position_m"), p.position_m);
            }
        }
    }
    for (i, s) in c.surfaces.iter().enumerate() {
        let p = format!("surfaces[{i}]");
        if (s.supported_by_vertical_tail.is_some() || s.fin_interference.is_some())
            && s.kind != SurfaceKind::Htail
        {
            v.err(
                p.clone(),
                "supported_by_vertical_tail and fin_interference belong on the horizontal tail",
                "Move them to the surface of kind \"htail\".",
            );
        }
        if let Some(f) = &s.fin_interference {
            if !(f.force_height_m.is_finite() && f.induced_load_ratio.is_finite()) {
                v.err(
                    format!("{p}.fin_interference"),
                    "force_height_m and induced_load_ratio must be numbers",
                    "Give both from the aerodynamic data (0 if negligible).",
                );
            }
            if f.endplate_factor
                .is_some_and(|k| !(k >= 1.0 && k.is_finite()))
            {
                v.err(
                    format!("{p}.fin_interference.endplate_factor"),
                    "must be at least 1",
                    "Give the end-plate factor on the fin loading, or leave it out.",
                );
            }
        }
    }
    for (i, l) in c.empennage_loads.iter().enumerate() {
        let p = format!("empennage_loads[{i}]");
        if !(l.left_n.is_finite() && l.right_n.is_finite()) {
            v.err(
                p.clone(),
                "left_n and right_n must be numbers",
                "Give the load on each half in newtons, positive up.",
            );
        }
        if !c
            .surfaces
            .iter()
            .any(|s| s.name == l.surface && s.kind == SurfaceKind::Htail)
        {
            v.err(
                format!("{p}.surface"),
                "is not a horizontal tail surface",
                "Name the surface of kind \"htail\" the load acts on.",
            );
        }
    }
    validate_gear_dynamics(c, &mut v);
    for (i, p) in c.propulsion.iter().enumerate() {
        if let Some(f) = &p.engine_failure {
            let q = format!("propulsion[{i}].engine_failure");
            v.pos(&format!("{q}.thrust_decay_s"), f.thrust_decay_s, "s");
            for (field, x) in [
                ("windmill_drag_n", Some(f.windmill_drag_n)),
                ("disconnect_drag_n", f.disconnect_drag_n),
                ("disconnect_decay_s", f.disconnect_decay_s),
            ] {
                if x.is_some_and(|x| !(x >= 0.0 && x.is_finite())) {
                    v.err(
                        format!("{q}.{field}"),
                        "must be zero or positive",
                        "Give the value from the engine-propeller failure data.",
                    );
                }
            }
        }
        v.finite3(&format!("propulsion[{i}].position_m"), p.position_m);
        v.pos(&format!("propulsion[{i}].mass_kg"), p.mass_kg, "kg");
        if let Some(i_o) = p.inertia_kgm2 {
            for x in i_o {
                v.pos(&format!("propulsion[{i}].inertia_kgm2"), x, "kg m2");
            }
        }
        mount_modes(i, p, &mut v);
        if p.propeller_blades.is_some_and(|n| n < 2) {
            v.err(
                format!("propulsion[{i}].propeller_blades"),
                "a propeller has at least two blades",
                "Give the number of blades, 2 or more.",
            );
        }
        if let Some(x) = p.prop_polar_inertia_kgm2 {
            v.pos(
                &format!("propulsion[{i}].prop_polar_inertia_kgm2"),
                x,
                "kg m2",
            );
        }
        if let Some(x) = p.max_continuous_rpm {
            v.pos(&format!("propulsion[{i}].max_continuous_rpm"), x, "rpm");
        }
        for (field, x, unit) in [
            (
                "max_accelerating_torque_nm",
                p.max_accelerating_torque_nm,
                "N m",
            ),
            ("sudden_stop_torque_nm", p.sudden_stop_torque_nm, "N m"),
            (
                "engine_failure_torque_nm",
                p.engine_failure_torque_nm,
                "N m",
            ),
            (
                "rotor_polar_inertia_kgm2",
                p.rotor_polar_inertia_kgm2,
                "kg m2",
            ),
            ("max_rotor_rpm", p.max_rotor_rpm, "rpm"),
            ("limit_torque_factor", p.limit_torque_factor, "-"),
            ("prop_normal_force_n", p.prop_normal_force_n, "N"),
        ] {
            if let Some(x) = x {
                v.pos(&format!("propulsion[{i}].{field}"), x, unit);
            }
        }
        for (k, l) in p.failure_loads.iter().enumerate() {
            v.finite3(
                &format!("propulsion[{i}].failure_loads[{k}].force_n"),
                l.force_n,
            );
            v.finite3(
                &format!("propulsion[{i}].failure_loads[{k}].moment_nm"),
                l.moment_nm,
            );
        }
        // Part 25 turbine engines: torque (25.361), failure (25.362) and gyroscopic (25.371) data.
        if c.aircraft.cert_basis.is_part25() && p.kind.is_turbine() {
            let mut need = vec![
                (
                    "sudden_stop_torque_nm",
                    p.sudden_stop_torque_nm.is_none(),
                    if p.kind == PropulsorKind::Apu {
                        "the 25.361(b)(1) APU sudden-deceleration case"
                    } else {
                        "the 25.361(a)(3)(i) sudden-stop torque case"
                    },
                ),
                (
                    "engine_failure_torque_nm",
                    p.engine_failure_torque_nm.is_none() && p.kind != PropulsorKind::Apu,
                    "the 25.362 engine failure loads",
                ),
                (
                    "rotor_polar_inertia_kgm2",
                    p.rotor_polar_inertia_kgm2.is_none() && p.prop_polar_inertia_kgm2.is_none(),
                    "the 25.371 gyroscopic loads (needs this or prop_polar_inertia_kgm2, and the matching rpm)",
                ),
                (
                    "max_rotor_rpm",
                    p.max_rotor_rpm.is_none() && p.max_continuous_rpm.is_none(),
                    "the 25.371 gyroscopic loads (needs this or max_continuous_rpm, and the matching inertia)",
                ),
            ];
            if p.kind != PropulsorKind::Turboprop {
                need.insert(
                    0,
                    (
                        "max_accelerating_torque_nm",
                        p.max_accelerating_torque_nm.is_none(),
                        "the 25.361(a)(2)(ii) maximum accelerating torque cases",
                    ),
                );
            }
            for (field, missing, what) in need {
                if missing {
                    v.warn(
                        format!("propulsion[{i}].{field}"),
                        format!("not given: ALDER does not compute {what} for '{}'", p.name),
                        format!("Add {field} to this [[propulsion]] entry (contract 0.8) from the engine manufacturer."),
                    );
                }
            }
        }
        // 23.371 gyroscopic loads need the propeller inertia, the speed and the sense of rotation.
        if c.aircraft.cert_basis.is_part23() && p.kind.drives_propeller() {
            for (field, missing, effect) in [
                (
                    "prop_polar_inertia_kgm2",
                    p.prop_polar_inertia_kgm2.is_none(),
                    "no propeller polar moment of inertia",
                ),
                (
                    "max_continuous_rpm",
                    p.max_continuous_rpm.is_none(),
                    "no maximum continuous rpm",
                ),
            ] {
                if missing {
                    v.warn(
                        format!("propulsion[{i}].{field}"),
                        format!("{effect}: the 23.371 gyroscopic load of '{}' is not computed", p.name),
                        format!("Add {field} to this [[propulsion]] entry (contract 0.7) so `alder engine` can give the gyroscopic moments."),
                    );
                }
            }
            if p.rotation_sense.is_none() {
                v.warn(
                    format!("propulsion[{i}].rotation_sense"),
                    format!("no sense of rotation: the 23.371 gyroscopic moments of '{}' are given without a sign", p.name),
                    "Add rotation_sense = \"clockwise\" or \"counterclockwise\" (seen from behind, the pilot's view).",
                );
            }
        }
    }

    special_checks(c, &mut v);
    validate_high_lift(c, &mut v);
    validate_flight_effects(c, &mut v);

    // Structure.
    if let Some(st) = &c.structure {
        if !(st.ultimate_factor.is_finite() && st.ultimate_factor >= 1.0) {
            v.err(
                "structure.ultimate_factor",
                "must be at least 1.0",
                "The ultimate factor on limit is normally 1.5.",
            );
        } else if st.ultimate_factor < 1.5 - 1e-9 {
            if civil_basis(c.aircraft.cert_basis) {
                v.err(
                    "structure.ultimate_factor",
                    "is below the factor of safety of 1.5 (23.303, 25.303)",
                    "Use 1.5 or more.",
                );
            } else {
                v.warn(
                    "structure.ultimate_factor",
                    "is below the usual factor of safety of 1.5",
                    "Confirm that your requirements allow it.",
                );
            }
        }
        for (i, m) in st.materials.iter().enumerate() {
            let p = format!("structure.materials[{i}]");
            if m.allowable_source.trim().is_empty() {
                v.err(format!("{p}.allowable_source"), "is empty", "Cite the source of the allowables (e.g. MMPDS table); unsourced allowables are not accepted.");
            }
            v.pos(&format!("{p}.youngs_modulus_pa"), m.youngs_modulus_pa, "Pa");
            v.pos(&format!("{p}.yield_pa"), m.yield_pa, "Pa");
            for (n, x) in [
                ("compressive_yield_pa", m.compressive_yield_pa),
                ("shear_ultimate_pa", m.shear_ultimate_pa),
                ("shear_yield_pa", m.shear_yield_pa),
            ] {
                if let Some(x) = x {
                    v.pos(&format!("{p}.{n}"), x, "Pa");
                }
            }
            if m.ultimate_pa < m.yield_pa {
                v.err(
                    format!("{p}.ultimate_pa"),
                    "is below yield_pa",
                    "Check the allowables.",
                );
            }
        }
    }

    // Wing box (preliminary section margins).
    if let Some(b) = &c.wing_box {
        let surf = match b.surface.as_deref() {
            Some(n) => c.surfaces.iter().find(|s| s.name == n),
            None => c.surfaces.iter().find(|s| s.kind == SurfaceKind::Wing),
        };
        match surf {
            None => v.err(
                "wing_box.surface",
                match b.surface.as_deref() {
                    Some(n) => format!("no surface named '{n}'"),
                    None => "the contract has no wing for the box".to_string(),
                },
                "Name one of the surfaces, or add the wing to [[surfaces]].",
            ),
            Some(s) if s.kind != SurfaceKind::Wing => v.err(
                "wing_box.surface",
                format!("'{}' is not a wing", s.name),
                "The box check supports wings only.",
            ),
            _ => {}
        }
        let mats = c
            .structure
            .as_ref()
            .map(|s| &s.materials[..])
            .unwrap_or(&[]);
        for (f, name) in [
            ("cap_material", &b.cap_material),
            ("skin_material", &b.skin_material),
            ("web_material", &b.web_material),
        ] {
            if !mats.iter().any(|m| &m.name == name) {
                v.err(
                    format!("wing_box.{f}"),
                    format!("no material named '{name}' in [structure].materials"),
                    "Add the material with its sourced allowables to [[structure.materials]], or fix the name.",
                );
            }
        }
        if b.sections.is_empty() {
            v.err(
                "wing_box.sections",
                "no sections",
                "Add at least one [[wing_box.sections]] entry.",
            );
        }
        check_box_sections(&mut v, "wing_box", &b.sections);
    }

    // Tail boxes.
    let mut tails = HashSet::new();
    for (k, b) in c.tail_boxes.iter().enumerate() {
        let p = format!("tail_boxes[{k}]");
        if !c.surfaces.iter().any(|s| {
            s.name == b.surface && matches!(s.kind, SurfaceKind::Htail | SurfaceKind::Vtail)
        }) {
            v.err(
                format!("{p}.surface"),
                format!(
                    "'{}' is not a horizontal or vertical tail surface",
                    b.surface
                ),
                "Name an htail or vtail from [[surfaces]].",
            );
        }
        if !tails.insert(b.surface.as_str()) {
            v.err(
                format!("{p}.surface"),
                format!("'{}' already has a box", b.surface),
                "Give one box per tail surface.",
            );
        }
        for (f, name) in [
            ("cap_material", &b.cap_material),
            ("skin_material", &b.skin_material),
            ("web_material", &b.web_material),
        ] {
            let known = c
                .structure
                .as_ref()
                .is_some_and(|s| s.materials.iter().any(|m| &m.name == name));
            if !known {
                v.err(
                    format!("{p}.{f}"),
                    format!("no material named '{name}' in [structure].materials"),
                    "Add the material with its sourced allowables to [[structure.materials]], or fix the name.",
                );
            }
        }
        if let Some(fr) = &b.cp_chord_fracs {
            if fr.is_empty()
                || fr
                    .iter()
                    .any(|x| !(x.is_finite() && (0.0..=1.0).contains(x)))
            {
                v.err(
                    format!("{p}.cp_chord_fracs"),
                    "must list chord fractions between 0 and 1",
                    "For example [0.25, 0.5], or leave it out.",
                );
            }
        }
        if b.sections.is_empty() {
            v.err(
                format!("{p}.sections"),
                "no sections",
                "Add at least one section.",
            );
        }
        check_box_sections(&mut v, &p, &b.sections);
    }

    // Fuselage box.
    if let Some(b) = &c.fuselage_box {
        if c.fuselage.is_none() {
            v.err(
                "fuselage_box",
                "needs [fuselage] for the loads",
                "Add [fuselage] with length_m, max_width_m, max_height_m and pressurised.",
            );
        }
        for (f, name) in [
            ("skin_material", &b.skin_material),
            ("stringer_material", &b.stringer_material),
        ] {
            let known = c
                .structure
                .as_ref()
                .is_some_and(|s| s.materials.iter().any(|m| &m.name == name));
            if !known {
                v.err(
                    format!("fuselage_box.{f}"),
                    format!("no material named '{name}' in [structure].materials"),
                    "Add the material with its sourced allowables to [[structure.materials]], or fix the name.",
                );
            }
        }
        if b.stations.is_empty() {
            v.err(
                "fuselage_box.stations",
                "no stations",
                "Add at least one [[fuselage_box.stations]] entry.",
            );
        }
        let mut last = f64::NEG_INFINITY;
        for (i, s) in b.stations.iter().enumerate() {
            let p = format!("fuselage_box.stations[{i}]");
            if !(s.x_m.is_finite() && s.x_m > last) {
                v.err(
                    format!("{p}.x_m"),
                    "must increase along the list",
                    "List the stations from nose to tail.",
                );
            }
            last = s.x_m;
            v.pos(&format!("{p}.skin_thickness_m"), s.skin_thickness_m, "m");
            v.pos(&format!("{p}.frame_pitch_m"), s.frame_pitch_m, "m");
            v.pos(&format!("{p}.stringer.area_m2"), s.stringer.area_m2, "m2");
            v.pos(
                &format!("{p}.stringer.thickness_m"),
                s.stringer.thickness_m,
                "m",
            );
            for (n, x) in [
                ("width_m", s.width_m),
                ("height_m", s.height_m),
                (
                    "stringer.radius_of_gyration_m",
                    s.stringer.radius_of_gyration_m,
                ),
            ] {
                if let Some(x) = x {
                    v.pos(&format!("{p}.{n}"), x, "m");
                }
            }
            if s.stringers < 4 {
                v.err(
                    format!("{p}.stringers"),
                    "must be 4 or more",
                    "Count the stringers around the section.",
                );
            }
            if s.stringer.corners == 0 {
                v.err(
                    format!("{p}.stringer.corners"),
                    "must be 1 or more",
                    "Count the corners of the stringer cross-section.",
                );
            }
            if s.end_fixity
                .is_some_and(|e| !(e.is_finite() && (0.25..=4.0).contains(&e)))
            {
                v.err(
                    format!("{p}.end_fixity"),
                    "must be between 0.25 and 4",
                    "Use 1 for pin ends unless tests justify more.",
                );
            }
        }
    }

    // Longitudinal data (pitch and tail coupling of the vertical gust).
    if let Some(l) = &c.longitudinal {
        for (n, x, u) in [
            ("iyy_kgm2", l.iyy_kgm2, "kg m2"),
            (
                "htail_dynamic_pressure_ratio",
                l.htail_dynamic_pressure_ratio,
                "(ratio)",
            ),
            (
                "htail_lift_slope_per_rad",
                l.htail_lift_slope_per_rad,
                "per rad",
            ),
            (
                "fuselage_normal_force_slope_per_rad",
                l.fuselage_normal_force_slope_per_rad,
                "per rad",
            ),
        ] {
            if let Some(x) = x {
                v.pos(&format!("longitudinal.{n}"), x, u);
            }
        }
        if let Some(x) = l.downwash_gradient {
            if !(x.is_finite() && (0.0..1.0).contains(&x)) {
                v.err(
                    "longitudinal.downwash_gradient",
                    format!("must be between 0 and 1, got {x}"),
                    "Give d(epsilon)/d(alpha) at the horizontal tail, usually 0.3 to 0.6.",
                );
            }
        }
        if l.fuselage_normal_force_slope_per_rad.is_some() != l.fuselage_ac_x_m.is_some() {
            v.err(
                "longitudinal.fuselage_ac_x_m",
                "fuselage_normal_force_slope_per_rad and fuselage_ac_x_m must be given together",
                "Give both the fuselage normal-force slope and the x position of its centre, or neither.",
            );
        }
        if let Some(x) = l.fuselage_ac_x_m {
            if !x.is_finite() {
                v.err(
                    "longitudinal.fuselage_ac_x_m",
                    format!("must be a finite number, got {x}"),
                    "Give the x position (m, aft positive) of the centre of the fuselage normal force.",
                );
            }
        }
        if !c.surfaces.iter().any(|s| s.kind == SurfaceKind::Htail) {
            v.err(
                "longitudinal",
                "present but the contract has no horizontal tail",
                "Add the horizontal tail ([[surfaces]] with kind = \"htail\") or remove [longitudinal].",
            );
        }
    }

    // Directional data (lateral gust analysis).
    if let Some(d) = &c.directional {
        for (n, x, u) in [
            ("izz_kgm2", d.izz_kgm2, "kg m2"),
            ("ixx_kgm2", d.ixx_kgm2, "kg m2"),
            (
                "fin_dynamic_pressure_ratio",
                d.fin_dynamic_pressure_ratio,
                "(ratio)",
            ),
            ("fin_sidewash_factor", d.fin_sidewash_factor, "(factor)"),
            (
                "body_side_force_per_rad",
                d.body_side_force_per_rad,
                "per rad",
            ),
        ] {
            if let Some(x) = x {
                v.pos(&format!("directional.{n}"), x, u);
            }
        }
        if let Some(x) = d.body_cn_beta_per_rad {
            if !x.is_finite() {
                v.err(
                    "directional.body_cn_beta_per_rad",
                    "must be a finite number",
                    "Give the destabilising yaw-moment slope per radian, positive for a destabilising body.",
                );
            }
        }
    }

    inertia_consistency(c, &mut v);

    // Flexible modes (25.341 dynamic analysis).
    for (i, m) in c.flexible.iter().enumerate() {
        let p = format!("flexible[{i}]");
        if m.source.trim().is_empty() {
            v.err(
                format!("{p}.source"),
                "is empty",
                "Name the model the modes come from (tool, model, revision); it is written into every result.",
            );
        }
        let surf_name = m.surface.as_deref();
        let surf = c.surfaces.iter().find(|s| match surf_name {
            Some(n) => s.name == n,
            None => s.kind == SurfaceKind::Wing,
        });
        if surf.is_none() {
            v.err(
                format!("{p}.surface"),
                match surf_name {
                    Some(n) => format!("no surface named '{n}'"),
                    None => "the contract has no wing to put the modes on".to_string(),
                },
                "Name one of the surfaces, or add the wing to [[surfaces]].",
            );
        }
        if let Some(sf) = surf {
            let antisym = m.symmetry == ModeSymmetry::Antisymmetric;
            let ok = sf.kind == SurfaceKind::Wing || (antisym && sf.kind == SurfaceKind::Vtail);
            if !ok {
                v.err(
                    format!("{p}.surface"),
                    format!(
                        "'{}' is not a wing{}; only wing modes{} are supported",
                        sf.name,
                        if antisym { " or vertical tail" } else { "" },
                        if antisym {
                            " and vertical tail modes"
                        } else {
                            ""
                        }
                    ),
                    if antisym {
                        "Tabulate antisymmetric modes on the wing or the vertical tail surface."
                    } else {
                        "Tabulate the modes on the wing surface."
                    },
                );
            }
        }
        if m.modes.is_empty() {
            v.err(
                format!("{p}.modes"),
                "no modes",
                "List at least one elastic mode, or remove the [[flexible]] entry to analyse a rigid airplane.",
            );
        }
        if m.modes.iter().any(|k| !k.twist_rad_per_m.is_empty())
            && surf.is_some_and(|s| s.kind == SurfaceKind::Wing && s.elastic_axis_frac.is_none())
        {
            v.warn(
                format!("{p}.modes"),
                "the wing has no elastic_axis_frac; the mode twist is taken about 0.40 chord (estimated)",
                "Give the chord fraction of the line on which the mode shapes are tabulated.",
            );
        }
        for (j, k) in m.modes.iter().enumerate() {
            let q = format!("{p}.modes[{j}]");
            v.pos(&format!("{q}.frequency_hz"), k.frequency_hz, "Hz");
            v.pos(
                &format!("{q}.generalised_mass_kg"),
                k.generalised_mass_kg,
                "kg",
            );
            match k.damping_ratio {
                Some(z) if !(z.is_finite() && (0.0..1.0).contains(&z)) => v.err(
                    format!("{q}.damping_ratio"),
                    format!("{z} is outside 0 to 1"),
                    "Give the critical damping ratio, e.g. 0.02.",
                ),
                None => v.warn(
                    format!("{q}.damping_ratio"),
                    "absent: 0.015 of critical is assumed (AC 25.341-1 para 7.3)",
                    "Give the measured or analysed critical damping ratio; the assumed value is flagged estimated in results.",
                ),
                _ => {}
            }
            if !k.twist_rad_per_m.is_empty() {
                if surf.is_some_and(|s| s.kind != SurfaceKind::Wing) {
                    v.err(
                        format!("{q}.twist_rad_per_m"),
                        "twist is only used in wing modes; the fin model does not take it",
                        "Remove the twist from the vertical tail modes.",
                    );
                } else if k.twist_rad_per_m.len() != k.eta.len()
                    || k.twist_rad_per_m.iter().any(|x| !x.is_finite())
                {
                    v.err(
                        format!("{q}.twist_rad_per_m"),
                        "must have one finite value for each eta station",
                        "Give the nose-up twist in radians at the same stations as phi.",
                    );
                }
            }
            let ok_len = k.eta.len() == k.phi.len() && k.eta.len() >= 2;
            if !ok_len {
                v.err(
                    format!("{q}.eta"),
                    "eta and phi must have the same length, at least 2",
                    "Tabulate the mode shape at two or more span stations.",
                );
            } else {
                let mono = k.eta.windows(2).all(|w| w[1] > w[0]);
                let range = k.eta.iter().all(|e| (0.0..=1.0).contains(e));
                if !(mono && range) || k.eta.iter().chain(k.phi.iter()).any(|x| !x.is_finite()) {
                    v.err(
                        format!("{q}.eta"),
                        "stations must be finite, strictly increasing and within 0 to 1 (fraction of semi-span)",
                        "Give eta from the root (0) to the tip (1) and finite shape values.",
                    );
                }
            }
        }
    }

    // Provenance.
    if c.provenance.is_empty() {
        v.warn(
            "provenance",
            "empty",
            "Add an entry per producing tool so results trace back to their sources.",
        );
    }
    for (i, p) in c.provenance.iter().enumerate() {
        if p.basis == Basis::Estimated {
            v.warn(
                format!("provenance[{i}]"),
                format!("'{}' is estimated", p.covers),
                "Reports will flag results that use this section as estimated.",
            );
        }
    }

    let mut out = v.0;
    let more = super::plausibility::check(c, &out);
    out.extend(more);
    out.sort_by(|a, b| b.severity.cmp(&a.severity).then(a.path.cmp(&b.path)));
    out
}

/// Lengthwise items, declared loadings and the weight and CG envelope.
fn weight_balance(c: &Contract, v: &mut V) {
    for (i, m) in c.mass.items.iter().enumerate() {
        let Some(l) = &m.lengthwise else { continue };
        let p = format!("mass.items[{i}].lengthwise");
        if m.spanwise.is_some() {
            v.err(
                p.clone(),
                "an item cannot be both spanwise and lengthwise",
                "Keep one of them; split the item if it is both.",
            );
        }
        if m.position_m[1].abs() > 1e-9 {
            v.err(
                p.clone(),
                "a lengthwise item must be on the centreline (y = 0)",
                "Set the y position to 0.",
            );
        }
        let len = l.x_end_m - l.x_start_m;
        if !(l.x_start_m.is_finite() && l.x_end_m.is_finite() && len > 0.0) {
            v.err(
                p,
                "needs finite x_start_m < x_end_m",
                "Give the stations the item runs between.",
            );
        } else {
            let at = (m.position_m[0] - l.x_start_m) / len;
            if !(1.0 / 3.0 - 1e-6..=2.0 / 3.0 + 1e-6).contains(&at) {
                v.err(
                    p,
                    format!(
                        "position x {} m is not in the middle third of {} to {} m",
                        m.position_m[0], l.x_start_m, l.x_end_m
                    ),
                    "Narrow or move the range, or split the item into two.",
                );
            }
        }
    }

    let mut names = HashSet::new();
    for (i, l) in c.mass.loadings.iter().enumerate() {
        let p = format!("mass.loadings[{i}]");
        let lower = l.name.to_lowercase();
        if l.name.trim().is_empty() || !names.insert(l.name.clone()) {
            v.err(
                format!("{p}.name"),
                "is empty or used twice",
                "Give every loading its own name.",
            );
        }
        if ["full load", "no ", "forward limit ", "aft limit "]
            .iter()
            .any(|r| lower == r.trim_end() || (r.ends_with(' ') && lower.starts_with(r)))
        {
            v.err(
                format!("{p}.name"),
                format!("'{}' is a name ALDER gives its own conditions", l.name),
                "Choose a name that does not start with 'no', 'forward limit' or 'aft limit' and is not 'full load'.",
            );
        }
        let mut listed = HashSet::new();
        for (k, f) in l.fill.iter().enumerate() {
            let q = format!("{p}.fill[{k}]");
            let hits: Vec<_> = c.mass.items.iter().filter(|m| m.name == f.item).collect();
            if hits.len() != 1 {
                v.err(
                    format!("{q}.item"),
                    format!("'{}' names {} mass items", f.item, hits.len()),
                    "Use the name of exactly one entry in [[mass.items]].",
                );
                continue;
            }
            if !listed.insert(f.item.clone()) {
                v.err(format!("{q}.item"), "listed twice", "List each item once.");
            }
            if !hits[0].variable {
                v.err(
                    format!("{q}.item"),
                    format!("'{}' is not variable, so it is always carried", f.item),
                    "Set variable = true on the item, or remove it from the loading.",
                );
            }
            if f.fraction.is_some() && f.mass_kg.is_some() {
                v.err(
                    q.clone(),
                    "give fraction or mass_kg, not both",
                    "Remove one.",
                );
            }
            if f.fraction.is_some_and(|x| !(0.0..=1.0).contains(&x)) {
                v.err(
                    format!("{q}.fraction"),
                    "must be 0 to 1",
                    "It is the share of the item carried.",
                );
            }
            if f.mass_kg
                .is_some_and(|x| !(0.0..=hits[0].mass_kg * 1.0001).contains(&x))
            {
                v.err(
                    format!("{q}.mass_kg"),
                    format!("must be 0 to the item mass of {} kg", hits[0].mass_kg),
                    "Raise the item mass to the most it can carry.",
                );
            }
        }
    }

    let Some(e) = &c.mass.envelope else { return };
    let max = e.max_mass_kg.unwrap_or(c.aircraft.mtow_kg);
    v.pos("mass.envelope.min_mass_kg", e.min_mass_kg, "kg");
    if !(e.min_mass_kg < max && max <= c.aircraft.mtow_kg * 1.001) {
        v.err(
            "mass.envelope",
            format!(
                "needs min_mass_kg < max_mass_kg <= mtow_kg, got {} and {max}",
                e.min_mass_kg
            ),
            "Fix the masses; max_mass_kg defaults to MTOW.",
        );
    }
    for (field, range) in [("vertical_m", e.vertical_m), ("lateral_m", e.lateral_m)] {
        if let Some([lo, hi]) = range {
            if !(lo.is_finite() && hi.is_finite() && lo <= hi) {
                v.err(
                    format!("mass.envelope.{field}"),
                    "needs [lowest, highest] with finite values",
                    "Give the two limits of the CG position in metres.",
                );
            }
        }
    }
    let has_wing = crate::loading::wing_mac(c).is_some();
    let mut ok = true;
    for (side, pts) in [("forward", &e.forward), ("aft", &e.aft)] {
        let p = format!("mass.envelope.{side}");
        if pts.is_empty() {
            v.err(
                p.clone(),
                "no limit points",
                "Give at least one { mass_kg, x_m } or { mass_kg, pct_mac }.",
            );
            ok = false;
        }
        if pts.windows(2).any(|w| w[1].mass_kg <= w[0].mass_kg) {
            v.err(
                p.clone(),
                "masses must increase from point to point",
                "Order the points by mass.",
            );
            ok = false;
        }
        for (k, q) in pts.iter().enumerate() {
            let value = q.x_m.xor(q.pct_mac);
            if !(q.mass_kg.is_finite() && value.is_some_and(f64::is_finite)) {
                v.err(
                    format!("{p}[{k}]"),
                    "needs a mass and exactly one of x_m and pct_mac",
                    "Give the limit in metres or in percent MAC.",
                );
                ok = false;
            } else if q.pct_mac.is_some() && !has_wing {
                v.err(
                    format!("{p}[{k}].pct_mac"),
                    "percent MAC needs a wing surface",
                    "Add the wing or give x_m.",
                );
                ok = false;
            }
        }
    }
    if ok {
        if let Some(lim) = crate::loading::limits(c) {
            if lim
                .corner_masses(None)
                .iter()
                .any(|&m| lim.at(m).0 > lim.at(m).1)
            {
                v.err(
                    "mass.envelope",
                    "the forward limit lies aft of the aft limit",
                    "Check the two lists are not swapped.",
                );
            }
        }
    }
}

/// Sections of a wing or tail box.
fn check_box_sections(v: &mut V, path: &str, sections: &[WingBoxSection]) {
    let mut last = -1.0_f64;
    for (i, s) in sections.iter().enumerate() {
        let p = format!("{path}.sections[{i}]");
        if !(s.eta.is_finite() && (0.0..=1.0).contains(&s.eta) && s.eta > last) {
            v.err(
                format!("{p}.eta"),
                format!(
                    "must lie between 0 and 1 and increase along the list, got {}",
                    s.eta
                ),
                "List the sections from the root to the tip with a larger eta each time.",
            );
        }
        last = s.eta;
        for (n, x, u) in [
            ("depth_m", s.depth_m, "m"),
            ("width_m", s.width_m, "m"),
            ("upper_cap_area_m2", s.upper_cap_area_m2, "m2"),
            ("lower_cap_area_m2", s.lower_cap_area_m2, "m2"),
            ("upper_skin_thickness_m", s.upper_skin_thickness_m, "m"),
            ("lower_skin_thickness_m", s.lower_skin_thickness_m, "m"),
            ("front_web_thickness_m", s.front_web_thickness_m, "m"),
            ("rear_web_thickness_m", s.rear_web_thickness_m, "m"),
        ] {
            v.pos(&format!("{p}.{n}"), x, u);
        }
        for (n, x) in [
            ("panel_width_m", s.panel_width_m),
            ("rib_pitch_m", s.rib_pitch_m),
        ] {
            if let Some(x) = x {
                v.pos(&format!("{p}.{n}"), x, "m");
            }
        }
        for (n, st) in [
            ("upper_stiffener", &s.upper_stiffener),
            ("lower_stiffener", &s.lower_stiffener),
        ] {
            if let Some(st) = st {
                let q = format!("{p}.{n}");
                if st.corners == 0 {
                    v.err(
                            format!("{q}.corners"),
                            "must be 1 or more",
                            "Count the corners of the stringer cross-section (1 = angle, 2 = Z or channel, 3 or more = hat and lipped shapes).",
                        );
                }
                v.pos(&format!("{q}.area_m2"), st.area_m2, "m2");
                v.pos(&format!("{q}.thickness_m"), st.thickness_m, "m");
                if st
                    .cladding_fraction
                    .is_some_and(|x| !(0.0..0.5).contains(&x))
                {
                    v.err(
                        format!("{q}.cladding_fraction"),
                        "must be from 0 up to 0.5",
                        "Give the total cladding thickness over the total thickness (0.10 for alclad 2024-T3, 0.08 for alclad 7075-T6).",
                    );
                }
                if let Some(x) = st.cladding_stress_ratio {
                    if !(0.0..=1.0).contains(&x) {
                        v.err(
                            format!("{q}.cladding_stress_ratio"),
                            "must be from 0 to 1",
                            "Give the cladding stress over the buckling stress of the section, or leave it out.",
                        );
                    }
                    if st.cladding_fraction.is_none() {
                        v.err(
                            format!("{q}.cladding_fraction"),
                            "is needed with cladding_stress_ratio",
                            "Give the cladding fraction, or remove cladding_stress_ratio.",
                        );
                    }
                }
                if let Some(r) = st.radius_of_gyration_m {
                    v.pos(&format!("{q}.radius_of_gyration_m"), r, "m");
                    if s.rib_pitch_m.is_none() {
                        v.err(
                            format!("{p}.rib_pitch_m"),
                            "is needed for the column check of the stringer",
                            "Give the rib pitch, which is the column length.",
                        );
                    }
                }
            }
        }
        if let Some(c) = s.end_fixity {
            if !(c.is_finite() && (0.25..=4.0).contains(&c)) {
                v.err(
                    format!("{p}.end_fixity"),
                    format!("must be between 0.25 (cantilever) and 4 (both ends fixed), got {c}"),
                    "Use 1 for pin ends unless tests justify more.",
                );
            }
        }
        check_joints(v, &p, &s.joints);
        for (k, j) in s.joints.iter().enumerate() {
            let area = match j.element {
                JointElement::UpperCap => s.upper_cap_area_m2,
                JointElement::LowerCap => s.lower_cap_area_m2,
                _ => continue,
            };
            let hole = j.hole_diameter_m.unwrap_or(j.fastener_diameter_m);
            if f64::from(j.rows.unwrap_or(1)) * hole * j.sheet_thickness_m.unwrap_or(0.0) >= area {
                v.err(
                    format!("{p}.joints[{k}].rows"),
                    "the holes take away the whole cap area",
                    "Check the holes in one cross-section, the thickness and the cap area.",
                );
            }
        }
    }
}

/// Fastened joints of a box section.
fn check_joints(v: &mut V, path: &str, joints: &[BoxJoint]) {
    let mut names = std::collections::HashSet::new();
    for (i, j) in joints.iter().enumerate() {
        let p = format!("{path}.joints[{i}]");
        if j.name.trim().is_empty() || !names.insert(j.name.as_str()) {
            v.err(
                format!("{p}.name"),
                "must be non-empty and unique within the section",
                "Give each joint its own name.",
            );
        }
        if j.allowable_source.trim().is_empty() {
            v.err(
                format!("{p}.allowable_source"),
                "is empty",
                "Cite the source of the fastener and bearing allowables.",
            );
        }
        v.pos(
            &format!("{p}.fastener_diameter_m"),
            j.fastener_diameter_m,
            "m",
        );
        v.pos(&format!("{p}.edge_distance_m"), j.edge_distance_m, "m");
        v.pos(&format!("{p}.fastener_shear_n"), j.fastener_shear_n, "N");
        v.pos(
            &format!("{p}.bearing_ultimate_pa"),
            j.bearing_ultimate_pa,
            "Pa",
        );
        for (n, x, u) in [
            ("hole_diameter_m", j.hole_diameter_m, "m"),
            ("pitch_m", j.pitch_m, "m"),
            ("sheet_thickness_m", j.sheet_thickness_m, "m"),
            ("bearing_yield_pa", j.bearing_yield_pa, "Pa"),
        ] {
            if let Some(x) = x {
                v.pos(&format!("{p}.{n}"), x, u);
            }
        }
        for (n, x) in [
            ("rows", j.rows),
            ("fasteners", j.fasteners),
            ("shear_planes", j.shear_planes),
        ] {
            if x == Some(0) {
                v.err(
                    format!("{p}.{n}"),
                    "must be 1 or more",
                    "Count at least one.",
                );
            }
        }
        let hole = j.hole_diameter_m.unwrap_or(j.fastener_diameter_m);
        if j.edge_distance_m <= 0.5 * hole {
            v.err(
                format!("{p}.edge_distance_m"),
                "the hole breaks the edge (edge distance not above half the hole diameter)",
                "Increase the edge distance.",
            );
        }
        let cap = matches!(j.element, JointElement::UpperCap | JointElement::LowerCap);
        if cap {
            if j.kind != JointKind::Splice {
                v.err(
                    format!("{p}.kind"),
                    "a cap joint must be a splice",
                    "Attach skins and webs with their own joints and use kind = \"splice\" on caps.",
                );
            }
            if j.fasteners.is_none() {
                v.err(
                    format!("{p}.fasteners"),
                    "is needed for a cap splice",
                    "Give the number of fasteners on one side of the splice.",
                );
            }
            if j.sheet_thickness_m.is_none() {
                v.err(
                    format!("{p}.sheet_thickness_m"),
                    "is needed for a cap splice",
                    "Give the thickness of the thinnest joined member.",
                );
            }
        } else {
            match j.pitch_m {
                None => v.err(
                    format!("{p}.pitch_m"),
                    "is needed for a skin or web joint",
                    "Give the fastener spacing along the joint line.",
                ),
                Some(x) if x <= hole => v.err(
                    format!("{p}.pitch_m"),
                    "must be larger than the hole diameter",
                    "Check the pitch and the diameter.",
                ),
                _ => {}
            }
        }
        match j.fitting_factor {
            Some(f) if !(f.is_finite() && f >= 1.0) => v.err(
                format!("{p}.fitting_factor"),
                "must be at least 1.0",
                "Use 1.15 (23.625(a), 25.625(a)), or 1.0 for a joint covered by test data.",
            ),
            Some(f) if f < 1.15 => v.warn(
                format!("{p}.fitting_factor"),
                format!("{f} is below 1.15, which needs a joint design based on comprehensive test data (23.625(b), 25.625(b))"),
                "Keep the test evidence with the project, or use 1.15.",
            ),
            _ => {}
        }
        if j.edge_distance_m < 1.5 * j.fastener_diameter_m {
            v.warn(
                format!("{p}.edge_distance_m"),
                "is below 1.5 fastener diameters (NASA TM X-73305 B1.1.1: 1.5 for a planed or rolled edge, 1.75 for a sheared edge)",
                "Increase the edge distance.",
            );
        }
        if let Some(pitch) = j.pitch_m {
            let d = pitch / j.fastener_diameter_m;
            if !(3.0..=7.0).contains(&d) {
                v.warn(
                    format!("{p}.pitch_m"),
                    format!(
                        "the pitch is {d:.1} diameters; NASA TM X-73305 B1.1.1 asks for 3 to 7"
                    ),
                    "Check the fastener spacing.",
                );
            }
        }
    }
}
