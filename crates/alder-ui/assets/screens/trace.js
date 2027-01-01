"use strict";
// Traceability screen (mockup 07). Data: GET /api/trace (src/api/trace.rs), computed from the open contract.
(() => {
const { el } = ALDER;
const CSS = `
.tr-grid{display:flex;gap:14px;align-items:flex-start;flex-wrap:wrap}.tr-col{flex:1 1 420px;min-width:0;display:flex;flex-direction:column;gap:14px}
.tr-node{display:flex;gap:12px;align-items:center}.tr-node .pill{min-width:58px;text-align:center}
.tr-tree{display:flex;flex-direction:column;gap:12px;margin:8px 0 0 26px;padding-left:20px;border-left:2px solid var(--border)}
.tr-tbl{width:100%;border-collapse:collapse}.tr-tbl th{text-align:left;font-size:11px;text-transform:uppercase;letter-spacing:.05em;color:var(--dim);padding:7px 10px;border-bottom:1px solid var(--border)}
.tr-tbl td{padding:8px 10px;border-bottom:1px solid var(--border);vertical-align:top}.tr-tbl tr[tabindex]{cursor:pointer}
.tr-tbl tr.tr-sel td{background:color-mix(in srgb,var(--acc) 12%,transparent)}.tr-tbl tr:focus-visible{outline:2px solid var(--acc);outline-offset:-2px}
.tr-kv{display:grid;grid-template-columns:auto 1fr;gap:4px 14px;font-size:12.5px}.tr-kv dt{color:var(--dim)}.tr-kv dd{margin:0;word-break:break-all}
.tr-scroll{max-height:340px;overflow:auto}`;
if (!document.getElementById("tr-style")) document.head.append(el("style", {id: "tr-style"}, CSS));
const short = h => h ? h.slice(0, 4) + "…" + h.slice(-2) : "none";
let sel = null;

function download(name, text) {
  const a = el("a", {href: URL.createObjectURL(new Blob([text], {type: "application/json"})), download: name});
  document.body.append(a); a.click(); a.remove();
}
function node(kind, cls, title, detail) {
  return el("div", {class: "tr-node"}, el("span", {class: "pill " + cls}, kind),
    el("div", {}, el("b", {}, title), detail ? el("div", {class: "sub mono"}, detail) : null));
}
function head(d) {
  return el("div", {class: "row", style: "align-items:flex-end"},
    el("div", {class: "grow"}, el("h1", {tabindex: "-1", id: "h"}, "Traceability & manifest"),
      el("div", {class: "sub"}, "Every result links to its inputs, clause, tool version and hash.")),
    el("button", {class: "btn sec", disabled: !d || !d.manifest,
      onclick: () => download("alder_manifest.json", JSON.stringify(d.manifest, null, 2))}, "Export manifest"));
}
function stateBox(title, text, cls) {
  return el("div", {class: "card"}, el("div", {class: "state" + (cls ? " " + cls : ""), role: cls ? "alert" : "status"},
    el("p", {}, el("b", {}, title)), el("p", {class: "sub"}, text)));
}
function lineage(d, r) {
  const card = el("div", {class: "card"}, el("h3", {}, "Result lineage · " + r.id));
  card.append(el("div", {class: "tr-node"}, el("span", {class: "pill " + (r.estimated ? "w" : "g")}, "result"),
    el("div", {}, el("b", {style: "font-size:16px"}, r.value || "value not available"),
      el("div", {class: "sub mono"}, "alder " + d.alder_version + " · record " + short(r.record_sha256)))));
  card.append(el("div", {class: "sub", style: "margin:12px 0 0 70px"}, "derived from"));
  const kids = [node("input", "a", "Project contract", "schema " + d.schema_version + " · sha256 " + short(d.contract_sha256))];
  for (const p of d.inputs) kids.push(node("input", "a", p.covers + " (" + p.basis + ")",
    p.tool + " " + p.tool_version + " · sha256 " + short(p.sha256)));
  for (const c of r.clauses) kids.push(node("clause", "w", c, null));
  card.append(el("div", {class: "tr-tree"}, kids));
  if (r.estimated) card.append(el("div", {class: "banner w", style: "margin-top:12px"}, "An input to this result is estimated or digitised. The report flags it."));
  card.append(el("div", {class: "sub", style: "margin-top:10px"}, "Verification: " + r.verification));
  return card;
}
function table(d, rerender) {
  const card = el("div", {class: "card"}, el("h3", {}, "All results", el("span", {class: "tag"}, d.results.length + " records")));
  const wrap = el("div", {class: "tr-scroll"});
  const t = el("table", {class: "tr-tbl", "aria-label": "Results and their record hashes"},
    el("thead", {}, el("tr", {}, ["Result", "Group", "record sha256", "Status"].map(h => el("th", {}, h)))));
  const b = el("tbody");
  for (const r of d.results) {
    const pick = () => { sel = r.id; rerender(true); };
    b.append(el("tr", {class: r.id === sel ? "tr-sel" : "", tabindex: "0", "aria-selected": r.id === sel ? "true" : "false", onclick: pick,
      onkeydown: e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); pick(); } }},
      el("td", {class: "mono"}, r.id), el("td", {}, r.group), el("td", {class: "mono"}, short(r.record_sha256)),
      el("td", {}, el("span", {class: "pill " + (r.estimated ? "w" : "g")}, r.estimated ? "estimated inputs" : "computed"))));
  }
  t.append(b); wrap.append(t); card.append(wrap);
  return card;
}
function outputsCard(d) {
  const card = el("div", {class: "card"}, el("h3", {}, "Output files", el("span", {class: "tag"}, d.outputs.length + " files")));
  if (!d.outputs.length) {
    card.append(el("div", {class: "state"}, el("p", {}, "No files exported in this session."),
      el("p", {class: "sub"}, "Run an export on the Report & FEA tab. The files it writes, with their SHA-256, are listed here.")));
    return card;
  }
  const t = el("table", {class: "tr-tbl", "aria-label": "Output files and their hashes"},
    el("thead", {}, el("tr", {}, ["File", "sha256", "Status"].map(h => el("th", {}, h)))));
  const b = el("tbody");
  for (const o of d.outputs) b.append(el("tr", {}, el("td", {class: "mono"}, o.file), el("td", {class: "mono", title: o.sha256 || ""}, short(o.sha256)),
    el("td", {}, el("span", {class: "pill " + (o.status === "on_disk" ? "g" : "b")}, o.status === "on_disk" ? "hash of file on disk" : "missing"))));
  t.append(b); card.append(t);
  card.append(el("div", {class: "sub", style: "margin-top:8px"}, "Hashes are computed from the files as they are now."));
  return card;
}
function overridesCard(d) {
  const card = el("div", {class: "card"}, el("h3", {}, "Overrides"));
  if (!d.overrides.length) {
    card.append(el("div", {class: "sub"}, "The project sets no plugin parameter overrides."));
    return card;
  }
  const t = el("table", {class: "tr-tbl", "aria-label": "Plugin parameter overrides"},
    el("thead", {}, el("tr", {}, ["Parameter", "Value", "Default", "Range"].map(h => el("th", {}, h)))));
  const b = el("tbody");
  for (const o of d.overrides) b.append(el("tr", {}, el("td", {}, el("b", {class: "mono"}, o.param), el("div", {class: "sub"}, o.plugin + " " + o.version + " · " + o.clause)),
    el("td", {class: "mono"}, o.value + " " + o.unit + (o.in_range ? "" : " (outside range)")), el("td", {class: "mono"}, String(o.default)), el("td", {class: "mono"}, o.min + " to " + o.max)));
  t.append(b); card.append(t);
  card.append(el("div", {class: "sub", style: "margin-top:8px"}, "The contract records no reason for an override."));
  return card;
}
function manifestCard(d) {
  const kv = (k, v) => [el("dt", {}, k), el("dd", {class: "mono"}, v)];
  const card = el("div", {class: "card"}, el("h3", {}, "Manifest"),
    el("dl", {class: "tr-kv"}, kv("Project", d.project || "-"), kv("Aircraft", d.aircraft || "-"), kv("Tool", "alder v" + d.alder_version),
      kv("Schema", d.schema_version), kv("Contract sha256", d.contract_sha256), kv("Inputs", d.inputs.length + (d.inputs.length === 1 ? " provenance entry" : " provenance entries")),
      kv("Results", String(d.results.length)), kv("Plugins", String(d.plugins.length))));
  for (const p of d.plugins) card.append(el("div", {class: "sub", style: "margin-top:8px"},
    "Plugin " + p.id + " " + p.version + " · " + p.standard + " · sha256 " + short(p.sha256) + " · " + p.trust));
  for (const n of d.notes) card.append(el("div", {class: "banner w", style: "margin-top:8px"}, n));
  return card;
}
ALDER.register("trace", {
  title: "Traceability",
  async render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(head(null), stateBox("Loading…", "Computing the manifest from the open project."));
    let d;
    try {
      const r = await fetch("api/trace");
      if (!r.ok) throw new Error("The server answered " + r.status + ".");
      d = await r.json();
    } catch (e) {
      ctx.main.replaceChildren(head(null), stateBox("Could not load traceability", e.message + " Reload the page, or restart 'alder ui'.", "e"));
      return;
    }
    if (d.state === "empty") { ctx.main.replaceChildren(head(null), stateBox("No project open", d.message)); return; }
    if (d.state === "error") { ctx.main.replaceChildren(head(null), stateBox("Could not read the project", d.message, "e")); return; }
    // `fromTable`: a row was chosen, so keep the list where it was and the focus on that row.
    const draw = fromTable => {
      const top = fromTable && ctx.main.querySelector(".tr-scroll").scrollTop;
      if (d.state === "no_results") {
        ctx.main.replaceChildren(head(d), stateBox("No results yet", "The project computed no results, so there is nothing to trace. Check the notes below."), manifestCard(d));
        return;
      }
      if (!sel || !d.results.some(r => r.id === sel)) sel = d.results[0].id;
      const r = d.results.find(x => x.id === sel);
      ctx.main.replaceChildren(head(d), el("div", {class: "tr-grid"},
        el("div", {class: "tr-col"}, lineage(d, r), table(d, draw)), el("div", {class: "tr-col"}, manifestCard(d), overridesCard(d), outputsCard(d))));
      if (fromTable) {
        ctx.main.querySelector(".tr-scroll").scrollTop = top;
        ctx.main.querySelector("tr.tr-sel").focus({preventScroll: true});
      } else {
        const h = document.getElementById("h"); if (h) h.focus();
      }
    };
    draw();
  },
});
})();
