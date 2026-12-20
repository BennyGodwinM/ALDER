//! HTTP routing for the local interface. The server binds to 127.0.0.1 only. Every request must
//! carry the expected Host header (blocks DNS rebinding), and every POST must carry the per-run
//! token that is embedded in the page (blocks other web pages from driving it).

use crate::api;
use crate::assets;
#[path = "api/cases.rs"]
mod cases_api;
#[path = "api/import.rs"]
mod import_api;
#[path = "api/project.rs"]
mod project_api;
#[path = "api/spanwise.rs"]
pub mod spanwise_api;
use crate::service::{self, Ctx, Scope};
use rand_core::RngCore;
use serde_json::{json, Value};
use std::io::Read;
use tiny_http::{Header, Method, Request, Response, Server};

#[path = "api/install.rs"]
mod api_install;
#[path = "api/update.rs"]
mod api_update;
#[path = "api/vn.rs"]
mod api_vn;
#[path = "api/overview.rs"]
mod overview_api;
#[path = "api/welcome.rs"]
mod welcome;

const LOGO: &str = include_str!("../../../docs/brand/favicon/favicon.svg");
const INDEX: &str = include_str!("../assets/index.html");

pub struct App {
    pub ctx: std::sync::RwLock<Ctx>,
    pub token: String,
    pub port: u16,
    /// Path of the running binary, taken at start (after a replace Linux reports "(deleted)").
    exe: Option<std::path::PathBuf>,
    /// The release found by the last update check: what an install request may fetch.
    pending: std::sync::Mutex<Option<Pending>>,
    cancel: std::sync::atomic::AtomicBool,
    /// Set by the CLI: after a successful update install, start the new binary and exit.
    pub restart_after_update: std::sync::atomic::AtomicBool,
    /// Requests that change project files run one at a time; update routes run alongside.
    serial: std::sync::Mutex<()>,
}

struct Pending {
    version: String,
    asset_url: String,
    sums_url: String,
}

fn random_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    rand_core::OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn json_resp(status: u16, v: Value) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(v.to_string())
        .with_status_code(status)
        .with_header(Header::from_bytes("Content-Type", "application/json").expect("header"))
        .with_header(Header::from_bytes("Cache-Control", "no-store").expect("header"))
}

fn header<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
    req.headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str())
}

