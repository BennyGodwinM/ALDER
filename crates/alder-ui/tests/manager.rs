use alder_ui::server::App;
use alder_ui::service::{self, Ctx, Scope};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("alder-ui-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A project folder with a contract that pins nothing, and the example plugin packed.
fn setup(name: &str) -> (Ctx, Vec<u8>, PathBuf) {
    let d = tmp(name);
    let text = std::fs::read_to_string(root().join("examples/plugin_light_twin.toml")).unwrap();
    // Drop the existing pin so the test starts with an unpinned project.
    let start = text.find("[[plugins]]").unwrap();
    let end = text.find("[aircraft]").unwrap();
    let c = d.join("c.toml");
    std::fs::write(&c, format!("{}{}", &text[..start], &text[end..])).unwrap();
    let (pkg, _) =
        alder_plugin::package::pack(&root().join("examples/plugins/example-spec"), &d, None)
            .unwrap();
    let bytes = std::fs::read(pkg).unwrap();
    let mut ctx = Ctx::from_env(Some(c));
    ctx.user_dir = Some(d.join("home-plugins"));
    ctx.org_dirs = vec![];
    (ctx, bytes, d)
}

#[test]
fn inspect_install_pin_override_and_unpin() {
    const TOKEN: &str = "0123456789abcdef0123456789abcdef";
    let (ctx, bytes, d) = setup("flow");
    let i = service::inspect(&ctx, "x.alderplugin", &bytes, TOKEN.into()).unwrap();
    assert_eq!(i.verdict, "warnings", "unsigned plugin warns");
    assert!(i
        .rows
        .iter()
        .any(|r| r.check == "Signature" && r.result == "warning"));
    assert!(i.already_installed.is_empty());
    let name = service::install(&ctx, TOKEN, Scope::Project).unwrap();
    assert_eq!(name, "com.example.str-001-1.0.0");
    assert!(d.join("plugins").join(&name).join("plugin.toml").is_file());

    let s = service::summary(&ctx);
    assert_eq!(s.plugins.len(), 1);
    assert_eq!(s.plugins[0].used.state, "not_used");
    assert_eq!(s.plugins[0].tests_passed, s.plugins[0].tests_total);

    service::pin(&ctx, "com.example.str-001", "1.0.0").unwrap();
    let s = service::summary(&ctx);
    assert_eq!(s.plugins[0].used.state, "pinned");
    assert_eq!(s.pinned_loadcases, 1);

    service::set_param(&ctx, "com.example.str-001", "n_pos", Some(4.2)).unwrap();
    let s = service::summary(&ctx);
    let p = s.plugins[0]
        .parameters
        .iter()
        .find(|p| p.id == "n_pos")
        .unwrap();
    assert_eq!(p.value, Some(4.2));
    // The edited contract still validates and the alder CLI logic would load it.
    let text = std::fs::read_to_string(ctx.contract.as_ref().unwrap()).unwrap();
    assert!(alder_core::contract::Contract::from_toml_str(&text).is_ok());

    let e = service::set_param(&ctx, "com.example.str-001", "n_pos", Some(99.0)).unwrap_err();
    assert!(e.starts_with("Outside the range."), "{e}");
    service::set_param(&ctx, "com.example.str-001", "n_pos", None).unwrap();
    service::unpin(&ctx, "com.example.str-001").unwrap();
    let text = std::fs::read_to_string(ctx.contract.as_ref().unwrap()).unwrap();
    assert!(!text.contains("[[plugins]]"));
    assert!(service::unpin(&ctx, "com.example.str-001").is_err());
}

#[test]
fn reinstalling_the_same_version_is_refused_and_bad_packages_fail() {
    const TOKEN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let (ctx, bytes, _d) = setup("dup");
    let t2 = "fedcba9876543210fedcba9876543210";
    service::inspect(&ctx, "x", &bytes, TOKEN.into()).unwrap();
    service::install(&ctx, TOKEN, Scope::User).unwrap();
    let i = service::inspect(&ctx, "x", &bytes, t2.into()).unwrap();
    assert_eq!(i.already_installed, vec![Scope::User]);
    assert!(service::install(&ctx, t2, Scope::User)
        .unwrap_err()
        .contains("already exists"));
    // Not a zip.
    let e = service::inspect(
        &ctx,
        "junk.alderplugin",
        b"not a zip",
        "11111111111111111111111111111111".into(),
    )
    .unwrap_err();
    assert!(e.contains("not a plugin package"), "{e}");
    assert!(e.starts_with("'junk.alderplugin'"), "{e}");
    // Organisation folder not configured.
    assert!(service::install(&ctx, t2, Scope::Organisation).is_err());
    // Bad token shapes never touch the file system.
    assert!(service::install(&ctx, "../../etc", Scope::User).is_err());
}

#[test]
fn update_carries_overrides_and_remove_refuses_pinned_and_org() {
    let (ctx, bytes, d) = setup("upd");
    service::inspect(&ctx, "x", &bytes, "7777777777777777777777777777777a".into()).unwrap();
    service::install(&ctx, "7777777777777777777777777777777a", Scope::Project).unwrap();
    // A second version of the same plugin, made from the example with a new version number.
    let src = d.join("v11");
    copy_dir(&root().join("examples/plugins/example-spec"), &src);
    let m = std::fs::read_to_string(src.join("plugin.toml")).unwrap();
    std::fs::write(src.join("plugin.toml"), m.replacen("1.0.0", "1.1.0", 1)).unwrap();
    let (pkg, _) = alder_plugin::package::pack(&src, &d, None).unwrap();
    let b2 = std::fs::read(pkg).unwrap();
    let t2 = "7777777777777777777777777777777b";
    service::inspect(&ctx, "y", &b2, t2.into()).unwrap();
    service::install(&ctx, t2, Scope::Project).unwrap();

    let id = "com.example.str-001";
    service::pin(&ctx, id, "1.0.0").unwrap();
    service::set_param(&ctx, id, "n_pos", Some(4.2)).unwrap();
    let e = service::remove(&ctx, Scope::Project, id, "1.0.0").unwrap_err();
    assert!(e.contains("Stop using"), "{e}");
    let s = service::summary(&ctx);
    assert!(s
        .plugins
        .iter()
        .any(|p| p.version == "1.0.0" && p.update.as_deref() == Some("1.1.0")));

    let dropped = service::update(&ctx, id, "1.1.0").unwrap();
    assert!(dropped.is_empty(), "{dropped:?}");
    let s = service::summary(&ctx);
    let p = s.plugins.iter().find(|p| p.version == "1.1.0").unwrap();
    assert_eq!(p.used.state, "pinned");
    assert_eq!(
        p.parameters.iter().find(|q| q.id == "n_pos").unwrap().value,
        Some(4.2)
    );
    service::remove(&ctx, Scope::Project, id, "1.0.0").unwrap();
    assert_eq!(service::summary(&ctx).plugins.len(), 1);
    assert!(service::remove(&ctx, Scope::Project, id, "1.0.0").is_err());
    assert!(service::remove(&ctx, Scope::Organisation, id, "1.1.0")
        .unwrap_err()
        .contains("administrator"));
    assert!(service::update(&ctx, id, "9.9.9").is_err());
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}

fn request(port: u16, head: &str, body: &[u8]) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let h = format!(
        "{head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(h.as_bytes()).unwrap();
    s.write_all(body).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn http_guards_host_and_token() {
    let (ctx, bytes, _d) = setup("http");
    let (app, server) = App::bind(ctx, 0).unwrap();
    let port = app.port;
    let token = app.token.clone();
    std::thread::spawn(move || app.serve(server));
    let host = format!("Host: 127.0.0.1:{port}");
    let page = request(port, &format!("GET / HTTP/1.1\r\n{host}"), b"");
    assert!(page.contains("200"), "{page}");
    assert!(page.contains(&token), "the token is embedded in the page");
    assert!(request(port, "GET / HTTP/1.1\r\nHost: evil.example", b"").contains("403"));
    assert!(request(
        port,
        &format!("POST /api/inspect HTTP/1.1\r\n{host}"),
        &bytes
    )
    .contains("403"));
    let ok = request(
        port,
        &format!("POST /api/inspect HTTP/1.1\r\n{host}\r\nX-Alder-Token: {token}"),
        &bytes,
    );
    assert!(
        ok.contains("200") && ok.contains("\"verdict\":\"warnings\""),
        "{ok}"
    );
    let list = request(port, &format!("GET /api/plugins HTTP/1.1\r\n{host}"), b"");
    assert!(list.contains("\"plugins\":[]"), "{list}");
}

#[test]
fn json_contract_can_be_pinned_overridden_updated_and_unpinned() {
    let (ctx, bytes, d) = setup("json");
    let toml = std::fs::read_to_string(ctx.contract.as_ref().unwrap()).unwrap();
    let c = alder_core::contract::Contract::from_toml_str(&toml).unwrap();
    let jp = d.join("c.json");
    std::fs::write(&jp, serde_json::to_string_pretty(&c).unwrap()).unwrap();
    let mut ctx = ctx;
    ctx.contract = Some(jp.clone());
    let tok = "7777777777777777777777777777777c";
    service::inspect(&ctx, "x", &bytes, tok.into()).unwrap();
    service::install(&ctx, tok, Scope::Project).unwrap();
    let id = "com.example.str-001";
    service::pin(&ctx, id, "1.0.0").unwrap();
    let s = service::summary(&ctx);
    assert!(s.trust_store_error.is_none(), "{:?}", s.trust_store_error);
    assert_eq!(s.plugins[0].used.state, "pinned");
    service::set_param(&ctx, id, "n_pos", Some(4.2)).unwrap();
    let e = service::set_param(&ctx, id, "n_pos", Some(99.0)).unwrap_err();
    assert!(e.starts_with("Outside the range."), "{e}");
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&jp).unwrap()).unwrap();
    assert_eq!(v["plugins"][0]["params"]["n_pos"], 4.2);
    assert!(
        alder_core::contract::Contract::from_json_str(&std::fs::read_to_string(&jp).unwrap())
            .is_ok()
    );
    service::set_param(&ctx, id, "n_pos", None).unwrap();
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&jp).unwrap()).unwrap();
    assert!(v["plugins"][0].get("params").is_none());
    service::unpin(&ctx, id).unwrap();
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&jp).unwrap()).unwrap();
    assert!(v.get("plugins").is_none());
    assert!(service::unpin(&ctx, id).unwrap_err().contains("not pinned"));
}

