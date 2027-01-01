"use strict";
// Dynamic gust and turbulence screen (mockup web-mockups/02-web-gust). Data: GET /api/gust
// (crates/alder-ui/src/api/gust.rs), the same numbers as `alder gust` and `alder turbulence`.
// The analyses take 10 to 30 s on the flexible example, so they run on demand, with elapsed time and
// a Stop button. Edit only this file (and tests/gust.rs, docs/src/ui/gust.md).
(() => {
const { el } = ALDER;
const CSS = `
.gu-ctl{display:flex;gap:18px;flex-wrap:wrap;align-items:flex-end}
.gu-grp{display:flex;flex-direction:column;gap:5px;border:0;padding:0;margin:0;min-width:0}
.gu-grp>legend,.gu-grp>span{font-size:11px;letter-spacing:.06em;text-transform:uppercase;color:var(--dim);font-weight:600;padding:0}
.gu-seg{display:inline-flex;border:1px solid var(--border);border-radius:6px;overflow:hidden}
.gu-seg button{border:0;border-radius:0;padding:6px 14px;color:var(--dim)}
.gu-seg button[aria-pressed=true]{background:var(--hover);color:var(--text)}
.gu-opts{display:flex;gap:14px;flex-wrap:wrap;align-items:center}
.gu-opts label{display:flex;gap:6px;align-items:center}
.gu-opts select{font:inherit;background:var(--card);color:var(--text);border:1px solid var(--border);border-radius:6px;padding:5px 8px}
.gu-opts .off{opacity:.45}
.gu-run{margin-left:auto;display:flex;gap:8px}
.gu-kpis{display:flex;gap:14px;flex-wrap:wrap}.gu-kpis .kpi{min-width:150px}.gu-kpis .kpi b{font-family:"JetBrains Mono","Cascadia Mono",ui-monospace,monospace}
.gu-cond{font-size:11px;letter-spacing:.07em;text-transform:uppercase;color:var(--dim);font-weight:600;padding:10px 10px 2px}
.gu-card{padding:4px 4px 10px;overflow-x:auto}
.gu-r{text-align:right}
.gu-card tr.crit td:first-child{box-shadow:inset 3px 0 var(--o)}
.gu-card tbody tr{cursor:default}
.gu-bar{height:6px;border-radius:3px;background:var(--hover);overflow:hidden;width:80px;display:inline-block;vertical-align:middle}
.gu-bar i{display:block;height:100%;background:var(--acc)}.gu-bar i.hot{background:var(--o)}
.gu-out{display:flex;flex-direction:column;gap:14px}
.gu-state{padding:30px 16px;text-align:center;color:var(--dim)}
.gu-note{color:var(--dim);font-size:12.5px;margin:4px 0}
.gu-corr{font-size:12px;color:var(--dim)}
`;
if (!document.getElementById("gu-css")) document.head.append(el("style", {id: "gu-css"}, CSS));

const num = (v, u) => {
  if (v == null || !isFinite(v)) return "-";
  const a = Math.abs(v), s = a !== 0 && (a >= 1e4 || a < 0.01) ? v.toExponential(3) : v.toFixed(a >= 100 ? 1 : 3);
  return u ? s + " " + u : s;
};
const mono = (t, c) => el("span", {class: "mono " + (c || "")}, t);
const NA = {kind: "gust", axis: "vertical", unsteady: true, correlated: false, discrete: false, lateralMode: "standard"};
const saved = () => { try { return Object.assign({}, NA, JSON.parse(sessionStorage.getItem("alder-gust-opts") || "{}")); } catch { return {...NA}; } };

function query(o) {
  const p = [`kind=${o.kind}`, `axis=${o.axis}`];
  if (!o.unsteady) p.push("quasi_steady=1");
  if (o.correlated && o.axis === "vertical") p.push("correlated=1");
  if (o.discrete && o.kind === "turbulence" && o.axis === "vertical") p.push("discrete=1");
  if (o.kind === "gust" && o.axis === "lateral" && o.lateralMode === "multi_axis") p.push("multi_axis=1");
  if (o.kind === "gust" && o.axis === "lateral" && o.lateralMode === "round_clock") p.push("round_clock=1");
  return "?" + p.join("&");
}

function ratioCell(r, hot) {
  if (r == null || !isFinite(r)) return el("td", {class: "gu-r"}, "-");
  return el("td", {class: "gu-r"}, el("span", {class: "gu-bar", "aria-hidden": "true"}, el("i", {class: hot ? "hot" : "", style: `width:${Math.min(100, Math.round(r / 2 * 100))}%`})), " ", mono(r.toFixed(2)));
}
function table(head, rows, rightFrom) {
  return el("table", {}, el("thead", {}, el("tr", {}, head.map((h, i) => el("th", {class: i >= rightFrom ? "gu-r" : ""}, h)))), el("tbody", {}, rows));
}
function group(rows) {
  const out = [];
  for (const r of rows) {
    const last = out[out.length - 1];
    if (last && last.condition === r.condition) last.items.push(r); else out.push({condition: r.condition, mass: r.mass_kg, source: r.modes_source, items: [r]});
  }
  return out;
}
function condCard(title, g, head, rowFn, rightFrom) {
  const rows = g.items.flatMap(rowFn);
  return el("section", {class: "card gu-card", "aria-label": `${title}: ${g.condition}`},
    el("div", {class: "gu-cond"}, `${g.condition} · ${Math.round(g.mass).toLocaleString("en")} kg` + (g.source ? ` · modes: ${g.source}` : "")),
    table(head, rows, rightFrom));
}
function maxBy(list, f) { let b = null; for (const x of list) if (f(x) != null && (b === null || f(x) > f(b))) b = x; return b; }

// Loads with each speed-control device extended (25.373(a)): increments, 1 g values and limit totals.
function deviceCards(list) {
  const groups = [];
  for (const r of list || []) {
    const title = `${r.speed_device} extended · ${r.condition}`;
    let g = groups.find(x => x.title === title);
    if (!g) groups.push(g = {title, mass: r.mass_kg, items: []});
    g.items.push(r);
  }
  return groups.map(g => el("section", {class: "card gu-card", "aria-label": `Speed-control device: ${g.title}`},
    el("div", {class: "gu-cond"}, `${g.title} · ${Math.round(g.mass).toLocaleString("en")} kg · 25.373(a), DD is the device's maximum speed`),
    table(["Point", "V EAS m/s", "Quantity", "Increment", "1 g", "1 g + incr.", "1 g − incr."],
      g.items.flatMap(p => p.channels.map(c => el("tr", {}, el("td", {}, p.point), el("td", {class: "mono gu-r"}, p.v_eas_ms.toFixed(1)), el("td", {}, c.quantity),
        ...[c.limit_increment, c.one_g, c.limit_positive, c.limit_negative].map(v => el("td", {class: "mono gu-r"}, num(v, v == null ? "" : c.unit)))))), 3)));
}

// Each builder returns {cards: [node], kpis: [[value, label]]}.
function vertGust(d) {
  const cards = [], kpis = [];
  const dyn = d.dynamic || [];
  const best = maxBy(dyn.flatMap(x => x.channels.map(c => ({...c, p: x}))), c => c.flexibility_ratio);
  kpis.push([String(d.rows.length), "design points"]);
  if (best) kpis.push([best.flexibility_ratio.toFixed(2) + "×", `largest flexible / rigid ratio (${best.quantity})`]);
  const top = maxBy(d.rows, r => r.n_up);
  if (top) kpis.push([top.n_up.toFixed(2) + " g", `highest n up (preliminary ${top.n_up_preliminary.toFixed(2)} g)`]);
  if (dyn.length) {
    const hot = best && best.flexibility_ratio;
    for (const g of group(dyn)) cards.push(condCard("Flexible response", g,
      ["Point", "V EAS m/s", "Quantity", "H ft", "Uds ft/s", "Flexible", "Rigid", "Ratio"],
      p => p.channels.map(c => el("tr", {class: hot && c.flexibility_ratio === hot && c.quantity === best.quantity ? "crit" : ""},
        el("td", {}, p.point), el("td", {class: "mono gu-r"}, p.v_eas_ms.toFixed(1)), el("td", {}, c.quantity), el("td", {class: "mono gu-r"}, c.critical_h_ft.toFixed(0)),
        el("td", {class: "mono gu-r"}, c.uds_fps.toFixed(1)), el("td", {class: "mono gu-r"}, num(c.limit_increment, c.unit)), el("td", {class: "mono gu-r"}, num(c.rigid_limit_increment, c.unit)),
        ratioCell(c.flexibility_ratio, hot && c.flexibility_ratio === hot))), 3));
  }
  cards.push(...deviceCards(d.speed_devices));
  for (const g of group(d.rows)) cards.push(condCard("Rigid heave, closed form", g,
    ["Point", "V EAS m/s", "Alt m", "Uref ft/s", "Fg", "H ft", "Uds ft/s", "Δn quasi-static", "Δn", "n up", "n down", "n prelim."],
    r => [el("tr", {}, el("td", {}, r.point), ...[r.v_eas_ms.toFixed(1), r.altitude_m.toFixed(0), r.uref_fps.toFixed(1), r.fg.toFixed(3), r.critical_h_ft.toFixed(1), r.uds_fps.toFixed(2), r.dn_quasi_static.toFixed(3), r.dn.toFixed(3), r.n_up.toFixed(3), r.n_down.toFixed(3), r.n_up_preliminary.toFixed(3)].map(t => el("td", {class: "mono gu-r"}, t)))], 1));
  if (d.options.correlated) cards.push(correlatedCard(dyn.flatMap(x => x.channels.map(c => [`${x.condition} ${x.point} · peak of ${c.quantity}`, c.correlated_loads.map(l => `${l.quantity} ${num(l.value)}`).join(", ")])), d.clause_set));
  if (d.options.correlated && !dyn.length) cards.push(el("div", {class: "banner w", role: "note"}, "No correlated loads: the project has no [[flexible]] modes, so there is no dynamic model. Add flexible modes on the Project screen or import them from a finite element run."));
  return {cards, kpis};
}
function correlatedCard(rows, clauseSet) {
  const ac = String(clauseSet).startsWith("CS") ? "AMC 25.341 para 5.c(2)" : "AC 25.341-1 6.3.2.3";
  return el("section", {class: "card"}, el("h3", {}, "Time-correlated loads (" + ac + ")"), el("p", {class: "gu-note"}, "Every quantity at the instant the named one peaks (up gust, increments over 1 g; the down gust changes every sign)."),
    el("table", {}, el("tbody", {}, rows.map(([a, b]) => el("tr", {}, el("td", {}, a), el("td", {class: "mono gu-corr"}, b))))));
}
function latGust(d) {
  // Round-the-clock has no rows of its own: one entry per design point and quantity.
  const points = d.rows.length || new Set((d.round_clock || []).map(m => m.condition + "|" + m.point)).size;
  const cards = [], kpis = [[String(points), "design points"]];
  const best = maxBy(d.rows.flatMap(x => x.channels.map(c => ({...c, p: x}))), c => c.quasi_steady_limit_increment ? c.limit_increment / c.quasi_steady_limit_increment : null);
  if (best) kpis.push([(best.limit_increment / best.quasi_steady_limit_increment).toFixed(2) + "×", `largest unsteady / quasi-steady ratio (${best.quantity})`]);
  for (const g of group(d.rows)) cards.push(condCard("Lateral gust", g, ["Point", "V EAS m/s", "Quantity", "H ft", "Uds ft/s", "Limit increment", "Quasi-steady", "Ratio"],
    p => p.channels.map(c => {
      const r = c.quasi_steady_limit_increment ? c.limit_increment / c.quasi_steady_limit_increment : null;
      return el("tr", {class: best && c === best ? "crit" : ""}, el("td", {}, p.point), el("td", {class: "mono gu-r"}, p.v_eas_ms.toFixed(1)), el("td", {}, c.quantity), el("td", {class: "mono gu-r"}, c.critical_h_ft.toFixed(0)),
        el("td", {class: "mono gu-r"}, c.uds_fps.toFixed(1)), el("td", {class: "mono gu-r"}, num(c.limit_increment, c.unit)), el("td", {class: "mono gu-r"}, num(c.quasi_steady_limit_increment, c.unit)), ratioCell(r, best && c === best));
    }), 3));
  if (d.multi_axis && d.multi_axis.length) cards.push(el("section", {class: "card gu-card", "aria-label": "Multi-axis gust"}, el("div", {class: "gu-cond"}, "Multi-axis gust, 25.341(c): 0.85 √(vertical² + lateral²)"),
    table(["Condition", "Point", "V EAS m/s", "Quantity", "Vertical", "Lateral", "Combined"], d.multi_axis.map(m => el("tr", {}, el("td", {}, m.condition), el("td", {}, m.point), el("td", {class: "mono gu-r"}, m.v_eas_ms.toFixed(1)), el("td", {}, m.quantity),
      el("td", {class: "mono gu-r"}, num(m.vertical_limit_increment, m.unit)), el("td", {class: "mono gu-r"}, num(m.lateral_limit_increment, m.unit)), el("td", {class: "mono gu-r"}, num(m.combined_limit_increment, m.unit)))), 2)));
  if (d.round_clock && d.round_clock.length) cards.push(el("section", {class: "card gu-card", "aria-label": "Round-the-clock gust"}, el("div", {class: "gu-cond"}, "Round-the-clock gust, 25.341(a): one gust at any angle"),
    table(["Condition", "Point", "V EAS m/s", "Quantity", "H ft", "Vertical", "Lateral", "Combined", "Angle °"], d.round_clock.map(m => el("tr", {}, el("td", {}, m.condition), el("td", {}, m.point), el("td", {class: "mono gu-r"}, m.v_eas_ms.toFixed(1)), el("td", {}, m.quantity), el("td", {class: "mono gu-r"}, m.critical_h_ft.toFixed(0)),
      el("td", {class: "mono gu-r"}, num(m.vertical_peak, m.unit)), el("td", {class: "mono gu-r"}, num(m.lateral_peak, m.unit)), el("td", {class: "mono gu-r"}, num(m.combined_limit_increment, m.unit)), el("td", {class: "mono gu-r"}, m.gust_angle_deg.toFixed(1)))), 2)));
  cards.push(...deviceCards(d.speed_devices));
  return {cards, kpis};
}
function turb(d) {
  const kpis = [[String(d.rows.length), "design points"]];
  const best = maxBy(d.rows.flatMap(x => x.channels.map(c => ({...c, p: x}))), c => c.flexibility_ratio);
  if (best) kpis.push([best.flexibility_ratio.toFixed(2) + "×", `largest flexible / rigid ratio (${best.quantity})`]);
  const gov = d.rows.flatMap(x => x.channels).filter(c => c.governing && /turbulence/.test(c.governing)).length;
  const all = d.rows.flatMap(x => x.channels).filter(c => c.governing).length;
  if (all) kpis.push([`${gov} of ${all}`, "quantities governed by turbulence, not the discrete gust"]);
  const cards = group(d.rows).map(g => condCard("Continuous turbulence", g,
    ["Point", "V EAS m/s", "Quantity", "Alt m", "Fg", "Uσ ft/s", "Ā per ft/s", "Limit increment", "Rigid", "Ratio"].concat(d.options.discrete ? ["Discrete", "Governs"] : []),
    p => p.channels.map(c => el("tr", {class: best && c === best ? "crit" : ""}, el("td", {}, p.point), el("td", {class: "mono gu-r"}, p.v_eas_ms.toFixed(1)), el("td", {}, c.quantity), el("td", {class: "mono gu-r"}, c.altitude_m.toFixed(0)),
      el("td", {class: "mono gu-r"}, c.fg.toFixed(3)), el("td", {class: "mono gu-r"}, c.u_sigma_fps_tas.toFixed(1)), el("td", {class: "mono gu-r"}, num(c.a_bar_per_fps)), el("td", {class: "mono gu-r"}, num(c.limit_increment, c.unit)),
      el("td", {class: "mono gu-r"}, num(c.rigid_limit_increment, c.unit)), ratioCell(c.flexibility_ratio, best && c === best),
      ...(d.options.discrete ? [el("td", {class: "mono gu-r"}, num(c.discrete_limit_increment, c.unit)), el("td", {}, c.governing ? (/turbulence/.test(c.governing) ? "turbulence" : "discrete gust") : "-")] : []))), 3));
  if (d.options.correlated) cards.push(correlatedCard(d.rows.flatMap(p => p.channels.map(c => [`${p.condition} ${p.point} · ${c.quantity} at limit`, c.correlated_loads.map((v, i) => `${p.channels[i].quantity} ${num(v)}`).join(", ")])), d.clause_set));
  cards.push(...deviceCards(d.speed_devices));
  return {cards, kpis};
}
function latTurb(d) {
  const kpis = [[String(d.turbulence.length), "design points"]];
  const cards = group(d.turbulence).map(g => condCard("Lateral continuous turbulence", g, ["Point", "V EAS m/s", "Quantity", "Alt m", "Fg", "Uσ ft/s", "Ā per ft/s", "Limit increment"],
    p => p.channels.map(c => el("tr", {}, el("td", {}, p.point), el("td", {class: "mono gu-r"}, p.v_eas_ms.toFixed(1)), el("td", {}, c.quantity), el("td", {class: "mono gu-r"}, c.altitude_m.toFixed(0)),
      el("td", {class: "mono gu-r"}, c.fg.toFixed(3)), el("td", {class: "mono gu-r"}, c.u_sigma_fps.toFixed(1)), el("td", {class: "mono gu-r"}, num(c.a_bar)), el("td", {class: "mono gu-r"}, num(c.limit_increment, c.unit)))), 3));
  cards.push(...deviceCards(d.speed_devices_turbulence));
  return {cards, kpis};
}
// Nacelle loads (25.341(c), 25.371): one table per loading condition and engine station; the governing value is bold.
const NAC = [["vertical_gust", "Vertical (a)", "vertical gust 25.341(a)"], ["lateral_gust", "Lateral (a)", "lateral gust 25.341(a)"], ["round_clock", "Any angle (c)(1)", "round-the-clock 25.341(c)(1)"],
  ["gust_pair", "Pair (c)(2)", "gust pair 25.341(c)(2)"], ["vertical_turbulence", "Vert. turb. (b)", "vertical turbulence 25.341(b)"], ["lateral_turbulence", "Lat. turb. (b)", "lateral turbulence 25.341(b)"]];
function nacelle(d) {
  const rows = d.nacelle || [], cards = [];
  const stations = new Set(rows.map(r => r.engines));
  const kpis = [[String(stations.size), stations.size === 1 ? "engine station" : "engine stations"]];
  const fz = maxBy(rows.filter(r => r.quantity === "Fz"), r => r.limit_increment);
  if (fz) kpis.push([num(fz.limit_increment, "N"), `largest vertical increment (${fz.governing})`]);
  const groups = [];
  for (const r of rows) {
    const title = `${r.condition} · ${r.engines}`;
    let g = groups.find(x => x.title === title);
    if (!g) groups.push(g = {title, mass: r.mass_kg, items: []});
    g.items.push(r);
  }
  const flexible = new Set(d.flexible_mounts || []);
  const mount = g => g.items[0].engines.split(", ").some(n => flexible.has(n)) ? "flexible mounts (mount_modes)" : "rigid mounts";
  for (const g of groups) cards.push(el("section", {class: "card gu-card", "aria-label": `Nacelle loads: ${g.title}`},
    el("div", {class: "gu-cond"}, `${g.title} · ${Math.round(g.mass).toLocaleString("en")} kg · ${mount(g)}`),
    table(["Load", "1 g", ...NAC.map(c => c[1]), "Limit min", "Limit max", "Governs"], g.items.map(r => el("tr", {},
      el("td", {}, `${r.quantity} (${r.unit})`), el("td", {class: "mono gu-r"}, num(r.one_g)),
      ...(r.computed
        ? [...NAC.map(([k, , name]) => el("td", {class: "mono gu-r"}, r.governing === name ? el("b", {}, num(r[k] && r[k].limit_increment)) : num(r[k] && r[k].limit_increment))),
          el("td", {class: "mono gu-r"}, num(r.limit_min)), el("td", {class: "mono gu-r"}, num(r.limit_max)), el("td", {class: "gu-r"}, r.limit_increment ? r.governing.replace(/ 25\.341.*/, "") : "-")]
        : [el("td", {colspan: "9"}, "Not computed: give inertia_kgm2 for this engine on the Project screen.")]))), 1),
    el("p", {class: "gu-note"}, "Nacelle centre of gravity, x aft, y right, z up. Columns are increments; limit = 1 g ± the bold value. Thrust, torque and nacelle air loads are not included.")));
  return {cards, kpis};
}
const BUILD = {gust: {vertical: vertGust, lateral: latGust}, turbulence: {vertical: turb, lateral: latTurb}, nacelle: {vertical: nacelle, lateral: nacelle}};

function results(d, secs, web) {
  const {cards, kpis} = BUILD[d.kind][d.axis](d);
  kpis.push([secs.toFixed(1) + " s", web ? "computed in this browser" : "computed on this computer"]);
  const notes = [
    ...(d.issues || []).map(i => el("div", {class: "banner " + (i.severity === "error" ? "e" : "w"), role: i.severity === "error" ? "alert" : "note"}, `${i.message} ${i.action || ""}`)),
    d.assumptions && d.assumptions.length ? el("details", {class: "card"}, el("summary", {}, `Assumptions and limits (${d.assumptions.length})`), el("ul", {class: "gu-note"}, d.assumptions.map(a => el("li", {}, a)))) : null,
  ];
  return [el("p", {class: "sub"}, `${d.clause_set || ""} · project ${d.project}`), el("div", {class: "gu-kpis"}, kpis.map(([v, l]) => el("div", {class: "kpi"}, el("b", {}, v), el("span", {}, l)))), ...cards, ...notes];
}

ALDER.register("gust", {
  title: "Gust and turbulence",
  async render(ctx) {
    ctx.side.replaceChildren();
    const o = saved();
    const h1 = el("h1", {tabindex: "-1", id: "h"}, "Dynamic gust and turbulence");
    const out = el("div", {class: "gu-out", "aria-live": "polite"});
    const seg = (key, items) => el("div", {class: "gu-seg", role: "group"}, items.map(([v, t]) => el("button", {type: "button", "aria-pressed": String(o[key] === v), onclick: () => { o[key] = v; draw(); }}, t)));
    const ctl = el("div", {class: "card"});
    let ctrl = null;
    function draw() {
      sessionStorage.setItem("alder-gust-opts", JSON.stringify(o));
      const v = o.axis === "vertical", g = o.kind === "gust";
      const lm = el("select", {id: "gu-lm", onchange: e => { o.lateralMode = e.target.value; draw(); }}, [["standard", "Standard lateral gust"], ["multi_axis", "Multi-axis 25.341(c)"], ["round_clock", "Round-the-clock"]].map(([k, t]) => el("option", {value: k, selected: o.lateralMode === k}, t)));
      const cb = (key, label, on) => el("label", {class: on ? "" : "off"}, el("input", {type: "checkbox", checked: !!o[key] && on, disabled: !on, onchange: e => { o[key] = e.target.checked; sessionStorage.setItem("alder-gust-opts", JSON.stringify(o)); }}), label);
      const run = el("button", {class: "primary", type: "button", id: "gu-run", onclick: go}, "Run analysis");
      ctl.replaceChildren(el("div", {class: "gu-ctl"},
        el("fieldset", {class: "gu-grp"}, el("legend", {}, "Method"), seg("kind", [["gust", "Discrete gust 25.341(a)"], ["turbulence", "Continuous turbulence 25.341(b)"], ["nacelle", "Nacelle loads 25.341(c)"]])),
        o.kind === "nacelle" ? null : el("fieldset", {class: "gu-grp"}, el("legend", {}, "Axis"), seg("axis", [["vertical", "Vertical"], ["lateral", "Lateral"]])),
        el("fieldset", {class: "gu-grp"}, el("legend", {}, "Options"), el("div", {class: "gu-opts"},
          cb("unsteady", "Unsteady lift", true), o.kind === "nacelle" ? null : cb("correlated", "Correlated loads", v), o.kind === "nacelle" ? null : cb("discrete", "Compare with discrete gust", !g && v),
          g && !v ? el("label", {for: "gu-lm"}, "Case ", lm) : null)),
        el("div", {class: "gu-run"}, run)),
        el("p", {class: "gu-note"}, o.kind === "nacelle" ? "Nacelle loads run both gust directions and turbulence, about two minutes on the example project. Nothing leaves this device." : "Heavy runs take about 10 to 30 seconds. Nothing leaves this device."));
      out.replaceChildren(el("div", {class: "gu-state", role: "status"}, ctrl ? "" : "Choose a method and press Run analysis. Nothing is computed until you do."));
    }
    async function go() {
      const opts = {...o};
      const run = document.getElementById("gu-run");
      run.disabled = true;
      // The choices stay as run until the answer is in: changing one would redraw without the Stop
      // button and then show these results under the other choice.
      const choices = ctl.querySelectorAll("fieldset");
      choices.forEach(f => { f.disabled = true; });
      ctrl = new AbortController();
      const t0 = performance.now();
      // The desktop app computes in the local server, which needs to be told to stop; a browser
      // abort only drops the answer. A reload or a closed tab stops the run too.
      const id = Date.now().toString(36) + Math.random().toString(36).slice(2, 10);
      const stopServer = () => { if (!ctx.state.web) fetch("api/stop", {method: "POST", keepalive: true, headers: {"X-Alder-Token": document.querySelector("meta[name=alder-token]").content}, body: JSON.stringify({run: id})}).catch(() => {}); };
      addEventListener("pagehide", stopServer);
      const stop = el("button", {type: "button", id: "gu-stop", onclick: () => { stopServer(); ctrl.abort(); }}, "Stop");
      const status = el("div", {class: "gu-state", role: "status"}, "Running the analysis…");
      const tick = setInterval(() => { status.firstChild.textContent = `Running the analysis… ${Math.round((performance.now() - t0) / 1000)} s`; }, 500);
      run.after(stop);
      out.replaceChildren(status);
      try {
        let status, j;
        if (ctx.state.web) {
          // Browser build: run in a dedicated worker, so Stop really ends the computation.
          const res = await new Promise((resolve, reject) => {
            const w = new Worker("gust-worker.js", {type: "module"});
            ctrl.signal.addEventListener("abort", () => { w.terminate(); reject(new DOMException("stopped", "AbortError")); });
            w.onmessage = m => { w.terminate(); resolve(m.data); };
            w.onerror = () => { w.terminate(); reject(new Error("The analysis worker failed to load. Reload the page and try again.")); };
            w.postMessage({url: "api/gust" + query(opts)});
          });
          status = res.status;
          j = JSON.parse(new TextDecoder().decode(res.body));
        } else {
          const r = await fetch("api/gust" + query(opts) + "&run=" + id, {signal: ctrl.signal});
          status = r.status;
          j = await r.json().catch(() => ({error: "The server sent an unreadable answer. Reload the page."}));
        }
        if (status !== 200) throw new Error(j.error || "Request failed.");
        out.replaceChildren(...results(j, (performance.now() - t0) / 1000, !!ctx.state.web));
      } catch (e) {
        out.replaceChildren(e.name === "AbortError"
          ? el("div", {class: "gu-state", role: "status"}, "Stopped. Press Run analysis to start again.")
          : el("div", {class: "banner e", role: "alert"}, "The analysis did not run. " + e.message));
      } finally {
        removeEventListener("pagehide", stopServer);
        clearInterval(tick); stop.remove(); run.disabled = false; ctrl = null;
        choices.forEach(f => { f.disabled = false; });
      }
    }
    ctx.main.replaceChildren(el("div", {}, h1, el("div", {class: "sub"}, "25.341: discrete gust (a) and continuous turbulence (b) on the flexible modal model of this project. Increments over 1 g or level flight.")), ctl, out);
    draw();
  },
});
})();
