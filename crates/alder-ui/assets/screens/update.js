"use strict";
// Update dialog (mockup 08). Opened from the footer version button, or by the #/update route.
// Nothing is checked automatically: the browser fetches GitHub's latest-release JSON only when
// the user opens the dialog, and the server judges it with alder-core's update logic.
(() => {
const { el, $ } = ALDER;
const css = el("style", {}, `
.upd{margin:auto;max-width:560px;width:calc(100vw - 32px)}
.upd .head{display:flex;gap:14px;align-items:center;margin-bottom:14px}
.upd .head img{width:44px;height:44px;border-radius:8px}
.upd .head b{font-size:16px;display:block}
.upd .notes{border:1px solid var(--border);border-radius:8px;padding:12px 14px;max-height:240px;overflow:auto;margin:6px 0 12px;background:var(--card)}
.upd .notes h4{font-size:13px;margin:8px 0 2px}.upd .notes h4:first-child{margin-top:0}
.upd .notes p{color:var(--text);margin:2px 0}
.upd .btns{display:flex;gap:8px;justify-content:flex-end;align-items:center;margin-top:14px}
.upd a.btn{font:inherit;border-radius:6px;padding:7px 14px;border:1px solid color-mix(in srgb,var(--acc) 55%,transparent);background:color-mix(in srgb,var(--acc) 14%,transparent);color:var(--acc);text-decoration:none}
`);
document.head.append(css);
const SKIP = "alder-skip-version";
let dlg = null, last = null;

// Release notes are the CHANGELOG section: "### Added" headings and "- item" lines.
function notes(md) {
  const box = el("div", {class: "notes", tabindex: "0", role: "region", "aria-label": "Release notes"});
  const lines = md.split("\n").map(l => l.trim()).filter(Boolean);
  if (!lines.length) box.append(el("p", {class: "sub"}, "This release has no notes."));
  for (const l of lines) {
    if (/^#{1,6}\s/.test(l)) box.append(el("h4", {}, l.replace(/^#+\s*/, "").replace(/\*\*/g, "")));
    else box.append(el("p", {}, l.replace(/^[-*]\s+/, "· ").replace(/\*\*|`/g, "")));
  }
  return box;
}
function setBody(kids) { dlg.querySelector(".body").replaceChildren(...kids.filter(Boolean)); }
const closeBtn = (label) => el("button", {type: "button", onclick: () => dlg.close()}, label || "Close");

async function run() {
  setBody([el("div", {class: "state", role: "status"}, "Checking for updates…"), el("div", {class: "btns"}, closeBtn("Cancel"))]);
  const ctl = new AbortController();
  dlg.addEventListener("close", () => ctl.abort(), {once: true});
  try {
    const url = ALDER.state.latest_release_url;
    const r = await fetch(url, {signal: ctl.signal, headers: {Accept: "application/vnd.github+json"}});
    if (r.status === 404) throw new Error("No release has been published yet.");
    if (!r.ok) throw new Error("GitHub answered " + r.status + ".");
    last = await ALDER.post("/api/update/check", null, await r.text());
  } catch (e) {
    if (ctl.signal.aborted) return;
    setBody([el("div", {class: "banner e", role: "alert"}, "Could not check for updates: " + e.message + " Check your network connection and try again, or open the Releases page."),
      el("div", {class: "btns"}, el("a", {class: "link", href: "https://github.com/BennyGodwinM/ALDER/releases", target: "_blank", rel: "noopener"}, "Releases page"),
        el("button", {type: "button", onclick: run}, "Try again"), closeBtn())]);
    return;
  }
  show();
}
function show() {
  const u = last;
  if (u.state === "current") {
    $("st-update").textContent = "up to date";
    setBody([el("div", {class: "head"}, el("img", {src: "/logo.svg", alt: ""}), el("div", {}, el("b", {}, "ALDER is up to date"), el("span", {class: "sub"}, "You have v" + u.current))), el("div", {class: "btns"}, closeBtn())]);
    return;
  }
  $("st-update").textContent = "v" + u.version + " available";
  const skipped = localStorage.getItem(SKIP) === u.version;
  setBody([
    el("div", {class: "head"}, el("img", {src: "/logo.svg", alt: ""}), el("div", {}, el("b", {}, "ALDER v" + u.version + " is available"), el("span", {class: "sub"}, "You have v" + u.current))),
    el("div", {class: "sec-t", style: "margin-top:0"}, "Release notes"), notes(u.notes),
    el("div", {class: "sub"}, "Your project files are not changed by an update. The download is checked against the release's SHA256SUMS before anything is replaced, and ALDER restarts after the update."),
    skipped ? el("div", {class: "msg w"}, "You skipped this version earlier.") : null,
    el("div", {class: "btns"},
      el("button", {type: "button", class: "link", onclick: () => { localStorage.setItem(SKIP, u.version); dlg.close(); }}, "Skip this version"),
      closeBtn("Later"),
      u.asset_url && u.checksums_url ? el("button", {type: "button", class: "primary", onclick: install}, "Update and restart")
        : el("a", {class: "btn", href: u.page_url, target: "_blank", rel: "noopener"}, "Open release page")),
  ]);
}
async function install() {
  const u = last;
  dlg.setAttribute("aria-busy", "true");
  setBody([el("div", {class: "state", role: "status"}, "Downloading and checking v" + u.version + "… This can take a minute."),
    el("div", {class: "btns"}, el("button", {type: "button", onclick: async () => { try { await ALDER.post("/api/update/cancel", {}); } catch (_) {} }}, "Cancel"))]);
  try {
    const r = await ALDER.post("/api/update/install", {});
    dlg.removeAttribute("aria-busy");
    if (!r.restarting) {
      setBody([el("div", {class: "banner"}, "ALDER v" + r.installed + " is installed. Start ALDER again to use it."), el("div", {class: "btns"}, closeBtn())]);
      return;
    }
    setBody([el("div", {class: "state", role: "status"}, "Installed v" + r.installed + ". Restarting…")]);
    for (let i = 0; i < 60; i++) {
      await new Promise(r => setTimeout(r, 500));
      // A request to the old server can hang while it shuts down (seen on Windows), so each try is cut off after 2 s.
      try { const s = await (await fetch("/api/shell", {cache: "no-store", signal: AbortSignal.timeout(2000)})).json(); if (s.version === r.installed) { location.reload(); return; } } catch (_) {}
    }
    setBody([el("div", {class: "banner w"}, "ALDER was updated but did not come back. Start 'alder ui' again."), el("div", {class: "btns"}, closeBtn())]);
  } catch (e) {
    dlg.removeAttribute("aria-busy");
    setBody([el("div", {class: "banner e", role: "alert"}, e.message), el("div", {class: "btns"},
      el("a", {class: "link", href: u.page_url, target: "_blank", rel: "noopener"}, "Release page"), el("button", {type: "button", onclick: run}, "Check again"), closeBtn())]);
  }
}
function open() {
  if (!dlg) {
    dlg = el("dialog", {class: "upd", "aria-labelledby": "upd-t"}, el("h2", {id: "upd-t", class: "sec-t", style: "margin:0 0 10px"}, "Update"), el("div", {class: "body"}));
    document.body.append(dlg);
    dlg.addEventListener("close", () => { if (location.hash === "#/update") history.back(); });
  }
  if (!dlg.open) dlg.showModal();
  run();
}
ALDER.openUpdate = open;
ALDER.register("update", {
  title: "Update",
  render(ctx) {
    ctx.side.replaceChildren();
    ctx.main.replaceChildren(el("h1", {tabindex: "-1", id: "h"}, "Update"), el("div", {class: "sub"}, "Checks GitHub for a newer ALDER when you ask. Nothing is sent about your project."),
      el("div", {class: "row"}, el("button", {class: "primary", type: "button", onclick: open}, "Check for updates")));
    open();
  },
});
})();
