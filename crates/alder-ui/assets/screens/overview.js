"use strict";
// Project overview screen (mockup 15). Data: GET /api/overview (crates/alder-ui/src/api/overview.rs).
// Explicit loading, empty (no project), error and populated states. CSS is prefixed "ov-" and injected here.
(() => {
const { el } = ALDER;
const CSS = `
.ov-cards{display:grid;grid-template-columns:repeat(4,1fr);gap:14px;margin:14px 0}
.ov-card{border:1px solid var(--line,#2a2a2a);border-radius:8px;padding:14px 16px}
.ov-card .k{font-size:13px;opacity:.7}
.ov-card .v{font-size:24px;font-weight:600;margin-top:4px}
.ov-good{color:#3fb97c}.ov-bad{color:#ef5f5f}.ov-warn{color:#e0a43a}.ov-mute{opacity:.75}
.ov-cols{display:grid;grid-template-columns:2fr 1fr;gap:14px}
.ov-panel{border:1px solid var(--line,#2a2a2a);border-radius:8px;padding:14px 16px}
.ov-panel h2{font-size:12px;letter-spacing:.08em;text-transform:uppercase;opacity:.7;margin:0 0 10px}
.ov-row{display:flex;gap:14px;align-items:center;padding:10px 0;border-bottom:1px solid var(--line,#2a2a2a)}
.ov-row:last-child{border-bottom:0}
.ov-row .t{flex:1}.ov-row .t small{display:block;opacity:.75}
.ov-tag{font-size:11px;border:1px solid currentColor;border-radius:999px;padding:1px 9px;min-width:46px;text-align:center}
.ov-iss{padding:6px 0;border-bottom:1px solid var(--line,#2a2a2a);font-size:13px}
.ov-iss code{opacity:.85}
@media (max-width:900px){.ov-cards{grid-template-columns:repeat(2,1fr)}.ov-cols{grid-template-columns:1fr}}
`;
if (!document.getElementById("ov-css")) document.head.append(el("style", {id: "ov-css"}, CSS));
const plural = (n, w) => n + " " + w + (n === 1 ? "" : "s");
const BASIS = {Far23: "FAR 23", Cs23: "CS-23", AstmF3116: "ASTM F3116", Far25: "FAR 25", Cs25: "CS-25", None: "user-defined", Plugin: "plugin"};
const go = r => () => { location.hash = "#/" + r; };
function card(k, v, cls) { return el("div", {class: "ov-card"}, el("div", {class: "k"}, k), el("div", {class: "v " + (cls || "")}, v)); }
function row(tag, cls, title, sub, route) {
  return el("div", {class: "ov-row"}, el("span", {class: "ov-tag " + cls}, tag),
    el("div", {class: "t"}, el("b", {}, title), el("small", {}, sub)),
    route ? el("button", {onclick: go(route)}, "Open") : null);
}
function view(d) {
  const nm = d.vn.state;
  const steps = [];
  if (d.errors > 0) steps.push(row("fix", "ov-bad", "Fix contract issues", plural(d.errors, "error") + " block the analysis. See the list below.", "project"));
  else steps.push(row("done", "ov-good", "Contract valid", d.warnings ? plural(d.warnings, "warning") + " to review" : "No issues", null));
  if (nm === "computed") steps.push(row("done", "ov-good", "V-n diagram", plural(d.vn.diagrams, "loading condition") + ", n = " + d.vn.n_pos.toFixed(2) + " / " + d.vn.n_neg.toFixed(2) + " (" + d.vn.clause_set + ")", "vn"));
  else if (nm === "blocked") steps.push(row("todo", "", "V-n diagram", d.vn.message, null));
  else steps.push(row("fix", "ov-bad", "V-n diagram", d.vn.message, "vn"));
  const loadsReady = nm === "computed";
  steps.push(row(loadsReady ? "next" : "todo", loadsReady ? "ov-warn" : "", "Compute wing root loads",
    d.surfaces ? plural(d.surfaces, "lifting surface") + (d.has_gear ? ", landing gear defined" : ", no landing-gear data (ground cases are skipped)") : "Add a wing surface to the contract first", loadsReady ? "cases" : null));
  const rep = d.report.files.length > 0;
  steps.push(row(rep ? "done" : "todo", rep ? "ov-good" : "", "Report and FEA export", rep ? d.report.files.join(", ") : "No report found next to the contract", loadsReady ? "report" : null));
  const issues = d.issues.length === 0 ? [] : [el("div", {class: "ov-panel", style: "margin-top:14px"}, el("h2", {}, "Contract issues"),
    ...d.issues.map(i => el("div", {class: "ov-iss"}, el("b", {class: i.severity === "error" ? "ov-bad" : "ov-warn"}, i.severity + " "), el("code", {}, i.path), " " + i.message + " ", el("span", {class: "ov-mute"}, i.action))))];
  const when = d.modified_unix ? new Date(d.modified_unix * 1000).toLocaleString() : "unknown";
  return [
    el("div", {class: "row", style: "align-items:flex-end"}, el("div", {class: "grow"},
      el("h1", {tabindex: "-1", id: "h"}, "Project overview · " + d.aircraft),
      el("div", {class: "sub"}, d.file + " · file’s schema version " + d.schema_version + " · " + (BASIS[d.cert_basis] || d.cert_basis) + " " + d.category + " · MTOW " + Math.round(d.mtow_kg) + " kg")),
      el("button", {class: "primary", onclick: go(nm === "computed" ? "cases" : "vn")}, nm === "computed" ? "Continue to load cases" : "Continue to V-n")),
    el("div", {class: "ov-cards"},
      card("Contract", d.errors ? plural(d.errors, "error") : d.warnings ? plural(d.warnings, "warning") : "valid", d.errors ? "ov-bad" : d.warnings ? "ov-warn" : "ov-good"),
      card("V-n", nm === "computed" ? "computed" : nm === "blocked" ? "waiting" : "not computed", nm === "computed" ? "ov-good" : nm === "blocked" ? "ov-mute" : "ov-bad"),
      d.loads.state === "ok" ? card("Loads", d.loads.computed + " of " + (d.loads.computed + d.loads.staged) + " cases", "") : card("Loads", plural(d.conditions.length, "condition"), d.conditions.length ? "" : "ov-warn"),
      card("Report", d.report.files.length ? "found" : "not generated", d.report.files.length ? "ov-good" : "ov-mute")),
    el("div", {class: "ov-cols"},
      el("div", {class: "ov-panel"}, el("h2", {}, "Workflow"), ...steps),
      el("div", {class: "ov-panel"}, el("h2", {}, "Sources"),
        ...d.sources.map(s => el("div", {class: "ov-row"}, el("div", {class: "t"}, s.name), el("span", {class: "ov-tag " + (s.detail === "none" ? "ov-mute" : "ov-good")}, s.detail))),
        el("h2", {style: "margin-top:16px"}, "Recent activity"),
        ...(d.activity.length ? d.activity.map(a => el("div", {class: "ov-iss"}, new Date(a.unix * 1000).toLocaleString() + " · " + a.message)) : []),
        el("div", {class: "ov-iss"}, "Contract file last modified " + when))),
    ...issues,
  ];
}
ALDER.register("overview", {
  title: "Project overview",
  async render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "Project overview"), el("div", {class: "sub", role: "status"}, "Loading project…"));
    let d;
    try { d = await ctx.get("api/overview"); }
    catch (e) { if (ALDER.route() === "overview") ctx.main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "Project overview"), el("div", {class: "banner e", role: "alert"}, "Could not load the overview: " + e.message + " Reload the page, or restart 'alder ui'.")); return; }
    if (ALDER.route() !== "overview") return;
    if (d.state === "none") {
      ctx.main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "Project overview"),
        el("div", {class: "card"}, el("p", {}, "No project is open."), el("p", {class: "sub"}, "Start the app with a contract, for example: alder ui contract.toml. Create one with 'alder new'."), el("button", {onclick: go("welcome")}, "Go to Welcome")));
    } else if (d.state === "error") {
      ctx.main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "Project overview"), el("div", {class: "banner e", role: "alert"}, "Cannot open " + d.file + ": " + d.message));
    } else {
      ctx.main.replaceChildren(...view(d));
      const h = document.getElementById("h"); if (h) h.focus({preventScroll: true});
    }
  },
});
})();
