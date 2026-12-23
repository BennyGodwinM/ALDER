//! HTTP transport for the local interface. The server binds to 127.0.0.1 only. Every request must
//! carry the expected Host header (blocks DNS rebinding), and every POST must carry the per-run
//! token that is embedded in the page (blocks other web pages from driving it). Routing is in
//! [`crate::app`].
//!
//! One thread per connection and one request per connection. It is deliberately this small: the
//! server used before (`tiny_http` 0.12) could leave a connection waiting in its thread pool when
//! the browser opened several at once, so the page sometimes never finished loading.

pub use crate::app::App;
use crate::app::Request as AppRequest;
use crate::service::Ctx;
use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::time::Duration;

/// Set on the copy started after an update.
const RESTARTED: &str = "ALDER_RESTARTED";
/// Also set by every restart since 0.2.0, which start the new copy through `cmd`.
const RESTART_EXE: &str = "ALDER_RESTART_EXE";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Updating from 0.1.0 on Windows: it started the new program directly, which gave the new process
/// the old server's open connections. Nobody answers them, and closing them needs every process
/// that holds them to end, so the browser's page stayed on "Loading…".
///
/// If this process was started that way, start a clean copy and return `true`; the caller must then
/// exit, which closes the connections. The copy is started with `ShellExecute` (through
/// PowerShell), the one way that passes on no handles: `cmd /c start` passes them on too.
pub fn hand_over(contract: Option<&std::path::Path>, port: u16) -> bool {
    let inherited = std::env::var_os(RESTARTED).is_some()
        && std::env::var_os(RESTART_EXE).is_none()
        && port != 0;
    cfg!(windows) && inherited && start_clean(contract, port)
}

#[cfg(not(windows))]
fn start_clean(_: Option<&std::path::Path>, _: u16) -> bool {
    false
}

#[cfg(windows)]
fn start_clean(contract: Option<&std::path::Path>, port: u16) -> bool {
    use std::os::windows::process::CommandExt;
    let (Ok(exe), Ok(dir)) = (std::env::current_exe(), std::env::current_dir()) else {
        return false;
    };
    // The paths are data in environment variables, never part of the script.
    let script = "$ErrorActionPreference = 'Stop'; \
        $s = New-Object System.Diagnostics.ProcessStartInfo; \
        $s.FileName = $env:ALDER_RESTART_EXE; $s.Arguments = $env:ALDER_RESTART_ARGS; \
        $s.WorkingDirectory = $env:ALDER_RESTART_DIR; $s.UseShellExecute = $true; \
        [void][System.Diagnostics.Process]::Start($s)";
    let started = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env(RESTART_EXE, exe)
        .env("ALDER_RESTART_ARGS", restart_args(contract, port))
        .env("ALDER_RESTART_DIR", dir)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success());
    if !started {
        eprintln!(
            "Could not start a clean copy of ALDER. If the page stays on \"Loading…\", close ALDER and start it again."
        );
    }
    started
}

/// The command line of `alder ui` as one string. A Windows file name cannot contain `"`.
#[cfg_attr(not(windows), allow(dead_code))]
fn restart_args(contract: Option<&std::path::Path>, port: u16) -> String {
    let file = contract.map_or(String::new(), |c| format!(" \"{}\"", c.display()));
    format!("ui{file} --port {port}")
}

/// The listening socket, made by [`App::bind`] and run by [`App::serve`].
pub struct Server(TcpListener);

/// Longest request line and headers accepted.
const MAX_HEAD: u64 = 32 * 1024;
/// A browser may open a connection ahead of time and send nothing; let go of it after this.
const IDLE: Duration = Duration::from_secs(30);

struct Head {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
}

impl Head {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// The request line and headers; `None` for a closed, idle or unreadable connection.
fn read_head(r: &mut impl BufRead) -> Option<Head> {
    let mut r = r.take(MAX_HEAD);
    let mut line = || -> Option<String> {
        let mut l = String::new();
        r.read_line(&mut l).ok()?;
        l.ends_with('\n').then(|| l.trim_end().to_string())
    };
    let first = line()?;
    let mut parts = first.split(' ');
    let (method, url) = (parts.next()?.to_string(), parts.next()?.to_string());
    parts.next().filter(|v| v.starts_with("HTTP/1."))?;
    let mut headers = Vec::new();
    loop {
        let l = line()?;
        if l.is_empty() {
            break;
        }
        let (n, v) = l.split_once(':')?;
        headers.push((n.trim().to_string(), v.trim().to_string()));
    }
    Some(Head {
        method,
        url,
        headers,
    })
}

fn send(mut to: &TcpStream, status: u16, content_type: &str, body: &[u8], page: bool) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        411 => "Length Required",
        _ => "Error",
    };
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n",
        body.len()
    );
    if page {
        head.push_str("Content-Security-Policy: default-src 'self' 'unsafe-inline' data:; connect-src 'self' https://api.github.com\r\nX-Frame-Options: DENY\r\n");
    }
    head.push_str("\r\n");
    // The browser may have gone away (Stop, reload); there is nobody to tell.
    let _ = to
        .write_all(head.as_bytes())
        .and_then(|()| to.write_all(body))
        .and_then(|()| to.flush());
    let _ = to.shutdown(Shutdown::Write);
}

