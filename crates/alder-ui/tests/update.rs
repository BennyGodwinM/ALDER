use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;

fn req(port: u16, head: &str, body: &[u8]) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        s,
        "{head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    s.write_all(body).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

fn release(tag: &str) -> String {
    format!(
        r#"{{"tag_name":"{tag}","name":"ALDER {tag}","body":"Added\n- Tail loads","html_url":"https://example.test/r","prerelease":false,"draft":false,"assets":[]}}"#
    )
}

#[test]
fn update_check_reports_available_current_and_bad_input() {
    let (app, server) = App::bind(Ctx::from_env(None), 0).unwrap();
    let (port, token) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(server));
    let head = format!(
        "POST /api/update/check HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Alder-Token: {token}"
    );
    let newer = req(port, &head, release("v99.0.0").as_bytes());
    assert!(
        newer.contains("\"state\":\"available\"") && newer.contains("\"version\":\"99.0.0\""),
        "{newer}"
    );
    assert!(newer.contains("Tail loads"));
    let same = req(
        port,
        &head,
        release(&format!("v{}", env!("CARGO_PKG_VERSION"))).as_bytes(),
    );
    assert!(same.contains("\"state\":\"current\""), "{same}");
    let bad = req(port, &head, b"not json");
    assert!(
        bad.contains("400") && bad.contains("Could not read the release information"),
        "{bad}"
    );
    let no_token = req(
        port,
        &format!("POST /api/update/check HTTP/1.1\r\nHost: 127.0.0.1:{port}"),
        b"{}",
    );
    assert!(no_token.contains("403"));
}
