// Service worker of the browser build: answers every request under its folder by running
// alder-web.wasm, so the app needs no server. Files stay in this browser (IndexedDB).
import { Runtime } from "./runtime.js";

const base = new URL("./", self.location).pathname;
// Files served as they are, not by the engine (see also KEEP).
const PASS = new Set(["sw.js", "boot.html", "boot.js", "nosw.html", "nosw.js"]);
// The browser keeps a copy of the engine and its files, so ALDER also starts without a network.
const CACHE = "alder-app";
const SHIM = ["index", "wasi", "wasi_defs", "fd", "fs_mem", "fs_opfs", "strace", "debug"].map((n) => "vendor/browser_wasi_shim/" + n + ".js");
const KEEP = ["alder-web.wasm", "runtime.js", "files.js", "gust-worker.js", ...SHIM];
// How long to wait for the server to answer before using the stored copy.
const SLOW_MS = 8000;

// Network first, so a new release is picked up at once; the stored copy is for a missing, failing
// or silent network.
async function fresh(path) {
  const url = new URL(path, self.location).href;
  const cache = await caches.open(CACHE).catch(() => null);
  const hit = cache && (await cache.match(url));
  const ctl = new AbortController();
  const timer = hit && setTimeout(() => ctl.abort(), SLOW_MS);
  try {
    const r = await fetch(url, { cache: "no-cache", signal: ctl.signal });
    if (!r.ok) return hit || r;
    // A full or refused store only costs offline use.
    if (cache) await cache.put(url, r.clone()).catch(() => {});
    return r;
  } catch (e) {
    if (hit) return hit;
    throw e;
  } finally {
    clearTimeout(timer);
  }
}

let runtime = null;
function rt() {
  // One engine for all requests: the first page load asks for several files at once.
  runtime ||= WebAssembly.compileStreaming(fresh("alder-web.wasm"))
    .then((module) => new Runtime(module))
    .catch((e) => { runtime = null; throw e; });
  return runtime;
}

self.addEventListener("install", (e) => e.waitUntil(Promise.allSettled(KEEP.map(fresh)).then(() => self.skipWaiting())));
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

const INLINE = /^(text\/html|application\/pdf|image\/)/;

self.addEventListener("fetch", (event) => {
  const req = event.request;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin || !url.pathname.startsWith(base)) return;
  const rel = url.pathname.slice(base.length);
  if (KEEP.includes(rel)) {
    if (req.method === "GET") event.respondWith(fresh(rel));
    return;
  }
  if (PASS.has(rel)) return;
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
