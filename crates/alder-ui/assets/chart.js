"use strict";
// Shared inline-SVG chart helpers (no charting library). Loaded after shell.js; adds ALDER.chart.
// Usage: const c = ALDER.chart.create({xDomain:[0,100], yDomain:[-2,4], xLabel:"...", yLabel:"...", title:"..."});
//        c.line(points, {color:"var(--acc)", dash:"6 4"}); c.area(points); c.point(x, y, {label:"A"}); node = c.svg;
// Colours are CSS variables from shell.css, so charts follow the theme. ALDER.chart.toPNG(svg, name) exports.
(() => {
const NS = "http://www.w3.org/2000/svg";
function s(tag, attrs, ...kids) {
  const e = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs || {})) if (v != null && v !== false) e.setAttribute(k, v);
  for (const c of kids.flat()) if (c != null) e.append(c.nodeType ? c : document.createTextNode(String(c)));
  return e;
}
// Round tick values covering [lo, hi] with about `count` steps.
function ticks(lo, hi, count) {
  const span = hi - lo || 1, raw = span / Math.max(1, count || 6);
  const mag = Math.pow(10, Math.floor(Math.log10(raw))), r = raw / mag;
  const step = (r < 1.5 ? 1 : r < 3.5 ? 2 : r < 7.5 ? 5 : 10) * mag;
  const out = [];
  for (let v = Math.ceil(lo / step - 1e-9) * step; v <= hi + step * 1e-9; v += step) out.push(Math.abs(v) < step * 1e-9 ? 0 : +v.toPrecision(12));
  return out;
}
const fmt = v => String(+v.toPrecision(6));
// Extend [lo, hi] to round tick bounds.
function nice(lo, hi, count) {
  const t = ticks(lo, hi, count), step = t.length > 1 ? t[1] - t[0] : 1;
  return [Math.floor(lo / step - 1e-9) * step, Math.ceil(hi / step - 1e-9) * step];
}

