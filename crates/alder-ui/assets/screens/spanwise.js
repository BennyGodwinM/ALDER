"use strict";
// Spanwise loads screen: wing shear, bending moment and torque along the semi-span for the critical
// cases, with the per-component breakdown at the root. Edit only this file (and tests/spanwise.rs,
// docs/src/ui/spanwise.md). Mockups: ui-mockups-avides/05-spanwise-desktop and 11-spanwise-ipad.
// Data: GET /api/spanwise (crates/alder-ui/src/api/spanwise.rs), the same numbers as `alder loads`.
(() => {
const { el } = ALDER;
const NS = "http://www.w3.org/2000/svg";
const svg = (tag, attrs, ...kids) => {
  const e = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs || {})) e.setAttribute(k, v);
  for (const c of kids.flat()) if (c) e.append(c);
  return e;
};
const QS = {
  shear: {tab: "Shear", title: "Shear Vz", unit: "kN", key: "shear_kn", env: "shear", color: "var(--acc)", ext: "shear", rootKey: "shear_kn"},
  bending: {tab: "Bending", title: "Bending moment", unit: "kN·m", key: "bending_knm", env: "bending", color: "var(--good)", ext: "bending moment", rootKey: "bending_knm"},
  torque: {tab: "Torque", title: "Torque about the elastic axis", unit: "kN·m", key: "torsion_knm", env: "torsion", color: "#b388eb", ext: "torsion", rootKey: "torsion_knm"},
};
const CSS = `
.sw-top{display:flex;gap:14px;align-items:flex-start;flex-wrap:wrap}
.sw-top .grow{min-width:240px}
.sw-tabs{display:flex;border:1px solid var(--border);border-radius:8px;overflow:hidden}
.sw-tabs button{border:0;border-radius:0;padding:7px 16px;color:var(--dim)}
.sw-tabs button[aria-selected=true]{background:var(--hover);color:var(--text)}
.sw-ctl{display:flex;gap:12px;align-items:center;flex-wrap:wrap}
.sw-ctl select{font:inherit;background:var(--card);color:var(--text);border:1px solid var(--border);border-radius:6px;padding:6px 8px}
.sw-ctl label{color:var(--dim);font-size:12.5px;display:flex;gap:6px;align-items:center}
.sw-small{display:grid;grid-template-columns:1fr 1fr;gap:14px}
.sw-chart{padding:8px}.sw-chart svg{display:block}
.sw-chart .sw-mk{stroke:var(--o);stroke-dasharray:3 3;stroke-width:1}
.sw-chart .sw-mkt{fill:var(--o)}
.sw-r{text-align:right}
.sw-note{color:var(--dim);font-size:12.5px;margin:10px 0}
.sw-state{padding:40px 16px;text-align:center;color:var(--dim)}
@media (max-width:1200px){.sw-small{display:none}}
`;
function injectCss() {
  if (document.getElementById("sw-css")) return;
  document.head.append(el("style", {id: "sw-css"}, CSS));
}
const fmt = (v, d) => (Math.abs(v) < 5e-10 ? 0 : v).toFixed(d);

