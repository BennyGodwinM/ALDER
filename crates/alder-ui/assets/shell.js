"use strict";
// ALDER app shell: theme, hash routing, navigation, status bar. Screens live in screens/*.js and
// register themselves with ALDER.register(id, {title, render(ctx)}). Do not put screen logic here.
const ALDER = (() => {
  const TOKEN = document.querySelector("meta[name=alder-token]").content;
  const $ = id => document.getElementById(id);
  function el(tag, attrs, ...kids) {
    const e = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (k === "class") e.className = v;
      else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
      else if (v === true) e.setAttribute(k, "");
      else if (v !== false && v != null) e.setAttribute(k, v);
    }
    for (const c of kids.flat()) if (c != null && c !== false) e.append(c.nodeType ? c : document.createTextNode(String(c)));
    return e;
  }
  const ICON = {
    overview: "M3 11l9-7 9 7v9H3z", project: "M6 3h9l4 4v14H6zM9 12h7M9 16h7", import: "M12 3v12m-5-5l5 5 5-5M4 20h16",
    vn: "M4 4v16h16M7 15c3-8 6-9 12-9", cases: "M3 19V8l5 4 4-7 4 7 5-4v11z", analyses: "M5 20V10M12 20V4M19 20v-7",spanwise: "M3 18c6 0 10-2 18-12M3 21h18", margins: "M3 7h18v10H3zM8 7v10M16 7v10", weight: "M12 4v16M6 20h12M4 8h16M4 8l-2 6h5zM20 8l-3 6h5z", gust: "M3 8h11a3 3 0 100-3M3 13h16a3 3 0 110 3M3 18h8", mil: "M12 3l8 3v6c0 5-4 8-8 9-4-1-8-4-8-9V6z",
    report: "M6 3h9l4 4v14H6zM9 11h7M9 15h5", trace: "M5 6a2 2 0 100 .01M19 6a2 2 0 100 .01M12 19a2 2 0 100 .01M7 7l4 10M17 7l-4 10",
  };
  // Primary navigation: [route id, tab label, short label for the iPad bar]
  const NAV = [["overview", "Overview", "Overview"], ["project", "Project", "Project"], ["import", "Import", "Import"], ["weight", "Weight", "Weight"], ["vn", "V-n", "V-n"],
    ["cases", "Load cases", "Loads"], ["analyses", "Analyses", "Analyse"], ["margins", "Margins", "Margins"], ["spanwise", "Spanwise", "Span"], ["gust", "Gust & turbulence", "Gust"], ["mil", "MIL", "MIL"], ["report", "Report & FEA", "Report"], ["trace", "Traceability", "Trace"]];
  const screens = {};
  let current = null, info = null;
  const NOT_NAV = new Set(["welcome", "plugins", "update"]);

  function setTheme(pref) {
    localStorage.setItem("alder-theme", pref);
    const dark = matchMedia("(prefers-color-scheme: dark)").matches;
    document.documentElement.dataset.theme = pref === "system" ? (dark ? "dark" : "light") : pref;
    const b = $("theme"); if (b) b.textContent = "Theme: " + pref;
  }
  function cycleTheme() { const o = ["system", "dark", "light"], p = localStorage.getItem("alder-theme") || "system"; setTheme(o[(o.indexOf(p) + 1) % 3]); }

  function buildNav() {
    const nav = $("tabs"); nav.replaceChildren();
    for (const [id, label, short] of NAV) {
      const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      svg.setAttribute("viewBox", "0 0 24 24"); svg.setAttribute("aria-hidden", "true");
      const p = document.createElementNS("http://www.w3.org/2000/svg", "path"); p.setAttribute("d", ICON[id]); svg.append(p);
      const a = el("a", {href: "#/" + id, "data-route": id}, svg, el("span", {class: "full"}, label));
      nav.append(a);
    }
    nav.append(el("span", {class: "sp"}, el("a", {href: "#/plugins", "data-route": "plugins"}, "Plugins")));
  }
  function register(id, s) { screens[id] = s; }
  function route() { const m = location.hash.match(/^#\/([a-z]+)/); return m ? m[1] : null; }
  // A new, empty main or side panel for each screen. A screen left while it was still loading then
  // writes into the old, detached one instead of over the screen that replaced it.
  function blank(id) {
    const old = $(id), fresh = old.cloneNode(false);
    fresh.removeAttribute("style"); fresh.removeAttribute("aria-live");
    old.replaceWith(fresh);
    return fresh;
  }
  function show() {
    let id = route();
    if (!id || !screens[id]) { location.replace("#/" + (info && info.project ? "overview" : "welcome")); return; }
    current = id;
    const s = screens[id];
    document.title = "ALDER · " + s.title;
    for (const a of document.querySelectorAll("nav a")) {
      if (a.dataset.route === id) a.setAttribute("aria-current", "page"); else a.removeAttribute("aria-current");
    }
    $("tabs").hidden = id === "welcome";
    s.render({main: blank("main"), side: blank("side"), el, post, get, state: info});
    const h = $("h"); if (h) h.focus({preventScroll: true});
  }
  async function get(url) {
    const r = await fetch(url);
    // An unreadable body (e.g. a request cut off by a reload) is an error even with status 200.
    const j = await r.json().catch(() => null);
    if (!r.ok || j === null) throw new Error((j && j.error) || (r.ok ? "The server sent an unreadable answer. Reload the page." : "Request failed."));
    return j;
  }
  // Open a contract file in the running session (no restart). Updates the header and state, then
  // goes to the overview. Throws an Error with a message that names the next step.
  // Header line: the open project, plus (web build) a link that saves the contract file to disk.
  function paintProj() {
    const p = $("proj");
    p.textContent = info.project ? "· " + info.project : "· no project open";
    if (info.web && info.project) p.append(" ", el("button", {type: "button", class: "link", title: ALDER.files && ALDER.files.canWriteBack ? "Write the contract to a file on your computer" : "Download the contract file to your computer", onclick: saveContract}, "Save contract"));
  }
  // Chrome and Edge write the file back to disk (web/files.js); other browsers download a copy.
  async function saveContract() {
    const name = info.project;
    if (!ALDER.files || !ALDER.files.canWriteBack) return saveFile("api/web/contract?name=" + encodeURIComponent(name), name);
    try {
      const written = await ALDER.files.save(name);
      if (written) $("st-core").textContent = "Saved " + written;
    } catch (e) { $("st-core").textContent = "Could not save " + name + ": " + e.message; }
  }
  // Browser build: download a file the engine holds. A plain <a download> link skips the service
  // worker in Chromium and asks the static web host instead, so fetch it and hand over the bytes.
  async function saveFile(url, name) {
    try {
      const r = await fetch(url);
      if (!r.ok) throw new Error((await r.json().catch(() => ({}))).error || "Request failed.");
      const href = URL.createObjectURL(await r.blob());
      const a = el("a", {href, download: name});
      document.body.append(a); a.click(); a.remove();
      setTimeout(() => URL.revokeObjectURL(href), 60000);
    } catch (e) { $("st-core").textContent = "Could not save " + name + ": " + e.message; }
  }
  async function openProject(path, handle) {
    const r = await post("api/project/open", {path});
    info = await get("api/shell");
    // Load cases inputs that belong to one airplane (screens/cases.js) do not carry over.
    for (const k of Object.keys(sessionStorage)) if (/^alder-man-(basic_kg|cylinders|n_inertia):/.test(k)) sessionStorage.removeItem(k);
    if (ALDER.files) ALDER.files.opened(handle);
    paintProj();
    location.hash = "#/overview";
    return r;
  }
  async function post(url, body, raw, name) {
    const h = {"X-Alder-Token": TOKEN};
    if (name) h["X-File-Name"] = name;
    if (!raw) h["Content-Type"] = "application/json";
    const r = await fetch(url, {method: "POST", headers: h, body: raw || JSON.stringify(body || {})});
    const j = await r.json().catch(() => ({error: "The server sent an unreadable answer. Reload the page."}));
    if (!r.ok) throw Object.assign(new Error(j.error || "Request failed."), {field: j.field});
    return j;
  }
  // Update dialog (screen "update") is opened as a modal from the footer; routes #/update also work.
  async function start() {
    setTheme(localStorage.getItem("alder-theme") || "system");
    matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => setTheme(localStorage.getItem("alder-theme") || "system"));
    $("theme").addEventListener("click", cycleTheme);
    buildNav();
    try { info = await get("api/shell"); }
    catch (e) { $("main").replaceChildren(el("div", {class: "banner e", role: "alert"}, "Could not reach ALDER: " + e.message + " Restart 'alder ui' and reload this page.")); return; }
    // Loaded in the browser build only; the path is relative to this script.
    if (info.web) api.files = await import("../files.js").catch(() => null);
    paintProj();
    $("st-contract").textContent = "ALDER supports contract schema " + info.contract_version;
    $("st-ver").textContent = "ALDER v" + info.version;
    if (info.web) { $("st-update").hidden = true; $("st-ver").textContent += " (web)"; document.querySelector(".title .sp").prepend(el("span", {class: "pill", title: window.ALDER_NO_SW ? "Everything runs in this browser. Nothing is uploaded. This browser cannot keep ALDER for offline use." : "Everything runs in this browser. Nothing is uploaded."}, window.ALDER_NO_SW ? "Runs in your browser · online only" : "Runs in your browser")); }
    else $("st-update").addEventListener("click", () => ALDER.openUpdate && ALDER.openUpdate());
    addEventListener("hashchange", show);
    show();
  }
  document.addEventListener("DOMContentLoaded", () => setTimeout(start, 0));
  const api = {openProject, saveFile, get state() { return info; }, TOKEN, token: TOKEN, $, el, register, get, post, NAV, NOT_NAV, setTheme, route: () => current};
  return api;
})();
