"use strict";
// Load cases screen (mockup 04). Data: GET /api/cases (src/api/cases.rs), computed by alder-core.
(() => {
const { el } = ALDER;
const CSS = `
.cases-tbl thead th{position:sticky;top:0;background:var(--card)}
.cases-tbl td.num,.cases-tbl th.num{text-align:right}
.cases-tbl tbody tr.cases-gov td:first-child{box-shadow:inset 3px 0 0 var(--o)}
.cases-tbl tbody tr:focus-visible{outline:2px solid var(--acc);outline-offset:-2px}
.cases-side a{display:block;padding:7px 10px;border-radius:6px;color:var(--dim);text-decoration:none}
.cases-side a[aria-current=true]{background:var(--hover);color:var(--text)}
.cases-side a[aria-disabled=true]{opacity:.55;cursor:not-allowed}
.cases-f input{width:100%;background:var(--bg);color:var(--text);border:1px solid var(--border);border-radius:6px;padding:7px 9px;font:inherit}
.cases-f input[aria-invalid=true]{border-color:var(--bad)}
.cases-cl{color:var(--dim);font-size:12px}
.cases-detail{margin-top:12px;border-top:1px solid var(--border);padding-top:10px;display:grid;grid-template-columns:auto 1fr;gap:4px 14px}
.cases-detail dt{color:var(--dim)}
.cases-staged{margin-top:14px}
.cases-staged code{font-family:"JetBrains Mono","Cascadia Mono",ui-monospace,monospace}
.cases-banner{padding:10px 12px;border-radius:6px;border:1px solid var(--border)}
.cases-banner.e{border-color:var(--bad);color:var(--bad)}.cases-banner.w{border-color:var(--warn);color:var(--warn)}
`;
const SCOPES = [["wing", "Wing"], ["tail", "Tail surfaces"], ["fuselage", "Fuselage"], ["controls", "Controls"], ["ground", "Landing gear"],
  ["engine", "Engine mounts"], ["components", "Components"]];
const CATS = {GaNormal: "FAR 23 normal", GaUtility: "FAR 23 utility", GaAerobatic: "FAR 23 aerobatic",
  Commuter: "FAR 23 commuter", Transport: "FAR 25 transport", Fighter: "Fighter", Uav: "UAV"};
const f = (x, d) => Number(x).toFixed(d);
const kN = x => f(x / 1000, 1);
const SHORT = {"max shear (N)": "Shear +", "min shear (N)": "Shear −", "max bending moment (N m)": "Bending +",
  "min bending moment (N m)": "Bending −", "max torsion, nose-up (N m)": "Torsion +", "min torsion, nose-down (N m)": "Torsion −"};
const unit = q => q.includes("shear") ? "kN" : "kN·m";

function state(kind, title, text, extra) {
  return el("div", {class: "card", role: kind === "error" ? "alert" : "status"}, el("b", {}, title),
    el("div", {class: "sub"}, text), extra);
}

const FIELDS = [["n_pos", "Positive limit load factor n", "3.8", true], ["n_neg", "Negative limit load factor n", "-1.5", true],
  ["n_vd_neg", "Load factor at VD, negative side (optional, default 0)", "0", false],
  ["ude_vc", "Derived gust velocity at VC, ft/s (optional)", "50", false], ["ude_vd", "Derived gust velocity at VD, ft/s (optional)", "25", false]];
function limitsForm(errs, reload) {
  const saved = new URLSearchParams(sessionStorage.getItem("alder-cases-limits") || "");
  const inputs = {};
  const rows = FIELDS.map(([k, label, ph, req]) => {
    const id = "cases-f-" + k, eid = id + "-e";
    const inp = el("input", {id, type: "text", inputmode: "decimal", placeholder: "e.g. " + ph, value: saved.get(k) || "", required: req,
      "aria-invalid": errs[k] ? "true" : "false", "aria-describedby": eid});
    inputs[k] = inp;
    return el("div", {style: "margin-bottom:10px"}, el("label", {for: id, style: "display:block;margin-bottom:3px"}, label),
      inp, el("div", {id: eid, class: "cases-fe", style: "color:var(--bad);font-size:12px;min-height:16px"}, errs[k] || ""));
  });
  const form = el("form", {class: "card cases-f", style: "max-width:460px", novalidate: true,
    onsubmit: e => {
      e.preventDefault();
      const q = new URLSearchParams();
      for (const [k] of FIELDS) if (inputs[k].value.trim()) q.set(k, inputs[k].value.trim());
      sessionStorage.setItem("alder-cases-limits", "?" + q);
      reload();
    }},
    el("h2", {}, "Limit load factors needed"),
    el("div", {class: "sub", style: "margin-bottom:10px"}, "This project has no certification basis (cert_basis = \"none\"), so no regulation supplies the limits. Enter your own; no clause is applied."),
    ...rows, el("button", {type: "submit", class: "primary"}, "Compute loads"));
  const first = FIELDS.find(([k]) => errs[k]);
  if (first) setTimeout(() => inputs[first[0]].focus(), 0);
  return form;
}
ALDER.register("cases", {
  title: "Load cases",
  render(ctx) {
    if (!document.getElementById("cases-css")) document.head.append(el("style", {id: "cases-css"}, CSS));
    const scope = (location.hash.match(/^#\/cases\/([a-z]+)/) || [])[1] || "wing";
    const side = el("div", {class: "cases-side"},
      el("div", {class: "sec-t"}, "Scope"),
      ...SCOPES.map(([id, label]) => el("a", {href: id === "wing" ? "#/cases" : "#/cases/" + id, "aria-current": String(id === scope)}, label)),
      el("div", {class: "sec-t"}, "Category"));
    ctx.side.replaceChildren(side);
    const body = el("div", {}, state("loading", "Loading load cases…", "Computing the loads from the project."));
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "Load cases & critical cases"),
      el("div", {class: "sub"}, scope === "wing" ? "All cases, with the clause each comes from and the wing root quantity it governs." : "Cases for " + SCOPES.find(x => x[0] === scope)[1].toLowerCase() + ", with the clause each comes from."), body);
    const lim = sessionStorage.getItem("alder-cases-limits") || "";
    const query = (lim || "?") + (scope === "wing" ? "" : (lim ? "&" : "") + "scope=" + scope);
    const load = () => ctx.get("/api/cases" + (query === "?" ? "" : query)).then(d => draw(body, side, d, load, scope), e =>
      body.replaceChildren(state("error", "Could not compute the load cases.", e.message,
        el("button", {onclick: () => location.reload()}, "Reload"))));
    load();
  },
});

function issueList(list) {
  if (list.length > 1 && list.every(i => i.severity !== "error")) {
    return [el("details", {class: "cases-banner w"}, el("summary", {}, `${list.length} warnings about the inputs`), ...issueList1(list))];
  }
  return issueList1(list);
}
function issueList1(list) {
  return list.map(i => el("div", {class: "cases-banner " + (i.severity === "error" ? "e" : "w"), role: i.severity === "error" ? "alert" : "status"},
    el("b", {}, (i.severity === "error" ? "Error" : "Warning") + (i.path ? " · " + i.path : "") + ": "), i.message + " ", i.action));
}

function draw(body, side, d, reload, scope) {
  if (d.category) side.append(el("span", {class: "pill a"}, d.cert_basis === "None" ? "User-defined limits" : CATS[d.category] || d.category));
  if (d.state === "empty") {
    return body.replaceChildren(state("empty", "No load cases yet.",
      "Open a project with 'alder ui <contract.toml>', or import one on the Import screen. Cases appear once the V-n diagram has governing points."));
  }
  if (d.state === "needs_limits") return body.replaceChildren(limitsForm(d.field_errors || {}, reload));
  if (d.state === "invalid" && scope !== "wing") {
    return body.replaceChildren(state("error", "These cases cannot be computed from the project yet.",
      "Fix the items below in the contract file, then reload. The Wing scope may still work."), ...issueList(d.issues));
  }
  if (d.state === "invalid") {
    return body.replaceChildren(state("error", "The project has errors, so no loads were computed.",
      "Fix these on the Project screen or in the contract file, then reload."), ...issueList(d.issues));
  }
  if (scope !== "wing") return drawScope(body, d);
  let sel = 0, all = false;
  const tbody = el("tbody"), crit = el("tbody"), detail = el("div");
  const governing = new Set(d.critical.map(c => c.case));
  const shown = () => d.cases.map((k, i) => [k, i]).filter(([k]) => all || governing.has(k.label));
  const pick = i => { sel = i; paint(); };
  const toggle = el("button", {"aria-pressed": "false", onclick: () => {
    all = !all; toggle.setAttribute("aria-pressed", String(all));
    toggle.textContent = all ? "Show governing only" : `Show all ${d.cases.length} cases`;
    if (!all && !governing.has(d.cases[sel].label)) sel = d.cases.findIndex(k => governing.has(k.label));
    paint();
  }}, `Show all ${d.cases.length} cases`);
  function paint() {
    tbody.replaceChildren(...shown().map(([k, i]) => el("tr", {
      tabindex: "0", "aria-selected": String(i === sel), class: (i === sel ? "sel " : "") + (governing.has(k.label) ? "cases-gov" : ""),
      onclick: () => pick(i), onkeydown: e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); pick(i); } },
    }, el("td", {}, k.label), el("td", {class: "num mono"}, f(k.n, 2)), el("td", {class: "num mono"}, f(k.v_eas_ms, 1)),
      el("td", {}, k.condition),
      el("td", {}, k.governs.length ? k.governs.map(q => SHORT[q] || q).join(", ") : el("span", {class: "sub"}, "—")),
      el("td", {}, el("span", {class: "cases-cl"}, k.clause)))));
    const k = d.cases[sel];
    detail.replaceChildren(el("div", {class: "sec-t"}, "Selected case"),
      el("dl", {class: "cases-detail"},
        el("dt", {}, "Case"), el("dd", {}, k.label), el("dt", {}, "Clause"), el("dd", {}, k.clause),
        el("dt", {}, "Mass"), el("dd", {class: "mono"}, f(k.mass_kg, 0) + " kg · " + k.condition),
        el("dt", {}, "Shear"), el("dd", {class: "mono"}, kN(k.root.shear_n) + " kN"),
        el("dt", {}, "Bending"), el("dd", {class: "mono"}, kN(k.root.bending_nm) + " kN·m"),
        el("dt", {}, "Torsion"), el("dd", {class: "mono"}, kN(k.root.torsion_nm) + " kN·m")));
  }
  crit.replaceChildren(...d.critical.map(c => el("tr", {}, el("td", {}, SHORT[c.quantity] || c.quantity), el("td", {}, c.case),
    el("td", {class: "num mono"}, kN(c.value) + " " + unit(c.quantity)))));
  sel = d.cases.findIndex(k => governing.has(k.label)); if (sel < 0) sel = 0;
  paint();
  const cases = el("div", {class: "card grow", style: "flex:1 1 420px;overflow-x:auto"}, el("h3", {}, "Cases",
    el("span", {class: "pill"}, `${d.cases.length} computed · ${governing.size} governing · ${d.staged.length} in other commands`)),
    el("div", {style: "margin-bottom:8px;display:flex;gap:8px"}, toggle,
      d.cert_basis === "None" ? el("button", {onclick: () => { sessionStorage.removeItem("alder-cases-limits"); reload(); }}, "Change limits") : null),
    el("table", {class: "cases-tbl"}, el("caption", {class: "sub", style: "text-align:left;margin-bottom:6px"}, "Wing root limit loads per case. Select a row for details."),
      el("thead", {}, el("tr", {}, el("th", {}, "Case"), el("th", {class: "num"}, "n (g)"), el("th", {class: "num"}, "V (m/s EAS)"),
        el("th", {}, "Mass"), el("th", {}, "Governs"), el("th", {}, "Clause"))), tbody));
  const right = el("div", {class: "card", style: "flex:0 1 360px;min-width:300px"}, el("h3", {}, "Critical-case table · wing root"),
    el("table", {}, el("thead", {}, el("tr", {}, el("th", {}, "Quantity"), el("th", {}, "Case"), el("th", {class: "num"}, "Limit value"))), crit),
    el("div", {class: "sub", style: "margin-top:8px"}, `Limit loads. Ultimate = ${d.ultimate_factor} × limit. ${d.clause_set}.`),
    detail);
  const staged = el("div", {class: "card cases-staged"}, el("h3", {}, "Other cases"),
    el("div", {class: "sub"}, "Not part of the wing root run. Compute them with these commands:"),
    el("ul", {style: "margin:6px 0 0 18px"}, d.staged.map(s => el("li", {}, s.name + " (" + s.governs + "): ", el("code", {}, s.command + " <contract>")))));
  body.replaceChildren(...issueList(d.issues), el("div", {class: "row", style: "flex-wrap:wrap"}, cases, right), staged);
}

