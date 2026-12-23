use alder_ui::api::report;
use alder_ui::service::Ctx;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alder-ui-rep-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ctx_for(example: &str) -> Ctx {
    Ctx::from_env(Some(root().join("examples").join(example)))
}

fn status(ctx: &Ctx) -> Value {
    let r = report::get(ctx, "/api/report/status");
    assert_eq!(r.status, 200);
    serde_json::from_slice(&r.body).unwrap()
}

fn post(ctx: &Ctx, url: &str, v: Value) -> Result<Value, String> {
    report::post(ctx, None, url, v.to_string().as_bytes())
}

#[test]
fn empty_state_without_a_project() {
    let s = status(&Ctx::from_env(None));
    assert_eq!(s["state"], "empty");
    assert!(s["error"].as_str().unwrap().contains("alder ui"));
}

#[test]
fn error_state_names_the_problem_and_next_action() {
    let d = tmp("bad");
    let p = d.join("c.toml");
    std::fs::write(&p, "this is not a contract").unwrap();
    let s = status(&Ctx::from_env(Some(p)));
    assert_eq!(s["state"], "error");
    assert!(s["error"].as_str().unwrap().contains("Fix"));
}

#[test]
fn ready_state_lists_real_sections_parts_and_targets() {
    let s = status(&ctx_for("light_twin_far23.toml"));
    assert_eq!(s["state"], "ready", "{s}");
    assert!(!s["sections"].as_array().unwrap().is_empty());
    let parts = s["parts"].as_array().unwrap();
    assert_eq!(parts[0]["id"], "wing");
    assert_eq!(parts[0]["available"], true);
    assert!(parts[0]["sets"].as_u64().unwrap() > 0);
    let ids: Vec<_> = s["targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "nastran",
            "abaqus",
            "ansys",
            "optistruct",
            "calculix",
            "csv"
        ]
    );
}

#[test]
fn generate_report_writes_files_and_serves_them_back() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ctx = ctx_for("light_twin_far23.toml");
    let out = tmp("gen");
    let r = post(
        &ctx,
        "/api/report/generate",
        json!({"format": "html", "out": out.to_str()}),
    )
    .unwrap();
    let files = r["files"].as_array().unwrap();
    let html = files
        .iter()
        .find(|f| f["file"] == "alder_report.html")
        .expect("html written");
    assert!(out.join("alder_report.html").is_file());
    assert_eq!(html["sha256"].as_str().unwrap().len(), 64);
    assert!(out.join("alder_report_manifest.json").is_file());
    let g = report::get(&ctx, "/api/report/file/alder_report.html");
    assert_eq!(g.status, 200);
    assert!(g.content_type.starts_with("text/html"));
    assert_eq!(
        g.body,
        std::fs::read(out.join("alder_report.html")).unwrap()
    );
    // only files of the last export are served
    assert_eq!(
        report::get(&ctx, "/api/report/file/..%2fetc%2fpasswd").status,
        404
    );
    assert_eq!(report::get(&ctx, "/api/report/file/Cargo.toml").status, 404);
}

#[test]
fn generate_pdf_is_a_pdf() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ctx = ctx_for("light_twin_far23.toml");
    let out = tmp("pdf");
    post(
        &ctx,
        "/api/report/generate",
        json!({"format": "pdf", "out": out.to_str()}),
    )
    .unwrap();
    let b = std::fs::read(out.join("alder_report.pdf")).unwrap();
    assert!(b.starts_with(b"%PDF"));
}

#[test]
fn fea_export_matches_the_library_output() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ctx = ctx_for("light_twin_far23.toml");
    let out = tmp("fea");
    let r = post(&ctx, "/api/report/fea", json!({"targets": ["nastran", "calculix"], "part": "wing", "level": "limit", "out": out.to_str()})).unwrap();
    assert_eq!(r["files"].as_array().unwrap().len(), 2);
    let bdf = std::fs::read_to_string(out.join("alder_fea_nastran.bdf")).unwrap();
    assert!(bdf.contains("FORCE") || bdf.contains("MOMENT"));
    let sha = r["files"][0]["sha256"].as_str().unwrap();
    assert_eq!(
        sha,
        alder_core::manifest::sha256_hex(
            std::fs::read(out.join("alder_fea_nastran.bdf"))
                .unwrap()
                .as_slice()
        )
    );
    // the same files `alder fea` would write: re-render through the library
    let c = alder_core::contract::Contract::from_toml_str(
        &std::fs::read_to_string(root().join("examples/light_twin_far23.toml")).unwrap(),
    )
    .unwrap();
    let v = alder_core::vn::compute(&c).unwrap();
    let w = alder_core::wing::compute(&c, &v).unwrap();
    let m = alder_fea::from_wing(&w, &Default::default()).unwrap();
    assert_eq!(
        bdf,
        alder_fea::render(&m, alder_fea::Format::NastranBdf, false)
    );
}

