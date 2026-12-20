// Runs alder-web.wasm (the whole ALDER interface backend) once per request, with an in-memory
// file system that is kept in IndexedDB. Used by sw.js; also imported by the Node check.
import { WASI, File, Directory, OpenFile, PreopenDirectory, ConsoleStdout } from "./vendor/browser_wasi_shim/index.js";

const DB = "alder-web", STORE = "fs", KEY = "tree";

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
    await this.load();
    const enc = new TextEncoder();
    const line = enc.encode(JSON.stringify(head) + "\n");
    const input = new Uint8Array(line.length + body.length);
    input.set(line); input.set(body, line.length);
    const outFile = new File(new Uint8Array());
    const fds = [
      new OpenFile(new File(input)),
      new OpenFile(outFile),
      ConsoleStdout.lineBuffered((m) => console.warn("[alder]", m)),
      new PreopenDirectory("/", this.root.contents),
    ];
    const wasi = new WASI(["alder-web"], ["HOME=/home"], fds);
    const inst = await WebAssembly.instantiate(this.module, { wasi_snapshot_preview1: wasi.wasiImport });
    let code;
    try { code = wasi.start(inst); }
    catch (e) { console.warn("[alder] the engine trapped:", e); code = "trap: " + (e && e.message || e); }
    const out = outFile.data;
    const nl = out.indexOf(10);
    if (code !== 0 || nl < 0) {
      return { status: 500, content_type: "application/json", body: enc.encode(JSON.stringify({ error: "ALDER stopped unexpectedly (" + code + "). Reload the page; your files are kept." })) };
    }
    const meta = JSON.parse(new TextDecoder().decode(out.subarray(0, nl)));
    if (this.persist && head.method === "POST") {
      try { await idbPut(flatten(this.root)); } catch (e) { console.warn("[alder] could not save to the browser:", e); }
    }
    return { status: meta.status, content_type: meta.content_type, body: out.subarray(nl + 1) };
  }
  /** Forget everything stored in this browser. */
  async reset() {
    this.root = build([]);
    if (this.persist) await idbPut([]);
  }
}
