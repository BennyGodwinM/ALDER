"use strict";
// V-n diagram screen (mockups 03, 14 empty, 16 light, 09 iPad). Data: GET /api/vn (src/api/vn.rs),
// computed by alder-core exactly as `alder vn`. Chart: ALDER.chart (assets/chart.js).
(() => {
const { el } = ALDER;
const css = document.createElement("style");
css.textContent = `
.vn-head{display:flex;gap:14px;align-items:flex-end;flex-wrap:wrap}
.vn-head .grow{min-width:220px}
.vn-kpis{display:flex;gap:14px;flex-wrap:wrap}.vn-kpis .kpi{min-width:130px}
.vn-kpis .kpi b{font-family:"JetBrains Mono","Cascadia Mono",ui-monospace,monospace}
.vn-kpis .kpi b.vn-gust{color:var(--o)}
.vn-chart{padding:8px}.vn-chart svg{max-height:max(300px,calc(100vh - 330px))}.vn-chart svg .pt:focus-visible{outline:none}.vn-chart svg .pt:focus-visible circle{stroke:var(--acc);stroke-width:3}
.vn-legend{display:flex;gap:16px;flex-wrap:wrap;font-size:12px;color:var(--dim);padding:2px 8px 6px}
.vn-legend i{display:inline-block;width:18px;height:0;border-top:2px solid;vertical-align:middle;margin-right:6px}
.vn-work{font-size:12.5px;line-height:1.7;color:var(--dim)}
.vn-src{display:flex;gap:6px;flex-wrap:wrap}
.vn-val{display:flex;justify-content:space-between;border-bottom:1px solid var(--border);padding:7px 2px;font-size:14px}.vn-val span:first-child{color:var(--dim);font-size:12px}
.vn-cond-row td{cursor:default}
`;
document.head.append(css);

const COLORS = ["var(--acc)", "var(--good)", "var(--warn)", "var(--bad)"];
const f = (v, d) => (+v).toFixed(d == null ? 2 : d);
const cap = s => s.charAt(0).toUpperCase() + s.slice(1);
const mono = (t, cls) => el("span", {class: "mono " + (cls || "")}, t);

ALDER.register("vn", {
  title: "V-n diagram",
  async render(ctx) {
    const { main, side } = ctx;
    side.replaceChildren();
    main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "V-n diagram"), el("div", {class: "state", role: "status"}, "Loading the V-n diagram…"));
    let d;
    try { const lim = sessionStorage.getItem("alder-cases-limits") || ""; d = await ctx.get("api/vn" + lim); }
    catch (e) {
      main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "V-n diagram"),
        el("div", {class: "banner e", role: "alert"}, "Could not compute the V-n diagram. " + e.message),
        el("div", {}, el("button", {onclick: () => location.reload()}, "Try again")));
      return;
    }
    if (ALDER.route() !== "vn") return;
    if (d.state === "empty") return empty(main, "No project is open.", "Open a project with 'alder ui <contract.toml>', or import one from AVIDES or ORION, and the V-n diagram appears here.");
    if (d.state === "needs_limits") return empty(main, "No certification basis.", d.message, ["#/cases", "Choose limits on Load cases"]);
    populated(ctx, d);
  },
});

function empty(main, title, text, link) {
  main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "V-n diagram"),
    el("div", {class: "sub"}, "Manoeuvre and gust envelope with the governing point and its working."),
    el("div", {class: "card state"}, el("p", {}, el("b", {}, "Empty. " + title)), el("p", {class: "sub"}, text),
      el("p", {}, el("a", {href: link ? link[0] : "#/import"}, link ? link[1] : "Go to Import"))));
}