#[test]
fn compute_plugin_shows_its_code_and_is_approved_per_hash() {
    const TOKEN: &str = "c0de0000c0de0000c0de0000c0de0000";
    let (ctx, _, d) = setup("compute");
    std::env::set_var("ALDER_APPROVALS", d.join("approved.toml"));
    let (pkg, _) =
        alder_plugin::package::pack(&root().join("examples/plugins/example-compute"), &d, None)
            .unwrap();
    let bytes = std::fs::read(pkg).unwrap();
    let i = service::inspect(&ctx, "c.alderplugin", &bytes, TOKEN.into()).unwrap();
    let row = i.rows.iter().find(|r| r.check == "Runs code").unwrap();
    assert_eq!(row.result, "warning");
    assert!(row.detail.contains("vc_floor"), "{}", row.detail);
    service::install(&ctx, TOKEN, Scope::Project).unwrap();

    let p = &service::summary(&ctx).plugins[0];
    assert_eq!(p.compute.len(), 1);
    assert_eq!(p.compute[0].outputs, ["vc_min_ms (m/s)"]);
    assert_eq!(p.compute[0].source.as_deref(), Some("compute/vc_min.wat"));
    assert!(!p.compute_approved);

    service::set_compute_approval(&ctx, "com.example.str-002", "1.0.0", true).unwrap();
    assert!(service::summary(&ctx).plugins[0].compute_approved);
    service::set_compute_approval(&ctx, "com.example.str-002", "1.0.0", false).unwrap();
    assert!(!service::summary(&ctx).plugins[0].compute_approved);

    // A plugin without code has nothing to approve; an unknown one is reported.
    assert!(service::set_compute_approval(&ctx, "com.example.nope", "1.0.0", true).is_err());
    let _ = std::fs::remove_dir_all(&d);
}
