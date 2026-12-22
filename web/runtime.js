// Runs alder-web.wasm (the whole ALDER interface backend) once per request, with an in-memory
// file system that is kept in IndexedDB. Used by sw.js; also imported by the Node check.
import { WASI, File, Directory, OpenFile, PreopenDirectory, ConsoleStdout } from "./vendor/browser_wasi_shim/index.js";

const DB = "alder-web", STORE = "fs", KEY = "tree";

/** Largest file the browser build accepts (the same limit as `alder ui`). */
export const MAX_UPLOAD = 20_000_000;
const OUT_OF_MEMORY = "This analysis needs more memory than this browser allows. Close other tabs and run it again, or run it in the desktop app ('alder ui'). Your files are kept.";

function idb() {
  return new Promise((res, rej) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE);
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
}
async function idbGet() {
  const db = await idb();
  return new Promise((res, rej) => { const q = db.transaction(STORE).objectStore(STORE).get(KEY); q.onsuccess = () => res(q.result); q.onerror = () => rej(q.error); });
}
async function idbPut(v) {
  const db = await idb();
  return new Promise((res, rej) => { const t = db.transaction(STORE, "readwrite"); t.objectStore(STORE).put(v, KEY); t.oncomplete = res; t.onerror = () => rej(t.error); });
}

/** Files as [path, bytes] pairs. */
export function flatten(dir, prefix = "") {
  const out = [];
  for (const [name, node] of dir.contents) {
    if (node instanceof Directory) out.push(...flatten(node, prefix + name + "/"));
    else out.push([prefix + name, node.data]);
  }
  return out;
}
export function build(entries) {
  const root = new Directory(new Map());
  for (const [path, data] of entries) {
    const parts = path.split("/");
    let d = root;
    for (const p of parts.slice(0, -1)) {
      let n = d.contents.get(p);
      if (!n) { n = new Directory(new Map()); n.parent = d; d.contents.set(p, n); }
      d = n;
    }
    d.contents.set(parts[parts.length - 1], new File(data));
  }
  return root;
}

export class Runtime {
  /** @param {WebAssembly.Module} module */
  constructor(module, { persist = true } = {}) {
    this.module = module;
    this.persist = persist;
    this.root = null;
    this.queue = Promise.resolve();
  }
  async load() {
    if (this.root) return;
    let entries = [];
    if (this.persist) { try { entries = (await idbGet()) || []; } catch (_) {} }
    this.root = build(entries);
  }
  /** Requests run one at a time: they share the file system. */
  request(head, body = new Uint8Array()) {
    const run = this.queue.then(() => this.#run(head, body));
    this.queue = run.catch(() => {});
    return run;
  }
  async #run(head, body) {
    const enc = new TextEncoder();
    const error = (status, text) => ({ status, content_type: "application/json", body: enc.encode(JSON.stringify({ error: text })) });
    if (body.length > MAX_UPLOAD) return error(413, "That file is larger than 20 MB. Choose a smaller one.");
    await this.load();
    const line = enc.encode(JSON.stringify(head) + "\n");
    const input = new Uint8Array(line.length + body.length);
    input.set(line); input.set(body, line.length);
    const outFile = new File(new Uint8Array());
    let outOfMemory = false;
    const fds = [
      new OpenFile(new File(input)),
      new OpenFile(outFile),
      // Rust prints this just before it aborts on a failed allocation.
      ConsoleStdout.lineBuffered((m) => { if (/memory allocation of \d+ bytes failed/.test(m)) outOfMemory = true; console.warn("[alder]", m); }),
      new PreopenDirectory("/", this.root.contents),
    ];
    // debug: false, or the shim logs every file operation to the console.
    const wasi = new WASI(["alder-web"], ["HOME=/home"], fds, { debug: false });
    let code;
    try { code = wasi.start(await WebAssembly.instantiate(this.module, { wasi_snapshot_preview1: wasi.wasiImport })); }
    catch (e) {
      console.warn("[alder] the engine stopped:", e);
      if (e instanceof RangeError && /memory/i.test(e.message)) outOfMemory = true;
      code = "trap: " + (e && e.message || e);
    }
    if (outOfMemory) return error(500, OUT_OF_MEMORY);
    const out = outFile.data;
    const nl = out.indexOf(10);
    if (code !== 0 || nl < 0) {
      return error(500, "ALDER stopped unexpectedly (" + code + "). Reload the page; your files are kept.");
    }
    const meta = JSON.parse(new TextDecoder().decode(out.subarray(0, nl)));
    if (this.persist && head.method === "POST") {
      try { await idbPut(flatten(this.root).filter(([p]) => !p.startsWith("tmp/"))); } catch (e) { console.warn("[alder] could not save to the browser:", e); }
    }
    return { status: meta.status, content_type: meta.content_type, body: out.subarray(nl + 1) };
  }
  /** Forget everything stored in this browser. */
  async reset() {
    this.root = build([]);
    if (this.persist) await idbPut([]);
  }
}
