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
        "welcome", "overview", "project", "import", "vn", "cases", "spanwise", "report", "trace",
        "update", "plugins",
    ] {
        let src = format!("/assets/screens/{id}.js");
        assert!(page.contains(&src), "index.html loads {src}");
        let r = get(port, &src);
        assert!(
            r.contains("200") && r.contains("ALDER.register"),
            "{src}: {r}"
        );
        assert!(assets::get(&format!("screens/{id}.js")).is_some());
    }
    assert!(get(port, "/assets/shell.css").contains("text/css"));
    assert!(page.contains("/assets/chart.js"));
    assert!(get(port, "/assets/chart.js").contains("ALDER.chart"));
    assert!(get(port, "/assets/nope.js").contains("404"));
    let s = get(port, "/api/shell");
    assert!(
        s.contains("\"contract_version\"") && s.contains("\"project\":null"),
        "{s}"
    );
}
