//! Import screen API. Wraps the real importers of `alder-core` (the same code as
//! `alder import avides|orion|mass|modes`). A preview computes the result of merging the import into the
//! open contract and lists every changed field; apply writes it (after saving a backup copy).
//! Nothing is written by a preview.

use alder_core::contract::{self, Contract, Severity};
use alder_core::import::{self, avides, mass, modes, orion};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;
use toml::{Table, Value};

use crate::service::{Ctx, MAX_UPLOAD};

/// A preview waiting for the user to apply it.
struct Pending {
    merged: Table,
    base_sha: String,
    source: &'static str,
}

static PENDING: Mutex<Vec<(String, Pending)>> = Mutex::new(Vec::new());

/// The browser build runs one process per request, so previews are also kept as files in the
/// folder named by `ALDER_PENDING_DIR` (unset on the desktop: memory only).
fn pending_file(token: &str) -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("ALDER_PENDING_DIR")?;
    token
        .chars()
        .all(|c| c.is_ascii_hexdigit())
        .then(|| std::path::Path::new(&dir).join(format!("{token}.json")))
}

fn save_pending(token: &str, p: &Pending) {
    if let Some(f) = pending_file(token) {
        let v = json!({"source": p.source, "base_sha": p.base_sha, "merged": toml::to_string(&p.merged).unwrap_or_default()});
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(f, v.to_string());
    }
}

fn load_pending(token: &str) -> Option<Pending> {
    let f = pending_file(token)?;
    let v: Json = serde_json::from_slice(&std::fs::read(&f).ok()?).ok()?;
    let _ = std::fs::remove_file(f);
    Some(Pending {
        merged: v.get("merged")?.as_str()?.parse().ok()?,
        base_sha: v.get("base_sha")?.as_str()?.to_string(),
        source: source_of(v.get("source")?.as_str()?)?,
    })
}
const MAX_PENDING: usize = 8;

fn source_of(s: &str) -> Option<&'static str> {
    ["avides", "orion", "mass", "modes"]
        .into_iter()
        .find(|x| *x == s)
}

/// Why a request failed, and the input of the screen it is about (when it is about one).
#[derive(Debug)]
pub struct Fail {
    pub field: Option<&'static str>,
    pub message: String,
}

impl From<String> for Fail {
    fn from(message: String) -> Self {
        Fail {
            field: None,
            message,
        }
    }
}

