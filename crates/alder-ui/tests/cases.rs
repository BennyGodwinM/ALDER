use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;

fn get(port: u16, path: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

fn api(contract: Option<PathBuf>) -> serde_json::Value {
    api_q(contract, "")
}

fn api_q(contract: Option<PathBuf>, q: &str) -> serde_json::Value {
    let (app, server) = App::bind(Ctx::from_env(contract), 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    let r = get(port, &format!("/api/cases{q}"));
    serde_json::from_str(r.split("\r\n\r\n").nth(1).unwrap()).unwrap()
}

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

#[test]
fn no_project_is_empty() {
    assert_eq!(api(None)["state"], "empty");
}

#[test]
fn far23_cases_have_clauses_and_match_core() {
    let d = api(Some(example("light_twin_far23.toml")));
    assert_eq!(d["state"], "ok", "{d}");
    let cases = d["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    assert!(cases
        .iter()
        .all(|c| c["clause"].as_str().unwrap().contains("23.")));
    // The critical table agrees with alder-core run directly.
    let text = std::fs::read_to_string(example("light_twin_far23.toml")).unwrap();
    let c = alder_core::contract::Contract::from_toml_str(&text).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    assert_eq!(cases.len(), w.cases.len());
    let crit = d["critical"].as_array().unwrap();
    assert_eq!(crit.len(), w.extremes.len());
    assert!((crit[0]["value"].as_f64().unwrap() - w.extremes[0].value).abs() < 1e-6);
    assert_eq!(crit[0]["case"], w.extremes[0].case.as_str());
    // Every critical case is marked as governing in the table.
    for e in &w.extremes {
        let row = cases
            .iter()
            .find(|c| c["label"] == e.case.as_str())
            .unwrap();
        assert!(row["governs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q == e.quantity.as_str()));
    }
}

#[test]
fn far25_cases_use_part_25_clauses() {
    let d = api(Some(example("transport_far25.toml")));
    assert_eq!(d["state"], "ok", "{d}");
    assert_eq!(d["part"], "25");
    assert!(d["staged"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["command"] == "alder gust"));
}

#[test]
fn bad_contract_reports_error_with_fix() {
    let dir = std::env::temp_dir().join(format!("alder-cases-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("bad.toml");
    std::fs::write(&p, "not = [valid").unwrap();
    let (app, server) = App::bind(Ctx::from_env(Some(p)), 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    let r = get(port, "/api/cases");
    assert!(r.contains("500") && r.contains("Fix the file"), "{r}");
}

fn none_contract() -> PathBuf {
    let text = std::fs::read_to_string(example("light_twin_far23.toml"))
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"");
    let dir = std::env::temp_dir().join(format!("alder-cases-none-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("none.toml");
    std::fs::write(&p, text).unwrap();
    p
}

#[test]
fn user_limits_project_asks_for_limits_then_computes() {
    let p = none_contract();
    let d = api(Some(p.clone()));
    assert_eq!(d["state"], "needs_limits", "{d}");
    let d = api_q(Some(p.clone()), "?n_pos=abc&n_neg=1");
    assert_eq!(d["state"], "needs_limits");
    assert!(d["field_errors"]["n_pos"]
        .as_str()
        .unwrap()
        .contains("number"));
    assert!(d["field_errors"]["n_neg"]
        .as_str()
        .unwrap()
        .contains("negative"));
    let d = api_q(Some(p.clone()), "?n_pos=3.8&n_neg=-1.5&ude_vc=50&ude_vd=25");
    assert_eq!(d["state"], "ok", "{d}");
    // Same numbers as alder-core with the same limits.
    let text = std::fs::read_to_string(&p).unwrap();
    let c = alder_core::contract::Contract::from_toml_str(&text).unwrap();
    let lim = alder_core::vn_user::UserLimits {
        n_pos: 3.8,
        n_neg: -1.5,
        n_vd_neg: 0.0,
        ude_vc_fps: Some(50.0),
        ude_vd_fps: Some(25.0),
        ude_vg_fps: None,
    };
    let vn = alder_core::vn_user::compute(&c, &lim).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    assert_eq!(d["cases"].as_array().unwrap().len(), w.cases.len());
    assert!((d["critical"][0]["value"].as_f64().unwrap() - w.extremes[0].value).abs() < 1e-6);
}

fn scope(name: &str, file: &str) -> serde_json::Value {
    api_q(Some(example(file)), &format!("?scope={name}"))
}

fn total_rows(d: &serde_json::Value) -> usize {
    d["tables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["rows"].as_array().unwrap().len())
        .sum()
}

#[test]
fn tail_scope_matches_core() {
    let d = scope("tail", "light_twin_far23.toml");
    assert_eq!(d["state"], "ok", "{d}");
    let text = std::fs::read_to_string(example("light_twin_far23.toml")).unwrap();
    let c = alder_core::contract::Contract::from_toml_str(&text).unwrap();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let t = alder_core::tail::compute(&c, &vn, &w).unwrap();
    assert_eq!(total_rows(&d), t.cases.len());
    let first = &d["tables"][0]["rows"][0];
    assert_eq!(first["clause"], t.cases[0].clause.as_str());
    assert!((first["total_n"].as_f64().unwrap() - t.cases[0].total_n).abs() < 1e-6);
}

#[test]
fn every_scope_computes_for_the_transport_example() {
    for s in [
        "tail",
        "fuselage",
        "controls",
        "ground",
        "engine",
        "components",
    ] {
        let d = scope(s, "transport_far25.toml");
        assert!(d["state"] == "ok" || d["state"] == "empty", "{s}: {d}");
        assert_eq!(d["scope"], s);
    }
    assert!(total_rows(&scope("fuselage", "transport_far25.toml")) > 0);
    assert!(total_rows(&scope("ground", "transport_far25.toml")) > 0);
}

#[test]
fn components_sum_to_the_root_load() {
    let d = scope("components", "light_twin_far23.toml");
    assert_eq!(d["state"], "ok", "{d}");
    let rows = d["tables"][0]["rows"].as_array().unwrap();
    let case = rows[0]["label"].clone();
    let sum: f64 = rows
        .iter()
        .filter(|r| r["label"] == case)
        .map(|r| r["shear_n"].as_f64().unwrap())
        .sum();
    let w = api(Some(example("light_twin_far23.toml")));
    let root = w["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["label"] == case)
        .unwrap()["root"]["shear_n"]
        .as_f64()
        .unwrap();
    assert!(
        (sum - root).abs() < 1e-3 * root.abs().max(1.0),
        "{sum} vs {root}"
    );
}

#[test]
fn missing_section_names_the_fix() {
    // The light twin example has no [fuselage] section.
    let d = scope("fuselage", "light_twin_far23.toml");
    assert_eq!(d["state"], "invalid", "{d}");
    assert!(d["issues"][0]["action"]
        .as_str()
        .unwrap()
        .contains("[fuselage]"));
    let d = scope("nonsense", "light_twin_far23.toml");
    assert_eq!(d["state"], "invalid");
}

fn transport() -> alder_core::contract::Contract {
    let text = std::fs::read_to_string(example("transport_far25.toml")).unwrap();
    alder_core::contract::Contract::from_toml_str(&text).unwrap()
}

/// The transport example as a MIL project: `cert_basis = "none"`, engine thrust and
/// SYNTHETIC [pitch_control] data, as the CLI tests of `alder pitch` and `oei` use.
fn mil_contract() -> (PathBuf, alder_core::contract::Contract) {
    let mut text = std::fs::read_to_string(example("transport_far25.toml"))
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"none\"")
        .replace("mass_kg = 2500.0", "mass_kg = 2500.0\nthrust_n = 120000.0")
        .lines()
        .filter(|l| !l.contains("cert_amendment"))
        .collect::<Vec<_>>()
        .join("\n");
    text.push_str("\n[pitch_control]\nmax_deflection_deg = 20.0\ncm_delta_per_rad = 1.3\ncm_alpha_per_rad = -1.2\ncm_q_per_rad = -15.0\ncl_alpha_per_rad = 5.2\n");
    let c = alder_core::contract::Contract::from_toml_str(&text).unwrap();
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("alder-cases-mil-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("mil.toml");
    std::fs::write(&p, text).unwrap();
    (p, c)
}

fn col(d: &serde_json::Value, table: usize, row: usize, key: &str) -> f64 {
    d["tables"][table]["rows"][row][key]
        .as_f64()
        .unwrap_or_else(|| panic!("{key}: {d}"))
}

fn rows_of(d: &serde_json::Value, table: usize) -> usize {
    d["tables"][table]["rows"].as_array().unwrap().len()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} vs {b}");
}

#[test]
fn flaps_scope_matches_core() {
    let d = scope("flaps", "transport_far25.toml");
    assert_eq!(d["state"], "ok", "{d}");
    let r = alder_core::flaps::compute(&transport()).unwrap();
    assert_eq!(
        rows_of(&d, 0),
        r.diagrams.iter().map(|x| x.points.len()).sum::<usize>()
    );
    close(col(&d, 0, 2, "n"), r.diagrams[0].points[2].n);
    close(col(&d, 1, 0, "vsf"), r.diagrams[0].vsf_eas_ms);
}

#[test]
fn roll_scope_matches_core_with_and_without_aileron_override() {
    let d = scope("roll", "transport_far25.toml");
    assert_eq!(d["state"], "ok", "{d}");
    let c = transport();
    let vn = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let r = alder_core::rolling::compute(&c, &w).unwrap();
    let m = alder_core::rolling::manoeuvres(&c, &w).unwrap();
    // unsymmetrical, balanced, steady roll, (a)(1) and the outboard masses
    assert_eq!(d["tables"].as_array().unwrap().len(), 5);
    assert_eq!((rows_of(&d, 0), rows_of(&d, 2)), (r.cases.len(), m.len()));
    close(col(&d, 0, 0, "net_roll"), r.cases[0].net_rolling_moment_nm);
    close(
        col(&d, 1, 0, "loaded_mx"),
        r.cases[0].balanced_loaded_side.unwrap().1,
    );
    close(col(&d, 2, 0, "down_mx"), m[0].down_aileron_wing.1);
    assert_eq!(d["tables"][2]["rows"][0]["clause"], m[0].clause.as_str());
    let a = alder_core::rolling::roll_accelerations(&c, &w).unwrap();
    assert_eq!(rows_of(&d, 3), a.len());
    close(col(&d, 3, 1, "down_mx"), a[1].down_aileron_wing.1);
    close(col(&d, 3, 1, "accel"), a[1].roll_accel_rad_s2);
    assert_eq!(
        rows_of(&d, 4),
        alder_core::rolling::worst_outboard(&a).len()
    );

    let q = "?scope=roll&rules=cert&eta0=0.6&eta1=0.95&delta=10";
    let d = api_q(Some(example("transport_far25.toml")), q);
    let a = alder_core::rolling::aileron_increment(&c, &w, 0.6, 0.95, 10.0).unwrap();
    assert_eq!(rows_of(&d, 5), a.len());
    close(col(&d, 5, 0, "increment"), a[0].torsion_increment_nm);

    // A bad override is explained; a partial one marks the empty fields.
    let d = api_q(
        Some(example("transport_far25.toml")),
        "?scope=roll&eta0=0.9&eta1=0.5&delta=10",
    );
    assert_eq!(d["state"], "ok", "{d}");
    assert!(d["issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["severity"] == "error" && i["action"].as_str().unwrap().contains("eta_start")));
    let d = api_q(
        Some(example("transport_far25.toml")),
        "?scope=roll&eta0=0.6",
    );
    assert_eq!(d["state"], "needs_input", "{d}");
    assert!(d["field_errors"]["eta1"].is_string() && d["field_errors"]["delta"].is_string());
}

#[test]
fn mil_roll_matches_core_and_needs_a_mil_project() {
    let d = api_q(
        Some(example("transport_far25.toml")),
        "?scope=roll&rules=mil&class=VF",
    );
    assert_eq!(d["state"], "invalid", "{d}");
    assert!(d["issues"][0]["message"]
        .as_str()
        .unwrap()
        .contains("cert_basis"));
    // the command line refuses --mil-class here, so the message does not send the user to it
    assert!(d["issues"][0]["message"]
        .as_str()
        .unwrap()
        .contains("without --mil-class"));

    let (p, c) = mil_contract();
    let d = api_q(Some(p.clone()), "?scope=roll&rules=mil");
    assert_eq!(d["state"], "needs_input", "{d}");
    assert!(d["message"].as_str().unwrap().contains("--mil-class"));
    let d = api_q(Some(p), "?scope=roll&rules=mil&class=VF");
    assert_eq!(d["state"], "ok", "{d}");
    use alder_core::milspec::{self, MilClass};
    let vn = milspec::vn(&c, MilClass::Vf, &milspec::limits(MilClass::Vf), None).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let m = alder_core::rolling::steady_roll_cases(&c, &w, Some(MilClass::Vf))
        .unwrap()
        .unwrap();
    assert_eq!(rows_of(&d, 0), m.len());
    close(col(&d, 0, 0, "down_mx"), m[0].down_aileron_wing.1);
    close(col(&d, 0, 0, "p"), m[0].roll_rate_rad_s.to_degrees());
    // 3.3.1 initiation and check of the roll
    let t = alder_core::rolling::mil_roll_transients(
        &c,
        &w,
        alder_core::rolling::MilRoll::for_class(MilClass::Vf),
    )
    .unwrap();
    assert_eq!(rows_of(&d, 1), t.len());
    close(col(&d, 1, 1, "down_mx"), t[1].down_aileron_wing.1);
    close(col(&d, 1, 1, "p"), t[1].roll_rate_rad_s.to_degrees());
}

#[test]
fn yaw_pitch_oei_and_spin_match_core() {
    use alder_core::milspec::{load_factors, MilClass};
    let (p, c) = mil_contract();
    let get = |q: &str| {
        let d = api_q(Some(p.clone()), q);
        assert_eq!(d["state"], "ok", "{q}: {d}");
        d
    };

    let d = get("?scope=yaw&class=VT");
    let (cases, _, _) = alder_core::tail25::yaw_mil(&c, true).unwrap();
    assert_eq!(rows_of(&d, 0), cases.len());
    close(col(&d, 0, 0, "force"), cases[0].total_n);

    let d = get("?scope=pitch&class=VT&basic_kg=15000");
    let lim = load_factors(MilClass::Vt, Some(15000.0));
    let t1 = MilClass::Vt.table_i().t1_s;
    let r = alder_core::milspec_pitch::compute(&c, t1, &lim, -1.0, true).unwrap();
    assert_eq!(
        (rows_of(&d, 0), rows_of(&d, 1), rows_of(&d, 2)),
        (r.cases.len(), r.recoveries.len(), r.entry_speeds.len())
    );
    close(col(&d, 0, 0, "n_peak"), r.cases[0].n_peak);
    close(col(&d, 0, 0, "n_target"), r.cases[0].n_target);

    let d = get("?scope=pitch&class=VT&basic_kg=15000&cm_alpha_dot=-4");
    let r = alder_core::milspec_pitch::compute_with(&c, t1, &lim, -1.0, true, Some(-4.0)).unwrap();
    close(col(&d, 0, 0, "qdot"), r.cases[0].pitch_accel_rad_s2);
    if let Some((up, _)) = r.cases[0].tail_total_n {
        close(col(&d, 0, 0, "tail_up"), up);
    }

    let d = get("?scope=oei&class=VP");
    let lim = load_factors(MilClass::Vp, None);
    let r = alder_core::milspec_oei::compute(&c, &lim).unwrap();
    assert_eq!(rows_of(&d, 0), r.cases.len());
    close(col(&d, 0, 0, "force"), r.cases[0].fin_force_n);

    let d = get("?scope=spin&class=VF&engines=wing");
    let lim = load_factors(MilClass::Vf, None);
    let r = alder_core::milspec_spin::compute(&c, MilClass::Vf, true, &lim).unwrap();
    assert_eq!(
        (rows_of(&d, 0), rows_of(&d, 1)),
        (r.rows.len(), r.loads.len())
    );
    close(col(&d, 1, 0, "resultant"), r.loads[0].resultant_n);
    // Without an engine position the project decides: these engines are on the wing.
    assert_eq!(
        get("?scope=spin&class=VF")["tables"][1]["rows"],
        d["tables"][1]["rows"]
    );
}

#[test]
fn manoeuvre_scopes_name_what_is_missing() {
    // No [pitch_control] in the example.
    let d = api_q(
        Some(example("transport_far25.toml")),
        "?scope=pitch&class=VT",
    );
    assert_eq!(d["state"], "invalid", "{d}");
    assert!(d["issues"][0]["action"]
        .as_str()
        .unwrap()
        .contains("[pitch_control]"));
    // The light twin has no VF or landing CLmax.
    let d = scope("flaps", "light_twin_far23.toml");
    assert_eq!(d["state"], "invalid", "{d}");
    let actions = d["issues"].to_string();
    assert!(actions.contains("VF") && actions.contains("CL max"), "{d}");
    let d = api_q(
        Some(example("transport_far25.toml")),
        "?scope=spin&class=VS",
    );
    assert_eq!(d["state"], "invalid", "{d}");
    assert!(d["issues"][0]["message"]
        .as_str()
        .unwrap()
        .contains("VA, VF, VO, VT and VU"));
    let d = api_q(
        Some(example("transport_far25.toml")),
        "?scope=oei&class=VP&basic_kg=-1",
    );
    assert!(d["field_errors"]["basic_kg"].is_string(), "{d}");
}

#[test]
fn cs25_manoeuvre_scopes_cite_cs_paragraphs() {
    let text = std::fs::read_to_string(example("transport_far25.toml"))
        .unwrap()
        .replace("cert_basis = \"far25\"", "cert_basis = \"cs25\"");
    let text: String = text
        .lines()
        .map(|l| {
            if l.starts_with("cert_amendment") {
                "cert_amendment = \"Amdt 28\"\n".to_string()
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    let path = std::env::temp_dir().join(format!("alder-ui-cs25-{}.toml", std::process::id()));
    std::fs::write(&path, text).unwrap();
    let d = api_q(Some(path.clone()), "?scope=flaps");
    std::fs::remove_file(&path).ok();
    assert_eq!(d["state"], "ok", "{d}");
    let all = d.to_string();
    assert!(all.contains("CS 25.345"), "{all}");
    assert_eq!(all, alder_core::basis::cs_text(&all), "uncited paragraph");
}

#[test]
fn mil_table_i_project_computes_what_core_computes() {
    let p = none_contract();
    let d = api_q(Some(p.clone()), "?mil_class=VU&mil_basic_kg=1800");
    assert_eq!(d["state"], "ok", "{d}");
    assert_eq!(d["limits_source"], "mil");
    assert!(d["limits"].as_str().unwrap().contains("Table I"));
    // The numbers of `alder loads --mil-class VU --mil-basic-kg 1800`.
    let text = std::fs::read_to_string(&p).unwrap();
    let c = alder_core::contract::Contract::from_toml_str(&text).unwrap();
    let class = alder_core::milspec::MilClass::Vu;
    let lim = alder_core::milspec::limits(class);
    let vn = alder_core::milspec::vn(&c, class, &lim, Some(1800.0)).unwrap();
    let w = alder_core::wing::compute(&c, &vn).unwrap();
    let cases = d["cases"].as_array().unwrap();
    assert_eq!(cases.len(), w.cases.len());
    for (got, k) in cases.iter().zip(&w.cases) {
        assert_eq!(got["label"], k.label.as_str());
        assert_eq!(got["clause"], k.clause.as_str());
        assert!(k.clause.starts_with("MIL-A-8861B(AS)"), "{}", k.clause);
        assert!((got["n"].as_f64().unwrap() - k.n).abs() < 1e-9);
    }
    // Other scopes say which limits they used too.
    let d = api_q(Some(p.clone()), "?mil_class=VU&scope=components");
    assert_eq!(d["limits_source"], "mil", "{d}");
}

#[test]
fn a_missing_or_wrong_choice_is_reported_by_field() {
    let p = none_contract();
    for (query, field, needle) in [
        ("?mil_class=", "mil_class", "Choose"),
        ("?mil_class=VU&mil_basic_kg=-4", "mil_basic_kg", "positive"),
        ("?n_pos=&n_neg=", "n_pos", "Enter a number"),
        // The ranges of the `alder vn` flags.
        ("?n_pos=1e9&n_neg=-1.5", "n_pos", "from 0 to 100"),
        ("?n_pos=3.8&n_neg=-101", "n_neg", "from -100 to 100"),
        (
            "?mil_class=VU&mil_basic_kg=1e30",
            "mil_basic_kg",
            "too large",
        ),
    ] {
        let d = api_q(Some(p.clone()), query);
        assert_eq!(d["state"], "needs_limits", "{query}: {d}");
        let msg = d["field_errors"][field].as_str().unwrap_or_default();
        assert!(msg.contains(needle), "{query}: {d}");
    }
}
