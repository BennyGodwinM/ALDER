//! Dynamic gust and continuous turbulence with a speed-control device extended (25.373(a)).

use alder_core::contract::{Contract, DeviceDirectional, HighLift, SpeedDevice, SurfaceKind};
use alder_core::{gust25, gustlat, turbulence};

fn base() -> Contract {
    let mut c =
        Contract::from_toml_str(include_str!("../../../examples/transport_far25_pitch.toml"))
            .unwrap();
    // one loading condition, two altitudes and one elastic mode keep the dynamic runs short
    for it in c.mass.items.iter_mut() {
        it.variable = false;
    }
    c.speeds.max_operating_altitude_m = Some(c.speeds.design_altitude_m);
    for f in c.flexible.iter_mut() {
        f.modes.truncate(1);
    }
    c
}

/// The rigid airplane, for the tests that do not look at elastic response.
fn rigid() -> Contract {
    let mut c = base();
    c.flexible.clear();
    c
}

/// A spoiler halfway between VC and VD, inboard on the wing.
fn device(c: &Contract) -> SpeedDevice {
    SpeedDevice {
        name: "brake".into(),
        v_design_eas_ms: 0.5 * (c.speeds.vc_eas_ms + c.speeds.vd_eas_ms),
        v_operating_eas_ms: None,
        high_speed_descent: false,
        delta_cl: -0.2,
        cm_ac: -0.08,
        cl_alpha_per_rad: None,
        downwash_gradient: None,
        eta_start: 0.1,
        eta_end: 0.45,
        directional: None,
    }
}

fn with(mut c: Contract, d: SpeedDevice) -> Contract {
    c.high_lift = Some(HighLift {
        speed_devices: vec![d],
        ..Default::default()
    });
    c
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * (1.0 + a.abs()), "{a} vs {b}");
}

#[test]
fn device_rows_stop_at_the_device_speed_and_repeat_the_clean_increments_below_it() {
    let c = base();
    let clean = gust25::compute(&c).unwrap();
    assert!(clean.devices.is_empty());
    let d = device(&c);
    let r = gust25::compute(&with(c.clone(), d.clone())).unwrap();
    // the clean rows are unchanged
    assert_eq!(r.dynamic, clean.dynamic);
    let labels: Vec<&str> = r.devices.iter().map(|x| x.row.label.as_str()).collect();
    assert_eq!(labels, ["B", "C", "DD"]);
    // same lift-curve slope: the increments at VB and VC are those of the clean airplane
    for k in 0..2 {
        for (a, b) in r.devices[k]
            .row
            .channels
            .iter()
            .zip(&clean.dynamic[k].channels)
        {
            close(a.flexible.peak(), b.flexible.peak());
        }
    }
    // the point DD: the device speed, with the gust velocity linear from 1 at VC to 0.5 at VD
    let dd = &r.devices[2];
    close(dd.row.v_eas_ms, d.v_design_eas_ms);
    let at_vc = &r.devices[1].row.channels[0];
    let at_dd = &dd.row.channels[0];
    if at_dd.altitude_m == at_vc.altitude_m {
        close(at_dd.uref_fps, 0.75 * at_vc.uref_fps);
    }
    // 1 g: the totals of the JSON output are 1 g plus and minus the increment
    let json: serde_json::Value = serde_json::from_str(&gust25::to_json(&r)).unwrap();
    let row = &json["speed_devices"][2];
    assert_eq!(row["speed_device"], "brake");
    assert_eq!(row["point"], "DD");
    for ch in row["channels"].as_array().unwrap() {
        if ch["quantity"] == "root_bending" {
            let (p, inc) = (
                ch["one_g"].as_f64().unwrap(),
                ch["limit_increment"].as_f64().unwrap(),
            );
            close(p, dd.one_g.root_bending_nm);
            close(ch["limit_positive"].as_f64().unwrap(), p + inc);
            close(ch["limit_negative"].as_f64().unwrap(), p - inc);
        }
    }
    assert!(r.assumptions.iter().any(|a| a.contains("25.373(a)")));
    assert!(r
        .assumptions
        .iter()
        .any(|a| a.contains("No `cl_alpha_per_rad` for brake")));
}

#[test]
fn an_inboard_spoiler_raises_the_one_g_root_bending_and_a_lower_slope_lowers_the_increment() {
    let c = rigid();
    let mut none = device(&c);
    none.delta_cl = 0.0;
    let flat = gust25::compute(&with(c.clone(), none)).unwrap();
    let spoiler = gust25::compute(&with(c.clone(), device(&c))).unwrap();
    // at the same total lift the lift moves outboard
    let (a, b) = (flat.devices[1].one_g, spoiler.devices[1].one_g);
    assert!(a.root_bending_nm > 0.0 && b.root_bending_nm > a.root_bending_nm);
    close(a.tail_load_n, b.tail_load_n);

    let mut low = device(&c);
    low.cl_alpha_per_rad = Some(0.8 * c.aero.as_ref().unwrap().cl_alpha_per_rad);
    let low = gust25::compute(&with(c.clone(), low)).unwrap();
    let n = |r: &gust25::GustResult| r.devices[1].row.channels[0].flexible.peak();
    assert!(n(&low) < n(&spoiler), "{} {}", n(&low), n(&spoiler));
}

