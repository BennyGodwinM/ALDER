//! One request per run, so the browser can start it from a service worker.
//!
//! stdin:  a JSON line `{"method","url","token","file_name"}`, then the request body bytes.
//! stdout: a JSON line `{"status","content_type"}`, then the response body bytes.
//!
//! State lives in the file system (the page gives each run the same in-memory folder, which it
//! keeps in IndexedDB): the open project is the path stored in `/.alder-web/project`.
use alder_ui::app::{App, Request};
use alder_ui::service::Ctx;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::PathBuf;

/// Examples offered on the welcome screen (fictional aircraft, same files as `examples/`).
const EXAMPLES: &[(&str, &str, &str)] = &[
    (
        "light_twin_far23.toml",
        "Light twin (14 CFR Part 23)",
        include_str!("../../../examples/light_twin_far23.toml"),
    ),
    (
        "light_twin_wing_box.toml",
        "Light twin with a wing box (margins)",
        include_str!("../../../examples/light_twin_wing_box.toml"),
    ),
    (
        "transport_far25.toml",
        "Transport (14 CFR Part 25)",
        include_str!("../../../examples/transport_far25.toml"),
    ),
    (
        "transport_far25_flexible.toml",
        "Transport with flexible modes (gust and turbulence)",
        include_str!("../../../examples/transport_far25_flexible.toml"),
    ),
];
const TOKEN: &str = "web";

const STATE: &str = "/.alder-web/project";

fn reply(status: u16, v: Value) -> alder_ui::api::report::Reply {
    alder_ui::api::report::Reply {
        status,
        content_type: "application/json".into(),
        body: v.to_string().into_bytes(),
    }
}

/// A command refused its arguments. The WebAssembly build cannot unwind, so answer with the
/// message and end this request's process.
fn refuse(message: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(
        out,
        "{}",
        json!({"status": 400, "content_type": "application/json"})
    );
    let _ = write!(out, "{}", json!({ "error": message }));
    let _ = out.flush();
    std::process::exit(0);
}

/// Input folders left behind by a request that ended early.
fn remove_old_runs() {
    let Ok(entries) = std::fs::read_dir("/.alder-web") else {
        return;
    };
    for e in entries.flatten() {
        if e.file_name().to_string_lossy().starts_with("alder-run-") {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Save an uploaded contract under /projects (a plain file name, no folders) and open it.
fn store_and_open(
    app: &App,
    name: &str,
    data: &[u8],
    open: &dyn Fn(&App, &str) -> alder_ui::api::report::Reply,
) -> alder_ui::api::report::Reply {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    if base.is_empty() || !base.ends_with(".toml") || base.starts_with('.') {
        return reply(
            400,
            json!({"error": "Choose an ALDER contract file ending in .toml. Create one with 'alder new', or open an example."}),
        );
    }
    let path = format!("/projects/{base}");
    if std::fs::create_dir_all("/projects")
        .and_then(|_| std::fs::write(&path, data))
        .is_err()
    {
        return reply(
            400,
            json!({"error": "Could not store the file in the browser. Free some browser storage and try again."}),
        );
    }
    let r = open(app, &path);
    if r.status != 200 {
        let _ = std::fs::remove_file(&path);
    }
    r
}

fn main() {
    // One process per request: keep previews and temporary files in the (persisted) file system.
    std::env::set_var("ALDER_PENDING_DIR", "/.alder-web/pending");
    std::env::set_var("ALDER_SCRATCH_DIR", "/tmp");
    // Undo history and the list of exported files (the download links) live here too.
    std::env::set_var("ALDER_STATE_DIR", "/.alder-web");
    let _ = std::fs::create_dir_all("/tmp");
    remove_old_runs();
    alder_cli::set_bail(refuse);
    let mut input = Vec::new();
    if std::io::stdin().read_to_end(&mut input).is_err() {
        std::process::exit(1);
    }
    let split = input
        .iter()
        .position(|b| *b == b'\n')
        .unwrap_or(input.len());
    let head: Value = serde_json::from_slice(&input[..split]).unwrap_or(Value::Null);
    let body = input.get(split + 1..).unwrap_or(&[]);
    let s = |k: &str| head.get(k).and_then(Value::as_str);
    let contract = std::fs::read_to_string(STATE)
        .ok()
        .map(|p| PathBuf::from(p.trim()))
        .filter(|p| p.is_file());
    let mut app = App::new(Ctx::from_env(contract.clone()), 0);
    // The service worker adds this token and refuses requests from other sites, so it is not secret.
    app.token = TOKEN.to_string();
    app.engine = Some(alder_cli::engine);
    let method = s("method").unwrap_or("GET");
    let url = s("url").unwrap_or("/");
    let file_name = s("file_name");
    let open = |app: &App, path: &str| {
        let b = json!({ "path": path }).to_string();
        app.respond(&Request {
            method: "POST",
            url: "/api/project/open",
            token: Some(TOKEN),
            file_name: None,
            body: b.as_bytes(),
        })
    };
    let r = match (method, url.split('?').next().unwrap_or("/")) {
        ("GET", "/api/shell") => {
            let mut r = app.respond(&Request {
                method,
                url,
                token: Some(TOKEN),
                file_name,
                body,
            });
            if let Ok(mut v) = serde_json::from_slice::<Value>(&r.body) {
                v["web"] = json!(true);
                r.body = v.to_string().into_bytes();
            }
            r
        }
        ("GET", "/api/web/examples") => reply(
            200,
            json!(EXAMPLES
                .iter()
                .map(|(f, t, _)| json!({"file": f, "title": t}))
                .collect::<Vec<_>>()),
        ),
        ("GET", "/api/web/contract") => {
            match app.ctx().contract.and_then(|p| std::fs::read(p).ok()) {
                Some(bytes) => alder_ui::api::report::Reply {
                    status: 200,
                    content_type: "application/toml".into(),
                    body: bytes,
                },
                None => reply(
                    404,
                    json!({"error": "No project is open. Open one on the Welcome screen first."}),
                ),
            }
        }
        ("POST", "/api/web/example") => {
            let name = serde_json::from_slice::<Value>(body)
                .ok()
                .and_then(|v| v.get("file").and_then(Value::as_str).map(String::from));
            match EXAMPLES
                .iter()
                .find(|(f, _, _)| Some(*f) == name.as_deref())
            {
                Some((f, _, text)) => store_and_open(&app, f, text.as_bytes(), &open),
                None => reply(
                    400,
                    json!({"error": "Unknown example. Reload the page and choose one from the list."}),
                ),
            }
        }
        ("POST", "/api/web/upload") => {
            let name = file_name.unwrap_or("project.toml");
            store_and_open(&app, name, body, &open)
        }
        _ => app.respond(&Request {
            method,
            url,
            token: Some(TOKEN),
            file_name,
            body,
        }),
    };
    let now = app.ctx().contract;
    if now != contract {
        let _ = std::fs::create_dir_all("/.alder-web");
        match &now {
            Some(p) => {
                let _ = std::fs::write(STATE, p.to_string_lossy().as_bytes());
            }
            None => {
                let _ = std::fs::remove_file(STATE);
            }
        }
    }
    let mut out = std::io::stdout().lock();
    let _ = writeln!(
        out,
        "{}",
        json!({"status": r.status, "content_type": r.content_type})
    );
    let _ = out.write_all(&r.body);
    let _ = out.flush();
}