// One chart of the shared helper (ALDER.chart): value against eta, markers, optional envelope.
function chart(d, q, c, showEnv, big, width) {
  const W = Math.max(320, Math.round(width)), H = Math.round(big ? Math.min(300, W * 0.34) : Math.min(240, W * 0.5));
  const sfx = q.unit === "kN" ? "kn" : "knm";
  const ys = c[q.key], ymin = d.envelope[q.env + "_min_" + sfx], ymax = d.envelope[q.env + "_max_" + sfx];
  let lo = Math.min(0, ...ys), hi = Math.max(0, ...ys);
  if (showEnv) { lo = Math.min(lo, ...ymin); hi = Math.max(hi, ...ymax); }
  const [y0, y1] = ALDER.chart.nice(lo, hi, 4);
  const ch = ALDER.chart.create({width: W, height: H, margin: {l: 62, r: 16, t: 22, b: 42}, xDomain: [0, 1], yDomain: [y0, y1], xTicks: 5, yTicks: 4,
    xLabel: "Semi-span station η = 2y/b", yLabel: `${q.title} (${q.unit})`,
    title: `${q.title} along the semi-span for case ${c.label}: ${fmt(ys[0], 1)} ${q.unit} at the root, ${fmt(ys[ys.length - 1], 1)} ${q.unit} at the tip.`});
  for (const m of d.markers) {
    ch.svg.append(svg("line", {class: "sw-mk", x1: ch.x(m.eta), x2: ch.x(m.eta), y1: ch.y(y1) - 4, y2: ch.y(y0)}), svg("text", {class: "sw-mkt", x: ch.x(m.eta) + 4, y: ch.y(y1) + 6}, m.kind));
  }
  const pts = arr => arr.map((v, i) => [d.eta[i], v]);
  if (showEnv) for (const arr of [ymin, ymax]) ch.line(pts(arr), {color: q.color, dash: "5 4", width: 1.2}).setAttribute("stroke-opacity", ".4");
  ch.area([[0, 0], ...pts(ys), [1, 0]], {color: q.color, opacity: .14});
  ch.line(pts(ys), {color: q.color});
  return el("div", {class: "card sw-chart"}, ch.svg);
}

function sign(v, d) { return (v > 0 ? "+" : "") + fmt(v, d); }

function governing(d, q) {
  // the case with the largest absolute root value of the quantity
  let best = 0;
  d.cases.forEach((c, i) => { if (Math.abs(c.root[q.rootKey]) > Math.abs(d.cases[best].root[q.rootKey])) best = i; });
  return best;
}

