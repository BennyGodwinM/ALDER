"use strict";
// Project editor screen (mockups 01, 17, 10). The form is generated from the contract's JSON Schema, so every
// contract field is editable and new schema fields appear without a code change. Data: /api/project (GET),
// /api/project/set|remove|undo (POST) in crates/alder-ui/src/api/project.rs. CSS classes are prefixed "pj-".
(() => {
const { el } = ALDER;

const SECTIONS = [
  ["identity", "Identity", ["aircraft", "frame", "provenance"]],
  ["mass", "Mass & CG", ["mass"]],
  ["geometry", "Geometry", ["surfaces", "fuselage", "structure", "wing_box"]],
  ["aero", "Aero", ["aero", "rudder", "aileron", "control_surfaces", "directional", "longitudinal"]],
  ["power", "Powerplant", ["propulsion", "gear"]],
  ["limits", "Limits & speeds", ["speeds"]],
  ["cases", "Load cases", ["angular_conditions", "flexible", "plugins"]],
];
const UNITS = [["_kgm2", "kg m²"], ["_kg", "kg"], ["_ms", "m/s"], ["_m2", "m²"], ["_m", "m"], ["_deg", "°"], ["_rad", "rad"], ["_n", "N"],
  ["_w", "W"], ["_rpm", "rpm"], ["_per_rad", "1/rad"], ["_nm", "N m"], ["_pa", "Pa"], ["_s", "s"], ["_hz", "Hz"]];

const CSS = `
.pj-wrap{display:flex;gap:14px;min-height:0;align-items:flex-start}
.pj-nav{width:190px;flex:none;display:flex;flex-direction:column;gap:2px}
.pj-nav button{text-align:left;border:0;background:transparent;color:var(--dim);padding:8px 12px;border-radius:8px;font:inherit;cursor:pointer;display:flex;justify-content:space-between;gap:8px}
.pj-nav button:hover{background:var(--hover);color:var(--text)}
.pj-nav button[aria-current=true]{background:var(--hover);color:var(--text)}
.pj-nav .pill{font-size:10.5px}.pj-nav .pill[hidden]{display:none}.pj-tbl details summary{cursor:pointer;color:var(--acc);font-size:12px;padding:6px 4px}.pj-tbl details{min-width:260px}.sr{position:absolute;left:-9999px}
.pj-body{flex:1;min-width:0;display:flex;flex-direction:column;gap:14px}
.pj-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(240px,1fr));gap:2px 22px}
.pj-grid .field{margin-bottom:8px}
.pj-hint{font-size:11.5px;color:var(--dim);margin-top:2px}
.pj-field label .req{color:var(--acc)}
.pj-field select,.pj-field textarea{flex:1;background:transparent;border:0;color:var(--text);padding:7px 2px;font:inherit}
.pj-field select option{background:var(--card)}
.pj-vec{display:flex;gap:6px;flex:1}.pj-vec input{width:0;min-width:40px}
.pj-tbl{overflow-x:auto}
.pj-tbl table{border-collapse:collapse;width:100%}
.pj-tbl th{font-size:11px;letter-spacing:.05em;text-transform:uppercase;color:var(--dim);text-align:left;padding:6px 8px;white-space:nowrap;font-weight:600}
.pj-tbl td{padding:2px 4px;border-top:1px solid var(--border);vertical-align:top}
.pj-tbl td input,.pj-tbl td select{width:100%;min-width:56px;background:transparent;border:0;border-bottom:1px solid transparent;color:var(--text);padding:6px 4px;font:inherit}
.pj-tbl td input:focus-visible,.pj-tbl td select:focus-visible{outline:none;border-bottom-color:var(--acc)}
.pj-tbl td.err input{border-bottom-color:var(--bad)}
.pj-tbl td:first-child input{min-width:150px}.pj-tbl td select{min-width:110px}.pj-tbl td .msg{display:none}
.pj-more{grid-column:1/-1;margin:2px 0 8px}.pj-more>summary{cursor:pointer;color:var(--acc);font-size:12.5px;padding:4px 0}
@media (max-width:1200px){.pj-wrap{flex-direction:column}.pj-nav{width:auto;flex-direction:row;overflow-x:auto;gap:6px;padding-bottom:4px}.pj-nav button{white-space:nowrap;border:1px solid var(--border);border-radius:999px;padding:6px 14px}.pj-nav button[aria-current=true]{border-color:var(--acc);color:var(--acc)}.pj-body{width:100%}}
.pj-sub{border:1px solid var(--border);border-radius:8px;padding:10px 12px;margin:8px 0}
.pj-sub>summary,.pj-sub>.pj-subt{cursor:pointer;font-weight:600;font-size:12.5px;display:flex;gap:10px;align-items:center}
.pj-actions{display:flex;gap:8px;align-items:center}
.pj-issue{display:block;width:100%;text-align:left;background:transparent;border:0;border-bottom:1px solid var(--border);color:var(--text);padding:8px 0;font:inherit;cursor:pointer}
.pj-issue b{margin-left:6px}
.pj-issue .msg{display:block;color:var(--dim)}
.pj-save{font-size:12px;color:var(--dim)}
button.pj-danger{color:var(--bad)}
`;

let S = null;          // {file, editable, contract, schema, issues, undo_depth}
let section = "identity";
let cx = null;         // render context
const fields = new Map(); // issue path -> [{wrap, msg}]
let status = "";

// ---------- schema helpers ----------
const defs = () => S.schema.$defs || {};
function resolve(n) {
  let out = {...n};
  for (let i = 0; i < 6 && out.$ref; i++) {
    const t = defs()[out.$ref.replace("#/$defs/", "")] || {};
    const {$ref, ...rest} = out;
    out = {...t, ...rest};
  }
  if (out.anyOf || out.oneOf) {
    const alts = (out.anyOf || out.oneOf);
    const nonNull = alts.filter(a => a.type !== "null");
    if (out.oneOf && alts.every(a => a.const !== undefined || a.enum)) {
      out = {...out, enum: alts.flatMap(a => a.enum || [a.const]), type: "string"};
    } else if (nonNull.length === 1) {
      out = {...resolve(nonNull[0]), description: out.description || nonNull[0].description, nullable: true, default: out.default};
    }
  }
  if (Array.isArray(out.type)) {
    const t = out.type.filter(x => x !== "null");
    out = {...out, nullable: out.type.includes("null"), type: t.length === 1 ? t[0] : t};
  }
  return out;
}
const isScalar = n => ["number", "integer", "string", "boolean"].includes(n.type) || !!n.enum;
const isVec = n => n.type === "array" && n.items && isScalar(resolve(n.items));
const isRows = n => n.type === "array" && n.items && resolve(n.items).type === "object";
const isObj = n => n.type === "object" && n.properties;
function unitOf(name) { const u = UNITS.find(([s]) => name.endsWith(s)); return u ? u[1] : ""; }
function labelOf(name) { return name.replace(/_(kgm2|kg|ms|m2|m|deg|rad|n|w|rpm|per_rad|nm|pa|s|hz)$/, "").replace(/_/g, " ").replace(/^./, c => c.toUpperCase()); }
// Required fields first, name or id before everything, the rest in schema order.
function ordered(n) {
  const req = new Set(n.required || []);
  const rank = ([k]) => (k === "name" || k === "id" ? 0 : req.has(k) ? 1 : 2);
  return Object.entries(n.properties).sort((a, b) => rank(a) - rank(b));
}
function blank(n) {
  n = resolve(n);
  if (n.default !== undefined && n.default !== null) return n.default;
  if (n.enum) return n.enum[0];
  if (n.type === "number" || n.type === "integer") return 0;
  if (n.type === "boolean") return false;
  if (n.type === "string") return "";
  if (n.type === "array") return Array.from({length: n.minItems || 0}, () => blank(n.items));
  if (n.type === "object") { const o = {}; for (const k of n.required || []) o[k] = blank(n.properties[k]); return o; }
  return null;
}
const sent = t => (/[.!?]$/.test(t) ? t : t + ".").replace(/^./, c => c.toUpperCase());
const ptxt = p => p.reduce((a, s) => typeof s === "number" ? a + "[" + s + "]" : (a ? a + "." + s : s), "");

// ---------- server ----------
async function apply(op, body) {
  status = "Saving…"; paintStatus();
  try {
    const r = await ALDER.post("api/project/" + op, body);
    S.contract = r.contract; S.issues = r.issues; S.undo_depth = r.undo_depth;
    status = "Saved · autosave on";
    return true;
  } catch (e) { status = ""; paintStatus(); return e.message; }
  finally { paintStatus(); }
}
const getAt = (o, path) => path.reduce((a, s) => a == null ? a : a[s], o);

// ---------- field rendering ----------
let uid = 0;
function register(pathStr, wrap, msg) { (fields.get(pathStr) || fields.set(pathStr, []).get(pathStr)).push({wrap, msg}); }
function paintIssues() {
  for (const [p, list] of fields) {
    const is = S.issues.filter(i => i.path === p);
    for (const {wrap, msg} of list) {
      if (msg.dataset.local) continue;
      wrap.classList.toggle("err", is.some(i => i.severity === "error"));
      msg.className = "msg " + (is.some(i => i.severity === "error") ? "e" : "w");
      msg.textContent = is.map(i => sent(i.message) + " " + sent(i.action)).join(" ");
      if (wrap.tagName === "TD") wrap.title = msg.textContent; // table cells: text in the tooltip and the Validation panel
    }
  }
  paintSide(); paintNav();
}
function paintStatus() {
  const s = document.getElementById("pj-save"); if (s) s.textContent = status;
  const u = document.getElementById("pj-undo"); if (u) u.disabled = !S.editable || !S.undo_depth;
}

// A scalar editor; returns {input, read}. `req` = required (cannot be cleared).
function scalarInput(n, value, id, onCommit, req) {
  const ph = n.default != null ? "default " + n.default : (n.nullable ? "not set" : "");
  if (n.enum) {
    const sel = el("select", {id, "aria-label": id},
      !req && el("option", {value: ""}, "(not set)"), n.enum.map(v => el("option", {value: v}, v.replace(/_/g, " "))));
    sel.value = value ?? "";
    sel.addEventListener("change", () => onCommit(sel.value === "" ? null : sel.value, sel));
    return sel;
  }
  if (n.type === "boolean") {
    const c = el("input", {id, type: "checkbox"}); c.checked = !!value;
    c.addEventListener("change", () => onCommit(c.checked, c));
    return c;
  }
  const num = n.type === "number" || n.type === "integer";
  const inp = el("input", {id, type: "text", inputmode: num ? "decimal" : "text", value: value ?? "", placeholder: ph, autocomplete: "off", spellcheck: "false", class: num ? "mono" : ""});
  const go = () => {
    const t = inp.value.trim();
    if (t === "") return onCommit(null, inp);
    if (!num) return onCommit(t, inp);
    const v = Number(t);
    if (!Number.isFinite(v)) return onCommit(undefined, inp, "Enter a number, for example 12.5.");
    if (n.type === "integer" && !Number.isInteger(v)) return onCommit(undefined, inp, "Enter a whole number.");
    onCommit(v, inp);
  };
  inp.addEventListener("change", go);
  inp.addEventListener("keydown", e => { if (e.key === "Enter") go(); });
  return inp;
}

// Commit helper shared by every editor: path = array of segments, required = may not be removed.
function committer(path, n, req, wrap, msg) {
  const ps = ptxt(path);
  return async (v, input, bad) => {
    delete msg.dataset.local;
    const fail = t => { msg.dataset.local = "1"; wrap.classList.add("err"); msg.className = "msg e"; msg.textContent = t; input.focus(); };
    if (!S.editable) return fail("This contract is a JSON file. Convert it to TOML to edit it here.");
    if (bad) return fail(bad);
    if (v === null && req) return fail("This value is required. Enter a value.");
    const r = v === null ? await apply("remove", {path}) : await apply("set", {path, value: v});
    if (r !== true) return fail(r);
    wrap.classList.remove("err"); msg.textContent = ""; msg.className = "msg";
    paintIssues();
  };
}

function field(path, name, node, req, parentVal) {
  const n = resolve(node), ps = ptxt(path), id = "pj-f" + (++uid);
  const val = getAt(S.contract, path);
  const unit = unitOf(name);
  const msg = el("div", {class: "msg", id: id + "-m", role: "status"});
  const wrap = el("div", {class: "field pj-field"});
  const label = el("label", {for: id}, labelOf(name), unit ? " (" + unit + ")" : "", req ? el("span", {class: "req", "aria-hidden": "true"}, " *") : null);
  const commit = committer(path, n, req, wrap, msg);
  let control;
  if (n.type === "array" && isVec(n)) {
    const a = Array.isArray(val) ? val : [];
    const len = n.maxItems || Math.max(a.length, 3), kids = [];
    control = el("div", {class: "pj-vec"});
    const read = () => kids.map(k => k.value.trim());
    for (let i = 0; i < len; i++) {
      const k = el("input", {type: "text", inputmode: "decimal", class: "mono", value: a[i] ?? "", "aria-label": labelOf(name) + " " + "xyz"[i], autocomplete: "off"});
      k.addEventListener("change", () => {
        const t = read();
        if (t.every(x => x === "")) return commit(null, k);
        const nums = t.map(Number);
        if (t.some(x => x === "") || nums.some(x => !Number.isFinite(x))) return commit(undefined, k, "Enter all " + len + " numbers.");
        commit(nums, k);
      });
      kids.push(k); control.append(k);
    }
    control.firstChild.id = id;
  } else control = scalarInput(n, val, id, commit, req);
  const line = n.type === "boolean" ? el("div", {class: "line", style: "border:0"}, control) : el("div", {class: "line"}, control, unit && !isVec(n) ? el("small", {class: "sub"}, unit) : null);
  const hint = n.description ? el("div", {class: "pj-hint"}, n.description.split("\n")[0].slice(0, 160)) : null;
  control.setAttribute("aria-describedby", id + "-m");
  wrap.append(...[label, line, msg, hint].filter(Boolean));
  register(ps, wrap, msg);
  return wrap;
}

function objectFields(path, node, scope) {
  const n = resolve(node), req = new Set(n.required || []);
  const grid = el("div", {class: "pj-grid"}), subs = [], unset = [];
  for (const [k, raw] of ordered(n)) {
    const c = resolve(raw), p = [...path, k];
    if (isScalar(c) || isVec(c)) {
      // Optional values that are not set are tucked into one disclosure to keep the form short.
      if (!req.has(k) && getAt(S.contract, p) == null && !c.default) unset.push(field(p, k, raw, false));
      else grid.append(field(p, k, raw, req.has(k)));
    }
    else subs.push(complex(p, k, raw, req.has(k)));
  }
  if (unset.length) {
    const d = el("details", {class: "pj-more"}, el("summary", {}, unset.length + " optional field" + (unset.length > 1 ? "s" : "") + " not set"), el("div", {class: "pj-grid"}, ...unset));
    grid.append(d);
  }
  return [grid, ...subs];
}

// Nested object or array of rows
function complex(path, name, node, req) {
  const n = resolve(node), val = getAt(S.contract, path);
  if (isRows(n)) return rows(path, name, n, val || []);
  if (isObj(n)) {
    if (val == null) {
      return el("div", {class: "pj-sub"}, el("div", {class: "pj-subt"}, labelOf(name), el("span", {class: "sub"}, "not set"),
        el("button", {type: "button", onclick: async () => { const r = await apply("set", {path, value: blank(n)}); if (r === true) rerender(); else toast(r); }}, "Add " + labelOf(name).toLowerCase())));
    }
    const d = el("details", {class: "pj-sub", open: true}, el("summary", {}, labelOf(name),
      !req && el("button", {type: "button", class: "pj-danger", onclick: async e => { e.preventDefault(); if (!confirm("Remove " + labelOf(name) + " from the contract? You can undo this.")) return; const r = await apply("remove", {path}); if (r === true) rerender(); else toast(r); }}, "Remove")),
      ...objectFields(path, n));
    return d;
  }
  if (n.type === "array") return el("div", {class: "pj-sub sub"}, labelOf(name) + ": this list has no editor yet. Edit it in the contract file.");
  return el("div", {class: "pj-sub sub"}, labelOf(name) + ": edit this value in the contract file.");
}

function rows(path, name, n, list) {
  const item = resolve(n.items);
  const all = ordered(item);
  const simple = c => { const r = resolve(c); return isScalar(r) || isVec(r); };
  const cols = all.filter(([, c]) => simple(c));
  const extra = all.filter(([, c]) => !simple(c));
  const flat = cols.length >= 2 && cols.length <= 12;
  const req = new Set(item.required || []);
  const card = el("div", {class: "card"});
  const add = el("button", {type: "button", onclick: async () => { const r = await apply("set", {path: [...path, list.length], value: blank(item)}); if (r === true) rerender(); else toast(r); }}, "Add " + (labelOf(name).toLowerCase().replace(/s$/, "")));
  card.append(el("h3", {}, labelOf(name), el("span", {}, el("span", {class: "pill"}, list.length), " ", add)));
  if (!list.length) { card.append(el("div", {class: "state"}, "No " + labelOf(name).toLowerCase() + " yet. Choose “" + add.textContent + "”.")); return card; }
  const del = i => el("button", {type: "button", class: "pj-danger", "aria-label": "Remove row " + (i + 1), onclick: async () => {
    if (!confirm("Remove row " + (i + 1) + " of " + labelOf(name).toLowerCase() + "? You can undo this.")) return;
    const r = await apply("remove", {path: [...path, i]}); if (r === true) rerender(); else toast(r); }}, "Remove");
  if (flat) {
    const head = el("tr", {}, cols.map(([k]) => el("th", {scope: "col"}, labelOf(k), unitOf(k) ? " (" + unitOf(k) + ")" : "")), extra.length ? el("th", {scope: "col"}, "More") : null, el("th", {}, el("span", {class: "sr"}, "Row actions")));
    const body = list.map((_, i) => el("tr", {}, cols.map(([k, c]) => {
      const p = [...path, i, k], id = "pj-f" + (++uid), msg = el("div", {class: "msg", role: "status"});
      const td = el("td", {});
      const cn = resolve(c), v = getAt(S.contract, p), commit = committer(p, cn, req.has(k), td, msg);
      let ctl;
      if (isVec(cn)) {
        const kids = []; ctl = el("div", {class: "pj-vec"});
        for (let j = 0; j < (cn.maxItems || 3); j++) {
          const kk = el("input", {type: "text", inputmode: "decimal", class: "mono", value: (v || [])[j] ?? "", "aria-label": labelOf(k) + " " + "xyz"[j] + ", row " + (i + 1)});
          kk.addEventListener("change", () => { const t = kids.map(x => x.value.trim()), nn = t.map(Number); if (t.some(x => x === "") || nn.some(x => !Number.isFinite(x))) return commit(undefined, kk, "Enter all numbers."); commit(nn, kk); });
          kids.push(kk); ctl.append(kk);
        }
      } else { ctl = scalarInput(cn, v, id, commit, req.has(k)); ctl.setAttribute("aria-label", labelOf(k) + ", row " + (i + 1)); }
      td.append(ctl, msg); register(ptxt(p), td, msg);
      return td;
    }), extra.length ? el("td", {}, el("details", {}, el("summary", {}, extra.map(([k]) => labelOf(k)).join(", ")),
      ...objectFields([...path, i], {...item, properties: Object.fromEntries(extra), required: []}))) : null, el("td", {}, del(i))));
    card.append(el("div", {class: "pj-tbl"}, el("table", {}, el("thead", {}, head), el("tbody", {}, body))));
  } else {
    list.forEach((row, i) => {
      const title = (row && (row.name || row.id)) || labelOf(name) + " " + (i + 1);
      card.append(el("details", {class: "pj-sub", open: list.length <= 3}, el("summary", {}, title, del(i)), ...objectFields([...path, i], item)));
    });
  }
  return card;
}

// ---------- side + nav ----------
function sectionKeys(id) { return SECTIONS.find(s => s[0] === id)[2]; }
function issueSection(i) {
  const k = i.path.split(/[.[]/)[0];
  const s = SECTIONS.find(x => x[2].includes(k)); return s ? s[0] : null;
}
function paintNav() {
  const nav = document.getElementById("pj-nav"); if (!nav) return;
  for (const b of nav.querySelectorAll("button")) {
    const n = S.issues.filter(i => i.severity === "error" && issueSection(i) === b.dataset.id).length;
    const p = b.querySelector(".pill");
    if (p) { p.textContent = n || ""; p.hidden = !n; }
  }
}
function paintSide() {
  const side = cx.side; side.replaceChildren();
  const errs = S.issues.filter(i => i.severity === "error"), warns = S.issues.filter(i => i.severity !== "error");
  const card = el("div", {class: "card"}, el("h3", {}, "Validation",
    el("span", {class: "pill " + (errs.length ? "b" : warns.length ? "w" : "g")}, errs.length ? errs.length + " error" + (errs.length > 1 ? "s" : "") : warns.length ? warns.length + " warning" + (warns.length > 1 ? "s" : "") : "ok")));
  if (!S.issues.length) card.append(el("div", {class: "sub"}, "The contract passes every check."));
  for (const i of [...errs, ...warns]) {
    card.append(el("button", {type: "button", class: "pj-issue", onclick: () => jump(i)},
      el("span", {class: "pill " + (i.severity === "error" ? "b" : "w")}, i.severity), el("b", {class: "mono"}, i.path),
      el("span", {class: "msg"}, sent(i.message) + " " + sent(i.action))));
  }
  side.append(card);
  const a = S.contract.aircraft;
  side.append(el("div", {class: "card", style: "margin-top:14px"}, el("h3", {}, "Contract source"),
    el("div", {class: "sub"}, "Edited directly in " + S.file + ". Changes are written to the file as you leave each field."),
    el("div", {class: "mono sub", style: "margin-top:8px;line-height:1.7"}, "schema_version = " + S.contract.schema_version, el("br"), "aircraft.mtow_kg = " + a.mtow_kg,
      el("br"), "provenance entries = " + (S.contract.provenance || []).length)));
}
function jump(i) {
  const s = issueSection(i);
  if (s && s !== section) { section = s; rerender(); }
  const f = fields.get(i.path);
  const t = f && f[0].wrap.querySelector("input,select");
  for (let d = t && t.closest("details"); d; d = d.parentElement && d.parentElement.closest("details")) d.open = true;
  if (t) { t.scrollIntoView({block: "center"}); t.focus(); }
}
function toast(m) { cx.main.prepend(el("div", {class: "banner e", role: "alert"}, m)); }

// ---------- screen ----------
function header() {
  const bar = el("div", {class: "row", style: "align-items:flex-end"},
    el("div", {class: "grow"}, el("h1", {tabindex: "-1", id: "h"}, "Project editor · " + SECTIONS.find(s => s[0] === section)[1]),
      el("div", {class: "sub"}, "Edit the contract directly. Every field is checked when you leave it. ", el("span", {id: "pj-save", class: "pj-save", role: "status"}, status))),
    el("div", {class: "pj-actions"},
      el("button", {type: "button", id: "pj-undo", disabled: !S.editable || !S.undo_depth, onclick: async () => { const r = await apply("undo", {}); if (r === true) rerender(); else toast(r); }}, "Undo"),
      el("button", {type: "button", onclick: reload}, "Validate"),
      el("button", {type: "button", class: "primary", onclick: () => { location.hash = "#/vn"; }}, "Run V-n")));
  return bar;
}
function rerender() {
  fields.clear();
  const nav = el("nav", {class: "pj-nav", id: "pj-nav", "aria-label": "Project sections"}, SECTIONS.map(([id, label]) =>
    el("button", {type: "button", "data-id": id, "aria-current": id === section ? "true" : "false", onclick: () => { section = id; rerender(); }}, label, el("span", {class: "pill b", hidden: true}))));
  const body = el("div", {class: "pj-body"});
  const kids = [];
  for (const k of sectionKeys(section)) {
    const raw = S.schema.properties[k]; if (!raw) continue;
    const n = resolve(raw), req = (S.schema.required || []).includes(k);
    if (isObj(n) && req) kids.push(el("div", {class: "card"}, el("h3", {}, labelOf(k)), ...objectFields([k], n)));
    else kids.push(el("div", {}, complexCard(k, raw, req)));
  }
  body.append(...kids);
  if (section === "identity") body.prepend(el("div", {class: "card"}, el("h3", {}, "Schema", el("span", {class: "pill a"}, "file’s version " + S.contract.schema_version)),
    field(["schema_version"], "schema_version", S.schema.properties.schema_version, true)));
  cx.main.replaceChildren(header(), el("div", {class: "pj-wrap"}, nav, body));
  paintIssues(); paintStatus();
  const h = document.getElementById("h"); if (h) h.focus({preventScroll: true});
}
function complexCard(k, raw, req) {
  const n = resolve(raw);
  if (isObj(n) && getAt(S.contract, [k]) != null) return el("div", {class: "card"}, el("h3", {}, labelOf(k),
    !req && el("button", {type: "button", class: "pj-danger", onclick: async () => { if (!confirm("Remove " + labelOf(k) + " from the contract? You can undo this.")) return; const r = await apply("remove", {path: [k]}); if (r === true) rerender(); else toast(r); }}, "Remove")), ...objectFields([k], n));
  return complex([k], k, raw, req);
}

async function reload() {
  cx.main.replaceChildren(el("div", {class: "state", role: "status"}, "Loading the contract…"));
  try { S = await ALDER.get("api/project"); }
  catch (e) {
    cx.side.replaceChildren();
    cx.main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "Project editor"),
      el("div", {class: "banner " + (/No project is open/.test(e.message) ? "" : "e"), role: /No project/.test(e.message) ? "status" : "alert"},
        /No project is open/.test(e.message) ? "No project is open. Start ALDER with 'alder ui <contract.toml>', or choose Create a project on the welcome screen." : "Could not load the contract: " + e.message));
    return;
  }
  status = "";
  rerender();
}

ALDER.register("project", {
  title: "Project editor",
  render(ctx) {
    cx = ctx;
    if (!document.getElementById("pj-css")) document.head.append(el("style", {id: "pj-css"}, CSS));
    reload();
  },
});
})();
