// Service worker of the browser build: answers every request under its folder by running
// alder-web.wasm, so the app needs no server. Files stay in this browser (IndexedDB).
import { Runtime } from "./runtime.js";

const base = new URL("./", self.location).pathname;
const PASS = new Set(["sw.js", "runtime.js", "alder-web.wasm", "boot.html", "boot.js", "gust-worker.js", "files.js", "nosw.html", "nosw.js"]);
let runtime = null;
async function rt() {
  if (!runtime) {
    const module = await WebAssembly.compileStreaming(fetch(new URL("alder-web.wasm", self.location), { cache: "no-cache" }));
    runtime = new Runtime(module);
  }
  return runtime;
}

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

const INLINE = /^(text\/html|application\/pdf|image\/)/;

self.addEventListener("fetch", (event) => {
  const req = event.request;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin || !url.pathname.startsWith(base)) return;
  const rel = url.pathname.slice(base.length);
  if (PASS.has(rel) || rel.startsWith("vendor/")) return;
  event.respondWith((async () => {
    const site = req.headers.get("Sec-Fetch-Site");
    if (req.method !== "GET" && site && site !== "same-origin" && site !== "none") {
      return new Response('{"error":"Blocked: this request came from another site."}', { status: 403, headers: { "Content-Type": "application/json" } });
    }
    const body = req.method === "GET" ? new Uint8Array() : new Uint8Array(await req.arrayBuffer());
    const r = await (await rt()).request({
      method: req.method,
      url: "/" + rel + url.search,
      token: "web",
      file_name: req.headers.get("X-File-Name"),
    }, body);
    const headers = { "Content-Type": r.content_type, "Cache-Control": "no-store" };
    if (rel === "api/web/contract" && r.status === 200) {
      const n = (url.searchParams.get("name") || "contract.toml").replace(/[^\w.\- ]/g, "_");
      headers["Content-Disposition"] = 'attachment; filename="' + n + '"';
    } else if (rel.startsWith("api/report/file/") && !INLINE.test(r.content_type)) {
      headers["Content-Disposition"] = 'attachment; filename="' + decodeURIComponent(rel.split("/").pop()).replace(/"/g, "") + '"';
    }
    return new Response(r.body, { status: r.status, headers });
  })());
});

// The page can ask to wipe everything this browser stores.
self.addEventListener("message", async (e) => {
  if (e.data === "alder-reset") { await (await rt()).reset(); e.source && e.source.postMessage("alder-reset-done"); }
});
