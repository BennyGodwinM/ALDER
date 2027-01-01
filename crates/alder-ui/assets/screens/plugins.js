"use strict";
// Plugin manager screen (mockups 18 and 19). Moved unchanged from the first `alder ui` page.
(() => {
const { $, el, TOKEN } = ALDER;
let S = null, selected = null, install = null;
async function post(url, body, raw, name) {
  const h = {"X-Alder-Token": ALDER.token};
  if (name) h["X-File-Name"] = name;
  if (!raw) h["Content-Type"] = "application/json";
  const r = await fetch(url, {method: "POST", headers: h, body: raw || JSON.stringify(body || {})});
  const j = await r.json().catch(() => ({error: "The server sent an unreadable answer. Reload the page."}));
  if (!r.ok) throw new Error(j.error || "Request failed.");
  return j;
}
async function load() {
  try {
    const r = await fetch("api/plugins");
    if (!r.ok) throw new Error("The server answered " + r.status + ".");
    S = await r.json();
  } catch (e) {
    if (ALDER.route() === "plugins") $("main").replaceChildren(el("div", {class: "banner e", role: "alert"}, "Could not load plugins: " + e.message + " Reload the page, or restart 'alder ui'."));
    return;
  }
  $("st-count").textContent = S.plugins.length + " plugin" + (S.plugins.length === 1 ? "" : "s") + " installed";
  $("st-contract").textContent = "ALDER supports contract schema " + S.contract_version;
  if (!selected || !S.plugins.some(p => key(p) === selected)) selected = S.plugins[0] ? key(S.plugins[0]) : null;
  render();
}
const key = p => p.scope + "|" + p.id + "|" + p.version;
const sel = () => S.plugins.find(p => key(p) === selected);
function trustPill(t) {
  const cls = {signed_trusted: "g", signed_untrusted: "w", unsigned: "w", invalid: "b"}[t.kind];
  return el("span", {class: "pill " + cls}, {unsigned: "Unsigned", invalid: "Invalid signature"}[t.kind] || t.label);
}
function usedPill(u) {
  if (u.state === "pinned") return el("span", {class: "pill a"}, "Pinned" + (u.pinned_sha256 ? " · " + u.pinned_sha256.slice(0, 4) + "…" + u.pinned_sha256.slice(-2) : ""));
  if (u.state === "hash_mismatch") return el("span", {class: "pill b"}, "Hash mismatch");
  return el("span", {class: "pill"}, "Not used");
}
function render() {
  if (ALDER.route() !== "plugins") return;
  if (install) return renderInstall();
  const m = $("main");
  const kids = [
    el("div", {class: "row", style: "align-items:flex-end"},
      el("div", {class: "grow"}, el("h1", {tabindex: "-1", id: "h"}, "Plugins"),
        el("div", {class: "sub"}, "Company standards and program tailoring. Plugin content is declared by its author, not verified by ALDER.")),
      el("button", {class: "primary", onclick: () => $("file").click(), disabled: S.can_install.length === 0}, "Install plugin…")),
  ];
  if (S.trust_store_error) kids.push(el("div", {class: "banner e", role: "alert"}, S.trust_store_error));
  if (S.require_signed) kids.push(el("div", {class: "banner w"}, "Your trust policy refuses plugins that are not signed by a trusted key."));
  const card = el("div", {class: "card"}, el("h3", {}, "Installed", el("span", {class: "pill"}, S.plugins.length)));
  if (S.plugins.length === 0) {
    card.append(el("div", {class: "state"}, el("p", {}, "No plugins installed."),
      el("p", {class: "sub"}, "Choose “Install plugin…” to add a .alderplugin file. Without plugins ALDER uses the published regulations only.")));
  } else {
    const rows = S.plugins.map(p => {
      const tr = el("tr", {class: key(p) === selected ? "sel" : "", tabindex: "0", "aria-selected": key(p) === selected ? "true" : "false",
        onclick: () => { selected = key(p); render(); }, onkeydown: e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); selected = key(p); render(); } }},
        el("td", {}, el("b", {}, p.name), el("div", {class: "sub mono"}, p.id)),
        el("td", {class: "mono"}, p.version),
        el("td", {}, trustPill(p.trust)),
        el("td", {}, p.source),
        el("td", {}, usedPill(p.used)));
      return tr;
    });
    card.append(el("table", {}, el("thead", {}, el("tr", {}, ["Plugin", "Version", "Trust", "Source", "Used by this project"].map(h => el("th", {scope: "col"}, h)))), el("tbody", {}, rows)));
  }
  kids.push(card);
  kids.push(el("div", {class: "row"},
    el("div", {class: "kpi"}, el("b", {}, S.pinned_errors), el("span", {}, "validation errors in pinned plugins")),
    el("div", {class: "kpi"}, el("b", {}, S.failing_tests), el("span", {}, "failing golden tests in pinned plugins")),
    el("div", {class: "kpi"}, el("b", {}, S.pinned_loadcases), el("span", {}, "plugin load cases in this project"))));
  m.replaceChildren(...kids.filter(Boolean));
  renderSide();
}
function toast(msg, bad) { const m = $("main"); const b = el("div", {class: "banner " + (bad ? "e" : ""), role: bad ? "alert" : "status"}, msg); m.prepend(b); setTimeout(() => b.remove(), 8000); }
function renderSide() {
  const a = $("side"), p = sel();
  if (!p) { a.replaceChildren(el("div", {class: "sub"}, "Select a plugin to see its contents.")); return; }
  const c = p.counts;
  const kids = [el("div", {class: "sec-t", style: "margin-top:0"}, "Selected"), el("h2", {}, p.name),
    el("div", {class: "sub mono"}, p.id + " " + p.version + " · " + p.license + (p.author ? " · " + p.author : "")),
    el("div", {class: "sec-t"}, "Contents"),
    el("div", {class: "mono sub", style: "line-height:1.8"}, c.clauses + " clauses · " + c.parameters + " parameters · " + c.factors + " factors", el("br"),
      c.envelopes + " envelopes · " + c.loadcases + " load cases · " + c.checks + " checks", el("br"),
      p.tests_total + " golden tests, " + (p.tests_passed === p.tests_total ? "all pass" : (p.tests_total - p.tests_passed) + " fail"))];
  const nonOk = p.issues;
  if (nonOk.length) {
    kids.push(el("div", {class: "sec-t"}, "Validation (" + p.errors + " errors, " + p.warnings + " warnings)"));
    for (const i of nonOk) kids.push(el("div", {class: "msg " + (i.severity === "error" ? "e" : "w")}, i.path + ": " + i.message + ". " + i.action));
  }
  if (p.trust.kind !== "signed_trusted") kids.push(el("div", {class: "msg w", style: "margin-top:8px"}, "Trust: " + p.trust.label + "."));
  if (p.compute.length) kids.push(...codeSection(p));
  kids.push(el("div", {class: "sec-t"}, "This project"));
  const needsCode = p.compute.length > 0 && !p.compute_approved;
  if (!S.project) kids.push(el("div", {class: "sub"}, "No project is open. Start with 'alder ui <contract.toml>' to use plugins in a project."));
  else if (p.used.state === "not_used") kids.push(el("button", {class: "primary", onclick: () => act(() => post("api/pin", {id: p.id, version: p.version}), "Pinned " + p.id + " " + p.version + " in the contract."), disabled: p.errors > 0 || needsCode}, "Use in this project"), p.errors > 0 ? el("div", {class: "msg e"}, "Fix the validation errors before using this plugin.") : null, needsCode ? el("div", {class: "msg w"}, "Approve the code above before using this plugin.") : null);
  else kids.push(el("button", {onclick: () => act(() => post("api/unpin", {id: p.id}), "Removed " + p.id + " from the contract.")}, "Stop using in this project"));
  if (p.used.state === "pinned" && p.parameters.length) {
    kids.push(el("div", {class: "sec-t"}, "Parameters (project override)"));
    for (const q of p.parameters) kids.push(paramField(p, q));
  } else if (p.parameters.length) {
    kids.push(el("div", {class: "sec-t"}, "Parameters"));
    for (const q of p.parameters) kids.push(el("div", {class: "sub mono"}, q.id + " = " + q.default + (q.unit === "1" ? "" : " " + q.unit) + " (range " + q.min + " to " + q.max + ")"));
  }
  const newerPinned = p.update && S.plugins.some(q => q.id === p.id && q.version === p.update && q.used.state === "pinned");
  if (newerPinned) kids.push(el("div", {class: "sec-t"}, "Update"), el("div", {class: "sub"}, "Version " + p.update + " is installed and this project uses it. This older version can be removed."));
  else if (p.update) {
    kids.push(el("div", {class: "sec-t"}, "Update"));
    if (p.used.state === "pinned") kids.push(el("div", {class: "sub"}, "Version " + p.update + " is also installed. Review it, then switch this project to it. Parameter overrides are kept where the new version allows them."),
      el("button", {onclick: async () => { try { const r = await post("api/update", {id: p.id, version: p.update}); await load(); toast("This project now uses " + p.id + " " + p.update + "." + (r.dropped && r.dropped.length ? " Overrides not carried over: " + r.dropped.join(", ") + "." : ""), false); } catch (e) { toast(e.message, true); } }}, "Use version " + p.update + " in this project"));
    else kids.push(el("div", {class: "sub"}, "Version " + p.update + " is also installed. Select it and choose “Use in this project” when you have reviewed it."));
  }
  if (p.scope !== "organisation") {
    kids.push(el("div", {class: "sec-t"}, "Remove"));
    if (p.used.state !== "not_used") kids.push(el("div", {class: "sub"}, "Stop using this plugin in the project before removing it."));
    else kids.push(el("button", {onclick: () => { if (confirm("Remove " + p.name + " " + p.version + " from your " + p.source + " plugins? The folder is deleted.")) act(() => post("api/remove", {scope: p.scope, id: p.id, version: p.version}), "Removed " + p.id + " " + p.version + "."); }}, "Remove this version…"));
  }
  a.replaceChildren(...kids.filter(Boolean));
}
function codeSection(p) {
  const kids = [el("div", {class: "sec-t"}, "Runs code")];
  kids.push(el("div", {class: "sub"}, "This plugin contains sandboxed WebAssembly. It can only compute from the inputs listed; it cannot read files, use the network or the clock, and it stops when it exceeds its limits."));
  for (const c of p.compute) {
    kids.push(el("div", {class: "mono sub", style: "line-height:1.7; margin-top:8px"},
      el("b", {}, c.id), " · " + c.module + " (" + c.bytes + " bytes)", el("br"),
      "source: " + (c.source || "not provided"), el("br"),
      "reads: " + c.inputs.join(", "), el("br"),
      "answers: " + c.outputs.join(", "), el("br"),
      "limits: " + c.fuel.toLocaleString("en-US") + " fuel, " + c.memory_kib + " KiB"));
  }
  kids.push(el("div", {class: "sub mono", style: "margin-top:6px"}, "Approval covers version " + p.version + " with content " + p.sha256.slice(0, 8) + "… only."));
  if (p.compute_approved) {
    kids.push(el("div", {class: "pill g", style: "margin-top:8px"}, "Code approved"),
      el("div", {}, el("button", {class: "link", onclick: () => act(() => post("api/revoke", {id: p.id, version: p.version}), "Withdrew approval of " + p.id + " " + p.version + ".")}, "Withdraw approval")));
  } else {
    kids.push(el("div", {class: "msg w", style: "margin-top:8px"}, "Not approved. Runs that use this plugin are refused until you approve it."),
      el("button", {class: "primary", disabled: p.errors > 0, onclick: () => { if (confirm("Approve the code in " + p.name + " " + p.version + "? You have reviewed it (the source file is in the plugin folder). It is approved only for this exact version and content.")) act(() => post("api/approve", {id: p.id, version: p.version}), "Approved the code in " + p.id + " " + p.version + "."); }}, "Review and approve code…"));
    if (p.errors > 0) kids.push(el("div", {class: "msg e"}, "Fix the validation errors before approving."));
  }
  return kids;
}
function paramField(p, q) {
  const id = "pf-" + q.id;
  const inp = el("input", {id, type: "text", inputmode: "decimal", value: q.value ?? q.default, "aria-describedby": id + "-m"});
  const msg = el("div", {class: "msg", id: id + "-m"});
  const f = el("div", {class: "field"}, el("label", {for: id}, q.id + " · clause " + q.clause + (q.value == null ? " (default)" : "")),
    el("div", {class: "line"}, inp, el("small", {class: "sub"}, "allowed " + q.min + " to " + q.max + (q.unit === "1" ? "" : " " + q.unit))), msg);
  const commit = async () => {
    const t = inp.value.trim(); const v = Number(t);
    f.classList.remove("err"); msg.textContent = ""; msg.className = "msg";
    if (t === "" || !Number.isFinite(v)) { f.classList.add("err"); msg.className = "msg e"; msg.textContent = "Enter a number from " + q.min + " to " + q.max + "."; return; }
    if (v === (q.value ?? q.default)) return;
    try { await post("api/param", {id: p.id, param: q.id, value: v}); await load(); }
    catch (e) { f.classList.add("err"); msg.className = "msg e"; msg.textContent = e.message; inp.focus(); }
  };
  inp.addEventListener("change", commit);
  // A text input fires "change" on Enter and on leaving the field, so one handler covers both.
  if (q.value != null) f.append(el("button", {class: "link", onclick: () => act(() => post("api/param", {id: p.id, param: q.id, value: null}), "Cleared the override of " + q.id + ".")}, "Reset to default"));
  return f;
}
async function act(fn, ok) {
  try { await fn(); await load(); toast(ok, false); } catch (e) { toast(e.message, true); }
}
const fileInput = $("file");
if (!fileInput.dataset.bound) fileInput.addEventListener("change", async e => {
  const f = e.target.files[0]; e.target.value = "";
  if (!f) return;
  $("main").replaceChildren(el("div", {class: "state", role: "status"}, "Checking " + f.name + "…"));
  try {
    const buf = await f.arrayBuffer();
    install = await post("api/inspect", null, buf, f.name);
    install.scope = S.can_install.includes("project") ? "project" : S.can_install[0];
    render();
  } catch (err) { install = null; render(); toast(err.message, true); }
});
const SCOPES = [["project", "This project"], ["user", "My plugins"], ["organisation", "Organisation"]];
const NOTE = {project: "Project plugins travel with the project folder.", user: "Kept in ~/.alder/plugins for every project you open on this computer.", organisation: "Shared with everyone who reads the organisation folder (ALDER_PLUGIN_PATH)."};
function renderInstall() {
  const i = install, m = $("main"), a = $("side");
  const verdict = {passed: ["g", "PASSED"], warnings: ["w", "PASSED WITH WARNINGS"], failed: ["b", "FAILED"]}[i.verdict];
  const rows = i.rows.map(r => el("tr", {style: "cursor:default"}, el("td", {}, r.check), el("td", {}, el("span", {class: "pill " + ({ok: "g", warning: "w", error: "b"}[r.result])}, r.result === "ok" && r.detail !== "ok" ? r.detail : r.result === "ok" ? "ok" : r.result), r.result !== "ok" ? el("div", {class: "msg " + (r.result === "error" ? "e" : "w")}, r.detail) : null)));
  const can = i.verdict !== "failed" && !i.blocked_by_policy && !i.already_installed.includes(install.scope) && S.can_install.includes(install.scope);
  const sha = i.package_sha256;
  m.replaceChildren(...[
    el("div", {}, el("h1", {tabindex: "-1", id: "h"}, "Install plugin"), el("div", {class: "sub mono"}, i.file_name + " · sha256 " + sha.slice(0, 6) + "…" + sha.slice(-4))),
    el("div", {class: "card"}, el("h3", {}, "Validation", el("span", {class: "pill " + verdict[0]}, verdict[1])),
      el("table", {}, el("thead", {}, el("tr", {}, el("th", {scope: "col"}, "Check"), el("th", {scope: "col"}, "Result"))), el("tbody", {}, rows))),
    i.plugin ? el("div", {class: "card"}, el("h3", {}, "Plugin"), el("b", {}, i.plugin.name), el("div", {class: "sub mono"}, i.plugin.id + " " + i.plugin.version + " · " + i.plugin.license),
      i.plugin.compute.length ? el("div", {class: "msg w", style: "margin-top:6px"}, "This plugin runs code (" + i.plugin.compute.map(c => c.id).join(", ") + "). After installing, review and approve it on the Plugins screen before using it.") : null,
      el("div", {class: "sub", style: "margin-top:6px"}, "Content is declared by its author. Its results are labelled “plugin” in every report; ALDER never marks it verified.")) : null,
    i.blocked_by_policy ? el("div", {class: "banner e", role: "alert"}, i.blocked_by_policy) : null,
    el("div", {class: "row"}, el("button", {onclick: async () => { try { await post("api/cancel", {token: i.token}); } catch (_) {} install = null; render(); }}, "Cancel"),
      el("button", {class: "primary", disabled: !can, onclick: async () => {
        try { const r = await post("api/install", {token: i.token, scope: install.scope}); install = null; await load(); toast("Installed " + r.installed + ".", false); }
        catch (e) { toast(e.message, true); }
      }}, "Install"))].filter(Boolean));
  const seg = el("div", {class: "seg", role: "radiogroup", "aria-label": "Where to install"}, SCOPES.map(([v, l]) =>
    el("button", {role: "radio", "aria-checked": install.scope === v ? "true" : "false", disabled: !S.can_install.includes(v), onclick: () => { install.scope = v; render(); }}, l)));
  a.replaceChildren(...[el("div", {class: "sec-t", style: "margin-top:0"}, "Where to install"), seg,
    el("div", {class: "sub", style: "margin-top:10px"}, NOTE[install.scope]),
    S.can_install.length < 3 ? el("div", {class: "sub", style: "margin-top:10px"}, "Greyed locations are unavailable: " + (S.can_install.includes("project") ? "" : "no project is open (start with 'alder ui <contract.toml>'). ") + (S.can_install.includes("organisation") ? "" : "ALDER_PLUGIN_PATH is not set.")) : null,
    i.already_installed.includes(install.scope) ? el("div", {class: "msg e", style: "margin-top:10px"}, "This version is already installed there. Choose \u201cRemove this version\u201d on the Plugins screen first if you mean to replace it.") : null].filter(Boolean));
  $("h").focus();
}
ALDER.register("plugins", {
  title: "Plugins",
  render(ctx) {
    $("main").setAttribute("aria-live", "polite");
    fileInput.dataset.bound = "1";
    $("main").replaceChildren(el("div", {class: "state"}, "Loading plugins…"));
    install = null;
    load();
  },
});
})();
