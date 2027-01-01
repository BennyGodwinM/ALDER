"use strict";
// Analyses screen: every `alder` load command, one per route #/analyses/<command>, run by the same
// code as the command line, and added to the technical report on request. Forms come from
// GET /api/analyses (src/analyses/), results from POST /api/analyses/run.
(() => {
const { el } = ALDER;
const CSS = `
.an-side a{display:flex;justify-content:space-between;gap:8px;padding:5px 10px;border-radius:6px;color:var(--dim);text-decoration:none;font-size:13px}
.an-side a:hover,.an-side a[aria-current=page]{background:var(--hover);color:var(--text)}
.an-side a i{font-style:normal;color:var(--acc);font-size:11px}
.an-form{display:grid;grid-template-columns:repeat(auto-fill,minmax(210px,1fr));gap:12px 16px;align-items:end}
.an-form .wide{grid-column:1/-1}
.an-f label,.an-f .an-l{display:block;font-size:12.5px;color:var(--dim);margin-bottom:4px}
.an-f input[type=text],.an-f select,.an-f textarea{width:100%;background:var(--bg);color:var(--text);border:1px solid var(--border);border-radius:6px;padding:8px 10px;font:inherit}
.an-f textarea{font:12px/1.45 "JetBrains Mono","Cascadia Mono",ui-monospace,monospace;resize:vertical}
.an-f [aria-invalid=true]{border-color:var(--bad)}
.an-f .an-check{display:flex;gap:8px;align-items:center;color:var(--text);padding:8px 0;margin:0}
.an-e{color:var(--bad);font-size:12px;margin-top:3px}
.an-file{display:flex;gap:10px;flex-wrap:wrap;align-items:center;margin-bottom:6px}
.an-file input{color:var(--dim);font:inherit;max-width:100%}
.an-row{display:flex;gap:10px;align-items:center;flex-wrap:wrap;margin-top:12px}
.an-row:first-child{margin-top:0}
.an-out{display:flex;flex-direction:column;gap:14px}
.an-tw{overflow-x:auto}
.an-tw tbody tr{cursor:default}
.an-out ul{margin:6px 0 0 18px}
.an-bar{height:6px;border-radius:3px;background:var(--border);overflow:hidden;margin:10px 0 4px}
.an-bar i{display:block;height:100%;width:40%;background:var(--acc);animation:an-slide 1.1s linear infinite}
@media (prefers-reduced-motion:reduce){.an-bar i{animation:none;width:100%}}
@keyframes an-slide{from{margin-left:-40%}to{margin-left:100%}}
@media (max-width:1200px){
 #side:has(.an-side){order:-1;border-top:0;border-bottom:1px solid var(--border);padding:8px 14px;max-height:30vh;overflow:auto;flex:none}
 .an-side .an-g{display:flex;flex-wrap:wrap;gap:2px;align-items:center}
 .an-side .sec-t{margin:0 8px 0 0;min-width:130px}
}
`;
const ROWS = 100;

// ---- analyses the user added to the report, per project (the Report screen reads them) ----
const memory = {};
const listKey = () => "alder-report-analyses:" + ((ALDER.state && ALDER.state.project) || "");
function reportList() {
  try { const v = JSON.parse(localStorage.getItem(listKey())); if (Array.isArray(v)) return v; } catch (_) {}
  return memory[listKey()] || [];
}
function setReportList(list) {
  memory[listKey()] = list;
  // A very large input file does not fit in browser storage: keep the list for this session only.
  try { localStorage.setItem(listKey(), JSON.stringify(list)); } catch (_) { try { localStorage.removeItem(listKey()); } catch (__) {} }
}
ALDER.reportList = {get: reportList, set: setReportList};

let tools = null;
const saved = {};

function download(name, text) {
  const url = URL.createObjectURL(new Blob([text], {type: "text/csv"}));
  const a = el("a", {href: url, download: name});
  document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
function csv(t) {
  const cell = v => { let s = String(v); if (/^[=@]/.test(s)) s = "'" + s; return /[",\n]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s; };
  return [t.head, ...t.rows].map(r => r.map(cell).join(",")).join("\n") + "\n";
}
function box(kind, title, text, extra) {
  return el("div", {class: "card", role: kind === "error" ? "alert" : "status"}, el("b", {}, title), el("div", {class: "sub"}, text), extra);
}
const noProject = () => box("empty", "No project is open.", "This analysis reads the open project. Open one from the Welcome screen, then come back here.",
  el("a", {href: "#/welcome"}, "Go to Welcome"));

function tableCard(command, t, n) {
  let all = false;
  const card = el("section", {class: "card", "aria-label": t.caption});
  function paint() {
    const rows = all ? t.rows : t.rows.slice(0, ROWS);
    card.replaceChildren(
      el("h3", {}, el("span", {}, t.caption),
        el("button", {type: "button", "aria-label": "Download CSV: " + t.caption, onclick: () => download(`${command}-${n + 1}.csv`, csv(t))}, "Download CSV")),
      el("div", {class: "an-tw", tabindex: "0", role: "region", "aria-label": t.caption + " table"}, el("table", {},
        el("thead", {}, el("tr", {}, t.head.map(h => el("th", {scope: "col"}, h)))),
        el("tbody", {}, rows.map(r => el("tr", {}, r.map(c => el("td", {class: /^[-+]?[\d.]+(e[-+]?\d+)?$/i.test(c) ? "mono" : ""}, c))))))),
      ...(t.rows.length > ROWS ? [el("button", {type: "button", class: "link", "aria-expanded": String(all), onclick: () => { all = !all; paint(); }},
        all ? "Show the first rows only" : `Show all ${t.rows.length} rows`)] : []));
  }
  paint();
  return card;
}

function result(a) {
  const warnings = a.notes.filter(n => n.startsWith("Warning:")), notes = a.notes.filter(n => !n.startsWith("Warning:"));
  const fold = (title, list, open) => list.length ? el("details", {class: "card", open}, el("summary", {}, `${title} (${list.length})`), el("ul", {}, list.map(x => el("li", {}, x)))) : null;
  const warned = open => warnings.length > 2 ? [fold("Warnings", warnings, open)] : warnings.map(n => el("div", {class: "banner w", role: "note"}, n));
  // The warnings are often the reason: they are shown open under a result that did not compute.
  if (a.not_computed) return [el("div", {class: "banner e", role: "alert"}, el("b", {}, a.title + ": not computed. "), a.not_computed), ...warned(true)];
  return [
    el("div", {role: "status"}, el("h2", {}, a.title, " ", a.estimated ? el("span", {class: "pill w"}, "ESTIMATE") : null),
      el("div", {class: "sub"}, a.basis), a.verification ? el("div", {class: "sub"}, a.verification) : null,
      a.inputs.map(([k, v]) => el("div", {class: "sub mono"}, k + ": " + v))),
    ...notes.map(n => el("div", {class: "banner", role: "note"}, n)),
    ...warned(false),
    ...a.tables.map((t, i) => tableCard(a.id, t, i)),
    fold("Assumptions", a.assumptions, a.assumptions.length <= 3),
    fold("Limits of the method", a.limitations, a.limitations.length <= 3),
  ];
}

function control(ctx, tool, f, v) {
  const id = "an-" + f.key, eid = id + "-e";
  const error = el("div", {id: eid, class: "an-e"});
  const label = f.label + (f.required ? " *" : "");
  let input, node;
  if (f.type === "switch") {
    input = el("input", {id, type: "checkbox", "aria-describedby": eid, onchange: () => { v.values[f.key] = input.checked; }});
    input.checked = !!v.values[f.key];
    node = el("div", {class: "an-f"}, el("label", {class: "an-check", for: id}, input, f.label), error);
  } else if (f.type === "choice") {
    input = el("select", {id, "aria-describedby": eid, onchange: () => { v.values[f.key] = input.value; }},
      el("option", {value: ""}, f.required ? "Choose…" : "Not given"), f.options.map(([x, l]) => el("option", {value: x}, l)));
    input.value = v.values[f.key] || "";
    node = el("div", {class: "an-f"}, el("label", {for: id}, label), input, error);
  } else if (f.type === "file") {
    input = el("textarea", {id, rows: "6", spellcheck: "false", placeholder: "Choose a file, or paste its text here", "aria-describedby": eid,
      oninput: () => { v.files[f.key] = {name: "", text: input.value}; }});
    const show = () => {
      const x = v.files[f.key], text = x ? x.text : "", big = text.length > 200000;
      input.value = big ? "" : text;
      if (big) input.placeholder = `“${x.name}” is loaded (too long to show). Type here to replace it.`;
    };
    show();
    const put = x => { v.files[f.key] = x; show(); input.removeAttribute("aria-invalid"); error.textContent = ""; };
    const chooser = el("input", {type: "file", accept: f.accept, "aria-label": "Choose a file for: " + f.label, onchange: async () => {
      const x = chooser.files[0];
      if (!x) return;
      if (x.size > 16 * 1024 * 1024) { error.textContent = "That file is larger than 16 MB. Use the command line for it."; return; }
      try { put({name: x.name, text: await x.text()}); } catch (_) { error.textContent = "Could not read the file. Choose it again, or paste its text."; }
    }});
    const example = f.example ? [el("button", {type: "button", id: id + "-example", onclick: async () => {
      try { put(await ctx.get(`api/analyses/example/${tool.command}/${f.key}`)); }
      catch (e) { error.textContent = "Could not load the example: " + e.message; }
    }}, "Load example"), el("span", {class: "sub"}, "Examples are SYNTHETIC: made-up numbers.")] : [];
    node = el("div", {class: "an-f wide"}, el("label", {for: id}, label), el("div", {class: "an-file"}, chooser, ...example), input, error);
  } else if (f.type === "list") {
    input = el("textarea", {id, rows: "3", spellcheck: "false", placeholder: f.hint ? "e.g. " + f.hint : "", "aria-describedby": eid,
      oninput: () => { v.values[f.key] = input.value; }});
    input.value = v.values[f.key] || "";
    node = el("div", {class: "an-f"}, el("label", {for: id}, label), input, error);
  } else {
    input = el("input", {id, type: "text", inputmode: f.type === "num" ? "decimal" : "text", autocomplete: "off", placeholder: f.hint, "aria-describedby": eid,
      oninput: () => { v.values[f.key] = input.value; }});
    input.value = v.values[f.key] || "";
    node = el("div", {class: "an-f"}, el("label", {for: id}, label), input, error);
  }
  return {f, node, input, error};
}

// The request body: only what was filled in.
function request(tool, v) {
  const values = {}, files = {};
  for (const f of tool.fields) {
    if (f.type === "file") { if (v.files[f.key] && v.files[f.key].text.trim()) files[f.key] = v.files[f.key]; }
    else if (f.type === "switch") { if (v.values[f.key]) values[f.key] = true; }
    else if (v.values[f.key] && v.values[f.key].trim()) values[f.key] = v.values[f.key].trim();
  }
  return {command: tool.command, values, files};
}
const describe = (tool, r) => tool.name + Object.entries(r.values).map(([k, x]) => x === true ? ` --${k}` : ` --${k} ${String(x).replace(/\n/g, ",")}`).join("")
  + Object.values(r.files).map(x => " " + (x.name || "pasted file")).join("");

// Computes `r` and, if every part of it computed, adds it to the report. Returns the server's
// answer and whether it was added.
async function addToReport(ctx, tool, r) {
  const d = await ctx.post("api/analyses/run", r);
  const added = d.state !== "empty" && d.state !== "bad_input" && !d.analyses.some(a => a.not_computed);
  if (added) keep(tool, r);
  return {d, added};
}
function keep(tool, r) {
  const entry = {...r, label: describe(tool, r)};
  setReportList([...reportList().filter(x => x.label !== entry.label), entry]);
}

async function load(ctx) {
  if (!tools) tools = (await ctx.get("api/analyses")).tools;
  return tools;
}
const style = () => { if (!document.getElementById("an-css")) document.head.append(el("style", {id: "an-css"}, CSS)); };

function screen(ctx, tool, side) {
  const v = saved[tool.command] || (saved[tool.command] = {values: {}, files: {}});
  const controls = tool.fields.map(f => control(ctx, tool, f, v));
  const out = el("div", {class: "an-out", "aria-live": "polite"});
  const busy = el("div", {});
  const added = el("div", {class: "sub", role: "status"});
  let running = null;
  const go = el("button", {type: "submit", class: "primary", id: "an-run"}, "Compute");

  const inReport = () => reportList().filter(r => r.command === tool.command);
  function paintReport() {
    const n = inReport().length;
    add.textContent = n ? "Add to report again" : "Add to report";
    added.replaceChildren(...(n ? [`In the report ${n === 1 ? "once" : n + " times"}. `,
      el("button", {type: "button", class: "link", onclick: () => { setReportList(reportList().filter(r => r.command !== tool.command)); paintReport(); side(); }}, "Remove from report")] : []));
  }
  const add = el("button", {type: "button", id: "an-add", onclick: async () => {
    const r = request(tool, v);
    const d = await compute();
    if (!d) return;
    if (d.analyses.some(a => a.not_computed)) { added.textContent = "Not added: the analysis did not compute."; return; }
    keep(tool, r);
    paintReport(); side();
  }});

  async function compute() {
    for (const c of controls) { c.input.removeAttribute("aria-invalid"); c.error.textContent = ""; }
    const id = Math.random().toString(36).slice(2);
    running = id;
    go.disabled = add.disabled = true;
    busy.replaceChildren(el("div", {class: "card", role: "status"}, el("div", {class: "an-bar"}, el("i")), el("div", {class: "sub"}, "Computing… a flexible gust or turbulence run can take a minute."),
      ALDER.state && ALDER.state.web ? null : el("button", {type: "button", id: "an-stop", onclick: () => ctx.post("api/stop", {run: id}).catch(() => {})}, "Stop")));
    out.replaceChildren();
    let d;
    try { d = await ctx.post("api/analyses/run?run=" + id, request(tool, v)); }
    catch (e) { out.replaceChildren(box("error", e.message === "Stopped." ? "Stopped." : "This did not compute.", e.message === "Stopped." ? "Press Compute to run it again." : e.message)); return null; }
    finally { if (running === id) { busy.replaceChildren(); go.disabled = add.disabled = false; } }
    if (!out.isConnected) return null;
    if (d.state === "empty") { out.replaceChildren(noProject()); return null; }
    if (d.state === "bad_input") {
      const c = controls.find(x => x.f.key === d.field);
      out.replaceChildren(el("div", {class: "banner e", role: "alert"}, "Nothing was computed. " + d.error));
      if (c) { c.input.setAttribute("aria-invalid", "true"); c.error.textContent = d.error; c.input.focus(); }
      return null;
    }
    out.replaceChildren(...d.analyses.flatMap(result).filter(Boolean));
    return d;
  }

  const form = el("form", {class: "card", novalidate: true, onsubmit: e => { e.preventDefault(); compute(); }},
    controls.length ? el("div", {class: "an-form"}, controls.map(c => c.node)) : null,
    el("div", {class: "an-row"}, go, add, el("span", {class: "sub"}, tool.project ? "Uses the open project." : "Uses only the inputs here; the open project is not read.")),
    added);
  paintReport();
  ctx.main.replaceChildren(el("div", {}, el("h1", {tabindex: "-1", id: "h"}, tool.name),
    el("div", {class: "sub"}, tool.basis + ". The same numbers as ", el("span", {class: "mono"}, "alder " + tool.command), ".")), form, busy, out);
  if (tool.project && !(ALDER.state && ALDER.state.project)) { out.replaceChildren(noProject()); return; }
  // Nothing to fill in: show the result straight away.
  if (!tool.fields.length) compute();
  else out.replaceChildren(box("empty", "No results yet.", "Fill in the inputs (* is required) and press Compute."));
}

// The MIL screen uses the same list, forms and report list.
ALDER.analyses = {load, style, screen, addToReport};

ALDER.register("analyses", {
  title: "Analyses",
  async render(ctx) {
    style();
    ctx.main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "Analyses"), el("div", {class: "state", role: "status"}, "Loading the list…"));
    try { await load(ctx); }
    catch (e) { return ctx.main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "Analyses"), box("error", "Could not load the analyses.", e.message)); }
    if (ALDER.route() !== "analyses") return;
    const asked = (location.hash.match(/^#\/analyses\/([^?]+)/) || [])[1];
    // No name: the first one. A name that is not in the list is said to be unknown.
    const tool = asked ? tools.find(t => t.command === asked) : tools[0];
    document.title = "ALDER · " + (tool ? tool.name : "Analyses");
    const side = () => {
      const added = new Set(reportList().map(r => r.command));
      const groups = [...new Set(tools.map(t => t.group))];
      const top = ctx.side.scrollTop;
      ctx.side.replaceChildren(el("nav", {class: "an-side", "aria-label": "Analyses"}, groups.map(g =>
        el("div", {class: "an-g"}, el("div", {class: "sec-t"}, g), tools.filter(t => t.group === g).map(t =>
          el("a", {href: "#/analyses/" + t.command, "aria-current": t === tool ? "page" : false}, t.name,
            added.has(t.command) ? el("i", {title: "In the report"}, "report") : null))))));
      ctx.side.scrollTop = top;
    };
    side();
    const current = ctx.side.querySelector("[aria-current=page]");
    if (current) current.scrollIntoView({block: "nearest"});
    if (tool) screen(ctx, tool, side);
    else ctx.main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "Analyses"),
      box("error", `There is no analysis “${asked}”.`, "Choose one from the list."));
    const h = document.getElementById("h"); if (h) h.focus({preventScroll: true});
  },
});
})();
