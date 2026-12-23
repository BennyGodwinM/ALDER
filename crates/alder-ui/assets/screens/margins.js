"use strict";
// Margins screen (mockup ui-mockups-avides/20-margins): wing, tail and fuselage boxes. Data: GET /api/margins
// (crates/alder-ui/src/api/margins.rs), the same numbers as `alder box`.
(() => {
const { el } = ALDER;
const CSS = `
.mg-r{text-align:right}
.mg-kpis{display:flex;gap:14px;flex-wrap:wrap}.mg-kpis .kpi{min-width:190px}.mg-kpis .kpi b.low{color:var(--o)}.mg-kpis .kpi b.neg{color:var(--bad)}
.mg-card{overflow-x:auto}
.mg-card h3 span.mg-sec{text-transform:none}
.mg-card tbody tr{cursor:default}
.mg-how{color:var(--dim);font-size:12px}
.mg-bar{height:6px;width:90px;border-radius:3px;background:var(--hover);display:inline-block;vertical-align:middle;overflow:hidden}
.mg-bar i{display:block;height:100%;background:var(--acc)}.mg-bar i.low{background:var(--o)}.mg-bar i.neg{background:var(--bad)}
.mg-ms{font-weight:600}.mg-ms.low{color:var(--o)}.mg-ms.neg{color:var(--bad)}
.mg-note{color:var(--dim);font-size:12.5px;margin:6px 0 0 18px}
`;
if (!document.getElementById("mg-css")) document.head.append(el("style", {id: "mg-css"}, CSS));

const LOW = 0.15, SHOWN = 8;
const ms = v => v == null ? "-" : (v >= 0 ? "+" : "") + v.toFixed(2);
const tone = v => v == null ? "" : v < 0 ? "neg" : v < LOW ? "low" : "";
const mpa = v => (v / 1e6).toFixed(1);
const num = t => el("td", {class: "mono mg-r"}, t);

function box(kind, title, text, extra) {
  return el("div", {class: "card", role: kind === "error" ? "alert" : "status"}, el("b", {}, title), el("div", {class: "sub"}, text), extra);
}
function issues(list) {
  return (list || []).map(i => el("div", {class: "banner " + (i.severity === "error" ? "e" : "w"), role: i.severity === "error" ? "alert" : "note"},
    el("b", {}, (i.path ? i.path + ": " : "")), `${i.message} ${i.action || ""}`));
}

// The boxes of the answer, wing first.
function boxes(d) {
  const named = (b, label) => ({...b, label});
  return [d.sections.length ? named(d, "Wing") : null,
    ...(d.tail_boxes || []).map(b => named(b, b.surface)),
    d.fuselage_box ? named(d.fuselage_box, "Fuselage") : null].filter(Boolean);
}
// Wing and tail sections are placed by span fraction, fuselage sections by station.
const at = s => s.x_m !== undefined ? `x ${s.x_m.toFixed(2)} m` : `η ${s.eta.toFixed(2)}`;
const where = s => s.x_m !== undefined ? `Station ${at(s)}` : `Section ${at(s)} (y ${s.y_m.toFixed(2)} m)`;

function results(d) {
  let sec = d.critical ? Math.max(0, d.sections.findIndex(s => at(s) === at(d.critical))) : 0, all = false;
  const negatives = d.sections.reduce((n, s) => n + s.checks.filter(k => k.margin != null && k.margin < 0).length, 0);
  const c = d.critical;
  const kpi = (v, label, cls) => el("div", {class: "kpi"}, el("b", {class: cls || ""}, v), el("span", {}, label));
  const kpis = el("div", {class: "mg-kpis"},
    c ? kpi(ms(c.margin), `lowest margin · ${c.element}, ${c.check}, ${at(c)}`, tone(c.margin)) : null,
    kpi(String(negatives), "negative margins", negatives ? "neg" : ""),
    kpi(String(d.sections.length), "sections checked"),
    c ? kpi(c.case, "case that drives the lowest margin") : null);
  const card = el("section", {class: "card mg-card", "aria-label": "Section margins"});
  function paint(focus) {
    const s = d.sections[sec];
    const checks = [...s.checks].sort((a, b) => (a.margin ?? Infinity) - (b.margin ?? Infinity));
    const rows = (all ? checks : checks.slice(0, SHOWN)).map(k => el("tr", {},
      el("td", {}, k.element), el("td", {}, k.check, el("div", {class: "mg-how"}, k.method)), el("td", {}, k.case),
      num(mpa(k.applied_pa)), num(mpa(k.allowable_pa)),
      el("td", {class: "mg-r"}, k.margin == null ? null : el("span", {class: "mg-bar", "aria-hidden": "true"},
        el("i", {class: tone(k.margin), style: `width:${Math.max(0, Math.min(100, k.margin / 2 * 100))}%`})), " ",
        el("span", {class: "mono mg-ms " + tone(k.margin)}, ms(k.margin)))));
    const seg = el("span", {class: "seg", role: "radiogroup", "aria-label": "Section"}, d.sections.map((x, i) =>
      el("button", {type: "button", "aria-checked": String(i === sec), role: "radio", onclick: () => { sec = i; paint("seg"); }}, at(x))));
    card.replaceChildren(
      el("h3", {}, el("span", {class: "mg-sec"}, where(s)), seg),
      el("table", {}, el("thead", {}, el("tr", {}, ["Element", "Check", "Governing case", "Applied MPa", "Allowable MPa", "Margin of safety"].map((h, i) => el("th", {class: i > 2 ? "mg-r" : ""}, h)))),
        el("tbody", {}, rows)),
      checks.length > SHOWN ? el("button", {type: "button", class: "link", id: "mg-all", "aria-expanded": String(all), onclick: () => { all = !all; paint("all"); }},
        all ? "Show the lowest only" : `Show all ${checks.length} checks`) : null);
    if (focus === "seg") card.querySelector("[aria-checked=true]").focus();
    if (focus === "all") card.querySelector("#mg-all").focus();
  }
  paint();
  return [kpis, card,
    el("details", {class: "card"}, el("summary", {}, `Assumptions and limits (${d.assumptions.length})`), el("ul", {class: "mg-note"}, d.assumptions.map(a => el("li", {}, a))))];
}

function screen(d) {
  const list = boxes(d);
  // Open on the box with the lowest margin.
  const low = b => b.critical && b.critical.margin != null ? b.critical.margin : Infinity;
  let box = list.reduce((best, b, i) => low(b) < low(list[best]) ? i : best, 0);
  const pick = el("span", {class: "seg", role: "radiogroup", "aria-label": "Box"});
  const body = el("div", {style: "display:flex;flex-direction:column;gap:14px"});
  function paint(focus) {
    pick.replaceChildren(...list.map((b, i) => el("button", {type: "button", role: "radio", "aria-checked": String(i === box), onclick: () => { box = i; paint(true); }},
      b.label, " ", el("span", {class: "mono mg-ms " + tone(low(b) === Infinity ? null : low(b))}, low(b) === Infinity ? "" : ms(low(b))))));
    body.replaceChildren(...results(list[box]));
    if (focus) pick.querySelector("[aria-checked=true]").focus();
  }
  paint();
  return [el("div", {class: "banner w", role: "note"}, el("b", {}, "Preliminary sizing. "), "Idealised boxes, textbook methods, your allowables. Not a stress substantiation."),
    list.length > 1 ? el("div", {}, pick) : null, body, ...issues(d.issues)];
}

ALDER.register("margins", {
  title: "Margins of safety",
  async render(ctx) {
    ctx.side.replaceChildren();
    const sub = el("div", {class: "sub"}, "Section stresses and margins of safety from the critical load cases.");
    const head = el("div", {}, el("h1", {tabindex: "-1", id: "h"}, "Margins of safety"), sub);
    const out = el("div", {style: "display:flex;flex-direction:column;gap:14px", "aria-live": "polite"}, box("loading", "Computing margins…", "Running the load cases and the section checks."));
    ctx.main.replaceChildren(head, out);
    let d;
    try { d = await ctx.get("api/margins" + (sessionStorage.getItem("alder-cases-limits") || "")); }
    catch (e) { return out.replaceChildren(box("error", "The margins did not compute.", e.message)); }
    if (!out.isConnected) return;
    if (d.state === "empty") return out.replaceChildren(box("empty", "No project is open.", "Open a project from the Welcome screen, then come back here.", el("a", {href: "#/welcome"}, "Go to Welcome")));
    if (d.state === "no_box") return out.replaceChildren(box("empty", "This project has no structural box.",
      "Add [wing_box], [[tail_boxes]] or [fuselage_box], with material allowables under [structure]. The example 'light_twin_wing_box.toml' shows the layout; the guide page is 'Wing box margins'."));
    if (d.state === "needs_limits") return out.replaceChildren(box("empty", "Limit load factors needed.",
      "This project has no certification basis. Choose your limits (your own values or MIL-A-8861B(AS) Table I) on the Load cases screen, then come back here.", el("a", {href: "#/cases"}, "Go to Load cases")));
    if (d.state === "invalid") return out.replaceChildren(box("error", "The project has errors, so no margins were computed.", "Fix these on the Project screen or in the contract file."), ...issues(d.issues));
    sub.textContent = `Section stresses and margins of safety from the critical load cases (${d.cases} wing cases). Ultimate = ${d.ultimate_factor} × limit.` + (d.limits ? " " + d.limits : "");
    out.replaceChildren(...screen(d).filter(Boolean));
  },
});
})();
