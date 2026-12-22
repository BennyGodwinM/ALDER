"use strict";
// Welcome screen (mockup 13): start a project, open one, recent projects, starter templates.
// Data: GET /api/welcome, POST /api/welcome/{open,new,forget} (src/api/welcome.rs).
(() => {
const { el } = ALDER;
const CSS = `
.welcome-wrap{width:100%;max-width:900px;margin:auto}
.welcome-head{display:flex;align-items:center;gap:16px;margin-bottom:22px}
.welcome-head img{width:64px;height:64px;border-radius:14px}
.welcome-head h1{font-size:28px}
.welcome-grid{display:flex;gap:14px;align-items:flex-start}
.welcome-grid>.start{flex:1;min-width:0}.welcome-grid>.recent{flex:1.6;min-width:0}
.welcome-col{display:flex;flex-direction:column;gap:10px}
.welcome-col button{text-align:left}
.welcome-recent td{cursor:default}
.welcome-recent tr.missing td{opacity:.6}
.welcome-recent .path{word-break:break-all}
.welcome-recent .when{text-align:right;white-space:nowrap}
.welcome-form{margin-top:12px;border-top:1px solid var(--border);padding-top:12px}
.welcome-form select{width:100%;background:transparent;color:var(--text);border:0;border-bottom:1px solid var(--border);padding:7px 2px;font:inherit}
.welcome-form select option{background:var(--panel)}
.welcome-cmd{margin-top:8px;padding:8px 10px;border:1px solid var(--border);border-radius:6px;background:var(--panel);word-break:break-all}
.welcome-drop{border:2px dashed var(--border);border-radius:10px;padding:22px;text-align:center;margin:8px 0 12px;display:flex;flex-direction:column;gap:6px;align-items:center}
.welcome-drop.over{border-color:var(--acc);background:color-mix(in srgb,var(--acc) 8%,transparent)}
.welcome-ex{margin-bottom:14px}.welcome-note{margin-top:10px;border:1px solid var(--border);border-radius:8px;padding:8px 10px}
.welcome-tpl{display:flex;gap:8px;flex-wrap:wrap}
.welcome-tpl button{border-radius:999px;padding:1px 10px;font-size:11.5px}
@media (max-width:900px){.welcome-grid{flex-direction:column}.welcome-grid>*{width:100%}}
`;
function ago(now, then) {
  const d = Math.max(0, now - then);
  if (d < 90) return "just now";
  if (d < 5400) return Math.round(d / 60) + " minutes ago";
  if (d < 129600) { const h = Math.round(d / 3600); return h === 1 ? "1 hour ago" : "today"; }
  const n = Math.round(d / 86400);
  return n === 1 ? "yesterday" : n + " days ago";
}
function field(id, label, input, hint) {
  return el("div", {class: "field", id: id + "-f"}, el("label", {for: id}, label), el("div", {class: "line"}, input),
    el("div", {class: "msg e", id: id + "-e", role: "alert", hidden: true}), hint ? el("div", {class: "sub"}, hint) : null);
}
function fail(id, msg) {
  const f = document.getElementById(id + "-f"), m = document.getElementById(id + "-e");
  f.classList.toggle("err", !!msg); m.hidden = !msg; m.textContent = msg || "";
  if (msg) document.getElementById(id).focus();
}
ALDER.register("welcome", {
  title: "Welcome",
  render(ctx) {
    if (!document.getElementById("welcome-css")) document.head.append(el("style", {id: "welcome-css"}, CSS));
    ctx.side.replaceChildren();
    const wrap = el("div", {class: "welcome-wrap"});
    ctx.main.replaceChildren(wrap);
    ctx.main.style.justifyContent = "center";
    const head = el("div", {class: "welcome-head"}, el("img", {src: "logo.svg", alt: ""}),
      el("div", {}, el("h1", {tabindex: "-1", id: "h"}, "Welcome to ALDER"),
        el("div", {class: "sub"}, "Airframe Loads, Design Envelopes and Reporting. Works standalone; AVIDES and ORION are optional.")));
    const body = el("div", {role: "status"}, el("div", {class: "state"}, "Loading recent projects…"));
    wrap.append(head, body);
    ALDER.get("api/welcome").then(d => draw(body, d, ctx), e =>
      body.replaceChildren(el("div", {class: "banner e", role: "alert"}, "Could not load the welcome data: " + e.message + " Reload the page; if it persists restart 'alder ui'.")));
  },
});

function draw(body, d, ctx) {
  body.removeAttribute("role");
  const panel = el("div", {class: "welcome-form", hidden: true});
  const cmd = el("div", {class: "welcome-result", "aria-live": "polite"});
  function show(kind, pre) {
    panel.hidden = false; cmd.replaceChildren();
    panel.replaceChildren(kind === "new" ? newForm(pre) : openForm());
    const i = panel.querySelector("input,select"); if (i) i.focus();
  }
  // Open the project in this session (shell route /api/project/open), then the shell shows the overview.
  async function openIt(path) {
    cmd.replaceChildren(el("div", {class: "msg", role: "status"}, "Opening " + path + "…"));
    try { await ALDER.openProject(path); }
    catch (e) { cmd.replaceChildren(el("div", {class: "msg e", role: "alert"}, e.message)); }
  }
  function openForm() {
    const inp = el("input", {id: "welcome-open-path", type: "text", autocomplete: "off", spellcheck: "false", placeholder: "C:\\designs\\twin\\twin.toml"});
    const go = el("button", {class: "primary", type: "submit"}, "Open project");
    const issues = el("div", {"aria-live": "polite"});
    return el("form", {onsubmit: async ev => {
      ev.preventDefault(); fail("welcome-open-path"); issues.replaceChildren(); cmd.replaceChildren();
      go.disabled = true;
      try {
        const r = await ALDER.post("api/welcome/open", {path: inp.value});
        if (r.errors) {
          issues.replaceChildren(el("div", {class: "msg e", role: "alert"}, r.errors + " error(s) in " + r.path + ". Fix them, then open it again:"),
            el("ul", {}, r.issues.filter(i => i.severity === "error").slice(0, 8).map(i => el("li", {}, el("span", {class: "mono"}, i.path), ": " + i.message + " " + i.action))));
        } else {
          await openIt(r.path);
        }
      } catch (e) { fail("welcome-open-path", e.message); }
      go.disabled = false;
    }}, field("welcome-open-path", "Project file (contract .toml or .json)", inp), el("div", {class: "row"}, go), issues);
  }
  function newForm(pre) {
    const sel = el("select", {id: "welcome-new-tpl"}, d.templates.map(t => el("option", {value: t.id, selected: t.id === pre}, t.label)));
    const about = el("div", {class: "sub"}, ""); const upd = () => about.textContent = (d.templates.find(t => t.id === sel.value) || {}).about || "";
    sel.addEventListener("change", upd); upd();
    const inp = el("input", {id: "welcome-new-path", type: "text", autocomplete: "off", spellcheck: "false", placeholder: ALDER.state && ALDER.state.web ? "/projects/my_aircraft.toml" : "C:\\designs\\my_aircraft.toml"});
    const go = el("button", {class: "primary", type: "submit"}, "Create project file");
    return el("form", {onsubmit: async ev => {
      ev.preventDefault(); fail("welcome-new-path"); cmd.replaceChildren(); go.disabled = true;
      try {
        const r = await ALDER.post("api/welcome/new", {template: sel.value, path: inp.value});
        await openIt(r.path);
      } catch (e) { fail("welcome-new-path", e.message); }
      go.disabled = false;
    }}, el("div", {class: "field"}, el("label", {for: "welcome-new-tpl"}, "Template"), sel, about),
      field("welcome-new-path", "Where to save it (new .toml file)", inp), el("div", {class: "row"}, go));
  }
  const web = !!(ALDER.state && ALDER.state.web);
  // Browser build: no disk paths. Contract files come from a file chooser or drag and drop and are
  // kept in this browser; examples are built in (api/web/*, served by alder-web).
  async function uploadFile(f, handle) {
    cmd.replaceChildren(el("div", {class: "msg", role: "status"}, "Opening " + f.name + "…"));
    try {
      const r = await ALDER.post("api/web/upload", null, await f.arrayBuffer(), f.name);
      if (r.errors) throw new Error(r.errors + " error(s) in " + f.name + ". Fix them with 'alder validate', then open it again.");
      await ALDER.openProject(r.path || "/projects/" + f.name, handle && await handle);
    } catch (e) { cmd.replaceChildren(el("div", {class: "msg e", role: "alert"}, e.message)); }
  }
  function webStart() {
    const pick = el("input", {type: "file", accept: ".toml,text/plain", hidden: true, id: "welcome-file"});
    pick.addEventListener("change", () => { if (pick.files[0]) uploadFile(pick.files[0]); });
    // Where the browser can write files back (Chrome, Edge), keep the handle for Save contract.
    const choose = el("button", {class: "primary", type: "button", onclick: async () => {
      if (!ALDER.files || !ALDER.files.canWriteBack) return pick.click();
      try { const p = await ALDER.files.pick(); if (p) uploadFile(p.file, p.handle); }
      catch (e) { pick.click(); }
    }}, "Choose a .toml file…");
    const drop = el("div", {class: "welcome-drop", role: "group", "aria-label": "Open a contract file"}, el("b", {}, "Drop a contract file here"), el("span", {class: "sub"}, "or"), choose, pick);
    for (const ev of ["dragenter", "dragover"]) drop.addEventListener(ev, e => { e.preventDefault(); drop.classList.add("over"); });
    for (const ev of ["dragleave", "drop"]) drop.addEventListener(ev, e => { e.preventDefault(); drop.classList.remove("over"); });
    drop.addEventListener("drop", e => {
      const f = e.dataTransfer.files[0], item = e.dataTransfer.items[0];
      // Must be asked for during the drop event itself.
      const handle = item && item.getAsFileSystemHandle ? item.getAsFileSystemHandle().catch(() => null) : null;
      if (f) uploadFile(f, handle);
    });
    return el("div", {class: "card start"}, el("h3", {}, "Start"), drop,
      el("div", {class: "welcome-col"}, el("button", {onclick: () => show("new")}, "New project…"),
        el("button", {onclick: () => { location.hash = "#/import"; }, title: "Choose the exported files from your computer. Open or create a project first to apply the import."}, "Import from AVIDES / ORION…")),
      d.current ? el("div", {class: "sub", style: "margin-top:10px"}, "Open now: " + d.current + ". Use the tabs above to continue with it.") : null,
      panel, cmd);
  }
  const start = web ? webStart() : el("div", {class: "card start"}, el("h3", {}, "Start"), el("div", {class: "welcome-col"},
    el("button", {class: "primary", onclick: () => show("new")}, "New project…"),
    el("button", {onclick: () => show("open")}, "Open project…"),
    el("button", {onclick: () => { location.hash = "#/import"; }}, "Import from AVIDES…"),
    el("button", {onclick: () => { location.hash = "#/import"; }}, "Import from ORION…")),
    d.current ? el("div", {class: "sub", style: "margin-top:10px"}, "Open now: " + d.current + ". Use the tabs above to continue with it.") : null,
    panel, cmd);
  const recentBox = el("div");
  function recentView(list) {
    if (d.warning) return el("div", {class: "banner w", role: "alert"}, d.warning);
    if (!list.length) return el("div", {class: "state"}, "No recent projects yet. Create or open one and it will appear here.");
    return el("table", {class: "welcome-recent"}, el("thead", {}, el("tr", {}, el("th", {}, "Project"), el("th", {class: "when"}, "Opened"), el("th", {}, el("span", {class: "sr", style: "position:absolute;left:-9999px"}, "Actions")))),
      el("tbody", {}, list.map(r => el("tr", {class: r.exists ? "" : "missing"},
        el("td", {}, el("b", {}, r.name), el("div", {class: "sub mono path"}, r.path), r.exists ? null : el("span", {class: "pill w"}, "File not found")),
        el("td", {class: "sub when"}, ago(d.now, r.opened)),
        el("td", {}, r.exists ? el("button", {class: "link", onclick: async () => { try { const c = await ALDER.post("api/welcome/open", {path: r.path}); if (c.errors) throw new Error(c.errors + " error(s) in " + r.path + ". Run 'alder validate' on it for details."); await openIt(r.path); } catch (e) { cmd.replaceChildren(el("div", {class: "msg e", role: "alert"}, e.message)); } }}, "Open") : null,
          el("button", {class: "link", "aria-label": "Remove " + r.name + " from the list", onclick: async () => {
            try { await ALDER.post("api/welcome/forget", {path: r.path}); d.recent = d.recent.filter(x => x.path !== r.path); paint(); } catch (e) { d.warning = e.message; paint(); }
          }}, "Remove"))))));
  }
  const paint = () => recentBox.replaceChildren(recentView(d.recent));
  paint();
  const tpl = el("div", {class: "welcome-tpl"}, d.templates.map(t => el("button", {class: "pill a", title: t.about, onclick: () => show("new", t.id)}, t.label)));
  const recent = el("div", {class: "card recent"}, el("h3", {}, web ? "Recent in this browser" : "Recent"), recentBox, el("div", {class: "sec-t"}, "Templates"), tpl);
  if (web) recent.prepend(webExtras());
  body.replaceChildren(el("div", {class: "welcome-grid"}, start, recent));
  function webExtras() {
    const box = el("div", {class: "welcome-ex"}, el("h3", {}, "Try an example"));
    const list = el("div", {class: "welcome-col"}, el("div", {class: "sub"}, "Loading examples…"));
    box.append(list);
    ALDER.get("api/web/examples").then(ex => list.replaceChildren(...ex.map(x => el("button", {type: "button", onclick: async () => {
      cmd.replaceChildren(el("div", {class: "msg", role: "status"}, "Opening " + x.title + "…"));
      try { const r = await ALDER.post("api/web/example", {file: x.file}); await ALDER.openProject(r.path || "/projects/" + x.file); }
      catch (e) { cmd.replaceChildren(el("div", {class: "msg e", role: "alert"}, e.message)); }
    }}, x.title))), () => list.replaceChildren(el("div", {class: "msg e", role: "alert"}, "Could not load the examples. Reload the page.")));
    const clear = el("button", {class: "link", type: "button", onclick: async () => {
      if (!confirm("Delete every project, plugin and setting stored in this browser? Download anything you want to keep first.")) return;
      if (window.ALDER_NO_SW) return window.ALDER_NO_SW.reset().then(() => location.reload());
      const c = navigator.serviceWorker && navigator.serviceWorker.controller;
      if (c) { navigator.serviceWorker.addEventListener("message", () => location.reload(), {once: true}); c.postMessage("alder-reset"); }
    }}, "Clear everything stored here");
    box.append(el("div", {class: "welcome-note sub"}, "Projects are kept in this browser's storage and never uploaded. Download your reports and contract file to keep a copy. ", clear));
    return box;
  }
}
})();