#[test]
fn a_device_speed_above_vd_is_cut_at_vd_with_a_warning() {
    let c = rigid();
    let mut d = device(&c);
    d.v_design_eas_ms = c.speeds.vd_eas_ms + 10.0;
    let r = gust25::compute(&with(c.clone(), d)).unwrap();
    let last = r.devices.last().unwrap();
    close(last.row.v_eas_ms, c.speeds.vd_eas_ms);
    assert!(r
        .issues
        .iter()
        .any(|i| i.path == "high_lift.speed_devices" && !i.action.is_empty()));
}

#[test]
fn turbulence_with_a_device_has_the_halfway_point_and_the_interpolated_intensity() {
    let c = rigid();
    let r = turbulence::compute(&with(c.clone(), device(&c)), true, true).unwrap();
    let clean = turbulence::compute(&c, true, true).unwrap();
    assert_eq!(r.rows, clean.rows);
    let labels: Vec<&str> = r.devices.iter().map(|x| x.row.label.as_str()).collect();
    assert_eq!(labels, ["B", "C", "CDD", "DD"]);
    for ch in &r.devices[3].row.channels {
        let ref_fps = turbulence::u_sigma_ref_fps(alder_core::units::m_to_ft(ch.altitude_m));
        close(ch.u_sigma_fps, ref_fps * ch.fg * 0.75);
    }
    for ch in &r.devices[2].row.channels {
        let ref_fps = turbulence::u_sigma_ref_fps(alder_core::units::m_to_ft(ch.altitude_m));
        close(ch.u_sigma_fps, ref_fps * ch.fg * 0.875);
    }
    // discrete gust of the device for comparison, at every point but the halfway one
    let d = &r.devices[3].row.discrete_limit_increment;
    assert!(d.iter().all(Option::is_some));
    assert!(r.devices[2]
        .row
        .discrete_limit_increment
        .iter()
        .all(Option::is_none));
}

#[test]
fn lateral_gust_and_turbulence_with_a_device_use_its_fin_slope() {
    let c = base();
    let slope = 1.3
        * c.rudder
            .as_ref()
            .and_then(|r| r.cl_alpha_per_rad)
            .unwrap_or(3.0);
    let mut d = device(&c);
    d.directional = Some(DeviceDirectional {
        fin_cl_alpha_per_rad: Some(slope),
        ..Default::default()
    });
    let fin = |ch: &[gustlat::LatChannel]| {
        ch.iter()
            .find(|x| x.result.name == "fin_shear")
            .unwrap()
            .result
            .peak()
    };
    let plain = gustlat::compute(&with(c.clone(), device(&c))).unwrap();
    let stiff = gustlat::compute(&with(c.clone(), d.clone())).unwrap();
    assert_eq!(plain.rows, gustlat::compute(&c).unwrap().rows);
    let labels: Vec<&str> = plain.devices.iter().map(|x| x.row.label.as_str()).collect();
    assert_eq!(labels, ["B", "C", "DD"]);
    // without device data the fin sees the clean airplane
    close(
        fin(&plain.devices[1].row.channels),
        fin(&plain.rows[1].channels),
    );
    if c.rudder.as_ref().and_then(|r| r.cl_alpha_per_rad).is_some() {
        assert!(fin(&stiff.devices[1].row.channels) > fin(&plain.devices[1].row.channels));
    }
    let turb = gustlat::compute_turbulence(&with(c.clone(), d), true).unwrap();
    let labels: Vec<&str> = turb
        .turbulence_devices
        .iter()
        .map(|x| x.row.label.as_str())
        .collect();
    assert_eq!(labels, ["B", "C", "CDD", "DD"]);
}

#[test]
fn the_one_g_bending_of_a_swept_wing_is_about_the_same_axis_as_the_increments() {
    // Moving the elastic axis turns the axis the 1 g bending of `alder highlift` is taken across,
    // but not the moment about the fore-and-aft axis, which the gust increments are.
    let mut c = rigid();
    for s in c.surfaces.iter_mut() {
        if s.kind == SurfaceKind::Wing {
            s.sweep_le_deg = 30.0;
            s.elastic_axis_frac = Some(0.2);
        }
    }
    let run = |c: &Contract| {
        gust25::compute(&with(c.clone(), device(c)))
            .unwrap()
            .devices[1]
            .one_g
    };
    let a = run(&c);
    for s in c.surfaces.iter_mut() {
        s.elastic_axis_frac = s.elastic_axis_frac.map(|_| 0.6);
    }
    let b = run(&c);
    close(a.root_bending_nm, b.root_bending_nm);
    assert!((a.root_torsion_nm - b.root_torsion_nm).abs() > 0.01 * a.root_bending_nm.abs());
}

#[test]
fn the_gust_heading_does_not_deny_the_flexible_loads_of_a_run_that_has_them() {
    let flexible = alder_core::gust25::compute(&base()).unwrap();
    assert!(!flexible.dynamic.is_empty());
    assert!(!flexible.clause_set.contains("flexibility not modelled"));
    assert!(flexible
        .assumptions
        .iter()
        .any(|a| a.starts_with("Closed-form (rigid-heave) response:")));
    let r = alder_core::gust25::compute(&rigid()).unwrap();
    assert!(r.dynamic.is_empty());
    assert!(r.clause_set.contains("flexibility not modelled"));
}
