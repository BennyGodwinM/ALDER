// Runs one long analysis (GET /api/gust ...) in its own thread, so the page can stop it by
// terminating this worker (a running wasm call cannot be interrupted any other way) and the
// service worker stays free for other requests. Reads the project from the same IndexedDB copy.
import { Runtime } from "./runtime.js";

self.onmessage = async (e) => {
  try {
    const module = await WebAssembly.compileStreaming(fetch(new URL("alder-web.wasm", self.location)));
    const rt = new Runtime(module);
    const r = await rt.request({ method: "GET", url: "/" + e.data.url, token: "web", file_name: null }, new Uint8Array());
    const body = r.body.slice().buffer;
    self.postMessage({ status: r.status, body }, [body]);
  } catch (err) {
    self.postMessage({ status: 500, body: new TextEncoder().encode(JSON.stringify({ error: "The analysis could not start in this browser: " + (err && err.message || err) + ". Reload the page and try again." })).buffer });
  }
};