impl From<&str> for Fail {
    fn from(message: &str) -> Self {
        message.to_string().into()
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

fn at(field: &'static str) -> impl Fn(String) -> Fail {
    move |message| Fail {
        field: Some(field),
        message,
    }
}

#[derive(Serialize)]
pub struct Row {
    pub field: String,
    pub current: Option<String>,
    pub incoming: Option<String>,
    pub unit: String,
    /// `new`, `replace`, `remove` or `keep`.
    pub action: &'static str,
}

#[derive(Serialize)]
pub struct Message {
    pub path: String,
    pub message: String,
    pub action: String,
}

#[derive(Serialize)]
pub struct Preview {
    pub token: String,
    pub source: &'static str,
    pub file_name: String,
    pub rows: Vec<Row>,
    pub unchanged: usize,
    pub notes: Vec<String>,
    pub gaps: Vec<Message>,
    pub errors: Vec<Message>,
    pub warnings: Vec<Message>,
    /// Why the import cannot be applied (empty when it can).
    pub blocked: Option<String>,
    pub changes: usize,
}

fn flatten(prefix: &str, v: &Value, out: &mut BTreeMap<String, Value>) {
    match v {
        Value::Table(t) => {
            for (k, x) in t {
                if prefix.is_empty() && k == "provenance" {
                    continue;
                }
                let p = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten(&p, x, out);
            }
        }
        Value::Array(a) if !a.is_empty() && a.iter().all(Value::is_table) => {
            // A `[[flexible]]` entry has no name; other entries are known by theirs.
            let id = |x: &Value| {
                if prefix == "flexible" {
                    Some(flexible_key(x))
                } else {
                    x.get("name").and_then(Value::as_str).map(String::from)
                }
            };
            for (i, x) in a.iter().enumerate() {
                let own = id(x);
                // Two entries of one name are two entries: number the later ones.
                let earlier = a[..i].iter().filter(|y| own.is_some() && id(y) == own);
                let n = earlier.count();
                let mut key = own.clone().unwrap_or_else(|| i.to_string());
                if n > 0 {
                    key = format!("{key} #{}", n + 1);
                }
                flatten(&format!("{prefix}[{key}]"), x, out);
            }
        }
        _ => {
            out.insert(prefix.to_string(), v.clone());
        }
    }
}

/// A `[[flexible]]` entry is known by what `alder import modes` replaces: condition, surface and
/// symmetry, not by its position in the list.
fn flexible_key(x: &Value) -> String {
    let get = |k: &str, none: &'static str| x.get(k).and_then(Value::as_str).unwrap_or(none);
    format!(
        "{}, {}, {}",
        get("condition", "all loadings"),
        get("surface", "wing"),
        get("symmetry", "symmetric")
    )
}

fn show(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Float(f) => {
            let r = format!("{f:.6}");
            r.trim_end_matches('0').trim_end_matches('.').to_string()
        }
        Value::Array(a) => format!("[{}]", a.iter().map(show).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (
        a.as_float().or(a.as_integer().map(|i| i as f64)),
        b.as_float().or(b.as_integer().map(|i| i as f64)),
    ) {
        (Some(x), Some(y)) if !a.is_array() => {
            (x - y).abs() <= 1e-12 * x.abs().max(y.abs()).max(1.0)
        }
        _ => a == b,
    }
}

/// Unit shown for a field, read from the contract's naming convention (`mtow_kg`, `span_m`, ...).
fn unit(field: &str) -> &'static str {
    let leaf = field.rsplit('.').next().unwrap_or(field);
    for (suffix, u) in [
        ("_kgm2", "kg·m²"),
        ("_kgm3", "kg/m³"),
        ("_kg", "kg"),
        ("_m2", "m²"),
        ("_ms", "m/s"),
        ("_pa", "Pa"),
        ("_deg", "deg"),
        ("_hz", "Hz"),
        ("_per_rad", "1/rad"),
        ("_m", "m"),
        ("_n", "N"),
        ("_nm", "N·m"),
    ] {
        if leaf.ends_with(suffix) {
            return u;
        }
    }
    ""
}

fn parent(field: &str) -> &str {
    field.rfind('.').map_or("", |i| &field[..i])
}

/// Rows describing what merging `incoming` over `base` changes. Fields of `base` that the import
/// does not provide are listed (as `keep`) only where the import touches the same table. When
/// `incoming` is the whole new contract (`whole`), a field it does not have is removed.
fn diff(base: &Table, incoming: &Table, whole: bool) -> (Vec<Row>, usize) {
    let (mut b, mut i) = (BTreeMap::new(), BTreeMap::new());
    flatten("", &Value::Table(base.clone()), &mut b);
    flatten("", &Value::Table(incoming.clone()), &mut i);
    let mut rows = Vec::new();
    let mut unchanged = 0;
    for (k, v) in &i {
        match b.get(k) {
            Some(cur) if same(cur, v) => unchanged += 1,
            Some(cur) => rows.push(Row {
                field: k.clone(),
                current: Some(show(cur)),
                incoming: Some(show(v)),
                unit: unit(k).into(),
                action: "replace",
            }),
            None => rows.push(Row {
                field: k.clone(),
                current: None,
                incoming: Some(show(v)),
                unit: unit(k).into(),
                action: "new",
            }),
        }
    }
    let touched: BTreeSet<&str> = i.keys().map(|k| parent(k)).collect();
    for (k, cur) in &b {
        if !i.contains_key(k) && (whole || touched.contains(parent(k))) {
            rows.push(Row {
                field: k.clone(),
                current: Some(show(cur)),
                incoming: None,
                unit: unit(k).into(),
                action: if whole { "remove" } else { "keep" },
            });
        }
    }
    (rows, unchanged)
}

fn text_of(bytes: &[u8]) -> Result<String, String> {
    String::from_utf8(bytes.to_vec()).map_err(|_| {
        "The file is not text. Choose an AVIDES or ORION export (.toml or .json).".into()
    })
}

fn random_token() -> String {
    use rand_core::RngCore;
    let mut b = [0u8; 12];
    rand_core::OsRng.fill_bytes(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// One input file of an import: read from `path` on this computer, or sent as `name` + `text`.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Input {
    pub path: Option<String>,
    pub name: Option<String>,
    pub text: Option<String>,
    /// A file sent as it is, after the request (binary OP2 files).
    #[serde(skip)]
    pub bytes: Option<Vec<u8>>,
}

/// Everything the screen can send for one import (the options of `alder import`).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Request {
    /// AVIDES only: `native` reads `project` + `solution` (+ `vn`) instead of an exchange `file`.
    pub mode: Option<String>,
    pub file: Option<Input>,
    pub project: Option<Input>,
    pub solution: Option<Input>,
    pub vn: Option<Input>,
    pub supplement: Option<Input>,
    pub cert_basis: Option<String>,
    pub cert_amendment: Option<String>,
    pub category: Option<String>,
    /// Mass item list: add to the items already there instead of replacing them.
    #[serde(default)]
    pub append: bool,
    /// Normal modes: the node map, and the options of `alder import modes` as typed.
    pub nodes: Option<Input>,
    pub condition: Option<String>,
    pub surface: Option<String>,
    #[serde(default)]
    pub antisymmetric: bool,
    pub component: Option<String>,
    pub mass_scale: Option<String>,
    pub generalised_mass: Option<String>,
    pub max_modes: Option<String>,
    pub fmax: Option<String>,
    pub damping: Option<String>,
}

const CERT_BASES: [&str; 6] = ["far23", "cs23", "astm_f3116", "far25", "cs25", "none"];

/// The file's name and bytes. `what` names the input in messages.
fn resolve(i: &Input, what: &str) -> Result<(String, Vec<u8>), String> {
    if let Some(b) = &i.bytes {
        if b.len() > MAX_UPLOAD {
            return Err(format!(
                "The {what} is larger than 20 MB. Use 'alder import' on the command line."
            ));
        }
        return Ok((
            i.name.clone().unwrap_or_else(|| what.to_string()),
            b.clone(),
        ));
    }
    if let Some(t) = &i.text {
        if t.len() > MAX_UPLOAD {
            return Err(format!(
                "The {what} is larger than 20 MB. Choose the right file."
            ));
        }
        return Ok((
            i.name.clone().unwrap_or_else(|| what.to_string()),
            t.clone().into_bytes(),
        ));
    }
    let path = i.path.as_deref().unwrap_or("").trim();
    if path.is_empty() {
        return Err(format!("Enter the path of the {what}, or use Browse."));
    }
    let p = Path::new(path);
    let md = std::fs::metadata(p).map_err(|e| {
        format!(
            "Cannot read '{}': {e}. Check the path and permissions.",
            p.display()
        )
    })?;
    if md.is_dir() {
        return Err(format!(
            "'{}' is a folder. Choose the {what} itself, a file.",
            p.display()
        ));
    }
    if md.len() as usize > MAX_UPLOAD {
        return Err(format!(
            "The {what} is larger than 20 MB. Choose the right file."
        ));
    }
    let bytes = std::fs::read(p).map_err(|e| {
        format!(
            "Cannot read '{}': {e}. Check the path and permissions.",
            p.display()
        )
    })?;
    let name = p
        .file_name()
        .map_or(path.to_string(), |f| f.to_string_lossy().into_owned());
    Ok((name, bytes))
}

/// Build a preview of importing `bytes` (named `file_name`) from `source` into the open contract.
pub fn preview(ctx: &Ctx, source: &str, file_name: &str, bytes: &[u8]) -> Result<Preview, String> {
    let req = Request {
        file: Some(Input {
            name: Some(file_name.into()),
            text: Some(text_of(bytes)?),
            path: None,
            bytes: None,
        }),
        ..Request::default()
    };
    run(ctx, source, &req).map_err(|e| e.message)
}

/// Build a preview from the request of the screen.
pub fn run(ctx: &Ctx, source: &str, req: &Request) -> Result<Preview, Fail> {
    let src = source_of(source)
        .ok_or("Unknown source. Choose AVIDES, ORION, mass item list or normal modes.")?;
    match src {
        "mass" => return run_mass(ctx, req),
        "modes" => return run_modes(ctx, req),
        _ => {}
    }
    let need = |i: &Option<Input>, what: &str| -> Result<(String, Vec<u8>), String> {
        resolve(
            i.as_ref()
                .ok_or(format!("Enter the path of the {what}, or use Browse."))?,
            what,
        )
    };
    let native = src == "avides" && req.mode.as_deref() == Some("native");
    let (file_name, bytes) = if native {
        need(&req.project, "AVIDES project file")?
    } else {
        need(&req.file, "export file")?
    };
    let json_in = file_name.to_ascii_lowercase().ends_with(".json");
    let (base, base_sha) = match &ctx.contract {
        Some(p) => {
            let raw = std::fs::read(p).map_err(|e| {
                format!(
                    "Cannot read the open contract '{}': {e}. Check that the file still exists.",
                    p.display()
                )
            })?;
            let t = alder_core::input::text(&raw)
                .and_then(|t| import::read_table(t, false).map_err(|e| e.to_string()))
                .map_err(|e| {
                    format!("The open contract is not readable: {e}. Fix it with 'alder validate'.")
                })?;
            (t, alder_core::manifest::sha256_hex(&raw))
        }
        None => (Table::new(), String::new()),
    };
    let chosen = req
        .cert_basis
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());
    if let Some(c) = chosen {
        if !CERT_BASES.contains(&c) {
            return Err(format!(
                "Unknown certification basis '{c}'. Choose one of: {}.",
                CERT_BASES.join(", ")
            )
            .into());
        }
    }
    let (merged, notes) = match src {
        "avides" => {
            let ex = if native {
                let (_, sol) = need(&req.solution, "AVIDES solution.json")?;
                let vn = match &req.vn {
                    Some(i)
                        if i.path.as_deref().is_some_and(|p| !p.trim().is_empty())
                            || i.text.is_some() =>
                    {
                        Some(text_of(&resolve(i, "V-n file")?.1)?)
                    }
                    _ => None,
                };
                avides::from_native(
                    &text_of(&bytes)?,
                    &alder_core::manifest::sha256_hex(&bytes),
                    &text_of(&sol)?,
                    vn.as_deref(),
                    req.category
                        .as_deref()
                        .map(str::trim)
                        .filter(|c| !c.is_empty()),
                    None,
                )
            } else {
                let text = text_of(&bytes)?;
                if json_in {
                    avides::Export::from_json_str(&text)
                } else {
                    avides::Export::from_toml_str(&text)
                }
            }
            .map_err(|e| e.to_string())?;
            let opts = avides::Options {
                cert_basis: chosen.map(String::from),
                cert_amendment: req
                    .cert_amendment
                    .as_deref()
                    .map(str::trim)
                    .filter(|c| !c.is_empty())
                    .map(String::from),
            };
            let mut draft = avides::import(&ex, &opts).map_err(|e| e.to_string())?;
            // AVIDES knows neither the certification basis nor ALDER's schema version. Never let
            // the importer's defaults overwrite what the user already set.
            if let Some(Value::Table(a)) = draft.table.get_mut("aircraft") {
                let own = base.get("aircraft").and_then(Value::as_table);
                if chosen.is_none() && own.is_some_and(|o| o.contains_key("cert_basis")) {
                    a.remove("cert_basis");
                    a.remove("cert_amendment");
                    draft
                        .notes
                        .retain(|n| !n.starts_with("cert_basis is `none`"));
                    draft.notes.push("Your certification basis and amendment are kept; AVIDES does not state one. Choose one above to replace it.".into());
                }
            }
            if base.contains_key("schema_version") {
                draft.table.remove("schema_version");
            }
            if let Some(sp) = req.supplement.as_ref().filter(|i| {
                i.text.is_some() || i.path.as_deref().is_some_and(|p| !p.trim().is_empty())
            }) {
                let (sname, sbytes) = resolve(sp, "supplement file")?;
                import::apply_supplement(
                    &mut draft,
                    &text_of(&sbytes)?,
                    sname.to_ascii_lowercase().ends_with(".json"),
                    &sname,
                    &sbytes,
                )
                .map_err(|e| format!("Supplement '{sname}': {e}"))?;
            }
            let mut m = base.clone();
            import::merge(&mut m, &draft.table);
            (m, draft.notes)
        }
        _ => {
            if ctx.contract.is_none() {
                return Err("ORION loads are added to a contract. Open one first: start with 'alder ui <contract.toml>'.".into());
            }
            let text = text_of(&bytes)?;
            let ex = if json_in {
                orion::Export::from_json_str(&text)
            } else {
                orion::Export::from_toml_str(&text)
            }
            .map_err(|e| e.to_string())?;
            let draft = orion::import(&ex, &base).map_err(|e| e.to_string())?;
            (draft.table, draft.notes)
        }
    };
    let (rows, unchanged) = diff(&base, &merged, false);
    finish(
        ctx,
        Built {
            source: src,
            file_name,
            merged,
            base_sha,
            rows,
            unchanged,
            notes,
        },
    )
}

/// An import that has been computed but not checked or stored yet.
struct Built {
    source: &'static str,
    file_name: String,
    merged: Table,
    base_sha: String,
    rows: Vec<Row>,
    unchanged: usize,
    notes: Vec<String>,
}

/// Check the result of an import, keep it for `apply`, and describe it for the screen.
fn finish(ctx: &Ctx, built: Built) -> Result<Preview, Fail> {
    let Built {
        source: src,
        file_name,
        merged,
        base_sha,
        rows,
        unchanged,
        notes,
    } = built;
    let gap_list = import::find_gaps(&merged);
    let n_gaps = gap_list.len();
    let gaps = gap_list
        .into_iter()
        .map(|g| Message {
            path: g.path,
            message: format!("not provided ({})", g.hint),
            action: "Enter it in the Project screen, or close it with a supplement file above."
                .into(),
        })
        .collect();
    let (mut errors, mut warnings, mut blocked) = (Vec::new(), Vec::new(), None);
    match import::into_contract(&merged) {
        Ok(c) => {
            for i in contract::validate(&c) {
                let m = Message {
                    path: i.path,
                    message: i.message,
                    action: i.action,
                };
                if i.severity == Severity::Error {
                    errors.push(m)
                } else {
                    warnings.push(m)
                }
            }
        }
        Err(_) if n_gaps > 0 => {
            blocked = Some(format!("The result is missing {n_gaps} required value(s), listed on the right, so ALDER cannot write it. Import items are matched to yours by name: rename your mass item to the import's name, or choose a supplement file with the missing values, then import again."));
        }
        Err(e) => {
            blocked = Some(format!("The result is not a valid contract: {e}. Check the export and the open contract with 'alder validate'."))
        }
    }
    if blocked.is_none() && ctx.contract.is_none() {
        blocked = Some("No project is open, so there is nothing to write to. Start with 'alder ui <contract.toml>', or use 'alder import avides -o <contract.toml>'.".into());
    }
    let changes = rows.iter().filter(|r| r.action != "keep").count();
    let token = random_token();
    let pending = Pending {
        merged,
        base_sha,
        source: src,
    };
    save_pending(&token, &pending);
    let mut p = PENDING.lock().map_err(|_| "internal error")?;
    if p.len() >= MAX_PENDING {
        p.remove(0);
    }
    p.push((token.clone(), pending));
    Ok(Preview {
        token,
        source: src,
        file_name,
        rows,
        unchanged,
        notes,
        gaps,
        errors,
        warnings,
        blocked,
        changes,
    })
}

/// The open contract, for the imports that add to one: its text's hash, the raw table, and the
/// same contract as ALDER writes it (what a preview compares against).
fn open_contract(ctx: &Ctx, what: &str) -> Result<(Contract, Table, Table, String), Fail> {
    let path = ctx.contract.as_ref().ok_or_else(|| {
        format!(
            "{what} is added to a contract. Open one first: start with 'alder ui <contract.toml>'."
        )
    })?;
    let raw = std::fs::read(path).map_err(|e| {
        format!(
            "Cannot read the open contract '{}': {e}. Check that the file still exists.",
            path.display()
        )
    })?;
    let bad = |e: &dyn std::fmt::Display| {
        format!("The open contract is not readable: {e}. Fix it with 'alder validate'.")
    };
    let text = alder_core::input::text(&raw).map_err(|e| bad(&e))?;
    let table = import::read_table(text, false).map_err(|e| bad(&e))?;
    let c = import::into_contract(&table).map_err(|e| bad(&e))?;
    let written = written_table(&c)?;
    Ok((c, table, written, alder_core::manifest::sha256_hex(&raw)))
}

fn written_table(c: &Contract) -> Result<Table, Fail> {
    import::read_table(&c.to_toml_string(), false)
        .map_err(|e| format!("The result cannot be written: {e}.").into())
}

fn given(s: &Option<String>) -> Option<&str> {
    s.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

fn file_of(i: &Option<Input>, what: &str, field: &'static str) -> Result<(String, Vec<u8>), Fail> {
    let i = i
        .as_ref()
        .ok_or_else(|| at(field)(format!("Enter the path of the {what}, or use Browse.")))?;
    resolve(i, what).map_err(at(field))
}

fn run_mass(ctx: &Ctx, req: &Request) -> Result<Preview, Fail> {
    let (file_name, bytes) = file_of(&req.file, "mass list", "file")?;
    let text = std::str::from_utf8(&bytes).map_err(|_| {
        at("file")(format!(
            "'{file_name}' is not UTF-8 text. Save it as CSV (UTF-8) and try again."
        ))
    })?;
    let items = mass::parse(text).map_err(|e| at("file")(format!("'{file_name}': {e}")))?;
    let (mut c, _, before, base_sha) = open_contract(ctx, "A mass item list")?;
    let note = mass::apply(&mut c, items, req.append);
    let merged = written_table(&c)?;
    let (rows, unchanged) = diff(&before, &merged, true);
    finish(
        ctx,
        Built {
            source: "mass",
            file_name,
            merged,
            base_sha,
            rows,
            unchanged,
            notes: vec![format!("{note}.")],
        },
    )
}

/// A number typed in a field: empty is `None`; anything else must satisfy `ok`.
fn number(
    s: &Option<String>,
    field: &'static str,
    want: &str,
    ok: impl Fn(f64) -> bool,
) -> Result<Option<f64>, Fail> {
    let Some(t) = given(s) else { return Ok(None) };
    match t.parse::<f64>() {
        Ok(x) if x.is_finite() && ok(x) => Ok(Some(x)),
        _ => Err(at(field)(format!("'{t}' is not valid here. Enter {want}."))),
    }
}

fn run_modes(ctx: &Ctx, req: &Request) -> Result<Preview, Fail> {
    let mut o = modes::Options {
        condition: given(&req.condition).map(String::from),
        surface: given(&req.surface).map(String::from),
        antisymmetric: req.antisymmetric,
        ..modes::Options::default()
    };
    if let Some(c) = given(&req.component) {
        o.component = modes::Component::parse(c).ok_or_else(|| {
            at("component")(format!("'{c}' is not a component. Choose T1, T2 or T3."))
        })?;
    }
    let positive = |x: f64| x > 0.0;
    let gen_mass = number(
        &req.generalised_mass,
        "generalised_mass",
        "a mass in kg above 0",
        positive,
    )?
    .unwrap_or(1.0);
    if let Some(x) = number(&req.mass_scale, "mass_scale", "a factor above 0", positive)? {
        o.mass_scale = x;
    }
    if let Some(x) = number(
        &req.max_modes,
        "max_modes",
        "a whole number, 1 or more",
        |x| x >= 1.0 && x.fract() == 0.0,
    )? {
        o.max_modes = x as usize;
    }
    o.fmax_hz = number(&req.fmax, "fmax", "a frequency in Hz above 0", positive)?;
    o.damping = number(
        &req.damping,
        "damping",
        "a critical damping ratio from 0 to below 1, for example 0.015",
        |x| (0.0..1.0).contains(&x),
    )?;
    let (file_name, bytes) = file_of(&req.file, "modes file", "file")?;
    let read =
        modes::parse_file(&file_name, &bytes, gen_mass).map_err(|e| at("file")(e.to_string()))?;
    o.source = read.source;
    let (nodes_name, node_bytes) = file_of(&req.nodes, "node list", "nodes")?;
    let node_text = String::from_utf8(node_bytes).map_err(|_| {
        at("nodes")(format!(
            "'{nodes_name}' is not a text file. Give one 'grid eta' pair per line."
        ))
    })?;
    let bad_nodes = |e: import::ImportError| at("nodes")(e.to_string());
    let map = modes::parse_node_map(&node_text).map_err(bad_nodes)?;
    o.mirror = modes::parse_mirror_pairs(&node_text).map_err(bad_nodes)?;
    let (entry, mut notes) = modes::flexible_table(&read.modes, &map, &o).map_err(bad_nodes)?;
    notes.splice(0..0, read.note);
    let (_, mut table, before, base_sha) = open_contract(ctx, "A set of normal modes")?;
    modes::add_to_contract(&mut table, entry);
    let c =
        import::into_contract(&table).map_err(|e| format!("The result is not a contract: {e}."))?;
    let merged = written_table(&c)?;
    let (rows, unchanged) = diff(&before, &merged, true);
    finish(
        ctx,
        Built {
            source: "modes",
            file_name,
            merged,
            base_sha,
            rows,
            unchanged,
            notes,
        },
    )
}

/// Preview from a file on this computer, named by path.
pub fn preview_path(ctx: &Ctx, source: &str, path: &str) -> Result<Preview, String> {
    let req = Request {
        file: Some(Input {
            path: Some(path.into()),
            ..Input::default()
        }),
        ..Request::default()
    };
    run(ctx, source, &req).map_err(|e| e.message)
}

/// Write a previewed import to the open contract. The previous file is kept next to it.
pub fn apply(ctx: &Ctx, token: &str) -> Result<Json, String> {
    let pending = {
        let mut p = PENDING.lock().map_err(|_| "internal error")?;
        match p.iter().position(|(t, _)| t == token) {
            Some(i) => {
                if let Some(f) = pending_file(token) {
                    let _ = std::fs::remove_file(f);
                }
                p.remove(i).1
            }
            None => load_pending(token).ok_or("This preview has expired. Choose Import again.")?,
        }
    };
    let path = ctx
        .contract
        .as_ref()
        .ok_or("No project is open. Start with 'alder ui <contract.toml>'.")?;
    let raw = std::fs::read(path).map_err(|e| {
        format!(
            "Cannot read '{}': {e}. Check that the file still exists.",
            path.display()
        )
    })?;
    if alder_core::manifest::sha256_hex(&raw) != pending.base_sha {
        return Err("The contract changed after the preview. Choose Import again to preview against the current file.".into());
    }
    let c = import::into_contract(&pending.merged)
        .map_err(|e| format!("The result is not a complete contract: {e}."))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let backup = path.with_file_name(format!(
        "{}.before-import-{stamp}",
        path.file_name()
            .map_or("contract".into(), |f| f.to_string_lossy().into_owned())
    ));
    std::fs::write(&backup, &raw).map_err(|e| {
        format!(
            "Cannot save a backup copy '{}': {e}. Nothing was changed.",
            backup.display()
        )
    })?;
    std::fs::write(path, c.to_toml_string()).map_err(|e| {
        format!(
            "Cannot write '{}': {e}. Nothing else was changed; your backup is '{}'.",
            path.display(),
            backup.display()
        )
    })?;
    Ok(json!({
        "written": path.file_name().map(|f| f.to_string_lossy()),
        "backup": backup.file_name().map(|f| f.to_string_lossy()),
        "source": pending.source,
        "note": "Comments in the contract file are not kept; the backup copy has them.",
    }))
}

pub fn cancel(token: &str) {
    if let Some(f) = pending_file(token) {
        let _ = std::fs::remove_file(f);
    }
    if let Ok(mut p) = PENDING.lock() {
        p.retain(|(t, _)| t != token);
    }
}

/// A request with a file behind it: one line of JSON, a newline, then the file's bytes. Used by the
/// imports that read the main file as it is (mass list and normal modes, including binary OP2).
fn upload(body: &[u8], file_name: &str) -> Result<Request, String> {
    let split = body
        .iter()
        .position(|b| *b == b'\n')
        .ok_or("bad request: no file after the request")?;
    let (head, rest) = body.split_at(split);
    let mut req: Request = serde_json::from_slice(head).map_err(|e| format!("bad request: {e}"))?;
    let name = req.file.and_then(|f| f.name);
    req.file = Some(Input {
        name: name.or_else(|| Some(file_name.to_string())),
        bytes: Some(rest[1..].to_vec()),
        ..Input::default()
    });
    Ok(req)
}

/// Dispatch `/api/import/<source>/<action>` and `/api/import/<action>`.
pub fn handle(ctx: &Ctx, url: &str, body: &[u8], file_name: &str) -> Result<Json, Fail> {
    let rest = url.trim_start_matches("/api/import/");
    let parts: Vec<&str> = rest.split('/').collect();
    let j = || -> Result<Json, String> {
        serde_json::from_slice(body).map_err(|e| format!("bad request: {e}"))
    };
    let field = |v: &Json, k: &str| -> Result<String, String> {
        v.get(k)
            .and_then(Json::as_str)
            .map(String::from)
            .ok_or(format!("bad request: missing '{k}'"))
    };
    let out = |p: Preview| serde_json::to_value(p).map_err(|e| Fail::from(e.to_string()));
    match parts.as_slice() {
        [src, "preview"] => out(preview(ctx, src, file_name, body)?),
        [src, "preview-path"] => out(preview_path(ctx, src, &field(&j()?, "path")?)?),
        [src, "run"] => out(run(
            ctx,
            src,
            &serde_json::from_slice::<Request>(body).map_err(|e| format!("bad request: {e}"))?,
        )?),
        [src @ ("mass" | "modes"), "upload"] => {
            if body.len() > MAX_UPLOAD {
                return Err(at("file")(
                    "The file is larger than 20 MB. Use 'alder import' on the command line.".into(),
                ));
            }
            out(run(ctx, src, &upload(body, file_name)?)?)
        }
        ["apply"] => Ok(apply(ctx, &field(&j()?, "token")?)?),
        ["cancel"] => {
            cancel(&field(&j()?, "token")?);
            Ok(json!({}))
        }
        _ => Err("Not found.".into()),
    }
}