function populated({ main, side }, d) {
  let cond = 0, selected = null; // cond: index into d.diagrams, or -1 for all conditions
  const diagrams = d.diagrams;
  const issues = d.issues.map(i => el("div", {class: "banner " + (i.severity === "error" ? "e" : "w"), role: i.severity === "error" ? "alert" : "status"},
    el("b", {}, i.severity === "error" ? "Error: " : "Warning: "), i.path + ": " + i.message + ". " + i.action));
  const govBadge = (diag) => {
    const top = diag.points.filter(p => p.governs).sort((a, b) => b.n - a.n)[0];
    return top;
  };
  function bestPoint(diag) { const t = govBadge(diag); return t ? t.label : (diag.points[0] || {}).label; }
  function draw() {
    const shown = cond < 0 ? diagrams : [diagrams[cond]];
    const base = shown[0];
    if (!selected || !base.points.some(p => p.label === selected)) selected = bestPoint(base);
    const vmax = Math.max(...shown.flatMap(g => g.envelope.map(p => p[0])), 1);
    const nmax = Math.max(...shown.flatMap(g => g.envelope.map(p => p[1])), 1);
    const nmin = Math.min(...shown.flatMap(g => g.envelope.map(p => p[1])), 0);
    const [x0, x1] = [0, ALDER.chart.nice(0, vmax * 1.08, 7)[1]], [y0, y1] = ALDER.chart.nice(nmin - 0.4, nmax + 0.5, 8);
    const c = ALDER.chart.create({xDomain: [x0, x1], yDomain: [y0, y1], xLabel: "Equivalent airspeed (m/s)", yLabel: "Load factor n",
      title: "V-n diagram of " + d.aircraft.name, desc: "Flight envelope of load factor against equivalent airspeed with the governing points."});
    shown.forEach((g, i) => {
      const col = cond < 0 ? COLORS[i % COLORS.length] : "var(--acc)";
      if (cond >= 0) {
        c.area(g.envelope, {color: "var(--acc)", opacity: 0.14});
        if (g.gust_upper.length) c.line(g.gust_upper, {color: "var(--o)", dash: "6 4", width: 1.6});
        if (g.gust_lower.length) c.line(g.gust_lower, {color: "var(--o)", dash: "6 4", width: 1.6});
      }
      c.line(g.envelope, {color: col, width: 2.2});
    });
    if (cond >= 0) {
      for (const p of base.points) {
        const sel = p.label === selected;
        c.point(p.v_eas_ms, p.n, {label: p.label, color: p.kind === "gust" ? "var(--o)" : "var(--acc)", r: sel ? 7 : 5, focusable: true,
          aria: `Point ${p.label}: ${f(p.v_eas_ms, 1)} m/s, n ${f(p.n)}, ${p.kind === "gust" ? "gust" : "manoeuvre"}${p.governs ? ", on the envelope" : ""}`,
          dx: 8, dy: p.n < 0 && p.governs ? 18 : -10, onclick: () => { selected = p.label; draw(); const g = document.querySelector(".vn-chart .pt[aria-label^='Point " + p.label + ":']"); if (g) g.focus(); }});
      }
    }
    chartCard.replaceChildren(c.svg, legend(cond < 0 ? shown : null));
    chartSvg = c.svg;
    kpis(base); sidePanel(base); table(base);
  }
  function legend(all) {
    if (all) return el("div", {class: "vn-legend"}, all.map((g, i) => el("span", {}, el("i", {style: "border-color:" + COLORS[i % COLORS.length]}), `${cap(g.condition)}, ${f(g.mass_kg, 0)} kg`)));
    return el("div", {class: "vn-legend"}, el("span", {}, el("i", {style: "border-color:var(--acc)"}), "Manoeuvre envelope"), el("span", {}, el("i", {style: "border-color:var(--o);border-top-style:dashed"}), "Gust lines"),
      el("span", {}, "Dots: ", mono("blue"), " manoeuvre point, ", mono("orange"), " gust point"));
  }
  function kpis(base) {
    const A = base.points.find(p => p.label === "A"), D = base.points.find(p => p.label === "D");
    const top = govBadge(base);
    kpiRow.replaceChildren(
      kpi("Limit n+", f(d.n_pos)), kpi("Limit n−", f(d.n_neg)),
      kpi("VA", A ? f(A.v_eas_ms, 1) + " m/s" : "n/a"), kpi("VD", D ? f(D.v_eas_ms, 1) + " m/s" : "n/a"),
      top ? kpi("Governing at " + top.label, top.kind === "gust" ? "Gust" : "Manoeuvre", top.kind === "gust" ? "vn-gust" : "") : null);
  }
  const kpi = (label, value, cls) => value == null ? null : el("div", {class: "kpi"}, el("span", {}, label), el("b", {class: cls || ""}, value));
  function sidePanel(base) {
    if (cond < 0) {
      side.replaceChildren(el("h2", {}, "Loading conditions"), el("div", {class: "sub"}, "Choose one condition to see its points and working."),
        el("table", {}, el("thead", {}, el("tr", {}, ["Condition", "Mass", "Vs1"].map(h => el("th", {scope: "col"}, h)))),
          el("tbody", {}, diagrams.map((g, i) => el("tr", {class: "vn-cond-row"}, el("td", {}, el("i", {style: `display:inline-block;width:10px;height:10px;border-radius:50%;margin-right:6px;background:${COLORS[i % COLORS.length]}`}), cap(g.condition)),
            el("td", {class: "mono"}, f(g.mass_kg, 0) + " kg"), el("td", {class: "mono"}, f(g.vs1_eas_ms, 1) + " m/s"))))));
      return;
    }
    const p = base.points.find(q => q.label === selected);
    if (!p) { side.replaceChildren(el("div", {class: "sub"}, "Select a point on the chart.")); return; }
    const gust = p.kind === "gust";
    const work = [el("div", {}, p.description + ".")];
    work.push(el("div", {class: "mono"}, `V = ${f(p.v_eas_ms, 1)} m/s EAS, n = ${f(p.n, 3)}`));
    if (gust) work.push(el("div", {class: "mono"}, `Δn = n − 1 = ${f(p.n - 1, 3)}, evaluated at ${f(p.altitude_m, 0)} m`));
    work.push(el("div", {class: "mono"}, `W/S = ${f(base.wing_loading_pa, 0)} Pa, Vs1 = ${f(base.vs1_eas_ms, 1)} m/s, ${f(base.mass_kg, 0)} kg`));
    side.replaceChildren(
      el("h2", {}, "Point " + p.label), el("div", {class: "sub"}, (gust ? "Gust" : "Manoeuvre") + (p.governs ? " point on the envelope" : " point inside the envelope")),
      el("div", {class: "sec-t"}, "Values"),
      el("div", {class: "vn-val"}, el("span", {}, "Speed"), mono(f(p.v_eas_ms, 1) + " m/s EAS")),
      el("div", {class: "vn-val"}, el("span", {}, "Load factor"), mono(f(p.n, 3) + " g")),
      el("div", {class: "vn-val"}, el("span", {}, "Clause"), mono(p.clause)),
      el("div", {class: "sec-t"}, "Working"), el("div", {class: "vn-work"}, work),
      el("div", {class: "sec-t"}, "Sources"), el("div", {class: "vn-src"}, p.clause.split(", ").map(s => el("span", {class: "pill a"}, s))),
      el("div", {style: "margin-top:14px"}, el("a", {href: "#/trace"}, "Open in Traceability")));
  }
  function table(base) {
    tableBody.replaceChildren(...(cond < 0 ? [] : base.points.map(p => el("tr", {}, el("td", {}, el("b", {}, p.label)), el("td", {class: "mono"}, f(p.v_eas_ms, 1)), el("td", {class: "mono"}, f(p.n, 3)),
      el("td", {}, p.kind === "gust" ? "Gust" : "Manoeuvre"), el("td", {}, p.governs ? "Yes" : "No"), el("td", {class: "mono"}, p.clause)))));
  }
  let chartSvg = null;
  const chartCard = el("div", {class: "card vn-chart"}), kpiRow = el("div", {class: "vn-kpis"}), tableBody = el("tbody");
  const seg = el("div", {class: "seg", role: "radiogroup", "aria-label": "Loading condition"});
  const segButtons = [...diagrams.map((g, i) => [i, cap(g.condition)]), ...(diagrams.length > 1 ? [[-1, "All"]] : [])].map(([i, label]) =>
    el("button", {role: "radio", "aria-checked": String(i === cond), onclick: () => { cond = i; selected = null; for (const b of segButtons) b.setAttribute("aria-checked", String(b.dataset.i === String(cond))); draw(); }, "data-i": i}, label));
  seg.append(...segButtons);
  const exportBtn = el("button", {onclick: async e => { try { await ALDER.chart.toPNG(chartSvg, "vn-" + (cond < 0 ? "all" : diagrams[cond].condition.replace(/\s+/g, "-")) + ".png"); } catch (err) { e.target.textContent = err.message; } }}, "Export PNG");
  const sub = `${d.aircraft.name} · ${d.clause_set}`;
  main.replaceChildren(
    el("div", {class: "vn-head"}, el("div", {class: "grow"}, el("h1", {tabindex: "-1", id: "h"}, "V-n diagram"), el("div", {class: "sub"}, sub)), seg, exportBtn),
    ...issues, kpiRow, chartCard,
    el("details", {class: "card"}, el("summary", {}, "Points as a table"),
      el("table", {style: "margin-top:8px"}, el("thead", {}, el("tr", {}, ["Point", "V (m/s EAS)", "n", "Kind", "On envelope", "Clause"].map(h => el("th", {scope: "col"}, h)))), tableBody)),
    el("details", {class: "card"}, el("summary", {}, "Assumptions (" + d.assumptions.length + ")"), el("ul", {class: "sub", style: "margin:8px 0 0 18px"}, d.assumptions.map(a => el("li", {}, a)))));
  draw();
}
})();
