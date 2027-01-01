//! Request routing for the interface, independent of the transport (`server` for the local HTTP
//! server, `alder-web` for the browser build). Old doc: HTTP routing for the local interface. The server binds to 127.0.0.1 only. Every request must
//! carry the expected Host header (blocks DNS rebinding), and every POST must carry the per-run
//! token that is embedded in the page (blocks other web pages from driving it).

use crate::analyses;
use crate::api::{self, report::Reply};
use crate::assets;
#[path = "api/cases.rs"]
mod cases_api;
#[path = "api/gust.rs"]
mod gust_api;
#[path = "api/import.rs"]
mod import_api;
#[path = "api/margins.rs"]
mod margins_api;
#[path = "api/mil.rs"]
mod mil_api;
#[path = "api/project.rs"]
mod project_api;
#[path = "api/spanwise.rs"]
pub mod spanwise_api;
#[path = "api/weight.rs"]
mod weight_api;
use crate::service::{self, Ctx, Scope};
use rand_core::RngCore;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[cfg(feature = "server")]
#[path = "api/install.rs"]
pub(crate) mod api_install;
#[cfg(feature = "server")]
#[path = "api/update.rs"]
mod api_update;
#[path = "api/vn.rs"]
mod api_vn;
#[path = "api/overview.rs"]
mod overview_api;
#[path = "api/welcome.rs"]
mod welcome;

const NO_ENGINE: &str =
    "This build of ALDER cannot run analyses. Run them with the 'alder' command.";

pub(crate) const LOGO: &str = include_str!("../../../docs/brand/favicon/favicon.svg");
pub(crate) const INDEX: &str = include_str!("../assets/index.html");

pub struct App {
    pub ctx: std::sync::RwLock<Ctx>,
    /// The `alder` commands, handed in by the program. `None` without them.
    pub engine: Option<analyses::Engine>,
    pub token: String,
    pub port: u16,
    /// Path of the running binary, taken at start (after a replace Linux reports "(deleted)").
    #[cfg(feature = "server")]
    pub(crate) exe: Option<std::path::PathBuf>,
    /// The release found by the last update check: what an install request may fetch.
    #[cfg(feature = "server")]
    pub(crate) pending: std::sync::Mutex<Option<Pending>>,
    #[cfg(feature = "server")]
    pub(crate) cancel: std::sync::atomic::AtomicBool,
    /// Set by the CLI: after a successful update install, start the new binary and exit.
    #[cfg(feature = "server")]
    pub restart_after_update: std::sync::atomic::AtomicBool,
    /// Requests that change project files run one at a time; update routes run alongside.
    pub(crate) serial: std::sync::Mutex<()>,
    /// Stop flags of the slow requests in progress, by the `run` id the page chose.
    runs: std::sync::Mutex<std::collections::HashMap<String, Arc<AtomicBool>>>,
}

#[cfg(feature = "server")]
pub(crate) struct Pending {
    pub(crate) version: String,
    pub(crate) asset_url: String,
    pub(crate) sums_url: String,
}

pub(crate) fn random_hex(n: usize) -> String {
    let mut b = vec![0u8; n];
    rand_core::OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[path = "api/trace.rs"]
mod trace_api;

/// A request with the transport stripped away.
pub struct Request<'a> {
    pub method: &'a str,
    /// Path and query, e.g. `/api/vn?x=1`.
    pub url: &'a str,
    /// Value of the `X-Alder-Token` header, if sent.
    pub token: Option<&'a str>,
    /// Value of the `X-File-Name` header, if sent.
    pub file_name: Option<&'a str>,
    pub body: &'a [u8],
}

fn json_reply(status: u16, v: Value) -> Reply {
    Reply {
        status,
        content_type: "application/json".into(),
        body: v.to_string().into_bytes(),
    }
}

fn result_reply(r: Result<Value, String>, err_status: u16) -> Reply {
    match r {
        Ok(v) => json_reply(200, v),
        Err(e) => json_reply(err_status, json!({"error": e})),
    }
}