ALDER.register("spanwise", {
  title: "Spanwise loads",
  async render(ctx) {
    injectCss();
    ctx.side.replaceChildren();
    const h1 = el("h1", {tabindex: "-1", id: "h"}, "Spanwise shear, bending, torque");
    const body = el("div", {class: "sw-state", role: "status"}, "Loading spanwise loads…");
    ctx.main.replaceChildren(h1, body);
    let d;
    try { d = await ctx.get("api/spanwise" + (sessionStorage.getItem("alder-cases-limits") || "")); }
    catch (e) {
      body.className = ""; body.removeAttribute("role");
      body.replaceChildren(el("div", {class: "banner e", role: "alert"}, "Spanwise loads are not available. " + e.message));
      return;
    }
    if (d.state === "needs_limits") {
      body.className = ""; body.removeAttribute("role");
      body.replaceChildren(el("div", {class: "card", role: "status"}, el("b", {}, "No certification basis."), el("p", {class: "sub", style: "margin:6px 0 10px"}, d.message), el("a", {href: "#/cases"}, "Choose limits on Load cases")));
      return;
    }
    if (!d.cases.length) {
      body.replaceChildren("No critical cases were found for this project. Check the V-n screen and the mass items, then reload.");
      return;
    }
    let qk = "shear", ci = null, env = false;
    const tabs = el("div", {class: "sw-tabs", role: "tablist", "aria-label": "Quantity"});
    const sub = el("div", {class: "sub"});
    const sel = el("select", {id: "sw-case", "aria-label": "Load case"});
    sel.append(el("option", {value: "gov"}, "Governing case for the quantity"));
    d.cases.forEach((c, i) => sel.append(el("option", {value: i}, `${c.label} · ${c.clause}`)));
    const envBox = el("input", {type: "checkbox", id: "sw-env"});
    const ctl = el("div", {class: "sw-ctl"}, el("label", {for: "sw-case"}, "Case", sel), el("label", {}, envBox, "Show envelope of all cases"));
    const top = el("div", {class: "sw-top"}, el("div", {class: "grow"}, h1, sub), tabs);
    const big = el("div"), small = el("div", {class: "sw-small"}), table = el("div");
    const side = ctx.side;
    ctx.main.replaceChildren(top, ctl, big, small, table);
    const cur = () => d.cases[ci === null ? governing(d, QS[qk]) : ci];
    function draw() {
      const q = QS[qk], c = cur();
      tabs.replaceChildren(...Object.entries(QS).map(([k, v]) => el("button", {type: "button", role: "tab", "aria-selected": String(k === qk), id: "sw-tab-" + k, onclick: () => { qk = k; draw(); }}, v.tab)));
      const est = d.source === "weissinger" ? "Weissinger lifting-surface estimate, not CFD" : "Schrenk estimate, not CFD";
      const src = d.source === "sectional" ? "Aero distribution: supplied sectional loads (scaled to the wing lift)" : "Aero distribution: " + est;
      sub.textContent = `Case ${c.label} (${c.clause}) · ${d.surface} semi-span · ${src}`;
      big.replaceChildren(chart(d, q, c, env, true, (big.clientWidth || 640) - 2));
      small.replaceChildren(...Object.entries(QS).filter(([k]) => k !== qk).map(([, v]) => chart(d, v, c, env, false, ((big.clientWidth || 640) - 14) / 2 - 2)));
      // critical root values
      const rows = d.extremes.map(e => {
        const u = /shear/.test(e.quantity) ? "kN" : "kN·m";
        return el("tr", {}, el("td", {}, e.quantity.replace(/ \(N( m)?\)/, "")), el("td", {}, e.case), el("td", {class: "mono sw-r"}, fmt(e.limit_value / 1000, 1) + " " + u));
      });
      table.replaceChildren(el("div", {class: "card"}, el("h3", {}, `Critical cases · ${d.surface} root (limit loads)`),
        el("table", {}, el("thead", {}, el("tr", {}, el("th", {}, "Quantity"), el("th", {}, "Case"), el("th", {class: "sw-r"}, "Value"))), el("tbody", {}, rows))));
      // side: component breakdown at the root of the shown case
      const comps = c.components.map(m => el("tr", {}, el("td", {}, m.name), el("td", {class: "mono sw-r"}, sign(m.shear_kn, 1)), el("td", {class: "mono sw-r"}, sign(m.bending_knm, 0))));
      comps.push(el("tr", {}, el("td", {}, el("b", {}, "Net")), el("td", {class: "mono sw-r"}, el("b", {}, fmt(c.root.shear_kn, 1))), el("td", {class: "mono sw-r"}, el("b", {}, fmt(c.root.bending_knm, 0)))));
      side.replaceChildren(
        el("div", {class: "sec-t", style: "margin-top:0"}, "Component breakdown at root"),
        el("table", {}, el("thead", {}, el("tr", {}, el("th", {}, "Source"), el("th", {class: "sw-r"}, "Vz kN"), el("th", {class: "sw-r"}, "Bending kN·m"))), el("tbody", {}, comps)),
        el("p", {class: "sw-note"}, `Case ${c.label}: n = ${fmt(c.n, 2)}, ${fmt(c.v_eas_ms, 1)} m/s EAS, ${fmt(c.mass_kg, 0)} kg. Limit loads, ${c.side} wing; ultimate = ${d.ultimate_factor} × limit.`),
        el("p", {class: "sw-note"}, d.source === "sectional" ? "Aero distribution from imported sectional loads. Source is labelled on every plot." : `Aero distribution is ${d.source === "weissinger" ? "Weissinger's lifting-surface method" : "the Schrenk approximation"}. Source is labelled on every plot.`),
        d.source === "sectional" ? null : el("span", {class: "pill w"}, est),
        ...d.issues.map(i => el("div", {class: "banner " + (i.severity === "error" ? "e" : "w"), role: i.severity === "error" ? "alert" : "note"}, `${i.message} ${i.action}`)),
        d.assumptions.length ? el("details", {}, el("summary", {class: "sec-t"}, "Assumptions"), el("ul", {class: "sw-note"}, d.assumptions.map(a => el("li", {}, a)))) : null);
    }
    sel.addEventListener("change", () => { ci = sel.value === "gov" ? null : Number(sel.value); draw(); });
    envBox.addEventListener("change", () => { env = envBox.checked; draw(); });
    draw();
    let last = big.clientWidth;
    // A chart that has left the page has width 0: stop watching, or its redraw runs after the screen is gone.
    const watch = new ResizeObserver(() => { if (!big.isConnected) return watch.disconnect(); if (Math.abs(big.clientWidth - last) > 8) { last = big.clientWidth; draw(); } });
    watch.observe(big);
  },
});
})();
