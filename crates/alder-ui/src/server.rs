//! HTTP transport for the local interface. The server binds to 127.0.0.1 only. Every request must
//! carry the expected Host header (blocks DNS rebinding), and every POST must carry the per-run
//! token that is embedded in the page (blocks other web pages from driving it). Routing is in
//! [`crate::app`].

pub use crate::app::App;
use crate::app::Request as AppRequest;
use crate::service::Ctx;
use serde_json::json;
use std::io::Read;
use tiny_http::{Header, Request, Response, Server};

fn header<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
    req.headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str())
}

impl App {
    /// Bind to an ephemeral (or given) port on 127.0.0.1.
    pub fn bind(ctx: Ctx, port: u16) -> Result<(App, Server), String> {
        // After an update restart the old process may still hold the port for a moment.
        let tries = if std::env::var_os("ALDER_RESTARTED").is_some() && port != 0 {
            40
        } else {
            1
        };
        let mut server = Server::http(("127.0.0.1", port));
        for _ in 1..tries {
            if server.is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
            server = Server::http(("127.0.0.1", port));
        }
        let server = server.map_err(|e| {
            format!("cannot listen on 127.0.0.1:{port}: {e}. Choose another port with --port.")
        })?;
        let port = server
            .server_addr()
            .to_ip()
            .map(|a| a.port())
            .unwrap_or(port);
        Ok((App::new(ctx, port), server))
    }

    fn host_ok(&self, req: &Request) -> bool {
        matches!(header(req, "Host"), Some(h)
            if h == format!("127.0.0.1:{}", self.port) || h == format!("localhost:{}", self.port))
    }

    /// Handle one request.
    pub fn handle(&self, mut req: Request) {
        let respond = |req: Request, status: u16, ct: &str, body: Vec<u8>, extra: bool| {
            let mut r = Response::from_data(body)
                .with_status_code(status)
                .with_header(Header::from_bytes("Content-Type", ct).expect("header"))
                .with_header(Header::from_bytes("Cache-Control", "no-store").expect("header"));
            if extra {
                r = r
                    .with_header(
                        Header::from_bytes(
                            "Content-Security-Policy",
                            "default-src 'self' 'unsafe-inline' data:; connect-src 'self' https://api.github.com",
                        )
                        .expect("header"),
                    )
                    .with_header(Header::from_bytes("X-Frame-Options", "DENY").expect("header"));
            }
            let _ = req.respond(r);
        };
        if !self.host_ok(&req) {
            let body =
                json!({"error": "Wrong Host header. Open the address printed by 'alder ui'."});
            respond(
                req,
                403,
                "application/json",
                body.to_string().into_bytes(),
                false,
            );
            return;
        }
        let url = req.url().to_string();
        let method = req.method().as_str().to_string();
        let token = header(&req, "X-Alder-Token").map(String::from);
        let file_name = header(&req, "X-File-Name").map(String::from);
        let mut body = Vec::new();
        if method == "POST" {
            let limit = crate::service::MAX_UPLOAD as u64 + 1;
            let _ = req.as_reader().take(limit).read_to_end(&mut body);
        }
        let r = self.respond(&AppRequest {
            method: &method,
            url: &url,
            token: token.as_deref(),
            file_name: file_name.as_deref(),
            body: &body,
        });
        let is_page = method == "GET" && url == "/";
        respond(req, r.status, &r.content_type, r.body, is_page);
        if r.status == 200
            && url == "/api/update/install"
            && self
                .restart_after_update
                .load(std::sync::atomic::Ordering::Relaxed)
        {
            self.restart();
        }
    }

    /// Start the (new) binary with the same project and port, then exit this process.
    fn restart(&self) {
        let Some(exe) = &self.exe else { return };
        let mut args: Vec<std::ffi::OsString> = vec!["ui".into()];
        if let Some(c) = self.ctx().contract {
            args.push(c.into_os_string());
        }
        args.extend(["--port".into(), self.port.to_string().into()]);
        // On Windows a child started directly inherits this process's open sockets (accepted
        // connections are inheritable), so the browser's keep-alive connections to the old server
        // stay open forever and the page hangs. `cmd /c start` launches it without inheriting.
        #[cfg(windows)]
        let mut cmd = {
            use std::os::windows::process::CommandExt;
            let mut c = std::process::Command::new("cmd");
            c.args(["/c", "start", "", "/B"]).arg(exe).args(&args);
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
            c
        };
        #[cfg(not(windows))]
        let mut cmd = {
            let mut c = std::process::Command::new(exe);
            c.args(&args);
            c
        };
        cmd.env("ALDER_RESTARTED", "1");
        // Give the browser the response before the port is released.
        std::thread::sleep(std::time::Duration::from_millis(400));
        match cmd.spawn() {
            Ok(_) => std::process::exit(0),
            Err(e) => eprintln!("Could not restart ALDER: {e}. Start 'alder ui' again yourself."),
        }
    }

    pub fn serve(&self, server: Server) {
        // One thread per request, so a long update download does not block the page or Cancel.
        std::thread::scope(|sc| {
            for req in server.incoming_requests() {
                sc.spawn(|| self.handle(req));
            }
        });
    }
}
