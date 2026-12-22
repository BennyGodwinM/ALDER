//! The local HTTP server itself: many connections at once, as a browser opens them.

use alder_ui::server::App;
use alder_ui::service::Ctx;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

fn serve() -> (u16, String) {
    let (app, server) = App::bind(Ctx::from_env(None), 0).unwrap();
    let (port, token) = (app.port, app.token.clone());
    std::thread::spawn(move || app.serve(server));
    (port, token)
}

/// Send `request` and read until the server closes the connection.
fn exchange(port: u16, request: &[u8]) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    s.write_all(request).unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out)
        .expect("the server answered and closed");
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn every_connection_is_answered_while_others_sit_idle() {
    let (port, _) = serve();
    // Connections opened ahead of time that never send anything.
    let idle: Vec<_> = (0..12)
        .map(|_| TcpStream::connect(("127.0.0.1", port)).unwrap())
        .collect();
    std::thread::scope(|sc| {
        for _ in 0..8 {
            sc.spawn(move || {
                for _ in 0..25 {
                    // HTTP/1.1 without "Connection: close": a browser would keep this open.
                    let out = exchange(
                        port,
                        format!("GET /api/shell HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n")
                            .as_bytes(),
                    );
                    assert!(out.starts_with("HTTP/1.1 200 OK\r\n"), "{out}");
                    assert!(out.contains("Connection: close\r\n"), "{out}");
                }
            });
        }
    });
    drop(idle);
}

#[test]
fn bad_requests_are_refused_and_the_server_keeps_going() {
    let (port, token) = serve();
    let out = exchange(
        port,
        b"GET /api/shell HTTP/1.1\r\nHost: evil.example\r\n\r\n",
    );
    assert!(out.starts_with("HTTP/1.1 403"), "{out}");
    let chunked = format!(
        "POST /api/stop HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nTransfer-Encoding: chunked\r\n\r\n"
    );
    assert!(exchange(port, chunked.as_bytes()).starts_with("HTTP/1.1 411"));
    assert_eq!(exchange(port, b"nonsense\r\n\r\n"), "");
    // A client that waits to be told to send its body, as curl does.
    let body = r#"{"run":"x"}"#;
    let out = exchange(
        port,
        format!("POST /api/stop HTTP/1.1\r\nHost: localhost:{port}\r\nX-Alder-Token: {token}\r\nExpect: 100-continue\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes(),
    );
    assert!(
        out.starts_with("HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK"),
        "{out}"
    );
}
