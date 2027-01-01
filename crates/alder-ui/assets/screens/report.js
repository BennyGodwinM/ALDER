"use strict";
// Report & FEA screen (mockups 06 and 12). Data: /api/report/* (src/api/report.rs).
// States: loading, empty (no project), error (contract does not validate), ready.
(() => {
const { el } = ALDER;
const CSS = `
.rf-grid{display:grid;grid-template-columns:1fr 1fr;gap:14px;align-items:start}
@media (max-width:1100px){.rf-grid{grid-template-columns:1fr}}
.rf-card .rf-h{display:flex;justify-content:space-between;align-items:center}
.rf-incl{list-style:none;padding:0;margin:0 0 12px;columns:2;column-gap:20px}
.rf-incl li{padding:3px 2px;border-bottom:1px solid var(--border);font-size:12.5px;break-inside:avoid}
.rf-chips{display:flex;flex-wrap:wrap;gap:6px;margin:4px 0 12px}
.rf-chip{border:1px solid var(--border);border-radius:999px;padding:3px 12px;font-size:12px;background:transparent;color:var(--dim)}
.rf-chip[aria-pressed=true]{color:var(--acc);border-color:var(--acc);background:color-mix(in srgb,var(--acc) 12%,transparent)}
.rf-files{margin-top:12px;font-size:12px}
.rf-files a,.rf-files .rf-f{display:block;padding:4px 0;border-bottom:1px solid var(--border)}
.rf-files .mono{font-size:11px;color:var(--dim);word-break:break-all}
.rf-files .rf-f a{display:inline;border:0;padding:0}
.rf-bar{height:6px;border-radius:3px;background:var(--border);overflow:hidden;margin:10px 0 4px}
.rf-bar i{display:block;height:100%;width:40%;background:var(--acc);animation:rf-slide 1.1s linear infinite}
@media (prefers-reduced-motion:reduce){.rf-bar i{animation:none;width:100%}}
@keyframes rf-slide{from{margin-left:-40%}to{margin-left:100%}}
.rf-row{display:flex;gap:10px;align-items:center;margin-top:8px;flex-wrap:wrap}
.rf-sel{background:transparent;color:var(--text);border:0;border-bottom:1px solid var(--border);padding:7px 2px;font:inherit;width:100%}
.rf-sel option{background:var(--panel)}
.rf-mesh{margin:10px 0}.rf-mesh summary{cursor:pointer}.rf-mesh .field{margin-top:8px}
`;
if (!document.getElementById("rf-css")) document.head.append(el("style", {id: "rf-css"}, CSS));

let S = null, st = null;
const ui = {format: "pdf", targets: new Set(["nastran"]), part: "wing", level: "limit", out: null, check: false, busy: null, since: 0, rep: null, fea: null, err: {}};

// Browser build: the exported files exist only in the browser, so each gets a Download button.
function download(name) {
  return ALDER.state && ALDER.state.web ? el("button", {type: "button", class: "link", "aria-label": "Download " + name,
    onclick: () => ALDER.saveFile("api/report/file/" + encodeURIComponent(name), name)}, "Download") : null;
}
const lastLink = n => el("div", {class: "rf-f"}, el("a", {href: "api/report/file/" + encodeURIComponent(n), target: "_blank", rel: "noopener"}, n), " ", download(n));
function filesList(res, cls) {
  if (!res) return null;
  return el("div", {class: "rf-files", role: "status"}, el("b", {}, "Written"),
    res.files.map(f => el("div", {class: "rf-f"},
      el("a", {href: "api/report/file/" + encodeURIComponent(f.file), target: "_blank", rel: "noopener"}, f.file),
      el("span", {class: "sub"}, " · " + (f.bytes / 1024).toFixed(1) + " KB"), download(f.file),
      el("div", {class: "mono"}, f.path), el("div", {class: "mono"}, "sha256 " + f.sha256))),
    (res.notes || []).map(n => el("div", {class: "msg w"}, n)));
}
function field(id, label, input, msg) {
  if (msg) input.setAttribute("aria-invalid", "true");
  return el("div", {class: "field"}, el("label", {for: id}, label), el("div", {class: "line"}, input), msg ? el("div", {class: "msg e", id: id + "-m", role: "alert"}, msg) : null);
}
// The optional flags of `alder report` and `alder fea`, kept for the browser session. Blank: the default.
const COVER = [["title", "Title"], ["author", "Author"], ["date", "Date"]];
// [name, label, default, largest], as the flags of `alder fea` (smallest is 1).
const MESH = [["segments", "Beam segments", "10", 1000], ["first_node_id", "First node id", "1001", 90000000], ["first_set_id", "First load set id", "1", 90000000]];
const kept = k => sessionStorage.getItem("alder-report-" + k) || "";
const keep = (k, v) => sessionStorage.setItem("alder-report-" + k, v);
const values = list => Object.fromEntries(list.map(([k]) => [k, kept(k)]));
function optional(prefix, k, label, placeholder, attrs) {
  const id = prefix + k;
  return field(id, label + " (optional)", el("input", {id, type: "text", placeholder, value: kept(k), "aria-describedby": id + "-m",
    oninput: e => keep(k, e.target.value), ...attrs}), ui.bad?.[k]);
}
// Check the numbering boxes; focus the first wrong one.
function meshOk() {
  ui.bad = {};
  for (const [k, , def, max] of MESH) {
    const v = kept(k).trim();
    if (v && !(/^\d+$/.test(v) && Number(v) >= 1 && Number(v) <= max)) ui.bad[k] = `Enter a whole number from 1 to ${max}, or leave it blank for ${def}.`;
  }
  const first = MESH.find(([k]) => ui.bad[k]);
  if (!first) return true;
  ui.mesh = true; ui.err.fea = null; draw();
  document.getElementById("rf-n-" + first[0]).focus();
  return false;
}
async function run(kind, url, body) {
  ui.busy = kind; ui.since = Date.now(); ui.err[kind] = null; draw();
  const tick = setInterval(() => { const e = document.getElementById("rf-elapsed"); if (e) e.textContent = elapsed(); }, 1000);
  try { const r = await ALDER.post(url, body); ui[kind] = r; }
  catch (e) { ui.err[kind] = e.message; ui[kind] = null; }
  clearInterval(tick);
  ui.busy = null; draw();
  try { S = await ALDER.get("api/report/status" + limits()); } catch (_) {}
  draw();
}
// The time since the button was pressed. Outside the status text, so a screen reader is not told every second.
function elapsed() {
  const s = Math.round((Date.now() - ui.since) / 1000);
  return "Elapsed: " + (s < 60 ? s + " s" : Math.floor(s / 60) + " min " + (s % 60) + " s");
}
function progress(text) { return el("div", {}, el("div", {class: "rf-bar"}, el("i")), el("div", {class: "sub", role: "status"}, text), el("div", {class: "sub", id: "rf-elapsed"}, elapsed())); }

// The limits chosen on the Load cases screen, for a project with cert_basis "none".
const limits = () => sessionStorage.getItem("alder-cases-limits") || "";
function limitsLine() {
  const l = S.limits;
  return l ? el("div", {class: l.source ? "sub" : "msg w", id: "rf-limits", style: "margin:10px 0"}, el("b", {}, "Limits: "), l.statement, " ",
    el("a", {href: "#/cases"}, l.source ? "Change on Load cases" : "Open Load cases")) : null;
}
// Section 12 holds every analysis the contract supports; these are the ones added on top.
function extras() {
  const list = ALDER.reportList.get();
  return el("div", {}, el("div", {class: "sec-t"}, "Analyses"),
    el("div", {class: "sub"}, "Every load analysis the contract supports is included. ",
      el("a", {href: "#/analyses"}, "Add others"), " (MIL, JSSG and runs with your own inputs) on the Analyses screen."),
    list.length ? el("ul", {class: "rf-incl", style: "columns:1;margin-top:6px"}, list.map((r, i) => el("li", {}, r.label || r.command, " ",
      el("button", {type: "button", class: "link", "aria-label": "Remove from report: " + (r.label || r.command), onclick: () => { ALDER.reportList.set(list.filter((_, k) => k !== i)); draw(); }}, "Remove")))) : null);
}
function reportCard() {
  const ready = S.state === "ready";
  const card = el("section", {class: "card rf-card", "aria-labelledby": "rf-rt"},
    el("h3", {class: "rf-h", id: "rf-rt"}, "Technical report", el("span", {class: "pill " + (ready ? "g" : "b")}, ready ? "Ready" : "Not ready")));
  card.append(el("div", {class: "seg", role: "radiogroup", "aria-label": "Report format"}, S.report_formats.map(f =>
    el("button", {role: "radio", "aria-checked": ui.format === f.id ? "true" : "false", onclick: () => { ui.format = f.id; draw(); }}, f.label))));
  const lim = limitsLine();
  if (lim) card.append(lim);
  card.append(el("div", {class: "sec-t"}, "Sections in this report"),
    el("ul", {class: "rf-incl"}, (S.sections || []).map(s => el("li", {}, s))));
  if (S.uses_estimated_inputs) card.append(el("div", {class: "msg w"}, "Some inputs are estimated or digitised. The report labels every result that depends on them."));
  card.append(extras());
  const blank = {title: S.report_title, author: "[author: to be filled]", date: "[date: to be filled]"};
  card.append(el("div", {class: "sec-t"}, "Cover"), ...COVER.map(([k, label]) => optional("rf-c-", k, label, blank[k] || "")));
  const out = el("input", {id: "rf-out-r", type: "text", value: ui.out ?? S.default_out, "aria-describedby": "rf-out-r-m",
    oninput: e => { ui.out = e.target.value; }});
  card.append(field("rf-out-r", "Output folder", out, ui.err.rep));
  card.append(ui.busy === "rep" ? progress("Generating the " + ui.format.toUpperCase() + " report… With flexible modes this can take a minute or more.") :
    el("div", {class: "rf-row"}, el("button", {class: "primary", onclick: () => run("rep", "api/report/generate", {format: ui.format, out: ui.out ?? S.default_out, ...values(COVER), limits: limits(), analyses: ALDER.reportList.get()})}, "Generate report")));
  if (ui.rep) card.append(filesList(ui.rep));
  const lastR = (S.last || []).filter(n => n.startsWith("alder_report"));
  if (!ui.rep && lastR.length) card.append(el("div", {class: "rf-files"}, el("b", {}, "Last export"), lastR.map(lastLink)));
  return card;
}
function feaCard() {
  const card = el("section", {class: "card rf-card", "aria-labelledby": "rf-ft"}, el("h3", {id: "rf-ft"}, "FEA export"));
  card.append(el("div", {class: "sub"}, "Target"), el("div", {class: "rf-chips", role: "group", "aria-label": "FEA targets"}, S.targets.map(t =>
    el("button", {class: "rf-chip", "aria-pressed": ui.targets.has(t.id) ? "true" : "false", title: t.verified ? "Checked in an open-source solver" : "Statically checked only; not run in this solver",
      onclick: () => { ui.targets.has(t.id) ? ui.targets.delete(t.id) : ui.targets.add(t.id); draw(); }}, t.label + (t.verified ? "" : " *")))));
  if (S.targets.some(t => !t.verified)) card.append(el("div", {class: "sub", style: "margin:-6px 0 10px"}, "* The Abaqus, ANSYS and OptiStruct decks are checked for static equivalence to the loads only; they were not run in those solvers."));
  const part = el("select", {id: "rf-part", class: "rf-sel", onchange: e => { ui.part = e.target.value; draw(); }},
    S.parts.map(p => el("option", {value: p.id, selected: ui.part === p.id, disabled: !p.available}, p.label + (p.available ? "" : " (not available)"))));
  card.append(el("div", {class: "field"}, el("label", {for: "rf-part"}, "Part and reference node"), part));
  const cur = S.parts.find(p => p.id === ui.part);
  if (cur && !cur.available) card.append(el("div", {class: "msg e", role: "alert"}, cur.why));
  const level = el("select", {id: "rf-level", class: "rf-sel", onchange: e => { ui.level = e.target.value; }},
    el("option", {value: "limit", selected: ui.level === "limit"}, "Limit loads"), el("option", {value: "ultimate", selected: ui.level === "ultimate"}, "Ultimate loads (limit × factor)"));
  card.append(el("div", {class: "field"}, el("label", {for: "rf-level"}, "Load level"), level));
  if (cur && cur.sets) card.append(el("div", {class: "sub", style: "margin-bottom:10px"}, "Load set: critical cases (" + cur.sets + ")"));
  // A refusal about the mesh belongs with the segments box.
  const meshErr = /segments|two nodes/i.test(ui.err.fea || "") ? ui.err.fea : null;
  if (meshErr) { ui.mesh = true; ui.bad = {segments: meshErr}; }
  card.append(el("details", {class: "rf-mesh", open: !!ui.mesh, ontoggle: e => { ui.mesh = e.target.open; }},
    el("summary", {}, "Numbering and mesh"),
    MESH.map(([k, label, def]) => optional("rf-n-", k, label, def, {inputmode: "numeric"}))));
  const out = el("input", {id: "rf-out-f", type: "text", value: ui.out ?? S.default_out, "aria-describedby": "rf-out-f-m", oninput: e => { ui.out = e.target.value; }});
  card.append(field("rf-out-f", "Output folder", out, meshErr ? null : ui.err.fea));
  const chk = el("input", {type: "checkbox", id: "rf-chk", checked: ui.check, onchange: e => { ui.check = e.target.checked; }});
  card.append(el("label", {for: "rf-chk", class: "sub"}, chk, " Add a check model (root fixed, for solver verification)"));
  const none = ui.targets.size === 0;
  card.append(ui.busy === "fea" ? progress("Writing " + ui.targets.size + " file" + (ui.targets.size === 1 ? "" : "s") + "…") :
    el("div", {class: "rf-row"}, el("button", {class: "primary", disabled: none || (cur && !cur.available), onclick: () => meshOk() && run("fea", "api/report/fea",
      {targets: [...ui.targets], part: ui.part, level: ui.level, out: ui.out ?? S.default_out, check_model: ui.check, ...values(MESH), limits: limits()})}, "Export"),
      none ? el("span", {class: "msg e"}, "Choose at least one target.") : null));
  if (ui.fea) card.append(filesList(ui.fea), el("div", {class: "sub"}, ui.fea.sets + " load sets on " + ui.fea.nodes + " nodes."));
  else if ((S.last || []).some(n => n.startsWith("alder_fea"))) card.append(el("div", {class: "rf-files"}, el("b", {}, "Last export"), S.last.filter(n => n.startsWith("alder_fea")).map(lastLink)));
  return card;
}
function draw() {
  if (ALDER.route() !== "report") return;
  const m = document.getElementById("main");
  const head = [el("h1", {tabindex: "-1", id: "h"}, "Report & FEA export"),
    el("div", {class: "sub"}, "Technical report with clause citations, and load export to analysis tools.")];
  if (!S) { m.replaceChildren(...head, el("div", {class: "state", role: "status"}, "Loading report status…")); return; }
  if (S.state === "empty") { m.replaceChildren(...head, el("div", {class: "state"}, el("p", {}, "No project is open."), el("p", {class: "sub"}, "Start with 'alder ui <contract.toml>' to generate a report."))); return; }
  if (S.state === "error") { m.replaceChildren(...head, el("div", {class: "banner e", role: "alert"}, S.error)); return; }
  const kids = [...head];
  for (const n of S.notes || []) kids.push(el("div", {class: "banner w"}, n));
  kids.push(el("div", {class: "rf-grid"}, reportCard(), feaCard()));
  m.replaceChildren(...kids);
}
ALDER.register("report", {
  title: "Report & FEA",
  async render(ctx) {
    ctx.side.replaceChildren();
    S = null; draw();
    try { S = await ctx.get("api/report/status" + limits()); }
    catch (e) { S = {state: "error", error: "Could not load the report status: " + e.message + " Reload the page, or restart 'alder ui'."}; }
    draw();
    const h = document.getElementById("h"); if (h) h.focus({preventScroll: true});
  },
});
})();
