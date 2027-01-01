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
.cases-f input[type=text],.cases-f select{width:100%;background:var(--bg);color:var(--text);border:1px solid var(--border);border-radius:6px;padding:7px 9px;font:inherit}
.cases-f [aria-invalid=true]{border-color:var(--bad)}
.cases-f fieldset{border:0;padding:0;margin:0 0 12px}.cases-f legend{margin-bottom:4px}
.cases-f fieldset label{display:flex;gap:7px;align-items:center;padding:2px 0}
.cases-lim{display:flex;gap:12px;align-items:flex-start;justify-content:space-between;flex-wrap:wrap}.cases-lim span{flex:1 1 320px}
.cases-cl{color:var(--dim);font-size:12px}
.cases-detail{margin-top:12px;border-top:1px solid var(--border);padding-top:10px;display:grid;grid-template-columns:auto 1fr;gap:4px 14px}
.cases-detail dt{color:var(--dim)}
.cases-staged{margin-top:14px}
.cases-staged code{font-family:"JetBrains Mono","Cascadia Mono",ui-monospace,monospace}
.cases-banner{padding:10px 12px;border-radius:6px;border:1px solid var(--border)}
.cases-banner.e{border-color:var(--bad);color:var(--bad)}.cases-banner.w{border-color:var(--warn);color:var(--warn)}
.cases-man{display:flex;flex-wrap:wrap;gap:12px 18px;align-items:flex-start}
.cases-man label,.cases-man .sec-t{display:block;margin:0 0 4px;font-size:12px}
.cases-man input{width:160px}.cases-man select{min-width:160px}
.cases-man input,.cases-man select{background:var(--bg);color:var(--text);border:1px solid var(--border);border-radius:6px;padding:7px 9px;font:inherit}
.cases-man [aria-invalid=true]{border-color:var(--bad)}
.cases-man .msg{max-width:160px}
.cases-man button[type=submit]{margin-left:auto;align-self:center}
`;
const SCOPES = [["wing", "Wing"], ["tail", "Tail surfaces"], ["fuselage", "Fuselage"], ["controls", "Controls"], ["ground", "Landing gear"],
  ["engine", "Engine mounts"], ["components", "Components"]];
const MANOEUVRES = [["flaps", "Flaps"], ["roll", "Rolling"], ["yaw", "Yaw (sideslip)"], ["pitch", "Pitch"], ["oei", "Engine out"], ["spin", "Spin"]];
// Inputs of each manoeuvre scope (query names of GET /api/cases); kept for the browser session.
const MAN_INPUTS = {flaps: [], roll: ["rules", "class", "basic_kg", "eta0", "eta1", "delta"], yaw: ["class"], pitch: ["class", "basic_kg", "cm_alpha_dot"],
  oei: ["class", "basic_kg"], spin: ["class", "basic_kg", "engines"]};
// The input of the scopes that take one.
const SCOPE_INPUT = {engine: "cylinders", ground: "n_inertia"};
const CLASSES = [["VF", "VF / VA (fighter, attack)"], ["VT", "VT (trainer)"], ["VO", "VO (observation)"], ["VU", "VU (utility)"],
  ["VS", "VS (antisubmarine)"], ["VP", "VP / VW / VR (patrol)"]];
const CATS = {GaNormal: "FAR 23 normal", GaUtility: "FAR 23 utility", GaAerobatic: "FAR 23 aerobatic",
  Commuter: "FAR 23 commuter", Transport: "FAR 25 transport", Fighter: "Fighter", Uav: "UAV"};
// The category under the project's basis: a CS project is not "FAR".
function category(d) {
  const name = CATS[d.category] || d.category;
  return String(d.cert_basis).startsWith("Cs") ? name.replace("FAR ", "CS-") : name;
}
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
// The choice sent to the screens that need limits, and the last one made (to refill the form).
const LIMITS = "alder-cases-limits", LAST = "alder-cases-limits-last";
function limitsForm(errs, reload) {
  const saved = new URLSearchParams(sessionStorage.getItem(LIMITS) || sessionStorage.getItem(LAST) || "");
  const inputs = {};
  const box = (k, label, node, hint) => {
    const id = "cases-f-" + k, eid = id + "-e";
    node.id = id;
    node.setAttribute("aria-invalid", errs[k] ? "true" : "false");
    node.setAttribute("aria-describedby", hint ? eid + " " + id + "-h" : eid);
    inputs[k] = node;
    return el("div", {style: "margin-bottom:10px"}, el("label", {for: id, style: "display:block;margin-bottom:3px"}, label), node,
      hint ? el("div", {id: id + "-h", class: "sub", style: "font-size:12px;margin-top:6px"}, hint) : null,
      el("div", {id: eid, class: "cases-fe", style: "color:var(--bad);font-size:12px;min-height:16px"}, errs[k] || ""));
  };
  const own = el("div", {}, FIELDS.map(([k, label, ph, req]) =>
    box(k, label, el("input", {type: "text", inputmode: "decimal", placeholder: "e.g. " + ph, value: saved.get(k) || "", required: req}))));
  const mil = el("div", {},
    box("mil_class", "Airplane class", el("select", {required: true}, [["", "Choose a class"], ...CLASSES].map(([v, t]) =>
      el("option", {value: v, selected: v === (saved.get("mil_class") || "")}, t)))),
    box("mil_basic_kg", "Basic flight design gross mass, kg (optional)",
      el("input", {type: "text", inputmode: "decimal", placeholder: "Blank: MTOW", value: saved.get("mil_basic_kg") || ""}),
      "Above this mass the constant n·W rule applies."),
    el("div", {class: "sub", style: "margin-bottom:10px"}, "Limit load factors from Table I (clause 3.1.1) and gust velocities from clause 3.5.1 of the Navy (AS) version. Table I speeds VH and VL are taken as VC and VD."));
  let source = saved.has("mil_class") || errs.mil_class || errs.mil_basic_kg ? "mil" : "own";
  const show = () => { own.hidden = source !== "own"; mil.hidden = source !== "mil"; };
  const radio = (v, label) => el("label", {}, el("input", {type: "radio", name: "cases-src", id: "cases-src-" + v, value: v, checked: v === source,
    onchange: () => { source = v; show(); }}), label);
  show();
  const form = el("form", {class: "card cases-f", style: "max-width:460px", novalidate: true,
    onsubmit: e => {
      e.preventDefault();
      const q = new URLSearchParams();
      if (source === "mil") {
        q.set("mil_class", inputs.mil_class.value);
        if (inputs.mil_basic_kg.value.trim()) q.set("mil_basic_kg", inputs.mil_basic_kg.value.trim());
      } else {
        // The two required factors are always sent, so a blank one is reported next to its field.
        for (const [k, , , req] of FIELDS) if (req || inputs[k].value.trim()) q.set(k, inputs[k].value.trim());
      }
      sessionStorage.setItem(LIMITS, "?" + q);
      sessionStorage.setItem(LAST, "?" + q);
      reload();
    }},
    el("h2", {}, "Limit load factors needed"),
    el("div", {class: "sub", style: "margin-bottom:10px"}, "This project has no certification basis (cert_basis = \"none\"), so no regulation supplies the limits. Say where they come from."),
    el("fieldset", {}, el("legend", {}, "Where the limits come from"),
      radio("own", "My own values"), radio("mil", "MIL-A-8861B(AS) Table I")),
    own, mil, el("button", {type: "submit", class: "primary"}, "Compute loads"));
  const first = ["mil_class", "mil_basic_kg", ...FIELDS.map(x => x[0])].find(k => errs[k]);
  if (first) setTimeout(() => inputs[first].focus(), 0);
  return form;
}
// Which limits the numbers on the screen were computed with, and the way back to the form.
function limitsBanner(d, reload) {
  return d.limits ? el("div", {class: "cases-banner cases-lim"}, el("span", {}, el("b", {}, "Limits: "), d.limits),
    el("button", {onclick: () => { sessionStorage.removeItem(LIMITS); reload(); }}, "Change limits")) : null;
}
ALDER.register("cases", {
  title: "Load cases",
  render(ctx) {
    if (!document.getElementById("cases-css")) document.head.append(el("style", {id: "cases-css"}, CSS));
    const scope = (location.hash.match(/^#\/cases\/([a-z]+)/) || [])[1] || "wing";
    const link = ([id, label]) => el("a", {href: id === "wing" ? "#/cases" : "#/cases/" + id, "aria-current": String(id === scope)}, label);
    const side = el("div", {class: "cases-side"},
      el("div", {class: "sec-t"}, "Scope"), ...SCOPES.map(link),
      el("div", {class: "sec-t"}, "Manoeuvres"), ...MANOEUVRES.map(link),
      el("div", {class: "sec-t"}, "Category"));
    ctx.side.replaceChildren(side);
    const body = el("div", {style: "display:flex;flex-direction:column;gap:14px"}, state("loading", "Loading load cases…", "Computing the loads from the project."));
    const man = MANOEUVRES.find(x => x[0] === scope);
    ctx.main.replaceChildren(
      el("h1", {tabindex: "-1", id: "h"}, "Load cases & critical cases"),
      el("div", {class: "sub"}, scope === "wing" ? "All cases, with the clause each comes from and the wing root quantity it governs."
        : man ? (scope === "oei" ? "Engine-out" : man[1]) + " cases, with the clause each comes from."
        : "Cases for " + SCOPES.find(x => x[0] === scope)[1].toLowerCase() + ", with the clause each comes from."), body);
    if (man) return manoeuvre(ctx, side, body, scope);
    const load = focus => {
      // Read again each time: the limits form changes it.
      const lim = sessionStorage.getItem(LIMITS) || "";
      let query = (lim || "?") + (scope === "wing" ? "" : (lim ? "&" : "") + "scope=" + scope);
      const input = SCOPE_INPUT[scope];
      if (input && stored(input)) query += "&" + input + "=" + encodeURIComponent(stored(input));
      return ctx.get("api/cases" + (query === "?" ? "" : query)).then(d => {
        if (!body.isConnected) return;
        draw(body, side, d, load, scope);
        const e = focus && (body.querySelector("[aria-invalid=true]") || document.getElementById(focus));
        if (e) e.focus();
      }, e =>
        body.replaceChildren(state("error", "Could not compute the load cases.", e.message,
          el("button", {onclick: () => location.reload()}, "Reload"))));
    };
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

function categoryPill(side, d) {
  side.querySelector(".pill")?.remove();
  if (!d.category) return;
  const none = d.limits_source === "mil" ? "MIL-A-8861B(AS) limits" : d.limits_source === "own" ? "User-defined limits" : "No certification basis";
  side.append(el("span", {class: "pill a"}, d.cert_basis === "None" ? none : category(d)));
}
function draw(body, side, d, reload, scope) {
  categoryPill(side, d);
  if (d.state === "empty") {
    return body.replaceChildren(state("empty", "No load cases yet.",
      "Open a project with 'alder ui <contract.toml>', or import one on the Import screen. Cases appear once the V-n diagram has governing points."));
  }
  if (d.state === "needs_limits") return body.replaceChildren(limitsForm(d.field_errors || {}, reload));
  if (d.state === "needs_input") return body.replaceChildren(...[limitsBanner(d, reload), scopeForm(d, reload)].filter(Boolean));
  if (d.state === "invalid" && scope !== "wing") {
    const form = scopeForm(d, reload);
    return body.replaceChildren(...[form, state("error", "These cases cannot be computed from the project yet.",
      "Fix the items below in the contract file, then reload. The Wing scope may still work."), ...issueList(d.issues)].filter(Boolean));
  }
  if (d.state === "invalid") {
    return body.replaceChildren(state("error", "The project has errors, so no loads were computed.",
      "Fix these on the Project screen or in the contract file, then reload."), ...issueList(d.issues));
  }
  if (scope !== "wing") return drawScope(body, d, limitsBanner(d, reload), scopeForm(d, reload));
  let sel = 0, all = false;
  const tbody = el("tbody"), crit = el("tbody"), detail = el("div");
  const governing = new Set(d.critical.map(c => c.case));
  // a left-wing row is the other side of a case, not another case
  const count = d.cases.filter(k => !k.label.endsWith(" (left wing)")).length;
  const shown = () => d.cases.map((k, i) => [k, i]).filter(([k]) => all || governing.has(k.label));
  const pick = i => { sel = i; paint(); };
  const toggle = el("button", {"aria-pressed": "false", onclick: () => {
    all = !all; toggle.setAttribute("aria-pressed", String(all));
    toggle.textContent = all ? "Show governing only" : `Show all ${count} cases`;
    if (!all && !governing.has(d.cases[sel].label)) sel = d.cases.findIndex(k => governing.has(k.label));
    paint();
  }}, `Show all ${count} cases`);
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
    el("span", {class: "pill"}, `${count} computed · ${governing.size} governing · ${d.staged.length} in other commands`)),
    el("div", {style: "margin-bottom:8px;display:flex;gap:8px"}, toggle),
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
  body.replaceChildren(...[limitsBanner(d, reload), ...issueList(d.issues), el("div", {class: "row", style: "flex-wrap:wrap"}, cases, right), staged].filter(Boolean));
}

const BASIS = {Far23: "FAR 23", Far25: "FAR 25", Cs23: "CS-23", Cs25: "CS-25"};
// A drop-test factor, a cylinder count and a basic mass belong to one airplane (shell.js drops
// them when another project is opened).
const storeKey = k => "alder-man-" + k + (["basic_kg", "cylinders", "n_inertia"].includes(k) ? ":" + ((ALDER.state && ALDER.state.project) || "") : "");
const stored = k => sessionStorage.getItem(storeKey(k)) || "";

function manoeuvre(ctx, side, body, scope) {
  const q = new URLSearchParams({scope});
  for (const k of MAN_INPUTS[scope]) if (stored(k)) q.set(k, stored(k));
  // The aileron boxes belong to the certification basis, the class to the MIL rules.
  if (scope === "roll") for (const k of q.get("rules") === "mil" ? ["eta0", "eta1", "delta"] : ["class", "basic_kg"]) q.delete(k);
  return ctx.get("api/cases?" + q).then(d => {
    if (!body.isConnected) return;
    if (!side.querySelector(".pill")) categoryPill(side, d);
    if (d.state === "empty") return body.replaceChildren(state("empty", "No load cases yet.",
      "Open a project with 'alder ui <contract.toml>', or import one on the Import screen."));
    const again = focus => manoeuvre(ctx, side, body, scope).then(() => { const e = focus && !body.querySelector("[aria-invalid=true]") && document.getElementById(focus); if (e) e.focus(); });
    const form = MAN_INPUTS[scope].length ? manForm(scope, d, again) : null;
    body.replaceChildren(...[form, ...manResults(d)].filter(Boolean));
    const bad = form && form.querySelector("[aria-invalid=true]");
    if (bad) bad.focus();
  }, e => body.replaceChildren(state("error", "Could not compute the load cases.", e.message,
    el("button", {onclick: () => location.reload()}, "Reload"))));
}

function manForm(scope, d, again) {
  const errs = d.field_errors || {}, rules = stored("rules") === "mil" ? "mil" : "cert", inputs = {};
  const box = (k, label, node) => {
    const id = "cases-m-" + k, eid = id + "-e";
    node.id = id;
    node.setAttribute("aria-describedby", eid);
    node.setAttribute("aria-invalid", String(!!errs[k]));
    inputs[k] = node;
    return el("div", {}, el("label", {for: id}, label), node, el("div", {id: eid, class: "msg e"}, errs[k] || ""));
  };
  const text = (k, label, placeholder) => box(k, label, el("input", {type: "text", inputmode: "decimal", placeholder, value: stored(k)}));
  const select = (k, label, options) => box(k, label, el("select", {}, options.map(([v, t]) => el("option", {value: v, selected: v === stored(k)}, t))));
  const save = () => { for (const [k, n] of Object.entries(inputs)) sessionStorage.setItem(storeKey(k), n.value.trim()); };
  const fields = [];
  if (scope === "roll") {
    const choose = v => { save(); sessionStorage.setItem("alder-man-rules", v); again("cases-rules-" + v); };
    const opt = (v, label) => el("button", {type: "button", role: "radio", id: "cases-rules-" + v, "aria-checked": String(v === rules),
      tabindex: v === rules ? "0" : "-1", onclick: () => choose(v),
      onkeydown: e => { if (/^Arrow/.test(e.key)) { e.preventDefault(); choose(v === "mil" ? "cert" : "mil"); } }}, label);
    fields.push(el("div", {}, el("div", {class: "sec-t", id: "cases-rules-l"}, "Rules"),
      el("div", {class: "seg", role: "radiogroup", "aria-labelledby": "cases-rules-l"},
        opt("cert", "Certification basis" + (BASIS[d.cert_basis] ? ` (${BASIS[d.cert_basis]})` : "")), opt("mil", "MIL-A-8861B(AS)"))));
  }
  const mil = scope !== "roll" || rules === "mil";
  if (mil) fields.push(select("class", "Aircraft class", [["", "Choose a class"], ...CLASSES]));
  else fields.push(text("eta0", "Aileron inner, η", "optional"), text("eta1", "Aileron outer, η", "optional"), text("delta", "Deflection, deg", "optional"));
  // The MIL n·W rule. Blank: rolling takes MTOW as the basic mass, the others leave the rule off.
  if (scope === "pitch" || scope === "oei" || scope === "spin" || (scope === "roll" && mil))
    fields.push(text("basic_kg", "Basic mass, kg", scope === "roll" ? "Blank: MTOW" : "no n·W reduction"));
  if (scope === "pitch") fields.push(text("cm_alpha_dot", "Cm alpha-dot, per rad", "optional"));
  if (scope === "spin") fields.push(select("engines", "Engine position", [["", "From project"], ["wing", "Wing"], ["fuselage", "Fuselage"]]));
  const note = scope !== "roll" ? null : mil ? "MIL cases need cert_basis = \"none\" and [aileron]."
    : `Fill all three aileron boxes to add the ${d.cert_basis.startsWith("Cs") ? "CS " : ""}23.349(b) torsion increment.`;
  return el("form", {class: "card", novalidate: true, onsubmit: e => { e.preventDefault(); save(); again("cases-m-go"); }},
    el("div", {class: "cases-man"}, ...fields, el("button", {type: "submit", class: "primary", id: "cases-m-go"}, "Compute")),
    note ? el("div", {class: "sub"}, note) : null);
}

function manResults(d) {
  if (d.state === "needs_input") return [d.message ? state("empty", "Choose the inputs above.", d.message) : null];
  const errors = issueList((d.issues || []).filter(i => i.severity === "error"));
  // The view's own warnings are shown one by one; those of the contract check are folded together.
  const warnings = [...issueList1((d.issues || []).filter(i => i.severity !== "error")), ...issueList(d.input_issues || [])];
  if (d.state === "invalid") return [...errors, ...warnings];
  return [...errors, ...d.tables.map(t => tableCard(t, t.loads === false ? null : el("span", {class: "pill a"}, "Limit loads"))), ...warnings,
    notModelled(d.not_modelled), assumptions(d.assumptions)];
}

function fmt(kind, v) {
  if (v == null || v === "") return "—";
  if (kind === "text") return String(v);
  const x = Number(v);
  if (!isFinite(x)) return String(v);
  return kind === "g" ? f(x, 2) : kind === "ms" || kind === "Nm" ? f(x, 1) : kind === "kN" || kind === "kNm" ? f(x / 1000, 1) : String(v);
}
function tableCard(t, pill) {
  const unitOf = k => k === "kN" ? " (kN)" : k === "kNm" ? " (kN·m)" : k === "Nm" ? " (N·m)" : "";
  return el("div", {class: "card"}, el("h3", {}, t.title, pill || el("span", {class: "pill"}, t.rows.length + " rows")),
    t.rows.length ? el("div", {style: "overflow:auto;max-height:62vh", tabindex: "0", role: "region", "aria-label": t.title}, el("table", {class: "cases-tbl"},
      el("caption", {class: "sub", style: "text-align:left;margin-bottom:6px"}, t.note + (t.loads === false ? "" : " Limit loads.")),
      el("thead", {}, el("tr", {}, t.cols.map(([, label, kind]) => el("th", {class: kind === "text" ? "" : "num"}, label + unitOf(kind))))),
      el("tbody", {}, t.rows.map(r => el("tr", {}, t.cols.map(([key, , kind]) =>
        el("td", {class: kind === "text" ? (key === "clause" ? "cases-cl" : "") : "num mono"}, fmt(kind, r[key])))))))) :
      el("div", {class: "sub"}, "No rows for this table with the current project data."));
}
const notModelled = list => list && list.length ? el("div", {class: "card"}, el("h3", {}, "Not modelled"),
  el("ul", {style: "margin-left:18px"}, list.map(n => el("li", {}, n)))) : null;
const assumptions = list => list && list.length ? el("details", {class: "card"}, el("summary", {}, `Assumptions (${list.length})`),
  el("ul", {style: "margin:6px 0 0 18px"}, list.map(a => el("li", {}, a)))) : null;
// The form of the engine mount and landing gear views. `d.input` names the one field; a view
// without it (no piston torque factor to set) has no form.
function scopeForm(d, reload) {
  const k = d.input;
  if (!k) return null;
  const cs = String(d.cert_basis).startsWith("Cs"), part25 = String(d.cert_basis).endsWith("25");
  const [label, placeholder, hint] = k === "cylinders"
    ? ["Engine cylinders (reciprocating)", "4 assumed",
      `Sets the ${cs ? "CS " : ""}23.361(c) torque factor: 2 or fewer ×4, 3 ×3, 4 ×2, 5 or more ×1.33.`]
    : ["Inertia load factor n (drop test)", "estimated",
      "Blank: estimated from the gear stroke." + (part25 ? "" : ` ${cs ? "CS-23" : "Part 23"}: values below 2.67 are raised to 2.67.`)];
  const id = "cases-m-" + k, err = (d.field_errors || {})[k];
  const input = el("input", {id, type: "text", inputmode: k === "cylinders" ? "numeric" : "decimal", placeholder,
    value: stored(k), "aria-describedby": id + "-e " + id + "-h", "aria-invalid": String(!!err)});
  return el("form", {class: "card", novalidate: true, onsubmit: e => {
    e.preventDefault();
    sessionStorage.setItem(storeKey(k), input.value.trim());
    reload("cases-m-go");
  }},
    el("div", {class: "cases-man"}, el("div", {}, el("label", {for: id}, label), input, el("div", {id: id + "-e", class: "msg e"}, err || "")),
      el("button", {type: "submit", class: "primary", id: "cases-m-go"}, "Compute")),
    el("div", {id: id + "-h", class: "sub", style: "margin-top:8px"}, hint));
}
function drawScope(body, d, banner, form) {
  const cards = d.tables.map(t => tableCard(t));
  const notes = notModelled(d.not_modelled), assume = assumptions(d.assumptions);
  const top = [banner, form, ...issueList(d.issues || []), ...cards].filter(Boolean);
  if (d.state === "empty") body.replaceChildren(...top, state("empty", "Nothing to show for this scope yet.",
    "The project has no data for it. Add the missing sections to the contract, then reload."));
  else body.replaceChildren(...[...top, notes, assume].filter(Boolean));
}
})();
