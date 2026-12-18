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
        "x",
        b"not a zip",
        "11111111111111111111111111111111".into(),
    )
    .unwrap_err();
    assert!(e.contains("not a plugin package"), "{e}");
    // Organisation folder not configured.
    assert!(service::install(&ctx, t2, Scope::Organisation).is_err());
    // Bad token shapes never touch the file system.
    assert!(service::install(&ctx, "../../etc", Scope::User).is_err());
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