function create(o) {
  const W = o.width || 960, H = o.height || 520, m = Object.assign({l: 56, r: 20, t: 18, b: 48}, o.margin);
  const [x0, x1] = o.xDomain, [y0, y1] = o.yDomain;
  const X = v => m.l + (v - x0) / (x1 - x0) * (W - m.l - m.r);
  const Y = v => H - m.b - (v - y0) / (y1 - y0) * (H - m.t - m.b);
  const svg = s("svg", {viewBox: `0 0 ${W} ${H}`, width: "100%", role: "img", "aria-label": o.title || "Chart", class: "alder-chart", style: "display:block;max-height:100%;font-family:inherit"});
  if (o.title) svg.append(s("title", {}, o.title));
  if (o.desc) svg.append(s("desc", {}, o.desc));
  const grid = s("g", {stroke: "var(--border)", "stroke-width": "1", opacity: ".7"}), axes = s("g", {fill: "var(--dim)", "font-size": "12"});
  for (const v of ticks(x0, x1, o.xTicks || 8)) {
    grid.append(s("line", {x1: X(v), x2: X(v), y1: Y(y0), y2: Y(y1)}));
    axes.append(s("text", {x: X(v), y: H - m.b + 18, "text-anchor": "middle"}, fmt(v)));
  }
  for (const v of ticks(y0, y1, o.yTicks || 8)) {
    grid.append(s("line", {x1: X(x0), x2: X(x1), y1: Y(v), y2: Y(v), "stroke-width": v === 0 ? 1.5 : 1}));
    axes.append(s("text", {x: m.l - 8, y: Y(v) + 4, "text-anchor": "end"}, fmt(v)));
  }
  if (o.xLabel) axes.append(s("text", {x: (m.l + W - m.r) / 2, y: H - 8, "text-anchor": "middle"}, o.xLabel));
  if (o.yLabel) axes.append(s("text", {transform: `translate(14 ${(m.t + H - m.b) / 2}) rotate(-90)`, "text-anchor": "middle"}, o.yLabel));
  const layer = s("g");
  svg.append(grid, axes, layer);
  const path = pts => pts.map((p, i) => (i ? "L" : "M") + X(p[0]).toFixed(2) + " " + Y(p[1]).toFixed(2)).join("");
  return {
    svg, x: X, y: Y, W, H,
    line(pts, a) { a = a || {}; const e = s("path", {d: path(pts), fill: "none", stroke: a.color || "var(--acc)", "stroke-width": a.width || 2, "stroke-dasharray": a.dash, "stroke-linejoin": "round"}); layer.append(e); return e; },
    area(pts, a) { a = a || {}; const e = s("path", {d: path(pts) + "Z", fill: a.color || "var(--acc)", "fill-opacity": a.opacity || .12, stroke: "none"}); layer.append(e); return e; },
    // A marker with an optional label. Returns the group; pass `onclick`/`focusable` for selectable points.
    point(x, y, a) {
      a = a || {};
      const g = s("g", {class: "pt", tabindex: a.focusable ? "0" : null, role: a.focusable ? "button" : null, "aria-label": a.aria || a.label, style: a.focusable ? "cursor:pointer" : null});
      if (a.focusable) g.append(s("circle", {cx: X(x), cy: Y(y), r: 14, fill: "transparent"}));
      g.append(s("circle", {cx: X(x), cy: Y(y), r: a.r || 5, fill: a.color || "var(--acc)", stroke: "var(--card)", "stroke-width": 1.5}));
      if (a.label) g.append(s("text", {x: X(x) + (a.dx == null ? 8 : a.dx), y: Y(y) + (a.dy == null ? -9 : a.dy), fill: "var(--text)", "font-size": "12", "font-weight": "600"}, a.label));
      if (a.onclick) { g.addEventListener("click", a.onclick); g.addEventListener("keydown", e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); a.onclick(e); } }); }
      layer.append(g); return g;
    },
    text(x, y, str, a) { a = a || {}; const e = s("text", {x: X(x), y: Y(y), fill: a.color || "var(--dim)", "font-size": a.size || 12, "text-anchor": a.anchor}, str); layer.append(e); return e; },
    clear() { layer.replaceChildren(); },
  };
}

// Save the chart as a PNG. CSS variables are resolved to the current theme's colours first.
async function toPNG(svg, name, scale) {
  const cs = getComputedStyle(document.documentElement), clone = svg.cloneNode(true);
  const resolve = v => v.replace(/var\((--[\w-]+)\)/g, (_, n) => cs.getPropertyValue(n).trim() || "#888");
  for (const e of [clone, ...clone.querySelectorAll("*")]) for (const a of [...e.attributes]) if (a.value.includes("var(")) e.setAttribute(a.name, resolve(a.value));
  const vb = svg.viewBox.baseVal, k = scale || 2;
  clone.setAttribute("xmlns", NS); clone.setAttribute("width", vb.width); clone.setAttribute("height", vb.height);
  const bg = s("rect", {x: 0, y: 0, width: vb.width, height: vb.height, fill: cs.getPropertyValue("--card").trim() || "#fff"});
  clone.insertBefore(bg, clone.firstChild);
  // A data: URL: the app's Content-Security-Policy refuses blob: images.
  const url = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(new XMLSerializer().serializeToString(clone));
  const img = new Image();
  await new Promise((ok, bad) => { img.onload = ok; img.onerror = () => bad(new Error("Could not draw the chart.")); img.src = url; });
  const cv = document.createElement("canvas"); cv.width = vb.width * k; cv.height = vb.height * k;
  const ctx = cv.getContext("2d"); ctx.scale(k, k); ctx.drawImage(img, 0, 0);
  const a = document.createElement("a"); a.href = cv.toDataURL("image/png"); a.download = name || "chart.png"; a.click();
}

ALDER.chart = {create, ticks, nice, toPNG, svg: s};
})();