#[path = "api/trace.rs"]
mod trace_api;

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
        Ok((
            App {
                ctx: std::sync::RwLock::new(ctx),
                token: random_hex(16),
                port,
                exe: std::env::current_exe().ok(),
                pending: std::sync::Mutex::new(None),
                cancel: std::sync::atomic::AtomicBool::new(false),
                restart_after_update: std::sync::atomic::AtomicBool::new(false),
                serial: std::sync::Mutex::new(()),
            },
            server,
        ))
    }

    /// A snapshot of the current project and plugin folders.
    pub fn ctx(&self) -> Ctx {
        self.ctx
            .read()
            .map(|c| c.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    fn host_ok(&self, req: &Request) -> bool {
        matches!(header(req, "Host"), Some(h)
            if h == format!("127.0.0.1:{}", self.port) || h == format!("localhost:{}", self.port))
    }

    /// Handle one request. Returns the status and JSON/HTML body via `respond`.
    pub fn handle(&self, mut req: Request) {
        if !self.host_ok(&req) {
            let _ = req.respond(json_resp(
                403,
                json!({"error": "Wrong Host header. Open the address printed by 'alder ui'."}),
            ));
            return;
        }
        let url = req.url().split('?').next().unwrap_or("/").to_string();
        let method = req.method().clone();
        if method == Method::Get && url == "/" {
            let page = INDEX.replace("__ALDER_TOKEN__", &self.token);
            let _ = req.respond(
                Response::from_string(page)
                    .with_header(
                        Header::from_bytes("Content-Type", "text/html; charset=utf-8")
                            .expect("header"),
                    )
                    .with_header(Header::from_bytes("Cache-Control", "no-store").expect("header"))
                    .with_header(
                        Header::from_bytes(
                            "Content-Security-Policy",
                            "default-src 'self' 'unsafe-inline' data:; connect-src 'self' https://api.github.com",
                        )
                        .expect("header"),
                    )
                    .with_header(Header::from_bytes("X-Frame-Options", "DENY").expect("header")),
            );
            return;
        }
        if method == Method::Get && url == "/logo.svg" {
            let _ =
                req.respond(Response::from_data(LOGO.as_bytes().to_vec()).with_header(
                    Header::from_bytes("Content-Type", "image/svg+xml").expect("header"),
                ));
            return;
        }
        if method == Method::Get {
            if let Some((ct, body)) = url.strip_prefix("/assets/").and_then(assets::get) {
                let _ = req.respond(
                    Response::from_string(body)
                        .with_header(Header::from_bytes("Content-Type", ct).expect("header"))
                        .with_header(
                            Header::from_bytes("Cache-Control", "no-store").expect("header"),
                        ),
                );
                return;
            }
        }
        if method == Method::Get && url == "/api/shell" {
            let _ = req.respond(json_resp(
                200,
                json!({
                    "project": self.ctx().contract.as_ref().and_then(|c| c.file_name())
                        .map(|n| n.to_string_lossy().into_owned()),
                    "contract_version": alder_core::contract::SCHEMA_VERSION,
                    "version": env!("CARGO_PKG_VERSION"),
                    "latest_release_url": alder_core::update::LATEST_RELEASE_URL,
                }),
            ));
            return;
        }
        if method == Method::Get && url == "/api/spanwise" {
            let query = req.url().split_once('?').map_or("", |x| x.1).to_string();
            let _ = req.respond(
                match spanwise_api::spanwise(self.ctx().contract.as_deref(), &query) {
                    Ok(v) => json_resp(200, v),
                    Err(e) => json_resp(400, json!({"error": e})),
                },
            );
            return;
        }
        if method == Method::Get && url == "/api/vn" {
            let query = req.url().split_once('?').map_or("", |x| x.1).to_string();
            let _ = req.respond(match api_vn::vn(&self.ctx(), &query) {
                Ok(v) => json_resp(200, v),
                Err(e) => json_resp(400, json!({"error": e})),
            });
            return;
        }
        if method == Method::Get && url == "/api/overview" {
            let _ = req.respond(json_resp(200, overview_api::overview(&self.ctx())));
            return;
        }
        if method == Method::Get && url == "/api/cases" {
            let query = req.url().split_once('?').map_or("", |x| x.1).to_string();
            let _ = req.respond(match cases_api::cases(&self.ctx(), &query) {
                Ok(v) => json_resp(200, v),
                Err(e) => json_resp(500, json!({"error": e})),
            });
            return;
        }
        if method == Method::Get {
            if let Some(r) = welcome::route_get(&self.ctx(), &url) {
                let _ = req.respond(match r {
                    Ok(v) => json_resp(200, v),
                    Err(e) => json_resp(400, json!({"error": e})),
                });
                return;
            }
        }
        if method == Method::Get && url == "/api/plugins" {
            let s = service::summary(&self.ctx());
            let _ = req.respond(json_resp(
                200,
                serde_json::to_value(s).unwrap_or(Value::Null),
            ));
            return;
        }
        if method == Method::Get && url.starts_with("/api/report/") {
            let r = api::report::get(&self.ctx(), &url);
            let _ = req.respond(
                Response::from_data(r.body)
                    .with_status_code(r.status)
                    .with_header(
                        Header::from_bytes("Content-Type", r.content_type).expect("header"),
                    )
                    .with_header(Header::from_bytes("Cache-Control", "no-store").expect("header")),
            );
            return;
        }
        if method == Method::Get && url == "/api/project" {
            let (status, v) = match project_api::get(&self.ctx()) {
                Ok(v) => (200, v),
                Err(e) => (400, json!({"error": e})),
            };
            let _ = req.respond(json_resp(status, v));
            return;
        }
        if method == Method::Get && url == "/api/trace" {
            let v = trace_api::trace(&self.ctx());
            let _ = req.respond(json_resp(200, v));
            return;
        }
        if method != Method::Post {
            let _ = req.respond(json_resp(404, json!({"error": "Not found."})));
            return;
        }
        if header(&req, "X-Alder-Token") != Some(self.token.as_str()) {
            let _ = req.respond(json_resp(
                403,
                json!({"error": "Missing or wrong session token. Reload the page."}),
            ));
            return;
        }
        let mut body = Vec::new();
        let limit = service::MAX_UPLOAD as u64 + 1;
        let _ = req.as_reader().take(limit).read_to_end(&mut body);
        let file_name = header(&req, "X-File-Name")
            .unwrap_or("plugin.alderplugin")
            .to_string();
        let _serial = if url.starts_with("/api/update/") {
            None
        } else {
            Some(self.serial.lock().unwrap_or_else(|e| e.into_inner()))
        };
        let (status, v) = match self.post(&url, &body, &file_name) {
            Ok(v) => (200, v),
            Err(e) => (400, json!({"error": e})),
        };
        let _ = req.respond(json_resp(status, v));
        if status == 200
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

    fn post(&self, url: &str, body: &[u8], file_name: &str) -> Result<Value, String> {
        let j = || -> Result<Value, String> {
            serde_json::from_slice(body).map_err(|e| format!("bad request: {e}"))
        };
        let s = |v: &Value, k: &str| -> Result<String, String> {
            v.get(k)
                .and_then(|x| x.as_str())
                .map(String::from)
                .ok_or(format!("bad request: missing '{k}'"))
        };
        match url {
            "/api/inspect" => {
                let i = service::inspect(&self.ctx(), file_name, body, random_hex(16))?;
                Ok(serde_json::to_value(i).unwrap_or(Value::Null))
            }
            "/api/install" => {
                let v = j()?;
                let scope = Scope::parse(&s(&v, "scope")?).ok_or("bad request: unknown scope")?;
                let dir = service::install(&self.ctx(), &s(&v, "token")?, scope)?;
                Ok(json!({"installed": dir}))
            }
            u if u.starts_with("/api/import/") => {
                import_api::handle(&self.ctx(), u, body, file_name)
            }
            "/api/update/check" => {
                let text = String::from_utf8_lossy(body);
                let v = api_update::check(env!("CARGO_PKG_VERSION"), &text, api_update::TARGET)?;
                let pending = (v["state"] == "available").then(|| Pending {
                    version: v["version"].as_str().unwrap_or_default().to_string(),
                    asset_url: v["asset_url"].as_str().unwrap_or_default().to_string(),
                    sums_url: v["checksums_url"].as_str().unwrap_or_default().to_string(),
                });
                *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = pending;
                Ok(v)
            }
            "/api/update/cancel" => {
                self.cancel
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                Ok(json!({}))
            }
            "/api/update/install" => {
                use std::sync::atomic::Ordering::Relaxed;
                let p = self
                    .pending
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take()
                    .ok_or("No update has been checked. Open the update dialog and check again.")?;
                if p.asset_url.is_empty() || p.sums_url.is_empty() {
                    return Err("This release has no download for your platform. Open the release page and download it by hand.".into());
                }
                self.cancel.store(false, Relaxed);
                let bin = api_install::fetch_verified(
                    &api_install::allowed_prefix(),
                    &p.asset_url,
                    &p.sums_url,
                    &self.cancel,
                )?;
                let staged = api_install::stage(&bin, &p.version)?;
                if self.cancel.load(Relaxed) {
                    return Err("Update cancelled. Nothing was changed.".into());
                }
                api_install::apply(&staged)?;
                Ok(
                    json!({"installed": p.version, "restarting": self.restart_after_update.load(Relaxed)}),
                )
            }
            "/api/project/open" => {
                let path = std::path::PathBuf::from(s(&j()?, "path")?);
                let text = std::fs::read_to_string(&path).map_err(|e| {
                    format!("Could not read '{}': {e}. Check the path and choose the contract file again.", path.display())
                })?;
                alder_core::contract::Contract::from_toml_str(&text).map_err(|e| {
                    format!("'{}' is not a valid ALDER contract: {e}. Run 'alder validate' on it for details.", path.display())
                })?;
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
                *self.ctx.write().unwrap_or_else(|e| e.into_inner()) = Ctx::from_env(Some(path));
                Ok(json!({"project": name}))
            }
            "/api/cancel" => {
                service::cancel(&s(&j()?, "token")?);
                Ok(json!({}))
            }
            "/api/pin" => {
                let v = j()?;
                service::pin(&self.ctx(), &s(&v, "id")?, &s(&v, "version")?)?;
                Ok(json!({}))
            }
            "/api/unpin" => {
                service::unpin(&self.ctx(), &s(&j()?, "id")?)?;
                Ok(json!({}))
            }
            "/api/remove" => {
                let v = j()?;
                let scope = Scope::parse(&s(&v, "scope")?)
                    .ok_or("Unknown plugin folder. Reload the page and try again.")?;
                service::remove(&self.ctx(), scope, &s(&v, "id")?, &s(&v, "version")?)?;
                Ok(json!({}))
            }
            "/api/approve" | "/api/revoke" => {
                let v = j()?;
                service::set_compute_approval(
                    &self.ctx(),
                    &s(&v, "id")?,
                    &s(&v, "version")?,
                    url == "/api/approve",
                )?;
                Ok(json!({}))
            }
            "/api/update" => {
                let v = j()?;
                let dropped = service::update(&self.ctx(), &s(&v, "id")?, &s(&v, "version")?)?;
                Ok(json!({"dropped": dropped}))
            }
            "/api/param" => {
                let v = j()?;
                let val = match v.get("value") {
                    Some(Value::Null) | None => None,
                    Some(x) => Some(x.as_f64().ok_or("Enter a number.")?),
                };
                service::set_param(&self.ctx(), &s(&v, "id")?, &s(&v, "param")?, val)?;
                Ok(json!({}))
            }
            u if u.starts_with("/api/report/") => api::report::post(&self.ctx(), u, body),
            _ => project_api::post(&self.ctx(), url, body)
                .or_else(|| welcome::route_post(&self.ctx(), url, body))
                .unwrap_or(Err("Not found.".into())),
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
