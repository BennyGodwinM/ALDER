//! The example plugin whose compute module is written in Rust (compiled to
//! `wasm32-unknown-unknown`, standard library included), run on the example contract.

use alder_core::contract::{Contract, Severity};
use alder_plugin::compute::run;
use alder_plugin::load_dir;
use alder_plugin::runtime::compute_vn;
use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::path::PathBuf;

const G0: f64 = 9.80665;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn inputs(mass: f64, v: f64) -> BTreeMap<String, f64> {
    [
        ("mtow_kg", mass),
        ("wing_area_m2", 23.873),
        ("wing_span_m", 13.65),
        ("cl_alpha_per_rad", 5.29),
        ("vc_eas_ms", v),
        ("ude_vc", 15.24),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect()
}

/// The module's equation solved exactly: with y = w_g - w, y' + k y = (U w / 2) sin(w t).
/// Returns the peak load factor, found by sampling the closed form.
fn exact(i: &BTreeMap<String, f64>) -> f64 {
    let (m, s, b) = (i["mtow_kg"], i["wing_area_m2"], i["wing_span_m"]);
    let (a, v, u) = (i["cl_alpha_per_rad"], i["vc_eas_ms"], i["ude_vc"]);
    let k = 1.225 * v * a * s / (2.0 * m);
    let h = 12.5 * s / b;
    let w = PI * v / h;
    let end = 2.0 * h / v;
    let y = |t: f64| {
        0.5 * u * w * (k * (w * t).sin() - w * (w * t).cos() + w * (-k * t).exp()) / (k * k + w * w)
    };
    let peak = (0..=100_000)
        .map(|n| y(end * f64::from(n) / 100_000.0))
        .fold(0.0, f64::max);
    1.0 + k * peak / G0
}

#[test]
fn rust_built_module_matches_the_exact_solution() {
    let pl = load_dir(&root().join("plugins/example-rust"));
    let (decl, wasm) = &pl.compute[0];
    for (mass, v) in [(1671.2, 69.45), (1100.0, 69.45), (3000.0, 55.0)] {
        let i = inputs(mass, v);
        // The default fuel and memory limits must be enough for a Rust standard library build.
        let out = run(decl, wasm, &i).unwrap();
        let want = exact(&i);
        assert!(
            (out["n_vc"] - want).abs() < 1e-4,
            "{mass} kg: {} vs {want}",
            out["n_vc"]
        );
        assert!(out["t_peak_s"] > 0.0 && out["t_peak_s"] < 1.0);
    }
    let mut missing = inputs(1671.2, 69.45);
    missing.remove("ude_vc");
    let e = run(decl, wasm, &missing).unwrap_err();
    assert!(e.contains("lacks a number"), "{e}");
}

#[test]
fn example_contract_runs_the_plugin_once_approved() {
    let approvals = std::env::temp_dir().join(format!(
        "alder-rust-module-approvals-{}.toml",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&approvals);
    std::env::set_var("ALDER_APPROVALS", &approvals);
    let p = root().join("plugin_company_light_twin.toml");
    let c = Contract::from_toml_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    let e = compute_vn(&c, &p).unwrap_err();
    assert!(e[0].message.contains("has not been approved"), "{e:?}");

    let pl = load_dir(&root().join("plugins/example-rust"));
    let m = &pl.manifest.as_ref().unwrap().plugin;
    let mut a = alder_plugin::approve::Approvals::load();
    a.approve(&m.id, &m.version, &pl.sha256).unwrap();
    let r = compute_vn(&c, &p).unwrap();
    assert!(
        r.issues.iter().all(|i| i.severity != Severity::Error),
        "{:?}",
        r.issues
    );
    assert_eq!((r.n_pos, r.n_neg), (4.4, -1.76));

    // A limit below the module's gust load factor fails the plugin's check.
    let mut low = c.clone();
    low.plugins[0].params.insert("n_pos".into(), 4.0);
    let r = compute_vn(&low, &p).unwrap();
    assert!(r
        .issues
        .iter()
        .any(|i| i.severity == Severity::Error && i.message.contains("one-minus-cosine")));
    let _ = std::fs::remove_file(&approvals);
}
#[test]
fn plugin_special_factors_reach_the_margin_checks() {
    let p = root().join("plugin_company_light_twin.toml");
    let mut c = Contract::from_toml_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    alder_plugin::runtime::apply_factors(&mut c, &p);
    let f: Vec<_> = c
        .special_factors
        .iter()
        .map(|f| (f.id.as_str(), f.value))
        .collect();
    // The ultimate factor goes on the loads instead.
    assert_eq!(f, [("fitting", 1.2)]);
    let v = alder_core::vn_user::UserLimits {
        n_pos: 4.4,
        n_neg: -1.76,
        n_vd_neg: -1.0,
        ude_vc_fps: Some(50.0),
        ude_vd_fps: Some(25.0),
        ude_vg_fps: None,
    };
    let vn = alder_core::vn_user::compute(&c, &v).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let r = alder_core::wingbox::compute(&c, &w).unwrap();
    assert!(r.sections.iter().flat_map(|s| &s.checks).any(|k| k
        .method
        .contains("special factor 1.2 (plugin com.example.str-003")));
}