#[test]
fn bad_requests_name_the_problem_and_the_fix() {
    let ctx = ctx_for("light_twin_far23.toml");
    let out = tmp("bad-req");
    let e = post(&ctx, "/api/report/generate", json!({"format": "docx"})).unwrap_err();
    assert!(e.contains("Choose"), "{e}");
    let e = post(
        &ctx,
        "/api/report/fea",
        json!({"targets": [], "out": out.to_str()}),
    )
    .unwrap_err();
    assert!(e.contains("at least one"), "{e}");
    let e = post(
        &ctx,
        "/api/report/fea",
        json!({"targets": ["sesam"], "out": out.to_str()}),
    )
    .unwrap_err();
    assert!(e.contains("Unknown FEA target"), "{e}");
    let file = out.join("a_file");
    std::fs::write(&file, "x").unwrap();
    let e = post(
        &ctx,
        "/api/report/fea",
        json!({"targets": ["nastran"], "out": file.to_str()}),
    )
    .unwrap_err();
    assert!(e.contains("is a file"), "{e}");
    let e = post(
        &ctx,
        "/api/report/fea",
        json!({"targets": ["nastran"], "part": "fuselage", "out": out.to_str()}),
    )
    .unwrap_err();
    assert!(e.contains("fuselage"), "{e}");
    assert!(post(&ctx, "/api/report/nope", json!({})).is_err());
}

/// The light twin with no certification basis, in its own folder.
fn none_project(name: &str) -> (Ctx, PathBuf) {
    let dir = tmp(name);
    let text = std::fs::read_to_string(root().join("examples/light_twin_far23.toml"))
        .unwrap()
        .replace("cert_basis = \"far23\"", "cert_basis = \"none\"");
    let p = dir.join("none.toml");
    std::fs::write(&p, text).unwrap();
    (Ctx::from_env(Some(p)), dir)
}

#[test]
fn without_limits_the_report_is_written_without_loads_and_fea_is_refused() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (ctx, dir) = none_project("nolimits");
    let s = status(&ctx);
    assert_eq!(s["state"], "ready", "{s}");
    assert_eq!(s["limits"]["source"], "");
    assert_eq!(s["parts"][0]["available"], false);
    assert!(s["parts"][0]["why"]
        .as_str()
        .unwrap()
        .contains("Load cases"));
    let out = dir.join("out").to_string_lossy().into_owned();
    let v = post(
        &ctx,
        "/api/report/generate",
        json!({"format": "md", "out": out}),
    )
    .unwrap();
    assert!(v["notes"][0].as_str().unwrap().contains("Load cases"));
    let md = std::fs::read_to_string(dir.join("out/alder_report.md")).unwrap();
    assert!(md.contains("none were chosen"));
    let e = post(
        &ctx,
        "/api/report/fea",
        json!({"targets": ["nastran"], "out": out}),
    )
    .unwrap_err();
    assert!(e.contains("Load cases"), "{e}");
}

#[test]
fn the_limits_chosen_on_load_cases_reach_the_report_and_the_fea_deck() {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (ctx, dir) = none_project("mil");
    let r = report::get(&ctx, "/api/report/status?mil_class=VU");
    let s: Value = serde_json::from_slice(&r.body).unwrap();
    assert_eq!(s["limits"]["source"], "mil", "{s}");
    assert_eq!(s["parts"][0]["available"], true);
    let out = dir.join("out").to_string_lossy().into_owned();
    post(
        &ctx,
        "/api/report/generate",
        json!({"format": "md", "out": out, "limits": "?mil_class=VU"}),
    )
    .unwrap();
    let md = std::fs::read_to_string(dir.join("out/alder_report.md")).unwrap();
    assert!(md.contains(s["limits"]["statement"].as_str().unwrap()));
    assert!(md.contains("MIL-A-8861B(AS) (Navy version) 3.1.1 Table I"));
    let v = post(
        &ctx,
        "/api/report/fea",
        json!({"targets": ["nastran"], "out": out, "limits": "?n_pos=3.8&n_neg=-1.5"}),
    )
    .unwrap();
    assert!(v["sets"].as_u64().unwrap() > 0);
}