function fmt(kind, v) {
  if (v == null || v === "") return "—";
  if (kind === "text") return String(v);
  const x = Number(v);
  if (!isFinite(x)) return String(v);
  return kind === "g" ? f(x, 2) : kind === "ms" || kind === "Nm" ? f(x, 1) : kind === "kN" || kind === "kNm" ? f(x / 1000, 1) : String(v);
}
function drawScope(body, d) {
  const unitOf = k => k === "kN" ? " (kN)" : k === "kNm" ? " (kN·m)" : k === "Nm" ? " (N·m)" : "";
  const cards = d.tables.map(t => el("div", {class: "card"}, el("h3", {}, t.title, el("span", {class: "pill"}, t.rows.length + " rows")),
    t.rows.length ? el("div", {style: "overflow:auto;max-height:62vh"}, el("table", {class: "cases-tbl"},
      el("caption", {class: "sub", style: "text-align:left;margin-bottom:6px"}, t.note + " Limit loads."),
      el("thead", {}, el("tr", {}, t.cols.map(([, label, kind]) => el("th", {class: kind === "text" ? "" : "num"}, label + unitOf(kind))))),
      el("tbody", {}, t.rows.map(r => el("tr", {}, t.cols.map(([key, , kind]) =>
        el("td", {class: kind === "text" ? (key === "clause" ? "cases-cl" : "") : "num mono"}, fmt(kind, r[key])))))))) :
      el("div", {class: "sub"}, "No rows for this table with the current project data.")));
  const notes = d.not_modelled && d.not_modelled.length ? el("div", {class: "card"}, el("h3", {}, "Not modelled"),
    el("ul", {style: "margin-left:18px"}, d.not_modelled.map(n => el("li", {}, n)))) : null;
  const assume = d.assumptions && d.assumptions.length ? el("details", {class: "card"}, el("summary", {}, `Assumptions (${d.assumptions.length})`),
    el("ul", {style: "margin:6px 0 0 18px"}, d.assumptions.map(a => el("li", {}, a)))) : null;
  if (d.state === "empty") body.replaceChildren(...issueList(d.issues || []), ...cards, state("empty", "Nothing to show for this scope yet.",
    "The project has no data for it. Add the missing sections to the contract, then reload."));
  else body.replaceChildren(...issueList(d.issues || []), ...cards, notes, assume);
}
})();