impl App {
    /// Bind to an ephemeral (or given) port on 127.0.0.1.
    pub fn bind(ctx: Ctx, port: u16) -> Result<(App, Server), String> {
        // After an update restart the old process may still hold the port for a moment.
        let tries = if std::env::var_os(RESTARTED).is_some() && port != 0 {
            40
        } else {
            1
        };
        let mut listener = TcpListener::bind(("127.0.0.1", port));
        for _ in 1..tries {
            if listener.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
            listener = TcpListener::bind(("127.0.0.1", port));
        }
        let listener = listener.map_err(|e| {
            format!("cannot listen on 127.0.0.1:{port}: {e}. Choose another port with --port.")
        })?;
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
        Ok((App::new(ctx, port), Server(listener)))
    }

    fn host_ok(&self, host: Option<&str>) -> bool {
        matches!(host, Some(h)
            if h == format!("127.0.0.1:{}", self.port) || h == format!("localhost:{}", self.port))
    }

    /// Answer the one request of a connection.
    fn handle(&self, stream: TcpStream) {
        let _ = stream.set_read_timeout(Some(IDLE));
        let _ = stream.set_write_timeout(Some(IDLE));
        let mut reader = BufReader::new(&stream);
        let Some(head) = read_head(&mut reader) else {
            return;
        };
        let error = |status: u16, message: &str| {
            let body = json!({ "error": message }).to_string();
            send(&stream, status, "application/json", body.as_bytes(), false);
        };
        if head.header("Transfer-Encoding").is_some() {
            return error(411, "Send the request with a Content-Length.");
        }
        let length: u64 = head
            .header("Content-Length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let mut body = Vec::new();
        if length > 0 {
            if head
                .header("Expect")
                .is_some_and(|v| v.eq_ignore_ascii_case("100-continue"))
            {
                let _ = (&stream).write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
            }
            let limit = crate::service::MAX_UPLOAD as u64 + 1;
            let mut rest = (&mut reader).take(length);
            if (&mut rest).take(limit).read_to_end(&mut body).is_err() {
                return;
            }
            // Read what is over the limit too: closing on unread data would lose the answer.
            let _ = std::io::copy(&mut rest, &mut std::io::sink());
        }
        if !self.host_ok(head.header("Host")) {
            return error(
                403,
                "Wrong Host header. Open the address printed by 'alder ui'.",
            );
        }
        let r = self.respond(&AppRequest {
            method: &head.method,
            url: &head.url,
            token: head.header("X-Alder-Token"),
            file_name: head.header("X-File-Name"),
            body: &body,
        });
        let is_page = head.method == "GET" && head.url == "/";
        send(&stream, r.status, &r.content_type, &r.body, is_page);
        if r.status == 200
            && head.url == "/api/update/install"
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
        // On Windows the new copy gets a console window of its own (`start` without `/B`), so the
        // person can see that ALDER is running and close it. The paths go through environment
        // variables inside quotes, so that cmd does not read `&`, `^` or `%` in a folder name as
        // part of the command.
        #[cfg(windows)]
        let mut cmd = {
            use std::os::windows::process::CommandExt;
            let mut c = std::process::Command::new("cmd");
            let mut line = String::from(r#"/d /v:off /c start "ALDER" "%ALDER_RESTART_EXE%" ui"#);
            c.env(RESTART_EXE, exe);
            if let Some(contract) = self.ctx().contract {
                line.push_str(r#" "%ALDER_RESTART_CONTRACT%""#);
                c.env("ALDER_RESTART_CONTRACT", contract);
            }
            line.push_str(&format!(" --port {}", self.port));
            c.raw_arg(line);
            c.creation_flags(CREATE_NO_WINDOW); // for cmd itself, not for ALDER
            c
        };
        #[cfg(not(windows))]
        let mut cmd = {
            let mut c = std::process::Command::new(exe);
            c.arg("ui");
            if let Some(contract) = self.ctx().contract {
                c.arg(contract);
            }
            c.args(["--port", &self.port.to_string()]);
            c
        };
        cmd.env(RESTARTED, "1");
        // Give the browser the response before the port is released.
        std::thread::sleep(std::time::Duration::from_millis(400));
        match cmd.spawn() {
            Ok(_) => std::process::exit(0),
            Err(e) => eprintln!("Could not restart ALDER: {e}. Start 'alder ui' again yourself."),
        }
    }

    pub fn serve(&self, server: Server) {
        // One thread per connection, so a long update download does not block the page or Cancel.
        std::thread::scope(|sc| {
            for stream in server.0.incoming() {
                match stream {
                    Ok(stream) => {
                        sc.spawn(|| self.handle(stream));
                    }
                    // For example out of file handles: wait for connections to finish.
                    Err(_) => std::thread::sleep(Duration::from_millis(100)),
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::restart_args;
    use std::path::Path;

    #[test]
    fn restart_arguments_keep_an_awkward_path_as_one_argument() {
        let path = Path::new("C:\\wing R&D (100%) ^x\\wing [2].toml");
        assert_eq!(
            restart_args(Some(path), 8123),
            "ui \"C:\\wing R&D (100%) ^x\\wing [2].toml\" --port 8123"
        );
        assert_eq!(restart_args(None, 8123), "ui --port 8123");
    }
}
