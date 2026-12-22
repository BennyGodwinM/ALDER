"use strict";
// Weight and balance screen (mockup ui-mockups-avides/23-weight-balance). Data: GET /api/weight
// (crates/alder-ui/src/api/weight.rs), the same numbers as `alder wb`. Loadings are saved through
// the project editor API, so Undo covers them.
(() => {
const { el } = ALDER;
const CSS = `
.wb-head{display:flex;gap:10px;align-items:center;flex-wrap:wrap}
.wb-r{text-align:right}
.wb-card{overflow-x:auto}
.wb-chart{display:block;width:100%;max-height:46vh}
.wb-chart text{font-size:11px;fill:var(--dim)}
.wb-chart .pt{cursor:pointer}
.wb-out{display:flex;flex-direction:column;gap:14px}
.wb-carried td{cursor:default}
.wb-note{color:var(--dim);font-size:12.5px;margin:6px 0 0 18px}
.wb-form{display:grid;grid-template-columns:1fr 110px 60px;gap:6px 10px;align-items:center;margin:12px 0}
.wb-form input,.wb-name{background:transparent;color:var(--text);border:0;border-bottom:1px solid var(--border);font:inherit;padding:5px 2px;width:100%}
.wb-form input{text-align:right}
.wb-btns{display:flex;gap:8px;justify-content:flex-end;margin-top:14px}
.wb-dlg{margin:auto;width:460px;max-width:calc(100vw - 24px);max-height:calc(100vh - 24px)}
.wb-sel{background:var(--panel);color:var(--text);border:1px solid var(--border);border-radius:8px;padding:7px 10px;font:inherit}
`;
if (!document.getElementById("wb-css")) document.head.append(el("style", {id: "wb-css"}, CSS));

const NS = "http://www.w3.org/2000/svg";
function svg(tag, attrs, ...kids) {
  const n = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (k.startsWith("on")) n.addEventListener(k.slice(2), v); else n.setAttribute(k, v);
  }
  n.append(...kids.filter(k => k != null));
  return n;
}
const f0 = v => v == null ? "-" : v.toFixed(0);
const f1 = v => v == null ? "-" : v.toFixed(1);
const f3 = v => v == null ? "-" : v.toFixed(3);
const num = t => el("td", {class: "mono wb-r"}, t);
const th = (names, right) => el("thead", {}, el("tr", {}, names.map((h, i) => el("th", {class: right(i) ? "wb-r" : ""}, h))));

function box(kind, title, text, extra) {
  return el("div", {class: "card", role: kind === "error" ? "alert" : "status"}, el("b", {}, title), el("div", {class: "sub"}, text), extra);
}
function issues(list) {
  return (list || []).map(i => el("div", {class: "banner " + (i.severity === "error" ? "e" : "w"), role: i.severity === "error" ? "alert" : "note"},
    el("b", {}, (i.path ? i.path + ": " : "")), `${/[.!?]$/.test(i.message) || !i.action ? i.message : i.message + "."} ${i.action || ""}`));
}
const statusPill = r => {
  if (r.burn_status && r.burn_status !== r.status) return el("span", {class: "pill w"}, "burn " + r.burn_status);
  if (r.status === "no envelope") return el("span", {class: "pill"}, "no envelope");
  return el("span", {class: "pill " + (r.status === "within" ? "g" : "b")}, r.status);
};

function ticks(lo, hi, n) {
  const raw = (hi - lo) / n, mag = Math.pow(10, Math.floor(Math.log10(raw))), f = raw / mag;
  const step = mag * (f < 1.5 ? 1 : f < 3.5 ? 2 : f < 7.5 ? 5 : 10);
  const out = [];
  for (let v = Math.ceil(lo / step) * step; v <= hi + step * 1e-9; v += step) out.push(+v.toFixed(6));
  return out;
}
const span = values => {
  const lo = Math.min(...values), hi = Math.max(...values), p = 0.08 * Math.max(hi - lo, 1e-6);
  return [lo - p, hi + p];
};

function axes(W, H, xs, ys, xLabel, yLabel, label) {
  const L = 56, R = 14, T = 10, B = 38;
  const [x0, x1] = xs, [y0, y1] = ys;
  const px = x => L + (x - x0) / (x1 - x0) * (W - L - R);
  const py = y => H - B - (y - y0) / (y1 - y0) * (H - T - B);
  const root = svg("svg", {viewBox: `0 0 ${W} ${H}`, class: "wb-chart", role: "img", "aria-label": label});
  for (const x of ticks(x0, x1, 8)) root.append(svg("line", {x1: px(x), y1: T, x2: px(x), y2: H - B, stroke: "var(--border)"}), svg("text", {x: px(x), y: H - B + 16, "text-anchor": "middle"}, String(x)));
  for (const y of ticks(y0, y1, 6)) root.append(svg("line", {x1: L, y1: py(y), x2: W - R, y2: py(y), stroke: "var(--border)"}), svg("text", {x: L - 8, y: py(y) + 4, "text-anchor": "end"}, String(y)));
  root.append(svg("text", {x: (L + W - R) / 2, y: H - 4, "text-anchor": "middle"}, xLabel),
    svg("text", {transform: `translate(12 ${(T + H - B) / 2}) rotate(-90)`, "text-anchor": "middle"}, yLabel));
  return {root, px, py};
}

function lerp(pts, m) {
  if (m <= pts[0].mass_kg) return pts[0].x_m;
  for (let i = 1; i < pts.length; i++) {
    const a = pts[i - 1], b = pts[i];
    if (m <= b.mass_kg) return a.x_m + (m - a.mass_kg) / (b.mass_kg - a.mass_kg) * (b.x_m - a.x_m);
  }
  return pts[pts.length - 1].x_m;
}

function envelopeChart(d, sel, pick) {
  const cg = x => d.mac ? 100 * (x - d.mac.leading_edge_x_m) / d.mac.length_m : x;
  const e = d.envelope;
  let outline = [];
  if (e) {
    const ms = [...new Set([e.min_mass_kg, e.max_mass_kg, ...e.forward.map(p => p.mass_kg), ...e.aft.map(p => p.mass_kg)])]
      .filter(m => m >= e.min_mass_kg && m <= e.max_mass_kg).sort((a, b) => a - b);
    outline = [...ms.map(m => [cg(lerp(e.forward, m)), m]), ...[...ms].reverse().map(m => [cg(lerp(e.aft, m)), m])];
  }
  const xs = [...outline.map(p => p[0]), ...d.conditions.map(r => cg(r.cg_m[0]))];
  const ys = [...outline.map(p => p[1]), ...d.conditions.map(r => r.mass_kg)];
  for (const r of d.conditions) for (const p of r.fuel_burn) { xs.push(cg(p.x_m)); ys.push(p.mass_kg); }
  const {root, px, py} = axes(860, 340, span(xs), span(ys), d.mac ? "CG, % MAC" : "CG x, m", "Mass, kg", "Weight and centre of gravity envelope");
  if (outline.length) root.append(svg("polygon", {points: outline.map(p => `${px(p[0])},${py(p[1])}`).join(" "), fill: "var(--acc)", "fill-opacity": ".08", stroke: "var(--acc)", "stroke-width": 2}));
  let n = 0;
  const marks = [];
  d.conditions.forEach((r, i) => {
    const x = px(cg(r.cg_m[0])), y = py(r.mass_kg), bad = r.status !== "within" && r.status !== "no envelope";
    const title = svg("title", {}, `${r.name}: ${f0(r.mass_kg)} kg, ${d.mac ? f1(r.pct_mac) + " % MAC" : f3(r.cg_m[0]) + " m"}, ${r.status}`);
    const g = svg("g", {class: "pt", onclick: () => pick(i)});
    if (i === sel) g.append(svg("circle", {cx: x, cy: y, r: 13, fill: "none", stroke: "var(--text)", "stroke-width": 1.5}));
    if (r.source === "loading") {
      n += 1;
      if (r.fuel_burn.length > 1) root.append(svg("polyline", {points: r.fuel_burn.map(p => `${px(cg(p.x_m))},${py(p.mass_kg)}`).join(" "), fill: "none", stroke: "var(--dim)", "stroke-dasharray": "4 3"}));
      g.append(svg("circle", {cx: x, cy: y, r: 8, fill: bad ? "var(--bad)" : "var(--acc)"}),
        svg("text", {x, y: y + 3.5, "text-anchor": "middle", style: "fill:var(--bg);font-size:10px;font-weight:600"}, String(n)));
    } else if (r.source === "derived") {
      g.append(svg("circle", {cx: x, cy: y, r: 4, fill: "var(--card)", stroke: bad ? "var(--bad)" : "var(--dim)", "stroke-width": 1.5}));
    } else {
      g.append(svg("rect", {x: x - 4, y: y - 4, width: 8, height: 8, fill: bad ? "var(--bad)" : "var(--o)"}));
    }
    g.append(title);
    marks.push([r.source === "loading" ? 1 : 0, g]);
  });
  // Named loadings are drawn last so they sit on top.
  marks.sort((a, b) => a[0] - b[0]).forEach(m => root.append(m[1]));
  return root;
}

function bars(bins, xs, label, xLabel, yLabel) {
  const top = Math.max(...bins.map(b => b.v), 1);
  const {root, px, py} = axes(860, 260, xs, [0, top * 1.1], xLabel, yLabel, label);
  for (const b of bins) if (b.v > 0) root.append(svg("rect", {x: px(b.a) + 0.5, y: py(b.v), width: Math.max(px(b.b) - px(b.a) - 1, 1), height: py(0) - py(b.v), fill: "var(--acc)"}, svg("title", {}, `${f1(b.v)} ${yLabel}`)));
  return root;
}

function modal(title, body, buttons) {
  const opener = document.activeElement;
  const dlg = el("dialog", {"aria-labelledby": "wb-dt", class: "wb-dlg"}, el("h2", {id: "wb-dt"}, title), body, el("div", {class: "wb-btns"}, buttons));
  dlg.addEventListener("close", () => { dlg.remove(); if (opener && opener.isConnected) opener.focus(); });
  document.body.append(dlg);
  dlg.showModal();
  return dlg;
}

ALDER.register("weight", {
  title: "Weight and balance",
  async render(ctx) {
    ctx.side.replaceChildren();
    let d, view = "envelope", sel = 0, note = null;
    const sub = el("div", {class: "sub"}, "Loading conditions, CG envelope and inertias.");
    const tools = el("div", {class: "wb-head"});
    const head = el("div", {class: "wb-head"}, el("div", {class: "grow"}, el("h1", {tabindex: "-1", id: "h"}, "Weight and balance"), sub), tools);
    const out = el("div", {class: "wb-out", "aria-live": "polite"}, box("loading", "Computing weight and balance…", "Summing the items of every loading condition."));
    ctx.main.replaceChildren(head, out);

    async function load() {
      try { d = await ctx.get("api/weight"); }
      catch (e) { tools.replaceChildren(); return out.replaceChildren(box("error", "The weight and balance did not compute.", e.message)); }
      if (out.isConnected) paint();
    }
    // One change to the contract, then reload. Failures are shown above the results.
    async function change(run) {
      note = null;
      try { await run(); }
      catch (e) { note = e.message; }
      await load();
    }
    const set = (path, value) => ctx.post("api/project/set", {path, value});

    const file = el("input", {type: "file", accept: ".csv,text/csv", hidden: true, "aria-label": "Mass item CSV file"});
    file.addEventListener("change", () => {
      const f = file.files[0];
      file.value = "";
      if (!f) return;
      const yes = el("button", {type: "button", class: "primary"}, "Replace items");
      const no = el("button", {type: "button", autofocus: true}, "Cancel");
      const dlg = modal("Replace all mass items?", el("div", {class: "sub"}, `The ${d.items.length} items in the project are replaced by the rows of ${f.name}. ${d.loadings.length ? "Loadings name items, so a file that drops one of those names stops the calculation until you fix it or undo. " : ""}You can undo this.`), [no, yes]);
      no.addEventListener("click", () => dlg.close());
      yes.addEventListener("click", () => { dlg.close(); change(() => f.arrayBuffer().then(b => ctx.post("api/weight/items-csv", null, b, "items.csv"))); });
    });

    function editLoading(index) {
      const old = index == null ? null : d.loadings[index];
      const name = el("input", {class: "wb-name", id: "wb-name", value: old ? old.name : "", autofocus: true});
      const rows = d.items.filter(i => i.variable).map(item => {
        const fill = old && old.fill.find(x => x.item === item.name);
        const kg = fill ? (fill.mass_kg ?? (fill.fraction ?? 1) * item.mass_kg) : 0;
        const input = el("input", {type: "number", min: "0", max: String(item.mass_kg), step: "any", value: String(+kg.toFixed(3)), "aria-label": `${item.name}, kg carried`});
        const full = el("button", {type: "button", class: "link", onclick: () => { input.value = String(item.mass_kg); }}, "Full");
        return {item, input, cells: [el("span", {}, item.name, el("span", {class: "sub"}, ` of ${item.mass_kg} kg`)), input, full]};
      });
      const error = el("div", {class: "msg e", role: "alert"});
      const save = el("button", {type: "button", class: "primary"}, "Save loading");
      const cancel = el("button", {type: "button"}, "Cancel");
      const body = el("div", {}, el("label", {for: "wb-name", class: "sub"}, "Name"), name,
        rows.length ? el("div", {class: "wb-form"}, rows.flatMap(r => r.cells)) : el("div", {class: "sub", style: "margin:12px 0"}, "No item is marked variable, so every loading carries everything. Mark fuel and payload items as variable on the Project screen."),
        error);
      const dlg = modal(old ? "Edit loading" : "Add loading", body, [cancel, save]);
      cancel.addEventListener("click", () => dlg.close());
      save.addEventListener("click", () => {
        const title = name.value.trim();
        const low = title.toLowerCase();
        const fail = (msg, field) => { error.textContent = msg; field.focus(); };
        if (!title) return fail("Give the loading a name.", name);
        if (low === "full load" || /^(no |forward limit |aft limit )/.test(low)) return fail("ALDER uses that name for its own conditions. Choose another.", name);
        if (d.loadings.some((l, i) => i !== index && l.name === title)) return fail("Another loading has that name. Choose another.", name);
        const fill = [];
        for (const r of rows) {
          const v = Number(r.input.value);
          if (!(v >= 0 && v <= r.item.mass_kg)) return fail(`${r.item.name}: enter 0 to ${r.item.mass_kg} kg.`, r.input);
          if (v > 0) fill.push(v === r.item.mass_kg ? {item: r.item.name} : {item: r.item.name, mass_kg: v});
        }
        dlg.close();
        change(async () => {
          if (index == null && !d.loadings.length) await set(["mass", "loadings"], [{name: title, fill}]);
          else if (index == null) await set(["mass", "loadings", d.loadings.length], {name: title, fill});
          else {
            await set(["mass", "loadings", index, "name"], title);
            await set(["mass", "loadings", index, "fill"], fill);
          }
        });
      });
    }

    function side() {
      ctx.side.replaceChildren();
      const r = d.conditions && d.conditions[sel];
      if (!r || view === "items") return;
      const mine = d.loadings.findIndex(l => l.name === r.name);
      const kv = (k, v) => el("tr", {}, el("td", {}, k), num(v));
      ctx.side.append(el("h2", {}, r.name),
        el("div", {class: "sub"}, `${r.source} · ${f0(r.mass_kg)} kg · CG x ${f3(r.cg_m[0])} m${r.pct_mac == null ? "" : ` (${f1(r.pct_mac)} % MAC)`}`),
        el("div", {class: "sec-t"}, "Mass properties"),
        el("table", {class: "wb-carried"}, el("tbody", {}, kv("Zero fuel mass", f0(r.zero_fuel_kg) + " kg"), kv("CG y, z", `${f3(r.cg_m[1])}, ${f3(r.cg_m[2])} m`),
          kv("Ixx", f0(r.ixx_kgm2) + " kg m²"), kv("Iyy", f0(r.iyy_kgm2) + " kg m²"), kv("Izz", f0(r.izz_kgm2) + " kg m²"), kv("Ixz", f0(r.ixz_kgm2) + " kg m²"))),
        el("div", {class: "sec-t"}, "Variable items carried"),
        r.variable_load.length ? el("table", {class: "wb-carried"}, el("tbody", {}, r.variable_load.map(l => kv(l.item, f0(l.mass_kg) + " kg")))) : el("div", {class: "sub"}, "None."));
      if (r.source === "loading" && mine >= 0 && d.editable) {
        ctx.side.append(el("div", {class: "wb-head", style: "margin-top:10px"},
          el("button", {type: "button", onclick: () => editLoading(mine)}, "Edit loading"),
          el("button", {type: "button", onclick: () => change(() => ctx.post("api/project/remove", {path: ["mass", "loadings", mine]}))}, "Delete loading")));
      }
      if (d.unreached_limits.length) {
        ctx.side.append(el("div", {class: "sec-t"}, `Envelope limits not reached (${d.unreached_limits.length})`),
          ...d.unreached_limits.map(u => el("div", {class: "msg w"}, `${u.condition}: no loading of the items puts the CG on the limit (x ${f3(u.limit_x_m)} m); the nearest is x ${f3(u.achieved_x_m)} m.`)));
      }
    }

    function pick(i, focus) {
      sel = i;
      paint();
      if (focus) { const row = out.querySelector("tr.sel"); if (row) row.focus(); }
    }

    function envelopeView() {
      const rows = d.conditions.map((r, i) => el("tr", {class: i === sel ? "sel" : "", tabindex: "0", "aria-selected": String(i === sel),
        onclick: () => pick(i, true), onkeydown: e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); pick(i, true); } }},
        el("td", {}, r.name), el("td", {}, r.source), num(f0(r.mass_kg)), num(d.mac ? f1(r.pct_mac) : f3(r.cg_m[0])),
        num(f0(r.ixx_kgm2)), num(f0(r.iyy_kgm2)), num(f0(r.izz_kgm2)), el("td", {}, statusPill(r))));
      const none = d.envelope ? null : el("div", {class: "banner w", role: "note"}, "No weight and CG envelope, so nothing is checked against limits. Add mass.envelope on the ", el("a", {href: "#/project"}, "Project screen"), ".");
      return [none,
        el("div", {class: "card wb-card"}, envelopeChart(d, sel, i => pick(i)), el("div", {class: "sub"}, "Numbered: your loadings, dashed: fuel burn. Squares: envelope limit cases. Circles: derived combinations. Red: outside the envelope.")),
        el("div", {class: "card wb-card"}, el("table", {}, th(["Condition", "Source", "Mass kg", d.mac ? "% MAC" : "CG x m", "Ixx", "Iyy", "Izz", "Envelope"], i => i >= 2 && i <= 6), el("tbody", {}, rows)))];
    }

    function itemsView() {
      const spread = i => i.spanwise ? `along ${i.spanwise.surface}, η ${i.spanwise.eta_start} to ${i.spanwise.eta_end}` : i.lengthwise ? `x ${i.lengthwise.x_start_m} to ${i.lengthwise.x_end_m} m` : "point";
      const total = d.items.reduce((s, i) => s + i.mass_kg, 0);
      return [el("div", {class: "card wb-card"}, el("h3", {}, `${d.items.length} items, ${f0(total)} kg`),
        el("table", {}, th(["Item", "Group", "Mass kg", "x m", "y m", "z m", "Spread", "Variable"], i => i >= 2 && i <= 5),
          el("tbody", {}, d.items.map(i => el("tr", {}, el("td", {}, i.name), el("td", {}, i.group), num(f1(i.mass_kg)), num(f3(i.position_m[0])), num(f3(i.position_m[1])), num(f3(i.position_m[2])), el("td", {}, spread(i)), el("td", {}, i.variable ? "yes" : "no")))))),
        el("div", {class: "sub"}, "Edit single items on the ", el("a", {href: "#/project"}, "Project screen"), ", or replace the list with Import CSV. Columns: name, group, mass_kg, x_m, y_m, z_m and the optional ones in the guide.")];
    }

    function distributionView() {
      const r = d.conditions[sel];
      const wing = d.wing_distribution[sel], fus = d.fuselage_distribution[sel];
      const choose = el("select", {class: "wb-sel", "aria-label": "Loading condition", onchange: e => { sel = Number(e.target.value); paint(); out.querySelector("select").focus(); }},
        d.conditions.map((c, i) => el("option", {value: String(i)}, c.name)));
      choose.value = String(sel);
      const cards = [el("div", {}, choose)];
      if (wing) {
        const dy = wing.bins.length > 1 ? wing.bins[1].y_m - wing.bins[0].y_m : 1;
        cards.push(el("div", {class: "card wb-card"}, el("h3", {}, "Wing, one semi-span: spread mass"),
          bars(wing.bins.map(b => ({a: b.y_m - dy / 2, b: b.y_m + dy / 2, v: b.kg_per_m})), [0, wing.bins[wing.bins.length - 1].y_m + dy / 2], `Wing mass per metre, ${r.name}`, "Spanwise y, m", "kg/m"),
          wing.point_masses.length ? el("div", {class: "sub"}, "Point masses: " + wing.point_masses.map(p => `${p.item} ${f0(p.mass_kg)} kg at y ${p.y_m.toFixed(2)} m`).join("; ")) : null));
      }
      const bins = fus.bins.map(b => ({a: b.x_start_m, b: b.x_end_m, v: b.mass_kg}));
      cards.push(el("div", {class: "card wb-card"}, el("h3", {}, "Along the fuselage (items the wing does not carry)"),
        bars(bins, [bins[0].a, bins[bins.length - 1].b], `Fuselage mass by station, ${r.name}`, "Station x, m", "kg"),
        el("div", {class: "sub"}, `${f0(fus.wing_carried_kg)} kg is carried by the wing and reaches the fuselage at the wing root.`)));
      return cards;
    }

    function paint() {
      const undo = d.undo_depth > 0 ? el("button", {type: "button", onclick: () => change(() => ctx.post("api/project/undo", {}))}, "Undo") : null;
      if (d.state !== "ok") sub.textContent = "Loading conditions, CG envelope and inertias.";
      if (d.state === "empty") {
        tools.replaceChildren();
        return out.replaceChildren(box("empty", "No project is open.", "Open a project from the Welcome screen, then come back here.", el("a", {href: "#/welcome"}, "Go to Welcome")));
      }
      const failed = note ? el("div", {class: "banner e", role: "alert"}, note) : null;
      if (d.state === "invalid") {
        tools.replaceChildren(...[undo].filter(Boolean));
        ctx.side.replaceChildren();
        return out.replaceChildren(...[failed, box("error", "The project has errors, so no weight and balance was computed.", "Fix these on the Project screen or in the contract file, or undo the last change."), ...issues(d.issues)].filter(Boolean));
      }
      sel = Math.min(sel, d.conditions.length - 1);
      sub.textContent = `${d.conditions.length} loading conditions feed every load case.`;
      const seg = el("span", {class: "seg", role: "radiogroup", "aria-label": "View"}, [["envelope", "Envelope"], ["items", "Mass items"], ["distributions", "Distributions"]].map(([id, label]) =>
        el("button", {type: "button", role: "radio", "aria-checked": String(view === id), onclick: () => { view = id; paint(); tools.querySelector("[aria-checked=true]").focus(); }}, label)));
      tools.replaceChildren(...[seg, undo,
        d.editable ? el("button", {type: "button", onclick: () => file.click()}, "Import CSV") : null,
        d.editable ? el("button", {type: "button", class: "primary", onclick: () => editLoading(null)}, "Add loading") : null, file].filter(Boolean));
      const body = view === "items" ? itemsView() : view === "distributions" ? distributionView() : envelopeView();
      // Envelope notes that the side panel does not already list.
      const notes = d.issues.filter(i => i.path.startsWith("mass") || i.path.startsWith("aircraft"));
      out.replaceChildren(...[failed, ...body, ...issues(notes),
        el("details", {class: "card"}, el("summary", {}, `Assumptions and limits (${d.assumptions.length})`), el("ul", {class: "wb-note"}, d.assumptions.map(a => el("li", {}, a))))].filter(Boolean));
      side();
    }

    await load();
  },
});
})();
