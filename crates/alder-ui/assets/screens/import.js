"use strict";
// Import screen (mockup 02). AVIDES and ORION adapters into the native contract. Both are optional:
// ALDER works fully without them. Data comes from /api/import/* (crates/alder-ui/src/api/import.rs),
// which runs the same importers as `alder import avides|orion`. Nothing is written until "Apply".
(() => {
const { el } = ALDER;
const CSS = `
.imp-cards{display:flex;gap:14px;flex-wrap:wrap}.imp-cards>.card{flex:1;min-width:300px}
.imp-head{display:flex;justify-content:space-between;align-items:center;gap:8px;margin-bottom:4px}
.imp-head h2{margin:0}
.imp-tag{font-size:11px;border-radius:999px;padding:1px 8px;border:1px solid color-mix(in srgb,var(--acc) 45%,transparent);color:var(--acc);white-space:nowrap}
.imp-path{display:flex;align-items:center;gap:8px;border-bottom:1px solid var(--border);margin:12px 0}
.imp-path input{flex:1;min-width:0;background:transparent;border:0;color:var(--text);padding:8px 2px;font:inherit}
.imp-path:focus-within{border-bottom:2px solid var(--acc)}.imp-path input:focus-visible{outline:none}
.imp-path button{border:0;padding:4px 6px;color:var(--dim)}
.imp-btns{display:flex;gap:8px}
.imp-prev h3 .imp-pills{display:flex;gap:6px}
.imp-tbl td:first-child{white-space:nowrap}.imp-tbl tbody tr{cursor:default}
.imp-act{margin-top:12px;display:flex;gap:8px;justify-content:flex-end;align-items:center}
.imp-act .sub{margin-right:auto}
.imp-side .msg{margin-bottom:6px}
`;
let st = {avides: {path: "", file: null}, orion: {path: "", file: null}, preview: null, busy: null, error: null, done: null};
let root = null;

function injectCss() {
  if (document.getElementById("imp-css")) return;
  document.head.append(el("style", {id: "imp-css"}, CSS));
}
async function run(src, dry) {
  const s = st[src];
  st.busy = "Reading the " + (src === "avides" ? "AVIDES" : "ORION") + " export…"; st.error = null; st.done = null; st.preview = null;
  draw();
  try {
    if (s.file) {
      const buf = await s.file.arrayBuffer();
      st.preview = await ALDER.post("/api/import/" + src + "/preview", null, buf, s.file.name);
    } else {
      st.preview = await ALDER.post("/api/import/" + src + "/preview-path", {path: s.path});
    }
    st.preview.dry = dry;
  } catch (e) { st.error = e.message; }
  st.busy = null; draw();
}
async function apply() {
  const t = st.preview.token; st.busy = "Writing the contract…"; draw();
  try { st.done = await ALDER.post("/api/import/apply", {token: t}); st.preview = null; st.error = null; }
  catch (e) { st.error = e.message; }
  st.busy = null; draw();
}
async function cancel() {
  const t = st.preview && st.preview.token; st.preview = null; draw();
  if (t) try { await ALDER.post("/api/import/cancel", {token: t}); } catch (_) {}
}
function card(src, title, tag, blurb, label) {
  const s = st[src], id = "imp-" + src;
  const input = el("input", {id, type: "text", spellcheck: "false", placeholder: "Path of the export file (.json or .toml)", value: s.file ? s.file.name : s.path,
    onchange: e => { s.file = null; s.path = e.target.value; },
    oninput: e => { if (s.file && e.target.value !== s.file.name) s.file = null; s.path = e.target.value; },
    onkeydown: e => { if (e.key === "Enter") run(src, false); }});
  const pick = el("input", {type: "file", accept: ".json,.toml", hidden: "", "aria-hidden": "true", tabindex: "-1",
    onchange: e => { const f = e.target.files[0]; if (f) { s.file = f; s.path = ""; draw(); document.getElementById(id) && document.getElementById(id).focus(); } }});
  const off = !!st.busy;
  return el("div", {class: "card"},
    el("div", {class: "imp-head"}, el("h2", {}, title), el("span", {class: "imp-tag"}, tag)),
    el("div", {class: "sub"}, blurb),
    el("div", {class: "imp-path"}, el("label", {for: id, class: "sub", style: "position:absolute;left:-9999px"}, label), input,
      el("button", {type: "button", disabled: off, onclick: () => pick.click()}, "Browse…"), pick),
    el("div", {class: "imp-btns"},
      el("button", {class: "primary", disabled: off, onclick: () => run(src, false)}, "Import"),
      el("button", {disabled: off, onclick: () => run(src, true)}, "Dry run")));
}
const cell = v => v == null ? "–" : v;
const ACTION = {new: ["g", "new"], replace: ["w", "replaces current"], keep: ["", "not provided, keep"]};
function previewCard() {
  const p = st.preview, name = p.source === "avides" ? "AVIDES" : "ORION";
  const rows = p.rows.map(r => el("tr", {},
    el("td", {class: "mono"}, r.field), el("td", {class: "mono"}, cell(r.current)), el("td", {class: "mono"}, cell(r.incoming)),
    el("td", {class: "sub"}, r.unit), el("td", {}, el("span", {class: "pill " + ACTION[r.action][0]}, ACTION[r.action][1]))));
  const warn = p.warnings.length + p.gaps.length;
  const body = p.rows.length === 0
    ? el("div", {class: "state"}, p.unchanged + " value" + (p.unchanged === 1 ? "" : "s") + " in the export already match the contract. Nothing to change.")
    : el("table", {class: "imp-tbl"}, el("thead", {}, el("tr", {}, ["Contract field", "Current", "Incoming", "Unit", "Action"].map(h => el("th", {scope: "col"}, h)))), el("tbody", {}, rows));
  const act = el("div", {class: "imp-act"});
  if (p.dry) act.append(el("span", {class: "sub"}, "Dry run: nothing was written."), el("button", {onclick: cancel}, "Close"));
  else {
    if (p.blocked) act.append(el("span", {class: "msg e", role: "alert"}, p.blocked));
    else if (p.errors.length) act.append(el("span", {class: "sub"}, "The result has validation errors. Your previous file is saved as a backup copy."));
    act.append(el("button", {onclick: cancel}, "Cancel"),
      el("button", {class: "primary", disabled: !!p.blocked || p.changes === 0, onclick: apply}, "Apply " + p.changes + " change" + (p.changes === 1 ? "" : "s")));
  }
  return el("div", {class: "card imp-prev", role: "region", "aria-label": "Import preview"},
    el("h3", {}, el("span", {}, "Preview · " + name + " import" + (p.dry ? ", dry run" : "") + " · " + p.file_name),
      el("span", {class: "imp-pills"}, el("span", {class: "pill " + (p.errors.length ? "b" : "g")}, p.errors.length + " errors"), el("span", {class: "pill " + (warn ? "w" : "g")}, warn + " warnings"))),
    body, act);
}
function side() {
  const p = st.preview, a = root.side;
  if (!p) { a.replaceChildren(); return; }
  const kids = [];
  const sect = (t, items, cls) => { if (items.length) { kids.push(el("div", {class: "sec-t"}, t)); for (const m of items) kids.push(el("div", {class: "msg " + cls}, (m.path ? m.path + ": " : "") + m.message + (m.action ? ". " + m.action : ""))); } };
  if (p.notes.length) { kids.push(el("div", {class: "sec-t", style: "margin-top:0"}, "Importer notes")); for (const n of p.notes) kids.push(el("div", {class: "sub", style: "margin-bottom:6px"}, n)); }
  sect("Validation errors", p.errors, "e");
  sect("Missing values (gaps)", p.gaps, "w");
  sect("Validation warnings", p.warnings, "w");
  if (!kids.length) kids.push(el("div", {class: "sub"}, "No notes, gaps or validation messages."));
  a.replaceChildren(el("div", {class: "imp-side"}, ...kids));
}
function draw() {
  const main = root.main;
  const kids = [
    el("h1", {tabindex: "-1", id: "h"}, "Import"),
    el("div", {class: "sub"}, "Optional adapters. ALDER works fully without them. Imported values are tagged with their source and can be overridden."),
    el("div", {class: "imp-cards"},
      card("avides", "AVIDES", "sizing · config · mass/CG", "Aircraft Constraint Design export", "AVIDES export file"),
      card("orion", "ORION", "aero · sectional loads", "Formerly StokesFOAM. Exchange file (orion-to-alder)", "ORION export file")),
  ];
  if (!root.state || !root.state.project) kids.splice(2, 0, el("div", {class: "banner w"}, "No project is open. You can preview an AVIDES import, but applying needs one: start with 'alder ui <contract.toml>'. ORION loads are added to an open contract."));
  if (st.error) kids.push(el("div", {class: "banner e", role: "alert"}, st.error));
  if (st.done) kids.push(el("div", {class: "banner", role: "status"}, "Applied the " + (st.done.source === "avides" ? "AVIDES" : "ORION") + " import to " + st.done.written + ". Previous file saved as " + st.done.backup + ". " + st.done.note + " Reload the other screens to see the new values."));
  if (st.busy) kids.push(el("div", {class: "state", role: "status"}, st.busy));
  else if (st.preview) kids.push(previewCard());
  else if (!st.error && !st.done) kids.push(el("div", {class: "card"}, el("div", {class: "state"}, el("p", {}, "No preview yet."), el("p", {class: "sub"}, "Choose a file and select “Dry run” to see which contract fields would change, or “Import” to review and apply them."))));
  main.replaceChildren(...kids);
  side();
}
ALDER.register("import", {
  title: "Import",
  render(ctx) {
    root = ctx; injectCss(); main_live(ctx);
    st.preview = null; st.busy = null; st.error = null; st.done = null;
    draw();
  },
});
function main_live(ctx) { ctx.main.setAttribute("aria-live", "polite"); }
})();
