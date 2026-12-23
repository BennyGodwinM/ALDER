"use strict";
// Import screen (mockup 02). AVIDES, ORION, mass item list and Nastran normal modes into the native
// contract. All are optional: ALDER works fully without them. Data comes from /api/import/*
// (crates/alder-ui/src/api/import.rs), which runs the same importers as
// `alder import avides|orion|mass|modes`. Nothing is written until "Apply".
(() => {
const { el } = ALDER;
const CSS = `
.imp-cards{display:grid;gap:14px;grid-template-columns:repeat(auto-fit,minmax(250px,1fr));align-items:start}.imp-cards>.card{min-width:0}
.imp-head{display:flex;justify-content:space-between;align-items:center;gap:8px;margin-bottom:4px}
.imp-head h2{margin:0}
.imp-tag{font-size:11px;border-radius:999px;padding:1px 8px;border:1px solid color-mix(in srgb,var(--acc) 45%,transparent);color:var(--acc);white-space:nowrap}
.imp-path{display:flex;align-items:center;gap:8px;border-bottom:1px solid var(--border);margin:2px 0 10px}.imp-fld{margin-top:8px}.imp-fld>select{width:100%;margin:2px 0 10px;padding:7px 4px;background:var(--card);color:var(--text);border:1px solid var(--border);border-radius:6px;font:inherit}
.imp-path input{flex:1;min-width:0;background:transparent;border:0;color:var(--text);padding:8px 2px;font:inherit}
.imp-path:focus-within{border-bottom:2px solid var(--acc)}.imp-path input:focus-visible{outline:none}
.imp-path button{border:0;padding:4px 6px;color:var(--dim)}
.imp-btns{display:flex;gap:8px}
.imp-prev h3 .imp-pills{display:flex;gap:6px}
.imp-scroll{overflow-x:auto}.imp-tbl tbody tr{cursor:default}
.imp-act{margin-top:12px;display:flex;gap:8px;justify-content:flex-end;align-items:center}
.imp-act .sub{margin-right:auto}
.imp-side .msg{margin-bottom:6px}
.imp-fld>.msg{margin:-6px 0 10px}.imp-path.err{border-bottom-color:var(--bad)}
.imp-two{display:flex;gap:10px}.imp-two>.imp-fld{flex:1;min-width:0}
.imp-more{margin:2px 0 12px}.imp-more summary{cursor:pointer;color:var(--acc);font-size:12.5px}
.imp-check{display:flex;gap:8px;align-items:center;margin:10px 0 4px}
`;
const fld = () => ({path: "", file: null});
const MAX_FILE = 20000000;
const NAMES = {avides: "AVIDES", orion: "ORION", mass: "mass item list", modes: "normal modes"};
const READING = {avides: "AVIDES input", orion: "ORION input", mass: "mass list", modes: "modes"};
// The modes options, as typed: the names of the request fields.
const MODE_OPTS = {condition: "", surface: "", fmax: "", damping: "", component: "T3", antisymmetric: false, mass_scale: "", generalised_mass: "", max_modes: ""};
let st = {mode: "export", avides: fld(), project: fld(), solution: fld(), vn: fld(), supplement: fld(), orion: fld(), cert: "", amend: "", category: "",
  mass: fld(), append: "replace", modes: fld(), nodes: fld(), opts: {...MODE_OPTS}, more: false,
  preview: null, busy: null, error: null, fieldErr: null, done: null};
let root = null;

function injectCss() {
  if (document.getElementById("imp-css")) return;
  document.head.append(el("style", {id: "imp-css"}, CSS));
}
const given = f => !!(f.file || f.path.trim());
// The id of the screen's input for a field the server (or a size check) reports on.
const inputId = (src, field) => "imp-" + (field === "file" ? src : field === "nodes" ? "nodes" : "m-" + field);
function fail(field, message) { return Object.assign(new Error(message), {field}); }
async function input(f, field) {
  if (!f.file) return {path: f.path};
  if (f.file.size > MAX_FILE) throw fail(field, "The file is larger than 20 MB. Choose the right file, or use 'alder import' on the command line.");
  return {name: f.file.name, text: await f.file.text()};
}
// Mass lists and modes files go to the server as they are (an OP2 is binary): one line of JSON, a
// newline, then the file. A typed path is read by the server, like every other input.
async function sendFile(src, req, f) {
  if (!f.file) return ALDER.post("api/import/" + src + "/run", {...req, file: {path: f.path}});
  if (f.file.size > MAX_FILE - 100000) throw fail("file", "The file is larger than 20 MB. Choose the right file, or use 'alder import' on the command line.");
  const body = new Blob([JSON.stringify({...req, file: {name: f.file.name}}) + "\n", f.file]);
  return ALDER.post("api/import/" + src + "/upload", null, body);
}
async function run(src, dry) {
  st.busy = "Reading the " + READING[src] + "…"; st.error = null; st.fieldErr = null; st.done = null; st.preview = null;
  draw();
  try {
    const req = {};
    if (src === "mass") {
      req.append = st.append === "append";
      st.preview = await sendFile(src, req, st.mass);
    } else if (src === "modes") {
      Object.assign(req, st.opts);
      if (given(st.nodes)) req.nodes = await input(st.nodes, "nodes");
      st.preview = await sendFile(src, req, st.modes);
    } else if (src === "orion") req.file = await input(st.orion);
    else {
      req.mode = st.mode;
      if (st.mode === "native") {
        req.project = await input(st.project); req.solution = await input(st.solution);
        if (st.vn.file || st.vn.path.trim()) req.vn = await input(st.vn);
        req.category = st.category;
      } else req.file = await input(st.avides);
      if (st.supplement.file || st.supplement.path.trim()) req.supplement = await input(st.supplement);
      req.cert_basis = st.cert; req.cert_amendment = st.amend;
    }
    if (!st.preview) st.preview = await ALDER.post("api/import/" + src + "/run", req);
    st.preview.dry = dry;
  } catch (e) {
    // An error about one input of the mass or modes card is shown next to that input.
    if (e.field && (src === "mass" || src === "modes")) {
      st.fieldErr = {id: inputId(src, e.field), message: e.message};
      if (!["file", "nodes", "condition", "surface", "fmax", "damping"].includes(e.field)) st.more = true;
    } else st.error = e.message;
  }
  st.busy = null; draw();
  if (st.fieldErr) { const bad = document.getElementById(st.fieldErr.id); if (bad) bad.focus(); }
}
async function apply() {
  const t = st.preview.token; st.busy = "Writing the contract…"; draw();
  try { st.done = await ALDER.post("api/import/apply", {token: t}); st.preview = null; st.error = null; }
  catch (e) { st.error = e.message; }
  st.busy = null; draw();
}
async function cancel() {
  const t = st.preview && st.preview.token; st.preview = null; draw();
  if (t) try { await ALDER.post("api/import/cancel", {token: t}); } catch (_) {}
}
// The error of one input, and what its control needs to point at it.
const errorOf = id => st.fieldErr && st.fieldErr.id === id ? el("div", {class: "msg e", role: "alert", id: id + "-err"}, st.fieldErr.message) : null;
const invalid = id => st.fieldErr && st.fieldErr.id === id ? {"aria-invalid": "true", "aria-describedby": id + "-err"} : {};
function cleared(e) {
  const id = e.target.id;
  if (!st.fieldErr || st.fieldErr.id !== id) return;
  st.fieldErr = null; e.target.removeAttribute("aria-invalid"); e.target.removeAttribute("aria-describedby");
  const msg = document.getElementById(id + "-err"); if (msg) msg.remove();
  const line = e.target.closest(".imp-path"); if (line) line.classList.remove("err");
}
const lineClass = id => "imp-path" + (st.fieldErr && st.fieldErr.id === id ? " err" : "");
function pathField(key, label, accept, hint) {
  const s = st[key], id = "imp-" + key;
  const src = key === "orion" || key === "mass" || key === "modes" ? key : key === "nodes" ? "modes" : "avides";
  const input = el("input", {id, type: "text", spellcheck: "false", placeholder: hint || "Path of the file, or Browse", value: s.file ? s.file.name : s.path,
    oninput: e => { if (s.file && e.target.value !== s.file.name) s.file = null; s.path = e.target.value; cleared(e); },
    onkeydown: e => { if (e.key === "Enter") run(src, false); }, ...invalid(id)});
  const pick = el("input", {type: "file", accept, hidden: "", "aria-hidden": "true", tabindex: "-1",
    onchange: e => { const f = e.target.files[0]; if (f) { s.file = f; s.path = ""; input.value = f.name; cleared({target: input}); } }});
  return el("div", {class: "imp-fld"}, el("label", {for: id, class: "sub"}, label),
    el("div", {class: lineClass(id)}, input, el("button", {type: "button", disabled: !!st.busy, "aria-label": "Browse for the " + label, onclick: () => pick.click()}, "Browse…"), pick), errorOf(id));
}
function selectField(id, label, opts, get, set) {
  const sel = el("select", {id, onchange: e => { set(e.target.value); cleared(e); }, ...invalid(id)}, opts.map(([v, l]) => el("option", {value: v, selected: get() === v ? "" : null}, l)));
  return el("div", {class: "imp-fld"}, el("label", {for: id, class: "sub"}, label), sel, errorOf(id));
}
function textField(id, label, get, set, hint, enter) {
  return el("div", {class: "imp-fld"}, el("label", {for: id, class: "sub"}, label),
    el("div", {class: lineClass(id)}, el("input", {id, type: "text", value: get(), placeholder: hint || "", oninput: e => { set(e.target.value); cleared(e); },
      onkeydown: e => { if (e.key === "Enter" && enter) run(enter, false); }, ...invalid(id)})), errorOf(id));
}
function buttons(src) {
  const off = !!st.busy;
  return el("div", {class: "imp-btns"},
    el("button", {class: "primary", disabled: off, onclick: () => run(src, false)}, "Import"),
    el("button", {disabled: off, onclick: () => run(src, true)}, "Dry run"));
}
const JT = ".json,.toml";
function avidesCard() {
  const native = st.mode === "native";
  const seg = el("div", {class: "seg", role: "radiogroup", "aria-label": "AVIDES input"}, [["export", "Exchange file"], ["native", "Project + solution"]].map(([v, l]) =>
    el("button", {role: "radio", type: "button", "aria-checked": st.mode === v ? "true" : "false", onclick: () => { st.mode = v; draw(); }}, l)));
  const kids = [el("div", {class: "imp-head"}, el("h2", {}, "AVIDES"), el("span", {class: "imp-tag"}, "sizing · config · mass/CG")),
    el("div", {class: "sub"}, "Aircraft Constraint Design"), el("div", {style: "margin:10px 0"}, seg)];
  if (native) kids.push(
    pathField("project", "AVIDES project file (.toml)", ".toml"),
    pathField("solution", "Solution (solution.json from acd run)", ".json"),
    pathField("vn", "V-n file (optional, acd loads --json)", ".json", "Optional"),
    textField("imp-category", "Aircraft category (optional, if the project has none)", () => st.category, v => { st.category = v; }, "for example ga_normal"));
  else kids.push(pathField("avides", "AVIDES exchange file", JT));
  kids.push(selectField("imp-cert", "Certification basis", [["", "Keep current (none if the contract has none)"], ["far23", "FAR 23"], ["cs23", "CS-23"], ["astm_f3116", "ASTM F3116"], ["far25", "FAR 25"], ["cs25", "CS-25"], ["none", "None"]], () => st.cert, v => { st.cert = v; }),
    textField("imp-amend", "Amendment (optional)", () => st.amend, v => { st.amend = v; }, "for example Amendment 23-64"),
    pathField("supplement", "Supplement file (optional, closes gaps)", JT, "Optional: values the export cannot supply"),
    buttons("avides"));
  return el("div", {class: "card"}, ...kids);
}
function orionCard() {
  return el("div", {class: "card"},
    el("div", {class: "imp-head"}, el("h2", {}, "ORION"), el("span", {class: "imp-tag"}, "aero · sectional loads")),
    el("div", {class: "sub"}, "Formerly StokesFOAM. Exchange file (orion-to-alder)"),
    pathField("orion", "ORION export file", JT), buttons("orion"));
}
function massCard() {
  return el("div", {class: "card"},
    el("div", {class: "imp-head"}, el("h2", {}, "Mass item list"), el("span", {class: "imp-tag"}, "weight and balance")),
    el("div", {class: "sub"}, "CSV of mass items into [[mass.items]]. Columns: name, group, mass_kg, x_m, y_m, z_m, and optional ones."),
    pathField("mass", "Mass list (CSV)", ".csv,text/csv"),
    selectField("imp-append", "Existing mass items", [["replace", "Replace them"], ["append", "Keep them and add the list"]], () => st.append, v => { st.append = v; }),
    buttons("mass"));
}
function optionField(key, label, hint) {
  return textField("imp-m-" + key, label, () => st.opts[key], v => { st.opts[key] = v; }, hint, "modes");
}
function modesCard() {
  const anti = el("input", {type: "checkbox", id: "imp-m-antisymmetric", checked: st.opts.antisymmetric, onchange: e => { st.opts.antisymmetric = e.target.checked; }});
  const more = el("details", {class: "imp-more", open: st.more, ontoggle: e => { st.more = e.target.open; }},
    el("summary", {}, "More options"),
    el("label", {class: "imp-check", for: "imp-m-antisymmetric"}, anti, "Antisymmetric modes (lateral gust)"),
    selectField("imp-m-component", "Mode shape component", [["T3", "T3 (vertical)"], ["T2", "T2 (lateral, for a fin)"], ["T1", "T1"]], () => st.opts.component, v => { st.opts.component = v; }),
    optionField("mass_scale", "Mass scale (generalised mass factor)", "1; use 2 for a half model"),
    optionField("generalised_mass", "Generalised mass, kg (OP2 and punch)", "from the OP2, else 1 (mass-normalised shapes)"),
    optionField("max_modes", "Most modes to keep", "8"));
  return el("div", {class: "card"},
    el("div", {class: "imp-head"}, el("h2", {}, "Nastran normal modes"), el("span", {class: "imp-tag"}, "flexible modes")),
    el("div", {class: "sub"}, ".f06, .pch or .op2 into [[flexible]] for gust and turbulence"),
    pathField("modes", "Modes file (.f06, .pch, .op2)", ".f06,.pch,.punch,.op2"),
    pathField("nodes", "Node list (nodes.txt)", ".txt", "One grid and eta per line"),
    el("div", {class: "imp-two"}, optionField("condition", "Loading condition", "optional: all"), optionField("surface", "Surface", "optional: wing")),
    el("div", {class: "imp-two"}, optionField("fmax", "Highest frequency, Hz", "optional"), optionField("damping", "Damping ratio", "optional")),
    more, buttons("modes"));
}
const cell = v => v == null ? "–" : v;
const ACTION = {new: ["g", "new"], replace: ["w", "replaces current"], remove: ["b", "removed"], keep: ["", "not provided, keep"]};
function previewCard() {
  const p = st.preview, name = NAMES[p.source];
  const rows = p.rows.map(r => el("tr", {},
    el("td", {class: "mono"}, r.field), el("td", {class: "mono"}, cell(r.current)), el("td", {class: "mono"}, cell(r.incoming)),
    el("td", {class: "sub"}, r.unit), el("td", {}, el("span", {class: "pill " + ACTION[r.action][0]}, ACTION[r.action][1]))));
  const warn = p.warnings.length + p.gaps.length;
  const body = p.rows.length === 0
    ? el("div", {class: "state"}, p.unchanged + " value" + (p.unchanged === 1 ? "" : "s") + " in the file already match the contract. Nothing to change.")
    : el("div", {class: "imp-scroll"}, el("table", {class: "imp-tbl"}, el("thead", {}, el("tr", {}, ["Contract field", "Current", "Incoming", "Unit", "Action"].map(h => el("th", {scope: "col"}, h)))), el("tbody", {}, rows)));
  const act = el("div", {class: "imp-act"});
  if (p.dry) act.append(el("span", {class: "sub"}, "Dry run: nothing was written."), el("button", {onclick: cancel}, "Close"));
  else {
    if (p.blocked) act.append(el("span", {class: "msg e", role: "alert"}, p.blocked));
    else if (p.errors.length) act.append(el("span", {class: "sub"}, "The result has validation errors. Your previous file is saved as a backup copy."));
    act.append(el("button", {onclick: cancel}, "Cancel"),
      el("button", {class: "primary", disabled: !!p.blocked || p.changes === 0, onclick: apply}, "Apply " + p.changes + " change" + (p.changes === 1 ? "" : "s")));
  }
  return el("div", {class: "card imp-prev", role: "region", "aria-label": "Import preview"},
    el("h3", {}, el("span", {}, "Preview · " + name + " import" + (p.dry ? ", dry run" : "") + " · " + p.file_name),
      el("span", {class: "imp-pills"}, el("span", {class: "pill " + (p.errors.length ? "b" : "g")}, p.errors.length + " errors"), el("span", {class: "pill " + (warn ? "w" : "g")}, warn + " warnings"))),
    body, act);
}
function side() {
  const p = st.preview, a = root.side;
  if (!p) { a.replaceChildren(); return; }
  const kids = [];
  const sect = (t, items, cls) => { if (items.length) { kids.push(el("div", {class: "sec-t"}, t)); for (const m of items) kids.push(el("div", {class: "msg " + cls}, (m.path ? m.path + ": " : "") + m.message + (m.action ? ". " + m.action : ""))); } };
  if (p.notes.length) { kids.push(el("div", {class: "sec-t", style: "margin-top:0"}, "Importer notes")); for (const n of p.notes) kids.push(el("div", {class: "sub", style: "margin-bottom:6px"}, n)); }
  sect("Validation errors", p.errors, "e");
  sect("Missing values (gaps)", p.gaps, "w");
  sect("Validation warnings", p.warnings, "w");
  if (!kids.length) kids.push(el("div", {class: "sub"}, "No notes, gaps or validation messages."));
  a.replaceChildren(el("div", {class: "imp-side"}, ...kids));
}
function draw() {
  const main = root.main;
  const kids = [
    el("h1", {tabindex: "-1", id: "h"}, "Import"),
    el("div", {class: "sub"}, "Optional adapters. ALDER works fully without them. Nothing is written until you apply a preview, and imported values can be edited afterwards."),
    el("div", {class: "imp-cards"}, avidesCard(), orionCard(), massCard(), modesCard()),
  ];
  if (!root.state || !root.state.project) kids.splice(2, 0, el("div", {class: "banner w"}, root.state && root.state.web ? "No project is open. You can preview an AVIDES import, but applying needs one: open an example or a contract file, or create a new project, on the Welcome screen first. ORION loads, mass items and normal modes are added to an open contract." : "No project is open. You can preview an AVIDES import, but applying needs one: start with 'alder ui <contract.toml>'. ORION loads, mass items and normal modes are added to an open contract."));
  if (st.error) kids.push(el("div", {class: "banner e", role: "alert"}, st.error));
  if (st.done) kids.push(el("div", {class: "banner", role: "status"}, "Applied the " + NAMES[st.done.source] + " import to " + st.done.written + ". Previous file saved as " + st.done.backup + ". " + st.done.note + " Reload the other screens to see the new values."));
  if (st.busy) kids.push(el("div", {class: "state", role: "status"}, st.busy));
  else if (st.preview) kids.push(previewCard());
  else if (!st.error && !st.done) kids.push(el("div", {class: "card"}, el("div", {class: "state"}, el("p", {}, "No preview yet."), el("p", {class: "sub"}, "Choose a file and select “Dry run” to see which contract fields would change, or “Import” to review and apply them."))));
  main.replaceChildren(...kids);
  side();
}
ALDER.register("import", {
  title: "Import",
  render(ctx) {
    root = ctx; injectCss(); main_live(ctx);
    st.preview = null; st.busy = null; st.error = null; st.fieldErr = null; st.done = null;
    draw();
  },
});
function main_live(ctx) { ctx.main.setAttribute("aria-live", "polite"); }
})();