impl App {
    /// The routing state without a transport. `port` is only used by transports that check Host.
    pub fn new(ctx: Ctx, port: u16) -> App {
        App {
            ctx: std::sync::RwLock::new(ctx),
            engine: None,
            token: random_hex(16),
            port,
            #[cfg(feature = "server")]
            exe: std::env::current_exe().ok(),
            #[cfg(feature = "server")]
            pending: std::sync::Mutex::new(None),
            #[cfg(feature = "server")]
            cancel: std::sync::atomic::AtomicBool::new(false),
            #[cfg(feature = "server")]
            restart_after_update: std::sync::atomic::AtomicBool::new(false),
            serial: std::sync::Mutex::new(()),
            runs: Default::default(),
        }
    }

    fn runs(
        &self,
    ) -> std::sync::MutexGuard<'_, std::collections::HashMap<String, Arc<AtomicBool>>> {
        self.runs.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The flag of run `id`, made if this is the first request that names it. A Stop can overtake
    /// the request it stops, so either side may create the entry.
    fn run_flag(&self, id: &str) -> Arc<AtomicBool> {
        let mut runs = self.runs();
        // Entries left by a Stop that came after its run had ended; drop them if they pile up.
        if runs.len() >= 64 {
            runs.retain(|_, f| Arc::strong_count(f) > 1);
        }
        runs.entry(id.to_string()).or_default().clone()
    }

    /// Stop the slow request that was sent with `run=<id>`.
    fn stop(&self, id: &str) {
        self.run_flag(id).store(true, Ordering::Relaxed);
    }

    /// Answer a slow GET so that `POST /api/stop` with the same `run` id abandons the computation.
    fn cancellable(&self, query: &str, f: impl FnOnce() -> Reply) -> Reply {
        let Some(id) = query.split('&').find_map(|kv| kv.strip_prefix("run=")) else {
            return f();
        };
        let reply = alder_core::cancel::run(self.run_flag(id), f);
        self.runs().remove(id);
        reply.unwrap_or_else(|| json_reply(409, json!({"error": "Stopped.", "stopped": true})))
    }

    /// A snapshot of the current project and plugin folders.
    pub fn ctx(&self) -> Ctx {
        self.ctx
            .read()
            .map(|c| c.clone())
            .unwrap_or_else(|e| e.into_inner().clone())
    }

