use alder_ui::assets;
use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;

fn get(port: u16, path: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn shell_serves_every_screen_and_api_shell() {
    let (app, server) = App::bind(Ctx::from_env(None), 0).unwrap();
    let port = app.port;
    std::thread::spawn(move || app.serve(server));
    let page = get(port, "/");
    for id in [
        "welcome", "overview", "project", "import", "vn", "cases", "spanwise", "gust", "margins",
        "mil", "report", "trace", "update", "plugins",
    ] {
        let rel = format!("assets/screens/{id}.js");
        assert!(page.contains(&rel), "index.html loads {rel}");
        let r = get(port, &format!("/{rel}"));
        let src = rel.clone();
        assert!(
            r.contains("200") && r.contains("ALDER.register"),
            "{src}: {r}"
        );
        assert!(assets::get(&format!("screens/{id}.js")).is_some());
    }
    assert!(get(port, "/assets/shell.css").contains("text/css"));
    assert!(page.contains("assets/chart.js"));
    assert!(get(port, "/assets/chart.js").contains("ALDER.chart"));
    assert!(get(port, "/assets/nope.js").contains("404"));
    let s = get(port, "/api/shell");
    assert!(
        s.contains("\"contract_version\"") && s.contains("\"project\":null"),
        "{s}"
    );
}

#[test]
fn open_project_switches_contract_without_restart() {
    use std::io::Write as _;
    let (app, server) = App::bind(Ctx::from_env(None), 0).unwrap();
    let (port, token) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(server));
    let post = |body: &str| {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "POST /api/project/open HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Alder-Token: {token}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        let mut o = String::new();
        s.read_to_string(&mut o).unwrap();
        o
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let good = root.join("examples/plugin_light_twin.toml");
    let bad = post(r#"{"path":"/nonexistent/x.toml"}"#);
    assert!(
        bad.contains("400") && bad.contains("Could not read"),
        "{bad}"
    );
    let ok = post(&format!(r#"{{"path":{:?}}}"#, good.to_string_lossy()));
    assert!(ok.contains("plugin_light_twin.toml"), "{ok}");
    assert!(get(port, "/api/shell").contains("plugin_light_twin.toml"));
}