    /// Route one request. Static pages, the JSON API and the POST token check all live here.
    pub fn respond(&self, req: &Request) -> Reply {
        let query = req.url.split_once('?').map_or("", |x| x.1);
        let url = req.url.split('?').next().unwrap_or("/");
        let get = req.method == "GET";
        if get && url == "/" {
            return Reply {
                status: 200,
                content_type: "text/html; charset=utf-8".into(),
                body: INDEX.replace("__ALDER_TOKEN__", &self.token).into_bytes(),
            };
        }
        if get && url == "/logo.svg" {
            return Reply {
                status: 200,
                content_type: "image/svg+xml".into(),
                body: LOGO.as_bytes().to_vec(),
            };
        }
        if get {
            if let Some((ct, body)) = url.strip_prefix("/assets/").and_then(assets::get) {
                return Reply {
                    status: 200,
                    content_type: ct.into(),
                    body: body.as_bytes().to_vec(),
                };
            }
        }
        if get && url == "/api/shell" {
            return json_reply(
                200,
                json!({
                    "project": self.ctx().contract.as_ref().and_then(|c| c.file_name())
                        .map(|n| n.to_string_lossy().into_owned()),
                    "contract_version": alder_core::contract::SCHEMA_VERSION,
                    "version": env!("CARGO_PKG_VERSION"),
                    "latest_release_url": alder_core::update::LATEST_RELEASE_URL,
                }),
            );
        }
        if get && url == "/api/spanwise" {
            return result_reply(
                spanwise_api::spanwise(self.ctx().contract.as_deref(), query),
                400,
            );
        }
        if get && url == "/api/analyses" {
            let easa = self.ctx().contract.as_deref().is_some_and(|p| {
                spanwise_api::read_contract(p).is_ok_and(|c| c.aircraft.cert_basis.is_easa())
            });
            return json_reply(200, analyses::list(easa));
        }
        if get {
            if let Some((command, key)) = url
                .strip_prefix("/api/analyses/example/")
                .and_then(|x| x.split_once('/'))
            {
                return result_reply(analyses::example(command, key), 400);
            }
        }
        if get && url == "/api/gust" {
            return self.cancellable(query, || {
                result_reply(gust_api::gust(self.ctx().contract.as_deref(), query), 400)
            });
        }
        if get && url == "/api/margins" {
            return result_reply(
                margins_api::margins(self.ctx().contract.as_deref(), query),
                400,
            );
        }
        if get && url == "/api/weight" {
            return result_reply(weight_api::weight(self.ctx().contract.as_deref()), 400);
        }
        if get && url.starts_with("/api/mil/") {
            if let Some(r) = mil_api::get(self.ctx().contract.as_deref(), url) {
                return result_reply(r, 400);
            }
        }
        if get && url == "/api/vn" {
            return result_reply(api_vn::vn(&self.ctx(), query), 400);
        }
        if get && url == "/api/overview" {
            return json_reply(200, overview_api::overview(&self.ctx()));
        }
        if get && url == "/api/cases" {
            return result_reply(cases_api::cases(&self.ctx(), query), 500);
        }
        if get {
            if let Some(r) = welcome::route_get(&self.ctx(), url) {
                return result_reply(r, 400);
            }
        }
        if get && url == "/api/plugins" {
            let s = service::summary(&self.ctx());
            return json_reply(200, serde_json::to_value(s).unwrap_or(Value::Null));
        }
        if get && url.starts_with("/api/report/") {
            // the status needs the query: it carries the limits chosen on Load cases
            return api::report::get(&self.ctx(), req.url);
        }
        if get && url == "/api/project" {
            return result_reply(project_api::get(&self.ctx()), 400);
        }
        if get && url == "/api/trace" {
            return json_reply(200, trace_api::trace(&self.ctx()));
        }
        if req.method != "POST" {
            return json_reply(404, json!({"error": "Not found."}));
        }
        if req.token != Some(self.token.as_str()) {
            return json_reply(
                403,
                json!({"error": "Missing or wrong session token. Reload the page."}),
            );
        }
        // A long analysis can be stopped, like a gust run.
        if url == "/api/analyses/run" {
            return self.cancellable(query, || result_reply(self.post(url, req.body, ""), 400));
        }
        // Stop, the update routes and the MIL tools (read only) must not wait behind a slow change
        // to the project.
        let _serial = if url.starts_with("/api/update/")
            || url.starts_with("/api/mil/")
            || url == "/api/stop"
        {
            None
        } else {
            Some(self.serial.lock().unwrap_or_else(|e| e.into_inner()))
        };
        // The import errors also name the field of the screen they are about.
        if url.starts_with("/api/import/") {
            let name = req.file_name.unwrap_or("import");
            return match import_api::handle(&self.ctx(), url, req.body, name) {
                Ok(v) => json_reply(200, v),
                Err(e) => json_reply(400, json!({"error": e.message, "field": e.field})),
            };
        }
        result_reply(
            self.post(url, req.body, req.file_name.unwrap_or("plugin.alderplugin")),
            400,
        )
    }

    pub(crate) fn post(&self, url: &str, body: &[u8], file_name: &str) -> Result<Value, String> {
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
            "/api/analyses/run" => {
                let engine = self.engine.ok_or(NO_ENGINE)?;
                analyses::run(engine, self.ctx().contract.as_deref(), body)
            }
            "/api/weight/items-csv" => weight_api::import_items(&self.ctx(), body),
            u if u.starts_with("/api/mil/") => {
                mil_api::post(self.ctx().contract.as_deref(), u, body)
            }
            #[cfg(feature = "server")]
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
            #[cfg(feature = "server")]
            "/api/update/cancel" => {
                self.cancel
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                Ok(json!({}))
            }
            #[cfg(feature = "server")]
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
            "/api/stop" => {
                self.stop(&s(&j()?, "run")?);
                Ok(json!({}))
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
            u if u.starts_with("/api/report/") => {
                api::report::post(&self.ctx(), self.engine, u, body)
            }
            _ => project_api::post(&self.ctx(), url, body)
                .or_else(|| welcome::route_post(&self.ctx(), url, body))
                .unwrap_or(Err("Not found.".into())),
        }
    }
}
